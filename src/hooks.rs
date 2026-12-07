use crate::adb::focus_scrcpy_window;
use crate::injector::TouchInjector;
use crate::keymap::{joystick_point, KeymapProfile, MacroStep};
use crate::logger;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, ClipCursor, CreateCursor, CreateWindowExW, DestroyWindow, DispatchMessageW,
    GetClipCursor, GetCursorPos, GetMessageW, GetSystemMetrics, PostThreadMessageW, SetCursorPos,
    SetSystemCursor, SetWindowsHookExW, SystemParametersInfoW, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, HHOOK, HWND_MESSAGE, KBDLLHOOKSTRUCT, MSG, OCR_HAND,
    OCR_IBEAM, OCR_NORMAL, SM_CXSCREEN, SM_CYSCREEN, SPI_SETCURSORS,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_INPUT, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
};

const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0002;
const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0008;
const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
const RI_MOUSE_WHEEL: u16 = 0x0400;
const MOUSE_MOVE_ABSOLUTE: u16 = 0x0001;
const WM_MOUSEWHEEL_MSG: u32 = 0x020A;
const WM_XBUTTONDOWN_MSG: u32 = 0x020B;
const WM_XBUTTONUP_MSG: u32 = 0x020C;

struct EngineState {
    injector: TouchInjector,
    profile: KeymapProfile,
    active: bool,
    lock_key_down: bool,
    mouse_lock_enabled: bool,
    lock_key_mode: String,
    suspended: bool,
    firing: bool,
    aim: [f32; 2],
    aim_down: bool,
    last_aim_send: Instant,
    last_ori_refresh: Instant,
    joy_pressed: HashSet<String>,
    joy_down: bool,
    held: HashSet<String>,
    tap_down: HashSet<String>,
    lmb: bool,
    rmb: bool,
    mb4: bool,
    mb5: bool,
    saved_pt: Option<POINT>,
    clip_rc: Option<RECT>,
    locked_now: bool,
}

static GLOBAL: OnceLock<Arc<Mutex<Option<EngineState>>>> = OnceLock::new();
static FAST_BLOCK_CLICKS: AtomicBool = AtomicBool::new(false);
static HUD_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_INPUT_US: AtomicU32 = AtomicU32::new(0);
static HOTKEY_SHOT: AtomicBool = AtomicBool::new(false);
static HOTKEY_REC: AtomicBool = AtomicBool::new(false);
static CTRL_DOWN: AtomicBool = AtomicBool::new(false);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static HUD_KEYS: OnceLock<Mutex<String>> = OnceLock::new();

pub fn take_global_hotkeys() -> (bool, bool) {
    (
        HOTKEY_SHOT.swap(false, Ordering::Relaxed),
        HOTKEY_REC.swap(false, Ordering::Relaxed),
    )
}

fn spawn_macro(inj: TouchInjector, name: String, steps: Vec<MacroStep>) {
    logger::log("MACRO", format!("Run '{name}' ({} steps)", steps.len()));
    std::thread::spawn(move || {
        for (i, step) in steps.into_iter().enumerate() {
            inj.tap(step.x, step.y, 40 + i as i64);
            if step.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(step.delay_ms));
            }
        }
    });
}

fn state_slot() -> &'static Arc<Mutex<Option<EngineState>>> {
    GLOBAL.get_or_init(|| Arc::new(Mutex::new(None)))
}

fn hud_keys_slot() -> &'static Mutex<String> {
    HUD_KEYS.get_or_init(|| Mutex::new(String::new()))
}

