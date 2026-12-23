//! Markdown: CommonMark with GFM tables and footnotes.

use crate::model::{Block, Link, Span};
use crate::Options;
use reader_core::DocInfo;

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

/// Markup around a span's text, with its edge spaces outside.
fn wrap(text: &str, open: &str, close: &str) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_string();
    }
    let lead = &text[..text.len() - text.trim_start().len()];
    let trail = &text[text.trim_end().len()..];
    format!("{lead}{open}{core}{close}{trail}")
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

/// A raised number touching a digit. One citation can span several links and separators.
fn raised_number(before: &[Span], rest: &[Span]) -> usize {
    let Some((base, earlier)) = before.split_last() else { return 0 };
    let digit = |c: char| c.is_ascii_digit();
    let Some(prefix) = base.text.strip_suffix(digit) else { return 0 };
    if base.code || base.note.is_some() {
        return 0;
    }
    let n = rest.iter().take_while(|s| s.sup && !s.code && s.note.is_none() && !s.text.trim().is_empty()).count();
    let run = &rest[..n];
    let text = crate::model::plain(run);
    let number = text.trim_end();
    if number.starts_with(' ') || !number.ends_with(digit) || !number.chars().all(|c| digit(c) || "+-−–,. ".contains(c)) {
        return 0;
    }
    // A lone digit above another can also be a stacked fraction, or a prime mapped to zero.
    // A change of typeface can split a base such as 10 between spans.
    let prefix = if prefix.is_empty() {
        earlier.last().filter(|s| !s.sup && !s.code && s.note.is_none()).map_or("", |s| s.text.as_str())
    } else {
        prefix
    };
    if number.len() == 1 && run[0].link.is_none() && !prefix.ends_with(digit) && !prefix.ends_with('.') {
        return 0;
    }
    n
}

/// Inline text as Markdown.
pub(crate) fn inline(spans: &[Span]) -> String {
    let mut raised_end = 0;
    let mut push = |out: &mut String, i: usize| {
        let s = &spans[i];
        if let Some(n) = s.note {
            out.push_str(&format!("[^{n}]"));
            return;
        }
        if s.code {
            out.push_str(&code_span(&s.text));
            return;
        }
        let mut t = escape(&s.text);
        let mark = match (s.bold, s.italic) {
            (true, true) => "***",
            (true, false) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        if !mark.is_empty() {
            t = wrap(&t, mark, mark);
        }
        if s.sup && i > 0 && !spans[i - 1].sup {
            raised_end = i + raised_number(&spans[..i], &spans[i..]);
        }
        if i < raised_end {
            // Page links have no Markdown destination. Keep a citation like 111,112 together,
            // but close the tag at a change in emphasis or a web link's edge.
            let plain = |s: &Span| !s.bold && !s.italic && !matches!(s.link, Some(Link::Uri(_)));
            let open = !spans[i - 1].sup || !plain(s) || !plain(&spans[i - 1]);
            let close = i + 1 == raised_end || !plain(s) || !plain(&spans[i + 1]);
            t = wrap(&t, if open { "<sup>" } else { "" }, if close { "</sup>" } else { "" });
        }
        out.push_str(&t);
    };
    let mut out = String::new();
    let mut i = 0;
    while i < spans.len() {
        // A link takes the spans it covers. Only web and mail links stay links: a document's
        // javascript: or file: link would be a live one wherever the Markdown is shown.
        if let Some(Link::Uri(u)) = &spans[i].link
            && safe_link(u)
        {
            let mut inner = String::new();
            let mut j = i;
            while j < spans.len() && spans[j].link == spans[i].link {
                push(&mut inner, j);
                j += 1;
            }
            let inner = merge(&inner);
            let lead = &inner[..inner.len() - inner.trim_start().len()];
            let trail = &inner[inner.trim_end().len()..];
            out.push_str(&format!("{lead}[{}]({}){trail}", inner.trim(), u.replace(' ', "%20").replace(')', "%29")));
            i = j;
        } else {
            push(&mut out, i);
            i += 1;
        }
    }
    merge(&out)
}

fn merge(out: &str) -> String {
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
            Block::Figure { path: Some(p), alt } => format!("![{}]({})", escape(alt), p.replace(' ', "%20")),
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
