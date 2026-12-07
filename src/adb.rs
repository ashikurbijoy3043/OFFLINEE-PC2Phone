use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClassNameW, GetClientRect, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, LoadImageW, SendMessageW,
    SetClassLongPtrW, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongW,
    SetWindowPos, GCLP_HICON, GCLP_HICONSM, GWL_EXSTYLE, HWND_BOTTOM, ICON_BIG, ICON_SMALL,
    IMAGE_ICON, LR_LOADFROMFILE, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_SETICON,
    WS_EX_LAYERED,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;

#[derive(Clone, Debug, Default)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: String,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    pub serial: String,
    pub model: String,
    pub market_name: String,
    pub brand: String,
    pub android: String,
    pub sdk: String,
    pub chipset: String,
    pub ram: String,
    pub battery: String,
    pub temp_c: String,
    pub refresh_hz: String,
    pub width: u16,
    pub height: u16,
    pub codecs: String,
    pub usb: String,
}

pub fn vendor_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let local = exe_dir.join("vendor").join("scrcpy-win64-v5.0.1");
    if local.join("adb.exe").is_file() {
        return local;
    }
    crate::bundle::ensure_runtime()
}

pub fn find_adb() -> PathBuf {
    let v = vendor_dir().join("adb.exe");
    if v.is_file() {
        return v;
    }
    PathBuf::from("adb")
}

pub fn find_scrcpy() -> PathBuf {
    let v = vendor_dir().join("scrcpy.exe");
    if v.is_file() {
        return v;
    }
    PathBuf::from("scrcpy")
}

pub fn find_scrcpy_server() -> PathBuf {
    vendor_dir().join("scrcpy-server")
}

pub fn run_adb(args: &[&str]) -> Result<String, String> {
    let out = Command::new(find_adb())
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let mut txt = String::from_utf8_lossy(&out.stdout).to_string();
    if txt.trim().is_empty() {
        txt = String::from_utf8_lossy(&out.stderr).to_string();
    }
    Ok(txt)
}

pub fn devices() -> Vec<AdbDevice> {
    let Ok(txt) = run_adb(&["devices", "-l"]) else {
        return vec![];
    };
    let mut out = vec![];
    for line in txt.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let serial = parts[0].to_string();
        let state = parts[1].to_string();
        if state == "offline" || serial.starts_with("emulator-") {
            continue;
        }
        let mut model = String::new();
        for p in &parts[2..] {
            if let Some(m) = p.strip_prefix("model:") {
                model = m.to_string();
            }
        }
        out.push(AdbDevice { serial, state, model });
    }
    out
}

pub fn shell(serial: &str, cmd: &str) -> String {
    run_adb(&["-s", serial, "shell", cmd]).unwrap_or_default().trim().to_string()
}