fn sync_fast_flags(st: &EngineState) {
    let active = st.active && !st.suspended;
    FAST_BLOCK_CLICKS.store(active && st.mouse_lock_enabled, Ordering::Relaxed);
    HUD_ACTIVE.store(active, Ordering::Relaxed);
    if let Ok(mut hk) = hud_keys_slot().try_lock() {
        let mut keys: Vec<String> = st.joy_pressed.iter().cloned().collect();
        for k in &st.held {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        keys.sort();
        *hk = keys.join(" ");
    }
}

pub struct HookController {
    tid: Arc<Mutex<u32>>,
    stop_flag: Arc<AtomicBool>,
}

impl HookController {
    pub fn start(injector: TouchInjector, profile: KeymapProfile, mouse_lock: bool, lock_key_mode: String) -> Self {
        let aim_c = profile.aim.center;
        *state_slot().lock().unwrap() = Some(EngineState {
            injector,
            profile,
            active: false,
            lock_key_down: false,
            mouse_lock_enabled: mouse_lock,
            lock_key_mode: lock_key_mode.clone(),
            suspended: false,
            firing: false,
            aim: aim_c,
            aim_down: false,
            last_aim_send: Instant::now(),
            last_ori_refresh: Instant::now(),
            joy_pressed: HashSet::new(),
            joy_down: false,
            held: HashSet::new(),
            tap_down: HashSet::new(),
            lmb: false,
            rmb: false,
            mb4: false,
            mb5: false,
            saved_pt: None,
            clip_rc: None,
            locked_now: false,
        });

        let tid = Arc::new(Mutex::new(0u32));
        let stop_flag = Arc::new(AtomicBool::new(false));

        let tid_c = tid.clone();
        let stop_c = stop_flag.clone();

        std::thread::spawn(move || unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let cur_tid = GetCurrentThreadId();
            *tid_c.lock().unwrap() = cur_tid;

            let hwnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("OfflineRawRust"),
                Default::default(),
                0, 0, 0, 0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )
            .unwrap_or(HWND::default());

            if !hwnd.0.is_null() {
                let rid = [RAWINPUTDEVICE {
                    usUsagePage: 0x01,
                    usUsage: 0x02,
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: hwnd,
                }];
                let _ = RegisterRawInputDevices(&rid, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
            }

            let kb_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), HINSTANCE::default(), 0)
                .unwrap_or(HHOOK::default());
            let ms_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(ms_proc), HINSTANCE::default(), 0)
                .unwrap_or(HHOOK::default());

            if mouse_lock {
                if let Some(ref mut st) = *state_slot().lock().unwrap() {
                    sync_fast_flags(st);
                }
            }
            logger::log("HOOK", format!("Hooks started (active=false, lock_key={})", lock_key_mode));

            let mut msg = MSG::default();
            while !stop_c.load(Ordering::Relaxed) {
                let ret = GetMessageW(&mut msg, HWND::default(), 0, 0);
                if ret.0 <= 0 {
                    break;
                }
                if msg.message == WM_INPUT {
                    handle_raw_input(msg.lParam);
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if !kb_hook.0.is_null() {
                let _ = UnhookWindowsHookEx(kb_hook);
            }
            if !ms_hook.0.is_null() {
                let _ = UnhookWindowsHookEx(ms_hook);
            }
            if !hwnd.0.is_null() {
                let _ = DestroyWindow(hwnd);
            }
            if let Some(ref mut st) = *state_slot().lock().unwrap() {
                set_cursor_lock(st, false);
                release_all(st);
                st.injector.close();
            }
            *state_slot().lock().unwrap() = None;
        });

        Self { tid, stop_flag }
    }

    pub fn update_profile(&self, profile: KeymapProfile) {
        if let Some(ref mut st) = *state_slot().lock().unwrap() {
            st.profile = profile;
        }
    }

    pub fn set_mouse_lock(&self, enabled: bool) {
        if let Some(ref mut st) = *state_slot().lock().unwrap() {
            st.mouse_lock_enabled = enabled;
            let want = st.active && !st.suspended && enabled;
            unsafe { set_cursor_lock(st, want); }
            sync_fast_flags(st);
            logger::log("HOOK", format!("Mouse lock {}", if enabled { "enabled" } else { "disabled" }));
        }
    }

    pub fn set_lock_key(&self, mode: &str) {
        if let Some(ref mut st) = *state_slot().lock().unwrap() {
            st.lock_key_mode = mode.to_string();
        }
    }

    pub fn hud_snapshot(&self) -> (bool, String) {
        let active = HUD_ACTIVE.load(Ordering::Relaxed);
        let us = LAST_INPUT_US.load(Ordering::Relaxed);
        let keys = hud_keys_slot().try_lock().map(|s| s.clone()).unwrap_or_default();
        let lat = if us > 0 {
            format!("{:.1}ms", us as f32 / 1000.0)
        } else {
            String::new()
        };
        let txt = match (keys.is_empty(), lat.is_empty()) {
            (true, true) => String::new(),
            (true, false) => lat,
            (false, true) => keys,
            (false, false) => format!("{keys} · {lat}"),
        };
        (active, txt)
    }

    pub fn stop(&self) {
        FAST_BLOCK_CLICKS.store(false, Ordering::Relaxed);
        HUD_ACTIVE.store(false, Ordering::Relaxed);
        if let Some(ref mut st) = *state_slot().lock().unwrap() {
            unsafe {
                set_cursor_lock(st, false);
            }
            release_all(st);
            st.injector.close();
        }
        *state_slot().lock().unwrap() = None;
        self.stop_flag.store(true, Ordering::Relaxed);
        let t = *self.tid.lock().unwrap();
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        logger::log("HOOK", "Hooks stopped");
    }
}

