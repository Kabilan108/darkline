//! The app's sounds (Settings ▸ Sounds): an agent taking control of a window, and handing it
//! back: a felt-marimba note rising a major third, and falling. They're quiet (-27 LUFS) and
//! under half a second, made from one take (assets/sounds/README.md). And a document script's
//! `app.beep()`: the system's own alert sound, at most one a [`GAP`] whatever the script asks.
//! Nothing else in the app makes a sound: when in doubt, it's left out.
//!
//! When: the take waits [`SETTLE`], and if the agent hands back control within it, neither sound
//! plays. Two sounds are at least [`GAP`] apart: a hand-back waits for it, so a take always gets
//! its pair. They play whether or not the window has focus, since agents are driven from
//! another app.
//!
//! How: macOS plays them as UI sound effects (AudioToolbox's system sounds), which follow the
//! alert volume and the "Play user interface sound effects" setting. Windows plays them as system
//! sounds (`PlaySound`, which the volume mixer's system sounds slider controls), and not while the
//! system says not to disturb (presenting, a full-screen app, quiet time). Linux plays them
//! through Rune's audio output (PulseAudio or PipeWire, else ALSA), with no Do Not Disturb check:
//! there's no light, portable way to ask. Nothing is read or loaded before the first sound, and
//! with sounds off, nothing ever is.

use crate::app::App;
use crate::settings::{Page, section, setting};
use reader_i18n::t;
use rune::{El, Tx};
use rune_kit::{Kit, Switch};
use rune::time::Instant;
use std::time::Duration;

/// Settings ▸ Sounds.
pub const SETTINGS: Page = Page { id: "sounds", title: t::sounds, icon: &rune_theme_opencode::icons::OUTLINE_AUDIO, shown: |_| true, view: page };

/// Kept in Rune's prefs: any sound at all, the agent's. The phones use the same keys.
const PREF_SOUNDS: &str = "sounds";
const PREF_AGENT: &str = "sound-agent";
const PREF_BEEP: &str = "sound-beep";

/// How long a take waits, so a take and a hand-back within it play nothing.
const SETTLE: Duration = Duration::from_secs(1);
/// The least time between two sounds.
const GAP: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    AgentTake,
    AgentRelease,
    /// A document script's beep: the system's alert sound (no file of ours).
    Beep,
}

impl Sound {
    fn name(self) -> &'static str {
        match self {
            Self::AgentTake => "agent-take",
            Self::AgentRelease => "agent-release",
            Self::Beep => "beep",
        }
    }

    /// Its WAV: 16-bit mono at 24 kHz, about 19 KB.
    #[cfg_attr(not(any(target_os = "macos", target_os = "linux", windows)), allow(dead_code))]
    fn wav(self) -> &'static [u8] {
        match self {
            Self::AgentTake => include_bytes!("../assets/sounds/agent-take.wav"),
            Self::AgentRelease => include_bytes!("../assets/sounds/agent-release.wav"),
            // The system's alert sound plays instead (`os::play`).
            Self::Beep => &[],
        }
    }
}

/// The switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Prefs {
    all: bool,
    agent: bool,
    beep: bool,
}

impl Default for Prefs {
    /// Off until Play sounds is switched on in Settings (the owner's call: the apps make no sound
    /// unless asked); then each sound plays unless its own switch is off.
    fn default() -> Self {
        Self { all: false, agent: true, beep: true }
    }
}

impl Prefs {
    fn read() -> Self {
        let p = rune::prefs::Prefs::open(crate::brand::BUNDLE_ID);
        let d = Self::default();
        Self { all: p.get(PREF_SOUNDS).unwrap_or(d.all), agent: p.get(PREF_AGENT).unwrap_or(d.agent), beep: p.get(PREF_BEEP).unwrap_or(d.beep) }
    }

    fn allow(self, sound: Sound) -> bool {
        self.all
            && match sound {
                Sound::AgentTake | Sound::AgentRelease => self.agent,
                Sound::Beep => self.beep,
            }
    }
}

#[derive(Default)]
pub struct Sounds {
    /// The switches, read when first needed (a sound due, Settings opened).
    prefs: Option<Prefs>,
    gate: Gate,
    /// When a script's beep last played: its own slot, so a script's beeps never take an agent's
    /// sound's turn.
    beeped: Option<Instant>,
}

impl Sounds {
    fn prefs(&mut self) -> Prefs {
        *self.prefs.get_or_insert_with(Prefs::read)
    }

