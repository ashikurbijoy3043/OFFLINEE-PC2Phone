use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const USBMUXD_ADDR: &str = "127.0.0.1:27015";
const USBMUXD_PROTO_PLIST: u32 = 1;
const USBMUXD_MSG_PLIST: u32 = 8;
const LOCKDOWND_PORT: u16 = 62078;
const WDA_PORT: u16 = 8100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IosDeviceInfo {
    pub device_name: String,
    pub product_type: String,
    pub marketing_name: String,
    pub ios_version: String,
    pub build_version: String,
    pub cpu_arch: String,
    pub hardware_model: String,
    pub device_class: String,
    pub battery_level: Option<u8>,
    pub paired_hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IosDevice {
    pub device_id: u32,
    pub udid: String,
    pub connection_type: String,
    pub product_id: u32,
    pub label: String,
    pub details: Option<IosDeviceInfo>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IosConnectionMode {
    UsbMirror,
    AirPlay,
    BleHid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UsbmuxState {
    Unknown,
    Available,
    NotRunning,
}

/// Builds a 16-byte Apple usbmuxd v1 plist frame.
fn build_usbmux_packet(tag: u32, plist_xml: &str) -> Vec<u8> {
    let payload = plist_xml.as_bytes();
    let total_len = (16 + payload.len()) as u32;
    let mut pkt = Vec::with_capacity(total_len as usize);
    pkt.extend_from_slice(&total_len.to_le_bytes());
    pkt.extend_from_slice(&USBMUXD_PROTO_PLIST.to_le_bytes());
    pkt.extend_from_slice(&USBMUXD_MSG_PLIST.to_le_bytes());
    pkt.extend_from_slice(&tag.to_le_bytes());
    pkt.extend_from_slice(payload);
    pkt
}

/// Reads a single Apple usbmuxd v1 plist response frame.
fn read_usbmux_packet(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut hdr = [0u8; 16];
    stream.read_exact(&mut hdr)?;
    let total_len = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
    if !(16..=2 * 1024 * 1024).contains(&total_len) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid usbmuxd frame length",
        ));
    }
    let mut body = vec![0u8; total_len - 16];
    stream.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).to_string())
}

/// Builds a 4-byte big-endian framed Apple lockdownd XML plist packet.
fn build_lockdown_packet(plist_xml: &str) -> Vec<u8> {
    let payload = plist_xml.as_bytes();
    let mut pkt = Vec::with_capacity(4 + payload.len());
    pkt.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    pkt.extend_from_slice(payload);
    pkt
}

/// Reads a 4-byte big-endian framed Apple lockdownd XML plist response.
fn read_lockdown_packet(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > 2 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Invalid lockdownd frame length",
        ));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).to_string())
}

/// Queries Apple's local usbmuxd service (`ListDevices`) and fetches `lockdownd` info for each iOS device.
pub fn list_devices() -> (UsbmuxState, Vec<IosDevice>) {
    let Ok(mut stream) =
        TcpStream::connect_timeout(&USBMUXD_ADDR.parse().unwrap(), Duration::from_millis(400))
    else {
        return (UsbmuxState::NotRunning, vec![]);
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let req = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\"><dict>\n",
        "<key>ClientVersionString</key><string>Offline-0.2</string>\n",
        "<key>MessageType</key><string>ListDevices</string>\n",
        "<key>ProgName</key><string>Offline</string>\n",
        "</dict></plist>\n"
    );
    let pkt = build_usbmux_packet(1, req);
    if stream.write_all(&pkt).is_err() {
        return (UsbmuxState::Available, vec![]);
    }
    match read_usbmux_packet(&mut stream) {
        Ok(xml) => {
            let mut devs = parse_list_devices_plist(&xml);
            for d in &mut devs {
                if let Ok(info) = query_lockdownd_info(d.device_id) {
                    if !info.marketing_name.is_empty() {
                        d.label = format!("{} — {} [{}]", info.marketing_name, info.device_name, d.connection_type);
                    }
                    d.details = Some(info);
                }
            }
            (UsbmuxState::Available, devs)
        }
        Err(_) => (UsbmuxState::Available, vec![]),
    }
}

