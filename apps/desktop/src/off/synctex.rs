//! SyncTeX stub when built without `fs` (browser / wasm).

use crate::app::App;
use crate::tab::Tab;
use rune::{El, Tx};
use rune_kit::Kit;
use std::path::Path;

#[derive(Default)]
pub struct State;
#[derive(Default)]
pub struct TabState;

pub fn start() {}
pub fn stop() {}
pub fn reread(_: &mut App) {}
pub fn settings_opened(_: &mut App) {}
pub fn handle_cli_early() -> bool { false }
#[cfg(any(windows, target_os = "linux"))]
pub fn handle_launch_args(_: &[std::ffi::OsString], _: &Path) -> bool { false }
pub fn has_index(_: &Tab) -> bool { false }
pub fn on_doc_opened(_: &mut App, _: u64) {}
pub fn on_doc_reloaded(_: &mut App, _: u64) {}
pub fn on_tab_closed(_: &Path, _: bool) {}
pub fn poll(_: &mut App, _: &mut Tx) -> bool { false }
pub fn inverse_click(_: &mut App, _: usize, _: f32, _: f32) -> bool { false }
pub fn overlay(_: &App, _: usize, _: f32, _: &Kit, e: El) -> El { e }
pub fn error_pill(_: &App, _: &Kit) -> Option<El> { None }
pub fn dialog(_: &App, _: &Kit, _: &mut Vec<El>) {}
pub fn dialog_open(_: &App) -> bool { false }
pub fn settings(_: &App, _: &Kit) -> Option<El> { None }
