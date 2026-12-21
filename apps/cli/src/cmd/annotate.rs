//! `link` (add, edit and delete links: a URI, a page here, a named destination, another file, a
//! named action, or layers switched on, off or toggled) and `annotate` (add, edit and delete
//! markup annotations: text marks, notes, ink, shapes, lines, polygons, carets and text boxes).
//! Both write through `edit_each`: an
//! incremental update in place, atomically, encrypted as the input is.

use crate::Global;
use crate::cmd::edit::{EditFiles, edit_each, edit_each_saved};
use crate::out::Fail;
use clap::{Args, Subcommand, ValueEnum};
use reader_ops::edit::annots::{self, LineEnding, Markup, Shape};
use reader_ops::edit::links::{self, DestFit, LinkSpec, LinkTarget, OcgStateOp};
use reader_ops::edit::{EditDoc, FontSpec, Op, OpResult, SaveOptions, StandardFont, layers, sign};
use reader_ops::pdf::Ref;
use std::sync::Arc;

fn nums(s: &str, what: &str) -> Result<Vec<f64>, Fail> {
    s.split(',').map(|p| p.trim().parse::<f64>().map_err(|_| ()).and_then(|v| if v.is_finite() { Ok(v) } else { Err(()) })).collect::<Result<_, _>>().map_err(|_| Fail::usage(format!("{what} `{s}` is not a list of numbers")))
}

/// `x,y,w,h` as a page-space rectangle.
pub(super) fn box_of(s: &str, what: &str) -> Result<[f64; 4], Fail> {
    match nums(s, what)?[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => Ok([x, y, x + w, y + h]),
        _ => Err(Fail::usage(format!("{what} `{s}` needs x,y,w,h with a positive size"))),
    }
}

/// A colour as RGB 0..1; `none` gives None.
fn rgb(s: &str) -> Result<Option<[f64; 3]>, Fail> {
    if s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") {
        return Ok(None);
    }
    // The annotation colours by name (the agent tools' too), then the renderer's own names.
    let named = match s.to_ascii_lowercase().as_str() {
        "yellow" => Some([1.0, 0.85, 0.2]),
        "green" => Some([0.2, 0.65, 0.3]),
        "blue" => Some([0.15, 0.4, 0.9]),
        "purple" => Some([0.55, 0.3, 0.8]),
        "red" => Some([0.85, 0.15, 0.1]),
        "black" => Some([0.0, 0.0, 0.0]),
        "white" => Some([1.0, 1.0, 1.0]),
        "gray" | "grey" => Some([0.5, 0.5, 0.5]),
        _ => None,
    };
    if let Some(c) = named {
        return Ok(Some(c));
    }
    let c = crate::cmd::render::parse_color(s)?;
    Ok(Some([c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0]))
}

/// An annotation's object id (`"12 0"`, as `links` and `annotations` report it).
fn obj_id(s: &str) -> Result<Ref, Fail> {
    let mut it = s.split_whitespace();
    let num = it.next().and_then(|n| n.parse::<u32>().ok()).ok_or_else(|| Fail::usage(format!("`{s}` isn't an annotation id; take it from links or annotations")))?;
    let gn = it.next().and_then(|n| n.parse::<u16>().ok()).unwrap_or(0);
    Ok(Ref { src: 0, num, gn })
}

fn id_of(r: Ref) -> String {
    format!("{} {}", r.num, r.gn)
}

/// A text box's font from its flags: a file to embed, or a standard font's name or a system
/// family's; none leaves it Helvetica.
fn font_spec(font: &Option<String>, file: &Option<String>, index: u32) -> Result<Option<FontSpec>, Fail> {
    if let Some(path) = file {
        crate::confine::read(path)?;
        let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
        if bytes.is_empty() {
            return Err(Fail::usage(format!("{path} is empty")));
        }
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
        return Ok(Some(FontSpec::Embedded { bytes: std::sync::Arc::new(bytes), index, name }));
    }
    Ok(font.as_ref().filter(|f| !f.is_empty()).map(|f| match StandardFont::from_name(f) {
        Some(s) => FontSpec::Standard(s),
        None => FontSpec::System(f.clone()),
    }))
}

fn page_of(n: usize, page: usize) -> Result<usize, Fail> {
    page.checked_sub(1).filter(|p| *p < n).ok_or_else(|| Fail::usage(format!("page {page} is not in the document ({n} pages)")))
}

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq)]
pub enum FitArg {
    /// At left, top and zoom.
    Xyz,
    /// The whole page.
    Fit,
    /// The width, at top.
    Fith,
    /// The height, at left.
    Fitv,
    /// A rectangle.
    Fitr,
    /// The content's bounds.
    Fitb,
}

impl FitArg {
    fn fit(self, left: Option<f64>, top: Option<f64>, zoom: Option<f64>, rect: Option<[f64; 4]>) -> DestFit {
        match self {
            FitArg::Xyz => DestFit::XYZ { left, top, zoom },
            FitArg::Fit => DestFit::Fit,
            FitArg::Fith => DestFit::FitH { top },
            FitArg::Fitv => DestFit::FitV { left },
            FitArg::Fitr => DestFit::FitR { rect: rect.unwrap_or([0.0, 0.0, 612.0, 792.0]) },
            FitArg::Fitb => DestFit::FitB,
        }
    }
}

