//! RFC 3161 / RFC 5816. A successful HTTP request alone says nothing about what
//! was stamped or by whom. Authenticate the entire response before embedding it.
use super::{Oid, Result, Timestamp, detached::*, validation::Evidence};
use cms::{
    cert::CertificateChoices,
    content_info::ContentInfo,
    signed_data::{SignedData, SignerIdentifier, SignerInfo},
};
use der::{
    Any, AnyRef, Decode, Encode, Sequence, Tag, Tagged,
    asn1::{GeneralizedTime, Int, OctetString, Uint},
};
#[cfg(not(target_arch = "wasm32"))]
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime};
use sha2::{Digest, Sha256, Sha384, Sha512};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::time::Duration;
use x509_cert::{
    attr::Attributes,
    ext::{
        Extensions,
        pkix::{ExtendedKeyUsage, KeyUsage, SubjectAltName, name::GeneralName},
    },
    spki::AlgorithmIdentifierOwned,
};

const SHA256: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.1");
const SHA384: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.2");
const SHA512: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.3");
const TST_INFO: Oid = Oid::new_unwrap("1.2.840.113549.1.9.16.1.4");
const TIME_STAMPING: Oid = Oid::new_unwrap("1.3.6.1.5.5.7.3.8");
pub(crate) const SIGNING_CERT: Oid = Oid::new_unwrap("1.2.840.113549.1.9.16.2.12");

// The TLS bundle omits DigiCert Trusted Root G4. Pin the self-signed certificate
// for timestamping only, independent of any cross-certificate in the response.
// SHA-256 from DigiCert's root directory: 552f7bdcf1a7af9e6ce672017f4f12abf77240c78e761ac203d1d9d20ac89988.
static DIGICERT_G4: CertificateDer<'static> = CertificateDer::from_slice(include_bytes!("../digicert-trusted-root-g4.der"));

pub struct TimestampServer {
    #[cfg(not(target_arch = "wasm32"))]
    uri: ureq::http::Uri,
    pub(crate) root: Option<CertificateDer<'static>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl TimestampServer {
    // The service accepts HTTP. The signed imprint and fresh nonce authenticate its reply.
    pub const DIGICERT_URL: &str = "http://timestamp.digicert.com";

    // Resolve configuration before asking a hardware device to authorize a signature.
    pub fn new(url: &str, root: Option<&Path>) -> Result<Self> {
        let uri = Self::parse(url).ok_or("use an HTTP or HTTPS timestamp URL without credentials")?;
        let root = match root {
            Some(path) => Some(CertificateDer::from_pem_slice(&super::file::read(path)?)?),
            None if uri.host().is_some_and(|host| host.eq_ignore_ascii_case("timestamp.digicert.com")) => Some(DIGICERT_G4.clone()),
            None => None,
        };
        if let Some(der) = &root {
            webpki::anchor_from_trusted_cert(der)?;
        }
        Ok(Self { uri, root })
    }

    pub fn valid_url(url: &str) -> bool {
        Self::parse(url).is_some()
    }

    fn parse(url: &str) -> Option<ureq::http::Uri> {
        let uri: ureq::http::Uri = url.parse().ok()?;
        (matches!(uri.scheme_str(), Some("http" | "https"))
            && uri.authority().is_some_and(|a| !a.host().is_empty() && !a.as_str().contains('@'))
            && !url.contains('#'))
        .then_some(uri)
    }
}

#[derive(Sequence)]
struct Imprint {
    algorithm: AlgorithmIdentifierOwned,
    hash: OctetString,
}

#[derive(Sequence)]
struct Request {
    version: u8,
    imprint: Imprint,
    nonce: Uint,
    cert_req: bool,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Sequence)]
struct Response {
    status: Vec<Any>,
    token: Option<ContentInfo>,
}

