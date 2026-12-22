//! Side-by-side tables in structured exports: pages of two-column ledgers without borders, one on
//! each side of a rule down a wide gutter or one alone on a side, exported to Markdown (tables
//! found automatically and from alignment only) and to Excel after each page is added. Every ledger
//! must come out whole and on its own, and Excel must carry a table on into the next page only
//! where that page's first ledger continues it on the same side.

use crate::common;
use reader_core::{CancelToken, Document};
use reader_export::{Format, Options, Tables, export};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

const HOST: &str = "export-tables";
/// Planted in this host, not in the export: the pages are written without the rule between the
/// two ledgers, so each pair reads as one four-column table.
const BUG: &str = "side-by-side-divider-dropped";
/// Row labels: words, as a ledger's are (a column of amounts beside one isn't a ledger of its own).
const LABELS: [&str; 12] = ["North", "South", "East", "West", "Online", "Store", "Retail", "Export", "Import", "Direct", "Partner", "Mail"];
const HEADS: [[&str; 2]; 2] = [["Region", "Sales"], ["Channel", "Orders"]];
/// Where a right-hand ledger's labels start (its amounts 110 points further on); the rule is at 250.
const RIGHT_AT: [u32; 3] = [320, 340, 380];
const TOP: u32 = 700;
const STEP: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

/// A page: two ledgers of different lengths with the rule between them, or one alone on a side.
/// Lengths are body rows, under a header row.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Page {
    Pair { left: usize, right: usize, at: u32 },
    Alone { side: Side, rows: usize, at: u32 },
}

impl Page {
    /// Its ledgers in reading order: side, body rows.
    fn ledgers(&self) -> Vec<(Side, usize)> {
        match *self {
            Page::Pair { left, right, .. } => vec![(Side::Left, left), (Side::Right, right)],
            Page::Alone { side, rows, .. } => vec![(side, rows)],
        }
    }
}

/// A ledger's rows as written: the header, then a label and an amount a row.
fn rows(page: usize, side: Side, body: usize) -> Vec<Vec<String>> {
    let h = HEADS[side as usize];
    let mut out = vec![vec![h[0].to_string(), h[1].to_string()]];
    for r in 0..body {
        let label = LABELS[(page * 5 + side as usize * 7 + r) % LABELS.len()];
        let amount = (page * 131 + side as usize * 57 + r * 29) % 900 + 10;
        out.push(vec![label.to_string(), amount.to_string()]);
    }
    out
}

fn text_at(c: &mut String, x: u32, y: u32, s: &str) {
    *c += &format!("BT /F1 12 Tf {x} {y} Td ({s}) Tj ET\n");
}

/// The document of `pages`, each US Letter, without the rules when `bug`.
fn document(pages: &[Page], bug: bool) -> Vec<u8> {
    let n = pages.len();
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string()];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> >>", kids.join(" ")));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    for (p, page) in pages.iter().enumerate() {
        let mut c = String::new();
        let (at, pair) = match *page {
            Page::Pair { at, left, right } => (at, Some(left.max(right))),
            Page::Alone { at, .. } => (at, None),
        };
        if let Some(longest) = pair.filter(|_| !bug) {
            c += &format!("250 {} m 250 {} l S\n", TOP - longest as u32 * STEP - 10, TOP + 25);
        }
        for (side, body) in page.ledgers() {
            let x = if side == Side::Left { 40 } else { at };
            for (r, row) in rows(p, side, body).iter().enumerate() {
                text_at(&mut c, x, TOP - r as u32 * STEP, &row[0]);
                text_at(&mut c, x + 110, TOP - r as u32 * STEP, &row[1]);
            }
        }
        objs.push(format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>", 5 + 2 * p));
        objs.push(format!("<< /Length {} >>\nstream\n{c}endstream", c.len()));
    }
    common::pdf(&objs)
}

/// Markdown's tables: each its rows' cells, the header's rule left out.
fn md_tables(md: &str) -> Vec<Vec<Vec<String>>> {
    let mut out: Vec<Vec<Vec<String>>> = Vec::new();
    let mut open = false;
    for line in md.lines() {
        let Some(inner) = line.trim().strip_prefix('|').and_then(|l| l.strip_suffix('|')) else {
            open = false;
            continue;
        };
        let cells: Vec<String> = inner.split('|').map(|c| c.trim().to_string()).collect();
        if cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':'))) {
            continue;
        }
        if !open {
            out.push(Vec::new());
            open = true;
        }
        out.last_mut().unwrap().push(cells);
    }
    out
}

/// The ledgers as Markdown should give them, page by page.
fn want_md(pages: &[Page]) -> Vec<Vec<Vec<String>>> {
    pages.iter().enumerate().flat_map(|(p, page)| page.ledgers().into_iter().map(move |(side, body)| rows(p, side, body))).collect()
}

