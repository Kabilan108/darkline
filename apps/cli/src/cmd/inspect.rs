//! Structure reports: outline, links, annotations, forms, attachments, fonts, layers.

use crate::Global;
use crate::input::{Common, Docs, Input, parse_pages};
use crate::out::{Fail, line, note, print_json, schema};
use clap::Args;
use reader_core::{Point, Rect};
use reader_ops::inspect::{Annotation, Attachment, Field, FontInfo, Layer, LayerConfig, Link, OutlineEntry};
use schemars::JsonSchema;
use serde::Serialize;

/// The text whose characters' centres fall inside `areas`, in reading order.
pub fn text_under(input: &Input, page: usize, areas: &[[f32; 4]]) -> Option<String> {
    let tp = input.doc().ok()?.text_page(page).ok()?;
    let rects: Vec<Rect> = areas.iter().map(|a| Rect::new(a[0] - 0.5, a[1] - 0.5, a[2] + 0.5, a[3] + 0.5)).collect();
    let inside = |p: Point| rects.iter().any(|r| r.contains(p));
    let mut s = String::new();
    let mut last_line = None;
    for (i, c) in tp.chars.iter().enumerate() {
        if !inside(c.quad.bbox().center()) {
            continue;
        }
        let l = tp.line_of(i);
        if last_line.is_some() && l != last_line && !s.ends_with(' ') {
            s.push(' ');
        }
        last_line = l;
        s.push(c.c);
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

// ---- outline ----

#[derive(Args, Debug)]
#[command(args_conflicts_with_subcommands = true, subcommand_negates_reqs = true)]
pub struct OutlineArgs {
    #[command(subcommand)]
    pub action: Option<super::outline::OutlineAction>,
    #[command(flatten)]
    pub docs: Docs,
    /// One entry per line with its depth, instead of a tree.
    #[arg(long)]
    pub flat: bool,
}

#[derive(Serialize, JsonSchema)]
struct FlatEntry {
    level: usize,
    #[serde(flatten)]
    entry: OutlineEntry,
}

/// `reader.outline/1`
#[derive(Serialize, JsonSchema)]
pub struct OutlineDoc {
    schema: String,
    file: String,
    count: usize,
    /// The tree (or, with `--flat`, the list).
    #[schemars(with = "Vec<serde_json::Value>")]
    entries: serde_json::Value,
}

fn count(e: &[OutlineEntry]) -> usize {
    e.iter().map(|e| 1 + count(&e.children)).sum()
}

fn flatten(e: Vec<OutlineEntry>, level: usize, out: &mut Vec<FlatEntry>) {
    for mut x in e {
        let kids = std::mem::take(&mut x.children);
        out.push(FlatEntry { level, entry: x });
        flatten(kids, level + 1, out);
    }
}

pub fn outline(a: &OutlineArgs, g: &Global) -> Result<(), Fail> {
    if let Some(action) = &a.action {
        return super::outline::run(action, g);
    }
    a.docs.each(g.json, |input| {
        let tree = input.inspector()?.outline();
        let n = count(&tree);
        let mut flat = Vec::new();
        flatten(tree.clone(), 0, &mut flat);
        if g.json {
            let entries = if a.flat { serde_json::to_value(&flat) } else { serde_json::to_value(&tree) }.unwrap_or_default();
            return print_json(&OutlineDoc { schema: schema("outline"), file: input.name.clone(), count: n, entries });
        }
        if flat.is_empty() {
            note(format!("{}: no outline", input.name));
        }
        for f in flat {
            let page = f.entry.page.map(|p| format!("  p.{p}")).unwrap_or_default();
            let uri = f.entry.action.as_ref().and_then(|a| a.uri.clone()).map(|u| format!("  <{u}>")).unwrap_or_default();
            line(format!("{}{}{page}{uri}", "  ".repeat(f.level), f.entry.title))?;
        }
        Ok(())
    })
}

// ---- links ----

#[derive(Args, Debug)]
pub struct LinksArgs {
    #[command(flatten)]
    pub common: Common,
    /// Leave out the text under each link (saves extracting the page's text).
    #[arg(long)]
    pub no_text: bool,
}

/// `reader.links/1`
#[derive(Serialize, JsonSchema)]
pub struct LinksDoc {
    schema: String,
    file: String,
    count: usize,
    links: Vec<Link>,
}

pub fn links(a: &LinksArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let insp = input.inspector()?;
        let pages = a.common.pages(input)?;
        let per = crate::out::par_map(&pages, g.threads, |&p| -> Result<Vec<Link>, Fail> {
            let mut v = insp.links(p)?;
            if !a.no_text {
                for l in &mut v {
                    l.text = text_under(input, p, &[l.rect]);
                }
            }
            Ok(v)
        });
        let mut all = Vec::new();
        for v in per {
            all.extend(v?);
        }
        if g.json {
            return print_json(&LinksDoc { schema: schema("links"), file: input.name.clone(), count: all.len(), links: all });
        }
        for l in &all {
            let target = match (&l.action.uri, &l.action.dest, &l.action.file) {
                (Some(u), _, _) => u.clone(),
                (_, Some(d), None) => d.page.map(|p| format!("page {p}")).or_else(|| d.name.clone()).unwrap_or_else(|| "?".into()),
                (_, _, Some(f)) => format!("{f} ({})", l.action.kind),
                _ if l.action.kind == "set_ocg_state" => l
                    .action
                    .ocg_state
                    .as_ref()
                    .map(|steps| steps.iter().map(|s| format!("{} {}", s.op, s.layers.join(", "))).collect::<Vec<_>>().join("; "))
                    .unwrap_or_else(|| "set layers".into()),
                _ => l.action.kind.clone(),
            };
            line(format!("page {}: {} -> {target}", l.page, l.text.as_deref().unwrap_or("")))?;
        }
        Ok(())
    })
}

