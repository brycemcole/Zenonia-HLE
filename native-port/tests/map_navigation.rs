#[path = "../src/map_navigation.rs"]
mod map_navigation;

use map_navigation::{
    ice_attribute, movable_attribute, occupied_attribute, upstair_bridge_attribute,
    upstair_door_attribute, CellCoordinate, CollisionHit, MapNavigationMap, MapRecordKind,
    MovementStep, PortalTriggerKind, UnknownPortalReason, WorldPoint,
};
use std::fs;
use std::path::{Path, PathBuf};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn real_map(id: u16) -> MapNavigationMap {
    let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).unwrap();
    MapNavigationMap::parse_zt1(&bytes).unwrap().with_map_id(id)
}

#[derive(Clone)]
struct SectionData {
    cells: Vec<u16>,
    records_19: Vec<Vec<u8>>,
    records_20: Vec<Vec<u8>>,
}

fn expanded_map(width: usize, height: usize, metadata: &[u8], sections: &[SectionData]) -> Vec<u8> {
    assert_eq!(metadata.len() % 10, 0);
    let mut bytes = Vec::new();
    for value in [
        1u32,
        sections.len() as u32,
        width as u32,
        height as u32,
        3u32,
        (metadata.len() / 10) as u32,
    ] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(metadata);
    for section in sections {
        assert_eq!(section.cells.len(), width * height);
        assert!(section.records_19.iter().all(|record| record.len() == 19));
        assert!(section.records_20.iter().all(|record| record.len() == 20));
        bytes.extend_from_slice(&(section.records_19.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(section.records_20.len() as u32).to_le_bytes());
        for cell in &section.cells {
            bytes.extend_from_slice(&cell.to_le_bytes());
        }
        for record in &section.records_19 {
            bytes.extend_from_slice(record);
        }
        for record in &section.records_20 {
            bytes.extend_from_slice(record);
        }
    }
    bytes
}

#[test]
fn real_maps_follow_the_six_word_section_walk_and_expose_attributes() {
    let expected = [
        (
            1u16,
            43usize,
            32usize,
            3u32,
            1u32,
            &[34usize, 2794, 6527][..],
            &[2794usize, 6527, 9439][..],
            &[(0u32, 0u32), (47, 4), (8, 0)][..],
            1196usize,
            180usize,
        ),
        (
            14,
            49,
            36,
            3,
            7,
            &[94, 3915, 9344][..],
            &[3915, 9344, 13146][..],
            &[(15, 0), (87, 12), (14, 0)][..],
            539,
            1225,
        ),
        (
            15,
            43,
            46,
            3,
            8,
            &[104, 4258, 10041][..],
            &[4258, 10041, 14271][..],
            &[(10, 0), (81, 14), (14, 0)][..],
            851,
            1127,
        ),
        (
            150,
            30,
            22,
            100,
            1,
            &[34, 1400, 3319][..],
            &[1400, 3319, 4837][..],
            &[(2, 0), (29, 2), (10, 0)][..],
            516,
            144,
        ),
        (
            156,
            30,
            25,
            100,
            1,
            &[34, 1884, 4689][..],
            &[1884, 4689, 6387][..],
            &[(18, 0), (63, 5), (10, 0)][..],
            617,
            133,
        ),
    ];

    for (
        id,
        width,
        height,
        tileset_id,
        metadata_count,
        section_offsets,
        section_ends,
        record_counts,
        occupied_count,
        traversable_count,
    ) in expected
    {
        let map = real_map(id);
        assert_eq!((map.width(), map.height()), (width, height), "map {id}");
        assert_eq!(map.layer_count(), section_offsets.len(), "map {id}");
        assert_eq!(map.tileset_id(), tileset_id, "map {id}");
        assert_eq!(map.metadata_count(), metadata_count, "map {id}");
        assert_eq!(map.data_offset(), section_offsets[0], "map {id}");
        assert_eq!(
            map.sections()
                .iter()
                .map(|section| section.section_offset())
                .collect::<Vec<_>>(),
            section_offsets,
            "map {id} section offsets"
        );
        assert_eq!(
            map.sections()
                .iter()
                .map(|section| section.end_offset())
                .collect::<Vec<_>>(),
            section_ends,
            "map {id} section ends"
        );
        assert_eq!(
            map.sections()
                .iter()
                .map(|section| (section.record_count_19(), section.record_count_20()))
                .collect::<Vec<_>>(),
            record_counts,
            "map {id} record counts"
        );
        let footprint = map.footprint();
        assert_eq!(footprint.occupied_cells().len(), occupied_count, "map {id}");
        assert_eq!(
            footprint.traversable_cells().len(),
            traversable_count,
            "map {id}"
        );
        assert_eq!(
            footprint.occupied_cells().len() + footprint.traversable_cells().len(),
            width * height,
            "map {id} footprint"
        );
    }
}

#[test]
fn map_001_cell_bytes_preserve_tile_and_attribute_halves() {
    let map = real_map(1);
    let first = map.cell(0, 0, 0).unwrap();
    assert_eq!(first.raw(), 0x0100);
    assert_eq!(first.tile_index(), 0);
    assert_eq!(first.attribute(), 0x01);
    assert!(first.is_empty_tile());
    assert!(first.is_occupied());

    let upper_layer_empty = map.cell(1, 0, 0).unwrap();
    assert_eq!(upper_layer_empty.raw(), 0);
    assert!(!upper_layer_empty.is_occupied());
    assert_eq!(map.cell(0, map.width(), 0), None);
    assert_eq!(map.cell(map.layer_count(), 0, 0), None);
}

#[test]
fn record_arrays_are_retained_as_raw_19_and_20_byte_records() {
    let record19 = (0..19).collect::<Vec<_>>();
    let record20 = (100..120).collect::<Vec<_>>();
    let cells = vec![0x0000u16, 0x0100, 0x0000, 0x0000];
    let expanded = expanded_map(
        2,
        2,
        &[0xaa; 10],
        &[SectionData {
            cells,
            records_19: vec![record19.clone()],
            records_20: vec![record20.clone()],
        }],
    );
    let map = MapNavigationMap::parse_expanded(&expanded).unwrap();
    assert_eq!(map.data_offset(), 34);
    assert_eq!(map.metadata(), &[0xaa; 10]);
    let section = &map.sections()[0];
    assert_eq!(section.section_offset(), 34);
    assert_eq!(section.cell_offset(), 42);
    assert_eq!(section.end_offset(), 42 + 8 + 19 + 20);
    assert_eq!(section.records_19().len(), 1);
    assert_eq!(section.records_19()[0].kind(), MapRecordKind::Bytes19);
    assert_eq!(section.records_19()[0].offset(), 42 + 8);
    assert_eq!(section.records_19()[0].bytes(), record19);
    assert_eq!(section.records_20()[0].kind(), MapRecordKind::Bytes20);
    assert_eq!(section.records_20()[0].offset(), 42 + 8 + 19);
    assert_eq!(section.records_20()[0].bytes(), record20);
}

#[test]
fn synthetic_footprint_applies_recovered_blocking_attributes_and_bounds() {
    let expanded = expanded_map(
        4,
        3,
        &[],
        &[SectionData {
            cells: vec![
                0x0100, 0x0000, 0x4000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
                0x0000, 0x0000,
            ],
            records_19: Vec::new(),
            records_20: Vec::new(),
        }],
    );
    let footprint = MapNavigationMap::parse_expanded(&expanded)
        .unwrap()
        .footprint();
    assert_eq!(footprint.world_size_px(), WorldPoint::new(64.0, 48.0));
    assert_eq!(footprint.margin_px(), 0.0);
    assert_eq!(
        footprint.occupied_cells(),
        &[CellCoordinate { x: 0, y: 0 }, CellCoordinate { x: 2, y: 0 },]
    );
    assert_eq!(footprint.traversable_cells().len(), 10);
    assert!(footprint.is_occupied(CellCoordinate { x: 0, y: 0 }));
    assert!(footprint.is_occupied(CellCoordinate { x: 2, y: 0 }));
    assert!(!footprint.is_occupied(CellCoordinate { x: 4, y: 0 }));
    assert!(!footprint.is_occupied(CellCoordinate { x: 0, y: 3 }));

    assert_eq!(
        footprint.point_collision(WorldPoint::new(12.0, 12.0)),
        Some(CollisionHit::OccupiedCell(CellCoordinate { x: 0, y: 0 }))
    );
    assert_eq!(
        footprint.point_collision(WorldPoint::new(24.0, 12.0)),
        None,
        "open cell remains passable"
    );
    assert_eq!(
        footprint.point_collision(WorldPoint::new(-0.01, 24.0)),
        Some(CollisionHit::Bounds)
    );
    assert_eq!(
        footprint.circle_collision(WorldPoint::new(24.0, 24.0), 12.0),
        Some(CollisionHit::OccupiedCell(CellCoordinate { x: 0, y: 0 }))
    );
    assert_eq!(
        footprint.circle_collision(WorldPoint::new(24.0, 24.0), f32::NAN),
        Some(CollisionHit::InvalidRadius)
    );
}

#[test]
fn synthetic_movement_uses_velocity_delta_and_stops_on_collision_or_bounds() {
    let expanded = expanded_map(
        4,
        3,
        &[],
        &[SectionData {
            cells: vec![
                0x0100, 0x0000, 0x4000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
                0x0000, 0x0000,
            ],
            records_19: Vec::new(),
            records_20: Vec::new(),
        }],
    );
    let footprint = MapNavigationMap::parse_expanded(&expanded)
        .unwrap()
        .footprint();

    let free = footprint.step(
        WorldPoint::new(24.0, 24.0),
        WorldPoint::new(20.0, 0.0),
        0.5,
        0.0,
    );
    assert_eq!(
        free,
        MovementStep {
            position: WorldPoint::new(34.0, 24.0),
            requested_position: WorldPoint::new(34.0, 24.0),
            velocity: WorldPoint::new(20.0, 0.0),
            collisions: Vec::new(),
        }
    );

    let blocked = footprint.step(
        WorldPoint::new(24.0, 12.0),
        WorldPoint::new(32.0, 0.0),
        0.5,
        0.0,
    );
    assert_eq!(blocked.position, WorldPoint::new(24.0, 12.0));
    assert_eq!(blocked.requested_position, WorldPoint::new(40.0, 12.0));
    assert_eq!(blocked.velocity, WorldPoint::new(0.0, 0.0));
    assert_eq!(
        blocked.collisions,
        vec![CollisionHit::OccupiedCell(CellCoordinate { x: 2, y: 0 })]
    );

    let bounded = footprint.step(
        WorldPoint::new(24.0, 24.0),
        WorldPoint::new(-200.0, 0.0),
        0.2,
        0.0,
    );
    assert_eq!(bounded.position, WorldPoint::new(24.0, 24.0));
    assert_eq!(bounded.velocity, WorldPoint::new(0.0, 0.0));
    assert_eq!(bounded.collisions, vec![CollisionHit::Bounds]);
}

#[test]
fn recovered_attribute_helpers_are_kept_separate_from_unknown_portal_targets() {
    assert!(occupied_attribute(0x01));
    assert!(occupied_attribute(0x40));
    assert!(occupied_attribute(0x80));
    assert!(!occupied_attribute(0x20));
    assert!(movable_attribute(0x00, false));
    assert!(!movable_attribute(0x01, false));
    assert!(!movable_attribute(0x40, false));
    assert!(ice_attribute(0x0a));
    assert!(!movable_attribute(0x0a, true));
    assert!(movable_attribute(0x0a, false));
    assert!(upstair_door_attribute(0x20));
    assert!(upstair_door_attribute(0x21));
    assert!(!upstair_door_attribute(0x24));
    assert!(upstair_bridge_attribute(0x24));

    let map = real_map(14);
    let candidates = map.portal_candidates();
    assert_eq!(candidates.len(), 800);
    assert!(candidates
        .iter()
        .all(|candidate| candidate.kind == PortalTriggerKind::UpstairDoorAttribute));
    let candidate = candidates[0];
    assert_eq!(
        map.detect_portal_exit(
            candidate.layer,
            candidate.coordinate.x,
            candidate.coordinate.y
        ),
        Err(UnknownPortalReason::TransitionTargetNotEncoded {
            map_id: Some(14),
            layer: candidate.layer,
            coordinate: candidate.coordinate,
            raw: candidate.raw,
            kind: PortalTriggerKind::UpstairDoorAttribute,
        })
    );
    assert_eq!(map.detect_portal_exit(0, 0, 0), Ok(None));
    assert_eq!(
        map.portal_transition_records(),
        Err(UnknownPortalReason::NoRecoveredTransitionEncoding {
            map_id: Some(14),
            candidate_count: 800,
            record_count_19: 116,
            record_count_20: 12,
        })
    );
}

#[test]
fn first_map_npc_records_preserve_script_visibility_and_character_fields() {
    let map = real_map(1);
    let records = map.sections()[1].records_20();
    assert_eq!(records.len(), 4);
    let expected = [(101, 3, 38, 17, 0), (141, 2, 34, 17, 20), (140, 4, 36, 19, 0), (126, 10, 32, 21, 0)];
    for (record, (sprite, table, x, y, height)) in records.iter().zip(expected) {
        assert_eq!(record.sprite_id(), sprite);
        assert_eq!(record.character_kind(), Some(1));
        assert_eq!(record.character_table_id(), Some(table));
        assert_eq!(record.character_direction(), Some(2));
        assert_eq!(record.character_initially_hidden(), Some(true));
        assert_eq!(record.character_height(), Some(height));
        assert_eq!(record.cell(), CellCoordinate { x, y });
    }
    let scenery = &map.sections()[1].records_19()[0];
    assert_eq!(scenery.character_kind(), None);
    assert_eq!(scenery.character_initially_hidden(), None);
}

#[test]
fn character_state_bridge_preserves_first_map_visibility_and_height() {
    use zenonia3_native_core::{z3_native_map_character_state, NativeMapCharacterState};
    let bytes = fs::read(app_dir().join("map/001.zt1")).unwrap();
    for (index, (table, height)) in [(3, 0), (2, 20), (4, 0), (10, 0)].into_iter().enumerate() {
        let mut state = NativeMapCharacterState::default();
        assert!(unsafe { z3_native_map_character_state(bytes.as_ptr(), bytes.len(), index as u32, &mut state) });
        assert_eq!((state.category, state.table_id, state.direction, state.height, state.initially_hidden), (1, table, 2, height, 1));
    }
    let mut state = NativeMapCharacterState::default();
    assert!(!unsafe { z3_native_map_character_state(bytes.as_ptr(), bytes.len(), u32::MAX, &mut state) });
}

#[test]
fn first_map_script_selectors_preserve_file_order_and_player_sentinel() {
    let map = real_map(1);
    assert!(map.character_record_for_selector(0).is_none());
    for (selector, sprite, table) in [(1, 101, 3), (2, 141, 2), (3, 140, 4), (4, 126, 10)] {
        let record = map.character_record_for_selector(selector).unwrap();
        assert_eq!((record.sprite_id(), record.character_table_id()), (sprite, Some(table)));
    }
    assert!(map.character_record_for_selector(5).is_none());
    assert!(map.character_record_for_selector(u32::MAX).is_none());
}

#[test]
fn npc_script_updates_preserve_map_records_and_sprite_identity() {
    let map = real_map(1);
    let record = map.character_record_for_selector(1).unwrap();
    let mut npc = map_navigation::NpcPlacementState::from_record(record).unwrap();
    assert!(!npc.visible);
    npc.set_cell(34, 17);
    npc.set_visibility(1);
    assert_eq!(npc.position, WorldPoint::new(552.0, 280.0));
    assert_eq!((npc.sprite_id, npc.table_id, npc.direction, npc.height), (101, 3, 2, 0));
    assert!(npc.visible);
    assert_eq!(record.cell(), CellCoordinate { x: 38, y: 17 });
    npc.set_visibility(2);
    assert!(!npc.visible);
    npc.set_cell(290, 273);
    assert_eq!(npc.position, WorldPoint::new(552.0, 280.0));
}

#[test]
fn retail_switch_objects_reference_existing_map_scripts() {
    let expected = [
        (6, 34, 9, 3), (6, 43, 37, 4),
        (10, 34, 19, 3), (10, 18, 33, 4), (10, 41, 26, 5), (10, 29, 2, 6),
        (19, 11, 15, 3), (24, 31, 18, 3), (28, 21, 12, 3),
    ];
    let mut actual = Vec::new();
    let mut paths = fs::read_dir(app_dir().join("map")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        let id = path.file_stem().unwrap().to_str().unwrap().parse::<u16>().unwrap();
        let map = real_map(id);
        for section in map.sections() {
            assert!(section.records_20().iter().all(|record| record.interaction_script().is_none()));
            for record in section.records_19() {
                if let Some(script) = record.interaction_script() {
                    assert_eq!(record.sprite_id(), 52);
                    let cell = record.cell();
                    actual.push((id, cell.x, cell.y, script));
                    assert!(app_dir().join(format!("script/map/{id:03}_{script:03}.zt1")).is_file());
                }
            }
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn minimap_distinguishes_static_walls_from_open_cells() {
    use std::io::Write;
    let expanded = expanded_map(2, 1, &[], &[SectionData {
        cells: vec![0x0000, 0x0100], records_19: vec![], records_20: vec![],
    }]);
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&expanded).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut bytes = ((compressed.len() + 8) as u32).to_le_bytes().to_vec();
    bytes.extend_from_slice(&(expanded.len() as u32).to_le_bytes());
    bytes.extend(compressed);
    let mut width = 0;
    let mut height = 0;
    unsafe {
        let length = zenonia3_native_core::z3_native_minimap_rgba(bytes.as_ptr(), bytes.len(), std::ptr::null_mut(), 0, &mut width, &mut height);
        assert_eq!((width, height, length), (2, 1, 8));
        let mut pixels = vec![0xa5; length + 4];
        assert_eq!(zenonia3_native_core::z3_native_minimap_rgba(bytes.as_ptr(), bytes.len(), pixels.as_mut_ptr(), length - 1, &mut width, &mut height), length);
        assert!(pixels.iter().all(|byte| *byte == 0xa5));
        assert_eq!(zenonia3_native_core::z3_native_minimap_rgba(bytes.as_ptr(), bytes.len(), pixels.as_mut_ptr(), length, &mut width, &mut height), length);
        assert_ne!(&pixels[..4], &pixels[4..8]);
        assert!(pixels[length..].iter().all(|byte| *byte == 0xa5));
    }
}

#[test]
fn first_rooms_have_reciprocal_metadata_exits_with_inclusive_bounds() {
    let exits = real_map(1).exit_records();
    assert_eq!(exits.len(), 1);
    let exit = exits[0];
    assert_eq!(exit.source, CellCoordinate { x: 42, y: 22 });
    assert_eq!(exit.extent, CellCoordinate { x: 0, y: 2 });
    assert_eq!(exit.destination_map, 2);
    assert_eq!(exit.destination, CellCoordinate { x: 2, y: 30 });
    assert_eq!((exit.arrival_mode, exit.gate), (1, 0));
    for y in 22..=24 { assert!(exit.contains(CellCoordinate { x: 42, y })); }
    for (x, y) in [(41, 22), (43, 22), (42, 21), (42, 25)] {
        assert!(!exit.contains(CellCoordinate { x, y }));
    }
    let back = real_map(2).exit_records()[0];
    assert_eq!(back.destination_map, 1);
    assert_eq!(back.destination, CellCoordinate { x: 40, y: 23 });
    assert!(back.contains(CellCoordinate { x: 0, y: 30 }));
    assert!(!back.contains(CellCoordinate { x: 1, y: 30 }));
}

#[test]
fn actor_footprints_extend_only_toward_the_facing_edge() {
    use map_navigation::{actor_occupies_cell, interaction_cell};
    let origin = CellCoordinate { x: 10, y: 10 };
    for (width, height) in [(1, 1), (2, 2), (3, 2), (2, 3)] {
        for direction in 0..4 {
            let target = interaction_cell(origin, direction, width, height).unwrap();
            assert!(!actor_occupies_cell(origin, width, height, direction, 0, target));
            assert!(actor_occupies_cell(origin, width, height, direction, 1, target));
            let opposite = interaction_cell(origin, (direction + 2) % 4, width, height).unwrap();
            assert!(!actor_occupies_cell(origin, width, height, direction, 1, opposite));
            let count = (5..16).flat_map(|y| (5..16).map(move |x| CellCoordinate { x, y }))
                .filter(|cell| actor_occupies_cell(origin, width, height, direction, 1, *cell)).count();
            let extra = if direction % 2 == 0 { width } else { height };
            assert_eq!(count, usize::from(width) * usize::from(height) + usize::from(extra));
        }
    }
    let edge = CellCoordinate { x: 0, y: 0 };
    assert!(actor_occupies_cell(edge, 3, 3, 0, 1, edge));
    assert!(!actor_occupies_cell(edge, 3, 3, 0, 1, CellCoordinate { x: usize::MAX, y: 0 }));
    assert!(!actor_occupies_cell(origin, 0, 1, 0, 0, origin));
    assert!(!actor_occupies_cell(origin, 1, 0, 0, 0, origin));
    assert!(!actor_occupies_cell(origin, 1, 1, 4, 0, origin));
}

#[test]
fn conversation_target_is_the_cell_beyond_the_facing_body_edge() {
    use map_navigation::interaction_cell;
    let origin = CellCoordinate { x: 34, y: 17 };
    for (width, height, expected) in [
        (1, 1, [(34, 16), (35, 17), (34, 18), (33, 17)]),
        (2, 2, [(34, 16), (36, 17), (34, 19), (33, 17)]),
        (3, 2, [(34, 16), (36, 17), (34, 19), (32, 17)]),
    ] {
        for (direction, (x, y)) in expected.into_iter().enumerate() {
            assert_eq!(interaction_cell(origin, direction as u8, width, height), Some(CellCoordinate { x, y }));
        }
    }
    assert_eq!(interaction_cell(CellCoordinate { x: 0, y: 0 }, 0, 1, 1), None);
    assert_eq!(interaction_cell(CellCoordinate { x: 0, y: 0 }, 3, 1, 1), None);
    assert_eq!(interaction_cell(origin, 4, 1, 1), None);
    assert_eq!(interaction_cell(origin, 0, 0, 1), None);
    assert_eq!(interaction_cell(origin, 0, 1, 0), None);
}

#[test]
fn automatic_actor_layer_preserves_both_bridge_levels() {
    use map_navigation::automatic_actor_layer;
    for current in 0..=2 {
        for attribute in 0..=u8::MAX {
            let expected = match attribute & 0x24 {
                0x20 => 2,
                0x24 => current,
                _ => 1,
            };
            assert_eq!(automatic_actor_layer(current, attribute), expected);
        }
    }
    let upper = automatic_actor_layer(1, 0x20);
    assert_eq!(automatic_actor_layer(upper, 0x24), 2);
    assert_eq!(automatic_actor_layer(1, 0x24), 1);
    assert_eq!(automatic_actor_layer(upper, 0), 1);
}

#[test]
fn scripted_walking_uses_original_cardinal_choice_and_tie_rng() {
    use zenonia3_native_core::map_navigation::scripted_move_direction;
    let mut seed = 42;
    for (dx, dy, expected) in [(0, 0, None), (8, 2, Some(1)), (-8, 2, Some(3)), (2, -8, Some(0)), (2, 8, Some(2))] {
        assert_eq!(scripted_move_direction(dx, dy, &mut seed), expected);
        assert_eq!(seed, 42);
    }
    let mut seed = 0;
    assert_eq!(scripted_move_direction(1, -1, &mut seed), Some(1));
    assert_eq!(seed, 2531011);
    let mut seed = 4;
    assert_eq!(scripted_move_direction(1, -1, &mut seed), Some(0));
    assert_eq!(seed, 3387063);
}

#[test]
fn movement_patterns_match_original_binary_and_complete_one_tile() {
    use zenonia3_native_core::map_navigation::movement_step_pattern;
    let binary = fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("diagnostics/re/z3-armv7.thin")).unwrap();
    for (tier, count) in [16, 12, 8, 6, 4, 3, 2, 1, 4].into_iter().enumerate() {
        let pointer_offset = 0x176fc0 - 0x1000 + tier * 4;
        let address = u32::from_le_bytes(binary[pointer_offset..pointer_offset + 4].try_into().unwrap()) as usize;
        let pattern = movement_step_pattern(tier as u8).unwrap();
        assert_eq!(pattern, &binary[address - 0x1000..address - 0x1000 + count]);
        assert_eq!(pattern.iter().map(|value| *value as u32).sum::<u32>(), 16);
    }
    assert!(movement_step_pattern(9).is_none());
    assert!(movement_step_pattern(255).is_none());
}

#[test]
fn original_step_advance_wraps_and_recovers_out_of_range_phase() {
    use zenonia3_native_core::map_navigation::{movement_step_pattern, next_movement_step};
    for tier in 0..9 {
        let count = movement_step_pattern(tier).unwrap().len();
        let mut step = 0;
        for expected in 1..count {
            step = next_movement_step(tier, step).unwrap();
            assert_eq!(step as usize, expected);
        }
        assert_eq!(next_movement_step(tier, step), Some(0));
        assert_eq!(next_movement_step(tier, 255), Some(0));
    }
    assert_eq!(next_movement_step(9, 0), None);
}

#[test]
fn retail_balance_selects_two_update_walk_for_all_starting_classes() {
    use zenonia3_native_core::{GxlTable, Zt1Table};
    use zenonia3_native_core::combat::player_base_movement_tier;
    use zenonia3_native_core::map_navigation::movement_step_pattern;
    let bytes = fs::read(app_dir().join("XlsBalance.zt1")).unwrap();
    let expanded = Zt1Table::parse(&bytes).unwrap();
    let balance = GxlTable::parse(expanded.bytes()).unwrap();
    for class in 0..4 {
        let tier = player_base_movement_tier(&balance, class).unwrap();
        assert_eq!(tier, 6);
        assert_eq!(movement_step_pattern(tier), Some(&[8, 8][..]));
    }
    assert!(player_base_movement_tier(&balance, 4).is_none());
}


#[test]
fn attack_shape74_is_oriented_and_row_major() {
    use map_navigation::attack_rectangle_cells;
    for (direction, (x0, y0)) in [(9, 7), (11, 9), (9, 11), (7, 9)].into_iter().enumerate() {
        let expected = (y0..y0 + 3).flat_map(|y| (x0..x0 + 3).map(move |x| CellCoordinate { x, y })).collect::<Vec<_>>();
        assert_eq!(attack_rectangle_cells(CellCoordinate { x: 10, y: 10 }, 1, 1, direction as u8, 74, 30, 30), Some(expected));
    }
}

#[test]
fn attack_rectangles_include_footprint_extents() {
    use map_navigation::{attack_rectangle_cells, actor_occupies_cell};
    let origin = CellCoordinate { x: 10, y: 10 };
    for (direction, (x0, y0, w, h)) in [(9, 6, 4, 3), (12, 8, 3, 5), (9, 12, 4, 3), (7, 8, 3, 5)].into_iter().enumerate() {
        let cells = attack_rectangle_cells(origin, 2, 3, direction as u8, 74, 30, 30).unwrap();
        let expected = (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| CellCoordinate { x, y })).collect::<Vec<_>>();
        assert_eq!(cells, expected);
        assert!(cells.iter().all(|&cell| !actor_occupies_cell(origin, 2, 3, 0, 0, cell)));
    }
}

#[test]
fn attack_rectangle_bounds_and_shape_limits_are_explicit() {
    use map_navigation::attack_rectangle_cells;
    let origin = CellCoordinate { x: 0, y: 0 };
    assert_eq!(attack_rectangle_cells(origin, 1, 1, 0, 74, 2, 2), Some(vec![]));
    assert_eq!(attack_rectangle_cells(origin, 1, 1, 1, 74, 2, 2), Some(vec![CellCoordinate { x: 1, y: 0 }, CellCoordinate { x: 1, y: 1 }]));
    for shape in [i32::MIN, 46, 53, 127, i32::MAX] {
        assert!(attack_rectangle_cells(origin, 1, 1, 0, shape, 2, 2).is_none());
    }
    for (width, height, direction, map_width, map_height) in [(0, 1, 0, 2, 2), (1, 0, 0, 2, 2), (1, 1, 4, 2, 2), (1, 1, 0, 0, 2), (1, 1, 0, 2, 0)] {
        assert!(attack_rectangle_cells(origin, width, height, direction, 74, map_width, map_height).is_none());
    }
    assert!(attack_rectangle_cells(CellCoordinate { x: 2, y: 0 }, 1, 1, 1, 74, 2, 2).is_none());
    let huge = CellCoordinate { x: usize::MAX - 1, y: usize::MAX - 1 };
    assert_eq!(attack_rectangle_cells(huge, 255, 255, 1, 126, usize::MAX, usize::MAX), Some(vec![]));
    for shape in 54..=126 {
        let cells = attack_rectangle_cells(CellCoordinate { x: 20, y: 20 }, 1, 1, 2, shape, 50, 50).unwrap();
        let group = (shape - 54) / 9;
        assert_eq!(cells.len(), ((group + 1) * ((shape - 54) % 9 + 1)) as usize);
    }
}

#[test]
fn attack_target_ids_deduplicate_per_scan_after_explicit_filters() {
    use map_navigation::{attack_rectangle_cells, attack_targets_in_cells, AttackTarget};
    let cells = attack_rectangle_cells(CellCoordinate { x: 10, y: 10 }, 1, 1, 0, 74, 30, 30).unwrap();
    let first = AttackTarget { id: 9, origin: CellCoordinate { x: 9, y: 7 }, width: 2, height: 2, runtime_layer: 255, alive: true, eligible: true };
    let second = AttackTarget { id: 2, origin: CellCoordinate { x: 11, y: 9 }, width: 1, height: 1, ..first };
    let targets = [second, AttackTarget { id: 3, runtime_layer: 1, ..first }, AttackTarget { id: 4, alive: false, ..first }, AttackTarget { id: 5, eligible: false, ..first }, first, first];
    assert_eq!(attack_targets_in_cells(&cells, 255, &targets), vec![9, 2]);
    assert_eq!(attack_targets_in_cells(&cells, 255, &targets), vec![9, 2]);
    assert_eq!(attack_targets_in_cells(&[], 255, &targets), vec![]);
    assert_eq!(attack_targets_in_cells(&cells, 1, &targets), vec![3]);
}

fn attack_cells(points: &[(usize, usize)]) -> Vec<CellCoordinate> {
    points.iter().map(|&(x, y)| CellCoordinate { x, y }).collect()
}

#[test]
fn shape46_source_golden_cells_in_world_scan_order() {
    use map_navigation::attack_shape_cells;
    let origin = CellCoordinate { x: 10, y: 10 };
    let goldens = [
        vec![(9,8),(10,8),(11,8),(9,9),(10,9),(11,9)],
        vec![(11,9),(12,9),(11,10),(12,10),(11,11),(12,11)],
        vec![(9,11),(10,11),(11,11),(9,12),(10,12),(11,12)],
        vec![(8,9),(9,9),(8,10),(9,10),(8,11),(9,11)],
    ];
    for (direction, expected) in goldens.iter().enumerate() {
        assert_eq!(attack_shape_cells(origin, 1, 1, direction as u8, 46, 30, 30), Some(attack_cells(expected)));
    }
}

#[test]
fn shape46_footprint_expansion_keeps_filter_centered_on_actor_origin() {
    use map_navigation::attack_shape_cells;
    let origin = CellCoordinate { x: 10, y: 10 };
    let goldens = [
        vec![(9,7),(10,7),(11,7),(12,7),(9,8),(10,8),(11,8)],
        vec![(13,8),(12,9),(13,9),(12,10),(13,10),(12,11),(13,11),(13,12)],
        vec![(9,12),(10,12),(11,12),(9,13),(10,13),(11,13),(12,13)],
        vec![(8,9),(9,9),(8,10),(9,10),(8,11),(9,11)],
    ];
    for (direction, expected) in goldens.iter().enumerate() {
        assert_eq!(attack_shape_cells(origin, 2, 3, direction as u8, 46, 30, 30), Some(attack_cells(expected)));
    }
}

#[test]
fn wedge_family_extents_clipping_and_supported_bounds() {
    use map_navigation::{attack_shape_cells, attack_rectangle_cells};
    let origin = CellCoordinate { x: 10, y: 10 };
    assert_eq!(attack_shape_cells(origin, 1, 1, 2, 45, 30, 30), Some(attack_cells(&[(10,11)])));
    assert_eq!(attack_shape_cells(origin, 1, 1, 2, 47, 30, 30), Some(attack_cells(&[
        (9,11),(10,11),(11,11),(9,12),(10,12),(11,12),(8,13),(9,13),(10,13),(11,13),(12,13),
    ])));
    for (shape, count) in [(45,1),(46,6),(47,11),(48,16),(49,23),(50,30),(51,39),(52,48),(53,59)] {
        for direction in 0..4 {
            assert_eq!(attack_shape_cells(origin, 1, 1, direction, shape, 30, 30).unwrap().len(), count);
        }
    }
    let edge = CellCoordinate { x: 0, y: 0 };
    assert_eq!(attack_shape_cells(edge, 1, 1, 0, 46, 2, 2), Some(vec![]));
    assert_eq!(attack_shape_cells(edge, 1, 1, 1, 46, 2, 2), Some(attack_cells(&[(1,0),(1,1)])));
    for shape in [44,127] { assert_eq!(attack_shape_cells(origin, 1, 1, 0, shape, 30, 30), None); }
    assert_eq!(attack_shape_cells(origin, 0, 1, 0, 46, 30, 30), None);
    assert_eq!(attack_shape_cells(origin, 1, 1, 4, 46, 30, 30), None);
    assert_eq!(attack_shape_cells(origin, 1, 1, 0, 46, 10, 30), None);
    assert_eq!(attack_shape_cells(origin, 127, 1, 0, 46, 30, 30), None);
    assert_eq!(attack_shape_cells(origin, 1, 127, 1, 46, 30, 30), None);
    for shape in 54..=126 {
        for direction in 0..4 {
            assert_eq!(attack_shape_cells(origin, 2, 3, direction, shape, 30, 30),
                attack_rectangle_cells(origin, 2, 3, direction, shape, 30, 30));
        }
    }
}

fn cell_occupant(id: u32) -> map_navigation::AttackCellOccupant<u32> {
    map_navigation::AttackCellOccupant { id, runtime_layer: 1, alive: true, eligible: true }
}

#[test]
fn occupant_collector_filters_one_resolved_occupant_and_deduplicates_in_cell_order() {
    use map_navigation::{collect_attack_targets, AttackCellOccupant};
    let cells = attack_cells(&[(5,5),(6,5),(7,5),(8,5),(9,5),(10,5),(11,5)]);
    let occupants = [Some(cell_occupant(9)), Some(cell_occupant(2)), Some(cell_occupant(9)),
        Some(AttackCellOccupant { eligible: false, ..cell_occupant(7) }),
        Some(AttackCellOccupant { alive: false, ..cell_occupant(8) }),
        Some(AttackCellOccupant { runtime_layer: 2, ..cell_occupant(6) }), None];
    let mut visited = Vec::new();
    let scan = collect_attack_targets(&cells, 1, 0, &[], None, |cell| {
        visited.push(cell);
        occupants[cell.x - 5]
    }).unwrap();
    assert_eq!(visited, cells);
    assert_eq!((scan.candidates, scan.returned_count, scan.remembered), (vec![9,2], 2, None));
}

#[test]
fn remembered_single_target_selection_preserves_failed_scan_for_the_next_contact() {
    use map_navigation::collect_attack_targets;
    let cells = attack_cells(&[(1,0),(2,0),(3,0)]);
    for mode in [1,3] {
        let first = collect_attack_targets(&cells, 1, mode, &[], None, |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((first.remembered, first.returned_count), (None, 0));
        assert_eq!(first.candidates, vec![1,2,3]);
        let next = collect_attack_targets(&cells, 1, mode, &first.candidates, Some(3), |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((next.remembered, next.candidates, next.returned_count), (Some(1), vec![1], 1));
        let preferred = collect_attack_targets(&cells, 1, mode, &[3,1], Some(2), |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((preferred.candidates, preferred.returned_count), (vec![3], 1));
        let fallback_identity = collect_attack_targets(&cells, 1, mode, &[], Some(2), |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((fallback_identity.candidates, fallback_identity.returned_count), (vec![2], 1));
        let missing = collect_attack_targets(&cells, 1, mode, &[99], Some(2), |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((missing.remembered, missing.candidates, missing.returned_count), (Some(99), vec![1,2,3], 0));
        let dead = collect_attack_targets(&cells, 1, mode, &[2], None, |c| {
            Some(map_navigation::AttackCellOccupant { alive: c.x != 2, ..cell_occupant(c.x as u32) })
        }).unwrap();
        assert_eq!((dead.candidates, dead.returned_count), (vec![1,3], 0));
        let single = collect_attack_targets(&cells[..1], 1, mode, &[99], None, |_| Some(cell_occupant(1))).unwrap();
        assert_eq!((single.candidates, single.returned_count), (vec![1], 1));
        let empty = collect_attack_targets::<u32>(&[], 1, mode, &[99], None, |_| panic!()).unwrap();
        assert_eq!((empty.candidates, empty.returned_count), (vec![], 0));
    }
    for mode in [0,2,4,u32::MAX] {
        let scan = collect_attack_targets(&cells, 1, mode, &[3], None, |c| Some(cell_occupant(c.x as u32))).unwrap();
        assert_eq!((scan.candidates, scan.returned_count), (vec![1,2,3], 3));
    }
}

#[test]
fn occupant_collector_surfaces_capacity_instead_of_truncating_before_selection() {
    use map_navigation::{collect_attack_targets, AttackTargetScanError};
    let cells: Vec<_> = (0..51).map(|x| CellCoordinate { x, y: 0 }).collect();
    let scan = collect_attack_targets(&cells[..50], 1, 0, &[], None, |c| Some(cell_occupant(c.x as u32))).unwrap();
    assert_eq!((scan.candidates.len(), scan.returned_count), (50,50));
    assert_eq!(collect_attack_targets(&cells, 1, 1, &[0], None, |c| Some(cell_occupant(c.x as u32))),
        Err(AttackTargetScanError::CandidateCapacityExceeded));
    let repeated = collect_attack_targets(&cells, 1, 0, &[], None, |_| Some(cell_occupant(0))).unwrap();
    assert_eq!((repeated.candidates, repeated.returned_count), (vec![0],1));
}

#[test]
fn water_attribute_matches_recovered_is_water_attr_0x46d90() {
    use map_navigation::{ice_attribute, water_attribute};
    for attribute in 0..=u8::MAX {
        let recovered = attribute & 0x02 != 0 && (attribute >> 3) & 1 == 0;
        assert_eq!(water_attribute(attribute), recovered, "attr {attribute:#04x}");
        assert_eq!(water_attribute(attribute), (attribute & 0x0a) == 0x02, "attr {attribute:#04x}");
        assert!(!ice_attribute(attribute) || water_attribute(attribute) == (attribute & 0x08 == 0));
    }
    assert!(water_attribute(0x02));
    assert!(water_attribute(0x03));
    assert!(!water_attribute(0x0a));
    assert!(!water_attribute(0x00));
    assert!(!water_attribute(0x11));
    assert!(!water_attribute(0x01));
}

#[test]
fn distant_mob_spawn_tiles_on_map4_water_classify_as_water() {
    let map = real_map(4);
    let water_spawns = [
        (38usize, 11usize), (14, 23), (36, 22), (9, 32), (6, 46), (41, 46), (24, 34),
    ];
    for (x, y) in water_spawns {
        let cell = map.cell(0, x, y).unwrap();
        assert!(cell.is_water(), "map4 mob spawn ({x},{y}) raw {:#06x} must classify water", cell.raw());
    }
    let land_spawns = [(9usize, 9usize), (40usize, 32usize)];
    for (x, y) in land_spawns {
        let cell = map.cell(0, x, y).unwrap();
        assert!(!cell.is_water(), "map4 mob spawn ({x},{y}) raw {:#06x} must stay non-water", cell.raw());
    }
}

#[test]
fn every_retail_map_classifies_water_without_flipping_known_land_cells() {
    let water_maps = [
        4u16, 5, 6, 7, 8, 9, 10, 11, 12, 13, 22, 23, 26, 27, 28, 29, 30, 31, 32, 34, 43, 59, 60,
        61, 62, 63, 64, 115, 124, 130,
    ];
    let mut paths = fs::read_dir(app_dir().join("map")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
        .collect::<Vec<_>>();
    paths.sort();
    let mut maps_with_water = Vec::new();
    for path in paths {
        let id = path.file_stem().unwrap().to_str().unwrap().parse::<u16>().unwrap();
        let map = real_map(id);
        let layer0: Vec<u16> = map.sections().first().map(|section| section.cells().to_vec()).unwrap_or_default();
        assert_eq!(layer0.len(), map.width() * map.height());
        let water = layer0.iter().copied().filter(|raw| map_navigation::water_attribute((raw >> 8) as u8)).count();
        let expected_water = water_maps.contains(&id);
        assert_eq!(water > 0, expected_water, "map {id:03} water cell count {water}");
        if water > 0 { maps_with_water.push(id); }
        for y in 0..map.height() {
            for x in 0..map.width() {
                let cell = map.cell(0, x, y).unwrap();
                assert_eq!(u16::from(cell.attribute()) << 8, cell.raw() & 0xff00, "map {id:03} cell ({x},{y}) high byte must be the attribute");
            }
        }
    }
    assert_eq!(maps_with_water.len(), water_maps.len());
    let town = real_map(1);
    for (x, y) in [(34usize, 17usize), (22usize, 18usize)] {
        assert!(!town.cell(0, x, y).unwrap().is_water(), "map1 town cell ({x},{y}) must stay non-water");
    }
}
