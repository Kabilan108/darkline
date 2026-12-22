use crate::bit_reader::{BitChunk, BitChunks, BitReader, BitWriter, bit_mask};
use crate::filter::png::{self, BytesPerPixel, RowFilter};
use crate::object::Dict;
use crate::object::dict::keys::{BITS_PER_COMPONENT, COLORS, COLUMNS, EARLY_CHANGE, PREDICTOR};
use alloc::vec;
use alloc::vec::Vec;

// Patched: BrotliDecode filter (PDF 2.0, ISO/TS 32001) with PNG/TIFF predictors.
pub(crate) mod brotli {
    use super::{PredictorParams, apply_predictor};
    use crate::object::Dict;
    use alloc::boxed::Box;
    use alloc::vec;
    use alloc::vec::Vec;
    use brotli_decompressor::{
        Allocator, BrotliDecompressStream, BrotliResult, BrotliState, SliceWrapper,
        SliceWrapperMut,
    };

    const CHUNK_SIZE: usize = 4096;

    struct VecBuf<T>(Box<[T]>);

    impl<T> Default for VecBuf<T> {
        fn default() -> Self {
            Self(Box::new([]))
        }
    }

    impl<T> SliceWrapper<T> for VecBuf<T> {
        fn slice(&self) -> &[T] {
            &self.0
        }
    }

    impl<T> SliceWrapperMut<T> for VecBuf<T> {
        fn slice_mut(&mut self) -> &mut [T] {
            &mut self.0
        }
    }

    #[derive(Default)]
    struct VecAlloc;

    impl<T: Clone + Default> Allocator<T> for VecAlloc {
        type AllocatedMemory = VecBuf<T>;

        fn alloc_cell(&mut self, len: usize) -> VecBuf<T> {
            VecBuf(vec![T::default(); len].into_boxed_slice())
        }

        fn free_cell(&mut self, _data: VecBuf<T>) {}
    }

    pub(crate) fn decode(data: &[u8], params: &Dict<'_>) -> Option<Vec<u8>> {
        let decoded = decompress(data)?;
        let params = PredictorParams::from_params(params);
        apply_predictor(decoded, &params)
    }

    fn decompress(data: &[u8]) -> Option<Vec<u8>> {
        // Strict RFC 7932 decoding (`large_window = false`): caps the window at 16 MiB
        // per ISO/TS 32001 and prevents giant ringbuffer allocations from crafted headers.
        let mut state = BrotliState::new_strict(VecAlloc, VecAlloc, VecAlloc);
        let max = crate::max_decoded_len();
        let mut out = Vec::new();
        let mut available_in = data.len();
        let mut input_offset = 0;
        let mut total_out = 0;
        let mut buf = vec![0_u8; CHUNK_SIZE];

        loop {
            let remaining = max.saturating_sub(out.len());
            if remaining == 0 {
                return Some(out);
            }
            let chunk_len = remaining.min(buf.len());
            let mut available_out = chunk_len;
            let mut output_offset = 0;
            let prev_in = input_offset;

            let result = BrotliDecompressStream(
                &mut available_in,
                &mut input_offset,
                data,
                &mut available_out,
                &mut output_offset,
                &mut buf[..chunk_len],
                &mut total_out,
                &mut state,
            );

            if output_offset > 0 {
                out.extend_from_slice(&buf[..output_offset]);
            }

            match result {
                BrotliResult::ResultSuccess => return Some(out),
                BrotliResult::NeedsMoreOutput => {
                    if out.len() >= max {
                        return Some(out);
                    }
                    if output_offset == 0 && input_offset == prev_in {
                        return None;
                    }
                }
                BrotliResult::NeedsMoreInput | BrotliResult::ResultFailure => return None,
            }
        }
    }
}

pub(crate) mod flate {
    use super::*;
    use crate::filter::lzw_flate::{PredictorParams, apply_predictor};
    use crate::object::Dict;

    #[cfg(feature = "unsafe")]
    pub(crate) fn decode(data: &[u8], params: &Dict<'_>) -> Option<Vec<u8>> {
        // The stream slice already implements BufRead. The Read adapters
        // would allocate a 32 KiB buffer and copy all the compressed bytes.
        use flate2::bufread::{DeflateDecoder, ZlibDecoder};
        use std::io::Read;

        // Patched: stop at the decode limit.
        fn zlib_stream(data: &[u8]) -> Option<Vec<u8>> {
            let mut decoder = ZlibDecoder::new(data).take(crate::max_decoded_len() as u64);
            let mut result = Vec::new();
            decoder.read_to_end(&mut result).ok().map(|_| result)
        }

        fn deflate_stream(data: &[u8]) -> Option<Vec<u8>> {
            let mut decoder = DeflateDecoder::new(data).take(crate::max_decoded_len() as u64);
            let mut result = Vec::new();
            decoder.read_to_end(&mut result).ok().map(|_| result)
        }

        let decoded = zlib_stream(data)
            .or_else(|| deflate_stream(data))
            .or_else(|| fallback::decode(data))?;
        let params = PredictorParams::from_params(params);
        apply_predictor(decoded, &params)
    }

    #[cfg(not(feature = "unsafe"))]
    pub(crate) fn decode(data: &[u8], params: &Dict<'_>) -> Option<Vec<u8>> {
        let decoded = fallback::decode(data)?;
        let params = PredictorParams::from_params(params);
        apply_predictor(decoded, &params)
    }

