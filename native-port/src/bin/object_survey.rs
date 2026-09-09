use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::map_navigation::MapNavigationMap;

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let app = app_dir();

    let mut sprite_ids = BTreeSet::new();
    for entry in fs::read_dir(app.join("obj")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|v| v.to_str()) != Some("pzx") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|v| v.to_str()) {
            if let Ok(id) = stem.parse::<u16>() {
                sprite_ids.insert(id);
            }
        }
    }
    println!("obj sprites: {}", sprite_ids.len());

    let mut map_paths: Vec<PathBuf> = fs::read_dir(app.join("map"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|v| v.to_str()) == Some("zt1"))
        .collect();
    map_paths.sort();

    let mut r19_total = 0usize;
    let mut r19_sprite_hit = 0usize;
    let mut r19_in_bounds = 0usize;
    let mut r20_total = 0usize;
    let mut r20_sprite_hit = 0usize;
    let mut r20_in_bounds = 0usize;
    let mut maps = 0usize;
    let mut r19_ids: BTreeMap<u16, usize> = BTreeMap::new();
    let mut r20_ids: BTreeMap<u16, usize> = BTreeMap::new();

    for path in &map_paths {
        let Some(id) = path
            .file_stem()
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse::<u16>().ok())
        else {
            continue;
        };
        let bytes = fs::read(path).unwrap();
        let Ok(map) = MapNavigationMap::parse_zt1(&bytes) else {
            continue;
        };
        let map = map.with_map_id(id);
        maps += 1;
        for section in map.sections() {
            for record in section.records_19() {
                let b = record.bytes();
                let sprite = u16::from_le_bytes([b[0], b[1]]);
                let x = b[4] as usize;
                let y = b[5] as usize;
                r19_total += 1;
                *r19_ids.entry(sprite).or_default() += 1;
                if sprite_ids.contains(&sprite) {
                    r19_sprite_hit += 1;
                }
                if x < map.width() && y < map.height() {
                    r19_in_bounds += 1;
                }
            }
            for record in section.records_20() {
                let b = record.bytes();
                let sprite = u16::from_le_bytes([b[0], b[1]]);
                let x = b[4] as usize;
                let y = b[5] as usize;
                r20_total += 1;
                *r20_ids.entry(sprite).or_default() += 1;
                if sprite_ids.contains(&sprite) {
                    r20_sprite_hit += 1;
                }
                if x < map.width() && y < map.height() {
                    r20_in_bounds += 1;
                }
            }
        }
    }

    println!("maps: {maps}");
    println!(
        "r19: {r19_total} records, {r19_sprite_hit} resolve to obj sprite ({:.1}%), {r19_in_bounds} in bounds ({:.1}%)",
        100.0 * r19_sprite_hit as f64 / r19_total.max(1) as f64,
        100.0 * r19_in_bounds as f64 / r19_total.max(1) as f64
    );
    println!(
        "r20: {r20_total} records, {r20_sprite_hit} resolve to obj sprite ({:.1}%), {r20_in_bounds} in bounds ({:.1}%)",
        100.0 * r20_sprite_hit as f64 / r20_total.max(1) as f64,
        100.0 * r20_in_bounds as f64 / r20_total.max(1) as f64
    );
    let r19_max = r19_ids.keys().max().copied().unwrap_or(0);
    let r20_max = r20_ids.keys().max().copied().unwrap_or(0);
    println!("r19 distinct ids {} max {r19_max}", r19_ids.len());
    println!("r20 distinct ids {} max {r20_max}", r20_ids.len());

    let npc_bytes = fs::read(app.join("data/XlsNPC.zt1")).unwrap();
    let npc = zenonia3_native_core::tables::XlsNPC::parse(&npc_bytes).unwrap();
    println!("XlsNPC rows: {}", npc.record_count());
    let char_bytes = fs::read(app.join("data/XlsChar.zt1")).unwrap();
    let chars = zenonia3_native_core::tables::XlsChar::parse(&char_bytes).unwrap();
    println!("XlsChar rows: {}", chars.record_count());

    let r20_in_npc = r20_ids
        .keys()
        .filter(|id| (**id as usize) < npc.record_count())
        .count();
    let r20_in_char = r20_ids
        .keys()
        .filter(|id| (**id as usize) < chars.record_count())
        .count();
    println!(
        "r20 ids within XlsNPC range: {r20_in_npc}/{} , within XlsChar range: {r20_in_char}/{}",
        r20_ids.len(),
        r20_ids.len()
    );

    let mut sample: Vec<(u16, usize)> = r20_ids.iter().map(|(k, v)| (*k, *v)).collect();
    sample.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("r20 most common ids: {:?}", &sample[..sample.len().min(12)]);

    if std::env::args().nth(1).as_deref() == Some("--dump-map") {
        let map_id: u16 = std::env::args()
            .nth(2)
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        let path = app.join(format!("map/{map_id:03}.zt1"));
        let bytes = fs::read(path).unwrap();
        let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
        for section in map.sections() {
            for record in section.records_19() {
                let b = record.bytes();
                println!(
                    "r19 sprite={} variant={} cell=({},{})",
                    record.sprite_id(),
                    record.variant(),
                    b[4],
                    b[5]
                );
            }
            for record in section.records_20() {
                let b = record.bytes();
                println!(
                    "r20 char={} variant={} cell=({},{})",
                    record.sprite_id(),
                    record.variant(),
                    b[4],
                    b[5]
                );
            }
        }
    }
}
