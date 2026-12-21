use super::{EditDoc, Options, Trust, Verification};
use crate::pdf::{Obj, parse::P};
use crate::util::{Bytes, decode_text, invalid, pdf_date};
use hayro_interpret::hayro_syntax::object::{Array, Dict, FromBytes, MaybeRef, Name, Null, String as PdfString};
use reader_core::Result;
use reader_sign::DocumentHashes;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path, sync::Arc};

mod changes;
pub use changes::{Changes, FieldLock};

#[derive(Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SignatureReport {
    pub field: String,
    pub document_timestamp: bool,
    pub subfilter: Option<String>,
    /// The two offset/length pairs, excluding only this signature's /Contents.
    pub byte_range: Option<[u64; 4]>,
    /// Length of the signed revision, including the /Contents reservation.
    pub signed_bytes: Option<u64>,
    /// entire_document, signed_revision, trailing_data or unknown.
    pub coverage: String,
    /// Unknown when the signed revision or its link to the current file cannot be established.
    pub later_revision: Option<bool>,
    /// Bytes after the signed revision that could not be accounted for as incremental updates.
    pub trailing_bytes: Option<u64>,
    /// Certification permission level in the signed revision.
    pub doc_mdp: Option<u8>,
    pub field_locks: Vec<FieldLock>,
    /// Difference between the signed revision and the current one, when distinct.
    pub changes: Option<Changes>,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub contact: Option<String>,
    #[serde(flatten)]
    pub verification: Verification,
    #[serde(skip)]
    signature_hash: Option<[u8; 32]>,
    // Rechecking a document timestamp during extraction needs the same TSA root.
    #[serde(skip)]
    timestamp_trust: Option<Arc<Trust>>,
}

impl SignatureReport {
    /// Integrity of the signed bytes is reported independently of later modifications.
    pub fn valid(&self) -> bool {
        self.verification.valid()
            && self.later_revision.is_some()
            && self.changes.as_ref().is_none_or(|c| matches!(c.permissions.as_str(), "unrestricted" | "permitted"))
    }

    /// Return only the verified revision. An unchecked or untrusted signer is still
    /// allowed for inspection. No trust decision is implied by a successful read.
    pub fn signed_version(&self, doc: &EditDoc) -> Result<Vec<u8>> {
        let src = saved_source(doc)?;
        let unavailable = || invalid("the selected signature does not cover an intact PDF revision");
        let hash = self.signature_hash.filter(|_| self.verification.integrity == "valid").ok_or_else(unavailable)?;
        let length = self.signed_bytes.and_then(|n| usize::try_from(n).ok()).ok_or_else(unavailable)?;
        let prefix = src.data().get(..length).ok_or_else(unavailable)?;
        // A mapped file can change after verification. Check a private copy of the
        // exact bytes we return, and require the same signature to be reachable
        // from that revision's own catalog, even if a later update renamed a field.
        let bytes = Arc::new(Bytes::Owned(prefix.to_vec()));
        {
            let revision = crate::edit::open(bytes.clone(), src.password(), None)?;
            let source = saved_source(&revision)?;
            if source.trailer.startxref.is_none() {
                return Err(unavailable());
            }
            let entry = signatures(source)?
                .into_iter()
                .find(|e| e.sig.as_ref().is_some_and(|sig| Sha256::digest(sig.data())[..] == hash))
                .ok_or_else(unavailable)?;
            let mut hashes = DocumentHashes::new(source.data(), &|_| {});
            let checked = check(&revision, &mut hashes, self.timestamp_trust.as_deref().unwrap_or(&Trust::default()), entry);
            if checked.verification.integrity != "valid" || checked.signed_bytes != self.signed_bytes {
                return Err(unavailable());
            }
        }
        let Some(Bytes::Owned(bytes)) = Arc::into_inner(bytes) else { return Err(unavailable()) };
        Ok(bytes)
    }
}

fn open_for_verification(bytes: Arc<Bytes>, password: Option<&str>) -> Result<EditDoc> {
    Ok(EditDoc::open(Arc::new(crate::pdf::Source::for_verification(bytes, password)?)))
}

pub fn verify_bytes(bytes: Arc<Bytes>, password: Option<&str>, trust: &Trust) -> Result<Vec<SignatureReport>> {
    verify(&open_for_verification(bytes, password)?, trust)
}

