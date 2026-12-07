# Changelog

## [1.2.0] - 2026-12-07

### Added
- **Dual-Screen Virtual Display (`1080p` / `720p`) + Custom DPI:** Run an independent 16:9 workspace/game display on your PC monitor while using your phone screen separately for anything else, with automatic `display_id` touch injection routing.
- **QR Code Wi-Fi Pairing (Android 11+):** Click **QR Pair** and scan directly from *Wireless debugging -> Pair device with QR code* — zero manual IP/port typing.
- **Auto Quality Preset:** Automatically picks optimal resolution, FPS, bitrate, and GPU mode based on your phone's RAM & hardware.
- **Global Gaming Hotkeys:** **`Ctrl + Alt + S`** for instant screenshot (`Pictures/Offline/`) and **`Ctrl + Alt + R`** to start/stop MP4 recording without leaving your game.
- **System Tray Minimize:** Click **Hide to Tray** to keep OFFLINEE running quietly in the Windows notification tray; click the tray icon to restore.

## [1.1.0] - 2026-12-07

### Added
- **Auto-Update Checker:** Background check for new GitHub releases with a one-click update button in the header.
- **1-Click Gameplay MP4 Recorder (`● Rec` / `■ Stop`):** Records smooth MP4 gameplay directly to `Videos/Offline/` with zero phone lag.
- **Drag-and-Drop APK Installer & File Transfer:** Drop any `.apk` onto Offline to install automatically, or drop any file to send to `/sdcard/Download/`.
- **Profile Export & Import (`.json`):** Share and load custom game keymaps in one click.
- **Custom Macro Builder:** Add and remove 1-click combo macros directly inside Settings.
- **Phone Screenshot (`Shot`) & Live Battery Temperature (`°C`):** Instant PNG capture to `Pictures/Offline/` and live thermal monitoring.
- **UI Polish:** Sharper text contrast, cyan/green hardware accents, crisp `● Session Running` status button, and clear `Read-Only Mirror` label.

## [1.0.0] - 2026-12-07

### Added
- Single portable Windows executable (`offline.exe`) with all runtime components embedded.
- Native Windows Raw Input (`WM_INPUT`) mouse aiming + lock-free keyboard/mouse hooks.
- 0-lag `TCP_NODELAY` multi-touch injector with background channel writer.
- One-click performance presets: **Competitive (1024 · 60fps)**, **Low-End Smooth**, **Balanced**, **Ultra HD**.
- **24" Monitor 16:9 Fullscreen Fit** (`1080p` / `720p Fast`) with automatic screen reset on exit.
- Multi-game profiles (**Free Fire**, **PUBG / BGMI**, **CODM**, **Custom**) + BlueStacks `.cfg` importer.
- Visual Keymap Editor (**Edit on live game**), Mouse **M4/M5** & Scroll Wheel binds, and **1-Click Macros**.
- Native Win32 layered **Crosshair** (Cross / Dot / Circle, color & size) and transparent **Key HUD**.
- Wireless ADB controls (USB-to-Wi-Fi, Android 11+ Pairing, mDNS scan) and detailed device info card.
- **iPhone / iPad (iOS)** tab *(Under Development)* with USB detection, device details, and touch bridge scaffold.
