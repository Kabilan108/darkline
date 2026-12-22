//! Reads the one file wanted out of a release's gzip'd tarball (`scripts/package-cli.sh`,
//! `.github/release/sign-macos.sh`), refusing what a release never holds: a link, a device, a path
//! that leaves the archive's folder, the file twice, and, where the release holds the CLI alone,
//! anything else. Its own reader rather than the system's `tar`, which writes every entry, links
//! included, before anything could look at them. The tarball's bytes are already the signed
//! release's (`sums`), so this guards against a release built wrong as much as a forged one.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

const BLOCK: usize = 512;

/// Writes the archive's `wanted` entry (a regular file at its root) to `to`, which must not exist.
/// `alone`: the archive may hold nothing else (folders aside).
pub fn extract(archive: &Path, wanted: &str, to: &Path, alone: bool) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|e| format!("can't open {}: {e}", archive.display()))?;
    // Every gzip member: a tarball concatenated from several is read whole, as tar reads it.
    let mut r = flate2::read::MultiGzDecoder::new(io::BufReader::new(file));
    let mut header = [0u8; BLOCK];
    // A name and a size from a GNU long-name entry or a pax header, for the entry after it.
    let mut next = Next::default();
    let mut found = false;
    let result = loop {
        // Some writers end after one zero block, or none.
        match read_block(&mut r, &mut header) {
            Ok(false) => break Ok(()),
            Ok(true) if header.iter().all(|&b| b == 0) => break Ok(()),
            Ok(true) => {}
            Err(e) => break Err(e),
        }
        match entry(&mut r, &header, &mut next, wanted, to, alone, &mut found) {
            Ok(()) => {}
            Err(e) => break Err(e),
        }
    };
    let result = result.and_then(|()| if found { Ok(()) } else { Err(format!("the archive has no {wanted}")) });
    if result.is_err() && found {
        let _ = fs::remove_file(to);
    }
    result
}

/// What a pax header or a GNU long name says of the entry after it.
#[derive(Default)]
struct Next {
    name: Option<String>,
    size: Option<u64>,
}

fn entry(r: &mut impl Read, header: &[u8; BLOCK], next: &mut Next, wanted: &str, to: &Path, alone: bool, found: &mut bool) -> Result<(), String> {
    checksum(header)?;
    let size = number(&header[124..136]).ok_or("the archive has an entry of no readable size")?;
    let kind = header[156];
    match kind {
        // pax: an extended header for the next entry (its path and size may be there).
        b'x' => {
            let (path, size) = pax(&read_data(r, size)?)?;
            next.name = path.or(next.name.take());
            next.size = size.or(next.size);
            return Ok(());
        }
        // A global one would name or size every entry after it, which no release's does.
        b'g' => {
            return match pax(&read_data(r, size)?)? {
                (None, None) => Ok(()),
                _ => Err("the archive has a global path or size".into()),
            };
        }
        // GNU: the next entry's long name.
        b'L' => {
            let data = read_data(r, size)?;
            let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
            next.name = Some(String::from_utf8(data[..end].to_vec()).map_err(|_| "the archive has a name that isn't UTF-8")?);
            return Ok(());
        }
        _ => {}
    }
    let name = match next.name.take() {
        Some(n) => n,
        None => header_name(header)?,
    };
    let size = next.size.take().unwrap_or(size);
    let path = clean(&name)?;
    // A regular file's type with a name ending in / is a folder, as tar reads it.
    let regular = matches!(kind, b'0' | 0 | b'7') && !name.ends_with('/');
    let folder = kind == b'5' || (matches!(kind, b'0' | 0 | b'7') && name.ends_with('/'));
    match kind {
        _ if folder && alone && !path.is_empty() => Err(format!("the archive holds {name}, not {wanted} alone")),
        _ if folder => skip(r, size),
        _ if regular && path == wanted && *found => Err(format!("the archive holds {wanted} twice")),
        _ if regular && path == wanted => write(r, size, to, found),
        _ if regular && alone => Err(format!("the archive holds {name}, not {wanted} alone")),
        _ if regular => skip(r, size),
        _ => Err(format!("the archive holds a link or a special file ({name})")),
    }
}

