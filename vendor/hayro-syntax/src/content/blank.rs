//! Text that a reader may skip because it is known to leave no ink.

use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::vec::Vec;

use super::ops::TypedInstruction;

thread_local! {
    static INSTALLED: RefCell<Option<Rc<BlankText>>> = const { RefCell::new(None) };
}

/// Characters known to leave no ink, for the fused text objects a reader reads on this thread
/// ([`super::TypedIter::positioned_text`]).
///
/// A renderer installs one for a pass over a page's own content ([`BlankText::install`]): a pass
/// that draws no form, pattern, soft mask or Type 3 glyph, whose content would read under the
/// same marks. It marks a character of the run being drawn ([`BlankText::mark`]) once it has
/// proven that the glyph, drawn with that run's font, size and text matrix, leaves no ink at any
/// position. Typed iterators created on the thread meanwhile read a later run of only marked
/// characters as an empty string. A mark holds only while nothing read since could change how a
/// glyph is drawn: any operator other than path construction and painting, text positioning and
/// text showing starts afresh (a transform, a clip, a colour, a line style, a font, a horizontal
/// scaling).
///
/// Drawing a 381 km map at 1,000 px, 1.4 million labels a few hundredths of a pixel high cost a
/// third of the page; most of them are now read as nothing.
#[derive(Default)]
pub struct BlankText {
    epoch: Cell<u64>,
    font: RefCell<Vec<u8>>,
    /// The run being drawn, as a slot of `runs`.
    current: Cell<Option<usize>>,
    /// Runs and their marks, each in the slot its hash picks. A run displaced by another only
    /// loses its marks: it's drawn again, never skipped wrongly.
    runs: RefCell<Vec<Option<(u64, Run, [u64; 4])>>>,
}

/// A run's size and its text matrix's linear part.
#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct Run(u32, [u64; 4]);

const SLOTS: usize = 1024;

#[derive(Default)]
struct RunHasher(u64);

impl Hasher for RunHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

/// Keeps a [`BlankText`] installed on this thread until dropped.
pub struct Installed {
    blank: Rc<BlankText>,
    previous: Option<Rc<BlankText>>,
}

impl Installed {
    /// The installed marks.
    pub fn blank(&self) -> &BlankText {
        &self.blank
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        let previous = self.previous.take();
        INSTALLED.with(|i| *i.borrow_mut() = previous);
    }
}

impl BlankText {
    /// Install a fresh set of marks on this thread.
    pub fn install() -> Installed {
        let blank = Rc::new(Self::default());
        let previous = INSTALLED.with(|i| i.borrow_mut().replace(blank.clone()));
        Installed { blank, previous }
    }

    pub(crate) fn installed() -> Option<Rc<Self>> {
        INSTALLED.with(|i| i.borrow().clone())
    }

    /// Mark character `code` of the run being drawn as leaving no ink.
    pub fn mark(&self, code: u8) {
        if let Some(slot) = self.current.get()
            && let Some((_, _, marks)) = &mut self.runs.borrow_mut()[slot]
        {
            marks[usize::from(code >> 6)] |= 1 << (code & 63);
        }
    }

    /// An operator was read: unless it only builds or paints a path, positions text or shows
    /// it, it may change how glyphs are drawn.
    #[inline]
    pub(crate) fn read(&self, op: &TypedInstruction<'_, '_>) {
        use TypedInstruction as I;
        self.current.set(None);
        if !matches!(
            op,
            I::MoveTo(_)
                | I::LineTo(_)
                | I::CubicTo(_)
                | I::CubicStartTo(_)
                | I::CubicEndTo(_)
                | I::ClosePath(_)
                | I::RectPath(_)
                | I::StrokePath(_)
                | I::CloseAndStrokePath(_)
                | I::FillPathNonZero(_)
                | I::FillPathNonZeroCompatibility(_)
                | I::FillPathEvenOdd(_)
                | I::FillAndStrokeNonZero(_)
                | I::FillAndStrokeEvenOdd(_)
                | I::CloseFillAndStrokeNonZero(_)
                | I::CloseFillAndStrokeEvenOdd(_)
                | I::EndPath(_)
                | I::CharacterSpacing(_)
                | I::WordSpacing(_)
                | I::TextLeading(_)
                | I::TextRise(_)
                | I::BeginText(_)
                | I::EndText(_)
                | I::NextLine(_)
                | I::NextLineAndSetLeading(_)
                | I::SetTextMatrix(_)
                | I::NextLineUsingLeading(_)
                | I::ShowText(_)
                | I::NextLineAndShowText(_)
                | I::ShowTextWithParameters(_)
                | I::ShowTexts(_)
        ) {
            self.epoch.set(self.epoch.get() + 1);
        }
    }

    /// A fused text object is about to be drawn: whether all of `text` is marked for it.
    pub(crate) fn run(&self, font: &[u8], size: f32, matrix: &[f64; 6], text: &[u8]) -> bool {
        if *self.font.borrow() != font {
            self.epoch.set(self.epoch.get() + 1);
            *self.font.borrow_mut() = font.to_vec();
        }
        let epoch = self.epoch.get();
        let run = Run(size.to_bits(), [0, 1, 2, 3].map(|i| matrix[i].to_bits()));
        let mut hasher = RunHasher::default();
        (epoch, run).hash(&mut hasher);
        let slot = hasher.finish() as usize % SLOTS;
        let mut runs = self.runs.borrow_mut();
        if runs.is_empty() {
            runs.resize(SLOTS, None);
        }
        self.current.set(Some(slot));
        match &mut runs[slot] {
            Some((e, r, marks)) if *e == epoch && *r == run => {
                text.iter().all(|&c| marks[usize::from(c >> 6)] & (1 << (c & 63)) != 0)
            }
            entry => {
                *entry = Some((epoch, run, [0; 4]));
                text.is_empty()
            }
        }
    }
}