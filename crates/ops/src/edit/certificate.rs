//! A certificate signature belongs to one revision, never to the undo log. Sign a
//! snapshot of the current edits, leaving both the original and the session alone.

#![forbid(unsafe_code)]

use super::{EditDoc, PageGeom, SaveMode, SaveOptions, SaveReport, annots, catalog_of, forms, pages, put_sub, rect_obj, sign, sub_dict};
use crate::pdf::{Dict, Obj, Ref, durable};
use crate::util::{encode_text, invalid};
use reader_core::{Error, ErrorKind, Result};
pub use reader_sign::{Algorithm, CertificateInfo, Identity, NoIdentities, Source, TimestampServer, Token, Trust, Verification, create_local, tokens};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::Path,
};

mod appearance;
mod validation;

mod verify;
pub use verify::{SignatureReport, verify, verify_bytes};

#[derive(Clone)]
pub enum Placement {
    Invisible,
    New { page: usize, rect: [f64; 4] },
    Field(String),
}

/// Validation material supplied by the caller. No URL is taken from a document or certificate.
pub struct LongTerm {
    pub crls: Vec<Vec<u8>>,
    /// DER OCSP responses signed by the issuing CA.
    pub ocsps: Vec<Vec<u8>>,
    pub archive: bool,
}

pub struct Options<'a> {
    /// Certify the first revision with DocMDP permission 1, 2 or 3.
    pub certify: Option<u8>,
    /// Compatibility format for workflows that require legacy detached PKCS#7.
    pub pkcs7: bool,
    pub long_term: Option<&'a LongTerm>,
    pub identity: &'a Identity,
    pub pin: Option<&'a str>,
    pub timestamp: Option<&'a TimestampServer>,
    pub placement: Placement,
    pub appearance: Option<&'a sign::Signature>,
    pub reason: &'a str,
    pub location: &'a str,
    pub contact: &'a str,
    /// Draw the signer, signing time, reason and location. Contact stays in the dictionary.
    pub show_details: bool,
}

pub fn unsigned_fields(doc: &EditDoc) -> Vec<String> {
    let fields = forms::fields(doc);
    unsigned_indices(doc, &fields).into_iter().map(|i| fields[i].name.clone()).collect()
}

/// Check field locks once when loading a form or changing its revision. A field can
/// accept an invisible signature without offering an on-page target.
pub fn fields_with_signatures(doc: &EditDoc) -> Vec<forms::FormField> {
    let mut fields = forms::fields(doc);
    for field in &mut fields {
        if field.kind == forms::Kind::Signature && has_value(doc, field) {
            for widget in &mut field.widgets {
                widget.signed = visible_widget(doc, widget);
            }
        }
    }
    for i in unsigned_indices(doc, &fields) {
        for widget in &mut fields[i].widgets {
            widget.signable = visible_widget(doc, widget);
        }
    }
    fields
}

fn unsigned_indices(doc: &EditDoc, fields: &[forms::FormField]) -> Vec<usize> {
    if !fields.iter().any(|f| f.kind == forms::Kind::Signature)
        || check_pending(doc).is_err()
        || doc.catalog().and_then(|c| doc.dget(&c, b"AcroForm")).is_some_and(|af| af.as_dict().is_some_and(|a| a.has(b"XFA")))
    {
        return vec![];
    }
    let Ok(locks) = field_locks(doc, fields, false) else {
        return vec![];
    };
    let uses = widget_uses(fields);
    let mut counts = HashMap::new();
    for f in fields {
        *counts.entry(f.name.as_str()).or_insert(0) += 1;
    }
    fields
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            counts[f.name.as_str()] == 1 && available(doc, f, &uses) && !has_requirements(doc, f) && !locks.iter().any(|l| l.locks(&f.name))
        })
        .map(|(i, _)| i)
        .collect()
}

fn widget_uses(fields: &[forms::FormField]) -> HashMap<Ref, usize> {
    let mut uses = HashMap::new();
    for w in fields.iter().flat_map(|f| &f.widgets) {
        *uses.entry(w.annot).or_default() += 1;
    }
    uses
}

fn has_value(doc: &EditDoc, f: &forms::FormField) -> bool {
    forms::inherited(doc, f.field, b"V").is_some_and(|v| !matches!(v, Obj::Null))
}

