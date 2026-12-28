use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

use super::{fnv1a_64, BgraImage, IconCache, ICON_CACHE_SIZE};
use crate::model::storage::filter_and_sort_indices;
use crate::model::{DataPaths, GroupData, IconSpec, ShortcutItem, SortMode};

const ICO_SIZES: &[u32] = &[32, 48, 64, 96, 128];

/// Selects up to 4 shortcut items matching what the user sees first:
/// active user tab first (if valid), then remaining user tabs in custom `tab_order`,
/// each ordered with pinned items first and its effective sort mode (per-tab or global default).
pub fn select_top4_icon_items<'a>(
    group: &'a GroupData,
    default_sort: SortMode,
) -> Vec<&'a ShortcutItem> {
    let mut tab_indices: Vec<usize> = group
        .visible_own_tabs()
        .into_iter()
        .filter_map(|id| group.tabs.iter().position(|t| t.id == id))
        .collect();

    let active_user_idx = group
        .active_tab_id
        .as_deref()
        .and_then(|id| group.tabs.iter().position(|t| t.id == id))
        .or_else(|| {
            if group.active_tab_id.is_none() && group.active_tab_index < group.tabs.len() {
                Some(group.active_tab_index)
            } else {
                None
            }
        });
    if let Some(ai) = active_user_idx {
        if let Some(pos) = tab_indices.iter().position(|&i| i == ai) {
            tab_indices.remove(pos);
            tab_indices.insert(0, ai);
        }
    }

    let mut out: Vec<&'a ShortcutItem> = Vec::with_capacity(4);
    for ti in tab_indices {
        if out.len() >= 4 {
            break;
        }
        let tab = &group.tabs[ti];
        let sort = tab.sort_mode.unwrap_or(default_sort);
        for idx in filter_and_sort_indices(&tab.items, "", sort) {
            if out.len() >= 4 {
                break;
            }
            out.push(&tab.items[idx]);
        }
    }
    out
}

fn top4_signature(items: &[&ShortcutItem]) -> u64 {
    let mut key = String::from("sig_v3:");
    for it in items {
        match &it.icon {
            IconSpec::Emoji(em) if !em.trim().is_empty() => {
                key.push_str("em:");
                key.push_str(em.trim());
            }
            _ => {
                if let Some(ck) = it.icon_cache_key() {
                    key.push_str(&ck);
                } else {
                    key.push_str("none");
                }
            }
        }
        key.push('|');
    }
    fnv1a_64(key.as_bytes())
}

