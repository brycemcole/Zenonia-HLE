#[path = "../src/animation_player.rs"]
mod animation_player;

use std::fs;
use std::path::{Path, PathBuf};

use animation_player::{
    advance_action_by_ticks, advance_by_milliseconds, load_animation_set,
    pza_action_for_cardinal_direction, select_action_frame, select_directional_action_frame,
    PlayerAnimationCursor, PZA_ACTION_COUNT, PZA_FILE_COUNT, PZD_FILE_COUNT, PZF_FILE_COUNT,
};
use zenonia3_native_core::tables::XlsPCAction;

fn app_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn pc_root() -> PathBuf {
    app_root().join("pc")
}

fn data_root() -> PathBuf {
    app_root().join("data")
}

#[test]
fn real_pc_animation_set_has_expected_file_counts_and_shapes() {
    let set = load_animation_set(pc_root()).unwrap();
    assert_eq!(set.pza.len(), PZA_FILE_COUNT);
    assert_eq!(set.pzf.len(), PZF_FILE_COUNT);
    assert_eq!(set.pzd.len(), PZD_FILE_COUNT);
    assert_eq!(set.action_table, data_root().join("XlsPCAction.zt1"));

    for (path, resource) in &set.pza {
        assert_eq!(resource.action_count(), PZA_ACTION_COUNT, "{path:?}");
        assert_eq!(resource.declared_length(), 104, "{path:?}");
        for action in 0..PZA_ACTION_COUNT {
            assert!(resource.entry_count(action) > 0, "{path:?} action {action}");
        }
    }

    let expected_pzf = [
        ("armor/000.pzf", 217),
        ("armor/001.pzf", 250),
        ("armor/002.pzf", 280),
        ("armor/003.pzf", 251),
        ("effect/000.pzf", 217),
        ("effect/001.pzf", 250),
        ("effect/002.pzf", 280),
        ("effect/003.pzf", 251),
        ("head/000.pzf", 217),
        ("head/001.pzf", 250),
        ("head/002.pzf", 280),
        ("head/003.pzf", 251),
        ("side_hand/000.pzf", 217),
        ("side_hand/001.pzf", 250),
        ("side_hand/002.pzf", 280),
        ("weapon/000.pzf", 217),
        ("weapon/001.pzf", 250),
        ("weapon/002.pzf", 280),
        ("weapon/003.pzf", 251),
    ];
    assert_eq!(set.pzf.len(), expected_pzf.len());
    for ((path, resource), (relative, frame_count)) in set.pzf.iter().zip(expected_pzf) {
        assert_eq!(path.strip_prefix(pc_root()).unwrap(), Path::new(relative));
        assert_eq!(resource.frame_count(), frame_count, "{path:?}");
        assert!(resource.global_table().is_empty(), "{path:?}");
        for frame in 0..resource.frame_count() {
            assert!(resource.frame(frame).unwrap().bytes().len() >= 2);
        }
    }

    let action_table = XlsPCAction::parse(&fs::read(set.action_table).unwrap()).unwrap();
    assert_eq!(action_table.record_count(), 64);
    assert_eq!(action_table.record_size(), 16);
    assert_eq!(action_table.action_type(0), Some(2));
    assert_eq!(action_table.action_type(2), Some(7));
}

#[test]
fn real_pza_action_records_drive_idle_walk_and_attack() {
    let set = load_animation_set(pc_root()).unwrap();
    let pza = &set.pza[0].1;
    assert_eq!(pza.entry_count(0), 4);
    assert_eq!(pza.entry_count(6), 4);
    assert_eq!(pza.entry_count(14), 4);

    let idle_first = pza.entry(0, 0).unwrap();
    assert_eq!(idle_first.image_index(), 14);
    assert_eq!(idle_first.hold_byte(), 2);
    assert_eq!(idle_first.dx(), 0);
    assert_eq!(idle_first.dy(), 0);
    assert_eq!(idle_first.flag(), 0);

    let mut cursor = PlayerAnimationCursor::new();
    assert_eq!(select_action_frame(pza, 0, &cursor).unwrap().0, 0);
    assert_eq!(select_action_frame(pza, 0, &cursor).unwrap().2, 14);
    cursor.advance(pza.entry_count(0));
    assert_eq!(cursor.frame(), 1);
    assert_eq!(select_action_frame(pza, 0, &cursor).unwrap().2, 15);

    cursor.reset();
    let action6 = select_action_frame(pza, 6, &cursor).unwrap();
    assert_eq!(action6.0, 6);
    assert_eq!(action6.1, pza.entry(6, 0).unwrap());
    assert_eq!(action6.2, action6.1.image_index());

    cursor.reset();
    let action14 = select_action_frame(pza, 14, &cursor).unwrap();
    assert_eq!(action14.0, 14);
    assert_eq!(action14.1, pza.entry(14, 0).unwrap());
    assert_eq!(action14.2, action14.1.image_index());
}

#[test]
fn original_cardinal_selector_preserves_groups_and_rejects_invalid_indices() {
    let set = load_animation_set(pc_root()).unwrap();
    for (_, pza) in &set.pza {
        let cursor = PlayerAnimationCursor::new();
        for group in 0..26 {
            for direction in 0..4 {
                let (index, entry, image) =
                    select_directional_action_frame(pza, group, direction, &cursor).unwrap();
                assert_eq!(index, group * 4 + usize::from(direction));
                assert_eq!(entry, pza.entry(index, 0).unwrap());
                assert_eq!(image, entry.image_index());
            }
        }
        assert!(select_directional_action_frame(pza, 26, 0, &cursor).is_none());
        assert!(select_directional_action_frame(pza, 0, 4, &cursor).is_none());
        assert!(select_action_frame(pza, 104, &cursor).is_none());
    }
    assert_eq!(pza_action_for_cardinal_direction(usize::MAX, 0), None);
    let pza = &set.pza[0].1;
    let cursor = PlayerAnimationCursor::new();
    let first_images: Vec<u16> = (0..4)
        .map(|direction| {
            select_directional_action_frame(pza, 0, direction, &cursor)
                .unwrap()
                .2
        })
        .collect();
    assert_eq!(first_images, [14, 9, 0, 4]);
}

#[test]
fn direction_codes_decode_as_contiguous_nine_way_index() {
    use animation_player::{
        direction_index_for_code, ANIMATION_SET_NONE, ANIMATION_SET_TIMED,
        ANIMATION_SET_TIMED_TICKS,
    };

    for code in 0xbf..=0xc7 {
        assert_eq!(direction_index_for_code(code), Some((code - 0xbf) as usize));
    }
    assert_eq!(direction_index_for_code(0xbe), None);
    assert_eq!(direction_index_for_code(0xc8), None);

    assert_eq!(ANIMATION_SET_NONE, -1);
    assert_eq!(ANIMATION_SET_TIMED, 2);
    assert_eq!(ANIMATION_SET_TIMED_TICKS, 40);
}

#[test]
fn malformed_animation_headers_are_rejected() {
    assert!(animation_player::PzaResource::parse(b"bad").is_err());
    assert!(animation_player::PzfResource::parse(b"bad").is_err());
}

#[test]
fn retail_pza_entries_carry_sane_hold_bytes_and_small_offsets() {
    let set = load_animation_set(pc_root()).unwrap();
    let mut hold_bytes = std::collections::BTreeSet::new();
    let mut max_offset = 0i16;
    let mut entry_total = 0usize;
    for (path, pza) in &set.pza {
        for action in 0..PZA_ACTION_COUNT {
            for frame in 0..pza.entry_count(action) {
                let entry = pza.entry(action, frame).unwrap();
                hold_bytes.insert(entry.hold_byte());
                max_offset = max_offset.max(entry.dx().abs()).max(entry.dy().abs());
                assert_eq!(entry.flag(), 0, "{path:?} action {action} frame {frame}");
                entry_total += 1;
            }
        }
    }
    assert_eq!(entry_total, 4720);
    assert_eq!(
        hold_bytes.into_iter().collect::<Vec<_>>(),
        vec![0u8, 1, 2, 3, 4, 5, 6, 7, 8, 20]
    );
    assert!(
        max_offset == 300,
        "offset out of retail range: {max_offset}"
    );
}

#[test]
fn retail_action6_uses_the_supplied_tick_interpretation() {
    let set = load_animation_set(pc_root()).unwrap();
    let pza = &set.pza[0].1;
    let action6 = pza.action(6).unwrap();
    assert_eq!(
        action6
            .iter()
            .map(|entry| entry.hold_byte())
            .collect::<Vec<_>>(),
        vec![2u8, 2, 2, 2]
    );

    let mut cursor = PlayerAnimationCursor::new();
    assert_eq!(advance_action_by_ticks(action6, &mut cursor, 1).frame, 0);
    assert_eq!(advance_action_by_ticks(action6, &mut cursor, 1).frame, 1);
    assert_eq!(advance_action_by_ticks(action6, &mut cursor, 1).frame, 1);

    let mut loop_cursor = PlayerAnimationCursor::new();
    let full = advance_action_by_ticks(action6, &mut loop_cursor, 8);
    assert_eq!(full.frames_advanced, 4);
    assert!(full.wrapped);
    assert_eq!(full.frame, 0);
}

#[test]
fn animation_timing_is_driven_by_elapsed_milliseconds_not_call_count() {
    let set = load_animation_set(pc_root()).unwrap();
    let pza = &set.pza[0].1;
    let action6 = pza.action(6).unwrap();
    // The retail tick period is unproven; this test only proves that timing
    // depends on elapsed milliseconds, so it picks an explicit period.
    let tick = 33u32;

    let mut steady = PlayerAnimationCursor::new();
    let mut steady_remainder = 0;
    let mut steady_frames = 0;
    for _ in 0..60 {
        steady_frames +=
            advance_by_milliseconds(action6, &mut steady, tick, tick, &mut steady_remainder)
                .unwrap()
                .frames_advanced;
    }

    let mut bursty = PlayerAnimationCursor::new();
    let mut bursty_remainder = 0;
    let mut bursty_frames = 0;
    for _ in 0..20 {
        bursty_frames +=
            advance_by_milliseconds(action6, &mut bursty, tick * 3, tick, &mut bursty_remainder)
                .unwrap()
                .frames_advanced;
    }

    assert_eq!(steady_frames, bursty_frames);
    assert_eq!(steady.frame(), bursty.frame());

    let mut idle = PlayerAnimationCursor::new();
    let mut idle_remainder = 0;
    let zero = advance_by_milliseconds(action6, &mut idle, 0, tick, &mut idle_remainder).unwrap();
    assert_eq!(zero.frames_advanced, 0);
    assert_eq!(idle.frame(), 0);

    let mut sub = PlayerAnimationCursor::new();
    let mut sub_remainder = 0;
    for _ in 0..3 {
        assert_eq!(
            advance_by_milliseconds(action6, &mut sub, 1, tick, &mut sub_remainder)
                .unwrap()
                .frames_advanced,
            0
        );
    }
    assert_eq!(sub.frame(), 0);
}

