#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod bundle;
mod hooks;
mod injector;
mod ios;
mod keymap;
mod logger;
mod overlay;
mod tray;

use adb::{
    apply_scrcpy_icon, boost_android_game, capture_screenshot, check_latest_release, collect_info,
    connect_wifi, detect_unconfigured_usb_phone, devices, disconnect_wifi, find_scrcpy_client_rect,
    install_apk, launch_scrcpy, list_video_encoders, make_window_translucent, mdns_scan, open_url,
    pair_wifi, push_file_to_phone, qr_pair_step, reset_display_size, send_keyevent,
    send_main_window_behind_game, set_animation_boost, set_display_aspect_16_9, start_recording,
    stop_recording, usb_to_wifi, AdbDevice, DeviceInfo,
};
use eframe::egui;
use hooks::HookController;
use injector::TouchInjector;
use keymap::{
    default_profile_for, load_profile, save_profile, ButtonBind, KeymapProfile, MacroBind,
    MacroStep, PROFILE_NAMES,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const APP_TAG: &str = "v1.2.0";
const BG: egui::Color32 = egui::Color32::from_rgb(13, 16, 20);        // #0d1014
const CARD: egui::Color32 = egui::Color32::from_rgb(21, 26, 33);      // #151a21
const CARD_HOVER: egui::Color32 = egui::Color32::from_rgb(26, 32, 42);// #1a202a
const BORDER: egui::Color32 = egui::Color32::from_rgb(35, 42, 53);    // #232a35
const YELLOW: egui::Color32 = egui::Color32::from_rgb(255, 212, 0);   // #ffd400
const GREEN: egui::Color32 = egui::Color32::from_rgb(61, 220, 132);   // #3ddc84
const CYAN: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);    // #38bdf8
const TEXT: egui::Color32 = egui::Color32::from_rgb(240, 243, 248);   // #f0f3f8
const MUTED: egui::Color32 = egui::Color32::from_rgb(156, 168, 184);  // #9ca8b8
const BLUE_TAB: egui::Color32 = egui::Color32::from_rgb(28, 43, 69);  // #1c2b45

#[derive(Clone, Serialize, Deserialize)]
struct AppSettings {
    max_fps: u32,
    max_size: u32,
    bitrate: String,
    codec: String,
    audio: bool,
    lock_key: String,
    hud_opacity: u8,
    #[serde(default)]
    no_mipmaps: bool,
    #[serde(default)]
    anim_boost: bool,
    #[serde(default)]
    video_encoder: String,
    #[serde(default = "default_profile_name")]
    active_profile: String,
    #[serde(default = "default_cross_style")]
    crosshair_style: String,
    #[serde(default = "default_cross_color")]
    crosshair_color: String,
    #[serde(default = "default_cross_size")]
    crosshair_size: u8,
    #[serde(default = "default_true")]
    low_latency_codec: bool,
    #[serde(default)]
    no_control: bool,
    #[serde(default)]
    fullscreen: bool,
    #[serde(default = "default_off")]
    monitor_16_9: String,
    #[serde(default = "default_off")]
    virtual_display: String,
    #[serde(default = "default_dpi")]
    virtual_dpi: u16,
    #[serde(default)]
    auto_launch_usb: bool,
}

fn default_true() -> bool {
    true
}
fn default_off() -> String {
    "off".into()
}
fn default_dpi() -> u16 {
    240
}

fn default_profile_name() -> String {
    "Free Fire".into()
}
fn default_cross_style() -> String {
    "cross".into()
}
fn default_cross_color() -> String {
    "yellow".into()
}
fn default_cross_size() -> u8 {
    10
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            max_fps: 60,
            max_size: 1600,
            bitrate: "6M".into(),
            codec: "h264".into(),
            audio: true,
            lock_key: "both".into(),
            hud_opacity: 63,
            no_mipmaps: true,
            anim_boost: false,
            video_encoder: String::new(),
            active_profile: default_profile_name(),
            crosshair_style: default_cross_style(),
            crosshair_color: default_cross_color(),
            crosshair_size: default_cross_size(),
            low_latency_codec: true,
            no_control: false,
            fullscreen: false,
            monitor_16_9: default_off(),
            virtual_display: default_off(),
            virtual_dpi: default_dpi(),
            auto_launch_usb: false,
        }
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(&base).join("Offline").join("rust_settings.json")
}

fn load_settings() -> AppSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(s: &AppSettings) {
    let p = settings_path();
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(txt) = serde_json::to_string_pretty(s) {
        let _ = fs::write(p, txt);
    }
}

fn apply_theme(ctx: &egui::Context) {
    ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
    let mut style = egui::Style {
        visuals: egui::Visuals::dark(),
        ..Default::default()
    };
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = CARD;
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(40, 48, 62);
    style.visuals.slider_trailing_fill = true;
    style.visuals.widgets.noninteractive.bg_fill = CARD;
    style.visuals.widgets.noninteractive.weak_bg_fill = CARD;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(36, 44, 56);
    style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(36, 44, 56);
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.hovered.bg_fill = BLUE_TAB;
    style.visuals.widgets.hovered.weak_bg_fill = BLUE_TAB;
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, YELLOW);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.active.bg_fill = BLUE_TAB;
    style.visuals.widgets.active.weak_bg_fill = BLUE_TAB;
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, YELLOW);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.open.bg_fill = CARD_HOVER;
    style.visuals.widgets.open.weak_bg_fill = CARD_HOVER;
    style.visuals.selection.bg_fill = YELLOW;
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, BG);
    style.spacing.slider_width = 155.0;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    ctx.set_style(style);
}

fn make_app_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let r = (dx * dx + dy * dy).sqrt();
            let idx = (y * size + x) * 4;
            if (7.0..=14.5).contains(&r) {
                // Yellow ring #ffd400
                rgba[idx] = 255;
                rgba[idx + 1] = 212;
                rgba[idx + 2] = 0;
                rgba[idx + 3] = 255;
            } else if r < 7.0 {
                // Dark center #0d1014
                rgba[idx] = 13;
                rgba[idx + 1] = 16;
                rgba[idx + 2] = 20;
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn pill_badge(ui: &mut egui::Ui, text: &str, fg: egui::Color32, bg: egui::Color32) {
    egui::Frame::none()
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, fg))
        .rounding(9.0)
        .inner_margin(egui::Margin::symmetric(10.0, 2.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(fg));
        });
}

fn card_frame(selected: bool) -> egui::Frame {
    egui::Frame::none()
        .fill(CARD)
        .stroke(egui::Stroke::new(if selected { 1.6 } else { 1.0_f32 }, if selected { YELLOW } else { BORDER }))
        .rounding(12.0)
        .inner_margin(16.0)
}

fn draw_diagram(ui: &mut egui::Ui, is_wifi: bool, ready: bool, is_ios: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.0), egui::Sense::hover());
    let p = ui.painter();
    let nw = 128.0f32;
    let nh = 54.0f32;
    let lx = rect.left() + 8.0;
    let rx = rect.right() - 8.0 - nw;
    let cy = rect.top() + 8.0;
    let mid_y = cy + nh / 2.0;

    let left_r = egui::Rect::from_min_size(egui::pos2(lx, cy), egui::vec2(nw, nh));
    let right_r = egui::Rect::from_min_size(egui::pos2(rx, cy), egui::vec2(nw, nh));

    p.line_segment([egui::pos2(lx + nw, mid_y), egui::pos2(rx - 6.0, mid_y)], egui::Stroke::new(2.0_f32, YELLOW));
    p.line_segment([egui::pos2(rx - 6.0, mid_y), egui::pos2(rx - 14.0, mid_y - 5.0)], egui::Stroke::new(2.0_f32, YELLOW));
    p.line_segment([egui::pos2(rx - 6.0, mid_y), egui::pos2(rx - 14.0, mid_y + 5.0)], egui::Stroke::new(2.0_f32, YELLOW));

    let conn_txt = if !ready {
        "Waiting for device"
    } else if is_ios {
        if is_wifi { "AirPlay active" } else { "Apple USB active" }
    } else if is_wifi {
        "Wi-Fi ADB active"
    } else {
        "Direct USB active"
    };
    let pill = egui::Rect::from_center_size(egui::pos2((lx + nw + rx) / 2.0, mid_y), egui::vec2(124.0, 22.0));
    p.rect(pill, 11.0, CARD_HOVER, egui::Stroke::new(1.0_f32, BORDER));
    p.text(pill.center(), egui::Align2::CENTER_CENTER, conn_txt, egui::FontId::proportional(11.0), TEXT);

    p.rect(left_r, 10.0, CARD_HOVER, egui::Stroke::new(1.0_f32, BORDER));
    p.text(egui::pos2(left_r.center().x, cy + 18.0), egui::Align2::CENTER_CENTER, "Windows PC", egui::FontId::proportional(12.5), TEXT);
    p.text(egui::pos2(left_r.center().x, cy + 36.0), egui::Align2::CENTER_CENTER, "Host", egui::FontId::proportional(10.5), MUTED);

    p.rect(
        right_r,
        10.0,
        if ready { BLUE_TAB } else { CARD_HOVER },
        egui::Stroke::new(1.0_f32, if ready { YELLOW } else { BORDER }),
    );
    let target_title = if is_ios { "iPhone / iPad" } else { "Android Phone" };
    let target_sub = if !ready {
        "Disconnected"
    } else if is_ios {
        if is_wifi { "iOS AirPlay" } else { "iOS USB" }
    } else if is_wifi {
        "Wi-Fi Device"
    } else {
        "USB Device"
    };
    p.text(egui::pos2(right_r.center().x, cy + 18.0), egui::Align2::CENTER_CENTER, target_title, egui::FontId::proportional(12.5), TEXT);
    p.text(egui::pos2(right_r.center().x, cy + 36.0), egui::Align2::CENTER_CENTER, target_sub, egui::FontId::proportional(10.5), MUTED);
}

