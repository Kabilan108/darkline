use super::{Algorithm, Identity, Oid, Result};
use cms::{
    cert::{CertificateChoices, IssuerAndSerialNumber},
    content_info::{CmsVersion, ContentInfo},
    signed_data::{EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo},
};
use der::{Any, AnyRef, Decode, Encode, Sequence, asn1::OctetString};
use rsa::{
    pkcs1::{DecodeRsaPublicKey, RsaPssParamsRef},
    pkcs8::{DecodePublicKey, SubjectPublicKeyInfoRef},
    traits::PublicKeyParts,
};
use sha2::{Digest, Sha256};
use signature::hazmat::PrehashVerifier;
use x509_cert::{
    attr::{Attribute, Attributes},
    spki::AlgorithmIdentifierOwned,
};

pub(super) const DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.1");
pub(super) const SIGNED_DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.2");
pub(super) const CONTENT_TYPE: Oid = Oid::new_unwrap("1.2.840.113549.1.9.3");
pub(super) const MESSAGE_DIGEST: Oid = Oid::new_unwrap("1.2.840.113549.1.9.4");
pub(super) const SIGNING_CERT_V2: Oid = Oid::new_unwrap("1.2.840.113549.1.9.16.2.47");

pub(super) const ECDSA_SHA256: Oid = Oid::new_unwrap("1.2.840.10045.4.3.2");
pub(super) const ECDSA_SHA384: Oid = Oid::new_unwrap("1.2.840.10045.4.3.3");
pub(super) const ECDSA_SHA512: Oid = Oid::new_unwrap("1.2.840.10045.4.3.4");
pub(super) const RSA_SHA256: Oid = Oid::new_unwrap("1.2.840.113549.1.1.11");
pub(super) const RSA_PSS: Oid = Oid::new_unwrap("1.2.840.113549.1.1.10");
pub(super) const SHA256_OID: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.1");
pub(super) const SHA384_OID: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.2");
pub(super) const SHA512_OID: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.3");

// RFC 4055: omitted SHA-2 parameters and explicit NULL are equivalent. RustCrypto
// uses the signature digest for MGF1, so check both identifiers before verifying.
pub(super) fn pss_salt(parameters: AnyRef<'_>, digest: Oid) -> Result<u8> {
    let params = parameters.decode_as::<rsa::pkcs1::RsaPssParamsOwned>()?;
    let mgf = params.mask_gen.parameters.ok_or("missing RSA-PSS mask digest")?;
    if params.hash.oid != digest
        || params.mask_gen.oid != Oid::new_unwrap("1.2.840.113549.1.1.8")
        || mgf.oid != digest
        || ![params.hash.parameters, mgf.parameters].into_iter().flatten().all(|p| p.to_ref() == AnyRef::NULL)
    {
        return Err("unsupported RSA-PSS parameters".into());
    }
    Ok(params.salt_len)
}

pub(super) fn pss_key(spki: &[u8], digest: Oid, salt: u8) -> Result<rsa::PublicKey> {
    let info = SubjectPublicKeyInfoRef::from_der(spki)?;
    let key = if info.algorithm.oid == RSA_PSS {
        // In a PSS-only key the salt length is a minimum, unlike the exact length in SignerInfo.
        if let Some(params) = info.algorithm.parameters
            && pss_salt(params, digest)? > salt
        {
            return Err("RSA-PSS salt shorter than the certificate allows".into());
        }
        rsa::PublicKey::from_pkcs1_der(info.subject_public_key.as_bytes().ok_or("invalid RSA-PSS public key")?)?
    } else {
        rsa::PublicKey::from_public_key_der(spki)?
    };
    if key.n().bit_width() < 2048 {
        return Err("RSA signing needs at least 2048 bits".into());
    }
    Ok(key)
}

pub(super) fn verify_pss(spki: &[u8], digest: Oid, hash: &[u8], signature: &[u8], salt: u8) -> Result<()> {
    use rsa::pss::{Signature, VerifyingKey};
    let key = pss_key(spki, digest, salt)?;
    let sig = Signature::try_from(signature)?;
    let salt = usize::from(salt);
    match digest {
        SHA256_OID => VerifyingKey::<Sha256>::new_with_salt_len(key, salt).verify_prehash(hash, &sig)?,
        SHA384_OID => VerifyingKey::<sha2::Sha384>::new_with_salt_len(key, salt).verify_prehash(hash, &sig)?,
        SHA512_OID => VerifyingKey::<sha2::Sha512>::new_with_salt_len(key, salt).verify_prehash(hash, &sig)?,
        _ => return Err("unsupported RSA-PSS digest".into()),
    }
    Ok(())
}