    #[cfg(all(
        feature = "unsafe",
        target_pointer_width = "64",
        not(target_arch = "wasm32")
    ))]
    // Speculate only on dynamic blocks. Each piece must end on the exact bit
    // where the next worker started; guessing a header inside a code or literal
    // cannot make it into the output. A symbol above 255 indexes the preceding
    // 32 KiB window. Copying symbols also propagates references through matches.
    mod parallel {
        std::thread_local! {
            pub(super) static CHECK: std::cell::RefCell<Option<std::rc::Rc<dyn Fn()>>> =
                const { std::cell::RefCell::new(None) };
        }
        use crate::PdfData;
        use std::collections::VecDeque;
        use std::io::Read;
        use std::ops::Range;
        use std::sync::{Arc, Mutex, mpsc};
        use std::thread;

        const WINDOW: usize = 1 << 15;
        // Schedule by input offset, never by untrusted image dimensions.
        // These are workspace sizes, not format limits: a block that does
        // not fit, or runs of highly compressed blocks, go to zlib-rs.
        const STEP: usize = 112 * 1024;
        const LOOK: usize = 40 * 1024;
        const USUAL: usize = 384 * 1024;
        const MAX: usize = 2 * 1024 * 1024;

        struct Bits<'a> {
            bytes: &'a [u8],
            pos: usize,
        }

        impl Bits<'_> {
            #[inline(always)]
            fn peek(&self) -> Option<u64> {
                let word = self.bytes.get(self.pos / 8..)?.first_chunk::<8>()?;
                Some(u64::from_le_bytes(*word) >> (self.pos % 8))
            }

            #[inline(always)]
            fn take(&mut self, n: usize) -> Option<usize> {
                let bits = self.peek()?;
                self.pos += n;
                Some(bits as usize & ((1 << n) - 1))
            }
        }

        // RFC 1951 canonical codes in wire order. Require a complete tree:
        // degenerate alphabets can use the normal reader. Double the previous
        // lookup table at each depth, then install codes of that length.
        // Entries pack the base value, extra-bit count and total bit count.
        fn table(
            lengths: &[u8],
            dst: &mut [u32],
            base: impl Fn(usize) -> (usize, usize),
        ) -> Option<usize> {
            let mut counts = [0usize; 16];
            for &len in lengths {
                counts[usize::from(len)] += 1;
            }
            let max = counts.iter().rposition(|&n| n != 0)?;
            let size = 1 << max;
            if max == 0 || size > dst.len() {
                return None;
            }
            let mut next = [0usize; 16];
            let mut code = 0;
            for i in 1..=max {
                code *= 2;
                next[i] = code;
                code += counts[i];
            }
            if code != size {
                return None;
            }
            let mut order = [0u16; 286];
            let mut starts = [0; 16];
            for n in 2..=max {
                starts[n] = starts[n - 1] + counts[n - 1];
            }
            for (i, &len) in lengths.iter().enumerate() {
                if len != 0 {
                    let pos = &mut starts[usize::from(len)];
                    order[*pos] = i as u16;
                    *pos += 1;
                }
            }
            let mut pos = 0;
            for n in 1..=max {
                let half = 1 << (n - 1);
                dst.copy_within(..half, half);
                for &sym in &order[pos..starts[n]] {
                    let (value, extra) = base(sym as usize);
                    let index = next[n].reverse_bits() >> (usize::BITS - n as u32);
                    next[n] += 1;
                    dst[index] = ((value << 16) | (extra << 8) | (n + extra)) as u32;
                }
                pos = starts[n];
            }
            Some(size - 1)
        }

        fn lengths(bits: &mut Bits<'_>, out: &mut [u8; 316]) -> Option<(usize, usize)> {
            let hlit = bits.take(5)? + 257;
            let hdist = bits.take(5)? + 1;
            let hclen = bits.take(4)? + 4;
            if hlit > 286 || hdist > 30 {
                return None;
            }
            let mut alphabet = [0u8; 19];
            for &i in &[
                16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
            ][..hclen]
            {
                alphabet[i] = bits.take(3)? as u8;
            }
            let mut codes = [0; 128];
            let mask = table(&alphabet, &mut codes, |i| (i, 0))?;
            let mut i = 0usize;
            let end = hlit + hdist;
            while i < end {
                let code = codes[bits.peek()? as usize & mask];
                bits.pos += (code & 255) as usize;
                let (value, count) = match code >> 16 {
                    16 => (out[i.checked_sub(1)?], 3 + bits.take(2)?),
                    17 => (0, 3 + bits.take(3)?),
                    18 => (0, 11 + bits.take(7)?),
                    n => (n as u8, 1),
                };
                out.get_mut(i..i + count)?.fill(value);
                i += count;
            }
            (i == end && out[256] != 0).then_some((hlit, end))
        }

        // Look for a full-window dynamic block. Test 48 bit positions at
        // once: BTYPE=10 and HDIST=29 (last distance code covers 32768).
        fn locate(data: &[u8]) -> Option<usize> {
            for at in (0..LOOK.min(data.len().saturating_sub(8))).step_by(6) {
                let v = u64::from_le_bytes(*data[at..].first_chunk::<8>()?);
                let mut candidates = !((v >> 1) | (v >> 9))
                    & (v >> 2)
                    & (v >> 8)
                    & (v >> 10)
                    & (v >> 11)
                    & (v >> 12)
                    & ((1 << 48) - 1);
                while candidates != 0 {
                    let bit = candidates.trailing_zeros() as usize;
                    candidates &= candidates - 1;
                    let pos = at * 8 + bit;
                    let mut b = Bits {
                        bytes: data,
                        pos: pos + 3,
                    };
                    let bits = b.peek()? >> 10;
                    let count = 4 + ((bits & 15) as usize);
                    let mut code = Bits {
                        bytes: data,
                        pos: pos + 17,
                    }
                    .peek()?;
                    // A complete code-length tree occupies all 128 leaves
                    // at depth seven. Reject most false starts before building it.
                    let mut left = 128i32;
                    for _ in 0..count {
                        let n = code & 7;
                        if n != 0 {
                            left -= 128 >> n;
                        }
                        code >>= 3;
                    }
                    if left != 0 {
                        continue;
                    }
                    let mut lens = [0; 316];
                    if let Some((n, end)) = lengths(&mut b, &mut lens) {
                        let complete = |ls: &[u8]| {
                            ls.iter()
                                .filter(|&&n| n != 0)
                                .map(|&n| 32768u32 >> n)
                                .sum::<u32>()
                                == 32768
                        };
                        if complete(&lens[..n]) && complete(&lens[n..end]) {
                            return Some(pos);
                        }
                    }
                }
            }
            None
        }

        type Overflow = Arc<Mutex<Vec<(Vec<u16>, Vec<u8>)>>>;

        struct Scratch {
            input: Vec<u8>,
            symbols: Vec<u16>,
            lit: Vec<u32>,
            dist: Vec<u32>,
            window: Vec<u8>,
            spare: Overflow,
            small: Option<(Vec<u16>, Vec<u8>)>,
        }

        // RFC 1951 §3.2.5: length codes get four bases per extra bit,
        // distances get two. Keep 0..=256 for literals and end-of-block;
        // a match of length three starts at table value 257.
        fn literal(i: usize) -> (usize, usize) {
            match i {
                0..=264 => (i, 0),
                285 => (256 + 258 - 2, 0),
                _ => {
                    let extra = (i - 261) / 4;
                    (257 + ((4 + ((i - 261) % 4)) << extra), extra)
                }
            }
        }

        fn distance(i: usize) -> (usize, usize) {
            if i < 4 {
                return (i + 1, 0);
            }
            let extra = i / 2 - 1;
            (1 + ((2 + i % 2) << extra), extra)
        }

        impl Scratch {
            fn new(spare: Overflow) -> Self {
                let mut symbols = vec![0; WINDOW + USUAL + 258];
                for (i, s) in symbols[..WINDOW].iter_mut().enumerate() {
                    *s = (i + 256) as u16;
                }
                Self {
                    input: vec![0; STEP + LOOK + 16],
                    symbols,
                    lit: vec![0; 32768],
                    dist: vec![0; 32768],
                    window: alphabet(),
                    spare,
                    small: None,
                }
            }

            fn expand(
                &mut self,
                source: &PdfData,
                range: Range<usize>,
                offset: usize,
            ) -> Option<Piece> {
                let n = (range.len() - offset).min(STEP + LOOK);
                let start = range.start + offset;
                source
                    .reader(start..start + n)
                    .read_exact(&mut self.input[..n])
                    .ok()?;
                let bytes = &self.input[..n + 16];
                let first = if offset == 0 {
                    16
                } else {
                    locate(&bytes[..n])?
                };
                let mut bits = Bits { bytes, pos: first };
                let mut written = WINDOW;
                let mut checkpoints = VecDeque::new();
                let mut entries = 0;
                loop {
                    let header = bits.take(3)?;
                    if header >> 1 != 2 {
                        return None;
                    }
                    let mut lens = [0; 316];
                    let (nl, end) = lengths(&mut bits, &mut lens)?;
                    let lm = table(&lens[..nl], &mut self.lit, literal)?;
                    let dm = table(&lens[nl..end], &mut self.dist, distance)?;
                    // An unproductive sequence of very long Huffman codes is
                    // cheaper to decode with the regular two-level tables.
                    entries += lm + dm + 2;
                    if entries > 2 * (n + written) {
                        return None;
                    }
                    // Keep the next symbol in a register while loading the
                    // following word. A length and distance, including extras,
                    // use at most 48 bits; peek supplies at least 57. Padding
                    // aids lookahead only: verify the block end against n below.
                    let mut hold = bits.peek()? as usize;
                    loop {
                        if written + 258 > self.symbols.len() {
                            if written >= WINDOW + MAX {
                                return None;
                            }
                            // Large runs can span many scanlines. Share overflow
                            // buffers across the pool, never wait for it while a
                            // preceding job might need this worker's window.
                            let (mut large, bytes) = self.spare.lock().ok()?.pop()?;
                            large[..written].copy_from_slice(&self.symbols[..written]);
                            self.small = Some((std::mem::replace(&mut self.symbols, large), bytes));
                        }
                        let bits0 = hold;
                        let pos = bits.pos;
                        let ahead =
                            u64::from_le_bytes(*bytes.get(pos / 8 + 8..)?.first_chunk::<8>()?) as usize;
                        let avail = 64 - (pos & 7);
                        let l = self.lit[bits0 & lm] as usize;
                        let sym = l >> 16;
                        let lbits = l & 255;
                        bits.pos += lbits;
                        if sym < 256 {
                            self.symbols[written] = sym as u16;
                            written += 1;
                            hold = (bits0 >> lbits) | (ahead << (avail - lbits));
                            continue;
                        }
                        if sym == 256 {
                            break;
                        }
                        let extra = (l >> 8) & 255;
                        let len = sym - 254 + ((bits0 >> (lbits - extra)) & ((1 << extra) - 1));
                        let rest = bits0 >> lbits;
                        let d = self.dist[rest & dm] as usize;
                        let dbits = d & 255;
                        let de = (d >> 8) & 255;
                        let back = (d >> 16) + ((rest >> (dbits - de)) & ((1 << de) - 1));
                        bits.pos += dbits;
                        hold = (rest >> dbits) | (ahead << (avail - lbits - dbits));
                        if offset == 0 && back > written - WINDOW {
                            return None;
                        }
                        let from = written - back;
                        // At least 258 slots remain. Short non-repeating
                        // matches can copy one vector and commit just len.
                        if len <= 8 && len <= back {
                            self.symbols.copy_within(from..from + 8, written);
                        } else if len <= back {
                            self.symbols.copy_within(from..from + len, written);
                        } else {
                            for j in 0..len {
                                self.symbols[written + j] = self.symbols[from + j];
                            }
                        }
                        written += len;
                    }
                    if bits.pos > n * 8 {
                        return None;
                    }
                    checkpoints.push_back((written - WINDOW, offset + bits.pos / 8));
                    if header & 1 != 0 {
                        let trailer = bytes[..n].get(bits.pos.div_ceil(8)..)?.first_chunk::<4>()?;
                        return Some(Piece {
                            start: offset * 8 + first,
                            end: offset * 8 + bits.pos,
                            len: written - WINDOW,
                            trailer: Some(u32::from_be_bytes(*trailer)),
                            checkpoints,
                        });
                    }
                    if bits.pos >= STEP * 8 && (bits.peek()? & 0x1f06) == 0x1d04 {
                        // A compressed offset alone says nothing about available
                        // history (there may be empty blocks). Don't seed the
                        // next worker until all 32 KiB are real decoded bytes.
                        if offset == 0 && written - WINDOW < WINDOW {
                            return None;
                        }
                        return Some(Piece {
                            start: offset * 8 + first,
                            end: offset * 8 + bits.pos,
                            len: written - WINDOW,
                            trailer: None,
                            checkpoints,
                        });
                    }
                }
            }
        }

        struct Piece {
            start: usize,
            end: usize,
            len: usize,
            trailer: Option<u32>,
            checkpoints: VecDeque<(usize, usize)>,
        }

        // Independent Adler-32 contribution, starting with both sums zero.
        // 5552 bytes is the largest group safe for the running u32 sum.
        // Accumulate 32 columns in parallel, then weight their final sums.
        fn checksum(bytes: &[u8]) -> (u32, u32) {
            let (mut a, mut b) = (0u32, 0u32);
            for block in bytes.chunks(5552) {
                let (groups, tail) = block.as_chunks::<32>();
                let mut sum = [0u16; 32];
                let mut weighted = [0u32; 32];
                for group in groups {
                    for i in 0..32 {
                        weighted[i] += u32::from(sum[i]);
                        sum[i] += u16::from(group[i]);
                    }
                }
                b += a * (groups.len() as u32 * 32);
                for i in 0..32 {
                    b += weighted[i] * 32 + u32::from(sum[i]) * (32 - i as u32);
                    a += u32::from(sum[i]);
                }
                for &v in tail {
                    a += u32::from(v);
                    b += a;
                }
                a %= 65521;
                b %= 65521;
            }
            (a, b)
        }

        fn resolve(out: &mut [u8], symbols: &[u16], history: &[u8]) {
            let map: &[u8; 65536] = history.try_into().unwrap();
            for (d, &v) in out.iter_mut().zip(symbols) {
                *d = map[usize::from(v)];
            }
        }

        // All u16 indices are safe, with literals mapping to themselves.
        // The following WINDOW entries are supplied by the preceding job.
        fn alphabet() -> Vec<u8> {
            let mut dict = vec![0; 65536];
            for (i, byte) in dict[..256].iter_mut().enumerate() {
                *byte = i as u8;
            }
            dict
        }

        struct History {
            end: usize,
            window: Vec<u8>,
        }

        struct Job {
            offset: usize,
            before: mpsc::Receiver<History>,
            after: mpsc::Sender<History>,
            result: mpsc::Sender<Output>,
            buf: Vec<u8>,
        }

        struct Output {
            data: Vec<u8>,
            sum: (u32, u32),
            piece: Piece,
            spill: Option<(Vec<u16>, Vec<u8>)>,
        }

        impl Job {
            fn run(mut self, scratch: &mut Scratch, file: &PdfData, range: Range<usize>) -> Option<()> {
                let piece = scratch.expand(file, range, self.offset)?;
                if let Some((_, bytes)) = &mut scratch.small {
                    std::mem::swap(bytes, &mut self.buf);
                }
                let symbols = &scratch.symbols[WINDOW..WINDOW + piece.len];
                // Only the last window is serial. Pass it down the chain
                // before resolving the rest of this job and its checksum.
                let History { end, window } = self.before.recv().ok()?;
                if end != piece.start {
                    return None;
                }
                self.buf.resize(piece.len, 0);
                let split = piece.len.saturating_sub(WINDOW);
                resolve(&mut self.buf[split..], &symbols[split..], &window);
                if piece.trailer.is_none() {
                    let mut next = std::mem::take(&mut scratch.window);
                    let count = piece.len.min(WINDOW);
                    next[256..256 + WINDOW - count].copy_from_slice(&window[256 + count..256 + WINDOW]);
                    next[256 + WINDOW - count..256 + WINDOW].copy_from_slice(&self.buf[split..]);
                    self.after
                        .send(History {
                            end: piece.end,
                            window: next,
                        })
                        .ok()?;
                }
                resolve(&mut self.buf[..split], &symbols[..split], &window);
                scratch.window = window;
                let sum = checksum(&self.buf);
                let spill = scratch
                    .small
                    .take()
                    .map(|(small, bytes)| (std::mem::replace(&mut scratch.symbols, small), bytes));
                let _ = self.result.send(Output {
                    data: self.buf,
                    sum,
                    piece,
                    spill,
                });
                Some(())
            }
        }

        // A fixed number of in-flight pieces, each with a one-shot result.
        // Jobs enter the shared queue in order, so a job can only wait on
        // one already running. Failure drops its window sender, waking its
        // successor; dropping the pool closes the queue and joins every worker.
        pub(super) struct Pool {
            pub(super) check: std::rc::Rc<dyn Fn()>,
            workers: Vec<thread::JoinHandle<()>>,
            spare: Overflow,
            jobs: Option<mpsc::Sender<Job>>,
            pending: VecDeque<mpsc::Receiver<Output>>,
            history: Option<mpsc::Receiver<History>>,
            next: usize,
            length: usize,
            current: Option<Output>,
            used: usize,
            a: u32,
            b: u32,
            consumed: usize,
        }

        impl Drop for Pool {
            fn drop(&mut self) {
                self.jobs.take();
                self.pending.clear();
                self.history.take();
                for worker in self.workers.drain(..) {
                    let _ = worker.join();
                }
            }
        }

        impl Pool {
            pub(super) fn new(file: &PdfData, range: Range<usize>) -> Option<Self> {
                if range.len() < STEP * 4 || file.as_ref()[range.start] != 0x78 {
                    return None;
                }
                let check = CHECK.with_borrow(Clone::clone)?;
                let threads = thread::available_parallelism()
                    .ok()?
                    .get()
                    .saturating_sub(1)
                    .min(8);
                if threads < 2
                    || range.len() < STEP * threads * 2
                    || range.len().checked_mul(8).is_none()
                {
                    return None;
                }
                let (jobs, queue) = mpsc::channel::<Job>();
                let queue = Arc::new(Mutex::new(queue));
                let (start, history) = mpsc::channel();
                start
                    .send(History {
                        end: 16,
                        window: alphabet(),
                    })
                    .ok()?;
                let spare: Overflow = Arc::new(Mutex::new(
                    (0..2)
                        .map(|_| (vec![0; WINDOW + MAX + 258], Vec::with_capacity(MAX + 258)))
                        .collect(),
                ));
                let mut pool = Self {
                    check,
                    spare: spare.clone(),
                    workers: Vec::new(),
                    jobs: Some(jobs),
                    pending: VecDeque::new(),
                    history: Some(history),
                    next: 0,
                    length: range.len(),
                    current: None,
                    used: 0,
                    a: 1,
                    b: 0,
                    consumed: 2,
                };

                for _ in 0..threads {
                    let spare = spare.clone();
                    let queue = queue.clone();
                    let file = file.clone();
                    let range = range.clone();
                    pool.workers.push(
                        thread::Builder::new()
                            .spawn(move || {
                                let mut scratch = Scratch::new(spare);
                                loop {
                                    let Ok(job) = queue.lock().unwrap().recv() else {
                                        break;
                                    };
                                    if job.run(&mut scratch, &file, range.clone()).is_none() {
                                        break;
                                    }
                                }
                            })
                            .ok()?,
                    );
                }
                for _ in 0..threads + 2 {
                    pool.schedule(Vec::with_capacity(USUAL))?;
                }
                Some(pool)
            }

            fn schedule(&mut self, buf: Vec<u8>) -> Option<()> {
                if self.next >= self.length {
                    return Some(());
                }
                let (tx, rx) = mpsc::channel();
                let (result, ready) = mpsc::channel();
                if self.jobs
                    .as_ref()?
                    .send(Job {
                        offset: self.next,
                        before: self.history.replace(rx)?,
                        after: tx,
                        result,
                        buf,
                    })
                    .is_err()
                {
                    // The final block can precede trailing bytes. Workers
                    // beyond it have already exited; still drain ready results.
                    self.next = self.length;
                    return Some(());
                }
                self.pending.push_back(ready);
                self.next += STEP;
                Some(())
            }

            fn advance(&mut self) -> Option<()> {
                if let Some(output) = self.current.take() {
                    if output.piece.trailer.is_some() {
                        return None;
                    }
                    let buf = if let Some((large, small)) = output.spill {
                        self.spare.lock().ok()?.push((large, output.data));
                        small
                    } else {
                        output.data
                    };
                    self.schedule(buf)?;
                }
                let output = self.pending.pop_front()?.recv().ok()?;
                self.b = (self.b + self.a * (output.data.len() % 65521) as u32 + output.sum.1) % 65521;
                self.a = (self.a + output.sum.0) % 65521;
                if let Some(trailer) = output.piece.trailer
                    && trailer != (self.b << 16 | self.a)
                {
                    return None;
                }
                self.used = 0;
                self.current = Some(output);
                Some(())
            }

            pub(super) fn read(&mut self, mut out: &mut [u8]) -> Option<usize> {
                while !out.is_empty() {
                    if self
                        .current
                        .as_ref()
                        .is_none_or(|c| c.data.len() == self.used)
                    {
                        self.advance()?;
                    }
                    let current = self.current.as_mut()?;
                    let n = out.len().min(current.data.len() - self.used);
                    out[..n].copy_from_slice(&current.data[self.used..self.used + n]);
                    self.used += n;
                    out = &mut out[n..];
                    // Consume each boundary once, even for one-byte rows
                    // following a long sequence of empty blocks.
                    while let Some(&(end, pos)) = current.piece.checkpoints.front() {
                        if end >= self.used {
                            break;
                        }
                        self.consumed = pos;
                        current.piece.checkpoints.pop_front();
                    }
                }
                Some(self.consumed)
            }
        }
    }

    /// A replayable row source. A shading outlives its stream dictionary; retain
    /// the file and byte range rather than copying the (possibly very large) stream.
    #[cfg(feature = "unsafe")]
    #[derive(Debug)]
    pub struct FlateRows {
        file: crate::PdfData,
        range: core::ops::Range<usize>,
        stride: usize,
        predictor: Option<(BytesPerPixel, bool)>,
    }

    #[cfg(feature = "unsafe")]
    impl FlateRows {
        pub(crate) fn new(
            file: crate::PdfData,
            range: core::ops::Range<usize>,
            params: &Dict<'_>,
            stride: usize,
        ) -> Option<Self> {
            // Raw DEFLATE and damaged streams need the ordinary decoder's fallbacks.
            let &[cmf, flg] = file.as_ref().get(range.clone())?.first_chunk::<2>()?;
            if cmf & 15 != 8 || cmf >> 4 > 7 || flg & 32 != 0 || !u16::from_be_bytes([cmf, flg]).is_multiple_of(31) {
                return None;
            }
            if stride == 0 || stride > crate::max_decoded_len() || stride > range.len().saturating_mul(258 * 4) {
                return None;
            }
            let p = PredictorParams::from_params(params);
            let predictor = match p.predictor {
                1 => None,
                2 if p.bits_per_component == 8 => Some(false),
                10..=15 if matches!(p.bits_per_component, 1 | 2 | 4 | 8 | 16) => Some(true),
                _ => return None,
            };
            let predictor = if let Some(png) = predictor {
                if p.row_length_in_bytes()? != stride {
                    return None;
                }
                Some((BytesPerPixel::from_row_len(stride, p.bits_per_pixel().div_ceil(8))?, png))
            } else {
                None
            };
            Some(Self { file, range, stride, predictor })
        }

        /// Reject impossible dimensions before planning a reduction. A DEFLATE
        /// length/distance pair emits at most 258 bytes for at least two bits.
        pub fn fits_image(&self, width: u32, height: u32) -> bool {
            let bytes = (self.stride as u64).saturating_mul(u64::from(height));
            let input = self.range.len() as u64;
            if bytes > crate::max_decoded_len() as u64 {
                return self.row_cost(width).saturating_mul(u64::from(height)) <= input;
            }
            bytes <= input.saturating_mul(258 * 4)
        }

        fn row_cost(&self, width: u32) -> u64 {
            u64::from(width).max(self.stride.div_ceil(3) as u64)
        }

        /// Allow bounded speculative inflation during a synchronous image
        /// reduction. Opt in only on the rendering thread; nested scopes and
        /// cancellation restore the previous setting even on unwind.
        pub fn parallel_reduction<T>(_check: impl Fn() + 'static, run: impl FnOnce() -> T) -> T {
            #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
            let _reset = {
                struct Reset(Option<std::rc::Rc<dyn Fn()>>);
                impl Drop for Reset {
                    fn drop(&mut self) {
                        parallel::CHECK.replace(self.0.take());
                    }
                }
                Reset(parallel::CHECK.replace(Some(std::rc::Rc::new(_check))))
            };
            run()
        }

        /// Begin decoding at the first row.
        pub fn reader(&self) -> FlateReader<'_> {
            FlateReader {
                source: self,
                decoder: flate2::bufread::ZlibDecoder::new(self.file.reader(self.range.clone())),
                #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
                parallel: if self.predictor.is_none() {
                    parallel::Pool::new(&self.file, self.range.clone())
                } else {
                    None
                },
                #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
                emitted: 0,
                previous: Vec::new(),
                limit: crate::max_decoded_len() as u64,
            }
        }
    }

    /// A forward-only Flate decoder retaining at most one predictor row.
    #[cfg(feature = "unsafe")]
    pub struct FlateReader<'a> {
        source: &'a FlateRows,
        decoder: flate2::bufread::ZlibDecoder<Box<dyn std::io::BufRead + 'a>>,
        #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
        parallel: Option<parallel::Pool>,
        #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
        emitted: u64,
        previous: Vec<u8>,
        limit: u64,
    }

    #[cfg(feature = "unsafe")]
    impl FlateReader<'_> {
        /// Read one complete row within the usual stream limit.
        /// `false` is the end of the rows or the budget. On a format error,
        /// the caller can retry with the ordinary decoder's recovery paths.
        pub fn read_row(&mut self, row: &mut [u8]) -> std::io::Result<bool> {
            match self.read(row, 0) {
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
                result => result,
            }
        }

        /// For immediate reduction only: past the ordinary stream budget allow
        /// one RGB pixel per *consumed* input byte. Thus a large file can be
        /// reduced in strips but neither dimensions nor trailing padding give
        /// a small compressed bomb unbounded work. Never retain these pixels.
        pub fn read_image_row(&mut self, row: &mut [u8], width: u32) -> Option<()> {
            self.read(row, self.source.row_cost(width)).ok()?.then_some(())
        }

        fn read(&mut self, row: &mut [u8], width: u64) -> std::io::Result<bool> {
            use std::io::Read;
            let stride = self.source.stride;
            if row.len() != stride {
                return Ok(false);
            }
            #[cfg(all(target_pointer_width = "64", not(target_arch = "wasm32")))]
            if let Some(pool) = self.parallel.as_mut() {
                let end = self.emitted.saturating_add(stride as u64);
                let cost = (end / stride as u64).saturating_mul(width);
                if end > self.limit && (width == 0 || cost > self.source.range.len() as u64) {
                    return Ok(false);
                }
                // Only complete blocks count towards the expansion allowance.
                // If that lower bound is inconclusive, or a seam fails to
                // validate, replay through the usual decoder at this row.
                if let Some(consumed) = pool.read(row)
                    && (end <= self.limit || cost <= consumed as u64)
                {
                    self.emitted = end;
                    return Ok(true);
                }
                let check = pool.check.clone();
                self.parallel = None;
                // Replay can span gigabytes. Reuse the caller's row, checking
                // for cancellation at least as often as normal reduction.
                let mut remaining = self.emitted;
                while remaining != 0 {
                    check();
                    let n = remaining.min(stride as u64).min(64 * 1024) as usize;
                    self.decoder.read_exact(&mut row[..n])?;
                    remaining -= n as u64;
                }
            }
            let png = matches!(self.source.predictor, Some((_, true)));
            let bytes = stride as u64 + u64::from(png);
            let end = self.decoder.total_out().saturating_add(bytes);
            if end > self.limit {
                let rows = end / bytes;
                if width == 0 || rows.saturating_mul(width) > self.source.range.len() as u64 {
                    return Ok(false);
                }
            }
            let mut tag = [1]; // TIFF horizontal differencing is PNG Sub for 8-bit components.
            if png {
                self.decoder.read_exact(&mut tag)?;
            }
            self.decoder.read_exact(row)?;
            if end > self.limit && (end / bytes) * width > self.decoder.total_in() {
                return Ok(false);
            }
            if let Some((bpp, _)) = self.source.predictor {
                if let Some(filter) = RowFilter::from_u8(tag[0]) {
                    png::unfilter(filter, bpp, &self.previous, row);
                }
                if png {
                    self.previous.clear();
                    self.previous.extend_from_slice(row);
                }
            }
            Ok(true)
        }
    }

    /// Ported from <https://github.com/mozilla/pdf.js/blob/master/src/core/flate_stream.js>
    /// TODO: Rewrite this in idiomatic Rust.
    mod fallback {
        use alloc::vec;
        use alloc::vec::Vec;

        pub(crate) fn decode(data: &[u8]) -> Option<Vec<u8>> {
            flate_decode(data)
        }

        fn flate_decode(data: &[u8]) -> Option<Vec<u8>> {
            if data.len() >= 2 {
                let cmf = data[0];
                let flg = data[1];

                if (cmf & 0x0f) == 0x08
                    && ((cmf as u16) << 8 | flg as u16).is_multiple_of(31)
                    && (flg & 0x20) == 0
                {
                    let mut stream = FlateStream::new(&data[2..]);
                    return stream.decode();
                }
            }

            let mut stream = FlateStream::new(data);
            stream.decode()
        }

        struct FlateStream<'a> {
            data: &'a [u8],
            pos: usize,
            code_buf: u32,
            code_size: u8,
            output: Vec<u8>,
            eof: bool,
        }

        impl<'a> FlateStream<'a> {
            fn new(data: &'a [u8]) -> Self {
                FlateStream {
                    data,
                    pos: 0,
                    code_buf: 0,
                    code_size: 0,
                    output: Vec::new(),
                    eof: false,
                }
            }

            fn decode(&mut self) -> Option<Vec<u8>> {
                let max = crate::max_decoded_len();
                // Patched: stop at the decode limit.
                while !self.eof && self.pos < self.data.len() && self.output.len() < max {
                    self.read_block();
                }
                self.output.truncate(max);

                Some(core::mem::take(&mut self.output))
            }

            fn get_byte(&mut self) -> Option<u8> {
                if self.pos >= self.data.len() {
                    None
                } else {
                    let byte = self.data[self.pos];
                    self.pos += 1;
                    Some(byte)
                }
            }

            fn peek_byte(&self) -> Option<u8> {
                if self.pos >= self.data.len() {
                    None
                } else {
                    Some(self.data[self.pos])
                }
            }

            fn get_bytes(&mut self, n: usize) -> Vec<u8> {
                let end = (self.pos + n).min(self.data.len());
                let bytes = self.data[self.pos..end].to_vec();
                self.pos = end;
                bytes
            }

            fn get_bits(&mut self, bits: u8) -> Option<u32> {
                while self.code_size < bits {
                    let b = self.get_byte()?;
                    self.code_buf |= (b as u32) << self.code_size;
                    self.code_size += 8;
                }

                let result = self.code_buf & ((1 << bits) - 1);
                self.code_buf >>= bits;
                self.code_size -= bits;

                Some(result)
            }

            fn get_code(&mut self, table: &HuffmanTable) -> Option<u16> {
                let codes = &table.codes;
                let max_len = table.max_len;

                while self.code_size < max_len {
                    if let Some(b) = self.get_byte() {
                        self.code_buf |= (b as u32) << self.code_size;
                        self.code_size += 8;
                    } else {
                        // Premature end of stream
                        break;
                    }
                }

                let code = codes.get((self.code_buf & ((1 << max_len) - 1)) as usize)?;
                let code_len = (code >> 16) as u8;
                let code_val = code & 0xffff;

                if code_len < 1 || self.code_size < code_len {
                    return None;
                }

                self.code_buf >>= code_len;
                self.code_size -= code_len;

                Some(code_val as u16)
            }

            fn read_block(&mut self) {
                // Read block header
                let hdr = match self.get_bits(3) {
                    Some(h) => h,
                    None => {
                        self.eof = true;
                        return;
                    }
                };

                if (hdr & 1) != 0 {
                    self.eof = true;
                }

                let hdr = hdr >> 1;

                match hdr {
                    0 => self.read_uncompressed_block(),
                    1 => self.read_compressed_block(true),
                    2 => self.read_compressed_block(false),
                    _ => {
                        self.eof = true;
                    }
                }
            }

            fn read_uncompressed_block(&mut self) {
                // Skip any remaining bits in current byte
                self.code_buf = 0;
                self.code_size = 0;

                let len_low = match self.get_byte() {
                    Some(b) => b as u16,
                    None => {
                        self.eof = true;
                        return;
                    }
                };

                let len_high = match self.get_byte() {
                    Some(b) => b as u16,
                    None => {
                        self.eof = true;
                        return;
                    }
                };

                let block_len = len_low | (len_high << 8);

                let nlen_low = match self.get_byte() {
                    Some(b) => b as u16,
                    None => {
                        self.eof = true;
                        return;
                    }
                };

                let nlen_high = match self.get_byte() {
                    Some(b) => b as u16,
                    None => {
                        self.eof = true;
                        return;
                    }
                };

                let check = nlen_low | (nlen_high << 8);

                if check != !block_len && (block_len != 0 || check != 0) {
                    // Ignoring error for bad "empty" block
                }

                if block_len == 0 {
                    if self.peek_byte().is_none() {
                        self.eof = true;
                    }
                } else {
                    let block = self.get_bytes(block_len as usize);
                    self.output.extend_from_slice(&block);
                    if block.len() < block_len as usize {
                        self.eof = true;
                    }
                }
            }

            fn read_compressed_block(&mut self, fixed: bool) {
                let (lit_code_table, dist_code_table) = if fixed {
                    (get_fixed_lit_table(), get_fixed_dist_table())
                } else {
                    match self.read_dynamic_tables() {
                        Some(tables) => tables,
                        None => {
                            self.eof = true;
                            return;
                        }
                    }
                };

                loop {
                    let code1 = match self.get_code(&lit_code_table) {
                        Some(c) => c,
                        None => {
                            self.eof = true;
                            return;
                        }
                    };

                    if code1 < 256 {
                        self.output.push(code1 as u8);
                    } else if code1 == 256 {
                        return;
                    } else {
                        let code1 = code1 - 257;
                        let length_info = LENGTH_DECODE.get(code1 as usize).copied().unwrap_or(0);
                        let extra_bits = (length_info >> 16) as u8;
                        let mut length = (length_info & 0xffff) as usize;

                        if extra_bits > 0 {
                            if let Some(extra) = self.get_bits(extra_bits) {
                                length += extra as usize;
                            } else {
                                self.eof = true;
                                return;
                            }
                        }

                        let dist_code = match self.get_code(&dist_code_table) {
                            Some(c) => c,
                            None => {
                                self.eof = true;
                                return;
                            }
                        };

                        let dist_info = match DIST_DECODE.get(dist_code as usize) {
                            Some(&info) => info,
                            None => {
                                self.eof = true;
                                return;
                            }
                        };

                        let extra_bits = (dist_info >> 16) as u8;
                        let mut distance = (dist_info & 0xffff) as usize;

                        if extra_bits > 0 {
                            if let Some(extra) = self.get_bits(extra_bits) {
                                distance += extra as usize;
                            } else {
                                self.eof = true;
                                return;
                            }
                        }

                        // Copy from previous output
                        let start = self.output.len().wrapping_sub(distance);
                        for _ in 0..length {
                            if start < self.output.len() {
                                let byte = self.output[self.output.len() - distance];
                                self.output.push(byte);
                            }
                        }
                    }
                }
            }

            fn read_dynamic_tables(&mut self) -> Option<(HuffmanTable, HuffmanTable)> {
                let num_lit_codes = self.get_bits(5)? as usize + 257;
                let num_dist_codes = self.get_bits(5)? as usize + 1;
                let num_code_len_codes = self.get_bits(4)? as usize + 4;

                // Build code length code table
                let mut code_len_code_lengths = vec![0_u8; 19];
                for i in 0..num_code_len_codes {
                    code_len_code_lengths[CODE_LEN_CODE_MAP[i] as usize] = self.get_bits(3)? as u8;
                }

                let code_len_table = generate_huffman_table(&code_len_code_lengths);

                // Read code lengths
                let total_codes = num_lit_codes + num_dist_codes;
                let mut code_lengths = vec![0_u8; total_codes];
                let mut i = 0;

                while i < total_codes {
                    let code = self.get_code(&code_len_table)?;

                    match code {
                        0..=15 => {
                            code_lengths[i] = code as u8;
                            i += 1;
                        }
                        16 => {
                            // Repeat previous
                            let repeat_count = self.get_bits(2)? as usize + 3;
                            let prev = if i > 0 { code_lengths[i - 1] } else { 0 };
                            for _ in 0..repeat_count {
                                if i < total_codes {
                                    code_lengths[i] = prev;
                                    i += 1;
                                }
                            }
                        }
                        17 => {
                            // Repeat zero 3-10 times
                            let repeat_count = self.get_bits(3)? as usize + 3;
                            for _ in 0..repeat_count {
                                if i < total_codes {
                                    code_lengths[i] = 0;
                                    i += 1;
                                }
                            }
                        }
                        18 => {
                            // Repeat zero 11-138 times
                            let repeat_count = self.get_bits(7)? as usize + 11;
                            for _ in 0..repeat_count {
                                if i < total_codes {
                                    code_lengths[i] = 0;
                                    i += 1;
                                }
                            }
                        }
                        _ => return None,
                    }
                }

                let lit_table = generate_huffman_table(&code_lengths[..num_lit_codes]);
                let dist_table = generate_huffman_table(&code_lengths[num_lit_codes..]);

                Some((lit_table, dist_table))
            }
        }

        struct HuffmanTable {
            codes: Vec<u32>,
            max_len: u8,
        }

        fn generate_huffman_table(lengths: &[u8]) -> HuffmanTable {
            let _n = lengths.len();

            // Find max code length
            let max_len = lengths.iter().cloned().max().unwrap_or(0);

            if max_len == 0 {
                return HuffmanTable {
                    codes: vec![0; 1],
                    max_len: 1,
                };
            }

            // Build the table
            let size = 1 << max_len;
            let mut codes = vec![0_u32; size];

            let mut code = 0_u32;
            for len in 1..=max_len {
                for (val, &length) in lengths.iter().enumerate() {
                    if length == len {
                        // Bit-reverse the code
                        let mut code2 = 0_u32;
                        let mut t = code;
                        for _ in 0..len {
                            code2 = (code2 << 1) | (t & 1);
                            t >>= 1;
                        }

                        // Fill the table entries
                        let skip = 1 << len;
                        let mut i = code2 as usize;
                        while i < size {
                            codes[i] = ((len as u32) << 16) | (val as u32);
                            i += skip;
                        }
                        code += 1;
                    }
                }
                code <<= 1;
            }

            HuffmanTable { codes, max_len }
        }

        fn get_fixed_lit_table() -> HuffmanTable {
            HuffmanTable {
                codes: FIXED_LIT_CODE_TAB.to_vec(),
                max_len: 9,
            }
        }

        fn get_fixed_dist_table() -> HuffmanTable {
            HuffmanTable {
                codes: FIXED_DIST_CODE_TAB.to_vec(),
                max_len: 5,
            }
        }

        const CODE_LEN_CODE_MAP: [u8; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];

        const LENGTH_DECODE: [u32; 29] = [
            0x00003, 0x00004, 0x00005, 0x00006, 0x00007, 0x00008, 0x00009, 0x0000a, 0x1000b,
            0x1000d, 0x1000f, 0x10011, 0x20013, 0x20017, 0x2001b, 0x2001f, 0x30023, 0x3002b,
            0x30033, 0x3003b, 0x40043, 0x40053, 0x40063, 0x40073, 0x50083, 0x500a3, 0x500c3,
            0x500e3, 0x00102,
        ];

        const DIST_DECODE: [u32; 30] = [
            0x00001, 0x00002, 0x00003, 0x00004, 0x10005, 0x10007, 0x20009, 0x2000d, 0x30011,
            0x30019, 0x40021, 0x40031, 0x50041, 0x50061, 0x60081, 0x600c1, 0x70101, 0x70181,
            0x80201, 0x80301, 0x90401, 0x90601, 0xa0801, 0xa0c01, 0xb1001, 0xb1801, 0xc2001,
            0xc3001, 0xd4001, 0xd6001,
        ];

        const FIXED_LIT_CODE_TAB: [u32; 512] = [
            0x70100, 0x80050, 0x80010, 0x80118, 0x70110, 0x80070, 0x80030, 0x900c0, 0x70108,
            0x80060, 0x80020, 0x900a0, 0x80000, 0x80080, 0x80040, 0x900e0, 0x70104, 0x80058,
            0x80018, 0x90090, 0x70114, 0x80078, 0x80038, 0x900d0, 0x7010c, 0x80068, 0x80028,
            0x900b0, 0x80008, 0x80088, 0x80048, 0x900f0, 0x70102, 0x80054, 0x80014, 0x8011c,
            0x70112, 0x80074, 0x80034, 0x900c8, 0x7010a, 0x80064, 0x80024, 0x900a8, 0x80004,
            0x80084, 0x80044, 0x900e8, 0x70106, 0x8005c, 0x8001c, 0x90098, 0x70116, 0x8007c,
            0x8003c, 0x900d8, 0x7010e, 0x8006c, 0x8002c, 0x900b8, 0x8000c, 0x8008c, 0x8004c,
            0x900f8, 0x70101, 0x80052, 0x80012, 0x8011a, 0x70111, 0x80072, 0x80032, 0x900c4,
            0x70109, 0x80062, 0x80022, 0x900a4, 0x80002, 0x80082, 0x80042, 0x900e4, 0x70105,
            0x8005a, 0x8001a, 0x90094, 0x70115, 0x8007a, 0x8003a, 0x900d4, 0x7010d, 0x8006a,
            0x8002a, 0x900b4, 0x8000a, 0x8008a, 0x8004a, 0x900f4, 0x70103, 0x80056, 0x80016,
            0x8011e, 0x70113, 0x80076, 0x80036, 0x900cc, 0x7010b, 0x80066, 0x80026, 0x900ac,
            0x80006, 0x80086, 0x80046, 0x900ec, 0x70107, 0x8005e, 0x8001e, 0x9009c, 0x70117,
            0x8007e, 0x8003e, 0x900dc, 0x7010f, 0x8006e, 0x8002e, 0x900bc, 0x8000e, 0x8008e,
            0x8004e, 0x900fc, 0x70100, 0x80051, 0x80011, 0x80119, 0x70110, 0x80071, 0x80031,
            0x900c2, 0x70108, 0x80061, 0x80021, 0x900a2, 0x80001, 0x80081, 0x80041, 0x900e2,
            0x70104, 0x80059, 0x80019, 0x90092, 0x70114, 0x80079, 0x80039, 0x900d2, 0x7010c,
            0x80069, 0x80029, 0x900b2, 0x80009, 0x80089, 0x80049, 0x900f2, 0x70102, 0x80055,
            0x80015, 0x8011d, 0x70112, 0x80075, 0x80035, 0x900ca, 0x7010a, 0x80065, 0x80025,
            0x900aa, 0x80005, 0x80085, 0x80045, 0x900ea, 0x70106, 0x8005d, 0x8001d, 0x9009a,
            0x70116, 0x8007d, 0x8003d, 0x900da, 0x7010e, 0x8006d, 0x8002d, 0x900ba, 0x8000d,
            0x8008d, 0x8004d, 0x900fa, 0x70101, 0x80053, 0x80013, 0x8011b, 0x70111, 0x80073,
            0x80033, 0x900c6, 0x70109, 0x80063, 0x80023, 0x900a6, 0x80003, 0x80083, 0x80043,
            0x900e6, 0x70105, 0x8005b, 0x8001b, 0x90096, 0x70115, 0x8007b, 0x8003b, 0x900d6,
            0x7010d, 0x8006b, 0x8002b, 0x900b6, 0x8000b, 0x8008b, 0x8004b, 0x900f6, 0x70103,
            0x80057, 0x80017, 0x8011f, 0x70113, 0x80077, 0x80037, 0x900ce, 0x7010b, 0x80067,
            0x80027, 0x900ae, 0x80007, 0x80087, 0x80047, 0x900ee, 0x70107, 0x8005f, 0x8001f,
            0x9009e, 0x70117, 0x8007f, 0x8003f, 0x900de, 0x7010f, 0x8006f, 0x8002f, 0x900be,
            0x8000f, 0x8008f, 0x8004f, 0x900fe, 0x70100, 0x80050, 0x80010, 0x80118, 0x70110,
            0x80070, 0x80030, 0x900c1, 0x70108, 0x80060, 0x80020, 0x900a1, 0x80000, 0x80080,
            0x80040, 0x900e1, 0x70104, 0x80058, 0x80018, 0x90091, 0x70114, 0x80078, 0x80038,
            0x900d1, 0x7010c, 0x80068, 0x80028, 0x900b1, 0x80008, 0x80088, 0x80048, 0x900f1,
            0x70102, 0x80054, 0x80014, 0x8011c, 0x70112, 0x80074, 0x80034, 0x900c9, 0x7010a,
            0x80064, 0x80024, 0x900a9, 0x80004, 0x80084, 0x80044, 0x900e9, 0x70106, 0x8005c,
            0x8001c, 0x90099, 0x70116, 0x8007c, 0x8003c, 0x900d9, 0x7010e, 0x8006c, 0x8002c,
            0x900b9, 0x8000c, 0x8008c, 0x8004c, 0x900f9, 0x70101, 0x80052, 0x80012, 0x8011a,
            0x70111, 0x80072, 0x80032, 0x900c5, 0x70109, 0x80062, 0x80022, 0x900a5, 0x80002,
            0x80082, 0x80042, 0x900e5, 0x70105, 0x8005a, 0x8001a, 0x90095, 0x70115, 0x8007a,
            0x8003a, 0x900d5, 0x7010d, 0x8006a, 0x8002a, 0x900b5, 0x8000a, 0x8008a, 0x8004a,
            0x900f5, 0x70103, 0x80056, 0x80016, 0x8011e, 0x70113, 0x80076, 0x80036, 0x900cd,
            0x7010b, 0x80066, 0x80026, 0x900ad, 0x80006, 0x80086, 0x80046, 0x900ed, 0x70107,
            0x8005e, 0x8001e, 0x9009d, 0x70117, 0x8007e, 0x8003e, 0x900dd, 0x7010f, 0x8006e,
            0x8002e, 0x900bd, 0x8000e, 0x8008e, 0x8004e, 0x900fd, 0x70100, 0x80051, 0x80011,
            0x80119, 0x70110, 0x80071, 0x80031, 0x900c3, 0x70108, 0x80061, 0x80021, 0x900a3,
            0x80001, 0x80081, 0x80041, 0x900e3, 0x70104, 0x80059, 0x80019, 0x90093, 0x70114,
            0x80079, 0x80039, 0x900d3, 0x7010c, 0x80069, 0x80029, 0x900b3, 0x80009, 0x80089,
            0x80049, 0x900f3, 0x70102, 0x80055, 0x80015, 0x8011d, 0x70112, 0x80075, 0x80035,
            0x900cb, 0x7010a, 0x80065, 0x80025, 0x900ab, 0x80005, 0x80085, 0x80045, 0x900eb,
            0x70106, 0x8005d, 0x8001d, 0x9009b, 0x70116, 0x8007d, 0x8003d, 0x900db, 0x7010e,
            0x8006d, 0x8002d, 0x900bb, 0x8000d, 0x8008d, 0x8004d, 0x900fb, 0x70101, 0x80053,
            0x80013, 0x8011b, 0x70111, 0x80073, 0x80033, 0x900c7, 0x70109, 0x80063, 0x80023,
            0x900a7, 0x80003, 0x80083, 0x80043, 0x900e7, 0x70105, 0x8005b, 0x8001b, 0x90097,
            0x70115, 0x8007b, 0x8003b, 0x900d7, 0x7010d, 0x8006b, 0x8002b, 0x900b7, 0x8000b,
            0x8008b, 0x8004b, 0x900f7, 0x70103, 0x80057, 0x80017, 0x8011f, 0x70113, 0x80077,
            0x80037, 0x900cf, 0x7010b, 0x80067, 0x80027, 0x900af, 0x80007, 0x80087, 0x80047,
            0x900ef, 0x70107, 0x8005f, 0x8001f, 0x9009f, 0x70117, 0x8007f, 0x8003f, 0x900df,
            0x7010f, 0x8006f, 0x8002f, 0x900bf, 0x8000f, 0x8008f, 0x8004f, 0x900ff,
        ];

        const FIXED_DIST_CODE_TAB: [u32; 32] = [
            0x50000, 0x50010, 0x50008, 0x50018, 0x50004, 0x50014, 0x5000c, 0x5001c, 0x50002,
            0x50012, 0x5000a, 0x5001a, 0x50006, 0x50016, 0x5000e, 0x00000, 0x50001, 0x50011,
            0x50009, 0x50019, 0x50005, 0x50015, 0x5000d, 0x5001d, 0x50003, 0x50013, 0x5000b,
            0x5001b, 0x50007, 0x50017, 0x5000f, 0x00000,
        ];
    }
}

