//! `stamp` (watermarks, headers, footers) and `number` (page and Bates numbers).

use crate::Global;
use crate::cmd::edit::{EditFiles, edit_each};
use crate::input::parse_pages;
use crate::out::Fail;
use clap::Args;
use reader_ops::edit::{self, Anchor, StampFont, StampSpec};

/// Placement and look, shared by `stamp` and `number`.
#[derive(Args, Clone, Debug)]
pub struct Look {
    /// Where: top-left, top, top-right, left, center, right, bottom-left, bottom, bottom-right.
    #[arg(long, value_name = "WHERE")]
    pub position: Option<String>,
    /// Font size in points.
    #[arg(long)]
    pub size: Option<f64>,
    /// A standard font's name (Helvetica, Helvetica-Bold, Times-Roman, Times-Bold, Courier,
    /// Courier-Bold, Symbol, ZapfDingbats...) or a system family.
    #[arg(long, default_value = "Helvetica")]
    pub font: String,
    /// A TTF, OTF or collection to embed instead (subsetted to the stamp's text).
    #[arg(long, value_name = "PATH")]
    pub font_file: Option<String>,
    /// The face's index in a collection (0 is the first).
    #[arg(long, default_value_t = 0)]
    pub font_index: u32,
    /// Colour: a name (black, red, gray...) or #rrggbb.
    #[arg(long)]
    pub color: Option<String>,
    /// 0 (invisible) to 1 (opaque).
    #[arg(long)]
    pub opacity: Option<f64>,
    /// Degrees, counter-clockwise.
    #[arg(long, allow_hyphen_values = true)]
    pub rotate: Option<f64>,
    /// Distance from the page edge, points.
    #[arg(long, default_value_t = 28.0)]
    pub margin: f64,
    /// Nudge in points, `dx,dy` (x right, y down).
    #[arg(long, allow_hyphen_values = true, value_name = "DX,DY")]
    pub offset: Option<String>,
    /// Draw beneath the page content (hidden where the page paints an opaque background).
    #[arg(long)]
    pub under: bool,
    /// Pages to stamp (default all).
    #[arg(short, long, default_value = "all")]
    pub pages: String,
}

impl Look {
    /// The font a stamp is set in: a file to embed, or a standard font (the four the stamps have
    /// always taken stay theirs, the others and a system family go through their own face).
    fn face(&self) -> Result<Option<edit::FontSpec>, Fail> {
        if let Some(path) = &self.font_file {
            crate::confine::read(path)?;
            let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
            if bytes.is_empty() {
                return Err(Fail::usage(format!("{path} is empty")));
            }
            let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
            return Ok(Some(edit::FontSpec::Embedded { bytes: std::sync::Arc::new(bytes), index: self.font_index, name }));
        }
        Ok(match edit::StandardFont::from_name(&self.font) {
            Some(edit::StandardFont::Helvetica | edit::StandardFont::HelveticaBold | edit::StandardFont::Courier | edit::StandardFont::CourierBold) => None,
            Some(s) => Some(edit::FontSpec::Standard(s)),
            None => Some(edit::FontSpec::System(self.font.clone())),
        })
    }

    /// The legacy stamp font the four names map to (the others go through `face`).
    fn legacy(&self) -> StampFont {
        match edit::StandardFont::from_name(&self.font) {
            Some(edit::StandardFont::HelveticaBold) => StampFont::HelveticaBold,
            Some(edit::StandardFont::Courier) => StampFont::Courier,
            Some(edit::StandardFont::CourierBold) => StampFont::CourierBold,
            _ => StampFont::Helvetica,
        }
    }

    fn anchor(&self, default: Anchor) -> Result<Anchor, Fail> {
        match &self.position {
            Some(p) => Anchor::parse(p).ok_or_else(|| Fail::usage(format!("--position `{p}` is not one of top-left, top, top-right, left, center, right, bottom-left, bottom, bottom-right"))),
            None => Ok(default),
        }
    }