pub fn verify(doc: &EditDoc, trust: &Trust) -> Result<Vec<SignatureReport>> {
    let dss = super::validation::evidence(doc, trust);
    let mut reports = inspect(doc, dss.as_ref().unwrap_or(trust), None)?;
    // Keep the caller's trust settings for extraction, not a copy of the DSS.
    let mut timestamp_trust = None;
    for report in reports.iter_mut().filter(|r| r.document_timestamp) {
        report.timestamp_trust = Some(timestamp_trust.get_or_insert_with(|| Arc::new(trust.clone())).clone());
    }
    Ok(reports)
}

pub(super) fn check_copy(path: &Path, original: &EditDoc, field: &str, length: u64, options: &Options<'_>) -> Result<()> {
    let doc = open_for_verification(Arc::new(Bytes::open(path)?), None)?;
    let last = crate::pdf::Source::check_parsed(&doc.sources[0].pdf, original.expected_pages()).map_err(invalid)?;
    if last < original.source(0).data().len() as u64 {
        return Err(invalid("the signed copy is missing its incremental cross-reference data"));
    }
    check_new(&doc, field, length, options)
}

pub(super) fn check_bytes(bytes: Vec<u8>, field: &str, options: &Options<'_>) -> Result<Vec<u8>> {
    let length = bytes.len() as u64;
    let bytes = Arc::new(Bytes::Owned(bytes));
    {
        let doc = crate::edit::open(bytes.clone(), None, None)?;
        check_new(&doc, field, length, options)?;
    }
    let Some(Bytes::Owned(bytes)) = Arc::into_inner(bytes) else { return Err(invalid("cannot recover the signed copy")) };
    Ok(bytes)
}

fn check_new(doc: &EditDoc, field: &str, length: u64, options: &Options<'_>) -> Result<()> {
    let reports = inspect(doc, &Trust::for_signing(options.timestamp), Some(field))?;
    let [report] = reports.as_slice() else { return Err(invalid("cannot identify the new signature in the signed copy")) };
    let expected = if options.pkcs7 { "adbe.pkcs7.detached" } else { "ETSI.CAdES.detached" };
    if !report.valid()
        || report.later_revision != Some(false)
        || report.signed_bytes != Some(length)
        || report.subfilter.as_deref() != Some(expected)
        || report.doc_mdp != options.certify
        || (options.certify.is_some() && super::forms::certification(doc) != options.certify)
        || (options.timestamp.is_some() && report.verification.timestamp != "valid")
        || report.verification.fingerprint.as_deref() != Some(options.identity.fingerprint.as_str())
    {
        return Err(invalid("the signed copy did not pass verification"));
    }
    Ok(())
}

fn saved_source(doc: &EditDoc) -> Result<&crate::pdf::Source> {
    let [src] = doc.sources.as_slice() else { return Err(invalid("verification requires a saved PDF")) };
    if doc.has_overlay() || !doc.st.objs.is_empty() || doc.st.info.is_some() {
        return Err(invalid("save and reopen the edited PDF before verifying signatures"));
    }
    Ok(src)
}

struct Entry<'a> {
    field: String,
    sig: Option<Dict<'a>>,
    lock: Option<Dict<'a>>,
}

fn signatures(src: &crate::pdf::Source) -> Result<Vec<Entry<'_>>> {
    let root = src.root();
    let catalog = src.hayro_dict(root.num, root.gn).ok_or_else(|| invalid("cannot read the PDF catalog"))?;
    Scan::collect(catalog)
}

fn inspect(doc: &EditDoc, trust: &Trust, only: Option<&str>) -> Result<Vec<SignatureReport>> {
    let src = saved_source(doc)?;
    let consumed = |chunk: &[u8]| src.release(chunk);
    let mut hashes = DocumentHashes::new(src.data(), &consumed);
    let entries = signatures(src)?;
    if !entries.is_empty() {
        src.will_need(src.data());
    }
    Ok(entries
        .into_iter()
        .filter(|entry| only.is_none_or(|name| name == entry.field))
        .map(|entry| check(doc, &mut hashes, trust, entry))
        .collect())
}

#[derive(Default)]
struct Scan<'a> {
    fields: HashSet<usize>,
    signatures: HashSet<usize>,
    found: Vec<Entry<'a>>,
}

