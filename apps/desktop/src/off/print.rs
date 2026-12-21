//! Printing without the `printing` feature (the browser build): the names the rest of the app
//! uses, doing nothing. The real module is src/print.

use crate::app::App;
use rune::Tx;

/// No dialogs to parent.
pub fn attach(app: rune::App<App>) -> rune::App<App> {
    app
}
pub fn dialog_open(_: &App) -> bool {
    false
}
pub fn dialog(_: &App, _: &rune_kit::Kit, _: &mut Vec<rune::El>) {}
pub fn open(_s: &mut App, _tx: &mut Tx) {}
pub fn save_as_pdf(_s: &mut App, _tx: &mut Tx) {}
pub fn poll(_s: &mut App, _tx: &mut Tx) -> bool {
    false
}
pub fn pill(_s: &App) -> Option<String> {
    None
}
pub fn notice(_s: &App, _k: &rune_kit::Kit) -> Option<rune::El> {
    None
}
