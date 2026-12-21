//! The current user's Personal store. Let Windows route the signing operation to the
//! certificate's key storage provider (CNG) or a legacy smart-card provider (CryptoAPI).
use super::{Algorithm, ExtendedKeyUsage, Identity, Key, Result};
use der::Decode;
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{Foundation::CRYPT_E_NOT_FOUND, Security::Cryptography::*},
    core::w,
};

struct Context(*const CERT_CONTEXT);

// SAFETY: an owned reference from CertDuplicateCertificateContext can be moved to the
// signing thread. No borrowed store cursor or thread-bound provider handle moves with it.
unsafe impl Send for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            CertFreeCertificateContext(self.0);
        }
    }
}

impl Context {
    fn encoded(&self) -> &[u8] {
        // SAFETY: the store allocated the DER buffer and self holds a live reference.
        unsafe { std::slice::from_raw_parts((*self.0).pbCertEncoded, (*self.0).cbCertEncoded as usize) }
    }

    fn has_provider(&self) -> bool {
        let mut size = 0;
        // SAFETY: querying the property's size needs no output buffer or key access.
        unsafe { CertGetCertificateContextProperty(self.0, CERT_KEY_PROV_INFO_PROP_ID, null_mut(), &mut size) != 0 }
    }
}

fn personal_store() -> Result<HCERTSTORE> {
    // SAFETY: the store name is nul-terminated. The caller closes the returned store.
    let store = unsafe { CertOpenSystemStoreW(0, w!("MY")) };
    if store.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    Ok(store)
}

pub(super) fn open() -> Result<Vec<Identity>> {
    let mut ids = vec![];
    let store = personal_store()?;
    // SAFETY: enumeration frees the preceding cursor, including on the last call. Each
    // returned identity keeps its own reference alive after the store closes.
    unsafe {
        let mut cursor = null_mut();
        loop {
            cursor = CertEnumCertificatesInStore(store, cursor);
            if cursor.is_null() {
                break;
            }
            let owned = CertDuplicateCertificateContext(cursor);
            if owned.is_null() {
                continue;
            }
            let context = Context(owned);
            let der = std::slice::from_raw_parts((*cursor).pbCertEncoded, (*cursor).cbCertEncoded as usize);
            if context.has_provider()
                && let Ok(mut id) = Identity::new(der, context)
            {
                add_issuers(cursor, &mut id);
                ids.push(id);
            }
        }
        CertCloseStore(store, 0);
    }
    Ok(ids)
}

fn add_issuers(cert: *const CERT_CONTEXT, id: &mut Identity) {
    let flags = CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL | CERT_CHAIN_DISABLE_AUTH_ROOT_AUTO_UPDATE;
    let params = CERT_CHAIN_PARA { cbSize: size_of::<CERT_CHAIN_PARA>() as u32, ..Default::default() };
    let mut chain = null_mut();
    // SAFETY: the store cursor lives for this call. The first simple chain owns each
    // element's certificate bytes until CertFreeCertificateChain. Element zero is the leaf.
    unsafe {
        if CertGetCertificateChain(null_mut(), cert, null(), null_mut(), &params, flags, null(), &mut chain) == 0 {
            return;
        }
        if (*chain).cChain > 0 {
            let first = *(*chain).rgpChain;
            for i in 1..(*first).cElement as usize {
                let ctx = (**(*first).rgpElement.add(i)).pCertContext;
                id.add_issuer(std::slice::from_raw_parts((*ctx).pbCertEncoded, (*ctx).cbCertEncoded as usize));
            }
        }
        CertFreeCertificateChain(chain);
    }
}

impl Key for Context {
    fn refresh(&self) -> Result<Option<Box<dyn Key>>> {
        // A duplicate of the old context still sees its cached properties. Find the
        // certificate in a newly opened store before checking policy and acquiring a key.
        let store = personal_store()?;
        // SAFETY: CERT_FIND_EXISTING takes a live certificate context. The returned
        // reference survives closing the store without CERT_CLOSE_STORE_FORCE_FLAG.
        let found = unsafe {
            let found = CertFindCertificateInStore(store, X509_ASN_ENCODING, 0, CERT_FIND_EXISTING, self.0.cast(), null());
            CertCloseStore(store, 0);
            found
        };
        if found.is_null() {
            return Err("the selected certificate is no longer in the Personal store".into());
        }
        let fresh = Context(found);
        if fresh.encoded() != self.encoded() || !fresh.has_provider() {
            return Err("the selected signing identity has changed".into());
        }
        Ok(Some(Box::new(fresh)))
    }

