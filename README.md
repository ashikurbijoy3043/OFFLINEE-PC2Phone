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
3. Follow the **Complete Phone Connection Guide** below (USB or Wireless).
4. Click **Start Playing**, open your game, and press **`F1`** to lock your mouse and play.

> **Need help, presets, or found a bug?** Join our Discord: **https://discord.gg/EQp2N3nRam**

---

## Complete Phone Connection Guide (Step-by-Step)

### Step 1 — Enable Developer Options on Android
1. Open **Settings → About phone** (or **About tablet**).
2. Tap the version entry **7 times** until it says *"You are now a developer!"*:
   - **Samsung / Google Pixel / OnePlus / Realme / Vivo:** Tap **Build number** 7 times *(on Samsung: Settings → About phone → Software information → Build number)*.
   - **Xiaomi / Redmi / POCO (MIUI / HyperOS):** Tap **OS version** (or **MIUI version**) 7 times.

### Step 2 — Enable USB Debugging
1. Go to **Settings → System → Developer options** *(on Xiaomi/POCO: **Additional settings → Developer options**)*.
2. Turn **ON**:
   - **`USB debugging`**
3. **Important for Xiaomi / Redmi / POCO / Realme / Oppo users:**
   - Also turn **ON** **`USB debugging (Security settings)`** *(or **"Disable permission monitoring"** on Oppo/Realme/OnePlus)* — this is required so Android allows PC mouse & keyboard touch injection!

---

### Step 3A — Connect via USB Cable *(Recommended · Lowest Latency)*
1. Plug your phone into your PC using a good **USB data cable** (prefer a **USB 3.0** blue port).
2. On your phone's USB notification, select **File Transfer (MTP)** *(not "Charge only")*.
3. A popup will appear on your phone: **"Allow USB debugging?"**
   - Check **"Always allow from this computer"** and tap **Allow**.
4. Your device will appear automatically in **OFFLINEE** with **Ready** status!

---

### Step 3B — Connect via Wi-Fi (Wireless · No Cable While Playing)
Make sure your **PC and Phone are on the same Wi-Fi network**.

#### Method 1 — 1-Click USB → Wi-Fi *(Easiest)*
1. Connect your phone via USB cable first (Step 3A).
2. In **OFFLINEE**, click **`USB -> Wi-Fi`** under **WIRELESS (WI-FI) ADB**.
3. Wait 2 seconds until it shows connected (`IP:5555`), then **unplug the USB cable** and play wirelessly!

#### Method 2 — Android 11+ Wireless Debugging *(No USB Cable Needed at All)*
1. On your phone, go to **Developer options → Wireless debugging** and turn it **ON**.
2. Tap **Wireless debugging → Pair device with pairing code** — you will see an **IP address & Port** (e.g. `192.168.1.50:37123`) and a **6-digit Wi-Fi pairing code**.
3. In **OFFLINEE**, click **`Android 11+ Pairing +`**.
4. Enter the **`IP:PairPort`** and **`6-digit code`**, then click **`Pair`**.
5. Once paired, click **`Scan`** (or enter the main `IP:Port` shown on the Wireless debugging screen) and click **`Connect`**.

---

### Step 4 — Start Playing & Pro Settings
1. Click **`Start Playing`** (yellow button) to open the live display window.
2. Open your game (e.g. Free Fire, PUBG/BGMI, CODM).
3. Press **`F1`** to **LOCK** your mouse & activate key mapping; press **`F1`** again anytime to **UNLOCK**.
4. Click **`Edit on live game`** to drag & customize every key directly over the live game video.
5. **For 0 FPS Drop & 24" Fullscreen:** Open **`Settings`**:
   - Choose **`Low-End Smooth`** (`1280 · 60fps`) or **`Competitive (1024)`** for lowest lag.
   - Set **`24" 16:9 Fit`** to **`1080p (16:9)`** or **`720p Fast (16:9)`** + **`Launch in Fullscreen (Alt+F)`** for edge-to-edge monitor gaming with zero black bars.

---

## Troubleshooting

