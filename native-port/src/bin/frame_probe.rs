use std::fs;
use std::path::{Path, PathBuf};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let app = app_dir();
    let ids: Vec<u16> = std::env::args()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();
    let ids = if ids.is_empty() {
        vec![53, 63, 112]
    } else {
        ids
    };

    for id in ids {
        let path = app.join(format!("obj/{id:03}.pzx"));
        let Ok(bytes) = fs::read(&path) else { continue };
        let count =
            unsafe { zenonia3_native_core::z3_native_pzx_frame_count(bytes.as_ptr(), bytes.len()) };
        let mut widths = Vec::new();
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
            widths.push((w, h));
        }
        println!("obj {id:03}: {count} frames {widths:?}");
    }
}
