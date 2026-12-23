//! Markdown: CommonMark with GFM tables and footnotes.

use crate::model::{Block, Link, Span};
use crate::Options;
use reader_core::DocInfo;
#[cfg(feature = "files")]
use crate::{ImageWriter, doc, files::DrawingPage};
#[cfg(feature = "files")]
use reader_core::{CancelToken, Document, Error, Result};

#[cfg(feature = "files")]
fn figure_caption(spans: &[Span], allow_pipe: bool) -> Option<String> {
    if !spans.first()?.text.trim_start().starts_with('F') {
        return None;
    }
    let text: String = spans.iter().flat_map(|s| s.text.chars()).take(81).collect();
    let numbered = text.split_whitespace().take(2).any(|w| w.contains(|c: char| c.is_ascii_digit()));
    let pipe = allow_pipe && text.split_once('|').is_some_and(|(lead, _)| doc::caption(lead.trim_end()));
    if !numbered || !(doc::caption(&text) || pipe) {
        return None;
    }
    // Captions sometimes run into a body paragraph. Prefer a complete first
    // sentence for the description, after the figure number.
    if let Some((i, _)) = text.match_indices(". ").find(|&(i, _)| {
        text[..i].split_whitespace().skip(2).last().is_some_and(|w| w.chars().count() > 2) && text[i + 2..].starts_with(char::is_uppercase)
    }) {
        return Some(text[..=i].to_string());
    }
    Some(if text.chars().count() > 80 { format!("{}…", text.chars().take(79).collect::<String>().trim_end()) } else { text })
}

/// Add saved drawings to the finished flow. A diagram's labels can look like a table, and
/// a table can include prose from the next column. Never remove either to make room for it.
#[cfg(feature = "files")]
pub(crate) fn drawings(doc: &Document, built: doc::Built, mut layouts: std::collections::HashMap<usize, Box<DrawingPage>>, writer: &dyn ImageWriter, images: &mut Vec<String>, threads: usize, cancel: &CancelToken) -> Result<Vec<Block>> {
    const MAX_CAPTIONS: usize = 12;
    let doc::Built { blocks, sources, .. } = built;
    let mut pages = blocks.iter().enumerate().filter_map(|(i, b)| match b {
        Block::Page { page, .. } => Some((i, *page)),
        _ => None,
    }).peekable();
    let mut jobs = Vec::new();
    while let Some((start, page)) = pages.next() {
        if cancel.is_cancelled() {
            return Err(Error::cancelled());
        }
        let Some(mut layout) = layouts.remove(&page) else { continue };
        let range = start + 1..pages.peek().map_or(blocks.len(), |&(i, _)| i);
        // A list of figures or index can have dozens of references on a page.
        let collect = |allow_pipe| range.clone().filter_map(|i| {
            let (Block::Caption(t) | Block::Para(t)) = &blocks[i] else { return None };
            let line = sources[i].lines.first().filter(|l| l.page == page)?;
            Some((line.rect, (i, figure_caption(t, allow_pipe)?)))
        }).take(MAX_CAPTIONS + 1).unzip();
        let (mut captions, mut at): (Vec<_>, Vec<_>) = collect(false);
        // Standalone drawings are eligible only for the original captions
        // without a saved image. Extra captions can name a labelled raster.
        layout.overlay_only = captions.is_empty() || captions.iter().zip(&at).all(|(&cap, &(i, _))| {
            matches!(blocks[i - 1], Block::Figure { path: Some(_), .. })
                && sources[i - 1].region.is_some_and(|(p, r)| p == page && layout.above(r, cap))
        });
        if captions.is_empty() && layout.labelled.is_some() {
            (captions, at) = collect(true);
        }
        if captions.len() > MAX_CAPTIONS || layout.overlay_only && !layout.labelled_above(&captions) {
            captions.clear();
        }
        // Put the preview beside the formula, before any explanation that
        // shares a paragraph with its number. If that paragraph includes
        // both the lead-in and the explanation, neither edge is safe.
        let equations: Vec<_> = layout.equations.iter().filter_map(|&rect| {
            let i = range.clone().rfind(|&i| sources[i].lines.iter().any(|l| l.page == page && rect.contains(l.rect.center())))?;
            let lines = &sources[i].lines;
            if lines.last().is_some_and(|l| l.page == page && rect.contains(l.rect.center())) {
                Some((i, rect))
            } else if lines.first().is_some_and(|l| l.page == page && rect.contains(l.rect.center())) {
                Some((i - 1, rect))
            } else {
                None
            }
        }).collect();
        if !captions.is_empty() || !equations.is_empty() {
            jobs.push((range, layout, captions, at, equations));
        }
    }
    // A 2048-square crop alone can need 16 MiB before encoding. Bound concurrent
    // renderers independently of the number of cores used to read the text.
    let results = crate::on_pages(jobs.len(), crate::page_threads(threads).min(3), cancel, |i| {
        let (_, layout, captions, _, equations) = &jobs[i];
        let drawings = if captions.is_empty() { Vec::new() } else { writer.page_drawings(doc, layout, captions, cancel)? };
        let mut saved = Vec::new();
        for (index, &(block, rect)) in equations.iter().enumerate() {
            // A nearby plot can overlap part of a formula and still omit its number.
            if !drawings.iter().any(|(_, r, _)| r.intersect(&rect) == rect)
                && let Some(path) = writer.equation_image(doc, layout.page, index, rect, cancel)?
            {
                saved.push((block, path));
            }
        }
        Ok::<_, Error>((drawings, saved))
    })?;
    let mut insert = std::collections::HashMap::new();
    let mut covered = std::collections::HashSet::new();
    let mut after = std::collections::HashMap::<_, Vec<_>>::new();
    for (n, result) in results {
        let (range, layout, _, at, _) = &jobs[n];
        let (drawings, equations) = result?;
        for (i, path) in equations {
            images.push(path.clone());
            after.entry(i).or_default().push(Block::Figure { path: Some(path), alt: "Displayed equation".into() });
        }
        for (k, rect, path) in drawings {
            let Some((i, alt)) = at.get(k) else { continue };
            let std::collections::hash_map::Entry::Vacant(slot) = insert.entry(*i) else { continue };
            images.push(path.clone());
            slot.insert(Block::Figure { path: Some(path), alt: alt.clone() });
            // The flow may already have recognised part of the drawing by its axes.
            for j in range.clone() {
                if matches!(blocks[j], Block::Figure { path: None, .. }) && let Some((p, r)) = sources[j].region
                    && p == layout.page && r.intersect(&rect).area() > 0.5 * r.area() {
                    covered.insert(j);
                }
            }
        }
    }
    if cancel.is_cancelled() {
        return Err(Error::cancelled());
    }
    if insert.is_empty() && after.is_empty() {
        return Ok(blocks);
    }
    let mut out = Vec::with_capacity(blocks.len() + insert.len());
    for (i, b) in blocks.into_iter().enumerate() {
        out.extend(insert.remove(&i));
        if !covered.contains(&i) {
            out.push(b);
        }
        if let Some(equations) = after.remove(&i) {
            out.extend(equations);
        }
    }
    Ok(out)
}