#[test]
fn a_zero_tick_period_is_rejected_instead_of_defaulted() {
    let set = load_animation_set(pc_root()).unwrap();
    let pza = &set.pza[0].1;
    let action6 = pza.action(6).unwrap();
    let mut cursor = PlayerAnimationCursor::new();
    let mut remainder = 0;
    assert!(advance_by_milliseconds(action6, &mut cursor, 100, 0, &mut remainder).is_err());
    assert_eq!(cursor.frame(), 0);
}

#[test]
fn action14_reports_completion_under_the_supplied_tick_interpretation() {
    let set = load_animation_set(pc_root()).unwrap();
    let pza = &set.pza[0].1;
    let action14 = pza.action(14).unwrap();
    let total: u32 = action14
        .iter()
        .map(|entry| u32::from(entry.hold_byte()))
        .sum();
    assert_eq!(action14.len(), 4);
    assert_eq!(total, 4);

    let mut cursor = PlayerAnimationCursor::new();
    let before = advance_action_by_ticks(action14, &mut cursor, total - 1);
    assert!(!before.wrapped);

    let finish = advance_action_by_ticks(action14, &mut cursor, 1);
    assert!(finish.wrapped);
    assert_eq!(cursor.frame(), 0);
}

#[test]
fn library_and_animation_pza_parsers_agree_across_the_retail_corpus() {
    let set = load_animation_set(pc_root()).unwrap();
    let mut compared = 0usize;
    for (path, mine) in &set.pza {
        let bytes = fs::read(path).unwrap();
        let theirs = zenonia3_native_core::PzaResource::parse(&bytes).unwrap();
        assert_eq!(theirs.action_count(), mine.action_count(), "{path:?}");
        for action in 0..mine.action_count() {
            let theirs_action = theirs.action(action).unwrap();
            assert_eq!(
                theirs_action.entry_count(),
                mine.entry_count(action),
                "{path:?} action {action}"
            );
            for frame in 0..mine.entry_count(action) {
                let a = mine.entry(action, frame).unwrap();
                let b = theirs_action.entry(frame).unwrap();
                assert_eq!(
                    a.image_index(),
                    b.image_index(),
                    "{path:?} {action}/{frame}"
                );
                assert_eq!(a.dx(), b.dx(), "{path:?} {action}/{frame}");
                assert_eq!(a.dy(), b.dy(), "{path:?} {action}/{frame}");
                assert_eq!(a.flags(), b.flags(), "{path:?} {action}/{frame}");
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 4720);
}

#[test]
fn malformed_indexed_lengths_and_piece_counts_are_rejected() {
    use std::io::{Read, Write};
    let original = fs::read(pc_root().join("armor/000.pzf")).unwrap();
    let count = u16::from_le_bytes(original[5..7].try_into().unwrap()) as usize;
    let table_end = 7 + (count + 1) * 4;
    let mut bad = original.clone();
    bad[table_end] ^= 1;
    assert!(animation_player::PzfResource::parse(&bad).is_err());
    bad = original.clone();
    bad[7] = 1;
    assert!(animation_player::PzfResource::parse(&bad).is_err());
    let mut body = Vec::new();
    flate2::read::ZlibDecoder::new(&original[table_end + 4..])
        .read_to_end(&mut body)
        .unwrap();
    body[0] = 255;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&body).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut bad = original[..table_end].to_vec();
    bad.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    bad.extend_from_slice(&compressed);
    assert!(animation_player::PzfResource::parse(&bad).is_err());
    assert!(zenonia3_native_core::PzfResource::parse(&bad).is_err());
}

#[test]
fn tentative_tick_math_handles_large_elapsed_values() {
    let set = load_animation_set(pc_root()).unwrap();
    let entries = set.pza[0].1.action(6).unwrap();
    let mut cursor = PlayerAnimationCursor::new();
    let advance = advance_action_by_ticks(entries, &mut cursor, u32::MAX);
    assert_eq!(advance.frames_advanced, u32::MAX / 2);
    assert_eq!(cursor.frame(), 3);
    assert_eq!(cursor.ticks_elapsed(), 1);
    let mut cursor = PlayerAnimationCursor::new();
    let mut remainder = u32::MAX - 1;
    let advance =
        advance_by_milliseconds(entries, &mut cursor, u32::MAX, u32::MAX, &mut remainder).unwrap();
    assert_eq!(advance.frames_advanced, 0);
    assert_eq!(cursor.ticks_elapsed(), 1);
    assert_eq!(remainder, u32::MAX - 1);
}

#[test]
fn native_piece_bridge_retains_offsets_effects_and_rejects_invalid_indices() {
    use zenonia3_native_core::*;
    let bytes = fs::read(pc_root().join("armor/000.pzf")).unwrap();
    unsafe {
        let resource = z3_native_pzf_create(bytes.as_ptr(), bytes.len());
        assert!(!resource.is_null());
        assert_eq!(z3_native_pzf_piece_count(resource, 0), 6);
        let mut piece = NativePzfPiece::default();
        assert!(z3_native_pzf_piece(resource, 0, 0, &mut piece));
        assert_eq!(
            (piece.image_index, piece.dx, piece.dy, piece.effect_count),
            (3, -8, -2, 1)
        );
        let (mut opcode, mut payload, mut has_payload) = (0, 99, true);
        assert!(z3_native_pzf_effect(
            resource,
            0,
            0,
            0,
            &mut opcode,
            &mut payload,
            &mut has_payload
        ));
        assert_eq!((opcode, payload, has_payload), (3, 0, false));
        assert!(!z3_native_pzf_piece(resource, u32::MAX, 0, &mut piece));
        assert!(!z3_native_pzf_piece(resource, 0, 6, &mut piece));
        assert!(!z3_native_pzf_effect(
            resource,
            0,
            0,
            1,
            &mut opcode,
            &mut payload,
            &mut has_payload
        ));
        assert_eq!(z3_native_pzf_piece_count(std::ptr::null(), 0), 0);
        assert!(z3_native_pzf_create(std::ptr::null(), 0).is_null());
        z3_native_pzf_destroy(resource);
        z3_native_pzf_destroy(std::ptr::null_mut());
    }
}

#[test]
fn native_piece_bridge_matches_every_retail_piece_and_effect() {
    use zenonia3_native_core::*;
    let set = load_animation_set(pc_root()).unwrap();
    let mut frames = 0;
    let mut effects_with_payload = 0;
    for (path, expected) in &set.pzf {
        let bytes = fs::read(path).unwrap();
        unsafe {
            let resource = z3_native_pzf_create(bytes.as_ptr(), bytes.len());
            assert!(!resource.is_null(), "{path:?}");
            for frame_index in 0..expected.frame_count() {
                let frame = expected.frame(frame_index).unwrap();
                assert_eq!(
                    z3_native_pzf_piece_count(resource, frame_index as u32) as usize,
                    frame.pieces().len()
                );
                for (piece_index, piece) in frame.pieces().iter().enumerate() {
                    let mut actual = NativePzfPiece::default();
                    assert!(z3_native_pzf_piece(
                        resource,
                        frame_index as u32,
                        piece_index as u32,
                        &mut actual
                    ));
                    assert_eq!(
                        (actual.image_index, actual.dx, actual.dy),
                        (piece.image_index, piece.dx, piece.dy)
                    );
                    for (effect_index, effect) in piece.effects.iter().enumerate() {
                        let (mut opcode, mut payload, mut present) = (0, 0, false);
                        assert!(z3_native_pzf_effect(
                            resource,
                            frame_index as u32,
                            piece_index as u32,
                            effect_index as u32,
                            &mut opcode,
                            &mut payload,
                            &mut present
                        ));
                        assert_eq!(opcode, effect.opcode);
                        assert_eq!(present, effect.payload.is_some());
                        assert_eq!(payload, effect.payload.map(u32::from_le_bytes).unwrap_or(0));
                        effects_with_payload += usize::from(present);
                    }
                }
                frames += 1;
            }
            z3_native_pzf_destroy(resource);
        }
    }
    assert_eq!(frames, 4739);
    assert_eq!(effects_with_payload, 2610);
}

#[test]
fn retail_player_animation_references_resolve_through_pzf_to_pzd() {
    let set = load_animation_set(pc_root()).unwrap();
    let mut references = 0;
    for (path, pzf) in &set.pzf {
        let class = path
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let pza = &set.pza[class].1;
        for action in 0..pza.action_count() {
            for entry in pza.action(action).unwrap() {
                assert!(
                    pzf.frame(entry.image_index() as usize).is_some(),
                    "{path:?} action{action} frame{}",
                    entry.image_index()
                );
            }
        }
        let directory = path.parent().unwrap().join(class.to_string());
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|value| value.to_str()) != Some("pzd") {
                continue;
            }
            let images =
                zenonia3_native_core::PzdResource::parse(&fs::read(&path).unwrap()).unwrap();
            for frame in 0..pzf.frame_count() {
                for piece in pzf.frame(frame).unwrap().pieces() {
                    assert!(
                        images.frame(piece.image_index as usize).is_some(),
                        "{path:?} frame{frame} image{} count{}",
                        piece.image_index,
                        images.frame_count()
                    );
                    references += 1;
                }
            }
        }
    }
    assert!(references > 9200);
}