impl<'a> Scan<'a> {
    fn collect(catalog: Dict<'a>) -> Result<Vec<Entry<'a>>> {
        let mut scan = Self::default();
        if let Some(fields) = catalog.get::<Dict<'_>>(b"AcroForm").and_then(|a| a.get::<Array<'_>>(b"Fields")) {
            for field in fields.iter::<Dict<'_>>() {
                scan.field(field, "", false, None, 0)?;
            }
        }
        if let Some(perms) = catalog.get::<Dict<'_>>(b"Perms")
            && perms.contains_key(b"DocMDP")
        {
            scan.signature(&perms, b"DocMDP", "DocMDP".into(), None);
        }
        Ok(scan.found)
    }

    fn field(&mut self, field: Dict<'a>, parent: &str, inherited: bool, lock: Option<Dict<'a>>, depth: usize) -> Result<()> {
        if !self.fields.insert(field.data().as_ptr().addr()) {
            return Ok(());
        }
        if depth > 64 || self.fields.len() > 100_000 {
            return Err(invalid("the PDF field tree is too large to verify"));
        }
        let name = match field.get::<PdfString<'_>>(b"T") {
            Some(t) if !parent.is_empty() => format!("{parent}.{}", decode_text(t.as_bytes())),
            Some(t) => decode_text(t.as_bytes()),
            None => parent.to_string(),
        };
        let sig = field.get::<Name<'_>>(b"FT").map_or(inherited, |ft| ft.as_str() == "Sig");
        let lock = field.get::<Dict<'_>>(b"Lock").or(lock);
        if sig && field.contains_key(b"V") {
            self.signature(&field, b"V", name.clone(), lock.clone());
        }
        if let Some(kids) = field.get::<Array<'_>>(b"Kids") {
            for child in kids.iter::<Dict<'_>>() {
                self.field(child, &name, sig, lock.clone(), depth + 1)?;
            }
        }
        Ok(())
    }

    fn signature(&mut self, holder: &Dict<'a>, key: &[u8], field: String, lock: Option<Dict<'a>>) {
        if matches!(holder.get_raw::<Null>(key), Some(MaybeRef::NotRef(_))) {
            return;
        }
        let sig = holder.get::<Dict<'_>>(key);
        // The certification signature is usually also a field value.
        if let Some(sig) = &sig
            && !self.signatures.insert(sig.data().as_ptr().addr())
        {
            return;
        }
        self.found.push(Entry { field, sig, lock });
    }
}

fn check(doc: &EditDoc, hashes: &mut DocumentHashes<'_>, trust: &Trust, entry: Entry<'_>) -> SignatureReport {
    let mut report = SignatureReport {
        field: entry.field,
        document_timestamp: false,
        subfilter: None,
        byte_range: None,
        signed_bytes: None,
        coverage: "unknown".into(),
        later_revision: None,
        trailing_bytes: None,
        doc_mdp: None,
        field_locks: vec![],
        changes: None,
        reason: None,
        location: None,
        contact: None,
        verification: Verification::invalid("malformed signature dictionary"),
        signature_hash: None,
        timestamp_trust: None,
    };
    if let Some(sig) = entry.sig {
        report.verification = check_signature(doc, hashes, trust, &sig, entry.lock.as_ref(), &mut report);
    }
    report
}

fn check_signature(
    doc: &EditDoc,
    hashes: &mut DocumentHashes<'_>,
    trust: &Trust,
    sig: &Dict<'_>,
    lock: Option<&Dict<'_>>,
    report: &mut SignatureReport,
) -> Verification {
    let bytes = doc.sources[0].data();
    let text = |key: &[u8]| match sig.get_raw::<PdfString<'_>>(key) {
        Some(MaybeRef::NotRef(s)) => Some(decode_text(s.as_bytes())),
        _ => None,
    };
    report.reason = text(b"Reason");
    report.location = text(b"Location");
    report.contact = text(b"ContactInfo");
    if let Some(MaybeRef::NotRef(name)) = sig.get_raw::<Name<'_>>(b"SubFilter") {
        report.subfilter = Some(name.as_str().to_owned());
        report.document_timestamp = name.as_str() == "ETSI.RFC3161";
    }
    let c = match coverage(bytes, sig.data()) {
        Ok(c) => c,
        Err(msg) => return Verification::invalid(msg),
    };
    report.byte_range = Some([0, c.left as u64, c.right as u64, (c.end - c.right) as u64]);
    report.signed_bytes = Some(c.end as u64);
    if !changes::describe(doc, sig, lock, c.end, report) {
        return Verification::invalid("cannot identify the signature in its signed revision");
    }
    let parts = [&bytes[..c.left], &bytes[c.right..c.end]];
    report.signature_hash = Some(Sha256::digest(sig.data()).into());
    let cades = match report.subfilter.as_deref() {
        Some("ETSI.CAdES.detached") => true,
        Some("adbe.pkcs7.detached") => false,
        Some("ETSI.RFC3161") => return reader_sign::verify_document_timestamp(c.cms.as_bytes(), &parts, trust),
        _ => return Verification::unsupported("unsupported PDF signature subfilter"),
    };
    reader_sign::verify(c.cms.as_bytes(), hashes, &parts, text(b"M").map(|m| pdf_date(&m)), cades, trust)
}