/// What a link does, as its flags say (shared by add and edit).
#[derive(Args, Debug, Default)]
pub struct TargetArgs {
    /// Open a URI.
    #[arg(long)]
    pub uri: Option<String>,
    /// Go to a page of this document (1-based).
    #[arg(long, value_name = "P")]
    pub goto_page: Option<usize>,
    /// With --goto-page: where on the target page (page points from its top-left).
    #[arg(long)]
    pub left: Option<f64>,
    #[arg(long)]
    pub top: Option<f64>,
    /// With --goto-page: the zoom, 1 is 100%.
    #[arg(long)]
    pub zoom: Option<f64>,
    /// How the viewer fits the target page.
    #[arg(long, value_enum)]
    pub fit: Option<FitArg>,
    /// Go to a named destination.
    #[arg(long, value_name = "NAME")]
    pub dest: Option<String>,
    /// Go to a page or a named destination in another file.
    #[arg(long, value_name = "FILE")]
    pub gotor: Option<String>,
    /// Open another file.
    #[arg(long, value_name = "FILE")]
    pub launch: Option<String>,
    /// Run a named action: NextPage, PrevPage, FirstPage, LastPage, Print...
    #[arg(long, value_name = "ACTION")]
    pub named: Option<String>,
    /// With --gotor: open the other file in a new window.
    #[arg(long)]
    pub new_window: bool,
    /// Switch a layer on (`/S /SetOCGState`), by id (`"12 0"`) or exact name.
    #[arg(long, value_name = "ID|NAME", action = clap::ArgAction::Append)]
    pub layer_on: Vec<String>,
    /// Switch a layer off.
    #[arg(long, value_name = "ID|NAME", action = clap::ArgAction::Append)]
    pub layer_off: Vec<String>,
    /// Toggle a layer.
    #[arg(long, value_name = "ID|NAME", action = clap::ArgAction::Append)]
    pub layer_toggle: Vec<String>,
    /// With --layer-on, --layer-off or --layer-toggle: `/PreserveRB` (default true).
    #[arg(long, value_name = "BOOL", action = clap::ArgAction::Set)]
    pub preserve_rb: Option<bool>,
    /// Play a WAV file (`/A << /S /Sound >>`).
    #[arg(long, value_name = "PATH")]
    pub sound: Option<String>,
    /// Run a rendition action on an existing /Screen annotation, by its id.
    #[arg(long, value_name = "ID")]
    pub rendition: Option<String>,
    /// Play an audio file through a hidden /Screen + rendition made beside the link.
    #[arg(long, value_name = "PATH")]
    pub rendition_file: Option<String>,
    /// With --rendition or --rendition-file: play (default), stop, pause, resume or play-or-resume.
    #[arg(long, value_enum, default_value = "play")]
    pub rendition_op: RenditionOp,
    /// With --rendition-file: the hidden screen's title.
    #[arg(long)]
    pub title: Option<String>,
    /// With --sound or --rendition-file: 0 (silent) to 1.
    #[arg(long)]
    pub volume: Option<f64>,
    /// With --sound or --rendition-file: play it again and again.
    #[arg(long)]
    pub repeat: bool,
    /// With --sound: play before the viewer continues.
    #[arg(long)]
    pub synchronous: bool,
    /// With --sound: play alongside other sounds.
    #[arg(long)]
    pub mix: bool,
}

/// A Rendition action's `/OP` (ISO 32000-1 Table 214).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum RenditionOp {
    /// 0: play, replacing the associated rendition, from its start.
    #[default]
    Play,
    /// 1.
    Stop,
    /// 2.
    Pause,
    /// 3.
    Resume,
    /// 4: play unless one is associated (then resume).
    PlayOrResume,
}

impl RenditionOp {
    fn code(self) -> i32 {
        match self {
            Self::Play => 0,
            Self::Stop => 1,
            Self::Pause => 2,
            Self::Resume => 3,
            Self::PlayOrResume => 4,
        }
    }
}

impl TargetArgs {
    /// Whether these flags switch layers rather than name a navigation target.
    fn switches_layers(&self) -> bool {
        !self.layer_on.is_empty() || !self.layer_off.is_empty() || !self.layer_toggle.is_empty()
    }

    /// The layer steps these flags name, each resolved in `doc`, or none.
    fn ocg_ops(&self, doc: &EditDoc) -> Result<Option<Vec<OcgStateOp>>, Fail> {
        if !self.switches_layers() {
            return Ok(None);
        }
        let resolve = |names: &[String]| -> Result<Vec<Ref>, Fail> { names.iter().map(|s| layers::find_layer(doc, s).map_err(Fail::from)).collect() };
        let mut ops = Vec::new();
        let on = resolve(&self.layer_on)?;
        if !on.is_empty() {
            ops.push(OcgStateOp::On(on));
        }
        let off = resolve(&self.layer_off)?;
        if !off.is_empty() {
            ops.push(OcgStateOp::Off(off));
        }
        let toggle = resolve(&self.layer_toggle)?;
        if !toggle.is_empty() {
            ops.push(OcgStateOp::Toggle(toggle));
        }
        Ok(Some(ops))
    }

    /// The target these flags name, when they name one (none: leave an edited link's as it is).
    fn target(&self, rect: Option<[f64; 4]>) -> Result<Option<LinkTarget>, Fail> {
        let media = [self.sound.is_some(), self.rendition.is_some(), self.rendition_file.is_some()].iter().filter(|x| **x).count();
        if self.switches_layers() {
            if media > 0 || self.uri.is_some() || self.goto_page.is_some() || self.dest.is_some() || self.gotor.is_some() || self.launch.is_some() || self.named.is_some() {
                return Err(Fail::usage("--layer-on, --layer-off and --layer-toggle switch layers: they can't be mixed with --uri, --goto-page, --dest, --gotor, --launch, --named, --sound or --rendition"));
            }
            return Ok(None);
        }
        if media > 1 {
            return Err(Fail::usage("give one of --sound, --rendition or --rendition-file"));
        }
        if media == 1 && [self.uri.is_some(), self.goto_page.is_some(), self.dest.is_some(), self.gotor.is_some(), self.launch.is_some(), self.named.is_some()].iter().any(|x| *x) {
            return Err(Fail::usage("--sound, --rendition and --rendition-file replace the link's other target flags"));
        }
        if self.sound.is_none() && (self.synchronous || self.mix) {
            return Err(Fail::usage("--synchronous and --mix are for --sound"));
        }
        if self.sound.is_none() && self.rendition_file.is_none() && (self.volume.is_some() || self.repeat) {
            return Err(Fail::usage("--volume and --repeat are for --sound or --rendition-file"));
        }
        if self.rendition_file.is_none() && self.title.is_some() {
            return Err(Fail::usage("--title is for --rendition-file"));
        }
        if let Some(v) = self.volume
            && !(0.0..=1.0).contains(&v)
        {
            return Err(Fail::usage("--volume is 0 (silent) to 1"));
        }
        Ok(if let Some(path) = &self.sound {
            crate::confine::read(path)?;
            let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
            if bytes.is_empty() {
                return Err(Fail::usage(format!("{path} is empty")));
            }
            Some(LinkTarget::Sound { bytes: Arc::new(bytes), volume: self.volume, synchronous: self.synchronous, repeat: self.repeat, mix: self.mix })
        } else if let Some(id) = &self.rendition {
            Some(LinkTarget::Rendition { screen: obj_id(id)?, op: self.rendition_op.code() })
        } else if let Some(path) = &self.rendition_file {
            crate::confine::read(path)?;
            let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
            if bytes.is_empty() {
                return Err(Fail::usage(format!("{path} is empty")));
            }
            let file_name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            Some(LinkTarget::RenditionAudio { file_name, bytes: Arc::new(bytes), title: self.title.clone(), op: self.rendition_op.code(), show_controls: false, volume: self.volume, repeat: self.repeat })
        } else if let Some(u) = &self.uri {
            Some(LinkTarget::Uri(u.clone()))
        } else if let Some(file) = &self.gotor {
            // Remote destinations number pages from 0 (ISO 32000-1 12.3.2.2); the flag is 1-based.
            let page = match self.goto_page {
                Some(0) => return Err(Fail::usage("--goto-page takes a page, 1-based")),
                Some(p) => Some(p - 1),
                None => None,
            };
            Some(LinkTarget::GoToR { file: file.clone(), page, dest: self.dest.clone(), new_window: self.new_window.then_some(true) })
        } else if let Some(file) = &self.launch {
            Some(LinkTarget::Launch { file: file.clone() })
        } else if let Some(n) = &self.named {
            Some(LinkTarget::Named(n.clone()))
        } else if let Some(d) = &self.dest {
            Some(LinkTarget::GoToNamed(d.clone()))
        } else if let Some(p) = self.goto_page {
            if p == 0 {
                return Err(Fail::usage("--goto-page takes a page, 1-based"));
            }
            Some(LinkTarget::GoTo { page: p - 1, fit: self.fit.unwrap_or(FitArg::Xyz).fit(self.left, self.top, self.zoom, rect) })
        } else {
            None
        })
    }
}
fn highlight_of(s: &Option<String>) -> Result<Option<String>, Fail> {
    let Some(h) = s else { return Ok(None) };
    let h = h.to_ascii_lowercase();
    if !matches!(h.as_str(), "none" | "invert" | "outline" | "push") {
        return Err(Fail::usage(format!("--highlight `{h}` is not one of none, invert, outline, push")));
    }
    Ok(Some(h))
}

