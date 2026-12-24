<p align="center"><img src="assets/chalzwall-logo.png" alt="ChalzWall logo" width="96" /></p>

<h1 align="center">ChalzWall</h1>

<p align="center">Ultra-lightweight hardware-accelerated live wallpaper engine for Windows 10 &amp; 11 — written in pure Rust.</p>

<p align="center">
  <a href="https://github.com/chals1029/ChalzWall/releases/latest"><img src="https://img.shields.io/github/v/release/chals1029/ChalzWall?color=2ea043&label=release" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-blue.svg" alt="License: GPL-3.0-only" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D4.svg" alt="Platform: Windows 10 / 11" />
  <img src="https://img.shields.io/badge/rust-edition%202021-orange.svg" alt="Rust Edition 2021" />
  <a href="https://chalzwall.vercel.app"><img src="https://img.shields.io/badge/website-chalzwall.vercel.app-18181b.svg" alt="Website: chalzwall.vercel.app" /></a>
</p>

<p align="center">
  <img src="site/public/screens/chalzwall_display.png" alt="ChalzWall Smoked-Glass Display and Audio Controls on Windows 11" width="88%" />
</p>

- Ships as a single **888 KB** (`908,800` B / `0.87 MB`) portable native Rust executable (`ChalzWall.exe`) with zero Chromium, WebView2, `.NET`, or `mpv` runtime bloat.
- **Zero-copy Direct3D 11 DXVA GPU video decode** (`IMFMediaEngine` → DirectComposition) behind your desktop icons on both **Windows 11 24H2+ `Progman`** and classic **Windows 10 / 11 `WorkerW`**.
- Destroys its smoked-glass UI swapchain and calls `IDXGIDevice3::Trim()` on close (**0 MB** closed-UI GPU overhead), and auto-pauses playback to **~0% GPU / ~0% CPU** within `~400 ms` when working, gaming, on battery, or immediately on session lock.
- Free, open-source (`GPL-3.0-only`), and local-first — zero telemetry, zero accounts, zero background bloat.

---

## Download & Requirements

