use crate::adb::{find_adb, find_scrcpy_server, run_adb, shell};
use crate::logger;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SCRCPY_VERSION: &str = "5.0.1";

#[derive(Clone)]
pub struct TouchInjector {
    adb_path: std::path::PathBuf,
    serial: String,
    virtual_display: bool,
    display_id: Arc<AtomicU16>,
    pub width: Arc<AtomicU16>,
    pub height: Arc<AtomicU16>,
    tx: SyncSender<[u8; 32]>,
    connected: Arc<AtomicBool>,
    srv_proc: Arc<Mutex<Option<Child>>>,
    port: Arc<AtomicU16>,
    closed: Arc<AtomicBool>,
}

impl TouchInjector {
    pub fn new(serial: &str, w: u16, h: u16, virtual_display: bool) -> Self {
        let (tx, rx) = sync_channel::<[u8; 32]>(128);
        let inj = Self {
            adb_path: find_adb(),
            serial: serial.to_string(),
            virtual_display,
            display_id: Arc::new(AtomicU16::new(0)),
            width: Arc::new(AtomicU16::new(w.max(1))),
            height: Arc::new(AtomicU16::new(h.max(1))),
            tx,
            connected: Arc::new(AtomicBool::new(false)),
            srv_proc: Arc::new(Mutex::new(None)),
            port: Arc::new(AtomicU16::new(0)),
            closed: Arc::new(AtomicBool::new(false)),
        };
        if !virtual_display {
            let clone_ori = inj.clone();
            std::thread::spawn(move || clone_ori.refresh_orientation());
        }
        let clone_srv = inj.clone();
        std::thread::spawn(move || clone_srv.start_binary_server(rx));
        inj
    }

    pub fn refresh_orientation(&self) {
        if self.virtual_display {
            return;
        }
        let out = shell(&self.serial, "dumpsys display | grep -m1 mOverrideDisplayInfo");
        if let Some(idx) = out.find("real ") {
            let sub = &out[idx + 5..];
            if let Some(end) = sub.find(',') {
                let parts: Vec<&str> = sub[..end].split('x').collect();
                if parts.len() == 2 {
                    if let (Ok(rw), Ok(rh)) = (parts[0].trim().parse::<u16>(), parts[1].trim().parse::<u16>()) {
                        self.width.store(rw.max(1), Ordering::Relaxed);
                        self.height.store(rh.max(1), Ordering::Relaxed);
                        logger::log("INJ", format!("Orientation {}x{}", rw, rh));
                    }
                }
            }
        }
    }

