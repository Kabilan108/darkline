//! A signing identity binds one certificate to a private-key operation. Only the file
//! backend handles key bytes. A system or token backend gets just a digest of CMS attributes.

#![deny(unsafe_code)]

mod detached;
mod local;
pub use local::create_local;

fn now() -> std::time::SystemTime {
    #[cfg(target_arch = "wasm32")]
    {
        let elapsed = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default();
        std::time::UNIX_EPOCH + elapsed
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now()
}

mod file;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[allow(unsafe_code)] // CNG handles stay inside the platform provider.
#[path = "windows.rs"]
mod system;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[allow(unsafe_code)] // Only the PKCS#11 provider calls a user-selected driver.
mod token;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod token {
    use super::*;
    pub fn tokens(_: &std::path::Path) -> Result<Vec<Token>> {
        Err("PKCS#11 requires a desktop device".into())
    }
    pub fn open(_: &std::path::Path, _: Option<(&str, &str)>) -> Result<Vec<Identity>> {
        Err("PKCS#11 requires a desktop device".into())
    }
}

use der::{Decode, Encode, asn1::ObjectIdentifier as Oid};
use rsa::{pkcs8::DecodePublicKey, traits::PublicKeyParts};
use sha2::{Digest, Sha256, Sha384};
use signature::hazmat::PrehashVerifier;
use std::{path::PathBuf, time::SystemTime};
use x509_cert::{
    Certificate,
    ext::pkix::{CertificatePolicies, ExtendedKeyUsage, KeyUsage},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Debug)]
pub struct NoIdentities;

impl std::fmt::Display for NoIdentities {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no currently valid document signing certificate found")
    }
}
impl std::error::Error for NoIdentities {}

#[derive(Clone, Debug)]
pub struct Token {
    pub name: String,
    pub needs_pin: bool,
}

/// List tokens that can be opened for private certificate discovery, without logging in.
pub fn tokens(path: &std::path::Path) -> Result<Vec<Token>> {
    token::tokens(path)
}

#[derive(Clone)]
pub enum Source {
    Pkcs12(PathBuf),
    Pem {
        certificates: PathBuf,
        key: Option<PathBuf>,
    },
    /// An explicitly chosen, trusted native library. Never take its path from a PDF.
    Pkcs11(PathBuf),
    /// A token selected by its exact name from `tokens`. Login lasts only for discovery.
    Pkcs11Login {
        module: PathBuf,
        token: String,
    },
    #[cfg(any(windows, target_os = "macos"))]
    System,
}

impl Source {
    /// The PIN is requested only for the selected token, never sprayed across slots.
    pub fn identities(&self, password: &str) -> Result<Vec<Identity>> {
        let ids = match self {
            Self::Pkcs12(path) => file::open(path, password)?,
            Self::Pem { certificates, key } => file::pem(certificates, key.as_deref(), password)?,
            Self::Pkcs11(path) => token::open(path, None)?,
            Self::Pkcs11Login { module, token } => token::open(module, Some((token, password)))?,
            #[cfg(any(windows, target_os = "macos"))]
            Self::System => system::open()?,
        };
        if ids.is_empty() {
            return Err(NoIdentities.into());
        }
        Ok(ids)
    }
}

pub struct Identity {
    pub subject: String,
    pub issuer: String,
    pub fingerprint: String,
    pub expires: String,
    pub token: Option<String>,
    pub needs_pin: bool,
    cert: Certificate,
    chain: Vec<Certificate>,
    algorithm: Algorithm,
    key: Box<dyn Key>,
}

trait Key: Send {
    // A cached system-store entry may have been removed or restricted since selection.
    fn refresh(&self) -> Result<Option<Box<dyn Key>>> {
        Ok(None)
    }

    // A system store can restrict uses further without changing the signed certificate.
    fn store_usage(&self) -> Result<Option<ExtendedKeyUsage>> {
        Ok(None)
    }