#[test]
fn cached_pzd_bridge_preserves_all_retail_pixels() {
    use zenonia3_native_core::*;
    let set = load_animation_set(pc_root()).unwrap();
    for path in &set.pzd {
        let bytes = fs::read(path).unwrap();
        let expected = PzdResource::parse(&bytes).unwrap();
        unsafe {
            let resource = z3_native_pzd_create(bytes.as_ptr(), bytes.len());
            assert!(!resource.is_null());
            assert_eq!(
                z3_native_pzd_count(resource) as usize,
                expected.frame_count()
            );
            for index in 0..expected.frame_count() {
                let (mut width, mut height, mut length) = (0, 0, 0);
                let pixels = z3_native_pzd_pixels(
                    resource,
                    index as u32,
                    &mut width,
                    &mut height,
                    &mut length,
                );
                assert!(!pixels.is_null());
                let frame = expected.frame(index).unwrap();
                assert_eq!(
                    (width, height),
                    (u32::from(frame.width()), u32::from(frame.height()))
                );
                assert_eq!(std::slice::from_raw_parts(pixels, length), frame.rgba());
            }
            let (mut width, mut height, mut length) = (0, 0, 0);
            assert!(
                z3_native_pzd_pixels(resource, u32::MAX, &mut width, &mut height, &mut length)
                    .is_null()
            );
            z3_native_pzd_destroy(resource);
        }
    }
}

#[test]
fn recovered_rgb565_extrema_blend_channels_independently() {
    use animation_player::composite_rgb565;
    assert_eq!(composite_rgb565(0xf800, 0x07ff, 6), Some(0xffff));
    assert_eq!(composite_rgb565(0xf800, 0x07ff, 7), Some(0));
    assert_eq!(composite_rgb565(0x8410, 0xffff, 7), Some(0x8410));
    assert_eq!(composite_rgb565(0x8410, 0, 6), Some(0x8410));
    assert_eq!(composite_rgb565(0x1234, 0xffff, 0), Some(0x1234));
    assert_eq!(composite_rgb565(0, 0, 13), None);
}

#[test]
fn recovered_color_payload_modes_match_rgb565_arithmetic() {
    use animation_player::composite_rgb565_with_payload as blend;
    assert_eq!(blend(0x1234, 0xabcd, 11, 0xffff07e0), Some(0x07e0));
    assert_eq!(blend(0xffff, 0, 12, 0), Some(0x7bef));
    assert_eq!(blend(0xffff, 0xabcd, 12, 0xffff), Some(0xf7de));
    assert_eq!(blend(0xf800, 0, 13, 0x07ff), Some(0xffff));
    assert_eq!(blend(0xffff, 0, 13, 0xffff), Some(0xffff));
    assert_eq!(blend(0x0821, 0xffff, 13, 0x0821), Some(0x1042));
    assert_eq!(blend(0, 0, 1, 0), None);
}

#[test]
fn recovered_alpha_modes_keep_retail_rounding_and_full_strength_special_case() {
    use animation_player::composite_rgb565_with_payload as blend;
    assert_eq!(blend(0xffff, 0, 1, 8), Some(0x7bef));
    assert_eq!(blend(0xffff, 0xffff, 1, 8), Some(0xf7de));
    assert_eq!(blend(0xffff, 0, 2, 128), Some(0x7bef));
    assert_eq!(blend(0xffff, 0, 2, 255), Some(0xffff));
    assert_eq!(blend(0xffff, 0, 2, 254), Some(0xf7de));
    assert_eq!(blend(0xffff, 0x1234, 2, 0), Some(0x1234));
    assert_eq!(blend(0xffff, 0xffff, 2, 150), Some(0xffff));
}

#[test]
fn piece_mirrors_preserve_rgba_channels_and_reverse_the_correct_axis() {
    let original: Vec<u8> = (1..=6)
        .flat_map(|id| [id, id + 10, id + 20, id + 30])
        .collect();
    for (opcode, order) in [(3, [3, 2, 1, 6, 5, 4]), (4, [4, 5, 6, 1, 2, 3])] {
        let mut pixels = original.clone();
        assert!(animation_player::transform_rgba_piece(
            &mut pixels,
            3,
            2,
            opcode
        ));
        let expected: Vec<u8> = order
            .into_iter()
            .flat_map(|id| [id, id + 10, id + 20, id + 30])
            .collect();
        assert_eq!(pixels, expected);
        assert!(animation_player::transform_rgba_piece(
            &mut pixels,
            3,
            2,
            opcode
        ));
        assert_eq!(pixels, original);
    }
    for (width, height, opcode) in [(3, 2, 117), (3, 3, 3), (usize::MAX, 2, 4), (0, 0, 3)] {
        let mut pixels = original.clone();
        assert!(!animation_player::transform_rgba_piece(
            &mut pixels,
            width,
            height,
            opcode
        ));
        assert_eq!(pixels, original);
    }
}

#[test]
fn animation_bias_uses_original_byte_wrapping_and_zero_duration_advances() {
    let set = load_animation_set(pc_root()).unwrap();
    let entries = set.pza[0].1.action(0).unwrap();
    assert!(entries.iter().all(|entry| entry.hold_byte() == 2));
    for (bias, ticks_per_frame) in [(1, 3), (-1, 1), (-2, 1), (-3, 255)] {
        let mut cursor = PlayerAnimationCursor::new();
        let before = animation_player::advance_action_by_ticks_with_bias(
            entries,
            &mut cursor,
            ticks_per_frame - 1,
            bias,
        );
        assert_eq!(before.frame, 0);
        assert_eq!(before.frames_advanced, 0);
        let next =
            animation_player::advance_action_by_ticks_with_bias(entries, &mut cursor, 1, bias);
        assert_eq!(next.frame, 1);
        assert_eq!(next.frames_advanced, 1);
        let cycle = animation_player::advance_action_by_ticks_with_bias(
            entries,
            &mut cursor,
            ticks_per_frame * 4,
            bias,
        );
        assert_eq!(cycle.frame, 1);
        assert_eq!(cycle.frames_advanced, 4);
        assert!(cycle.wrapped);
    }
}

#[test]
fn changing_animation_bias_does_not_replay_elapsed_ticks_as_extra_frames() {
    let set = load_animation_set(pc_root()).unwrap();
    let entries = set.pza[0].1.action(0).unwrap();
    let mut cursor = PlayerAnimationCursor::new();
    animation_player::advance_action_by_ticks_with_bias(entries, &mut cursor, 4, 3);
    let next = animation_player::advance_action_by_ticks_with_bias(entries, &mut cursor, 1, -1);
    assert_eq!(next.frame, 1);
    assert_eq!(next.frames_advanced, 1);
}

#[test]
fn benchmark_options_recover_the_original_game_tick_period() {
    use zenonia3_native_core::OptionsFile;
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../saves/benchmarks/high-mode-calm-20260803");
    for name in ["option-high.sav", "option-low.sav", "option-calm-high.sav"] {
        let bytes = fs::read(root.join(name)).unwrap();
        let options = OptionsFile::parse(&bytes).unwrap();
        assert_eq!(options.requested_frames_per_second(), 28);
        assert_eq!(options.frame_period_ms(), 35);
        assert_eq!(options.bytes(), bytes);
    }
    let mut bytes = vec![0; zenonia3_native_core::OPTIONS_SIZE];
    bytes[2] = 8;
    assert_eq!(OptionsFile::parse(&bytes).unwrap().frame_period_ms(), 41);
    bytes[2] = 0xff;
    assert_eq!(
        OptionsFile::parse(&bytes)
            .unwrap()
            .requested_frames_per_second(),
        6
    );
    bytes[2] = 0x80;
    assert_eq!(OptionsFile::parse(&bytes).unwrap().frame_period_ms(), 1000);
}

#[test]
fn cached_animation_ffi_preserves_partitioned_time_and_resets_only_on_action_change() {
    use zenonia3_native_core::*;
    let bytes = fs::read(pc_root().join("000.pza")).unwrap();
    unsafe {
        assert!(z3_native_animation_create(bytes.as_ptr(), bytes.len(), 0).is_null());
        let first = z3_native_animation_create(bytes.as_ptr(), bytes.len(), 35);
        let second = z3_native_animation_create(bytes.as_ptr(), bytes.len(), 35);
        assert!(!first.is_null() && !second.is_null());
        drop(bytes);
        let mut entry = NativePzaEntry { image_index: 0, dx: 0, dy: 0 };
        assert!(z3_native_animation_entry(first, &mut entry));
        assert_eq!(entry.image_index, 14);
        z3_native_animation_advance(first, 69);
        z3_native_animation_entry(first, &mut entry);
        assert_eq!(entry.image_index, 14);
        assert!(z3_native_animation_select(first, 0));
        z3_native_animation_advance(first, 1);
        z3_native_animation_entry(first, &mut entry);
        assert_eq!(entry.image_index, 15);
        z3_native_animation_advance(second, 70);
        let mut other = entry;
        z3_native_animation_entry(second, &mut other);
        assert_eq!(entry.image_index, other.image_index);
        assert!(!z3_native_animation_select(first, u32::MAX));
        z3_native_animation_entry(first, &mut entry);
        assert_eq!(entry.image_index, 15);
        assert!(z3_native_animation_select(first, 1));
        z3_native_animation_entry(first, &mut entry);
        assert_eq!(entry.image_index, 9);
        z3_native_animation_advance(first, 0);
        z3_native_animation_entry(first, &mut entry);
        assert_eq!(entry.image_index, 9);
        z3_native_animation_destroy(first);
        z3_native_animation_destroy(second);
        z3_native_animation_destroy(std::ptr::null_mut());
        assert_eq!(std::mem::size_of::<NativePzaEntry>(), 6);
    }
}

