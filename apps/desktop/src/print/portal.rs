//! Linux: the XDG desktop portal's Print interface (GNOME's or KDE's dialog, and the Flatpak
//! route). `PreparePrint` shows the dialog, parented to the window; we write the job with what it
//! chose (the pages, the scale, each page laid out on the paper, so CUPS has nothing to scale
//! again); `Print` gets a pipe the job is written into as it is made. We always write the job,
//! even for every page: CUPS's pdftopdf takes time and memory in proportion to the whole file it
//! gets, so the original would cost more than our job. CUPS applies copies, collation, odd or
//! even, page order, pages per sheet, two-sided, colour and the tray; we don't, so nothing is
//! applied twice. The portal takes no options of ours: comments and markups print, Print as
//! image is off.

use super::{Event, Events, Failure, Job, PrintPath};
use reader_ops::print::{PrintOptions, Scale, Sheet};
use std::collections::HashMap;
use std::sync::Mutex;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.Print";

type Vars = HashMap<String, OwnedValue>;

/// The dialog's last settings and page setup: offered again, so it keeps the printer and paper.
static LAST: Mutex<Option<(Vars, Vars)>> = Mutex::new(None);

pub struct Portal;

impl PrintPath for Portal {
    fn print(&self, job: Job, window: Option<&rune::WindowHandle>, events: Events) {
        let parent = window.map(super::parent::window).unwrap_or_default();
        super::trace(&format!("print portal parent {parent:?}"));
        let _ = std::thread::Builder::new().name("print-portal".into()).spawn(move || {
            let path = job.path.clone();
            let e = match run(job, &parent) {
                Ok(()) => Event::Done,
                Err(Fail::Cancelled) => Event::Done,
                Err(Fail::Unavailable(why)) => Event::NoDialog(Failure::new(reader_i18n::t::print_no_portal(), why, &path)),
                Err(Fail::Other(e)) => Event::Failed(Failure::new(reader_i18n::t::print_failed(), e, &path)),
            };
            super::parent::release();
            events.send(e);
        });
    }
}

enum Fail {
    Cancelled,
    Unavailable(String),
    Other(String),
}

impl From<zbus::Error> for Fail {
    fn from(e: zbus::Error) -> Self {
        match &e {
            zbus::Error::MethodError(name, ..) if name.as_str().contains("UnknownMethod") || name.as_str().contains("ServiceUnknown") || name.as_str().contains("UnknownInterface") => {
                Fail::Unavailable(reader_log::chain(&e))
            }
            zbus::Error::InputOutput(_) | zbus::Error::Address(_) => Fail::Unavailable(reader_log::chain(&e)),
            _ => Fail::Other(reader_log::chain(&e)),
        }
    }
}