#[cfg(target_arch = "wasm32")]
impl Timestamp for TimestampServer {
    fn token(&self, _: &[u8]) -> Result<ContentInfo> {
        Err("timestamps require a desktop device".into())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Timestamp for TimestampServer {
    fn token(&self, imprint: &[u8]) -> Result<ContentInfo> {
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|_| "no timestamp nonce available")?;
        let query = Request {
            version: 1,
            imprint: Imprint {
                algorithm: AlgorithmIdentifierOwned { oid: SHA256, parameters: None },
                hash: OctetString::new(imprint.to_vec())?,
            },
            nonce: Uint::new(&random)?,
            cert_req: true,
        };
        let agent: ureq::Agent =
            ureq::Agent::config_builder().max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build().into();
        let mut response = agent
            .post(self.uri.clone())
            .header("Content-Type", "application/timestamp-query")
            .header("Accept", "application/timestamp-reply")
            .send(query.to_der()?.as_slice())
            .map_err(|_| "could not reach the timestamp server")?;
        if !response.status().is_success() {
            return Err("timestamp request refused".into());
        }
        let body = response.body_mut().with_config().limit(128 << 10).read_to_vec()?;
        let response = Response::from_der(&body)?;
        if response.status.first().ok_or("missing status")?.decode_as::<u8>()? > 1 {
            return Err("the server rejected the timestamp request".into());
        }
        let token = response.token.ok_or("missing timestamp token")?;
        verify(&token, Expected::Request(&query), self.root.as_ref(), Evidence::default())?;
        Ok(token)
    }
}

pub(crate) fn signed_data(token: &ContentInfo) -> Result<SignedData> {
    if token.content_type != SIGNED_DATA {
        return Err("expected CMS signed data".into());
    }
    let data = token.content.decode_as::<SignedData>()?;
    // The DER decoder sorts SETs. Reject a changed SignerInfos encoding so that the
    // verified attributes match the bytes in the PDF, regardless of certificate order.
    let fields = token.content.decode_as::<Vec<AnyRef<'_>>>()?;
    if fields.last().copied() != Some(Any::encode_from(&data.signer_infos)?.to_ref()) {
        return Err("noncanonical CMS signer information".into());
    }
    for signer in data.signer_infos.0.iter() {
        if !data.digest_algorithms.iter().any(|alg| alg.oid == signer.digest_alg.oid) {
            return Err("missing CMS digest algorithm".into());
        }
    }
    Ok(data)
}

pub(crate) fn require(attrs: &Attributes, oid: Oid) -> Result<&Any> {
    let mut iter = attrs.iter().filter(|a| a.oid == oid);
    let a = iter.next().ok_or("missing CMS attribute")?;
    if iter.next().is_some() || a.values.len() != 1 {
        return Err("ambiguous CMS attribute".into());
    }
    Ok(a.values.get(0).ok_or("missing CMS attribute value")?)
}

pub(crate) fn hash(oid: Oid, data: &[u8]) -> Result<Vec<u8>> {
    hash_parts(oid, &[data])
}

pub(crate) fn hash_parts(oid: Oid, parts: &[&[u8]]) -> Result<Vec<u8>> {
    fn digest<D: Digest>(parts: &[&[u8]]) -> Vec<u8> {
        let mut hash = D::new();
        for part in parts {
            hash.update(part);
        }
        hash.finalize().to_vec()
    }
    Ok(match oid {
        SHA256 => digest::<Sha256>(parts),
        SHA384 => digest::<Sha384>(parts),
        SHA512 => digest::<Sha512>(parts),
        _ => return Err("unsupported digest algorithm".into()),
    })
}

pub(crate) fn binding(attrs: &Attributes, cert: &[u8]) -> Result<()> {
    // RFC 5035 allows both versions in one signature. Both must identify this signer.
    let v2 = attrs.iter().any(|a| a.oid == SIGNING_CERT_V2);
    if v2 {
        check_binding(require(attrs, SIGNING_CERT_V2)?, cert, true)?;
    }
    if !v2 || attrs.iter().any(|a| a.oid == SIGNING_CERT) {
        check_binding(require(attrs, SIGNING_CERT)?, cert, false)?;
    }
    Ok(())
}

// The first ESSCertID identifies the signer. Further entries may describe its chain.
fn check_binding(attr: &Any, cert: &[u8], v2: bool) -> Result<()> {
    let outer: Vec<Any> = attr.decode_as()?;
    let certs: Vec<Any> = outer.first().ok_or("missing signing certificate list")?.decode_as()?;
    let id: Vec<Any> = certs.first().ok_or("missing signing certificate ID")?.decode_as()?;
    let (digest, index) = if !v2 {
        // RFC 3161's original ESSCertID always uses SHA-1, only as a certificate identifier.
        (sha1::Sha1::digest(cert).to_vec(), 0)
    } else if let Some(alg) = id.first().filter(|x| x.tag() == Tag::Sequence) {
        (hash(alg.decode_as::<AlgorithmIdentifierOwned>()?.oid, cert)?, 1)
    } else {
        (hash(SHA256, cert)?, 0)
    };
    if id.get(index).ok_or("missing signing certificate hash")?.decode_as::<OctetString>()?.as_bytes() != digest {
        return Err("signing certificate ID mismatch".into());
    }
    Ok(())
}

#[derive(Sequence)]
struct Accuracy {
    seconds: Option<Uint>,
    #[asn1(context_specific = "0", tag_mode = "IMPLICIT", optional = "true")]
    millis: Option<u16>,
    #[asn1(context_specific = "1", tag_mode = "IMPLICIT", optional = "true")]
    micros: Option<u16>,
}

#[derive(Sequence)]
struct TstInfo {
    version: u8,
    policy: Oid,
    imprint: Imprint,
    serial: Int,
    time: Any,
    accuracy: Option<Accuracy>,
    #[asn1(default = "Default::default")]
    ordering: bool,
    nonce: Option<Uint>,
    #[asn1(context_specific = "0", tag_mode = "EXPLICIT", optional = "true")]
    tsa: Option<GeneralName>,
    #[asn1(context_specific = "1", tag_mode = "IMPLICIT", constructed = "true", optional = "true")]
    extensions: Option<Extensions>,
}

fn generation_time(time: &Any) -> Result<UnixTime> {
    // RFC 3161 permits fractions. Validate their DER form separately, then let
    // GeneralizedTime check the calendar at the whole-second precision used by webpki.
    let (date, suffix) = time.value().split_at_checked(14).ok_or("invalid timestamp date")?;
    match suffix {
        [b'Z'] => {}
        [b'.', digits @ .., b'Z'] if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) && !digits.ends_with(b"0") => {}
        _ => return Err("invalid timestamp date".into()),
    }
    let mut seconds = [b'Z'; 15];
    seconds[..14].copy_from_slice(date);
    let date = AnyRef::new(time.tag(), &seconds)?.decode_as::<GeneralizedTime>()?;
    Ok(UnixTime::since_unix_epoch(date.to_unix_duration()))
}