    fn detect_virtual_display(&self) -> u16 {
        for _ in 0..12 {
            if self.closed.load(Ordering::Relaxed) {
                return 0;
            }
            let out = shell(&self.serial, "dumpsys display | grep -E 'mDisplayId=|scrcpy|real '");
            let mut last_id = 0u16;
            let mut found_scrcpy = false;
            for line in out.lines() {
                if let Some(idx) = line.find("mDisplayId=") {
                    let rest = &line[idx + 11..];
                    let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(id) = num.parse::<u16>() {
                        last_id = id;
                        found_scrcpy = false;
                    }
                }
                if line.to_lowercase().contains("scrcpy") && last_id > 0 {
                    found_scrcpy = true;
                }
                if found_scrcpy {
                    if let Some(idx) = line.find("real ") {
                        let sub = &line[idx + 5..];
                        if let Some(end) = sub.find(',') {
                            let parts: Vec<&str> = sub[..end].split('x').collect();
                            if parts.len() == 2 {
                                if let (Ok(rw), Ok(rh)) = (parts[0].trim().parse::<u16>(), parts[1].trim().parse::<u16>()) {
                                    self.width.store(rw.max(1), Ordering::Relaxed);
                                    self.height.store(rh.max(1), Ordering::Relaxed);
                                }
                            }
                        }
                        self.display_id.store(last_id, Ordering::Relaxed);
                        return last_id;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        0
    }

    fn start_binary_server(&self, rx: Receiver<[u8; 32]>) {
        let srv = find_scrcpy_server();
        if !srv.is_file() {
            logger::log("INJ", "scrcpy-server not found!");
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
        if self.closed.load(Ordering::Relaxed) {
            return;
        }
        let srv_s = srv.to_string_lossy().to_string();
        let _ = run_adb(&["-s", &self.serial, "push", &srv_s, "/data/local/tmp/scrcpy-ctrl.jar"]);

        let port = TcpListener::bind("127.0.0.1:0")
            .ok()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
            .unwrap_or(27199);
        self.port.store(port, Ordering::Relaxed);
        let scid = format!("{:08x}", (port as u32) ^ 0x5A3C_9E11);
        let fwd_src = format!("tcp:{port}");
        let fwd_dst = format!("localabstract:scrcpy_{scid}");
        let _ = run_adb(&["-s", &self.serial, "forward", &fwd_src, &fwd_dst]);

        let did = if self.virtual_display {
            self.detect_virtual_display()
        } else {
            0
        };
        let cmd = format!(
            "CLASSPATH=/data/local/tmp/scrcpy-ctrl.jar app_process / com.genymobile.scrcpy.Server \
             {SCRCPY_VERSION} scid={scid} log_level=error tunnel_forward=true \
             video=false audio=false control=true cleanup=false display_id={did}"
        );
        if let Ok(child) = Command::new(&self.adb_path)
            .args(["-s", &self.serial, "shell", &cmd])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            *self.srv_proc.lock().unwrap() = Some(child);
        }

        let mut connected_sock: Option<TcpStream> = None;
        for _ in 0..40 {
            if self.closed.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(mut stream) = TcpStream::connect_timeout(
                &format!("127.0.0.1:{port}").parse().unwrap(),
                Duration::from_secs(1),
            ) {
                let mut dummy = [0u8; 1];
                if stream.read_exact(&mut dummy).is_ok() {
                    let _ = stream.set_nodelay(true);
                    connected_sock = Some(stream);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        let Some(mut sock) = connected_sock else {
            logger::log("INJ", format!("Failed to connect scrcpy control socket on port {port}"));
            return;
        };
        self.connected.store(true, Ordering::Relaxed);
        logger::log("INJ", format!("Control socket connected (port {port}, TCP_NODELAY=1)"));

        while let Ok(pkt) = rx.recv() {
            if self.closed.load(Ordering::Relaxed) {
                break;
            }
            if let Err(e) = sock.write_all(&pkt) {
                logger::log("INJ", format!("Socket write error: {e}"));
                self.connected.store(false, Ordering::Relaxed);
                break;
            }
            while let Ok(more) = rx.try_recv() {
                if self.closed.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(e) = sock.write_all(&more) {
                    logger::log("INJ", format!("Socket write error: {e}"));
                    self.connected.store(false, Ordering::Relaxed);
                    return;
                }
            }
        }
    }

    fn px(&self, x: f32, y: f32) -> (i32, i32, u16, u16) {
        let w = self.width.load(Ordering::Relaxed);
        let h = self.height.load(Ordering::Relaxed);
        let px = (x * w as f32).round().clamp(0.0, (w - 1) as f32) as i32;
        let py = (y * h as f32).round().clamp(0.0, (h - 1) as f32) as i32;
        (px, py, w, h)
    }

    fn send_pkt(&self, action: u8, pointer_id: i64, x: f32, y: f32) -> bool {
        if !self.connected.load(Ordering::Relaxed) {
            return false;
        }
        let (px, py, w, h) = self.px(x, y);
        let pressure: u16 = if action == 1 { 0 } else { 0xFFFF };
        // Exact 32-byte scrcpy INJECT_TOUCH_EVENT (>BBqiiHHHII)
        let mut pkt = [0u8; 32];
        pkt[0] = 2;
        pkt[1] = action;
        pkt[2..10].copy_from_slice(&pointer_id.to_be_bytes());
        pkt[10..14].copy_from_slice(&px.to_be_bytes());
        pkt[14..18].copy_from_slice(&py.to_be_bytes());
        pkt[18..20].copy_from_slice(&w.to_be_bytes());
        pkt[20..22].copy_from_slice(&h.to_be_bytes());
        pkt[22..24].copy_from_slice(&pressure.to_be_bytes());
        // bytes 24..32 are actionButton (0) & buttons (0)

        match self.tx.try_send(pkt) {
            Ok(()) => true,
            Err(_) => {
                if action != 2 {
                    logger::log("INJ", "Channel full: dropped non-move touch packet");
                }
                false
            }
        }
    }

    pub fn down(&self, x: f32, y: f32, pointer_id: i64) {
        let _ = self.send_pkt(0, pointer_id, x, y);
    }

    pub fn move_to(&self, x: f32, y: f32, pointer_id: i64) {
        let _ = self.send_pkt(2, pointer_id, x, y);
    }

    pub fn up(&self, x: f32, y: f32, pointer_id: i64) {
        let _ = self.send_pkt(1, pointer_id, x, y);
    }

    pub fn tap(&self, x: f32, y: f32, pointer_id: i64) {
        if self.send_pkt(0, pointer_id, x, y) {
            let _ = self.send_pkt(1, pointer_id, x, y);
        }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        if let Some(mut c) = self.srv_proc.lock().unwrap().take() {
            let _ = c.kill();
        }
        let port = self.port.load(Ordering::Relaxed);
        if port > 0 {
            let _ = run_adb(&["-s", &self.serial, "forward", "--remove", &format!("tcp:{port}")]);
        }
        logger::log("INJ", "Closed control injector");
    }
}
