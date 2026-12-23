use crate::object::ObjectIdentifier;
use crate::object::Stream;
use crate::reader::ReaderContext;
use crate::sync::FxHashMap;
use crate::sync::{Arc, Mutex, MutexExt};
use crate::util::SegmentList;
use crate::xref::ObjectStream;
use alloc::vec::Vec;
use core::fmt::{Debug, Formatter};

/// A container for the bytes of a PDF file.
#[derive(Clone)]
pub struct PdfData {
    #[cfg(feature = "std")]
    inner: Arc<dyn AsRef<[u8]> + Send + Sync>,
    #[cfg(feature = "unsafe")]
    read_at: Option<Arc<ReadAt>>,
    #[cfg(not(feature = "std"))]
    inner: Arc<dyn AsRef<[u8]>>,
}

impl Debug for PdfData {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "PdfData {{ ... }}")
    }
}

impl AsRef<[u8]> for PdfData {
    fn as_ref(&self) -> &[u8] {
        (*self.inner).as_ref()
    }
}

#[cfg(feature = "std")]
impl<T: AsRef<[u8]> + Send + Sync + 'static> From<Arc<T>> for PdfData {
    fn from(data: Arc<T>) -> Self {
        Self {
            inner: data,
            #[cfg(feature = "unsafe")]
            read_at: None,
        }
    }
}

#[cfg(not(feature = "std"))]
impl<T: AsRef<[u8]> + 'static> From<Arc<T>> for PdfData {
    fn from(data: Arc<T>) -> Self {
        Self { inner: data }
    }
}

impl From<Vec<u8>> for PdfData {
    fn from(data: Vec<u8>) -> Self {
        Self {
            inner: Arc::new(data),
            #[cfg(feature = "unsafe")]
            read_at: None,
        }
    }
}

#[cfg(feature = "unsafe")]
type ReadAt = dyn Fn(&mut [u8], u64) -> std::io::Result<usize> + Send + Sync;

#[cfg(feature = "unsafe")]
impl PdfData {
    /// Supply positional reads of the same bytes for sequential decoding. This
    /// avoids faulting a large mapped file into the working set in its entirety.
    pub fn with_read_at(
        mut self,
        read: impl Fn(&mut [u8], u64) -> std::io::Result<usize> + Send + Sync + 'static,
    ) -> Self {
        self.read_at = Some(Arc::new(read));
        self
    }

    pub(crate) fn reader(&self, range: core::ops::Range<usize>) -> Box<dyn std::io::BufRead + '_> {
        use std::io::{BufReader, Read};

        struct At<'a>(&'a ReadAt, u64);
        impl Read for At<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = (self.0)(buf, self.1)?;
                self.1 += n as u64;
                Ok(n)
            }
        }

        match &self.read_at {
            Some(read) => {
                let input = At(read.as_ref(), range.start as u64).take(range.len() as u64);
                Box::new(BufReader::with_capacity(64 * 1024, input))
            }
            None => Box::new(&self.as_ref()[range]),
        }
    }
}

/// A structure for storing the data of the PDF.
// To explain further: This crate uses a zero-parse approach, meaning that objects like
// dictionaries or arrays always store the underlying data and parse objects lazily as needed,
// instead of allocating the data and storing it in an owned way. However, the problem is that
// not all data is readily available in the original data of the PDF: Objects can also be
// stored in an object streams, in which case we first need to decode the stream before we can
// access the data.
//
// The purpose of `Data` is to allow us to access the original data as well as maybe decoded data
// by faking the same lifetime, so that we don't run into lifetime issues when dealing with
// PDF objects that actually stem from different data sources.
pub(crate) struct Data {
    data: PdfData,
    /// Set only in a temporary outline cache. Any refused stream invalidates the pass.
    pub(crate) hint_failed: Option<core::sync::atomic::AtomicBool>,
    // 32 segments are more than enough as we can't have more objects than this.
    object_streams: SegmentList<ObjectStream, 32>,
    map: Mutex<FxHashMap<ObjectIdentifier, usize>>,
}

impl Debug for Data {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "Data {{ ... }}")
    }
}

impl Data {
    /// Create a new `Data` structure.
    pub(crate) fn new(data: PdfData) -> Self {
        Self {
            data,
            hint_failed: None,
            object_streams: SegmentList::new(),
            map: Mutex::new(FxHashMap::default()),
        }
    }

    /// Get access to the original data of the PDF.
    pub(crate) fn get(&self) -> &PdfData {
        &self.data
    }

    /// Get access to a decoded object stream.
    pub(crate) fn object_stream(
        &self,
        id: ObjectIdentifier,
        ctx: &ReaderContext<'_>,
    ) -> Option<&ObjectStream> {
        if let Some(&idx) = self.map.get().get(&id) {
            return self.object_streams.get(idx);
        }

        // Decoding may resolve other objects, so do it without holding the cache lock.
        let object_stream = if self.hint_failed.is_some() {
            if self.map.get().len() >= 16 {
                return None;
            }
            ctx.xref().hint_stream(id)?
        } else {
            let stream = ctx.xref().get_with::<Stream<'_>>(id, ctx)?;
            ObjectStream::new(&stream)?
        };

        let mut locked = self.map.get();
        if let Some(&idx) = locked.get(&id) {
            return self.object_streams.get(idx);
        }

        let idx = locked.len();
        let object_stream = self.object_streams.get_or_init(idx, || object_stream);
        locked.insert(id, idx);

        Some(object_stream)
    }
}
