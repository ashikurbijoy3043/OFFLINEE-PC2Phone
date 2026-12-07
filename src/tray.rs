use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClassNameW, GetMessageW,
    GetWindowTextW, IsWindowVisible, LoadImageW, RegisterClassW, SetForegroundWindow, ShowWindow,
    TranslateMessage, HICON, HWND_MESSAGE, IMAGE_ICON, LR_LOADFROMFILE, MSG, SW_HIDE, SW_RESTORE,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_USER, WNDCLASSW,
};

const WM_TRAY: u32 = WM_USER + 42;
static TRAY_ACTIVE: AtomicBool = AtomicBool::new(false);
static TRAY_RESTORE_REQ: AtomicBool = AtomicBool::new(false);

fn find_main_offline_hwnd() -> Option<HWND> {
    struct Ctx {
        found: Option<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> windows::Win32::Foundation::BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let mut tbuf = [0u16; 64];
        let tlen = GetWindowTextW(hwnd, &mut tbuf);
        if String::from_utf16_lossy(&tbuf[..tlen as usize]) != "Offline" {
            return windows::Win32::Foundation::BOOL(1);
        }
        let mut cbuf = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cbuf);
        let cls = String::from_utf16_lossy(&cbuf[..clen as usize]);
        if !cls.starts_with("SDL") && (IsWindowVisible(hwnd).as_bool() || cls.contains("Window")) {
            ctx.found = Some(hwnd);
            return windows::Win32::Foundation::BOOL(0);
        }
        windows::Win32::Foundation::BOOL(1)
    }
    unsafe {
        let mut ctx = Ctx { found: None };
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
        ctx.found
    }
}

pub fn hide_to_tray() {
    if let Some(hwnd) = find_main_offline_hwnd() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        TRAY_ACTIVE.store(true, Ordering::Relaxed);
    }
}

pub fn take_restore_request() -> bool {
    TRAY_RESTORE_REQ.swap(false, Ordering::Relaxed)
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_TRAY {
        let ev = (lparam.0 as u32) & 0xFFFF;
        if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK || ev == WM_RBUTTONUP {
            if let Some(main) = find_main_offline_hwnd() {
                let _ = ShowWindow(main, SW_RESTORE);
                let _ = SetForegroundWindow(main);
            }
            TRAY_ACTIVE.store(false, Ordering::Relaxed);
            TRAY_RESTORE_REQ.store(true, Ordering::Relaxed);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn start_tray_listener() {
    std::thread::spawn(|| unsafe {
        let cls = w!("OfflineTrayListener");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: HINSTANCE::default(),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            Default::default(),
            cls,
            w!("OfflineTray"),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            None,
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }

        let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
        let ico = PathBuf::from(base).join("Offline").join("offline.ico");
        let wide: Vec<u16> = ico.to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let hicon = LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, 16, 16, LR_LOADFROMFILE)
            .map(|h| HICON(h.0))
            .unwrap_or_default();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: hicon,
            ..Default::default()
        };
        let tip: Vec<u16> = "OFFLINEE — Click to restore".encode_utf16().collect();
        let n = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    });
}
