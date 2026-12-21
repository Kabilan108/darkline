use der::{Encode, EncodePem};
use p256::{
    ecdsa::{DerSignature, SigningKey},
    elliptic_curve::Generate,
};
use pem_rfc7468::LineEnding;
use pkcs8::EncodePrivateKey;
use std::time::Duration;
use x509_cert::{
    SubjectPublicKeyInfo,
    builder::{Builder, CertificateBuilder, profile::devid::DevId},
    ext::pkix::{BasicConstraints, ExtendedKeyUsage},
    name::Name,
    serial_number::SerialNumber,
    time::Validity,
};
use zeroize::Zeroizing;

/// Generate a self-signed test certificate and its unencrypted PKCS#8 key in one PEM.
pub fn create_local(name: &str) -> super::Result<Zeroizing<Vec<u8>>> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return Err("provide a signer name without control characters".into());
    }
    let label = format!("{name} (self-signed test)");
    if label.chars().count() > 64 {
        return Err("use at most 45 characters for the signer name".into());
    }
    // RFC 4514's hex form keeps punctuation in the name inside a single UTF-8 attribute.
    let subject: Name = format!("CN=#{}", hex::encode(label.to_der()?)).parse()?;
    let key = SigningKey::try_generate_from_rng(&mut rand::rngs::SysRng)?;
    let public = SubjectPublicKeyInfo::from_key(key.verifying_key())?;
    let mut serial = [0; 16];
    getrandom::fill(&mut serial)?;
    serial[0] |= 1;
    let now = crate::now();
    let expires = now + Duration::from_secs(365 * 24 * 60 * 60);
    let validity = Validity::new(now.try_into()?, expires.try_into()?);

    // This profile supplies digitalSignature usage without granting certificate signing.
    let profile = DevId::new(subject.clone(), subject, None)?;
    let mut builder = CertificateBuilder::new(profile, SerialNumber::new(&serial)?, validity, public)?;
    builder.add_extension(&BasicConstraints { ca: false, path_len_constraint: None })?;
    builder.add_extension(&ExtendedKeyUsage(vec![super::DOCUMENT_SIGNING[0]]))?;
    let certificate = builder.build::<_, DerSignature>(&key)?;
    let mut pem = Zeroizing::new(certificate.to_pem(LineEnding::LF)?.into_bytes());
    pem.extend_from_slice(key.to_pkcs8_pem(LineEnding::LF)?.as_bytes());
    Ok(pem)
}