// ---- link ----

#[derive(Subcommand, Debug)]
pub enum LinkAction {
    /// Add a link: --uri URL, --goto-page P (with --fit, --left, --top, --zoom), --dest NAME,
    /// --gotor FILE (with its own --goto-page or --dest), --launch FILE, --named ACTION, or
    /// --layer-on/--layer-off/--layer-toggle (with --preserve-rb).
    Add(LinkAddArgs),
    /// Change a link's area and what it does (its name and flags stay).
    Edit(LinkEditArgs),
    /// Remove links.
    Delete(LinkDeleteArgs),
}

#[derive(Args, Debug)]
pub struct LinkArgs {
    #[command(subcommand)]
    pub action: LinkAction,
}

#[derive(Args, Debug)]
pub struct LinkAddArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The clickable area, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "box", value_name = "X,Y,W,H", required = true)]
    pub rect: String,
    #[command(flatten)]
    pub target: TargetArgs,
    /// The border's width in points (0 draws none).
    #[arg(long, default_value_t = 0.0)]
    pub border_width: f64,
    /// The border's colour: a name or #rrggbb.
    #[arg(long)]
    pub border_color: Option<String>,
    /// How a press shows: none, invert, outline or push.
    #[arg(long)]
    pub highlight: Option<String>,
    /// The layer it belongs to (`/OC`), by id (`"12 0"`) or exact name.
    #[arg(long, value_name = "ID|NAME")]
    pub layer: Option<String>,
}

#[derive(Args, Debug)]
pub struct LinkEditArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The link's id (`"12 0"`, from `links --json`).
    #[arg(long = "id")]
    pub id: String,
    /// Its new area, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "box", value_name = "X,Y,W,H")]
    pub rect: Option<String>,
    /// What it does from now on (left out: unchanged).
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long)]
    pub border_width: Option<f64>,
    #[arg(long)]
    pub border_color: Option<String>,
    #[arg(long)]
    pub highlight: Option<String>,
    /// The layer it belongs to (`/OC`), by id or exact name.
    #[arg(long, value_name = "ID|NAME")]
    pub layer: Option<String>,
}

#[derive(Args, Debug)]
pub struct LinkDeleteArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The link's id (`"12 0"`); repeat for several.
    #[arg(long = "id", required = true, num_args = 1..)]
    pub ids: Vec<String>,
}

pub fn link(a: &LinkArgs, g: &Global) -> Result<(), Fail> {
    match &a.action {
        LinkAction::Add(a) => link_add(a, g),
        LinkAction::Edit(a) => link_edit(a, g),
        LinkAction::Delete(a) => link_delete(a, g),
    }
}

fn link_add(a: &LinkAddArgs, g: &Global) -> Result<(), Fail> {
    let rect = box_of(&a.rect, "--box")?;
    let nav = a.target.target(Some(rect))?;
    if nav.is_none() && !a.target.switches_layers() {
        return Err(Fail::usage("say what the link does: --uri URL, --goto-page P, --dest NAME, --gotor FILE, --launch FILE, --named ACTION or --layer-on/--layer-off/--layer-toggle"));
    }
    if a.target.preserve_rb.is_some() && !a.target.switches_layers() {
        return Err(Fail::usage("--preserve-rb goes with --layer-on, --layer-off or --layer-toggle"));
    }
    let border_color = a.border_color.as_deref().map(rgb).transpose()?.flatten();
    let highlight = highlight_of(&a.highlight)?;
    let new_ref = std::cell::Cell::new(None);
    edit_each_saved(
        "link add",
        &a.files,
        g,
        |_, doc| {
            let page = page_of(doc.page_count(), a.page)?;
            let target = match (&nav, a.target.ocg_ops(doc)?) {
                (Some(t), _) => t.clone(),
                (None, Some(ops)) => LinkTarget::SetOcgState { ops, preserve_rb: a.target.preserve_rb.unwrap_or(true) },
                (None, None) => return Err(Fail::usage("say what the link does")),
            };
            let mut spec = LinkSpec::new(rect, target);
            spec.border_width = a.border_width;
            spec.border_color = border_color;
            spec.highlight = highlight.clone();
            if let Some(layer) = &a.layer {
                spec.ocg = Some(layers::find_layer(doc, layer).map_err(Fail::from)?);
            }
            let OpResult::Annot(r) = doc.apply(Op::AddLink { page, spec }).map_err(Fail::from)? else {
                return Err(Fail::usage("not a link"));
            };
            new_ref.set(Some(r));
            Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "rect": rect}), vec![]))
        },
        |saved, details| {
            if let Some(r) = new_ref.take() {
                let (num, gn) = saved.saved_ref(r);
                details["id"] = serde_json::json!(format!("{num} {gn}"));
            }
        },
    )
}