fn token() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    format!("reader_print_{}_{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

/// Call `method` and wait for its request's `Response` (subscribed before the call, as the
/// portal documents, so it can't be missed).
fn request<B: serde::Serialize + zbus::zvariant::DynamicType>(conn: &Connection, method: &str, body: &B, token: &str) -> Result<Vars, Fail> {
    let sender = conn.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let path = format!("{PATH}/request/{sender}/{token}");
    let req = Proxy::new(conn, DEST, path, "org.freedesktop.portal.Request")?;
    let mut answers = req.receive_signal("Response")?;
    let portal = Proxy::new(conn, DEST, PATH, IFACE)?;
    let _: OwnedObjectPath = portal.call(method, body)?;
    let msg = answers.next().ok_or_else(|| Fail::Other("the portal didn't answer".into()))?;
    let (code, results): (u32, Vars) = msg.body().deserialize().map_err(|e| Fail::Other(reader_log::chain(&e)))?;
    match code {
        0 => Ok(results),
        1 => Err(Fail::Cancelled),
        _ => Err(Fail::Other("the print dialog failed".into())),
    }
}

fn vars(v: Option<&OwnedValue>) -> Vars {
    v.and_then(|v| v.try_clone().ok()).and_then(|v| Vars::try_from(v).ok()).unwrap_or_default()
}

fn text(m: &Vars, k: &str) -> Option<String> {
    m.get(k).and_then(|v| v.try_clone().ok()).and_then(|v| String::try_from(v).ok())
}

fn number(m: &Vars, k: &str) -> Option<f64> {
    let v = m.get(k)?;
    f64::try_from(&**v).ok().or_else(|| String::try_from(v.try_clone().ok()?).ok()?.trim().parse().ok())
}

fn run(job: Job, parent: &str) -> Result<(), Fail> {
    let conn = Connection::session().map_err(|e| Fail::Unavailable(reader_log::chain(&e)))?;
    let (mut settings, mut setup) = LAST.lock().unwrap().clone().unwrap_or_default();
    // GTK reads the page setup; other portals also read the print setting.
    // Replace both even on the first job, before the dialog gets the final say.
    let orientation = if job.layout.landscape { "landscape" } else { "portrait" };
    for (map, key) in [(&mut setup, "Orientation"), (&mut settings, "orientation")] {
        map.insert(key.into(), OwnedValue::from(zbus::zvariant::Str::from(orientation)));
    }
    // Two pages selected or more (`print::source`): the dialog starts on Selection; else on what
    // it had, unless that was a selection there's no longer.
    match (job.selected.is_empty(), text(&settings, "print-pages").as_deref()) {
        (false, _) => {
            if let Ok(v) = OwnedValue::try_from(Value::from("selection")) {
                settings.insert("print-pages".into(), v);
            }
        }
        (true, Some("selection")) => {
            settings.remove("print-pages");
        }
        _ => {}
    }
    let t = token();
    let mut o: HashMap<&str, Value> = HashMap::new();
    o.insert("handle_token", Value::from(t.as_str()));
    o.insert("modal", Value::from(true));
    o.insert("has_current_page", Value::from(true));
    o.insert("has_selected_pages", Value::from(!job.selected.is_empty()));
    let r = request(&conn, "PreparePrint", &(parent, job.title.as_str(), &settings, &setup, o), &t)?;
    let (settings, setup) = (vars(r.get("settings")), vars(r.get("page-setup")));
    let ptoken: u32 = r.get("token").and_then(|v| u32::try_from(&**v).ok()).ok_or_else(|| Fail::Other("the portal gave no token".into()))?;
    super::trace(&format!("print portal settings {settings:?} page setup {setup:?}"));
    *LAST.lock().unwrap() = Some((settings.try_clone_all(), setup.try_clone_all()));
    let options = options(&job, &settings, &setup);
    if let Some(s) = &options.sheet {
        super::trace(&format!("print job of {} pages on {:.2}x{:.2} pt, margins {:?}, scale {:?}", options.pages.len(), s.width, s.height, s.margins, s.scale));
    }
    // The job goes straight into a pipe the portal reads (it copies it into its own file and
    // prints that): no file of ours, and its copy overlaps our writing.
    let (reader, writer) = std::io::pipe().map_err(|e| Fail::Other(reader_log::chain(&e)))?;
    let doc = job.doc.clone();
    let writing = std::thread::Builder::new()
        .name("print-pipe".into())
        .spawn(move || {
            let t = rune::time::now();
            let mut w = std::io::BufWriter::with_capacity(1 << 20, writer);
            let r = reader_ops::print::print_to(&doc, &options, &mut w);
            let r = r.and_then(|r| std::io::Write::flush(&mut w).map(|_| r).map_err(|e| reader_core::Error::new(reader_core::ErrorKind::Io, reader_log::chain(&e))));
            if let Ok(r) = &r {
                super::trace(&format!("print job: {} pages, {} bytes into the portal's pipe in {:.1} ms", r.pages, r.bytes, t.elapsed().as_secs_f64() * 1000.0));
            }
            r.map(|_| ())
        })
        .map_err(|e| Fail::Other(reader_log::chain(&e)))?;
    let t = token();
    let mut o: HashMap<&str, Value> = HashMap::new();
    o.insert("handle_token", Value::from(t.as_str()));
    o.insert("modal", Value::from(true));
    o.insert("token", Value::from(ptoken));
    // Our end of the pipe closes once the call is made, so a portal that stops reading ends the
    // writer (a broken pipe) instead of leaving it waiting.
    let fd = Fd::from(std::os::fd::OwnedFd::from(reader));
    let sent = request(&conn, "Print", &(parent, job.title.as_str(), fd, o), &t);
    let written = writing.join().map_err(|_| Fail::Other("the job's writer stopped".into()))?;
    // A failed raster job closes the pipe before its first byte. Don't
    // replace the drawing failure with the portal's empty-file error.
    if !written.as_ref().is_err_and(|e| e.kind == reader_core::ErrorKind::IncompleteRender) {
        sent?;
    }
    written.map_err(|e| Fail::Other(super::print_error(e)))
}

trait CloneAll {
    fn try_clone_all(&self) -> Self;
}

impl CloneAll for Vars {
    fn try_clone_all(&self) -> Self {
        self.iter().filter_map(|(k, v)| Some((k.clone(), v.try_clone().ok()?))).collect()
    }
}

/// The job the dialog's choices make: which pages, and each on the chosen paper at the chosen
/// scale. CUPS does the rest.
fn options(job: &Job, settings: &Vars, setup: &Vars) -> PrintOptions {
    let n = job.doc.page_count();
    let pages = match text(settings, "print-pages").as_deref() {
        Some("current") => vec![job.current.min(n.saturating_sub(1))],
        Some("selection") if !job.selected.is_empty() => job.selected.clone(),
        Some("ranges") => text(settings, "page-ranges").map(|r| ranges(&r, n)).filter(|p| !p.is_empty()).unwrap_or_else(|| (0..n).collect()),
        _ => (0..n).collect(),
    };
    PrintOptions { pages, markups: true, sheet: Some(paper(job.layout, settings, setup)), as_image: None, drawn_by_us: false }
}

fn paper(layout: super::Layout, settings: &Vars, setup: &Vars) -> Sheet {
    let mm = |k: &str| number(setup, k).map(|v| v * 72.0 / 25.4);
    let (w, h) = match (mm("Width"), mm("Height")) {
        (Some(w), Some(h)) if w > 1.0 && h > 1.0 => (w, h),
        _ => Sheet::paper("a4").unwrap_or((595.0, 842.0)),
    };
    let orientation = text(setup, "Orientation").or_else(|| text(settings, "orientation"));
    let landscape = orientation.as_deref().map_or(layout.landscape, |o| o.contains("landscape"));
    let (w, h) = if landscape { (w.max(h), w.min(h)) } else { (w.min(h), w.max(h)) };
    let mut sheet = layout.sheet(Sheet::new(w, h), orientation.is_some());
    let m = [mm("MarginLeft"), mm("MarginTop"), mm("MarginRight"), mm("MarginBottom")].map(|v| v.unwrap_or(0.0));
    // GTK stores margins on the unrotated paper (see GtkPrintContext's
    // translate_into_margin). In landscape the bottom edge becomes the left.
    let reverse = orientation.as_deref().is_some_and(|o| o.starts_with("reverse"));
    sheet.margins = match (landscape, reverse) {
        (false, false) => m,
        (true, false) => [m[3], m[0], m[1], m[2]],
        (false, true) => [m[2], m[3], m[0], m[1]],
        (true, true) => [m[1], m[2], m[3], m[0]],
    };
    // Neither reverse orientation is suggested by us.
    sheet.auto_rotate &= !reverse;
    let scale = number(settings, "scale").unwrap_or(100.0);
    // The dialog's Scale, with shrink-oversized when it is left at 100%.
    if (scale - 100.0).abs() >= 0.01 {
        sheet.scale = Scale::Percent(scale);
    }
    sheet
}

/// GTK's `page-ranges` setting: 0-based `a-b` and `c`, comma-separated.
fn ranges(spec: &str, n: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for part in spec.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim().parse::<usize>().ok(), b.trim().parse::<usize>().ok().or(Some(n.saturating_sub(1)))),
            None => (part.parse().ok(), part.parse().ok()),
        };
        if let (Some(a), Some(b)) = (a, b) {
            out.extend((a..=b.min(n.saturating_sub(1))).filter(|p| *p < n));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_page_setup_wins_and_turns_the_unprintable_edges() {
        let layout = super::super::Orientation::Auto.layout(&[reader_core::Size::new(400., 500.)], &[]);
        let settings = Vars::from([("orientation".into(), OwnedValue::from(zbus::zvariant::Str::from("portrait")))]);
        let mut setup = Vars::new();
        for (key, mm) in [("Width", 210.), ("Height", 297.), ("MarginLeft", 2.), ("MarginTop", 3.), ("MarginRight", 4.), ("MarginBottom", 5.)] {
            setup.insert(key.into(), OwnedValue::from(mm));
        }
        for (orientation, edges) in [("portrait", [2., 3., 4., 5.]), ("landscape", [5., 2., 3., 4.]), ("reverse-portrait", [4., 5., 2., 3.]), ("reverse-landscape", [3., 4., 5., 2.])] {
            setup.insert("Orientation".into(), OwnedValue::from(zbus::zvariant::Str::from(orientation)));
            let sheet = paper(layout, &settings, &setup);
            assert_eq!(sheet.width > sheet.height, orientation.contains("landscape"));
            assert_eq!(sheet.auto_rotate, orientation == "portrait");
            assert_eq!(sheet.margins.map(|v| (v * 25.4 / 72.).round()), edges);
        }
    }
}
