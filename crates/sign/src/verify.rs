//! Detached CMS verification is independent of trust. In particular, a root bundled
//! with the signer's certificate is never an instruction to trust that signer.
use super::{Oid, Result, TimestampServer, check_usage, detached::*, timestamp::*};
use cms::{
    cert::CertificateChoices,
    content_info::ContentInfo,
    signed_data::{CertificateSet, SignerIdentifier},
};
use der::{DateTime, Decode, Encode, asn1::OctetString};
use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime, pem::PemObject};
use schemars::JsonSchema;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};
use x509_cert::{
    Certificate,
    ext::pkix::{AuthorityKeyIdentifier, KeyUsage, SubjectKeyIdentifier, name::GeneralName},
    time::Time,
};

const SIGNING_TIME: Oid = Oid::new_unwrap("1.2.840.113549.1.9.5");
const SIGNATURE_TIMESTAMP: Oid = Oid::new_unwrap("1.2.840.113549.1.9.16.2.14");

#[derive(Clone)]
enum Roots {
    System(Vec<TrustAnchor<'static>>),
    Explicit(TrustAnchor<'static>),
}

/// The default checks the signed bytes and certificate, without requiring the
/// author of a freshly signed copy to be in the machine's trust store.
#[derive(Clone, Default)]
pub struct Trust {
    signer: Option<Roots>,
    pub(crate) timestamp: Option<CertificateDer<'static>>,
    intermediates: Vec<CertificateDer<'static>>,
    crls: Vec<Vec<u8>>,
    ocsps: Vec<super::ocsp::Response>,
}

impl Trust {
    /// An explicit root replaces the system store. Load once per inspection so
    /// every signature in a document is checked against the same roots.
    pub fn new(signer: Option<&Path>, timestamp: Option<&Path>) -> Result<Self> {
        let trust = if let Some(path) = signer {
            Self::from_der(&super::file::read(path)?)?
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            let roots = rustls_native_certs::load_native_certs()
                .certs
                .iter()
                .filter_map(|cert| webpki::anchor_from_trusted_cert(cert).ok().map(|anchor| anchor.to_owned()))
                .collect();
            #[cfg(target_arch = "wasm32")]
            let roots = Vec::new();
            Self { signer: Some(Roots::System(roots)), ..Self::default() }
        };
        trust.with_timestamp_root(timestamp)
    }

    /// A timestamp root is independent of the decision to check signer trust.
    pub fn with_timestamp_root(mut self, timestamp: Option<&Path>) -> Result<Self> {
        if let Some(path) = timestamp {
            let root = certificate(&super::file::read(path)?)?.into_owned();
            webpki::anchor_from_trusted_cert(&root)?;
            self.timestamp = Some(root);
        }
        Ok(self)
    }

    /// A signer root provided in memory, as DER or PEM.
    pub fn from_der(bytes: &[u8]) -> Result<Self> {
        let root = webpki::anchor_from_trusted_cert(&certificate(bytes)?)?.to_owned();
        Ok(Self { signer: Some(Roots::Explicit(root)), ..Self::default() })
    }

    /// Embedded certificates supplement the untrusted issuer pool only.
    pub fn with_dss(&self, certs: Vec<Vec<u8>>, crls: Vec<Vec<u8>>, ocsps: Vec<Vec<u8>>) -> Self {
        let intermediates = certs
            .into_iter()
            .filter_map(|bytes| {
                let cert = Certificate::from_der(&bytes).ok()?;
                let tbs = cert.tbs_certificate();
                if tbs.get_extension::<KeyUsage>().ok()?.is_some_and(|(_, usage)| !usage.key_cert_sign()) {
                    return None;
                }
                Some(CertificateDer::from(bytes))
            })
            .collect();
        let ocsps = ocsps.iter().filter_map(|raw| super::ocsp::parse(raw).ok()).collect();
        Self { intermediates, crls, ocsps, ..self.clone() }
    }

    pub fn for_signing(server: Option<&TimestampServer>) -> Self {
        Self { signer: None, timestamp: server.and_then(|s| s.root.clone()), ..Self::default() }
    }
}

fn certificate(bytes: &[u8]) -> Result<CertificateDer<'_>> {
    Ok(if bytes.first() == Some(&0x30) { CertificateDer::from_slice(bytes) } else { CertificateDer::from_pem_slice(bytes)? })
}

#[derive(Clone, Serialize, serde::Deserialize, JsonSchema)]
pub struct CertificateInfo {
    pub subject: String,
    pub common_name: Option<String>,
    pub issuer: String,
    pub serial: String,
    pub not_before: String,
    pub not_after: String,
}

#[derive(Clone, Serialize, serde::Deserialize, JsonSchema)]
pub struct Verification {
    pub integrity: String,
    /// Whether the signed content digest differed. Unknown if this check could not run.
    pub content_changed: Option<bool>,
    pub signer: Option<String>,
    pub fingerprint: Option<String>,
    pub signing_time: Option<String>,
    /// The signer claims a time in the PDF or CMS. A verified timestamp is independent.
    pub signing_time_source: Option<String>,
    pub certificate: Option<CertificateInfo>,
    pub certificate_valid: Option<bool>,
    pub certificate_usage: Option<bool>,
    pub certificate_time_source: Option<String>,
    pub trust: String,
    /// Signer chain revocation at the verified timestamp, or now if absent.
    pub revocation: String,
    /// Complete CRL evidence for both verified chains at the authenticated time.
    pub ltv: bool,
    /// Source of a verified path or the reason trust could not be established.
    pub trust_reason: Option<String>,
    pub chain: Vec<String>,
    pub timestamp: String,
    pub timestamp_time: Option<String>,
    pub timestamp_provider: Option<String>,
    pub error: Option<String>,
}

impl Verification {
    pub fn signer_name(&self) -> Option<&str> {
        self.certificate.as_ref().and_then(|cert| cert.common_name.as_deref()).or(self.signer.as_deref())
    }

