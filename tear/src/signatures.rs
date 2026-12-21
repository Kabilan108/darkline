//! Sign successive revisions of a form with the CLI's self-signed fixture. Keep each accepted
//! copy independently of the verifier's byte ranges. `--plant-bug` exports the latest document
//! instead of the selected historical revision.

use crate::common::{ok, pdf, trial_dir};
use reader_ops::Bytes;
use reader_ops::edit::{
    self, EditDoc, Op, SaveMode, SaveOptions,
    certificate::{self, Identity, LongTerm, Options, Placement, Source, TimestampServer, Trust},
    forms,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Test, TestInfo, World, expect_eq, g};

const HOST: &str = "signatures";
const BUG: &str = "signatures-export-latest";
const FIELDS: [&str; 5] = ["Alice", "Bob", "Carol", "Dan", "Eve"];
const PAGE: &str = "20 30 80 90 re f";

fn form() -> Vec<u8> {
    let refs = "5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R";
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{refs}] >> >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500] /Contents 4 0 R /Annots [{refs}] >>"),
        format!("<< /Length {} >>\nstream\n{PAGE}\nendstream", PAGE.len()),
    ];
    for (i, name) in FIELDS.iter().enumerate() {
        let y = 150 + i * 60;
        objects.push(format!("<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Sig /T ({name}) /Rect [10 {y} 210 {}] >>", y + 50));
    }
    objects.push(
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (Comment) /Rect [10 100 210 130] /DA (/Helv 11 Tf 0 g)
            /AA << /F << /S /JavaScript /JS (event.value = 'Note: ' + event.value;) >>
                   /V << /S /JavaScript /JS (if (event.value == 'Require') this.getField('Comment').required = true;) >> >> >>".into(),
    );
    pdf(&objects)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Sign {
    field: Option<String>,
    certify: Option<u8>,
    pkcs7: bool,
    file: bool,
    trust_fixture: bool,
    archive: bool,
    change: usize,
    #[serde(default)]
    edit: usize,
    #[serde(default)]
    reference: usize,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Model {
    fields: Vec<String>,
    pkcs7: Vec<bool>,
    certification: Option<u8>,
}

impl Model {
    fn accepts(&self, sign: &Sign) -> bool {
        // This trial has neither a timestamp server nor revocation evidence.
        if sign.archive || sign.certify.is_some_and(|p| !(1..=3).contains(&p) || !self.fields.is_empty()) {
            return false;
        }
        match &sign.field {
            Some(name) => self.certification != Some(1) && !self.fields.contains(name),
            None => self.certification.is_none(),
        }
    }

    fn available(&self) -> Vec<String> {
        FIELDS
            .into_iter()
            .filter(|&name| self.certification != Some(1) && !self.fields.iter().any(|f| f == name))
            .map(String::from)
            .collect()
    }
}

struct Suite;

impl Test for Suite {
    type State = Model;
    type Action = Sign;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Offline approvals and certification, exact signed revisions and detection of changed signed bytes".into()),
            max_steps: Some(5),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, Suite)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Sign>> {
        let n = w.state.fields.len();
        let mut targets = vec![(3, g::constant(None::<String>))];
        for field in FIELDS {
            let used = w.state.fields.iter().any(|f| f == field);
            targets.push((if used { 1 } else { 6 }, g::constant(field)));
        }
        vec![Choice::generated(
            "sign",
            g::object([
                ("field", g::frequency(targets)),
                (
                    "certify",
                    g::frequency(vec![(if n == 0 { 4 } else { 24 }, g::constant(None::<u8>)), (3, g::int(1, 3)), (1, g::constant(4))]),
                ),
                ("pkcs7", g::boolean()),
                ("file", g::boolean()),
                ("trust_fixture", g::boolean()),
                ("archive", g::frequency(vec![(15, g::constant(false)), (1, g::constant(true))])),
                ("change", g::int(0, n as i64 + 1)),
                ("edit", g::int(0, 3)),
                ("reference", g::int(0, 3)),
            ]),
        )]
    }

    fn act(&self, w: &mut World<'_, Model>, sign: Sign) -> Result<(), Failure> {
        let accepted = w.state.accepts(&sign);
        if accepted {
            if sign.certify.is_some() {
                w.state.certification = sign.certify;
            }
            let field = sign.field.clone().unwrap_or_else(|| {
                let created = w.state.fields.iter().filter(|f| f.starts_with("Signature")).count();
                format!("Signature{}", created + 1)
            });
            w.state.fields.push(field);
            w.state.pkcs7.push(sign.pkcs7);
        }
        w.send(HOST, (sign, accepted, w.state.clone()));
        Ok(())
    }
}