/// Characters that would be read as Markdown inside running text.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '\x60' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// The report keeps the file name. In Markdown the same name can end the image
// link, or turn part of it into a query or a fragment.
fn image_path(path: &str) -> String {
    if path.contains("://") || path.starts_with("data:") {
        return path.replace(' ', "%20");
    }
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            '\\' if cfg!(windows) => out.push('/'),
            ' ' | '(' | ')' | '#' | '?' | '%' | '<' | '>' | '\\' | '&' | '\0'..='\x1f' => out.push_str(&format!("%{:02X}", c as u8)),
            _ => out.push(c),
        }
    }
    out
}

/// A line start that would be a heading, quote, list or rule.
fn escape_start(s: String) -> String {
    let t = s.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    let numbered = digits > 0 && digits <= 9 && t[digits..].starts_with(['.', ')']) && t[digits + 1..].starts_with(' ');
    if numbered {
        let at = s.len() - t.len() + digits;
        return format!("{}\\{}", &s[..at], &s[at..]);
    }
    if t.starts_with('#') || t.starts_with("- ") || t.starts_with("+ ") || t.starts_with('=') || t == "-" || t.starts_with("---") || t.starts_with('|') || t.starts_with('~') {
        return format!("\\{t}");
    }
    s
}

/// Emphasis around a span's text, with its edge spaces outside.
fn wrap(text: &str, mark: &str) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_string();
    }
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    format!("{lead}{mark}{core}{mark}{trail}")
}

fn code_span(text: &str) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_string();
    }
    let fence = if core.contains('\x60') { "\x60\x60" } else { "\x60" };
    let pad = if core.starts_with('\x60') || core.ends_with('\x60') { " " } else { "" };
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    format!("{lead}{fence}{pad}{core}{pad}{fence}{trail}")
}