type AsyncIosScan = Arc<Mutex<Option<(ios::UsbmuxState, Vec<ios::IosDevice>)>>>;
type AsyncDevices = Arc<Mutex<Option<(Vec<AdbDevice>, Option<String>)>>>;

struct OfflineApp {
    platform_ios: bool,
    ios_mode: ios::IosConnectionMode,
    ios_usbmux: ios::UsbmuxState,
    ios_devices: Vec<ios::IosDevice>,
    ios_wda_status: String,
    async_ios_scan: AsyncIosScan,
    async_ios_wda: Arc<Mutex<Option<String>>>,
    devices: Vec<AdbDevice>,
    selected_serial: Option<String>,
    info: Option<DeviceInfo>,
    last_poll: Instant,

    wifi_addr: String,
    pair_addr: String,
    pair_code: String,
    show_pair: bool,
    qr_payload: Option<String>,
    wifi_status: String,

    phone_only: bool,
    screen_off: bool,
    cfg: AppSettings,
    show_settings: bool,
    show_guide: bool,

    profile: KeymapProfile,
    lock_mouse: bool,
    show_hud: bool,
    show_crosshair: bool,
    show_live_editor: bool,
    editor_selected: Option<usize>,
    editor_alpha_applied: bool,

    mapping_on: bool,
    hook_ctrl: Option<HookController>,
    overlay: overlay::OverlayController,
    scrcpy_proc: Option<Child>,
    rec_proc: Option<(Child, PathBuf)>,
    applied_16_9_serial: Option<String>,
    icon_ticks: u8,
    status_msg: String,
    update_tag: Option<String>,
    async_update: Arc<Mutex<Option<String>>>,

    async_devices: AsyncDevices,
    devices_busy: Arc<AtomicBool>,
    usb_phone_hint: Option<String>,
    auto_launched_serial: Option<String>,
    async_info: Arc<Mutex<Option<DeviceInfo>>>,
    async_wifi: Arc<Mutex<Option<(bool, String, String)>>>,
    async_scan: Arc<Mutex<Option<Option<String>>>>,
    encoders: Vec<String>,
    async_encoders: Arc<Mutex<Option<Vec<String>>>>,
    async_boost: Arc<Mutex<Option<String>>>,
}

impl OfflineApp {
    fn new() -> Self {
        logger::log("APP", "Offline started");
        let _ = bundle::ensure_runtime();
        tray::start_tray_listener();
        let cfg = load_settings();
        let profile = load_profile(&cfg.active_profile);
        let async_update = Arc::new(Mutex::new(None));
        let upd_c = async_update.clone();
        std::thread::spawn(move || {
            if let Some(tag) = check_latest_release(APP_TAG) {
                *upd_c.lock().unwrap() = Some(tag);
            }
        });
        Self {
            platform_ios: false,
            ios_mode: ios::IosConnectionMode::UsbMirror,
            ios_usbmux: ios::UsbmuxState::Unknown,
            ios_devices: vec![],
            ios_wda_status: String::new(),
            async_ios_scan: Arc::new(Mutex::new(None)),
            async_ios_wda: Arc::new(Mutex::new(None)),
            devices: vec![],
            selected_serial: None,
            info: None,
            last_poll: Instant::now() - Duration::from_secs(5),
            wifi_addr: String::new(),
            pair_addr: String::new(),
            pair_code: String::new(),
            show_pair: false,
            qr_payload: None,
            wifi_status: String::new(),
            phone_only: false,
            screen_off: true,
            cfg,
            show_settings: false,
            show_guide: false,
            profile,
            lock_mouse: true,
            show_hud: false,
            show_crosshair: false,
            show_live_editor: false,
            editor_selected: None,
            editor_alpha_applied: false,
            mapping_on: false,
            hook_ctrl: None,
            overlay: overlay::OverlayController::new(),
            scrcpy_proc: None,
            rec_proc: None,
            applied_16_9_serial: None,
            icon_ticks: 0,
            status_msg: "Ready".into(),
            update_tag: None,
            async_update,
            async_devices: Arc::new(Mutex::new(None)),
            devices_busy: Arc::new(AtomicBool::new(false)),
            usb_phone_hint: None,
            auto_launched_serial: None,
            async_info: Arc::new(Mutex::new(None)),
            async_wifi: Arc::new(Mutex::new(None)),
            async_scan: Arc::new(Mutex::new(None)),
            encoders: vec![],
            async_encoders: Arc::new(Mutex::new(None)),
            async_boost: Arc::new(Mutex::new(None)),
        }
    }

    fn poll_devices(&mut self) {
        if let Some(tag) = self.async_update.lock().unwrap().take() {
            self.update_tag = Some(tag);
        }
        if let Some((st, devs)) = self.async_ios_scan.lock().unwrap().take() {
            self.ios_usbmux = st;
            self.ios_devices = devs;
        }
        if let Some(msg) = self.async_ios_wda.lock().unwrap().take() {
            self.ios_wda_status = msg;
        }
        if let Some(msg) = self.async_boost.lock().unwrap().take() {
            logger::log("BOOST", &msg);
            self.status_msg = msg;
        }
        if let Some(encs) = self.async_encoders.lock().unwrap().take() {
            logger::log("ADB", format!("Found {} video encoders", encs.len()));
            self.encoders = encs;
        }
        if let Some((devs, usb_hint)) = self.async_devices.lock().unwrap().take() {
            self.devices = devs;
            self.usb_phone_hint = usb_hint;
            if self.devices.is_empty() {
                self.auto_launched_serial = None;
            }
            if self.selected_serial.is_none()
                || !self.devices.iter().any(|d| Some(&d.serial) == self.selected_serial.as_ref())
            {
                self.selected_serial = self.devices.first().map(|d| d.serial.clone());
                self.info = None;
            }
            if let Some(ref ser) = self.selected_serial {
                if self.info.as_ref().map(|i| &i.serial) != Some(ser) {
                    let s = ser.clone();
                    let out = self.async_info.clone();
                    std::thread::spawn(move || {
                        *out.lock().unwrap() = Some(collect_info(&s));
                    });
                }
            }
        }
        let maybe_info = self.async_info.lock().unwrap().take();
        if let Some(info) = maybe_info {
            logger::log("ADB", format!("Device ready: {} ({}x{})", info.model, info.width, info.height));
            let ser = info.serial.clone();
            self.info = Some(info);
            if self.cfg.auto_launch_usb
                && self.scrcpy_proc.is_none()
                && self.auto_launched_serial.as_deref() != Some(&ser)
            {
                self.auto_launched_serial = Some(ser.clone());
                if let Ok(child) = launch_scrcpy(
                    &ser,
                    self.phone_only,
                    self.screen_off,
                    self.cfg.max_fps,
                    self.cfg.max_size,
                    &self.cfg.bitrate,
                    &self.cfg.codec,
                    self.cfg.audio,
                    self.cfg.no_mipmaps,
                    &self.cfg.video_encoder,
                    self.cfg.low_latency_codec,
                    self.cfg.no_control,
                    self.cfg.fullscreen,
                    &self.cfg.virtual_display,
                    self.cfg.virtual_dpi,
                ) {
                    self.scrcpy_proc = Some(child);
                    self.icon_ticks = 0;
                    self.status_msg = "Auto-started on USB!".into();
                    if !self.mapping_on {
                        self.toggle_mapping(true);
                    }
                }
            }
        }
        if let Some((ok, serial, msg)) = self.async_wifi.lock().unwrap().take() {
            logger::log("WIFI", &msg);
            self.wifi_status = msg;
            if ok && !serial.is_empty() {
                self.wifi_addr = serial.clone();
                self.selected_serial = Some(serial);
                self.info = None;
            }
        }
        if let Some(found) = self.async_scan.lock().unwrap().take() {
            match found {
                Some(addr) => {
                    logger::log("WIFI", format!("mDNS found {addr}"));
                    self.wifi_addr = addr.clone();
                    self.wifi_status = format!("Found {addr} — click Connect");
                }
                None => self.wifi_status = "No Wireless Debugging phone found".into(),
            }
        }
        if let Some(ref mut c) = self.scrcpy_proc {
            if self.icon_ticks < 6 && apply_scrcpy_icon(c.id()) {
                self.icon_ticks += 1;
            }
            if let Ok(Some(_)) = c.try_wait() {
                logger::log("SCRCPY", "scrcpy exited");
                self.scrcpy_proc = None;
                self.icon_ticks = 0;
                if let Some(ser) = self.applied_16_9_serial.take() {
                    reset_display_size(&ser);
                }
            }
        }
        if self.last_poll.elapsed() < Duration::from_millis(2000) {
            return;
        }
        self.last_poll = Instant::now();
        if !self.devices_busy.swap(true, Ordering::Relaxed) {
            let out = self.async_devices.clone();
            let busy = self.devices_busy.clone();
            std::thread::spawn(move || {
                let d = devices();
                let hint = if d.is_empty() {
                    detect_unconfigured_usb_phone()
                } else {
                    None
                };
                *out.lock().unwrap() = Some((d, hint));
                busy.store(false, Ordering::Relaxed);
            });
        }
    }

