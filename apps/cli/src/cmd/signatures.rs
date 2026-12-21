//! Verify each signed revision, including signatures followed by later updates.
use crate::{
    Global, confine,
    input::Input,
    out::{Fail, line, print_json, schema},
    secret::PasswordArgs,
};
use clap::Args;
use reader_ops::edit::certificate::{self, SignatureReport, Trust};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::Path;

#[derive(Args)]
pub struct SignaturesArgs {
    /// PDF to verify, or `-` for standard input.
    file: String,
    #[command(flatten)]
    password: PasswordArgs,
    /// Trust this PEM or DER root for signer certificates. By default verify uses the system trust store.
    #[arg(long, value_name = "FILE")]
    trust_root: Option<String>,
    /// Verify timestamps against this PEM or DER root instead of the bundled roots.
    #[arg(long, value_name = "FILE")]
    timestamp_root: Option<String>,
    /// Extract the exact revision covered by signature NUMBER, starting at 1 in report order.
    /// Requires intact signed bytes. Extraction does not establish signer trust.
    #[arg(long, value_name = "NUMBER", requires = "output")]
    signed_version: Option<usize>,
    /// New PDF for --signed-version. Never overwrites an existing file.
    #[arg(short, long, value_name = "PATH", requires = "signed_version")]
    output: Option<String>,
}

/// `reader.signatures/1`
#[derive(Serialize, JsonSchema)]
pub struct SignaturesDoc {
    schema: String,
    file: String,
    signatures: Vec<SignatureReport>,
    /// Only for verify: at least one signature, and all are valid and trusted.
    #[serde(skip_serializing_if = "Option::is_none")]
    verified: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extracted: Option<Extracted>,
}

#[derive(Serialize, JsonSchema)]
struct Extracted {
    /// Signature number, counting from 1 in report order.
    signature: usize,
    path: String,
    bytes: u64,
}

pub fn run(a: &SignaturesArgs, g: &Global, strict: bool) -> Result<(), Fail> {
    for path in a.trust_root.iter().chain(&a.timestamp_root) {
        confine::read(path)?;
    }
    let timestamp_root = a.timestamp_root.as_deref().map(Path::new);
    let trust = if !strict && a.trust_root.is_none() {
        Trust::default().with_timestamp_root(timestamp_root)
    } else {
        Trust::new(a.trust_root.as_deref().map(Path::new), timestamp_root)
    }
    .map_err(|e| Fail::usage(format!("verification root: {e}")))?;
    let password = a.password.get()?;
    let input = Input::open(&a.file, password)?;
    let signatures = certificate::verify_bytes(input.bytes.clone(), password, &trust).map_err(|e| Fail::from(e).file(&a.file))?;
    let valid =
        (!strict || !signatures.is_empty()) && signatures.iter().all(|sig| sig.valid() && (!strict || sig.verification.trust == "trusted"));
    let extracted = if let (Some(number), Some(path)) = (a.signed_version, &a.output) {
        let signature = number.checked_sub(1).and_then(|i| signatures.get(i)).ok_or_else(|| {
            Fail::usage(format!("signature {number} does not exist")).hint("use a signature number from the report, starting at 1")
        })?;
        if signature.verification.integrity == "valid" {
            let doc = super::edit::open(&input, password)?;
            let bytes = signature.signed_version(&doc).map_err(|e| Fail::from(e).file(&a.file))?;
            crate::write::write_new_file(path, &bytes)?;
            Some(Extracted { signature: number, path: path.clone(), bytes: bytes.len() as u64 })
        } else {
            None
        }
    } else {
        None
    };
    if g.json {
        print_json(&SignaturesDoc {
            schema: schema("signatures"),
            file: a.file.clone(),
            signatures,
            verified: strict.then_some(valid),
            extracted,
        })?;
    } else if signatures.is_empty() {
        line("No signatures.")?;
    } else {
        for (i, signature) in signatures.iter().enumerate() {
            show(i + 1, signature)?;
        }
        if let Some(out) = extracted {
            line(format!("Wrote signature {}’s revision to {} ({} bytes).", out.signature, out.path.escape_debug(), out.bytes))?;
        } else if a.signed_version.is_some() {
            line("No revision written. The selected signature’s integrity could not be verified.")?;
        }
    }
    if valid { Ok(()) } else { Err(Fail { reported: true, ..Fail::new("verification_failed", 1, "") }) }
}

