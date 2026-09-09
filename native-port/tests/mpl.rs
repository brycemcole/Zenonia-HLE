use std::path::{Path, PathBuf};
use zenonia3_native_core::mpl::{MplError, MplFile};

fn payload_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
        .canonicalize()
        .unwrap()
}

fn collect_mpl(root: &Path, paths: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_mpl(&path, paths);
        } else if path.extension().and_then(|value| value.to_str()) == Some("mpl") {
            paths.push(path);
        }
    }
}

fn mpl_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    collect_mpl(&payload_dir(), &mut paths);
    paths.sort();
    paths
}

#[test]
fn all_real_mpl_files_parse_losslessly() {
    let paths = mpl_paths();
    assert_eq!(paths.len(), 214);
    for path in paths {
        let bytes = std::fs::read(&path).unwrap();
        let parsed =
            MplFile::parse(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(
            parsed.raw_bytes(),
            &bytes[..],
            "lossless round trip {}",
            path.display()
        );
        assert_eq!(
            parsed.palette_bytes(),
            &bytes[4 + parsed.header_word_count() as usize * 2..]
        );
    }
}

#[test]
fn mpl_header_word_count_matches_variant_tag() {
    let mut checked = 0usize;
    for path in mpl_paths() {
        let bytes = std::fs::read(&path).unwrap();
        let parsed = MplFile::parse(&bytes).unwrap();
        let tag = parsed.tag();
        let count = parsed.header_word_count();
        // 0x230 -> 10 words, 0x330 -> 14, 0x430 -> 18, 0x530 -> 22, 0x630 -> 26, 0x730 -> 30.
        let expected = ((tag >> 8) & 0x0f) as u16 * 4 + 2;
        assert_eq!(count, expected, "{}: tag {tag:04x}", path.display());
        checked += 1;
    }
    assert_eq!(checked, 214);
}

#[test]
fn mpl_representative_palette_entries_are_u16_rgb565() {
    let path = payload_dir().join("char/001.mpl");
    let bytes = std::fs::read(&path).unwrap();
    let parsed = MplFile::parse(&bytes).unwrap();
    let entries = parsed.palette_entries().collect::<Vec<_>>();
    assert!(!entries.is_empty());
    assert_eq!(entries.len(), parsed.palette_bytes().len() / 2);
}

#[test]
fn mpl_payload_parity_matches_corpus() {
    let mut even = 0usize;
    let mut odd_paths = Vec::new();
    for path in mpl_paths() {
        let bytes = std::fs::read(&path).unwrap();
        let parsed = MplFile::parse(&bytes).unwrap();
        assert_eq!(
            parsed.palette_entry_count(),
            parsed.palette_bytes().len() / 2
        );
        if parsed.has_odd_trailing_byte() {
            assert!(parsed.palette_trailing_byte().is_some());
            odd_paths.push(path);
        } else {
            assert!(parsed.palette_trailing_byte().is_none());
            even += 1;
        }
    }
    assert_eq!(even, 183);
    assert_eq!(odd_paths.len(), 31);
}

#[test]
fn mpl_rejects_truncated_and_short_inputs() {
    assert_eq!(MplFile::parse(&[]), Err(MplError::TooShort { len: 0 }));
    let bytes = vec![0x30, 0x04, 0x12, 0x00, 0x00];
    assert_eq!(MplFile::parse(&bytes), Err(MplError::TooShort { len: 5 }));
    let bytes = vec![0x30, 0x04, 0xff, 0xff, 0x00, 0x00];
    assert!(matches!(
        MplFile::parse(&bytes),
        Err(MplError::TruncatedHeader { .. })
    ));
}


#[test]
fn item_and_fairy_variants_match_independent_record_boundaries() {
    use zenonia3_native_core::mpl::MplPalettes;
    for (name, starts, size, colors, second_colors) in [
        ("dynamic/ItemIconComm.mpl", [18, 129, 240, 351], 111, 55, [0x41c6, 0x3208, 0x3a06, 0x41a8]),
        ("com/Fairy.mpl", [18, 95, 172, 249], 77, 38, [0xfa6a, 0x4aff, 0xb7e9, 0xd27f]),
    ] {
        let bytes = std::fs::read(payload_dir().join(name)).unwrap();
        let parsed = MplPalettes::parse(&bytes).unwrap();
        assert_eq!(parsed.variant_count(), 4);
        assert_eq!(bytes.len(), starts[3] + size);
        for variant in 0..4 {
            let palette = parsed.palette(variant).unwrap();
            assert_eq!(palette.len(), colors);
            assert_eq!(palette[0], 0xf81f);
            assert_eq!(palette[1], second_colors[variant]);
            let expected: Vec<u16> = (0..colors).map(|index| {
                let offset = starts[variant] + 1 + 2 * index;
                u16::from(bytes[offset]) | (u16::from(bytes[offset + 1]) << 8)
            }).collect();
            assert_eq!(palette, expected);
        }
        assert_eq!(parsed.palette(4), None);
        assert_eq!(parsed.palette(usize::MAX), None);
    }
}

#[test]
fn mpl_palette_zero_color_count_means_256_rgb565_entries() {
    use zenonia3_native_core::mpl::MplPalettes;
    let mut bytes = vec![0x30, 1, 6, 0, 0, 0, 0];
    let expected: Vec<u16> = (0..256u16).map(|i| i.wrapping_mul(257)).collect();
    for color in &expected { bytes.extend_from_slice(&color.to_le_bytes()); }
    let parsed = MplPalettes::parse(&bytes).unwrap();
    assert_eq!(parsed.palette(0), Some(expected.as_slice()));
}

#[test]
fn mpl_palette_offsets_counts_and_record_bounds_are_strict() {
    use zenonia3_native_core::mpl::{MplPaletteError, MplPalettes};
    let valid = vec![0x30, 2, 10, 0, 0, 0, 13, 0, 0, 0, 1, 0x34, 0x12, 2, 0xcd, 0xab, 0xff, 0xff];
    let parsed = MplPalettes::parse(&valid).unwrap();
    assert_eq!(parsed.palette(0), Some([0x1234].as_slice()));
    assert_eq!(parsed.palette(1), Some([0xabcd, 0xffff].as_slice()));
    for length in 0..valid.len() {
        assert!(MplPalettes::parse(&valid[..length]).is_err(), "length {length}");
    }
    for format in [0x00, 0x20, 0x31, 0xff] {
        let mut bytes = valid.clone(); bytes[0] = format;
        assert_eq!(MplPalettes::parse(&bytes), Err(MplPaletteError::UnsupportedFormat(format)));
    }
    assert_eq!(MplPalettes::parse(&[0x30, 0]), Err(MplPaletteError::Empty));
    for (field, offset) in [(2, 0u32), (2, 9), (2, 11), (6, 9), (6, 10), (6, 12), (6, 18), (6, u32::MAX)] {
        let mut bytes = valid.clone(); bytes[field..field + 4].copy_from_slice(&offset.to_le_bytes());
        assert!(MplPalettes::parse(&bytes).is_err(), "field {field}, offset {offset}");
    }
    for (field, value) in [(1, 1), (1, 3), (10, 0), (10, 2), (13, 1), (13, 3)] {
        let mut bytes = valid.clone(); bytes[field] = value;
        assert!(MplPalettes::parse(&bytes).is_err(), "field {field}, value {value}");
    }
    let mut trailing = valid.clone(); trailing.push(0);
    assert!(MplPalettes::parse(&trailing).is_err());
    assert_eq!(parsed.palette(0), Some([0x1234].as_slice()));
}

#[test]
fn all_retail_mpl_variants_have_valid_offset_records() {
    use zenonia3_native_core::mpl::MplPalettes;
    for path in mpl_paths() {
        let bytes = std::fs::read(&path).unwrap();
        let parsed = MplPalettes::parse(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(parsed.variant_count(), usize::from(bytes[1]));
        for variant in 0..parsed.variant_count() {
            assert!((1..=256).contains(&parsed.palette(variant).unwrap().len()));
        }
    }
}