    fn toggle_mapping(&mut self, on: bool) {
        if !on {
            if let Some(ctrl) = self.hook_ctrl.take() {
                ctrl.stop();
            }
            self.mapping_on = false;
            return;
        }
        let Some(ref info) = self.info else {
            self.status_msg = "Connect a device first".into();
            return;
        };
        let inj = TouchInjector::new(
            &info.serial,
            info.width.max(1080),
            info.height.max(2400),
            !self.phone_only && self.cfg.virtual_display != "off",
        );
        let ctrl = HookController::start(
            inj,
            self.profile.clone(),
            self.lock_mouse,
            self.cfg.lock_key.clone(),
        );
        self.hook_ctrl = Some(ctrl);
        self.mapping_on = true;
    }

    fn sync_overlay(&mut self) {
        let (locked, keys_txt) = self
            .hook_ctrl
            .as_ref()
            .map(|c| c.hud_snapshot())
            .unwrap_or((false, String::new()));
        self.overlay.update(
            self.show_crosshair,
            &self.cfg.crosshair_style,
            &self.cfg.crosshair_color,
            self.cfg.crosshair_size,
            self.show_hud,
            self.cfg.hud_opacity,
            locked,
            keys_txt,
            &self.profile,
        );
    }

    fn render_live_editor(&mut self, ctx: &egui::Context) {
        if !self.show_live_editor {
            self.editor_alpha_applied = false;
            return;
        }
        if !self.editor_alpha_applied && make_window_translucent("Offline Keymap Editor", 165) {
            self.editor_alpha_applied = true;
            send_main_window_behind_game();
        }
        let rc = find_scrcpy_client_rect("Offline");
        let ppp = ctx.pixels_per_point().max(1.0);
        let (px, py, pw, ph) = if let Some((x, y, w, h)) = rc {
            (x as f32 / ppp, y as f32 / ppp, w as f32 / ppp, h as f32 / ppp)
        } else {
            (120.0, 120.0, 960.0, 540.0)
        };

        let vp_id = egui::ViewportId::from_hash_of("offline_live_editor");
        let builder = egui::ViewportBuilder::default()
            .with_title("Offline Keymap Editor")
            .with_decorations(false)
            .with_transparent(false)
            .with_always_on_top()
            .with_position([px, py])
            .with_inner_size([pw, ph]);

        let mut close_editor = false;
        let mut do_save = false;

        ctx.show_viewport_immediate(vp_id, builder, |ctx, _cls| {
            let frame = egui::Frame::none().fill(BG);
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Drag keys · Click & press key to rebind · Right-click to delete").color(TEXT));
                    if ui.button("+ Tap").clicked() {
                        self.profile.buttons.push(ButtonBind { key: "f".into(), x: 0.5, y: 0.6, mode: "tap".into(), label: "Button".into() });
                        self.editor_selected = Some(2 + self.profile.buttons.len());
                    }
                    if ui.button("+ Hold").clicked() {
                        self.profile.buttons.push(ButtonBind { key: "f".into(), x: 0.5, y: 0.6, mode: "hold".into(), label: "Button".into() });
                        self.editor_selected = Some(2 + self.profile.buttons.len());
                    }
                    if ui.button("Reset").clicked() {
                        self.profile = default_profile_for(&self.profile.name);
                        self.editor_selected = None;
                    }
                    if let Some(sel) = self.editor_selected {
                        if sel >= 3 && sel - 3 < self.profile.buttons.len() {
                            for (lbl, k) in [("M4", "mouse4"), ("M5", "mouse5"), ("W↑", "wheelup"), ("W↓", "wheeldown")] {
                                if ui.small_button(lbl).clicked() {
                                    self.profile.buttons[sel - 3].key = k.into();
                                }
                            }
                        }
                    }
                    if ui.add(egui::Button::new(egui::RichText::new("Save & Done").strong().color(BG)).fill(YELLOW)).clicked() {
                        do_save = true;
                        close_editor = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_editor = true;
                    }
                });

                let rect = ui.available_rect_before_wrap();
                let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let painter = ui.painter_at(rect);

                if let Some(sel) = self.editor_selected {
                    ctx.input(|i| {
                        for ev in &i.events {
                            if let egui::Event::Key { key, pressed: true, .. } = ev {
                                let kname = format!("{key:?}").to_lowercase();
                                if sel == 2 {
                                    self.profile.fire.key = kname;
                                } else if sel >= 3 && sel - 3 < self.profile.buttons.len() {
                                    self.profile.buttons[sel - 3].key = kname.clone();
                                    self.profile.buttons[sel - 3].label = kname.to_uppercase();
                                }
                            }
                        }
                    });
                }

                let mut coords = vec![
                    (0usize, self.profile.joystick.center[0], self.profile.joystick.center[1]),
                    (1usize, self.profile.aim.center[0], self.profile.aim.center[1]),
                    (2usize, self.profile.fire.x, self.profile.fire.y),
                ];
                for (i, b) in self.profile.buttons.iter().enumerate() {
                    coords.push((3 + i, b.x, b.y));
                }

                if resp.drag_started() || resp.clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let hit = coords.iter().rev().find(|&&(id, nx, ny)| {
                            let c = egui::pos2(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                            let r = if id == 0 { 36.0 } else { 22.0 };
                            c.distance(pos) <= r
                        }).map(|x| x.0);
                        if hit.is_some() {
                            self.editor_selected = hit;
                        }
                    }
                }
                if resp.dragged() {
                    if let (Some(sel), Some(pos)) = (self.editor_selected, resp.interact_pointer_pos()) {
                        let nx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                        let ny = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                        match sel {
                            0 => self.profile.joystick.center = [nx, ny],
                            1 => self.profile.aim.center = [nx, ny],
                            2 => { self.profile.fire.x = nx; self.profile.fire.y = ny; }
                            i if i >= 3 && i - 3 < self.profile.buttons.len() => {
                                self.profile.buttons[i - 3].x = nx;
                                self.profile.buttons[i - 3].y = ny;
                            }
                            _ => {}
                        }
                    }
                }
                if resp.secondary_clicked() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        if let Some((id, _, _)) = coords.iter().rev().find(|&&(id, nx, ny)| {
                            let c = egui::pos2(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                            id >= 3 && c.distance(pos) <= 22.0
                        }) {
                            self.profile.buttons.remove(id - 3);
                            self.editor_selected = None;
                        }
                    }
                }

                for (id, nx, ny) in coords {
                    let c = egui::pos2(rect.left() + nx * rect.width(), rect.top() + ny * rect.height());
                    let sel = self.editor_selected == Some(id);
                    let stroke_col = if sel { YELLOW } else { TEXT };
                    if id == 0 {
                        let rad = (rect.height() * 0.10).max(32.0);
                        painter.circle(c, rad, egui::Color32::from_rgba_unmultiplied(59, 130, 246, 45), egui::Stroke::new(2.0_f32, stroke_col));
                        painter.text(c, egui::Align2::CENTER_CENTER, "WASD", egui::FontId::proportional(13.0), TEXT);
                    } else if id == 1 {
                        painter.circle(c, 18.0, egui::Color32::from_rgba_unmultiplied(13, 16, 20, 210), egui::Stroke::new(2.0_f32, if sel { stroke_col } else { GREEN }));
                        painter.text(c, egui::Align2::CENTER_CENTER, "F1", egui::FontId::proportional(12.0), YELLOW);
                    } else {
                        let txt = if id == 2 {
                            self.profile.fire.key.to_uppercase()
                        } else {
                            self.profile.buttons[id - 3].key.to_uppercase()
                        };
                        let r = egui::Rect::from_center_size(c, egui::vec2((txt.len() as f32 * 8.0 + 14.0).max(32.0), 26.0));
                        painter.rect(r, 13.0, egui::Color32::from_rgb(20, 24, 32), egui::Stroke::new(1.8_f32, stroke_col));
                        painter.text(c, egui::Align2::CENTER_CENTER, txt, egui::FontId::proportional(11.0), stroke_col);
                    }
                }
            });
        });

        if do_save {
            save_profile(&self.profile);
            if let Some(ref ctrl) = self.hook_ctrl {
                ctrl.update_profile(self.profile.clone());
            }
            self.status_msg = "Saved live binds".into();
        }
        if close_editor {
            self.show_live_editor = false;
            self.editor_alpha_applied = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }
}

