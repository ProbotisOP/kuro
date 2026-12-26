<div align="center">

<img src="docs/assets/kuro-icon.png" width="76" alt="Kuro" />

# Kuro

**A 3.5 MB native Rust, Direct2D, and Direct3D 11 Liquid Glass command island for Windows 11.**

Zero WebView2 processes. Wallpaper-adaptive harmonic glass. Kernel-level brightness. Master-detail clipboard.

[![Windows 11](https://img.shields.io/badge/Windows_11-x64-0a84ff?style=flat-square)](https://github.com/ProbotisOP/kuro/releases/latest)
[![Binary](https://img.shields.io/badge/Single_Binary-3.5_MB-111827?style=flat-square)](https://github.com/ProbotisOP/kuro/releases/latest)
[![WebView2](https://img.shields.io/badge/WebView2-0_processes-10b981?style=flat-square)](#architecture)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-f59e0b?style=flat-square)](LICENSE)

[**Website & Interactive Tour**](https://probotisop.github.io/kuro/) &nbsp;&middot;&nbsp; [**Watch 42s Demo Film**](https://probotisop.github.io/kuro/#demo) &nbsp;&middot;&nbsp; [**Download Latest Release**](https://github.com/ProbotisOP/kuro/releases/latest)

<br />

<a href="https://probotisop.github.io/kuro/#demo">
  <img src="docs/assets/readme-hero.jpg" alt="Kuro Liquid Glass Home Hub and Quick Settings on Windows 11" width="100%" />
</a>

</div>

---

## Watch the 42-Second Showcase

<div align="center">
  <a href="https://probotisop.github.io/kuro/#demo">
    <img src="docs/assets/kuro-demo-poster.jpg" alt="Play Kuro 42-second showcase demo film" width="88%" />
  </a>
  <br />
  <sub>Click to watch the 1080p showcase film with soundtrack at <a href="https://probotisop.github.io/kuro/#demo">probotisop.github.io/kuro/#demo</a></sub>
</div>

---

## Quick Install (Windows 11)

Run in PowerShell to install the latest release into `%LOCALAPPDATA%\Kuro` and launch immediately:

```powershell
irm https://raw.githubusercontent.com/ProbotisOP/kuro/main/install.ps1 | iex
```

Or download `Kuro.exe` directly from [**GitHub Releases**](https://github.com/ProbotisOP/kuro/releases/latest) and run it anywhere&mdash;no installer, no background services, no WebView2 runtime required.

---

## What Kuro Does

<div align="center">
  <img src="docs/assets/readme-views.jpg" alt="Kuro Master-Detail Clipboard, Daylight Light Glass, LAN Drop QR, and System Health" width="100%" />
</div>

- **Top-Bezel Dynamic Island, Notch, or Hairline:** Lives quietly at the top edge of Windows 11, auto-tucks after 10 seconds, and passes clicks straight through via `SetWindowRgn` while idle. Wakes smoothly for live music, one-click OTP verification codes, and screenshot hover previews without stealing focus (`WS_EX_NOACTIVATE`).
- **Wallpaper-Adaptive Liquid Glass:** Real Direct3D 11 HLSL refractive glass + DirectComposition paired with Windows Imaging Component 36-bucket harmonic wallpaper sampling across **Dark Glass**, **Emerald**, **Light Glass**, and **Obsidian**, animated with exact closed-form interruptible springs and click ripples.
- **Home Hub (`Ctrl+Alt+Space`):** Live Windows SMTC media controls with WASAPI real-time audio spectrum, focus timer, and instant drawers for Stash, Notification Inbox, and LAN Drop.
- **Quick Settings (`Ctrl+Alt+A`):** 2&times;2 connectivity tiles (Wi-Fi, Bluetooth, Focus Assist, Theme), full-pill Volume & Brightness sliders powered by direct kernel `\\.\LCD` `DeviceIoControl` (`IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS`, zero terminal popups, zero lag), plus 4&times;2 instant actions.
- **Master-Detail Clipboard (`Ctrl+Alt+V`):** Filterable `All | Pictures | Texts | Files` history split into **Kept** and **Recent**, with live preview for screenshots, hex colors, URLs, formatted JSON, and decoded JWT headers, navigable completely by keyboard.
- **LAN Drop:** Local Wi-Fi HTTP server with instant QR code to send files and notes between your phone and PC with zero cloud relay.
- **AI Limits:** Track Claude, Codex, and Antigravity session & weekly usage quotas at a glance.
- **System Health:** Live CPU/RAM/GPU vitals, Storage Radar disk breakdown, and Behind My Back privacy alerts.
- **Workspaces & Spotlight Search (`Ctrl+Alt+S`):** One-click window snap layouts (`50/50`, `65/35`, `Focus`, `Tri-Pane`, `2x2`), saved workspace presets, local dev server status, plus fast search and inline math.

---

## Global Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Alt + Space` | Toggle Kuro command island |
| `Ctrl + Alt + V` | Open Master-Detail Clipboard |
| `Ctrl + Alt + A` | Open Quick Settings |
| `Ctrl + Alt + S` | Open Spotlight Search & calculator |
| `Esc` | Collapse back to bezel |
| `Mouse Wheel` (on header) | Cycle primary views |

---

## Architecture

| Subsystem | Kuro | Typical Electron / WebView2 |
| :--- | :--- | :--- |
| **Executable size** | **3.5 MB** single `.exe` | 150&ndash;240 MB |
| **Idle memory** | **~20&ndash;35 MB** RAM | 250&ndash;600 MB RAM |
| **Browser processes** | **0** | 4&ndash;8 processes |
| **Rendering** | Pure Rust + Win32 + Direct2D 1.1 + Direct3D 11 HLSL + DirectComposition | Chromium + DOM + CSS |
| **Typography & icons** | Embedded variable `Inter` + `JetBrains Mono` (`IDWriteFactory5`) + 44 custom D2D vector icons | Bundled web fonts |
| **Brightness control** | Direct kernel `\\.\LCD` `DeviceIoControl` (`<1 ms`) | WMI / PowerShell subprocesses |

---

## Build from Source

Requires Rust 1.80+ and the Windows 11 x64 MSVC toolchain:

```powershell
git clone https://github.com/ProbotisOP/kuro.git
cd kuro
cargo build --release --manifest-path src-tauri/Cargo.toml
```

The standalone binary is produced at `src-tauri/target/release/kuro.exe`.

---

## License & Attribution

Kuro is open source under the [**GNU General Public License v3.0**](LICENSE).

Closed-form interruptible spring physics and wallpaper harmonic palette extraction are inspired by and adapted from [**fursonek/smooth**](https://github.com/fursonek/smooth) (MIT / Apache-2.0).