fn link_edit(a: &LinkEditArgs, g: &Global) -> Result<(), Fail> {
    let annot = obj_id(&a.id)?;
    let nav = a.target.target(a.rect.as_deref().map(|r| box_of(r, "--box")).transpose()?)?;
    edit_each("link edit", &a.files, g, |_, doc| {
        let page = page_of(doc.page_count(), a.page)?;
        let mut spec = links::spec_of(doc, page, annot).map_err(Fail::from)?;
        if let Some(r) = &a.rect {
            spec.rect = box_of(r, "--box")?;
        }
        if let Some(t) = &nav {
            spec.target = t.clone();
        }
        if let Some(ops) = a.target.ocg_ops(doc)? {
            // A layer switch keeps the link's `/PreserveRB` unless this call says otherwise.
            let preserve_rb = a
                .target
                .preserve_rb
                .or(match &spec.target {
                    LinkTarget::SetOcgState { preserve_rb, .. } => Some(*preserve_rb),
                    _ => None,
                })
                .unwrap_or(true);
            spec.target = LinkTarget::SetOcgState { ops, preserve_rb };
        } else if let Some(rb) = a.target.preserve_rb {
            match &mut spec.target {
                LinkTarget::SetOcgState { preserve_rb, .. } => *preserve_rb = rb,
                _ => return Err(Fail::usage("--preserve-rb changes a layer switch; this link doesn't set the layers")),
            }
        }
        if let Some(w) = a.border_width {
            spec.border_width = w;
        }
        if let Some(c) = &a.border_color {
            spec.border_color = rgb(c)?;
        }
        if let Some(h) = &a.highlight {
            spec.highlight = highlight_of(&Some(h.clone()))?;
        }
        if let Some(layer) = &a.layer {
            spec.ocg = Some(layers::find_layer(doc, layer).map_err(Fail::from)?);
        }
        doc.apply(Op::EditLink { page, annot, spec: spec.clone() }).map_err(Fail::from)?;
        Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "id": a.id, "rect": spec.rect}), vec![]))
    })
}

fn link_delete(a: &LinkDeleteArgs, g: &Global) -> Result<(), Fail> {
    let mut refs = Vec::new();
    for id in &a.ids {
        refs.push(obj_id(id)?);
    }
    edit_each("link delete", &a.files, g, |_, doc| {
        let page = page_of(doc.page_count(), a.page)?;
        let items: Vec<(usize, Ref)> = refs.iter().map(|r| (page, *r)).collect();
        let n = links::delete(doc, &items).map_err(Fail::from)?;
        Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "deleted": n}), vec![]))
    })
}

// ---- annotate ----

#[derive(Subcommand, Debug)]
#[allow(clippy::large_enum_variant)] // Argument records, parsed once: boxing them buys nothing.
pub enum AnnotateAction {
    /// Add an annotation: a text mark (--box or --quads), a note (--at), ink (--points), a
    /// shape (--box), a line or arrow (--from and --to), a polygon (--points), a caret (--box or
    /// --at) or a text box (--box, --text, --size).
    Add(AnnotateAddArgs),
    /// Change an annotation's text, colour, fill, opacity, width, author or area.
    Edit(AnnotateEditArgs),
    /// Move or resize an annotation: --by DX,DY, or --to X,Y,W,H.
    Move(AnnotateMoveArgs),
    /// Place a drawn, typed or imported signature.
    Sign(AnnotateSignArgs),
    /// Remove annotations, with their replies.
    Delete(AnnotateDeleteArgs),
}

#[derive(Args, Debug)]
pub struct AnnotateArgs {
    #[command(subcommand)]
    pub action: AnnotateAction,
}

#[derive(Args, Debug)]
pub struct AnnotateAddArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// What to add: highlight, underline, strike, squiggly, note, ink, square, circle, line,
    /// arrow, polygon, polyline, caret or freetext.
    #[arg(long = "type", value_name = "TYPE")]
    pub kind: String,
    /// Its area, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "box", value_name = "X,Y,W,H")]
    pub rect: Option<String>,
    /// One box a line of marked text: `x,y,w,h;x,y,w,h`.
    #[arg(long, value_delimiter = ';', value_name = "X,Y,W,H")]
    pub quads: Vec<String>,
    /// Points: `x,y;x,y`.
    #[arg(long, value_delimiter = ';', value_name = "X,Y")]
    pub points: Vec<String>,
    /// A line's or arrow's start.
    #[arg(long, value_name = "X,Y")]
    pub from: Option<String>,
    /// A line's or arrow's end.
    #[arg(long, value_name = "X,Y")]
    pub to: Option<String>,
    /// A note's or caret's corner.
    #[arg(long, value_name = "X,Y")]
    pub at: Option<String>,
    /// Its text (a note's, a text box's, a mark's comment).
    #[arg(long)]
    pub text: Option<String>,
    /// Its colour: a name or #rrggbb.
    #[arg(long)]
    pub color: Option<String>,
    /// The interior of a square, circle, polygon or line: a name or #rrggbb.
    #[arg(long)]
    pub fill: Option<String>,
    /// 0 (invisible) to 1 (opaque).
    #[arg(long)]
    pub opacity: Option<f64>,
    /// Line width in points.
    #[arg(long)]
    pub width: Option<f64>,
    /// A dash pattern in points: `2,2`.
    #[arg(long)]
    pub dash: Option<String>,
    /// A text box's type size in points.
    #[arg(long)]
    pub size: Option<f64>,
    /// A text box's alignment: left, center or right.
    #[arg(long)]
    pub align: Option<String>,
    /// A text box's words set to fit its rectangle: at its size, or smaller as its lines need.
    #[arg(long)]
    pub fit: bool,
    /// A line's ending: none, open_arrow, closed_arrow, square, circle, diamond, butt, slash.
    #[arg(long)]
    pub start_end: Option<String>,
    /// A line's other ending.
    #[arg(long)]
    pub end_end: Option<String>,
    /// The author (`/T`).
    #[arg(long)]
    pub author: Option<String>,
    /// The subject (`/Subj`).
    #[arg(long)]
    pub subject: Option<String>,
    /// The annotation this replies to, by its id.
    #[arg(long, value_name = "ID")]
    pub reply_to: Option<String>,
    /// A text box's frame colour.
    #[arg(long)]
    pub border_color: Option<String>,
    /// A note's popup starts open (`/Open`).
    #[arg(long, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    pub open: Option<bool>,
    /// `/F` flags, by name: invisible, hidden, print, no_zoom, no_rotate, no_view, read_only,
    /// locked, toggle_no_view, locked_contents.
    #[arg(long, value_name = "FLAGS")]
    pub flags: Option<String>,
    /// `/M` and `/CreationDate`: an ISO date or a PDF one (`2024-01-02T03:04:05Z`).
    #[arg(long, value_name = "DATE")]
    pub date: Option<String>,
    /// The layer it belongs to (`/OC`), by id (`"12 0"`) or exact name.
    #[arg(long, value_name = "ID|NAME")]
    pub layer: Option<String>,
    /// A text box's font: a standard font's name (Helvetica, Times-Roman, Courier-Bold...) or a
    /// system family.
    #[arg(long)]
    pub font: Option<String>,
    /// A text box's font file (TTF, OTF or a collection) to embed, subsetted.
    #[arg(long, value_name = "PATH")]
    pub font_file: Option<String>,
    /// The face's index in a collection (0 is the first).
    #[arg(long, default_value_t = 0)]
    pub font_index: u32,
}

