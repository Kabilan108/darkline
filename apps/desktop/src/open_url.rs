//! Opening a link to the web or to an e-mail address with the system's handler: NSWorkspace on
//! macOS, the desktop portal's OpenURI on Linux (`xdg-open` where there's no portal), the shell's
//! `ShellExecuteW` on Windows. Only `http`, `https` and `mailto`: never `file:`,
//! `javascript:` or anything else. Scripted runs only say what they would open.
//!
//! What may open and how a link is named is shared with the phones through `reader_core::url`
//! (one allowlist and one punycode host for every app); this module adds the system's opener.

pub use reader_core::url::{allowed, display, display_full, display_host};

fn dry() -> bool {
    std::env::args_os().any(|a| matches!(a.to_str(), Some("--script" | "--window-script" | "--snap")))
}

/// Open `uri` (one [`allowed`] says yes to) with the system's handler.
pub fn open(uri: &str, trace: bool) {
    if !allowed(uri) {
        return;
    }
    if dry() {
        eprintln!("trace: link would open {uri}");
        return;
    }
    if trace {
        eprintln!("trace: link opens {uri}");
    }
    if let Err(e) = system(uri) {
        tracing::warn!("couldn't open {uri}: {e}");
    }
}

#[cfg(target_os = "macos")]
fn system(uri: &str) -> Result<(), String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    let url = NSURL::URLWithString(&NSString::from_str(uri)).ok_or("not a URL")?;
    if NSWorkspace::sharedWorkspace().openURL(&url) { Ok(()) } else { Err("no application opens it".into()) }
}

#[cfg(target_os = "linux")]
fn system(uri: &str) -> Result<(), String> {
    let uri = uri.to_string();
    // Off the UI thread: the portal asks which application to use the first time.
    std::thread::spawn(move || {
        if let Err(e) = portal(&uri) {
            tracing::info!("no OpenURI portal ({e}); xdg-open instead");
            let _ = std::process::Command::new("xdg-open").arg(&uri).spawn().and_then(|mut c| c.wait());
        }
    });
    Ok(())
}

#[cfg(target_os = "linux")]
fn portal(uri: &str) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::session()?;
    let options: std::collections::HashMap<&str, zbus::zvariant::Value> = std::collections::HashMap::new();
    conn.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.OpenURI"), "OpenURI", &("", uri, options))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn system(uri: &str) -> Result<(), String> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    let uri = uri.to_string();
    let title = HSTRING::from(uri.as_str());
    // Off the UI thread: the shell loads the handler (a browser starting from cold takes seconds).
    std::thread::spawn(move || {
        // SAFETY: COM for this thread, as ShellExecute asks, released before the thread ends; the
        // strings outlive the call.
        #[allow(unsafe_code)]
        let opened = unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
            let opened = ShellExecuteW(None, w!("open"), &title, None, None, SW_SHOWNORMAL);
            if com {
                CoUninitialize();
            }
            opened
        };
        // ShellExecute's success is a value over 32.
        if opened.0 as isize <= 32 {
            tracing::warn!("couldn't open {uri}: ShellExecuteW returned {}", opened.0 as isize);
        }
    });
    Ok(())
}

