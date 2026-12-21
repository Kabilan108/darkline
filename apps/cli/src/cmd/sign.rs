//! Certificate signing is a direct user action, separate from placing a visual stamp.
mod pem;

use super::{annotate, edit};
use crate::{
    Global,
    input::Input,
    out::{Fail, line, note, print_json, schema},
    secret::PasswordArgs,
    write::{self, WriteReport, Written},
};
use clap::{ArgGroup, Args, Subcommand, ValueEnum};
use reader_ops::edit::{
    certificate::{self, Identity, LongTerm, Options, Placement, Source, TimestampServer},
    sign,
};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Args)]
#[command(group(ArgGroup::new("source").args(["cert", "p12", "pem", "pkcs11", "system"])))]
#[command(group(ArgGroup::new("key_source").args(["cert", "pem"])))]
#[command(mut_arg("password_stdin", |a| a.help("Read the signing key password or token PIN from the first line of standard input")))]
#[command(mut_arg("password_file", |a| a.help("Read the signing key password or token PIN from the first line of a private file (0600)")))]
struct IdentityArgs {
    /// PKCS#12 (.p12 or .pfx) file. Read its password with --password-stdin or --password-file.
    #[arg(long, visible_alias = "pkcs12")]
    p12: Option<PathBuf>,
    /// Signing identity: .p12 or .pfx for PKCS#12, otherwise PEM or DER. Use --key for a separate key.
    #[arg(long, value_name = "FILE")]
    cert: Option<PathBuf>,
    /// PEM certificate or chain and its private key. Use --key if the key is in a separate file.
    #[arg(long, value_name = "FILE")]
    pem: Option<PathBuf>,
    /// Separate PEM or DER private key for --cert or --pem.
    #[arg(long, value_name = "FILE", requires = "key_source")]
    key: Option<PathBuf>,
    /// Absolute path to trusted PKCS#11 middleware. Use the password options for the token PIN.
    #[arg(long, value_name = "MODULE")]
    pkcs11: Option<PathBuf>,
    /// Windows Personal certificate store or macOS Keychain.
    #[arg(long)]
    system: bool,
    #[command(flatten)]
    password: PasswordArgs,
    /// Exact PKCS#11 token name from sign --list-tokens.
    #[arg(long, value_name = "NAME", requires = "pkcs11")]
    token: Option<String>,
    /// Log in to --token before discovering private certificates for listing or signing.
    #[arg(long, requires = "token")]
    login: bool,
}

#[derive(Args)]
pub struct CertsArgs {
    #[command(subcommand)]
    action: CertsAction,
}