    fn new(status: &str, error: Option<String>) -> Self {
        Self {
            integrity: status.into(),
            content_changed: None,
            signer: None,
            fingerprint: None,
            signing_time: None,
            signing_time_source: None,
            certificate: None,
            certificate_valid: None,
            certificate_usage: None,
            certificate_time_source: None,
            trust: "not_checked".into(),
            revocation: "not_checked".into(),
            ltv: false,
            trust_reason: None,
            chain: vec![],
            timestamp: "not_checked".into(),
            timestamp_time: None,
            timestamp_provider: None,
            error,
        }
    }
    pub fn invalid(error: impl Into<String>) -> Self {
        Self::new("invalid", Some(error.into()))
    }
    pub fn unsupported(error: impl Into<String>) -> Self {
        Self::new("unsupported", Some(error.into()))
    }
    pub fn content_changed(&self) -> bool {
        self.content_changed == Some(true)
    }
    pub fn valid(&self) -> bool {
        self.integrity == "valid"
            && self.certificate_valid == Some(true)
            && self.certificate_usage == Some(true)
            && matches!(self.trust.as_str(), "trusted" | "not_checked")
            && matches!(self.timestamp.as_str(), "absent" | "valid")
            && self.revocation != "revoked"
            && self.error.is_none()
    }
}

/// One inspection borrows one immutable file. Later signatures hash the same
/// prefix, *including* all earlier /Contents, so only the state before the
/// current hole is reusable. Out-of-order fields simply restart that digest.
pub struct DocumentHashes<'a> {
    bytes: &'a [u8],
    consumed: &'a dyn Fn(&[u8]),
    sha256: (usize, Sha256),
    sha384: (usize, sha2::Sha384),
    sha512: (usize, sha2::Sha512),
}

impl<'a> DocumentHashes<'a> {
    pub fn new(bytes: &'a [u8], consumed: &'a dyn Fn(&[u8])) -> Self {
        Self { bytes, consumed, sha256: Default::default(), sha384: Default::default(), sha512: Default::default() }
    }

    fn hash(&mut self, oid: Oid, parts: &[&[u8]]) -> Result<Vec<u8>> {
        let [first, last] = parts else { return Err("expected two signed ranges".into()) };
        if self.bytes.as_ptr() != first.as_ptr() || self.bytes.len() < first.len() {
            return Err("different document in signature ranges".into());
        }
        fn finish<D: Digest + Clone>(state: &mut (usize, D), first: &[u8], last: &[u8], consumed: &dyn Fn(&[u8])) -> Vec<u8> {
            if first.len() < state.0 {
                *state = (0, D::new());
            }
            for chunk in first[state.0..].chunks(1 << 20) {
                state.1.update(chunk);
                consumed(chunk);
            }
            state.0 = first.len();
            let mut digest = state.1.clone();
            for chunk in last.chunks(1 << 20) {
                digest.update(chunk);
                consumed(chunk);
            }
            digest.finalize().to_vec()
        }
        Ok(match oid {
            SHA256_OID => finish(&mut self.sha256, first, last, self.consumed),
            SHA384_OID => finish(&mut self.sha384, first, last, self.consumed),
            SHA512_OID => finish(&mut self.sha512, first, last, self.consumed),
            _ => return Err("unsupported digest algorithm".into()),
        })
    }
}

