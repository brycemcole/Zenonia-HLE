use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::map_navigation::MapNavigationMap;
use zenonia3_native_core::script::{opcode_spec, ScriptProgram};

fn app_dir() -> PathBuf {
    env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../build/evidence/guest-package/Payload/zenonia3.app")
    })
}

fn main() {
    let app = app_dir();
    let mut attribute_histogram: std::collections::BTreeMap<u8, usize> = Default::default();
    let mut portal_cells = Vec::new();
    let mut map_ids = Vec::new();
    let mut map_paths = fs::read_dir(app.join("map"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|v| v.to_str()) == Some("zt1"))
        .collect::<Vec<_>>();
    map_paths.sort();
    for path in &map_paths {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let Ok(id) = name.parse::<u16>() else {
            continue;
        };
        map_ids.push(id);
        let bytes = fs::read(path).unwrap();
        let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
        for layer in 0..map.layer_count() {
            for y in 0..map.height() {
                for x in 0..map.width() {
                    let Some(cell) = map.cell(layer, x, y) else {
                        continue;
                    };
                    *attribute_histogram.entry(cell.attribute()).or_default() += 1;
                    if (cell.attribute() & 0x20) != 0 {
                        portal_cells.push((id, layer, x, y, cell.raw()));
                    }
                }
            }
        }
    }
    println!("maps parsed: {}", map_ids.len());
    println!("0x20-attribute cells: {}", portal_cells.len());
    let mut per_map: std::collections::BTreeMap<u16, usize> = Default::default();
    for (id, _, _, _, _) in &portal_cells {
        *per_map.entry(*id).or_default() += 1;
    }
    let mut maps_with = per_map.len();
    println!("maps containing 0x20 cells: {maps_with}");
    let sample: Vec<_> = per_map.iter().take(15).collect();
    println!("sample per-map counts: {sample:?}");
    println!("top attribute values:");
    let mut hist: Vec<_> = attribute_histogram.iter().collect();
    hist.sort_by_key(|(_, c)| std::cmp::Reverse(**c));
    for (attr, count) in hist.iter().take(20) {
        println!("  attr 0x{attr:02X}: {count}");
    }
    println!("sample portal cells:");
    for (id, layer, x, y, raw) in portal_cells.iter().take(20) {
        println!("  map {id:03} layer {layer} ({x},{y}) raw 0x{raw:04X}");
    }

    let mut script_files = 0usize;
    let mut scripts_with_moves = 0usize;
    let mut move_samples = Vec::new();
    let mut first_instr_histogram: std::collections::BTreeMap<u32, usize> = Default::default();
    let script_dir = app.join("script/map");
    let mut script_paths = fs::read_dir(&script_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|v| v.to_str()) == Some("zt1"))
        .collect::<Vec<_>>();
    script_paths.sort();
    for path in &script_paths {
        let bytes = fs::read(path).unwrap();
        let program = ScriptProgram::parse_zt1(&bytes).unwrap();
        script_files += 1;
        if let Some(first) = program.instructions().first() {
            *first_instr_histogram.entry(first.opcode()).or_default() += 1;
        }
        let mut file_moves = Vec::new();
        for inst in program.instructions() {
            if matches!(
                opcode_spec(inst.opcode()).map(|s| s.semantic),
                Some(zenonia3_native_core::script::OpcodeSemantic::Move)
            ) {
                file_moves.push(inst);
            }
        }
        if !file_moves.is_empty() {
            scripts_with_moves += 1;
        }
        if move_samples.len() < 8 {
            for inst in file_moves.iter().take(2) {
                let args: Vec<String> = inst
                    .args()
                    .iter()
                    .map(|a| format!("{}:0x{:X}", a.kind(), a.raw()))
                    .collect();
                move_samples.push(format!(
                    "{} op{} [{}]",
                    path.file_name().unwrap().to_str().unwrap(),
                    inst.opcode(),
                    args.join(", ")
                ));
            }
        }
    }
    println!("script/map files: {script_files}, with Move opcodes: {scripts_with_moves}");
    println!("first-instruction opcode histogram: {first_instr_histogram:?}");
    let mut by_map: std::collections::BTreeMap<u16, Vec<u16>> = Default::default();
    for path in &script_paths {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let parts: Vec<&str> = stem.split('_').collect();
        if parts.len() == 2 {
            if let (Ok(map), Ok(event)) = (parts[0].parse::<u16>(), parts[1].parse::<u16>()) {
                by_map.entry(map).or_default().push(event);
            }
        }
    }
    let sample: Vec<_> = by_map
        .iter()
        .take(12)
        .map(|(m, evs)| format!("{m:03}->{} events", evs.len()))
        .collect();
    println!("  map->events: {}", sample.join(", "));

    let mut overlap = 0usize;
    let mut overlap_samples = Vec::new();
    let mut portal_maps: std::collections::BTreeSet<u16> = Default::default();
    for (id, _, _, _, _) in &portal_cells {
        portal_maps.insert(*id);
    }
    for id in portal_maps {
        let has_script = by_map.contains_key(&id);
        if has_script {
            overlap += 1;
            if overlap_samples.len() < 12 {
                overlap_samples.push(id);
            }
        }
    }
    println!("maps with 0x20 cells AND a map script: {overlap}");
    println!("  samples: {overlap_samples:?}");
    for sample in &move_samples {
        println!("  {sample}");
    }
}