unsafe fn set_cursor_lock(st: &mut EngineState, lock: bool) {
    if lock == st.locked_now {
        return;
    }
    st.locked_now = lock;
    if lock {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            st.saved_pt = Some(pt);
        }
        let (cx, cy) = if let Some((gx, gy, gw, gh)) = focus_scrcpy_window("Offline") {
            (gx + gw / 2, gy + gh / 2)
        } else {
            (
                (GetSystemMetrics(SM_CXSCREEN) / 2).max(100),
                (GetSystemMetrics(SM_CYSCREEN) / 2).max(100),
            )
        };
        let _ = SetCursorPos(cx, cy);
        let rc = RECT { left: cx, top: cy, right: cx + 1, bottom: cy + 1 };
        st.clip_rc = Some(rc);
        let _ = ClipCursor(Some(&rc));
        let and_mask = [0xFFu8; 4];
        let xor_mask = [0x00u8; 4];
        for ocr in [OCR_NORMAL, OCR_IBEAM, OCR_HAND] {
            if let Ok(cur) = CreateCursor(HINSTANCE::default(), 0, 0, 1, 1, and_mask.as_ptr().cast(), xor_mask.as_ptr().cast()) {
                let _ = SetSystemCursor(cur, ocr);
            }
        }
    } else {
        st.clip_rc = None;
        let _ = ClipCursor(None);
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        if let Some(pt) = st.saved_pt.take() {
            let _ = SetCursorPos(pt.x, pt.y);
        }
    }
}

fn release_all(st: &mut EngineState) {
    if st.joy_down {
        let [cx, cy] = st.profile.joystick.center;
        st.injector.up(cx, cy, 1);
        st.joy_down = false;
    }
    if st.aim_down {
        st.injector.up(st.aim[0], st.aim[1], 2);
        st.aim_down = false;
    }
    if st.firing {
        st.injector.up(st.profile.fire.x, st.profile.fire.y, 3);
        st.firing = false;
    }
    for name in st.held.drain().collect::<Vec<_>>() {
        for (idx, b) in st.profile.buttons.iter().enumerate() {
            if b.key == name {
                st.injector.up(b.x, b.y, 10 + idx as i64);
            }
        }
    }
    st.joy_pressed.clear();
    st.tap_down.clear();
    st.suspended = false;
}

fn vk_name(vk: u32) -> String {
    match vk {
        0x20 => "space".into(),
        0x11 | 0xA2 | 0xA3 => "ctrl".into(),
        0x10 | 0xA0 | 0xA1 => "shift".into(),
        0x12 | 0xA4 | 0xA5 => "alt".into(),
        0x0D => "enter".into(),
        0x09 => "tab".into(),
        0x1B => "esc".into(),
        0x70 => "f1".into(),
        0x71 => "f2".into(),
        0x72 => "f3".into(),
        0x73 => "f4".into(),
        0x74 => "f5".into(),
        0x75 => "f6".into(),
        0x76 => "f7".into(),
        0x77 => "f8".into(),
        0x78 => "f9".into(),
        0x26 => "up".into(),
        0x28 => "down".into(),
        0x25 => "left".into(),
        0x27 => "right".into(),
        0x30..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(),
        _ => format!("vk{vk}"),
    }
}