pub fn collect_info(serial: &str) -> DeviceInfo {
    let cmd = concat!(
        "echo MODEL=$(getprop ro.product.model);",
        "echo MKT=$(getprop ro.product.marketname);",
        "echo VMKT=$(getprop ro.product.vendor.marketname);",
        "echo BRAND=$(getprop ro.product.brand);",
        "echo AND=$(getprop ro.build.version.release);",
        "echo SDK=$(getprop ro.build.version.sdk);",
        "echo SOC=$(getprop ro.soc.model);",
        "echo PLAT=$(getprop ro.board.platform);",
        "echo MEM=$(awk '/MemTotal/{printf \"%d\", $2/1048576}' /proc/meminfo 2>/dev/null);",
        "echo BAT=$(dumpsys battery 2>/dev/null | awk '/level:/{print $2; exit}');",
        "echo TEMP=$(dumpsys battery 2>/dev/null | awk '/temperature:/{printf \"%.1f\", $2/10; exit}');",
        "echo HZ=$(dumpsys display 2>/dev/null | grep -oE 'renderFrameRate [0-9]+' | head -n1 | awk '{print $2}');",
        "echo WM=$(wm size 2>/dev/null | tail -n1);",
        "echo CODECS=$(dumpsys media.player 2>/dev/null | grep -oiE 'video/(avc|hevc)' | sort -u | tr '\\n' ' ')"
    );
    let raw = shell(serial, cmd);
    let mut kv = std::collections::HashMap::<String, String>::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let get = |k: &str| kv.get(k).cloned().unwrap_or_default();

    let model = {
        let m = get("MODEL");
        if m.is_empty() { serial.to_string() } else { m }
    };
    let brand = get("BRAND");
    let market_name = {
        let m1 = get("MKT");
        let m2 = get("VMKT");
        if !m1.is_empty() {
            m1
        } else if !m2.is_empty() {
            m2
        } else if !brand.is_empty() && !model.to_lowercase().starts_with(&brand.to_lowercase()) {
            format!("{brand} {model}")
        } else {
            model.clone()
        }
    };
    let chipset = {
        let s = get("SOC");
        let p = get("PLAT");
        if !s.is_empty() { s } else if !p.is_empty() { p } else { "Unknown".into() }
    };
    let ram = {
        let m = get("MEM");
        if m.is_empty() { "—".into() } else { format!("{m} GB") }
    };
    let battery = {
        let b = get("BAT");
        if b.is_empty() { "—".into() } else { format!("{b}%") }
    };
    let temp_c = {
        let t = get("TEMP");
        if t.is_empty() { String::new() } else { format!("{t}°C") }
    };
    let refresh_hz = {
        let h = get("HZ");
        if h.is_empty() { "60 Hz".into() } else { format!("{h} Hz") }
    };

    let mut width = 1080u16;
    let mut height = 2400u16;
    let wm = get("WM");
    if let Some(pos) = wm.rfind(':') {
        let dims: Vec<&str> = wm[pos + 1..].trim().split('x').collect();
        if dims.len() == 2 {
            width = dims[0].trim().parse().unwrap_or(1080);
            height = dims[1].trim().parse().unwrap_or(2400);
        }
    }

    let codecs_raw = get("CODECS").to_lowercase();
    let mut c = vec![];
    if codecs_raw.contains("avc") { c.push("H.264"); }
    if codecs_raw.contains("hevc") { c.push("H.265"); }
    let codecs = if c.is_empty() { "H.264".into() } else { c.join(" / ") };

    DeviceInfo {
        serial: serial.to_string(),
        model,
        market_name,
        brand,
        android: get("AND"),
        sdk: get("SDK"),
        chipset,
        ram,
        battery,
        temp_c,
        refresh_hz,
        width,
        height,
        codecs,
        usb: if serial.contains(':') { "Wi-Fi · ADB".into() } else { "USB · ADB".into() },
    }
}

pub fn usb_to_wifi(serial: &str, port: u16) -> (bool, String, String) {
    let route = shell(serial, "ip route");
    let ip = route
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[0] == "src")
        .map(|w| w[1].to_string())
        .unwrap_or_default();
    if ip.is_empty() {
        return (false, String::new(), "Could not detect Wi-Fi IP".into());
    }
    let _ = run_adb(&["-s", serial, "tcpip", &port.to_string()]);
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let target = format!("{ip}:{port}");
    let out = run_adb(&["connect", &target]).unwrap_or_default();
    let ok = out.to_lowercase().contains("connected");
    (ok, if ok { target } else { String::new() }, out.trim().to_string())
}

pub fn connect_wifi(addr: &str) -> (bool, String) {
    let target = if addr.contains(':') { addr.to_string() } else { format!("{addr}:5555") };
    let out = run_adb(&["connect", &target]).unwrap_or_default();
    let low = out.to_lowercase();
    let ok = (low.contains("connected to") || low.contains("already connected"))
        && !low.contains("cannot")
        && !low.contains("failed");
    let msg = if ok {
        out.trim().to_string()
    } else if low.contains("10060") || low.contains("timed out") {
        "Timed out — router AP Isolation or VPN may be blocking PC <-> Phone.".into()
    } else {
        out.trim().to_string()
    };
    (ok, msg)
}

pub fn disconnect_wifi(addr: &str) {
    let target = if addr.contains(':') { addr.to_string() } else { format!("{addr}:5555") };
    let _ = run_adb(&["disconnect", &target]);
}

pub fn pair_wifi(addr: &str, code: &str) -> (bool, String) {
    let out = run_adb(&["pair", addr.trim(), code.trim()]).unwrap_or_default();
    let ok = out.to_lowercase().contains("successfully paired");
    (ok, out.trim().to_string())
}

pub fn mdns_scan() -> Option<String> {
    let out = run_adb(&["mdns", "services"]).unwrap_or_default();
    let mut fallback = None;
    for line in out.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts.last().is_some_and(|a| a.contains(':')) {
            let addr = parts.last().unwrap().to_string();
            if parts[1].contains("connect") {
                return Some(addr);
            }
            if fallback.is_none() {
                fallback = Some(addr);
            }
        }
    }
    fallback
}

pub fn find_scrcpy_client_rect(title: &str) -> Option<(i32, i32, i32, i32)> {
    find_scrcpy_hwnd_and_rect(title, false).map(|(_, r)| r)
}

