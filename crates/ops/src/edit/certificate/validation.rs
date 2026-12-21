//! ISO 32000-2 §12.8.4: add validation material in its own revision. A later
//! document timestamp seals that revision as well as all previous signatures.
use super::{Dict, EditDoc, LongTerm, Obj, Options, Revision, SaveReport, Trust, catalog_of, forms, sub_dict};
use crate::pdf::{Data, StreamObj};
use crate::util::{Bytes, encode_text, invalid};
use reader_core::Result;
use std::sync::Arc;

fn streams(doc: &mut EditDoc, dss: &mut Dict, key: &[u8], data: &[Vec<u8>]) -> Result<Obj> {
    let mut all = match doc.dget(dss, key) {
        None => vec![],
        Some(Obj::Array(items)) => items,
        _ => return Err(invalid("invalid document security store")),
    };
    let mut added = Vec::with_capacity(data.len());
    for bytes in data {
        let entry = doc.add(Obj::Stream(Box::new(StreamObj { dict: Dict::new(), data: Data::Bytes(bytes.as_slice().into()) })));
        added.push(Obj::Ref(entry));
    }
    all.extend_from_slice(&added);
    dss.set(key, Obj::Array(all));
    Ok(Obj::Array(added))
}

fn append(bytes: Vec<u8>, edit: impl FnOnce(&mut EditDoc) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    let buffer = Arc::new(Bytes::Owned(bytes));
    let mut doc = crate::edit::open(buffer.clone(), None, None)?;
    let update = edit(&mut doc)?;
    drop(doc);
    let Some(Bytes::Owned(mut bytes)) = Arc::into_inner(buffer) else {
        return Err(invalid("could not finish the validation revision"));
    };
    bytes.extend_from_slice(&update);
    Ok(bytes)
}

pub(super) fn extend(bytes: Vec<u8>, options: &Options<'_>, evidence: &LongTerm, revision: &Revision, cms: &[u8]) -> Result<Vec<u8>> {
    let server = options.timestamp.ok_or_else(|| invalid("long-term signing requires a timestamp"))?;
    let certs = reader_sign::validation_certs(cms, &evidence.crls, &evidence.ocsps, server).map_err(|e| invalid(e.to_string()))?;
    // A VRI key covers the decoded /Contents, including its zero padding.
    let mut contents = cms.to_vec();
    contents.resize(revision.contents.len() / 2 - 1, 0);
    let key = reader_sign::vri_key(&contents);
    let bytes = append(bytes, |doc| {
        let (root, mut catalog) = catalog_of(doc)?;
        let (_, mut dss) = sub_dict(doc, &catalog, b"DSS");
        let (_, mut index) = sub_dict(doc, &dss, b"VRI");
        let mut entry = Dict::new();
        entry.set("Cert", streams(doc, &mut dss, b"Certs", &certs)?);
        if !evidence.crls.is_empty() {
            entry.set("CRL", streams(doc, &mut dss, b"CRLs", &evidence.crls)?);
        }
        if !evidence.ocsps.is_empty() {
            entry.set("OCSP", streams(doc, &mut dss, b"OCSPs", &evidence.ocsps)?);
        }
        index.set(key.as_bytes(), doc.add(Obj::Dict(entry)));
        dss.set("VRI", doc.add(Obj::Dict(index)));
        catalog.set("DSS", doc.add(Obj::Dict(dss)));
        doc.set(root, Obj::Dict(catalog));
        let mut update = vec![];
        doc.write_update(&mut update, doc.sources[0].data().len() as u64, &mut SaveReport::default(), None)?;
        Ok(update)
    })?;
    let bytes = if evidence.archive {
        append(bytes, |doc| {
            let (root, mut catalog) = catalog_of(doc)?;
            let (af, mut form) = sub_dict(doc, &catalog, b"AcroForm");
            let Some(Obj::Array(mut fields)) = doc.dget(&form, b"Fields") else {
                return Err(invalid("missing signature fields"));
            };
            let names = forms::fields(doc);
            let mut n = 1;
            while names.iter().any(|f| f.name == format!("DocTimeStamp{n}")) {
                n += 1;
            }
            let value = doc.add(Obj::Null);
            // A signature field without a widget makes standard viewers synthesize
            // a malformed annotation. Use the same invisible widget as an approval.
            let widget = super::widget(doc, 0, [0.0; 4])?;
            let mut field = doc.get_dict(widget).ok_or_else(|| invalid("missing timestamp widget"))?;
            field.set("FT", Obj::name(b"Sig"));
            field.set("T", Obj::Str(encode_text(&format!("DocTimeStamp{n}"))));
            field.set("V", value);
            doc.set(widget, Obj::Dict(field));
            fields.push(Obj::Ref(widget));
            form.set("Fields", Obj::Array(fields));
            super::put_sub(doc, &mut catalog, b"AcroForm", af, form);
            if af.is_none() {
                doc.set(root, Obj::Dict(catalog));
            }
            let body = b"<</Type/DocTimeStamp/Filter/Adobe.PPKLite/SubFilter/ETSI.RFC3161".to_vec();
            let mut stamp = Revision::reserve(doc, value, body, 128 << 10)?;
            let token = reader_sign::document_timestamp(server, &stamp.parts(doc.sources[0].data())).map_err(|e| invalid(e.to_string()))?;
            stamp.fill(&token)?;
            Ok(stamp.update)
        })?
    } else {
        bytes
    };
    let buffer = Arc::new(Bytes::Owned(bytes));
    let doc = crate::edit::open(buffer.clone(), None, None)?;
    if !doc.catalog().is_some_and(|c| c.has(b"DSS")) {
        return Err(invalid("could not reopen the document security store"));
    }
    if evidence.archive {
        let reports = super::verify(&doc, &Trust::for_signing(Some(server)))?;
        if !reports.iter().any(|r| r.valid() && r.later_revision == Some(false) && r.verification.timestamp == "valid") {
            return Err(invalid("could not verify the final document timestamp"));
        }
    }
    drop(doc);
    let Some(Bytes::Owned(bytes)) = Arc::into_inner(buffer) else {
        return Err(invalid("could not finish the signed copy"));
    };
    Ok(bytes)
}

/// Read shared validation material once per document. Keep verification
/// offline, including when a certificate advertises a distribution point.
pub(super) fn evidence(doc: &EditDoc, trust: &Trust) -> Option<Trust> {
    let Obj::Dict(dss) = doc.dget(&doc.catalog()?, b"DSS")? else {
        return None;
    };
    let mut remaining = 32 << 20;
    let mut read = |key: &[u8]| {
        let mut entries = vec![];
        if let Some(Obj::Array(values)) = doc.dget(&dss, key) {
            for entry in values.into_iter().take(64) {
                let Obj::Stream(stream) = doc.resolve(&entry) else { continue };
                if let Some(bytes) = doc.stream_decoded_bounded(&stream, remaining) {
                    remaining -= bytes.len();
                    entries.push(bytes);
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        entries
    };
    Some(trust.with_dss(read(b"Certs"), read(b"CRLs"), read(b"OCSPs")))
}