enum Expected<'a> {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Request(&'a Request),
    Signature(&'a [u8]),
    Document(&'a [&'a [u8]]),
}

impl TstInfo {
    fn check(&self, expected: &Expected<'_>) -> Result<UnixTime> {
        if self.version != 1 || self.extensions.iter().flatten().any(|e| e.critical) {
            return Err("unsupported timestamp version or critical extension".into());
        }
        if let Some(a) = &self.accuracy
            && [a.millis, a.micros].into_iter().flatten().any(|n| !(1..=999).contains(&n))
        {
            return Err("invalid timestamp accuracy".into());
        }
        let matches = match expected {
            Expected::Request(query) => {
                if self.nonce.as_ref() != Some(&query.nonce) {
                    return Err("timestamp nonce mismatch".into());
                }
                self.imprint.algorithm.oid == query.imprint.algorithm.oid && self.imprint.hash == query.imprint.hash
            }
            Expected::Document(parts) => self.imprint.hash.as_bytes() == hash_parts(self.imprint.algorithm.oid, parts)?,
            Expected::Signature(signature) => self.imprint.hash.as_bytes() == hash(self.imprint.algorithm.oid, signature)?,
        };
        if !matches {
            return Err("timestamp does not cover this signature".into());
        }
        generation_time(&self.time)
    }
}

/// An embedded signature timestamp covers the raw signature octets, not the PDF byte ranges.
pub(crate) fn verify_signature_timestamp(
    token: &ContentInfo,
    signature: &[u8],
    root: Option<&CertificateDer<'_>>,
    evidence: Evidence<'_>,
) -> Result<(UnixTime, String, bool)> {
    verify(token, Expected::Signature(signature), root, evidence)
}

