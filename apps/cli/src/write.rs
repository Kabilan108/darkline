//! Writing PDFs safely: never over an input unless `--in-place`, always atomically (a temporary
//! file in the target directory, synced, then renamed), checked by re-opening the result, and
//! not at all with `--dry-run`.

use crate::out::{Fail, emit, line, print_json, schema};
use clap::Args;
use schemars::JsonSchema;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Args, Clone, Debug, Default)]
pub struct WriteOpts {
    /// Output file; `-` writes the PDF to stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
    /// Replace the input file (atomically). Without it, an output path naming an input is refused.
    #[arg(long, conflicts_with = "output")]
    pub in_place: bool,
    /// Do all the work and report what would be written, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// Rewrite the whole file (compact) instead of appending an incremental update.
    #[arg(long, conflicts_with = "incremental")]
    pub rewrite: bool,
    /// Append an incremental update even when writing a new file (a copy of the input plus the
    /// changes); refused where an update would leave removed data behind.
    #[arg(long)]
    pub incremental: bool,
}

/// One file written (or that would be).
#[derive(Serialize, JsonSchema, Clone, Debug)]
pub struct Written {
    pub path: String,
    pub bytes: u64,
    pub pages: usize,
    /// 1-based pages of the inputs it holds, when it holds a selection of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_pages: Option<Vec<usize>>,
    /// `incremental` (changes appended) or `rewrite` (every object written again).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Why that mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Signatures in the document (kept valid by incremental saves).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signatures: Option<usize>,
}

/// The result of a writing command.
#[derive(Serialize, JsonSchema)]
pub struct WriteReport {
    pub schema: String,
    pub command: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<Written>,
    /// Nothing was written (`--dry-run`).
    pub dry_run: bool,
    /// Command-specific details (savings for `compress`, the fields set by `metadata set`...).
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub details: serde_json::Value,
    /// Notes worth reading: what was dropped or couldn't be kept.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// What the command did, in counts, for people: plain output prints it under the outputs.
    /// (Not in the documented schema; JSON carries the same facts in `details`. Kept in the JSON
    /// here so a PDF written to stdout, whose report goes to stderr, doesn't lose it.)
    #[schemars(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

impl WriteOpts {
    /// Where the single output goes: `--output`, the input with `--in-place`, or an error.
    pub fn target(&self, input: &str, inputs: &[String]) -> Result<String, Fail> {
        if self.in_place {
            if input == "-" {
                return Err(Fail::usage("--in-place needs a file, not stdin"));
            }
            crate::confine::write(input)?;
            return Ok(input.to_string());
        }
        let out = self.output.clone().ok_or_else(|| Fail::usage("say where to write: -o OUT.pdf (or -o - for stdout, or --in-place)"))?;
        check_not_input(&out, inputs)?;
        Ok(out)
    }
}

pub fn check_not_input(out: &str, inputs: &[String]) -> Result<(), Fail> {
    if out == "-" {
        return Ok(());
    }
    crate::confine::write(out)?;
    for i in inputs.iter().filter(|i| *i != "-") {
        if same_file(Path::new(out), Path::new(i)) {
            return Err(Fail::new("would_overwrite_input", 2, format!("{out} is an input file")).hint("write somewhere else, or pass --in-place to replace the input"));
        }
    }
    Ok(())
}

/// Write `bytes` to `path` atomically (or to stdout for `-`).
pub fn write_file(path: &str, bytes: &[u8]) -> Result<(), Fail> {
    if path == "-" {
        return emit(bytes);
    }
    write_atomic(path, bytes, reader_ops::pdf::durable::replace)
}

/// Publish alongside a report on stdout. Never replace an existing destination.
pub fn write_new_file(path: &str, bytes: &[u8]) -> Result<(), Fail> {
    if path == "-" {
        return Err(Fail::usage("choose a new output file, stdout carries the report"));
    }
    write_atomic(path, bytes, reader_ops::pdf::durable::publish_new)
}

fn write_atomic(path: &str, bytes: &[u8], publish: fn(&Path, &Path) -> std::io::Result<()>) -> Result<(), Fail> {
    crate::confine::write(path)?;
    let target = PathBuf::from(path);
    let dir = target.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    if !dir.is_dir() {
        return Err(Fail::io(format!("{}: the directory doesn't exist", dir.display())).hint("create it first"));
    }
    // Made new (0600, a random name: nothing planted is written through), then given the
    // replaced file's permissions, or a new file's, as it's renamed into place.
    let (tmp, mut f) = reader_ops::pdf::durable::create_beside(&target, "w").map_err(|e| Fail::io(format!("{path}: {e}")))?;
    let res = (|| -> std::io::Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        publish(&tmp, &target)
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(Fail::io(format!("{path}: {e}")));
    }
    Ok(())
}

/// Print a write report: JSON, or a line per output.
pub fn report(r: WriteReport, json: bool) -> Result<(), Fail> {
    if r.outputs.iter().any(|o| o.path == "-") && !r.dry_run {
        // The PDF went to stdout; the report goes to stderr so it doesn't corrupt it.
        crate::out::note(serde_json::to_string(&r).unwrap_or_default());
        return Ok(());
    }
    if json {
        return print_json(&r);
    }
    for o in &r.outputs {
        let verb = if r.dry_run { "would write" } else { "wrote" };
        line(format!("{verb} {} ({} pages, {} bytes)", o.path, o.pages, o.bytes))?;
    }
    if let Some(s) = &r.summary {
        line(s)?;
    }
    for w in &r.warnings {
        crate::out::note(format!("warning: {w}"));
    }
    Ok(())
}

impl WriteReport {
    pub fn new(command: &str, inputs: Vec<String>, dry_run: bool) -> Self {
        Self { schema: schema("write"), command: command.into(), inputs, outputs: vec![], dry_run, details: serde_json::Value::Null, warnings: vec![], summary: None }
    }
}

#[cfg(test)]
mod tests {
    /// H-6 (security audit): the temporary file beside the output is never reached
    /// through a symlink planted at a name it could take (this process's id and a counter).
    #[cfg(unix)]
    #[test]
    fn write_file_never_writes_through_a_planted_symlink() {
        let d = std::env::temp_dir().join(format!("reader-cli-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let victim = d.join("victim");
        std::fs::write(&victim, b"the victim's file").unwrap();
        let pid = std::process::id();
        for n in 0..1000 {
            std::os::unix::fs::symlink(&victim, d.join(format!(".out.pdf.{pid}-{n}.tmp"))).unwrap();
        }
        let out = d.join("out.pdf");
        super::write_file(&out.to_string_lossy(), b"new bytes").unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"new bytes");
        assert!(std::fs::read(&victim).unwrap() == b"the victim's file", "wrote through a planted symlink");
        let _ = std::fs::remove_dir_all(&d);
    }
}