fn available(doc: &EditDoc, f: &forms::FormField, uses: &HashMap<Ref, usize>) -> bool {
    if f.kind != forms::Kind::Signature || f.read_only || has_value(doc, f) {
        return false;
    }
    // Even an invisible signature replaces every widget's appearance. A malformed
    // /Kids array must never let it erase another field's ink or an unrelated annotation.
    f.widgets.iter().all(|w| {
        if w.read_only || uses.get(&w.annot) != Some(&1) {
            return false;
        }
        if w.annot == f.field {
            return true;
        }
        let Some(Obj::Dict(child)) = doc.get(w.annot) else {
            return false;
        };
        child.name(b"Subtype") == Some(b"Widget")
            && child.get(b"Parent").and_then(Obj::as_ref) == Some(f.field)
            && child.get(b"V").is_none_or(|v| matches!(v, Obj::Null))
    })
}

fn has_requirements(doc: &EditDoc, f: &forms::FormField) -> bool {
    [b"SV".as_slice(), b"Lock"].iter().any(|key| forms::inherited(doc, f.field, key).is_some_and(|v| !matches!(v, Obj::Null)))
}

// An incremental save writes every pending change. Checking just the selected
// signature field cannot establish that unrelated edits respect earlier locks.
fn check_pending(doc: &EditDoc) -> Result<()> {
    if doc.st.images_changed || doc.st.text_changed {
        return Err(invalid("save and reopen the edited PDF first so replaced content is removed"));
    }
    let (_, report) = doc.save_plan(&SaveOptions { mode: SaveMode::Incremental, ..Default::default() }, || false)?;
    if report.signatures > 0 && (!doc.st.objs.is_empty() || doc.st.info.is_some()) {
        return Err(invalid("save and reopen the edited PDF before adding another signature"));
    }
    Ok(())
}

/// Send a saved snapshot to the browser worker. Preserve the same preflight
/// as native signing before flattening any pending edits into a new revision.
#[cfg(target_arch = "wasm32")]
pub fn browser_input(doc: &EditDoc) -> Result<std::borrow::Cow<'_, [u8]>> {
    check_pending(doc)?;
    if !doc.st.objs.is_empty() || doc.st.info.is_some() || doc.has_overlay() {
        return doc.to_bytes(&SaveOptions { mode: SaveMode::Incremental, ..Default::default() }).map(std::borrow::Cow::Owned);
    }
    Ok(std::borrow::Cow::Borrowed(doc.sources[0].data()))
}

fn visible_widget(doc: &EditDoc, w: &forms::Widget) -> bool {
    let Some(page) = w.page.and_then(|i| doc.page(i).ok()) else {
        return false;
    };
    let (width, height) = PageGeom::of(doc, page).size();
    let [x, y, right, bottom] = w.rect;
    w.in_annots && w.is_visible() && x.max(0.0) < right.min(width) && y.max(0.0) < bottom.min(height)
}

fn widget(doc: &mut EditDoc, page: usize, rect: [f64; 4]) -> Result<Ref> {
    let pr = doc.page(page)?;
    let mut a = Dict::new();
    a.set("Type", Obj::name(b"Annot"));
    a.set("Subtype", Obj::name(b"Widget"));
    // Keep invisible fields out of page tab order and the structure tree.
    // The zero rectangle is in PDF coordinates, independent of crop and rotation.
    if rect == [0.0; 4] {
        a.set("Rect", rect_obj(rect));
        a.set("F", Obj::Int(4 | 128));
        let r = doc.add(Obj::Dict(a));
        set_normal(doc, r, forms::form_xobject(1.0, 1.0, String::new(), None, &[]))?;
        return Ok(r);
    }
    a.set("Rect", rect_obj(PageGeom::of(doc, pr).user_rect(rect)));
    a.set("F", Obj::Int(4 | 128));
    a.set("P", pr);
    let r = doc.add(Obj::Dict(a));
    annots::append(doc, pr, r)?;
    Ok(r)
}