// ---- annotations ----

#[derive(Args, Debug)]
pub struct AnnotationsArgs {
    #[command(flatten)]
    pub common: Common,
    /// Only these subtypes, comma-separated (`Highlight,Text,FreeText`); case-insensitive.
    #[arg(long = "type", value_delimiter = ',', value_name = "TYPES")]
    pub types: Vec<String>,
    /// Leave out each annotation's raw dictionary.
    #[arg(long)]
    pub no_raw: bool,
    /// Leave out widgets (form fields; `forms` reports them better) and popups.
    #[arg(long)]
    pub markup_only: bool,
    /// Decode 3D models to report their meshes, vertices, triangles and bounds (slow on big ones).
    #[arg(long)]
    pub decode: bool,
}

/// `reader.annotations/1`
#[derive(Serialize, JsonSchema)]
pub struct AnnotationsDoc {
    schema: String,
    file: String,
    count: usize,
    annotations: Vec<Annotation>,
}

pub fn annotations(a: &AnnotationsArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let insp = input.inspector()?;
        let pages = a.common.pages(input)?;
        let per = crate::out::par_map(&pages, g.threads, |&p| -> Result<Vec<Annotation>, Fail> {
            let mut v = insp.annotations(p)?;
            v.retain(|x| a.types.is_empty() || a.types.iter().any(|t| t.eq_ignore_ascii_case(&x.subtype)));
            if a.markup_only {
                v.retain(|x| !matches!(x.subtype.as_str(), "Widget" | "Popup" | "Link"));
            }
            if a.decode && v.iter().any(|x| x.subtype == "3D") {
                let decoded = insp.models_3d(p, true).unwrap_or_default();
                for x in &mut v {
                    if x.subtype == "3D"
                        && let Some(report) = decoded.iter().find(|m| m.index == x.index)
                    {
                        x.model = Some(report.model.clone());
                    }
                }
            }
            for x in &mut v {
                if matches!(x.subtype.as_str(), "Highlight" | "Underline" | "StrikeOut" | "Squiggly") {
                    let areas: Vec<[f32; 4]> = if x.quads.is_empty() {
                        vec![x.rect]
                    } else {
                        x.quads.iter().map(|q| {
                            let xs = q.map(|p| p[0]);
                            let ys = q.map(|p| p[1]);
                            [xs.iter().cloned().fold(f32::INFINITY, f32::min), ys.iter().cloned().fold(f32::INFINITY, f32::min), xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max), ys.iter().cloned().fold(f32::NEG_INFINITY, f32::max)]
                        }).collect()
                    };
                    x.text = text_under(input, p, &areas);
                }
                if a.no_raw {
                    x.raw = serde_json::Value::Null;
                }
            }
            Ok(v)
        });
        let mut all = Vec::new();
        for v in per {
            all.extend(v?);
        }
        if g.json {
            return print_json(&AnnotationsDoc { schema: schema("annotations"), file: input.name.clone(), count: all.len(), annotations: all });
        }
        for x in &all {
            let what = x.text.as_deref().or(x.contents.as_deref()).or(x.field.as_deref()).unwrap_or("");
            let who = x.author.as_deref().map(|a| format!(" ({a})")).unwrap_or_default();
            let model = x.model.as_ref().map_or(String::new(), |m| {
                let format = m.format.as_deref().unwrap_or("unknown");
                let default = m.default_view.as_deref().map(|v| format!(", {v:?}")).unwrap_or_default();
                let scene = m.scene.as_ref().map(|s| format!(", {} triangles", s.triangles)).unwrap_or_default();
                format!(" [3D {format}, {} views{default}{scene}]", m.view_count)
            });
            line(format!("page {} {:<10} [{:.0} {:.0} {:.0} {:.0}]{who} {what}{model}", x.page, x.subtype, x.rect[0], x.rect[1], x.rect[2], x.rect[3]))?;
        }
        Ok(())
    })
}

