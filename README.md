<div align="center">

<img src="assets/chalzwall-logo.png" alt="ChalzWall Logo" width="128" height="128" />

# ChalzWall

**Ultra-lightweight hardware-accelerated live wallpaper engine for Windows 10 / 11 — written in pure Rust.**

*v0.1.1-beta · Free & Open Source (GPL-3.0-only) · Windows x64 · Single EXE · Zero Runtime Dependencies*

</div>

---

## Overview

ChalzWall uses a single native executable built directly on **Windows Media Foundation (`IMFMediaEngine`)**, **Direct3D 11 DXVA**, and **DirectComposition**.

Video frames decode directly on the GPU into a native desktop layer behind your icons — supporting **Windows 11 24H2+ raised-desktop `Progman`** and classic **Windows 10 / 11 `WorkerW`** — with a smoked-glass **Library UI** that tears down to **0 MB** the instant you close it, and smart auto-pause that drops playback to **0% GPU / 0% CPU** whenever you work or game.

<div align="center">
  <img src="assets/chalzwall-icon-library.png" alt="Library" width="64" />&nbsp;&nbsp;
  <img src="assets/chalzwall-icon-display.png" alt="Display & Audio" width="64" />&nbsp;&nbsp;
  <img src="assets/chalzwall-icon-power.png" alt="Smart Auto-Pause" width="64" />&nbsp;&nbsp;
  <img src="assets/chalzwall-icon-settings.png" alt="General Settings" width="64" />
</div>

---

## Measured Footprint & Architecture Comparison

Sampled on Windows 11 x64 (`ChalzWall.exe`, release build, `Cargo.toml` `0.1.1-beta`, `Get-Process PrivateMemorySize64`):

| Area | `ChalzWall.exe` (Local Windows 11 Sample) | WebView2 / .NET + mpv Stacks (Architectural) | Chromium / CEF Stacks (Architectural) |
| :--- | :--- | :--- | :--- |
| **Executable Binary** | **856 KB (`876,544` B, 1 portable EXE)** | App + external .NET runtime + WebView2 + mpv | App + bundled Chromium / CEF + helper processes |
| **Child Processes** | **0** during normal operation | Multi-process (.NET host + browser/player helpers) | Multi-process (browser + GPU + renderer helpers) |
| **Closed-UI Memory Overhead** | **0 MB** (swapchain destroyed + `IDXGIDevice3::Trim()`) | Retained managed UI / web host | Persistent Chromium UI renderer |
| **Idle / Empty Library RAM** | **~15–25 MB** (`PrivateMemorySize64`) | Higher baseline from managed + web runtimes | Higher baseline from Chromium runtime |
| **4K Video Decode Path** | **Zero-copy DXVA GPU** (`~0–1%` CPU; `~100–150 MB` GPU/MF buffers) | External media player / web bridge | Bundled media / web compositor |
| **Auto-Pause Playback Load** | **0% video playback GPU / CPU** (`~400 ms` app/battery poll + `WTS` lock event) | Varies by player suspend implementation | Varies by web / GPU suspend implementation |

*Note: ChalzWall figures reflect local Windows 11 x64 `PrivateMemorySize64` samples (`v0.1.1-beta` binary size `876,544` B; `working set` varies with Windows memory management and video resolution); the other columns describe runtime architectures rather than third-party benchmark runs.*

---

## How ChalzWall Stays Fast & Low-Memory