pub(crate) mod lzw {
    use crate::bit_reader::BitReader;
    use crate::filter::lzw_flate::{PredictorParams, apply_predictor};
    use crate::object::Dict;
    use alloc::vec;
    use alloc::vec::Vec;

    /// Decode a LZW-encoded stream.
    pub(crate) fn decode(data: &[u8], params: &Dict<'_>) -> Option<Vec<u8>> {
        let params = PredictorParams::from_params(params);

        let decoded = decode_impl(data, params.early_change)?;

        apply_predictor(decoded, &params)
    }

    const CLEAR_TABLE: usize = 256;
    const EOD: usize = 257;
    const MAX_ENTRIES: usize = 4096;
    const INITIAL_SIZE: u16 = 258;

    fn decode_impl(data: &[u8], early_change: bool) -> Option<Vec<u8>> {
        let mut table = Table::new(early_change);
        let mut bit_size = table.code_length();
        let mut reader = BitReader::new(data);
        let mut decoded = vec![];
        let mut prev = None;
        let max = crate::max_decoded_len();

        loop {
            // Patched: stop at the decode limit.
            if decoded.len() >= max {
                decoded.truncate(max);
                return Some(decoded);
            }
            let next = match reader.read(bit_size) {
                Some(code) => code as usize,
                None => {
                    return Some(decoded);
                }
            };

            match next {
                CLEAR_TABLE => {
                    table.clear();
                    prev = None;
                    bit_size = table.code_length();
                }
                EOD => return Some(decoded),
                new => {
                    if new > table.size() {
                        return None;
                    }

                    if new < table.size() {
                        let entry = table.get(new)?;
                        let first_byte = entry[0];
                        decoded.extend_from_slice(entry);

                        if let Some(prev_code) = prev {
                            table.register(prev_code, first_byte);
                        }
                    } else if new == table.size() && prev.is_some() {
                        let prev_code = prev.unwrap();
                        let prev_entry = table.get(prev_code)?;
                        let first_byte = prev_entry[0];

                        let new_entry = table.register(prev_code, first_byte)?;
                        decoded.extend_from_slice(new_entry);
                    } else {
                        return None;
                    }

                    bit_size = table.code_length();
                    prev = Some(new);
                }
            }
        }
    }