/// Rebuilds the group's 2x2 composite `.ico` from the visible sorted top-4 shortcuts.
/// Writes both `data/cache/group_icons/<id>.ico` (stable for in-app UI) and
/// `<id>_<sig>.ico` (versioned path for Windows Explorer/taskbar cache invalidation).
/// Skips rewriting (and `SHChangeNotify`) when the top-4 signature is unchanged unless `force == true`.
/// Returns `Some((versioned_ico_path, rebuilt))`.
pub fn rebuild_group_ico(
    paths: &DataPaths,
    group: &GroupData,
    default_sort: SortMode,
    dynamic_icon: bool,
    icon_cache: &mut IconCache,
    notify_shell: bool,
    force: bool,
) -> Option<(PathBuf, bool)> {
    // Shortcuts in hidden tabs do not show on the taskbar either. Without own tabs the icon is
    // angru's own one.
    let (top4, sig) = if dynamic_icon && !group.visible_own_tabs().is_empty() {
        let items = select_top4_icon_items(group, default_sort);
        let s = top4_signature(&items);
        (items, s)
    } else {
        (Vec::new(), fnv1a_64(b"sig_v3:static"))
    };
    let stable_path = paths.group_icon_file(&group.id);
    let versioned_name = format!("{}_{sig:016x}.ico", group.id);
    let versioned_path = paths.group_icons_dir.join(&versioned_name);
    let sig_path = stable_path.with_extension("sig");

    if !force && stable_path.exists() && versioned_path.exists() {
        if let Ok(existing) = fs::read(&sig_path) {
            if existing == sig.to_le_bytes() {
                return Some((versioned_path, false));
            }
        }
    }

    let mut slots: Vec<BgraImage> = Vec::with_capacity(4);
    for item in top4 {
        let img_opt = match &item.icon {
            IconSpec::Emoji(em) if !em.trim().is_empty() => {
                render_emoji_to_bgra(em.trim(), ICON_CACHE_SIZE)
            }
            IconSpec::CustomFile(p) if !p.is_empty() => {
                if let Some(key) = item.icon_cache_key() {
                    icon_cache.get_or_extract(&key, p, true).cloned()
                } else {
                    None
                }
            }
            _ => {
                if let Some(key) = item.icon_cache_key() {
                    icon_cache.get_or_extract(&key, &item.target, false).cloned()
                } else {
                    None
                }
            }
        };
        if let Some(img) = img_opt {
            slots.push(img);
        }
    }

    write_group_composite_ico(&stable_path, &slots).ok()?;
    if fs::copy(&stable_path, &versioned_path).is_err() {
        let _ = write_group_composite_ico(&versioned_path, &slots);
    }

    // Remove stale versioned icons for this group so zero clutter accumulates.
    let prefix = format!("{}_", group.id);
    if let Ok(entries) = fs::read_dir(&paths.group_icons_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.starts_with(&prefix) && name.ends_with(".ico") && name != versioned_name {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }

    let _ = fs::write(&sig_path, sig.to_le_bytes());
    if notify_shell {
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
    }
    Some((versioned_path, true))
}

/// Renders a single color emoji string into a premultiplied BGRA bitmap via Direct2D + WIC.
pub fn render_emoji_to_bgra(emoji: &str, size: u32) -> Option<BgraImage> {
    if emoji.is_empty() || size == 0 {
        return None;
    }
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wic_bmp = wic
            .CreateBitmap(size, size, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand)
            .ok()?;

        let d2d: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let rt = d2d.CreateWicBitmapRenderTarget(&wic_bmp, &rt_props).ok()?;

        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let font_w: Vec<u16> = "Segoe UI Emoji".encode_utf16().chain(std::iter::once(0)).collect();
        let locale_w: Vec<u16> = "en-US".encode_utf16().chain(std::iter::once(0)).collect();
        let fmt = dwrite
            .CreateTextFormat(
                PCWSTR(font_w.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32 * 0.72,
                PCWSTR(locale_w.as_ptr()),
            )
            .ok()?;
        fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER).ok()?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER).ok()?;

        let brush = rt
            .CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                },
                None,
            )
            .ok()?;

        let wide: Vec<u16> = emoji.encode_utf16().collect();
        let rect = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: size as f32,
            bottom: size as f32,
        };

        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }));
        rt.DrawText(
            &wide,
            &fmt,
            &rect,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        rt.EndDraw(None, None).ok()?;

        let stride = size * 4;
        let mut pixels = vec![0u8; (stride * size) as usize];
        wic_bmp
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;

        Some(BgraImage {
            width: size,
            height: size,
            pixels,
        })
    }
}