    /// Settings opened: the switches as they are.
    pub fn load(&mut self) {
        self.prefs();
    }

    fn set(&mut self, key: &str, on: bool) {
        if let Err(e) = rune::prefs::Prefs::open(crate::brand::BUNDLE_ID).set(key, &on) {
            tracing::warn!("couldn't keep {key}: {e:?}");
        }
        self.prefs = Some(Prefs::read());
    }
}

/// Whether an agent is in control now, and its sound when one is due (`agents::poll`, every pass).
pub fn agent(s: &mut App, tx: &mut Tx) {
    let held = crate::agents::working(s);
    let (sound, next) = s.sounds.gate.step(held, Instant::now());
    if let Some(next) = next {
        tx.wake_after(next);
    }
    if let Some(sound) = sound
        && heard(tx)
        && s.sounds.prefs().allow(sound)
    {
        play(sound);
    }
}

/// A document script's `app.beep()` (src/js.rs): the system's alert sound, when sounds are on
/// and Script beeps is, at most one a [`GAP`] (a script beeping in a loop is one beep a second).
pub fn beep(s: &mut App, tx: &mut Tx) {
    if s.sounds.beeped.is_some_and(|t| t.elapsed() < GAP) || !heard(tx) || !s.sounds.prefs().allow(Sound::Beep) {
        return;
    }
    s.sounds.beeped = Some(Instant::now());
    play(Sound::Beep);
}

/// A person's window, shown: a headless run (`--script`, `--snap`, `--realtime`), a scripted
/// window (`--window-script`) or a hidden one plays nothing; tests and profiling runs played them
/// out of the machine's speaker. The gate still steps, so a take and its hand-back stay paired.
fn heard(tx: &Tx) -> bool {
    !rune::is_headless() && tx.window_visible() && !std::env::args_os().any(|a| matches!(a.to_str(), Some("--script" | "--window-script" | "--snap")))
}

/// When the agent's sounds play: the take [`SETTLE`] after it took control unless it already let
/// go, the hand-back once it lets go (at least [`GAP`] after the take).
#[derive(Default)]
struct Gate {
    held: bool,
    /// The take played, and its hand-back hasn't.
    took: bool,
    /// A sound waiting, and when it plays.
    due: Option<(Sound, Instant)>,
    last: Option<Instant>,
}

impl Gate {
    /// Control as it is now: what plays now, and how long until the next sound is due.
    fn step(&mut self, held: bool, now: Instant) -> (Option<Sound>, Option<Duration>) {
        if held != self.held {
            self.held = held;
            self.due = match (held, self.due) {
                // Back before its hand-back played: as if it never let go.
                (true, Some((Sound::AgentRelease, _))) => None,
                (true, _) if !self.took => Some((Sound::AgentTake, now + SETTLE)),
                // Gone before its take played: neither plays.
                (false, Some((Sound::AgentTake, _))) => None,
                (false, _) if self.took => Some((Sound::AgentRelease, self.last.map_or(now, |l| (l + GAP).max(now)))),
                (_, due) => due,
            };
        }
        let mut play = None;
        if let Some((sound, at)) = self.due
            && now >= at
        {
            self.due = None;
            self.took = sound == Sound::AgentTake;
            self.last = Some(now);
            play = Some(sound);
        }
        (play, self.due.map(|(_, at)| at - now))
    }
}

fn page(s: &App, k: &Kit) -> El {
    let p = s.sounds.prefs.unwrap_or_else(Prefs::read);
    let switch = |on: bool, label: &str, key: &'static str, pref: &'static str| {
        Switch::new(on).label(label).hide_label().on_toggle(move |s: &mut App| s.sounds.set(pref, !on)).build(crate::chrome::switch_kit(k.dark)).key(key)
    };
    let mut rows = vec![setting(k, "sounds-play", t::sounds_play(), Some(t::sounds_play_about()), Some(switch(p.all, t::sounds_play(), "sounds-play-switch", PREF_SOUNDS)))];
    // Each sound's own switch, while sounds play at all.
    if p.all {
        rows.push(setting(k, "sounds-agent", t::sounds_agent(), Some(t::sounds_agent_about()), Some(switch(p.agent, t::sounds_agent(), "sounds-agent-switch", PREF_AGENT))));
        rows.push(setting(k, "sounds-beep", t::sounds_beep(), Some(t::sounds_beep_about()), Some(switch(p.beep, t::sounds_beep(), "sounds-beep-switch", PREF_BEEP))));
    }
    section(k, "sounds", None, rows)
}