    struct Table {
        early_change: bool,
        entries: Vec<Option<Vec<u8>>>,
    }

    impl Table {
        fn new(early_change: bool) -> Self {
            let mut entries: Vec<_> = (0..=255).map(|b| Some(vec![b])).collect();

            // Clear table and EOD don't have any data.
            entries.push(None); // 256 = CLEAR_TABLE
            entries.push(None); // 257 = EOD

            Self {
                early_change,
                entries,
            }
        }

        fn push(&mut self, entry: Vec<u8>) -> Option<&[u8]> {
            if self.entries.len() >= MAX_ENTRIES {
                None
            } else {
                self.entries.push(Some(entry));
                self.entries.last()?.as_ref().map(|v| &**v)
            }
        }

        fn register(&mut self, prev: usize, new_byte: u8) -> Option<&[u8]> {
            let prev_entry = self.get(prev)?;

            let mut new_entry = Vec::with_capacity(prev_entry.len() + 1);
            new_entry.extend(prev_entry);
            new_entry.push(new_byte);
            self.push(new_entry)
        }

        fn get(&self, index: usize) -> Option<&[u8]> {
            self.entries.get(index)?.as_ref().map(|v| &**v)
        }

        fn clear(&mut self) {
            self.entries.truncate(INITIAL_SIZE as usize);
        }

