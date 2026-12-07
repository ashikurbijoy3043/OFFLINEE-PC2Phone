use crate::adb::find_scrcpy_client_rect;
use crate::keymap::KeymapProfile;
use std::sync::{Arc, Mutex};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse,
    EndPaint, FillRect, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode,
    SetTextColor, DT_CENTER, DT_SINGLELINE, DT_VCENTER, HBRUSH, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    SetLayeredWindowAttributes, SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST,
    LWA_ALPHA, LWA_COLORKEY, MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};

#[derive(Clone, PartialEq)]
pub struct OverlaySnapshot {
    pub show_crosshair: bool,
    pub cross_style: String,
    pub cross_color: String,
    pub cross_size: u8,
    pub show_hud: bool,
    pub hud_opacity: u8,
    pub locked: bool,
    pub keys_txt: String,
    pub profile: KeymapProfile,
    pub rect: (i32, i32, i32, i32),
}

impl Default for OverlaySnapshot {
    fn default() -> Self {
        Self {
            show_crosshair: false,
            cross_style: "cross".into(),
            cross_color: "yellow".into(),
            cross_size: 10,
            show_hud: false,
            hud_opacity: 63,
            locked: false,
            keys_txt: String::new(),
            profile: KeymapProfile::default(),
            rect: (100, 100, 960, 540),
        }
    }
}

pub struct OverlayController {
    shared: Arc<Mutex<OverlaySnapshot>>,
    cross_hwnd: Arc<Mutex<isize>>,
    hud_hwnd: Arc<Mutex<isize>>,
    last_snap: OverlaySnapshot,
}

