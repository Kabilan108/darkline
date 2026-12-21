//! Coverage is a property of the cross-reference chain. The CMS covers a
//! prefix; only a /Prev link back to that prefix identifies an incremental save.

use super::{SignatureReport, revision_xref, signatures};
use crate::edit::{EditDoc, forms};
use crate::pdf::{Dict, Obj, Ref, Source, parse};
use crate::util::{Bytes, decode_text};
use hayro_interpret::hayro_syntax::object::{Array, Dict as PdfDict, Name, String as PdfString};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct FieldLock {
    /// Lock (the signature field) or FieldMDP (a signature reference).
    pub source: String,
    /// All, Include or Exclude. A parent field includes its descendants.
    pub action: String,
    pub fields: Vec<String>,
    /// Optional additional document restriction (/P).
    pub permission: Option<u8>,
}

impl FieldLock {
    fn read(source: &str, params: &PdfDict<'_>) -> Self {
        let mut action = params.get::<Name<'_>>(b"Action").map(|a| a.as_str().to_owned()).unwrap_or_default();
        let mut fields = vec![];
        match action.as_str() {
            "All" => {}
            "Include" | "Exclude" => {
                if let Some(list) = params.get::<Array<'_>>(b"Fields") {
                    fields.extend(list.iter::<PdfString<'_>>().map(|s| decode_text(s.as_bytes())));
                    if fields.len() != list.raw_iter().count() {
                        action = "Unknown".into();
                    }
                    fields.sort();
                    fields.dedup();
                } else {
                    action = "Unknown".into();
                }
            }
            _ => action = "Unknown".into(),
        }
        Self { source: source.into(), action, fields, permission: permission(params) }
    }

    fn locks(&self, name: &str) -> bool {
        let contains = |s: &str| self.fields.binary_search_by(|f| f.as_str().cmp(s)).is_ok();
        let listed = contains(name) || name.match_indices('.').any(|(i, _)| contains(&name[..i]));
        match self.action.as_str() {
            "All" => true,
            "Include" => listed,
            "Exclude" => !listed,
            _ => false,
        }
    }
}

fn permission(params: &PdfDict<'_>) -> Option<u8> {
    params.contains_key(b"P").then(|| match params.get::<i32>(b"P") {
        Some(n @ 1..=3) => n as u8,
        _ => 0,
    })
}

fn restrictions(sig: &PdfDict<'_>, lock: Option<&PdfDict<'_>>, report: &mut SignatureReport) {
    if let Some(lock) = lock {
        report.field_locks.push(FieldLock::read("Lock", lock));
    }
    let Some(references) = sig.get::<Array<'_>>(b"Reference") else { return };
    for reference in references.iter::<PdfDict<'_>>() {
        let Some(method) = reference.get::<Name<'_>>(b"TransformMethod") else { continue };
        let params = reference.get::<PdfDict<'_>>(b"TransformParams");
        match method.as_str() {
            "DocMDP" => {
                // ISO 32000 defaults an omitted P to 2, not a malformed one.
                let p = params.as_ref().map_or(0, |d| permission(d).unwrap_or(2));
                report.doc_mdp = Some(report.doc_mdp.map_or(p, |old| old.min(p)));
            }
            "FieldMDP" => report.field_locks.push(FieldLock::read("FieldMDP", &params.unwrap_or_default())),
            _ => {}
        }
    }
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Changes {
    pub later_revisions: usize,
    /// New approval signatures, by field name.
    pub signatures: Vec<String>,
    pub document_timestamps: Vec<String>,
    pub form_fields: Vec<String>,
    pub locked_fields: Vec<String>,
    pub annotations: bool,
    pub page_content: bool,
    /// Document security store (validation evidence).
    pub dss: bool,
    /// Changes not accounted for by the categories above.
    pub other: bool,
    /// unrestricted, permitted, forbidden or unknown under the signed restrictions.
    pub permissions: String,
}

// Share the same mapping (or browser buffer) instead of copying a potentially
// large PDF for every signature. Only signed_version returns a private copy.
struct Prefix(Arc<Bytes>, usize);

impl AsRef<[u8]> for Prefix {
    fn as_ref(&self) -> &[u8] {
        &self.0.as_ref().as_ref()[..self.1]
    }
}

