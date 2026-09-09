use std::fs;
use std::path::{Path, PathBuf};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let app = app_dir();
    let mut args = std::env::args().skip(1);
    let id: u16 = args.next().and_then(|v| v.parse().ok()).unwrap_or(53);
    let frames: Vec<u32> = args.next().map_or_else(
        || vec![0, 5, 12],
        |v| v.split(',').filter_map(|f| f.parse().ok()).collect(),
    );

    let bytes = fs::read(app.join(format!("obj/{id:03}.pzx"))).unwrap();
    for frame in frames {
        let mut w = 0u32;
        let mut h = 0u32;
        let ok = unsafe {
            zenonia3_native_core::z3_native_pzx_frame_info(
                bytes.as_ptr(),
                bytes.len(),
                frame,
                &mut w,
                &mut h,
            )
        };
        let len = unsafe {
            zenonia3_native_core::z3_native_pzx_frame_rgba(
                bytes.as_ptr(),
                bytes.len(),
                frame,
                std::ptr::null_mut(),
                0,
            )
        };
        let mut rgba = vec![0u8; len];
        unsafe {
            zenonia3_native_core::z3_native_pzx_frame_rgba(
                bytes.as_ptr(),
                bytes.len(),
                frame,
                rgba.as_mut_ptr(),
                rgba.len(),
            )
        };
        let opaque = rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
        let transparent = rgba.chunks_exact(4).filter(|p| p[3] == 0).count();
        let total = rgba.len() / 4;
        let mut colors: std::collections::BTreeMap<[u8; 4], usize> = Default::default();
        for pixel in rgba.chunks_exact(4) {
            *colors
                .entry([pixel[0], pixel[1], pixel[2], pixel[3]])
                .or_default() += 1;
        }
        let mut top: Vec<([u8; 4], usize)> = colors.into_iter().collect();
        top.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let top_summary: Vec<String> = top
            .iter()
            .take(5)
            .map(|(c, n)| format!("#{:02X}{:02X}{:02X}{:02X}x{}", c[0], c[1], c[2], c[3], n))
            .collect();
        println!(
            "obj {id:03} frame {frame}: info_ok={ok} {w}x{h} pixels={total} opaque={opaque} transparent={transparent} top={}",
            top_summary.join(" ")
        );
    }
}
