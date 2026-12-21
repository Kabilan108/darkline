use crate::GlyphId;
use crate::true_type::{Width, read_widths};
use crate::util::{CacheKey, hash128};
use crate::{CMapResolverFn, Encoding, UNITS_PER_EM, glyph_name_to_unicode, read_to_unicode};
use hayro_cmap::{BfString, CMap};
use hayro_syntax::object::dict::keys::{
    BASE_ENCODING, CHAR_PROCS, DIFFERENCES, ENCODING, FIRST_CHAR, FONT_MATRIX, LAST_CHAR,
    MAC_EXPERT_ENCODING, MAC_ROMAN_ENCODING, MISSING_WIDTH, RESOURCES, STANDARD_ENCODING,
    TO_UNICODE, WIDTHS, WIN_ANSI_ENCODING,
};
use hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, Stream};
use kurbo::Affine;
use rustc_hash::FxHashMap;
use siphasher::sip128::{Hasher128, SipHasher13};
use std::cell::{OnceCell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A glyph of a Type 3 font, defined by a content stream of the font.
#[derive(Clone, Debug)]
pub struct Type3Glyph<'a> {
    font: Rc<Type3Font<'a>>,
    id: GlyphId,
    char_code: u32,
}

impl<'a> Type3Glyph<'a> {
    /// Return the content stream that draws the glyph.
    pub fn program(&self) -> Option<Stream<'a>> {
        self.font.glyph_program(self.id)
    }

    /// Return the font of the glyph.
    pub fn font(&self) -> &Type3Font<'a> {
        &self.font
    }

    /// Returns the Unicode code point for this glyph, if available.
    pub fn as_unicode(&self) -> Option<BfString> {
        self.font.char_code_to_unicode(self.char_code)
    }

    /// Get the glyph ID within the font.
    pub fn glyph_id(&self) -> GlyphId {
        self.id
    }

    /// Get the original character code that selected this glyph.
    pub fn char_code(&self) -> u32 {
        self.char_code
    }

    /// Get the advance width for this glyph, scaled to [`UNITS_PER_EM`].
    pub fn advance_width(&self) -> f32 {
        self.font.glyph_width(self.char_code)
    }

    /// Return the cache key of the glyph.
    pub fn cache_key(&self) -> u128 {
        hash128(&(self.font.cache_key(), self.id))
    }

    pub(crate) fn new(font: Rc<Type3Font<'a>>, id: GlyphId, char_code: u32) -> Self {
        Self {
            font,
            id,
            char_code,
        }
    }
}