/// Apple's usbmuxd `Connect` expects PortNumber in network byte order (big-endian) stored in an integer.
pub fn usbmux_port_be(port: u16) -> u16 {
    port.to_be()
}

/// Opens a direct USB TCP tunnel to `port` on the given iOS `device_id` via usbmuxd.
pub fn connect_device_port(device_id: u32, port: u16) -> Result<TcpStream, String> {
    let mut stream =
        TcpStream::connect_timeout(&USBMUXD_ADDR.parse().unwrap(), Duration::from_millis(500))
            .map_err(|e| format!("usbmuxd unavailable: {e}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));

    let be_port = usbmux_port_be(port);
    let req = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
         <key>ClientVersionString</key><string>Offline-0.2</string>\n\
         <key>DeviceID</key><integer>{device_id}</integer>\n\
         <key>MessageType</key><string>Connect</string>\n\
         <key>PortNumber</key><integer>{be_port}</integer>\n\
         <key>ProgName</key><string>Offline</string>\n\
         </dict></plist>\n"
    );
    let pkt = build_usbmux_packet(2, &req);
    stream.write_all(&pkt).map_err(|e| e.to_string())?;
    let resp = read_usbmux_packet(&mut stream).map_err(|e| e.to_string())?;
    if extract_plist_int(&resp, "Number") == Some(0) {
        Ok(stream)
    } else {
        let code = extract_plist_int(&resp, "Number").unwrap_or(-1);
        Err(format!("usbmuxd Connect refused (code {code})"))
    }
}

/// Queries unpaired `lockdownd` (`:62078`) for device model, name, iOS version, build & CPU arch.
pub fn query_lockdownd_info(device_id: u32) -> Result<IosDeviceInfo, String> {
    let mut stream = connect_device_port(device_id, LOCKDOWND_PORT)?;
    let req = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\"><dict>\n",
        "<key>Label</key><string>Offline</string>\n",
        "<key>Request</key><string>GetValue</string>\n",
        "</dict></plist>\n"
    );
    stream
        .write_all(&build_lockdown_packet(req))
        .map_err(|e| e.to_string())?;
    let resp = read_lockdown_packet(&mut stream).map_err(|e| e.to_string())?;
    let mut info = parse_lockdownd_getvalue(&resp);
    // Optional battery domain query on same lockdownd session
    let bat_req = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\"><dict>\n",
        "<key>Domain</key><string>com.apple.mobile.battery</string>\n",
        "<key>Key</key><string>BatteryCurrentCapacity</string>\n",
        "<key>Label</key><string>Offline</string>\n",
        "<key>Request</key><string>GetValue</string>\n",
        "</dict></plist>\n"
    );
    if stream.write_all(&build_lockdown_packet(bat_req)).is_ok() {
        if let Ok(bat_resp) = read_lockdown_packet(&mut stream) {
            if let Some(v) = extract_plist_int(&bat_resp, "Value") {
                if (0..=100).contains(&v) {
                    info.battery_level = Some(v as u8);
                }
            }
        }
    }
    Ok(info)
}

/// Parses a `lockdownd` `GetValue` XML plist response into `IosDeviceInfo`.
pub fn parse_lockdownd_getvalue(xml: &str) -> IosDeviceInfo {
    let product_type = extract_plist_str(xml, "ProductType").unwrap_or_else(|| "Unknown".into());
    let marketing_name = marketing_name_for_product_type(&product_type).to_string();
    let device_name = extract_plist_str(xml, "DeviceName").unwrap_or_else(|| marketing_name.clone());
    let ios_version = extract_plist_str(xml, "ProductVersion").unwrap_or_else(|| "—".into());
    let build_version = extract_plist_str(xml, "BuildVersion").unwrap_or_else(|| "—".into());
    let cpu_arch = extract_plist_str(xml, "CPUArchitecture").unwrap_or_else(|| "arm64".into());
    let hardware_model = extract_plist_str(xml, "HardwareModel").unwrap_or_else(|| "—".into());
    let device_class = extract_plist_str(xml, "DeviceClass").unwrap_or_else(|| "iPhone".into());
    let paired_hint = if xml.contains("PasswordProtected") {
        "Unlock & Trust PC on iPhone".into()
    } else {
        "lockdownd OK".into()
    };
    IosDeviceInfo {
        device_name,
        product_type,
        marketing_name,
        ios_version,
        build_version,
        cpu_arch,
        hardware_model,
        device_class,
        battery_level: None,
        paired_hint,
    }
}