    fn nudge(&self) -> Result<(f64, f64), Fail> {
        let Some(o) = &self.offset else { return Ok((0.0, 0.0)) };
        let v: Vec<f64> = o.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| Fail::usage("--offset takes dx,dy"))?;
        match v[..] {
            [dx, dy] => Ok((dx, dy)),
            _ => Err(Fail::usage("--offset takes dx,dy")),
        }
    }

    fn spec(&self, position: Anchor, size: f64, color: &str, opacity: f64, rotate: f64) -> Result<StampSpec, Fail> {
        let anchor = self.anchor(position)?;
        let c = crate::cmd::render::parse_color(self.color.as_deref().unwrap_or(color))?;
        let offset = self.nudge()?;
        Ok(StampSpec {
            font: self.legacy(),
            size: self.size.unwrap_or(size),
            color: [c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0],
            opacity: self.opacity.unwrap_or(opacity).clamp(0.0, 1.0),
            rotate: self.rotate.unwrap_or(rotate),
            anchor,
            margin: self.margin,
            offset,
            under: self.under,
            face: self.face()?,
            origin: None,
            invisible: false,
            letter_spacing: 0.0,
            ocg: None,
            artifact_subtype: None,
        })
    }
}

#[derive(Args, Debug)]
pub struct StampArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The text; `{page}`, `{pages}` and `{file}` are filled in (with --annotation, `{date}`,
    /// `{name}`, `{page}` and `{pages}`; a newline starts a smaller line).
    #[arg(long, short = 't', required_unless_present_any = ["standard", "image", "watermark_image"])]
    pub text: Option<String>,
    /// A diagonal watermark across the page centre (large, light, 45 degrees).
    #[arg(long)]
    pub diagonal: bool,
    /// An image watermark drawn into the pages: a PNG (its transparency kept) or a JPEG, centred,
    /// half the page's size and light unless --position, --scale, --opacity or --rotate say
    /// otherwise. (--image makes a stamp annotation instead.)
    #[arg(long, value_name = "FILE", conflicts_with_all = ["text", "annotation", "standard", "image", "invisible", "letter_spacing", "size", "font", "font_file", "font_index", "color", "width"])]
    pub watermark_image: Option<String>,
    /// The watermark image's size as a share of the page: 1 is as large as fits it whole
    /// (default 0.5).
    #[arg(long)]
    pub scale: Option<f64>,
    /// A stamp annotation (movable in any reader, its words as outlines) instead of text in the page.
    #[arg(long)]
    pub annotation: bool,
    /// A standard stamp annotation: approved, rejected, draft, final, confidential, received,
    /// reviewed or for-comment.
    #[arg(long, value_name = "NAME")]
    pub standard: Option<String>,
    /// The standard stamp's word (default its English one).
    #[arg(long, value_name = "WORD")]
    pub word: Option<String>,
    /// An image stamp annotation from a PNG, a JPEG or a PDF's first page, its paper taken out.
    #[arg(long, value_name = "FILE")]
    pub image: Option<String>,
    /// Keep the image's background (its own transparency) instead of taking the paper out.
    #[arg(long)]
    pub keep_background: bool,
    /// The name a standard stamp carries (and the stamp's author).
    #[arg(long, default_value = "")]
    pub name: String,
    /// The date a stamp carries, as written (default today, YYYY-MM-DD).
    #[arg(long)]
    pub date: Option<String>,
    /// A stamp annotation's frame: none, box or double.
    #[arg(long, default_value = "box")]
    pub border: String,
    /// A stamp annotation's width in points, before it's turned.
    #[arg(long, default_value_t = 140.0)]
    pub width: f64,
    /// Where the stamp goes, `x,y` in points from the page's top left: a text stamp's top-left
    /// or a watermark image's top-left corner, or a stamp annotation's centre (default the middle).
    #[arg(long, value_name = "X,Y")]
    pub at: Option<String>,
    /// Invisible text (`3 Tr`): found and searched, drawing nothing (a text layer over a scan).
    #[arg(long)]
    pub invisible: bool,
    /// Extra space between characters, points.
    #[arg(long, allow_hyphen_values = true, default_value_t = 0.0)]
    pub letter_spacing: f64,
    /// The layer (optional content group) the stamp goes in, by id (`12 0`) or exact name.
    #[arg(long, value_name = "ID|NAME")]
    pub layer: Option<String>,
    #[command(flatten)]
    pub look: Look,
}

/// `--at x,y`, when given.
fn at_point(s: &str) -> Result<[f64; 2], Fail> {
    let v: Vec<f64> = s.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| Fail::usage("--at takes x,y"))?;
    match v[..] {
        [x, y] => Ok([x, y]),
        _ => Err(Fail::usage("--at takes x,y")),
    }
}

fn report_boxes(boxes: &[[f64; 4]], items: &[(usize, String)]) -> serde_json::Value {
    serde_json::json!({ "stamps": items.iter().zip(boxes).map(|((p, t), b)| serde_json::json!({"page": p + 1, "text": t, "bbox": b.map(|v| (v * 100.0).round() / 100.0)})).collect::<Vec<_>>() })
}

