use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use zenonia3_native_core::animation_player as ap;
use zenonia3_native_core::{PzdFrame, PzdResource};

const CANVAS: i32 = 480;
const ANCHOR_X: i32 = 240;
const ANCHOR_Y: i32 = 260;
const STRIP_SCALE: usize = 2;
const STRIP_GAP: usize = 8;

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

struct PartImages {
    banks: Vec<PzdResource>,
    base_indices: Vec<usize>,
}

impl PartImages {
    fn load(dir: &Path) -> Option<Self> {
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .ok()?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().map_or(false, |ext| ext == "pzd"))
            .collect();
        files.sort();
        let mut banks = Vec::new();
        let mut base_indices = Vec::new();
        let mut base = 0usize;
        for file in files {
            let bytes = fs::read(&file).ok()?;
            let resource = PzdResource::parse(&bytes)
                .map_err(|error| {
                    eprintln!("warn: {} parse: {error}", file.display());
                    error
                })
                .ok()?;
            base_indices.push(base);
            base += resource.frame_count();
            banks.push(resource);
        }
        if banks.is_empty() { None } else { Some(Self { banks, base_indices }) }
    }

    fn frame(&self, index: usize) -> Option<&PzdFrame> {
        let last = self.banks.len().checked_sub(1)?;
        for reverse in (0..=last).rev() {
            if index >= self.base_indices[reverse] {
                return self.banks[reverse].frame(index - self.base_indices[reverse]);
            }
        }
        None
    }
}

