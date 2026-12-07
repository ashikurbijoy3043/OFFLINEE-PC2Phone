# OFFLINEE — PC2Phone Keymapper

**Native Windows PC-to-Phone USB & Wi-Fi Gaming Controller** — built in Rust for ultra-low latency, smooth FPS, and emulator-style mouse & keyboard control on your real Android device (no heavy emulator required).

> **Need help or found an issue?** Join our Discord server: **https://discord.gg/EQp2N3nRam**

---

## Download & Run (No Setup Needed)

1. Go to [**Releases**](https://github.com/ashikurbijoy3043/OFFLINEE-PC2Phone/releases) and download **`offline.exe`**.
2. Run **`offline.exe`** directly — all required runtime components are embedded inside the single executable.
3. Enable **USB Debugging** on your Android phone/tablet and connect via USB (or pair over Wi-Fi).
4. Click **Start Playing**, focus the game window, and press **`F1`** to lock your mouse and play.

---

## Key Features

- **Single Portable `.exe`:** Zero external dependencies or installation folders required.
- **Ultra-Low-Latency Input:** Native Windows Raw Input (`WM_INPUT`) + lock-free keyboard/mouse hooks + `TCP_NODELAY` multi-touch injection.
- **Smooth 0-FPS-Drop Presets:** One-click **Competitive (1024 · 60fps)**, **Low-End Smooth (1280 · 60fps)**, **Balanced**, and **Ultra HD** modes, plus **Play on Phone** mode for 0ms native screen delay.
- **24" Monitor 16:9 Fullscreen Fit:** Play edge-to-edge on 16:9 monitors (`1080p` / `720p Fast`) with automatic screen resolution reset on exit (`Alt+F` toggles fullscreen).
- **Pro Gaming Controls:**
  - Multi-game profiles (**Free Fire**, **PUBG / BGMI**, **CODM**, **Custom**)
  - Visual Keymap Editor (**Edit on live game**) + **BlueStacks `.cfg` Import**
  - Independent **Aim X**, **Aim Y**, **Fire Drag Y**, **Mouse Accel**, and smart **Anti-Jitter**
  - Mouse Side Buttons (**M4 / M5**), Scroll Wheel (**W↑ / W↓**), and **1-Click Macros** (e.g., Sit-Up Gloo)
  - Custom Native Win32 **Crosshair** (Cross / Dot / Circle, color & size) and transparent **Key HUD**
- **Wireless ADB & Phone Controls:** USB-to-Wi-Fi switch, Android 11+ Wireless Pairing, mDNS scan, Back / Home / Volume / Wake, and 1-Click Cache Boost.
- **iPhone / iPad (iOS) — *Under Development*:** Built-in Apple USB detection, device model details, and touch bridge scaffold (pending physical iOS hardware testing).

---

## Controls & Shortcuts

| Shortcut | Action |
|---|---|
| **`F1`** or **`F8`** | Lock / Unlock mouse & toggle key mapping |
| **`Hold X`** | Temporarily suspend mouse lock (loot / open menus) |
| **`Alt + F`** | Toggle Fullscreen on the game window |
| **`WASD`** | Virtual joystick movement |
| **`LMB` / `RMB`** | Fire / Scope (configurable Hold or Tap) |

---

## Building from Source (Windows)

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)
- Place the Windows `scrcpy` v5.0.1 runtime files inside `vendor/scrcpy-win64-v5.0.1/`

### Build
```powershell
cargo test
cargo build --release
```
The standalone executable is generated at `target/release/offline.exe`.

---

## Support & Community

If you run into any issue, bug, or want to suggest a feature, join our Discord:
- **Discord:** https://discord.gg/EQp2N3nRam

---

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