pub(super) fn describe(doc: &EditDoc, sig: &PdfDict<'_>, lock: Option<&PdfDict<'_>>, end: usize, report: &mut SignatureReport) -> bool {
    let src = &doc.sources[0];
    let length = src.data().len();
    if end == length {
        if src.trailer.startxref.is_none() {
            return false;
        }
        restrictions(sig, lock, report);
        report.coverage = "entire_document".into();
        report.later_revision = Some(false);
        report.trailing_bytes = Some(0);
        return true;
    }

    let prefix = Bytes::Shared(Arc::new(Prefix(src.bytes.clone(), end)).into());
    let Ok(signed) = crate::edit::open(Arc::new(prefix), src.password(), None) else { return false };
    let original = &signed.sources[0];
    let Some(xref) = original.trailer.startxref else { return false };
    let Ok(entries) = signatures(original) else { return false };
    // A later revision can change a field's /Lock, or the objects referenced
    // by /TransformParams. Read both in the original revision's object space.
    let Some(entry) = entries.iter().find(|e| e.sig.as_ref().is_some_and(|s| std::ptr::eq(s.data(), sig.data()))) else {
        return false;
    };
    if let Some(original_sig) = &entry.sig {
        restrictions(original_sig, entry.lock.as_ref(), report);
    }
    let Some((count, updated, freed)) = updates(src, end, xref) else {
        report.coverage = "trailing_data".into();
        report.trailing_bytes = Some((length - end) as u64);
        return true;
    };
    report.coverage = "signed_revision".into();
    report.later_revision = Some(true);
    report.trailing_bytes = Some(0);
    report.changes = Some(compare(&signed, doc, count, updated, &freed, report));
    true
}

// A later revision can free an object a page still uses: the reader here keeps
// resolving the signed revision's copy, but a conforming one reads null, so a
// page's /Contents disappears without any object being rewritten. Count it as
// changed wherever the current revision still refers to it. Freeing an object
// nothing refers to any more (a removed comment) changes nothing. The walk runs
// only for revisions that free objects.
fn still_referenced(doc: &EditDoc, freed: &HashSet<u32>) -> Vec<Ref> {
    if freed.is_empty() {
        return vec![];
    }
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut todo: Vec<Ref> = std::iter::once(doc.sources[0].root()).chain(doc.sources[0].trailer.info).collect();
    while let Some(r) = todo.pop() {
        if !seen.insert(r) {
            continue;
        }
        if freed.contains(&r.num) {
            found.push(r);
        }
        if let Some(obj) = doc.get(r) {
            obj.refs(&mut todo);
        }
    }
    found
}

fn updates(src: &Source, end: usize, signed_xref: u64) -> Option<(usize, HashSet<Ref>, HashSet<u32>)> {
    let bytes = src.data();
    let mut offset = src.trailer.startxref?;
    if revision_xref(bytes)? != offset {
        return None;
    }
    let decode = |n, g| src.decoded(n, g);
    let (mut updated, mut freed) = (HashSet::new(), HashSet::new());
    for count in 1..=1000 {
        if offset < end as u64 {
            return None;
        }
        let mut section = parse::section(bytes, offset, &decode)?;
        // In a hybrid revision the table can list the supplemental xref
        // stream itself. Its entries still describe ordinary document edits.
        let mut xref = section.stream.then_some(offset);
        if !section.stream && let Some(Obj::Int(hybrid)) = section.trailer.get(b"XRefStm") {
            let hybrid = u64::try_from(*hybrid).ok()?;
            let supplement = parse::section(bytes, hybrid, &decode)?;
            if !supplement.stream {
                return None;
            }
            xref = Some(hybrid);
            section.entries.extend(supplement.entries);
            section.freed.extend(supplement.freed);
        }
        freed.extend(section.freed);
        updated.extend(section.entries.into_iter().filter(|&(_, _, pos)| Some(pos) != xref).map(|(num, gn, _)| Ref { src: 0, num, gn }));
        let Obj::Int(prev) = section.trailer.get(b"Prev")? else { return None };
        let prev = u64::try_from(*prev).ok()?;
        if prev == signed_xref {
            return Some((count, updated, freed));
        }
        if prev >= offset {
            return None;
        }
        offset = prev;
    }
    None
}

