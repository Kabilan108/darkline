use super::{
    Algorithm, Identity, Key, NoIdentities, Oid, Result,
    detached::{RSA_PSS, SHA256_OID, pss_key, pss_salt},
};
use der::{AnyRef, Decode, Encode};
use pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, EncryptedPrivateKeyInfoRef, PrivateKeyInfoRef};
use rsa::pkcs1::DecodeRsaPrivateKey;
use signature::{SignatureEncoding, Signer, hazmat::PrehashSigner};
use std::{io::Read, path::Path, sync::Arc};
use zeroize::Zeroizing;

const RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.1");
const MAX_FILE: usize = 16 << 20;

fn check_size(bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_FILE {
        return Err("certificate file exceeds 16 MiB".into());
    }
    Ok(())
}

pub(super) fn read(path: &Path) -> Result<Zeroizing<Vec<u8>>> {
    let check = |meta: std::fs::Metadata| -> Result<()> {
        if !meta.is_file() {
            return Err("not a regular file".into());
        }
        if meta.len() > MAX_FILE as u64 {
            return Err("certificate file exceeds 16 MiB".into());
        }
        Ok(())
    };
    check(std::fs::metadata(path)?)?;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    // A path can become a FIFO after metadata. Never block an inspection
    // worker on opening it, and check the descriptor before reading.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let file = options.open(path)?;
    check(file.metadata()?)?;
    let mut bytes = Zeroizing::new(Vec::new());
    file.take((MAX_FILE + 1) as u64).read_to_end(&mut bytes)?;
    check_size(&bytes)?;
    Ok(bytes)
}

pub(super) fn open(path: &Path, password: &str) -> Result<Vec<Identity>> {
    Identity::from_pkcs12(&read(path)?, password)
}

pub(super) fn pem(path: &Path, separate: Option<&Path>, password: &str) -> Result<Vec<Identity>> {
    let key = separate.map(read).transpose()?;
    Identity::from_pem(&read(path)?, key.as_ref().map(|k| k.as_slice()), password)
}

impl Identity {
    pub fn from_pkcs12(bytes: &[u8], password: &str) -> Result<Vec<Identity>> {
        check_size(bytes)?;
        let archive = p12_keystore::Pkcs12Archive::from_pkcs12(bytes, password)
            .map_err(|_| "could not open PKCS#12 file, check the file and password")?;
        let keys = archive.keys.iter().map(|bag| bag.key.as_der());
        let certs = archive.certs.iter().map(|bag| bag.cert.as_der()).collect::<Vec<_>>();
        identities(&certs, keys)
    }

    /// A PEM bundle or concatenated DER objects. A separate key takes precedence over bundled keys.
    pub fn from_pem(certificates: &[u8], key: Option<&[u8]>, password: &str) -> Result<Vec<Identity>> {
        let mut certs = Vec::new();
        let mut private = None;
        for (index, bytes) in std::iter::once(certificates).chain(key).enumerate() {
            check_size(bytes)?;
            blocks(bytes, |label, data| {
                if label == "CERTIFICATE" || (label.is_empty() && x509_cert::Certificate::from_der(&data).is_ok()) {
                    if index == 0 {
                        certs.push(data);
                    }
                } else if (key.is_none() || index == 1)
                    && let Some(decoded) = private_key(label, data, password)?
                    && private.replace(decoded).is_some()
                {
                    return Err("provide exactly one private key".into());
                }
                Ok(())
            })?;
        }
        let private = private.ok_or("provide a PKCS#8, RSA PKCS#1 or EC SEC1 private key")?;
        identities(&certs.iter().map(|c| c.as_slice()).collect::<Vec<_>>(), [private.as_slice()])
    }
}

fn blocks(mut bytes: &[u8], mut visit: impl FnMut(&str, Zeroizing<Vec<u8>>) -> Result<()>) -> Result<()> {
    if bytes.first() == Some(&0x30) {
        while !bytes.is_empty() {
            let (_, rest) = AnyRef::from_der_partial(bytes)?;
            visit("", Zeroizing::new(bytes[..bytes.len() - rest.len()].to_vec()))?;
            bytes = rest;
        }
        return Ok(());
    }
    let mut block = None;
    let mut offset = 0;
    for line in std::str::from_utf8(bytes)?.split_inclusive('\n') {
        if line.starts_with("-----BEGIN ") && block.replace(offset).is_some() {
            return Err("nested PEM block".into());
        }
        offset += line.len();
        if !line.starts_with("-----END ") {
            continue;
        }
        let start = block.take().ok_or("invalid PEM boundary")?;
        let (label, data) = pem_rfc7468::decode_vec(&bytes[start..offset])?;
        visit(label, Zeroizing::new(data))?;
    }
    if block.is_some() {
        return Err("incomplete PEM block".into());
    }
    Ok(())
}

