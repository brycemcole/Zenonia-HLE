use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::{
    render_base_map_rgba, render_map_composite_rgba, render_map_rgba, render_map_rgba_all_layers,
    render_map_rgba_layer0, render_overlay_map_rgba, z3_native_map_composite_rgba,
    z3_native_map_rgba, MapLayout, PzxResource, Zt1Table,
};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn map(id: u16) -> MapLayout {
    let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).unwrap();
    let table = Zt1Table::parse(&bytes).unwrap();
    MapLayout::parse(table.bytes()).unwrap()
}

fn tileset(id: u32) -> PzxResource {
    let bytes = fs::read(app_dir().join(format!("map/{id:03}.pzx"))).unwrap();
    PzxResource::parse(&bytes).unwrap()
}

#[test]
fn real_maps_follow_the_recovered_variable_section_walk() {
    let expected = [
        (
            14u16,
            49u16,
            36u16,
            3u32,
            7u32,
            vec![94, 3915, 9344],
            vec![3915, 9344, 13146],
            vec![(15, 0), (87, 12), (14, 0)],
        ),
        (
            15u16,
            43u16,
            46u16,
            3u32,
            8u32,
            vec![104, 4258, 10041],
            vec![4258, 10041, 14271],
            vec![(10, 0), (81, 14), (14, 0)],
        ),
        (
            150u16,
            30u16,
            22u16,
            100u32,
            1u32,
            vec![34, 1400, 3319],
            vec![1400, 3319, 4837],
            vec![(2, 0), (29, 2), (10, 0)],
        ),
        (
            156u16,
            30u16,
            25u16,
            100u32,
            1u32,
            vec![34, 1884, 4689],
            vec![1884, 4689, 6387],
            vec![(18, 0), (63, 5), (10, 0)],
        ),
        (
            205u16,
            43u16,
            46u16,
            30u32,
            0u32,
            vec![24, 3988],
            vec![3988, 7952],
            vec![(0, 0), (0, 0)],
        ),
        (
            206u16,
            49u16,
            36u16,
            30u32,
            0u32,
            vec![24, 3560],
            vec![3560, 7096],
            vec![(0, 0), (0, 0)],
        ),
    ];

    for (
        id,
        width,
        height,
        tileset_id,
        metadata_count,
        section_offsets,
        section_end_offsets,
        record_counts,
    ) in expected
    {
        let layout = map(id);
        assert_eq!(
            (layout.width(), layout.height()),
            (width, height),
            "map {id}"
        );
        assert_eq!(layout.tileset_id(), tileset_id, "map {id}");
        assert_eq!(layout.metadata_count(), metadata_count, "map {id}");
        assert_eq!(layout.data_offset(), section_offsets[0], "map {id}");
        assert_eq!(layout.section_offsets(), section_offsets, "map {id}");
        assert_eq!(
            layout.section_end_offsets(),
            section_end_offsets,
            "map {id}"
        );
        assert_eq!(layout.footer_offset(), *section_end_offsets.last().unwrap());
        assert!(layout.tail().is_empty(), "map {id}");
        assert_eq!(layout.layers().len(), record_counts.len(), "map {id}");
        for (layer, &(count19, count20)) in record_counts.iter().enumerate() {
            assert_eq!(
                layout.layers()[layer].section_offset(),
                section_offsets[layer]
            );
            assert_eq!(
                layout.layers()[layer].end_offset(),
                section_end_offsets[layer]
            );
            assert_eq!(
                layout.layers()[layer].record_count_19(),
                count19,
                "map {id} layer {layer}"
            );
            assert_eq!(
                layout.layers()[layer].record_count_20(),
                count20,
                "map {id} layer {layer}"
            );
        }
    }
}

