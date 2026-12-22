//! The client side of Anomaly's release service (https://anoma.ly/release), shared by the desktop
//! app's updater (`apps/desktop/src/updater`) and the CLI's `update`: the protocol's client rules
//! (`protocol`), HTTPS through the system's curl (`transport`), the release key's signature over a
//! release's SHA256SUMS (`sums`), and replacing an installed CLI with a verified release (`cli`).
//! No UI and no HTTP or TLS stack of its own.

pub mod cli;
pub mod protocol;
pub mod sums;
pub mod tar;
pub mod transport;

/// The release service.
pub const ORIGIN: &str = "https://anoma.ly/release";

/// The manifest of `app`'s `artifact` on `channel`: `<origin>/<app>/<artifact>/<channel>.json`.
/// `origin` points at another service (HTTPS only, else ignored), for tests against a fixture.
pub fn manifest_url(origin: Option<&str>, app: &str, artifact: &str, channel: &str) -> String {
    let origin = origin.filter(|o| o.starts_with("https://")).unwrap_or(ORIGIN);
    format!("{}/{app}/{artifact}/{channel}.json", origin.trim_end_matches('/'))
}