// RFC 5035: SHA-256 is DEFAULT (omitted in DER), issuerSerial and policies are optional.
#[derive(Sequence)]
struct EssCertIdV2 {
    cert_hash: OctetString,
}

#[derive(Sequence)]
struct SigningCertificateV2 {
    certs: Vec<EssCertIdV2>,
}

fn attribute(oid: Oid, value: Any) -> der::Result<Attribute> {
    Ok(Attribute { oid, values: vec![value].try_into()? })
}

impl Identity {
    /// Reserve once, before asking a device to sign. The leaf bounds the
    /// issuer/serial and the RSA signature separately. The remaining CMS
    /// headers, SHA-2 attributes and EC signatures fit in the extra 2 KiB.
    pub fn detached_capacity(&self, timestamp: bool) -> Result<usize> {
        const MAX_CHAIN: usize = 32 << 10;
        let leaf = usize::try_from(self.cert.encoded_len()?)?;
        let mut size = leaf.saturating_mul(3).saturating_add(2048);
        for cert in &self.chain {
            size = size.saturating_add(usize::try_from(cert.encoded_len()?)?);
        }
        // Keep the full response limit for the optional RFC 3161 token.
        Ok(size.min(MAX_CHAIN).next_multiple_of(1024) + if timestamp { 128 << 10 } else { 0 })
    }

    /// Detached CAdES for the two PDF byte ranges. PAdES puts signing time in /M only.
    pub fn detached(
        &self,
        parts: &[&[u8]],
        pin: Option<&str>,
        timestamp: Option<&dyn super::Timestamp>,
        consumed: &dyn Fn(&[u8]),
    ) -> Result<Vec<u8>> {
        let cert_hash = OctetString::new(Sha256::digest(self.cert.to_der()?).to_vec())?;
        let binding = SigningCertificateV2 { certs: vec![EssCertIdV2 { cert_hash }] };
        let digest = OctetString::new(self.algorithm.hash(parts, consumed))?;
        let attrs = Attributes::try_from(vec![
            attribute(CONTENT_TYPE, Any::encode_from(&DATA)?)?,
            attribute(MESSAGE_DIGEST, Any::encode_from(&digest)?)?,
            attribute(SIGNING_CERT_V2, Any::encode_from(&binding)?)?,
        ])?;
        // Sign the universal SET encoding, not SignerInfo's implicit context tag.
        let sig = self.sign_attributes(&attrs.to_der()?, pin)?;
        let unsigned_attrs = if let Some(server) = timestamp {
            let token = server.token(&Sha256::digest(&sig)).map_err(|e| format!("timestamp: {e}"))?;
            let oid = Oid::new_unwrap("1.2.840.113549.1.9.16.2.14");
            Some(Attributes::try_from(vec![attribute(oid, Any::encode_from(&token)?)?])?)
        } else {
            None
        };
        let (hash, signature, parameters) = match self.algorithm {
            Algorithm::Rsa => (SHA256_OID, RSA_SHA256, Some(Any::null())),
            Algorithm::RsaPss => (SHA256_OID, RSA_PSS, Some(Any::encode_from(&RsaPssParamsRef::new::<Sha256>(32))?)),
            Algorithm::P256 => (SHA256_OID, ECDSA_SHA256, None),
            Algorithm::P384 => (SHA384_OID, ECDSA_SHA384, None),
            Algorithm::P521 => (SHA512_OID, ECDSA_SHA512, None),
            Algorithm::Ed25519 => (SHA512_OID, ed25519_dalek::pkcs8::ALGORITHM_OID, None),
        };
        let digest_alg = AlgorithmIdentifierOwned { oid: hash, parameters: None };
        let tbs = self.cert.tbs_certificate();
        let signer = SignerInfo {
            version: CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: tbs.issuer().clone(),
                serial_number: tbs.serial_number().clone(),
            }),
            digest_alg: digest_alg.clone(),
            signed_attrs: Some(attrs),
            signature_algorithm: AlgorithmIdentifierOwned { oid: signature, parameters },
            signature: OctetString::new(sig)?,
            unsigned_attrs,
        };
        let certs: Vec<_> = std::iter::once(&self.cert).chain(&self.chain).cloned().map(CertificateChoices::Certificate).collect();
        let data = SignedData {
            version: CmsVersion::V1,
            digest_algorithms: vec![digest_alg].try_into()?,
            encap_content_info: EncapsulatedContentInfo { econtent_type: DATA, econtent: None },
            certificates: Some(certs.try_into()?),
            crls: None,
            signer_infos: vec![signer].try_into()?,
        };
        Ok(ContentInfo { content_type: SIGNED_DATA, content: Any::encode_from(&data)? }.to_der()?)
    }
}
