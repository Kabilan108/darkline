use super::*;
use reader_core::{PageRenderer, Size, Tile, TileJob, TileKey, TileKind};
use reader_view_core::tiles::{plan_themed, preview_key, solid_color};
use rune::Pixels;
use std::collections::{HashMap, HashSet};

const BUDGET: usize = 24 << 20;
// One 512² tile is at most 1 MiB. Limit the plan, not the cache after painting:
// evicting a still-visible tile makes the next frame immediately request it again.
const MAX_JOBS: usize = 48;
struct Shown {
    px: Option<Pixels>,
    solid: Color,
    provisional: bool,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    lent: Option<Tile>,
}

pub(super) struct Paint {
    renderer: PageRenderer,
    shown: HashMap<TileKey, Shown>,
    // A full frame for each edited page. Until its replacement is ready,
    // the page and all overlays read the same revision, including on undo.
    previous: HashMap<u32, Vec<(TileKey, Shown)>>,
    // At most one old sharp scale under the current tiles during a pinch.
    backdrop: Option<u32>,
    /// The document and layer generation last synced, whose old cached tiles are dropped.
    revision: Option<(u64, u64)>,
}

impl Default for Paint {
    fn default() -> Self {
        let renderer = PageRenderer::new(1, BUDGET);
        #[cfg(target_arch = "wasm32")]
        reader_view_core::schedule_tiles(&renderer);
        #[cfg(not(target_arch = "wasm32"))]
        renderer.set_spawner(|work| {
            let _ = rune::task::spawn("page-render", work);
        });
        Self { renderer, shown: HashMap::new(), previous: HashMap::new(), backdrop: None, revision: None }
    }
}

impl Paint {
    pub(super) fn clear(&mut self) {
        if let Some((id, _)) = self.revision.take() {
            self.renderer.want(Vec::new());
            self.renderer.forget(id);
            self.shown.clear();
            self.previous.clear();
            self.backdrop = None;
        }
    }

    pub(super) fn preview_ready(&self, doc: &Document, layout: &Layout, page: usize, theme: PageTheme) -> bool {
        let key = preview_key(layout, doc.id(), page, doc.layer_generation()).with_theme(theme);
        self.shown.contains_key(&key) || self.renderer.failed(&key)
    }

    pub(super) fn replacing(&self, page: usize) -> bool {
        self.previous.contains_key(&(page as u32))
    }

    pub(super) fn replace(&mut self, doc: &Document, layout: &Layout, sizes: &[Size], kept: impl Fn(usize) -> bool) {
        let Some((old, layers)) = self.revision else { return };
        let id = doc.id();
        let reusable = |i: usize| layers == doc.layer_generation() && kept(i);
        let pairs: Vec<_> = (0..sizes.len()).filter(|&i| reusable(i)).map(|i| (i, i)).collect();
        self.renderer.replace_doc(old, id, &pairs);
        let same_box = |i: usize| sizes.get(i).is_some_and(|s| layout.sizes.get(i) == Some(s));
        self.previous.retain(|&i, _| same_box(i as usize));
        let mut next = HashMap::with_capacity(self.shown.len());
        let mut changed = HashMap::<u32, Vec<_>>::new();
        for (k, tile) in self.shown.drain() {
            let i = k.page as usize;
            if reusable(i) {
                next.insert(TileKey { doc: id, ..k }, tile);
            } else if same_box(i) && !self.previous.contains_key(&k.page) {
                changed.entry(k.page).or_default().push((k, tile));
            }
        }
        for (page, mut old) in changed {
            old.sort_by_key(|(k, _)| Some(k.scale_q) != self.backdrop);
            self.previous.insert(page, old);
        }
        self.shown = next;
        self.revision = Some((id, doc.layer_generation()));
    }

