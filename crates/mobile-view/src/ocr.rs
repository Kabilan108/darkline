//! Text in scanned pages, for a host that recognises it (`recognizes`: the browser's worker,
//! `apps/desktop/src/ocr_web.rs`). The view finds the scans among the pages on screen and names
//! those pages to the host only once one is a scan, so a text PDF never starts the recogniser or
//! fetches its models. The host hands back the pages it finished; their words are in the
//! document's own text by then, so they select, copy and find like any other. Its download, batch
//! or failure shows as a pill above the dock (`ui/ocr.rs`).
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Ocr {
    /// The document on screen once one of its pages turned out to be a scan.
    doc: Option<u64>,
    /// The host wants another frame: pages on screen are still unknown (one is analysed a frame,
    /// as the host's scheduler does), or a scan just showed and its pages aren't named yet.
    pub(super) again: bool,
    pub(super) prompt: Option<WebOcrPrompt>,
}

impl MobileView {
    /// The document and the pages on screen for the host's recogniser, from the first scan met on
    /// it; none for a document whose pages shown so far all have text of their own.
    pub fn ocr_pages(&self) -> Option<(&Document, std::ops::Range<usize>)> {
        let doc = self.doc.as_ref().filter(|doc| self.recognizes && self.ocr.doc == Some(doc.id()))?;
        Some((doc, self.shown_pages()))
    }

    /// Every open document, the active one and those in other tabs: the host forgets recognition
    /// queued for any other.
    pub fn document_ids(&self) -> Vec<u64> {
        self.doc.iter().chain(self.pages.iter().filter_map(|p| p.state.as_ref()?.doc.as_ref())).map(Document::id).collect()
    }

    /// The host's download, batch or failure, for the pill (None hides it). True when it changed.
    pub fn set_ocr_prompt(&mut self, prompt: Option<WebOcrPrompt>) -> bool {
        let changed = self.ocr.prompt != prompt;
        self.ocr.prompt = prompt;
        changed
    }

    pub fn ocr_prompt(&self) -> Option<&WebOcrPrompt> {
        self.ocr.prompt.as_ref()
    }

    /// The host recognised `pages` (document, page). Reading mode lays the page out again with its
    /// words, and a search that found nothing before looks again. True when the view changed.
    pub fn ocr_recognised(&mut self, pages: &[(u64, usize)]) -> bool {
        let Some(id) = self.doc.as_ref().map(Document::id) else { return false };
        let mine: Vec<usize> = pages.iter().filter(|(doc, _)| *doc == id).map(|(_, page)| *page).collect();
        if mine.is_empty() {
            return false;
        }
        if self.flow.as_ref().is_some_and(|flow| mine.contains(&flow.page)) {
            self.flow = None;
        }
        // Only while it has no hit (done or still walking pages it may have passed): running a
        // search with hits again would move the view to its first.
        if self.sheet == Some(Sheet::Find) && self.search.no_hits() && !self.input.text.trim().is_empty() {
            self.find_input();
        }
        true
    }

    fn shown_pages(&self) -> std::ops::Range<usize> {
        if self.reading { self.read_page..(self.read_page + 1).min(self.layout.len()) } else { self.visible() }
    }

    /// Analyse one page on screen whose kind isn't known yet (0.2–2 ms: its text is read), and
    /// note the document once a scan shows.
    pub(super) fn ocr_probe(&mut self) {
        self.ocr.again = false;
        let Some(doc) = self.doc.as_ref().filter(|doc| self.recognizes && self.ocr.doc != Some(doc.id())) else { return };
        let mut probed = false;
        for page in self.shown_pages() {
            let scan = match doc.ocr_regions_known(page) {
                Some(regions) => !regions.is_empty(),
                None if !probed => {
                    probed = true;
                    doc.ocr_regions(page).is_ok_and(|regions| !regions.is_empty())
                }
                None => {
                    self.ocr.again = true;
                    return;
                }
            };
            if scan {
                self.ocr.doc = Some(doc.id());
                self.ocr.again = true;
                return;
            }
        }
    }

    /// Before an edit's document replaces this one: the pages whose own content didn't change
    /// keep their words (as the desktop's `edit::show` does), so they aren't recognised again.
    pub(super) fn carry_ocr(&mut self, doc: &Document) {
        let Some(edit) = self.edit.as_ref().filter(|_| self.recognizes) else { return };
        let keys = edit.content_keys();
        if let Some(old) = self.doc.as_ref().filter(|old| old.id() != doc.id()) {
            // A page's words, from the first page with this content that has them (a duplicate).
            let mut first = HashMap::new();
            for (page, key) in self.content_keys.iter().enumerate() {
                if old.ocr_page(page).is_some() {
                    first.entry(*key).or_insert(page);
                }
            }
            for (page, key) in keys.iter().enumerate() {
                if let Some(words) = first.get(key).and_then(|&from| old.ocr_page(from)) {
                    let _ = doc.set_ocr(page, (*words).clone());
                }
            }
            if self.ocr.doc == Some(old.id()) {
                self.ocr.doc = Some(doc.id());
            }
        }
        self.content_keys = keys;
    }
}