#[derive(Args, Debug)]
pub struct AnnotateEditArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The annotation's id (`"12 0"`, from `annotations --json`).
    #[arg(long = "id")]
    pub id: String,
    #[arg(long)]
    pub text: Option<String>,
    #[arg(long)]
    pub color: Option<String>,
    #[arg(long)]
    pub fill: Option<String>,
    #[arg(long)]
    pub opacity: Option<f64>,
    #[arg(long)]
    pub width: Option<f64>,
    /// Its new area, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "box", value_name = "X,Y,W,H")]
    pub rect: Option<String>,
    #[arg(long)]
    pub author: Option<String>,
    #[arg(long)]
    pub subject: Option<String>,
    /// A note's popup starts open (`/Open`), or closes.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    pub open: Option<bool>,
    /// `/F` flags, by name (see annotate add).
    #[arg(long, value_name = "FLAGS")]
    pub flags: Option<String>,
    /// The layer it belongs to (`/OC`), by id or exact name.
    #[arg(long, value_name = "ID|NAME")]
    pub layer: Option<String>,
    /// `/M`: an ISO date or a PDF one (default: now).
    #[arg(long, value_name = "DATE")]
    pub date: Option<String>,
    /// A text box's font: a standard name or a system family.
    #[arg(long)]
    pub font: Option<String>,
    /// A text box's font file to embed.
    #[arg(long, value_name = "PATH")]
    pub font_file: Option<String>,
    /// The face's index in a collection.
    #[arg(long, default_value_t = 0)]
    pub font_index: u32,
}

#[derive(Args, Debug)]
pub struct AnnotateMoveArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The annotation's id (`"12 0"`, from `annotations --json`).
    #[arg(long = "id")]
    pub id: String,
    /// Move it by dx,dy points (its size stays).
    #[arg(long, value_name = "DX,DY", allow_hyphen_values = true)]
    pub by: Option<String>,
    /// Its new area, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "to", value_name = "X,Y,W,H", allow_hyphen_values = true)]
    pub to: Option<String>,
    /// Turn a drawing this many degrees clockwise about its middle (negative: anticlockwise); a
    /// rectangle or an ellipse becomes a polygon.
    #[arg(long, value_name = "DEG", allow_hyphen_values = true)]
    pub rotate: Option<f64>,
    /// A line's or an arrow's start (an arrow's tail), page points: x,y.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    pub start: Option<String>,
    /// A line's or an arrow's end (an arrow's head), page points: x,y.
    #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
    pub end: Option<String>,
}

#[derive(Args, Debug)]
pub struct AnnotateSignArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// Where it goes, page points from the displayed top-left: x,y,w,h.
    #[arg(long = "box", value_name = "X,Y,W,H", required = true)]
    pub rect: String,
    /// A typed name, set in the signature font (Dancing Script unless --font-file).
    #[arg(long, value_name = "NAME")]
    pub typed: Option<String>,
    /// Drawn strokes: `x,y;x,y|...` (a stroke per `|`).
    #[arg(long, value_name = "X,Y;X,Y")]
    pub strokes: Option<String>,
    /// A signature image (PNG or JPEG), its paper taken out.
    #[arg(long, value_name = "FILE")]
    pub image: Option<String>,
    /// Render material ink instead of plain vectors. Strokes use the 448 by 160 point pad.
    #[arg(long, value_parser = ["blood", "watercolor", "fountain", "ballpoint"], conflicts_with_all = ["image", "font_file"])]
    pub material: Option<String>,
    /// The hand to write a typed material signature with.
    #[arg(long, value_parser = ["slash", "cursive", "print", "loose", "vintage"], requires_all = ["typed", "material"])]
    pub style: Option<String>,
    /// The font a typed signature is set in.
    #[arg(long, value_name = "PATH")]
    pub font_file: Option<String>,
    /// Its colour: a name or #rrggbb.
    #[arg(long)]
    pub color: Option<String>,
}

#[derive(Args, Debug)]
pub struct AnnotateDeleteArgs {
    #[command(flatten)]
    pub files: EditFiles,
    /// The page (1-based).
    #[arg(short, long)]
    pub page: usize,
    /// The annotation's id; repeat for several.
    #[arg(long = "id", required = true, num_args = 1..)]
    pub ids: Vec<String>,
}

pub fn annotate(a: &AnnotateArgs, g: &Global) -> Result<(), Fail> {
    match &a.action {
        AnnotateAction::Add(a) => annotate_add(a, g),
        AnnotateAction::Edit(a) => annotate_edit(a, g),
        AnnotateAction::Move(a) => annotate_move(a, g),
        AnnotateAction::Sign(a) => annotate_sign(a, g),
        AnnotateAction::Delete(a) => annotate_delete(a, g),
    }
}