/// A Type 3 font.
#[derive(Debug)]
pub struct Type3Font<'a> {
    widths: Vec<Width>,
    missing_width: f32,
    encoding: Encoding,
    /// Patched: `/Differences` by code, sorted (a map took 21 KB for 240 names).
    encodings: Box<[(u8, Name<'a>)]>,
    resources: Option<Dict<'a>>,
    /// Patched: the font's dictionary, for its `/CharProcs`, parsed once a glyph is drawn: an
    /// invisible text layer's fonts (hundreds a page, each with hundreds of glyphs) never are.
    dict: Dict<'a>,
    char_procs: OnceCell<Dict<'a>>,
    /// The codes whose glyph name `/CharProcs` has, a bit each. A glyph's ID is its code + 1.
    drawable: [u64; 4],
    /// The programs of the glyphs drawn so far, by code.
    glyph_programs: RefCell<FxHashMap<u8, Option<Stream<'a>>>>,
    matrix: Affine,
    to_unicode: Option<CMap>,
    cache_key: u128,
}

impl<'a> Type3Font<'a> {
    /// Return the font matrix.
    pub fn matrix(&self) -> Affine {
        self.matrix
    }

    /// Return the resources of the font.
    pub fn resources(&self) -> Option<Dict<'a>> {
        self.resources.clone()
    }

    pub(crate) fn new(
        dict: &Dict<'a>,
        cmap_resolver: &CMapResolverFn,
        cache_key: u128,
    ) -> Option<Self> {
        let (encoding, encodings) = read_type3_encoding(dict);
        let (widths, missing_width) = read_widths(dict, dict)?;

        let matrix = Affine::new(
            dict.get::<[f64; 6]>(FONT_MATRIX)
                .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]),
        );

        let resources = dict.get(RESOURCES);
        let to_unicode = read_to_unicode(dict, cmap_resolver);

        // Patched: nothing per `/CharProcs` entry is kept: a glyph's program is resolved when
        // it's drawn. Fonts kept a sorted vector of its names and one of empty program slots,
        // with the parsed dictionary: 73 KB a font of 240 glyphs, 590 MB for a 16-page invisible
        // text layer of 500 fonts a page.
        let mut font = Self {
            glyph_programs: RefCell::default(),
            encoding,
            dict: dict.clone(),
            char_procs: OnceCell::new(),
            drawable: [0; 4],
            widths,
            missing_width,
            encodings,
            matrix,
            resources,
            to_unicode,
            cache_key,
        };
        let char_procs = dict.get::<Dict<'_>>(CHAR_PROCS).unwrap_or_default();
        for code in 0..=u8::MAX {
            if font
                .code_to_ps_name(code)
                .is_some_and(|name| char_procs.contains_key(name))
            {
                font.drawable[usize::from(code / 64)] |= 1 << (code % 64);
            }
        }

        Some(font)
    }

    /// Patched: semantic cache key for a Type 3 font dictionary so equivalent dicts that differ
    /// only in whitespace, key order, unused entries, or indirect `/ToUnicode` object numbers
    /// with identical CMap bytes share one `Type3Font` in `FontCache`.
    pub(crate) fn canonical_cache_key(
        dict: &Dict<'_>,
        to_unicode_hashes: &RefCell<FxHashMap<ObjectIdentifier, u128>>,
    ) -> u128 {
        let mut state = SipHasher13::new();
        "type3".hash(&mut state);

        let matrix = dict
            .get::<[f64; 6]>(FONT_MATRIX)
            .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);
        for v in matrix {
            norm_f64(v).hash(&mut state);
        }

        hash_widths(dict, &mut state);
        hash_encoding(dict, &mut state);

        if let Some(char_procs) = dict.get::<Dict<'_>>(CHAR_PROCS) {
            1u8.hash(&mut state);
            hash_dict_canonical(&char_procs, 0, &mut state);
        } else {
            0u8.hash(&mut state);
        }

        // Preserve `None` vs `Some(empty dict)`: `hayro-interpret` falls back to parent page
        // resources only when `Type3Font::resources()` returns `None`.
        if let Some(resources) = dict.get::<Dict<'_>>(RESOURCES) {
            1u8.hash(&mut state);
            hash_dict_canonical(&resources, 0, &mut state);
        } else {
            0u8.hash(&mut state);
        }

        hash_to_unicode(dict, to_unicode_hashes, &mut state);

        state.finish128().as_u128()
    }

    pub(crate) fn glyph_program(&self, glyph: GlyphId) -> Option<Stream<'a>> {
        let code = u8::try_from(glyph.to_u32().checked_sub(1)?).ok()?;
        if let Some(program) = self.glyph_programs.borrow().get(&code) {
            return program.clone();
        }
        let char_procs = self
            .char_procs
            .get_or_init(|| self.dict.get::<Dict<'a>>(CHAR_PROCS).unwrap_or_default());
        let program = char_procs.get::<Stream<'a>>(self.code_to_ps_name(code)?);
        self.glyph_programs
            .borrow_mut()
            .insert(code, program.clone());
        program
    }

    pub(crate) fn glyph_width(&self, code: u32) -> f32 {
        let w = match self.widths.get(code as usize).copied() {
            Some(Width::Value(w)) => w,
            _ => self.missing_width,
        };
        (w * self.matrix.as_coeffs()[0] as f32) * UNITS_PER_EM
    }

    pub(crate) fn char_code_to_unicode(&self, char_code: u32) -> Option<BfString> {
        if let Some(to_unicode) = &self.to_unicode
            && let Some(c) = to_unicode.lookup_bf_string(char_code)
        {
            // Skip null character mappings and fall back to glyph name
            // lookup. Some PDFs have incorrect ToUnicode mappings that map
            // to U+0000.
            if c != BfString::Char('\0') {
                return Some(c);
            }
        }

        let name = self.code_to_ps_name(u8::try_from(char_code).ok()?)?;
        // Patched: a glyph whose name says nothing (dvips's bitmap fonts' `/a192`, `/g32`, a
        // generator's `/BT`) is its code's Latin-1 character, as Poppler reads Type 3 fonts:
        // their documents had no text at all (pdf.js's french_diacritics.pdf, issue918.pdf).
        // Never a control code.
        std::str::from_utf8(name)
            .ok()
            .and_then(|s| glyph_name_to_unicode(s, false))
            .or_else(|| {
                char::from_u32(char_code)
                    .filter(|c| name != b".notdef" && !c.is_control())
                    .map(BfString::Char)
            })
    }

    pub(crate) fn cache_key(&self) -> u128 {
        self.cache_key
    }

    pub(crate) fn map_code(&self, code: u8) -> GlyphId {
        if self.drawable[usize::from(code / 64)] & (1 << (code % 64)) != 0 {
            GlyphId::new(u32::from(code) + 1)
        } else {
            GlyphId::NOTDEF
        }
    }

    fn code_to_ps_name(&self, code: u8) -> Option<&[u8]> {
        self.encodings
            .binary_search_by_key(&code, |(c, _)| *c)
            .ok()
            .map(|i| self.encodings[i].1.as_ref())
            .or_else(|| self.encoding.map_code(code).map(str::as_bytes))
    }
}

