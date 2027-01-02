pub mod composite;

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    SelectObject, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, RGBQUAD,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapScaler, IWICImagingFactory,
    WICBitmapInterpolationModeFant, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SHDefExtractIconW,
    SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX,
    SHIL_EXTRALARGE, SHIL_JUMBO, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, GetIconInfo, DI_NORMAL, HICON, ICONINFO,
};

use crate::platform::remote_path::{is_remote_path, shell_file_mentions_remote_path};

pub const ICON_CACHE_SIZE: u32 = 96;

#[derive(Debug, Clone)]
pub struct BgraImage {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA pixels (`width * height * 4`).
    pub pixels: Vec<u8>,
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn cache_path_for_key(cache_dir: &Path, key: &str) -> PathBuf {
    let hash = fnv1a_64(key.as_bytes());
    cache_dir.join(format!("{hash:016x}.bgra"))
}

pub fn read_bgra_file(path: &Path) -> Option<BgraImage> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 8 {
        return None;
    }
    let width = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let height = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if width == 0 || height == 0 || width > 512 || height > 512 {
        return None;
    }
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if bytes.len() != 8 + expected {
        return None;
    }
    Some(BgraImage {
        width,
        height,
        pixels: bytes[8..].to_vec(),
    })
}

pub fn write_bgra_file(path: &Path, img: &BgraImage) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = Vec::with_capacity(8 + img.pixels.len());
    out.extend_from_slice(&img.width.to_le_bytes());
    out.extend_from_slice(&img.height.to_le_bytes());
    out.extend_from_slice(&img.pixels);
    let tmp = path.with_extension("bgra.tmp");
    fs::write(&tmp, out)?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path)?;
    }
    Ok(())
}

pub struct IconCache {
    cache_dir: PathBuf,
    memory: HashMap<String, Option<BgraImage>>,
}

