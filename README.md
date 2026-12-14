<div align="center">
  <img src="docs/assets/kuro-icon.png" alt="Kuro App Icon" width="96" height="96" />

  <h1>Kuro</h1>
  <p><strong>A 2 MB pure-Rust Dynamic Notch &amp; Living Command Deck for Windows 11.</strong><br/>Direct2D 1.1 + DirectComposition + DirectWrite. Zero WebView2. Zero Electron. ~44 MB RAM.</p>

  <p>
    <a href="https://probotisop.github.io/kuro/#demo"><img src="https://img.shields.io/badge/Watch_Demo-42s_1080p-16a34a?style=flat-square" alt="Product Demo" /></a>
    <a href="https://probotisop.github.io/kuro/"><img src="https://img.shields.io/badge/Website-probotisop.github.io%2Fkuro-0b0c10?style=flat-square" alt="Website" /></a>
    <a href="https://github.com/ProbotisOP/kuro/releases/latest"><img src="https://img.shields.io/badge/Download-Kuro.exe_(2.2_MB)-2563eb?style=flat-square" alt="Download" /></a>
    <img src="https://img.shields.io/badge/Engine-Pure_Rust_%2B_Direct2D-f97316?style=flat-square" alt="Pure Rust" />
    <img src="https://img.shields.io/badge/WebView2-0_Processes-34d399?style=flat-square" alt="Zero WebView2" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-6c7280?style=flat-square" alt="GPL-3.0 License" /></a>
  </p>

  <br/>

  <a href="https://probotisop.github.io/kuro/#demo">
    <img src="docs/assets/kuro-demo-poster.jpg" alt="Watch Kuro: Dynamic Island for Windows Demo (42s)" width="100%" />
  </a>
  <p>
    <strong>▶ <a href="https://probotisop.github.io/kuro/assets/kuro-demo.mp4">Watch the 42s Windows 11 Demo (1080p)</a></strong> ·
    <a href="https://probotisop.github.io/kuro/#demo">Watch on Live Website →</a>
  </p>
</div>

---

## Why Kuro?

Most desktop notches embed Chromium or WebView2 and burn 300–600 MB of RAM just to show a clock. **Kuro is compiled straight to native Win32 + Direct2D 1.1 + DirectComposition in pure Rust** — one standalone `2 MB` binary that wakes on hover, tucks into a `5 px` hairline when idle, and uses OS-level `SetWindowRgn` click-through so it never blocks your browser tabs.

| Metric | Electron / Chromium | Tauri + WebView2 | **Kuro (Pure Rust + Direct2D)** |
| :--- | :--- | :--- | :--- |
| **Standalone Binary** | 85 – 140 MB | 8 – 15 MB + Edge Runtime | **`~2.0 MB` single `.exe`** |
| **Idle Memory Footprint** | 280 – 550 MB | 180 – 600 MB (6–9 procs) | **`~44 MB` (1 process)** |
| **Browser Processes** | 6+ Chromium | 5–8 `msedgewebview2.exe` | **`0`** |
| **Click-Through** | HTML hit-test | WebView region hack | **Native Win32 `SetWindowRgn`** |
| **Rendering Pipeline** | DOM / CSS / JS | DOM / CSS / JS | **Hardware Direct2D 1.1 + DirectComposition** |

---

## Features

### Living Dynamic Notch & Zero-Interference Shell
- **Zoom-Style Hover Activation & 10s Auto-Tuck** — Hover (`130 ms` dwell) to peek; after 10 seconds of inactivity, Kuro smoothly tucks into a `5 px` hairline with a rising shimmer so your Chrome tabs stay unobstructed.
- **3 Materials, 3 Shapes, 3 Positions** — Switch instantly between **Obsidian**, **Liquid Glass**, and **Light**; **Slim Bar**, **Notch**, or **Floating Island**; **Top-Center**, **Top-Right**, or **Top-Left**.
- **Native Media Island & Beat-Reactive Slim Line** — Live SMTC album art, clean non-overlapping track + timer + WASAPI loopback equalizer bars, a 3.8s Now Playing pulse on track start/change, and subtle beat-reactive micro-bars even while tucked.

