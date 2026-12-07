<div align="center">

# OFFLINEE — PC2Phone

**Native Windows PC-to-Phone USB & Wi-Fi Gaming Controller**  
Play mobile games on your real Android device using PC mouse & keyboard — zero heavy emulators, ultra-low latency, single portable `.exe`.

[![Release](https://img.shields.io/github/v/release/ashikurbijoy3043/OFFLINEE-PC2Phone?style=for-the-badge&color=ffd400&labelColor=151a21)](https://github.com/ashikurbijoy3043/OFFLINEE-PC2Phone/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078d4?style=for-the-badge&labelColor=151a21)](#download--quick-start)
[![License](https://img.shields.io/github/license/ashikurbijoy3043/OFFLINEE-PC2Phone?style=for-the-badge&color=3ddc84&labelColor=151a21)](LICENSE)
[![Discord](https://img.shields.io/badge/Discord-Join%20Support-5865F2?style=for-the-badge&logo=discord&logoColor=white&labelColor=151a21)](https://discord.gg/EQp2N3nRam)

</div>

---

## Download & Quick Start

1. Download **`offline.exe`** from the [**Latest Release**](https://github.com/ashikurbijoy3043/OFFLINEE-PC2Phone/releases/latest).
2. Double-click **`offline.exe`** — no installer, no extra folders, everything is embedded inside.
3. Turn on **USB Debugging** on your Android phone/tablet and connect via USB (or pair over Wi-Fi).
4. Click **Start Playing**, focus the game window, and press **`F1`** to lock your mouse and play.

> **Need help, presets, or found a bug?** Join our Discord: **https://discord.gg/EQp2N3nRam**

---

## Features

| Category | What's Included |
|---|---|
| **Zero-Lag Input** | Native Windows Raw Input (`WM_INPUT`), lock-free keyboard/mouse hooks, `TCP_NODELAY` multi-touch injection |
| **Display & FPS** | **Competitive (1024 · 60fps)**, **Low-End Smooth**, **Balanced**, **Ultra HD**, **Play on Phone** (0ms native screen) |
| **24" Monitor Fit** | **16:9 Fullscreen Fit** (`1080p` / `720p Fast`) with automatic phone screen reset on exit + `Alt+F` fullscreen |
| **Pro Aim & Controls** | Independent **Aim X / Aim Y / Fire Drag Y**, **Mouse Accel**, smart **Anti-Jitter**, **M4 / M5** & **Scroll Wheel**, **1-Click Macros** |
| **Profiles & Editor** | Built-in **Free Fire**, **PUBG / BGMI**, **CODM**, **Custom** profiles + live visual editor + **BlueStacks `.cfg` import** |
| **Overlays** | Native Win32 zero-overhead **Crosshair** (Cross / Dot / Circle, color & size) + transparent **Key HUD** |
| **Device Controls** | Wireless ADB (USB → Wi-Fi, Android 11+ Pairing, mDNS scan), Back / Home / Volume / Wake, Cache Boost, Detailed Device Info |
| **iOS (Beta)** | **iPhone / iPad (iOS)** tab *(Under Development)* — USB detection, model details & touch bridge scaffold |

---

## Controls & Shortcuts

| Shortcut | Action |
|---|---|
| **`F1`** / **`F8`** | Lock / Unlock mouse & toggle key mapping |
| **`Hold X`** | Temporarily suspend mouse lock (loot / open menus) |
| **`Alt + F`** | Toggle Fullscreen on the game window |
| **`WASD`** | Virtual joystick movement |
| **`LMB` / `RMB`** | Fire / Scope (Hold or Tap mode) |

---

## Building from Source (Windows)

```powershell
# 1. Install Rust (stable-x86_64-pc-windows-msvc)
# 2. Place scrcpy v5.0.1 Windows runtime files in vendor/scrcpy-win64-v5.0.1/
cargo test
cargo build --release
```

Output binary: `target/release/offline.exe`.

---

## Support & License

- **Discord Community & Help:** https://discord.gg/EQp2N3nRam
- **Issues & Feature Requests:** [GitHub Issues](https://github.com/ashikurbijoy3043/OFFLINEE-PC2Phone/issues)
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **License:** [MIT License](LICENSE)