#[test]
fn map_001_has_three_sections_and_recovered_nonzero_counts() {
    let layout = map(1);
    assert_eq!(
        (layout.width(), layout.height(), layout.layer_count()),
        (43, 32, 3)
    );
    assert_eq!(layout.tileset_id(), 3);
    assert_eq!(layout.metadata_count(), 1);
    assert_eq!(layout.section_offsets(), &[34, 2794, 6527]);
    assert_eq!(layout.section_end_offsets(), &[2794, 6527, 9439]);
    assert_eq!(
        layout
            .layers()
            .iter()
            .map(|layer| layer
                .values()
                .iter()
                .filter(|value| **value & 0xff != 0)
                .count())
            .collect::<Vec<_>>(),
        [389, 63, 27]
    );
}

fn cell_is_fully_transparent(rgba: &[u8], width: usize, x: usize, y: usize) -> bool {
    (0..16).all(|tile_y| {
        (0..16).all(|tile_x| {
            let offset = ((y * 16 + tile_y) * width * 16 + x * 16 + tile_x) * 4;
            rgba[offset + 3] == 0
        })
    })
}

fn all_layers_empty(map: &MapLayout, x: usize, y: usize) -> bool {
    (0..map.layer_count()).all(|layer| map.tile(layer, x, y).unwrap() & 0xff == 0)
}

#[test]
fn map_001_zero_tiles_are_transparent_over_the_recovered_background() {
    let foreground_map = map(1);
    let foreground_tiles = tileset(3);
    let background_map = map(202);
    let background_tiles = tileset(40);

    assert_eq!(foreground_map.tileset_id(), 3);
    assert_eq!(background_map.tileset_id(), 40);
    assert_eq!(
        foreground_map.width(),
        background_map.width(),
        "Outer Iris and Ground Kanak Floor share the scene grid"
    );
    assert_eq!(foreground_map.height(), background_map.height());
    assert_eq!(
        foreground_tiles
            .frame(0)
            .unwrap()
            .rgba()
            .chunks_exact(4)
            .filter(|pixel| pixel[3] != 0)
            .count(),
        256,
        "tileset 3 frame 0 is opaque and must not stand in for an empty cell"
    );

    let foreground = render_map_rgba(&foreground_map, &foreground_tiles).unwrap();
    let width = usize::from(foreground_map.width());
    let height = usize::from(foreground_map.height());
    let mut empty_cells = 0;
    let mut transparent_cells = 0;
    for y in 0..height {
        for x in 0..width {
            if all_layers_empty(&foreground_map, x, y) {
                empty_cells += 1;
                if cell_is_fully_transparent(&foreground, width, x, y) {
                    transparent_cells += 1;
                }
            }
        }
    }
    assert!(empty_cells > 800);
    assert_eq!(transparent_cells, empty_cells);

    let nonzero_cells_by_layer = foreground_map
        .layers()
        .iter()
        .map(|layer| {
            layer
                .values()
                .iter()
                .filter(|value| **value & 0xff != 0)
                .count()
        })
        .collect::<Vec<_>>();
    assert_eq!(nonzero_cells_by_layer, [389, 63, 27]);

    let composite = render_map_composite_rgba(
        &background_map,
        &background_tiles,
        &foreground_map,
        &foreground_tiles,
    )
    .unwrap();
    let opaque_pixels = composite
        .chunks_exact(4)
        .filter(|pixel| pixel[3] != 0)
        .count();
    assert!(opaque_pixels as f64 / (width * 16 * height * 16) as f64 > 0.95);
}

#[test]
fn production_three_section_maps_render_all_stored_layers_in_order() {
    for (map_id, tileset_id) in [
        (14u16, 3u32),
        (15u16, 3u32),
        (150u16, 100u32),
        (156u16, 100u32),
    ] {
        let layout = map(map_id);
        let tiles = tileset(tileset_id);
        assert_eq!(
            layout.layer_count(),
            3,
            "map {map_id} is a three-section map"
        );

        let production = render_map_rgba(&layout, &tiles).unwrap();
        let primary = render_map_rgba_layer0(&layout, &tiles).unwrap();
        let all_layers = render_map_rgba_all_layers(&layout, &tiles).unwrap();

        assert_eq!(
            production, all_layers,
            "map {map_id} production must include all stored sections"
        );
        assert_ne!(
            production, primary,
            "map {map_id} upper sections must contribute visible content"
        );

        let overlay = render_overlay_map_rgba(&layout, &tiles).unwrap();
        assert_eq!(
            overlay, production,
            "map {map_id} composite foreground selection"
        );
    }
}