struct Session {
    dir: PathBuf,
    identity: Identity,
    root: Trust,
    copies: Vec<Vec<u8>>,
}

fn open(bytes: &[u8]) -> Result<EditDoc, Failure> {
    ok("reopen", edit::open(Arc::new(Bytes::Owned(bytes.to_vec())), None, None))
}

fn check_credential_files(dir: &Path, certificates: &Path) -> Result<(), Failure> {
    let oversized = dir.join("oversized.pem");
    ok("copy-root", fs::copy(certificates, &oversized))?;
    ok(
        "size-root",
        ok(
            "open-root",
            fs::OpenOptions::new().write(true).open(&oversized),
        )?
        .set_len((16 << 20) + 1),
    )?;
    for (path, error) in [
        (dir, "not a regular file"),
        (oversized.as_path(), "exceeds 16 MiB"),
    ] {
        for (label, result) in [
            (
                "pkcs12-input",
                Source::Pkcs12(path.into()).identities("").map(drop),
            ),
            (
                "pem-input",
                Source::Pem {
                    certificates: path.into(),
                    key: None,
                }
                .identities("")
                .map(drop),
            ),
            (
                "private-key-input",
                Source::Pem {
                    certificates: certificates.into(),
                    key: Some(path.into()),
                }
                .identities("")
                .map(drop),
            ),
            ("signer-root-input", Trust::new(Some(path), None).map(drop)),
            (
                "timestamp-root-input",
                Trust::default().with_timestamp_root(Some(path)).map(drop),
            ),
            (
                "timestamp-server-root-input",
                TimestampServer::new("http://timestamp.invalid", Some(path)).map(drop),
            ),
        ] {
            expect_eq!(
                label,
                result.is_err_and(|e| e.to_string().contains(error)),
                true
            );
        }
    }
    Ok(())
}

impl Host for Suite {
    type App = Session;
    type Action = (Sign, bool, Model);
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Session, Failure> {
        let certificates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/cli/tests/fixtures/signing/test.pem");
        let dir = trial_dir(ctx, HOST)?;
        check_credential_files(&dir, &certificates)?;
        let root = ok("fixture-root", Trust::new(Some(&certificates), None))?;
        let source = Source::Pem { certificates, key: None };
        let identity = ok("identity", source.identities(""))?.pop().ok_or_else(|| Failure::assert("identity", "missing fixture"))?;
        Ok(Session { dir, identity, root, copies: vec![form()] })
    }