/// Plays a sound off the UI thread; nothing waits for it.
fn play(sound: Sound) {
    tracing::debug!("sound: {}", sound.name());
    let spawned = std::thread::Builder::new().name("sound".into()).spawn(move || {
        if let Err(e) = os::play(sound) {
            tracing::debug!("sound {} didn't play: {e}", sound.name());
        }
    });
    if let Err(e) = spawned {
        tracing::debug!("sound {} didn't play: {e}", sound.name());
    }
}

/// A sound's file, for an API that takes one: written once to the temporary folder, named by its
/// bytes so a changed sound gets a new file.
#[cfg(target_os = "macos")]
fn file(sound: Sound) -> Result<std::path::PathBuf, String> {
    let bytes = sound.wav();
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let dir = std::env::temp_dir().join(format!("{}.sounds", crate::brand::BUNDLE_ID));
    let path = dir.join(format!("{}-{hash:016x}.wav", sound.name()));
    if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let temp = dir.join(format!(".{}.{}", sound.name(), std::process::id()));
        std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, &path)).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

#[cfg(target_os = "macos")]
mod os {
    use super::Sound;
    use objc2_foundation::{NSString, NSURL};
    use std::ffi::c_void;
    use std::sync::Mutex;

    // AudioToolbox is in every app already (AppKit and AVFoundation load it).
    #[link(name = "AudioToolbox", kind = "framework")]
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn AudioServicesCreateSystemSoundID(url: *const c_void, id: *mut u32) -> i32;
        fn AudioServicesPlaySystemSound(id: u32);
    }

    /// Each sound's system sound, made from its file the first time it plays.
    static IDS: Mutex<[Option<u32>; 2]> = Mutex::new([None; 2]);

    /// The alert sound the person chose in System Settings (kSystemSoundID_UserPreferredAlert).
    const USER_ALERT: u32 = 0x1000;

    pub fn play(sound: Sound) -> Result<(), String> {
        if sound == Sound::Beep {
            // SAFETY: a system sound id that always exists; it plays asynchronously.
            #[allow(unsafe_code)]
            unsafe {
                AudioServicesPlaySystemSound(USER_ALERT)
            };
            return Ok(());
        }
        let mut ids = IDS.lock().unwrap_or_else(|e| e.into_inner());
        let slot = &mut ids[sound as usize];
        let id = match *slot {
            Some(id) => id,
            None => {
                let path = super::file(sound)?;
                let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
                let mut id = 0;
                // SAFETY: an NSURL is a CFURLRef (toll-free bridged), alive for the call; `id` is
                // written before it returns.
                #[allow(unsafe_code)]
                let status = unsafe { AudioServicesCreateSystemSoundID(objc2::rc::Retained::as_ptr(&url).cast(), &mut id) };
                if status != 0 {
                    return Err(format!("AudioServicesCreateSystemSoundID: {status}"));
                }
                *slot = Some(id);
                id
            }
        };
        // SAFETY: `id` is a system sound made above; it plays asynchronously.
        #[allow(unsafe_code)]
        unsafe {
            AudioServicesPlaySystemSound(id)
        };
        Ok(())
    }
}

#[cfg(windows)]
mod os {
    use super::Sound;
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

    // PlaySound's flags (mmsystem.h).
    const SND_ASYNC: u32 = 0x0001;
    const SND_NODEFAULT: u32 = 0x0002;
    const SND_MEMORY: u32 = 0x0004;
    const SND_SYSTEM: u32 = 0x0020_0000;
    /// SHQueryUserNotificationState's "notifications welcome" (shellapi.h's QUNS_ACCEPTS_NOTIFICATIONS).
    const ACCEPTS_NOTIFICATIONS: i32 = 5;

    type PlaySoundW = unsafe extern "system" fn(*const c_void, *mut c_void, u32) -> i32;
    type MessageBeep = unsafe extern "system" fn(u32) -> i32;
    type QueryNotificationState = unsafe extern "system" fn(*mut i32) -> i32;

    /// A function from a system DLL, loaded the first time a sound plays (no import at launch).
    fn function(dll: &str, name: &core::ffi::CStr) -> Option<unsafe extern "system" fn() -> isize> {
        let wide: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated name, from System32 only; the module stays loaded.
        #[allow(unsafe_code)]
        unsafe {
            let module = LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() {
                return None;
            }
            GetProcAddress(module, name.as_ptr().cast())
        }
    }

