# ChalzWall Project Rules

- **Goal:** Ultra-lightweight pure-Rust live wallpaper engine for Windows 10/11 (`~15–35 MB` RAM, `<1%` CPU, `0%` GPU/CPU when auto-paused, zero Chromium/WebView2/mpv/FFmpeg bloat).
- **UI Philosophy:** Smoked-black glass matching ChalzDock's restrained aesthetic (`anti-ui-slop` + `emil-design-eng`). Lazy UI window MUST destroy its GPU swapchain + call `IDXGIDevice3::Trim()` when closed so idle UI RAM is 0 MB.
- **Desktop Host Safety:** Must support BOTH Windows 10/11 (classic `WorkerW`) AND Windows 11 24H2+ (Build ≥ 26100 raised desktop where `SHELLDLL_DefView` lives under `Progman`). Always restore the desktop cleanly on exit.
- **No Shell Injection:** Never use `cmd /c start`. Use Win32 `ShellExecuteW` or native Win32 APIs directly.
- **Security & Hygiene:** Zero hardcoded personal paths or secrets; all tests must run cleanly via `cargo test --workspace` with `0` compiler warnings.
