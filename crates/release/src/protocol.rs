//! The client rules of the Anomaly release protocol (`anomalyco/release`, `docs/protocol.md`,
//! schema 1) as pure functions: lenient manifest parsing and the update decision. Hex's
//! (`anomalyco/hex` `src/updater/protocol.rs`), unchanged but for its tests' paths. Versions are
//! never compared: the channel's current release is the build to run. `tests/release-protocol`
//! holds the service's shared test vectors (Hex's copy at 35047c8), which these must reproduce.

use serde_json::Value;

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// Parses a release manifest sequence stamp (`1..=MAX_SAFE_INTEGER`) used to seed a fresh
/// install's initial home-channel rollback floor (T07-001).
pub fn parse_sequence(text: &str) -> Option<u64> {
    text.trim()
        .parse::<u64>()
        .ok()
        .filter(|n| (1..=MAX_SAFE_INTEGER).contains(n))
}

/// A version is display text: never ordered, only shown and tested for
/// equality. It also names the version directory an update is staged into,
/// so it must be a safe file name: 1–128 ASCII letters, digits, `.`, `-`,
/// `+`, or `_`, not starting with a dot.
pub fn is_version_name(text: &str) -> bool {
    (1..=128).contains(&text.len())
        && !text.starts_with('.')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+' | b'_'))
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Target {
    /// Relative to the manifest URL.
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Distribution {
    kind: String,
    version: Option<String>,
    command: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes_url: Option<String>,
    rollout_percent: u64,
    /// Install without waiting for the rollout.
    pub required: bool,
    pub targets: Vec<(String, Target)>,
    distributions: Vec<Distribution>,
    /// Versions the service has withdrawn: never installed, whatever a target names.
    revoked_versions: Vec<String>,
}

impl Release {
    pub fn target(&self, name: &str) -> Option<&Target> {
        self.targets
            .iter()
            .find(|(target, _)| target == name)
            .map(|(_, target)| target)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    app: String,
    artifact: String,
    channel: String,
    /// The manifest's own ordering; the release service never reuses one.
    sequence: u64,
    pub release: Release,
}

impl Manifest {
    /// The manifest's own ordering, which the client compares with the floor it has taken.
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

const MAX_TARGETS: usize = 64;
/// Withdrawals accumulate for the life of a channel; this is only a bound on one manifest.
const MAX_REVOKED: usize = 1024;

pub fn is_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=32).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_target_name(text: &str) -> bool {
    let mut parts = text.split('-');
    let first = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    !first.is_empty()
        && first
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && rest.len() <= 3
        && rest.iter().all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        })
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn text(value: &Value, max: usize) -> Option<&str> {
    value.as_str().filter(|text| text.chars().count() <= max)
}

fn version(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| is_version_name(text))
        .map(str::to_owned)
}

fn integer(value: &Value, min: u64, max: u64) -> Option<u64> {
    let number = value.as_u64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0 && *number >= 0.0)
            .map(|number| number as u64)
    })?;
    (min..=max).contains(&number).then_some(number)
}

fn https_url(value: &Value) -> Option<String> {
    let url = text(value, 2048)?;
    let rest = url.strip_prefix("https://")?;
    (!rest.is_empty() && !url.chars().any(char::is_whitespace)).then(|| url.to_owned())
}

fn distribution(value: &Value) -> Option<Distribution> {
    let raw = value.as_object()?;
    let kind = text(raw.get("kind")?, 2048).filter(|kind| is_name(kind))?;
    if kind == "direct" {
        return Some(Distribution {
            kind: kind.into(),
            version: None,
            command: None,
        });
    }
    let version = match raw.get("version") {
        None => None,
        Some(value) => Some(self::version(value)?),
    };
    let command = match raw.get("command") {
        None => None,
        Some(value) => Some(
            text(value, 512)
                .filter(|command| !command.is_empty() && !command.chars().any(char::is_control))?
                .to_owned(),
        ),
    };
    for field in [
        "package",
        "formula",
        "cask",
        "id",
        "bucket",
        "attribute",
        "repository",
    ] {
        if let Some(value) = raw.get(field) {
            text(value, 256).filter(|value| {
                !value.is_empty()
                    && !value
                        .chars()
                        .any(|character| character.is_control() || character.is_whitespace())
            })?;
        }
    }
    Some(Distribution {
        kind: kind.into(),
        version,
        command,
    })
}