pub fn focus_scrcpy_window(title: &str) -> Option<(i32, i32, i32, i32)> {
    find_scrcpy_hwnd_and_rect(title, true).map(|(_, r)| r)
}

fn find_scrcpy_hwnd_and_rect(title: &str, focus: bool) -> Option<(HWND, (i32, i32, i32, i32))> {
    struct Ctx<'a> {
        title: &'a str,
        found: Option<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx<'_>);
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut tbuf = [0u16; 128];
        let tlen = GetWindowTextW(hwnd, &mut tbuf);
        let t = String::from_utf16_lossy(&tbuf[..tlen as usize]);
        if t != ctx.title {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cbuf);
        let c = String::from_utf16_lossy(&cbuf[..clen as usize]);
        if c.starts_with("SDL") {
            ctx.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    unsafe {
        let mut ctx = Ctx { title, found: None };
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx<'_> as isize));
        let hwnd = ctx.found?;
        if focus {
            let _ = SetForegroundWindow(hwnd);
        }
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc).ok()?;
        let mut pt = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut pt).as_bool() {
            return None;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w < 100 || h < 100 || w > 7680 || h > 4320 {
            return None;
        }
        Some((hwnd, (pt.x, pt.y, w, h)))
    }
}

pub fn send_main_window_behind_game() {
    struct Ctx {
        main_hwnd: Option<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut tbuf = [0u16; 64];
        let tlen = GetWindowTextW(hwnd, &mut tbuf);
        if String::from_utf16_lossy(&tbuf[..tlen as usize]) != "Offline" {
            return BOOL(1);
        }
        let mut cbuf = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cbuf);
        let cls = String::from_utf16_lossy(&cbuf[..clen as usize]);
        // Main egui/winit window is NOT an SDL window
        if !cls.starts_with("SDL") {
            ctx.main_hwnd = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    unsafe {
        let mut ctx = Ctx { main_hwnd: None };
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
        if let Some(hwnd) = ctx.main_hwnd {
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    let _ = focus_scrcpy_window("Offline");
}

pub fn make_window_translucent(title: &str, alpha: u8) -> bool {
    let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let Ok(hwnd) = FindWindowW(None, PCWSTR(wide.as_ptr())) else {
            return false;
        };
        if hwnd.0.is_null() {
            return false;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if (ex as u32 & WS_EX_LAYERED.0) == 0 {
            SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as i32);
        }
        SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA).is_ok()
    }
}

pub fn apply_scrcpy_icon(pid: u32) -> bool {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let ico = PathBuf::from(&base).join("Offline").join("offline.ico");
    if !ico.is_file() {
        return false;
    }
    let wide: Vec<u16> = ico.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    struct Ctx {
        pid: u32,
        targets: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut wpid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut wpid));
        if wpid == ctx.pid {
            ctx.targets.push(hwnd);
        }
        BOOL(1)
    }
    unsafe {
        let mut ctx = Ctx { pid, targets: vec![] };
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
        if ctx.targets.is_empty() {
            return false;
        }
        let Ok(hicon) = LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, 0, 0, LR_LOADFROMFILE) else {
            return false;
        };
        for hwnd in ctx.targets {
            SetClassLongPtrW(hwnd, GCLP_HICON, hicon.0 as isize);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, hicon.0 as isize);
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(hicon.0 as isize));
            let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(hicon.0 as isize));
        }
        true
    }
}

pub fn send_keyevent(serial: &str, keycode: u32) {
    let s = serial.to_string();
    std::thread::spawn(move || {
        let _ = run_adb(&["-s", &s, "shell", "input", "keyevent", &keycode.to_string()]);
    });
}

pub fn set_animation_boost(serial: &str, enable: bool) {
    let s = serial.to_string();
    let val = if enable { "0" } else { "1" };
    std::thread::spawn(move || {
        let cmd = format!(
            "settings put global window_animation_scale {val}; \
             settings put global transition_animation_scale {val}; \
             settings put global animator_duration_scale {val}"
        );
        let _ = run_adb(&["-s", &s, "shell", &cmd]);
    });
}

pub fn boost_android_game(serial: &str) -> String {
    let cmd = "pm trim-caches 256M 2>/dev/null; echo OK";
    match run_adb(&["-s", serial, "shell", cmd]) {
        Ok(out) if out.contains("OK") => "Cache trimmed for smoother FPS".into(),
        _ => "Game Boost finished".into(),
    }
}

pub fn set_display_aspect_16_9(serial: &str, mode: &str) {
    let cmd = match mode {
        "1080p" => "wm size 1080x1920",
        "720p" => "wm size 720x1280",
        _ => "wm size reset",
    };
    let _ = run_adb(&["-s", serial, "shell", cmd]);
}