#[derive(Subcommand)]
enum CertsAction {
    /// List signing identities. Defaults to the system store on Windows and macOS.
    List(Box<IdentityArgs>),
    /// Generate a self-signed test certificate with an unencrypted private key.
    Create {
        /// Signer's name.
        #[arg(long)]
        name: String,
        /// New private PEM file. Never overwrites a file or writes the key to stdout.
        #[arg(short, long, value_name = "FILE")]
        output: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Pades {
    #[value(name = "b-b")]
    Basic,
    #[value(name = "b-t")]
    Timestamped,
    #[value(name = "b-lt")]
    LongTerm,
    #[value(name = "b-lta")]
    Archival,
}

#[derive(Args)]
#[command(mut_group("source", |g| g.required(true)))]
#[command(group(ArgGroup::new("listing").args(["list", "list_tokens"])))]
#[command(group(ArgGroup::new("placement").args(["field", "rect"])))]
#[command(group(ArgGroup::new("artwork").args(["typed", "image", "strokes"])))]
#[command(group(ArgGroup::new("appearance").multiple(true).args(["typed", "image", "strokes", "show_details"]).requires("placement")))]
pub struct SignArgs {
    /// Unencrypted PDF to sign. The original stays untouched.
    #[arg(required_unless_present = "listing", conflicts_with = "listing")]
    input: Option<String>,
    /// New signed PDF.
    #[arg(short, long, required_unless_present = "listing", conflicts_with = "listing")]
    output: Option<String>,
    /// List certificates without signing. PKCS#11 discovery is public unless --login is given.
    #[arg(long)]
    list: bool,
    /// List PKCS#11 token names and PIN requirements without logging in.
    #[arg(long, requires = "pkcs11", conflicts_with_all = ["password_stdin", "password_file", "token", "login"])]
    list_tokens: bool,
    #[command(flatten)]
    identity: IdentityArgs,
    /// Select by full SHA-256 fingerprint from --list.
    #[arg(long, conflicts_with = "listing")]
    certificate: Option<String>,
    /// Reason for signing, recorded in the PDF.
    #[arg(long, conflicts_with = "listing")]
    reason: Option<String>,
    /// Signing location, recorded in the PDF.
    #[arg(long, conflicts_with = "listing")]
    location: Option<String>,
    /// Signer's contact information, recorded in the PDF.
    #[arg(long, conflicts_with = "listing")]
    contact: Option<String>,
    /// PAdES profile. Defaults to b-b offline or b-t with --tsa. Higher profiles require --tsa.
    #[arg(long, value_enum, conflicts_with_all = ["listing", "pkcs7"])]
    pades: Option<Pades>,
    /// Embed a DER certificate revocation list. Repeat for multiple issuers.
    #[arg(long, value_name = "FILE", requires = "pades")]
    crl: Vec<String>,
    /// Embed an issuer-signed DER OCSP response for b-lt or b-lta. Repeat for each certificate.
    #[arg(long, value_name = "FILE", requires = "pades")]
    ocsp: Vec<String>,
    /// Certify as the first signer: 1 forbids changes, 2 permits form filling and signing, 3 also permits annotations.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=3), conflicts_with = "listing")]
    certify: Option<u8>,
    /// Use RSA-PSS with a compatible RSA signing identity.
    #[arg(long, conflicts_with = "listing")]
    rsa_pss: bool,
    /// Write a detached PKCS#7 signature instead of PAdES.
    #[arg(long, conflicts_with_all = ["listing", "timestamp"])]
    pkcs7: bool,
    /// Send the signature hash to this RFC 3161 server (B-LTA also sends the document hash).
    #[arg(long, visible_alias = "tsa", value_name = "URL", conflicts_with = "listing")]
    timestamp: Option<String>,
    /// Trust this PEM root for timestamp verification instead of the bundled roots.
    #[arg(long, requires = "timestamp", value_name = "PEM")]
    timestamp_root: Option<PathBuf>,
    /// Fill a named empty signature field. Otherwise create a new field.
    #[arg(long, conflicts_with = "listing")]
    field: Option<String>,
    /// Page for a new visible signature, from 1 (default 1).
    #[arg(long, requires = "rect")]
    page: Option<usize>,
    /// Signature area in points from top left. Shows signer details by default. With neither --field nor --box the signature is invisible.
    #[arg(long = "box", visible_alias = "visible", value_name = "X,Y,W,H", conflicts_with = "listing")]
    rect: Option<String>,
    /// Show the signer name, date and any reason and location in --field or --box, with or without artwork.
    #[arg(long, conflicts_with = "listing")]
    show_details: bool,
    /// Handwritten appearance from text, for --box or --field.
    #[arg(long, conflicts_with = "listing")]
    typed: Option<String>,
    /// Appearance from a PNG or JPEG.
    #[arg(long, conflicts_with = "listing")]
    image: Option<String>,
    /// Appearance from drawn strokes, as in annotate sign.
    #[arg(long, conflicts_with = "listing")]
    strokes: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Tokens {
    schema: String,
    tokens: Vec<Token>,
}

#[derive(Serialize, JsonSchema)]
struct Token {
    name: String,
    needs_pin: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct Certificates {
    schema: String,
    certificates: Vec<Certificate>,
}

#[derive(Serialize, JsonSchema)]
struct Certificate {
    subject: String,
    issuer: String,
    fingerprint: String,
    expires: String,
    token: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Created {
    schema: String,
    path: String,
    name: String,
}

pub fn certs(a: &CertsArgs, g: &Global) -> Result<(), Fail> {
    match &a.action {
        CertsAction::List(args) => args.list(g),
        CertsAction::Create { name, output } => {
            if output == "-" {
                return Err(Fail::usage("choose a new private PEM file with --output"));
            }
            crate::confine::write(output)?;
            let pem = certificate::create_local(name).map_err(|e| Fail::new("certificate", 2, e.to_string()))?;
            pem::publish(Path::new(output), &pem).map_err(|e| Fail::io(format!("{output}: {e}")))?;
            if g.json {
                print_json(&Created { schema: schema("certificate"), path: output.clone(), name: name.trim().into() })
            } else {
                line(format!("Wrote a self-signed test certificate and private key to {}.", output.escape_debug()))
            }
        }
    }
}

impl IdentityArgs {
    fn source(&self) -> Result<Source, Fail> {
        if (self.login || self.token.is_some()) && self.pkcs11.is_none() {
            return Err(Fail::usage("--login and --token require --pkcs11"));
        }
        if let Some(path) = &self.p12 {
            return Ok(Source::Pkcs12(path.clone()));
        }
        if let Some(path) = &self.cert
            && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("p12") || ext.eq_ignore_ascii_case("pfx"))
        {
            if self.key.is_some() {
                return Err(Fail::usage("--key requires a PEM or DER certificate, not a PKCS#12 file"));
            }
            return Ok(Source::Pkcs12(path.clone()));
        }
        if let Some(certificates) = self.pem.as_ref().or(self.cert.as_ref()) {
            return Ok(Source::Pem { certificates: certificates.clone(), key: self.key.clone() });
        }
        if let Some(path) = &self.pkcs11 {
            if self.login {
                let token = self.token.as_ref().filter(|name| !name.trim().is_empty()).ok_or_else(|| {
                    Fail::usage("--login requires a token name").hint("use --list-tokens, then pass --token with the exact name")
                })?;
                return Ok(Source::Pkcs11Login { module: path.clone(), token: token.clone() });
            }
            return Ok(Source::Pkcs11(path.clone()));
        }
        #[cfg(any(windows, target_os = "macos"))]
        return Ok(Source::System);
        #[cfg(not(any(windows, target_os = "macos")))]
        Err(Fail::usage("choose --cert or --pkcs11 on this platform"))
    }

    fn identities(&self, list: bool) -> Result<(Vec<Identity>, Option<&str>), Fail> {
        #[cfg(not(any(windows, target_os = "macos")))]
        if list && !self.system && self.cert.is_none() && self.p12.is_none() && self.pem.is_none() && self.pkcs11.is_none() {
            return Ok((Vec::new(), None));
        }
        let source = self.source()?;
        // Public discovery never needs the signing PIN, even when one was supplied.
        let public = self.pkcs11.is_some() && !self.login;
        let password = if public && list { None } else { self.password.get()? };
        let credentials = if public { "" } else { password.unwrap_or_default() };
        let found = source.identities(credentials);
        #[cfg(any(windows, target_os = "macos"))]
        if list && matches!(source, Source::System) && found.as_ref().is_err_and(|err| err.is::<certificate::NoIdentities>()) {
            return Ok((Vec::new(), None));
        }
        let mut ids = found.map_err(|e| {
            let fail = Fail::new("certificate", 2, e.to_string());
            if public && e.is::<certificate::NoIdentities>() {
                fail.hint("for private certificates, use --list-tokens, then retry with --login --token NAME")
            } else {
                fail
            }
        })?;
        if let Some(token) = &self.token {
            ids.retain(|id| id.token.as_ref() == Some(token));
        }
        Ok((ids, password))
    }

    fn list(&self, g: &Global) -> Result<(), Fail> {
        let (ids, _) = self.identities(true)?;
        let certificates = ids
            .into_iter()
            .map(|id| Certificate {
                subject: id.subject,
                issuer: id.issuer,
                fingerprint: id.fingerprint,
                expires: id.expires,
                token: id.token,
            })
            .collect::<Vec<_>>();
        if g.json {
            return print_json(&Certificates { schema: schema("certificates"), certificates });
        }
        if certificates.is_empty() {
            note("no signing identities found; choose --cert FILE or --pkcs11 MODULE");
        }
        for id in certificates {
            line(format!("{}  {}  {}  {}  {}", id.fingerprint, id.subject, id.issuer, id.expires, id.token.unwrap_or_default()))?;
        }
        Ok(())
    }
}

impl SignArgs {
    fn profile(&self) -> Result<(&'static str, Option<LongTerm>), Fail> {
        if self.pkcs7 {
            return Ok(("PKCS#7", None));
        }
        let profile = self.pades.unwrap_or(if self.timestamp.is_some() { Pades::Timestamped } else { Pades::Basic });
        if matches!(profile, Pades::Basic) {
            if self.timestamp.is_some() {
                return Err(Fail::usage("--pades b-b is offline; use --pades b-t with --tsa"));
            }
        } else if self.timestamp.is_none() {
            return Err(Fail::usage("timestamped profiles require an explicit --tsa URL"));
        }
        if matches!(profile, Pades::Basic | Pades::Timestamped) {
            if !self.crl.is_empty() || !self.ocsp.is_empty() {
                return Err(Fail::usage("--crl or --ocsp requires --pades b-lt or b-lta"));
            }
            return Ok((if self.timestamp.is_some() { "PAdES-B-T" } else { "PAdES-B-B" }, None));
        }
        if self.crl.is_empty() && self.ocsp.is_empty() {
            return Err(Fail::usage("b-lt and b-lta require --crl or --ocsp evidence (DER format)"));
        }
        let archive = matches!(profile, Pades::Archival);
        if self.crl.len() + self.ocsp.len() > 64 {
            return Err(Fail::usage("provide at most 64 DER revocation files"));
        }
        let mut remaining = 32 << 20;
        let mut read = |path: &String| {
            use std::io::Read;
            let mut bytes = Vec::new();
            crate::input::open_regular(path)?.take(remaining + 1).read_to_end(&mut bytes).map_err(|e| Fail::io(format!("{path}: {e}")))?;
            remaining = remaining.checked_sub(bytes.len() as u64).ok_or_else(|| Fail::usage("revocation files exceed 32 MiB in total"))?;
            Ok(bytes)
        };
        let crls = self.crl.iter().map(&mut read).collect::<Result<_, Fail>>()?;
        let ocsps = self.ocsp.iter().map(read).collect::<Result<_, Fail>>()?;
        Ok((if archive { "PAdES-B-LTA" } else { "PAdES-B-LT" }, Some(LongTerm { crls, ocsps, archive })))
    }

    fn appearance(&self) -> Result<Option<sign::Signature>, Fail> {
        let color = [0.05, 0.1, 0.35];
        let sig = if let Some(name) = &self.typed {
            sign::typed(name, annotate::SIGNATURE_FONT, color)
        } else if let Some(strokes) = &self.strokes {
            sign::drawn(&annotate::strokes_of(strokes)?, 2.5, color)
        } else if let Some(path) = &self.image {
            sign::image(path, &std::fs::read(path).map_err(|e| Fail::io(e.to_string()))?)
        } else {
            return Ok(None);
        };
        sig.map(Some).map_err(Fail::from)
    }
}

pub fn run(a: &SignArgs, g: &Global) -> Result<(), Fail> {
    if a.list_tokens {
        let module = a.identity.pkcs11.as_deref().ok_or_else(|| Fail::usage("--list-tokens requires --pkcs11"))?;
        let tokens = certificate::tokens(module).map_err(|e| Fail::new("certificate", 2, e.to_string()))?;
        if g.json {
            let tokens = tokens.into_iter().map(|t| Token { name: t.name, needs_pin: t.needs_pin }).collect();
            return print_json(&Tokens { schema: schema("pkcs11-tokens"), tokens });
        }
        if tokens.is_empty() {
            note("no PKCS#11 tokens found");
        }
        for token in tokens {
            line(format!("{}  {}", token.name, if token.needs_pin { "PIN required" } else { "no CLI PIN required" }))?;
        }
        return Ok(());
    }
    if a.list {
        return a.identity.list(g);
    }
    let (profile, long_term) = a.profile()?;
    let (mut ids, password) = a.identity.identities(false)?;
    if let Some(fp) = &a.certificate {
        ids.retain(|id| id.fingerprint.eq_ignore_ascii_case(fp));
    }
    if ids.is_empty() {
        return Err(Fail::usage("no matching signing certificate or token").hint("check the fingerprint and token with --list"));
    }
    let [identity] = ids.as_mut_slice() else {
        return Err(Fail::usage("select one identity with --certificate and its SHA-256 fingerprint from --list")
            .hint("if the same certificate appears on multiple tokens, also give --token with the exact token string from --list"));
    };
    if a.rsa_pss {
        identity.use_rsa_pss().map_err(|e| Fail::new("certificate", 2, e.to_string()))?;
    }
    let input = a.input.as_deref().ok_or_else(|| Fail::usage("give a PDF to sign"))?;
    let output = a.output.as_deref().filter(|p| *p != "-").ok_or_else(|| Fail::usage("give a new file path with --output"))?;
    let pdf = Input::open(input, None)?;
    let doc = match edit::open(&pdf, None) {
        Ok(doc) if !doc.source(0).trailer.encrypted => doc,
        Err(e) if e.code != "encrypted" => return Err(e),
        _ => {
            return Err(Fail::new("encrypted", 5, "signing requires an unencrypted PDF")
                .file(input)
                .hint("use `decrypt` to make a separate copy, then sign that copy"));
        }
    };
    let pages = doc.page_count();
    let signatures = doc.signatures() + 1 + usize::from(long_term.as_ref().is_some_and(|lt| lt.archive));
    let appearance = a.appearance()?;
    let placement = if let Some(name) = &a.field {
        Placement::Field(name.clone())
    } else if let Some(rect) = &a.rect {
        let page = a.page.unwrap_or(1).checked_sub(1).ok_or_else(|| Fail::usage("page numbers start at 1"))?;
        Placement::New { page, rect: annotate::box_of(rect, "--box")? }
    } else {
        Placement::Invisible
    };
    let timestamp = a
        .timestamp
        .as_deref()
        .map(|url| TimestampServer::new(url, a.timestamp_root.as_deref()))
        .transpose()
        .map_err(|e| Fail::usage(format!("timestamp: {e}")))?;
    let options = Options {
        identity,
        pin: password,
        timestamp: timestamp.as_ref(),
        placement,
        appearance: appearance.as_ref(),
        reason: a.reason.as_deref().unwrap_or_default(),
        location: a.location.as_deref().unwrap_or_default(),
        contact: a.contact.as_deref().unwrap_or_default(),
        show_details: a.show_details || (a.rect.is_some() && appearance.is_none()),
        certify: a.certify,
        pkcs7: a.pkcs7,
        long_term: long_term.as_ref(),
    };
    let (field, bytes) = certificate::sign_copy(doc, Path::new(output), options).map_err(Fail::from)?;
    let mut report = WriteReport::new("sign", vec![input.into()], false);
    report.outputs.push(Written {
        path: output.into(),
        bytes,
        pages,
        signatures: Some(signatures),
        mode: Some("incremental".into()),
        reason: Some("certificate signature".into()),
        source_pages: None,
    });
    report.details = serde_json::json!({"field": field, "fingerprint": identity.fingerprint, "profile": profile, "doc_mdp": a.certify});
    write::report(report, g.json)
}