    fn act(&self, app: &mut Session, (sign, accepted, model): Self::Action, ctx: &HostCtx) -> Result<(), Failure> {
        // Optional independently produced examples exercise historical timestamps
        // without putting an online timestamp service on the replay path.
        if let Some(dir) = std::env::var_os("READER_SIGNATURE_REFERENCES") {
            check_reference(Path::new(&dir), sign.reference)?;
        }
        let n = app.copies.len();
        let base = &app.copies[n - 1];
        let doc = open(base)?;
        let reason = format!("Approval {n}");
        let evidence = LongTerm { crls: vec![], ocsps: vec![], archive: true };
        let options = Options {
            identity: &app.identity,
            pin: None,
            timestamp: None,
            long_term: sign.archive.then_some(&evidence),
            pkcs7: sign.pkcs7,
            certify: sign.certify,
            placement: sign.field.map_or(Placement::Invisible, Placement::Field),
            appearance: None,
            show_details: false,
            reason: &reason,
            location: "",
            contact: "",
        };
        let bytes = if sign.file {
            let path = app.dir.join(format!("{n}.pdf"));
            let result = certificate::sign_copy(doc, &path, options);
            if !accepted {
                expect_eq!("refused-copy", result.is_err(), true);
                expect_eq!("not-published", path.exists(), false);
                return Ok(());
            }
            let (field, length) = ok("sign-copy", result)?;
            let bytes = ok("read-copy", fs::read(path))?;
            expect_eq!("copy-length", length, bytes.len() as u64);
            expect_eq!("copy-field", field, model.fields[n - 1]);
            bytes
        } else {
            let result = certificate::sign_bytes(doc, options);
            if !accepted {
                expect_eq!("refused-download", result.is_err(), true);
                return Ok(());
            }
            ok("sign-bytes", result)?
        };
        expect_eq!("incremental", bytes.starts_with(base), true);
        app.copies.push(bytes);
        let latest = &app.copies[n];
        if let Some(level) = model.certification {
            check_edit(latest, level, sign.edit)?;
        }
        let doc = open(latest)?;
        expect_eq!("certification", forms::certification(&doc), model.certification);
        expect_eq!("available-fields", certificate::unsigned_fields(&doc), model.available());
        app.check(&doc, &model, sign.trust_fixture, None, ctx.bug.as_deref() == Some(BUG))?;
        check_redrawn(latest, &model)?;

        // Change a single digit without shifting offsets. The page affects all signatures;
        // a reason affects that revision and those following it, never earlier ones.
        let marker = if sign.change == 0 { PAGE.to_string() } else { format!("Approval {}", sign.change.min(n)) };
        let mut changed = latest.clone();
        let start =
            changed.windows(marker.len()).position(|w| w == marker.as_bytes()).ok_or_else(|| Failure::assert("signed-text", &marker))?;
        let at = if sign.change == 0 { start } else { start + marker.len() - 1 };
        changed[at] ^= 1;
        app.check(&open(&changed)?, &model, sign.trust_fixture, Some(at), false)
    }

    fn observe(&self, _: &Session, _: &HostCtx) -> Option<()> {
        Some(())
    }
}

impl Session {
    fn check(&self, doc: &EditDoc, model: &Model, trust_fixture: bool, changed: Option<usize>, bug: bool) -> Result<(), Failure> {
        let unchecked = Trust::default();
        let reports = ok("verify", certificate::verify(doc, if trust_fixture { &self.root } else { &unchecked }))?;
        expect_eq!("signature-count", reports.len(), model.fields.len());
        for (i, field) in model.fields.iter().enumerate() {
            let report = reports.iter().find(|r| r.field == *field).ok_or_else(|| Failure::assert("missing-signature", field))?;
            let original = &self.copies[i + 1];
            let affected = changed.is_some_and(|at| at < original.len());
            let v = &report.verification;
            let filter = if model.pkcs7[i] { "adbe.pkcs7.detached" } else { "ETSI.CAdES.detached" };
            expect_eq!("subfilter", report.subfilter.as_deref(), Some(filter));
            expect_eq!("offline-revocation", v.revocation.as_str(), "not_checked");
            expect_eq!("offline-ltv", v.ltv || report.document_timestamp, false);
            expect_eq!("signed-length", report.signed_bytes, Some(original.len() as u64));
            let later = &model.fields[i + 1..];
            expect_eq!("later-revision", report.later_revision, Some(!later.is_empty()));
            expect_eq!("coverage", report.coverage.as_str(), if later.is_empty() { "entire_document" } else { "signed_revision" });
            expect_eq!("trailing-bytes", report.trailing_bytes, Some(0));
            expect_eq!("certifier", report.doc_mdp, if i == 0 { model.certification } else { None });
            expect_eq!("has-changes", report.changes.is_some(), !later.is_empty());
            if let Some(changes) = &report.changes {
                expect_eq!("revision-count", changes.later_revisions, later.len());
                expect_eq!("later-signatures", changes.signatures.len(), later.len());
                expect_eq!("later-fields", later.iter().all(|name| changes.signatures.contains(name)), true);
                expect_eq!(
                    "permissions",
                    changes.permissions.as_str(),
                    if report.doc_mdp.is_some() { "permitted" } else { "unrestricted" }
                );
                expect_eq!("offline-evidence", changes.dss || !changes.document_timestamps.is_empty(), false);
            }
            expect_eq!("content-changed", v.content_changed, Some(affected));
            expect_eq!("integrity", v.integrity.as_str(), if affected { "invalid" } else { "valid" });
            expect_eq!("valid", report.valid(), !affected);
            if affected {
                expect_eq!("changed-unavailable", report.signed_version(doc).is_err(), true);
                continue;
            }
            expect_eq!("signer", v.fingerprint.as_ref(), Some(&self.identity.fingerprint));
            expect_eq!("offline-trust", v.trust.as_str(), if trust_fixture { "trusted" } else { "not_checked" });
            expect_eq!("trust-source", v.trust_reason.as_deref(), trust_fixture.then_some("explicit_root"));
            expect_eq!("offline-timestamp", v.timestamp.as_str(), "absent");
            expect_eq!("reason", report.reason, Some(format!("Approval {}", i + 1)));
            let extracted = if bug { self.copies.last().unwrap().clone() } else { ok("extract", report.signed_version(doc))? };
            expect_eq!("exact-signed-version", extracted == *original, true);
        }
        Ok(())
    }
}