| Problem | Quick Fix |
|---|---|
| **Device not showing** | Use a data cable (not charge-only), select *File Transfer*, re-toggle *USB debugging*, and tap **Allow** on phone. |
| **Shows `[unauthorized]`** | Unlock your phone screen and tap **Allow USB debugging** ("Always allow"). |
| **Mouse/keyboard keys don't touch game (Xiaomi/POCO/Oppo)** | Enable **`USB debugging (Security settings)`** (Xiaomi) or **`Disable permission monitoring`** (Oppo/Realme) in Developer options. |
| **Mouse click doesn't work on Home screen** | In **Settings**, make sure **`Read-Only Mirror`** is **UNCHECKED**. |
| **Video lag or FPS drop** | Open **Settings** → pick **`Low-End Smooth`** or **`Competitive (1024)`**, or use **`Play on the phone`** mode for 0ms native screen delay. |

---

## Features

| Category | What's Included |
|---|---|
| **Zero-Lag Input** | Native Windows Raw Input (`WM_INPUT`), lock-free keyboard/mouse hooks, `TCP_NODELAY` multi-touch injection |
| **Display & FPS** | **Competitive (1024 · 60fps)**, **Low-End Smooth**, **Balanced**, **Ultra HD**, **Play on Phone** (0ms native screen) |
| **24" Monitor Fit** | **16:9 Fullscreen Fit** (`1080p` / `720p Fast`) with automatic phone screen reset on exit + `Alt+F` fullscreen |
| **Pro Aim & Controls** | Independent **Aim X / Aim Y / Fire Drag Y**, **Mouse Accel**, smart **Anti-Jitter**, **M4 / M5** & **Scroll Wheel**, **1-Click Macros** |
| **Profiles & Editor** | Built-in **Free Fire**, **PUBG / BGMI**, **CODM**, **Custom** profiles + real-time translucent live editor + **`.json` Export/Import** |
| **Overlays & Media** | Native Win32 zero-overhead **Crosshair** (Cross / Dot / Circle) + **Key HUD** + 1-Click **MP4 Recorder (`REC`)** & **Screenshot (`Shot`)** |
| **Device Tools** | Wireless ADB (USB → Wi-Fi, Android 11+ Pairing, mDNS scan), Drag-and-Drop **`.apk` Installer & File Transfer**, Back / Home / Volume / Wake, Cache Boost |
| **iOS (Beta)** | **iPhone / iPad (iOS)** tab *(Under Development)* — Apple USB detection, model details & touch bridge scaffold |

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

## Why Built in Rust?

- **Zero Input Stutter (No GC / No GIL):** Unlike Python or Electron/JS tools, Rust compiles straight to native x64 machine code with no garbage collector pauses — Windows `WH_KEYBOARD_LL`, `WH_MOUSE_LL`, and `WM_INPUT` Raw Input run in microseconds.
- **Zero-Overhead Overlays:** Crosshair and Key HUD use native Win32 layered windows (`LWA_COLORKEY`) instead of heavy secondary OpenGL/browser windows, keeping FPS drops at **0%**.
- **Single Portable Binary:** Everything compiles into one self-contained `offline.exe` with low RAM footprint and minimal background CPU/GPU usage while gaming.

---

## iOS Support *(Under Development)*

The **iPhone / iPad (iOS)** tab is included as an early preview and is currently **under development**.

- **Verified on Real Hardware (`iPhone 16 Pro Max · iOS 27.2.1`):**
  - Apple USB (`usbmuxd`) device detection & live device list *(requires Apple Devices / iTunes installed on Windows)*
  - Device info reader (`lockdownd`) with iPhone/iPad marketing model mapping, iOS version, build & CPU architecture
  - USB Touch Bridge status check (`Test Touch Bridge`) & W3C touch/swipe payload builder
- **How to Test iOS Touch Bridge:**
  1. Install **Apple Devices** or **iTunes** on Windows, connect your iPhone over USB, and tap **Trust**.
  2. On iPhone: enable **Settings → Privacy & Security → Developer Mode**.
  3. Launch **WebDriverAgent (WDA)** on the iPhone and click **Test Touch Bridge** in OFFLINEE.
- **Coming Next:**
  - Low-latency AirPlay / USB screen mirror receiver
  - Full mouse & keyboard keymapping parity with Android

> Have an iPhone and want to help test? Join our Discord: **https://discord.gg/EQp2N3nRam**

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