### Living Pulse Engine (Real-Time System Awareness)
- **Wi-Fi Signal Tiers** — Native Win32 `wlanapi.dll` real-time alerts when signal drops below `80%`, `50%`, `20%`, disconnects, or reconnects.
- **CPU, RAM & Chrome Surge Alerts** — Spots runaway apps or Chrome memory spikes with a 1-click **End** action right in the pill.
- **Instant Mic & Camera Privacy Flashes** — Detects active mic/webcam access via Windows ConsentStore with a 1-click **Mute** toggle.
- **Download Complete Action Pill** — Watches `~/Downloads` and surfaces a 7-second hover-locked pill with a 1-click **Reveal** button that opens Explorer with the exact file highlighted (via native `SHOpenFolderAndSelectItems`), then auto-hides cleanly if untouched.
- **Battery, Bluetooth, USB & Audio Hotplug** — Live charger events, low battery/BT warnings, and instant `WM_DEVICECHANGE` audio/USB alerts.

### System Clarity & Productivity
- **Storage Radar** — Surfaces your heaviest folders, largest files (`>20 MB`), and exact byte-hashed duplicate files with 1-click Explorer reveal.
- **Behind My Back** — Transparent Windows activity audit showing which apps recently accessed your microphone/camera (with timestamps), auto-start entries, top active network talkers, and active sleep blockers (`powercfg /requests`).
- **Smart Window Layouts & Workspace Memory** — 1-click `Split 50/50`, `Code 65/35`, `Focus 75%`, `Tri-Pane`, and `2×2 Grid` layouts plus save/restore desktop workspace snapshots.
- **Clipboard Vault with Smart Easter Eggs** — SQLite-backed history with live capture confirmation toasts, file-type badges, `#HEX` color swatch previews, JWT/JSON/URL helpers, and paste-as-plain-text.
- **Actionable Notifications** — Full wrapped message previews with 1-click **Copy OTP**, **Open URL**, **Copy Message**, and **Snooze 15m**.
- **LAN Drop (PC ↔ Phone over Wi-Fi)** — Drag any file onto Kuro (or click `+ Add File` / `+ Share Clip`) to spin up an instant local Wi-Fi link with a razor-sharp Direct2D QR code. Download on your phone or send photos, files (up to 256 MB into `Downloads\KuroDrop`), and text straight back to your PC clipboard — zero cloud, zero account, random per-session token.
- **Audio Mixer, Universal Finder & AI Usage Limits** — 1-click output/input switching, per-app volume sliders, instant file/app/settings finder, and live Antigravity / Claude / Codex / Cursor quota bars.

---

## Install

### Option 1 — One-Line PowerShell Installer (Recommended)
Installs `Kuro.exe` to `%LOCALAPPDATA%\Kuro`, creates a Start Menu shortcut, and launches immediately:

```powershell
irm https://raw.githubusercontent.com/ProbotisOP/kuro/main/install.ps1 | iex
```

### Option 2 — Portable Standalone `.exe`
Download `Kuro.exe` (`~2 MB`, zero installer, zero dependencies) from [**GitHub Releases**](https://github.com/ProbotisOP/kuro/releases/latest) and double-click to run. Enable **Start with Windows** from Settings or the System Tray right-click menu.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Alt + Space` | Toggle full Kuro Command Deck |
| `Volume Up / Down / Mute` | Native HUD inside the notch |
| `Drag & Drop onto Kuro` | Stage files into **LAN Drop** and show live QR + Wi-Fi link |
| `Esc` | Collapse to dormant notch |
| `Right-click Tray Icon` | Switch theme, shape, position, startup, or quit |

---

## Build from Source

Requires Windows 11, [Rust](https://rustup.rs/), and MSVC Build Tools (Windows 10/11 SDK with `rc.exe`):

```powershell
git clone https://github.com/ProbotisOP/kuro.git
cd kuro\src-tauri
cargo build --release
.\target\release\kuro.exe
```

---

<div align="center">
  <p>Built by <a href="https://github.com/ProbotisOP"><strong>ProbotisOP</strong></a> · Licensed under <a href="LICENSE"><strong>GNU GPL-3.0</strong></a></p>
  <p>Optical Liquid Glass HLSL shader, DXGI live desktop backdrop &amp; Smoked Obsidian glass rendering adapted from <a href="https://github.com/chals1029/ChalzDock"><strong>ChalzDock</strong></a> (GPL-3.0).</p>
  <p>
    <a href="https://github.com/ProbotisOP">GitHub</a> ·
    <a href="https://x.com/ProbotisOP">X (@ProbotisOP)</a> ·
    <a href="https://buymeacoffee.com/ProbotisOP">Buy Me a Coffee</a> ·
    <a href="https://probotisop.github.io/kuro/">Live Website</a>
  </p>
</div>
