use crate::logger;
use flate2::read::ZlibDecoder;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::{
    BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
};

static BUNDLE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/scrcpy_bundle.bin"));
static EXTRACTED_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn runtime_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("APPDATA"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Offline").join("runtime").join("v5.0.1")
}

fn make_ico_bytes() -> Vec<u8> {
    // Generate a 32x32 32-bit BGRA Windows ICO (yellow ring #FFD400 on dark center #0D1014)
    let size = 32usize;
    let pixel_bytes = size * size * 4;
    let mask_bytes = size * (size / 8);
    let dib_size = 40 + pixel_bytes + mask_bytes;
    let mut ico = Vec::with_capacity(6 + 16 + dib_size);
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    // ICONDIRENTRY
    ico.push(size as u8);
    ico.push(size as u8);
    ico.push(0);
    ico.push(0);
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&(dib_size as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes()); // offset
    // BITMAPINFOHEADER (40 bytes)
    ico.extend_from_slice(&40u32.to_le_bytes());
    ico.extend_from_slice(&(size as i32).to_le_bytes());
    ico.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // height * 2 for XOR+AND
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());
    ico.extend_from_slice(&((pixel_bytes + mask_bytes) as u32).to_le_bytes());
    ico.extend_from_slice(&[0u8; 16]);

    // BGRA pixels bottom-up
    let c = (size as f32 - 1.0) / 2.0;
    for row in (0..size).rev() {
        for col in 0..size {
            let dx = col as f32 - c;
            let dy = row as f32 - c;
            let r = (dx * dx + dy * dy).sqrt();
            if (7.0..=14.5).contains(&r) {
                ico.extend_from_slice(&[0, 212, 255, 255]); // #FFD400 BGRA
            } else if r < 7.0 {
                ico.extend_from_slice(&[20, 16, 13, 255]); // #0D1014 BGRA
            } else {
                ico.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    // AND mask (all 0 since alpha channel handles transparency)
    ico.extend_from_slice(&vec![0u8; mask_bytes]);
    ico
}

fn ensure_ico() {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let ico_path = PathBuf::from(&base).join("Offline").join("offline.ico");
    if ico_path.is_file() {
        return;
    }
    if let Some(dir) = ico_path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(ico_path, make_ico_bytes());
}

/// Replaces the embedded PE icon (RT_GROUP_ICON ID 0 and 1 + RT_ICON ID 1) on an extracted exe copy.
pub fn patch_exe_icon(exe_path: &Path) {
    let ico = make_ico_bytes();
    if ico.len() <= 22 {
        return;
    }
    let dib = &ico[22..];
    // GRPICONDIR (6 bytes) + GRPICONDIRENTRY (14 bytes) pointing to RT_ICON ID 1
    let mut grp = Vec::with_capacity(20);
    grp.extend_from_slice(&ico[0..18]); // header + width/height/planes/bpp/bytesInRes
    grp.extend_from_slice(&1u16.to_le_bytes()); // nID = 1

    let wide: Vec<u16> = exe_path
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let Ok(h) = BeginUpdateResourceW(PCWSTR(wide.as_ptr()), false) else {
            return;
        };
        let rt_icon = PCWSTR(3usize as *const u16);
        let rt_group_icon = PCWSTR(14usize as *const u16);
        let res_id_1 = PCWSTR(std::ptr::without_provenance(1));
        let res_id_0 = PCWSTR(std::ptr::null());
        let _ = UpdateResourceW(
            h,
            rt_icon,
            res_id_1,
            0,
            Some(dib.as_ptr().cast()),
            dib.len() as u32,
        );
        let _ = UpdateResourceW(
            h,
            rt_group_icon,
            res_id_0,
            0,
            Some(grp.as_ptr().cast()),
            grp.len() as u32,
        );
        let _ = UpdateResourceW(
            h,
            rt_group_icon,
            res_id_1,
            0,
            Some(grp.as_ptr().cast()),
            grp.len() as u32,
        );
        let _ = EndUpdateResourceW(h, false);
    }
}

pub fn ensure_runtime() -> PathBuf {
    EXTRACTED_DIR
        .get_or_init(|| {
            ensure_ico();
            let dir = runtime_dir();
            let ready = dir.join("adb.exe").is_file()
                && dir.join("scrcpy.exe").is_file()
                && dir.join("scrcpy-server").is_file()
                && dir.join("SDL3.dll").is_file();
            if ready {
                return dir;
            }
            let _ = fs::create_dir_all(&dir);
            if let Err(e) = extract_bundle(&dir) {
                logger::log("BUNDLE", format!("Extract error: {e}"));
            } else {
                logger::log("BUNDLE", format!("Extracted standalone runtime to {}", dir.display()));
            }
            dir
        })
        .clone()
}

fn read_u32<R: Read>(r: &mut R) -> std::io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64<R: Read>(r: &mut R) -> std::io::Result<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn extract_bundle(dir: &Path) -> std::io::Result<()> {
    let mut dec = ZlibDecoder::new(BUNDLE_BYTES);
    let count = read_u32(&mut dec)?;
    for _ in 0..count {
        let name_len = read_u32(&mut dec)? as usize;
        let mut name_buf = vec![0u8; name_len];
        dec.read_exact(&mut name_buf)?;
        let name = String::from_utf8_lossy(&name_buf).to_string();
        let data_len = read_u64(&mut dec)? as usize;
        let mut data = vec![0u8; data_len];
        dec.read_exact(&mut data)?;
        let dest = dir.join(&name);
        if !dest.is_file() {
            fs::write(&dest, &data)?;
        }
    }
    Ok(())
}