fn annotate_move(a: &AnnotateMoveArgs, g: &Global) -> Result<(), Fail> {
    let annot = obj_id(&a.id)?;
    let by = a.by.as_deref().map(|s| parse_xy(s, "--by")).transpose()?;
    let to = a.to.as_deref().map(|s| box_of(s, "--to")).transpose()?;
    if a.rotate.is_some_and(|deg| !deg.is_finite()) {
        return Err(Fail::usage("--rotate must be a finite number of degrees"));
    }
    let start = a.start.as_deref().map(|s| parse_xy(s, "--start")).transpose()?;
    let end = a.end.as_deref().map(|s| parse_xy(s, "--end")).transpose()?;
    let ends = start.is_some() || end.is_some();
    if [by.is_some(), to.is_some(), a.rotate.is_some(), ends].iter().filter(|x| **x).count() != 1 {
        return Err(Fail::usage("annotate move takes one of --by dx,dy, --to x,y,w,h, --rotate deg, or --start x,y and --end x,y"));
    }
    edit_each("annotate move", &a.files, g, |_, doc| {
        let page = page_of(doc.page_count(), a.page)?;
        let found = find_annot(doc, page, annot)?;
        // Turned, or a line's ends moved: the shape changes, not only its rectangle.
        if a.rotate.is_some() || ends {
            let mut m = found.markup.ok_or_else(|| Fail::usage("only a drawing turns or has ends to move"))?;
            m.shape = match a.rotate {
                Some(deg) => m.shape.rotated(deg).ok_or_else(|| Fail::usage("only ink, rectangles, ellipses, polygons, lines and arrows turn"))?,
                None => {
                    let [s0, e0] = m.shape.ends().ok_or_else(|| Fail::usage("--start and --end move a line's or an arrow's ends"))?;
                    m.shape.with_ends(start.unwrap_or(s0), end.unwrap_or(e0)).ok_or_else(|| Fail::usage("--start and --end move a line's or an arrow's ends"))?
                }
            };
            doc.apply(Op::EditMarkup { page, annot, markup: m, date: annots::stamp().1 }).map_err(Fail::from)?;
            let rect = find_annot(doc, page, annot)?.rect;
            return Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "id": a.id, "rect": rect.map(|v| (v * 100.0).round() / 100.0)}), vec![]));
        }
        let target = match (to, by) {
            (Some(t), _) => t,
            (None, Some([dx, dy])) => [found.rect[0] + dx, found.rect[1] + dy, found.rect[2] + dx, found.rect[3] + dy],
            _ => unreachable!(),
        };
        let date = annots::stamp().1;
        match found.markup {
            Some(mut m) => {
                let d = [target[0] - found.rect[0], target[1] - found.rect[1]];
                let same = (target[2] - target[0] - (found.rect[2] - found.rect[0])).abs() < 0.01 && (target[3] - target[1] - (found.rect[3] - found.rect[1])).abs() < 0.01;
                m.shape = if same { m.shape.shifted(d) } else { m.shape.fitted(found.rect, target).or_else(|| m.shape.shifted(d)) }.ok_or_else(|| Fail::usage("a text mark belongs to its text: delete it and mark the text where you want it"))?;
                doc.apply(Op::EditMarkup { page, annot, markup: m, date }).map_err(Fail::from)?;
            }
            None => {
                doc.apply(Op::SetAnnotRect { page, annot, rect: target, date }).map_err(Fail::from)?;
            }
        }
        Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "id": a.id, "rect": target.map(|v| (v * 100.0).round() / 100.0)}), vec![]))
    })
}

/// A drawn signature's strokes: one per `|`, its points `x,y` separated by `;`.
pub(super) fn strokes_of(s: &str) -> Result<Vec<Vec<[f32; 2]>>, Fail> {
    let mut out = Vec::new();
    for piece in s.split('|').map(str::trim).filter(|p| !p.is_empty()) {
        let mut stroke = Vec::new();
        for p in piece.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let [x, y] = parse_xy(p, "--strokes")?;
            stroke.push([x as f32, y as f32]);
        }
        if !stroke.is_empty() {
            out.push(stroke);
        }
    }
    if out.is_empty() {
        return Err(Fail::usage("--strokes takes x,y;x,y (a stroke per |)"));
    }
    Ok(out)
}

/// The handwriting font a typed signature is set in when none is given (SIL OFL).
pub(super) static SIGNATURE_FONT: &[u8] = include_bytes!("../../../desktop/assets/DancingScript.ttf");

fn annotate_sign(a: &AnnotateSignArgs, g: &Global) -> Result<(), Fail> {
    let rect = box_of(&a.rect, "--box")?;
    let given = [a.typed.is_some(), a.strokes.is_some(), a.image.is_some()].iter().filter(|x| **x).count();
    if given != 1 {
        return Err(Fail::usage("say what the signature is: --typed NAME, --strokes X,Y;X,Y or --image FILE"));
    }
    let color = a.color.as_deref().map(rgb).transpose()?.flatten().unwrap_or([0.05, 0.1, 0.35]).map(|c| c as f32);
    let sig = if let Some(material) = a.material.as_deref() {
        use reader_ink::{Material, Style};
        let material = match material {
            "blood" => Material::Blood,
            "watercolor" => Material::Watercolor,
            "fountain" => Material::Fountain,
            _ => Material::Ballpoint,
        };
        let drawing = if let Some(name) = &a.typed {
            let style = match a.style.as_deref() {
                Some("cursive") => Style::Cursive,
                Some("print") => Style::Print,
                Some("loose") => Style::Loose,
                Some("vintage") => Style::Vintage,
                _ => Style::Slash,
            };
            if !reader_ink::supported(name) {
                return Err(Fail::usage("the handwriting cannot represent this name; omit --material to use the signature font"));
            }
            reader_ink::typed(name, style)
        } else {
            let strokes = strokes_of(a.strokes.as_deref().unwrap_or_default())?;
            if strokes.iter().flatten().any(|p| !(0.0..=448.0).contains(&p[0]) || !(0.0..=160.0).contains(&p[1])) {
                return Err(Fail::usage("material strokes must be inside the 448 by 160 point pad"));
            }
            reader_ink::drawn(&strokes)
        };
        let ink = if material == Material::Blood && a.color.is_none() { [0.78, 0.008, 0.093] } else { color };
        let frame = drawing.frame(material, ink, drawing.duration + reader_ink::SETTLE);
        sign::texture(1792, 640, &reader_ink::raster(&frame, 1792, 640)).map_err(Fail::from)?
    } else if let Some(name) = &a.typed {
        let font: std::borrow::Cow<'_, [u8]> = match &a.font_file {
            Some(path) => {
                crate::confine::read(path)?;
                std::borrow::Cow::Owned(std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?)
            }
            None => std::borrow::Cow::Borrowed(SIGNATURE_FONT),
        };
        sign::typed(name, &font, color).map_err(Fail::from)?
    } else if let Some(strokes) = &a.strokes {
        sign::drawn(&strokes_of(strokes)?, 2.5, color).map_err(Fail::from)?
    } else {
        let path = a.image.as_deref().unwrap_or_default();
        crate::confine::read(path)?;
        let bytes = std::fs::read(path).map_err(|e| Fail::usage(format!("couldn't read {path}: {e}")))?;
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        sign::image(&name, &bytes).map_err(Fail::from)?
    };
    // Fitted inside the box, its aspect kept, as an agent's signature is placed.
    let [sw, sh] = [sig.size[0].max(1.0) as f64, sig.size[1].max(1.0) as f64];
    let k = ((rect[2] - rect[0]) / sw).min((rect[3] - rect[1]) / sh);
    let (w, h) = (sw * k, sh * k);
    let r = [rect[0] + (rect[2] - rect[0] - w) / 2.0, rect[1] + (rect[3] - rect[1] - h) / 2.0, rect[0] + (rect[2] - rect[0] + w) / 2.0, rect[1] + (rect[3] - rect[1] + h) / 2.0];
    let new_ref = std::cell::Cell::new(None);
    edit_each_saved(
        "annotate sign",
        &a.files,
        g,
        |_, doc| {
            let page = page_of(doc.page_count(), a.page)?;
            let (id, date) = annots::stamp();
            let OpResult::Annot(annot) = doc.apply(Op::AddSignature { page, rect: r, sig: sig.clone(), id, date }).map_err(Fail::from)? else {
                return Err(Fail::usage("not a signature"));
            };
            new_ref.set(Some(annot));
            Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "rect": r.map(|v| (v * 100.0).round() / 100.0)}), vec![]))
        },
        |saved, details| {
            if let Some(r) = new_ref.take() {
                let (num, gn) = saved.saved_ref(r);
                details["id"] = serde_json::json!(format!("{num} {gn}"));
            }
        },
    )
}