fn set_appearance(doc: &mut EditDoc, widget: Ref, page: usize, rect: [f64; 4], options: &Options<'_>, date: &str) -> Result<()> {
    let rotate = PageGeom::of(doc, doc.page(page)?).rotate;
    let [x, y, right, bottom] = rect;
    if options.show_details {
        let stream = appearance::details(doc, options, date, [right - x, bottom - y], rotate)?;
        return set_normal(doc, widget, stream);
    }
    let sig = options.appearance.ok_or_else(|| invalid("choose a visual signature or show signing details"))?;
    let mut stream = sign::appearance(doc, sig, rotate)?;
    // Fit the artwork without changing an existing field's rectangle or stretching the ink.
    let (w, h) = (sig.size[0] as f64, sig.size[1] as f64);
    let scale = ((right - x) / w).min((bottom - y) / h);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(invalid("choose a visible signature field for the artwork"));
    }
    let dx = ((right - x) / scale - w) / 2.0;
    let dy = ((bottom - y) / scale - h) / 2.0;
    if let Obj::Stream(stream) = &mut stream {
        stream.dict.set("BBox", rect_obj([-dx, -dy, w + dx, h + dy]));
    }
    set_normal(doc, widget, stream)
}

fn set_normal(doc: &mut EditDoc, widget: Ref, stream: Obj) -> Result<()> {
    let mut ap = Dict::new();
    ap.set("N", doc.add(stream));
    let mut a = doc.get_dict(widget).ok_or_else(|| invalid("missing signature widget"))?;
    a.set("AP", Obj::Dict(ap));
    a.remove(b"AS");
    doc.set(widget, Obj::Dict(a));
    Ok(())
}

// Locks on a parent field also cover its descendants. Decode each list only
// once even when the picker has many potential targets.
struct FieldLock {
    include: bool,
    names: HashSet<String>,
}

impl FieldLock {
    fn read(doc: &EditDoc, params: &Dict) -> Result<Self> {
        let action = doc.dget(params, b"Action");
        let include = match action.as_ref().and_then(Obj::as_name) {
            Some(b"Include") => true,
            Some(b"Exclude") => false,
            Some(b"All") => return Err(invalid("a previous signature locks all fields")),
            _ => return Err(invalid("invalid signature field lock")),
        };
        let Some(Obj::Array(fields)) = doc.dget(params, b"Fields") else {
            return Err(invalid("invalid signature field lock"));
        };
        let mut names = HashSet::new();
        for name in fields {
            names.insert(forms::text_of(doc, &name).ok_or_else(|| invalid("invalid locked field name"))?);
        }
        Ok(Self { include, names })
    }

    fn locks(&self, target: &str) -> bool {
        let listed = self.names.contains(target) || target.match_indices('.').any(|(i, _)| self.names.contains(&target[..i]));
        listed == self.include
    }
}

fn check_permission(level: Option<u8>, create: bool) -> Result<()> {
    match level {
        Some(1) => Err(invalid("a previous signature forbids changes")),
        Some(0 | 4..) => Err(invalid("invalid signature permissions")),
        Some(_) if create => Err(invalid("choose an existing field on a restricted document")),
        _ => Ok(()),
    }
}

fn field_locks(doc: &EditDoc, fields: &[forms::FormField], create: bool) -> Result<Vec<FieldLock>> {
    check_permission(forms::certification(doc), create)?;
    let mut locks = vec![];
    for field in fields.iter().filter(|f| f.kind == forms::Kind::Signature) {
        let Some(Obj::Dict(value)) = forms::inherited(doc, field.field, b"V") else {
            continue;
        };
        // A PDF 2.0 approval signature can tighten the document permissions
        // through its field's /Lock /P even without a catalog certification.
        if let Some(Obj::Dict(lock)) = forms::inherited(doc, field.field, b"Lock") {
            check_permission(doc.dget(&lock, b"P").and_then(|p| p.as_f64()).map(|p| p as u8), create)?;
            locks.push(FieldLock::read(doc, &lock)?);
        }
        let Some(Obj::Array(refs)) = doc.dget(&value, b"Reference") else {
            continue;
        };
        for r in refs {
            let Obj::Dict(reference) = doc.resolve(&r) else {
                continue;
            };
            let method = doc.dget(&reference, b"TransformMethod");
            let Some(method @ (b"FieldMDP" | b"DocMDP")) = method.as_ref().and_then(Obj::as_name) else {
                continue;
            };
            let Some(Obj::Dict(params)) = doc.dget(&reference, b"TransformParams") else {
                return Err(invalid("invalid signature field lock"));
            };
            let level = doc.dget(&params, b"P").and_then(|p| p.as_f64()).map(|p| p as u8);
            if method == b"FieldMDP" {
                check_permission(level, create)?;
                locks.push(FieldLock::read(doc, &params)?);
            } else {
                check_permission(level.or(Some(2)), create)?;
            }
        }
    }
    Ok(locks)
}