/// Parses leniently, as clients must: unknown fields are ignored, and any
/// invalid known field rejects the whole manifest.
pub fn parse_manifest(source: &str) -> Option<Manifest> {
    let raw: Value = serde_json::from_str(source).ok()?;
    let raw = raw.as_object()?;
    if raw.get("schema")? != &Value::from(1) {
        return None;
    }
    let release = raw.get("release")?.as_object()?;
    let mut targets = Vec::new();
    for (name, item) in release.get("targets")?.as_object()? {
        let item = item.as_object()?;
        targets.push((
            name.clone(),
            Target {
                url: text(item.get("url")?, 2048)?.to_owned(),
                size: integer(item.get("size")?, 0, MAX_SAFE_INTEGER)?,
                sha256: text(item.get("sha256")?, 2048)
                    .filter(|sha| is_sha256(sha))?
                    .to_owned(),
            },
        ));
    }
    // Versions the service has withdrawn; absent (an older manifest) means none, and an entry
    // that isn't a version name makes the whole manifest malformed, as any invalid field does.
    let revoked_versions = match release.get("revoked_versions") {
        None => Vec::new(),
        Some(value) => {
            let list = value.as_array()?;
            (list.len() <= MAX_REVOKED).then_some(())?;
            list.iter().map(version).collect::<Option<_>>()?
        }
    };
    let parsed = Release {
        version: version(release.get("version")?)?,
        rollout_percent: integer(release.get("rollout_percent")?, 0, 100)?,
        required: match release.get("required") {
            None => false,
            Some(value) => value.as_bool()?,
        },
        targets,
        distributions: release
            .get("distributions")?
            .as_array()?
            .iter()
            .map(distribution)
            .collect::<Option<_>>()?,
        revoked_versions,
        notes_url: match release.get("notes_url") {
            None => None,
            Some(value) => Some(https_url(value)?),
        },
    };
    check_release(&parsed)?;
    let name = |key: &str| {
        raw.get(key)
            .and_then(|value| text(value, 2048))
            .filter(|name| is_name(name))
            .map(str::to_owned)
    };
    let sequence = integer(raw.get("sequence")?, 1, MAX_SAFE_INTEGER)?;
    text(raw.get("published_at")?, 2048)?;
    let manifest = Manifest {
        app: name("app")?,
        artifact: name("artifact")?,
        channel: name("channel")?,
        sequence,
        release: parsed,
    };
    Some(manifest)
}

fn check_release(release: &Release) -> Option<()> {
    let mut kinds = std::collections::HashSet::new();
    if !release
        .distributions
        .iter()
        .all(|item| kinds.insert(&item.kind))
    {
        return None;
    }
    (release.targets.len() <= MAX_TARGETS
        && release.targets.iter().all(|(name, _)| is_target_name(name)))
    .then_some(())
}

/// What this install is, as the protocol's client rules see it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Install {
    /// The running version, as text: compared only for equality, and only
    /// when `sha256` is unknown.
    pub version: String,
    /// This build's target, e.g. `macos-arm64`.
    pub target: String,
    /// `direct` only with our receipt; otherwise the package manager or `unknown`.
    pub distribution: String,
    /// 0–99, drawn once per install and never sent anywhere.
    pub rollout_bucket: u64,
    /// The SHA-256 of the target file this build was installed from, when
    /// known; it identifies the running build.
    pub sha256: Option<String>,
    /// The channel this build was published on; when it differs from the
    /// channel checked, the user chose another channel.
    pub channel: Option<String>,
    /// The highest manifest `sequence` this install has taken (staged or
    /// applied), when known: the floor a manifest's own sequence may not go
    /// under.
    pub highest_sequence: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Update,
    Required,
    /// The user chose another channel; act only once they confirm.
    Switch,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Decision {
    Reject {
        reason: &'static str,
    },
    None {
        reason: &'static str,
    },
    Install {
        reason: Reason,
        version: String,
        target: Target,
    },
    Notify {
        reason: Reason,
        version: String,
        distribution: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        notes_url: Option<String>,
    },
}