    pub(super) fn sync(&mut self, doc: &Document, layout: &Layout, scroll: [f32; 2], viewport: [f32; 2], theme: PageTheme, active: bool) -> bool {
        let rev = (doc.id(), doc.layer_generation());
        if self.revision.is_some_and(|old| old.0 != rev.0) {
            self.clear();
        }
        self.revision = Some(rev);
        // A layer or appearance switch can change every key at once. Do not
        // clear the viewport before its new paper has any content.
        if self.shown.keys().any(|k| k.theme != theme || k.layers != rev.1) {
            let pending: HashSet<_> = self.previous.keys().copied().collect();
            for (key, tile) in self.shown.drain() {
                if !pending.contains(&key.page) {
                    self.previous.entry(key.page).or_default().push((key, tile));
                }
            }
            for (page, old) in &mut self.previous {
                if !pending.contains(page) {
                    old.sort_by_key(|(k, _)| Some(k.scale_q) != self.backdrop);
                }
            }
            self.backdrop = None;
        }
        // During a pan the already mounted textures move with the camera.
        // No new plan, allocations, LRU updates or uploads while the visible
        // pages have their previews and the renderer has nothing to drain.
        let moving = cfg!(target_arch = "wasm32") && active;
        let scale = TileKey::quantize(layout.zoom * layout.scale);
        if moving && self.backdrop != Some(scale) && !self.renderer.busy() && self.previous.is_empty()
            && self.shown.keys().all(|k| k.kind == TileKind::Preview || k.scale_q == scale || Some(k.scale_q) == self.backdrop)
            && layout.range(scroll[1], scroll[1] + viewport[1]).all(|i| self.shown.contains_key(&preview_key(layout, rev.0, i, rev.1).with_theme(theme)))
        {
            return false;
        }
        let mut p = plan_themed(doc, layout, scroll, viewport, layout.scale, theme, &|_| false);
        // Cap speculation, never the target-DPR tiles a large tablet can see.
        let limit = MAX_JOBS.max(p.vis.len() + p.tiles.len());
        if p.jobs.len() > limit {
            p.jobs.truncate(limit);
            let wanted: HashSet<_> = p.jobs.iter().map(|job| job.key).collect();
            p.show.retain(|k| wanted.contains(k));
        }
        if cfg!(target_arch = "wasm32") {
            let near = layout.range(scroll[1] - 3200., scroll[1] + viewport[1] + 3200.);
            for i in near.take(16) {
                let key = preview_key(layout, rev.0, i, rev.1).with_theme(theme);
                if p.show.insert(key) {
                    p.jobs.push(TileJob { doc: doc.clone(), key });
                }
            }
        }
        if self.backdrop == Some(scale) {
            self.backdrop = None;
        }
        if self.backdrop.is_none() {
            self.backdrop = self.shown.keys().find(|k| k.kind != TileKind::Preview && k.scale_q != scale && p.vis.contains(&(k.page as usize))).map(|k| k.scale_q);
        }
        let keep_old = |k: &TileKey| k.theme == theme && k.layers == rev.1 && k.kind != TileKind::Preview && Some(k.scale_q) == self.backdrop && p.vis.contains(&(k.page as usize));
        for (key, shown) in self.shown.extract_if(|k, _| !p.show.contains(k) && !keep_old(k)) {
            if let Some(tile) = shown.lent
                && (key.kind == TileKind::Preview || key.scale_q == scale)
            {
                let data = shown.px.map_or_else(Vec::new, |px| px.replace(0, 0, Vec::new()));
                self.renderer.put(key, &tile, data);
            }
        }
        // Exact tiles are on loan to the view; don't render them a second time.
        p.jobs.retain(|job| self.shown.get(&job.key).is_none_or(|s| s.provisional));
        if cfg!(target_arch = "wasm32") {
            p.jobs.retain(|j| {
                let visible = p.vis.contains(&(j.key.page as usize));
                if moving {
                    visible && j.key.kind == TileKind::Preview && !self.previous.contains_key(&j.key.page)
                } else {
                    visible || j.key.kind == TileKind::Preview
                }
            });
            p.jobs.sort_by_key(|j| {
                let page = j.key.page as usize;
                match (p.vis.contains(&page), j.key.kind == TileKind::Preview) {
                    (true, true) => 0,
                    (true, false) if self.replacing(page) => 1,
                    (false, true) if (p.vis.start.saturating_sub(1)..=p.vis.end).contains(&page) => 2,
                    (true, false) => 3,
                    _ => 4,
                }
            });
            if moving {
                p.jobs.retain(|j| !self.renderer.failed(&j.key) && !self.renderer.has(&j.key));
                p.jobs.truncate(1);
            }
        }
        if !p.jobs.is_empty() || self.renderer.busy() {
            self.renderer.want(p.jobs);
        }
        let mut changed = self.collect(&p.show);
        let needed = |k: &TileKey| self.shown.get(k).is_none_or(|s| s.provisional) && !self.renderer.failed(k);
        let pending = !moving && p.show.iter().any(needed);
        self.previous.retain(|page, _| {
            let waiting = p.show.iter().any(|k| k.page == *page && needed(k));
            changed |= !waiting;
            waiting
        });
        if let Some(old) = self.backdrop
            && !p.tiles.iter().any(needed)
        {
            self.shown.retain(|k, _| k.kind == TileKind::Preview || k.scale_q != old);
            self.backdrop = None;
            changed = true;
        }
        changed || pending || self.renderer.busy()
    }

