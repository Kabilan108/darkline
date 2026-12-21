//! Offline RFC 6960 evidence. Authenticate each response with the issuer on
//! the verified path, never a key supplied by the response itself.
use super::{Oid, Result};
use der::{AnyRef, Decode, Encode, Tag};
use rustls_pki_types::{SubjectPublicKeyInfoDer, UnixTime};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use x509_ocsp::{BasicOcspResponse, CertStatus, OcspResponse, OcspResponseStatus, ResponderId};

#[derive(Clone)]
pub(super) struct Response {
    basic: BasicOcspResponse,
    signed: Vec<u8>,
}

pub(super) fn parse(raw: &[u8]) -> Result<Response> {
    if raw.len() > 128 << 10 {
        return Err("OCSP response exceeds 128 KiB".into());
    }
    let response = OcspResponse::from_der(raw)?;
    let bytes = response.response_bytes.ok_or("missing OCSP response bytes")?;
    if response.response_status != OcspResponseStatus::Successful || bytes.response_type != Oid::new_unwrap("1.3.6.1.5.5.7.48.1.1") {
        return Err("expected a successful basic OCSP response".into());
    }
    let basic = BasicOcspResponse::from_der(bytes.response.as_bytes())?;
    let data = &basic.tbs_response_data;
    if data.responses.is_empty()
        || data.responses.len() > 64
        || data.response_extensions.iter().flatten().any(|e| e.critical)
        || data.responses.iter().any(|r| r.single_extensions.iter().flatten().any(|e| e.critical))
    {
        return Err("unsupported OCSP response entries or critical extensions".into());
    }
    if data.responses.iter().any(|r| r.next_update.is_none()) {
        return Err("offline OCSP evidence requires nextUpdate".into());
    }
    // Preserve the wire encoding of ResponseData, including optional fields.
    let fields = AnyRef::from_der(bytes.response.as_bytes())?.decode_as::<Vec<AnyRef<'_>>>()?;
    let signed = fields.first().ok_or("missing signed OCSP data")?.to_der()?;
    Ok(Response { basic, signed })
}

fn matches_hash(oid: Oid, input: &[u8], expected: &[u8]) -> bool {
    const SHA1: Oid = Oid::new_unwrap("1.3.14.3.2.26");
    match oid {
        // SHA-1 here identifies the issuer, never the response signature.
        SHA1 => &Sha1::digest(input)[..] == expected,
        super::detached::SHA256_OID => &Sha256::digest(input)[..] == expected,
        _ => false,
    }
}

impl Response {
    fn status(&self, child: &webpki::Cert<'_>, issuer: &SubjectPublicKeyInfoDer<'_>, at: u64) -> Result<Option<bool>> {
        let data = &self.basic.tbs_response_data;
        let produced = data.produced_at.0.to_unix_duration().as_secs();
        // producedAt can postdate the signature. As with CRLs, the authenticated
        // signing time must still fall in [thisUpdate, nextUpdate).
        if produced > super::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() + 300 {
            return Ok(None);
        }
        let name = AnyRef::new(Tag::Sequence, child.issuer())?.to_der()?;
        let spki = pkcs8::SubjectPublicKeyInfoRef::from_der(issuer)?;
        let key = spki.subject_public_key.raw_bytes();
        let matches = match &data.responder_id {
            ResponderId::ByKey(hash) => hash.as_bytes() == &Sha1::digest(key)[..],
            ResponderId::ByName(subject) => subject.to_der()? == name,
        };
        if !matches {
            return Ok(None);
        }
        let mut status = None;
        for single in &data.responses {
            let id = &single.cert_id;
            let oid = id.hash_algorithm.oid;
            let start = single.this_update.0.to_unix_duration().as_secs();
            let Some(end) = single.next_update.map(|t| t.0.to_unix_duration().as_secs()) else { continue };
            if !(start..end).contains(&at)
                || !(start..end).contains(&produced)
                || AnyRef::from_der(&id.serial_number.to_der()?)?.value() != child.serial()
                || !matches_hash(oid, &name, id.issuer_name_hash.as_bytes())
                || !matches_hash(oid, key, id.issuer_key_hash.as_bytes())
            {
                continue;
            }
            match single.cert_status {
                CertStatus::Good(_) => status = Some(true),
                CertStatus::Unknown(_) => continue,
                // Never use a revoked response as positive historical evidence.
                CertStatus::Revoked(_) => {
                    status = Some(false);
                    break;
                }
            }
        }
        if status.is_none() {
            return Ok(None);
        }
        let algorithm = self.basic.signature_algorithm.to_der()?;
        let id = AnyRef::from_der(&algorithm)?.value();
        let signature = self.basic.signature.as_bytes().ok_or("invalid OCSP signature encoding")?;
        let public = webpki::RawPublicKeyEntity::try_from(issuer)?;
        Ok(status.filter(|_| {
            webpki::ALL_VERIFICATION_ALGS
                .iter()
                .any(|&alg| alg.signature_alg_id().as_ref() == id && public.verify_signature(alg, &self.signed, signature).is_ok())
        }))
    }
}

/// Each certificate on the path with the key that must sign its status.
fn hops<'a>(path: &'a webpki::VerifiedPath<'a>) -> impl Iterator<Item = (&'a webpki::Cert<'a>, SubjectPublicKeyInfoDer<'static>)> {
    let children = std::iter::once(&**path.end_entity()).chain(path.intermediate_certificates());
    let keys = path
        .intermediate_certificates()
        .map(|cert| cert.subject_public_key_info())
        .chain(std::iter::once(webpki::spki_for_anchor(path.anchor())));
    children.zip(keys)
}

/// Whether an authenticated response revokes any certificate on the path.
pub(super) fn revoked(path: &webpki::VerifiedPath<'_>, responses: &[Response], at: UnixTime) -> bool {
    hops(path).any(|(child, issuer)| {
        responses.iter().any(|response| matches!(response.status(child, &issuer, at.as_secs()), Ok(Some(false))))
    })
}

pub(super) fn check(
    path: &webpki::VerifiedPath<'_>,
    responses: &[Response],
    lists: &[webpki::CertRevocationList<'_>],
    at: UnixTime,
) -> std::result::Result<(), webpki::Error> {
    let mut complete = true;
    for (child, issuer) in hops(path) {
        // webpki allows a missing CRL here, never a failed signature. An unscoped
        // matching list always applies, so this verified path already checked it.
        let mut good = lists.iter().any(|list| list.issuer() == child.issuer() && list.issuing_distribution_point().is_none());
        for response in responses {
            match response.status(child, &issuer, at.as_secs()) {
                Ok(Some(false)) => return Err(webpki::Error::CertRevoked),
                Ok(Some(true)) => good = true,
                _ => {}
            }
        }
        complete &= good;
    }
    complete.then_some(()).ok_or(webpki::Error::UnknownRevocationStatus)
}