fn verify(
    token: &ContentInfo,
    expected: Expected<'_>,
    root: Option<&CertificateDer<'_>>,
    evidence: Evidence<'_>,
) -> Result<(UnixTime, String, bool)> {
    let data = signed_data(token)?;
    let content = &data.encap_content_info;
    if content.econtent_type != TST_INFO || data.signer_infos.0.len() != 1 {
        return Err("expected a single timestamp signer".into());
    }
    let info = content.econtent.as_ref().ok_or("missing TSTInfo")?.decode_as::<OctetString>()?;
    let tst = TstInfo::from_der(info.as_bytes())?;
    let issued = tst.check(&expected)?;
    let signer = data.signer_infos.0.get(0).ok_or("missing timestamp signer")?;
    let attrs = signer.signed_attrs.as_ref().ok_or("unsigned timestamp attributes")?;
    if require(attrs, CONTENT_TYPE)?.decode_as::<Oid>()? != TST_INFO
        || require(attrs, MESSAGE_DIGEST)?.decode_as::<OctetString>()?.as_bytes() != hash(signer.digest_alg.oid, info.as_bytes())?
    {
        return Err("timestamp content mismatch".into());
    }
    let mut leaf = None;
    let mut chain = vec![];
    for choice in data.certificates.as_ref().ok_or("missing timestamp certificates")?.0.iter() {
        let CertificateChoices::Certificate(cert) = choice else { continue };
        let tbs = cert.tbs_certificate();
        let matches = match &signer.sid {
            SignerIdentifier::IssuerAndSerialNumber(id) => tbs.issuer() == &id.issuer && tbs.serial_number() == &id.serial_number,
            SignerIdentifier::SubjectKeyIdentifier(_) => SignerIdentifier::from(cert) == signer.sid,
        };
        // webpki checks basic constraints and EKU but ignores KeyUsage for both roles.
        let usage = tbs.get_extension::<KeyUsage>()?.map(|(_, usage)| usage);
        if !matches {
            if usage.is_none_or(|u| u.key_cert_sign()) {
                chain.push(CertificateDer::from(cert.to_der()?));
            }
            continue;
        }
        if usage.is_some_and(|u| !u.digital_signature() && !u.non_repudiation()) {
            return Err("timestamp certificate key usage excludes signing".into());
        }
        let Some((true, usage)) = tbs.get_extension::<ExtendedKeyUsage>()? else {
            return Err("timestamping must be a critical extended key usage".into());
        };
        if usage.0 != [TIME_STAMPING] || leaf.is_some() {
            return Err("expected a dedicated timestamp certificate".into());
        }
        if let Some(name) = &tst.tsa
            && !matches!(name, GeneralName::DirectoryName(dn) if dn == tbs.subject())
            && !tbs.get_extension::<SubjectAltName>()?.is_some_and(|(_, names)| names.0.contains(name))
        {
            return Err("timestamp authority name mismatch".into());
        }
        let der = CertificateDer::from(cert.to_der()?);
        binding(attrs, der.as_ref())?;
        leaf = Some((der, tbs.subject()));
    }
    let (leaf, subject) = leaf.ok_or("timestamp signing certificate not found")?;
    evidence.extend_chain(&mut chain);
    let cert = webpki::EndEntityCert::try_from(&leaf)?;
    let anchor = root.map(webpki::anchor_from_trusted_cert).transpose()?;
    // An old timestamp can outlive the TSA certificate. For a live response also
    // require the authority to be valid today, even if it reports an earlier time.
    let check_path = |at| {
        let check = |roots: &[TrustAnchor<'_>]| {
            cert.verify_for_usage(
                webpki::ALL_VERIFICATION_ALGS,
                roots,
                &chain,
                at,
                webpki::KeyUsage::required_if_present(TIME_STAMPING.as_bytes()),
                None,
                None,
            )?;
            // Missing coverage prevents LT; a verified revocation invalidates the timestamp itself.
            match evidence.check_revocation(&cert, roots, &chain, at, &TIME_STAMPING) {
                Ok(()) => Ok(true),
                Err(webpki::Error::CertRevoked) => Err(webpki::Error::CertRevoked),
                Err(_) => Ok(false),
            }
        };
        // A saved timestamp carries no server URL. Try the preset's pin on reopen,
        // but never fall back from an explicitly chosen root.
        let result = match &anchor {
            Some(root) => check(std::slice::from_ref(root)),
            None => check(webpki_roots::TLS_SERVER_ROOTS).or_else(|err| match err {
                webpki::Error::UnknownIssuer if !matches!(expected, Expected::Request(_)) => {
                    check(&[webpki::anchor_from_trusted_cert(&DIGICERT_G4)?])
                }
                _ => Err(err),
            }),
        };
        result.map_err(|e| format!("untrusted timestamp certificate ({e}), check the timestamp authority root"))
    };
    let now = UnixTime::since_unix_epoch(crate::now().duration_since(std::time::UNIX_EPOCH)?);
    // Allow five minutes of clock skew, including the network round trip.
    // A saved timestamp can be old, but it cannot establish a future signing time.
    let live = matches!(expected, Expected::Request(_));
    if issued.as_secs() > now.as_secs() + 300 || (live && issued.as_secs() + 300 < now.as_secs()) {
        return Err("timestamp is inconsistent with the system clock".into());
    }
    let covered = check_path(issued)?;
    if live && now != issued {
        check_path(now)?;
    }
    verify_signature(&cert, signer, &attrs.to_der()?)?;
    // A saved token carries a signer certificate, not the server URL used to fetch it.
    let provider = subject.common_name().ok().flatten().map(String::from).unwrap_or_else(|| subject.to_string());
    Ok((issued, provider, covered))
}