impl IconCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            memory: HashMap::new(),
        }
    }

    pub fn get_or_extract(&mut self, key: &str, source_path: &str, is_custom: bool) -> Option<&BgraImage> {
        if !self.memory.contains_key(key) {
            let disk_path = cache_path_for_key(&self.cache_dir, key);
            let loaded = read_bgra_file(&disk_path).or_else(|| {
                let extracted = if is_custom {
                    load_custom_icon_or_image(source_path, ICON_CACHE_SIZE)
                } else {
                    extract_shell_icon_bgra(source_path, ICON_CACHE_SIZE)
                };
                if let Some(ref img) = extracted {
                    let _ = write_bgra_file(&disk_path, img);
                }
                extracted
            });
            self.memory.insert(key.to_string(), loaded);
        }
        self.memory.get(key).and_then(|o| o.as_ref())
    }

    /// Frees the pixels once they are on the drawing surface. The disk cache still has them, and
    /// a missing icon stays noted.
    pub fn free_pixels(&mut self, key: &str) {
        if matches!(self.memory.get(key), Some(Some(_))) {
            self.memory.remove(key);
        }
    }

    /// Extracts icon from `extract_path` (e.g. the original `.lnk` or `.url`) and caches it under `key`.
    pub fn precache_from_source(&mut self, key: &str, extract_path: &str, is_custom: bool) -> bool {
        let extracted = if is_custom {
            load_custom_icon_or_image(extract_path, ICON_CACHE_SIZE)
        } else {
            extract_shell_icon_bgra(extract_path, ICON_CACHE_SIZE)
        };
        if let Some(img) = extracted {
            let disk_path = cache_path_for_key(&self.cache_dir, key);
            let _ = write_bgra_file(&disk_path, &img);
            self.memory.insert(key.to_string(), Some(img));
            true
        } else {
            false
        }
    }

    pub fn invalidate(&mut self, key: &str) {
        self.memory.remove(key);
        let disk_path = cache_path_for_key(&self.cache_dir, key);
        let _ = fs::remove_file(disk_path);
    }

    pub fn precache(&mut self, key: &str, source_path: &str, is_custom: bool) {
        let _ = self.get_or_extract(key, source_path, is_custom);
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Parses Windows icon location specs like `"C:\\Windows\\System32\\imageres.dll,76"` or `".dll,-123"`.
pub fn parse_icon_location(spec: &str) -> (&str, Option<i32>) {
    let trimmed = spec.trim();
    if Path::new(trimmed).exists() {
        return (trimmed, None);
    }
    if let Some((path_part, idx_part)) = trimmed.rsplit_once(',') {
        if let Ok(idx) = idx_part.trim().parse::<i32>() {
            return (path_part.trim(), Some(idx));
        }
    }
    (trimmed, None)
}

/// Extracts a specific indexed icon from a `.dll`/`.exe` resource (e.g. `imageres.dll,76`).
pub fn extract_indexed_icon_bgra(module_path: &str, icon_index: i32, target_size: u32) -> Option<BgraImage> {
    unsafe {
        let wide = to_wide_null(module_path);
        let mut hicon = HICON::default();
        let hr = SHDefExtractIconW(
            PCWSTR(wide.as_ptr()),
            icon_index,
            0,
            Some(&mut hicon),
            None,
            target_size,
        );
        if hr.is_err() || hicon.is_invalid() {
            hicon = HICON::default();
            let count = ExtractIconExW(
                PCWSTR(wide.as_ptr()),
                icon_index,
                Some(&mut hicon),
                None,
                1,
            );
            if count == 0 || hicon.is_invalid() {
                return None;
            }
        }
        let img = hicon_to_pbgra(hicon, target_size);
        let _ = DestroyIcon(hicon);
        img
    }
}

pub fn load_custom_icon_or_image(path: &str, target_size: u32) -> Option<BgraImage> {
    if is_remote_path(path) {
        return None;
    }
    let (clean_path, idx_opt) = parse_icon_location(path);
    if let Some(idx) = idx_opt {
        return extract_indexed_icon_bgra(clean_path, idx, target_size)
            .or_else(|| extract_shell_icon_bgra(clean_path, target_size));
    }
    let lower = clean_path.to_lowercase();
    if lower.ends_with(".exe") || lower.ends_with(".dll") || lower.ends_with(".lnk") {
        return extract_shell_icon_bgra(clean_path, target_size)
            .or_else(|| load_wic_image_pbgra(clean_path, target_size));
    }
    load_wic_image_pbgra(clean_path, target_size)
        .or_else(|| extract_shell_icon_bgra(clean_path, target_size))
}

/// Decodes `.ico`, `.png`, `.jpg`, `.jpeg`, `.bmp`, `.webp` directly via built-in WIC to premultiplied BGRA.
/// For multi-frame `.ico` files, selects the best-matching resolution frame instead of always frame 0.
pub fn load_wic_image_pbgra(path: &str, target_size: u32) -> Option<BgraImage> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wide = to_wide_null(path);
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame_count = decoder.GetFrameCount().unwrap_or(1).max(1);
        let mut best_index = 0u32;
        let mut best_score = (0u8, 0u64);
        for i in 0..frame_count {
            if let Ok(fr) = decoder.GetFrame(i) {
                let (mut fw, mut fh) = (0u32, 0u32);
                if fr.GetSize(&mut fw, &mut fh).is_ok() {
                    let area = fw as u64 * fh as u64;
                    let score = if fw.max(fh) >= target_size {
                        (1u8, u64::MAX - area)
                    } else {
                        (0u8, area)
                    };
                    if i == 0 || score >= best_score {
                        best_score = score;
                        best_index = i;
                    }
                }
            }
        }
        let frame = decoder.GetFrame(best_index).ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                windows::Win32::Graphics::Imaging::WICBitmapDitherTypeNone,
                None,
                0.0,
                windows::Win32::Graphics::Imaging::WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let scaler: IWICBitmapScaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(
                &converter,
                target_size,
                target_size,
                WICBitmapInterpolationModeFant,
            )
            .ok()?;

        let stride = target_size * 4;
        let mut pixels = vec![0u8; (stride * target_size) as usize];
        scaler.CopyPixels(std::ptr::null(), stride, &mut pixels).ok()?;

        Some(BgraImage {
            width: target_size,
            height: target_size,
            pixels,
        })
    }
}

