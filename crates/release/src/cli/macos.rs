//! macOS: a release's CLI is Anomaly's when its code signature satisfies Anomaly's Developer ID
//! requirement for `<id>.cli`, Gatekeeper finds it notarized, and it runs natively on this Mac.

use std::path::Path;
use std::process::{Command, Stdio};

/// Anomaly's Apple team, whose Developer ID signs the releases.
pub const TEAM: &str = "5NZ4Q7NXJ4";

/// A Developer ID application from Anomaly's team, with `identifier`.
pub fn requirement(identifier: &str) -> String {
    format!("anchor apple generic and identifier \"{identifier}\" and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{TEAM}\"")
}

/// Whether `binary`'s signature is intact and satisfies `requirement`.
pub fn signed(binary: &Path, requirement: &str) -> Result<(), String> {
    let out = Command::new("/usr/bin/codesign").args(["--verify", "--strict"]).arg(format!("-R={requirement}")).arg(binary).stdin(Stdio::null()).output().map_err(|e| format!("can't run codesign: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("its code signature isn't Anomaly's Developer ID: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

/// Whether Gatekeeper finds `binary` notarized. codesign's `notarized` clause needs a stapled
/// ticket, which a bare Mach-O can't hold (`sign-macos.sh`): 1.5.2's CLI fails it. Gatekeeper's
/// assessment looks the ticket up online, as when the person first runs it, and names it
/// (`source=Notarized Developer ID`); with assessments turned off it passes everything with
/// `override=security disabled`, which isn't enough.
pub fn notarized(binary: &Path) -> Result<(), String> {
    let out = Command::new("/usr/sbin/spctl").args(["--assess", "--type", "install", "-vv"]).arg(binary).stdin(Stdio::null()).output().map_err(|e| format!("can't run spctl: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() && text.lines().any(|l| l.trim() == "source=Notarized Developer ID") { Ok(()) } else { Err(format!("Gatekeeper doesn't find it notarized: {}", text.trim())) }
}

/// Whether `binary` is a Mach-O executable this Mac runs natively: thin for its architecture, or
/// universal with it.
pub fn native(binary: &Path) -> Result<(), String> {
    use std::io::Read;
    const ARM64: u32 = 0x0100_000c;
    const X86_64: u32 = 0x0100_0007;
    let wanted = if cfg!(target_arch = "aarch64") { ARM64 } else { X86_64 };
    let mut head = Vec::new();
    std::fs::File::open(binary).and_then(|f| f.take(8 + 20 * 16).read_to_end(&mut head)).map_err(|e| format!("can't read the CLI: {e}"))?;
    let word = |at: usize, big: bool| head.get(at..at + 4).map(|b| if big { u32::from_be_bytes(b.try_into().unwrap()) } else { u32::from_le_bytes(b.try_into().unwrap()) });
    let ok = match word(0, true) {
        // MH_MAGIC_64, little-endian on disk.
        Some(0xcffa_edfe) => word(4, false) == Some(wanted),
        // FAT_MAGIC: big-endian count, then 20-byte entries starting with their CPU type.
        Some(0xcafe_babe) => (0..word(4, true).unwrap_or(0).min(16) as usize).any(|i| word(8 + 20 * i, true) == Some(wanted)),
        _ => false,
    };
    if ok { Ok(()) } else { Err(format!("the CLI isn't a Mach-O executable for {}", std::env::consts::ARCH)) }
}

/// The release's check of its CLI on this Mac.
pub fn verify(binary: &Path, identifier: &str) -> Result<(), String> {
    native(binary)?;
    signed(binary, &requirement(identifier))?;
    notarized(binary)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only Anomaly's Developer ID with the CLI's identifier, notarized and native, passes (a
    /// security check: a CLI signed by anyone else, or ad hoc, never installs).
    #[test]
    fn only_anomalys_notarized_cli_passes() {
        let dir = std::env::temp_dir().join(format!("reader-release-macos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cli = dir.join("cli");
        std::fs::copy("/usr/bin/true", &cli).unwrap();
        assert!(Command::new("/usr/bin/codesign").args(["--force", "--sign", "-", "--identifier", "app.id.cli"]).arg(&cli).status().unwrap().success());
        native(&cli).unwrap();
        signed(&cli, "identifier \"app.id.cli\"").unwrap();
        assert!(signed(&cli, &requirement("app.id.cli")).is_err());
        assert!(notarized(&cli).is_err());
        assert!(verify(&cli, "app.id.cli").is_err());
        std::fs::write(&cli, b"#!/bin/sh\n").unwrap();
        assert!(native(&cli).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}