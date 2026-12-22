//! tear tests of the shared core (crates/*), the code every app runs, of the desktop updater's
//! decisions (crates/release's protocol.rs and apps/desktop/src/updater's state.rs), and of the
//! CLI's updates (crates/release's cli.rs, cli_update.rs): each test opens the real
//! thing for a trial, takes seeded, shrinkable sequences of actions against it and checks what a
//! person or an app would see after every step. A failure prints its shortest sequence and a
//! replay token.
//!
//! selection reads pages of corpus/udhr_ar.pdf and attention.pdf (scripts/fetch-corpus.sh, in every
//! checkout's corpus; READER_CORPUS for another folder) and fails without them.
//!
//! Run with tear/run.sh, which builds this host and the CLI's mcp server agent-tools drives into
//! one target folder and runs tear test on it with the tear CLI from tear-host's pinned revision
//! (on the M4 through scripts/m4-run.sh):
//!   tear/run.sh --runs 1000                 # every test, the suite's count (~10 min on the M4)
//!   tear/run.sh --test editing --runs 1000 --time 8m
//!   tear/run.sh --test editing --plant-bug
//!   tear/run.sh --test editing --replay tpbt1_…

mod agent_tools;
mod cli_update;
mod common;
mod desktop_ui;
mod mobile_open_frames;
mod mobile_view;
mod editing;
mod export_tables;
mod extensionless;
mod forms;
mod ink_materials;
mod journal;
mod layers;
mod media;
mod mobile;
mod night_mode;
mod p0_engine_ui;
mod p1_vector_tools;
mod page_image_ctx;
mod pdf3d;
mod pdfjs;
mod plugins;
mod presentation;
mod reading;
mod redaction;
mod reduce;
mod rune_view;
mod scan;
mod script_edits;
mod scripted_tabs;
mod scrollbar;
mod selection;
mod signature_ink;
mod signatures;
mod standards_a11y;
mod submit;
mod tablet_tabs;
mod text;
mod updates;
mod vertical_tabs;
mod whats_new;

fn main() {
    // Started by the app as the SyncTeX suite's editor: it writes down how, and that's all.
    if desktop_ui::synctex::record_editor_launch() {
        return;
    }
    let tests = [desktop_ui::tests(), mobile_open_frames::tests(), mobile_view::tests(), editing::tests(), export_tables::tests(), p0_engine_ui::tests(), p1_vector_tools::tests(), extensionless::tests(), forms::tests(), ink_materials::tests(), journal::tests(), layers::tests(), pdfjs::tests(), media::tests(), mobile::tests(), night_mode::tests(), page_image_ctx::tests(), pdf3d::tests(), plugins::tests(), presentation::tests(), redaction::tests(), reduce::tests(), rune_view::tests(), standards_a11y::tests(), text::tests(), agent_tools::tests(), reading::tests(), scan::tests(), script_edits::tests(), scripted_tabs::tests(), scrollbar::tests(), selection::tests(), signature_ink::tests(), signatures::tests(), submit::tests(), tablet_tabs::tests(), updates::tests(), cli_update::tests(), vertical_tabs::tests(), whats_new::tests()].into_iter().flatten().collect();
    if let Err(e) = tear_host::serve_tests(tests) {
        eprintln!("tear host: {e}");
        std::process::exit(1);
    }
}