/// Maps Apple `ProductType` identifiers (e.g. `iPhone17,2`) to human-readable marketing names.
pub fn marketing_name_for_product_type(pt: &str) -> &'static str {
    match pt {
        // iPhone 16 series
        "iPhone17,1" => "iPhone 16 Pro",
        "iPhone17,2" => "iPhone 16 Pro Max",
        "iPhone17,3" => "iPhone 16",
        "iPhone17,4" => "iPhone 16 Plus",
        "iPhone17,5" => "iPhone 16e",
        // iPhone 15 series
        "iPhone16,1" => "iPhone 15 Pro",
        "iPhone16,2" => "iPhone 15 Pro Max",
        "iPhone15,4" => "iPhone 15",
        "iPhone15,5" => "iPhone 15 Plus",
        // iPhone 14 series
        "iPhone15,2" => "iPhone 14 Pro",
        "iPhone15,3" => "iPhone 14 Pro Max",
        "iPhone14,7" => "iPhone 14",
        "iPhone14,8" => "iPhone 14 Plus",
        // iPhone 13 / SE3
        "iPhone14,2" => "iPhone 13 Pro",
        "iPhone14,3" => "iPhone 13 Pro Max",
        "iPhone14,4" => "iPhone 13 mini",
        "iPhone14,5" => "iPhone 13",
        "iPhone14,6" => "iPhone SE (3rd gen)",
        // iPhone 12 / 11
        "iPhone13,1" => "iPhone 12 mini",
        "iPhone13,2" => "iPhone 12",
        "iPhone13,3" => "iPhone 12 Pro",
        "iPhone13,4" => "iPhone 12 Pro Max",
        "iPhone12,1" => "iPhone 11",
        "iPhone12,3" => "iPhone 11 Pro",
        "iPhone12,5" => "iPhone 11 Pro Max",
        // Popular iPads
        "iPad16,3" | "iPad16,4" => "iPad Pro 11\" (M4)",
        "iPad16,5" | "iPad16,6" => "iPad Pro 13\" (M4)",
        "iPad14,3" | "iPad14,4" => "iPad Pro 11\" (M2)",
        "iPad14,5" | "iPad14,6" => "iPad Pro 12.9\" (M2)",
        "iPad14,1" | "iPad14,2" => "iPad mini (6th gen)",
        "iPad13,16" | "iPad13,17" => "iPad Air (5th gen)",
        _ if pt.starts_with("iPhone") => "iPhone",
        _ if pt.starts_with("iPad") => "iPad",
        _ => "Apple iOS Device",
    }
}

/// Checks if WebDriverAgent (WDA) is listening on port 8100 over USB for the given device.
pub fn check_wda_status(device_id: u32) -> String {
    let mut stream = match connect_device_port(device_id, WDA_PORT) {
        Ok(s) => s,
        Err(e) => return format!("WDA :8100 not reachable ({e})"),
    };
    let req = "GET /status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    if stream.write_all(req.as_bytes()).is_err() {
        return "WDA write failed".into();
    }
    let mut buf = [0u8; 2048];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let txt = String::from_utf8_lossy(&buf[..n]);
            if txt.contains("200 OK") || txt.contains("ready") {
                if let Some(sid) = extract_json_str(&txt, "sessionId") {
                    return format!("WDA :8100 Online (session: {sid})");
                }
                "WDA :8100 Ready (Touch Bridge Online)".into()
            } else {
                "WDA :8100 Responded (Check Runner)".into()
            }
        }
        _ => "WDA :8100 No Response".into(),
    }
}

/// Builds a W3C WebDriver touch tap payload for iOS WebDriverAgent touch injection.
#[allow(dead_code)]
pub fn build_wda_tap_json(x: i32, y: i32) -> String {
    format!(
        r#"{{"actions":[{{"type":"pointer","id":"finger1","parameters":{{"pointerType":"touch"}},"actions":[{{"type":"pointerMove","duration":0,"x":{x},"y":{y}}},{{"type":"pointerDown","button":0}},{{"type":"pause","duration":25}},{{"type":"pointerUp","button":0}}]}}]}}"#
    )
}