        fn size(&self) -> usize {
            self.entries.len()
        }

        fn code_length(&self) -> u8 {
            const TEN: usize = 512;
            const ELEVEN: usize = 1024;
            const TWELVE: usize = 2048;

            let adjusted = self.entries.len() + (if self.early_change { 1 } else { 0 });

            if adjusted >= TWELVE {
                12
            } else if adjusted >= ELEVEN {
                11
            } else if adjusted >= TEN {
                10
            } else {
                9
            }
        }
    }
}

struct PredictorParams {
    predictor: u8,
    colors: u8,
    bits_per_component: u8,
    columns: usize,
    early_change: bool,
}

impl PredictorParams {
    // Patched: in `usize`, as `/Colors` times the bits per component overflowed a `u8`.
    fn bits_per_pixel(&self) -> usize {
        usize::from(self.bits_per_component) * usize::from(self.colors)
    }

    /// Patched: `None` for a row of no bytes (no columns or no colours), which rows were divided
    /// by, or one too long to count.
    fn row_length_in_bytes(&self) -> Option<usize> {
        let bits = self.columns.checked_mul(self.bits_per_pixel())?;
        Some(bits.div_ceil(8)).filter(|&len| len > 0)
    }
}

impl Default for PredictorParams {
    fn default() -> Self {
        Self {
            predictor: 1,
            colors: 1,
            bits_per_component: 8,
            columns: 1,
            early_change: true,
        }
    }
}