    pub fn play(sound: Sound) -> Result<(), String> {
        // Not while the system asks for quiet: presenting, a full-screen app, quiet time.
        if let Some(f) = function("shell32.dll", c"SHQueryUserNotificationState") {
            // SAFETY: the function's own signature (shellapi.h).
            #[allow(unsafe_code)]
            let query: QueryNotificationState = unsafe { std::mem::transmute(f) };
            let mut state = 0;
            // SAFETY: `state` is written before it returns.
            #[allow(unsafe_code)]
            if unsafe { query(&mut state) } == 0 && state != ACCEPTS_NOTIFICATIONS {
                return Ok(());
            }
        }
        if sound == Sound::Beep {
            // The Default Beep the person set in Sound's system sounds (MB_OK).
            let f = function("user32.dll", c"MessageBeep").ok_or("no MessageBeep")?;
            // SAFETY: the function's own signature (winuser.h).
            #[allow(unsafe_code)]
            let beep: MessageBeep = unsafe { std::mem::transmute(f) };
            // SAFETY: MB_OK; it plays asynchronously.
            #[allow(unsafe_code)]
            let ok = unsafe { beep(0) };
            return if ok == 0 { Err("MessageBeep failed".into()) } else { Ok(()) };
        }
        let f = function("winmm.dll", c"PlaySoundW").ok_or("no PlaySoundW")?;
        // SAFETY: the function's own signature (mmsystem.h).
        #[allow(unsafe_code)]
        let play: PlaySoundW = unsafe { std::mem::transmute(f) };
        // SAFETY: SND_MEMORY reads the WAV from memory, and it's static, so it outlives the play.
        #[allow(unsafe_code)]
        let ok = unsafe { play(sound.wav().as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM) };
        if ok == 0 { Err("PlaySoundW failed".into()) } else { Ok(()) }
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::Sound;
    use rune::{AudioOutput, AudioOutputSpec, AudioOutputState, SampleFormat};
    use rune::time::Instant;
use std::time::Duration;

    /// Opens the system's output, plays the sound to its end, and lets go of the device.
    pub fn play(sound: Sound) -> Result<(), String> {
        let (rate, pcm) = if sound == Sound::Beep { super::beep_pcm() } else { super::pcm(sound.wav()).ok_or("not a 16-bit mono WAV")? };
        let spec = AudioOutputSpec::new(SampleFormat::I16, rate, 1).app_name(crate::brand::NAME).stream_name(sound.name());
        let out = AudioOutput::open(spec).map_err(|e| format!("{e:?}"))?;
        out.push_i16(&pcm).map_err(|e| format!("{e:?}"))?;
        out.play();
        out.finish();
        // Its end, or a lost device; a second at most (it's under half of one).
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until && !matches!(out.state(), AudioOutputState::Ended | AudioOutputState::DeviceLost(_)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
}

/// A beep where the system has no alert sound to ask for: 120 ms of 880 Hz at 24 kHz, quiet
/// (about a fifth of full scale), faded in and out over 10 ms so it doesn't click.
#[cfg(target_os = "linux")]
fn beep_pcm() -> (u32, Vec<i16>) {
    const RATE: u32 = 24_000;
    let n = RATE as usize * 120 / 1000;
    let fade = RATE as usize / 100;
    let pcm = (0..n)
        .map(|i| {
            let edge = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            let v = (i as f32 * 880.0 * std::f32::consts::TAU / RATE as f32).sin();
            (v * edge * 6500.0) as i16
        })
        .collect();
    (RATE, pcm)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod os {
    pub fn play(_: super::Sound) -> Result<(), String> {
        Err("no player here".into())
    }
}

/// A 16-bit mono WAV's rate and samples (as `scripts/sounds.sh` makes them).
#[cfg(target_os = "linux")]
fn pcm(wav: &[u8]) -> Option<(u32, Vec<i16>)> {
    let u16_at = |i: usize| wav.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| wav.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if wav.get(0..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut rate) = (12, None);
    while at + 8 <= wav.len() {
        let size = u32_at(at + 4)? as usize;
        let body = at + 8;
        match wav.get(at..at + 4)? {
            b"fmt " => {
                // PCM, one channel, 16 bits.
                if u16_at(body)? != 1 || u16_at(body + 2)? != 1 || u16_at(body + 14)? != 16 {
                    return None;
                }
                rate = u32_at(body + 4);
            }
            b"data" => {
                let data = wav.get(body..body + size)?;
                return Some((rate?, data.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect()));
            }
            _ => {}
        }
        at = body + size + (size & 1);
    }
    None
}
