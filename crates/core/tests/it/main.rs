//! reader-core's integration tests: the OCR cache's security guards (H-5), a file truncated
//! underneath (L-5), the OCR text layer, pages read in any order or in parallel being the same
//! pages (a real bug, 4bbddbaa), the static look of media annotations, remote `/GoToR` security
//! guards, hostile-file / allocation / decode limits, CJK text and JPX opacity bugs from
//! pdf.js's test files, knockout groups, text clips and repeated soft-masked images from them
//! (#463, #465, #468), non-embedded fonts drawn in another's place (#477), fonts whose text
//! or glyphs were lost or wrong, and vertical text, from pdf.js's test files (#458 to #462, #467),
//! a line a tiny space broke (#564), distinct Type 3 fonts kept page after page (#549), a
//! sampled shading's edge pixels, a fill overlapping itself inside pixels drawn too dark, a
//! clip narrowed and filled again blending its fills along the edges, abutting strokes of
//! too fine dashes leaving light seams, a tile scrolled away from and back to while drawn never
//! coming, and an enlarged image's columns a pixel off a tile's along a page-wide row.

mod actions;
mod cjk_and_jpx;
mod dashed_strokes;
mod dense_fill;
mod fonts_text;
mod form_appearance;
mod gotor_security;
mod knockout_and_clips;
mod limits;
mod media;
mod media_appearance;
mod nested_clips;
mod ocr_cache;
mod ocr_merge;
mod page_order;
mod shading;
mod substitute_fonts;
mod synctex;
mod syntax_brotli_and_encrypted_xref;
mod tiles;
mod transition;
mod truncated;
