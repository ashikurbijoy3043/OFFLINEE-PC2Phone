use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=vendor/scrcpy-win64-v5.0.1");
    let src_dir = Path::new("vendor/scrcpy-win64-v5.0.1");
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let out_path = Path::new(&out_dir).join("scrcpy_bundle.bin");

    let skip = [
        "Offline Display.exe",
        "open_a_terminal_here.bat",
        "scrcpy-noconsole.vbs",
        "LICENSE.txt",
    ];

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if let Ok(entries) = fs::read_dir(src_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if skip.contains(&name) {
                continue;
            }
            if let Ok(data) = fs::read(&p) {
                files.push((name.to_string(), data));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let f = File::create(&out_path).expect("failed to create scrcpy_bundle.bin");
    let mut enc = ZlibEncoder::new(f, Compression::best());
    enc.write_all(&(files.len() as u32).to_le_bytes()).unwrap();
    for (name, data) in &files {
        let nb = name.as_bytes();
        enc.write_all(&(nb.len() as u32).to_le_bytes()).unwrap();
        enc.write_all(nb).unwrap();
        enc.write_all(&(data.len() as u64).to_le_bytes()).unwrap();
        enc.write_all(data).unwrap();
    }
    enc.finish().expect("failed to finish zlib stream");
}