/// The protocol's client rules; the first that applies wins. Versions are
/// never ordered: the install follows whatever release is current.
pub fn decide(
    app: &str,
    artifact: &str,
    channel: &str,
    manifest: &str,
    install: &Install,
) -> Decision {
    let Some(manifest) = parse_manifest(manifest) else {
        return Decision::Reject {
            reason: "malformed",
        };
    };
    if manifest.app != app {
        return Decision::Reject {
            reason: "wrong_app",
        };
    }
    if manifest.artifact != artifact {
        return Decision::Reject {
            reason: "wrong_artifact",
        };
    }
    if manifest.channel != channel {
        return Decision::Reject {
            reason: "wrong_channel",
        };
    }
    let release = manifest.release;
    let mut candidate = release.version.clone();
    let mut target = None;
    let mut distribution = None;
    if install.distribution == "direct" {
        let Some(found) = release.target(&install.target) else {
            return Decision::None {
                reason: "no_target",
            };
        };
        target = Some(found.clone());
    } else if install.distribution != "unknown" {
        let Some(found) = release
            .distributions
            .iter()
            .find(|item| item.kind == install.distribution)
        else {
            return Decision::None {
                reason: "distribution_unlisted",
            };
        };
        let Some(version) = &found.version else {
            return Decision::None {
                reason: "distribution_pending",
            };
        };
        candidate = version.clone();
        distribution = Some(found.clone());
    }
    // A withdrawn version is refused before anything else looks at it: never install one, whether
    // the release names it directly or through a package manager's version.
    if release.revoked_versions.iter().any(|revoked| revoked == &candidate) {
        return Decision::None {
            reason: "revoked",
        };
    }
    let running = match (&target, &install.sha256) {
        (Some(target), Some(sha256)) => *sha256 == target.sha256,
        _ => candidate == install.version,
    };
    if running {
        return Decision::None {
            reason: "up_to_date",
        };
    }
    // The manifest isn't signed and versions aren't ordered; the highest sequence this install
    // has taken is the floor. A lower sequence is a rollback and is never installed, whatever its
    // signature. The running build is answered first, so the service can pull a bad release by
    // restoring it (which lets the staged update be dropped) without reading as a rollback.
    // T07-001: callers seed `highest_sequence` on the build's home channel from the build-time
    // `READER_RELEASE_SEQUENCE` stamp (and persisted channel floors) so a fresh install does not
    // start floor-less and accept a replayed older manifest.
    if install.highest_sequence.is_some_and(|floor| manifest.sequence < floor) {
        return Decision::None {
            reason: "rollback",
        };
    }
    let act = |reason| match &target {
        Some(target) => Decision::Install {
            reason,
            version: candidate.clone(),
            target: target.clone(),
        },
        None => Decision::Notify {
            reason,
            version: candidate.clone(),
            distribution: install.distribution.clone(),
            command: distribution.as_ref().and_then(|item| item.command.clone()),
            notes_url: release.notes_url.clone(),
        },
    };
    if install
        .channel
        .as_deref()
        .is_some_and(|built| built != channel)
    {
        return act(Reason::Switch);
    }
    if release.required {
        return act(Reason::Required);
    }
    if install.rollout_bucket < release.rollout_percent {
        act(Reason::Update)
    } else {
        Decision::None {
            reason: "rollout_deferred",
        }
    }
}