// ---- forms ----

#[derive(Args, Debug)]
pub struct FormsArgs {
    #[command(flatten)]
    pub docs: Docs,
    /// Only fields with a widget on these pages (1-based): `2`, `1-3`, `all` (default).
    #[arg(short = 'p', long = "pages", visible_alias = "page", value_name = "PAGES")]
    pub pages: Option<String>,
    /// Only fields that have a value.
    #[arg(long)]
    pub filled: bool,
}

/// `reader.forms/1`
#[derive(Serialize, JsonSchema)]
pub struct FormsDoc {
    schema: String,
    file: String,
    count: usize,
    xfa: bool,
    need_appearances: bool,
    signatures_exist: bool,
    fields: Vec<Field>,
}

pub fn forms(a: &FormsArgs, g: &Global) -> Result<(), Fail> {
    a.docs.each(g.json, |input| {
        let selected = a.pages.as_deref().map(|s| parse_pages(s, input.page_count()?, false)).transpose()?;
        let mut f = input.inspector()?.form();
        if let Some(pages) = &selected {
            // A field shows where any of its widgets does; keep only those pages' widgets too.
            for x in &mut f.fields {
                x.widgets.retain(|w| w.page.is_some_and(|p| p >= 1 && pages.contains(&(p - 1))));
            }
            f.fields.retain(|x| !x.widgets.is_empty());
        }
        if a.filled {
            f.fields.retain(|x| x.value.as_ref().is_some_and(|v| !matches!(v.as_str(), Some("") | Some("Off"))));
        }
        if g.json {
            return print_json(&FormsDoc { schema: schema("forms"), file: input.name.clone(), count: f.fields.len(), xfa: f.xfa, need_appearances: f.need_appearances, signatures_exist: f.signatures_exist, fields: f.fields });
        }
        if f.fields.is_empty() {
            note(format!("{}: no form fields", input.name));
        }
        for x in &f.fields {
            let v = x.value.as_ref().map(|v| match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            });
            let page = x.widgets.first().and_then(|w| w.page).map(|p| format!(" p.{p}")).unwrap_or_default();
            line(format!("{} ({}{page}) = {}", x.name, x.kind, v.unwrap_or_default()))?;
        }
        Ok(())
    })
}

// ---- attachments ----

#[derive(Args, Debug)]
pub struct AttachmentsArgs {
    #[command(flatten)]
    pub docs: Docs,
    /// Extract into this directory (created if missing), under each file's own name.
    #[arg(long, value_name = "DIR")]
    pub extract: Option<String>,
    /// Only these attachments (1-based, as listed); repeat or comma-separate.
    #[arg(long, value_delimiter = ',')]
    pub index: Vec<usize>,
    /// Write the one selected attachment's bytes to stdout (with --index N).
    #[arg(long, conflicts_with = "extract")]
    pub stdout: bool,
}