pub fn reset_display_size(serial: &str) {
    let s = serial.to_string();
    std::thread::spawn(move || {
        let _ = run_adb(&["-s", &s, "shell", "wm size reset"]);
    });
}

pub fn capture_screenshot(serial: &str) -> String {
    let pics = std::env::var("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Pictures").join("Offline"))
        .unwrap_or_else(|_| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&pics);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = pics.join(format!("shot_{ts}.png"));
    let out = Command::new(find_adb())
        .args(["-s", serial, "exec-out", "screencap", "-p"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) if o.status.success() && o.stdout.len() > 128 => {
            if std::fs::write(&dest, &o.stdout).is_ok() {
                format!("Saved {}", dest.file_name().unwrap_or_default().to_string_lossy())
            } else {
                "Screenshot write failed".into()
            }
        }
        _ => "Screenshot failed".into(),
    }
}

pub fn install_apk(serial: &str, path: &std::path::Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let p_str = path.to_string_lossy().to_string();
    match run_adb(&["-s", serial, "install", "-r", &p_str]) {
        Ok(out) if out.contains("Success") => format!("Installed {name}"),
        Ok(out) => format!("Install failed: {}", out.lines().next().unwrap_or("error")),
        Err(e) => format!("Install error: {e}"),
    }
}

pub fn push_file_to_phone(serial: &str, path: &std::path::Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let p_str = path.to_string_lossy().to_string();
    match run_adb(&["-s", serial, "push", &p_str, "/sdcard/Download/"]) {
        Ok(out) if !out.to_lowercase().contains("error") => format!("Sent {name} -> Download/"),
        Ok(out) => format!("Transfer failed: {}", out.lines().next().unwrap_or("error")),
        Err(e) => format!("Transfer error: {e}"),
    }
}

pub fn start_recording(
    serial: &str,
    max_size: u32,
    max_fps: u32,
    bitrate: &str,
    audio: bool,
) -> std::io::Result<(Child, PathBuf)> {
    let vids = std::env::var("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Videos").join("Offline"))
        .unwrap_or_else(|_| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&vids);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = vids.join(format!("rec_{ts}.mp4"));
    let dest_s = dest.to_string_lossy().to_string();
    let fps_s = max_fps.to_string();
    let size_s = max_size.to_string();

    let exe = find_scrcpy();
    let mut args = vec![
        "-s", serial,
        "--no-playback",
        "--no-control",
        "--max-fps", &fps_s,
        "--record", &dest_s,
    ];
    if max_size > 0 {
        args.extend(["--max-size", &size_s]);
    }
    if !bitrate.is_empty() {
        args.extend(["--video-bit-rate", bitrate]);
    }
    if !audio {
        args.push("--no-audio");
    }
    let child = Command::new(&exe)
        .args(&args)
        .current_dir(exe.parent().unwrap_or(&PathBuf::from(".")))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    Ok((child, dest))
}

pub fn stop_recording(mut child: Child) {
    let pid = child.id().to_string();
    // Graceful close so MP4 container finalizes cleanly
    let _ = Command::new("taskkill")
        .args(["/PID", &pid])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    for _ in 0..15 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
}