pub fn verify(
    cms: &[u8],
    hashes: &mut DocumentHashes<'_>,
    parts: &[&[u8]],
    claimed_time: Option<String>,
    cades: bool,
    trust: &Trust,
) -> Verification {
    let mut report = Verification::new("invalid", None);
    if let Some(time) = claimed_time {
        report.signing_time = Some(time);
        report.signing_time_source = Some("pdf".into());
    }
    if let Err(e) = check(&mut report, cms, hashes, parts, cades, trust) {
        let message = e.to_string();
        if message.starts_with("unsupported ") {
            report.integrity = "unsupported".into();
        }
        report.error = Some(message);
    }
    report
}

fn check(
    report: &mut Verification,
    cms: &[u8],
    hashes: &mut DocumentHashes<'_>,
    parts: &[&[u8]],
    cades: bool,
    trust: &Trust,
) -> Result<()> {
    // NSS streams the outer PKCS#7 envelope using BER indefinite lengths.
    // Keep the signed attributes strictly DER, including the original SET order.
    let (token, padding) = if !cades && cms.starts_with(&[0x30, 0x80]) {
        use der::{EncodingRules, Reader, SliceReader};
        let mut reader = SliceReader::new_with_encoding_rules(cms, EncodingRules::Ber)?;
        let mut token = ContentInfo::decode(&mut reader)?;
        let data = token.content.decode_as_encoding::<cms::signed_data::SignedData>(EncodingRules::Ber)?;
        if !token.content.value().ends_with(&data.signer_infos.to_der()?) {
            return Err("noncanonical CMS signer information".into());
        }
        token.content = der::Any::encode_from(&data)?;
        (token, &cms[usize::try_from(reader.position())?..])
    } else {
        ContentInfo::from_der_partial(cms)?
    };
    if padding.iter().any(|&b| b != 0) {
        return Err("unexpected data after CMS signature".into());
    }
    let data = signed_data(&token)?;
    if data.encap_content_info.econtent_type != DATA || data.encap_content_info.econtent.is_some() {
        return Err("expected a detached document signature".into());
    }
    if data.signer_infos.0.len() != 1 {
        return Err("unsupported number of CMS signers".into());
    }
    let signer = data.signer_infos.0.get(0).ok_or("missing signer")?;
    let attrs = signer.signed_attrs.as_ref().ok_or("unsupported signature without signed attributes")?;
    if require(attrs, CONTENT_TYPE)?.decode_as::<Oid>()? != DATA {
        return Err("incorrect CMS content type".into());
    }
    let mut leaf = None;
    let mut chain = vec![];
    let embedded = data.certificates.as_ref().ok_or("missing embedded certificates")?;
    for choice in embedded.0.iter() {
        let CertificateChoices::Certificate(cert) = choice else { continue };
        let tbs = cert.tbs_certificate();
        let matches = match &signer.sid {
            SignerIdentifier::IssuerAndSerialNumber(id) => tbs.issuer() == &id.issuer && tbs.serial_number() == &id.serial_number,
            SignerIdentifier::SubjectKeyIdentifier(id) => tbs.get_extension::<SubjectKeyIdentifier>()?.is_some_and(|(_, ski)| &ski == id),
        };
        let der = CertificateDer::from(cert.to_der()?);
        report.chain.push(tbs.subject().to_string());
        if matches {
            if leaf.replace((cert, der)).is_some() {
                return Err("ambiguous CMS signing certificate".into());
            }
        } else if tbs.get_extension::<KeyUsage>()?.is_none_or(|(_, u)| u.key_cert_sign()) {
            chain.push(der);
        }
    }
    let (cert, der) = leaf.ok_or("CMS signing certificate not found")?;
    let tbs = cert.tbs_certificate();
    report.signer = Some(tbs.subject().to_string());
    report.fingerprint = Some(hex::encode(Sha256::digest(der.as_ref())));
    report.certificate = Some(CertificateInfo {
        subject: tbs.subject().to_string(),
        common_name: tbs.subject().common_name().ok().flatten().map(String::from).filter(|s| !s.trim().is_empty()),
        issuer: tbs.issuer().to_string(),
        serial: hex::encode_upper(tbs.serial_number().as_bytes()),
        not_before: tbs.validity().not_before.to_date_time().to_string(),
        not_after: tbs.validity().not_after.to_date_time().to_string(),
    });
    let allowed = check_usage(cert, None);
    report.certificate_usage = Some(allowed.is_ok());
    if cades || attrs.iter().any(|a| matches!(a.oid, SIGNING_CERT | SIGNING_CERT_V2)) {
        binding(attrs, der.as_ref())?;
    }
    let end = webpki::EndEntityCert::try_from(&der)?;
    verify_signature(&end, signer, &attrs.to_der()?)?;
    let digest = require(attrs, MESSAGE_DIGEST)?.decode_as::<OctetString>()?;
    report.content_changed = Some(digest.as_bytes() != hashes.hash(signer.digest_alg.oid, parts)?);
    if report.content_changed() {
        return Err("signed PDF bytes have changed".into());
    }
    if attrs.iter().any(|a| a.oid == SIGNING_TIME) {
        let when = Time::from_der(&require(attrs, SIGNING_TIME)?.to_der()?)?;
        report.signing_time = Some(when.to_date_time().to_string());
        report.signing_time_source = Some("cms".into());
    }
    report.integrity = "valid".into();

    // Only a separately authenticated timestamp can replace the signer's claimed time.
    let mut at = None;
    let evidence = trust.evidence();
    let mut timestamp_covered = false;
    if let Some(unsigned) = &signer.unsigned_attrs
        && unsigned.iter().any(|a| a.oid == SIGNATURE_TIMESTAMP)
    {
        let stamp = (|| -> Result<_> {
            let token = require(unsigned, SIGNATURE_TIMESTAMP)?.decode_as::<ContentInfo>()?;
            verify_signature_timestamp(&token, signer.signature.as_bytes(), trust.timestamp.as_ref(), evidence)
        })();
        match stamp {
            Ok((when, provider, covered)) => {
                timestamp_covered = covered;
                report.timestamp = "valid".into();
                report.timestamp_time = Some(DateTime::from_unix_duration(Duration::from_secs(when.as_secs()))?.to_string());
                report.timestamp_provider = Some(provider);
                at = Some(when);
            }
            Err(e) => {
                let msg = e.to_string();
                report.timestamp = if msg.starts_with("untrusted ") {
                    "untrusted"
                } else if msg.starts_with("unsupported ") {
                    "unsupported"
                } else {
                    "invalid"
                }
                .into();
                report.error = Some(msg);
            }
        }
    } else {
        report.timestamp = "absent".into();
    }
    let claimed = (|| {
        let time = time::OffsetDateTime::parse(report.signing_time.as_deref()?, &time::format_description::well_known::Rfc3339).ok()?;
        Some(UnixTime::since_unix_epoch(Duration::from_secs(time.unix_timestamp().try_into().ok()?)))
    })();
    // Report validity at the claimed time, but never let a signer backdate a
    // trust decision. Only an authenticated timestamp establishes past trust.
    let trusted_time = match at {
        Some(time) => time,
        None => UnixTime::since_unix_epoch(crate::now().duration_since(std::time::UNIX_EPOCH)?),
    };
    let (when, source) = match (at, claimed) {
        (Some(t), _) => (t, "timestamp"),
        (_, Some(t)) => (t, "signing_time"),
        _ => (trusted_time, "current_time"),
    };
    let valid = tbs.validity();
    report.certificate_time_source = Some(source.into());
    report.certificate_valid =
        Some((valid.not_before.to_unix_duration().as_secs()..=valid.not_after.to_unix_duration().as_secs()).contains(&when.as_secs()));
    let Some((anchors, source)) = trust.signer_roots() else { return allowed.map(drop) };
    report.trust = "untrusted".into();
    let allowed = allowed.inspect_err(|_| report.trust_reason = Some("invalid_usage".into()))?;
    evidence.extend_chain(&mut chain);
    let mut failure = None;
    for usage in allowed {
        match end.verify_for_usage(
            webpki::ALL_VERIFICATION_ALGS,
            anchors,
            &chain,
            trusted_time,
            webpki::KeyUsage::required_if_present(usage.as_bytes()),
            None,
            None,
        ) {
            Ok(_) => {
                report.trust = "trusted".into();
                report.trust_reason = Some(source.into());
                if !trust.crls.is_empty() || !trust.ocsps.is_empty() {
                    match evidence.check_revocation(&end, anchors, &chain, trusted_time, usage) {
                        Ok(_) => {
                            report.revocation = "good".into();
                            report.ltv = cades && timestamp_covered;
                        }
                        Err(webpki::Error::CertRevoked) => report.revocation = "revoked".into(),
                        Err(_) => report.revocation = "unknown".into(),
                    }
                }
                return Ok(());
            }
            // Prefer the path error for a permitted purpose over failures
            // caused by trying alternative document-signing OIDs.
            Err(webpki::Error::RequiredEkuNotFoundContext(_)) => {}
            Err(error) => failure = Some(error),
        }
    }
    let reason = match failure {
        None => "invalid_usage",
        Some(webpki::Error::CertExpired { .. }) => "expired",
        Some(webpki::Error::CertNotValidYet { .. }) => "not_yet_valid",
        Some(webpki::Error::UnknownIssuer | webpki::Error::CaUsedAsEndEntity) if self_signed(cert).unwrap_or(false) => "self_signed",
        Some(webpki::Error::UnknownIssuer) if anchors.is_empty() => "no_system_roots",
        Some(webpki::Error::UnknownIssuer) => issuer_reason(cert, embedded),
        Some(_) => "invalid_chain",
    };
    report.trust_reason = Some(reason.into());
    Ok(())
}

