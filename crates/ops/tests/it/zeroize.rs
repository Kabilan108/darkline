//! M-4 (security audit): passwords given for encrypting, and every copy made of them on
//! the way to the keys, are wiped before their memory is freed. The `Watch` allocator is
//! installed on the `it` test binary; when `WATCHING` is false it forwards straight to `System`
//! with a single atomic load, and while `WATCHING` is true it scans freed blocks for the two
//! unique sentinel passwords below.

use reader_ops::edit::{EncryptOptions, SaveMode, SaveOptions};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const USER: &str = "ZeroizeSentinelUser0123456789";
const OWNER: &str = "ZeroizeSentinelOwner987654321";

static WATCHING: AtomicBool = AtomicBool::new(false);
static FOUND: AtomicUsize = AtomicUsize::new(0);

// The PKCS#12 opening below scans for its own three sentinels on a separate counter, so
// the encrypt test's zero stays its own. `signing` off compiles the test (and these) away.
#[cfg(feature = "signing")]
mod pkcs12 {
    use std::sync::atomic::AtomicUsize;

    /// Unique to the embedded archive below; never on the command line of a real run.
    pub const PASSWORD: &str = "Pkcs12SentinelZx0123456789";
    /// PKCS#12 turns a password into a BMPString (UTF-16 code units, big endian).
    pub const PASSWORD_UTF16: &[u8] = &[
        0x00, b'P', 0x00, b'k', 0x00, b'c', 0x00, b's', 0x00, b'1', 0x00, b'2', 0x00, b'S', 0x00, b'e', 0x00, b'n', 0x00, b't',
        0x00, b'i', 0x00, b'n', 0x00, b'e', 0x00, b'l', 0x00, b'Z', 0x00, b'x', 0x00, b'0', 0x00, b'1', 0x00, b'2', 0x00,
        b'3', 0x00, b'4', 0x00, b'5', 0x00, b'6', 0x00, b'7', 0x00, b'8', 0x00, b'9',
    ];
    /// The decrypted PKCS#8's P-256 private scalar; only ever exists in plaintext.
    pub const KEY: &[u8] = &[
        0x79, 0xdb, 0x1c, 0xce, 0x5c, 0x17, 0xd0, 0x1e, 0xbf, 0x61, 0x54, 0x48, 0x18, 0x14, 0x53, 0x80,
        0x58, 0x2a, 0xc4, 0xce, 0x72, 0xbe, 0x06, 0x32, 0xd1, 0xf4, 0xe8, 0x77, 0x59, 0x1c, 0x17, 0xbd, 0xa1,
    ];
    pub static FOUND: AtomicUsize = AtomicUsize::new(0);
}

struct Watch;

// SAFETY: `p` must be valid for reads of `len` bytes for the duration of the call.
#[allow(unsafe_code)]
unsafe fn scan_block(p: *const u8, len: usize) {
    if len < USER.len().min(OWNER.len()) {
        return;
    }
    let block = unsafe { std::slice::from_raw_parts(p, len) };
    if [USER, OWNER].iter().any(|s| block.windows(s.len()).any(|w| w == s.as_bytes())) {
        FOUND.fetch_add(1, Ordering::Relaxed);
    }
    #[cfg(feature = "signing")]
    {
        let hits = [pkcs12::PASSWORD.as_bytes(), pkcs12::PASSWORD_UTF16, pkcs12::KEY]
            .iter()
            .filter(|s| block.windows(s.len()).any(|w| w == **s))
            .count();
        if hits > 0 {
            pkcs12::FOUND.fetch_add(hits, Ordering::Relaxed);
        }
    }
}

#[cfg(feature = "signing")]
fn unhex(s: &str) -> Vec<u8> {
    fn value(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => panic!("not hex"),
        }
    }
    s.as_bytes().chunks(2).map(|c| value(c[0]) << 4 | value(c[1])).collect()
}

// SAFETY: every call is passed on to the system allocator; when watching, a block is only read
// while it is still allocated, before it is freed or reallocated.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if WATCHING.load(Ordering::Relaxed) {
            // SAFETY: `p` is still allocated for `l.size()` bytes until `System.dealloc` below.
            unsafe { scan_block(p, l.size()) };
        }
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        if !WATCHING.load(Ordering::Relaxed) {
            return unsafe { System.realloc(p, l, new_size) };
        }
        // When watching, allocate fresh + copy + dealloc so any old buffer that held a password
        // is scanned on dealloc rather than silently moved or shrunk in place by System::realloc.
        let new_layout = match Layout::from_size_align(new_size, l.align()) {
            Ok(layout) => layout,
            Err(_) => return std::ptr::null_mut(),
        };
        let new_ptr = unsafe { self.alloc(new_layout) };
        if !new_ptr.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(p, new_ptr, l.size().min(new_size));
                self.dealloc(p, l);
            }
        }
        new_ptr
    }
}

#[global_allocator]
static A: Watch = Watch;

struct WatchingGuard;
impl Drop for WatchingGuard {
    fn drop(&mut self) {
        WATCHING.store(false, Ordering::SeqCst);
    }
}

fn pdf() -> Vec<u8> {
    let objs = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 200] >>", "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>", "<< /Length 13 >>\nstream\n(secret text)\nendstream"];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = out.len();
    out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f\r\n");
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n").as_bytes());
    out
}

