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

pub fn check_evidence(crls: &[Vec<u8>], ocsps: &[Vec<u8>]) -> Result<()> {
    parse_evidence(crls, ocsps).map(drop)
}

fn parse_evidence(crls: &[Vec<u8>], ocsps: &[Vec<u8>]) -> Result<Vec<super::ocsp::Response>> {
    if !(1..=64).contains(&(crls.len() + ocsps.len())) || crls.iter().chain(ocsps).map(Vec::len).sum::<usize>() > 32 << 20 {
        return Err("provide up to 64 DER revocation files, at most 32 MiB in total".into());
    }
    for bytes in crls {
        webpki::BorrowedCertRevocationList::from_der(bytes)?;
    }
    ocsps.iter().map(|raw| super::ocsp::parse(raw)).collect()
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
    pub ocsps: &'a [super::ocsp::Response],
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
        let verify = |options: Option<webpki::RevocationOptions<'_>>| {
            end.verify_for_usage(
                webpki::ALL_VERIFICATION_ALGS, anchors, chain, at,
                webpki::KeyUsage::required_if_present(usage.as_bytes()), options, None,
            )
        };
        if lists.is_empty() && !self.ocsps.is_empty() {
            return super::ocsp::check(&verify(None)?, self.ocsps, &lists, at);
        }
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
                .with_expiration_policy(webpki::ExpirationPolicy::Enforce);
            let checked = if self.ocsps.is_empty() {
                verify(Some(options.build())).map(drop)
            } else {
                // Lists that cover the whole path, scoped ones included, leave only a
                // revoked response to look for. Otherwise webpki still validates every
                // applicable CRL; require positive evidence for each remaining certificate.
                match verify(Some(options.build())) {
                    Ok(path) if super::ocsp::revoked(&path, self.ocsps, at) => Err(webpki::Error::CertRevoked),
                    Ok(_) => Ok(()),
                    Err(webpki::Error::UnknownRevocationStatus) => {
                        let partial = options.with_status_policy(webpki::UnknownStatusPolicy::Allow).build();
                        verify(Some(partial)).and_then(|path| super::ocsp::check(&path, self.ocsps, &lists, at))
                    }
                    Err(e) => Err(e),
                }
            };
            refs.swap(0, i);
            if matches!(checked, Err(webpki::Error::CertRevoked)) {
                return checked;
            }
            if i == 0 || checked.is_err() {
                result = checked;
            }
        }
        // A list that fails to verify must not hide an authenticated revocation.
        if result.is_err() && !self.ocsps.is_empty() && verify(None).is_ok_and(|path| super::ocsp::revoked(&path, self.ocsps, at)) {
            return Err(webpki::Error::CertRevoked);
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
pub fn validation_certs(cms: &[u8], crls: &[Vec<u8>], ocsps: &[Vec<u8>], server: &TimestampServer) -> Result<Vec<Vec<u8>>> {
    let ocsps = parse_evidence(crls, ocsps)?;
    let token = ContentInfo::from_der(cms)?;
    let data = signed_data(&token)?;
    let info = data.signer_infos.0.get(0).ok_or("missing CMS signer")?;
    let attrs = info.unsigned_attrs.as_ref().ok_or("missing timestamp")?;
    let timestamp = require(attrs, STAMP)?.decode_as::<ContentInfo>()?;
    let evidence = Evidence { crls, ocsps: &ocsps, ..Evidence::default() };
    let (at, _, covered) = verify_signature_timestamp(&timestamp, info.signature.as_bytes(), server.root.as_ref(), evidence)?;
    if !covered {
        return Err("missing current revocation evidence for the timestamp chain".into());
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
            let name = authority.subject().to_der()?;
            let subject = AnyRef::from_der(&name)?.value();
            if crls.iter().filter_map(|raw| current_crl(raw, at)).any(|list| list.issuer() == subject) {
                return Err("issuer is not authorized to sign revocation lists".into());
            }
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

#[cfg(test)]
mod tests {
    use super::{super::ocsp, Evidence, Oid};
    use der::{
        Encode,
        asn1::{BitString, GeneralizedTime, Ia5String, Null, OctetString},
    };
    use p256::ecdsa::{DerSignature, SigningKey};
    use rustls_pki_types::{CertificateDer, UnixTime};
    use sha1::{Digest, Sha1};
    use signature::Signer;
    use std::time::{Duration, UNIX_EPOCH};
    use x509_cert::{
        SubjectPublicKeyInfo, TbsCertificate, Version,
        builder::{Builder, CertificateBuilder, Result as BuildResult, profile::BuilderProfile},
        crl::{CertificateList, TbsCertList},
        ext::{
            Extension,
            pkix::{
                BasicConstraints, KeyUsage, KeyUsages,
                crl::dp::IssuingDistributionPoint,
                name::{DistributionPointName, GeneralName},
            },
        },
        name::Name,
        serial_number::SerialNumber,
        spki::{AlgorithmIdentifierOwned, SubjectPublicKeyInfoRef},
        time::{Time, Validity},
    };
    use x509_ocsp::{
        BasicOcspResponse, CertId, CertStatus, OcspGeneralizedTime, OcspResponse, OcspResponseStatus, ResponderId, ResponseBytes,
        ResponseData, RevokedInfo, SingleResponse,
    };

    const AT: u64 = 1_700_000_000;
    const LEAF: u8 = 2;
    static USAGE: Oid = Oid::new_unwrap("1.3.6.1.5.5.7.3.36");

    /// Leaves every extension to the test.
    struct Plain(Name, Name);

    impl BuilderProfile for Plain {
        fn get_issuer(&self, _: &Name) -> Name {
            self.0.clone()
        }

        fn get_subject(&self) -> Name {
            self.1.clone()
        }

        fn build_extensions(&self, _: SubjectPublicKeyInfoRef<'_>, _: SubjectPublicKeyInfoRef<'_>, _: &TbsCertificate) -> BuildResult<Vec<Extension>> {
            Ok(Vec::new())
        }
    }

    struct Pki {
        key: SigningKey,
        name: Name,
        spki: SubjectPublicKeyInfo,
        root: CertificateDer<'static>,
        leaf: CertificateDer<'static>,
    }

    fn time(secs: u64) -> Time {
        (UNIX_EPOCH + Duration::from_secs(secs)).try_into().unwrap()
    }

    fn generalized(secs: u64) -> OcspGeneralizedTime {
        OcspGeneralizedTime(GeneralizedTime::from_unix_duration(Duration::from_secs(secs)).unwrap())
    }

    fn ecdsa() -> AlgorithmIdentifierOwned {
        AlgorithmIdentifierOwned { oid: Oid::new_unwrap("1.2.840.10045.4.3.2"), parameters: None }
    }

    fn sign(key: &SigningKey, data: &[u8]) -> BitString {
        let signature: DerSignature = key.sign(data);
        BitString::from_bytes(signature.as_bytes()).unwrap()
    }

    fn certificate(issuer: &Name, subject: &Name, serial: u8, key: &SigningKey, signer: &SigningKey, ca: bool) -> CertificateDer<'static> {
        let validity = Validity::new(time(AT - 86_400 * 365), time(AT + 86_400 * 365));
        let public = SubjectPublicKeyInfo::from_key(key.verifying_key()).unwrap();
        let profile = Plain(issuer.clone(), subject.clone());
        let mut builder = CertificateBuilder::new(profile, SerialNumber::new(&[serial]).unwrap(), validity, public).unwrap();
        builder.add_extension(&BasicConstraints { ca, path_len_constraint: None }).unwrap();
        if ca {
            builder.add_extension(&KeyUsage(KeyUsages::KeyCertSign | KeyUsages::CRLSign)).unwrap();
        }
        CertificateDer::from(builder.build::<_, DerSignature>(signer).unwrap().to_der().unwrap())
    }

    fn pki() -> Pki {
        let key = SigningKey::from_slice(&[1; 32]).unwrap();
        let name: Name = "CN=Test Root".parse().unwrap();
        let root = certificate(&name, &name, 1, &key, &key, true);
        let leaf = certificate(&name, &"CN=Test Signer".parse().unwrap(), LEAF, &SigningKey::from_slice(&[2; 32]).unwrap(), &key, false);
        let spki = SubjectPublicKeyInfo::from_key(key.verifying_key()).unwrap();
        Pki { key, name, spki, root, leaf }
    }

    /// An empty list from the root, scoped to end-entity certificates when asked.
    fn crl(pki: &Pki, signer: &SigningKey, scoped: bool) -> Vec<u8> {
        let scope = IssuingDistributionPoint {
            distribution_point: Some(DistributionPointName::FullName(vec![GeneralName::UniformResourceIdentifier(
                Ia5String::new("http://crl.test/signers.crl").unwrap(),
            )])),
            only_contains_user_certs: true,
            only_contains_ca_certs: false,
            only_some_reasons: None,
            indirect_crl: false,
            only_contains_attribute_certs: false,
        };
        // webpki requires CRL extensions; RFC 5280 requires a CRL number.
        let mut extensions = vec![Extension {
            extn_id: Oid::new_unwrap("2.5.29.20"),
            critical: false,
            extn_value: OctetString::new(1u8.to_der().unwrap()).unwrap(),
        }];
        if scoped {
            extensions.push(Extension {
                extn_id: Oid::new_unwrap("2.5.29.28"),
                critical: true,
                extn_value: OctetString::new(scope.to_der().unwrap()).unwrap(),
            });
        }
        let tbs: TbsCertList = TbsCertList {
            version: Version::V2,
            signature: ecdsa(),
            issuer: pki.name.clone(),
            this_update: time(AT - 3_600),
            next_update: Some(time(AT + 86_400)),
            revoked_certificates: None,
            crl_extensions: Some(extensions),
        };
        let signature = sign(signer, &tbs.to_der().unwrap());
        CertificateList { tbs_cert_list: tbs, signature_algorithm: ecdsa(), signature }.to_der().unwrap()
    }

    /// A response signed by the root for one serial it issued.
    fn response(pki: &Pki, serial: u8, revoked: bool) -> ocsp::Response {
        let key = pki.spki.subject_public_key.raw_bytes();
        let cert_id = CertId {
            hash_algorithm: AlgorithmIdentifierOwned { oid: Oid::new_unwrap("1.3.14.3.2.26"), parameters: None },
            issuer_name_hash: OctetString::new(Sha1::digest(pki.name.to_der().unwrap()).to_vec()).unwrap(),
            issuer_key_hash: OctetString::new(Sha1::digest(key).to_vec()).unwrap(),
            serial_number: SerialNumber::new(&[serial]).unwrap(),
        };
        let cert_status = if revoked {
            CertStatus::Revoked(RevokedInfo { revocation_time: generalized(AT - 7_200), revocation_reason: None })
        } else {
            CertStatus::Good(Null)
        };
        let data = ResponseData {
            version: Default::default(),
            responder_id: ResponderId::ByKey(OctetString::new(Sha1::digest(key).to_vec()).unwrap()),
            produced_at: generalized(AT),
            responses: vec![SingleResponse {
                cert_id,
                cert_status,
                this_update: generalized(AT - 3_600),
                next_update: Some(generalized(AT + 86_400)),
                single_extensions: None,
            }],
            response_extensions: None,
        };
        let signature = sign(&pki.key, &data.to_der().unwrap());
        let basic = BasicOcspResponse { tbs_response_data: data, signature_algorithm: ecdsa(), signature, certs: None };
        let bytes = ResponseBytes {
            response_type: Oid::new_unwrap("1.3.6.1.5.5.7.48.1.1"),
            response: OctetString::new(basic.to_der().unwrap()).unwrap(),
        };
        let raw = OcspResponse { response_status: OcspResponseStatus::Successful, response_bytes: Some(bytes) };
        ocsp::parse(&raw.to_der().unwrap()).unwrap()
    }

    fn check(pki: &Pki, crls: &[Vec<u8>], ocsps: &[ocsp::Response]) -> Result<(), webpki::Error> {
        let anchor = webpki::anchor_from_trusted_cert(&pki.root).unwrap();
        let end = webpki::EndEntityCert::try_from(&pki.leaf).unwrap();
        let evidence = Evidence { crls, ocsps, ..Evidence::default() };
        evidence.check_revocation(&end, &[anchor], &[], UnixTime::since_unix_epoch(Duration::from_secs(AT)), &USAGE)
    }

    #[test]
    fn scoped_crl_covers_the_path_beside_unrelated_ocsp() {
        let pki = pki();
        let crls = [crl(&pki, &pki.key, true)];
        assert_eq!(check(&pki, &crls, &[]), Ok(()));
        // Evidence for another certificate, such as one on a timestamp chain.
        assert_eq!(check(&pki, &crls, &[response(&pki, 9, false)]), Ok(()));
        assert_eq!(check(&pki, &crls, &[response(&pki, LEAF, true)]), Err(webpki::Error::CertRevoked));
    }

    #[test]
    fn crl_error_does_not_hide_revoked_ocsp() {
        let pki = pki();
        let crls = [crl(&pki, &SigningKey::from_slice(&[3; 32]).unwrap(), false)];
        assert_eq!(check(&pki, &crls, &[response(&pki, LEAF, false)]), Err(webpki::Error::InvalidCrlSignatureForPublicKey));
        assert_eq!(check(&pki, &crls, &[response(&pki, LEAF, true)]), Err(webpki::Error::CertRevoked));
    }
}