fn norm_f32(v: f32) -> u32 {
    if v == 0.0 { 0.0_f32.to_bits() } else { v.to_bits() }
}

fn norm_f64(v: f64) -> u64 {
    if v == 0.0 { 0.0_f64.to_bits() } else { v.to_bits() }
}

fn read_type3_encoding<'a>(dict: &Dict<'a>) -> (Encoding, Box<[(u8, Name<'a>)]>) {
    let base_from = |d: &Dict<'_>, key: &[u8]| match d.get::<Name<'_>>(key).as_deref() {
        Some(WIN_ANSI_ENCODING) => Encoding::WinAnsi,
        Some(MAC_ROMAN_ENCODING) => Encoding::MacRoman,
        Some(MAC_EXPERT_ENCODING) => Encoding::MacExpert,
        Some(STANDARD_ENCODING) => Encoding::Standard,
        _ => Encoding::BuiltIn,
    };
    if let Some(encoding_dict) = dict.get::<Dict<'a>>(ENCODING) {
        let encoding = base_from(&encoding_dict, BASE_ENCODING);
        let mut map = FxHashMap::default();
        if let Some(differences) = encoding_dict.get::<Array<'a>>(DIFFERENCES) {
            let mut code = 0_i64;
            for obj in differences.iter::<Object<'a>>() {
                match obj {
                    Object::Number(num) => code = num.as_i64(),
                    Object::Name(name) => {
                        if let Ok(c) = u8::try_from(code) {
                            map.insert(c, name);
                        }
                        code = code.saturating_add(1);
                    }
                    _ => {}
                }
            }
        }
        let mut names: Vec<(u8, Name<'a>)> = map.into_iter().collect();
        names.sort_unstable_by_key(|(code, _)| *code);
        (encoding, names.into_boxed_slice())
    } else {
        (base_from(dict, ENCODING), Box::default())
    }
}

fn hash_widths(dict: &Dict<'_>, state: &mut impl Hasher) {
    let missing_width = dict.get::<f32>(MISSING_WIDTH).unwrap_or(0.0);
    norm_f32(missing_width).hash(state);
    let first_char = dict.get::<usize>(FIRST_CHAR);
    let last_char = dict.get::<usize>(LAST_CHAR);
    let widths_arr = dict.get::<Array<'_>>(WIDTHS);
    if let (Some(fc), Some(lc), Some(w)) = (first_char, last_char, widths_arr) {
        if let Some(count) = lc.checked_sub(fc).and_then(|d| d.checked_add(1)) {
            1u8.hash(state);
            fc.hash(state);
            for width in w.iter::<f32>().take(count) {
                1u8.hash(state);
                norm_f32(width).hash(state);
            }
            0u8.hash(state);
        } else {
            // Invalid range (`lc < fc`): `read_widths` returns `None`.
            2u8.hash(state);
        }
    } else {
        0u8.hash(state);
    }
}

fn hash_encoding_base(name: Option<&[u8]>, state: &mut impl Hasher) {
    let tag = match name {
        Some(WIN_ANSI_ENCODING) => 1u8,
        Some(MAC_ROMAN_ENCODING) => 2u8,
        Some(MAC_EXPERT_ENCODING) => 3u8,
        Some(STANDARD_ENCODING) => 4u8,
        _ => 0u8,
    };
    tag.hash(state);
}

