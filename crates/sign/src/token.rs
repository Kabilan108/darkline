//! Only an explicit local action can load vendor middleware. The certificate and key
//! share CKA_ID on the same token. No private attributes leave the device.

use super::{Algorithm, Identity, Key, Result, Token};
use cryptoki::{
    context::{CInitializeArgs, CInitializeFlags, Pkcs11},
    mechanism::Mechanism,
    object::{Attribute, AttributeType, ObjectClass},
    session::{Session, UserType},
    slot::{Slot, TokenInfo},
    types::AuthPin,
};
use cryptoki_sys::{CK_C_Sign, CK_FUNCTION_LIST, CK_ULONG, CKR_OK};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, Weak},
};
use x509_cert::ext::pkix::BasicConstraints;

// C_Initialize and C_Finalize apply to the whole driver. Share it across open
// pickers without keeping vendor code loaded after the last identity goes away.
static MODULES: Mutex<BTreeMap<PathBuf, Weak<Module>>> = Mutex::new(BTreeMap::new());
static FINALIZED: Condvar = Condvar::new();

struct Module {
    path: PathBuf,
    // Login state is shared across sessions. Close the last session before
    // another picker can enumerate private objects or attempt its own login.
    sessions: Mutex<()>,
    context: Pkcs11,
    sign: CK_C_Sign,
    _library: cryptoki_sys::Pkcs11,
}

impl Module {
    fn open(path: &Path) -> Result<Arc<Self>> {
        if !path.is_absolute() || !path.is_file() {
            return Err("choose a trusted PKCS#11 library by its absolute path".into());
        }
        let path = path.canonicalize()?;
        let mut modules = MODULES.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(entry) = modules.get(&path) {
            if let Some(module) = entry.upgrade() {
                return Ok(module);
            }
            // Weak::upgrade can fail before the last owner's Drop has run.
            modules = FINALIZED.wait(modules).unwrap_or_else(|e| e.into_inner());
        }
        // cryptoki's single-part sign() always reinitializes the operation. For per-use
        // authentication we need just C_Sign after C_SignInit and CKU_CONTEXT_SPECIFIC.
        // SAFETY: the user selected the native driver. Retain its library for the entire
        // lifetime of the entry point obtained from its standard function table.
        let library = unsafe { cryptoki_sys::Pkcs11::new(&path)? };
        let get = library.C_GetFunctionList.as_ref().map_err(|_| "missing PKCS#11 function list")?;
        let mut table: *mut CK_FUNCTION_LIST = std::ptr::null_mut();
        if unsafe { get(&mut table) } != CKR_OK || table.is_null() {
            return Err("invalid PKCS#11 function list".into());
        }
        let sign = unsafe { (*table).C_Sign };
        let context = Pkcs11::new(&path)?;
        context.initialize(CInitializeArgs::new(CInitializeFlags::OS_LOCKING_OK))?;
        let module = Arc::new(Self { path, sessions: Mutex::new(()), context, sign, _library: library });
        modules.insert(module.path.clone(), Arc::downgrade(&module));
        Ok(module)
    }

    fn slots(&self) -> Result<Vec<(Slot, TokenInfo)>> {
        let mut slots = vec![];
        for slot in self.context.get_slots_with_token()? {
            let info = self.context.get_token_info(slot)?;
            if info.token_initialized() {
                slots.push((slot, info));
            }
        }
        Ok(slots)
    }

    fn selected(&self, name: &str) -> Result<(Slot, TokenInfo)> {
        if name.trim().is_empty() {
            return Err("choose a token before logging in".into());
        }
        let mut matches = self.slots()?.into_iter().filter(|(_, info)| token_name(info) == name);
        let selected = matches.next().ok_or("the selected token is unavailable")?;
        if matches.next().is_some() || !can_login(&selected.1) {
            return Err("choose a login token with a unique label and serial number".into());
        }
        Ok(selected)
    }