    fn supports(&self, algorithm: Algorithm) -> bool {
        matches!(algorithm, Algorithm::Rsa | Algorithm::P256 | Algorithm::P384 | Algorithm::P521)
    }

    // Only pure Ed25519 takes the original attributes. All other providers receive a digest.
    fn sign(&self, algorithm: Algorithm, input: &[u8], pin: Option<&str>) -> Result<Vec<u8>>;
}

fn check_eligibility(cert: &Certificate, key: &dyn Key) -> Result<()> {
    let tbs = cert.tbs_certificate();
    let now = now().duration_since(SystemTime::UNIX_EPOCH)?;
    if now < tbs.validity().not_before.to_unix_duration() || now > tbs.validity().not_after.to_unix_duration() {
        return Err("the certificate is outside its validity period".into());
    }
    check_usage(cert, key.store_usage()?).map(drop)
}

const DOCUMENT_SIGNING: [Oid; 4] = [
    Oid::new_unwrap("1.3.6.1.5.5.7.3.36"),      // RFC 9336
    Oid::new_unwrap("1.3.6.1.4.1.311.10.3.12"), // Microsoft document signing
    Oid::new_unwrap("1.2.840.113583.1.1.5"),    // PDF signing
    Oid::new_unwrap("2.5.29.37.0"),             // anyExtendedKeyUsage
];

fn check_usage(cert: &Certificate, store: Option<ExtendedKeyUsage>) -> Result<impl Iterator<Item = &'static Oid>> {
    let tbs = cert.tbs_certificate();
    if let Some((_, usage)) = tbs.get_extension::<KeyUsage>()?
        && !usage.digital_signature()
        && !usage.non_repudiation()
    {
        return Err("certificate key usage excludes signing".into());
    }

    // A digitalSignature bit alone also occurs on TLS and device identities. If a
    // purpose is restricted, the same signing purpose must be allowed by each list.
    let extension = tbs.get_extension::<ExtendedKeyUsage>()?.map(|(_, usage)| usage);
    // AD CS can restrict a certificate even without EKU. MS-WCCE §2.2.2.7.7.3
    // encodes Application Policies as CertificatePolicies under a different OID.
    const APPLICATION_POLICIES: Oid = Oid::new_unwrap("1.3.6.1.4.1.311.21.10");
    const ANY_APPLICATION: Oid = Oid::new_unwrap("1.3.6.1.4.1.311.10.12.1");
    let mut policies = tbs.extensions().into_iter().flatten().filter(|e| e.extn_id == APPLICATION_POLICIES);
    let applications = policies.next().map(|e| CertificatePolicies::from_der(e.extn_value.as_bytes())).transpose()?;
    if policies.next().is_some() {
        return Err("duplicate application policies extension".into());
    }
    let mut allowed = DOCUMENT_SIGNING
        .iter()
        .filter(move |&oid| {
            extension.as_ref().is_none_or(|u| u.0.contains(oid))
                && store.as_ref().is_none_or(|u| u.0.contains(oid))
                && applications
                    .as_ref()
                    .is_none_or(|a| a.0.iter().any(|p| p.policy_identifier == *oid || p.policy_identifier == ANY_APPLICATION))
        })
        .peekable();
    if allowed.peek().is_none() {
        return Err("extended key usage excludes document signing".into());
    }
    Ok(allowed)
}

/// Input to a signing provider. Return the signature octets, using DER for ECDSA.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Algorithm {
    /// PKCS#1 v1.5 over the raw 32-byte SHA-256 digest (before DigestInfo encoding).
    Rsa,
    /// PSS over a SHA-256 digest with MGF1-SHA-256 and 32 bytes of salt.
    RsaPss,
    /// ECDSA over a SHA-256 digest.
    P256,
    /// ECDSA over a SHA-384 digest.
    P384,
    /// ECDSA over a SHA-512 digest.
    P521,
    /// Pure Ed25519 over the encoded CMS signed attributes, not a prehash.
    Ed25519,
}