fn hash_encoding(dict: &Dict<'_>, state: &mut impl Hasher) {
    if let Some(encoding_dict) = dict.get::<Dict<'_>>(ENCODING) {
        1u8.hash(state);
        hash_encoding_base(
            encoding_dict.get::<Name<'_>>(BASE_ENCODING).as_deref(),
            state,
        );
        let mut diffs: [Option<Name<'_>>; 256] = [const { None }; 256];
        if let Some(differences) = encoding_dict.get::<Array<'_>>(DIFFERENCES) {
            let mut code = 0_i64;
            for obj in differences.iter::<Object<'_>>() {
                match obj {
                    Object::Number(num) => code = num.as_i64(),
                    Object::Name(name) => {
                        if let Ok(c) = u8::try_from(code) {
                            diffs[usize::from(c)] = Some(name);
                        }
                        code = code.saturating_add(1);
                    }
                    _ => {}
                }
            }
        }
        for (code, name) in diffs.iter().enumerate() {
            if let Some(name) = name {
                1u8.hash(state);
                (code as u8).hash(state);
                name.as_ref().hash(state);
            }
        }
        0u8.hash(state);
    } else {
        0u8.hash(state);
        hash_encoding_base(dict.get::<Name<'_>>(ENCODING).as_deref(), state);
    }
}

fn hash_to_unicode(
    dict: &Dict<'_>,
    to_unicode_hashes: &RefCell<FxHashMap<ObjectIdentifier, u128>>,
    state: &mut impl Hasher,
) {
    if let Some(stream) = dict.get::<Stream<'_>>(TO_UNICODE) {
        let content_hash = if let Some(obj_id) = stream.dict().obj_id() {
            if let Some(&cached) = to_unicode_hashes.borrow().get(&obj_id) {
                cached
            } else {
                let h = match stream.decoded_data() {
                    Ok(data) => hash128(&(1u8, data.as_ref())),
                    Err(_) => hash128(&0u8),
                };
                to_unicode_hashes.borrow_mut().insert(obj_id, h);
                h
            }
        } else {
            match stream.decoded_data() {
                Ok(data) => hash128(&(1u8, data.as_ref())),
                Err(_) => hash128(&0u8),
            }
        };
        1u8.hash(state);
        content_hash.hash(state);
    } else if let Some(name) = dict.get::<Name<'_>>(TO_UNICODE) {
        2u8.hash(state);
        name.as_ref().hash(state);
    } else {
        0u8.hash(state);
    }
}

const MAX_CANONICAL_HASH_DEPTH: u8 = 8;

fn hash_dict_canonical(dict: &Dict<'_>, depth: u8, state: &mut impl Hasher) {
    if depth >= MAX_CANONICAL_HASH_DEPTH {
        0u8.hash(state);
        dict.data().hash(state);
        return;
    }
    1u8.hash(state);
    for (name, val) in dict.entries() {
        1u8.hash(state);
        name.as_ref().hash(state);
        hash_maybe_ref_canonical(&val, depth + 1, state);
    }
    0u8.hash(state);
}

fn hash_maybe_ref_canonical(
    val: &MaybeRef<Object<'_>>,
    depth: u8,
    state: &mut impl Hasher,
) {
    match val {
        MaybeRef::Ref(r) => {
            0u8.hash(state);
            r.obj_number.hash(state);
            r.gen_number.hash(state);
        }
        MaybeRef::NotRef(obj) => {
            1u8.hash(state);
            hash_object_canonical(obj, depth, state);
        }
    }
}

