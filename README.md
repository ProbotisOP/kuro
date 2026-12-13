<div align="center">

# KURO

**A 2 MB pure-Rust Dynamic Notch & Living Command Deck for Windows 11.**
*Direct2D 1.1 · DirectComposition · DirectWrite · Zero WebView2 · ~45 MB RAM*

[![Download Kuro.exe](https://img.shields.io/badge/Download-Kuro.exe_(2_MB)-38bdf8?style=for-the-badge&logo=windows)](https://github.com/ProbotisOP/kuro/releases/latest/download/Kuro.exe)
[![Live Demo](https://img.shields.io/badge/Watch-Loom_Demo-a78bfa?style=for-the-badge)](https://www.loom.com/share/3be26791e2c74ebe9a393c5a0c7344c3)
[![Website](https://img.shields.io/badge/Live-Website-34d399?style=for-the-badge)](https://probotisop.github.io/kuro/)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy_Me_a_Coffee-ProbotisOP-fbbf24?style=for-the-badge&logo=buymeacoffee&logoColor=000)](https://buymeacoffee.com/ProbotisOP)

<br />

<img src="docs/assets/shot-home-media.png" alt="Kuro running on Windows 11" width="880" />

</div>

---

## Why Kuro?

Most Windows Dynamic Island / notch apps wrap Electron or WebView2 and burn **300–600 MB of RAM** across 6 browser helper processes just sitting idle.

**Kuro is 100% native Rust** drawing directly on your GPU via **Direct2D 1.1 + DirectComposition + DirectWrite + WIC**:
- **`~2.1 MB`** single standalone executable — zero runtimes, zero `msedgewebview2.exe`, zero installer bloat.
- **`~45 MB`** private RAM and **`0.0%` idle CPU**.
- **Chrome-tab friendly**: auto-tucks after 10 seconds of inactivity into a **`5px` flush top bezel line** with `SetWindowRgn` OS-level click-through, and zooms open smoothly on hover (or `Ctrl+Alt+Space`).
- **3 live-switchable surfaces**: **Obsidian OLED**, **Liquid Glass**, and **Porcelain Light** — plus **Slim Bar**, **MacBook Notch**, and **Floating Island** shapes in **Top-Center / Top-Right / Top-Left**.

---

## Install

### Option 1 — 1-Line Windows App Installer (Recommended)
Installs `Kuro.exe` to `%LOCALAPPDATA%\Programs\Kuro`, adds a **Start Menu shortcut**, enables **Run on Startup**, and registers a clean **Add/Remove Programs** uninstaller:

```powershell
irm https://raw.githubusercontent.com/ProbotisOP/kuro/main/install.ps1 | iex
```

### Option 2 — Portable Standalone `.exe`
1. Download [**`Kuro.exe`**](https://github.com/ProbotisOP/kuro/releases/latest/download/Kuro.exe) from the latest GitHub Release.
2. Double-click to run (no console window, no admin rights required).
3. Open **Settings (gear icon)** or **right-click the system tray icon** → toggle **Startup: ON** to make it launch with Windows automatically.

---

## Features & Screenshots

### Media Instrument, Focus Timer & Actionable OTP Inbox
- **Multi-session SMTC controls** (Spotify, YouTube Music, Chrome, Edge, VLC) with WIC-decoded album art, live accent tinting, and an 8-band **WASAPI loopback visualizer**.
- **Now Playing pulse + tucked beat**: blooms for 3.8s when music starts or changes track, then pulses subtle beat-reactive bars inside the 7px slim line.
- **Clickable Notifications & Phone Link OTPs**: click any toast or inbox message to read the full wrapped text, **Copy OTP** in one click, open URLs, or **Snooze 15m**.

<p align="center">
  <img src="docs/assets/card-home.png" width="48%" alt="Home Media and Focus Timer" />
  <img src="docs/assets/card-otp.png" width="48%" alt="Phone Link OTP Inbox" />
</p>

### PC Health Explainer, Storage Radar & "Behind My Back"
- **PC Health Explainer**: plain-English diagnosis of CPU/RAM/disk spikes, semicircular hardware arc dials, top memory consumers with 1-click **End**, **Mic Mute**, and **Keep Awake (`30m / 2h / ∞`)**.
- **Storage Radar**: scans user hotspots in <1.5s to surface heavyweight folders, **large files (>20 MB)**, and **byte-hashed duplicate files** — click any row to open Explorer with that exact file highlighted (`SHOpenFolderAndSelectItems`).
- **Behind My Back**: real Windows audit showing **which apps recently accessed your Microphone or Camera**, **active TCP network talkers**, **Auto-Start apps**, and **wake blockers**.

<p align="center">
  <img src="docs/assets/card-health.png" width="32%" alt="PC Health Arc Gauges" />
  <img src="docs/assets/card-storage.png" width="32%" alt="Storage Radar" />
  <img src="docs/assets/card-behind.png" width="32%" alt="Behind My Back Activity Timeline" />
</p>

### Smart Window Layouts, Workspace Memory & Dev Tools
- **Smart Window Layouts**: 1-click `Split 50/50`, `Code 65/35`, `Focus 75%`, `Tri-Pane`, and `2×2 Grid` tiling on your active monitor (respecting the taskbar).
- **Workspace Memory**: save open desktop windows & positions into named presets and restore them in one click.
- **Clipboard History + Easter Eggs**: SQLite history with password-manager exclusion, smart dev transforms (`Decode JWT`, `Format JSON`, `Unix Time`, `Clean URL`), and playful capture toasts (live `#HEX` color swatches, PDF/Archive/Rust file badges).
- **Quick Device Switcher & Universal Finder**: Audio Output + Microphone Input switchers, Per-App Volume Mixer, Display Mode switcher (`PC Only / Duplicate / Extend / 2nd Only`), DDC/CI Brightness, Start Menu + Windows Settings + Recent Files search, and inline Calculator (`= 42*1.15`).
- **AI Agent Hub & Live Quotas**: authenticated `127.0.0.1:47821` approval server, live Antigravity prompt/reply alerts, and real quota tracking for Antigravity, Claude Code, Codex CLI, and Cursor.

<p align="center">
  <img src="docs/assets/card-work.png" width="48%" alt="Smart Window Layouts and Dev Servers" />
  <img src="docs/assets/card-wifi.png" width="48%" alt="Real-time Wi-Fi Signal Pulse" />
</p>

### Real-Time Living Pulses
All hysteresis- and cooldown-gated so Kuro feels alive without ever nagging:
- **Native Win32 WLAN Wi-Fi Tiers**: pulses when signal drops below `80%`, `50%`, `20%`, disconnects, or comes back online.
- **Browser & System Surges**: Chrome RAM/process surges, sustained CPU `>85%` (with 1-click End), and RAM `>85% / 92%`.
- **Privacy, Power & Hardware**: instant Mic/Camera activation flash (`Mute`), charger plug/unplug & low battery (`20% / 10%`), Bluetooth `<20%`, `WM_DEVICECHANGE` USB/audio hotplug, finished `~/Downloads` alerts (`Reveal`), AI quota milestones, and an ambient breathing slim line.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Alt + Space` | Toggle Kuro Command Deck |
| `Ctrl + Alt + Y` | Approve top pending AI agent request |
| `Ctrl + Alt + N` | Deny top pending AI agent request |
| `Volume Up / Down / Mute` | Replaces native Windows 11 OSD with Kuro pill |
| `Esc` | Collapse open panel |

---

## Build from Source

Requires Windows 11, [Rust](https://rustup.rs/) (stable MSVC toolchain), and MSVC Build Tools:

```powershell
git clone https://github.com/ProbotisOP/kuro.git
cd kuro/src-tauri
cargo build --release
# Output: target\release\kuro.exe (~2.1 MB)
```

---

## Creator & Support

Built by **ProbotisOP** · MIT License

- **GitHub:** [github.com/ProbotisOP](https://github.com/ProbotisOP)
- **X (Twitter):** [@ProbotisOP](https://x.com/ProbotisOP)
- **Support Kuro:** [buymeacoffee.com/ProbotisOP](https://buymeacoffee.com/ProbotisOP)