#[derive(Serialize, JsonSchema)]
struct Extracted {
    index: usize,
    path: String,
    bytes: u64,
}

/// `reader.attachments/1`
#[derive(Serialize, JsonSchema)]
pub struct AttachmentsDoc {
    schema: String,
    file: String,
    count: usize,
    attachments: Vec<Attachment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extracted: Vec<Extracted>,
}

/// A file name that stays inside the target directory, and is a file on every system: Windows
/// drops trailing dots and spaces (two names would land on one file) and opens a device for
/// `CON`, `NUL`, `COM1` and the like (with any extension, before Windows 11).
pub fn safe_name(name: &str, fallback: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    // Cc controls and Windows-reserved chars only aren't enough: bidi format controls (Cf) survive is_control() and flip how a file manager shows the extension.
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).to_string();
    if clean.is_empty() {
        return fallback.to_string();
    }
    let stem = clean.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if device { format!("_{clean}") } else { clean }
}

pub fn attachments(a: &AttachmentsArgs, g: &Global) -> Result<(), Fail> {
    a.docs.each(g.json, |input| {
        let insp = input.inspector()?;
        let mut list = insp.attachments();
        if !a.index.is_empty() {
            for i in &a.index {
                if *i == 0 || *i > list.len() {
                    return Err(Fail::usage(format!("attachment {i} doesn't exist (the document has {})", list.len())));
                }
            }
            list.retain(|x| a.index.contains(&x.index));
        }
        if a.stdout {
            if list.len() != 1 {
                return Err(Fail::usage("--stdout writes one attachment; pick it with --index N"));
            }
            return crate::out::emit(&insp.attachment_bytes(list[0].index)?);
        }
        let mut extracted = Vec::new();
        if let Some(dir) = &a.extract {
            crate::confine::write(dir)?;
            std::fs::create_dir_all(dir).map_err(|e| Fail::io(format!("{dir}: {e}")))?;
            let mut used = std::collections::HashSet::new();
            for x in &list {
                let bytes = insp.attachment_bytes(x.index)?;
                let mut name = safe_name(&x.filename, &format!("attachment-{}", x.index));
                if !used.insert(name.clone()) {
                    name = format!("{}-{name}", x.index);
                    used.insert(name.clone());
                }
                let path = std::path::Path::new(dir).join(&name).to_string_lossy().into_owned();
                crate::write::write_file(&path, &bytes)?;
                extracted.push(Extracted { index: x.index, path, bytes: bytes.len() as u64 });
            }
        }
        if g.json {
            return print_json(&AttachmentsDoc { schema: schema("attachments"), file: input.name.clone(), count: list.len(), attachments: list, extracted });
        }
        if list.is_empty() {
            note(format!("{}: no attachments", input.name));
        }
        for x in &list {
            let page = x.page.map(|p| format!(" (page {p})")).unwrap_or_default();
            line(format!("{:>3}  {:<40} {:>10} bytes  {}{page}", x.index, x.filename, x.size.unwrap_or(0), x.mime.as_deref().unwrap_or("")))?;
        }
        for e in &extracted {
            line(format!("extracted {} ({} bytes)", e.path, e.bytes))?;
        }
        Ok(())
    })
}

// ---- fonts ----

#[derive(Args, Debug)]
pub struct FontsArgs {
    #[command(flatten)]
    pub common: Common,
}

/// `reader.fonts/1`
#[derive(Serialize, JsonSchema)]
pub struct FontsDoc {
    schema: String,
    file: String,
    count: usize,
    fonts: Vec<FontInfo>,
}