fn hash_object_canonical(obj: &Object<'_>, depth: u8, state: &mut impl Hasher) {
    match obj {
        Object::Null(_) => 0u8.hash(state),
        Object::Boolean(b) => {
            1u8.hash(state);
            b.hash(state);
        }
        Object::Number(n) => {
            2u8.hash(state);
            norm_f64(n.as_f64()).hash(state);
        }
        Object::String(s) => {
            3u8.hash(state);
            s.as_bytes().hash(state);
        }
        Object::Name(n) => {
            4u8.hash(state);
            n.as_ref().hash(state);
        }
        Object::Array(a) => {
            5u8.hash(state);
            if depth >= MAX_CANONICAL_HASH_DEPTH {
                0u8.hash(state);
                a.data().hash(state);
            } else {
                1u8.hash(state);
                for item in a.raw_iter() {
                    1u8.hash(state);
                    hash_maybe_ref_canonical(&item, depth + 1, state);
                }
                0u8.hash(state);
            }
        }
        Object::Dict(d) => {
            6u8.hash(state);
            hash_dict_canonical(d, depth, state);
        }
        Object::Stream(s) => {
            7u8.hash(state);
            s.cache_key().hash(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{CMapResolverFn, FontCache, FontGlyph, FontQuery, FontResolverFn, StandardFont};
    use hayro_cmap::BfString;
    use hayro_syntax::Pdf;
    use hayro_syntax::object::{Dict, ObjectIdentifier};
    use std::sync::Arc;

    fn resolvers() -> (FontResolverFn, CMapResolverFn) {
        let fonts: FontResolverFn = Arc::new(|q| match q {
            FontQuery::Standard(s) => s.try_get_font_data(),
            FontQuery::Fallback(_) => StandardFont::Helvetica.try_get_font_data(),
        });
        (fonts, Arc::new(|_| None))
    }

    fn cmap_stream(unicode_hex: &str) -> String {
        let body = format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Test-Unicode def\n/CMapType 2 def\n\
             1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
             1 beginbfchar\n<00> <{unicode_hex}>\nendbfchar\n\
             endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend"
        );
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len())
    }

    fn build_pdf(objs: &[String]) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::with_capacity(objs.len());
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes(),
        );
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn equivalent_type3_dicts_are_deduplicated_in_font_cache() {
        let glyph = "700 0 0 0 500 700 d1 0 0 500 700 re f";
        let glyph_stream = format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len());
        let objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R >>".to_string(),
            glyph_stream,             // 4: shared glyph stream
            "[700]".to_string(),      // 5: shared widths
            cmap_stream("0041"),      // 6: CMap A (first copy)
            cmap_stream("0041"),      // 7: CMap A (identical bytes, different obj id)
            cmap_stream("0042"),      // 8: CMap B (different mapping)
            // 9: baseline Type 3 font
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding << /Type /Encoding /Differences [0 /C0] >> \
             /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 6 0 R >>"
                .to_string(),
            // 10: tabs instead of spaces, same CMap ref
            "<<\t/Type\t/Font\t/Subtype\t/Type3\t/FontMatrix\t[0.001\t0\t0\t0.001\t0\t0]\t\
             /FirstChar\t0\t/LastChar\t0\t/Widths\t5\t0\tR\t\
             /Encoding\t<<\t/Type\t/Encoding\t/Differences\t[0\t/C0]\t>>\t\
             /CharProcs\t<<\t/C0\t4\t0\tR\t>>\t/Resources\t<<\t>>\t/ToUnicode\t6\t0\tR\t>>"
                .to_string(),
            // 11: different /ToUnicode obj id, identical CMap bytes
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding << /Type /Encoding /Differences [0 /C0] >> \
             /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 7 0 R >>"
                .to_string(),
            // 12: different /ToUnicode content ('B' instead of 'A')
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding << /Type /Encoding /Differences [0 /C0] >> \
             /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 8 0 R >>"
                .to_string(),
            // 13: missing /Resources (must not collide with /Resources << >>)
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding << /Type /Encoding /Differences [0 /C0] >> \
             /CharProcs << /C0 4 0 R >> /ToUnicode 6 0 R >>"
                .to_string(),
        ];

        let pdf = Pdf::new(build_pdf(&objs)).unwrap();
        let (fonts, cmaps) = resolvers();
        let cache = FontCache::new();

        let load_t3 = |obj_num: u32| {
            let dict: Dict<'_> = pdf.xref().get(ObjectIdentifier::new(obj_num, 0)).unwrap();
            let font = cache.font(&dict, &fonts, &cmaps).unwrap();
            let gid = font.map_code(0);
            match font.glyph(gid, 0) {
                FontGlyph::Type3(g) => g,
                _ => panic!("expected Type 3 glyph"),
            }
        };

        let base = load_t3(9);
        let tabs = load_t3(10);
        let dup_cmap = load_t3(11);
        let diff_cmap = load_t3(12);
        let no_res = load_t3(13);

        assert!(std::ptr::eq(base.font(), tabs.font()));
        assert!(std::ptr::eq(base.font(), dup_cmap.font()));
        assert_eq!(base.cache_key(), tabs.cache_key());
        assert_eq!(base.cache_key(), dup_cmap.cache_key());

        assert!(!std::ptr::eq(base.font(), diff_cmap.font()));
        assert_ne!(base.cache_key(), diff_cmap.cache_key());
        assert_eq!(base.as_unicode(), Some(BfString::Char('A')));
        assert_eq!(tabs.as_unicode(), Some(BfString::Char('A')));
        assert_eq!(dup_cmap.as_unicode(), Some(BfString::Char('A')));
        assert_eq!(diff_cmap.as_unicode(), Some(BfString::Char('B')));

        assert!(!std::ptr::eq(base.font(), no_res.font()));
        assert!(base.font().resources().is_some());
        assert!(no_res.font().resources().is_none());
        assert!(base.program().is_some());
    }

    #[test]
    fn type3_glyph_programs_are_resolved_lazily() {
        let g0 = "700 0 0 0 500 700 d1 0 0 500 700 re f";
        let g1 = "700 0 0 0 600 700 d1 0 0 600 700 re f";
        let objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{g0}\nendstream", g0.len()),
            format!("<< /Length {} >>\nstream\n{g1}\nendstream", g1.len()),
            "[700 700]".to_string(),
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 1 /Widths 6 0 R \
             /Encoding << /Type /Encoding /Differences [0 /C0 /C1] >> \
             /CharProcs << /C0 4 0 R /C1 5 0 R >> >>"
                .to_string(),
        ];

        let pdf = Pdf::new(build_pdf(&objs)).unwrap();
        let (fonts, cmaps) = resolvers();
        let cache = FontCache::new();
        let dict: Dict<'_> = pdf.xref().get(ObjectIdentifier::new(7, 0)).unwrap();
        let font = cache.font(&dict, &fonts, &cmaps).unwrap();
        let gid0 = font.map_code(0);
        let FontGlyph::Type3(glyph0) = font.glyph(gid0, 0) else {
            panic!("expected Type 3 glyph");
        };

        assert!(glyph0.font().char_procs.get().is_none());
        assert_eq!(glyph0.font().glyph_programs.borrow().len(), 0);
        assert!(glyph0.program().is_some());
        assert_eq!(glyph0.font().glyph_programs.borrow().len(), 1);
    }

    #[test]
    fn non_utf8_type3_glyph_name_matches_differences_and_char_procs() {
        let glyph = "700 0 0 0 500 700 d1 0 0 500 700 re f";
        let objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
            "[700]".to_string(),
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 224 /LastChar 224 /Widths 5 0 R \
             /Encoding << /Type /Encoding /Differences [224 /#E0] >> \
             /CharProcs << /#E0 4 0 R >> /Resources << >> >>"
                .to_string(),
        ];
        let pdf = Pdf::new(build_pdf(&objs)).unwrap();
        let (fonts, cmaps) = resolvers();
        let cache = FontCache::new();
        let dict: Dict<'_> = pdf.xref().get(ObjectIdentifier::new(6, 0)).unwrap();
        let font = cache.font(&dict, &fonts, &cmaps).unwrap();
        let gid = font.map_code(224);
        let FontGlyph::Type3(g) = font.glyph(gid, 224) else {
            panic!("expected Type 3 glyph");
        };
        assert!(g.program().is_some());
    }

    #[test]
    fn framed_canonical_cache_key_prevents_encoding_char_procs_collision() {
        let glyph = "700 0 0 0 500 700 d1 0 0 500 700 re f";
        let objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{glyph}\nendstream", glyph.len()),
            "[700]".to_string(),
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding /WinAnsiEncoding \
             /CharProcs << /A << >> /BB#00#00#00#00#01#00#00#00#00#00#00#00Z 4 0 R >> \
             /Resources << >> >>"
                .to_string(),
            "<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] \
             /FirstChar 0 /LastChar 0 /Widths 5 0 R \
             /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [1 /A] >> \
             /CharProcs << /#00#0f#00#00#00#00 1111621632 0 R /Z 4 0 R >> \
             /Resources << >> >>"
                .to_string(),
        ];
        let pdf = Pdf::new(build_pdf(&objs)).unwrap();
        let (fonts, cmaps) = resolvers();
        let cache = FontCache::new();
        let d_a: Dict<'_> = pdf.xref().get(ObjectIdentifier::new(6, 0)).unwrap();
        let d_b: Dict<'_> = pdf.xref().get(ObjectIdentifier::new(7, 0)).unwrap();
        let f_a = cache.font(&d_a, &fonts, &cmaps).unwrap();
        let f_b = cache.font(&d_b, &fonts, &cmaps).unwrap();
        let FontGlyph::Type3(ga) = f_a.glyph(f_a.map_code(1), 1) else {
            panic!("expected Type 3 glyph");
        };
        let FontGlyph::Type3(gb) = f_b.glyph(f_b.map_code(1), 1) else {
            panic!("expected Type 3 glyph");
        };
        assert!(!std::ptr::eq(ga.font(), gb.font()));
        assert_ne!(ga.cache_key(), gb.cache_key());
    }
}