1. Download `ChalzWall.exe` from [GitHub Releases](https://github.com/chals1029/ChalzWall/releases/latest) or [chalzwall.vercel.app](https://chalzwall.vercel.app).
2. Run `ChalzWall.exe` directly on **Windows 10 or Windows 11 (x64)** — no installer, admin prompt, WebView2, `.NET`, or `mpv` runtime required (uses built-in Windows Media Foundation, Direct3D 11, and DirectComposition APIs).

| Feature | Network / Requirement |
| :--- | :--- |
| **Live Video Wallpapers, Library, Display &amp; Audio, Playback Speed, Desktop Dimmer, Playlist Auto-Rotation, Smart Auto-Pause, Global Hotkeys &amp; Local Thumbnails** | **100% Offline** — starts Media Foundation with `MFSTARTUP_NOSOCKET` and enforces local non-remote drives. |
| **Curated Free 4K Starter Links (MotionBgs, Pexels, Pixabay)** | **Browser Only (On Click)** — opens your default web browser directly; ChalzWall makes zero background requests. |
| **GitHub Releases Update Check** | **Optional Online** — checks `api.github.com` on launch and every 6h; toggleable anytime in `General → Updates` (see [PRIVACY.md](PRIVACY.md)). |

---

## Benchmarks

<p align="center">
  <img src="docs/assets/benchmark-memory.svg" alt="Private Memory Footprint comparison chart" width="860" />
</p>

<p align="center">
  <img src="docs/assets/benchmark-overhead.svg" alt="Binary Size and Zero-Bloat Runtime Profile" width="860" />
</p>

### System Overhead

| Condition | Value | Notes |
| :--- | :--- | :--- |
| **Executable Binary** | **888 KB** (`908,800` B) | Single portable x64 Rust EXE (`v0.2.0`) with all 5 brand icons embedded; **0** child processes. |
| **Tray Idle (UI Closed + Trim)** | **~22–24 MB** private | Live Windows 11 `PrivateMemorySize64` sample (`23.94 MB` private / `52.43 MB` working set on `v0.2.0` after `IDXGIDevice3::Trim()`). |
| **Library UI Open (D2D/DComp)** | **~24–31 MB** private | Live Windows 11 `PrivateMemorySize64` sample (`25.0–28.1 MB` in `v0.2.0` screenshots; `26.94–27.70 MB` private / `56.02–56.77 MB` working set sampled live). |
| **Closed-UI GPU / UI Overhead** | **0 MB** | Closing the window destroys its DirectComposition swapchain, D2D bitmaps, and thumbnail cache, then calls `IDXGIDevice3::Trim()`. |
| **Auto-Paused Playback Load** | **~0% GPU / ~0% CPU** | Suspends DXVA decode within `~400 ms` on maximized apps, fullscreen games, or battery power (and immediately on `WTS` session lock); lightweight `~400 ms` app/battery poll continues while paused. |

<details>
<summary>How the low footprint works &amp; how to reproduce</summary>

- **Zero-Copy DXVA Pipeline (`src/media/player.rs`):** Binds `IMFMediaEngine` directly to `IMFDXGIDeviceManager` on Direct3D 11 (`GetVideoSwapchainHandle` → DirectComposition visual) so decoded video frames stay in GPU memory instead of copying back through CPU RAM.
- **Lazy Smoked-Glass UI Teardown (`src/main.rs`, `src/ui/library.rs`):** The 4-tab `860×560` Direct2D / DirectComposition window is created on demand and fully torn down on close — dropping the swapchain, bitmaps, and thumbnail cache, committing DirectComposition, and invoking `IDXGIDevice3::Trim()`.
- **Event-Driven 0%-Idle STA Thumbnailer (`src/sys/thumbnails.rs`):** Extracts video thumbnails (`MP4`, `MOV`, `WebM`, `MKV`, `WMV`, `M4V`) on a dedicated COM STA thread blocked in `MsgWaitForMultipleObjects` (`INFINITE`) whenever idle.

Reproduce local private memory sampling in PowerShell while `ChalzWall.exe` is running:

```powershell
Get-Process ChalzWall | Select-Object Id, @{N='PrivateMB';E={[math]::Round($_.PrivateMemorySize64/1MB,2)}}, @{N='WorkingSetMB';E={[math]::Round($_.WorkingSet64/1MB,2)}}
```

*Note: Memory measurements reflect single-machine Windows 11 x64 `PrivateMemorySize64` samples (`v0.2.0`, idle empty library; working set and active video decode VRAM vary with Windows memory management and video resolution). `WebView2 / .NET + mpv` and `Chromium / CEF` bars in the charts represent illustrative architectural baselines rather than third-party benchmark runs.*

</details>

---

## Visual Showcase

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/screens/chalzwall_library.png" alt="ChalzWall Library tab and Curated Free 4K Wallpapers Starter Hub" width="100%" />
      <br />
      <sub><b>Library &amp; Free 4K Starter Hub</b> — Drag-and-drop video import, zero-idle smoked-glass UI, live tray telemetry pill, and 1-click links to MotionBgs, Pexels, and Pixabay.</sub>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/screens/chalzwall_display.png" alt="ChalzWall Display and Audio tab with Speed, Dimmer, and Playlist Auto-Rotation" width="100%" />
      <br />
      <sub><b>Display, Audio, Speed &amp; Playlist Rotation</b> — Hardware volume/mute, 0.25×–2.0× playback speed, zero-cost DComp desktop dimmer, auto-rotate intervals with shuffle, Fill/Fit/Stretch, and multi-monitor targeting.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="site/public/screens/chalzwall_power.png" alt="ChalzWall Performance and Smart Auto-Pause tab" width="100%" />
      <br />
      <sub><b>Performance &amp; Smart Auto-Pause</b> — Live memory/DXVA status cards plus auto-pause toggles (within ~400 ms) for maximized windows, fullscreen games, and laptop battery power.</sub>
    </td>
    <td width="50%" valign="top">
      <img src="site/public/screens/chalzwall_general.png" alt="ChalzWall General Settings tab with Global Hotkeys and Auto-Updates" width="100%" />
      <br />
      <sub><b>General Settings, Hotkeys &amp; Self-Updater</b> — 1-click SHA-256 GitHub release checks, auto-check toggle, Windows Startup, default mute, global hotkeys (<code>Ctrl+Shift+Alt+P / N</code>), and config folder access.</sub>
    </td>
  </tr>
</table>

---

## Features & Keyboard Shortcuts

- **Playlist Auto-Rotation (`Off` / `15m` / `30m` / `60m` + Shuffle):** Rotates through your wallpaper library on an active-playback-only stopwatch that freezes automatically while paused or auto-paused, with bounded error recovery that skips missing or unplayable files without spinning.
- **Native Playback Speed (`0.25×–2.0×`) &amp; Zero-Cost Desktop Dimmer (`0–75%`):** Adjust native Media Foundation playback rate via smooth slider or `0.5× / 1.0× / 1.5× / 2.0×` presets, and tone down bright wallpapers for icon contrast with a zero-shader DirectComposition opacity scrim.
- **Global Hotkeys (`Ctrl+Shift+Alt+P` / `Ctrl+Shift+Alt+N`):** Pause/resume playback or jump to the next wallpaper from anywhere on Windows, with conflict detection and a 1-click toggle in `Settings → General`.
- **Curated Free 4K Wallpapers Starter Hub:** Built-in discovery card and header menu for **MotionBgs**, **Pexels Videos**, and **Pixabay Videos** — opens straight in your default browser with zero background traffic.
- **Smart Auto-Pause with 4×4 Z-Order Occlusion Guard:** Automatically suspends video decode within `~400 ms` on maximized windows (≥ 80% monitor work area), fullscreen apps/games, and battery power (`GetSystemPowerStatus`), plus immediately on session lock (`WTSRegisterSessionNotification`). A 4×4 Z-order occlusion check prevents transparent overlays from causing false pauses.
- **Windows 11 24H2+ `Progman` &amp; Classic `WorkerW` Host:** Detects Windows 11 24H2+ raised desktops by probing `SHELLDLL_DefView` under `Progman` to host a `WS_DISABLED | WS_EX_LAYERED | WS_EX_TRANSPARENT` child cleanly behind desktop icons, falls back automatically to classic `WorkerW` on older Windows 10/11 builds, and restores the desktop cleanly on exit.
- **1-Click SHA-256 Self-Updater:** Checks GitHub Releases off the UI thread, verifies downloaded executables against `SHA256SUMS.txt`, atomically swaps the binary, restarts with your saved wallpaper, and rolls back automatically if the new build fails to initialize.

<details>
<summary>Complete feature &amp; keyboard shortcut reference</summary>

| Capability | Shortcut / Trigger | Highlights |
| :--- | :--- | :--- |
| **Pause / Resume Wallpaper** | `Ctrl+Shift+Alt+P` | Global hotkey (toggleable in `General`); also available from the tray menu and sidebar dock |
| **Next Wallpaper** | `Ctrl+Shift+Alt+N` | Global hotkey (toggleable in `General`); advances sequentially or via Shuffle when 2+ items are in Library |
| **Switch Settings Tabs** | `1` · `2` · `3` · `4` | Instant tab navigation inside the Library window (`Library`, `Display`, `Performance`, `General`) |
| **Close Library UI (0 MB Trim)** | `Esc` or `×` | Dismisses popover first if open, otherwise destroys UI swapchain and calls `IDXGIDevice3::Trim()` |
| **Import Video Wallpapers** | Drag &amp; Drop or `+ Add Video` | Supports local `MP4`, `MOV`, `WebM`, `MKV`, `WMV`, and `M4V` files with async STA thumbnails |
| **Scaling &amp; Multi-Monitor** | `Display` tab | `Fill` (crop edges), `Fit` (letterbox), or `Stretch` across `All Monitors`, `Primary Only`, or individual displays |
| **Tray Quick Controls** | Left / Right-Click Tray Icon | Left-click opens Library; right-click toggles Pause, Next Wallpaper, Mute, Startup, Updates, or Quit |

</details>

---

## Known Limitations

- **Video codec extensions (HEVC / AV1 / WebM):** ChalzWall uses Windows' built-in Media Foundation decoders (`IMFMediaEngine`) to stay under 1 MB with zero bundled FFmpeg/mpv binaries. Standard `H.264 / MP4` loops work out of the box on Windows 10/11; `HEVC`, `AV1`, or `WebM/VP9` files require the corresponding Microsoft Store video extensions installed on Windows.
- **Global hotkeys on AltGr keyboard layouts:** On keyboard layouts that map `Shift+AltGr+P` or `Shift+AltGr+N` to accented capital letters (such as US-International, Polish, or Latvian), `Ctrl+Shift+Alt+P` / `Ctrl+Shift+Alt+N` may intercept those combinations. You can disable global hotkeys anytime in **Settings → General**.
- **Release signing (`GPL-3.0-only`):** Community release builds are unsigned unless code-signing secrets are configured; always verify `ChalzWall.exe` against the official `SHA256SUMS.txt` published on [GitHub Releases](https://github.com/chals1029/ChalzWall/releases/latest) before running.

---

## Star History

<a href="https://www.star-history.com/?repos=chals1029%2FChalzWall&type=date&legend=top-left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=chals1029/ChalzWall&type=date&theme=dark&legend=top-left" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=chals1029/ChalzWall&type=date&legend=top-left" />
    <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=chals1029/ChalzWall&type=date&legend=top-left" />
  </picture>
</a>

---

## Building from Source & Architecture

```powershell
# Requires Rust (stable MSVC toolchain on Windows 10 / 11)
cargo build --release
```

The standalone release binary is written to `target\release\ChalzWall.exe`.

<details>
<summary>Runtime &amp; worker architecture</summary>

```text
ChalzWall.exe (~888 KB · Single Native Rust EXE)
 ├── Main Event Loop (src/main.rs)         -> Re-entrancy-safe WndBridge · Lazy UI lifecycle · Single-instance mutex
 ├── Desktop Host (src/desktop/host.rs)    -> Win11 24H2+ Progman layered child · Classic WorkerW fallback · Clean exit restore
 ├── Video Engine (src/media/player.rs)    -> IMFMediaEngine + IMFDXGIDeviceManager · Zero-copy DXVA -> DComp · Speed/Dimmer/Fit
 ├── Smoked-Glass UI (src/ui/library.rs)   -> Lazy 860x560 D2D/DComp 4-tab UI · Destroyed + IDXGIDevice3::Trim() on close
 └── System Services
      ├── src/sys/power_guard.rs           -> Maximized / Fullscreen (4x4 Z-order guard) · Battery · WTS session lock pause
      ├── src/sys/thumbnails.rs            -> Event-driven 0%-idle STA thumbnailer · Native file picker · Startup registry
      ├── src/sys/tray.rs                  -> WIC-decoded mascot tray icon & Win32 context menu
      ├── src/sys/updater.rs               -> SHA-256 verification against SHA256SUMS.txt · Atomic swap · Rollback on failure
      └── src/config.rs                    -> Atomic JSON persistence (%LOCALAPPDATA%\ChalzWall\config.json) · Playlist stopwatch
```

</details>

---

## Privacy & License

- **Local-first &amp; zero telemetry:** See [PRIVACY.md](PRIVACY.md). ChalzWall collects no analytics, telemetry, or crash dumps, starts Media Foundation with `MFSTARTUP_NOSOCKET`, and uses native Win32 `ShellExecuteW` directly (never shell command strings).
- **Release verification (`v0.2.0`):** Official binaries and matching `SHA256SUMS.txt` checksums are published on [GitHub Releases](https://github.com/chals1029/ChalzWall/releases/tag/v0.2.0).
  - **Official Binary (`ChalzWall.exe` — Unsigned `GPL-3.0-only` Release):** `908,800` bytes (`888 KB` / `0.87 MB`)
  - **SHA-256:** `4AD7661326FC4E7660AE7E6286251A52DC0CF8E72225C4D2EA2182D4C66E2336` (verify with `Get-FileHash ChalzWall.exe -Algorithm SHA256` against `SHA256SUMS.txt`)
- **Companion app:** Pairs cleanly with **[ChalzDock](https://github.com/chals1029/ChalzDock)** — pure-Rust Liquid Glass Dock &amp; Dynamic Island for Windows 10 &amp; 11.
- **License:** Free and open-source software licensed under the **GNU General Public License v3.0 (`GPL-3.0-only`)** — see [LICENSE](LICENSE).