#[test]
fn map_ffi_uses_all_layers_and_preserves_sizing_copy_contract() {
    let root = app_dir();
    let tiles = fs::read(root.join("map/003.pzx")).unwrap();
    let map_bytes = fs::read(root.join("map/014.zt1")).unwrap();
    let layout = map(14);
    let expected = render_map_rgba(&layout, &tileset(3)).unwrap();
    let mut width = 0;
    let mut height = 0;
    let sized = unsafe {
        z3_native_map_rgba(
            tiles.as_ptr(),
            tiles.len(),
            map_bytes.as_ptr(),
            map_bytes.len(),
            std::ptr::null_mut(),
            0,
            &mut width,
            &mut height,
        )
    };
    assert_eq!(sized, expected.len());
    assert_eq!(
        (width, height),
        (
            u32::from(layout.width()) * 16,
            u32::from(layout.height()) * 16
        )
    );

    let mut output = vec![0; expected.len()];
    let copied = unsafe {
        z3_native_map_rgba(
            tiles.as_ptr(),
            tiles.len(),
            map_bytes.as_ptr(),
            map_bytes.len(),
            output.as_mut_ptr(),
            output.len(),
            &mut width,
            &mut height,
        )
    };
    assert_eq!(copied, expected.len());
    assert_eq!(output, expected);
}

#[test]
fn representative_field_and_room_maps_render_with_empty_cells() {
    for (map_id, tileset_id) in [
        (14u16, 3u32),
        (15u16, 3u32),
        (150u16, 100u32),
        (156u16, 100u32),
    ] {
        let layout = map(map_id);
        let tiles = tileset(tileset_id);
        assert_eq!(layout.tileset_id(), tileset_id);
        let rgba = render_map_rgba(&layout, &tiles).unwrap();
        let width = usize::from(layout.width());
        let height = usize::from(layout.height());
        let zero_cells_by_layer = (0..layout.layer_count())
            .map(|layer| {
                (0..height)
                    .flat_map(|y| (0..width).map(move |x| (x, y)))
                    .filter(|&(x, y)| layout.tile(layer, x, y).unwrap() & 0xff == 0)
                    .count()
            })
            .collect::<Vec<_>>();
        assert!(
            zero_cells_by_layer.iter().all(|count| *count > 0),
            "map {map_id} should contain low-byte-zero cells in every section"
        );
        assert!(
            rgba.chunks_exact(4).any(|pixel| pixel[3] != 0),
            "map {map_id} should draw at least one tile"
        );
    }
}

#[test]
fn base_maps_draw_frame_zero_but_foreground_maps_keep_it_empty() {
    for (foreground_id, background_id) in [(14u16, 206u16), (15u16, 205u16)] {
        let foreground_map = map(foreground_id);
        let foreground_tiles = tileset(3);
        let background_map = map(background_id);
        let background_tiles = tileset(30);
        let frame_zero = background_tiles.frame(0).unwrap();
        assert_eq!(
            frame_zero
                .rgba()
                .chunks_exact(4)
                .filter(|pixel| pixel[3] != 0)
                .count(),
            256
        );

        let background = render_base_map_rgba(&background_map, &background_tiles).unwrap();
        let automatic_background = render_map_rgba(&background_map, &background_tiles).unwrap();
        assert_eq!(background, automatic_background);
        let background_width = usize::from(background_map.width());
        let (empty_x, empty_y) = (0..usize::from(background_map.height()))
            .flat_map(|y| (0..background_width).map(move |x| (x, y)))
            .find(|&(x, y)| background_map.tile(0, x, y).unwrap() & 0xff == 0)
            .unwrap();
        assert!(!cell_is_fully_transparent(
            &background,
            background_width,
            empty_x,
            empty_y
        ));

        let foreground = render_overlay_map_rgba(&foreground_map, &foreground_tiles).unwrap();
        let foreground_width = usize::from(foreground_map.width());
        let (empty_x, empty_y) = (0..usize::from(foreground_map.height()))
            .flat_map(|y| (0..foreground_width).map(move |x| (x, y)))
            .find(|&(x, y)| all_layers_empty(&foreground_map, x, y))
            .unwrap();
        assert!(cell_is_fully_transparent(
            &foreground,
            foreground_width,
            empty_x,
            empty_y
        ));

        let composite = render_map_composite_rgba(
            &background_map,
            &background_tiles,
            &foreground_map,
            &foreground_tiles,
        )
        .unwrap();
        assert!(!cell_is_fully_transparent(
            &composite,
            foreground_width,
            empty_x,
            empty_y
        ));
    }
}