/// The browser: a new tab (from the click that asked, as browsers require).
#[cfg(target_arch = "wasm32")]
fn system(uri: &str) -> Result<(), String> {
    rune::web::open_url(uri).map_err(|e| format!("{e:?}"))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows", target_arch = "wasm32")))]
fn system(_uri: &str) -> Result<(), String> {
    Err("opening links isn't supported here yet".into())
}

#[cfg(test)]
mod tests {
    use super::{allowed, display_host};

    fn only_web_and_mail_links_open() {
        for ok in ["https://github.com/tensorflow/tensor2tensor", "http://arxiv.org/abs/1607.06450", "mailto:someone@example.org", "HTTPS://EXAMPLE.ORG"] {
            assert!(allowed(ok), "{ok}");
        }
        // A raw '\' ends the host for a browser (WHATWG reads it as '/'): a URI carrying one can
        // open a host the pill never showed, so it isn't opened; the writer's %5C form still is.
        for no in ["file:///etc/passwd", "javascript:alert(1)", "smb://server/share", "https://", "mailto:", "https://example.org/a b", "https://exa\u{0}mple.org", "-https://example.org", "data:text/html,hi", "launch:app", "https://attacker.example\\@bank.example/", "http://a.example\\b"] {
            assert!(!allowed(no), "{no}");
        }
        assert!(allowed("https://example.com/%5C"));
    }

    /// The security audit's L-1: format characters (bidi overrides, zero-width) reorder or hide
    /// what's shown; a mail link that attaches a file.
    fn spoofing_characters_and_attachments_are_refused() {
        for no in ["https://evil.example/\u{202E}fdp.exe", "https://exa\u{200B}mple.org", "https://example.org/\u{2066}x", "https://example.org/\u{FEFF}", "mailto:a@example.org?attach=/etc/passwd", "mailto:a@example.org?subject=x&Attach=~/.ssh/id_rsa"] {
            assert!(!allowed(no), "{no:?}");
        }
        assert!(allowed("mailto:a@example.org?subject=Hello&body=Hi"));
        assert!(!allowed("mailto:a@example.org?%61ttach=/etc/passwd"));
    }

    /// A media consent dialog names the host in full: punycode, port kept when it isn't the
    /// scheme's, and nothing that could pass for a host while the real one hides behind it.
    fn media_dialog_names_the_whole_host() {
        assert_eq!(display_host("https://example.org/clip.mp4").as_deref(), Some("example.org"));
        assert_eq!(display_host("HTTPS://Example.ORG:8443/a").as_deref(), Some("example.org:8443"));
        assert_eq!(display_host("http://example.org:80/a").as_deref(), Some("example.org"));
        assert_eq!(display_host("https://example.org:443").as_deref(), Some("example.org"));
        assert_eq!(display_host("https://b\u{00fc}cher.example/a").as_deref(), Some("xn--bcher-kva.example"));
        assert_eq!(display_host("http://[2001:db8::1]:8080/a").as_deref(), Some("[2001:db8::1]:8080"));
        assert_eq!(display_host("http://127.0.0.1:9000").as_deref(), Some("127.0.0.1:9000"));
        for no in [
            "mailto:a@example.org",
            "file:///etc/passwd",
            "data:video/mp4;base64,AAAA",
            "clip.mp4",
            "https://",
            "https://user:secret@example.org/a",
            "https://user@example.org/a",
            "https://example.org:/a",
            "https://example.org:port/a",
            "https://example.org:70000/a",
            "https://exa\u{0}mple.org",
            "https://evil.example/\u{202E}fdp.exe",
            "https://exa\u{200B}mple.org",
            "https://exa mple.org",
            "https://[zz]/a",
            "https://example..org/a",
        ] {
            assert_eq!(display_host(no), None, "{no:?}");
        }
    }

    /// T05-F02: the dialog's host is the resolver's form, never a Cyrillic or accented look-alike.
    fn dialogs_name_the_resolver_s_host() {
        use reader_core::url::display_host_of;
        assert_eq!(display_host_of("https://\u{0430}pple.com/"), "xn--pple-43d.com");
        assert_eq!(display_host_of("https://b\u{00fc}cher.example/a"), "xn--bcher-kva.example");
        assert_eq!(display_host_of("https://EXAMPLE.org:8443/a"), "example.org:8443");
        assert_eq!(display_host_of("mailto:user@b\u{00fc}cher.example?subject=x"), "user@xn--bcher-kva.example");
    }

    /// L-1 (security audit): only web and mail links open; format characters and mail links that attach files are refused.
    #[test]
    fn links_never_spoof_or_attach() {
        let cases: &[(&str, fn())] = &[
            ("only_web_and_mail_links_open", only_web_and_mail_links_open),
            ("spoofing_characters_and_attachments_are_refused", spoofing_characters_and_attachments_are_refused),
            ("media_dialog_names_the_whole_host", media_dialog_names_the_whole_host),
            ("dialogs_name_the_resolver_s_host", dialogs_name_the_resolver_s_host),
        ];
        for (name, case) in cases {
            eprintln!("case: {name}");
            case();
        }
    }
}