struct RenderReport {
    canvas_rgba: Vec<u8>,
    bounds: Option<(i32, i32, i32, i32)>,
    visible_layers: Vec<(&'static str, usize)>,
    pieces_drawn: usize,
    skipped: Vec<String>,
    frame: usize,
    frame_count: usize,
    image_index: u16,
}

fn render_class(pc: &Path, class: usize) -> Option<RenderReport> {
    let pza_bytes = fs::read(pc.join(format!("{class:03}.pza"))).ok()?;
    let mut player = ap::CostumePlayer::new(ap::PzaResource::parse(&pza_bytes).ok()?);
    let part_defs: [(&'static str, ap::CostumeLayer); 5] = [
        ("head", ap::CostumeLayer::Head),
        ("armor", ap::CostumeLayer::Armor),
        ("weapon", ap::CostumeLayer::Weapon),
        ("side_hand", ap::CostumeLayer::SideHand),
        ("effect", ap::CostumeLayer::Effect),
    ];
    for (name, layer) in part_defs {
        let path = pc.join(format!("{name}/{class:03}.pzf"));
        let resource = fs::read(&path).ok().and_then(|bytes| {
            ap::PzfResource::parse(&bytes)
                .map_err(|error| eprintln!("warn: {} parse: {error}", path.display()))
                .ok()
        });
        player.set_part(layer, resource);
    }
    if !player.select_action_row(2) {
        eprintln!("class {class:03}: action row 2 missing");
        return None;
    }
    let snapshot = player.snapshot()?;
    let depths = [
        snapshot.layer(ap::CostumeLayer::Head).depth,
        snapshot.layer(ap::CostumeLayer::Armor).depth,
        snapshot.layer(ap::CostumeLayer::Weapon).depth,
        snapshot.layer(ap::CostumeLayer::SideHand).depth,
        snapshot.layer(ap::CostumeLayer::Effect).depth,
    ];
    let order = ap::player_layer_order(depths[0], depths[2], depths[3]);

    let mut canvas = ap::Rgb565Canvas::new(CANVAS as usize, CANVAS as usize).unwrap();
    canvas.clear(0xffff);
    let mut images: [Option<PartImages>; 5] = [None, None, None, None, None];
    for (name, layer) in part_defs {
        images[layer.index()] = PartImages::load(&pc.join(format!("{name}/{class}")));
    }

    let mut report = RenderReport {
        canvas_rgba: Vec::new(),
        bounds: None,
        visible_layers: Vec::new(),
        pieces_drawn: 0,
        skipped: Vec::new(),
        frame: snapshot.frame,
        frame_count: snapshot.frame_count,
        image_index: snapshot.image_index,
    };
    let mut union = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for layer_index in order {
        let layer_index = usize::from(layer_index);
        let Some(layer) = ap::CostumeLayer::from_index(layer_index) else { continue };
        let layer_frame = snapshot.layer(layer);
        if !layer_frame.visible {
            continue;
        }
        let name = part_defs[layer_index].0;
        let Some(part) = player.part(layer) else { continue };
        let Some(frame) = part.frame(usize::from(layer_frame.pzf_frame)) else {
            report.skipped.push(format!("{name}: frame {} missing", layer_frame.pzf_frame));
            continue;
        };
        report.visible_layers.push((name, frame.pieces().len()));
        let Some(bank) = images[layer_index].as_ref() else {
            report.skipped.push(format!("{name}: no pzd banks"));
            continue;
        };
        for (piece_index, piece) in frame.pieces().iter().enumerate() {
            let mut flip_x = false;
            let mut flip_y = false;
            let mut mode: u8 = 0;
            let mut payload: u32 = 0;
            let mut raster_count = 0usize;
            let mut supported = true;
            let mut reason = String::new();
            for effect in &piece.effects {
                match effect.opcode {
                    3 => flip_x = !flip_x,
                    4 => flip_y = !flip_y,
                    101..=116 | 127 => {
                        raster_count += 1;
                        if raster_count > 1 {
                            supported = false;
                            reason = "multiple raster effects".to_string();
                            continue;
                        }
                        const MODES: [u8; 16] = [1, 1, 2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 19, 19, 19, 19];
                        mode = if effect.opcode == 127 { 4 } else { MODES[(effect.opcode - 101) as usize] };
                        payload = if (113..=116).contains(&effect.opcode) {
                            u32::from(effect.opcode - 113)
                        } else {
                            effect.payload.map(u32::from_le_bytes).unwrap_or(0)
                        };
                    }
                    117..=126 => {}
                    other => {
                        supported = false;
                        reason = format!("unsupported opcode {other}");
                    }
                }
            }
            let frame_rect = bank.frame(piece.image_index as usize);
            if let Some(image) = frame_rect {
                let (x0, y0) = (ANCHOR_X + i32::from(piece.dx), ANCHOR_Y + i32::from(piece.dy));
                union.0 = union.0.min(x0);
                union.1 = union.1.min(y0);
                union.2 = union.2.max(x0 + i32::from(image.width()));
                union.3 = union.3.max(y0 + i32::from(image.height()));
            }
            if !supported {
                report.skipped.push(format!(
                    "{name}[{piece_index}] img={}: {reason}",
                    piece.image_index
                ));
                continue;
            }
            let Some(image) = frame_rect else {
                report.skipped.push(format!(
                    "{name}[{piece_index}]: image index {} out of range",
                    piece.image_index
                ));
                continue;
            };
            let drawn = canvas.blit_rgba(
                image.rgba(),
                usize::from(image.width()),
                usize::from(image.height()),
                ANCHOR_X + i32::from(piece.dx),
                ANCHOR_Y + i32::from(piece.dy),
                mode,
                payload,
                flip_x,
                flip_y,
            );
            if drawn {
                report.pieces_drawn += 1;
            } else {
                report.skipped.push(format!(
                    "{name}[{piece_index}] img={}: blit rejected (mode {mode} payload {payload})",
                    piece.image_index
                ));
            }
        }
    }
    report.bounds = (union.0 <= union.2).then_some(union);
    report.canvas_rgba = canvas.rgba();
    Some(report)
}

fn crop_rgba(source: &[u8], rect: (i32, i32, i32, i32)) -> Vec<u8> {
    let (x0, y0, x1, y1) = rect;
    let width = (x1 - x0) as usize;
    let height = (y1 - y0) as usize;
    let mut out = vec![255u8; width * height * 4];
    for row in 0..height {
        let source_row = (y0 as usize + row) * CANVAS as usize + x0 as usize;
        let destination_row = row * width;
        out[destination_row * 4..(destination_row + width) * 4]
            .copy_from_slice(&source[source_row * 4..(source_row + width) * 4]);
    }
    out
}

fn scale_rgba(source: &[u8], width: usize, height: usize, factor: usize) -> (Vec<u8>, usize, usize) {
    let out_width = width * factor;
    let out_height = height * factor;
    let mut out = Vec::with_capacity(out_width * out_height * 4);
    for row in 0..out_height {
        let source_row = &source[(row / factor) * width * 4..(row / factor + 1) * width * 4];
        for column in 0..out_width {
            let pixel = &source_row[(column / factor) * 4..(column / factor) * 4 + 4];
            out.extend_from_slice(pixel);
        }
    }
    (out, out_width, out_height)
}

fn write_bmp(path: &Path, rgba: &[u8], width: usize, height: usize) -> std::io::Result<()> {
    let row_pad = (4 - (width * 3) % 4) % 4;
    let row_size = width * 3 + row_pad;
    let data_size = row_size * height;
    let mut out = Vec::with_capacity(54 + data_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + data_size) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for row in (0..height).rev() {
        for column in 0..width {
            let pixel = &rgba[(row * width + column) * 4..(row * width + column) * 4 + 4];
            out.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        out.resize(out.len() + row_pad, 0);
    }
    fs::write(path, out)
}

fn bmp_to_png(bmp: &Path, png: &Path) -> bool {
    let status = Command::new("sips")
        .args(["-s", "format", "png"])
        .arg(bmp)
        .arg("--out")
        .arg(png)
        .status();
    let ok = status.map(|status| status.success()).unwrap_or(false) && png.is_file();
    if ok {
        let _ = fs::remove_file(bmp);
    }
    ok
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("build/costume-preview"));
    if let Err(error) = fs::create_dir_all(&out_dir) {
        eprintln!("cannot create {}: {error}", out_dir.display());
        std::process::exit(1);
    }
    let pc = app_dir().join("pc");
    let mut crops: Vec<(usize, (i32, i32, i32, i32))> = Vec::new();
    let mut reports = Vec::new();
    for class in 0..4usize {
        let Some(report) = render_class(&pc, class) else {
            eprintln!("class {class:03}: render failed");
            continue;
        };
        if let Some(bounds) = report.bounds {
            crops.push((class, bounds));
        } else {
            eprintln!("class {class:03}: nothing rendered");
        }
        reports.push((class, report));
    }
    if reports.is_empty() {
        eprintln!("no classes rendered");
        std::process::exit(1);
    }
    let mut crop = (CANVAS, CANVAS, 0, 0);
    for (_, bounds) in &crops {
        crop.0 = crop.0.min(bounds.0);
        crop.1 = crop.1.min(bounds.1);
        crop.2 = crop.2.max(bounds.2);
        crop.3 = crop.3.max(bounds.3);
    }
    crop.0 = (crop.0 - 2).max(0);
    crop.1 = (crop.1 - 2).max(0);
    crop.2 = (crop.2 + 2).min(CANVAS);
    crop.3 = (crop.3 + 2).min(CANVAS);
    let crop_width = (crop.2 - crop.0) as usize;
    let crop_height = (crop.3 - crop.1) as usize;

    for (class, report) in &reports {
        let cropped = crop_rgba(&report.canvas_rgba, crop);
        let bmp = out_dir.join(format!("class{class:03}.bmp"));
        if let Err(error) = write_bmp(&bmp, &cropped, crop_width, crop_height) {
            eprintln!("class {class:03}: bmp write failed: {error}");
            continue;
        }
        let png = out_dir.join(format!("class{class:03}.png"));
        if !bmp_to_png(&bmp, &png) {
            eprintln!("class {class:03}: sips conversion failed, bmp kept at {}", bmp.display());
        }
        let mut distinct = std::collections::HashSet::new();
        for pixel in cropped.chunks_exact(4) {
            distinct.insert([pixel[0], pixel[1], pixel[2]]);
        }
        println!(
            "class {class:03}: action_row=2 frame={}/{} image_index={} layers={:?} pieces_drawn={} distinct_colors={} skipped={}",
            report.frame,
            report.frame_count,
            report.image_index,
            report.visible_layers,
            report.pieces_drawn,
            distinct.len(),
            if report.skipped.is_empty() { "none".to_string() } else { report.skipped.join("; ") }
        );
    }

    let strip_width = reports.len() * crop_width * STRIP_SCALE + (reports.len() - 1) * STRIP_GAP;
    let strip_height = crop_height * STRIP_SCALE;
    let mut strip = vec![255u8; strip_width * strip_height * 4];
    let mut offset_x = 0usize;
    for (class, report) in &reports {
        let cropped = crop_rgba(&report.canvas_rgba, crop);
        let (scaled, width, height) = scale_rgba(&cropped, crop_width, crop_height, STRIP_SCALE);
        for row in 0..height {
            let destination_start = (row * strip_width + offset_x) * 4;
            strip[destination_start..destination_start + width * 4]
                .copy_from_slice(&scaled[row * width * 4..(row + 1) * width * 4]);
        }
        offset_x += width + STRIP_GAP;
        let _ = class;
    }
    let strip_bmp = out_dir.join("all-classes.bmp");
    if let Err(error) = write_bmp(&strip_bmp, &strip, strip_width, strip_height) {
        eprintln!("strip write failed: {error}");
    } else {
        let strip_png = out_dir.join("all-classes.png");
        if !bmp_to_png(&strip_bmp, &strip_png) {
            eprintln!("strip sips conversion failed, bmp kept at {}", strip_bmp.display());
        }
    }
}
