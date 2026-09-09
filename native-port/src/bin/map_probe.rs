use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::map_navigation::{MapNavigationMap, WorldPoint};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    if env::args().any(|argument| argument == "--sounds") {
        let table = zenonia3_native_core::tables::XlsMap::parse(&fs::read(app_dir().join("data/XlsMap.zt1")).unwrap()).unwrap();
        println!("map\tname\tsound_id\tasset\tasset_present");
        for row in 0..table.record_count() {
            let id = table.map_bgm(row).unwrap();
            let extension = if id == 31 || id > 99 { "caf" } else { "mp3" };
            let asset = format!("{id:03}.{extension}");
            let name = table.map_name(row).unwrap();
            let end = name.iter().position(|byte| *byte == 0).unwrap_or(name.len());
            println!("{row}\t{}\t{id}\t{asset}\t{}", String::from_utf8_lossy(&name[..end]), app_dir().join(&asset).is_file());
        }
        return;
    }
    if env::args().any(|argument| argument == "--water-scan") {
        println!("map\tcells\tl0_water\twater_by_layer\tspawn_records\tspawn_water_l0\tspawn_water_any_layer\texamples");
        let mut paths: Vec<_> = fs::read_dir(app_dir().join("map"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
            .collect();
        paths.sort();
        for path in paths {
            let id: u16 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            let Ok(bytes) = fs::read(&path) else { continue };
            let map = match MapNavigationMap::parse_zt1(&bytes) {
                Ok(map) => map,
                Err(_) => continue,
            };
            let is_water = |raw: u16| zenonia3_native_core::map_navigation::water_attribute((raw >> 8) as u8);
            let mut per_layer = vec![0usize; map.layer_count()];
            let mut layer0_examples = Vec::new();
            for layer in 0..map.layer_count() {
                for y in 0..map.height() {
                    for x in 0..map.width() {
                        if let Some(cell) = map.cell(layer, x, y) {
                            if is_water(cell.raw()) {
                                per_layer[layer] += 1;
                                if layer == 0 && layer0_examples.len() < 5 {
                                    layer0_examples.push(format!("({x},{y})={:#06x}", cell.raw()));
                                }
                            }
                        }
                    }
                }
            }
            let mut spawns = 0usize;
            let mut spawn_water_l0 = 0usize;
            let mut spawn_water_any = 0usize;
            let mut spawn_examples = Vec::new();
            for section in map.sections() {
                for record in section.records_20() {
                    let Some(category) = record.character_kind() else { continue };
                    if category != 0 { continue; }
                    spawns += 1;
                    let cell = record.cell();
                    if cell.x >= map.width() || cell.y >= map.height() { continue; }
                    let water_layers: Vec<usize> = (0..map.layer_count())
                        .filter(|layer| map.cell(*layer, cell.x, cell.y).is_some_and(|c| is_water(c.raw())))
                        .collect();
                    if map.cell(0, cell.x, cell.y).is_some_and(|c| is_water(c.raw())) {
                        spawn_water_l0 += 1;
                    }
                    if !water_layers.is_empty() {
                        spawn_water_any += 1;
                        if spawn_examples.len() < 5 {
                            spawn_examples.push(format!(
                                "r{} ({},{}) layers{:?}",
                                record.offset(), cell.x, cell.y, water_layers
                            ));
                        }
                    }
                }
            }
            println!(
                "{id}\t{}\t{}\t{:?}\t{spawns}\t{spawn_water_l0}\t{spawn_water_any}\t{}",
                map.width() * map.height(),
                per_layer.first().copied().unwrap_or(0),
                per_layer,
                spawn_examples.join(" "),
            );
        }
        return;
    }
    if let Some(rest) = env::args().find(|argument| argument.starts_with("--hood=")) {
        let spec: Vec<u32> = rest
            .trim_start_matches("--hood=")
            .split(',')
            .filter_map(|part| part.parse().ok())
            .collect();
        if let [id, cx, cy] = spec[..] {
            let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).unwrap();
            let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
            for layer in 0..map.layer_count() {
                println!("layer {layer}");
                for y in cy.saturating_sub(3)..=(cy + 3).min(map.height() as u32 - 1) {
                    let mut row = String::new();
                    for x in cx.saturating_sub(3)..=(cx + 3).min(map.width() as u32 - 1) {
                        let cell = map.cell(layer as usize, x as usize, y as usize).unwrap();
                        row.push_str(&format!("{:04x} ", cell.raw()));
                    }
                    println!("{row}");
                }
            }
        }
        return;
    }
    if env::args().any(|argument| argument == "--anomalies") {
        println!("map\tlayer\tx\ty\traw\twater_neighbors\tneighbor_raws");
        let mut paths: Vec<_> = fs::read_dir(app_dir().join("map"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
            .collect();
        paths.sort();
        for path in paths {
            let id: u16 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            let Ok(bytes) = fs::read(&path) else { continue };
            let map = match MapNavigationMap::parse_zt1(&bytes) {
                Ok(map) => map,
                Err(_) => continue,
            };
            let is_water = |raw: u16| zenonia3_native_core::map_navigation::water_attribute((raw >> 8) as u8);
            for layer in 0..map.layer_count() {
                for y in 0..map.height() {
                    for x in 0..map.width() {
                        let Some(cell) = map.cell(layer, x, y) else { continue };
                        if is_water(cell.raw()) { continue; }
                        let neighbors = [
                            (x > 0).then(|| (x - 1, y)),
                            (x + 1 < map.width()).then(|| (x + 1, y)),
                            (y > 0).then(|| (x, y - 1)),
                            (y + 1 < map.height()).then(|| (x, y + 1)),
                        ];
                        let mut water_neighbors = Vec::new();
                        for neighbor in neighbors.into_iter().flatten() {
                            if let Some(other) = map.cell(layer, neighbor.0, neighbor.1) {
                                if is_water(other.raw()) {
                                    water_neighbors.push(format!("({},{})={:#06x}", neighbor.0, neighbor.1, other.raw()));
                                }
                            }
                        }
                        if water_neighbors.len() >= 3 {
                            println!("{id}\t{layer}\t{x}\t{y}\t{:#06x}\t{}\t{}", cell.raw(), water_neighbors.len(), water_neighbors.join(" "));
                        }
                    }
                }
            }
        }
        return;
    }
    if env::args().any(|argument| argument == "--engine-diff") {
        println!("map\trecord\tpos\tstatic_attr\tengine_attr");
        let mut paths: Vec<_> = fs::read_dir(app_dir().join("map"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
            .collect();
        paths.sort();
        for path in paths {
            let id: u16 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            let Ok(bytes) = fs::read(&path) else { continue };
            let static_map = match MapNavigationMap::parse_zt1(&bytes) {
                Ok(map) => map,
                Err(_) => continue,
            };
            let mut engine = zenonia3_native_core::engine::NativeEngine::new();
            engine.apply(zenonia3_native_core::engine::EngineCommand::StartNewGame);
            if engine.load_map(&bytes, id).is_err() { continue; }
            for record in 1..=engine.npc_record_count() as u32 {
                let Some(actor) = engine.actor(record) else { continue };
                if actor.category != 0 { continue; }
                let x = (actor.position.x / 16.0) as usize;
                let y = (actor.position.y / 16.0) as usize;
                let static_attr = static_map.cell(0, x, y).map_or(1, |cell| cell.attribute());
                let engine_attr = engine.actor_map_attribute(record);
                if static_attr != engine_attr {
                    println!("{id}\t{record}\t({},{})\t{static_attr:#04x}\t{engine_attr:#04x}", x, y);
                }
            }
        }
        return;
    }
    if env::args().any(|argument| argument == "--visual-water") {
        use zenonia3_native_core::tables::XlsMap;
        use zenonia3_native_core::{render_map_composite_rgba, MapLayout, PzxResource, Zt1Table};
        let layout = |id: u16| -> Option<MapLayout> {
            let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).ok()?;
            MapLayout::parse(Zt1Table::parse(&bytes).ok()?.bytes()).ok()
        };
        let tileset = |id: u32| -> Option<PzxResource> {
            let bytes = fs::read(app_dir().join(format!("map/{id:03}.pzx"))).ok()?;
            PzxResource::parse(&bytes).ok()
        };
        let table = XlsMap::parse(&fs::read(app_dir().join("data/XlsMap.zt1")).unwrap()).unwrap();
        println!("map\trecord\tcell\tattr\tblue_frac\tbg");
        let mut paths: Vec<_> = fs::read_dir(app_dir().join("map"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "zt1"))
            .collect();
        paths.sort();
        for path in paths {
            let id: u16 = path.file_stem().unwrap().to_str().unwrap().parse().unwrap();
            let Some(background_id) = table.background_map_id(usize::from(id)).map(usize::from) else { continue };
            if background_id == 0 { continue; }
            let (Some(foreground_map), Some(foreground_tiles), Some(background_map), Some(background_tiles)) = (
                layout(id),
                tileset(id as u32),
                layout(background_id as u16),
                tileset(background_id as u32),
            ) else { continue };
            let Ok(rgba) = render_map_composite_rgba(&background_map, &background_tiles, &foreground_map, &foreground_tiles) else { continue };
            let width = foreground_map.width() as usize;
            let bytes = match fs::read(&path) { Ok(bytes) => bytes, Err(_) => continue };
            let map = match MapNavigationMap::parse_zt1(&bytes) { Ok(map) => map, Err(_) => continue };
            for (selector, record) in map.sections().iter().flat_map(|section| section.records_20().iter()).enumerate() {
                let Some(category) = record.character_kind() else { continue };
                if category != 0 { continue; }
                let cell = record.cell();
                if cell.x as usize >= width || cell.y as usize >= foreground_map.height() as usize { continue; }
                let mut blue = 0usize;
                let mut total = 0usize;
                for dy in 6..10 {
                    for dx in 6..10 {
                        let px = ((cell.y as usize * width + cell.x as usize) * 256
                            + dy * width * 16
                            + dx) * 4;
                        if px + 3 < rgba.len() {
                            let (r, g, b) = (rgba[px] as i32, rgba[px + 1] as i32, rgba[px + 2] as i32);
                            if b > 100 && b > r + 30 && b > g + 20 { blue += 1; }
                            total += 1;
                        }
                    }
                }
                let attribute = map.cell(0, usize::from(cell.x), usize::from(cell.y)).map_or(1, |cell| cell.attribute());
                if !zenonia3_native_core::map_navigation::water_attribute(attribute) && blue * 4 >= total as usize * 3 {
                    println!("{id}\t{}\t({},{}),{attribute:#04x}\t{blue}/{total}\tbg{background_id}", selector + 1, cell.x, cell.y);
                }
            }
        }
        return;
    }
    let ids: Vec<u16> = env::args()
        .skip(1)
        .filter_map(|arg| arg.parse().ok())
        .collect();
    let ids = if ids.is_empty() {
        vec![1u16, 14, 15]
    } else {
        ids
    };

    for id in ids {
        let path = app_dir().join(format!("map/{id:03}.zt1"));
        let Ok(bytes) = fs::read(&path) else {
            println!("map {id:03}: missing");
            continue;
        };
        let map = MapNavigationMap::parse_zt1(&bytes).unwrap().with_map_id(id);
        if env::args().any(|argument| argument == "--surfaces") {
            let mut engine = zenonia3_native_core::engine::NativeEngine::new();
            engine.load_map(&bytes, id).unwrap();
            let shadows = fs::read(app_dir().join("data/XlsChar.zt1")).unwrap();
            let npcs = fs::read(app_dir().join("data/XlsNPC.zt1")).unwrap();
            println!("map\trecord\tcategory\trow\tx\ty\theight\tattribute\twater\tflying\tshadow");
            for record in 1..=engine.npc_record_count() as u32 {
                let Some(actor) = engine.actor(record) else { continue; };
                let attribute = engine.actor_map_attribute(record);
                let flying = unsafe { zenonia3_native_core::z3_native_engine_actor_is_flying(&engine, record, npcs.as_ptr(), npcs.len()) };
                let shadow = unsafe { zenonia3_native_core::z3_native_engine_actor_shadow_frame(&engine, record, shadows.as_ptr(), shadows.len()) };
                println!("{id}\t{record}\t{}\t{}\t{}\t{}\t{}\t{attribute}\t{}\t{flying}\t{shadow}",
                    actor.category, actor.table_id, actor.position.x, actor.position.y, actor.height,
                    zenonia3_native_core::map_navigation::water_attribute(attribute));
            }
            continue;
        }
        let footprint = map.footprint();
        let size = footprint.world_size_px();
        println!(
            "map {id:03}: {}x{} cells, world {}x{} px, layers {}",
            map.width(),
            map.height(),
            size.x,
            size.y,
            map.layer_count()
        );
        println!(
            "  occupied {} traversable {}",
            footprint.occupied_cells().len(),
            footprint.traversable_cells().len()
        );
        let demo = WorldPoint::new(240.0, 160.0);
        println!(
            "  demo spawn (240,160) occupiable with r=12: {:?}",
            footprint.can_occupy(demo, 12.0)
        );
        let rows: Vec<usize> = footprint.traversable_cells().iter().map(|c| c.y).collect();
        if let (Some(min), Some(max)) = (rows.iter().min(), rows.iter().max()) {
            println!(
                "  traversable rows span y={min}..={max} (px {}..{})",
                min * 16,
                max * 16
            );
        }
        let mut per_row = vec![0usize; map.height()];
        for c in footprint.traversable_cells() {
            per_row[c.y] += 1;
        }
        let preview: Vec<String> = per_row
            .iter()
            .enumerate()
            .map(|(y, n)| format!("{y}:{n}"))
            .collect();
        println!("  traversable per row: {}", preview.join(" "));

        let mut in_bounds = 0usize;
        let mut total = 0usize;
        let mut traversable_hits = 0usize;
        for section in map.sections() {
            for record in section
                .records_19()
                .iter()
                .chain(section.records_20().iter())
            {
                let b = record.bytes();
                let x = b[4] as usize;
                let y = b[5] as usize;
                total += 1;
                if x < map.width() && y < map.height() {
                    in_bounds += 1;
                    let cell = zenonia3_native_core::map_navigation::CellCoordinate { x, y };
                    if !footprint.is_occupied(cell) {
                        traversable_hits += 1;
                    }
                }
            }
        }
        println!(
            "  records: {total} total, {in_bounds} with byte4/5 in bounds, {traversable_hits} on traversable cells"
        );

        let mut engine = zenonia3_native_core::engine::NativeEngine::new();
        engine.apply(zenonia3_native_core::engine::EngineCommand::StartNewGame);
        engine.load_map(&bytes, id).unwrap();
        let (sx, sy) = engine.player_position();
        println!(
            "  engine spawn: ({sx}, {sy}) -> cell ({}, {})",
            (sx / 16.0) as usize,
            (sy / 16.0) as usize
        );

        let mut r19_f0 = std::collections::BTreeSet::new();
        let mut r19_f2 = std::collections::BTreeSet::new();
        let mut r20_f0 = std::collections::BTreeSet::new();
        let mut r20_f2 = std::collections::BTreeSet::new();
        for section in map.sections() {
            for record in section.records_19() {
                let b = record.bytes();
                r19_f0.insert(u16::from_le_bytes([b[0], b[1]]));
                r19_f2.insert(u16::from_le_bytes([b[2], b[3]]));
            }
            for record in section.records_20() {
                let b = record.bytes();
                r20_f0.insert(u16::from_le_bytes([b[0], b[1]]));
                r20_f2.insert(u16::from_le_bytes([b[2], b[3]]));
            }
        }
        println!("  r19 u16@0 {r19_f0:?}");
        println!("  r19 u16@2 {r19_f2:?}");
        println!("  r20 u16@0 {r20_f0:?}");
        println!("  r20 u16@2 {r20_f2:?}");

        if let Some(cell) = map.cell(0, 34, 17) {
            println!(
                "  parser cell(34,17) raw {:#06x} tile {} attr {:#04x} occupied {}",
                cell.raw(),
                cell.tile_index(),
                cell.attribute(),
                cell.is_occupied()
            );
        }
        println!(
            "  data_offset {} metadata_count {}",
            map.data_offset(),
            map.metadata_count()
        );
    }
}