/// Writes a crisp multi-size 32-bit `.ico` showing up to 4 icons in a 2x2 grid inside a rounded box.
pub fn write_group_composite_ico(out_ico_path: &Path, slot_images: &[BgraImage]) -> io::Result<()> {
    if let Some(parent) = out_ico_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut entries: Vec<(u32, Vec<u8>)> = Vec::with_capacity(ICO_SIZES.len());
    for &sz in ICO_SIZES {
        entries.push((sz, render_composite_dib(sz, slot_images)));
    }

    let count = entries.len() as u16;
    let mut buf = Vec::new();
    // ICONDIR header
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + 16u32 * entries.len() as u32;
    for (sz, data) in &entries {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        buf.push(dim);
        buf.push(dim);
        buf.push(0);
        buf.push(0);
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in entries {
        buf.extend_from_slice(&data);
    }

    let tmp = out_ico_path.with_extension("ico.tmp");
    fs::write(&tmp, buf)?;
    if let Err(e) = fs::rename(&tmp, out_ico_path) {
        if out_ico_path.exists() {
            let _ = fs::remove_file(out_ico_path);
            fs::rename(&tmp, out_ico_path)?;
        } else {
            return Err(e);
        }
    }
    Ok(())
}

fn render_composite_dib(size: u32, slots: &[BgraImage]) -> Vec<u8> {
    let s = size as f32;
    // Working canvas in premultiplied RGBA floats [0.0, 1.0] (b, g, r, a).
    let mut canvas = vec![[0.0f32; 4]; (size * size) as usize];

    // 1. Draw rounded container box edge-to-edge so the icon matches Windows 11 taskbar icon size.
    let box_pad = 0.0f32;
    let box_r = s * 0.18;
    let border_w = (s / 48.0).max(1.0);

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let d = rounded_rect_sdf(fx, fy, box_pad, box_pad, s - box_pad, s - box_pad, box_r);
            if d > 0.7 {
                continue;
            }
            let cov = (0.7 - d).clamp(0.0, 1.0);
            let t = (fy / s).clamp(0.0, 1.0);
            // Subtle dark slate vertical gradient
            let bg_a = 0.92 * cov;
            let mut r = (36.0 - t * 10.0) / 255.0;
            let mut g = (39.0 - t * 10.0) / 255.0;
            let mut b = (47.0 - t * 10.0) / 255.0;
            let mut a = bg_a;

            // Subtle crisp light border around the container box
            if d > -border_w {
                let b_cov = (1.0 - ((-d) / border_w).clamp(0.0, 1.0)) * cov * 0.30;
                r = r * (1.0 - b_cov) + 1.0 * b_cov;
                g = g * (1.0 - b_cov) + 1.0 * b_cov;
                b = b * (1.0 - b_cov) + 1.0 * b_cov;
                a = (a + b_cov * (1.0 - a)).min(1.0);
            }

            let idx = (y * size + x) as usize;
            canvas[idx] = [b * a, g * a, r * a, a];
        }
    }

    // 2. Render 2x2 inner grid filling the container box generously.
    let inner_pad = (s * 0.05).max(1.5);
    let gap = (s * 0.045).max(1.5);
    let cell = (s - 2.0 * inner_pad - gap) * 0.5;
    let cell_r = cell * 0.16;

    let coords = [
        (inner_pad, inner_pad),
        (inner_pad + cell + gap, inner_pad),
        (inner_pad, inner_pad + cell + gap),
        (inner_pad + cell + gap, inner_pad + cell + gap),
    ];

    if slots.is_empty() {
        // Fallback: 4 sleek Fluent mini-squares
        let fallback_colors: [[f32; 3]; 4] = [
            [1.00, 0.80, 0.38], // BGRA-ish #60CDFF
            [0.92, 0.69, 0.20],
            [0.86, 0.59, 0.16],
            [0.76, 0.88, 0.43],
        ];
        for (i, &(cx, cy)) in coords.iter().enumerate() {
            let [fb, fg, fr] = fallback_colors[i];
            draw_fallback_tile(&mut canvas, size, cx, cy, cell, cell_r, fb, fg, fr);
        }
    } else {
        for (i, img) in slots.iter().take(4).enumerate() {
            let (cx, cy) = coords[i];
            composite_slot_image(&mut canvas, size, cx, cy, cell, cell_r, img);
        }
    }

    // 3. Convert premultiplied float canvas to straight-alpha bottom-up BGRA DIB.
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let dst_row = (size - 1 - y) as usize;
        for x in 0..size {
            let [pb, pg, pr, a] = canvas[(y * size + x) as usize];
            let dst_idx = (dst_row * size as usize + x as usize) * 4;
            if a > 0.001 {
                let inv_a = 1.0 / a;
                pixels[dst_idx] = ((pb * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[dst_idx + 1] = ((pg * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[dst_idx + 2] = ((pr * inv_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[dst_idx + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }

    let mask_stride = ((size + 31) / 32) * 4;
    let mask = vec![0u8; (mask_stride * size) as usize];

    let mut out = Vec::with_capacity(40 + pixels.len() + mask.len());
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (color + mask)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&((pixels.len() + mask.len()) as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&pixels);
    out.extend_from_slice(&mask);
    out
}

fn draw_fallback_tile(
    canvas: &mut [[f32; 4]],
    size: u32,
    x0: f32,
    y0: f32,
    cell: f32,
    radius: f32,
    fb: f32,
    fg: f32,
    fr: f32,
) {
    let x_start = x0.floor().max(0.0) as u32;
    let y_start = y0.floor().max(0.0) as u32;
    let x_end = (x0 + cell).ceil().min(size as f32) as u32;
    let y_end = (y0 + cell).ceil().min(size as f32) as u32;

    for y in y_start..y_end {
        for x in x_start..x_end {
            let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, x0, y0, x0 + cell, y0 + cell, radius);
            if d > 0.7 {
                continue;
            }
            let sa = (0.7 - d).clamp(0.0, 1.0);
            let idx = (y * size + x) as usize;
            let [db, dg, dr, da] = canvas[idx];
            let inv = 1.0 - sa;
            canvas[idx] = [fb * sa + db * inv, fg * sa + dg * inv, fr * sa + dr * inv, sa + da * inv];
        }
    }
}

fn composite_slot_image(
    canvas: &mut [[f32; 4]],
    size: u32,
    x0: f32,
    y0: f32,
    cell: f32,
    radius: f32,
    src: &BgraImage,
) {
    if src.width == 0 || src.height == 0 || cell <= 0.5 {
        return;
    }
    let x_start = x0.floor().max(0.0) as u32;
    let y_start = y0.floor().max(0.0) as u32;
    let x_end = (x0 + cell).ceil().min(size as f32) as u32;
    let y_end = (y0 + cell).ceil().min(size as f32) as u32;

    for y in y_start..y_end {
        for x in x_start..x_end {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let d = rounded_rect_sdf(fx, fy, x0, y0, x0 + cell, y0 + cell, radius);
            if d > 0.7 {
                continue;
            }
            let mask_a = (0.7 - d).clamp(0.0, 1.0);
            let u = ((fx - x0) / cell).clamp(0.0, 1.0);
            let v = ((fy - y0) / cell).clamp(0.0, 1.0);
            let [sb, sg, sr, sa] = sample_bilinear_pbgra(src, u, v);
            let sa_m = sa * mask_a;
            if sa_m <= 0.001 {
                continue;
            }
            let idx = (y * size + x) as usize;
            let [db, dg, dr, da] = canvas[idx];
            let inv = 1.0 - sa_m;
            canvas[idx] = [
                sb * mask_a + db * inv,
                sg * mask_a + dg * inv,
                sr * mask_a + dr * inv,
                sa_m + da * inv,
            ];
        }
    }
}

/// Bilinear sampling of a premultiplied BGRA image normalized to [0.0, 1.0].
fn sample_bilinear_pbgra(img: &BgraImage, u: f32, v: f32) -> [f32; 4] {
    let fw = (img.width - 1) as f32;
    let fh = (img.height - 1) as f32;
    let sx = u * fw;
    let sy = v * fh;
    let x0 = sx.floor() as u32;
    let y0 = sy.floor() as u32;
    let x1 = (x0 + 1).min(img.width - 1);
    let y1 = (y0 + 1).min(img.height - 1);
    let tx = sx - x0 as f32;
    let ty = sy - y0 as f32;

    let p00 = fetch_px(img, x0, y0);
    let p10 = fetch_px(img, x1, y0);
    let p01 = fetch_px(img, x0, y1);
    let p11 = fetch_px(img, x1, y1);

    let mut out = [0.0f32; 4];
    for c in 0..4 {
        let top = p00[c] * (1.0 - tx) + p10[c] * tx;
        let bot = p01[c] * (1.0 - tx) + p11[c] * tx;
        out[c] = top * (1.0 - ty) + bot * ty;
    }
    out
}

fn fetch_px(img: &BgraImage, x: u32, y: u32) -> [f32; 4] {
    let idx = ((y * img.width + x) * 4) as usize;
    [
        img.pixels[idx] as f32 / 255.0,
        img.pixels[idx + 1] as f32 / 255.0,
        img.pixels[idx + 2] as f32 / 255.0,
        img.pixels[idx + 3] as f32 / 255.0,
    ]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::generate_id;

    fn solid_icon(b: u8, g: u8, r: u8, a: u8) -> BgraImage {
        let mut pixels = Vec::with_capacity(8 * 8 * 4);
        for _ in 0..64 {
            pixels.extend_from_slice(&[b, g, r, a]);
        }
        BgraImage {
            width: 8,
            height: 8,
            pixels,
        }
    }

    #[test]
    fn composite_ico_valid_header_and_multi_size() {
        let dir = std::env::temp_dir().join(format!("angru_comp_ico_{}", generate_id()));
        let empty_ico = dir.join("empty.ico");
        write_group_composite_ico(&empty_ico, &[]).expect("write empty composite ico");
        let bytes0 = fs::read(&empty_ico).expect("read empty ico");
        assert!(bytes0.len() > 6 + 16 * 5);
        assert_eq!(u16::from_le_bytes([bytes0[0], bytes0[1]]), 0);
        assert_eq!(u16::from_le_bytes([bytes0[2], bytes0[3]]), 1);
        assert_eq!(u16::from_le_bytes([bytes0[4], bytes0[5]]), 5);

        let slots = vec![
            solid_icon(255, 100, 0, 255),
            solid_icon(0, 220, 80, 255),
            solid_icon(240, 180, 30, 255),
            solid_icon(180, 60, 255, 255),
        ];
        let full_ico = dir.join("full.ico");
        write_group_composite_ico(&full_ico, &slots).expect("write full composite ico");
        let bytes4 = fs::read(&full_ico).expect("read full ico");
        assert_eq!(bytes4.len(), bytes0.len()); // same multi-size DIB layout
        let first_offset = u32::from_le_bytes([bytes4[18], bytes4[19], bytes4[20], bytes4[21]]);
        assert_eq!(first_offset, 6 + 16 * 5);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn top4_icon_selection_respects_sort_pinned_and_tab_order() {
        use crate::model::TabData;

        let make = |name: &str, pinned: bool, last_used: u64| ShortcutItem {
            id: name.to_string(),
            name: name.to_string(),
            target: format!("C:\\Apps\\{name}.exe"),
            pinned,
            last_used,
            ..Default::default()
        };

        let mut g = GroupData::new_with_default_tab(
            "main".to_string(),
            "ANGRU".to_string(),
            "Genel".to_string(),
        );
        g.tabs[0].items = vec![
            make("Zeta", false, 100),
            make("Alpha", false, 50),
            make("Mid", true, 1),
            make("Beta", false, 300),
            make("Gamma", false, 200),
        ];

        // MostRecent: pinned ("Mid") first, then Beta (300), Gamma (200), Zeta (100)
        let mru: Vec<&str> = select_top4_icon_items(&g, SortMode::MostRecent)
            .into_iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(mru, vec!["Mid", "Beta", "Gamma", "Zeta"]);

        // Alphabetical: pinned ("Mid") first, then Alpha, Beta, Gamma
        let alpha: Vec<&str> = select_top4_icon_items(&g, SortMode::Alphabetical)
            .into_iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(alpha, vec!["Mid", "Alpha", "Beta", "Gamma"]);

        // Second user tab ordered/selected ahead leads the top-4
        g.tabs.push(TabData {
            id: "work".to_string(),
            name: "Work".to_string(),
            items: vec![make("Code", false, 10)],
            ..Default::default()
        });
        g.tab_order = vec!["work".to_string(), "general".to_string()];
        g.active_tab_id = Some("work".to_string());
        let with_work: Vec<&str> = select_top4_icon_items(&g, SortMode::MostRecent)
            .into_iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(with_work, vec!["Code", "Mid", "Beta", "Gamma"]);
    }
}