fn parse_xy(s: &str, what: &str) -> Result<[f64; 2], Fail> {
    match nums(s, what)?[..] {
        [x, y] => Ok([x, y]),
        _ => Err(Fail::usage(format!("{what} `{s}` takes x,y"))),
    }
}

fn shape_of(a: &AnnotateAddArgs) -> Result<Shape, Fail> {
    let kind = a.kind.to_ascii_lowercase();
    let rects = || -> Result<Vec<[f64; 4]>, Fail> {
        let mut v = Vec::new();
        for q in &a.quads {
            v.push(box_of(q, "--quads")?);
        }
        if v.is_empty() && let Some(b) = &a.rect {
            v.push(box_of(b, "--box")?);
        }
        Ok(v)
    };
    let pts = || -> Result<Vec<[f64; 2]>, Fail> {
        let mut v = Vec::new();
        for p in &a.points {
            v.push(parse_xy(p, "--points")?);
        }
        Ok(v)
    };
    let from = || a.from.as_deref().map(|s| parse_xy(s, "--from")).transpose()?.ok_or_else(|| Fail::usage("a line or arrow needs --from x,y"));
    let to = || a.to.as_deref().map(|s| parse_xy(s, "--to")).transpose()?.ok_or_else(|| Fail::usage("a line or arrow needs --to x,y"));
    let boxed = || a.rect.as_deref().map(|s| box_of(s, "--box")).transpose()?.ok_or_else(|| Fail::usage(format!("a {kind} needs --box x,y,w,h")));
    let ending = |s: &Option<String>, what: &str| -> Result<LineEnding, Fail> {
        match s {
            None => Ok(LineEnding::None),
            Some(v) => LineEnding::parse(v).ok_or_else(|| Fail::usage(format!("{what} `{v}` is not one of none, open_arrow, closed_arrow, square, circle, diamond, butt, slash"))),
        }
    };
    Ok(match kind.as_str() {
        "highlight" | "underline" | "strike" | "strikeout" | "squiggly" => {
            let rs = rects()?;
            if rs.is_empty() {
                return Err(Fail::usage(format!("a {kind} needs --box or --quads")));
            }
            match kind.as_str() {
                "highlight" => Shape::Highlight(rs),
                "underline" => Shape::Underline(rs),
                "squiggly" => Shape::Squiggly(rs),
                _ => Shape::StrikeOut(rs),
            }
        }
        "note" => Shape::Note(match (&a.at, &a.rect) {
            (Some(at), _) => parse_xy(at, "--at")?,
            (None, Some(b)) => {
                let r = box_of(b, "--box")?;
                [r[0], r[1]]
            }
            _ => return Err(Fail::usage("a note needs --at x,y")),
        }),
        "ink" => {
            let p = pts()?;
            if p.is_empty() {
                return Err(Fail::usage("ink needs --points x,y;x,y"));
            }
            Shape::Ink(vec![p])
        }
        "square" | "rect" | "rectangle" => Shape::Square(boxed()?),
        "circle" | "ellipse" => Shape::Circle(boxed()?),
        "caret" => Shape::Caret(match (&a.rect, &a.at) {
            (Some(b), _) => box_of(b, "--box")?,
            (None, Some(at)) => {
                let [x, y] = parse_xy(at, "--at")?;
                [x, y, x + 10.0, y + 10.0]
            }
            _ => return Err(Fail::usage("a caret needs --box or --at")),
        }),
        "line" => Shape::Line { from: from()?, to: to()?, start_end: ending(&a.start_end, "--start-end")?, end_end: ending(&a.end_end, "--end-end")? },
        "arrow" => Shape::Arrow(from()?, to()?),
        "polygon" | "polyline" => {
            let p = pts()?;
            if p.len() < 3 {
                return Err(Fail::usage(format!("a {kind} needs --points x,y;x,y;x,y (three or more)")));
            }
            if kind == "polygon" { Shape::Polygon(p) } else { Shape::PolyLine(p) }
        }
        "freetext" | "text" | "textbox" => {
            if a.text.as_deref().is_none_or(str::is_empty) {
                return Err(Fail::usage("a text box needs --text"));
            }
            let align = match a.align.as_deref() {
                None => None,
                Some("left") => Some(0),
                Some("center" | "centre" | "middle") => Some(1),
                Some("right") => Some(2),
                Some(other) => return Err(Fail::usage(format!("--align `{other}` is not left, center or right"))),
            };
            Shape::FreeText {
                rect: boxed()?,
                size: a.size.unwrap_or(12.0).clamp(4.0, 144.0),
                align,
                border_color: a.border_color.as_deref().map(rgb).transpose()?.flatten(),
                fill_color: a.fill.as_deref().map(rgb).transpose()?.flatten(),
                font: font_spec(&a.font, &a.font_file, a.font_index)?,
                fit: a.fit,
            }
        }
        other => return Err(Fail::usage(format!("--type `{other}` is not highlight, underline, strike, squiggly, note, ink, square, circle, line, arrow, polygon, polyline, caret or freetext"))),
    })
}

