//! Continuous page geometry and render planning shared by Rune hosts.
pub mod layout;
pub mod tiles;
pub mod icons;
pub mod ocr;
pub mod releases;

/// The fallback at the end is the bundled web serif.
pub const SERIF: rune::Family = rune::Family::Named("Charter, Iowan Old Style, Palatino Linotype, Georgia, Noto Serif, DejaVu Serif, Liberation Serif, Caladea");

/// Install the browser's shared time slice on a renderer. Each task takes the
/// newest queued job when it actually runs, so input can supersede pending work.
#[cfg(target_arch = "wasm32")]
pub fn schedule_tiles(renderer: &reader_core::PageRenderer) {
    use std::cell::Cell;
    use std::time::Duration;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(inline_js = "export function nextPaint(f) { requestAnimationFrame(() => f()); }")]
    extern "C" {
        #[wasm_bindgen(js_name = nextPaint)]
        fn next_paint(callback: JsValue);
    }

    // Rune drains tasks for up to 8 ms. Reserve most of that slice for input,
    // layout and uploads. A PDF draw is indivisible; once it uses the budget,
    // let the browser present before starting another, without a timer.
    const SLICE: Duration = Duration::from_millis(3);
    thread_local! {
        static USED: Cell<Option<Duration>> = const { Cell::new(None) };
    }
    fn run(work: Box<dyn FnOnce() + Send>) {
        match USED.get() {
            Some(elapsed) if elapsed >= SLICE => {
                next_paint(Closure::once_into_js(move || {
                    let _ = rune::task::spawn("page-render", move || run(work));
                }));
                return;
            }
            None => {
                USED.set(Some(Duration::ZERO));
                next_paint(Closure::once_into_js(|| USED.set(None)));
            }
            _ => {}
        }
        let start = rune::time::now();
        work();
        USED.set(Some(USED.get().unwrap_or_default() + start.elapsed()));
    }
    renderer.set_spawner(|work| {
        let _ = rune::task::spawn("page-render", move || run(work));
    });
}