#[test]
fn retail_costume_depth_moves_off_hand_behind_body_for_south_facing_idle() {
    use zenonia3_native_core::{z3_native_player_layer_rank, z3_native_pzf_create, z3_native_pzf_depth, z3_native_pzf_destroy};
    unsafe {
        let bytes = fs::read(pc_root().join("side_hand/000.pzf")).unwrap();
        let resource = z3_native_pzf_create(bytes.as_ptr(), bytes.len());
        assert!(!resource.is_null());
        for frame in 0..14 { assert_eq!(z3_native_pzf_depth(resource, frame), 1); }
        for frame in 14..18 { assert_eq!(z3_native_pzf_depth(resource, frame), 0); }
        assert_eq!(z3_native_pzf_depth(resource, u32::MAX), 0);
        assert!(z3_native_player_layer_rank(0, 0, 1, 3) < z3_native_player_layer_rank(0, 0, 1, 1));
        assert!(z3_native_player_layer_rank(0, 0, 0, 3) > z3_native_player_layer_rank(0, 0, 0, 1));
        assert!(z3_native_player_layer_rank(0, 1, 0, 2) < z3_native_player_layer_rank(0, 1, 0, 1));
        assert_eq!(z3_native_player_layer_rank(0, 1, 1, 4), 4);
        assert!(z3_native_player_layer_rank(1, 0, 0, 0) < z3_native_player_layer_rank(1, 0, 0, 1));
        assert_eq!(z3_native_player_layer_rank(0, 0, 0, 5), u32::MAX);
        z3_native_pzf_destroy(resource);
    }
}

#[test]
fn all_original_bounds_modes_locate_pieces_after_complete_headers() {
    use std::io::Write;
    for (mode, counts, bounds_len) in [(0u8, vec![0x12], 20), (1, vec![16], 128), (2, vec![3], 12), (3, vec![1, 2], 24)] {
        let mut body = vec![1];
        body.extend(counts);
        body.resize(body.len() + bounds_len, 0);
        body.extend_from_slice(&[7, 0, 0xfe, 0xff, 3, 0, 0]);
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&body).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut bytes = b"PZF\x01".to_vec();
        bytes.push((mode << 4) | 1);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&compressed);
        let resource = animation_player::PzfResource::parse(&bytes).unwrap();
        let piece = &resource.frame(0).unwrap().pieces()[0];
        assert_eq!((piece.image_index, piece.dx, piece.dy), (7, -2, 3), "mode {mode}");
    }
}

#[test]
fn explicit_attack_frame_read_does_not_advance_presentation_cursor() {
    use zenonia3_native_core::*;
    let bytes = fs::read(pc_root().join("000.pza")).unwrap();
    let resource = animation_player::PzaResource::parse(&bytes).unwrap();
    unsafe {
        let player = z3_native_animation_create(bytes.as_ptr(), bytes.len(), 35);
        let mut before = NativePzaEntry { image_index: 0, dx: 0, dy: 0 };
        assert!(z3_native_animation_entry(player, &mut before));
        let mut entry = before;
        for frame in [3, 1, 4, 0] {
            assert!(z3_native_animation_entry_at(player, 8, frame, &mut entry));
            let expected = resource.action(8).unwrap().get(frame as usize).unwrap();
            assert_eq!((entry.image_index, entry.dx, entry.dy), (expected.image_index(), expected.dx(), expected.dy()));
        }
        assert!(!z3_native_animation_entry_at(player, 8, u32::MAX, &mut entry));
        assert!(z3_native_animation_entry(player, &mut entry));
        assert_eq!((entry.image_index, entry.dx, entry.dy), (before.image_index, before.dx, before.dy));
        z3_native_animation_destroy(player);
    }
}

#[test]
fn one_shot_attack_holds_last_frame_until_action_changes() {
    use zenonia3_native_core::*;
    let bytes = fs::read(pc_root().join("000.pza")).unwrap();
    let resource = animation_player::PzaResource::parse(&bytes).unwrap();
    let entries = resource.action(8).unwrap();
    let duration = entries.iter().map(|entry| u32::from(entry.hold_byte()).max(1) * 35).sum::<u32>();
    unsafe {
        let player = z3_native_animation_create(bytes.as_ptr(), bytes.len(), 35);
        assert!(z3_native_animation_select_playback(player, 8, false));
        let partitioned = z3_native_animation_create(bytes.as_ptr(), bytes.len(), 35);
        assert!(z3_native_animation_select_playback(partitioned, 8, false));
        let mut whole_entry = NativePzaEntry { image_index: 0, dx: 0, dy: 0 };
        let mut split_entry = whole_entry;
        z3_native_animation_advance(player, duration - 1);
        for _ in 0..duration - 1 { z3_native_animation_advance(partitioned, 1); }
        assert!(z3_native_animation_entry(player, &mut whole_entry));
        assert!(z3_native_animation_entry(partitioned, &mut split_entry));
        assert_eq!((whole_entry.image_index, whole_entry.dx, whole_entry.dy), (split_entry.image_index, split_entry.dx, split_entry.dy));
        z3_native_animation_destroy(partitioned);
        z3_native_animation_advance(player, 1);
        let mut entry = NativePzaEntry { image_index: 0, dx: 0, dy: 0 };
        assert!(z3_native_animation_entry(player, &mut entry));
        assert_eq!(entry.image_index, entries.last().unwrap().image_index());
        assert!(z3_native_animation_select_playback(player, 8, false));
        z3_native_animation_advance(player, u32::MAX);
        assert!(z3_native_animation_entry(player, &mut entry));
        assert_eq!(entry.image_index, entries.last().unwrap().image_index());
        assert!(z3_native_animation_select_playback(player, 0, true));
        assert!(z3_native_animation_select_playback(player, 8, false));
        assert!(z3_native_animation_entry(player, &mut entry));
        assert_eq!(entry.image_index, entries[0].image_index());
        z3_native_animation_destroy(player);
    }
}

#[test]
fn canvas_recovered_modes_preserve_backdrop_and_scaled_add() {
    use animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(1, 1).unwrap();
    canvas.clear(0x8410);
    let backdrop = canvas.rgba();
    assert!(canvas.blit_rgba(&[0, 0, 0, 255], 1, 1, 0, 0, 6, 0, false, false));
    assert_eq!(canvas.rgba(), backdrop);
    for (mode, payload, expected) in [
        (0, 0, 0xffff),
        (1, 8, 0xbdf7),
        (2, 128, 0xffff),
        (2, 0, 0x8410),
        (6, 0, 0xffff),
        (7, 0, 0x8410),
        (11, 0xffff07e0, 0x07e0),
        (12, 0, 0x7bef),
        (13, 0, 0xffff),
    ] {
        canvas.clear(0x8410);
        assert!(canvas.blit_rgba(&[255; 4], 1, 1, 0, 0, mode, payload, false, false));
        let mut reference = Rgb565Canvas::new(1, 1).unwrap();
        reference.clear(expected);
        assert_eq!(canvas.rgba(), reference.rgba(), "mode {mode}");
    }
    for (payload, expected) in [(128, 0x7bef), (254, 0xf7de), (255, 0xffff)] {
        canvas.clear(0);
        assert!(canvas.blit_rgba(&[255; 4], 1, 1, 0, 0, 2, payload, false, false));
        let mut reference = Rgb565Canvas::new(1, 1).unwrap();
        reference.clear(expected);
        assert_eq!(canvas.rgba(), reference.rgba());
    }
}

#[test]
fn canvas_clips_each_edge_with_independent_flips() {
    use animation_player::Rgb565Canvas;
    let colors = [0xf800, 0x07e0, 0x001f, 0xffff, 0xffe0, 0xf81f];
    let mut palette = Rgb565Canvas::new(1, 1).unwrap();
    let source: Vec<u8> = colors
        .iter()
        .flat_map(|&c| {
            palette.clear(c);
            palette.rgba()
        })
        .collect();
    for flip_x in [false, true] {
        for flip_y in [false, true] {
            for (x, y) in [(-1, -1), (1, 1), (-2, 0), (0, -1), (0, 0)] {
                let mut canvas = Rgb565Canvas::new(2, 2).unwrap();
                assert!(canvas.blit_rgba(&source, 3, 2, x, y, 0, 0, flip_x, flip_y));
                let mut expected = Vec::new();
                for dy in 0..2 {
                    for dx in 0..2 {
                        let (sx, sy) = (dx - x, dy - y);
                        let color = if (0..3).contains(&sx) && (0..2).contains(&sy) {
                            let sx = if flip_x { 2 - sx } else { sx };
                            let sy = if flip_y { 1 - sy } else { sy };
                            colors[(sy * 3 + sx) as usize]
                        } else {
                            0
                        };
                        palette.clear(color);
                        expected.extend(palette.rgba());
                    }
                }
                assert_eq!(canvas.rgba(), expected, "{x},{y} flips {flip_x},{flip_y}");
            }
        }
    }
}

#[test]
fn canvas_rejects_invalid_inputs_before_mutation_and_handles_extreme_positions() {
    use animation_player::Rgb565Canvas;
    for (w, h) in [(0, 1), (1, 0), (usize::MAX, 2), (4096, 4097)] {
        assert!(Rgb565Canvas::new(w, h).is_none());
    }
    let mut canvas = Rgb565Canvas::new(2, 2).unwrap();
    canvas.clear(0x1234);
    let before = canvas.rgba();
    for (w, h, mode, payload) in [
        (0, 1, 0, 0),
        (2, 1, 0, 0),
        (usize::MAX, 2, 0, 0),
        (1, 1, 255, 0),
        (1, 1, 1, 16),
        (1, 1, 2, 256),
    ] {
        for x in [0, i32::MIN, i32::MAX] {
            assert!(!canvas.blit_rgba(&[255; 4], w, h, x, 0, mode, payload, false, false));
            assert_eq!(canvas.rgba(), before);
        }
    }
    assert!(!canvas.blit_rgba(&[255; 5], 1, 1, 0, 0, 0, 0, false, false));
    for (x, y) in [(i32::MIN, 0), (i32::MAX, 0), (0, i32::MIN), (0, i32::MAX)] {
        assert!(canvas.blit_rgba(&[255; 4], 1, 1, x, y, 0, 0, true, true));
        assert_eq!(canvas.rgba(), before);
    }
}

#[test]
fn canvas_transparency_skips_payload_writes_and_partial_alpha_blends_result() {
    use animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(2, 1).unwrap();
    canvas.clear(0x001f);
    assert!(canvas.blit_rgba(
        &[255, 255, 255, 0, 0, 0, 0, 255],
        2,
        1,
        0,
        0,
        11,
        0xf800,
        false,
        false
    ));
    assert_eq!(canvas.rgba(), [0, 0, 255, 255, 255, 0, 0, 255]);
    canvas.clear(0x001f);
    assert!(canvas.blit_rgba(&[0, 255, 0, 128], 1, 1, 0, 0, 11, 0xf800, false, false));
    assert_eq!(canvas.rgba(), [123, 0, 123, 255, 0, 0, 255, 255]);
}