impl Algorithm {
    fn hash(self, parts: &[&[u8]], consumed: &dyn Fn(&[u8])) -> Vec<u8> {
        fn digest<D: Digest>(parts: &[&[u8]], consumed: &dyn Fn(&[u8])) -> Vec<u8> {
            let mut hash = D::new();
            for part in parts {
                for chunk in part.chunks(1 << 20) {
                    hash.update(chunk);
                    consumed(chunk);
                }
            }
            hash.finalize().to_vec()
        }
        match self {
            Self::Rsa | Self::RsaPss | Self::P256 => digest::<Sha256>(parts, consumed),
            Self::P384 => digest::<Sha384>(parts, consumed),
            Self::P521 | Self::Ed25519 => digest::<sha2::Sha512>(parts, consumed),
        }
    }

    fn verify(self, spki: &[u8], input: &[u8], signature: &[u8]) -> Result<()> {
        match self {
            Self::Rsa => rsa::pkcs1v15::VerifyingKey::<Sha256>::new(rsa::PublicKey::from_public_key_der(spki)?)
                .verify_prehash(input, &rsa::pkcs1v15::Signature::try_from(signature)?)?,
            Self::RsaPss => detached::verify_pss(spki, detached::SHA256_OID, input, signature, 32)?,
            Self::P256 => p256::ecdsa::VerifyingKey::from_public_key_der(spki)?
                .verify_prehash(input, &p256::ecdsa::Signature::from_der(signature)?)?,
            Self::P384 => p384::ecdsa::VerifyingKey::from_public_key_der(spki)?
                .verify_prehash(input, &p384::ecdsa::Signature::from_der(signature)?)?,
            Self::P521 => p521::ecdsa::VerifyingKey::from_public_key_der(spki)?
                .verify_prehash(input, &p521::ecdsa::Signature::from_der(signature)?)?,
            Self::Ed25519 => ed25519_dalek::VerifyingKey::from_public_key_der(spki)?
                .verify_strict(input, &ed25519_dalek::Signature::try_from(signature)?)?,
        }
        Ok(())
    }

    // CNG and PKCS#11 return fixed-width r || s. CMS takes the ASN.1 ECDSA signature.
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn encode_signature(self, bytes: Vec<u8>) -> Result<Vec<u8>> {
        Ok(match self {
            Self::Rsa => bytes,
            Self::RsaPss | Self::Ed25519 => return Err("unsupported provider algorithm".into()),
            Self::P256 => p256::ecdsa::Signature::from_slice(&bytes)?.to_der().as_bytes().to_vec(),
            Self::P384 => p384::ecdsa::Signature::from_slice(&bytes)?.to_der().as_bytes().to_vec(),
            Self::P521 => p521::ecdsa::Signature::from_slice(&bytes)?.to_der().as_bytes().to_vec(),
        })
    }
}