fn compare(old: &EditDoc, new: &EditDoc, count: usize, mut updated: HashSet<Ref>, freed: &HashSet<u32>, report: &SignatureReport) -> Changes {
    // Some writers repeat previous xref entries. A new offset alone also
    // doesn't imply a changed object (for example a reserialized catalog).
    updated.retain(|&r| {
        let Some(after) = new.get(r) else { return true };
        if old.get(r).as_ref() != Some(&after) {
            return true;
        }
        matches!(after, Obj::Stream(_)) && old.sources[0].raw(r.num, r.gn) != new.sources[0].raw(r.num, r.gn)
    });
    updated.extend(still_referenced(new, freed));
    let mut diff = Diff { old, new, remaining: updated, changes: Changes { later_revisions: count, ..Default::default() } };
    let mut before = old.catalog().unwrap_or_default();
    let mut after = new.catalog().unwrap_or_default();
    diff.remaining.remove(&new.sources[0].root());
    let dss = after.remove(b"DSS");
    let previous = before.remove(b"DSS");
    diff.changes.dss = diff.take_tree(dss.as_ref()) || previous != dss;
    if diff.changes.dss && !matches!(dss.as_ref().map(|o| new.resolve(o)), Some(Obj::Dict(_))) {
        diff.changes.other = true;
    }
    let mut old_form = form(old, &mut before);
    diff.take_ref(after.get(b"AcroForm"));
    let mut new_form = form(new, &mut after);

    let mut additions = HashSet::new();
    let mut new_signature = false;
    let mut filled = false;
    if old_form != new_form || !diff.remaining.is_empty() {
        let mut base: HashMap<_, _> = forms::fields(old).into_iter().map(|f| (f.field, f)).collect();
        for f in forms::fields(new) {
            let prev = base.remove(&f.field);
            if !diff.field_changed(&f) && prev.as_ref().is_some_and(|p| f.name == p.name && f.value == p.value) {
                continue;
            }
            if let Some(p) = &prev
                && p.name != f.name
            {
                diff.changes.form_fields.push(p.name.clone());
                diff.changes.other = true;
            }
            if f.kind == forms::Kind::Signature
                && let Some(Obj::Dict(sig)) = forms::inherited(new, f.field, b"V")
                && prev.as_ref().is_none_or(|p| !super::super::has_value(old, p))
            {
                if prev.is_none() {
                    additions.insert(f.field);
                    additions.extend(f.widgets.iter().map(|w| w.annot));
                }
                if sig.name(b"SubFilter") == Some(b"ETSI.RFC3161") {
                    diff.changes.document_timestamps.push(f.name);
                } else {
                    diff.approval(&sig);
                    new_signature |= prev.is_none();
                    diff.changes.signatures.push(f.name);
                }
            } else {
                filled |= f.kind.is_fillable() && prev.as_ref().is_some_and(|p| p.value != f.value);
                diff.changes.other |= prev.is_none() || !f.kind.is_fillable();
                diff.changes.form_fields.push(f.name);
            }
        }
        diff.changes.other |= !base.is_empty();
        diff.changes.form_fields.extend(base.into_values().map(|f| f.name));
        diff.changes.form_fields.sort();
        diff.changes.form_fields.dedup();
        diff.take_ref(new_form.get(b"Fields"));
        diff.changes.other |= !diff.matches_array(&old_form, &new_form, b"Fields", &additions);
        for key in [b"Fields".as_slice(), b"SigFlags", b"NeedAppearances"] {
            old_form.remove(key);
            new_form.remove(key);
        }
        diff.changes.other |= old_form != new_form;
        diff.pages(&additions);
    }
    if filled {
        diff.usage_rights(&mut before, &mut after);
    }
    let mut changes = diff.changes;
    changes.other |= before != after || old.sources[0].trailer.info != new.sources[0].trailer.info || !diff.remaining.is_empty();
    let locks = &report.field_locks;
    for name in changes.form_fields.iter().chain(&changes.signatures) {
        if locks.iter().any(|lock| lock.locks(name)) {
            changes.locked_fields.push(name.clone());
        }
    }
    let level = report.doc_mdp.into_iter().chain(locks.iter().filter_map(|l| l.permission)).min();
    changes.permissions = if !changes.locked_fields.is_empty() {
        "forbidden"
    } else if level == Some(0) || locks.iter().any(|l| l.action == "Unknown") {
        "unknown"
    } else if level.is_none() && locks.is_empty() {
        "unrestricted"
    } else if level.is_some_and(|p| {
        // DSS and document timestamps preserve validation material. They
        // aren't form fills, even when the timestamp has a signature field.
        changes.page_content
            || new_signature
            || (p < 3 && changes.annotations)
            || (p == 1 && (!changes.signatures.is_empty() || !changes.form_fields.is_empty()))
    }) {
        "forbidden"
    } else if changes.other {
        "unknown"
    } else {
        "permitted"
    }
    .into();
    changes
}