impl eframe::App for OfflineApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !ctx.style().visuals.dark_mode {
            apply_theme(ctx);
        }
        self.poll_devices();
        if tray::take_restore_request() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        let (hk_shot, hk_rec) = hooks::take_global_hotkeys();
        if let Some(ref ser) = self.selected_serial {
            if hk_shot {
                let s = ser.clone();
                let out = self.async_boost.clone();
                self.status_msg = "Capturing screenshot...".into();
                std::thread::spawn(move || {
                    *out.lock().unwrap() = Some(capture_screenshot(&s));
                });
            }
            if hk_rec {
                if let Some((child, dest)) = self.rec_proc.take() {
                    let out = self.async_boost.clone();
                    let fname = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
                    self.status_msg = "Saving recording...".into();
                    std::thread::spawn(move || {
                        stop_recording(child);
                        *out.lock().unwrap() = Some(format!("Saved Videos/Offline/{fname}"));
                    });
                } else if let Ok((c, dest)) = start_recording(ser, self.cfg.max_size, self.cfg.max_fps, &self.cfg.bitrate, self.cfg.audio) {
                    self.rec_proc = Some((c, dest));
                    self.status_msg = "Recording MP4...".into();
                }
            }
        }
        // Reduce UI repaint rate while scrcpy is active so Offline uses ~0% GPU/CPU
        let interval = if self.scrcpy_proc.is_some() && !self.show_hud && !self.show_live_editor {
            Duration::from_millis(750)
        } else {
            Duration::from_millis(200)
        };
        ctx.request_repaint_after(interval);

        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::none().fill(CARD).stroke(egui::Stroke::new(1.0_f32, BORDER)).inner_margin(egui::Margin::symmetric(20.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("OFFLINE").strong().size(18.0).color(YELLOW));
                    pill_badge(ui, "USB Gaming Control", MUTED, CARD_HOVER);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⚙ Settings").clicked() {
                            self.show_settings = !self.show_settings;
                        }
                        if ui.button("? Guide").clicked() {
                            self.show_guide = !self.show_guide;
                        }
                        if ui.button("Hide to Tray").clicked() {
                            tray::hide_to_tray();
                        }
                        if let Some(ref tag) = self.update_tag {
                            let ubtn = egui::Button::new(
                                egui::RichText::new(format!("⬆ Update {tag}")).strong().size(11.5).color(BG),
                            )
                            .fill(YELLOW)
                            .rounding(6.0);
                            if ui.add(ubtn).clicked() {
                                open_url("https://github.com/ashikurbijoy3043/OFFLINEE-PC2Phone/releases/latest");
                            }
                        }
                        ui.label(egui::RichText::new(&self.status_msg).color(MUTED).size(12.0));
                    });
                });
            });

        // Handle Drag-and-Drop APK install / file transfer to Android phone
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            if let Some(ref ser) = self.selected_serial {
                for f in dropped {
                    if let Some(path) = f.path {
                        let s = ser.clone();
                        let out = self.async_boost.clone();
                        let is_apk = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("apk"));
                        self.status_msg = if is_apk {
                            format!("Installing {}...", path.file_name().unwrap_or_default().to_string_lossy())
                        } else {
                            format!("Sending {}...", path.file_name().unwrap_or_default().to_string_lossy())
                        };
                        std::thread::spawn(move || {
                            let msg = if is_apk {
                                install_apk(&s, &path)
                            } else {
                                push_file_to_phone(&s, &path)
                            };
                            *out.lock().unwrap() = Some(msg);
                        });
                    }
                }
            } else {
                self.status_msg = "Connect a phone first to install/send files".into();
            }
        }

        if self.show_guide {
            egui::Window::new("Offline — Setup & Connection Guide")
                .open(&mut self.show_guide)
                .default_size([520.0, 420.0])
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(egui::RichText::new("1. Enable Developer Options").strong().color(YELLOW));
                        ui.label("• Settings -> About Phone -> Tap 'Build number' 7 times.");
                        ui.label("• Xiaomi / Redmi / POCO: Tap 'OS version' (or MIUI version) 7 times.");
                        ui.add_space(6.0);

                        ui.label(egui::RichText::new("2. Enable USB Debugging").strong().color(YELLOW));
                        ui.label("• Settings -> Developer options -> Turn ON 'USB debugging'.");
                        ui.label(
                            egui::RichText::new("• Xiaomi / POCO / Oppo / Realme: Also turn ON 'USB debugging (Security settings)' (or 'Disable permission monitoring') so mouse & keyboard touch works!")
                                .color(CYAN),
                        );
                        ui.add_space(6.0);

                        ui.label(egui::RichText::new("3A. Connect via USB (Lowest Latency)").strong().color(YELLOW));
                        ui.label("• Plug into a USB 3.0 port, choose 'File Transfer', and tap 'Allow USB debugging' on your phone.");
                        ui.add_space(6.0);

                        ui.label(egui::RichText::new("3B. Connect via Wi-Fi (Wireless)").strong().color(YELLOW));
                        ui.label("• Easy way: Connect USB once -> click 'USB -> Wi-Fi' -> unplug cable.");
                        ui.label("• No-cable (Android 11+): Developer options -> Wireless debugging -> Pair with code -> click 'Android 11+ Pairing +' -> enter IP:PairPort + 6-digit code -> Pair -> Scan -> Connect.");
                        ui.add_space(6.0);

                        ui.label(egui::RichText::new("4. Playing & Controls").strong().color(YELLOW));
                        ui.label("• F1 / F8: Lock or Unlock mouse  |  Hold X: Temp unlock  |  Alt+F: Fullscreen.");
                        ui.label("• Hotkeys: Ctrl+Alt+S (Screenshot)  |  Ctrl+Alt+R (Record MP4).");
                        ui.label("• Drag & Drop: Drop any .apk onto Offline to install, or any file to send to Download/.");
                        ui.label("• 0 FPS Drop: Use Settings -> Low-End Smooth or Competitive (1024), or 'Play on the phone' mode.");
                        ui.add_space(6.0);

                        ui.label(egui::RichText::new("5. iPhone / iOS (Under Development)").strong().color(YELLOW));
                        ui.label("• Install Apple Devices / iTunes on Windows, plug in iPhone over USB & tap Trust.");
                        ui.label("• For Touch Bridge: Enable Developer Mode on iPhone, run WebDriverAgent, then click Test Touch Bridge.");
                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Need help?").color(MUTED));
                            if ui.button("Join Discord Support").clicked() {
                                open_url("https://discord.gg/EQp2N3nRam");
                            }
                        });
                    });
                });
        }

        if self.show_settings {
            egui::Window::new("Offline — Settings").open(&mut self.show_settings).show(ctx, |ui| {
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label("Preset:");
                    if ui.button("Auto").clicked() {
                        let ram_gb = self
                            .info
                            .as_ref()
                            .and_then(|i| i.ram.split_whitespace().next())
                            .and_then(|n| n.parse::<u32>().ok())
                            .unwrap_or(6);
                        if ram_gb >= 8 {
                            self.cfg.max_size = 1600;
                            self.cfg.max_fps = 90;
                            self.cfg.bitrate = "8M".into();
                            self.cfg.no_mipmaps = false;
                        } else {
                            self.cfg.max_size = 1280;
                            self.cfg.max_fps = 60;
                            self.cfg.bitrate = "4M".into();
                            self.cfg.no_mipmaps = true;
                        }
                        self.cfg.codec = "h264".into();
                        changed = true;
                        self.status_msg = "Auto quality tuned".into();
                    }
                    if ui.button("Competitive (1024)").clicked() {
                        self.cfg.max_size = 1024;
                        self.cfg.max_fps = 60;
                        self.cfg.bitrate = "4M".into();
                        self.cfg.codec = "h264".into();
                        self.cfg.no_mipmaps = true;
                        self.cfg.audio = false;
                        changed = true;
                    }
                    if ui.button("Low-End Smooth").clicked() {
                        self.cfg.max_size = 1280;
                        self.cfg.max_fps = 60;
                        self.cfg.bitrate = "4M".into();
                        self.cfg.codec = "h264".into();
                        self.cfg.no_mipmaps = true;
                        changed = true;
                    }
                    if ui.button("Balanced").clicked() {
                        self.cfg.max_size = 1600;
                        self.cfg.max_fps = 90;
                        self.cfg.bitrate = "8M".into();
                        self.cfg.codec = "h264".into();
                        self.cfg.no_mipmaps = false;
                        changed = true;
                    }
                    if ui.button("Ultra HD").clicked() {
                        self.cfg.max_size = 0;
                        self.cfg.max_fps = 144;
                        self.cfg.bitrate = "16M".into();
                        self.cfg.codec = "h264".into();
                        self.cfg.no_mipmaps = false;
                        changed = true;
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Resolution:");
                    for (lbl, sz) in [("Native", 0), ("1920", 1920), ("1600", 1600), ("1280", 1280), ("1024", 1024)] {
                        changed |= ui.selectable_value(&mut self.cfg.max_size, sz, lbl).changed();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("FPS:");
                    for fps in [30, 60, 90, 120, 144, 240] {
                        changed |= ui.selectable_value(&mut self.cfg.max_fps, fps, format!("{fps}")).changed();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Bitrate:");
                    for br in ["4M", "8M", "16M", "24M"] {
                        if ui.selectable_label(self.cfg.bitrate == br, br).clicked() {
                            self.cfg.bitrate = br.into();
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Codec:");
                    for c in ["h264", "h265"] {
                        if ui.selectable_label(self.cfg.codec == c, c).clicked() {
                            self.cfg.codec = c.into();
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Video Engine:");
                    let cur_enc = if self.cfg.video_encoder.is_empty() { "Auto" } else { self.cfg.video_encoder.as_str() };
                    egui::ComboBox::from_id_salt("hw_enc_combo")
                        .selected_text(cur_enc)
                        .show_ui(ui, |ui| {
                            if ui.selectable_label(self.cfg.video_encoder.is_empty(), "Auto").clicked() {
                                self.cfg.video_encoder.clear();
                                changed = true;
                            }
                            for enc in &self.encoders {
                                if ui.selectable_label(self.cfg.video_encoder == *enc, enc).clicked() {
                                    self.cfg.video_encoder = enc.clone();
                                    changed = true;
                                }
                            }
                        });
                    if ui.add_enabled(self.selected_serial.is_some(), egui::Button::new("Scan")).clicked() {
                        if let Some(ref ser) = self.selected_serial {
                            let s = ser.clone();
                            let out = self.async_encoders.clone();
                            std::thread::spawn(move || {
                                *out.lock().unwrap() = Some(list_video_encoders(&s));
                            });
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Lock key:");
                    for (lbl, k) in [("F1 + F8", "both"), ("F1", "f1"), ("F8", "f8")] {
                        if ui.selectable_label(self.cfg.lock_key == k, lbl).clicked() {
                            self.cfg.lock_key = k.into();
                            if let Some(ref ctrl) = self.hook_ctrl {
                                ctrl.set_lock_key(k);
                            }
                            changed = true;
                        }
                    }
                });
                changed |= ui.checkbox(&mut self.cfg.audio, "Route game audio to PC").changed();
                changed |= ui.checkbox(&mut self.cfg.no_mipmaps, "Low-GPU Mode").changed();
                changed |= ui.checkbox(&mut self.cfg.low_latency_codec, "Ultra Low-Latency Encoding").changed();
                changed |= ui.checkbox(&mut self.cfg.no_control, "Read-Only Mirror (Disables direct mouse clicks)").changed();
                changed |= ui.checkbox(&mut self.cfg.fullscreen, "Launch in Fullscreen (Alt+F)").changed();
                changed |= ui.checkbox(&mut self.cfg.auto_launch_usb, "Plug & Play Auto-Start when USB connects").changed();
                ui.horizontal(|ui| {
                    ui.label("Display Mode:");
                    for (lbl, vd) in [
                        ("Mirror Phone", "off"),
                        ("Dual-Screen 1080p", "1080p"),
                        ("Dual-Screen 720p", "720p"),
                    ] {
                        if ui.selectable_label(self.cfg.virtual_display == vd, lbl).clicked() {
                            self.cfg.virtual_display = vd.into();
                            changed = true;
                        }
                    }
                });
                if self.cfg.virtual_display != "off" {
                    ui.horizontal(|ui| {
                        ui.label("Virtual DPI:");
                        for (lbl, dpi) in [("Auto", 0u16), ("160", 160), ("240", 240), ("320", 320)] {
                            changed |= ui.selectable_value(&mut self.cfg.virtual_dpi, dpi, lbl).changed();
                        }
                        ui.label(egui::RichText::new("(Phone & PC stay independent!)").size(10.5).color(GREEN));
                    });
                }
                ui.horizontal(|ui| {
                    ui.label("24\" 16:9 Fit:");
                    for (lbl, m) in [("Off", "off"), ("1080p (16:9)", "1080p"), ("720p Fast (16:9)", "720p")] {
                        if ui.selectable_label(self.cfg.monitor_16_9 == m, lbl).clicked() {
                            self.cfg.monitor_16_9 = m.into();
                            changed = true;
                            if let Some(ref ser) = self.selected_serial {
                                let s = ser.clone();
                                let mode = m.to_string();
                                if mode == "off" {
                                    self.applied_16_9_serial = None;
                                    reset_display_size(&s);
                                } else {
                                    self.applied_16_9_serial = Some(s.clone());
                                    std::thread::spawn(move || set_display_aspect_16_9(&s, &mode));
                                }
                            }
                        }
                    }
                    if let Some(ref ser) = self.selected_serial {
                        if ui.small_button("Reset Screen").clicked() {
                            reset_display_size(ser);
                            self.applied_16_9_serial = None;
                            self.status_msg = "Phone display reset".into();
                        }
                    }
                });
                if ui.checkbox(&mut self.cfg.anim_boost, "Boost Phone Animations").changed() {
                    if let Some(ref ser) = self.selected_serial {
                        set_animation_boost(ser, self.cfg.anim_boost);
                    }
                    changed = true;
                }
                ui.separator();
                ui.label(egui::RichText::new("Crosshair").strong().color(YELLOW));
                ui.horizontal(|ui| {
                    ui.label("Style:");
                    for (lbl, st) in [("Cross", "cross"), ("Dot", "dot"), ("Circle", "circle")] {
                        if ui.selectable_label(self.cfg.crosshair_style == st, lbl).clicked() {
                            self.cfg.crosshair_style = st.into();
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Color:");
                    for (lbl, col) in [("Yellow", "yellow"), ("Green", "green"), ("Cyan", "cyan"), ("Red", "red")] {
                        if ui.selectable_label(self.cfg.crosshair_color == col, lbl).clicked() {
                            self.cfg.crosshair_color = col.into();
                            changed = true;
                        }
                    }
                });
                changed |= ui.add(egui::Slider::new(&mut self.cfg.crosshair_size, 6..=20).text("Size")).changed();
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("1-Click Macros").strong().color(YELLOW));
                    if ui.small_button("+ Add Macro").clicked() {
                        let idx = self.profile.macros.len() + 1;
                        self.profile.macros.push(MacroBind {
                            key: "e".into(),
                            name: format!("Combo {idx}"),
                            enabled: true,
                            steps: vec![
                                MacroStep { x: 0.85, y: 0.88, delay_ms: 25 },
                                MacroStep { x: 0.82, y: 0.74, delay_ms: 25 },
                            ],
                        });
                        save_profile(&self.profile);
                        if let Some(ref ctrl) = self.hook_ctrl {
                            ctrl.update_profile(self.profile.clone());
                        }
                    }
                });
                let mut m_changed = false;
                let mut remove_idx: Option<usize> = None;
                for (i, m) in self.profile.macros.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        m_changed |= ui.checkbox(&mut m.enabled, &m.name).changed();
                        ui.label("Key:");
                        for (lbl, k) in [("Q", "q"), ("E", "e"), ("M4", "mouse4"), ("M5", "mouse5"), ("W↑", "wheelup")] {
                            if ui.selectable_label(m.key == k, lbl).clicked() {
                                m.key = k.into();
                                m_changed = true;
                            }
                        }
                        if ui.small_button("✕").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    self.profile.macros.remove(idx);
                    m_changed = true;
                }
                if m_changed {
                    save_profile(&self.profile);
                    if let Some(ref ctrl) = self.hook_ctrl {
                        ctrl.update_profile(self.profile.clone());
                    }
                }
                if changed {
                    save_settings(&self.cfg);
                }
            });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(18.0))
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    // Left Card: Device & Wireless ADB + Android / iPhone tabs
                    card_frame(false).show(&mut cols[0], |ui| {
                        ui.horizontal(|ui| {
                            let hdr = if self.platform_ios {
                                "DEVICE & APPLE USB (iOS)"
                            } else {
                                "DEVICE & WIRELESS ADB"
                            };
                            ui.label(egui::RichText::new(hdr).strong().size(12.0).color(TEXT));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if self.platform_ios {
                                    if !self.ios_devices.is_empty() {
                                        pill_badge(ui, "Connected", BG, GREEN);
                                    } else {
                                        pill_badge(ui, "Under Dev", BG, YELLOW);
                                    }
                                } else if self.info.is_some() {
                                    pill_badge(ui, "Ready", BG, YELLOW);
                                } else {
                                    pill_badge(ui, "Waiting", MUTED, CARD_HOVER);
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.selectable_label(!self.platform_ios, "Android").clicked() {
                                self.platform_ios = false;
                            }
                            if ui.selectable_label(self.platform_ios, "iPhone (iOS)").clicked() {
                                self.platform_ios = true;
                                if self.ios_usbmux == ios::UsbmuxState::Unknown {
                                    let out = self.async_ios_scan.clone();
                                    std::thread::spawn(move || {
                                        *out.lock().unwrap() = Some(ios::list_devices());
                                    });
                                }
                            }
                        });
                        ui.separator();

                        if self.platform_ios {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("iPhone / iPad (iOS)").strong().size(14.0).color(TEXT));
                                pill_badge(ui, "UNDER DEVELOPMENT", BG, YELLOW);
                            });
                            ui.label(
                                egui::RichText::new("iOS support is currently under development and pending physical iPhone testing.")
                                    .size(11.5)
                                    .color(MUTED),
                            );
                            ui.add_space(8.0);

                            // Connection diagram preview
                            draw_diagram(
                                ui,
                                self.ios_mode == ios::IosConnectionMode::AirPlay,
                                !self.ios_devices.is_empty(),
                                true,
                            );
                            ui.add_space(8.0);

                            // Apple USB service status & live iOS device list card
                            egui::Frame::none()
                                .fill(CARD_HOVER)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .rounding(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("APPLE USB CONNECTION").size(10.5).strong().color(MUTED));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.small_button("Scan iPhone").clicked() {
                                                let out = self.async_ios_scan.clone();
                                                std::thread::spawn(move || {
                                                    *out.lock().unwrap() = Some(ios::list_devices());
                                                });
                                            }
                                            match self.ios_usbmux {
                                                ios::UsbmuxState::Available => pill_badge(ui, "Detected", BG, GREEN),
                                                ios::UsbmuxState::NotRunning => pill_badge(ui, "Not Running", TEXT, BORDER),
                                                ios::UsbmuxState::Unknown => pill_badge(ui, "Checking...", MUTED, CARD),
                                            }
                                        });
                                    });
                                    ui.add_space(4.0);
                                    if self.ios_devices.is_empty() {
                                        ui.label(
                                            egui::RichText::new("No iPhone detected — install Apple Devices / iTunes & trust this PC.")
                                                .size(11.0)
                                                .color(MUTED),
                                        );
                                    } else {
                                        for dev in &self.ios_devices {
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new(&dev.label).strong().color(YELLOW));
                                                if ui.small_button("Test Touch Bridge").clicked() {
                                                    let did = dev.device_id;
                                                    let out = self.async_ios_wda.clone();
                                                    self.ios_wda_status = "Testing iOS touch bridge...".into();
                                                    std::thread::spawn(move || {
                                                        *out.lock().unwrap() = Some(ios::check_wda_status(did));
                                                    });
                                                }
                                            });
                                            if let Some(ref dinfo) = dev.details {
                                                ui.add_space(4.0);
                                                ui.columns(2, |sc| {
                                                    sc[0].label(egui::RichText::new("DEVICE & MODEL").size(9.5).color(MUTED));
                                                    sc[0].label(egui::RichText::new(format!("{} ({})", dinfo.marketing_name, dinfo.product_type)).strong().size(11.5));
                                                    sc[0].add_space(3.0);
                                                    sc[0].label(egui::RichText::new("NAME & CLASS").size(9.5).color(MUTED));
                                                    sc[0].label(egui::RichText::new(format!("{} · {}", dinfo.device_name, dinfo.device_class)).size(11.5));
                                                    sc[1].label(egui::RichText::new("iOS VERSION").size(9.5).color(MUTED));
                                                    let bat_s = dinfo.battery_level.map(|b| format!(" · {b}%")).unwrap_or_default();
                                                    sc[1].label(egui::RichText::new(format!("iOS {} ({}){bat_s}", dinfo.ios_version, dinfo.build_version)).strong().size(11.5).color(CYAN));
                                                    sc[1].add_space(3.0);
                                                    sc[1].label(egui::RichText::new("CPU & HARDWARE").size(9.5).color(MUTED));
                                                    sc[1].label(egui::RichText::new(format!("{} · {} · {}", dinfo.cpu_arch, dinfo.hardware_model, dinfo.paired_hint)).size(11.0));
                                                });
                                            } else {
                                                ui.label(egui::RichText::new(format!("UDID: {} · PID: 0x{:04X}", dev.udid, dev.product_id)).size(10.5).color(MUTED));
                                            }
                                        }
                                    }
                                    if !self.ios_wda_status.is_empty() {
                                        ui.label(egui::RichText::new(&self.ios_wda_status).size(11.0).color(GREEN));
                                    }
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("Mode:").size(11.5).color(MUTED));
                                        ui.selectable_value(&mut self.ios_mode, ios::IosConnectionMode::UsbMirror, "USB Mirror");
                                        ui.selectable_value(&mut self.ios_mode, ios::IosConnectionMode::AirPlay, "AirPlay");
                                        ui.selectable_value(&mut self.ios_mode, ios::IosConnectionMode::BleHid, "BLE HID");
                                    });
                                });

                            ui.add_space(8.0);
                            egui::Frame::none()
                                .fill(CARD_HOVER)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .rounding(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("iOS TOUCH BRIDGE SETUP (WDA)").size(10.5).strong().color(CYAN));
                                    ui.add_space(3.0);
                                    for step in ios::wda_setup_steps() {
                                        ui.label(egui::RichText::new(step).size(11.0).color(MUTED));
                                    }
                                });

                            ui.add_space(8.0);
                            egui::Frame::none()
                                .fill(CARD_HOVER)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .rounding(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("iOS ROADMAP (UNDER DEVELOPMENT)").size(10.5).strong().color(YELLOW));
                                    ui.add_space(4.0);
                                    for (title, detail) in ios::roadmap_items() {
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("•").color(YELLOW));
                                            ui.label(egui::RichText::new(title).strong().size(11.5).color(TEXT));
                                            ui.label(egui::RichText::new(format!("— {detail}")).size(11.0).color(MUTED));
                                        });
                                    }
                                });
                        } else {
                            let is_wifi = self.selected_serial.as_deref().is_some_and(|s| s.contains(':'));
                            draw_diagram(ui, is_wifi, self.info.is_some(), false);
                            ui.add_space(6.0);

                            if self.devices.is_empty() {
                                if let Some(ref pname) = self.usb_phone_hint {
                                    egui::Frame::none()
                                        .fill(BLUE_TAB)
                                        .stroke(egui::Stroke::new(1.0_f32, YELLOW))
                                        .rounding(8.0)
                                        .inner_margin(10.0)
                                        .show(ui, |ui| {
                                            ui.label(egui::RichText::new(format!("USB Cable Detected: {pname}")).strong().color(YELLOW));
                                            ui.label(egui::RichText::new("1-time setup needed: Enable USB Debugging in Developer Options & tap Allow.").size(11.5).color(TEXT));
                                            if ui.small_button("Open 1-Min Setup Guide").clicked() {
                                                self.show_guide = true;
                                            }
                                        });
                                } else {
                                    ui.label(egui::RichText::new("Plug in your Android phone over USB or connect via Wi-Fi.").color(MUTED));
                                }
                            } else {
                                for d in &self.devices {
                                    let sel = self.selected_serial.as_ref() == Some(&d.serial);
                                    if ui.selectable_label(sel, format!("{}  ({})  [{}]", d.model, d.serial, d.state)).clicked() {
                                        self.selected_serial = Some(d.serial.clone());
                                        self.info = None;
                                    }
                                    if d.state == "unauthorized" {
                                        ui.label(egui::RichText::new("-> Unlock your phone & tap 'Allow USB debugging' on the popup!").size(11.5).color(YELLOW));
                                    }
                                }
                            }

                            if let Some(ref info) = self.info {
                                ui.add_space(6.0);
                                egui::Frame::none().fill(CARD_HOVER).stroke(egui::Stroke::new(1.0_f32, BORDER)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                                    let title = if info.market_name != info.model {
                                        format!("{} ({})", info.market_name, info.model)
                                    } else {
                                        info.model.clone()
                                    };
                                    ui.columns(2, |sc| {
                                        sc[0].label(egui::RichText::new("DEVICE NAME & MODEL").size(10.0).color(MUTED));
                                        sc[0].label(egui::RichText::new(&title).strong());
                                        sc[0].add_space(4.0);
                                        sc[0].label(egui::RichText::new("DISPLAY & REFRESH").size(10.0).color(MUTED));
                                        sc[0].label(egui::RichText::new(format!("{} x {} px · {}", info.width, info.height, info.refresh_hz)).strong().color(CYAN));
                                        sc[0].add_space(4.0);
                                        sc[0].label(egui::RichText::new("CHIPSET & RAM").size(10.0).color(MUTED));
                                        sc[0].label(egui::RichText::new(format!("{} · {}", info.chipset, info.ram)).strong().color(TEXT));
                                        sc[1].label(egui::RichText::new("ANDROID · BATTERY · TEMP").size(10.0).color(MUTED));
                                        let sdk_s = if info.sdk.is_empty() { String::new() } else { format!(" (SDK {})", info.sdk) };
                                        let temp_s = if info.temp_c.is_empty() { String::new() } else { format!(" · {}", info.temp_c) };
                                        sc[1].label(egui::RichText::new(format!("Android {}{} · {}{}", info.android, sdk_s, info.battery, temp_s)).strong().color(GREEN));
                                        sc[1].add_space(4.0);
                                        sc[1].label(egui::RichText::new("VIDEO CODEC & LINK").size(10.0).color(MUTED));
                                        sc[1].label(egui::RichText::new(format!("{} · {}", info.codecs, info.usb)).strong());
                                        sc[1].add_space(4.0);
                                        sc[1].label(egui::RichText::new("BRAND & SERIAL").size(10.0).color(MUTED));
                                        let b = if info.brand.is_empty() { "Android" } else { info.brand.as_str() };
                                        sc[1].label(egui::RichText::new(format!("{b} · {}", info.serial)).size(11.0).color(MUTED));
                                    });
                                });
                            }

                            ui.add_space(8.0);
                            egui::Frame::none().fill(CARD_HOVER).stroke(egui::Stroke::new(1.0_f32, BORDER)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                                ui.label(egui::RichText::new("WIRELESS (WI-FI) ADB").size(10.5).strong().color(MUTED));
                                ui.horizontal(|ui| {
                                    ui.add(egui::TextEdit::singleline(&mut self.wifi_addr).hint_text("192.168.1.50:5555").desired_width(170.0));
                                    if ui.button("Scan").clicked() {
                                        let out = self.async_scan.clone();
                                        self.wifi_status = "Scanning Wi-Fi...".into();
                                        std::thread::spawn(move || { *out.lock().unwrap() = Some(mdns_scan()); });
                                    }
                                    if ui.button("Connect").clicked() && !self.wifi_addr.trim().is_empty() {
                                        let addr = self.wifi_addr.clone();
                                        let out = self.async_wifi.clone();
                                        std::thread::spawn(move || {
                                            let (ok, msg) = connect_wifi(&addr);
                                            *out.lock().unwrap() = Some((ok, addr, msg));
                                        });
                                    }
                                    if let Some(ref ser) = self.selected_serial {
                                        if ser.contains(':') {
                                            if ui.button("Disconnect").clicked() {
                                                disconnect_wifi(ser);
                                                self.wifi_status = "Disconnected".into();
                                            }
                                        } else if ui.button("USB -> Wi-Fi").clicked() {
                                            let s = ser.clone();
                                            let out = self.async_wifi.clone();
                                            std::thread::spawn(move || { *out.lock().unwrap() = Some(usb_to_wifi(&s, 5555)); });
                                        }
                                    }
                                });
                                if ui.button(if self.show_pair { "Android 11+ Pairing -" } else { "Android 11+ Pairing +" }).clicked() {
                                    self.show_pair = !self.show_pair;
                                }
                                if self.show_pair {
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut self.pair_addr).hint_text("IP:PairPort").desired_width(140.0));
                                        ui.add(egui::TextEdit::singleline(&mut self.pair_code).hint_text("6-digit code").desired_width(82.0));
                                        if ui.button("Pair").clicked() {
                                            let a = self.pair_addr.clone();
                                            let c = self.pair_code.clone();
                                            let out = self.async_wifi.clone();
                                            std::thread::spawn(move || {
                                                let (ok, msg) = pair_wifi(&a, &c);
                                                *out.lock().unwrap() = Some((ok, String::new(), msg));
                                            });
                                        }
                                        if ui.button("QR Pair").clicked() {
                                            let t = std::time::SystemTime::now()
                                                .duration_since(std::time::UNIX_EPOCH)
                                                .map(|d| d.subsec_nanos())
                                                .unwrap_or(123456);
                                            let svc = format!("OFFLINEE-{:04}", t % 10000);
                                            let pass = format!("{:06}", (t / 7) % 1_000_000);
                                            self.qr_payload = Some(format!("WIFI:T:ADB;S:{svc};P:{pass};;"));
                                            self.wifi_status = "Scan QR in Phone -> Wireless debugging -> Pair with QR".into();
                                            let out = self.async_wifi.clone();
                                            std::thread::spawn(move || {
                                                for _ in 0..30 {
                                                    if let Some((ok, info)) = qr_pair_step(&svc, &pass) {
                                                        let serial = if ok { info.clone() } else { String::new() };
                                                        let msg = if ok { format!("QR Paired & Connected: {info}") } else { info };
                                                        *out.lock().unwrap() = Some((ok, serial, msg));
                                                        return;
                                                    }
                                                    std::thread::sleep(Duration::from_secs(2));
                                                }
                                            });
                                        }
                                    });
                                    if let Some(ref payload) = self.qr_payload {
                                        if let Ok(code) = qrcode::QrCode::new(payload.as_bytes()) {
                                            let w = code.width();
                                            let cell = 3.0f32;
                                            let pad = 6.0f32;
                                            let total = w as f32 * cell + pad * 2.0;
                                            ui.horizontal(|ui| {
                                                let (rect, _) = ui.allocate_exact_size(egui::vec2(total, total), egui::Sense::hover());
                                                let p = ui.painter();
                                                p.rect_filled(rect, 4.0, egui::Color32::WHITE);
                                                for y in 0..w {
                                                    for x in 0..w {
                                                        if code[(x, y)] == qrcode::Color::Dark {
                                                            let r = egui::Rect::from_min_size(
                                                                egui::pos2(rect.left() + pad + x as f32 * cell, rect.top() + pad + y as f32 * cell),
                                                                egui::vec2(cell, cell),
                                                            );
                                                            p.rect_filled(r, 0.0, egui::Color32::BLACK);
                                                        }
                                                    }
                                                }
                                                ui.vertical(|ui| {
                                                    ui.label(egui::RichText::new("Scan with Phone Camera / Wireless Debugging").size(11.0).color(CYAN));
                                                    if ui.small_button("Close QR").clicked() {
                                                        self.qr_payload = None;
                                                    }
                                                });
                                            });
                                        }
                                    }
                                }
                                if !self.wifi_status.is_empty() {
                                    ui.label(egui::RichText::new(&self.wifi_status).size(11.5).color(MUTED));
                                }
                            });

                            if let Some(ref ser) = self.selected_serial {
                                let s = ser.clone();
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("PHONE:").size(10.5).strong().color(MUTED));
                                    if ui.button("Back").clicked() { send_keyevent(&s, 4); }
                                    if ui.button("Home").clicked() { send_keyevent(&s, 3); }
                                    if ui.button("Vol -").clicked() { send_keyevent(&s, 25); }
                                    if ui.button("Vol +").clicked() { send_keyevent(&s, 24); }
                                    if ui.button("Wake").clicked() { send_keyevent(&s, 224); }
                                    if ui.button("Shot").clicked() {
                                        let ser_c = s.clone();
                                        let out = self.async_boost.clone();
                                        self.status_msg = "Capturing screenshot...".into();
                                        std::thread::spawn(move || {
                                            *out.lock().unwrap() = Some(capture_screenshot(&ser_c));
                                        });
                                    }
                                    let is_rec = self.rec_proc.is_some();
                                    let rec_btn = egui::Button::new(
                                        egui::RichText::new(if is_rec { "STOP REC" } else { "REC" })
                                            .strong()
                                            .color(if is_rec { BG } else { egui::Color32::from_rgb(255, 95, 95) }),
                                    )
                                    .fill(if is_rec { egui::Color32::from_rgb(255, 95, 95) } else { CARD_HOVER });
                                    if ui.add(rec_btn).clicked() {
                                        if let Some((child, dest)) = self.rec_proc.take() {
                                            let out = self.async_boost.clone();
                                            let fname = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
                                            self.status_msg = "Saving recording...".into();
                                            std::thread::spawn(move || {
                                                stop_recording(child);
                                                *out.lock().unwrap() = Some(format!("Saved Videos/Offline/{fname}"));
                                            });
                                        } else {
                                            match start_recording(&s, self.cfg.max_size, self.cfg.max_fps, &self.cfg.bitrate, self.cfg.audio) {
                                                Ok((c, dest)) => {
                                                    self.rec_proc = Some((c, dest));
                                                    self.status_msg = "Recording MP4...".into();
                                                }
                                                Err(e) => self.status_msg = format!("Record error: {e}"),
                                            }
                                        }
                                    }
                                    let boost_btn = egui::Button::new(egui::RichText::new("Boost").strong().color(BG)).fill(GREEN);
                                    if ui.add(boost_btn).clicked() {
                                        let ser_c = s.clone();
                                        let out = self.async_boost.clone();
                                        self.status_msg = "Boosting phone...".into();
                                        std::thread::spawn(move || {
                                            *out.lock().unwrap() = Some(boost_android_game(&ser_c));
                                        });
                                    }
                                });
                            }
                        }
                    });

                    // Right Card: Mode Selection & Emulator Controls
                    card_frame(false).show(&mut cols[1], |ui| {
                        ui.label(egui::RichText::new("MODE & EMULATOR CONTROLS").strong().size(12.0).color(TEXT));
                        ui.add_space(4.0);

                        ui.columns(2, |mc| {
                            card_frame(!self.phone_only).show(&mut mc[0], |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Show on this PC").strong());
                                    if !self.phone_only {
                                        pill_badge(ui, "Selected", BG, YELLOW);
                                    }
                                });
                                ui.label(egui::RichText::new("Low-latency video stream on PC monitor").size(11.0).color(MUTED));
                                ui.checkbox(&mut self.screen_off, "Turn off phone screen");
                                if self.phone_only && ui.button("Select").clicked() {
                                    self.phone_only = false;
                                }
                            });
                            card_frame(self.phone_only).show(&mut mc[1], |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Play on the phone").strong());
                                    if self.phone_only {
                                        pill_badge(ui, "Selected", BG, YELLOW);
                                    }
                                });
                                ui.label(egui::RichText::new("Control phone directly — zero GPU decode").size(11.0).color(MUTED));
                                ui.add_space(4.0);
                                if !self.phone_only && ui.button("Select").clicked() {
                                    self.phone_only = true;
                                }
                            });
                        });

                        ui.add_space(8.0);
                        egui::Frame::none().fill(CARD_HOVER).stroke(egui::Stroke::new(1.0_f32, BORDER)).rounding(10.0).inner_margin(12.0).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let mut map_toggle = self.mapping_on;
                                if ui.checkbox(&mut map_toggle, egui::RichText::new("Enable Key Mapping").strong()).changed() {
                                    self.toggle_mapping(map_toggle);
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if let Some(ref ctrl) = self.hook_ctrl {
                                        let (active, _) = ctrl.hud_snapshot();
                                        if active {
                                            pill_badge(ui, "ACTIVE (F1)", BG, GREEN);
                                        } else {
                                            pill_badge(ui, "PAUSED (F1)", BG, YELLOW);
                                        }
                                    } else {
                                        pill_badge(ui, "OFF", MUTED, CARD);
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut self.lock_mouse, "Lock mouse").changed() {
                                    if let Some(ref ctrl) = self.hook_ctrl {
                                        ctrl.set_mouse_lock(self.lock_mouse);
                                    }
                                }
                                ui.checkbox(&mut self.show_hud, "Show key HUD");
                                ui.checkbox(&mut self.show_crosshair, "Crosshair");
                            });
                            if ui.add(egui::Slider::new(&mut self.cfg.hud_opacity, 20..=100).text("HUD Opacity %")).changed() {
                                save_settings(&self.cfg);
                            }

                            let mut changed = false;
                            changed |= ui.add(egui::Slider::new(&mut self.profile.aim.sensitivity, 0.1..=3.0).text("Aim X")).changed();
                            changed |= ui.add(egui::Slider::new(&mut self.profile.aim.sensitivity_y, 0.1..=2.0).text("Aim Y")).changed();
                            changed |= ui.add(egui::Slider::new(&mut self.profile.aim.fire_drag_y, 0.5..=2.0).text("Fire Drag Y")).changed();
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(&mut self.profile.aim.accel, "Mouse Accel").changed();
                                ui.add(egui::Slider::new(&mut self.profile.aim.deadzone, 0..=4).text("Anti-Jitter"));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Profile:");
                                for pname in PROFILE_NAMES {
                                    if ui.selectable_label(self.profile.name == pname, pname).clicked() {
                                        self.profile = load_profile(pname);
                                        self.cfg.active_profile = pname.into();
                                        save_settings(&self.cfg);
                                        if let Some(ref ctrl) = self.hook_ctrl {
                                            ctrl.update_profile(self.profile.clone());
                                        }
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Fire mode:");
                                if ui.selectable_label(self.profile.fire.mode == "hold", "Hold").clicked() {
                                    self.profile.fire.mode = "hold".into();
                                    changed = true;
                                }
                                if ui.selectable_label(self.profile.fire.mode == "tap", "Tap").clicked() {
                                    self.profile.fire.mode = "tap".into();
                                    changed = true;
                                }
                                if ui.small_button("Reset Aim").clicked() {
                                    self.profile.aim.sensitivity = 0.75;
                                    self.profile.aim.sensitivity_y = 0.55;
                                    self.profile.aim.fire_drag_y = 1.15;
                                    self.profile.aim.accel = false;
                                    self.profile.aim.deadzone = 0;
                                    changed = true;
                                }
                            });
                            if changed {
                                save_profile(&self.profile);
                                if let Some(ref ctrl) = self.hook_ctrl {
                                    ctrl.update_profile(self.profile.clone());
                                }
                            }

                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Edit on live game").clicked() {
                                    self.show_live_editor = !self.show_live_editor;
                                    self.editor_alpha_applied = false;
                                    if self.show_live_editor {
                                        send_main_window_behind_game();
                                    }
                                }
                                if ui.button("Export .json").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_file_name(format!("{}.json", self.profile.name))
                                        .add_filter("Offline Profile", &["json"])
                                        .save_file()
                                    {
                                        if let Ok(txt) = serde_json::to_string_pretty(&self.profile) {
                                            if fs::write(&path, txt).is_ok() {
                                                self.status_msg = format!("Exported {}", self.profile.name);
                                            }
                                        }
                                    }
                                }
                                if ui.button("Import .json").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("Offline Profile", &["json"])
                                        .pick_file()
                                    {
                                        if let Ok(txt) = fs::read_to_string(&path) {
                                            if let Ok(p) = serde_json::from_str::<KeymapProfile>(&txt) {
                                                self.profile = p;
                                                save_profile(&self.profile);
                                                if let Some(ref ctrl) = self.hook_ctrl {
                                                    ctrl.update_profile(self.profile.clone());
                                                }
                                                self.status_msg = format!("Loaded {}", self.profile.name);
                                            } else {
                                                self.status_msg = "Invalid profile JSON".into();
                                            }
                                        }
                                    }
                                }
                            });
                        });

                        ui.add_space(10.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let running = self.scrcpy_proc.is_some();
                            let can_start = self.selected_serial.is_some() && !running;
                            let btn_txt = if running { "Session Running" } else { "  Start Playing  " };
                            let (txt_col, fill_col, stroke_col) = if can_start {
                                (BG, YELLOW, YELLOW)
                            } else if running {
                                (GREEN, CARD_HOVER, GREEN)
                            } else {
                                (MUTED, CARD_HOVER, BORDER)
                            };
                            let btn = egui::Button::new(egui::RichText::new(btn_txt).strong().size(14.0).color(txt_col))
                                .fill(fill_col)
                                .stroke(egui::Stroke::new(1.2_f32, stroke_col))
                                .rounding(8.0);
                            if ui.add_enabled(can_start, btn).clicked() {
                                if let Some(ref ser) = self.selected_serial {
                                    if !self.phone_only && self.cfg.monitor_16_9 != "off" {
                                        set_display_aspect_16_9(ser, &self.cfg.monitor_16_9);
                                        self.applied_16_9_serial = Some(ser.clone());
                                    }
                                    match launch_scrcpy(
                                        ser,
                                        self.phone_only,
                                        self.screen_off,
                                        self.cfg.max_fps,
                                        self.cfg.max_size,
                                        &self.cfg.bitrate,
                                        &self.cfg.codec,
                                        self.cfg.audio,
                                        self.cfg.no_mipmaps,
                                        &self.cfg.video_encoder,
                                        self.cfg.low_latency_codec,
                                        self.cfg.no_control,
                                        self.cfg.fullscreen,
                                        &self.cfg.virtual_display,
                                        self.cfg.virtual_dpi,
                                    ) {
                                        Ok(child) => {
                                            logger::log(
                                                "SCRCPY",
                                                format!(
                                                    "Launched (res={}, fps={}, br={}, codec={}, low_lat={}, no_ctrl={})",
                                                    if self.cfg.max_size == 0 { "Native".into() } else { self.cfg.max_size.to_string() },
                                                    self.cfg.max_fps,
                                                    self.cfg.bitrate,
                                                    self.cfg.codec,
                                                    self.cfg.low_latency_codec,
                                                    self.cfg.no_control
                                                ),
                                            );
                                            if self.cfg.max_size == 0 && self.cfg.max_fps > 60 {
                                                logger::log("PERF", "Native resolution + >60fps uses heavy phone encoder; switch to Low-End Smooth (1280/60) or Balanced (1600/60) in Settings for 0 FPS drop");
                                            }
                                            self.scrcpy_proc = Some(child);
                                            self.icon_ticks = 0;
                                            self.status_msg = "Session active".into();
                                            if !self.mapping_on {
                                                self.toggle_mapping(true);
                                            }
                                        }
                                        Err(e) => self.status_msg = format!("Launch error: {e}"),
                                    }
                                }
                            }
                        });
                    });
                });
            });

        self.sync_overlay();
        self.render_live_editor(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(ctrl) = self.hook_ctrl.take() {
            ctrl.stop();
        }
        if let Some((child, _)) = self.rec_proc.take() {
            stop_recording(child);
        }
        if let Some(ser) = self.applied_16_9_serial.take() {
            reset_display_size(&ser);
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 660.0])
            .with_icon(std::sync::Arc::new(make_app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "Offline",
        opts,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(OfflineApp::new()))
        }),
    )
}