pub fn fonts(a: &FontsArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let pages = a.common.pages(input)?;
        let fonts = input.inspector()?.fonts(&pages);
        if g.json {
            return print_json(&FontsDoc { schema: schema("fonts"), file: input.name.clone(), count: fonts.len(), fonts });
        }
        line(format!("{:<40} {:<10} {:<9} {:<8} {:<22} {:<4} pages", "name", "type", "embedded", "subset", "encoding", "uni"))?;
        for f in &fonts {
            let emb = if f.embedded { f.format.clone().unwrap_or_default() } else if f.standard { "standard".into() } else { "no".into() };
            let pages = if f.pages.len() > 6 { format!("{}-{} ({})", f.pages[0], f.pages[f.pages.len() - 1], f.pages.len()) } else { f.pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",") };
            line(format!("{:<40} {:<10} {:<9} {:<8} {:<22} {:<4} {pages}", f.name, f.cid_type.as_deref().unwrap_or(&f.kind), emb, if f.subset { "yes" } else { "no" }, f.encoding.as_deref().unwrap_or("-"), if f.to_unicode { "yes" } else { "no" }))?;
        }
        Ok(())
    })
}

// ---- layers ----

#[derive(Args, Debug)]
pub struct LayersArgs {
    #[command(flatten)]
    pub docs: Docs,
}

/// `reader.layers/1`
#[derive(Serialize, JsonSchema)]
pub struct LayersDoc {
    schema: String,
    file: String,
    count: usize,
    /// The document's default configuration: base state, list mode, radio groups, order tree.
    #[serde(flatten)]
    config: LayerConfig,
    layers: Vec<Layer>,
}

pub fn layers(a: &LayersArgs, g: &Global) -> Result<(), Fail> {
    a.docs.each(g.json, |input| {
        let insp = input.inspector()?;
        let layers = insp.layers();
        let config = insp.layer_config().unwrap_or_default();
        if g.json {
            return print_json(&LayersDoc { schema: schema("layers"), file: input.name.clone(), count: layers.len(), config, layers });
        }
        if layers.is_empty() {
            note(format!("{}: no layers", input.name));
        }
        for l in &layers {
            let mut marks = Vec::new();
            if l.locked {
                marks.push("locked".to_string());
            }
            if !l.rb_groups.is_empty() {
                // 1-based, as the configuration lists them.
                marks.push(format!("radio {}", l.rb_groups.iter().map(|g| (g + 1).to_string()).collect::<Vec<_>>().join(",")));
            }
            let marks = if marks.is_empty() { String::new() } else { format!("  [{}]", marks.join(", ")) };
            line(format!("{:<6} {} {:<40} pages {}{marks}", l.id, if l.visible { "on " } else { "off" }, l.name, l.pages.len()))?;
        }
        Ok(())
    })
}

// ---- runs ----

#[derive(Args, Debug)]
pub struct RunsArgs {
    #[command(flatten)]
    pub common: Common,
}

/// `reader.runs/1`
#[derive(Serialize, JsonSchema)]
pub struct RunsDoc {
    schema: String,
    file: String,
    pages: Vec<PageRuns>,
}

#[derive(Serialize, JsonSchema)]
pub struct PageRuns {
    page: usize,
    runs: Vec<RunItem>,
}

/// A run of page text, as `edit-text` changes it: one text showing operator.
#[derive(Serialize, JsonSchema)]
pub struct RunItem {
    /// Its place among the page's runs, 1-based (what `edit-text --run` takes).
    index: usize,
    text: String,
    /// Page points from the displayed top-left: x0, y0, x1, y1.
    rect: [f64; 4],
    font: String,
    size: f64,
    /// Why it can't be edited, when it can't.
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked: Option<String>,
}

pub fn runs(a: &RunsArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let pages = a.common.pages(input)?;
        let doc = crate::cmd::edit::open(input, a.common.password.get()?)?;
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let mut out = Vec::new();
        for p in pages {
            let runs = reader_ops::edit::text::runs(&doc, p).map_err(|e| Fail::from(e).file(&input.name))?;
            let runs = runs.into_iter().map(|r| RunItem { index: r.index + 1, text: r.text, rect: r.rect.map(round), font: r.font, size: round(r.size), blocked: r.blocked }).collect();
            out.push(PageRuns { page: p + 1, runs });
        }
        if g.json {
            return print_json(&RunsDoc { schema: schema("runs"), file: input.name.clone(), pages: out });
        }
        for p in &out {
            for r in &p.runs {
                line(format!("{}:{:<5} {:<24} {:>6.2} {}{}", p.page, r.index, r.font, r.size, r.text, r.blocked.as_ref().map(|b| format!("  [{b}]")).unwrap_or_default()))?;
            }
        }
        Ok(())
    })
}