fn is_lock_key(name: &str, mode: &str) -> bool {
    match mode {
        "f1" => name == "f1",
        "f8" => name == "f8",
        _ => name == "f1" || name == "f8",
    }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let t0 = Instant::now();
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
        let name = vk_name(kb.vkCode);

        if name == "ctrl" {
            CTRL_DOWN.store(down, Ordering::Relaxed);
        } else if name == "alt" {
            ALT_DOWN.store(down, Ordering::Relaxed);
        } else if down && CTRL_DOWN.load(Ordering::Relaxed) && ALT_DOWN.load(Ordering::Relaxed) {
            if name == "s" {
                HOTKEY_SHOT.store(true, Ordering::Relaxed);
                return LRESULT(1);
            } else if name == "r" {
                HOTKEY_REC.store(true, Ordering::Relaxed);
                return LRESULT(1);
            }
        }

        let mut guard = state_slot().lock().unwrap();
        if let Some(ref mut st) = *guard {
            if is_lock_key(&name, &st.lock_key_mode) {
                if down && !st.lock_key_down {
                    st.lock_key_down = true;
                    st.active = !st.active;
                    if st.active {
                        if st.last_ori_refresh.elapsed().as_secs() >= 10 {
                            st.last_ori_refresh = Instant::now();
                            let inj = st.injector.clone();
                            std::thread::spawn(move || inj.refresh_orientation());
                        }
                        st.aim = st.profile.aim.center;
                        st.aim_down = false;
                        set_cursor_lock(st, st.mouse_lock_enabled);
                        logger::log("HOOK", format!("{} -> LOCKED (mouse_lock={})", name.to_uppercase(), st.mouse_lock_enabled));
                    } else {
                        set_cursor_lock(st, false);
                        release_all(st);
                        logger::log("HOOK", format!("{} -> PAUSED", name.to_uppercase()));
                    }
                    sync_fast_flags(st);
                } else if !down {
                    st.lock_key_down = false;
                }
                return LRESULT(1);
            }
            if st.active {
                if name == st.profile.aim.suspend_key {
                    if down && !st.suspended {
                        st.suspended = true;
                        set_cursor_lock(st, false);
                        if st.aim_down {
                            st.injector.up(st.aim[0], st.aim[1], 2);
                            st.aim_down = false;
                        }
                        sync_fast_flags(st);
                        logger::log("HOOK", "Aim suspended");
                    } else if !down && st.suspended {
                        st.suspended = false;
                        set_cursor_lock(st, st.mouse_lock_enabled);
                        sync_fast_flags(st);
                        logger::log("HOOK", "Aim resumed");
                    }
                    return LRESULT(1);
                }

                let mut consumed = false;
                if st.profile.joystick.keys.contains_key(&name) {
                    consumed = true;
                    let changed = if down {
                        st.joy_pressed.insert(name.clone())
                    } else {
                        st.joy_pressed.remove(&name)
                    };
                    if changed {
                        let [cx, cy] = st.profile.joystick.center;
                        if st.joy_pressed.is_empty() {
                            if st.joy_down {
                                st.injector.up(cx, cy, 1);
                                st.joy_down = false;
                            }
                        } else {
                            let (px, py) = joystick_point(&st.profile, &st.joy_pressed);
                            if !st.joy_down {
                                st.injector.down(cx, cy, 1);
                                st.joy_down = true;
                            }
                            st.injector.move_to(px, py, 1);
                        }
                    }
                }

                if st.profile.fire.key == name {
                    consumed = true;
                    if st.profile.fire.mode == "hold" {
                        if down && !st.held.contains(&name) {
                            st.held.insert(name.clone());
                            st.injector.down(st.profile.fire.x, st.profile.fire.y, 3);
                        } else if !down && st.held.remove(&name) {
                            st.injector.up(st.profile.fire.x, st.profile.fire.y, 3);
                        }
                    } else if down && st.tap_down.insert(name.clone()) {
                        st.injector.tap(st.profile.fire.x, st.profile.fire.y, 3);
                    } else if !down {
                        st.tap_down.remove(&name);
                    }
                }

                for idx in 0..st.profile.buttons.len() {
                    let b = st.profile.buttons[idx].clone();
                    if b.key == name {
                        consumed = true;
                        let pid = 10 + idx as i64;
                        if b.mode == "hold" {
                            if down && !st.held.contains(&name) {
                                st.held.insert(name.clone());
                                st.injector.down(b.x, b.y, pid);
                            } else if !down && st.held.remove(&name) {
                                st.injector.up(b.x, b.y, pid);
                            }
                        } else if down && st.tap_down.insert(name.clone()) {
                            st.injector.tap(b.x, b.y, pid);
                        } else if !down {
                            st.tap_down.remove(&name);
                        }
                    }
                }

                for m in &st.profile.macros {
                    if m.enabled && m.key == name {
                        consumed = true;
                        if down && st.tap_down.insert(format!("macro:{}", m.name)) {
                            spawn_macro(st.injector.clone(), m.name.clone(), m.steps.clone());
                        } else if !down {
                            st.tap_down.remove(&format!("macro:{}", m.name));
                        }
                    }
                }

                if consumed {
                    sync_fast_flags(st);
                    let us = t0.elapsed().as_micros();
                    LAST_INPUT_US.store(us.min(999_999) as u32, Ordering::Relaxed);
                    if us > 5000 {
                        logger::log("PERF", format!("kb_proc took {}us", us));
                    }
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe extern "system" fn ms_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let m = wparam.0 as u32;
        if (m == WM_LBUTTONDOWN
            || m == WM_LBUTTONUP
            || m == WM_RBUTTONDOWN
            || m == WM_RBUTTONUP
            || m == WM_XBUTTONDOWN_MSG
            || m == WM_XBUTTONUP_MSG
            || m == WM_MOUSEWHEEL_MSG)
            && FAST_BLOCK_CLICKS.load(Ordering::Relaxed)
        {
            return LRESULT(1);
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe fn handle_raw_input(lparam: LPARAM) {
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let mut raw = RAWINPUT::default();
    let res = GetRawInputData(
        HRAWINPUT(lparam.0 as *mut _),
        RID_INPUT,
        Some((&mut raw as *mut RAWINPUT).cast()),
        &mut size,
        std::mem::size_of::<RAWINPUTHEADER>() as u32,
    );
    if res == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE.0 {
        return;
    }
    let mouse = raw.data.mouse;
    if (mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE) != 0 {
        return;
    }
    let dx = mouse.lLastX as f32;
    let dy = mouse.lLastY as f32;
    let flags = mouse.Anonymous.Anonymous.usButtonFlags;
    let wheel_delta = if (flags & RI_MOUSE_WHEEL) != 0 {
        mouse.Anonymous.Anonymous.usButtonData as i16
    } else {
        0
    };
    let t0 = Instant::now();

    let mut guard = state_slot().lock().unwrap();
    let Some(ref mut st) = *guard else { return };

    let lmb_down = (flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 && !st.lmb;
    let lmb_up = (flags & RI_MOUSE_LEFT_BUTTON_UP) != 0 && st.lmb;
    let rmb_down = (flags & RI_MOUSE_RIGHT_BUTTON_DOWN) != 0 && !st.rmb;
    let rmb_up = (flags & RI_MOUSE_RIGHT_BUTTON_UP) != 0 && st.rmb;
    let mb4_down = (flags & RI_MOUSE_BUTTON_4_DOWN) != 0 && !st.mb4;
    let mb4_up = (flags & RI_MOUSE_BUTTON_4_UP) != 0 && st.mb4;
    let mb5_down = (flags & RI_MOUSE_BUTTON_5_DOWN) != 0 && !st.mb5;
    let mb5_up = (flags & RI_MOUSE_BUTTON_5_UP) != 0 && st.mb5;
    if lmb_down { st.lmb = true; } else if lmb_up { st.lmb = false; }
    if rmb_down { st.rmb = true; } else if rmb_up { st.rmb = false; }
    if mb4_down { st.mb4 = true; } else if mb4_up { st.mb4 = false; }
    if mb5_down { st.mb5 = true; } else if mb5_up { st.mb5 = false; }

    if !st.active || st.suspended {
        return;
    }

    // Re-enforce ClipCursor if Windows silently broke it on a focus blip
    if st.locked_now {
        if let Some(rc) = st.clip_rc {
            let mut cur = RECT::default();
            if GetClipCursor(&mut cur).is_ok()
                && (cur.right - cur.left > 2 || cur.bottom - cur.top > 2)
            {
                let _ = ClipCursor(Some(&rc));
            }
        }
    }

    if dx != 0.0 || dy != 0.0 {
        let dz = st.profile.aim.deadzone as f32;
        let idle = st.last_aim_send.elapsed().as_millis() > 50;
        let skip_aim = idle && dz > 0.0 && dx.abs() < dz && dy.abs() < dz;
        if !skip_aim {
            let (nx, ny, reset) = compute_aim_step(
                st.aim,
                st.profile.aim.center,
                dx,
                dy,
                st.profile.aim.sensitivity,
                st.profile.aim.sensitivity_y,
                st.profile.aim.fire_drag_y,
                st.profile.aim.accel,
                st.firing,
                st.aim_down,
            );
            let [cx, cy] = st.profile.aim.center;
            if reset {
                st.injector.up(st.aim[0], st.aim[1], 2);
                st.injector.down(cx, cy, 2);
            }
            st.aim = [nx, ny];
            if !st.aim_down {
                st.injector.down(cx, cy, 2);
                st.aim_down = true;
                st.injector.move_to(nx, ny, 2);
                st.last_aim_send = Instant::now();
            } else if reset || st.last_aim_send.elapsed().as_millis() >= 4 {
                st.injector.move_to(nx, ny, 2);
                st.last_aim_send = Instant::now();
            }
        }
    }

    let fkey = st.profile.fire.key.clone();
    let f_down = (fkey == "left" && lmb_down) || (fkey == "right" && rmb_down);
    let f_up = (fkey == "left" && lmb_up) || (fkey == "right" && rmb_up);
    if f_down {
        st.firing = true;
        logger::log("FIRE", format!("DOWN ({}, {:.2},{:.2})", st.profile.fire.mode, st.profile.fire.x, st.profile.fire.y));
        if st.profile.fire.mode == "hold" {
            st.injector.down(st.profile.fire.x, st.profile.fire.y, 3);
        } else {
            st.injector.tap(st.profile.fire.x, st.profile.fire.y, 3);
        }
    }
    if f_up {
        st.firing = false;
        logger::log("FIRE", "UP");
        if st.profile.fire.mode == "hold" {
            st.injector.up(st.profile.fire.x, st.profile.fire.y, 3);
        }
    }

    for idx in 0..st.profile.buttons.len() {
        let b = st.profile.buttons[idx].clone();
        if b.key == fkey {
            continue;
        }
        let pid = 10 + idx as i64;
        let (bd, bu) = match b.key.as_str() {
            "left" => (lmb_down, lmb_up),
            "right" => (rmb_down, rmb_up),
            "mouse4" => (mb4_down, mb4_up),
            "mouse5" => (mb5_down, mb5_up),
            "wheelup" => (wheel_delta > 0, false),
            "wheeldown" => (wheel_delta < 0, false),
            _ => (false, false),
        };
        if bd {
            if b.mode == "hold" && b.key != "wheelup" && b.key != "wheeldown" {
                st.injector.down(b.x, b.y, pid);
            } else {
                st.injector.tap(b.x, b.y, pid);
            }
        }
        if bu && b.mode == "hold" {
            st.injector.up(b.x, b.y, pid);
        }
    }

    for m in &st.profile.macros {
        if !m.enabled {
            continue;
        }
        let trigger = match m.key.as_str() {
            "left" => lmb_down,
            "right" => rmb_down,
            "mouse4" => mb4_down,
            "mouse5" => mb5_down,
            "wheelup" => wheel_delta > 0,
            "wheeldown" => wheel_delta < 0,
            _ => false,
        };
        if trigger {
            spawn_macro(st.injector.clone(), m.name.clone(), m.steps.clone());
        }
    }

    let us = t0.elapsed().as_micros();
    if us > 0 {
        LAST_INPUT_US.store(us.min(999_999) as u32, Ordering::Relaxed);
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_aim_step(
    cur: [f32; 2],
    center: [f32; 2],
    dx: f32,
    dy: f32,
    sensitivity: f32,
    sensitivity_y: f32,
    fire_drag_y: f32,
    accel: bool,
    firing: bool,
    aim_down: bool,
) -> (f32, f32, bool) {
    let accel_mul = if accel {
        let spd = (dx * dx + dy * dy).sqrt();
        1.0 + (spd / 40.0).min(0.8)
    } else {
        1.0
    };
    let sens = sensitivity * accel_mul;
    let sens_y = sensitivity_y * if firing { fire_drag_y } else { 1.0 };
    let [cx, cy] = center;
    let min_x = if cx >= 0.5 { 0.52 } else { 0.05 };
    let max_x = 0.95;
    let min_y = 0.08;
    let max_y = 0.92;
    let scale = 1000.0;

    // Clamp per-packet step so fast flicks with high sens + accel never double-reset
    let step_x = (dx * sens / scale).clamp(-0.14, 0.14);
    let step_y = (dy * sens * sens_y / scale).clamp(-0.14, 0.14);

    let mut nx = (cur[0] + step_x).clamp(min_x, max_x);
    let mut ny = (cur[1] + step_y).clamp(min_y, max_y);
    let reset = aim_down && (nx <= min_x || nx >= max_x || ny <= min_y || ny >= max_y);
    if reset {
        nx = (cx + step_x).clamp(min_x, max_x);
        ny = (cy + step_y).clamp(min_y, max_y);
    }
    (nx, ny, reset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_smooth_vertical_drag_without_early_reset() {
        let center = [0.7765, 0.50];
        let mut pos = center;
        // 30 consecutive upward micro-drags (dy = -2) with user's exact Free Fire settings
        let mut resets = 0;
        for _ in 0..30 {
            let (nx, ny, reset) = compute_aim_step(pos, center, 0.0, -2.0, 2.13, 1.3, 1.65, true, true, true);
            assert!(ny < pos[1], "upward drag must decrease Y smoothly");
            if reset { resets += 1; }
            pos = [nx, ny];
        }
        assert_eq!(resets, 0, "smooth vertical drag should not prematurely reset");
        assert!(pos[1] < 0.30, "should travel cleanly upward for headshot drag");
    }

    #[test]
    fn aim_fast_flick_clamps_and_resets_cleanly() {
        let center = [0.7765, 0.50];
        let (nx, ny, reset) = compute_aim_step([0.7765, 0.09], center, 0.0, -50.0, 2.13, 1.3, 1.65, true, true, true);
        assert!(reset, "hitting top wall should reset cleanly");
        assert!(ny < center[1] && ny > 0.20, "after reset, ny should move cleanly from center: {ny}");
        assert!((nx - center[0]).abs() < 0.001);
    }

    #[test]
    fn aim_downward_drag_works_full_range() {
        let center = [0.7765, 0.50];
        let mut pos = center;
        for _ in 0..25 {
            let (nx, ny, reset) = compute_aim_step(pos, center, 0.0, 3.0, 2.13, 1.3, 1.0, false, false, true);
            assert!(!reset);
            assert!(ny > pos[1], "downward drag must increase Y smoothly");
            pos = [nx, ny];
        }
        assert!(pos[1] > 0.70, "downward drag should travel past 0.62 smoothly: {}", pos[1]);
    }
}