impl PredictorParams {
    fn from_params(dict: &Dict<'_>) -> Self {
        Self {
            predictor: dict.get(PREDICTOR).unwrap_or(1),
            colors: dict.get(COLORS).unwrap_or(1),
            bits_per_component: dict.get(BITS_PER_COMPONENT).unwrap_or(8),
            columns: dict.get(COLUMNS).unwrap_or(1),
            early_change: dict.get::<u8>(EARLY_CHANGE).map(|e| e != 0).unwrap_or(true),
        }
    }
}

fn apply_predictor(data: Vec<u8>, params: &PredictorParams) -> Option<Vec<u8>> {
    match params.predictor {
        1 => Some(data),
        i => {
            let is_png_predictor = i >= 10;

            let row_len = params.row_length_in_bytes()?;

            let total_row_len = if is_png_predictor {
                // + 1 Because each row must start with the predictor that is used for PNG predictors.
                row_len.checked_add(1)?
            } else {
                row_len
            };

            // Patched: bound predictor row and output allocations by the stream decode limit, and
            // skip allocating `zero_row` when the decoded data cannot fill a single row. Without
            // this, a 1-byte stream with huge `/Columns` (using e.g. `/BitsPerComponent 16` or
            // `/Colors 5` to miss the 8-bit fast path) allocates `vec![0; row_len]` straight from
            // the dictionary and aborts.
            let max = crate::max_decoded_len();
            if row_len > max {
                return None;
            }

            let num_rows = data.len() / total_row_len;
            let out_len = num_rows.checked_mul(row_len)?;
            if out_len > max {
                return None;
            }

            if !matches!(params.bits_per_component, 1 | 2 | 4 | 8 | 16) {
                return None;
            }

            let (bit_size, chunk_len) = if is_png_predictor {
                (8, params.bits_per_pixel().div_ceil(8))
            } else {
                (params.bits_per_component, params.colors as usize)
            };

            if bit_size == 8
                && let Some(tbpp) = BytesPerPixel::from_row_len(row_len, chunk_len)
            {
                return apply_predictor_8bit_png(
                    data,
                    i,
                    is_png_predictor,
                    row_len,
                    total_row_len,
                    num_rows,
                    tbpp,
                );
            }

            if num_rows == 0 {
                return Some(Vec::new());
            }

            let zero_row = vec![0; row_len];
            let mut prev_row = BitChunks::new(&zero_row, bit_size, chunk_len)?;
            let zero_col = BitChunk::new(0, chunk_len);
            let mut out = vec![0; out_len];
            let mut writer = BitWriter::new(&mut out, bit_size)?;

            for in_row in data.chunks_exact(total_row_len) {
                if is_png_predictor {
                    let predictor = in_row[0];
                    let in_data = &in_row[1..];
                    let in_data_chunks = BitChunks::new(in_data, bit_size, chunk_len)?;

                    match predictor {
                        1 => apply::<Sub>(
                            prev_row,
                            zero_col.clone(),
                            zero_col.clone(),
                            in_data_chunks,
                            &mut writer,
                            chunk_len,
                            bit_size,
                        )?,
                        2 => apply::<Up>(
                            prev_row,
                            zero_col.clone(),
                            zero_col.clone(),
                            in_data_chunks,
                            &mut writer,
                            chunk_len,
                            bit_size,
                        )?,
                        3 => apply::<Avg>(
                            prev_row,
                            zero_col.clone(),
                            zero_col.clone(),
                            in_data_chunks,
                            &mut writer,
                            chunk_len,
                            bit_size,
                        )?,
                        4 => apply::<Paeth>(
                            prev_row,
                            zero_col.clone(),
                            zero_col.clone(),
                            in_data_chunks,
                            &mut writer,
                            chunk_len,
                            bit_size,
                        )?,
                        _ => {
                            // Just copy the data.
                            let mut reader = BitReader::new(in_data);

                            while let Some(data) = reader.read(bit_size) {
                                writer.write(data);
                            }
                        }
                    }
                } else if i == 2 {
                    apply::<Sub>(
                        prev_row,
                        zero_col.clone(),
                        zero_col.clone(),
                        BitChunks::new(in_row, bit_size, chunk_len)?,
                        &mut writer,
                        chunk_len,
                        bit_size,
                    );
                } else {
                    return None;
                }

                let (data, new_writer) = writer.split_off();
                writer = new_writer;
                prev_row = BitChunks::new(data, bit_size, chunk_len)?;
            }

            Some(out)
        }
    }
}