// ---- blocks ----

#[derive(Args, Debug)]
pub struct BlocksArgs {
    #[command(flatten)]
    pub common: Common,
}

/// `reader.blocks/1`
#[derive(Serialize, JsonSchema)]
pub struct BlocksDoc {
    schema: String,
    file: String,
    pages: Vec<PageBlocks>,
}

#[derive(Serialize, JsonSchema)]
pub struct PageBlocks {
    page: usize,
    blocks: Vec<BlockItem>,
}

/// A block of page text, as edits take it: a paragraph to reflow, or (`line_only` says why) lines
/// to edit one at a time.
#[derive(Serialize, JsonSchema)]
pub struct BlockItem {
    /// Its place among the page's blocks, 1-based, in reading order.
    index: usize,
    /// `paragraph`, `heading`, `caption`, `footnote` or `list`.
    kind: String,
    /// How its lines are set, when it can be edited as a paragraph.
    #[serde(skip_serializing_if = "Option::is_none")]
    align: Option<reader_ops::edit::text::Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line_only: Option<String>,
    font: String,
    size: f64,
    leading: f64,
    /// Its text as a paragraph edit of it starts from (`edit-text --block`), when it can be edited
    /// as one: its lines' joined, a word broken at a line's end by a hyphen joined by a soft hyphen.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    lines: Vec<BlockLineItem>,
}

#[derive(Serialize, JsonSchema)]
pub struct BlockLineItem {
    text: String,
    /// Page points from the displayed top-left: x0, y0, x1, y1.
    rect: [f64; 4],
    baseline: f64,
    /// Where its text starts and ends (page points), as the block's alignment is told from.
    left: f64,
    right: f64,
    /// Its runs, 1-based, as `runs` lists them.
    runs: Vec<usize>,
}

pub fn blocks(a: &BlocksArgs, g: &Global) -> Result<(), Fail> {
    a.common.each(g.json, |input| {
        let pages = a.common.pages(input)?;
        let doc = input.doc()?;
        let cancel = reader_core::CancelToken::new();
        let pass = reader_export::Pass::sample(doc, &cancel).map_err(|e| Fail::from(e).file(&input.name))?;
        let edit = crate::cmd::edit::open(input, a.common.password.get()?)?;
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let mut out = Vec::new();
        for p in pages {
            let found = reader_export::text_blocks(doc, p, &pass, &cancel).map_err(|e| Fail::from(e).file(&input.name))?;
            let rects: Vec<Vec<[f64; 4]>> = found.iter().map(|b| b.lines.iter().map(|l| [l.rect.x0 as f64, l.rect.y0 as f64, l.rect.x1 as f64, l.rect.y1 as f64]).collect()).collect();
            let text = reader_ops::edit::text::PageText::new(&edit, p).map_err(|e| Fail::from(e).file(&input.name))?;
            let checked = text.blocks(&rects);
            let tp = doc.text_page(p).map_err(|e| Fail::from(e).file(&input.name))?;
            let mut items = Vec::new();
            for (k, (b, c)) in found.iter().zip(checked).enumerate() {
                let kind = match b.kind {
                    reader_export::TextKind::Paragraph => "paragraph",
                    reader_export::TextKind::Heading => "heading",
                    reader_export::TextKind::Caption => "caption",
                    reader_export::TextKind::Footnote => "footnote",
                    reader_export::TextKind::List => "list",
                };
                let line_only = b.line_only().map(str::to_string).or_else(|| c.line_only.clone());
                let lines = b
                    .lines
                    .iter()
                    .zip(c.lines.iter().map(Some).chain(std::iter::repeat(None)))
                    .map(|(s, l)| BlockLineItem {
                        text: tp.text_range(s.chars.clone()),
                        rect: [s.rect.x0, s.rect.y0, s.rect.x1, s.rect.y1].map(|v| round(v as f64)),
                        baseline: l.map_or(0.0, |l| round(l.baseline)),
                        left: l.map_or(0.0, |l| round(l.left)),
                        right: l.map_or(0.0, |l| round(l.right)),
                        runs: l.map_or(Vec::new(), |l| l.runs.iter().map(|r| r + 1).collect()),
                    })
                    .collect();
                let text = if line_only.is_none() && c.align.is_some() { text.block_text(&rects[k]).ok() } else { None };
                items.push(BlockItem {
                    index: k + 1,
                    kind: kind.into(),
                    text,
                    align: if line_only.is_none() { c.align } else { None },
                    line_only,
                    font: c.font,
                    size: round(c.size),
                    leading: round(c.leading),
                    lines,
                });
            }
            out.push(PageBlocks { page: p + 1, blocks: items });
        }
        if g.json {
            return print_json(&BlocksDoc { schema: schema("blocks"), file: input.name.clone(), pages: out });
        }
        for p in &out {
            for b in &p.blocks {
                let how = match (&b.align, &b.line_only) {
                    (Some(a), _) => format!("{a:?}").to_lowercase(),
                    (None, Some(w)) => format!("lines: {w}"),
                    _ => String::new(),
                };
                let first = b.lines.first().map(|l| l.text.chars().take(50).collect::<String>()).unwrap_or_default();
                line(format!("{}:{:<4} {:<9} {:>2} lines  {:<40} {first}", p.page, b.index, b.kind, b.lines.len(), how))?;
            }
        }
        Ok(())
    })
}