pub fn check_latest_release(current_tag: &str) -> Option<String> {
    let out = Command::new("curl.exe")
        .args([
            "-sL",
            "--max-time",
            "4",
            "-H",
            "User-Agent: OFFLINEE-PC2Phone",
            "https://api.github.com/repos/ashikurbijoy3043/OFFLINEE-PC2Phone/releases/latest",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let key = "\"tag_name\"";
    let idx = txt.find(key)?;
    let rest = &txt[idx + key.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let body = after.strip_prefix('"')?;
    let end = body.find('"')?;
    let tag = body[..end].trim().to_string();
    if !tag.is_empty() && tag != current_tag {
        Some(tag)
    } else {
        None
    }
}

pub fn open_url(url: &str) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// Checks Windows PnP USB devices to see if an Android/MTP phone is plugged in without ADB enabled yet.
pub fn detect_unconfigured_usb_phone() -> Option<String> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.Class -in @('WPD','AndroidUsbDeviceClass','USBDevice') -and $_.FriendlyName -notmatch 'Hub|Root|Host|Mouse|Keyboard|Audio|Camera|Bluetooth' } | Select-Object -First 1 -ExpandProperty FriendlyName",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

pub fn qr_pair_step(service: &str, pass: &str) -> Option<(bool, String)> {
    let out = run_adb(&["mdns", "services"]).ok()?;
    for line in out.lines() {
        if line.contains(service) && line.contains("_adb-tls-pairing._tcp") {
            if let Some(addr) = line.split_whitespace().last() {
                if addr.contains(':') {
                    let (ok, msg) = pair_wifi(addr, pass);
                    if ok {
                        if let Some(conn_addr) = mdns_scan() {
                            let (cok, cmsg) = connect_wifi(&conn_addr);
                            if cok {
                                return Some((true, conn_addr));
                            }
                            return Some((false, cmsg));
                        }
                    }
                    return Some((false, msg));
                }
            }
        }
    }
    None
}

pub fn list_video_encoders(serial: &str) -> Vec<String> {
    let exe = find_scrcpy();
    let out = Command::new(&exe)
        .args(["-s", serial, "--list-encoders"])
        .current_dir(exe.parent().unwrap_or(&PathBuf::from(".")))
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let mut list = Vec::new();
    if let Ok(o) = out {
        let txt = format!(
            "{}\n{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        for line in txt.lines() {
            if let Some(idx) = line.find("--video-encoder=") {
                let name = line[idx + 16..].trim().trim_matches('\'').trim_matches('"').to_string();
                if !name.is_empty() && !list.contains(&name) {
                    list.push(name);
                }
            }
        }
    }
    list
}

#[allow(clippy::too_many_arguments)]
pub fn launch_scrcpy(
    serial: &str,
    phone_only: bool,
    screen_off: bool,
    max_fps: u32,
    max_size: u32,
    bitrate: &str,
    codec: &str,
    audio: bool,
    no_mipmaps: bool,
    video_encoder: &str,
    low_latency_codec: bool,
    no_control: bool,
    fullscreen: bool,
    virtual_display: &str,
    virtual_dpi: u16,
) -> std::io::Result<Child> {
    let exe = find_scrcpy();
    let rt_dir = crate::bundle::ensure_runtime();
    let alias = rt_dir.join("Offline Display.exe");
    let launch_exe = {
        let src_in_rt = rt_dir.join("scrcpy.exe");
        let src = if src_in_rt.is_file() { &src_in_rt } else { &exe };
        if !alias.is_file() {
            if std::fs::copy(src, &alias).is_ok() {
                crate::bundle::patch_exe_icon(&alias);
            }
        } else {
            // Ensure existing copy has our yellow-ring icon patched
            crate::bundle::patch_exe_icon(&alias);
        }
        if alias.is_file() { alias } else { exe.clone() }
    };
    let fps_s = max_fps.to_string();
    let size_s = max_size.to_string();
    let vd_arg = match virtual_display {
        "1080p" => {
            if virtual_dpi > 0 {
                format!("--new-display=1920x1080/{virtual_dpi}")
            } else {
                "--new-display=1920x1080".into()
            }
        }
        "720p" => {
            if virtual_dpi > 0 {
                format!("--new-display=1280x720/{virtual_dpi}")
            } else {
                "--new-display=1280x720".into()
            }
        }
        _ => String::new(),
    };
    let mut args = vec![
        "-s", serial,
        "--window-title", "Offline",
        "--max-fps", &fps_s,
        "--disable-screensaver",
        "--render-driver=direct3d11",
    ];
    if !no_control {
        args.push("--stay-awake");
    }
    if phone_only {
        args.extend(["--no-video", "--no-audio"]);
    } else {
        if !vd_arg.is_empty() {
            args.push(&vd_arg);
            args.push("--display-ime-policy=local");
        }
        if no_control {
            args.push("--no-control");
        }
        if fullscreen {
            args.push("--fullscreen");
        }
        if max_size > 0 && vd_arg.is_empty() {
            args.extend(["--max-size", &size_s]);
        }
        if !bitrate.is_empty() {
            args.extend(["--video-bit-rate", bitrate]);
        }
        if !codec.is_empty() {
            args.extend(["--video-codec", codec]);
        }
        if !video_encoder.is_empty() {
            args.extend(["--video-encoder", video_encoder]);
        }
        if low_latency_codec {
            args.push("--video-codec-options=low-latency=1,priority=0");
        }
        if no_mipmaps {
            args.push("--no-mipmaps");
        }
        if !audio {
            args.push("--no-audio");
        } else {
            args.push("--audio-buffer=30");
        }
        if screen_off && !no_control && vd_arg.is_empty() {
            args.push("--turn-screen-off");
        }
    }
    Command::new(&launch_exe)
        .args(&args)
        .current_dir(launch_exe.parent().unwrap_or(&PathBuf::from(".")))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | ABOVE_NORMAL_PRIORITY_CLASS)
        .spawn()
}
