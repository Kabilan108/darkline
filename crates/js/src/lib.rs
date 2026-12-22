//! PDF JavaScript, on a confined engine.
//!
//! Psychoscript is linked here and nowhere else: `reader-core` and `reader-ops` stay without an
//! engine, so a document with no scripts pays no VM, no prelude and no heap.
//!
//! The crate has four layers:
//!
//! - [`compat`]: compile-time transforms for the sloppy, ES3-era JavaScript real forms carry
//!   (undeclared assignments, boxed primitives, HTML comment lines). Nothing else knows they ran.
//! - `prelude`: the document model a script expects (`doc`, `Field`, `app`, `util`, `color`, the
//!   `AF*` library), written in JavaScript and compiled once per process.
//! - `bundle`: one deduplicated module per document, holding `/Names/JavaScript` and every
//!   distinct handler, compiled once on first use.
//! - [`JsSession`]: one confined VM per document, the form shadow state, the event pipeline and
//!   the `/CO` cascade. It never mutates the document; it returns at most one `Op::UpdateForm`.
//!
//! Nothing here opens a window, shows a dialog or reaches the network: prompts go to the host as
//! data and effects leave as values.

#![deny(unsafe_code)]

pub mod compat;
pub mod fill;
pub mod headless;
pub mod limits;
pub mod plugin;
pub mod session;
pub mod shadow;
pub mod web_providers;

#[cfg(windows)]
mod win_clock;

mod bundle;
mod nesting;
mod dispatch;

pub use fill::{FillError, FillOptions, FillReport, FieldValue, ScriptRun, fill, has_scripts};
pub use headless::{HeadlessHost, epoch_ms};
pub use session::{JsOutcome, JsSession, KeystrokeOutcome, PromptAnswers};

use std::sync::OnceLock;

use psychoscript::{CompiledModule, Runtime};

/// The Psychoscript revision this crate is pinned to (`Cargo.toml`). A precompiled prelude is
/// valid only for the build that made it.
pub const ENGINE_REV: &str = "48b57eb7aa1439944832d96c3f12b411bf782526";

/// The prelude, concatenated in one module: `toSource`, the shims, the constants, colour, `util`, the `AF*`
/// library and the document model (which ends with the module's `return` of its exports).
const PRELUDE_SOURCE: &str = concat!(
    // Ahead of the shims: it keeps the engine's own RegExp methods (source.js says why).
    include_str!("../prelude/source.js"),
    "\n",
    include_str!("../prelude/compat.js"),
    "\n",
    include_str!("../prelude/constants.js"),
    "\n",
    include_str!("../prelude/color.js"),
    "\n",
    include_str!("../prelude/util.js"),
    "\n",
    include_str!("../prelude/aform.js"),
    "\n",
    include_str!("../prelude/dom.js"),
);

/// The engine, one per process. A `Runtime` is immutable and shareable; each document gets its
/// own `LiveSession` from it.
pub fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        let rt = Runtime::make().limits(limits::runtime());
        // The browser has no time zone crate and no ICU: its own `Date` and `Intl` are the host's
        // clock and locale data, so `toLocale*String` and `localeCompare` read the user's zone and
        // locale from the page.
        #[cfg(target_arch = "wasm32")]
        let rt = rt
            .clock(web_providers::WebClock)
            .locale(web_providers::WebLocale);
        // Windows' time zone comes from the OS: the engine's own fallback reads UTC off Unix.
        #[cfg(windows)]
        let rt = rt.clock(win_clock::WindowsClock);
        rt
    })
}

/// The prelude, compiled once per process. `None` only if this build's engine rejects it, which a
/// test would catch; a document with scripts then reports a diagnostic instead of running.
pub fn prelude_module() -> Option<&'static CompiledModule> {
    static PRELUDE: OnceLock<Option<CompiledModule>> = OnceLock::new();
    PRELUDE
        .get_or_init(|| match runtime().compile_module(PRELUDE_SOURCE, "pdf-prelude") {
            Ok(module) => Some(module),
            Err(diagnostic) => {
                let _ = PRELUDE_ERROR.set(diagnostic.message_lossy());
                None
            }
        })
        .as_ref()
}

static PRELUDE_ERROR: OnceLock<String> = OnceLock::new();

/// Why `prelude_module` is `None`: this build's engine refused the prelude. A document with
/// scripts reports it as a diagnostic instead of running nothing and saying nothing.
pub fn prelude_error() -> Option<&'static str> {
    PRELUDE_ERROR.get().map(String::as_str)
}

/// Whether the engine in this build compiles and decodes its own bytecode: the path a precompiled
/// prelude takes at startup.
pub fn engine_ready() -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let Ok(module) = runtime().compile_module("0;", "engine-check") else {
            return false;
        };
        CompiledModule::from_bytes(&module.to_bytes()).is_ok()
    })
}