/// Resolves a target URL against the manifest URL (RFC 3986 for the
/// absolute-path and relative references the service writes). Only HTTPS
/// results on the manifest's own host and a normalized path are accepted, so
/// a manifest can never send a download elsewhere.
pub fn resolve_url(manifest_url: &str, reference: &str) -> Option<String> {
    let rest = manifest_url.strip_prefix("https://")?;
    let host = rest.split_once('/').map_or(rest, |(host, _)| host);
    if reference.contains("://") {
        let path = reference.strip_prefix(&format!("https://{host}/"))?;
        return resolve_url(manifest_url, &format!("/{path}"));
    }
    if reference.starts_with("//")
        || reference.contains(['?', '#', '\\'])
        || reference
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return None;
    }
    let path = rest.split_once('/').map_or("", |(_, path)| path);
    let (mut segments, relative): (Vec<&str>, &str) = match reference.strip_prefix('/') {
        Some(absolute) => (Vec::new(), absolute),
        None => {
            let mut base: Vec<&str> = path.split('/').collect();
            base.pop();
            (base, reference)
        }
    };
    for segment in relative.split('/') {
        match segment {
            "." => {}
            ".." => {
                segments.pop()?;
            }
            segment => segments.push(segment),
        }
    }
    Some(format!("https://{host}/{}", segments.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECISIONS: &str = include_str!("../tests/release-protocol/decisions.json");
    const MANIFESTS: &str = include_str!("../tests/release-protocol/manifests.json");
    const SEMVER: &str = include_str!("../tests/release-protocol/semver.json");

    #[test]
    fn versions_are_safe_names() {
        let vectors: Value = serde_json::from_str(SEMVER).unwrap();
        for valid in vectors["valid"].as_array().unwrap() {
            assert!(is_version_name(valid.as_str().unwrap()), "{valid}");
        }
        assert!(is_version_name(env!("CARGO_PKG_VERSION")));
        for unsafe_name in ["", ".", "..", ".hidden", "a/b", "a b", "a\\b", "2.4.0\n"] {
            assert!(!is_version_name(unsafe_name), "{unsafe_name:?}");
        }
    }

    #[test]
    fn decisions_follow_the_shared_vectors() {
        let decisions: Value = serde_json::from_str(DECISIONS).unwrap();
        let manifests: Value = serde_json::from_str(MANIFESTS).unwrap();
        let cases = decisions["cases"].as_array().unwrap();
        assert!(cases.len() >= 20);
        for case in cases {
            let input = &case["input"];
            let manifest = manifests["manifests"][input["manifest"].as_str().unwrap()]["manifest"]
                .as_str()
                .unwrap();
            let install = Install {
                version: input["install"]["version"].as_str().unwrap().into(),
                target: input["install"]["target"].as_str().unwrap().into(),
                distribution: input["install"]["distribution"].as_str().unwrap().into(),
                rollout_bucket: input["install"]["rollout_bucket"].as_u64().unwrap(),
                sha256: input["install"]["sha256"].as_str().map(str::to_owned),
                channel: input["install"]["channel"].as_str().map(str::to_owned),
                highest_sequence: input["install"]["highest_sequence"].as_u64(),
            };
            let decision = decide(
                input["app"].as_str().unwrap(),
                input["artifact"].as_str().unwrap(),
                input["channel"].as_str().unwrap(),
                manifest,
                &install,
            );
            assert_eq!(
                serde_json::to_value(&decision).unwrap(),
                case["expect"],
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn identity_mismatches_are_rejected() {
        let manifests: Value = serde_json::from_str(MANIFESTS).unwrap();
        let manifest = manifests["manifests"]["base"]["manifest"].as_str().unwrap();
        let install = Install {
            version: "2.3.8".into(),
            target: "macos-arm64".into(),
            distribution: "direct".into(),
            rollout_bucket: 0,
            sha256: None,
            channel: None,
            highest_sequence: None,
        };
        for (app, artifact, reason) in [
            ("hex", "desktop", "wrong_app"),
            ("example", "cli", "wrong_artifact"),
        ] {
            assert_eq!(
                decide(app, artifact, "stable", manifest, &install),
                Decision::Reject { reason }
            );
        }
    }

    #[test]
    fn target_urls_resolve_against_the_manifest() {
        let manifest = "https://anoma.ly/release/hex/desktop/stable.json";
        assert_eq!(
            resolve_url(manifest, "/release/hex/files/abc/Hex.zip").as_deref(),
            Some("https://anoma.ly/release/hex/files/abc/Hex.zip")
        );
        assert_eq!(
            resolve_url(
                "https://dev.anoma.ly/release/hex/desktop/dev.json",
                "/release/hex/files/abc/Hex.zip"
            )
            .as_deref(),
            Some("https://dev.anoma.ly/release/hex/files/abc/Hex.zip")
        );
        assert_eq!(
            resolve_url(manifest, "../files/abc/Hex.zip").as_deref(),
            Some("https://anoma.ly/release/hex/files/abc/Hex.zip")
        );
        assert_eq!(
            resolve_url(manifest, "files/abc/Hex.zip").as_deref(),
            Some("https://anoma.ly/release/hex/desktop/files/abc/Hex.zip")
        );
        assert_eq!(
            resolve_url(manifest, "https://anoma.ly/release/hex/files/abc/Hex.zip").as_deref(),
            Some("https://anoma.ly/release/hex/files/abc/Hex.zip")
        );
        for elsewhere in [
            "https://example.com/a",
            "https://anoma.ly.example.com/a",
            "https://anoma.ly@example.com/a",
            "https://anoma.ly/../x",
        ] {
            assert_eq!(resolve_url(manifest, elsewhere), None, "{elsewhere}");
        }
        for refused in [
            "http://example.com/a",
            "//example.com/a",
            "/../x",
            "../../../../../x",
            "a b",
            "a?b",
        ] {
            assert_eq!(resolve_url(manifest, refused), None, "{refused}");
        }
    }

    #[test]
    fn t07_001_build_sequence_floor_rejects_replayed_older_manifest() {
        assert_eq!(parse_sequence("0"), None);
        assert_eq!(parse_sequence(""), None);
        assert_eq!(parse_sequence("not-a-number"), None);
        assert_eq!(parse_sequence("9007199254740992"), None);
        assert_eq!(parse_sequence(" 11 "), Some(11));

        // Replayed older manifest (sequence 10, version 2.4.0) against a fresh install born at
        // sequence 11 (version 2.4.1): must decide rollback rather than install.
        let manifests: Value = serde_json::from_str(MANIFESTS).unwrap();
        let replayed = manifests["manifests"]["base"]["manifest"].as_str().unwrap();
        let install = Install {
            version: "2.4.1".into(),
            target: "macos-arm64".into(),
            distribution: "direct".into(),
            rollout_bucket: 0,
            sha256: None,
            channel: Some("stable".into()),
            highest_sequence: parse_sequence("11"),
        };
        assert_eq!(
            decide("example", "desktop", "stable", replayed, &install),
            Decision::None { reason: "rollback" }
        );
    }
}