1. **Zero-Copy Hardware DXVA Decode (`src/media/player.rs`):** Binds `IMFMediaEngine` directly to `IMFDXGIDeviceManager` on Direct3D 11 (`GetVideoSwapchainHandle` → DirectComposition surface) so decoded frames stay in GPU memory instead of copying back through CPU RAM.
2. **Zero-Idle UI Teardown (`src/main.rs`, `src/ui/library.rs`):** Closing the Library window immediately destroys its DirectComposition swapchain, Direct2D bitmaps, and thumbnail cache, commits DirectComposition, and calls `IDXGIDevice3::Trim()` — leaving **0 MB** of UI overhead in the tray.
3. **Win11 24H2+ `Progman` & Classic `WorkerW` Host (`src/desktop/host.rs`):** Detects Windows 11 24H2+ raised desktops (Build ≥ 26100) and mounts a `WS_DISABLED | WS_EX_LAYERED | WS_EX_TRANSPARENT` child behind `SHELLDLL_DefView`, with automatic classic `WorkerW` fallback on older Windows 10 / 11 builds and clean desktop restoration on exit.
4. **Smart Auto-Pause with Z-Order Occlusion Guard (`src/sys/power_guard.rs`):** Pauses decode on maximized windows (≥ 80% monitor work area), fullscreen apps/games, battery power (`GetSystemPowerStatus`), and session lock (`WTSRegisterSessionNotification`). Uses a 4×4 `WindowFromPoint` Z-order occlusion grid so transparent click-through overlays never cause false pauses.
5. **0%-CPU Async STA Thumbnail Worker (`src/sys/thumbnails.rs`):** Extracts video thumbnails (`MP4`, `MOV`, `WebM`, `MKV`, `WMV`, `M4V`) on a dedicated COM STA thread blocked on a Win32 event (`INFINITE` wait when idle) using `IShellItemImageFactory`.
6. **Per-Monitor DPI & Single-EXE Branding (`src/gfx/dcomp.rs`, `src/sys/tray.rs`):** `PerMonitorV2` DPI scaling with in-place DirectComposition resize recovery, plus all 5 custom mascot PNGs and `chalzwall.ico` embedded directly inside the executable.

---

## Architecture

```text
ChalzWall.exe (single binary)
 ├── Main Event Loop (src/main.rs)         → Re-entrancy-safe WndBridge · Lazy UI lifecycle · Single-instance mutex
 ├── Desktop Host (src/desktop/host.rs)    → Win11 24H2+ Progman layered child · Classic WorkerW fallback
 ├── Video Engine (src/media/player.rs)    → IMFMediaEngine + IMFDXGIDeviceManager · Zero-copy DXVA -> DComp · Fill/Fit/Stretch
 ├── Smoked-Glass UI (src/ui/library.rs)   → Lazy 860x560 D2D/DComp 4-tab UI · Destroyed + IDXGIDevice3::Trim() on close
 └── System Services
      ├── src/sys/power_guard.rs           → Maximized / Fullscreen (4x4 Z-order guard) · Battery · Session lock pause
      ├── src/sys/thumbnails.rs            → Event-driven 0%-idle STA thumbnailer · Native file picker · Startup registry
      ├── src/sys/tray.rs                  → WIC-decoded mascot tray icon & Win32 context menu
      ├── src/sys/updater.rs               → SHA-256 verification · Atomic replacement · Restart and rollback
      └── src/config.rs                    → Atomic JSON persistence (%LOCALAPPDATA%\ChalzWall\config.json)
```

---

## Build from Source

```powershell
# Requires Rust (stable MSVC toolchain on Windows 10 / 11)
cargo build --release
```

The standalone release binary is written to `target\release\ChalzWall.exe`.

---

## Privacy & Verification

- **Local-first & zero telemetry:** See [PRIVACY.md](PRIVACY.md). ChalzWall collects no analytics, telemetry, or crash dumps, starts Media Foundation with `MFSTARTUP_NOSOCKET`, and enforces local non-remote drive paths (`GetDriveTypeW`).
- **Native Win32 safety:** Config folder reveal uses Win32 `ShellExecuteW` directly (never shell command strings), and config saves use atomic temp-file replacement.
- **One-click updates.** Choose **Check for Updates** or **Update to vX.Y.Z…** in the tray menu. ChalzWall verifies the download against `SHA256SUMS.txt`, replaces the executable, and restarts with your saved wallpaper. If the new version fails to initialize, the updater restores and relaunches the previous executable. [GitHub Releases](https://github.com/chals1029/ChalzWall/releases)

---

## License

ChalzWall is free and open-source software licensed under the **GNU General Public License v3.0 (`GPL-3.0-only`)**.

See [LICENSE](LICENSE) for the full text. You are free to use, study, modify, and redistribute ChalzWall, provided any distributed modifications are also released under GPL-3.0-only.
