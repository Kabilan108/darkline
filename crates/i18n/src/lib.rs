//! The interface's words in every language the app ships, for the desktop app and the mobile
//! apps alike (no UI dependency). The CLI and the logs stay English: the CLI is a stable contract
//! for scripts and agents, and logs are read by us.
//!
//! The build compiles `locales/<tag>.ftl` (Fluent) into one text blob per language and the end
//! of each message in it. A message is a function in [`t`], checked at compile time; calling it
//! slices the current language's blob: nothing is parsed, hashed or allocated, and nothing runs
//! at launch. Switching language ([`Language::set`]) swaps one index, and the next lookup speaks
//! the new language. Messages with variables fill them into one `String`, as `format!` would.
//!
//! Also here: CLDR plural rules for these languages, the decimal separator and the clock
//! ([`decimal`], [`time`]), and the system's preferred languages ([`system_languages`]) matched
//! to the ones we have ([`pick`]).

mod plural;
mod system;

use core::fmt::{Display, Write as _};
pub use system::system_languages;

include!(concat!(env!("OUT_DIR"), "/strings.rs"));

/// One language's table and formats (generated in `LANGS`; English first).
struct Lang {
    /// Its place in `LANGS`, which `LOADED` shares (the browser's non-English tables).
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    index: usize,
    tag: &'static str,
    /// Its name in itself, compiled in: a picker lists every language before a blob is fetched.
    name: &'static str,
    rtl: bool,
    /// The compiled text, and where each slot (a message, or a plural form) ends in it; a slot
    /// starts where the previous one ends. English only in the browser (see `LOADED`).
    #[cfg(not(target_arch = "wasm32"))]
    text: &'static str,
    #[cfg(not(target_arch = "wasm32"))]
    ends: &'static [u32; SLOTS],
    rule: plural::Rule,
    decimal: char,
    clock: Clock,
}

/// The browser's non-English tables, installed once each from a blob beside `app_bg.wasm`
/// ([`install_locale`]): the text and its message ends. English's (index 0) is always compiled
/// in, so a lookup never waits for a download and a failed fetch falls back to English.
#[cfg(target_arch = "wasm32")]
static LOADED: [std::sync::OnceLock<(&'static str, &'static [u32])>; LANGS_LEN] =
    [const { std::sync::OnceLock::new() }; LANGS_LEN];

/// How the time of day reads (CLDR's short time).
enum Clock {
    /// `14:32`, `9:05` without `pad`, `14.32` in Indonesian.
    H24 { pad: bool, sep: char },
    /// `2:32 PM`, `오후 2:32` (the period `before`), `下午2:32` (without a `space`).
    H12 { am: &'static str, pm: &'static str, before: bool, space: bool },
}

/// A slot of a compiled table: `i` starts where slot `i - 1` ended.
#[inline]
fn slice(text: &'static str, ends: &'static [u32], i: usize) -> &'static str {
    let start = i.checked_sub(1).map_or(0, |j| ends[j] as usize);
    &text[start..ends[i] as usize]
}

impl Lang {
    #[inline]
    fn slot(&self, i: usize) -> &'static str {
        // The browser: English's table is in the module; the others are installed when their
        // blob arrives, and until then (or if it never does) English's words stand in.
        #[cfg(target_arch = "wasm32")]
        {
            if self.index != 0
                && let Some((text, ends)) = LOADED[self.index].get()
            {
                return slice(text, ends, i);
            }
            slice(TEXT_0, &ENDS_0, i)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            slice(self.text, self.ends, i)
        }
    }

    fn plural(&self, base: usize, n: u64) -> &'static str {
        // The browser, before this language's blob lands: English's "other" form. English's table
        // has no slot for this language's categories (Arabic's zero, Russian's few), and an empty
        // string would be worse than a plural that reads wrong for a moment.
        #[cfg(target_arch = "wasm32")]
        if self.index != 0 && LOADED[self.index].get().is_none() {
            return slice(TEXT_0, &ENDS_0, base + 5);
        }
        self.slot(base + self.rule.category(n))
    }
}

static CURRENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[inline]
fn current() -> usize {
    CURRENT.load(std::sync::atomic::Ordering::Relaxed)
}

#[inline]
fn lang() -> &'static Lang {
    &LANGS[current()]
}

/// A message's text in the current language (the functions in [`t`] call this). One call, not
/// inlined: the slice's bounds checks at each of the app's call sites came to 60 KB of code.
#[doc(hidden)]
#[inline(never)]
pub fn text(slot: usize) -> &'static str {
    lang().slot(slot)
}

/// The plural form for `n` of the message whose forms start at `base`.
#[doc(hidden)]
#[inline(never)]
pub fn plural(base: usize, n: u64) -> &'static str {
    lang().plural(base, n)
}

/// A template with its variables filled in, in the order [`t`]'s function takes them.
#[doc(hidden)]
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 8 * args.len());
    let mut rest = template;
    while let Some(i) = rest.bytes().position(|b| (0x10..0x20).contains(&b)) {
        out.push_str(&rest[..i]);
        if let Some(arg) = args.get(usize::from(rest.as_bytes()[i] - 0x10)) {
            let _ = write!(out, "{arg}");
        }
        rest = &rest[i + 1..];
    }
    out.push_str(rest);
    out
}