pub fn stamp(a: &StampArgs, g: &Global) -> Result<(), Fail> {
    if let Some(path) = &a.watermark_image {
        return watermark_image(a, path, g);
    }
    if a.scale.is_some() {
        return Err(Fail::usage("--scale goes with --watermark-image; text takes --size, a stamp annotation --width"));
    }
    if a.annotation || a.standard.is_some() || a.image.is_some() {
        return stamp_annotation(a, g);
    }
    let text = a.text.clone().unwrap_or_default();
    let mut spec = if a.diagonal { a.look.spec(Anchor::Center, 72.0, "gray", 0.25, 45.0)? } else { a.look.spec(Anchor::Center, 36.0, "red", 0.5, 0.0)? };
    // Without --annotation, --at places the text itself (it used to be read for annotations only).
    spec.origin = a.at.as_deref().map(at_point).transpose()?;
    spec.invisible = a.invisible;
    spec.letter_spacing = a.letter_spacing;
    edit_each("stamp", &a.files, g, |input, doc| {
        let n = doc.page_count();
        let pages = parse_pages(&a.look.pages, n, false)?;
        let items = edit::stamp_labels(&text, &pages, n, &crate::cmd::edit::stem(&input.name));
        let mut spec = spec.clone();
        spec.ocg = a.layer.as_deref().map(|l| edit::layers::find_layer(doc, l).map_err(Fail::from)).transpose()?;
        let boxes = match doc.apply(edit::Op::Stamp { items: items.clone(), spec: spec.clone() }).map_err(Fail::from)? {
            edit::OpResult::Boxes(b) => b,
            _ => vec![],
        };
        Ok((edit::SaveOptions::default(), report_boxes(&boxes, &items), vec![]))
    })
}

/// `stamp --watermark-image`: the image drawn into each page asked for.
fn watermark_image(a: &StampArgs, path: &str, g: &Global) -> Result<(), Fail> {
    crate::confine::read(path)?;
    let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Checked now, so a bad file is refused before anything is opened.
    edit::picture::natural_size(&name, &bytes).map_err(Fail::from)?;
    let image = edit::picture::ImageData { name: name.clone(), bytes: std::sync::Arc::new(bytes) };
    let spec = edit::ImageStampSpec {
        scale: a.scale.unwrap_or(0.5),
        opacity: a.look.opacity.unwrap_or(0.25),
        rotate: a.look.rotate.unwrap_or(if a.diagonal { 45.0 } else { 0.0 }),
        anchor: a.look.anchor(Anchor::Center)?,
        margin: a.look.margin,
        offset: a.look.nudge()?,
        origin: a.at.as_deref().map(at_point).transpose()?,
        under: a.look.under,
        ocg: None,
        artifact_subtype: Some("Watermark".into()),
    };
    edit_each("stamp", &a.files, g, |_, doc| {
        let pages = parse_pages(&a.look.pages, doc.page_count(), false)?;
        let mut spec = spec.clone();
        spec.ocg = a.layer.as_deref().map(|l| edit::layers::find_layer(doc, l).map_err(Fail::from)).transpose()?;
        let boxes = match doc.apply(edit::Op::StampImage { pages: pages.clone(), image: image.clone(), spec }).map_err(Fail::from)? {
            edit::OpResult::Boxes(b) => b,
            _ => vec![],
        };
        let stamps: Vec<_> = pages.iter().zip(&boxes).map(|(p, b)| serde_json::json!({"page": p + 1, "image": name, "bbox": b.map(|v| (v * 100.0).round() / 100.0)})).collect();
        Ok((edit::SaveOptions::default(), serde_json::json!({ "stamps": stamps }), vec![]))
    })
}

