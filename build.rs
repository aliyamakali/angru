use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/angru.manifest");
    println!("cargo:rerun-if-changed=assets/angru.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Look for linked DLLs in System32 only (LOAD_LIBRARY_SEARCH_SYSTEM32).
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        // Only the updater needs these, so do not load them at startup.
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:winhttp.dll");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:bcrypt.dll");
        // Only dialogs need these.
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:comctl32.dll");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:comdlg32.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let manifest_path = manifest_dir.join("assets").join("angru.manifest");

    // Generate a clean crisp multi-tile geometric icon if assets/angru.ico doesn't exist.
    let custom_ico = manifest_dir.join("assets").join("angru.ico");
    let ico_path = if custom_ico.exists() {
        custom_ico
    } else {
        let generated = out_dir.join("angru.ico");
        if let Err(e) = write_default_ico(&generated) {
            println!("cargo:warning=Could not generate default icon: {e}");
            return;
        }
        generated
    };

    let rc_exe = match find_rc_exe() {
        Some(p) => p,
        None => {
            println!("cargo:warning=rc.exe not found; skipping Windows resource embedding");
            return;
        }
    };

    let rc_file = out_dir.join("angru.rc");
    let res_file = out_dir.join("angru.res");

    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    let manifest_escaped = manifest_path.to_string_lossy().replace('\\', "\\\\");

    let rc_content = format!(
        "1 ICON \"{}\"\r\n1 24 \"{}\"\r\n",
        ico_escaped, manifest_escaped
    );
    if fs::write(&rc_file, rc_content).is_err() {
        println!("cargo:warning=Failed to write .rc file");
        return;
    }

    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    match status {
        Ok(s) if s.success() && res_file.exists() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(s) => println!("cargo:warning=rc.exe exited with status {s}"),
        Err(e) => println!("cargo:warning=Failed to run rc.exe: {e}"),
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(output) = Command::new("where.exe").arg("rc.exe").output() {
        if output.status.success() {
            if let Some(first) = String::from_utf8_lossy(&output.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if kits_root.exists() {
        if let Ok(entries) = fs::read_dir(kits_root) {
            let mut versions: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            versions.reverse();
            for v in versions {
                let candidate = v.join("x64").join("rc.exe");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Writes a valid 32-bit ICO containing 48x48 and 32x32 PNG-less BMP icons (2x2 Fluent grid emblem).
fn write_default_ico(path: &Path) -> std::io::Result<()> {
    let sizes: &[u32] = &[32, 48, 64, 96];
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        images.push((sz, render_ico_dib(sz)));
    }

    let count = images.len() as u16;
    let mut buf = Vec::new();
    // ICONDIR
    buf.extend_from_slice(&0u16.to_le_bytes()); // reserved
    buf.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    buf.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (16u32 * images.len() as u32);
    for (sz, data) in &images {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        buf.push(dim); // width
        buf.push(dim); // height
        buf.push(0); // color count
        buf.push(0); // reserved
        buf.extend_from_slice(&1u16.to_le_bytes()); // planes
        buf.extend_from_slice(&32u16.to_le_bytes()); // bit count
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in images {
        buf.extend_from_slice(&data);
    }

    fs::write(path, buf)
}

fn render_ico_dib(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut pixels = vec![0u8; (size * size * 4) as usize]; // BGRA bottom-up

    // Draw rounded dark-slate squircle background with a 2x2 glowing grid of Fluent tiles.
    let pad = s * 0.01;
    let radius = s * 0.18;
    let inner_pad = s * 0.12;
    let gap = s * 0.07;
    let tile_w = (s - 2.0 * inner_pad - gap) / 2.0;
    let tile_r = s * 0.07;

    let tiles = [
        (inner_pad, inner_pad, [255u8, 205, 96, 255]),               // top-left: #60CDFF (BGRA)
        (inner_pad + tile_w + gap, inner_pad, [235u8, 175, 50, 255]), // top-right: brighter blue
        (inner_pad, inner_pad + tile_w + gap, [220u8, 150, 40, 255]), // bottom-left: mid blue
        (inner_pad + tile_w + gap, inner_pad + tile_w + gap, [195u8, 225, 110, 255]), // bottom-right: mint accent
    ];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let bg_d = rounded_rect_sdf(fx, fy, pad, pad, s - pad, s - pad, radius);
            if bg_d > 0.7 {
                continue;
            }
            let bg_a = ((0.7 - bg_d).clamp(0.0, 1.0) * 255.0) as u8;
            // Subtle vertical gradient
            let t = (fy / s).clamp(0.0, 1.0);
            let mut b = (56.0 - t * 18.0) as u8;
            let mut g = (42.0 - t * 14.0) as u8;
            let mut r = (34.0 - t * 10.0) as u8;
            let mut a = bg_a;

            // Subtle inner highlight border
            if bg_d > -1.2 {
                b = b.saturating_add(45);
                g = g.saturating_add(35);
                r = r.saturating_add(28);
            }

            // Composite 4 tiles
            for &(tx, ty, col) in &tiles {
                let td = rounded_rect_sdf(fx, fy, tx, ty, tx + tile_w, ty + tile_w, tile_r);
                if td < 0.7 {
                    let ta = (0.7 - td).clamp(0.0, 1.0);
                    let inv = 1.0 - ta;
                    b = (col[0] as f32 * ta + b as f32 * inv) as u8;
                    g = (col[1] as f32 * ta + g as f32 * inv) as u8;
                    r = (col[2] as f32 * ta + r as f32 * inv) as u8;
                    a = a.max((ta * 255.0) as u8);
                }
            }

            // DIB rows are bottom-up
            let row = (size - 1 - y) as usize;
            let idx = (row * size as usize + x as usize) * 4;
            pixels[idx] = b;
            pixels[idx + 1] = g;
            pixels[idx + 2] = r;
            pixels[idx + 3] = a;
        }
    }

    let mask_stride = ((size + 31) / 32) * 4;
    let mask = vec![0u8; (mask_stride * size) as usize];

    let mut out = Vec::with_capacity(40 + pixels.len() + mask.len());
    // BITMAPINFOHEADER
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (color + mask)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&((pixels.len() + mask.len()) as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    out.extend_from_slice(&pixels);
    out.extend_from_slice(&mask);
    out
}

fn rounded_rect_sdf(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hw = (x1 - x0) * 0.5 - r;
    let hh = (y1 - y0) * 0.5 - r;
    let dx = (px - cx).abs() - hw;
    let dy = (py - cy).abs() - hh;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) - r
}