fn attach(doc: &mut EditDoc, options: &Options<'_>, value: Ref, date: &str) -> Result<String> {
    let (root, mut catalog) = catalog_of(doc)?;
    let (af, mut form) = sub_dict(doc, &catalog, b"AcroForm");
    if form.has(b"XFA") {
        return Err(invalid("signing an XFA form is unsupported"));
    }
    let fields = forms::fields(doc);
    let locks = field_locks(doc, &fields, !matches!(options.placement, Placement::Field(_)))?;
    let visible = options.show_details || options.appearance.is_some();
    let (field, name) = match &options.placement {
        Placement::Field(name) => {
            let mut matches = fields.iter().filter(|f| &f.name == name);
            let f = matches.next().ok_or_else(|| invalid("signature field not found"))?;
            if matches.next().is_some() || !available(doc, f, &widget_uses(&fields)) {
                return Err(invalid("choose a unique, empty, writable signature field"));
            }
            if has_requirements(doc, f) {
                return Err(invalid("this signature field specifies unsupported signing or locking requirements"));
            }
            if visible && !f.widgets.iter().any(|w| visible_widget(doc, w)) {
                return Err(invalid("choose a visible signature field"));
            }
            for w in &f.widgets {
                // A visible field can also have an unplaced or zero-area widget.
                if visible
                    && let Some(page) = w.page
                    && w.rect[2] > w.rect[0]
                    && w.rect[3] > w.rect[1]
                {
                    set_appearance(doc, w.annot, page, w.rect, options, date)?;
                } else {
                    // Never leave the empty field's invitation to sign as the signed appearance.
                    set_normal(doc, w.annot, forms::form_xobject(1.0, 1.0, String::new(), None, &[]))?;
                }
            }
            (f.field, name.clone())
        }
        placement => {
            let r = if let Placement::New { page, rect } = *placement {
                let (width, height) = PageGeom::of(doc, doc.page(page)?).size();
                let [x, y, right, bottom] = rect;
                // The viewer rounds the page dimensions to f32. Snap that last fraction of a point back inside.
                const EDGE: f64 = 0.0001;
                let clipped = [x.max(0.0), y.max(0.0), right.min(width), bottom.min(height)];
                if !rect.iter().all(|v| v.is_finite())
                    || x < -EDGE
                    || y < -EDGE
                    || right > width + EDGE
                    || bottom > height + EDGE
                    || clipped[2] <= clipped[0]
                    || clipped[3] <= clipped[1]
                {
                    return Err(invalid("place the signature inside the page"));
                }
                let r = widget(doc, page, clipped)?;
                set_appearance(doc, r, page, clipped, options, date)?;
                r
            } else {
                widget(doc, 0, [0.0; 4])?
            };
            let mut top = match doc.dget(&form, b"Fields") {
                None => vec![],
                Some(Obj::Array(v)) => v,
                _ => return Err(invalid("invalid AcroForm field array")),
            };
            top.push(Obj::Ref(r));
            form.set("Fields", Obj::Array(top));
            let names: HashSet<_> = fields.iter().map(|f| f.name.split('.').next().unwrap_or_default()).collect();
            let mut n = 1;
            while names.contains(format!("Signature{n}").as_str()) {
                n += 1;
            }
            let name = format!("Signature{n}");
            let mut a = doc.get_dict(r).ok_or_else(|| invalid("missing signature widget"))?;
            a.set("FT", Obj::name(b"Sig"));
            a.set("T", Obj::Str(encode_text(&name)));
            doc.set(r, Obj::Dict(a));
            (r, name)
        }
    };
    if locks.iter().any(|l| l.locks(&name)) {
        return Err(invalid("a previous signature locks this field"));
    }
    let mut f = doc.get_dict(field).ok_or_else(|| invalid("missing signature field"))?;
    f.set("V", value);
    doc.set(field, Obj::Dict(f));
    form.set("SigFlags", Obj::Int(3));
    put_sub(doc, &mut catalog, b"AcroForm", af, form);
    if options.certify.is_some() {
        let (reference, mut perms) = sub_dict(doc, &catalog, b"Perms");
        if perms.has(b"DocMDP") {
            return Err(invalid("the document is already certified"));
        }
        perms.set("DocMDP", value);
        put_sub(doc, &mut catalog, b"Perms", reference, perms);
    }
    if af.is_none() || options.certify.is_some() {
        doc.set(root, Obj::Dict(catalog));
    }
    Ok(name)
}