/// One block, or false at the end of the stream before any of it.
fn read_block(r: &mut impl Read, block: &mut [u8; BLOCK]) -> Result<bool, String> {
    let mut got = 0;
    while got < BLOCK {
        match r.read(&mut block[got..]) {
            Ok(0) if got == 0 => return Ok(false),
            Ok(0) => return Err("the archive is cut short".into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(format!("can't read the archive: {e}")),
        }
    }
    Ok(true)
}

fn padding(size: u64) -> u64 {
    (BLOCK as u64 - size % BLOCK as u64) % BLOCK as u64
}

fn read_data(r: &mut impl Read, size: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    r.take(size).read_to_end(&mut data).map_err(|e| format!("can't read the archive: {e}"))?;
    if data.len() as u64 != size {
        return Err("the archive is cut short".into());
    }
    skip_bytes(r, padding(size))?;
    Ok(data)
}

/// Skips an entry's data and its padding (apart: a size near the largest can't wrap).
fn skip(r: &mut impl Read, size: u64) -> Result<(), String> {
    skip_bytes(r, size)?;
    skip_bytes(r, padding(size))
}

fn skip_bytes(r: &mut impl Read, n: u64) -> Result<(), String> {
    let skipped = io::copy(&mut r.take(n), &mut io::sink()).map_err(|e| format!("can't read the archive: {e}"))?;
    if skipped != n { Err("the archive is cut short".into()) } else { Ok(()) }
}

/// Writes the entry to `to`, new; `found` once it's created, so a failure after removes only what
/// this made.
fn write(r: &mut impl Read, size: u64, to: &Path, found: &mut bool) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o700);
    let mut out = options.open(to).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    *found = true;
    let copied = io::copy(&mut r.take(size), &mut out).and_then(|n| out.flush().and_then(|()| out.sync_all()).map(|()| n));
    match copied {
        Ok(n) if n == size => skip_bytes(r, padding(size)),
        Ok(_) => Err("the archive is cut short".into()),
        Err(e) => Err(format!("can't write {}: {e}", to.display())),
    }
}

/// The header's checksum: its bytes summed with the checksum field read as spaces.
fn checksum(header: &[u8; BLOCK]) -> Result<(), String> {
    let stored = number(&header[148..156]).ok_or("the archive has a header with no checksum")?;
    let sum: u64 = header.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { u64::from(b' ') } else { u64::from(b) }).sum();
    if sum == stored { Ok(()) } else { Err("the archive has a damaged header".into()) }
}

/// An octal field (NUL or space ended), or a base-256 one (its first byte's high bit set).
fn number(field: &[u8]) -> Option<u64> {
    if field.first().is_some_and(|b| b & 0x80 != 0) {
        return field[1..].iter().try_fold(u64::from(field[0] & 0x7f), |n, &b| n.checked_mul(256).map(|n| n + u64::from(b)));
    }
    let text = std::str::from_utf8(field).ok()?;
    let text = text.trim_matches(|c: char| c == '\0' || c == ' ');
    if text.is_empty() { Some(0) } else { u64::from_str_radix(text, 8).ok() }
}

/// The entry's name: ustar's prefix and name, each up to its first NUL.
fn header_name(header: &[u8; BLOCK]) -> Result<String, String> {
    let field = |f: &[u8]| -> Result<String, String> {
        let end = f.iter().position(|&b| b == 0).unwrap_or(f.len());
        String::from_utf8(f[..end].to_vec()).map_err(|_| "the archive has a name that isn't UTF-8".to_string())
    };
    let name = field(&header[0..100])?;
    // POSIX ustar's magic; old GNU's ("ustar  ") keeps times where ustar has the prefix.
    let prefix = if &header[257..263] == b"ustar\0" { field(&header[345..500])? } else { String::new() };
    Ok(if prefix.is_empty() { name } else { format!("{prefix}/{name}") })
}