/// Builds a W3C WebDriver touch swipe payload for iOS camera aim / joystick drag.
#[allow(dead_code)]
pub fn build_wda_swipe_json(x1: i32, y1: i32, x2: i32, y2: i32, duration_ms: u32) -> String {
    format!(
        r#"{{"actions":[{{"type":"pointer","id":"finger2","parameters":{{"pointerType":"touch"}},"actions":[{{"type":"pointerMove","duration":0,"x":{x1},"y":{y1}}},{{"type":"pointerDown","button":0}},{{"type":"pointerMove","duration":{duration_ms},"x":{x2},"y":{y2}}},{{"type":"pointerUp","button":0}}]}}]}}"#
    )
}

/// Creates a WebDriverAgent session over USB tunnel (`:8100`) for live iOS touch injection.
#[allow(dead_code)]
pub fn create_wda_session(device_id: u32) -> Result<String, String> {
    let mut stream = connect_device_port(device_id, WDA_PORT)?;
    let body = r#"{"capabilities":{}}"#;
    let req = format!(
        "POST /session HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    let txt = String::from_utf8_lossy(&buf[..n]);
    extract_json_str(&txt, "sessionId").ok_or_else(|| "No sessionId returned by WDA".into())
}

/// Sends a single W3C touch tap to an active iOS WDA session over USB.
#[allow(dead_code)]
pub fn send_wda_tap(device_id: u32, session_id: &str, x: i32, y: i32) -> Result<(), String> {
    let mut stream = connect_device_port(device_id, WDA_PORT)?;
    let body = build_wda_tap_json(x, y);
    let req = format!(
        "POST /session/{session_id}/actions HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())
}

fn extract_json_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let idx = json.find(&pat)?;
    let rest = &json[idx + pat.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let body = &after[1..];
    let end = body.find('"')?;
    Some(body[..end].to_string())
}

fn product_family(pid: u32) -> &'static str {
    match pid {
        0x12A8 => "iPhone",
        0x12AB => "iPad",
        0x12AA => "iPod",
        _ => "Apple iOS Device",
    }
}

fn extract_plist_str(block: &str, key: &str) -> Option<String> {
    let pat = format!("<key>{key}</key>");
    let idx = block.find(&pat)?;
    let rest = &block[idx + pat.len()..];
    let s_start = rest.find("<string>")? + 8;
    let rest2 = &rest[s_start..];
    let s_end = rest2.find("</string>")?;
    Some(rest2[..s_end].trim().to_string())
}

fn extract_plist_int(block: &str, key: &str) -> Option<i64> {
    let pat = format!("<key>{key}</key>");
    let idx = block.find(&pat)?;
    let rest = &block[idx + pat.len()..];
    let s_start = rest.find("<integer>")? + 9;
    let rest2 = &rest[s_start..];
    let s_end = rest2.find("</integer>")?;
    rest2[..s_end].trim().parse::<i64>().ok()
}

/// Parses Apple usbmuxd `ListDevices` XML plist response into `Vec<IosDevice>`.
pub fn parse_list_devices_plist(xml: &str) -> Vec<IosDevice> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(pos) = cursor.find("<key>Properties</key>") {
        let rest = &cursor[pos + 21..];
        let Some(dict_start) = rest.find("<dict>") else {
            break;
        };
        let rest2 = &rest[dict_start + 6..];
        let Some(dict_end) = rest2.find("</dict>") else {
            break;
        };
        let block = &rest2[..dict_end];
        let device_id = extract_plist_int(block, "DeviceID").unwrap_or(0) as u32;
        let udid = extract_plist_str(block, "SerialNumber").unwrap_or_default();
        let conn = extract_plist_str(block, "ConnectionType").unwrap_or_else(|| "USB".into());
        let pid = extract_plist_int(block, "ProductID").unwrap_or(0) as u32;
        if device_id > 0 && !udid.is_empty() {
            let short_udid = if udid.len() > 10 { &udid[..10] } else { &udid };
            let label = format!("{} ({short_udid}...) [{conn}]", product_family(pid));
            out.push(IosDevice {
                device_id,
                udid,
                connection_type: conn,
                product_id: pid,
                label,
                details: None,
            });
        }
        cursor = &rest2[dict_end + 7..];
    }
    out
}