    fn visible(&self, page: usize, layout: &Layout, theme: PageTheme) -> impl Iterator<Item = (&TileKey, &Shown)> {
        let old = self.previous.get(&(page as u32));
        let scale = TileKey::quantize(layout.zoom * layout.scale);
        let current = self.shown.iter().filter(move |(k, _)| old.is_none() && k.page as usize == page);
        let previous = old.into_iter().flatten().map(|(k, s)| (k, s));
        let backdrop = self.shown.iter().filter(move |(k, _)| {
            old.is_none() && k.page as usize == page && k.theme == theme && k.kind != TileKind::Preview && Some(k.scale_q) == self.backdrop
        });
        backdrop.chain(current.filter(move |(k, _)| k.theme == theme && (k.kind == TileKind::Preview || k.scale_q == scale))).chain(previous)
    }

    pub(super) fn page(&self, layout: &Layout, i: usize, zoom: f32, theme: PageTheme) -> El {
        let size = layout.sizes[i];
        let mut e = el().key(format!("page-{i}")).size(size.w * zoom, size.h * zoom).fill(solid_color(Some(theme.paper()))).motion(rune::Spring::NONE).clip_soft(0.);
        for preview in [true, false] {
            for (key, s) in self.visible(i, layout, theme).filter(|(k, _)| (k.kind == TileKind::Preview) == preview) {
                e = e.child(Self::bitmap(key, s, zoom));
            }
        }
        e
    }

    fn bitmap(key: &TileKey, s: &Shown, zoom: f32) -> El {
        let k = zoom / key.scale();
        let (x, y, w, h) = (s.x as f32 * k, s.y as f32 * k, s.w as f32 * k, s.h as f32 * k);
        let name = match key.kind {
            TileKind::Tile { col, row } => format!("t{}-{col}-{row}-{}-{:?}", key.scale_q, key.layers, key.theme),
            TileKind::Preview => format!("preview-{:?}", key.theme),
        };
        let e = el().key(name).absolute(x, y).size(w, h);
        match &s.px {
            Some(px) => e.pixels(px),
            None => e.fill(s.solid),
        }
    }

    fn collect(&mut self, show: &HashSet<TileKey>) -> bool {
        let mut changed = false;
        for k in show {
            let need = match self.shown.get(k) {
                None => true,
                Some(s) => s.provisional,
            };
            if !need {
                continue;
            }
            let Some(t) = self.renderer.get(k) else {
                continue;
            };
            let provisional = t.provisional();
            if provisional && self.shown.contains_key(k) {
                continue;
            }
            let (x, y, w, h) = (t.x, t.y, t.bitmap.width, t.bitmap.height);
            let solid = solid_color(t.solid);
            let uniform = t.solid.is_some();
            let (data, lent) = if provisional {
                (t.bitmap.data.clone(), None)
            } else {
                drop(t);
                let Some(mut tile) = self.renderer.take(k) else {
                    continue;
                };
                (std::mem::take(&mut tile.bitmap.data), Some(tile))
            };
            let px = (!uniform).then(|| Pixels::from_rgba(w, h, data));
            self.shown.insert(*k, Shown { px, solid, provisional, x, y, w, h, lent });
            changed = true;
        }
        changed
    }
}

#[cfg(feature = "headless")]
impl MobileView {
    /// Identities and versions of the actual non-solid preview and tile textures a page draws.
    pub fn page_pixels(&self, page: usize) -> Vec<(u64, u64)> {
        let mut ids: Vec<_> = self.paint.visible(page, &self.layout, self.page_theme()).filter_map(|(_, s)| s.px.as_ref().map(Pixels::signature)).collect();
        ids.sort_unstable();
        ids
    }
}
