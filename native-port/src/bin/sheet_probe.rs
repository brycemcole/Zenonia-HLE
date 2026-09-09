use std::fs;
use std::path::{Path, PathBuf};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let app = app_dir();
    let targets: Vec<String> = if std::env::args().len() > 1 {
        std::env::args().skip(1).collect()
    } else {
        vec!["com/MainUI".into(), "com/GameUI".into()]
    };
    for target in targets {
        let path = app.join(format!("{target}.pzx"));
        let Ok(bytes) = fs::read(&path) else {
            println!("{target}: missing");
            continue;
        };
        let count =
            unsafe { zenonia3_native_core::z3_native_pzx_frame_count(bytes.as_ptr(), bytes.len()) };
        println!("{target}: {count} frames");
        for frame in 0..count {
            let mut w = 0u32;
            let mut h = 0u32;
            unsafe {
                zenonia3_native_core::z3_native_pzx_frame_info(
                    bytes.as_ptr(),
                    bytes.len(),
                    frame,
                    &mut w,
                    &mut h,
                )
            };
            println!("  {frame}: {w}x{h}");
        }
        let layout = unsafe {
            zenonia3_native_core::z3_native_pzx_layout_create(bytes.as_ptr(), bytes.len())
        };
        if let Some(layout_ref) = unsafe { layout.as_ref() } {
            println!("  PZF: {} frames", layout_ref.frame_count());
            for index in 0..layout_ref.frame_count() {
                let frame = layout_ref.frame(index).unwrap();
                println!("  PZF {index}: depth {}", frame.depth());
                let piece_bytes: usize = frame.pieces().iter().map(|piece| {
                    7 + piece.effects.iter().map(|effect| {
                        1 + effect.payload.map_or(0, |_| 4)
                    }).sum::<usize>()
                }).sum();
                println!("    metadata {:02x?}", &frame.bytes()[..frame.bytes().len() - piece_bytes]);
                for piece in frame.pieces() {
                    println!("    image {} at {},{} effects {:?}",
                        piece.image_index, piece.dx, piece.dy, piece.effects);
                }
            }
        } else {
            eprintln!("{target}: invalid PZF layout");
        }
        unsafe { zenonia3_native_core::z3_native_pzf_destroy(layout) };
    }
}