/// Primary high-DPI icon extractor using `IShellItemImageFactory::GetImage` (crisp 96x96/256x256 artwork).
fn extract_shell_image_factory_bgra(path: &str, target_size: u32) -> Option<BgraImage> {
    unsafe {
        let wide = to_wide_null(path);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
        let sz = SIZE {
            cx: target_size as i32,
            cy: target_size as i32,
        };
        let hbm = factory
            .GetImage(sz, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT)
            .ok()?;
        let img = hbitmap_to_pbgra(hbm, target_size);
        let _ = DeleteObject(hbm);
        img
    }
}

unsafe fn hbitmap_to_pbgra(hbm: windows::Win32::Graphics::Gdi::HBITMAP, target_size: u32) -> Option<BgraImage> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        hbm,
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut _ as *mut c_void),
    ) <= 0
    {
        return None;
    }
    let w = bm.bmWidth.unsigned_abs();
    let h = bm.bmHeight.unsigned_abs();
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }

    let hdc = CreateCompatibleDC(None);
    if hdc.is_invalid() {
        return None;
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [RGBQUAD::default(); 1],
    };
    let mut raw = vec![0u8; (w * h * 4) as usize];
    let got = GetDIBits(
        hdc,
        hbm,
        0,
        h,
        Some(raw.as_mut_ptr() as *mut c_void),
        &mut { bmi },
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(hdc);
    if got == 0 {
        return None;
    }

    // Ensure non-empty and properly premultiplied BGRA.
    let any_alpha = raw.chunks_exact(4).any(|px| px[3] != 0);
    let any_rgb = raw
        .chunks_exact(4)
        .any(|px| px[0] != 0 || px[1] != 0 || px[2] != 0);
    if !any_alpha && !any_rgb {
        return None;
    }
    if !any_alpha {
        for px in raw.chunks_exact_mut(4) {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                px[3] = 255;
            }
        }
    } else {
        for px in raw.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if a < 255 && (px[0] as u32 > a || px[1] as u32 > a || px[2] as u32 > a) {
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }
    }

    let img = BgraImage {
        width: w,
        height: h,
        pixels: raw,
    };
    if w == target_size && h == target_size {
        Some(img)
    } else {
        Some(scale_bilinear_pbgra(&img, target_size, target_size))
    }
}