/// Inline text as Markdown.
pub(crate) fn inline(spans: &[Span]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < spans.len() {
        // A link takes the spans it covers. Only web and mail links stay links: a document's
        // javascript: or file: link would be a live one wherever the Markdown is shown.
        if let Some(Link::Uri(u)) = &spans[i].link
            && safe_link(u)
        {
            let mut j = i;
            while j < spans.len() && spans[j].link == spans[i].link {
                j += 1;
            }
            let inner = inline(&spans[i..j].iter().map(|s| Span { link: None, ..s.clone() }).collect::<Vec<_>>());
            let lead = &inner[..inner.len() - inner.trim_start().len()];
            let trail = &inner[inner.trim_end().len()..];
            out.push_str(&format!("{lead}[{}]({}){trail}", inner.trim(), u.replace(' ', "%20").replace(')', "%29")));
            i = j;
            continue;
        }
        let s = &spans[i];
        if let Some(n) = s.note {
            out.push_str(&format!("[^{n}]"));
            i += 1;
            continue;
        }
        let mut t = if s.code { code_span(&s.text) } else { escape(&s.text) };
        if !s.code {
            if s.bold && s.italic {
                t = wrap(&t, "***");
            } else if s.bold {
                t = wrap(&t, "**");
            } else if s.italic {
                t = wrap(&t, "*");
            }
        }
        out.push_str(&t);
        i += 1;
    }
    // Neighbouring emphasis closes and reopens: "**a** **b**" stays readable; "****" doesn't.
    out.replace("****", "").replace("** **", " ")
}

/// A link target Markdown may keep: http, https or mailto, with nothing a renderer might read
/// as the end of the link or a new line.
fn safe_link(u: &str) -> bool {
    let lower = u.to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|s| lower.starts_with(s) && lower.len() > s.len()) && !u.chars().any(|c| c.is_control() || c == '<' || c == '>')
}

/// A YAML double-quoted scalar: line breaks and other control characters escaped, so a title
/// can't end the front matter.
fn yaml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}') => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn cell(s: &str) -> String {
    escape(s.trim()).replace('|', "\\|").replace('\n', " ")
}

/// The document model as Markdown.
pub(crate) fn write(blocks: &[Block], opts: &Options, info: &DocInfo) -> String {
    let mut out = String::new();
    if opts.front_matter {
        out.push_str("---\n");
        let fields = [("title", &info.title), ("author", &info.author), ("subject", &info.subject), ("keywords", &info.keywords), ("created", &info.creation_date), ("modified", &info.modification_date), ("producer", &info.producer)];
        for (k, v) in fields {
            if let Some(v) = v.as_deref().filter(|v| !v.trim().is_empty()) {
                out.push_str(&format!("{k}: {}\n", yaml(v.trim())));
            }
        }
        out.push_str("---\n\n");
    }
    for b in blocks {
        let s = match b {
            Block::Page { page, empty, .. } => {
                if *empty {
                    format!("<!-- page {}: no text (a scan or a drawing; OCR reads scans) -->", page + 1)
                } else if opts.page_markers {
                    format!("<!-- page {} -->", page + 1)
                } else {
                    continue;
                }
            }
            Block::Title(t) => format!("# {}", inline(t).trim()),
            Block::Heading { level, text } => format!("{} {}", "#".repeat(*level as usize), inline(text).trim()),
            Block::Para(t) => escape_start(inline(t).trim().to_string()),
            Block::Caption(t) => escape_start(inline(t).trim().to_string()),
            Block::List { ordered, items } => {
                let mut s = String::new();
                // Each depth indents to the content of the item above it.
                let mut widths: Vec<usize> = Vec::new();
                for (depth, n, t) in items {
                    let d = *depth as usize;
                    widths.truncate(d);
                    let indent: usize = widths.iter().sum();
                    let m = match (ordered, n) {
                        (true, Some(n)) => format!("{n}. "),
                        _ => "- ".to_string(),
                    };
                    while widths.len() < d {
                        widths.push(2);
                    }
                    widths.push(m.len());
                    s.push_str(&" ".repeat(indent));
                    s.push_str(&m);
                    s.push_str(inline(t).trim());
                    s.push('\n');
                }
                s.trim_end().to_string()
            }
            Block::Code(lines) => {
                let mut fence = "\x60\x60\x60".to_string();
                while lines.iter().any(|l| l.contains(&fence)) {
                    fence.push('\x60');
                }
                format!("{fence}\n{}\n{fence}", lines.join("\n"))
            }
            Block::Table { rows, .. } => {
                let n = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                let mut s = String::new();
                for (k, r) in rows.iter().enumerate() {
                    let cells: Vec<String> = (0..n).map(|c| r.get(c).map(|t| cell(t)).unwrap_or_default()).collect();
                    s.push_str(&format!("| {} |\n", cells.join(" | ")));
                    if k == 0 {
                        s.push_str(&format!("|{}\n", " --- |".repeat(n)));
                    }
                }
                s.trim_end().to_string()
            }
            Block::Figure { path: Some(p), alt } => format!("![{}]({})", escape(alt), image_path(p)),
            Block::Figure { path: None, .. } => continue,
            Block::Footnote { n, mark, text, referenced } => {
                if *referenced {
                    format!("[^{n}]: {}", inline(text).trim())
                } else {
                    escape_start(format!("{}{}", if mark.is_empty() { String::new() } else { format!("{} ", escape(mark)) }, inline(text).trim()))
                }
            }
        };
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(&s);
        out.push('\n');
    }
    out
}