// A later revision that rotates every page through the page-tree node they inherit from,
// or frees the page's content stream (a freed object reads as null in the current
// revision), redraws the page: under a certification that is forbidden.
fn check_redrawn(latest: &[u8], model: &Model) -> Result<(), Failure> {
    let src = ok("source", reader_ops::pdf::Source::open(Arc::new(Bytes::Owned(latest.to_vec())), None, 0))?;
    let prev = src.trailer.startxref.ok_or_else(|| Failure::assert("startxref", "missing"))?;
    let (size, at) = (src.trailer.size, latest.len());
    let tail = |xref: usize| format!("trailer\n<< /Size {size} /Root 1 0 R /Prev {prev} >>\nstartxref\n{xref}\n%%EOF\n");
    let mut rotated = latest.to_vec();
    rotated.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /Rotate 90 >>\nendobj\n");
    let xref = rotated.len();
    rotated.extend_from_slice(format!("xref\n2 1\n{at:010} 00000 n\r\n{}", tail(xref)).as_bytes());
    let mut freed = latest.to_vec();
    freed.extend_from_slice(format!("xref\n4 1\n0000000000 65535 f\r\n{}", tail(at)).as_bytes());
    for bytes in [rotated, freed] {
        let reports = ok("verify-redrawn", certificate::verify(&open(&bytes)?, &Trust::default()))?;
        expect_eq!("redrawn-count", reports.len(), model.fields.len());
        for report in &reports {
            let changes = report.changes.as_ref().ok_or_else(|| Failure::assert("redrawn-changes", &report.field))?;
            expect_eq!("redrawn-page", changes.page_content, true);
            expect_eq!("redrawn-permissions", changes.permissions.as_str(), if report.doc_mdp.is_some() { "forbidden" } else { "unrestricted" });
        }
    }
    Ok(())
}

// A certification whose /P is present but not 1, 2 or 3 (here 4, written in place of the
// signer's level) grants no edit: not the most permissive level the value is closest to.
fn check_malformed_level(bytes: &[u8], level: u8) -> Result<(), Failure> {
    let written = format!("/TransformParams<</Type/TransformParams/P {level}/");
    let at = bytes.windows(written.len()).position(|w| w == written.as_bytes()).ok_or_else(|| Failure::assert("certification-level", &written))?;
    let mut malformed = bytes.to_vec();
    malformed[at + written.len() - 2] = b'4';
    let mut doc = open(&malformed)?;
    expect_eq!("malformed-level", forms::certification(&doc), Some(1));
    let field = forms::fields(&doc).into_iter().find(|f| f.name == "Comment").ok_or_else(|| Failure::assert("missing-field", "Comment"))?;
    ok("malformed-fill", doc.apply(Op::SetFields { values: vec![(field.field, forms::Value::Text("Accepted".into()))] }))?;
    expect_eq!("malformed-fill-refused", doc.requires_signed_copy(), true);
    Ok(())
}