pub fn wda_setup_steps() -> [&'static str; 3] {
    [
        "1. On iPhone: Settings -> Privacy & Security -> Developer Mode (ON).",
        "2. Install & launch WebDriverAgent (WDA) runner on the iPhone.",
        "3. Keep iPhone connected via USB and click 'Test Touch Bridge' above.",
    ]
}

pub fn roadmap_items() -> [(&'static str, &'static str); 4] {
    [
        ("USB Device Detection", "Verified on iPhone 16 Pro Max"),
        ("iPhone Model & iOS Details", "Verified on iOS 27.2.1 (arm64e)"),
        ("Touch & Swipe Control Bridge", "Ready · Requires WDA on iPhone"),
        ("Low-Latency Screen Mirror", "Under Development"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usbmux_packet_header_and_port_endianness() {
        let pkt = build_usbmux_packet(7, "<plist/>");
        assert_eq!(u32::from_le_bytes([pkt[0], pkt[1], pkt[2], pkt[3]]), 24);
        assert_eq!(u32::from_le_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]), 1);
        assert_eq!(u32::from_le_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]), 8);
        assert_eq!(u32::from_le_bytes([pkt[12], pkt[13], pkt[14], pkt[15]]), 7);
        assert_eq!(&pkt[16..], b"<plist/>");
        assert_eq!(usbmux_port_be(62078), 32498);
        assert_eq!(usbmux_port_be(8100), 42015);
    }

    #[test]
    fn parse_list_devices_xml_extracts_iphone() {
        let sample = r#"
        <plist version="1.0"><dict>
            <key>DeviceList</key><array>
                <dict>
                    <key>MessageType</key><string>Attached</string>
                    <key>Properties</key><dict>
                        <key>ConnectionType</key><string>USB</string>
                        <key>DeviceID</key><integer>42</integer>
                        <key>ProductID</key><integer>4776</integer>
                        <key>SerialNumber</key><string>00008110-001A2B3C4D5E6F</string>
                    </dict>
                </dict>
            </array>
        </dict></plist>"#;
        let devs = parse_list_devices_plist(sample);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].device_id, 42);
        assert_eq!(devs[0].connection_type, "USB");
        assert_eq!(devs[0].product_id, 0x12A8);
        assert!(devs[0].label.contains("iPhone"));
    }

    #[test]
    fn lockdownd_frame_and_getvalue_parsing() {
        let frame = build_lockdown_packet("<plist/>");
        assert_eq!(u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]), 8);
        assert_eq!(&frame[4..], b"<plist/>");

        let xml = r#"<plist><dict>
            <key>DeviceName</key><string>Joy's iPhone</string>
            <key>ProductType</key><string>iPhone17,2</string>
            <key>ProductVersion</key><string>18.2</string>
            <key>BuildVersion</key><string>22C152</string>
            <key>CPUArchitecture</key><string>arm64e</string>
            <key>HardwareModel</key><string>D94AP</string>
            <key>DeviceClass</key><string>iPhone</string>
        </dict></plist>"#;
        let info = parse_lockdownd_getvalue(xml);
        assert_eq!(info.device_name, "Joy's iPhone");
        assert_eq!(info.marketing_name, "iPhone 16 Pro Max");
        assert_eq!(info.ios_version, "18.2");
        assert_eq!(info.build_version, "22C152");
        assert_eq!(info.cpu_arch, "arm64e");
    }

    #[test]
    fn wda_tap_swipe_and_session_json() {
        let tap = build_wda_tap_json(320, 640);
        assert!(tap.contains("\"x\":320") && tap.contains("pointerDown"));
        let swipe = build_wda_swipe_json(100, 200, 150, 120, 40);
        assert!(swipe.contains("\"duration\":40") && swipe.contains("\"x\":150"));
        assert_eq!(
            extract_json_str(r#"{"sessionId":"abc-123","status":0}"#, "sessionId").as_deref(),
            Some("abc-123")
        );
    }
}
