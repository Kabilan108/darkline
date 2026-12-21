//! One worker per signing session. Only public certificate details cross back to the page.

#![forbid(unsafe_code)]

use reader_ops::{
    Bytes,
    edit::{
        self,
        certificate::{self, Identity, Options, Placement, Trust},
    },
};
use serde::Deserialize;
use serde_json::json;
use std::{cell::RefCell, sync::Arc};
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

thread_local! {
    static IDENTITIES: RefCell<Vec<Identity>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Request {
    Load { pem: bool },
    Sign { fingerprint: String, field: Option<String>, details: bool, certify: Option<u8>, reason: String, location: String },
    Verify,
    Revision { index: usize },
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn assets(fonts: &[u8], cmaps: &[u8]) {
    reader_core::install_web_standard_fonts(fonts);
    reader_core::install_web_cmaps(cmaps);
}

fn open(pdf: Vec<u8>, password: Option<&str>) -> Result<edit::EditDoc, JsValue> {
    edit::open(Arc::new(Bytes::Owned(pdf)), password, None).map_err(|_| JsValue::from_str("read"))
}

fn password(secret: &[u8]) -> Result<&str, JsValue> {
    std::str::from_utf8(secret).map_err(|_| JsValue::from_str("credentials"))
}

fn load(pdf: Vec<u8>, pem: bool, data: &[u8], key: &[u8], secret: &[u8]) -> Result<Vec<u8>, JsValue> {
    // Dropping the file identities wipes their private keys, even if the new load fails.
    IDENTITIES.with_borrow_mut(Vec::clear);
    let password = password(secret)?;
    let ids =
        if pem { Identity::from_pem(data, (!key.is_empty()).then_some(key), password) } else { Identity::from_pkcs12(data, password) }
            .map_err(|e| JsValue::from_str(if e.is::<certificate::NoIdentities>() { "no_identities" } else { "credentials" }))?;
    if ids.is_empty() {
        return Err("no_identities".into());
    }
    let doc = open(pdf, None)?;
    let choices: Vec<_> = ids
        .iter()
        .map(|id| {
            json!({
                "name": id.display_name(),
                "issuer": id.issuer_name(),
                "expires": id.expires,
                "fingerprint": id.fingerprint,
            })
        })
        .collect();
    let result = json!({
        "choices": choices,
        "fields": certificate::unsigned_fields(&doc),
        "can_certify": !doc.is_signed(),
    });
    let bytes = serde_json::to_vec(&result).map_err(|_| JsValue::from_str("read"))?;
    IDENTITIES.set(ids);
    Ok(bytes)
}

#[wasm_bindgen]
pub fn request(meta: &str, pdf: Vec<u8>, data: Vec<u8>, key: Vec<u8>, secret: Vec<u8>) -> Result<Vec<u8>, JsValue> {
    // Take ownership of the transfer buffers so every return path erases them.
    let (data, key, secret) = (Zeroizing::new(data), Zeroizing::new(key), Zeroizing::new(secret));
    let request = serde_json::from_str::<Request>(meta).map_err(|_| JsValue::from_str("read"))?;
    match request {
        Request::Load { pem } => load(pdf, pem, &data, &key, &secret),
        Request::Sign { fingerprint, field, details, certify, reason, location } => IDENTITIES.with_borrow(|ids| {
            let identity = ids.iter().find(|id| id.fingerprint == fingerprint).ok_or("credentials")?;
            let options = Options {
                identity,
                pin: None,
                timestamp: None,
                show_details: field.is_some() && details,
                placement: field.map_or(Placement::Invisible, Placement::Field),
                appearance: None,
                reason: &reason,
                location: &location,
                contact: "",
                certify,
                pkcs7: false,
                long_term: None,
            };
            certificate::sign_bytes(open(pdf, None)?, options).map_err(|e| JsValue::from_str(&e.to_string()))
        }),
        Request::Verify | Request::Revision { .. } => {
            let trust = if data.is_empty() { Trust::default() } else { Trust::from_der(&data).map_err(|_| JsValue::from_str("root"))? };
            let doc = open(pdf, Some(password(&secret)?))?;
            let reports = certificate::verify(&doc, &trust).map_err(|_| JsValue::from_str("read"))?;
            if let Request::Revision { index } = request {
                reports.get(index).ok_or("read")?.signed_version(&doc).map_err(|_| JsValue::from_str("read"))
            } else {
                serde_json::to_vec(&reports).map_err(|_| JsValue::from_str("read"))
            }
        }
    }
}