#[test]
fn recovered_payload_six_preserves_masked_bridge_shadow_rounding() {
    use animation_player::{composite_rgb565_with_payload, Rgb565Canvas};
    for source in [0, 0xffff, 0xf800, 0x07e0, 0x001f, 0x0821, 0x1234] {
        for destination in [0, 0xffff, 0x8410, 0xf800, 0x07e0, 0x001f, 0x0821] {
            let channel = |shift: u32, mask: u16| {
                let s = (source >> shift) & mask;
                let d = (destination >> shift) & mask;
                d / 2 + d / 8 + s / 4 + s / 8
            };
            let expected = (channel(11, 31) << 11) | (channel(5, 63) << 5) | channel(0, 31);
            assert_eq!(
                composite_rgb565_with_payload(source, destination, 1, 6),
                Some(expected)
            );
        }
    }
    let mut canvas = Rgb565Canvas::new(2, 1).unwrap();
    canvas.clear(0xffff);
    assert!(canvas.blit_rgba(&[0, 0, 0, 255, 0, 0, 0, 0], 2, 1, 0, 0, 1, 6, false, false));
    assert_eq!(canvas.rgba(), [148, 154, 148, 255, 255, 255, 255, 255]);
    assert_eq!(composite_rgb565_with_payload(0x0821, 0x0821, 1, 6), Some(0));
    assert_eq!(composite_rgb565_with_payload(0, 0xffff, 1, 0), None);
}

fn original_pzf_alpha_rows() -> (Vec<u8>, usize, usize) {
    let bytes = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("diagnostics/re/z3-armv7.thin")).unwrap();
    assert!(bytes.len() >= 0x17152c + 15 * 8);
    (bytes, 0x17143c, 0x17152c)
}

fn original_pzf_alpha_pixel(bytes: &[u8], masks: usize, shifts: usize, source: u16, destination: u16, payload: usize) -> u16 {
    let mut result = 0u32;
    for term in 0..8 {
        let offset = masks + (payload - 1) * 16 + term * 2;
        let mask = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let shift = bytes[shifts + (payload - 1) * 8 + term] as i8;
        assert!((0..=4).contains(&shift));
        let value = if term < 4 { destination } else { source };
        result += u32::from(value & mask) >> shift;
    }
    u16::try_from(result).unwrap()
}

#[test]
fn all_pzf_alpha_amounts_match_original_rows_for_every_rgb565_destination() {
    use animation_player::composite_rgb565_with_payload;
    let (bytes, masks, shifts) = original_pzf_alpha_rows();
    for payload in 1..=15 {
        for source in [0, 0xffff, 0xf800, 0x07e0, 0x001f, 0x0821, 0xa56b] {
            for destination in 0..=u16::MAX {
                let expected = original_pzf_alpha_pixel(&bytes, masks, shifts, source, destination, payload);
                assert_eq!(composite_rgb565_with_payload(source, destination, 1, payload as u32), Some(expected),
                    "payload={payload} source={source:04x} destination={destination:04x}");
            }
        }
    }
    for payload in [0, 16, 255, u32::MAX] {
        assert_eq!(composite_rgb565_with_payload(0xffff, 0x1234, 1, payload), None);
    }
}

#[test]
fn screen_blend_matches_original_rows_for_every_rgb565_destination() {
    use animation_player::Rgb565Canvas;
    let (bytes, masks, shifts) = original_pzf_alpha_rows();
    let rgba: Vec<u8> = (0..=u16::MAX).flat_map(|pixel| {
        let r = (pixel >> 11) as u8;
        let g = ((pixel >> 5) & 63) as u8;
        let b = (pixel & 31) as u8;
        [(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2), 255]
    }).collect();
    let mut canvas = Rgb565Canvas::new(256, 256).unwrap();
    for strength in 0..=15 {
        for color in [0, 0xffff, 0xf800, 0x07e0, 0x001f, 0x0821, 0xa56b] {
            assert!(canvas.blit_rgba(&rgba, 256, 256, 0, 0, 0, 0, false, false));
            assert!(canvas.screen_blend(color, strength));
            let output = canvas.rgba();
            for (destination, pixel) in output.chunks_exact(4).enumerate() {
                let actual = (u16::from(pixel[0] >> 3) << 11) | (u16::from(pixel[1] >> 2) << 5) | u16::from(pixel[2] >> 3);
                let expected = match strength {
                    0 => destination as u16,
                    15 => color,
                    _ => original_pzf_alpha_pixel(&bytes, masks, shifts, color, destination as u16, usize::from(strength) + 1),
                };
                assert_eq!(actual, expected, "strength={strength} color={color:04x} destination={destination:04x}");
                assert_eq!(pixel[3], 255);
            }
        }
    }
    let before = canvas.rgba();
    for strength in 16..=u8::MAX {
        assert!(!canvas.screen_blend(0x1234, strength));
        assert_eq!(canvas.rgba(), before);
    }
}

#[test]
fn screen_blend_strengths_are_distinct_from_piece_alpha_amounts() {
    use animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(1, 1).unwrap();
    for (strength, expected) in [(0, [255, 255, 255, 255]), (6, [132, 138, 132, 255]),
        (7, [123, 125, 123, 255]), (15, [0, 0, 0, 255])] {
        canvas.clear(0xffff);
        assert!(canvas.screen_blend(0, strength));
        assert_eq!(canvas.rgba(), expected);
    }
    canvas.clear(0xffff);
    assert!(canvas.blit_rgba(&[0, 0, 0, 255], 1, 1, 0, 0, 1, 6, false, false));
    assert_eq!(canvas.rgba(), [148, 154, 148, 255]);
}


fn original_operation19_tables() -> [[u16; 1024]; 4] {
    let quotient = |mut numerator: u16, denominator: u16| {
        let mut result = 0;
        while numerator >= denominator {
            numerator -= denominator;
            result += 1;
        }
        result
    };
    let mut tables = [[0; 1024]; 4];
    for d in 0..32u16 {
        let mut complement_product = 961 - 31 * d;
        for s in 0..32u16 {
            let i = usize::from(d * 32 + s);
            tables[0][i] = quotient(992 - (961 - 31 * d), 32 - s).min(31);
            let screen = 31 - quotient(complement_product, 31);
            tables[1][i] = screen;
            tables[2][i] = (screen + quotient(s * screen, 31)).min(31);
            let (numerator, denominator) = if d >= s {
                (s * 32, 32 - d)
            } else {
                (d * 32, 32 - s)
            };
            tables[3][i] = quotient(numerator, denominator).min(31);
            if s < 31 {
                complement_product -= 31 - d;
            }
        }
    }
    tables
}

fn operation19_oracle(table: &[u16; 1024], source: u16, destination: u16) -> u16 {
    let mut output = 0;
    for shift in [11, 6, 0] {
        let s = (source >> shift) & 31;
        let d = (destination >> shift) & 31;
        output |= table[usize::from(d * 32 + s)] << shift;
    }
    output
}

#[test]
fn operation19_matches_original_tables_for_every_channel_pair_and_green_low_bit() {
    use animation_player::composite_rgb565_with_payload;
    for (subtype, table) in original_operation19_tables().iter().enumerate() {
        for d in 0..32u16 {
            for s in 0..32u16 {
                for source_low in [0, 0x20] {
                    for destination_low in [0, 0x20] {
                        let source = (s << 11) | (((s + 7) % 32) << 6)
                            | ((s + 19) % 32) | source_low;
                        let destination = (d << 11) | (((d + 13) % 32) << 6)
                            | ((d + 3) % 32) | destination_low;
                        let expected = operation19_oracle(table, source, destination);
                        assert_eq!(expected & 0x20, 0);
                        assert_eq!(
                            composite_rgb565_with_payload(source, destination, 19, subtype as u32),
                            Some(expected),
                            "subtype={subtype} source={source:04x} destination={destination:04x}"
                        );
                    }
                }
            }
        }
    }
    for (source, destination, expected) in [
        (0, 0, 0), (0, 0xffff, 0xffdf), (0xffff, 0, 0xffdf),
        (0x7bef, 0x7bef, 0xbdd7), (0x20, 0x20, 0),
    ] {
        assert_eq!(composite_rgb565_with_payload(source, destination, 19, 1), Some(expected));
    }
}

#[test]
fn operation19_canvas_preserves_transparency_and_clips_with_flips() {
    use animation_player::Rgb565Canvas;
    let colors = [0u16, 0x7bef, 0xffff, 0xf800, 0x20, 0x1234];
    let mut rgba = Vec::new();
    for (i, color) in colors.iter().enumerate() {
        let mut pixel = Rgb565Canvas::new(1, 1).unwrap();
        pixel.clear(*color);
        let mut bytes = pixel.rgba();
        if i == 1 || i == 4 { bytes[3] = 0; }
        rgba.extend(bytes);
    }
    for (subtype, table) in original_operation19_tables().iter().enumerate() {
        for (x, y) in [(-1, -1), (-1, 0), (1, 1), (0, 0), (i32::MIN, 0), (0, i32::MAX)] {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let mut canvas = Rgb565Canvas::new(2, 2).unwrap();
                    canvas.clear(0xffff);
                    assert!(canvas.blit_rgba(&rgba, 3, 2, x, y, 19, subtype as u32, flip_x, flip_y));
                    let mut expected = Vec::new();
                    for dy in 0..2i64 {
                        for dx in 0..2i64 {
                            let sx = dx - i64::from(x);
                            let sy = dy - i64::from(y);
                            let mut color = 0xffff;
                            if (0..3).contains(&sx) && (0..2).contains(&sy) {
                                let sx = if flip_x { 2 - sx } else { sx };
                                let sy = if flip_y { 1 - sy } else { sy };
                                let index = (sy * 3 + sx) as usize;
                                if rgba[index * 4 + 3] != 0 {
                                    color = operation19_oracle(table, colors[index], color);
                                }
                            }
                            let mut pixel = Rgb565Canvas::new(1, 1).unwrap();
                            pixel.clear(color);
                            expected.extend(pixel.rgba());
                        }
                    }
                    assert_eq!(canvas.rgba(), expected, "subtype={subtype} x={x} y={y} flips={flip_x},{flip_y}");
                }
            }
        }
    }
}