/// A pax header's `path` and `size` records (records are `<length> <key>=<value>\n`).
fn pax(data: &[u8]) -> Result<(Option<String>, Option<u64>), String> {
    let damaged = || "the archive has a damaged pax header".to_string();
    let digits = |t: &[u8]| -> Option<u64> { (!t.is_empty() && t.iter().all(u8::is_ascii_digit)).then(|| std::str::from_utf8(t).ok()?.parse().ok()).flatten() };
    let mut rest = data;
    let (mut path, mut size) = (None, None);
    while !rest.is_empty() {
        let space = rest.iter().position(|&b| b == b' ').ok_or_else(damaged)?;
        let len = usize::try_from(digits(&rest[..space]).ok_or_else(damaged)?).map_err(|_| damaged())?;
        if len <= space + 1 || len > rest.len() {
            return Err(damaged());
        }
        let record = rest[space + 1..len].strip_suffix(b"\n").ok_or_else(damaged)?;
        if let Some(value) = record.strip_prefix(b"path=") {
            path = Some(String::from_utf8(value.to_vec()).map_err(|_| "the archive has a name that isn't UTF-8")?);
        } else if let Some(value) = record.strip_prefix(b"size=") {
            size = Some(digits(value).ok_or_else(damaged)?);
        }
        rest = &rest[len..];
    }
    Ok((path, size))
}

/// The entry's path inside the archive's folder ("" for the folder itself), or why it leaves it.
fn clean(name: &str) -> Result<String, String> {
    if name.starts_with('/') || name.contains('\\') || name.contains('\0') {
        return Err(format!("the archive holds a path outside it ({name})"));
    }
    let mut parts = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => return Err(format!("the archive holds a path outside it ({name})")),
            part => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

/// Tarballs as the release's scripts pack them, and as a forged one might: for tests here and in
/// tear (`tear/src/cli_update.rs`).
#[doc(hidden)]
pub mod pack {
    use super::{BLOCK, padding};
    use std::io::Write;

    /// What an entry is: a regular file, a folder, a symbolic or hard link, or a pax header.
    pub const FILE: u8 = b'0';
    pub const DIR: u8 = b'5';
    pub const SYMLINK: u8 = b'2';
    pub const HARDLINK: u8 = b'1';
    pub const PAX: u8 = b'x';

    /// A ustar header.
    pub fn header(name: &str, kind: u8, size: usize, link: &str) -> [u8; BLOCK] {
        let mut h = [0u8; BLOCK];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000755");
        h[124..135].copy_from_slice(format!("{size:011o}").as_bytes());
        h[136..147].copy_from_slice(b"00000000000");
        h[156] = kind;
        h[157..157 + link.len()].copy_from_slice(link.as_bytes());
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        h
    }

    /// A gzip'd tarball of `entries`: (name, kind, data, link target).
    pub fn tarball(entries: &[(&str, u8, &[u8], &str)]) -> Vec<u8> {
        let mut tar = Vec::new();
        for (name, kind, data, link) in entries {
            tar.extend_from_slice(&header(name, *kind, data.len(), link));
            tar.extend_from_slice(data);
            tar.resize(tar.len() + padding(data.len() as u64) as usize, 0);
        }
        tar.resize(tar.len() + 2 * BLOCK, 0);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&tar).expect("in memory");
        gz.finish().expect("in memory")
    }
}

#[cfg(test)]
mod tests {
    use super::pack::*;
    use super::*;