/// Only the update is held in memory on native devices. Its offsets are relative
/// to the original file, so adding a second signature never rewrites the first.
struct Revision {
    update: Vec<u8>,
    contents: std::ops::Range<usize>,
}

impl Revision {
    fn reserve(doc: &EditDoc, value: Ref, mut body: Vec<u8>, capacity: usize) -> Result<Self> {
        let base = doc.sources[0].data().len();
        body.extend_from_slice(b"/ByteRange[");
        let ranges = body.len();
        const WIDTH: usize = 64; // zero and three decimal u64 values, with spaces
        body.resize(ranges + WIDTH, b' ');
        body.extend_from_slice(b"]/Contents");
        let hole = body.len();
        body.push(b'<');
        body.resize(body.len() + capacity * 2, b'0');
        body.extend_from_slice(b">>>");
        let mut update = Vec::with_capacity(body.len() + 2048);
        let mut offset = 0;
        let end = doc.write_update(&mut update, base as u64, &mut SaveReport::default(), Some((value, &body, &mut offset)))?;
        let start = usize::try_from(offset)
            .ok()
            .and_then(|o| o.checked_sub(base))
            .filter(|&s| s <= update.len().saturating_sub(body.len()))
            .ok_or_else(|| invalid("signature field is unreachable"))?;
        let left = start + hole;
        let right = left + capacity * 2 + 2;
        if base.checked_add(update.len()).map(|n| n as u64) != Some(end) || right > update.len() {
            return Err(invalid("incomplete signature revision"));
        }
        let range = format!("0 {} {} {}", base + left, base + right, update.len() - right);
        update[start + ranges..start + ranges + range.len()].copy_from_slice(range.as_bytes());
        Ok(Self { update, contents: left..right })
    }

    fn parts<'a>(&'a self, base: &'a [u8]) -> [&'a [u8]; 3] {
        [base, &self.update[..self.contents.start], &self.update[self.contents.end..]]
    }

    fn fill(&mut self, cms: &[u8]) -> Result<()> {
        let hole = &mut self.update[self.contents.start + 1..self.contents.end - 1];
        if cms.len() > hole.len() / 2 {
            return Err(invalid("the certificate chain is too large for the signature"));
        }
        const HEX: &[u8] = b"0123456789ABCDEF";
        for (pair, &byte) in hole.as_chunks_mut::<2>().0.iter_mut().zip(cms) {
            pair.copy_from_slice(&[HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 15)]]);
        }
        Ok(())
    }
}

fn prepare(doc: &mut EditDoc, options: &Options<'_>) -> Result<(String, Revision)> {
    check_pending(doc)?;
    if options.certify.is_some_and(|level| !(1..=3).contains(&level) || doc.is_signed()) {
        return Err(invalid("certify only an unsigned PDF with permission level 1, 2 or 3"));
    }
    if options.pkcs7 && options.timestamp.is_some() {
        return Err(invalid("choose CAdES for a PAdES timestamp"));
    }
    if let Some(evidence) = options.long_term {
        if options.timestamp.is_none() {
            return Err(invalid("long-term signing needs a timestamp server"));
        }
        reader_sign::check_evidence(&evidence.crls, &evidence.ocsps).map_err(|e| invalid(e.to_string()))?;
    }
    let value = doc.add(Obj::Null);
    let date = pages::now_pdf_date();
    let name = attach(doc, options, value, &date)?;
    let subfilter = if options.pkcs7 { "adbe.pkcs7.detached" } else { "ETSI.CAdES.detached" };
    let mut body = format!("<</Type/Sig/Filter/Adobe.PPKLite/SubFilter/{subfilter}/M({date})").into_bytes();
    if let Some(level) = options.certify {
        let root = doc.sources[0].root();
        write!(
            body,
            "/Reference[<</Type/SigRef/TransformMethod/DocMDP/Data {} {} R/TransformParams<</Type/TransformParams/P {level}/V/1.2>>>>]",
            root.num, root.gn
        )
        .map_err(io)?;
    }
    for (key, text) in [("/Reason", options.reason), ("/Location", options.location), ("/ContactInfo", options.contact)] {
        let text = text.trim();
        if !text.is_empty() {
            body.extend_from_slice(key.as_bytes());
            crate::pdf::obj::write_string(&mut body, &encode_text(text));
        }
    }
    // Never repeat a hardware operation to grow a reservation: a second PIN
    // prompt could authorize another signature.
    let capacity = options.identity.detached_capacity(options.timestamp.is_some()).map_err(|e| invalid(e.to_string()))?;
    Ok((name, Revision::reserve(doc, value, body, capacity)?))
}

