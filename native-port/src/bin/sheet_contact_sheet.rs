use std::fs;
use std::path::{Path, PathBuf};

fn app_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../build/evidence/guest-package/Payload/zenonia3.app")
}

fn main() {
    let app = app_dir();
    let target = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "com/MainUI".to_string());
    let max: u32 = std::env::args()
        .nth(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let bytes = fs::read(app.join(format!("{target}.pzx"))).expect("sheet");
    let count =
        unsafe { zenonia3_native_core::z3_native_pzx_frame_count(bytes.as_ptr(), bytes.len()) }
            .min(max);

    let cell = 48u32;
    let cols = 8usize;
    let rows = (count as usize + cols - 1) / cols;
    let mut image = vec![0u8; (cell * cell * cols as u32 * rows as u32 * 4) as usize];
    let stride = (cell as usize) * cols;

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
        if w == 0 || h == 0 || w > cell || h > cell {
            continue;
        }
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
        let col = frame as usize % cols;
        let row = frame as usize / cols;
        let origin_x = col * cell as usize;
        let origin_y = row * cell as usize;
        for y in 0..h as usize {
            for x in 0..w as usize {
                let src = (y * w as usize + x) * 4;
                let dst = ((origin_y + y) * stride + origin_x + x) * 4;
                image[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
            }
        }
    }

    let mut png = Vec::new();
    write_png(&mut png, &image, cell * cols as u32, cell * rows as u32);
    let out = format!(
        "native-port/diagnostics/{}_contact.png",
        target.replace('/', "_")
    );
    fs::write(&out, png).unwrap();
    println!("wrote {out}");
}

fn write_png(out: &mut Vec<u8>, rgba: &[u8], width: u32, height: u32) {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc_data = kind.to_vec();
        crc_data.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
    }
    fn crc32(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for (i, entry) in table.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *entry = c;
        }
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data {
            crc = table[((crc ^ u32::from(*byte)) & 0xFF) as usize] ^ (crc >> 8);
        }
        crc ^ 0xFFFF_FFFF
    }

    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    out.extend_from_slice(SIGNATURE);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(out, b"IHDR", &ihdr);
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for y in 0..height as usize {
        raw.push(0);
        let start = y * width as usize * 4;
        raw.extend_from_slice(&rgba[start..start + width as usize * 4]);
    }
    chunk(out, b"IDAT", &zlib_deflate(&raw));
    chunk(out, b"IEND", &[]);
}

fn zlib_deflate(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut chunks = data.chunks(65535).peekable();
    while let Some(chunk) = chunks.next() {
        let last = chunks.peek().is_none();
        out.push(if last { 1 } else { 0 });
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}