fn issued_by(child: &Certificate, candidate: &Certificate) -> Result<bool> {
    use x509_cert::ext::pkix::{AuthorityKeyIdentifier, BasicConstraints, SubjectKeyIdentifier, name::GeneralName};

    let tbs = child.tbs_certificate();
    let issuer = candidate.tbs_certificate();
    let spki = issuer.subject_public_key_info();
    // A rollover certificate can be self-issued but signed by the previous key.
    if tbs.issuer() != issuer.subject()
        || (tbs.issuer() == tbs.subject() && tbs.subject_public_key_info() == spki)
        || tbs.signature() != child.signature_algorithm()
        || issuer.get_extension::<BasicConstraints>()?.is_some_and(|(_, c)| !c.ca)
        || issuer.get_extension::<KeyUsage>()?.is_some_and(|(_, u)| !u.key_cert_sign())
    {
        return Ok(false);
    }
    let aki = tbs.get_extension::<AuthorityKeyIdentifier>()?.map(|(_, id)| id).unwrap_or_default();
    let ski = issuer.get_extension::<SubjectKeyIdentifier>()?.map(|(_, id)| id.0);
    if matches!((&aki.key_identifier, &ski), (Some(a), Some(s)) if a != s)
        || aki.authority_cert_serial_number.as_ref().is_some_and(|n| n != issuer.serial_number())
        || aki
            .authority_cert_issuer
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| matches!(name, GeneralName::DirectoryName(dn) if dn == issuer.issuer())))
    {
        return Ok(false);
    }

    // In builds without webpki, require an identifying match beyond the name.
    #[cfg(not(feature = "timestamp"))]
    {
        Ok((aki.key_identifier.is_some() && ski.is_some())
            || (aki.authority_cert_issuer.is_some() && aki.authority_cert_serial_number.is_some()))
    }
    #[cfg(feature = "timestamp")]
    {
        let key = spki.subject_public_key.as_bytes().ok_or("invalid issuer key")?;
        let signature = child.signature().as_bytes().ok_or("invalid certificate signature")?;
        let key_alg = der::Any::encode_from(&spki.algorithm)?;
        let sig_alg = der::Any::encode_from(child.signature_algorithm())?;
        let signed = tbs.to_der()?;
        Ok(webpki::ALL_VERIFICATION_ALGS.iter().any(|alg| {
            alg.signature_alg_id().as_ref() == sig_alg.value()
                && alg.public_key_alg_id().as_ref() == key_alg.value()
                && alg.verify_signature(key, &signed, signature).is_ok()
        }))
    }
}

struct External<F>(F);

impl<F: Fn(Algorithm, &[u8]) -> Result<Vec<u8>> + Send> Key for External<F> {
    fn supports(&self, _: Algorithm) -> bool {
        true
    }

    fn sign(&self, algorithm: Algorithm, input: &[u8], _: Option<&str>) -> Result<Vec<u8>> {
        (self.0)(algorithm, input)
    }
}

impl Identity {
    /// Use a key held by the caller, for example in a remote signing service.
    /// Supply the DER leaf and its DER issuers in order, starting with the immediate issuer.
    /// The callback runs synchronously and manages its own authorization. It receives
    /// only the input described by [Algorithm]. Its result is checked against the leaf
    /// before timestamping or writing the signature.
    pub fn external(
        leaf: &[u8],
        issuers: &[&[u8]],
        sign: impl Fn(Algorithm, &[u8]) -> Result<Vec<u8>> + Send + 'static,
    ) -> Result<Self> {
        let mut identity = Self::new(leaf, External(sign))?;
        for issuer in issuers {
            if !identity.add_issuer(issuer) {
                return Err("invalid or out-of-order signing certificate chain".into());
            }
        }
        Ok(identity)
    }

    fn new(der: &[u8], key: impl Key + 'static) -> Result<Self> {
        let cert = Certificate::from_der(der)?;
        check_eligibility(&cert, &key)?;
        let tbs = cert.tbs_certificate();
        let spki = tbs.subject_public_key_info().to_der()?;
        let algorithm = if tbs.subject_public_key_info().algorithm.oid == detached::RSA_PSS {
            detached::pss_key(&spki, detached::SHA256_OID, 32)?;
            Algorithm::RsaPss
        } else if let Ok(public) = rsa::PublicKey::from_public_key_der(&spki) {
            if public.n().bit_width() < 2048 {
                return Err("RSA signing needs at least 2048 bits".into());
            }
            Algorithm::Rsa
        } else if p256::ecdsa::VerifyingKey::from_public_key_der(&spki).is_ok() {
            Algorithm::P256
        } else if p384::ecdsa::VerifyingKey::from_public_key_der(&spki).is_ok() {
            Algorithm::P384
        } else if p521::ecdsa::VerifyingKey::from_public_key_der(&spki).is_ok() {
            Algorithm::P521
        } else if ed25519_dalek::VerifyingKey::from_public_key_der(&spki).is_ok() {
            Algorithm::Ed25519
        } else {
            return Err("unsupported certificate key".into());
        };
        if !key.supports(algorithm) {
            return Err("unsupported provider algorithm".into());
        }
        Ok(Self {
            subject: tbs.subject().to_string(),
            issuer: tbs.issuer().to_string(),
            fingerprint: hex::encode(Sha256::digest(der)),
            expires: tbs.validity().not_after.to_date_time().to_string(),
            token: None,
            needs_pin: false,
            cert,
            chain: vec![],
            algorithm,
            key: Box::new(key),
        })
    }