#[test]
fn passwords_are_wiped_before_their_memory_is_freed() {
    let doc = reader_ops::edit::open(std::sync::Arc::new(reader_ops::Bytes::Owned(pdf())), None, None).unwrap();
    FOUND.store(0, Ordering::SeqCst);
    WATCHING.store(true, Ordering::SeqCst);
    let _guard = WatchingGuard;
    let e = EncryptOptions { user_password: USER.into(), owner_password: OWNER.into(), print: true, print_high_quality: true, modify: true, copy: true, annotate: true, fill_forms: true, accessibility: true, assemble: true, encrypt_metadata: true };
    let o = SaveOptions { mode: SaveMode::Rewrite, encrypt: Some(e), ..Default::default() };
    let out = doc.to_bytes(&o).unwrap();
    drop(o);
    assert!(!out.is_empty());
    drop(_guard);
    assert_eq!(FOUND.load(Ordering::SeqCst), 0, "blocks freed with a password still in them");
}

#[cfg(feature = "signing")]
const PKCS12_ARCHIVE_HEX: &str = concat!(
    "308204810201033082043706092a864886f70d010701a08204280482042430820420308202ba06092a864886f70d0107",
    "06a08202ab308202a7020100308202a006092a864886f70d010701305f06092a864886f70d01050d3052303106092a86",
    "4886f70d01050c30240410eec4c7c05907ef50b089271ac414864102020800300c06082a864886f70d02090500301d06",
    "0960864801650304012a04108139547a429352ebe9876bbc78744ca180820230d83f99c085958df9a706d3f6e972c8fc",
    "64adfff55c785c754ccbb2e4cab663898fc24d8ed91c495758a74b5719546c3eaf45f986ccebc937bbc6352e3a1930bd",
    "0fc80a61eda001f9c587568d2ae327a486f291ecd1da8a9906688b104b46182cf2710157ad67d01ce783873a6f1f095b",
    "a86163bbb876e048ece05aa28a80851c4d31ec67029c4177dc32a83a4c05f3ff5f5adc5504283114b04fccb080b2bd09",
    "de5f1940f81bef66c1a390199fff30b5d0dd7b8b2a417b43d6233784d0ab2e4dff3f6ef8437852a089fe0192bad060e9",
    "f5af2d90c0badf57db798bc9b124111292bcbaa0c8656338967ac0e4066924333f5d4a9954d0b583db9ee10e5aea3a20",
    "336c6907714556ed44ff294a53cb8a1792e1d0a6219f512607c23f08e40a774d7af98b34c0286e4561f75671b98d580f",
    "a6fe8b042a6d1cb7926e292b6e0da935e9ba2a0040c852e3ba28e32190eb82bfc4fdb568af11c1a3be1d8a6ec6bc5053",
    "a5605cd75bbaf369a2a11028886ae21fdc8e1531344e5e7bd752e484c580c960e4285fbef4c8a49b217394c1ff079116",
    "14f8005a3054fbb4dc0c70be1bf67cf46a3eb36aea37340feaff65f9a9da2f5a09cdb7333a8ad3b49c66443188ab41a6",
    "6c9cea329106d201a30fd39df0f9a385c6d94e43a1f8a0a9804b51ec5e98aebc89644a21c52fb8e4dde38c53da92a4b2",
    "f3aa90d5681677e6e31f10957ada1f8ae357acc567620d5918dc5e685e60777af7d65695427fc443c57f00898b1b1d65",
    "50fbcad75addcc57ed7ca76e9799bd463082015e06092a864886f70d010701a082014f0482014b308201473082014306",
    "0b2a864886f70d010c0a0102a081f73081f4305f06092a864886f70d01050d3052303106092a864886f70d01050c3024",
    "0410ed404dee47edebeeadad2910660b56e202020800300c06082a864886f70d02090500301d06096086480165030401",
    "2a0410d63674d8e732353bd3815d1abe9ad8fc04819091f89b5b10cd2b31accae128aeaf209338ba6d708a0e667946f6",
    "3923fdfe0f1f4acae28348b093b7bc936d66b51fc1fa7a4c1495ab1d29c3393e15be1472d9a2e039d06bedc0753f3b2a",
    "34ddfe0e4c1d7bd1dcb89e716ed054fe8c0cfab2b935296132ff8544963a120eda8123b7d6e9ee2e7382850193c88da3",
    "035c72debb096f5a2def1a11d42211e57ccde56cb63b313a301306092a864886f70d01091431061e0400700032302306",
    "092a864886f70d0109153116041449c6ad1e317f24f56a224d4c945ef745f73e80d830413031300d0609608648016503",
    "040201050004207091022e569bf5b805b5dedcfa3ef351dafb8d536be127001c5eb62a1f3c246c0408f06967e31a5f50",
    "a302020800",
);

/// Opening a PKCS#12 archive wipes its password and the decrypted private key before their
/// memory is freed, as encrypting a document does for its passwords. The archive below (a
/// self-signed P-256 identity, PBES2/AES-256 with an HMAC-SHA-256 MAC) is the only source
/// of the three sentinels the `Watch` allocator counts while this runs.
#[cfg(feature = "signing")]
#[test]
fn pkcs12_passwords_and_decrypted_keys_are_wiped_before_their_memory_is_freed() {
    let archive = unhex(PKCS12_ARCHIVE_HEX);
    pkcs12::FOUND.store(0, std::sync::atomic::Ordering::SeqCst);
    WATCHING.store(true, std::sync::atomic::Ordering::SeqCst);
    let _guard = WatchingGuard;
    let identities = reader_ops::edit::certificate::Identity::from_pkcs12(&archive, pkcs12::PASSWORD)
        .expect("the sentinel archive opens");
    drop(identities);
    drop(_guard);
    assert_eq!(
        pkcs12::FOUND.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "a PKCS#12 password or decrypted key copy was freed still holding its bytes"
    );
}