    /// Only the wanted regular file comes out: a link, a path out of the folder, a second copy
    /// or, for a CLI-alone release, another file refuses the archive (a security check: a release
    /// built wrong or forged must not write outside the staging folder or plant a link).
    #[test]
    fn only_the_wanted_file_comes_out() {
        let dir = std::env::temp_dir().join(format!("reader-release-tar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let run = |entries: &[(&str, u8, &[u8], &str)], alone: bool| {
            let archive = dir.join("a.tar.gz");
            fs::write(&archive, tarball(entries)).unwrap();
            let to = dir.join("out");
            let _ = fs::remove_file(&to);
            let result = extract(&archive, "cli", &to, alone).map(|()| fs::read(&to).unwrap());
            assert!(result.is_ok() || !to.exists(), "a refused archive leaves nothing");
            result
        };
        assert_eq!(run(&[("./", DIR, b"", ""), ("./cli", FILE, b"new", "")], true).unwrap(), b"new");
        assert_eq!(run(&[("cli", FILE, b"new", ""), ("app", FILE, b"app", ""), ("icons/a.png", FILE, b"png", "")], false).unwrap(), b"new");
        assert!(run(&[("cli", FILE, b"new", ""), ("app", FILE, b"app", "")], true).is_err());
        assert!(run(&[("cli", SYMLINK, b"", "/etc/passwd")], false).is_err());
        assert!(run(&[("cli", HARDLINK, b"", "other")], false).is_err());
        assert!(run(&[("cli", FILE, b"new", ""), ("x", SYMLINK, b"", "cli")], false).is_err());
        assert!(run(&[("../cli", FILE, b"new", "")], false).is_err());
        assert!(run(&[("/tmp/cli", FILE, b"new", "")], false).is_err());
        assert!(run(&[("x/../../cli", FILE, b"new", "")], false).is_err());
        assert!(run(&[("cli", FILE, b"new", ""), ("./cli", FILE, b"two", "")], false).is_err());
        assert!(run(&[("app", FILE, b"app", "")], false).is_err());
        // A pax header's path is the next entry's, so it can't smuggle one past the check.
        assert!(run(&[("./PaxHeaders/cli", PAX, b"18 path=../../cli\n", ""), ("cli", FILE, b"new", "")], false).is_err());
        // Its size is the next entry's too: what tar reads as that entry's data stays its data.
        let hidden = header("cli", SYMLINK, 0, "/etc/passwd").to_vec();
        assert!(run(&[("./PaxHeaders/x", PAX, b"10 size=0\n", ""), ("x", FILE, &hidden, ""), ("cli", FILE, b"new", "")], false).is_err(), "x is empty, so the link after it is read, and refused");
        assert!(run(&[("./PaxHeaders/x", PAX, b"12 size=512\n", ""), ("x", FILE, b"", ""), ("cli", FILE, b"new", "")], false).is_err(), "cli is x's data, so there's no cli");
        // A global path or size, and a regular file's type on a folder's name.
        assert!(run(&[("pax_global_header", b'g', b"18 path=../../cli\n", ""), ("cli", FILE, b"new", "")], false).is_err());
        assert!(run(&[("cli/", FILE, b"", ""), ("cli", FILE, b"new", "")], false).is_ok());
        assert!(run(&[("cli/", FILE, b"", "")], false).is_err());
        assert!(run(&[("cli/", FILE, b"", ""), ("cli", FILE, b"new", "")], true).is_err(), "a folder isn't the CLI alone");
        // An existing file where the CLI goes is never removed by a failed extraction.
        let archive = dir.join("a.tar.gz");
        fs::write(&archive, tarball(&[("cli", FILE, b"new", "")])).unwrap();
        fs::write(dir.join("there"), b"mine").unwrap();
        assert!(extract(&archive, "cli", &dir.join("there"), false).is_err());
        assert_eq!(fs::read(dir.join("there")).unwrap(), b"mine");
        // A size near the largest (base-256) can't wrap the reader into the entry's data.
        let mut huge = header("x", FILE, 0, "");
        huge[124..136].copy_from_slice(&[0x80, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
        huge[148..156].copy_from_slice(b"        ");
        let sum: u32 = huge.iter().map(|&b| u32::from(b)).sum();
        huge[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        let mut raw = huge.to_vec();
        raw.extend_from_slice(&header("cli", FILE, 3, ""));
        raw.extend_from_slice(b"new");
        raw.resize(raw.len() + 509 + 1024, 0);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&raw).unwrap();
        fs::write(&archive, gz.finish().unwrap()).unwrap();
        assert!(extract(&archive, "cli", &dir.join("huge"), false).is_err());
        // A damaged header never passes.
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(&tarball(&[("cli", FILE, b"new", "")])[..]).read_to_end(&mut raw).unwrap();
        raw[0] = b'x';
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&raw).unwrap();
        fs::write(dir.join("a.tar.gz"), gz.finish().unwrap()).unwrap();
        assert!(extract(&dir.join("a.tar.gz"), "cli", &dir.join("bad"), false).unwrap_err().contains("damaged"));
        let _ = fs::remove_dir_all(dir);
    }
}