// Branch from, rather than replace, the live copy. The certification policy
// governs a form fill from P2, but a new comment only from P3.
fn check_edit(bytes: &[u8], level: u8, edit: usize) -> Result<(), Failure> {
    check_malformed_level(bytes, level)?;
    let mut doc = open(bytes)?;
    let annotate = edit == 0;
    let permitted = if annotate {
        let markup = edit::annots::Markup { shape: edit::annots::Shape::Note([260.0, 100.0]), ..Default::default() };
        ok("annotate", doc.apply(Op::AddMarkup { page: 0, markup, id: "review".into(), date: "D:20261220000000Z".into() }))?;
        level == 3
    } else if edit == 1 {
        let field =
            forms::fields(&doc).into_iter().find(|f| f.name == "Comment").ok_or_else(|| Failure::assert("missing-field", "Comment"))?;
        ok("fill", doc.apply(Op::SetFields { values: vec![(field.field, forms::Value::Text("Accepted".into()))] }))?;
        level >= 2
    } else {
        // The format script draws a value; changing a field flag is authoring.
        let value = if edit == 2 { "Accepted" } else { "Require" };
        let fill = reader_js::fill(&mut doc, &[("Comment".into(), forms::Value::Text(value.into()))], &Default::default());
        if level == 1 {
            expect_eq!("read-only-script", fill.is_err(), true);
            return Ok(());
        }
        ok("scripted-fill", fill)?;
        edit == 2
    };
    let result = doc.to_bytes(&SaveOptions { mode: SaveMode::Incremental, ..Default::default() });
    expect_eq!("certified-edit", result.is_ok(), permitted);
    if let Ok(copy) = result {
        expect_eq!("edit-preserves-revision", copy.starts_with(bytes), true);
        let reports = ok("inspect-edits", certificate::verify(&open(&copy)?, &Trust::default()))?;
        let certifier = reports.iter().find(|s| s.doc_mdp.is_some()).ok_or_else(|| Failure::assert("certifier", "absent"))?;
        let changes = certifier.changes.as_ref().ok_or_else(|| Failure::assert("edit-report", "absent"))?;
        expect_eq!("edit-permissions", changes.permissions.as_str(), "permitted");
        expect_eq!("annotated", changes.annotations, annotate);
        expect_eq!("filled", changes.form_fields.iter().any(|f| f == "Comment"), !annotate);
    }
    Ok(())
}

fn check_reference(dir: &Path, index: usize) -> Result<(), Failure> {
    let profile = ["pkcs7", "b-t", "b-lt", "b-lta"][index];
    let root = dir.join("root.pem");
    let trust = ok("reference-trust", Trust::new(Some(&root), Some(&root)))?;
    let bytes = ok("reference-pdf", fs::read(dir.join(format!("{profile}.pdf"))))?;
    let doc = open(&bytes)?;
    let reports = ok("reference-check", certificate::verify(&doc, &trust))?;
    expect_eq!("reference-count", reports.len(), if index == 3 { 2 } else { 1 });
    for report in reports {
        let v = &report.verification;
        expect_eq!("reference-integrity", report.valid(), true);
        expect_eq!("reference-trusted", v.trust.as_str(), "trusted");
        expect_eq!("reference-timestamp", v.timestamp.as_str(), if index == 0 { "absent" } else { "valid" });
        if !report.document_timestamp {
            expect_eq!("reference-ltv", v.ltv, index >= 2);
            expect_eq!("reference-crl", v.revocation == "good", index >= 2);
            expect_eq!("reference-archive", report.changes.as_ref().is_some_and(|c| !c.document_timestamps.is_empty()), index == 3);
        }
        let original = ok("reference-extract", report.signed_version(&doc))?;
        expect_eq!("reference-prefix", bytes.starts_with(&original), true);
    }
    Ok(())
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(Suite)]
}