    fn store_usage(&self) -> Result<Option<ExtendedKeyUsage>> {
        // Windows stores an administrator's additional restrictions as DER. An absent
        // property leaves the certificate's own EKU in force. An empty list denies all.
        let mut size = 0;
        // SAFETY: self owns the context. The first call sizes the buffer for the second.
        unsafe {
            if CertGetCertificateContextProperty(self.0, CERT_ENHKEY_USAGE_PROP_ID, null_mut(), &mut size) == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(CRYPT_E_NOT_FOUND) {
                    return Ok(None);
                }
                return Err(err.into());
            }
            let mut bytes = vec![0u8; size as usize];
            if CertGetCertificateContextProperty(self.0, CERT_ENHKEY_USAGE_PROP_ID, bytes.as_mut_ptr().cast(), &mut size) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            bytes.truncate(size as usize);
            Ok(Some(ExtendedKeyUsage::from_der(&bytes)?))
        }
    }

    fn sign(&self, algorithm: Algorithm, digest: &[u8], _: Option<&str>) -> Result<Vec<u8>> {
        let (mut key, mut spec, mut free) = (0, 0, 0);
        let flags = CRYPT_ACQUIRE_PREFER_NCRYPT_KEY_FLAG | CRYPT_ACQUIRE_COMPARE_KEY_FLAG;
        // SAFETY: the certificate lives through the operation. The provider determines
        // ownership of the handle and whether it is an NCRYPT_KEY_HANDLE or HCRYPTPROV.
        unsafe {
            if CryptAcquireCertificatePrivateKey(self.0, flags, null(), &mut key, &mut spec, &mut free) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            let result = if spec == CERT_NCRYPT_KEY_SPEC {
                let result = cng(key, algorithm, digest);
                if free != 0 {
                    NCryptFreeObject(key);
                }
                result
            } else {
                let result = legacy(key, spec, algorithm, digest);
                if free != 0 {
                    CryptReleaseContext(key, 0);
                }
                result
            };
            algorithm.encode_signature(result?)
        }
    }
}

fn cng(key: usize, algorithm: Algorithm, digest: &[u8]) -> Result<Vec<u8>> {
    let padding = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    let (info, flags) = match algorithm {
        Algorithm::Rsa => (std::ptr::from_ref(&padding).cast(), NCRYPT_PAD_PKCS1_FLAG),
        Algorithm::P256 | Algorithm::P384 | Algorithm::P521 => (null(), 0),
        Algorithm::RsaPss | Algorithm::Ed25519 => return Err("unsupported CNG signing algorithm".into()),
    };
    let mut len = 0;
    // SAFETY: the first call sizes the output, the second receives that many writable bytes.
    let mut sig = vec![];
    for _ in 0..2 {
        let out = if sig.is_empty() { null_mut() } else { sig.as_mut_ptr() };
        let status = unsafe { NCryptSignHash(key, info, digest.as_ptr(), digest.len() as u32, out, sig.len() as u32, &mut len, flags) };
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status).into());
        }
        sig.resize(len as usize, 0);
    }
    Ok(sig)
}

fn legacy(key: usize, spec: u32, algorithm: Algorithm, digest: &[u8]) -> Result<Vec<u8>> {
    if !matches!(algorithm, Algorithm::Rsa) || digest.len() != 32 {
        return Err("legacy providers require RSA and SHA-256".into());
    }
    // SAFETY: HP_HASHVAL reads the hash algorithm's exact digest length. Use the size
    // reported by the provider and capture the error before destroying the hash.
    unsafe {
        let mut hash = 0;
        if CryptCreateHash(key, CALG_SHA_256, 0, 0, &mut hash) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let result = (|| {
            let mut len = 0;
            if CryptSetHashParam(hash, HP_HASHVAL, digest.as_ptr(), 0) == 0
                || CryptSignHashW(hash, spec, null(), 0, null_mut(), &mut len) == 0
            {
                return Err(io::Error::last_os_error().into());
            }
            let mut sig = vec![0; len as usize];
            if CryptSignHashW(hash, spec, null(), 0, sig.as_mut_ptr(), &mut len) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            sig.truncate(len as usize);
            sig.reverse(); // CryptoAPI returns RSA integers little-endian.
            Ok(sig)
        })();
        CryptDestroyHash(hash);
        result
    }
}
