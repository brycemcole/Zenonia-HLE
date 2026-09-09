use std::fs;
use std::path::{Path, PathBuf};

use zenonia3_native_core::engine::{EngineCommand, NativeEngine};
use zenonia3_native_core::map_navigation::MapNavigationMap;

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let id: u16 = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let bytes = fs::read(app_dir().join(format!("map/{id:03}.zt1"))).unwrap();
    let map = MapNavigationMap::parse_zt1(&bytes).unwrap();
    let footprint = map.footprint();

    let mut engine = NativeEngine::new();
    engine.apply(EngineCommand::StartNewGame);
    engine.load_map(&bytes, id).unwrap();
    let (sx, sy) = engine.player_position();
    let (scx, scy) = ((sx / 16.0) as usize, (sy / 16.0) as usize);

    println!(
        "map {id:03} {}x{} spawn cell ({scx},{scy})",
        map.width(),
        map.height()
    );
    for y in 0..map.height() {
        let mut row = String::new();
        for x in 0..map.width() {
            let cell = zenonia3_native_core::map_navigation::CellCoordinate { x, y };
            let ch = if x == scx && y == scy {
                '@'
            } else if footprint.is_occupied(cell) {
                '#'
            } else {
                '.'
            };
            row.push(ch);
        }
        println!("{y:2} {row}");
    }
}