impl OverlayController {
    pub fn new() -> Self {
        let shared = Arc::new(Mutex::new(OverlaySnapshot::default()));
        let cross_hwnd = Arc::new(Mutex::new(0isize));
        let hud_hwnd = Arc::new(Mutex::new(0isize));

        let shared_c = shared.clone();
        let cross_c = cross_hwnd.clone();
        let hud_c = hud_hwnd.clone();

        std::thread::spawn(move || unsafe {
            run_overlay_loop(shared_c, cross_c, hud_c);
        });

        Self {
            shared,
            cross_hwnd,
            hud_hwnd,
            last_snap: OverlaySnapshot::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        show_crosshair: bool,
        cross_style: &str,
        cross_color: &str,
        cross_size: u8,
        show_hud: bool,
        hud_opacity: u8,
        locked: bool,
        keys_txt: String,
        profile: &KeymapProfile,
    ) {
        if !show_crosshair && !show_hud && !self.last_snap.show_crosshair && !self.last_snap.show_hud {
            return;
        }
        let found_rect = find_scrcpy_client_rect("Offline");
        let show_cross = show_crosshair && found_rect.is_some();
        let show_h = show_hud && found_rect.is_some();
        let rect = found_rect.unwrap_or((100, 100, 960, 540));

        let snap = OverlaySnapshot {
            show_crosshair: show_cross,
            cross_style: cross_style.to_string(),
            cross_color: cross_color.to_string(),
            cross_size,
            show_hud: show_h,
            hud_opacity,
            locked,
            keys_txt,
            profile: profile.clone(),
            rect,
        };

        if snap == self.last_snap {
            return;
        }
        let rect_changed = snap.rect != self.last_snap.rect;
        let vis_changed = snap.show_crosshair != self.last_snap.show_crosshair
            || snap.show_hud != self.last_snap.show_hud
            || snap.hud_opacity != self.last_snap.hud_opacity;
        self.last_snap = snap.clone();
        *self.shared.lock().unwrap() = snap.clone();

        unsafe {
            let ch = *self.cross_hwnd.lock().unwrap();
            if ch != 0 {
                let hwnd = HWND(ch as *mut _);
                if snap.show_crosshair {
                    let (gx, gy, gw, gh) = snap.rect;
                    let cx = gx + gw / 2 - 24;
                    let cy = gy + gh / 2 - 24;
                    if rect_changed || vis_changed {
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            cx,
                            cy,
                            48,
                            48,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                } else if vis_changed {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }

            let hh = *self.hud_hwnd.lock().unwrap();
            if hh != 0 {
                let hwnd = HWND(hh as *mut _);
                if snap.show_hud {
                    let (gx, gy, gw, gh) = snap.rect;
                    let alpha = ((snap.hud_opacity as f32 / 100.0) * 255.0).clamp(40.0, 255.0) as u8;
                    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_COLORKEY | LWA_ALPHA);
                    if rect_changed || vis_changed {
                        let _ = SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            gx,
                            gy,
                            gw,
                            gh,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                } else if vis_changed {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
    }
}

static OVERLAY_STATE: std::sync::OnceLock<Arc<Mutex<OverlaySnapshot>>> = std::sync::OnceLock::new();
static CROSS_HWND_ID: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let snap = OVERLAY_STATE
            .get()
            .map(|s| s.lock().unwrap().clone())
            .unwrap_or_default();

        let is_cross = hwnd.0 as isize == CROSS_HWND_ID.load(std::sync::atomic::Ordering::Relaxed);
        let black_brush = CreateSolidBrush(COLORREF(0x0000_0000));

        if is_cross {
            let rc = RECT { left: 0, top: 0, right: 48, bottom: 48 };
            FillRect(hdc, &rc, black_brush);
            let main_col = match snap.cross_color.as_str() {
                "green" => COLORREF(0x0084_DC3D),
                "cyan" => COLORREF(0x00FF_E500),
                "red" => COLORREF(0x0033_33FF),
                _ => COLORREF(0x0000_D4FF), // yellow #FFD400 in BGR
            };
            let sz = (snap.cross_size as i32).clamp(4, 20);
            let mid = 24;
            let pen = CreatePen(PS_SOLID, 2, main_col);
            let old_pen = SelectObject(hdc, pen);

            match snap.cross_style.as_str() {
                "dot" => {
                    let r = (sz / 3).clamp(2, 6);
                    let brush = CreateSolidBrush(main_col);
                    let old_b = SelectObject(hdc, brush);
                    let _ = Ellipse(hdc, mid - r, mid - r, mid + r, mid + r);
                    SelectObject(hdc, old_b);
                    let _ = DeleteObject(brush);
                }
                "circle" => {
                    let old_b = SelectObject(hdc, HBRUSH(std::ptr::null_mut()));
                    let _ = Ellipse(hdc, mid - sz, mid - sz, mid + sz, mid + sz);
                    SelectObject(hdc, old_b);
                    let dot_b = CreateSolidBrush(main_col);
                    let old_b2 = SelectObject(hdc, dot_b);
                    let _ = Ellipse(hdc, mid - 2, mid - 2, mid + 2, mid + 2);
                    SelectObject(hdc, old_b2);
                    let _ = DeleteObject(dot_b);
                }
                _ => {
                    let gap = (sz / 3).clamp(2, 5);
                    let _ = MoveToEx(hdc, mid - sz, mid, None);
                    let _ = LineTo(hdc, mid - gap, mid);
                    let _ = MoveToEx(hdc, mid + gap, mid, None);
                    let _ = LineTo(hdc, mid + sz, mid);
                    let _ = MoveToEx(hdc, mid, mid - sz, None);
                    let _ = LineTo(hdc, mid, mid - gap);
                    let _ = MoveToEx(hdc, mid, mid + gap, None);
                    let _ = LineTo(hdc, mid, mid + sz);

                    let red_brush = CreateSolidBrush(COLORREF(0x0033_33FF));
                    let red_pen = CreatePen(PS_SOLID, 1, COLORREF(0x0033_33FF));
                    let old_b = SelectObject(hdc, red_brush);
                    let old_p = SelectObject(hdc, red_pen);
                    let _ = Ellipse(hdc, mid - 2, mid - 2, mid + 2, mid + 2);
                    SelectObject(hdc, old_b);
                    SelectObject(hdc, old_p);
                    let _ = DeleteObject(red_brush);
                    let _ = DeleteObject(red_pen);
                }
            }
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(pen);
        } else {
            let (_, _, gw, gh) = snap.rect;
            let rc = RECT { left: 0, top: 0, right: gw, bottom: gh };
            FillRect(hdc, &rc, black_brush);

            let _ = SetBkMode(hdc, TRANSPARENT);
            let font = CreateFontW(
                14,
                0,
                0,
                0,
                700,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                w!("Segoe UI"),
            );
            let old_font = SelectObject(hdc, font);
            let pill_bg = CreateSolidBrush(COLORREF(0x0018_1310)); // dark non-zero so not keyed out
            let white_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00FF_FFFF));
            let green_pen = CreatePen(PS_SOLID, 2, COLORREF(0x0084_DC3D)); // #3DDC84 in BGR

            // Joystick ring + W/A/S/D
            let [jx, jy] = snap.profile.joystick.center;
            let jcx = (jx * gw as f32) as i32;
            let jcy = (jy * gh as f32) as i32;
            let rad = ((gh as f32 * 0.09).max(28.0)) as i32;
            let old_b = SelectObject(hdc, HBRUSH(std::ptr::null_mut()));
            let old_p = SelectObject(hdc, white_pen);
            let _ = Ellipse(hdc, jcx - rad, jcy - rad, jcx + rad, jcy + rad);
            let _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF));
            for (lbl, dx, dy) in [
                ("W", 0, -(rad * 3) / 5),
                ("S", 0, (rad * 3) / 5),
                ("A", -(rad * 3) / 5, 0),
                ("D", (rad * 3) / 5, 0),
            ] {
                let mut tr = RECT {
                    left: jcx + dx - 14,
                    top: jcy + dy - 10,
                    right: jcx + dx + 14,
                    bottom: jcy + dy + 10,
                };
                let mut wtxt: Vec<u16> = lbl.encode_utf16().collect();
                DrawTextW(hdc, &mut wtxt, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }

            // Aim F1 circle
            let [ax, ay] = snap.profile.aim.center;
            let acx = (ax * gw as f32) as i32;
            let acy = (ay * gh as f32) as i32;
            SelectObject(hdc, pill_bg);
            SelectObject(hdc, green_pen);
            let _ = Ellipse(hdc, acx - 14, acy - 14, acx + 14, acy + 14);
            let _ = SetTextColor(hdc, COLORREF(0x0000_D4FF));
            let mut f1r = RECT { left: acx - 14, top: acy - 14, right: acx + 14, bottom: acy + 14 };
            let mut f1w: Vec<u16> = "F1".encode_utf16().collect();
            DrawTextW(hdc, &mut f1w, &mut f1r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Key badges
            SelectObject(hdc, white_pen);
            let _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF));
            let mut items = vec![(
                snap.profile.fire.key.as_str(),
                snap.profile.fire.x,
                snap.profile.fire.y,
            )];
            for b in &snap.profile.buttons {
                items.push((b.key.as_str(), b.x, b.y));
            }
            for (k, nx, ny) in items {
                let cx = (nx * gw as f32) as i32;
                let cy = (ny * gh as f32) as i32;
                let txt = match k {
                    "left" => "LMB".to_string(),
                    "right" => "RMB".to_string(),
                    o => o.to_uppercase(),
                };
                let hw = ((txt.len() as i32 * 8 + 14) / 2).max(16);
                let _ = RoundRect(hdc, cx - hw, cy - 11, cx + hw, cy + 11, 10, 10);
                let mut tr = RECT { left: cx - hw, top: cy - 11, right: cx + hw, bottom: cy + 11 };
                let mut wtxt: Vec<u16> = txt.encode_utf16().collect();
                DrawTextW(hdc, &mut wtxt, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }

            // Status pill top-right
            let pr = RECT { left: gw - 220, top: 8, right: gw - 10, bottom: 34 };
            let _ = RoundRect(hdc, pr.left, pr.top, pr.right, pr.bottom, 8, 8);
            let tag = if snap.locked { "LOCKED (F1)" } else { "FREE (F1)" };
            let msg = if snap.keys_txt.is_empty() {
                tag.to_string()
            } else {
                format!("{tag} | {}", snap.keys_txt)
            };
            let _ = SetTextColor(
                hdc,
                if snap.locked {
                    COLORREF(0x0084_DC3D)
                } else {
                    COLORREF(0x0000_D4FF)
                },
            );
            let mut pr_mut = pr;
            let mut wmsg: Vec<u16> = msg.encode_utf16().collect();
            DrawTextW(hdc, &mut wmsg, &mut pr_mut, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            SelectObject(hdc, old_font);
            let _ = DeleteObject(pill_bg);
            let _ = DeleteObject(white_pen);
            let _ = DeleteObject(green_pen);
            let _ = DeleteObject(font);
        }

        let _ = DeleteObject(black_brush);
        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn run_overlay_loop(
    shared: Arc<Mutex<OverlaySnapshot>>,
    cross_out: Arc<Mutex<isize>>,
    hud_out: Arc<Mutex<isize>>,
) {
    let _ = OVERLAY_STATE.set(shared);
    let cls_name = w!("OfflineWin32Overlay");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(overlay_wnd_proc),
        hInstance: HINSTANCE::default(),
        lpszClassName: cls_name,
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);

    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

    let ch = CreateWindowExW(
        ex,
        cls_name,
        w!("OfflineCrosshair"),
        WS_POPUP,
        0,
        0,
        48,
        48,
        None,
        None,
        None,
        None,
    )
    .unwrap_or_default();

    if !ch.0.is_null() {
        let _ = SetLayeredWindowAttributes(ch, COLORREF(0), 255, LWA_COLORKEY);
        CROSS_HWND_ID.store(ch.0 as isize, std::sync::atomic::Ordering::Relaxed);
        *cross_out.lock().unwrap() = ch.0 as isize;
    }

    let hh = CreateWindowExW(
        ex,
        cls_name,
        w!("OfflineHUD"),
        WS_POPUP,
        100,
        100,
        960,
        540,
        None,
        None,
        None,
        None,
    )
    .unwrap_or_default();

    if !hh.0.is_null() {
        let _ = SetLayeredWindowAttributes(hh, COLORREF(0), 180, LWA_COLORKEY | LWA_ALPHA);
        *hud_out.lock().unwrap() = hh.0 as isize;
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}