fn apply_predictor_8bit_png(
    mut data: Vec<u8>,
    predictor: u8,
    is_png_predictor: bool,
    row_len: usize,
    total_row_len: usize,
    num_rows: usize,
    tbpp: BytesPerPixel,
) -> Option<Vec<u8>> {
    if row_len == 0 || total_row_len == 0 {
        return None;
    }

    let out_len = num_rows * row_len;

    for row_idx in 0..num_rows {
        let src_start = row_idx * total_row_len;
        let dst_start = row_idx * row_len;

        if is_png_predictor {
            let predictor = data[src_start];
            data.copy_within(src_start + 1..src_start + 1 + row_len, dst_start);

            let (done, rest) = data.split_at_mut(dst_start);
            let prev_row = if let Some(prev_start) = done.len().checked_sub(row_len) {
                &done[prev_start..]
            } else {
                &[]
            };
            let row = &mut rest[..row_len];

            if let Some(filter) = RowFilter::from_u8(predictor) {
                png::unfilter(filter, tbpp, prev_row, row);
            }
        } else if predictor == 2 {
            let (done, rest) = data.split_at_mut(dst_start);
            let prev_row = if let Some(prev_start) = done.len().checked_sub(row_len) {
                &done[prev_start..]
            } else {
                &[]
            };
            let row = &mut rest[..row_len];
            png::unfilter(RowFilter::Sub, tbpp, prev_row, row);
        } else {
            return None;
        }
    }

    data.truncate(out_len);

    Some(data)
}