#[test]
fn operation19_invalid_selectors_reject_before_any_canvas_mutation() {
    use animation_player::{composite_rgb565_with_payload, Rgb565Canvas};
    let mut canvas = Rgb565Canvas::new(2, 2).unwrap();
    canvas.clear(0x1234);
    let before = canvas.clone();
    for payload in [4, 16, 255, 256, 65536, u32::MAX] {
        assert_eq!(composite_rgb565_with_payload(0xffff, 0x1234, 19, payload), None);
        for alpha in [0, 255] {
            for x in [0, i32::MIN, i32::MAX] {
                assert!(!canvas.blit_rgba(&[255, 255, 255, alpha], 1, 1, x, 0, 19, payload, false, false));
                assert_eq!(canvas, before);
            }
        }
    }
}

#[test]
fn transition_blend_preserves_raw_phase_zero_and_fadeout_masks() {
    use zenonia3_native_core::animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(1, 1).unwrap();
    canvas.clear(0xffff);
    assert!(canvas.transition_blend(0, 0));
    assert_eq!(canvas.rgba(), [0, 0, 0, 255]);
    canvas.clear(0xffff);
    assert!(canvas.transition_blend(0, 15));
    let faded = canvas.rgba();
    assert!(faded[0] < 255 && faded[1] < 255 && faded[2] < 255);
    canvas.clear(0);
    assert!(canvas.screen_blend(0xf800, 0));
    assert_eq!(canvas.rgba(), [0, 0, 0, 255]);
    assert!(canvas.transition_blend(0xf800, 0));
    assert_eq!(canvas.rgba(), [8, 0, 0, 255]);
    assert!(canvas.transition_blend(0xf800, 15));
    assert_eq!(canvas.rgba(), [255, 0, 0, 255]);
    let unchanged = canvas.rgba();
    assert!(!canvas.transition_blend(0, 16));
    assert_eq!(canvas.rgba(), unchanged);
}


#[test]
fn shadow_subtraction_matches_all_channel_values_and_verified_strengths() {
    use animation_player::composite_rgb565_with_payload as blend;
    for (shift, maximum) in [(11, 31u16), (5, 63), (0, 31)] {
        for source in 0..=maximum {
            for destination in 0..=maximum {
                for strength in 0..=255u32 {
                    let amount = if strength == 255 {
                        i32::from(source)
                    } else {
                        (u32::from(source) * strength / 256) as i32
                    };
                    let expected = (i32::from(destination) - amount).max(0) as u16;
                    assert_eq!(
                        blend(source << shift, destination << shift, 3, strength),
                        Some(expected << shift),
                        "shift={shift} source={source} destination={destination} strength={strength}"
                    );
                }
            }
        }
    }
    assert_eq!(blend(0xf81f, 0x07e0, 3, 255), Some(0x07e0));
    assert_eq!(blend(0x07e0, 0xf81f, 3, 255), Some(0xf81f));
    assert_eq!(blend(0xffff, 0xffff, 3, 255), Some(0));
    assert_eq!(blend(0xffff, 0xffff, 3, 254), Some(0x0821));
    assert_eq!(blend(0xffff, 0xffff, 3, 127), Some(0x8410));
    assert_eq!(blend(0, 0x1234, 3, 255), Some(0x1234));
    assert_eq!(blend(0xffff, 0x1234, 3, 0), Some(0x1234));
}

#[test]
fn shadow_canvas_clips_and_flips_without_touching_transparent_pixels() {
    use animation_player::Rgb565Canvas;
    let pixels = [
        [255, 0, 255, 255], [255, 255, 255, 0], [0, 255, 0, 255],
        [8, 4, 8, 255], [255, 255, 255, 255], [123, 85, 49, 255],
    ];
    let rgba: Vec<u8> = pixels.iter().flatten().copied().collect();
    for strength in [0, 1, 127, 128, 254, 255] {
        for (x, y) in [(-1, -1), (1, 1), (0, 0), (-2, 0), (i32::MIN, 0), (0, i32::MAX)] {
            for flip_x in [false, true] {
                for flip_y in [false, true] {
                    let mut canvas = Rgb565Canvas::new(3, 2).unwrap();
                    canvas.clear(0xffff);
                    let mut expected = vec![255u8; 24];
                    for sy in 0..2 {
                        for sx in 0..3 {
                            let dx = i64::from(x) + if flip_x { 2 - sx } else { sx };
                            let dy = i64::from(y) + if flip_y { 1 - sy } else { sy };
                            let pixel = pixels[(sy * 3 + sx) as usize];
                            if !(0..3).contains(&dx) || !(0..2).contains(&dy) || pixel[3] == 0 {
                                continue;
                            }
                            let offset = (dy * 3 + dx) as usize * 4;
                            for (channel, divisor, maximum) in [(0, 8, 31), (1, 4, 63), (2, 8, 31)] {
                                let source = u32::from(pixel[channel]) / divisor;
                                let amount = if strength == 255 { source } else { source * strength / 256 };
                                let value = (maximum - amount) as u8;
                                expected[offset + channel] = if channel == 1 {
                                    (value << 2) | (value >> 4)
                                } else {
                                    (value << 3) | (value >> 2)
                                };
                            }
                        }
                    }
                    assert!(canvas.blit_rgba(&rgba, 3, 2, x, y, 3, strength, flip_x, flip_y));
                    assert_eq!(canvas.rgba(), expected,
                        "strength={strength} x={x} y={y} flip_x={flip_x} flip_y={flip_y}");
                }
            }
        }
    }
}

#[test]
fn shadow_invalid_strengths_and_malformed_blits_reject_without_mutation() {
    use animation_player::{composite_rgb565, composite_rgb565_with_payload, Rgb565Canvas};
    assert_eq!(composite_rgb565(0xffff, 0x1234, 3), None);
    let mut canvas = Rgb565Canvas::new(2, 2).unwrap();
    canvas.clear(0x1234);
    let before = canvas.clone();
    for strength in [256, 65535, 65536, 0x80000000, u32::MAX] {
        assert_eq!(composite_rgb565_with_payload(0xffff, 0x1234, 3, strength), None);
        for alpha in [0, 255] {
            for x in [0, i32::MIN, i32::MAX] {
                assert!(!canvas.blit_rgba(&[255, 255, 255, alpha], 1, 1, x, 0, 3, strength, false, false));
                assert_eq!(canvas, before);
            }
        }
    }
    for (width, height) in [(0, 1), (1, 0), (2, 1), (usize::MAX, 2)] {
        assert!(!canvas.blit_rgba(&[255; 4], width, height, 0, 0, 3, 255, false, false));
        assert_eq!(canvas, before);
    }
}

#[test]
fn attack_contact_uses_crash_frames_and_not_held_render_frames() {
    use animation_player::{AttackContactFrame, AttackContactLatch};
    let mut gate = AttackContactLatch::new(-1);
    let input = AttackContactFrame { frame: 0, frame_count: 5, crash_frames: [3, -1, -1], interval: 1,
        frame_updated: true, indirect_guard_blocks: false, interval_exception: false, check_only: false };
    assert_eq!(gate.evaluate(input), Some(false));
    gate.arm();
    for frame in 0..3 { assert_eq!(gate.evaluate(AttackContactFrame { frame, ..input }), Some(false)); }
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 3, frame_updated: false, ..input }), Some(false));
    assert!(gate.armed());
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 3, ..input }), Some(true));
    assert!(!gate.armed());
    assert_eq!(gate.previous_accepted_frame(), 3);
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 3, ..input }), Some(false));
    gate.arm();
    gate.cancel();
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 3, ..input }), Some(false));
}

#[test]
fn attack_contact_patterns_clamp_sentinels_and_disarm_before_interval_rejection() {
    use animation_player::{AttackContactFrame, AttackContactLatch};
    let input = AttackContactFrame { frame: 0, frame_count: 7, crash_frames: [-1; 3], interval: 1,
        frame_updated: true, indirect_guard_blocks: false, interval_exception: false, check_only: false };
    for (crash_frames, expected) in [([-1, -1, -1], vec![6]), ([2, -1, -1], vec![2]),
        ([1, -1, 5], vec![1, 2, 3, 4, 5]), ([2, 5, -1], vec![2, 5]), ([1, 3, 5], vec![1, 3, 5]),
        ([20, -1, -1], vec![6])] {
        let mut gate = AttackContactLatch::new(-1);
        gate.arm();
        let hits: Vec<_> = (0..7).filter(|&frame| gate.evaluate(AttackContactFrame { frame, crash_frames, ..input }) == Some(true)).collect();
        assert_eq!(hits, expected);
        assert!(!gate.armed());
    }
    let mut gate = AttackContactLatch::new(-1);
    gate.arm();
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 2, crash_frames: [2, -1, 5], interval: 2, ..input }), Some(true));
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 5, crash_frames: [2, -1, 5], interval: 2, ..input }), Some(false));
    assert!(!gate.armed());
    assert_eq!(gate.previous_accepted_frame(), 2);
    gate.arm();
    assert_eq!(gate.evaluate(AttackContactFrame { frame: 5, crash_frames: [2, -1, 5], interval: 2, interval_exception: true, ..input }), Some(true));
    let mut alias = AttackContactLatch::new(-1);
    alias.arm();
    assert_eq!(alias.evaluate(AttackContactFrame { frame: 1, crash_frames: [0, -1, -1], ..input }), Some(true));
    let before = alias;
    assert_eq!(alias.evaluate(AttackContactFrame { crash_frames: [-2, -1, -1], ..input }), None);
    assert_eq!(alias, before);
}

#[test]
fn contact_check_only_retains_armed_state_but_records_accepted_frame() {
    use animation_player::{AttackContactFrame, AttackContactLatch};
    let mut gate = AttackContactLatch::new(-1);
    gate.arm();
    let input = AttackContactFrame { frame: 3, frame_count: 5, crash_frames: [3, -1, -1], interval: 1,
        frame_updated: true, indirect_guard_blocks: false, interval_exception: false, check_only: true };
    let before = gate;
    assert_eq!(gate.evaluate(AttackContactFrame { indirect_guard_blocks: true, ..input }), Some(false));
    assert_eq!(gate, before);
    assert_eq!(gate.evaluate(input), Some(true));
    assert!(gate.armed());
    assert_eq!(gate.previous_accepted_frame(), 3);
    assert_eq!(gate.evaluate(AttackContactFrame { check_only: false, ..input }), Some(true));
    assert!(!gate.armed());
}