#[test]
fn base_maps_draw_layer_one_over_frame_zero_underpaint() {
    for (map_id, tileset_id) in [(205u16, 30u32), (206u16, 30u32)] {
        let layout = map(map_id);
        let tiles = tileset(tileset_id);
        let rgba = render_base_map_rgba(&layout, &tiles).unwrap();
        let layer0_only = render_map_rgba_layer0(&layout, &tiles).unwrap();
        assert!(
            layout.layers()[1]
                .values()
                .iter()
                .any(|value| *value & 0xff != 0),
            "base map {map_id} must contain upper-section tiles"
        );
        assert_ne!(rgba, layer0_only, "base map {map_id} must draw layer 1");
    }
}

#[test]
fn composite_ffi_matches_the_rust_renderer_and_sizing_pass() {
    let root = app_dir();
    let background_tiles = fs::read(root.join("map/030.pzx")).unwrap();
    let background_map = fs::read(root.join("map/205.zt1")).unwrap();
    let foreground_tiles = fs::read(root.join("map/003.pzx")).unwrap();
    let foreground_map = fs::read(root.join("map/015.zt1")).unwrap();
    let expected =
        render_map_composite_rgba(&map(205), &tileset(30), &map(15), &tileset(3)).unwrap();
    let mut width = 0;
    let mut height = 0;
    let sized = unsafe {
        z3_native_map_composite_rgba(
            background_tiles.as_ptr(),
            background_tiles.len(),
            background_map.as_ptr(),
            background_map.len(),
            foreground_tiles.as_ptr(),
            foreground_tiles.len(),
            foreground_map.as_ptr(),
            foreground_map.len(),
            std::ptr::null_mut(),
            0,
            &mut width,
            &mut height,
        )
    };
    assert_eq!(sized, expected.len());
    assert_eq!((width, height), (43 * 16, 46 * 16));
    let mut output = vec![0; expected.len()];
    let copied = unsafe {
        z3_native_map_composite_rgba(
            background_tiles.as_ptr(),
            background_tiles.len(),
            background_map.as_ptr(),
            background_map.len(),
            foreground_tiles.as_ptr(),
            foreground_tiles.len(),
            foreground_map.as_ptr(),
            foreground_map.len(),
            output.as_mut_ptr(),
            output.len(),
            &mut width,
            &mut height,
        )
    };
    assert_eq!(copied, expected.len());
    assert_eq!(output, expected);
}