struct Coverage<'a> {
    left: usize,
    right: usize,
    end: usize,
    cms: PdfString<'a>,
}

// Locate the actual top-level /Contents token in the resolved dictionary. Looking
// for a copy of the CMS or for the text "/Contents" can match a different object,
// a comment or a string, leaving an arbitrary part of the document unsigned.
fn coverage<'a>(bytes: &[u8], raw: &'a [u8]) -> std::result::Result<Coverage<'a>, &'static str> {
    const DICT: &str = "malformed PDF signature dictionary";
    const RANGE: &str = "invalid signature byte range";
    const CONTENTS: &str = "invalid signature contents";
    let offset = raw.as_ptr().addr().checked_sub(bytes.as_ptr().addr()).ok_or(DICT)?;
    if offset > bytes.len() || raw.len() > bytes.len() - offset || !raw.starts_with(b"<<") || raw.len() > 16 << 20 {
        return Err(DICT);
    }
    let mut p = P::new(raw, 2);
    let mut keys = HashSet::new();
    let mut range = None;
    let mut contents = None;
    loop {
        p.skip_ws();
        if p.peek_word(b">>") && p.i + 2 == raw.len() {
            break;
        }
        let Some(Obj::Name(key)) = p.obj(0, 0) else { return Err(DICT) };
        p.skip_ws();
        match key.as_slice() {
            b"ByteRange" => {
                if !p.peek_word(b"[") {
                    return Err(RANGE);
                }
                p.i += 1;
                let mut values = [0usize; 4];
                for value in &mut values {
                    *value = usize::try_from(p.uint().ok_or(RANGE)?).map_err(|_| RANGE)?;
                }
                p.skip_ws();
                if !p.peek_word(b"]") {
                    return Err(RANGE);
                }
                p.i += 1;
                range = Some(values);
            }
            b"Contents" => {
                let start = p.i;
                if !p.peek_word(b"<") {
                    return Err(CONTENTS);
                }
                p.i += raw[start..].iter().position(|b| *b == b'>').ok_or(CONTENTS)? + 1;
                let cms = PdfString::from_bytes(&raw[start..p.i]).ok_or(CONTENTS)?;
                contents = Some((offset + start, offset + p.i, cms));
            }
            _ => {
                p.obj(0, 0).ok_or(DICT)?;
            }
        }
        if !keys.insert(key) {
            return Err(DICT);
        }
    }
    let (left, right, cms) = contents.ok_or(CONTENTS)?;
    let Some([0, from, to, len]) = range else { return Err(RANGE) };
    if from != left || to != right {
        return Err("the signature byte range must exclude exactly its contents");
    }
    let end = right.checked_add(len).filter(|&n| n >= offset + raw.len() && n <= bytes.len()).ok_or(RANGE)?;
    revision_xref(&bytes[..end]).ok_or(RANGE)?;
    Ok(Coverage { left, right, end, cms })
}

fn revision_xref(revision: &[u8]) -> Option<u64> {
    let tail = &revision[revision.len().saturating_sub(4096)..];
    let trailer = tail.trim_ascii_end().strip_suffix(b"%%EOF")?;
    let xref = trailer.windows(9).rposition(|s| s == b"startxref")?;
    let number = &trailer[xref + 9..];
    if !number.first().is_some_and(u8::is_ascii_whitespace) || !number.last().is_some_and(u8::is_ascii_whitespace) {
        return None;
    }
    let pos = std::str::from_utf8(number.trim_ascii()).ok()?.parse::<usize>().ok()?;
    (pos < revision.len() - tail.len() + xref).then_some(pos as u64)
}