/// A message without variables, as a value (`msg::OPEN`): its words in the current language, or
/// its English, which doesn't change with the language (for ids made from it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Msg(u16);

impl Msg {
    /// No words: a menu's separator.
    pub const EMPTY: Msg = Msg(u16::MAX);

    #[inline]
    pub fn text(self) -> &'static str {
        if self == Msg::EMPTY { "" } else { text(self.0 as usize) }
    }

    pub fn english(self) -> &'static str {
        if self == Msg::EMPTY { "" } else { LANGS[0].slot(self.0 as usize) }
    }
}

/// A compiled table as the browser build fetches it, little-endian: the magic, `SLOTS`, the
/// text's length, each slot's end, then the UTF-8 text. One file per non-English language.
const LOCALE_MAGIC: &[u8; 4] = b"DLI1";

/// A language's compiled table as the binary locale blob the browser build fetches
/// (`locales/<tag>.bin`, written by `examples/web_locales.rs`).
#[cfg(not(target_arch = "wasm32"))]
pub fn encode_locale(lang: Language) -> Vec<u8> {
    let l = &LANGS[lang.0 as usize];
    let text = l.text.as_bytes();
    let mut out = Vec::with_capacity(12 + 4 * SLOTS + text.len());
    out.extend_from_slice(LOCALE_MAGIC);
    out.extend_from_slice(&(SLOTS as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    for end in l.ends {
        out.extend_from_slice(&end.to_le_bytes());
    }
    out.extend_from_slice(text);
    out
}

/// One little-endian `u32` at `at`, or an error when `bytes` is shorter.
fn u32_at(bytes: &[u8], at: usize) -> Result<u32, &'static str> {
    let end = at.checked_add(4).ok_or("the locale blob's header is invalid")?;
    let word = bytes.get(at..end).and_then(|b| <[u8; 4]>::try_from(b).ok()).ok_or("the locale blob is truncated")?;
    Ok(u32::from_le_bytes(word))
}

/// A locale blob's text and slot ends, strictly validated: the magic, exactly this build's
/// `SLOTS`, exactly the length its header gives, UTF-8 text, ends that only go forward and that
/// fall on character boundaries. Never panics, whatever the bytes.
pub fn decode_locale(bytes: &[u8]) -> Result<(&str, Vec<u32>), &'static str> {
    if bytes.get(..4) != Some(LOCALE_MAGIC) {
        return Err("the locale blob's magic is not DLI1");
    }
    if u32_at(bytes, 4)? as usize != SLOTS {
        return Err("the locale blob has the wrong number of slots");
    }
    let text_len = u32_at(bytes, 8)? as usize;
    let header = 12usize.checked_add(4 * SLOTS).ok_or("the locale blob's header is invalid")?;
    if bytes.len() != header.checked_add(text_len).ok_or("the locale blob's length is invalid")? {
        return Err("the locale blob's length doesn't match its header");
    }
    let mut ends = Vec::with_capacity(SLOTS);
    let mut last = 0u32;
    for i in 0..SLOTS {
        let end = u32_at(bytes, 12 + 4 * i)?;
        if end < last {
            return Err("the locale blob's message ends go backwards");
        }
        if end as usize > text_len {
            return Err("a locale message end is past the text");
        }
        last = end;
        ends.push(end);
    }
    let text = std::str::from_utf8(&bytes[header..]).map_err(|_| "the locale blob's text is not UTF-8")?;
    for &end in &ends {
        if !text.is_char_boundary(end as usize) {
            return Err("a locale message end splits a character");
        }
    }
    Ok((text, ends))
}

/// Installs a fetched locale blob for `tag` (English is compiled in). In the browser the table
/// is leaked once per language and stored in `LOADED`; a second call for a loaded language only
/// validates the tag. Native callers (tests) run the same validation and keep their compiled
/// tables. Returns the language the blob is for.
pub fn install_locale(tag: &str, bytes: &[u8]) -> Result<Language, &'static str> {
    let lang = Language::from_tag(tag).ok_or("the locale blob's language is unknown")?;
    if lang == Language::ENGLISH {
        return Ok(Language::ENGLISH);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let index = lang.0 as usize;
        if LOADED[index].get().is_some() {
            return Ok(lang);
        }
        let (text, ends) = decode_locale(bytes)?;
        let text: &'static str = Box::leak(text.to_owned().into_boxed_str());
        let ends: &'static [u32] = Box::leak(ends.into_boxed_slice());
        let _ = LOADED[index].set((text, ends));
        Ok(lang)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        decode_locale(bytes)?;
        Ok(lang)
    }
}

/// One of the languages the app speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Language(u8);

impl Language {
    /// The source language, and the one used when nothing the system asks for is here.
    pub const ENGLISH: Language = Language(0);

    /// Every language, English first, then by its own name.
    pub fn all() -> impl ExactSizeIterator<Item = Language> {
        (0..LANGS.len() as u8).map(Language)
    }

