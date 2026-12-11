//! An executable's icon as a PNG data URL, for the Running table.

use std::ffi::c_void;
use std::path::Path;

use super::ffi;

type Hicon = isize;
type Hbitmap = isize;
type Hdc = isize;

// Filled in by Windows; not every field is read.
#[allow(dead_code)]
#[repr(C)]
struct IconInfo {
    is_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    mask: Hbitmap,
    color: Hbitmap,
}

// Filled in by Windows; not every field is read.
#[allow(dead_code)]
#[repr(C)]
struct Bitmap {
    kind: i32,
    width: i32,
    height: i32,
    width_bytes: i32,
    planes: u16,
    bits_per_pixel: u16,
    bits: *mut c_void,
}

// Filled in by Windows; not every field is read.
#[allow(dead_code)]
#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

// Filled in by Windows; not every field is read.
#[allow(dead_code)]
#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 2],
}

#[link(name = "shell32")]
extern "system" {
    fn ExtractIconExW(file: *const u16, index: i32, large: *mut Hicon, small: *mut Hicon, count: u32) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn GetIconInfo(icon: Hicon, info: *mut IconInfo) -> i32;
    fn DestroyIcon(icon: Hicon) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn GetObjectW(object: isize, size: i32, out: *mut c_void) -> i32;
    fn GetDIBits(hdc: Hdc, bitmap: Hbitmap, start: u32, lines: u32, bits: *mut c_void, info: *mut BitmapInfo, usage: u32) -> i32;
    fn DeleteObject(object: isize) -> i32;
}

/// Largest icon side we encode; bigger ones aren't needed for a 16–20 px cell.
const MAX_SIDE: i32 = 64;

/// The first icon in `exe`, as `data:image/png;base64,…`.
pub(crate) fn icon_data_url(exe: &Path) -> Option<String> {
    let is_exe = exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !is_exe || !exe.is_file() {
        return None;
    }
    let file = ffi::wide(exe.as_os_str());
    let mut large: Hicon = 0;
    // SAFETY: `file` is NUL-terminated; we ask for one large icon and destroy it below.
    let got = unsafe { ExtractIconExW(file.as_ptr(), 0, &mut large, std::ptr::null_mut(), 1) };
    if got == 0 || large == 0 {
        return None;
    }
    let rgba = icon_rgba(large);
    // SAFETY: `large` came from ExtractIconExW and is destroyed exactly once.
    unsafe { DestroyIcon(large) };
    let (width, height, pixels) = rgba?;
    let png = encode_png(width, height, &pixels)?;
    Some(format!("data:image/png;base64,{}", crate::encode::base64(&png)))
}

/// Top-down 32-bit pixels of a bitmap. Monochrome bitmaps come back as black/white.
fn dib_bits(hdc: Hdc, bitmap: Hbitmap, width: i32, height: i32) -> Option<Vec<u8>> {
    let mut info = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width,
            height: -height,
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            x_pels_per_meter: 0,
            y_pels_per_meter: 0,
            clr_used: 0,
            clr_important: 0,
        },
        colors: [0; 2],
    };
    let mut buf = vec![0u8; (width * height * 4) as usize];
    // SAFETY: `buf` holds width × height 32-bit pixels, matching the header.
    let lines = unsafe { GetDIBits(hdc, bitmap, 0, height as u32, buf.as_mut_ptr().cast(), &mut info, 0) };
    (lines == height).then_some(buf)
}

fn icon_rgba(icon: Hicon) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = IconInfo { is_icon: 0, x_hotspot: 0, y_hotspot: 0, mask: 0, color: 0 };
    // SAFETY: valid icon handle; GetIconInfo creates two bitmaps we delete below.
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let result = icon_pixels(&info);
    // SAFETY: GetIconInfo gave us ownership of these bitmaps.
    unsafe {
        if info.color != 0 {
            DeleteObject(info.color);
        }
        if info.mask != 0 {
            DeleteObject(info.mask);
        }
    }
    result
}

fn icon_pixels(info: &IconInfo) -> Option<(u32, u32, Vec<u8>)> {
    if info.color == 0 {
        return None; // monochrome icon: not worth handling for a table cell
    }
    let mut bm = Bitmap { kind: 0, width: 0, height: 0, width_bytes: 0, planes: 0, bits_per_pixel: 0, bits: std::ptr::null_mut() };
    // SAFETY: `bm` is a BITMAP-sized out buffer.
    let size = std::mem::size_of::<Bitmap>() as i32;
    if unsafe { GetObjectW(info.color, size, (&mut bm as *mut Bitmap).cast()) } == 0 {
        return None;
    }
    let (w, h) = (bm.width, bm.height);
    if w <= 0 || h <= 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    // SAFETY: a memory DC compatible with the screen; deleted below.
    let hdc = unsafe { CreateCompatibleDC(0) };
    if hdc == 0 {
        return None;
    }
    let color = dib_bits(hdc, info.color, w, h);
    let mask = dib_bits(hdc, info.mask, w, h);
    // SAFETY: created above.
    unsafe { DeleteDC(hdc) };
    let mut px = color?;
    let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        p.swap(0, 2); // BGRA → RGBA
        if !has_alpha {
            // Old icons have no alpha: the AND mask is white where transparent.
            let transparent = mask.as_ref().is_some_and(|m| m[i * 4] != 0);
            p[3] = if transparent { 0 } else { 255 };
        }
    }
    Some((w as u32, h as u32, px))
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_an_icon_from_a_windows_program() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let url = icon_data_url(Path::new(&format!("{root}\\explorer.exe"))).expect("explorer has an icon");
        assert!(url.starts_with("data:image/png;base64,iVBORw0KGgo"), "{}", &url[..40]);
    }

    #[test]
    fn ignores_non_executables() {
        assert_eq!(icon_data_url(Path::new("C:\\does-not-exist.exe")), None);
        assert_eq!(icon_data_url(Path::new("C:\\Windows\\win.ini")), None);
    }
}