pub(crate) fn verify_signature(cert: &webpki::EndEntityCert<'_>, signer: &SignerInfo, attrs: &[u8]) -> Result<()> {
    use super::Algorithm;
    use pkcs8::AssociatedOid;
    use rsa::pkcs1::ALGORITHM_OID as RSA;
    #[cfg(not(target_arch = "wasm32"))]
    use webpki::aws_lc_rs::*;
    #[cfg(target_arch = "wasm32")]
    use webpki::ring::*;

    const RSA_SHA384: Oid = Oid::new_unwrap("1.2.840.113549.1.1.12");
    const RSA_SHA512: Oid = Oid::new_unwrap("1.2.840.113549.1.1.13");

    let digest = signer.digest_alg.oid;
    let alg = &signer.signature_algorithm;
    let params = alg.parameters.as_ref().map(Any::to_ref);
    let sig = signer.signature.as_bytes();
    if signer.digest_alg.parameters.as_ref().is_some_and(|p| p.to_ref() != AnyRef::NULL) {
        return Err("unsupported CMS digest parameters".into());
    }
    let valid = match (digest, alg.oid) {
        (_, RSA_PSS) => {
            let salt = pss_salt(params.ok_or("missing RSA-PSS parameters")?, digest)?;
            verify_pss(&cert.subject_public_key_info(), digest, &hash(digest, attrs)?, sig, salt).is_ok()
        }
        (SHA512, ed25519_dalek::pkcs8::ALGORITHM_OID) if params.is_none() => {
            Algorithm::Ed25519.verify(&cert.subject_public_key_info(), attrs, sig).is_ok()
        }
        (SHA256, ECDSA_SHA256) | (SHA384, ECDSA_SHA384) | (SHA512, ECDSA_SHA512) if params.is_none() => {
            // The signature identifier names the hash, not the curve. The latter is in the SPKI.
            let spki = cert.subject_public_key_info();
            let curve = pkcs8::SubjectPublicKeyInfoRef::from_der(&spki)?.algorithm.parameters_oid()?;
            let algorithm = match curve {
                p256::NistP256::OID => Algorithm::P256,
                p384::NistP384::OID => Algorithm::P384,
                p521::NistP521::OID => Algorithm::P521,
                _ => return Err("unsupported CMS signing curve".into()),
            };
            algorithm.verify(&spki, &hash(digest, attrs)?, sig).is_ok()
        }
        _ => {
            if params.is_some_and(|p| p != AnyRef::NULL) {
                return Err("unsupported CMS signature parameters".into());
            }
            let algorithm = match (digest, alg.oid) {
                (SHA256, RSA | RSA_SHA256) => RSA_PKCS1_2048_8192_SHA256,
                (SHA384, RSA | RSA_SHA384) => RSA_PKCS1_2048_8192_SHA384,
                (SHA512, RSA | RSA_SHA512) => RSA_PKCS1_2048_8192_SHA512,
                _ => return Err("unsupported CMS signature algorithm".into()),
            };
            cert.verify_signature(algorithm, attrs, sig).is_ok()
        }
    };
    if !valid {
        return Err("invalid CMS signature".into());
    }
    Ok(())
}

/// PDF document timestamps cover the two PDF ranges, unlike signature timestamps.
pub fn document_timestamp(server: &TimestampServer, parts: &[&[u8]]) -> Result<Vec<u8>> {
    Ok(server.token(&hash_parts(SHA256, parts)?)?.to_der()?)
}

pub fn verify_document_timestamp(cms: &[u8], parts: &[&[u8]], trust: &crate::Trust) -> crate::Verification {
    let checked = (|| -> Result<_> {
        let (token, padding) = ContentInfo::from_der_partial(cms)?;
        if padding.iter().any(|&byte| byte != 0) {
            return Err("unexpected data after timestamp".into());
        }
        let (time, provider, _) = verify(&token, Expected::Document(parts), trust.timestamp.as_ref(), trust.evidence())?;
        let date = der::DateTime::from_unix_duration(Duration::from_secs(time.as_secs()))?;
        Ok((date.to_string(), provider))
    })();
    let mut report = crate::Verification::invalid("invalid document timestamp");
    match checked {
        Ok((time, provider)) => {
            report.integrity = "valid".into();
            report.error = None;
            report.signer = Some(provider.clone());
            report.timestamp_provider = Some(provider);
            report.timestamp_time = Some(time);
            report.timestamp = "valid".into();
            report.trust = "trusted".into();
            report.content_changed = Some(false);
            report.certificate_valid = Some(true);
            report.certificate_usage = Some(true);
            report.certificate_time_source = Some("timestamp".into());
        }
        Err(err) => {
            let msg = err.to_string();
            report.timestamp = if msg.starts_with("untrusted ") { "untrusted" } else { "invalid" }.into();
            report.error = Some(msg);
        }
    }
    report
}