/// Excel's sheets as rows each: a ledger runs on from the page before when that page's last ledger
/// is on the same side as this page's first (the same columns, nothing between), its repeated
/// header dropped; ledgers on opposite sides never join.
fn want_sheets(pages: &[Page]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut last: Option<Side> = None;
    for page in pages {
        for (k, (side, body)) in page.ledgers().into_iter().enumerate() {
            if k == 0 && last == Some(side) && let Some(n) = out.last_mut() {
                *n += body;
            } else {
                out.push(body + 1);
            }
            last = Some(side);
        }
    }
    out
}

/// What the host saw: Markdown's tables found automatically and from alignment only, and each
/// Excel sheet's row count.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Exported {
    auto: Vec<Vec<Vec<String>>>,
    stream: Vec<Vec<Vec<String>>>,
    sheets: Vec<usize>,
}

fn run(doc: &Document, pages: usize, opts: Options) -> Result<Vec<u8>, Failure> {
    let mut buf = Vec::new();
    let all: Vec<usize> = (0..pages).collect();
    common::ok("export", export(doc, &all, &opts, None, &CancelToken::new(), &mut buf))?;
    Ok(buf)
}

fn sheets(xlsx: Vec<u8>) -> Result<Vec<usize>, Failure> {
    let mut zip = common::ok("xlsx-zip", zip::ZipArchive::new(std::io::Cursor::new(xlsx)))?;
    let mut out = Vec::new();
    for i in 1.. {
        let Ok(mut f) = zip.by_name(&format!("xl/worksheets/sheet{i}.xml")) else { break };
        let mut xml = String::new();
        common::ok("xlsx-sheet", f.read_to_string(&mut xml))?;
        out.push(xml.matches("<row ").count());
    }
    Ok(out)
}

pub struct ExportHost;

pub struct Trial {
    dir: std::path::PathBuf,
}

impl Host for ExportHost {
    type App = Trial;
    type Action = Vec<Page>;
    type Reply = Exported;
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Trial, Failure> {
        Ok(Trial { dir: common::trial_dir(ctx, HOST)? })
    }

    fn act(&self, t: &mut Trial, pages: Vec<Page>, ctx: &HostCtx) -> Result<Exported, Failure> {
        let path = t.dir.join("doc.pdf");
        common::ok("write", std::fs::write(&path, document(&pages, ctx.bug.as_deref() == Some(BUG))))?;
        let doc = common::ok("open", Document::open(&path))?;
        let md = |tables| -> Result<_, Failure> { Ok(md_tables(&String::from_utf8_lossy(&run(&doc, pages.len(), Options { tables, ..Default::default() })?))) };
        Ok(Exported { auto: md(Tables::Auto)?, stream: md(Tables::Stream)?, sheets: sheets(run(&doc, pages.len(), Options { format: Format::Xlsx, ..Default::default() })?)? })
    }

    fn observe(&self, _: &Trial, _: &HostCtx) -> Option<()> {
        None
    }

    fn close(&self, t: Trial, _: &HostCtx) {
        let _ = std::fs::remove_dir_all(&t.dir);
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pages: Vec<Page>,
}

pub struct ExportTables;

impl Test for ExportTables {
    type State = State;
    type Action = Page;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Side-by-side ledgers on a page, divided by a rule or alone on a side, exported to Markdown and Excel: each whole and on its own".into()),
            max_steps: Some(6),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, ExportHost)
    }

    fn state(&self) -> State {
        State::default()
    }

    fn choices(&self, _: &World<'_, State>) -> Vec<Choice<Page>> {
        let mut c = Vec::new();
        for at in RIGHT_AT {
            for left in 2..=6 {
                for right in (2..=6).filter(|r| *r != left) {
                    c.push(Choice::exact(Page::Pair { left, right, at }));
                }
            }
            for rows in 2..=6 {
                for side in [Side::Left, Side::Right] {
                    c.push(Choice::exact(Page::Alone { side, rows, at }).weight(2));
                }
            }
        }
        c
    }

    fn act(&self, w: &mut World<'_, State>, page: Page) -> Result<(), Failure> {
        w.state.pages.push(page);
        w.send(HOST, w.state.pages.clone());
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, _: &Sent, reply: Value) -> Result<(), Failure> {
        let got: Exported = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        let pages = &w.state.pages;
        let want = want_md(pages);
        expect_eq!("markdown-ledgers-whole-and-alone", got.auto, want);
        expect_eq!("markdown-stream-ledgers-whole-and-alone", got.stream, want);
        expect_eq!("excel-sheets-join-same-side-only", got.sheets, want_sheets(pages));
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(ExportTables)]
}