fn form(doc: &EditDoc, catalog: &mut Dict) -> Dict {
    match catalog.remove(b"AcroForm").map(|o| doc.resolve(&o)) {
        Some(Obj::Dict(form)) => form,
        _ => Dict::new(),
    }
}

struct Diff<'a> {
    old: &'a EditDoc,
    new: &'a EditDoc,
    remaining: HashSet<Ref>,
    changes: Changes,
}

impl Diff<'_> {
    // Match exactly what forms::set removes on a fill, whether /Perms is
    // direct or edited in place. Keep /DocMDP and all other entries intact.
    fn usage_rights(&mut self, before: &mut Dict, after: &mut Dict) {
        let Some(Obj::Dict(mut perms)) = self.old.dget(before, b"Perms") else { return };
        let Some(Obj::Dict(current)) = self.new.dget(after, b"Perms") else { return };
        if before.get(b"Perms").and_then(Obj::as_ref) == after.get(b"Perms").and_then(Obj::as_ref)
            && perms.has(b"DocMDP") && forms::strip_usage_rights(&mut perms) && perms == current
        {
            self.take_ref(after.get(b"Perms"));
            before.remove(b"Perms");
            after.remove(b"Perms");
        }
    }

    fn take_ref(&mut self, obj: Option<&Obj>) -> bool {
        obj.and_then(Obj::as_ref).is_some_and(|r| self.remaining.remove(&r))
    }

    // Signature and comment dictionaries point back into the document
    // (/Data, /P, /Parent). Only claim new objects in known roles, never
    // walk those graphs or absorb a change to an existing shared object.
    fn take_new(&mut self, obj: Option<&Obj>) {
        if let Some(Obj::Ref(r)) = obj && self.remaining.contains(r) && self.old.get(*r).is_none() {
            self.remaining.remove(r);
        }
    }

    fn strings(&mut self, dict: &Dict, keys: &[&[u8]]) {
        for key in keys {
            if let Some(Obj::Ref(r)) = dict.get(key) && matches!(self.new.get(*r), Some(Obj::Str(_))) {
                self.take_new(dict.get(key));
            }
        }
    }

    fn approval(&mut self, sig: &Dict) {
        self.strings(sig, &[b"Reason", b"Location", b"ContactInfo", b"Name", b"M"]);
        if let Some(Obj::Dict(build)) = self.new.dget(sig, b"Prop_Build")
            && let Some(Obj::Dict(app)) = self.new.dget(&build, b"App")
            && app.name(b"Name").is_some()
        {
            self.take_new(sig.get(b"Prop_Build"));
            self.take_new(build.get(b"App"));
        }
        let Some(Obj::Array(refs)) = self.new.dget(sig, b"Reference") else { return };
        for item in &refs {
            let Obj::Dict(reference) = self.new.resolve(item) else { return };
            if reference.name(b"TransformMethod") != Some(b"FieldMDP")
                || reference.get(b"Data").and_then(Obj::as_ref) != self.new.root()
            {
                return;
            }
            let Some(Obj::Dict(params)) = self.new.dget(&reference, b"TransformParams") else { return };
            match params.name(b"Action") {
                Some(b"All") => {}
                Some(b"Include" | b"Exclude") => {
                    let Some(Obj::Array(fields)) = self.new.dget(&params, b"Fields") else { return };
                    if !fields.iter().all(|f| matches!(f, Obj::Str(_))) {
                        return;
                    }
                    self.take_new(params.get(b"Fields"));
                }
                _ => return,
            }
            self.take_new(reference.get(b"TransformParams"));
            self.take_new(Some(item));
        }
        if !refs.is_empty() {
            self.take_new(sig.get(b"Reference"));
        }
    }

    fn comment(&mut self, item: &Obj, annot: &Dict) {
        self.strings(annot, &[b"Contents", b"T", b"Subj", b"M", b"CreationDate", b"NM"]);
        if let Some(Obj::Array(color)) = self.new.dget(annot, b"C")
            && matches!(color.len(), 0 | 1 | 3 | 4) && color.iter().all(|v| v.as_f64().is_some())
        {
            self.take_new(annot.get(b"C"));
        }
        if let Some(Obj::Dict(popup)) = self.new.dget(annot, b"Popup")
            && popup.name(b"Subtype") == Some(b"Popup") && popup.get(b"Parent") == Some(item)
        {
            self.take_new(annot.get(b"Popup"));
        }
    }

    // Follow only updated dependencies (e.g. the new appearance's fonts).
    // Existing objects outside these subtrees remain unclassified.
    fn take_tree(&mut self, obj: Option<&Obj>) -> bool {
        let Some(obj) = obj else { return false };
        let mut refs = vec![];
        obj.refs(&mut refs);
        let mut found = false;
        while let Some(r) = refs.pop() {
            if self.remaining.remove(&r) {
                found = true;
                if let Some(obj) = self.new.get(r) {
                    obj.refs(&mut refs);
                } else {
                    self.changes.other = true;
                }
            }
        }
        found
    }

    fn field_changed(&mut self, f: &forms::FormField) -> bool {
        let mut changed = false;
        for r in std::iter::once(f.field).chain(f.widgets.iter().map(|w| w.annot).filter(|&r| r != f.field)) {
            changed |= self.take_tree(self.new.key(r, b"AP").as_ref());
            changed |= self.take_ref(self.new.key(r, b"V").as_ref());
            if self.remaining.remove(&r) {
                changed = true;
                if let (Some(mut before), Some(mut after)) = (self.old.get_dict(r), self.new.get_dict(r)) {
                    for key in [b"V".as_slice(), b"AS", b"AP", b"I", b"M"] {
                        before.remove(key);
                        after.remove(key);
                    }
                    self.changes.other |= before != after;
                }
            }
        }
        changed
    }

    // A new signature widget appears in /Fields and often /Annots too.
    // Do not count it again as an unrelated annotation or form edit.
    fn matches_array(&self, before: &Dict, after: &Dict, key: &[u8], additions: &HashSet<Ref>) -> bool {
        let array = |doc: &EditDoc, d: &Dict| match doc.dget(d, key) {
            None => Some(vec![]),
            Some(Obj::Array(a)) => Some(a),
            _ => None,
        };
        let (Some(a), Some(mut b)) = (array(self.old, before), array(self.new, after)) else { return false };
        b.retain(|o| !o.as_ref().is_some_and(|r| additions.contains(&r)));
        a == b
    }

    fn pages(&mut self, additions: &HashSet<Ref>) {
        self.changes.page_content = self.old.sources[0].page_refs() != self.new.sources[0].page_refs();
        let mut nodes = HashSet::new();
        for &r in self.new.sources[0].page_refs() {
            if self.remaining.is_empty() {
                break;
            }
            let changed = self.remaining.remove(&r);
            let annots = self.new.key(r, b"Annots");
            if self.take_ref(annots.as_ref()) || changed {
                let mut before = self.old.get_dict(r).unwrap_or_default();
                let mut after = self.new.get_dict(r).unwrap_or_default();
                self.changes.annotations |= !self.matches_array(&before, &after, b"Annots", additions);
                before.remove(b"Annots");
                after.remove(b"Annots");
                self.changes.page_content |= before != after;
            }
            for key in [b"Contents".as_slice(), b"Resources"] {
                let value = self.new.key(r, key);
                self.changes.page_content |= self.take_tree(value.as_ref());
            }
            // A page inherits /MediaBox, /CropBox, /Rotate and /Resources from the
            // page-tree nodes above it: a change there redraws every page below.
            // The list of pages itself (/Kids) was compared above.
            let mut parent = self.new.key(r, b"Parent").and_then(|p| p.as_ref());
            for _ in 0..64 {
                let Some(node) = parent.filter(|&node| nodes.insert(node)) else { break };
                if self.remaining.remove(&node) {
                    let mut before = self.old.get_dict(node).unwrap_or_default();
                    let mut after = self.new.get_dict(node).unwrap_or_default();
                    before.remove(b"Kids");
                    after.remove(b"Kids");
                    self.changes.page_content |= before != after;
                }
                let resources = self.new.key(node, b"Resources");
                self.changes.page_content |= self.take_tree(resources.as_ref());
                parent = self.new.key(node, b"Parent").and_then(|p| p.as_ref());
            }
            if let Some(Obj::Array(items)) = annots.map(|a| self.new.resolve(&a)) {
                for item in items {
                    if self.take_ref(Some(&item)) {
                        self.changes.annotations = true;
                        if let Obj::Dict(annot) = self.new.resolve(&item) {
                            self.take_tree(annot.get(b"AP"));
                            if annot.name(b"Subtype") == Some(b"Text") {
                                self.comment(&item, &annot);
                            }
                        }
                    }
                }
            }
        }
    }
}