/// `stamp --annotation`, `--standard` or `--image`: a stamp annotation on each page asked for.
fn stamp_annotation(a: &StampArgs, g: &Global) -> Result<(), Fail> {
    use reader_ops::edit::stamps::{self, Border, Design, Fill, Standard};
    let design = if let Some(s) = &a.standard {
        Design::Standard(Standard::from_id(s).ok_or_else(|| Fail::usage(format!("--standard `{s}` is not one of approved, rejected, draft, final, confidential, received, reviewed, for-comment")))?)
    } else if let Some(path) = &a.image {
        let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
        stamps::image_design(path, &bytes, !a.keep_background, a.look.opacity.unwrap_or(1.0) as f32).map_err(Fail::from)?
    } else {
        let border = match a.border.as_str() {
            "none" => Border::None,
            "box" => Border::Box,
            "double" => Border::Double,
            b => return Err(Fail::usage(format!("--border `{b}` is not one of none, box, double"))),
        };
        let c = crate::cmd::render::parse_color(a.look.color.as_deref().unwrap_or("#2e8a3d"))?;
        Design::Words { text: a.text.clone().unwrap_or_default().replace("\\n", "\n"), color: [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0], border }
    };
    // An image stamp is called by its file's name, for screen readers.
    let label = a.image.as_deref().map(|p| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()).unwrap_or_default();
    let at = match &a.at {
        Some(s) => {
            let v: Vec<f64> = s.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|_| Fail::usage("--at takes x,y"))?;
            match v[..] {
                [x, y] => Some([x, y]),
                _ => return Err(Fail::usage("--at takes x,y")),
            }
        }
        None => None,
    };
    let date = a.date.clone().unwrap_or_else(stamps::today);
    let angle = -a.look.rotate.unwrap_or(0.0);
    edit_each("stamp", &a.files, g, |_, doc| {
        let n = doc.page_count();
        let pages = parse_pages(&a.look.pages, n, false)?;
        let mut placed = Vec::new();
        for p in pages {
            let word = match &design {
                Design::Standard(s) => a.word.clone().unwrap_or_else(|| english(*s).into()),
                _ => String::new(),
            };
            let look = stamps::resolve(&design, &Fill { word, name: a.name.clone(), date: date.clone(), page: p + 1, pages: n }).labelled(&label);
            let size = stamps::page_size(doc, p).map_err(Fail::from)?;
            let center = at.unwrap_or([size[0] / 2.0, size[1] / 2.0]);
            if !(0.0..=size[0]).contains(&center[0]) || !(0.0..=size[1]).contains(&center[1]) {
                return Err(Fail::usage(format!("--at {},{} is off page {} ({} x {} points)", center[0], center[1], p + 1, size[0].round(), size[1].round())));
            }
            let (id, when) = edit::annots::stamp();
            doc.apply(edit::Op::AddStamp { page: p, center, width: a.width, angle, look: look.clone(), author: a.name.clone(), id, date: when }).map_err(Fail::from)?;
            placed.push(serde_json::json!({"page": p + 1, "words": look.words()}));
        }
        Ok((edit::SaveOptions::default(), serde_json::json!({ "stamps": placed }), vec![]))
    })
}

/// A standard stamp's English word.
fn english(s: reader_ops::edit::stamps::Standard) -> &'static str {
    use reader_ops::edit::stamps::Standard::*;
    match s {
        Approved => "Approved",
        Rejected => "Rejected",
        Draft => "Draft",
        Final => "Final",
        Confidential => "Confidential",
        Received => "Received",
        Reviewed => "Reviewed",
        ForComment => "For comment",
    }
}

#[derive(Args, Debug)]
pub struct NumberArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The label: `{n}` the number, `{pages}` the page count, `{page}` the physical page.
    #[arg(long, default_value = "{n}")]
    pub format: String,
    /// The first number.
    #[arg(long, default_value_t = 1)]
    pub start: u64,
    /// Bates numbering: this prefix and a zero-padded number (`ACME-000001`), counting on
    /// across all the input files.
    #[arg(long, value_name = "PREFIX")]
    pub bates: Option<String>,
    /// Digits of a Bates number.
    #[arg(long, default_value_t = 6)]
    pub digits: usize,
    #[command(flatten)]
    pub look: Look,
}

pub fn number(a: &NumberArgs, g: &Global) -> Result<(), Fail> {
    let spec = if a.bates.is_some() { a.look.spec(Anchor::BottomRight, 10.0, "black", 1.0, 0.0)? } else { a.look.spec(Anchor::Bottom, 10.0, "black", 1.0, 0.0)? };
    let mut next = a.start;
    edit_each("number", &a.files, g, |_, doc| {
        let n = doc.page_count();
        let pages = parse_pages(&a.look.pages, n, false)?;
        let numbering = edit::Numbering { format: a.format.clone(), start: next, bates: a.bates.clone().map(|p| (p, a.digits)) };
        let items = edit::number_labels(&numbering, &pages, n);
        // Bates numbers count on into the next file; page numbers start again.
        if a.bates.is_some() {
            next += pages.len() as u64;
        }
        let boxes = match doc.apply(edit::Op::Stamp { items: items.clone(), spec: spec.clone() }).map_err(Fail::from)? {
            edit::OpResult::Boxes(b) => b,
            _ => vec![],
        };
        Ok((edit::SaveOptions::default(), report_boxes(&boxes, &items), vec![]))
    })
}