#[test]
fn placement_pzx_layouts_reference_valid_images_and_actions() {
    use std::io::Read;
    use zenonia3_native_core::*;
    let package = fs::File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../ios-launcher/Zenonia3.z3pkg")).unwrap();
    let mut archive = zip::ZipArchive::new(package).unwrap();
    let mut checked = 0;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        if !(file.name().contains("/obj/") || file.name().contains("/char/")) || !file.name().ends_with(".pzx") { continue; }
        let name = file.name().to_string();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let images = PzxResource::parse(&bytes).unwrap();
        unsafe {
            let layout = z3_native_pzx_layout_create(bytes.as_ptr(), bytes.len());
            let offsets: Vec<_> = [4, 8, 12].map(|i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize).into();
            let start = offsets[1];
            let end = offsets.iter().copied().filter(|offset| *offset > start).min().unwrap_or(bytes.len());
            let mut wrapped = b"PZF\x01".to_vec();
            wrapped.extend_from_slice(&bytes[start..end]);
            assert!(!layout.is_null(), "{name}: {:?}", animation_player::PzfResource::parse(&wrapped));
            let resource = &*layout;
            for frame in 0..resource.frame_count() {
                for piece in resource.frame(frame).unwrap().pieces() {
                    assert!((piece.image_index as usize) < images.frame_count(), "{name} frame {frame}");
                }
            }
            let mut entry = NativePzaEntry { image_index: 0, dx: 0, dy: 0 };
            assert!(z3_native_pzx_action_entry(bytes.as_ptr(), bytes.len(), 0, &mut entry), "{name}");
            assert!((entry.image_index as usize) < resource.frame_count(), "{name}");
            assert!(!z3_native_pzx_action_entry(bytes.as_ptr(), bytes.len(), u32::MAX, &mut entry));
            z3_native_pzf_destroy(layout);
        }
        checked += 1;
    }
    assert_eq!(checked, 231);
}

#[test]
fn retail_fairy_and_title_icons_apply_indexed_palettes_before_rgba() {
    use zenonia3_native_core::{mpl::MplPalettes, z3_native_pzx_palette_frame_rgba};
    for (asset, frame_index) in [("com/Fairy", 0usize), ("dynamic/ItemIconComm", 48)] {
        let bytes = fs::read(app_dir().join(format!("{asset}.pzx"))).unwrap();
        let mpl = fs::read(app_dir().join(format!("{asset}.mpl"))).unwrap();
        let palettes = MplPalettes::parse(&mpl).unwrap();
        let original = PzxResource::parse(&bytes).unwrap();
        let base = original.frame(frame_index).unwrap().rgba();
        let solid_red = vec![0xf800; 256];
        let red = PzxResource::parse_with_palette(&bytes, Some(&solid_red)).unwrap();
        let red_pixels = red.frame(frame_index).unwrap().rgba();
        assert!(base.chunks_exact(4).any(|p| p[3] != 0));
        for (before, after) in base.chunks_exact(4).zip(red_pixels.chunks_exact(4)) {
            assert_eq!(before[3], after[3]);
            if before[3] != 0 { assert_eq!(after, &[255, 0, 0, 255]); }
        }
        let mut variants = Vec::new();
        for variant in 0..palettes.variant_count() {
            let decoded = PzxResource::parse_with_palette(&bytes, palettes.palette(variant)).unwrap();
            let expected = decoded.frame(frame_index).unwrap().rgba();
            let mut output = vec![0xa5; expected.len()];
            unsafe {
                let call = |out, capacity| z3_native_pzx_palette_frame_rgba(bytes.as_ptr(), bytes.len(), mpl.as_ptr(), mpl.len(), variant as u32, frame_index as u32, out, capacity);
                assert_eq!(call(std::ptr::null_mut(), 0), expected.len());
                assert_eq!(call(output.as_mut_ptr(), output.len() - 1), expected.len());
                assert!(output.iter().all(|b| *b == 0xa5));
                assert_eq!(call(output.as_mut_ptr(), output.len()), expected.len());
            }
            assert_eq!(output, expected);
            variants.push(output);
        }
        assert!(variants.windows(2).any(|pair| pair[0] != pair[1]));
        let mut untouched = [0xa5; 16];
        unsafe {
            assert_eq!(z3_native_pzx_palette_frame_rgba(bytes.as_ptr(), bytes.len(), mpl.as_ptr(), mpl.len(), palettes.variant_count() as u32, frame_index as u32, untouched.as_mut_ptr(), untouched.len()), 0);
        }
        assert_eq!(untouched, [0xa5; 16]);
        assert_eq!(PzxResource::parse(&bytes).unwrap().frame(frame_index).unwrap().rgba(), base);
    }
}