// ---- destinations ----

#[derive(Args, Debug)]
pub struct DestinationsArgs {
    #[command(flatten)]
    pub docs: Docs,
}

/// `reader.destinations/1`
#[derive(Serialize, JsonSchema)]
pub struct DestinationsDoc {
    schema: String,
    file: String,
    count: usize,
    destinations: Vec<reader_ops::inspect::NamedDestInfo>,
}

pub fn destinations(a: &DestinationsArgs, g: &Global) -> Result<(), Fail> {
    a.docs.each(g.json, |input| {
        let list = input.inspector()?.destinations();
        if g.json {
            return print_json(&DestinationsDoc { schema: schema("destinations"), file: input.name.clone(), count: list.len(), destinations: list });
        }
        if list.is_empty() {
            note(format!("{}: no named destinations", input.name));
        }
        for d in &list {
            let page = d.page.map(|p| format!("page {p}")).unwrap_or_else(|| "no page".into());
            let top = d.top.map(|t| format!("  top {t:.1}")).unwrap_or_default();
            line(format!("{} -> {page} {}{top}", d.name, d.fit.as_deref().unwrap_or("-")))?;
        }
        Ok(())
    })
}

// ---- page labels ----

#[derive(Args, Debug)]
pub struct LabelsArgs {
    #[command(flatten)]
    pub docs: Docs,
}

/// `reader.labels/1`
#[derive(Serialize, JsonSchema)]
pub struct LabelsDoc {
    schema: String,
    file: String,
    ranges: Vec<reader_ops::inspect::PageLabelRangeInfo>,
    pages: Vec<reader_ops::inspect::PageLabelInfo>,
}

pub fn labels(a: &LabelsArgs, g: &Global) -> Result<(), Fail> {
    a.docs.each(g.json, |input| {
        let (ranges, pages) = input.inspector()?.page_labels();
        if g.json {
            return print_json(&LabelsDoc { schema: schema("labels"), file: input.name.clone(), ranges, pages });
        }
        if ranges.is_empty() {
            note(format!("{}: no page labels", input.name));
        }
        for r in &ranges {
            let prefix = r.prefix.clone().unwrap_or_default();
            line(format!("from page {}: {} {prefix}{}...", r.start_page, r.style, r.start_num))?;
        }
        for p in &pages {
            line(format!("page {}: {}", p.page, p.label))?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    /// T08-F01: a bidirectional format control in an attachment's name would survive a check for
    /// `is_control()` and let a file manager show a harmless name while the file keeps another
    /// extension; every one is replaced with `_`.
    #[test]
    fn attachment_names_carry_no_bidi_format_controls() {
        let bidi = |c: char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}');
        for name in ["a\u{202E}gpj.scr", "a\u{2066}b\u{2069}\u{061C}.pdf"] {
            let safe = safe_name(name, "x");
            assert!(!safe.chars().any(bidi), "{safe:?} keeps a bidi control");
        }
    }
}