    fn session(&self, slot: Slot, expected: &TokenInfo) -> Result<Session> {
        let session = self.context.open_ro_session(slot)?;
        // Slot numbers can be reused. Re-read the token after opening the session,
        // before revealing a PIN or triggering a reader's protected PIN pad.
        let info = self.context.get_token_info(slot)?;
        if !info.token_initialized()
            || info.label() != expected.label()
            || info.serial_number() != expected.serial_number()
            || info.protected_authentication_path() != expected.protected_authentication_path()
            || info.login_required() != expected.login_required()
        {
            return Err("the selected token changed".into());
        }
        Ok(session)
    }

    fn sign_authenticated(&self, session: &Session, data: &mut [u8]) -> Result<Vec<u8>> {
        let sign = self.sign.ok_or("token does not support signing")?;
        // RSA up to 8192 bits and both supported EC curves fit in 1024 bytes.
        let mut out = vec![0; 1024];
        let mut len = out.len() as CK_ULONG;
        // SAFETY: session is open, authenticated and initialized. Both buffers live
        // through the call and their lengths are supplied in bytes.
        let status = unsafe { sign(session.handle(), data.as_mut_ptr(), data.len() as CK_ULONG, out.as_mut_ptr(), &mut len) };
        if status != CKR_OK || len as usize > out.len() {
            return Err(format!("token refused signing ({status:#x})").into());
        }
        out.truncate(len as usize);
        Ok(out)
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        let _ = self.context.clone().finalize();
        MODULES.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.path);
        FINALIZED.notify_all();
    }
}

struct TokenKey {
    module: Arc<Module>,
    slot: Slot,
    info: TokenInfo,
    login_discovery: bool,
    private_cert: bool,
    id: Vec<u8>,
    cert: Vec<u8>,
}

fn token_name(info: &TokenInfo) -> String {
    format!("{} ({})", info.label(), info.serial_number())
}

fn can_login(info: &TokenInfo) -> bool {
    !info.serial_number().trim().is_empty() && (info.login_required() || info.protected_authentication_path())
}

pub(super) fn tokens(path: &Path) -> Result<Vec<Token>> {
    let module = Module::open(path)?;
    let _sessions = module.sessions.lock().map_err(|_| "PKCS#11 session interrupted")?;
    Ok(module
        .slots()?
        .into_iter()
        .filter(|(_, info)| can_login(info))
        .map(|(_, info)| Token { name: token_name(&info), needs_pin: !info.protected_authentication_path() })
        .collect())
}

fn authenticate(session: &Session, info: &TokenInfo, user: UserType, pin: Option<&str>) -> Result<()> {
    let pin = if info.protected_authentication_path() {
        None
    } else {
        let pin = pin.filter(|s| !s.is_empty()).ok_or("this token requires a PIN")?;
        Some(AuthPin::from(pin.to_owned()))
    };
    session.login(user, pin.as_ref())?;
    Ok(())
}

// Logout on every return path, before Session's drop closes the handle and the
// module lock allows another operation to start.
struct Login<'a>(&'a Session);

impl Drop for Login<'_> {
    fn drop(&mut self) {
        let _ = self.0.logout();
    }
}

