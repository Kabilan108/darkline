//! Scanning without the `scanner` feature (the browser build: no eSCL, SANE or ImageCaptureCore
//! there): the names the rest of the app uses, doing nothing. The real module is src/scan.

use crate::app::App;
use rune::{El, Tx};
use rune_kit::Kit;
use std::path::{Path, PathBuf};

pub use crate::tools::SCANNER;

pub fn new_document(_s: &mut App, _tx: &mut Tx) {}
pub fn insert(_s: &mut App, _tx: &mut Tx) {}
pub fn insert_at(_s: &mut App, _at: usize, _tx: &mut Tx) {}
pub fn rescan(_s: &mut App, _tx: &mut Tx) {}
pub fn next_page(_s: &mut App) {}
pub fn stop(_s: &mut App) {}
pub fn escape(_s: &mut App) {}
pub fn text_layers(_s: &mut App, _i: usize) {}
pub fn poll(_s: &mut App, _tx: &mut Tx) -> bool {
    false
}
pub fn shown(_s: &App) -> bool {
    false
}
pub fn scanning(_s: &App) -> bool {
    false
}
pub fn can_next_page(_s: &App) -> bool {
    false
}
pub fn popover_open(_s: &App) -> bool {
    false
}
pub fn wait_to_save(_s: &mut App, _i: usize, _to: &Option<PathBuf>) -> bool {
    false
}
pub(crate) fn saving_waits(_s: &App, _id: u64) -> bool {
    false
}
pub fn defer_closing(_s: &mut App, _id: u64, _closing: crate::edit::Closing) -> bool {
    false
}
pub fn tab_closed(_s: &mut App, _id: u64) {}
pub fn untitled_name(_path: &Path) -> Option<String> {
    None
}
pub fn gap(_s: &App, _id: u64) -> Option<usize> {
    None
}
pub fn pill(_s: &App) -> Option<String> {
    None
}
pub fn row_el(_s: &App, _k: &Kit) -> Option<El> {
    None
}
pub fn notice(_s: &App, _k: &Kit) -> Option<El> {
    None
}
pub fn layers(_s: &App, _k: &Kit, _layer: &mut Vec<El>) {}