impl Trust {
    pub(super) fn evidence(&self) -> super::validation::Evidence<'_> {
        super::validation::Evidence { intermediates: &self.intermediates, crls: &self.crls, ocsps: &self.ocsps }
    }

    pub(super) fn signer_roots(&self) -> Option<(&[TrustAnchor<'static>], &'static str)> {
        Some(match self.signer.as_ref()? {
            Roots::System(anchors) => (anchors.as_slice(), "system_root"),
            Roots::Explicit(anchor) => (std::slice::from_ref(anchor), "explicit_root"),
        })
    }
}

// A matching subject and issuer alone also occurs during CA key rollover.
pub(super) fn self_signed(cert: &Certificate) -> Result<bool> {
    let tbs = cert.tbs_certificate();
    if tbs.subject() != tbs.issuer() || tbs.signature() != cert.signature_algorithm() {
        return Ok(false);
    }
    let der = CertificateDer::from(cert.to_der()?);
    let end = webpki::EndEntityCert::try_from(&der)?;
    let algorithm = der::Any::encode_from(cert.signature_algorithm())?;
    let signed = tbs.to_der()?;
    let signature = cert.signature().as_bytes().ok_or("invalid certificate signature")?;
    Ok(webpki::ALL_VERIFICATION_ALGS
        .iter()
        .any(|alg| alg.signature_alg_id().as_ref() == algorithm.value() && end.verify_signature(*alg, &signed, signature).is_ok()))
}

// Diagnose only an unambiguous chain. Without the issuer's own issuer in
// AuthorityKeyIdentifier, an omitted root looks just like a missing intermediate.
fn issuer_reason<'a>(mut child: &'a Certificate, embedded: &'a CertificateSet) -> &'static str {
    for _ in 0..12 {
        let tbs = child.tbs_certificate();
        let mut issuers = embedded.0.iter().filter_map(|choice| match choice {
            CertificateChoices::Certificate(cert) if cert.tbs_certificate().subject() == tbs.issuer() => Some(cert),
            _ => None,
        });
        let Some(issuer) = issuers.next() else {
            if let Ok(Some((_, id))) = tbs.get_extension::<AuthorityKeyIdentifier>()
                && let Some([GeneralName::DirectoryName(parent)]) = id.authority_cert_issuer.as_deref()
            {
                return if parent == tbs.issuer() { "untrusted_root" } else { "missing_intermediate" };
            }
            break;
        };
        if issuers.next().is_some() || !super::issued_by(child, issuer).unwrap_or(false) {
            break;
        }
        if self_signed(issuer).unwrap_or(false) {
            return "untrusted_root";
        }
        child = issuer;
    }
    "unknown_issuer"
}
