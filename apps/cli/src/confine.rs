//! Where calls may read and write, for an agent's server (`mcp`): every file a command opens or
//! writes for its caller goes through [`read`] or [`write`], which refuse paths outside the roots
//! once [`set`] has given some, and standard input (the server's own transport). Unset, as on
//! the command line and in `batch`, nothing is confined.

use crate::out::Fail;
use std::path::{Component, Path, PathBuf};
use std::sync::RwLock;

struct Policy {
    /// Canonical directories; `None`: anywhere.
    roots: Option<Vec<PathBuf>>,
}

static POLICY: RwLock<Option<Policy>> = RwLock::new(None);

/// Confine every call from now on: to `roots` (`None` for anywhere), and never to stdin.
/// Roots that don't exist are dropped (none left allows nothing).
pub fn set(roots: Option<&[PathBuf]>) {
    let roots = roots.map(|r| r.iter().filter_map(|p| p.canonicalize().ok()).collect());
    *POLICY.write().unwrap_or_else(|e| e.into_inner()) = Some(Policy { roots });
}

/// The roots in force; `None` when unconfined or anywhere.
pub fn roots() -> Option<Vec<PathBuf>> {
    POLICY.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|p| p.roots.clone())
}

fn agent() -> bool {
    POLICY.read().unwrap_or_else(|e| e.into_inner()).is_some()
}

fn inside(p: &Path) -> bool {
    match &*POLICY.read().unwrap_or_else(|e| e.into_inner()) {
        Some(Policy { roots: Some(roots) }) => roots.iter().any(|r| p.starts_with(r)),
        _ => true,
    }
}

fn outside(path: &str, what: &str) -> Fail {
    let roots = roots().unwrap_or_default().iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", ");
    Fail::new("outside_root", 2, format!("{path} is outside the directories this server may {what} ({roots})")).hint("the server's --root (or the client's roots) names them")
}

/// May `path` be read? Standard input (`-`) never, for an agent's call.
pub fn read(path: &str) -> Result<(), Fail> {
    if !agent() {
        return Ok(());
    }
    if path == "-" {
        return Err(Fail::usage("`-` (standard input) is this server's own transport; give a file path"));
    }
    // A path that doesn't exist fails on opening, as it would anywhere.
    match Path::new(path).canonicalize() {
        Ok(p) if !inside(&p) => Err(outside(path, "read")),
        _ => Ok(()),
    }
}

/// Whether `path` may be read, for filtering what a glob or folder lists.
pub fn readable(path: &Path) -> bool {
    path.to_str().is_some_and(|p| read(p).is_ok())
}

/// May `path` (a file or a directory, existing or to be made) be written? `-` (stdout, which
/// an agent's call captures) always. The part of the path that exists is resolved, symbolic links
/// and all; the rest may not climb out with `..`.
pub fn write(path: &str) -> Result<(), Fail> {
    if !agent() || path == "-" {
        return Ok(());
    }
    let abs = std::path::absolute(path).map_err(|e| Fail::io(format!("{path}: {e}")))?;
    if resolves_inside(&abs) { Ok(()) } else { Err(outside(path, "write")) }
}

/// Whether `abs` is inside the roots: the part of it that exists resolved, links and all, the
/// rest not climbing out with `..`.
fn resolves_inside(abs: &Path) -> bool {
    let mut base = abs;
    while std::fs::symlink_metadata(base).is_err() {
        let Some(up) = base.parent() else { return false };
        base = up;
    }
    let climbs = abs.strip_prefix(base).map(|t| t.components().any(|c| matches!(c, Component::ParentDir))).unwrap_or(true);
    !climbs && base.canonicalize().is_ok_and(|p| inside(&p))
}

/// Whether a path a document names (not one the caller gave: there's nothing to refuse) is inside
/// the roots, as `write` decides, whether it exists or not. Always, unconfined.
pub fn contains(path: &Path) -> bool {
    !agent() || std::path::absolute(path).is_ok_and(|abs| resolves_inside(&abs))
}

/// A `file://` URI as a path (MCP's roots); `None` for another host or scheme.
pub fn file_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let b = path.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%' && i + 2 < b.len()).then(|| std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(v) => {
                bytes.push(v);
                i += 3;
            }
            None => {
                bytes.push(b[i]);
                i += 1;
            }
        }
    }
    let s = String::from_utf8(bytes).ok()?;
    // file:///C:/Users on Windows.
    #[cfg(windows)]
    let s = if s.as_bytes().get(2) == Some(&b':') { s[1..].to_string() } else { s };
    Some(PathBuf::from(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uris() {
        assert_eq!(file_uri("file:///home/a%20b/docs"), Some(PathBuf::from("/home/a b/docs")));
        assert_eq!(file_uri("file://localhost/tmp"), Some(PathBuf::from("/tmp")));
        assert_eq!(file_uri("file://server/share"), None);
        assert_eq!(file_uri("https://example.org/"), None);
        // VS Code's form on Windows: the drive's colon escaped.
        #[cfg(windows)]
        assert_eq!(file_uri("file:///c%3A/Users/a%20b"), Some(PathBuf::from("c:/Users/a b")));
    }
}