fn markup_of(doc: &EditDoc, page: usize, a: &AnnotateAddArgs) -> Result<Markup, Fail> {
    let shape = shape_of(a)?;
    // Text marks are translucent (highlights most of all); a note's icon is opaque.
    let light = matches!(shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_) | Shape::Squiggly(_));
    let color = match a.color.as_deref().map(rgb).transpose()? {
        Some(Some(c)) => c,
        _ if light || matches!(shape, Shape::Note(_)) => [1.0, 0.85, 0.2],
        _ if matches!(shape, Shape::FreeText { .. }) => [0.0, 0.0, 0.0],
        _ => [0.85, 0.15, 0.1],
    };
    let fill_color = match &shape {
        Shape::FreeText { fill_color, .. } => *fill_color,
        _ => a.fill.as_deref().map(rgb).transpose()?.flatten(),
    };
    let mut m = Markup {
        shape,
        color,
        opacity: a.opacity.unwrap_or(if light { 0.4 } else { 1.0 }).clamp(0.0, 1.0),
        width: a.width.unwrap_or(2.0).clamp(0.25, 48.0),
        contents: a.text.clone(),
        fill_color,
        dash: match &a.dash {
            None => Vec::new(),
            Some(s) => nums(s, "--dash")?.into_iter().filter(|d| *d > 0.0).map(|d| d.min(240.0)).collect(),
        },
        author: a.author.clone(),
        subject: a.subject.clone(),
        in_reply_to: None,
        flags: a.flags.as_deref().map(annots::parse_annot_flags).transpose().map_err(Fail::from)?,
        ocg: None,
        open: a.open.unwrap_or(false),
        insert_at: None,
    };
    if let Some(id) = &a.reply_to {
        let r = obj_id(id)?;
        if annots::place(doc, page, r).is_none() {
            return Err(Fail::usage(format!("no annotation {id} on page {}", page + 1)));
        }
        m.in_reply_to = Some(r);
    }
    if let Some(layer) = &a.layer {
        m.ocg = Some(layers::find_layer(doc, layer).map_err(Fail::from)?);
    }
    Ok(m)
}


fn annotate_add(a: &AnnotateAddArgs, g: &Global) -> Result<(), Fail> {
    let new_ref = std::cell::Cell::new(None);
    edit_each_saved(
        "annotate add",
        &a.files,
        g,
        |_, doc| {
            let page = page_of(doc.page_count(), a.page)?;
            let m = markup_of(doc, page, a)?;
            let (id, date) = annots::stamp();
            let date = a.date.as_deref().map(annots::pdf_date).filter(|d| !d.is_empty()).unwrap_or(date);
            let OpResult::Annot(r) = doc.apply(Op::AddMarkup { page, markup: m.clone(), id, date }).map_err(Fail::from)? else {
                return Err(Fail::usage("not an annotation"));
            };
            new_ref.set(Some(r));
            Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "type": a.kind, "rect": annots::bounds(&m).map(|v| (v * 100.0).round() / 100.0)}), vec![]))
        },
        |saved, details| {
            if let Some(r) = new_ref.take() {
                let (num, gn) = saved.saved_ref(r);
                details["id"] = serde_json::json!(format!("{num} {gn}"));
            }
        },
    )
}

fn find_annot(doc: &EditDoc, page: usize, annot: Ref) -> Result<annots::PageAnnot, Fail> {
    annots::list(doc, page).map_err(Fail::from)?.into_iter().find(|a| a.annot == annot).ok_or_else(|| Fail::usage(format!("no annotation {} on page {}", id_of(annot), page + 1)))
}

fn annotate_edit(a: &AnnotateEditArgs, g: &Global) -> Result<(), Fail> {
    let annot = obj_id(&a.id)?;
    edit_each("annotate edit", &a.files, g, |_, doc| {
        let page = page_of(doc.page_count(), a.page)?;
        let found = find_annot(doc, page, annot)?;
        let mut m = found.markup.ok_or_else(|| Fail::usage(format!("annotation {} is a kind this editor doesn't change; it can be deleted", a.id)))?;
        if let Some(t) = &a.text {
            m.contents = Some(t.clone());
        }
        if let Some(c) = &a.color {
            m.color = rgb(c)?.unwrap_or(m.color);
        }
        if let Some(f) = &a.fill {
            m.fill_color = rgb(f)?;
            // A text box keeps its background in its shape (it is drawn behind its words).
            if let Shape::FreeText { fill_color, .. } = &mut m.shape {
                *fill_color = m.fill_color;
            }
        }
        if let Some(o) = a.opacity {
            m.opacity = o.clamp(0.0, 1.0);
        }
        if let Some(w) = a.width {
            m.width = w.clamp(0.25, 48.0);
        }
        if let Some(b) = &a.rect {
            let to = box_of(b, "--box")?;
            let d = [to[0] - found.rect[0], to[1] - found.rect[1]];
            let same = (to[2] - to[0] - (found.rect[2] - found.rect[0])).abs() < 0.01 && (to[3] - to[1] - (found.rect[3] - found.rect[1])).abs() < 0.01;
            m.shape = if same { m.shape.shifted(d) } else { m.shape.fitted(found.rect, to).or_else(|| m.shape.shifted(d)) }.ok_or_else(|| Fail::usage("a text mark belongs to its text: delete it and mark the text where you want it"))?;
        }
        if let Some(x) = &a.author {
            m.author = Some(x.clone());
        }
        if let Some(x) = &a.subject {
            m.subject = Some(x.clone());
        }
        if let Some(o) = a.open {
            m.open = o;
        }
        if let Some(f) = &a.flags {
            m.flags = Some(annots::parse_annot_flags(f).map_err(Fail::from)?);
        }
        if let Some(layer) = &a.layer {
            m.ocg = Some(layers::find_layer(doc, layer).map_err(Fail::from)?);
        }
        if let Some(fs) = font_spec(&a.font, &a.font_file, a.font_index)? {
            match &mut m.shape {
                Shape::FreeText { font, .. } => *font = Some(fs),
                _ => return Err(Fail::usage("--font is for a text box")),
            }
        }
        let date = a.date.as_deref().map(annots::pdf_date).filter(|d| !d.is_empty()).unwrap_or_else(|| annots::stamp().1);
        doc.apply(Op::EditMarkup { page, annot, markup: m, date }).map_err(Fail::from)?;
        Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "id": a.id}), vec![]))
    })
}

fn annotate_delete(a: &AnnotateDeleteArgs, g: &Global) -> Result<(), Fail> {
    let mut refs = Vec::new();
    for id in &a.ids {
        refs.push(obj_id(id)?);
    }
    edit_each("annotate delete", &a.files, g, |_, doc| {
        let page = page_of(doc.page_count(), a.page)?;
        let items: Vec<(usize, Ref)> = refs.iter().map(|r| (page, *r)).collect();
        doc.apply(Op::DeleteAnnots { items }).map_err(Fail::from)?;
        Ok((SaveOptions::default(), serde_json::json!({"page": a.page, "deleted": refs.len()}), vec![]))
    })
}