#[test]
fn retail_first_attacks_contact_on_original_crash_frames_in_all_directions() {
    use animation_player::{AttackContactFrame, AttackContactLatch, PzaResource};
    let table = XlsPCAction::parse(&fs::read(app_root().join("data/XlsPCAction.zt1")).unwrap()).unwrap();
    let expected = [vec![3], vec![2, 5], vec![4, 6], vec![5]];
    for class in 0..4 {
        let animation = PzaResource::parse(&fs::read(app_root().join(format!("pc/{class:03}.pza"))).unwrap()).unwrap();
        let row = class * 16;
        let crashes = [table.unknown_1(row).unwrap() as i8, table.unknown_2(row).unwrap() as i8, table.unknown_3(row).unwrap() as i8];
        for direction in 0..4 {
            let frames = animation.action(8 + direction).unwrap();
            let mut gate = AttackContactLatch::new(-1);
            gate.arm();
            let hits: Vec<_> = (0..frames.len() as i32).filter(|&frame| gate.evaluate(AttackContactFrame {
                frame, frame_count: frames.len() as i32, crash_frames: crashes, interval: table.unknown_4(row).unwrap() as i8,
                frame_updated: true, indirect_guard_blocks: false, interval_exception: false, check_only: false,
            }) == Some(true)).collect();
            assert_eq!(hits, expected[class], "class{class} direction{direction}");
        }
    }
}

#[test]
fn one_shot_compensates_work_and_accepts_option_period() {
    use animation_player::OneShotScheduler;
    for (period, end, deadline) in [(35, 105, 135), (41, 105, 141), (35, 130, 140), (35, 150, 160), (0, 100, 110)] {
        let mut scheduler = OneShotScheduler::new(100);
        assert!(!scheduler.try_begin(99));
        assert_eq!(scheduler.deadline_ms(), Some(100));
        assert!(scheduler.try_begin(100));
        assert_eq!(scheduler.deadline_ms(), None);
        assert_eq!(scheduler.finish(end, period), Some(deadline));
        assert_eq!(scheduler.deadline_ms(), Some(deadline));
    }
}

#[test]
fn one_shot_late_delivery_admits_once_without_catchup() {
    let mut scheduler = animation_player::OneShotScheduler::new(35);
    assert!(scheduler.try_begin(135));
    assert!(!scheduler.try_begin(135));
    assert!(!scheduler.try_begin(150));
    assert_eq!(scheduler.finish(140, 35), Some(170));
    assert!(!scheduler.try_begin(169));
    assert!(scheduler.try_begin(170));
    assert_eq!(scheduler.finish(172, 41), Some(211));
}

#[test]
fn one_shot_invalid_completion_preserves_state_and_cancel_discards_debt() {
    let mut scheduler = animation_player::OneShotScheduler::new(100);
    let original = scheduler;
    assert_eq!(scheduler.finish(100, 35), None);
    assert_eq!(scheduler, original);
    assert!(scheduler.try_begin(100));
    let running = scheduler;
    assert_eq!(scheduler.finish(99, 35), None);
    assert_eq!(scheduler, running);
    assert_eq!(scheduler.finish(u64::MAX, 35), None);
    assert_eq!(scheduler, running);
    scheduler.cancel();
    assert!(!scheduler.try_begin(1000));
    assert_eq!(scheduler.finish(1000, 35), None);
    scheduler = animation_player::OneShotScheduler::new(1000);
    assert!(scheduler.try_begin(1000));
    assert_eq!(scheduler.finish(1000, 35), Some(1035));
    scheduler.cancel();
    assert_eq!(scheduler.deadline_ms(), None);
    assert!(!scheduler.try_begin(1035));
}

fn ordinary_line_pixels(canvas: &animation_player::Rgb565Canvas) -> Vec<u16> {
    canvas.rgba().chunks_exact(4).map(|p|
        (u16::from(p[0] >> 3) << 11) | (u16::from(p[1] >> 2) << 5) | u16::from(p[2] >> 3)
    ).collect()
}

#[test]
fn ordinary_line_directional_ties_and_all_octants() {
    use animation_player::Rgb565Canvas;
    for (end, points) in [
        ([4, 3], vec![[2, 2], [3, 3], [4, 3]]),
        ([4, 1], vec![[2, 2], [3, 1], [4, 1]]),
        ([0, 3], vec![[2, 2], [1, 3], [0, 3]]),
        ([0, 1], vec![[2, 2], [1, 1], [0, 1]]),
        ([3, 4], vec![[2, 2], [3, 3], [3, 4]]),
        ([1, 4], vec![[2, 2], [1, 3], [1, 4]]),
        ([3, 0], vec![[2, 2], [3, 1], [3, 0]]),
        ([1, 0], vec![[2, 2], [1, 1], [1, 0]]),
    ] {
        let mut canvas = Rgb565Canvas::new(5, 5).unwrap();
        assert_eq!(canvas.draw_ordinary_nonadditive_line([2, 2], end, 0xffffffff), Some(3));
        let mut expected = vec![0; 25];
        for [x, y] in points { expected[y * 5 + x] = 0xf7de; }
        assert_eq!(ordinary_line_pixels(&canvas), expected, "end {end:?}");
    }
    let mut forward = Rgb565Canvas::new(3, 2).unwrap();
    let mut reverse = forward.clone();
    forward.draw_ordinary_nonadditive_line([0, 0], [2, 1], 0xffffffff);
    reverse.draw_ordinary_nonadditive_line([2, 1], [0, 0], 0xffffffff);
    assert_eq!(ordinary_line_pixels(&forward), [0xf7de, 0, 0, 0, 0xf7de, 0xf7de]);
    assert_eq!(ordinary_line_pixels(&reverse), [0xf7de, 0xf7de, 0, 0, 0, 0xf7de]);
}

#[test]
fn ordinary_line_clips_before_raster_and_distinguishes_clipped_points() {
    use animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(3, 3).unwrap();
    assert_eq!(canvas.draw_ordinary_nonadditive_line([1, 1], [1, 1], 0xffffffff), Some(0));
    assert_eq!(canvas.draw_ordinary_nonadditive_line([-2, -1], [0, 0], 0xffffffff), Some(1));
    assert_eq!(ordinary_line_pixels(&canvas), [0xf7de, 0, 0, 0, 0, 0, 0, 0, 0]);
    canvas.clear(0);
    assert_eq!(canvas.draw_ordinary_nonadditive_line([-1, 0], [3, 2], 0xffffffff), Some(3));
    assert_eq!(ordinary_line_pixels(&canvas), [0, 0, 0, 0xf7de, 0, 0, 0, 0xf7de, 0xf7de]);
    canvas.clear(0);
    assert_eq!(canvas.draw_ordinary_nonadditive_line([4, 2], [-1, 2], 0xffffffff), Some(3));
    assert_eq!(canvas.draw_ordinary_nonadditive_line([2, -4], [2, 4], 0xffffffff), Some(3));
    assert_eq!(ordinary_line_pixels(&canvas), [0, 0, 0xf7de, 0, 0, 0xf7de, 0xf7de, 0xf7de, 0xf7de]);
    let before = canvas.clone();
    assert_eq!(canvas.draw_ordinary_nonadditive_line([-2, -2], [-1, -1], 0xffffffff), Some(0));
    assert_eq!(canvas.draw_ordinary_nonadditive_line([3, 0], [3, 2], 0xffffffff), Some(0));
    assert_eq!(canvas, before);
}

#[test]
fn ordinary_line_alpha_endpoints_inherit_255_and_blend_full_green() {
    use animation_player::Rgb565Canvas;
    for (alpha, black, white, green) in [(0, 0xf7de, 0xf7de, 0xf7de), (1, 0, 0xf7de, 0x07c0),
        (48, 0x2965, 0xf7de, 0x2fc5), (128, 0x7bef, 0xf7de, 0x7fcf),
        (254, 0xf7de, 0xf7de, 0xf7de), (255, 0xf7de, 0xf7de, 0xf7de)] {
        for (background, expected) in [(0, black), (0xffff, white), (0x07e0, green)] {
            let mut canvas = Rgb565Canvas::new(2, 1).unwrap();
            canvas.clear(background);
            assert_eq!(canvas.draw_ordinary_nonadditive_line([0, 0], [1, 0], (alpha << 24) | 0xffffff), Some(2));
            assert_eq!(ordinary_line_pixels(&canvas), [expected, expected], "alpha {alpha}");
        }
    }
    let mut canvas = Rgb565Canvas::new(2, 1).unwrap();
    canvas.draw_ordinary_nonadditive_line([0, 0], [1, 0], 0x000007e0);
    assert_eq!(ordinary_line_pixels(&canvas), [0x07c0, 0x07c0]);
    canvas.clear(0x0821);
    canvas.draw_ordinary_nonadditive_line([0, 0], [1, 0], 0x8018fc08);
    assert_eq!(ordinary_line_pixels(&canvas), [0x0be0, 0x0be0]);
}

#[test]
fn ordinary_line_overlaps_blend_sequentially_and_state_is_not_retained() {
    use animation_player::Rgb565Canvas;
    let mut canvas = Rgb565Canvas::new(3, 3).unwrap();
    canvas.draw_ordinary_nonadditive_line([0, 1], [2, 1], 0x80ffffff);
    canvas.draw_ordinary_nonadditive_line([1, 0], [1, 2], 0x80ffffff);
    assert_eq!(ordinary_line_pixels(&canvas)[4], 0xb5d6);
    canvas.draw_ordinary_nonadditive_line([0, 0], [2, 0], 0x00ffffff);
    assert_eq!(&ordinary_line_pixels(&canvas)[..3], &[0xf7de; 3]);
    let mut wide = Rgb565Canvas::new(32768, 1).unwrap();
    assert_eq!(wide.draw_ordinary_nonadditive_line([0, 0], [1, 0], 0xffffffff), None);
    assert!(ordinary_line_pixels(&wide).iter().all(|&pixel| pixel == 0));
}