fn apply<'a, T: Predictor>(
    prev_row: BitChunks<'a>,
    mut prev_col: BitChunk,
    mut top_left: BitChunk,
    cur_row: BitChunks<'a>,
    writer: &mut BitWriter<'a>,
    chunk_len: usize,
    bit_size: u8,
) -> Option<()> {
    for (cur_row, prev_row) in cur_row.zip(prev_row) {
        let old_pos = writer.cur_pos();

        for (((cur_row, prev_row), prev_col), top_left) in cur_row
            .iter()
            .zip(prev_row.iter())
            .zip(prev_col.iter())
            .zip(top_left.iter())
        {
            // Note that the wrapping behavior when adding inside the predictors is dependent on the
            // bit size, so it wouldn't be triggered for bits per component < 16. So we mask out
            // the bytes manually, which is equivalent to a wrapping add.
            writer.write(
                T::predict(cur_row, prev_row, prev_col, top_left) as u32 & bit_mask(bit_size),
            );
        }

        prev_col = {
            let out_data = writer.get_data();
            let mut reader = BitReader::new_with(out_data, old_pos);
            BitChunk::from_reader(&mut reader, bit_size, chunk_len).unwrap()
        };

        top_left = prev_row;
    }

    Some(())
}

trait Predictor {
    fn predict(cur_row: u16, prev_row: u16, prev_col: u16, top_left: u16) -> u16;
}

struct Sub;
impl Predictor for Sub {
    fn predict(cur_row: u16, _: u16, prev_col: u16, _: u16) -> u16 {
        cur_row.wrapping_add(prev_col)
    }
}

struct Up;
impl Predictor for Up {
    fn predict(cur_row: u16, prev_row: u16, _: u16, _: u16) -> u16 {
        cur_row.wrapping_add(prev_row)
    }
}

struct Avg;
impl Predictor for Avg {
    fn predict(cur_row: u16, prev_row: u16, prev_col: u16, _: u16) -> u16 {
        cur_row.wrapping_add(((prev_col as u32 + prev_row as u32) / 2) as u16)
    }
}

struct Paeth;
impl Predictor for Paeth {
    fn predict(cur_row: u16, prev_row: u16, prev_col: u16, top_left: u16) -> u16 {
        fn paeth(a: u16, b: u16, c: u16) -> u16 {
            let a = a as i32;
            let b = b as i32;
            let c = c as i32;

            let p = a + b - c;
            let pa = (p - a).abs();
            let pb = (p - b).abs();
            let pc = (p - c).abs();

            if pa <= pb && pa <= pc {
                a as u16
            } else if pb <= pc {
                b as u16
            } else {
                c as u16
            }
        }

        cur_row.wrapping_add(paeth(prev_col, prev_row, top_left))
    }
}

#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use crate::filter::lzw_flate::{PredictorParams, apply_predictor, flate, lzw};
    use crate::object::Dict;

    #[test]
    fn decode_lzw() {
        let input = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
        let decoded = lzw::decode(&input, &Dict::default()).unwrap();

        assert_eq!(decoded, vec![45, 45, 45, 45, 45, 65, 45, 45, 45, 66]);
    }

    #[test]
    fn decode_flate_zlib() {
        let input = [
            0x78, 0x9c, 0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x7, 0x0, 0x5, 0x8c, 0x1, 0xf5,
        ];

        let decoded = flate::decode(&input, &Dict::default()).unwrap();
        assert_eq!(decoded, b"Hello");
    }

    #[test]
    fn decode_flate() {
        let input = [0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x7, 0x0];

        let decoded = flate::decode(&input, &Dict::default()).unwrap();
        assert_eq!(decoded, b"Hello");
    }
    
    fn predictor_expected() -> Vec<u8> {
        vec![
            // Row 1
            127, 127, 127, 125, 129, 127, 123, 130, 128, 
            // Row 2
            128, 129, 126, 126, 132, 124, 121, 127, 126, 
            // Row 3
            131, 130, 122, 133, 129, 128, 127, 100, 126,
        ]
    }

    fn predictor_test(predictor: u8, input: &[u8]) {
        let params = PredictorParams {
            predictor,
            colors: 3,
            bits_per_component: 8,
            columns: 3,
            early_change: false,
        };

        let expected = predictor_expected();
        let out = apply_predictor(input.to_vec(), &params).unwrap();

        assert_eq!(expected, out);
    }

    #[test]
    fn predictor_sub() {
        predictor_test(
            11,
            &[
                // Row 1
                1, 127, 127, 127, 254, 2, 0, 254, 1, 1, 
                // Row 2
                1, 128, 129, 126, 254, 3, 254, 251, 251, 2, 
                // Row 3
                1, 131, 130, 122, 2, 255, 6, 250, 227, 254,
            ],
        );
    }

    #[test]
    fn predictor_up() {
        predictor_test(
            12,
            &[
                // Row 1
                2, 127, 127, 127, 125, 129, 127, 123, 130, 128, 
                // Row 2
                2, 1, 2, 255, 1, 3, 253, 254, 253, 254, 
                // Row 3
                2, 3, 1, 252, 7, 253, 4, 6, 229, 0,
            ],
        );
    }

    #[test]
    fn predictor_avg() {
        predictor_test(
            13,
            &[
                // Row 1
                3, 127, 127, 127, 62, 66, 64, 61, 66, 65, 
                // Row 2
                3, 65, 66, 63, 0, 3, 254, 253, 252, 0, 
                // Row 3
                3, 67, 66, 59, 5, 254, 5, 0, 228, 255,
            ],
        );
    }

    #[test]
    fn predictor_paeth() {
        predictor_test(
            14,
            &[
                // Row 1
                4, 127, 127, 127, 254, 2, 0, 254, 1, 1, 
                // Row 2
                4, 1, 2, 255, 1, 3, 254, 254, 251, 2, 
                // Row 3
                4, 3, 1, 252, 5, 253, 6, 1, 229, 254,
            ],
        );
    }
}