fn seal(doc: &EditDoc, revision: &mut Revision, options: &Options<'_>) -> Result<Vec<u8>> {
    let src = &doc.sources[0];
    src.will_need(src.data());
    let cms = options
        .identity
        .detached(
            &revision.parts(doc.sources[0].data()),
            options.pin,
            options.timestamp.map(|t| t as &dyn reader_sign::Timestamp),
            &|chunk| src.release(chunk),
        )
        .map_err(|e| invalid(e.to_string()))?;
    revision.fill(&cms)?;
    Ok(cms)
}

/// For in-memory documents, including browser file handles. Check the exact
/// result again before returning it to the download/save dialog.
pub fn sign_bytes(doc: EditDoc, options: Options<'_>) -> Result<Vec<u8>> {
    signed_bytes(doc, &options).map(|(_, bytes)| bytes)
}

fn signed_bytes(mut doc: EditDoc, options: &Options<'_>) -> Result<(String, Vec<u8>)> {
    let (name, mut revision) = prepare(&mut doc, options)?;
    let cms = seal(&doc, &mut revision, options)?;
    let base = doc.sources[0].data();
    let mut bytes = Vec::with_capacity(base.len() + revision.update.len());
    bytes.extend_from_slice(base);
    bytes.extend_from_slice(&revision.update);
    drop(doc);
    let mut bytes = verify::check_bytes(bytes, &name, options)?;
    if let Some(evidence) = options.long_term {
        bytes = validation::extend(bytes, options, evidence, &revision, &cms)?;
    }
    Ok((name, bytes))
}

// The provider (including any PIN request) stays on the caller's thread.
// Only data I/O runs concurrently. Join it even if signing or read-back
// failed, before the temporary file can be published or removed.
fn alongside_io<T>(bytes: usize, disk: impl FnOnce() -> std::io::Result<()> + Send, work: impl FnOnce() -> Result<T>) -> Result<T> {
    if bytes < 1 << 20 {
        disk().map_err(io)?;
        return work();
    }
    reader_core::par::scope(|scope| {
        let task = scope.spawn(disk);
        let result = work();
        task.join().map_err(|_| io(std::io::Error::other("signed copy I/O interrupted")))?.map_err(io)?;
        result
    })
}

/// Publish only a new file. A failed signing operation, timestamp or read-back
/// leaves no partial output and never replaces an existing document.
pub fn sign_copy(mut doc: EditDoc, path: &Path, options: Options<'_>) -> Result<(String, u64)> {
    if path.try_exists().map_err(io)? {
        return Err(invalid("choose a new file name for the signed copy"));
    }
    let (tmp, mut file) = durable::create_beside(path, "sign").map_err(io)?;
    let result = (|| {
        let (name, end) = if options.long_term.is_some() {
            let (name, bytes) = signed_bytes(doc, &options)?;
            file.write_all(&bytes).and_then(|_| file.sync_all()).map_err(io)?;
            (name, bytes.len() as u64)
        } else {
            let (name, mut revision) = prepare(&mut doc, &options)?;
            let source = doc.source(0);
            let base = source.data();
            alongside_io(
                base.len(),
                || {
                    for chunk in base.chunks(1 << 20) {
                        file.write_all(chunk)?;
                        source.release(chunk);
                    }
                    Ok(())
                },
                || seal(&doc, &mut revision, &options),
            )?;
            file.write_all(&revision.update).map_err(io)?;
            let end = (base.len() + revision.update.len()) as u64;
            // A mapped input may change during hardware authorization. Verify
            // the saved copy, not a second reading of the mapped source.
            alongside_io(base.len(), || file.sync_all(), || verify::check_copy(&tmp, &doc, &name, end, &options))?;
            (name, end)
        };
        drop(file);
        durable::publish_new(&tmp, path).map_err(io)?;
        Ok((name, end))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

fn io(e: std::io::Error) -> Error {
    Error::new(ErrorKind::Io, e.to_string())
}
