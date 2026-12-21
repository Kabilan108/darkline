//! Collect evidence for the signer and the timestamp authority. A certificate
//! being present in a DSS does not make it a trust anchor.
use super::{
    Certificate, Oid, Result, TimestampServer, issued_by,
    timestamp::{require, signed_data, verify_signature_timestamp},
};
use cms::{cert::CertificateChoices, content_info::ContentInfo, signed_data::SignerIdentifier};
use der::{AnyRef, Decode, Encode};
use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime};
use sha1::{Digest, Sha1};
use x509_cert::{
    ext::pkix::{KeyUsage, SubjectKeyIdentifier},
    time::Time,
};

const STAMP: Oid = Oid::new_unwrap("1.2.840.113549.1.9.16.2.14");

/// ISO 32000-2 uses SHA-1 only as the index into the VRI dictionary.
pub fn vri_key(contents: &[u8]) -> String {
    hex::encode_upper(Sha1::digest(contents))
}

pub fn check_crls(crls: &[Vec<u8>]) -> Result<()> {
    if crls.is_empty() || crls.len() > 64 || crls.iter().map(Vec::len).sum::<usize>() > 32 << 20 {
        return Err("provide up to 64 DER revocation lists, at most 32 MiB in total".into());
    }
    for bytes in crls {
        webpki::BorrowedCertRevocationList::from_der(bytes)?;
    }
    Ok(())
}

fn collect(token: &ContentInfo, certs: &mut Vec<Certificate>) -> Result<Certificate> {
    let data = signed_data(token)?;
    let signer = data.signer_infos.0.get(0).ok_or("missing CMS signer")?;
    let mut leaf = None;
    for choice in data.certificates.as_ref().ok_or("missing certificates")?.0.iter() {
        let CertificateChoices::Certificate(cert) = choice else {
            continue;
        };
        let tbs = cert.tbs_certificate();
        let matches = match &signer.sid {
            SignerIdentifier::IssuerAndSerialNumber(id) => tbs.issuer() == &id.issuer && tbs.serial_number() == &id.serial_number,
            SignerIdentifier::SubjectKeyIdentifier(id) => tbs.get_extension::<SubjectKeyIdentifier>()?.is_some_and(|(_, ski)| &ski == id),
        };
        if matches {
            leaf = Some(cert.clone());
        }
        if !certs.contains(cert) {
            certs.push(cert.clone());
        }
    }
    leaf.ok_or_else(|| "missing signing certificate".into())
}

/// The same offline evidence can serve several signatures, each at its own
/// authenticated time. Only caller-supplied trust stores provide anchors.
#[derive(Clone, Copy, Default)]
pub(super) struct Evidence<'a> {
    pub intermediates: &'a [CertificateDer<'static>],
    pub crls: &'a [Vec<u8>],
}

impl Evidence<'_> {
    pub fn extend_chain(&self, chain: &mut Vec<CertificateDer<'static>>) {
        for cert in self.intermediates {
            if !chain.contains(cert) {
                chain.push(cert.clone());
            }
        }
    }

    pub fn check_revocation(
        &self,
        end: &webpki::EndEntityCert<'_>,
        anchors: &[TrustAnchor<'_>],
        chain: &[CertificateDer<'_>],
        at: UnixTime,
        usage: &'static Oid,
    ) -> std::result::Result<(), webpki::Error> {
        let lists: Vec<webpki::CertRevocationList<'_>> = self.crls.iter().filter_map(|raw| current_crl(raw, at)).collect();
        let mut refs = lists.iter().collect::<Vec<_>>();
        let mut result = Err(webpki::Error::UnknownRevocationStatus);
        // webpki uses the first authoritative list per certificate. Give overlapping
        // lists a turn first so an earlier one cannot mask a revocation. Leave
        // distribution point matching and the entire chain check to webpki.
        for i in 0..lists.len() {
            if i != 0 && !lists[..i].iter().any(|list| list.issuer() == lists[i].issuer()) {
                continue;
            }
            refs.swap(0, i);
            let options = webpki::RevocationOptionsBuilder::new(&refs)
                .map_err(|_| webpki::Error::UnknownRevocationStatus)?
                .with_expiration_policy(webpki::ExpirationPolicy::Enforce)
                .build();
            let checked = end
                .verify_for_usage(
                    webpki::ALL_VERIFICATION_ALGS,
                    anchors,
                    chain,
                    at,
                    webpki::KeyUsage::required_if_present(usage.as_bytes()),
                    Some(options),
                    None,
                )
                .map(drop);
            refs.swap(0, i);
            if matches!(checked, Err(webpki::Error::CertRevoked)) {
                return checked;
            }
            if i == 0 || checked.is_err() {
                result = checked;
            }
        }
        result
    }
}

fn current_crl(raw: &[u8], at: UnixTime) -> Option<webpki::CertRevocationList<'_>> {
    let crl = webpki::BorrowedCertRevocationList::from_der(raw).ok()?;
    // webpki enforces nextUpdate only after choosing a list, and does not
    // expose thisUpdate. Read just the v2 header, not all revoked entries.
    let list = AnyRef::from_der(raw).ok()?.decode_as::<Vec<AnyRef<'_>>>().ok()?;
    let fields = list.first()?.decode_as::<Vec<AnyRef<'_>>>().ok()?;
    let [_, _, _, this, next, ..] = fields.as_slice() else { return None };
    let start = this.decode_as::<Time>().ok()?.to_unix_duration().as_secs();
    let end = next.decode_as::<Time>().ok()?.to_unix_duration().as_secs();
    (start..end).contains(&at.as_secs()).then(|| crl.into())
}