    /// The language in use now.
    pub fn current() -> Language {
        Language(current() as u8)
    }

    /// Makes this the language every later lookup speaks; returns whether it changed.
    pub fn set(self) -> bool {
        CURRENT.swap(self.0 as usize, std::sync::atomic::Ordering::Relaxed) != self.0 as usize
    }

    /// Its BCP 47 tag: `en`, `pt-BR`, `zh-Hant`.
    pub fn tag(self) -> &'static str {
        LANGS[self.0 as usize].tag
    }

    /// Its name in itself (`Deutsch`, `日本語`), as a language picker lists it: compiled in, so
    /// every language is listed even before the browser has fetched its blob.
    pub fn name(self) -> &'static str {
        LANGS[self.0 as usize].name
    }

    /// Whether its words are available now: always on a native build; in the browser, English,
    /// or a language whose blob has been installed ([`install_locale`]).
    pub fn is_loaded(self) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            self == Language::ENGLISH || LOADED[self.0 as usize].get().is_some()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            true
        }
    }

    /// Whether it reads right to left.
    pub fn rtl(self) -> bool {
        LANGS[self.0 as usize].rtl
    }

    /// The language whose tag is `tag` (letter case aside).
    pub fn from_tag(tag: &str) -> Option<Language> {
        LANGS.iter().position(|l| l.tag.eq_ignore_ascii_case(tag)).map(|i| Language(i as u8))
    }
}

/// The first of `preferred` (BCP 47 tags or POSIX locale names, most wanted first) that one of
/// ours matches, else English. A tag matches by its language, with its script or region telling
/// Traditional Chinese (`zh-Hant`, `zh-TW`, `zh-HK`, `zh-MO`) from Simplified; `pt` anywhere
/// takes Brazilian Portuguese, `en-GB` English. So `zh-Hant-TW` falls back to `zh-Hant`, then to
/// the next preferred language, then to English.
pub fn pick<'a>(preferred: impl IntoIterator<Item = &'a str>) -> Language {
    preferred.into_iter().find_map(matching).unwrap_or(Language::ENGLISH)
}

fn matching(tag: &str) -> Option<Language> {
    // `de_AT.UTF-8@euro` is `de-AT`.
    let tag = tag.split(['.', '@']).next()?;
    let mut parts = tag.split(['-', '_']);
    let language = parts.next()?.to_ascii_lowercase();
    if language.is_empty() || language == "c" || language == "posix" {
        return None;
    }
    let rest: Vec<String> = parts.map(str::to_ascii_lowercase).collect();
    let script = rest.iter().find(|p| p.len() == 4).map(String::as_str);
    let region = rest.iter().find(|p| p.len() == 2 || p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit())).map(String::as_str);
    let want = match language.as_str() {
        "zh" if script == Some("hant") || script.is_none() && matches!(region, Some("tw" | "hk" | "mo")) => "zh-Hant",
        "zh" => "zh-Hans",
        "pt" => "pt-BR",
        // Java's old code for Indonesian, which Android still reports.
        "in" => "id",
        other => other,
    };
    Language::from_tag(want).or_else(|| (want != language).then(|| Language::from_tag(&language)).flatten())
}

/// `value` with `digits` decimals and the current language's separator: `1.5`, `1,5`.
pub fn decimal(value: f64, digits: usize) -> String {
    decimal_in(lang(), value, digits)
}

fn decimal_in(l: &Lang, value: f64, digits: usize) -> String {
    let s = format!("{value:.digits$}");
    if l.decimal == '.' { s } else { s.replace('.', l.decimal.encode_utf8(&mut [0; 4])) }
}

/// A file's size as every app shows it, in binary units: `784 KB`, `3.1 MB`, `12 bytes`. Its
/// number and unit are held together by a no-break space, so a wrapping line never leaves the
/// unit alone at the start of the next (a 411 pt phone's download pill ended "3.1" / "MB").
pub fn size(bytes: u64) -> String {
    let shown = match bytes {
        n if n >= 1 << 20 => t::size_mb(decimal(n as f64 / (1 << 20) as f64, 1)),
        n if n >= 1 << 10 => t::size_kb((n as f64 / 1024.0).round()),
        n => t::size_bytes(n),
    };
    shown.replace(' ', "\u{a0}")
}

/// The time of day as the current language's clock shows it: `2:32 PM`, `14:32`, `오후 2:32`.
pub fn time(hour: u32, minute: u32) -> String {
    time_in(lang(), hour, minute)
}

fn time_in(l: &Lang, hour: u32, minute: u32) -> String {
    match l.clock {
        Clock::H24 { pad: true, sep } => format!("{hour:02}{sep}{minute:02}"),
        Clock::H24 { pad: false, sep } => format!("{hour}{sep}{minute:02}"),
        Clock::H12 { am, pm, before, space } => {
            let h = if hour.is_multiple_of(12) { 12 } else { hour % 12 };
            let period = if hour < 12 { am } else { pm };
            let gap = if space { " " } else { "" };
            if before { format!("{period}{gap}{h}:{minute:02}") } else { format!("{h}:{minute:02}{gap}{period}") }
        }
    }
}