#[test]
fn grayscale_mode_matches_original_tables_for_every_rgb565_color() {
    use animation_player::composite_rgb565_with_payload as blend;
    let (bytes, _, _) = original_pzf_alpha_rows();
    for source in 0..=u16::MAX {
        let sum = u32::from(source & 31) + u32::from(source >> 11)
            + u32::from((source >> 6) & 31) + 3;
        let level = sum / 4 + sum / 16 + sum / 64;
        let gray = ((level << 11) | (level << 6) | level) as u16;
        for payload in 1..=15 {
            let expected = original_pzf_alpha_pixel(&bytes, 0x1715a4, 0x171694, gray, source, payload);
            assert_eq!(blend(source, 0x1234, 10, payload as u32), Some(expected));
            assert_eq!(blend(source, 0xffff, 10, payload as u32), Some(expected));
        }
        for payload in [0, 16, 255, u32::MAX] {
            assert_eq!(blend(source, 0x1234, 10, payload), Some(gray));
        }
    }
}

fn costume_player(class: usize) -> animation_player::CostumePlayer {
    let parts = [
        ("head", animation_player::CostumeLayer::Head),
        ("armor", animation_player::CostumeLayer::Armor),
        ("weapon", animation_player::CostumeLayer::Weapon),
        ("side_hand", animation_player::CostumeLayer::SideHand),
        ("effect", animation_player::CostumeLayer::Effect),
    ];
    let mut player = animation_player::CostumePlayer::new(
        animation_player::PzaResource::parse(&fs::read(pc_root().join(format!("{class:03}.pza"))).unwrap())
            .unwrap(),
    );
    for (name, layer) in parts {
        let path = pc_root().join(format!("{name}/{class:03}.pzf"));
        let resource = fs::read(&path).ok().map(|bytes| animation_player::PzfResource::parse(&bytes).unwrap());
        player.set_part(layer, resource);
    }
    player
}

#[test]
fn costume_layers_follow_the_body_cursor_instead_of_frame_zero() {
    use animation_player::CostumeLayer;
    let mut player = costume_player(0);
    assert!(player.select_action_row(0));
    let snapshot = player.snapshot().unwrap();
    assert_eq!((snapshot.frame, snapshot.frame_count), (0, 4));
    assert_eq!(snapshot.image_index, 14);
    for layer in CostumeLayer::ALL {
        let frame = snapshot.layer(layer);
        assert!(frame.visible, "{layer:?}");
        assert_eq!(frame.pzf_frame, 14, "{layer:?}");
        assert_eq!(
            frame.piece_count as usize,
            player.part(layer).unwrap().frame(14).unwrap().entry_count() as usize
        );
    }
    assert_eq!(snapshot.dx, 0);
    assert_eq!(snapshot.dy, 0);
    assert_eq!(snapshot.hold_byte, 2);

    let advanced = player.advance_ticks(2);
    assert_eq!(advanced.frame, 1);
    let snapshot = player.snapshot().unwrap();
    assert_eq!(snapshot.frame, 1);
    for layer in CostumeLayer::ALL {
        assert_eq!(snapshot.layer(layer).pzf_frame, 15, "{layer:?}");
    }
    assert!(snapshot.layers.iter().any(|layer| layer.pzf_frame != 0));

    let mut south = costume_player(0);
    assert!(south.select_action_row(2));
    for frame in 0..4 {
        let snapshot = south.snapshot().unwrap();
        assert_eq!(snapshot.image_index, frame);
        for layer in CostumeLayer::ALL {
            assert_eq!(snapshot.layer(layer).pzf_frame, frame, "{layer:?}");
        }
        south.advance_ticks(2);
    }
}

#[test]
fn costume_depth_markers_track_the_body_frame_per_layer() {
    use animation_player::CostumeLayer;
    let mut player = costume_player(0);
    assert!(player.select_action_row(2));
    let snapshot = player.snapshot().unwrap();
    assert_eq!(snapshot.layer(CostumeLayer::SideHand).depth, 1);
    assert_eq!(snapshot.layer(CostumeLayer::Head).depth, 0);
    assert_eq!(snapshot.layer(CostumeLayer::Armor).depth, 0);
    let depths = [snapshot.layer(CostumeLayer::Head).depth,
        snapshot.layer(CostumeLayer::Armor).depth,
        snapshot.layer(CostumeLayer::Weapon).depth,
        snapshot.layer(CostumeLayer::SideHand).depth,
        snapshot.layer(CostumeLayer::Effect).depth];
    let order = animation_player::player_layer_order(depths[0], depths[2], depths[3]);
    assert_eq!(order, [3, 1, 0, 2, 4]);

    let mut north = costume_player(0);
    assert!(north.select_action_row(0));
    let snapshot = north.snapshot().unwrap();
    assert_eq!(snapshot.layer(CostumeLayer::SideHand).depth, 0);
}

#[test]
fn costume_direction_change_swaps_rows_under_one_shared_clock() {
    use animation_player::CostumeLayer;
    let mut player = costume_player(0);
    let mut first_images = Vec::new();
    for direction in 0u8..4 {
        assert!(player.select_action(0, direction));
        let snapshot = player.snapshot().unwrap();
        assert_eq!(snapshot.frame, 0);
        assert_eq!(snapshot.action_row, usize::from(direction));
        first_images.push(snapshot.image_index);
        for layer in CostumeLayer::ALL {
            let expected = player.pza().entry(snapshot.action_row, 0).unwrap().image_index();
            assert_eq!(snapshot.layer(layer).pzf_frame, expected, "{layer:?}");
        }
    }
    assert_eq!(first_images, [14, 9, 0, 4]);
    assert!(!player.select_action(26, 0));
}

#[test]
fn costume_action_switch_mid_animation_resets_the_shared_cursor() {
    let mut player = costume_player(0);
    assert!(player.select_action_row(0));
    player.advance_ticks(5);
    let before = player.snapshot().unwrap();
    assert_eq!(before.frame, 2);
    assert_eq!(before.image_index, 16);

    let attack_row = 8;
    let attack_first = player.pza().entry(attack_row, 0).unwrap();
    assert!(player.select_action_row(attack_row));
    let snapshot = player.snapshot().unwrap();
    assert_eq!((snapshot.action_row, snapshot.frame), (attack_row, 0));
    assert_eq!(snapshot.image_index, attack_first.image_index());
    assert_eq!(snapshot.frame_count, player.pza().entry_count(attack_row));
    for layer in animation_player::CostumeLayer::ALL {
        assert!(snapshot.layer(layer).visible);
        assert_eq!(snapshot.layer(layer).pzf_frame, attack_first.image_index());
    }

    let timed = player.advance_ticks(u32::from(attack_first.hold_byte()));
    assert_eq!(timed.frame, 1);
    let next = player.snapshot().unwrap();
    assert_eq!(
        next.image_index,
        player.pza().entry(attack_row, 1).unwrap().image_index()
    );
    assert_eq!(next.hold_byte, player.pza().entry(attack_row, 1).unwrap().hold_byte());
}

#[test]
fn costume_layer_with_fewer_frames_than_the_body_is_skipped_not_clamped() {
    use animation_player::CostumeLayer;
    let mut player = costume_player(3);
    let mismatched = animation_player::PzfResource::parse(
        &fs::read(pc_root().join("armor/000.pzf")).unwrap(),
    )
    .unwrap();
    player.set_part(CostumeLayer::Armor, Some(mismatched));
    assert!(player.select_action_row(46));
    let images: Vec<u16> = player
        .pza()
        .action(46)
        .unwrap()
        .iter()
        .map(|entry| entry.image_index())
        .collect();
    assert_eq!(images[0], 52);
    assert_eq!(images[2], 238);

    let mut crossed = 0;
    for step in 0..images.len() {
        let snapshot = player.snapshot().unwrap();
        assert_eq!(snapshot.frame, step);
        for layer in CostumeLayer::ALL {
            let frame = snapshot.layer(layer);
            assert_eq!(frame.pzf_frame, images[step], "{layer:?} step {step}");
        }
        let armor = snapshot.layer(CostumeLayer::Armor);
        assert_eq!(armor.visible, usize::from(images[step]) < 217, "step {step}");
        if !armor.visible {
            assert_eq!(armor.piece_count, 0);
            assert_eq!(armor.depth, 0);
            crossed += 1;
        }
        for layer in [CostumeLayer::Head, CostumeLayer::Weapon, CostumeLayer::Effect] {
            assert!(snapshot.layer(layer).visible, "{layer:?} step {step}");
        }
        player.advance_ticks(1);
    }
    assert_eq!(crossed, images.iter().filter(|&&image| usize::from(image) >= 217).count());

    let mut missing_hand = costume_player(3);
    assert!(missing_hand.part(CostumeLayer::SideHand).is_none());
    assert!(missing_hand.select_action_row(46));
    let snapshot = missing_hand.snapshot().unwrap();
    assert!(!snapshot.layer(CostumeLayer::SideHand).visible);
    assert!(snapshot.layer(CostumeLayer::Head).visible);
}

#[test]
fn costume_selection_rejects_invalid_rows_and_layers() {
    let mut player = costume_player(0);
    assert_eq!(player.action_row(), 0);
    assert!(!player.select_action_row(104));
    assert!(!player.select_action_row(usize::MAX));
    assert!(!player.select_action(0, 4));
    assert!(!player.select_action(26, 0));
    assert!(player.snapshot().is_some());
    assert_eq!(animation_player::CostumeLayer::from_index(4), Some(animation_player::CostumeLayer::Effect));
    assert_eq!(animation_player::CostumeLayer::from_index(5), None);
    let empty = animation_player::CostumePlayer::new(
        animation_player::PzaResource::parse(&fs::read(pc_root().join("000.pza")).unwrap()).unwrap(),
    );
    let parts = std::array::from_fn(|_| None);
    let cursor = animation_player::PlayerAnimationCursor::new();
    assert!(animation_player::select_costume_frame(empty.pza(), &parts, 0, &cursor).is_some());
    assert!(animation_player::select_costume_frame(empty.pza(), &parts, 104, &cursor).is_none());
    let snapshot = animation_player::select_costume_frame(empty.pza(), &parts, 0, &cursor).unwrap();
    assert!(snapshot.layers.iter().all(|layer| !layer.visible));
}
