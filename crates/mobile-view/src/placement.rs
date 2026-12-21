//! Placement of typed content at the tapped page point: notes, text boxes, stamps,
//! signatures and edited text.

use super::*;
use reader_ops::edit::{Op, annots, stamps};

const TEXT_SIZE: f64 = 12.0;
impl MobileView {
    pub(super) fn place_text(&mut self, t: Tool, value: &str) -> Result<(), String> {
        if t == Tool::EditText {
            return self.replace_text(value);
        }
        let text = value.trim();
        if text.is_empty() {
            return Ok(());
        }
        let (page, at) = self.target;
        let x = at.x as f64;
        let y = at.y as f64;
        let (id, date) = annots::stamp();
        match t {
            Tool::Note => {
                let markup = annots::Markup {
                    shape: annots::Shape::Note([x, y]),
                    color: self.swatch(t).pdf(),
                    opacity: 1.0,
                    width: 1.0,
                    contents: Some(text.to_owned()),
                    ..annots::Markup::default()
                };
                self.apply(Op::AddMarkup { page, markup, id, date })
            }
            Tool::AddText => {
                let lines = text.lines().count().max(1) as f64;
                let chars = text.lines().map(|line| line.chars().count()).max().unwrap_or(1) as f64;
                let w = (chars * TEXT_SIZE * 0.6 + 8.0).clamp(80.0, 280.0);
                let h = lines * TEXT_SIZE * 1.35 + 4.0;
                let markup = annots::Markup {
                    shape: annots::Shape::FreeText {
                        rect: [x, y, x + w, y + h],
                        size: TEXT_SIZE,
                        align: None,
                        border_color: None,
                        fill_color: None,
                        font: None,
                        fit: false,
                    },
                    color: self.swatch(t).pdf(),
                    opacity: 1.0,
                    width: 1.0,
                    contents: Some(text.to_owned()),
                    ..annots::Markup::default()
                };
                self.apply(Op::AddMarkup { page, markup, id, date })
            }
            Tool::Stamp => {
                let chars = text.chars().count() as f64;
                let width = (chars * TEXT_SIZE * 0.65 + 24.0).clamp(80.0, 260.0);
                self.apply(Op::AddStamp {
                    page,
                    center: [x, y],
                    width,
                    angle: 0.0,
                    look: stamps::Look::Text {
                        lines: vec![text.into()],
                        color: self.swatch(t).pdf().map(|v| v as f32),
                        border: stamps::Border::Box,
                        name: None,
                        template: None,
                    },
                    author: String::new(),
                    id,
                    date,
                })
            }
            _ => Ok(()),
        }
    }
}