fn private_key(label: &str, data: Zeroizing<Vec<u8>>, password: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
    let key = match label {
        "PRIVATE KEY" => return Ok(Some(data)),
        "ENCRYPTED PRIVATE KEY" => EncryptedPrivateKeyInfoRef::from_der(&data)?.decrypt(password)?,
        "RSA PRIVATE KEY" => rsa::PrivateKey::from_pkcs1_der(&data)?.to_pkcs8_der()?,
        "" if PrivateKeyInfoRef::from_der(&data).is_ok() => return Ok(Some(data)),
        "" if let Ok(key) = EncryptedPrivateKeyInfoRef::from_der(&data) => key.decrypt(password)?,
        "" if let Ok(key) = rsa::PrivateKey::from_pkcs1_der(&data) => key.to_pkcs8_der()?,
        "" | "EC PRIVATE KEY" => {
            if let Ok(key) = p256::SecretKey::from_sec1_der(&data) {
                key.to_pkcs8_der()?
            } else if let Ok(key) = p384::SecretKey::from_sec1_der(&data) {
                key.to_pkcs8_der()?
            } else {
                p521::SecretKey::from_sec1_der(&data)?.to_pkcs8_der()?
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(Zeroizing::new(key.as_bytes().to_vec())))
}

fn rsa_key(bytes: &[u8]) -> Result<rsa::PrivateKey> {
    let info = PrivateKeyInfoRef::from_der(bytes)?;
    if info.algorithm.oid != RSA_PSS {
        return Ok(rsa::PrivateKey::from_pkcs8_der(bytes)?);
    }
    if let Some(params) = info.algorithm.parameters
        && pss_salt(params, SHA256_OID)? > 32
    {
        return Err("RSA-PSS private key requires a longer salt".into());
    }
    Ok(rsa::PrivateKey::from_pkcs1_der(info.private_key.as_bytes())?)
}

// A PKCS#12 localKeyId can be absent or reused. Match by public key, including
// when a PEM chain has been supplied in issuer-first order.
fn identities<'a>(certs: &[&[u8]], keys: impl IntoIterator<Item = &'a [u8]>) -> Result<Vec<Identity>> {
    let keys = keys
        .into_iter()
        .filter_map(|bytes| {
            let oid = PrivateKeyInfoRef::from_der(bytes).ok()?.algorithm.oid;
            let public = if matches!(oid, RSA | RSA_PSS) {
                rsa_key(bytes).ok()?.to_public_key().to_public_key_der()
            } else if let Ok(key) = p256::ecdsa::SigningKey::from_pkcs8_der(bytes) {
                key.verifying_key().to_public_key_der()
            } else if let Ok(key) = p384::ecdsa::SigningKey::from_pkcs8_der(bytes) {
                key.verifying_key().to_public_key_der()
            } else if let Ok(key) = p521::ecdsa::SigningKey::from_pkcs8_der(bytes) {
                key.verifying_key().to_public_key_der()
            } else {
                let key = ed25519_dalek::SigningKey::from_pkcs8_der(bytes).ok()?.verifying_key();
                pkcs8::SubjectPublicKeyInfoRef {
                    algorithm: ed25519_dalek::pkcs8::ALGORITHM_ID,
                    subject_public_key: der::asn1::BitStringRef::from_bytes(key.as_bytes()).ok()?,
                }
                .try_into()
            }
            .ok()?;
            Some((public, FileKey(Arc::new(Zeroizing::new(bytes.to_vec()))), oid))
        })
        .collect::<Vec<_>>();
    let mut ids = vec![];
    for der in certs {
        let Ok(cert) = x509_cert::Certificate::from_der(der) else {
            continue;
        };
        let info = cert.tbs_certificate().subject_public_key_info();
        let mut spki = info.to_der()?;
        if info.algorithm.oid == RSA_PSS {
            // RustCrypto writes RSA public keys with rsaEncryption regardless of key restrictions.
            let Ok(public) = pss_key(&spki, SHA256_OID, 32) else { continue };
            spki = public.to_public_key_der()?.as_bytes().to_vec();
        }
        if let Some((_, key, oid)) = keys.iter().find(|(public, _, _)| public.as_bytes() == spki)
            && let Ok(mut id) = Identity::new(der, key.clone())
            && !ids.iter().any(|other: &Identity| other.fingerprint == id.fingerprint)
        {
            if *oid == RSA_PSS {
                id.use_rsa_pss()?;
            }
            while certs.iter().any(|issuer| id.add_issuer(issuer)) {}
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err(NoIdentities.into());
    }
    Ok(ids)
}

#[derive(Clone)]
struct FileKey(Arc<Zeroizing<Vec<u8>>>);

impl Key for FileKey {
    fn supports(&self, _: Algorithm) -> bool {
        true
    }

    fn sign(&self, algorithm: Algorithm, input: &[u8], _: Option<&str>) -> Result<Vec<u8>> {
        Ok(match algorithm {
            Algorithm::Rsa => {
                let key = rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(rsa::PrivateKey::from_pkcs8_der(&self.0)?);
                key.sign_prehash(input)?.to_vec()
            }
            Algorithm::RsaPss => {
                let key = rsa::pss::SigningKey::<sha2::Sha256>::new(rsa_key(&self.0)?);
                key.sign_prehash(input)?.to_vec()
            }
            Algorithm::P256 => {
                let key = p256::ecdsa::SigningKey::from_pkcs8_der(&self.0)?;
                let sig: p256::ecdsa::Signature = key.sign_prehash(input)?;
                sig.to_der().as_bytes().to_vec()
            }
            Algorithm::P384 => {
                let key = p384::ecdsa::SigningKey::from_pkcs8_der(&self.0)?;
                let sig: p384::ecdsa::Signature = key.sign_prehash(input)?;
                sig.to_der().as_bytes().to_vec()
            }
            Algorithm::P521 => {
                let key = p521::ecdsa::SigningKey::from_pkcs8_der(&self.0)?;
                let sig: p521::ecdsa::Signature = key.sign_prehash(input)?;
                sig.to_der().as_bytes().to_vec()
            }
            Algorithm::Ed25519 => {
                let key = ed25519_dalek::SigningKey::from_pkcs8_der(&self.0)?;
                key.try_sign(input)?.to_vec()
            }
        })
    }
}