pub(super) fn open(path: &Path, login: Option<(&str, &str)>) -> Result<Vec<Identity>> {
    let module = Module::open(path)?;
    let _sessions = module.sessions.lock().map_err(|_| "PKCS#11 session interrupted")?;
    let mut ids = vec![];
    let slots = match login {
        Some((name, _)) => vec![module.selected(name)?],
        None => module.slots()?,
    };
    for (slot, info) in slots {
        let session = module.session(slot, &info)?;
        let auth = if let Some((_, pin)) = login {
            authenticate(&session, &info, UserType::User, Some(pin))?;
            Some(Login(&session))
        } else {
            None
        };
        let mut issuers = vec![];
        let first = ids.len();
        let attributes = if login.is_some() {
            &[AttributeType::Id, AttributeType::Value, AttributeType::Private][..]
        } else {
            &[AttributeType::Id, AttributeType::Value][..]
        };
        for object in session.find_objects(&[Attribute::Class(ObjectClass::CERTIFICATE)])? {
            let Ok(attrs) = session.get_attributes(object, attributes) else { continue };
            let Some(Attribute::Value(der)) = attrs.iter().find(|a| matches!(a, Attribute::Value(_))) else { continue };
            let Some(Attribute::Id(id)) = attrs.iter().find(|a| matches!(a, Attribute::Id(_))) else {
                issuers.push(der.clone());
                continue;
            };
            let key = TokenKey {
                module: module.clone(),
                slot,
                info: info.clone(),
                login_discovery: login.is_some(),
                private_cert: login.is_some() && !attrs.contains(&Attribute::Private(false)),
                id: id.clone(),
                cert: der.clone(),
            };
            // An intermediate may carry a CKA_ID and allow digital signatures
            // even though its private key is absent from this token.
            if !id.is_empty()
                && let Ok(mut identity) = Identity::new(der, key)
                && let Ok(constraints) = identity.cert.tbs_certificate().get_extension::<BasicConstraints>()
                && constraints.is_none_or(|(_, c)| !c.ca)
            {
                identity.needs_pin = info.login_required() && !info.protected_authentication_path();
                identity.token = Some(token_name(&info));
                ids.push(identity);
            } else {
                issuers.push(der.clone());
            }
        }
        drop(auth);
        session.close()?;
        for identity in &mut ids[first..] {
            while issuers.iter().any(|der| identity.add_issuer(der)) {}
        }
    }
    Ok(ids)
}

impl TokenKey {
    fn check_cert(&self, session: &Session) -> Result<()> {
        let certs = session.find_objects(&[Attribute::Class(ObjectClass::CERTIFICATE), Attribute::Id(self.id.clone())])?;
        if !certs.iter().any(|cert| {
            session
                .get_attributes(*cert, &[AttributeType::Value])
                .is_ok_and(|a| matches!(a.as_slice(), [Attribute::Value(v)] if v == &self.cert))
        }) {
            return Err("the selected token changed".into());
        }
        Ok(())
    }
}

impl Key for TokenKey {
    fn sign(&self, algorithm: Algorithm, digest: &[u8], pin: Option<&str>) -> Result<Vec<u8>> {
        let _sessions = self.module.sessions.lock().map_err(|_| "PKCS#11 session interrupted")?;
        if self.login_discovery && self.module.selected(&token_name(&self.info))?.0 != self.slot {
            return Err("the selected token changed".into());
        }
        let session = self.module.session(self.slot, &self.info)?;
        if !self.private_cert {
            self.check_cert(&session)?;
        }
        let _login = if self.login_discovery || self.info.login_required() {
            authenticate(&session, &self.info, UserType::User, pin)?;
            Some(Login(&session))
        } else {
            None
        };
        if self.private_cert {
            self.check_cert(&session)?;
        }
        let keys =
            session.find_objects(&[Attribute::Class(ObjectClass::PRIVATE_KEY), Attribute::Id(self.id.clone()), Attribute::Sign(true)])?;
        let [key] = keys.as_slice() else {
            return Err("expected one signing key matching this certificate on the token".into());
        };
        let (mechanism, mut input) = match algorithm {
            Algorithm::Rsa => {
                // CKM_RSA_PKCS applies padding itself and expects a SHA-256 DigestInfo.
                let mut input = hex::decode("3031300d060960864801650304020105000420")?;
                input.extend_from_slice(digest);
                (Mechanism::RsaPkcs, input)
            }
            Algorithm::P256 | Algorithm::P384 | Algorithm::P521 => (Mechanism::Ecdsa, digest.to_vec()),
            Algorithm::RsaPss | Algorithm::Ed25519 => return Err("unsupported token signing algorithm".into()),
        };
        let per_use = session
            .get_attributes(*key, &[AttributeType::AlwaysAuthenticate])
            .is_ok_and(|attrs| attrs.contains(&Attribute::AlwaysAuthenticate(true)));
        let signature = if per_use {
            session.sign_init(&mechanism, *key)?;
            authenticate(&session, &self.info, UserType::ContextSpecific, pin)?;
            self.module.sign_authenticated(&session, &mut input)?
        } else {
            session.sign(&mechanism, *key, &input)?
        };
        algorithm.encode_signature(signature)
    }
}