    /// Select RSASSA-PSS with SHA-256, MGF1-SHA-256 and a 32-byte salt for a compatible RSA identity.
    pub fn use_rsa_pss(&mut self) -> Result<()> {
        if !matches!(self.algorithm, Algorithm::Rsa | Algorithm::RsaPss) || !self.key.supports(Algorithm::RsaPss) {
            return Err("RSA-PSS requires a compatible RSA identity".into());
        }
        self.algorithm = Algorithm::RsaPss;
        Ok(())
    }

    // The rest of the chain is a convenience for the verifier. Never treat a certificate
    // found next to the signer as a trust anchor, or include unrelated identities.
    fn add_issuer(&mut self, bytes: &[u8]) -> bool {
        if self.chain.len() >= 12 {
            return false;
        }
        let Ok(cert) = Certificate::from_der(bytes) else { return false };
        let child = self.chain.last().unwrap_or(&self.cert);
        if cert == self.cert || self.chain.contains(&cert) || !issued_by(child, &cert).unwrap_or(false) {
            return false;
        }
        self.chain.push(cert);
        true
    }

    pub fn display_name(&self) -> String {
        self.cert.tbs_certificate().subject().common_name().ok().flatten().map(String::from).unwrap_or_else(|| self.subject.clone())
    }

    pub fn issuer_name(&self) -> String {
        self.cert.tbs_certificate().issuer().common_name().ok().flatten().map(String::from).unwrap_or_else(|| self.issuer.clone())
    }

    /// Verify the provider's answer before publishing anything. A stale store handle, a
    /// mismatched key bag or a reused token object ID must never produce an invalid PDF.
    fn sign_attributes(&self, attrs: &[u8], pin: Option<&str>) -> Result<Vec<u8>> {
        // The picker may have been open past expiry or a change to the store policy.
        let fresh = self.key.refresh()?;
        let key = fresh.as_deref().unwrap_or(self.key.as_ref());
        check_eligibility(&self.cert, key)?;
        let spki = self.cert.tbs_certificate().subject_public_key_info().to_der()?;
        // RFC 8419: SHA-512 covers the content, but Ed25519 signs the SET itself (not Ed25519ph).
        let digest;
        let input = if matches!(self.algorithm, Algorithm::Ed25519) {
            attrs
        } else {
            digest = self.algorithm.hash(&[attrs], &|_| {});
            &digest
        };
        let sig = key.sign(self.algorithm, input, pin)?;
        self.algorithm.verify(&spki, input, &sig).map_err(|_| "signature does not match the selected certificate")?;
        Ok(sig)
    }
}

#[cfg(feature = "timestamp")]
mod timestamp;
#[cfg(feature = "timestamp")]
mod ocsp;
#[cfg(feature = "timestamp")]
mod validation;
#[cfg(feature = "timestamp")]
pub use timestamp::TimestampServer;
#[cfg(feature = "timestamp")]
pub use timestamp::{document_timestamp, verify_document_timestamp};
#[cfg(feature = "timestamp")]
pub use validation::{check_evidence, validation_certs, vri_key};
#[cfg(feature = "timestamp")]
mod verify;
#[cfg(feature = "timestamp")]
pub use verify::{CertificateInfo, DocumentHashes, Trust, Verification, verify};

/// Fetch and authenticate a signature timestamp. The authority receives only an imprint.
pub trait Timestamp {
    fn token(&self, imprint: &[u8]) -> Result<cms::content_info::ContentInfo>;
}
