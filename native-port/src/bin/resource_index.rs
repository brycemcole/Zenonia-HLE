use std::env;
use std::fs;
use std::path::Path;
use zenonia3_native_core::{
    render_map_rgba, GstTable, GxlTable, MapLayout, PzxResource, ResourceArchive, ResourceKind,
    Zt1Table,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args()
        .nth(1)
        .unwrap_or_else(|| "ios-launcher/Zenonia3.z3pkg".to_owned());
    let bytes = fs::read(&path)?;
    let archive = ResourceArchive::open(&bytes)?;
    let entries = archive.index().entries();
    let pngs = entries
        .iter()
        .filter(|entry| entry.kind == ResourceKind::Png)
        .count();
    let tables = entries
        .iter()
        .filter(|entry| entry.kind == ResourceKind::Zt1)
        .count();
    let scenes = entries
        .iter()
        .filter(|entry| entry.kind == ResourceKind::Pzx)
        .count();
    let audio = entries
        .iter()
        .filter(|entry| entry.kind == ResourceKind::Mp3)
        .count();
    println!(
        "package={} bytes={} files={}",
        path,
        bytes.len(),
        entries.len()
    );
    println!("png={} zt1={} pzx={} mp3={}", pngs, tables, scenes, audio);

    for table_path in [
        "Payload/zenonia3.app/data/XlsTitle.zt1",
        "Payload/zenonia3.app/data/XlsMap.zt1",
        "Payload/zenonia3.app/data/XlsQUEST.zt1",
    ] {
        let data = archive.read(table_path)?;
        let table = Zt1Table::parse(&data)?;
        let records = GxlTable::parse(table.bytes())?;
        println!(
            "table={} stored={} expanded={} record_size={} records={} columns={}",
            Path::new(table_path).file_name().unwrap().to_string_lossy(),
            table.stored_size(),
            table.expanded_size(),
            records.record_size(),
            records.record_count(),
            records.column_count()
        );
    }

    let strings = archive.read("Payload/zenonia3.app/data/StrCODE.zt1")?;
    let strings = Zt1Table::parse(&strings)?;
    let strings = GstTable::parse(strings.bytes())?;
    println!(
        "strings={} data_offset={}",
        strings.count(),
        strings.data_offset()
    );
    for index in 0..3 {
        let value = String::from_utf8_lossy(strings.entry(index).unwrap_or_default());
        println!("string[{index}]={value}");
    }

    for scene_path in [
        "Payload/zenonia3.app/map/001.pzx",
        "Payload/zenonia3.app/map/070.pzx",
    ] {
        let scene = PzxResource::parse(&archive.read(scene_path)?)?;
        let frame = scene.frame(0).ok_or("PZX has no frames")?;
        println!(
            "scene={} frames={} palette={} first_frame={}x{}",
            Path::new(scene_path).file_name().unwrap().to_string_lossy(),
            scene.frame_count(),
            scene.palette().len(),
            frame.width(),
            frame.height()
        );
    }

    let map_tiles = PzxResource::parse(&archive.read("Payload/zenonia3.app/map/001.pzx")?)?;
    for index in 0..map_tiles.frame_count().min(8) {
        let frame = map_tiles.frame(index).ok_or("PZX frame disappeared")?;
        let opaque = frame
            .rgba()
            .chunks_exact(4)
            .filter(|pixel| pixel[3] != 0)
            .count();
        println!(
            "map_tile[{index}]={}x{} opaque={opaque} first_rgba={:?}",
            frame.width(),
            frame.height(),
            &frame.rgba()[..frame.rgba().len().min(16)]
        );
    }
    let map_table = Zt1Table::parse(&archive.read("Payload/zenonia3.app/map/001.zt1")?)?;
    let map = MapLayout::parse(map_table.bytes())?;
    for (layer, values) in map.layers().iter().enumerate() {
        let nonzero = values.values().iter().filter(|value| **value != 0).count();
        let high_byte_nonzero = values
            .values()
            .iter()
            .filter(|value| (**value >> 8) != 0)
            .count();
        println!(
            "map_layer={} nonzero={} high_byte_nonzero={high_byte_nonzero}",
            layer + 1,
            nonzero,
        );
    }
    let rendered = render_map_rgba(&map, &map_tiles)?;
    if let Some(out_path) = std::env::args_os().nth(2) {
        let out_path = std::path::PathBuf::from(out_path);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&out_path, &rendered)?;
        println!("render_png_bytes={}", rendered.len());
    }
    println!(
        "map=001 dimensions={}x{} layers={} rgba_bytes={}",
        map.width(),
        map.height(),
        map.layer_count(),
        rendered.len()
    );
    Ok(())
}