fn scale_bilinear_pbgra(src: &BgraImage, dst_w: u32, dst_h: u32) -> BgraImage {
    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
    let sx_max = (src.width - 1) as f32;
    let sy_max = (src.height - 1) as f32;
    for y in 0..dst_h {
        let v = if dst_h > 1 {
            (y as f32 / (dst_h - 1) as f32) * sy_max
        } else {
            0.0
        };
        let y0 = v.floor() as u32;
        let y1 = (y0 + 1).min(src.height - 1);
        let ty = v - y0 as f32;
        for x in 0..dst_w {
            let u = if dst_w > 1 {
                (x as f32 / (dst_w - 1) as f32) * sx_max
            } else {
                0.0
            };
            let x0 = u.floor() as u32;
            let x1 = (x0 + 1).min(src.width - 1);
            let tx = u - x0 as f32;
            let dst_idx = ((y * dst_w + x) * 4) as usize;
            for c in 0..4 {
                let p00 = src.pixels[((y0 * src.width + x0) * 4) as usize + c] as f32;
                let p10 = src.pixels[((y0 * src.width + x1) * 4) as usize + c] as f32;
                let p01 = src.pixels[((y1 * src.width + x0) * 4) as usize + c] as f32;
                let p11 = src.pixels[((y1 * src.width + x1) * 4) as usize + c] as f32;
                let top = p00 * (1.0 - tx) + p10 * tx;
                let bot = p01 * (1.0 - tx) + p11 * tx;
                out[dst_idx + c] = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    BgraImage {
        width: dst_w,
        height: dst_h,
        pixels: out,
    }
}

/// Extracts a high-resolution shell icon (`IShellItemImageFactory`, fallback `SHIL_JUMBO` / `SHIL_EXTRALARGE` / `SHGFI_LARGEICON`).
/// Returns `None` instead of letting the shell contact a server named by `path` or by the shortcut.
pub fn extract_shell_icon_bgra(path: &str, target_size: u32) -> Option<BgraImage> {
    if is_remote_path(path) || shell_file_mentions_remote_path(Path::new(path)) {
        return None;
    }
    if let Some(img) = extract_shell_image_factory_bgra(path, target_size) {
        return Some(img);
    }

    unsafe {
        let wide = to_wide_null(path);
        let mut sfi = SHFILEINFOW::default();

        let mut hicon = HICON::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        if res != 0 {
            for list_id in [SHIL_JUMBO, SHIL_EXTRALARGE] {
                if let Ok(img_list) = SHGetImageList::<IImageList>(list_id as i32) {
                    if let Ok(ic) = img_list.GetIcon(sfi.iIcon, ILD_TRANSPARENT.0) {
                        if !ic.is_invalid() {
                            hicon = ic;
                            break;
                        }
                    }
                }
            }
        }

        if hicon.is_invalid() {
            let mut sfi2 = SHFILEINFOW::default();
            let res2 = SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
                Some(&mut sfi2),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if res2 != 0 && !sfi2.hIcon.is_invalid() {
                hicon = sfi2.hIcon;
            }
        }

        if hicon.is_invalid() {
            return None;
        }

        let img = hicon_to_pbgra(hicon, target_size);
        let _ = DestroyIcon(hicon);
        img
    }
}

unsafe fn hicon_to_pbgra(hicon: HICON, target_size: u32) -> Option<BgraImage> {
    let w = target_size as i32;
    let h = target_size as i32;

    let hdc = CreateCompatibleDC(None);
    if hdc.is_invalid() {
        return None;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [RGBQUAD::default(); 1],
    };

    let mut bits: *mut c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
    let hbm = match hbm {
        Ok(b) if !b.is_invalid() && !bits.is_null() => b,
        _ => {
            let _ = DeleteDC(hdc);
            return None;
        }
    };

    let old = SelectObject(hdc, hbm);
    let byte_len = (target_size * target_size * 4) as usize;
    std::ptr::write_bytes(bits as *mut u8, 0, byte_len);

    let drawn = DrawIconEx(hdc, 0, 0, hicon, w, h, 0, None, DI_NORMAL).is_ok();
    let mut pixels = vec![0u8; byte_len];
    if drawn {
        std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), byte_len);
    }

    SelectObject(hdc, old);
    let _ = DeleteObject(hbm);

    let any_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
    let any_rgb = pixels
        .chunks_exact(4)
        .any(|px| px[0] != 0 || px[1] != 0 || px[2] != 0);
    if !any_alpha && any_rgb {
        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_ok() {
            if !info.hbmMask.is_invalid() {
                let mut bm = BITMAP::default();
                if GetObjectW(
                    info.hbmMask,
                    std::mem::size_of::<BITMAP>() as i32,
                    Some(&mut bm as *mut _ as *mut c_void),
                ) > 0
                {
                    let mut mask_bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w,
                            biHeight: -h,
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        bmiColors: [RGBQUAD::default(); 1],
                    };
                    let mut mask_buf = vec![0u8; byte_len];
                    let got = GetDIBits(
                        hdc,
                        info.hbmMask,
                        0,
                        target_size,
                        Some(mask_buf.as_mut_ptr() as *mut c_void),
                        &mut mask_bmi,
                        DIB_RGB_COLORS,
                    );
                    if got > 0 {
                        for (px, mpx) in pixels.chunks_exact_mut(4).zip(mask_buf.chunks_exact(4)) {
                            if (mpx[0] == 0 && mpx[1] == 0 && mpx[2] == 0)
                                || px[0] != 0
                                || px[1] != 0
                                || px[2] != 0
                            {
                                px[3] = 255;
                            }
                        }
                    }
                }
                let _ = DeleteObject(info.hbmMask);
            }
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor);
            }
        } else {
            for px in pixels.chunks_exact_mut(4) {
                if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                    px[3] = 255;
                }
            }
        }
    } else if any_alpha {
        for px in pixels.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            } else if a < 255 && (px[0] as u32 > a || px[1] as u32 > a || px[2] as u32 > a) {
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }
    }

    let _ = DeleteDC(hdc);

    if !drawn || (!any_alpha && !any_rgb) {
        return None;
    }

    Some(BgraImage {
        width: target_size,
        height: target_size,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::generate_id;

    #[test]
    fn bgra_cache_roundtrip() {
        let dir = std::env::temp_dir().join(format!("angru_icon_test_{}", generate_id()));
        let path = cache_path_for_key(&dir, "v2:auto:c:\\test.exe");
        let img = BgraImage {
            width: 2,
            height: 2,
            pixels: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 128, 128, 128, 128,
            ],
        };
        write_bgra_file(&path, &img).expect("write bgra");
        let read = read_bgra_file(&path).expect("read bgra");
        assert_eq!(read.width, 2);
        assert_eq!(read.height, 2);
        assert_eq!(read.pixels, img.pixels);

        fs::write(&path, [1u8, 2, 3]).expect("write corrupt");
        assert!(read_bgra_file(&path).is_none());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn parse_icon_location_handles_indices() {
        assert_eq!(
            parse_icon_location(r"C:\Windows\System32\imageres.dll,76"),
            (r"C:\Windows\System32\imageres.dll", Some(76))
        );
        assert_eq!(
            parse_icon_location(r"C:\Windows\System32\shell32.dll,-16769"),
            (r"C:\Windows\System32\shell32.dll", Some(-16769))
        );
        assert_eq!(
            parse_icon_location(r"C:\Icons\app.ico"),
            (r"C:\Icons\app.ico", None)
        );
    }

    fn make_solid_dib_ico_frame(size: u32, b: u8, g: u8, r: u8, a: u8) -> Vec<u8> {
        let mut buf = Vec::new();
        let xor_bytes = size * size * 4;
        let and_row_bytes = ((size + 31) / 32) * 4;
        let and_bytes = and_row_bytes * size;
        // BITMAPINFOHEADER (biHeight is doubled for ICO XOR + AND mask)
        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&(size as i32).to_le_bytes());
        buf.extend_from_slice(&((size * 2) as i32).to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        buf.extend_from_slice(&xor_bytes.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        for _ in 0..(size * size) {
            buf.extend_from_slice(&[b, g, r, a]);
        }
        buf.resize(buf.len() + and_bytes as usize, 0);
        buf
    }

    #[test]
    fn wic_ico_picks_best_resolution_frame() {
        let _com = crate::platform::ComGuard::init();
        let dir = std::env::temp_dir().join(format!("angru_ico_pick_{}", generate_id()));
        fs::create_dir_all(&dir).expect("mkdir");
        let ico_path = dir.join("multi.ico");

        // Frame 0: 16x16 solid red; Frame 1: 64x64 solid green
        let f0 = make_solid_dib_ico_frame(16, 0, 0, 255, 255);
        let f1 = make_solid_dib_ico_frame(64, 0, 255, 0, 255);
        let mut ico = Vec::new();
        ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // type = icon
        ico.extend_from_slice(&2u16.to_le_bytes()); // count = 2
        let off0 = (6 + 32) as u32;
        let off1 = off0 + f0.len() as u32;
        // Entry 0 (16x16)
        ico.extend_from_slice(&[16, 16, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(f0.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off0.to_le_bytes());
        // Entry 1 (64x64)
        ico.extend_from_slice(&[64, 64, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(f1.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off1.to_le_bytes());
        ico.extend_from_slice(&f0);
        ico.extend_from_slice(&f1);
        fs::write(&ico_path, ico).expect("write ico");

        let img = load_wic_image_pbgra(&ico_path.to_string_lossy(), 64).expect("decode ico");
        let center = ((32 * img.width + 32) * 4) as usize;
        assert!(img.pixels[center + 1] > 200, "expected green frame, got {:?}", &img.pixels[center..center + 4]);
        assert!(img.pixels[center + 2] < 20, "expected green frame, got {:?}", &img.pixels[center..center + 4]);

        let imageres = r"C:\Windows\System32\imageres.dll";
        if Path::new(imageres).exists() {
            let dll_img = extract_indexed_icon_bgra(imageres, 76, 96).expect("imageres.dll,76");
            assert_eq!((dll_img.width, dll_img.height), (96, 96));
        }

        let _ = fs::remove_dir_all(dir);
    }
}