/// Only a complete issuer path with fresh, signed status evidence can be
/// archived. A local self-signed test identity cannot supply that evidence.
pub fn validation_certs(cms: &[u8], crls: &[Vec<u8>], server: &TimestampServer) -> Result<Vec<Vec<u8>>> {
    check_crls(crls)?;
    let token = ContentInfo::from_der(cms)?;
    let data = signed_data(&token)?;
    let info = data.signer_infos.0.get(0).ok_or("missing CMS signer")?;
    let attrs = info.unsigned_attrs.as_ref().ok_or("missing timestamp")?;
    let timestamp = require(attrs, STAMP)?.decode_as::<ContentInfo>()?;
    let evidence = Evidence { crls, ..Evidence::default() };
    let (at, _, covered) = verify_signature_timestamp(&timestamp, info.signature.as_bytes(), server.root.as_ref(), evidence)?;
    if !covered {
        return Err("missing current issuer revocation list for the timestamp chain".into());
    }

    let mut certs = Vec::new();
    let signer = collect(&token, &mut certs)?;
    collect(&timestamp, &mut certs)?;
    if let Some(root) = &server.root {
        let cert = Certificate::from_der(root.as_ref())?;
        if !certs.contains(&cert) {
            certs.push(cert);
        }
    }
    // At creation we check coverage of the local identity's chain, not
    // whether a future reader trusts it. Its root never enters reader trust.
    let mut child = &signer;
    let mut chain = Vec::new();
    let mut root = None;
    while let Some(issuer) = certs.iter().find(|issuer| issued_by(child, issuer).unwrap_or(false)) {
        if chain.len() >= 12 {
            return Err("issuer path too long for long-term validation".into());
        }
        let authority = issuer.tbs_certificate();
        if authority.get_extension::<KeyUsage>()?.is_some_and(|(_, usage)| !usage.crl_sign()) {
            return Err("issuer is not authorized to sign revocation lists".into());
        }
        if super::verify::self_signed(issuer)? {
            root = Some(webpki::anchor_from_trusted_cert(&CertificateDer::from(issuer.to_der()?))?.to_owned());
            break;
        }
        chain.push(CertificateDer::from(issuer.to_der()?));
        child = issuer;
    }
    let system;
    let anchors = if let Some(root) = &root {
        std::slice::from_ref(root)
    } else {
        system = super::Trust::new(None, None)?;
        system.signer_roots().ok_or("missing signer roots")?.0
    };
    let der = CertificateDer::from(signer.to_der()?);
    let end = webpki::EndEntityCert::try_from(&der)?;
    let mut result = Err(webpki::Error::UnknownIssuer);
    for usage in super::check_usage(&signer, None)? {
        result = evidence.check_revocation(&end, anchors, &chain, at, usage);
        if !matches!(result, Err(webpki::Error::RequiredEkuNotFoundContext(_))) {
            break;
        }
    }
    result.map_err(|e| format!("could not verify long-term signer revocation evidence ({e})"))?;
    certs.iter().map(|c| c.to_der().map_err(Into::into)).collect()
}
