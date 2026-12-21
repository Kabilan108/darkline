//! Sequential access to large page contents, without populating the page cache.

use crate::{
    Filter, PdfData,
    object::{Array, Stream},
    page::Page,
};
use alloc::vec::Vec;
use core::ops::Range;
use std::io::Read;

/// Decode work unit. Hold only a few blocks, even when a page is made
/// up of hundreds of megabytes of operators.
pub const BLOCK_SIZE: usize = 1024 * 1024;

/// A list of unencrypted, file-backed content ranges. The reader is created
/// where inflation runs, so neither the page nor a borrowed decoder has to
/// cross threads.
pub struct Contents {
    file: PdfData,
    parts: Vec<(Range<usize>, bool)>,
    limit: usize,
}

impl Contents {
    /// Use the regular decoder for predictors, encryption and filter chains.
    /// The size test only selects a pipeline; it never limits the page.
    pub fn for_page(page: &Page<'_>, threshold: usize) -> Option<Self> {
        let file = page.xref().file_data()?;
        if file.as_ref().len() < threshold {
            return None;
        }
        let mut parts = Vec::new();
        let mut size = 0usize;
        let mut add = |stream: Stream<'_>| {
            let dict = stream.dict();
            if dict.ctx().xref().needs_decryption(dict.ctx())
                || dict.contains_key(b"F")
                || dict.contains_key(b"DP")
                || dict.contains_key(b"DecodeParms")
            {
                return None;
            }
            let compressed = match stream.filters().as_slice() {
                [] if !dict.contains_key(b"Filter") => false,
                [Filter::FlateDecode] => true,
                _ => return None,
            };
            let bytes = stream.raw_data();
            let start = (bytes.as_ptr() as usize).checked_sub(file.as_ref().as_ptr() as usize)?;
            let range = start..start.checked_add(bytes.len())?;
            file.as_ref().get(range.clone())?;
            size = size.checked_add(range.len())?;
            parts.push((range, compressed));
            Some(())
        };
        if let Some(stream) = page.raw().get::<Stream<'_>>(b"Contents") {
            add(stream)?;
        } else {
            let array = page.raw().get::<Array<'_>>(b"Contents")?;
            for item in array.raw_iter() {
                add(item.resolve(page.raw().ctx())?.into_stream()?)?;
            }
        }
        (size >= threshold).then(|| Self {
            file: file.clone(),
            parts,
            limit: crate::max_decoded_len(),
        })
    }

    /// Feed blocks in stream order, including the separating space between
    /// array members. Return false on damaged input so the caller can discard
    /// its speculative output and retry with ordinary stream recovery.
    pub fn read(&self, mut consume: impl FnMut(&[u8]) -> bool) -> bool {
        let mut buf = alloc::vec![0; BLOCK_SIZE];
        for (index, (range, compressed)) in self.parts.iter().enumerate() {
            if index != 0 && !consume(b" ") {
                return false;
            }
            let input = self.file.reader(range.clone());
            let mut reader: Box<dyn Read + '_> = if *compressed {
                Box::new(flate2::bufread::ZlibDecoder::new(input).take(self.limit as u64))
            } else {
                Box::new(input)
            };
            let mut filled = 0;
            loop {
                match reader.read(&mut buf[filled..]) {
                    Ok(0) => {
                        if filled > 0 && !consume(&buf[..filled]) {
                            return false;
                        }
                        break;
                    }
                    Ok(n) => {
                        filled += n;
                        if filled == buf.len() {
                            if !consume(&buf) {
                                return false;
                            }
                            filled = 0;
                        }
                    }
                    Err(_) => return false,
                }
            }
        }
        true
    }
}