fn show(number: usize, s: &SignatureReport) -> Result<(), Fail> {
    let v = &s.verification;
    // A field name or reason supplied by the PDF must not print a second status line.
    let detail = |label: &str, value: &str| line(format!("  {label:<21} {}", value.escape_debug()));
    line(format!("Signature {number} · field {}", s.field.escape_debug()))?;
    if s.document_timestamp {
        detail("Type", "Document timestamp")?;
    }
    detail("Integrity", &v.integrity)?;
    detail("Coverage", &s.coverage)?;
    if let Some(bytes) = s.trailing_bytes.filter(|&n| n != 0) {
        detail("Trailing bytes", &bytes.to_string())?;
    }
    if let Some(changes) = &s.changes {
        detail("Later changes", &changes.permissions)?;
        detail("Later revisions", &changes.later_revisions.to_string())?;
        for (label, fields) in [
            ("New signatures", &changes.signatures),
            ("Document timestamps", &changes.document_timestamps),
            ("Changed fields", &changes.form_fields),
            ("Changed locked fields", &changes.locked_fields),
        ] {
            if !fields.is_empty() {
                detail(label, &fields.join(", "))?;
            }
        }
        for (label, changed) in [
            ("Page content", changes.page_content),
            ("Annotations", changes.annotations),
            ("Validation evidence", changes.dss),
            ("Other content", changes.other),
        ] {
            if changed {
                detail(label, "changed")?;
            }
        }
    }
    if let Some(range) = s.byte_range {
        detail("Byte range", &format!("{range:?}"))?;
    }
    if let Some(level) = s.doc_mdp {
        detail("Certification", &format!("DocMDP {level}"))?;
    }
    if let Some(bytes) = s.signed_bytes {
        detail("Signed bytes", &bytes.to_string())?;
    }
    detail(
        "Later revision",
        match s.later_revision {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        },
    )?;
    if let Some(cert) = &v.certificate {
        detail("Issuer", &cert.issuer)?;
        detail("Serial number", &cert.serial)?;
        detail("Valid from", &cert.not_before)?;
        detail("Expires", &cert.not_after)?;
    }
    if let Some(allowed) = v.certificate_usage {
        detail("Document signing", if allowed { "permitted" } else { "not permitted" })?;
    }
    if let Some(valid) = v.certificate_valid {
        let label = match v.certificate_time_source.as_deref() {
            Some("timestamp") => "Valid at timestamp",
            Some("signing_time") => "Valid at claimed time",
            _ => "Valid now",
        };
        detail(label, if valid { "yes" } else { "no" })?;
    }
    detail("Signer trust", if v.trust == "not_checked" { "not checked" } else { &v.trust })?;
    if let Some(reason) = &v.trust_reason {
        detail("Trust reason", reason)?;
    }
    if v.trust != "not_checked" {
        detail("Chain checked at", if v.timestamp == "valid" { "timestamp" } else { "current time" })?;
        detail("Revocation", &v.revocation)?;
        if v.ltv {
            detail("Long-term evidence", "verified")?;
        }
    }
    detail("Timestamp", if v.timestamp == "not_checked" { "not checked" } else { &v.timestamp })?;
    for (label, value) in [
        ("Subfilter", &s.subfilter),
        ("Timestamp time", &v.timestamp_time),
        ("Timestamp provider", &v.timestamp_provider),
        ("Signer", &v.signer),
        ("SHA-256 fingerprint", &v.fingerprint),
        ("Claimed signing time", &v.signing_time),
        ("Time source", &v.signing_time_source),
        ("Reason", &s.reason),
        ("Location", &s.location),
        ("Contact", &s.contact),
        ("Error", &v.error),
    ] {
        if let Some(value) = value {
            detail(label, value)?;
        }
    }
    for subject in &v.chain {
        detail("Embedded certificate", subject)?;
    }
    Ok(())
}
