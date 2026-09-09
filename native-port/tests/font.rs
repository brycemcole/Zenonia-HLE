use std::path::{Path, PathBuf};

use zenonia3_native_core::animation_player::Rgb565Canvas;
use zenonia3_native_core::font::{ClipRect, Ft2Error, Ft2Font, Ft2Kind};

const SYN_GAK: &str = "synGak9_11.ft2";
const SYN_GULIM: &str = "synGulimAsc5_11.ft2";
const EUNJI_CUTE: &str = "eunjicute_bold_6_12_2.ft2";
const EUNJI_EDGE: &str = "eunjiedge_bold_6_11.ft2";
const EX_B: &str = "exB9_11.ft2";

const SENTINEL: u16 = 0xf81f;
const INK: u16 = 0x07e0;

fn font_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app/font")
        .canonicalize()
        .unwrap()
}

fn font_bytes(name: &str) -> Vec<u8> {
    std::fs::read(font_dir().join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn load_font(name: &str) -> Ft2Font {
    Ft2Font::parse(&font_bytes(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn rgba_of(color: u16) -> [u8; 4] {
    let red = (color >> 11) as u8;
    let green = ((color >> 5) & 63) as u8;
    let blue = (color & 31) as u8;
    [
        (red << 3) | (red >> 2),
        (green << 2) | (green >> 4),
        (blue << 3) | (blue >> 2),
        255,
    ]
}

fn canvas_pixels(canvas: &Rgb565Canvas) -> Vec<[u8; 4]> {
    canvas
        .rgba()
        .chunks_exact(4)
        .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
        .collect()
}

fn cell_bits(cell: &[u8], width: usize, height: usize) -> Vec<bool> {
    (0..width * height)
        .map(|bit| cell[bit / 8] & (0x80 >> (bit % 8)) != 0)
        .collect()
}

fn or_cells(a: &[u8], b: &[u8]) -> Vec<u8> {
    a.iter().zip(b).map(|(x, y)| x | y).collect()
}

#[test]
fn all_five_retail_ft2_files_parse_with_expected_headers() {
    let expectations = [
        (SYN_GAK, 9u8, 11u8, 13usize, 488usize, Ft2Kind::KoreanJamo),
        (EUNJI_CUTE, 6, 12, 9, 94, Ft2Kind::Ascii94),
        (EUNJI_EDGE, 6, 11, 9, 94, Ft2Kind::Ascii94),
        (SYN_GULIM, 5, 11, 7, 94, Ft2Kind::Ascii94),
        (EX_B, 9, 11, 13, 19, Ft2Kind::Numeric19),
    ];
    for (name, width, height, bpg, glyphs, kind) in expectations {
        let bytes = font_bytes(name);
        let font = load_font(name);
        assert_eq!(font.width(), width, "{name}");
        assert_eq!(font.height(), height, "{name}");
        assert_eq!(font.bpg(), bpg, "{name}");
        assert_eq!(font.glyph_count(), glyphs, "{name}");
        assert_eq!(font.kind(), kind, "{name}");
        assert_eq!(font.raw_bytes(), &bytes[..], "{name} round trip");
        assert!(font.hspace() == 0 && font.vspace() == 0, "{name}");
    }
}

#[test]
fn known_glyph_bit_bytes_match_retail() {
    let syn_gak = load_font(SYN_GAK);
    assert_eq!(
        syn_gak.glyph(0).unwrap(),
        &[0xf8, 0x04, 0x02, 0x01, 0x00, 0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x00, 0x00],
        "synGak glyph 0 is the plain choseong giyeok"
    );
    let gulim = load_font(SYN_GULIM);
    assert_eq!(
        gulim.glyph(0).unwrap(),
        &[0x21, 0x08, 0x42, 0x10, 0x84, 0x01, 0x00],
        "synGulimAsc glyph 0 is bang"
    );
    let cute = load_font(EUNJI_CUTE);
    assert_eq!(
        cute.glyph(0).unwrap(),
        &[0x00, 0xc3, 0x0c, 0x30, 0xc3, 0x00, 0x30, 0xc0, 0x00]
    );
    let edge = load_font(EUNJI_EDGE);
    assert_eq!(
        edge.glyph(0).unwrap(),
        &[0x30, 0xc3, 0x0c, 0x30, 0xc0, 0x0c, 0x30, 0x00, 0x00]
    );
    let ex_b = load_font(EX_B);
    assert_eq!(
        ex_b.glyph(0).unwrap(),
        &[0x00, 0x1c, 0x5f, 0xf8, 0xec, 0x06, 0x01, 0x80, 0x60, 0x18, 0x07, 0x80, 0x00]
    );
    assert_eq!(gulim.glyph(94), None);
    assert_eq!(syn_gak.glyph(488), None);
    assert_eq!(syn_gak.glyph(usize::MAX), None);
}

#[test]
fn ascii_glyph_lookup_follows_char_minus_0x21() {
    let gulim = load_font(SYN_GULIM);
    assert_eq!(gulim.ascii_glyph(b'!'), gulim.glyph(0));
    assert_eq!(gulim.ascii_glyph(b'~'), gulim.glyph(93));
    assert_eq!(gulim.ascii_glyph(b' '), None);
    assert_eq!(gulim.ascii_glyph(0x7f), None);
    assert_eq!(gulim.ascii_glyph(0x20), None);
    let syn_gak = load_font(SYN_GAK);
    assert_eq!(syn_gak.ascii_glyph(b'!'), None);
    let ex_b = load_font(EX_B);
    assert_eq!(ex_b.ascii_glyph(b'!'), None);
}

#[test]
fn draws_ascii_run_bang_space_quote_hash_dollar_percent_amp() {
    let font = load_font(SYN_GULIM);
    let mut canvas = Rgb565Canvas::new(30, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = font.draw_text(
        &mut canvas,
        "! \"#$%&",
        0,
        0,
        INK,
        ClipRect::new(0, 0, 30, 11),
    );
    assert_eq!(drawn, 35);
    let mut expected = vec![SENTINEL; 30 * 11];
    for (index, cell) in [0usize, usize::MAX, 1, 2, 3, 4].into_iter().enumerate() {
        if cell == usize::MAX {
            continue;
        }
        for (bit, set) in cell_bits(font.glyph(cell).unwrap(), 5, 11).into_iter().enumerate() {
            if set {
                expected[(bit / 5) * 30 + index * 5 + bit % 5] = INK;
            }
        }
    }
    assert_eq!(canvas_pixels(&canvas), expected.into_iter().map(rgba_of).collect::<Vec<_>>());
}

#[test]
fn composes_and_draws_real_syllable_ga_from_component_cells() {
    let font = load_font(SYN_GAK);
    let composed = font.compose_syllable(0, 0, None).unwrap();
    let expected = or_cells(font.glyph(0).unwrap(), font.glyph(228).unwrap());
    assert_eq!(composed, expected);
    let art = [
        "#####..#.", "....#..#.", "....#..#.", "....#..#.", "....#..#.",
        "....#..##", "....#..#.", "....#..#.", "....#..#.", "....#..#.", ".......#.",
    ];
    for (row, line) in art.iter().enumerate() {
        for (column, expected) in line.bytes().enumerate() {
            assert_eq!(
                cell_bits(&composed, 9, 11)[row * 9 + column],
                expected == b'#',
                "row {row} col {column}"
            );
        }
    }
    let mut canvas = Rgb565Canvas::new(9, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = font.draw_text(&mut canvas, "\u{ac00}", 0, 0, INK, ClipRect::new(0, 0, 9, 11));
    assert_eq!(drawn, 9);
    let expected_pixels: Vec<[u8; 4]> = cell_bits(&composed, 9, 11)
        .into_iter()
        .map(|set| rgba_of(if set { INK } else { SENTINEL }))
        .collect();
    assert_eq!(canvas_pixels(&canvas), expected_pixels);
}

#[test]
fn draw_text_skips_unsupported_chars_and_still_reports_advance() {
    let syn_gak = load_font(SYN_GAK);
    let mut canvas = Rgb565Canvas::new(27, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = syn_gak.draw_text(&mut canvas, "a\u{ac00}!", 0, 0, INK, ClipRect::new(0, 0, 27, 11));
    assert_eq!(drawn, 27);
    let pixels = canvas_pixels(&canvas);
    assert!(pixels.iter().enumerate().all(|(index, pixel)| {
        let column = index % 27;
        (9..18).contains(&column) || *pixel == rgba_of(SENTINEL)
    }));
    assert!(pixels.iter().enumerate().any(|(index, pixel)| {
        let column = index % 27;
        (9..18).contains(&column) && *pixel == rgba_of(INK)
    }));
    let gulim = load_font(SYN_GULIM);
    let mut canvas = Rgb565Canvas::new(20, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = gulim.draw_text(&mut canvas, "\u{ac00}", 0, 0, INK, ClipRect::new(0, 0, 20, 11));
    assert_eq!(drawn, 5);
    assert!(canvas_pixels(&canvas).iter().all(|pixel| *pixel == rgba_of(SENTINEL)));
}

#[test]
fn clip_rect_crops_partial_glyph_and_rejects_full_miss() {
    let font = load_font(SYN_GULIM);
    let mut canvas = Rgb565Canvas::new(5, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = font.draw_text(&mut canvas, "!", 0, 0, INK, ClipRect::new(2, 3, 5, 4));
    assert_eq!(drawn, 5);
    let bits = cell_bits(font.glyph(0).unwrap(), 5, 11);
    for (bit, set) in bits.into_iter().enumerate() {
        let (row, column) = (bit / 5, bit % 5);
        let visible = (3..7).contains(&row) && column >= 2;
        let expected = rgba_of(if set && visible { INK } else { SENTINEL });
        assert_eq!(
            canvas_pixels(&canvas)[row * 5 + column],
            expected,
            "row {row} col {column}"
        );
    }
    let mut canvas = Rgb565Canvas::new(5, 11).unwrap();
    canvas.clear(SENTINEL);
    let drawn = font.draw_text(&mut canvas, "!", 0, 0, INK, ClipRect::new(100, 100, 5, 5));
    assert_eq!(drawn, 5);
    assert!(canvas_pixels(&canvas).iter().all(|pixel| *pixel == rgba_of(SENTINEL)));
}

#[test]
fn text_color_written_verbatim_without_blending() {
    let font = load_font(EUNJI_CUTE);
    let mut canvas = Rgb565Canvas::new(6, 12).unwrap();
    canvas.clear(SENTINEL);
    font.draw_text(&mut canvas, "!", 0, 0, 0x001f, ClipRect::new(0, 0, 6, 12));
    let bits = cell_bits(font.glyph(0).unwrap(), 6, 12);
    let ink_pixels = bits.iter().filter(|set| **set).count();
    assert_eq!(ink_pixels, 16);
    for (bit, set) in bits.into_iter().enumerate() {
        let expected = rgba_of(if set { 0x001f } else { SENTINEL });
        assert_eq!(canvas_pixels(&canvas)[bit], expected, "bit {bit}");
    }
}

#[test]
fn hangul_decomposition_follows_ks_x_1002_arithmetic() {
    assert_eq!(Ft2Font::decompose_syllable('\u{ac00}'), Some((0, 0, None)));
    assert_eq!(Ft2Font::decompose_syllable('\u{d7a3}'), Some((18, 20, Some(26))));
    assert_eq!(Ft2Font::decompose_syllable('\u{bdc1}'), Some((7, 15, Some(8))));
    assert_eq!(Ft2Font::decompose_syllable('A'), None);
    assert_eq!(Ft2Font::decompose_syllable('\u{3131}'), None);
    assert_eq!(Ft2Font::decompose_syllable('\u{ac00}'), Ft2Font::decompose_syllable('가'));
}

#[test]
fn every_composable_syllable_resolves_component_cells() {
    let font = load_font(SYN_GAK);
    for code in 0xac00..=0xd7a3u32 {
        let syllable = char::from_u32(code).unwrap();
        let (cho, jung, jong) = Ft2Font::decompose_syllable(syllable).unwrap();
        assert!(
            font.compose_syllable(cho, jung, jong).is_some(),
            "U+{code:04x}"
        );
    }
    let gulim = load_font(SYN_GULIM);
    assert_eq!(gulim.compose_syllable(0, 0, None), None);
}

#[test]
fn variant_rows_and_component_indices_stay_bounded() {
    let font = load_font(SYN_GAK);
    assert!(font
        .compose_syllable_variants(11, 18, 6, 20, 3, Some(26))
        .is_some());
    assert_eq!(font.compose_syllable_variants(12, 0, 0, 0, 0, None), None);
    assert_eq!(font.compose_syllable_variants(0, 19, 0, 0, 0, None), None);
    assert_eq!(font.compose_syllable_variants(0, 0, 7, 0, 0, None), None);
    assert_eq!(font.compose_syllable_variants(0, 0, 0, 21, 0, None), None);
    assert_eq!(font.compose_syllable_variants(0, 0, 0, 0, 4, None), None);
    assert_eq!(font.compose_syllable_variants(0, 0, 0, 0, 0, Some(27)), None);
}

#[test]
fn advance_and_measure_follow_cell_width_and_hspace() {
    let mut gulim = load_font(SYN_GULIM);
    assert_eq!(gulim.char_advance(' '), 5);
    assert_eq!(gulim.char_advance('!'), 5);
    assert_eq!(gulim.measure_text("! "), 10);
    assert_eq!(gulim.char_advance('\u{ac00}'), 5);
    assert_eq!(gulim.char_advance('\n'), 0);
    gulim.set_hspace(2);
    gulim.set_vspace(1);
    assert_eq!(gulim.hspace(), 2);
    assert_eq!(gulim.vspace(), 1);
    assert_eq!(gulim.measure_text("! "), 14);
    let syn_gak = load_font(SYN_GAK);
    assert_eq!(syn_gak.char_advance('\u{ac00}'), 9);
}

#[test]
fn optional_ascii_advance_table_overrides_cell_width() {
    let mut bytes = font_bytes(SYN_GULIM);
    let mut table = vec![7u8; 97];
    table[0] = 9;
    bytes.extend_from_slice(&table);
    let font = Ft2Font::parse(&bytes).unwrap();
    assert_eq!(font.kind(), Ft2Kind::Ascii94);
    assert_eq!(font.glyph_count(), 94);
    assert_eq!(font.char_advance(' '), 9);
    assert_eq!(font.char_advance('!'), 7);
    assert_eq!(font.char_advance('~'), 7);
}

#[test]
fn malformed_ft2_inputs_are_rejected() {
    assert_eq!(Ft2Font::parse(&[]), Err(Ft2Error::TooShort { len: 0 }));
    assert_eq!(Ft2Font::parse(&[9]), Err(Ft2Error::TooShort { len: 1 }));
    assert_eq!(Ft2Font::parse(&[0, 11, 0, 0, 0]), Err(Ft2Error::ZeroSize));
    assert_eq!(Ft2Font::parse(&[9, 0, 0, 0, 0]), Err(Ft2Error::ZeroSize));
    let truncated = &font_bytes(EUNJI_CUTE)[..100];
    assert_eq!(
        Ft2Font::parse(truncated),
        Err(Ft2Error::Truncated { expected: 173, len: 100 })
    );
    let syn_gak = font_bytes(SYN_GAK);
    assert_eq!(
        Ft2Font::parse(&syn_gak[..syn_gak.len() - 1]),
        Err(Ft2Error::UnsupportedTrailingBytes { trailing: 1 })
    );
    let mut overlong = font_bytes(SYN_GULIM);
    overlong.extend_from_slice(&[0u8; 7]);
    assert_eq!(
        Ft2Font::parse(&overlong),
        Err(Ft2Error::UnsupportedGlyphCount { glyphs: 95 })
    );
    let syn_gak_tail = &syn_gak[..syn_gak.len() - 2];
    assert!(Ft2Font::parse(syn_gak_tail).is_ok());
}

#[test]
#[ignore = "glyph-level fidelity of composed syllables is pending transcription of the engine cho/jung/jong variant-row LUTs; the real-syllable sample 가 currently composes from variant row 0 cells and must be re-checked against the 0xbc722 composition path before shipping"]
fn composed_syllable_variant_selection_matches_engine_lut() {
    let font = load_font(SYN_GAK);
    let (cho, jung, jong) = Ft2Font::decompose_syllable('가').unwrap();
    let candidate = font
        .compose_syllable_variants(1, cho, 0, jung, 0, jong)
        .unwrap();
    let art = [
        ".#######.", ".......#.", ".......#.", ".......#.", ".......#.",
        ".......##", ".......#.", ".......#.", ".......#.", ".......#.", ".......#.",
    ];
    for (row, line) in art.iter().enumerate() {
        for (column, expected) in line.bytes().enumerate() {
            assert_eq!(
                cell_bits(&candidate, 9, 11)[row * 9 + column],
                expected == b'#',
                "row {row} col {column}"
            );
        }
    }
}
