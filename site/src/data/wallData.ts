export const WINDOWS_RELEASE = {
  version: 'v0.2.0',
  sizeLabel: '888 KB',
  sizeBytes: '908,800 B',
  sizeMbLabel: '0.87 MB',
  sha256: '4AD7661326FC4E7660AE7E6286251A52DC0CF8E72225C4D2EA2182D4C66E2336',
  sha256Short: '4AD76613…E2336',
  downloadUrl: 'https://github.com/chals1029/ChalzWall/releases/latest/download/ChalzWall.exe',
  fileName: 'ChalzWall.exe',
  repoUrl: 'https://github.com/chals1029/ChalzWall',
  releaseUrl: 'https://github.com/chals1029/ChalzWall/releases/tag/v0.2.0',
  releasesUrl: 'https://github.com/chals1029/ChalzWall/releases',
  privacyUrl: 'https://github.com/chals1029/ChalzWall/blob/main/PRIVACY.md',
  licenseUrl: 'https://github.com/chals1029/ChalzWall/blob/main/LICENSE',
  license: 'GPL-3.0-only',
  chalzDockUrl: 'https://chalzdock.vercel.app',
  chalzDockRepoUrl: 'https://github.com/chals1029/ChalzDock',
} as const;

export type ShowcaseTabId = 'library' | 'display' | 'power' | 'general';

export interface ShowcaseScreen {
  id: ShowcaseTabId;
  tabLabel: string;
  title: string;
  eyebrow: string;
  summary: string;
  src: string;
  width: number;
  height: number;
  alt: string;
  badge: string;
  highlights: [string, string, string];
  brandSrc: string;
}

export const SHOWCASE_SCREENS: ShowcaseScreen[] = [
  {
    id: 'library',
    tabLabel: 'Library & Starter Hub',
    title: 'Library & Curated Free 4K Starter Hub',
    eyebrow: 'STA Thumbnailer · 100% Offline Engine',
    summary:
      'Drag and drop local videos into a smoked-glass shelf with an event-driven 0%-idle STA thumbnailer and 1-click links to free 4K wallpaper hubs.',
    src: '/screens/chalzwall_library.png',
    width: 896,
    height: 596,
    alt: 'ChalzWall v0.2.0 Library tab showing drag-and-drop video import, 25.0 MB live memory pill, and Curated Free 4K Wallpapers Starter Hub for MotionBgs, Pexels Videos, and Pixabay Videos',
    badge: 'Zero Background Traffic',
    highlights: [
      'Local MP4, MOV, WebM, MKV, WMV & M4V import',
      'Event-driven COM STA thumbnailer blocked at 0% idle',
      'Curated MotionBgs, Pexels & Pixabay browser links',
    ],
    brandSrc: '/brand/chalzwall-icon-library.png',
  },
  {
    id: 'display',
    tabLabel: 'Display, Speed & Dimmer',
    title: 'Playback Speed, 1×1 Dimmer & Playlist Rotation',
    eyebrow: '0.25×–2.0× Native Rate · DirectComposition Scrim',
    summary:
      'Tune hardware volume, native Media Foundation playback speed, a zero-cost DirectComposition desktop dimmer, playlist auto-rotation, and per-monitor scaling.',
    src: '/screens/chalzwall_display.png',
    width: 896,
    height: 596,
    alt: 'ChalzWall v0.2.0 Display and Audio tab showing wallpaper volume, 0.25x to 2.0x playback speed presets, zero-cost DirectComposition desktop dimmer, playlist auto-rotation with shuffle, Fill/Fit/Stretch scaling, and monitor targeting',
    badge: 'Zero-Shader 1×1 Scrim',
    highlights: [
      '0.25×–2.0× playback speed + 0–75% zero-cost dimmer',
      'Playlist Auto-Rotation (Off / 15m / 30m / 60m) & Shuffle',
      'Fill, Fit, or Stretch across All Monitors or single display',
    ],
    brandSrc: '/brand/chalzwall-icon-display.png',
  },
  {
    id: 'power',
    tabLabel: 'Performance & Auto-Pause',
    title: 'DXVA GPU Telemetry & Smart Auto-Pause',
    eyebrow: '4×4 Z-Order Guard · IDXGIDevice3::Trim()',
    summary:
      'Inspect live memory and DXVA GPU status while auto-pausing decode within ~400 ms on maximized windows, fullscreen games, battery power, or session lock.',
    src: '/screens/chalzwall_power.png',
    width: 896,
    height: 596,
    alt: 'ChalzWall v0.2.0 Performance tab showing 25.9 MB open-UI telemetry, DXVA GPU decoder status, and Smart Auto-Pause toggles for maximized apps, fullscreen games, and battery power',
    badge: '0 MB Closed-UI Trim',
    highlights: [
      '4×4 Z-order occlusion guard avoids false overlay pauses',
      'Auto-pauses within ~400 ms (maximized, game, battery, lock)',
      'Window close destroys swapchain + calls IDXGIDevice3::Trim()',
    ],
    brandSrc: '/brand/chalzwall-icon-power.png',
  },
  {
    id: 'general',
    tabLabel: 'General & Global Hotkeys',
    title: 'Global Hotkeys & SHA-256 Self-Updater',
    eyebrow: 'Ctrl+Shift+Alt+P / N · Atomic Rollback',
    summary:
      'Control Windows startup, default mute, toggleable global hotkeys, and 1-click SHA-256 verified GitHub Releases updates with automatic rollback.',
    src: '/screens/chalzwall_general.png',
    width: 896,
    height: 596,
    alt: 'ChalzWall v0.2.0 General Settings tab showing Up to Date v0.2.0 updater, auto-check toggle, Windows startup, default mute, global hotkeys Ctrl+Shift+Alt+P and N, and config folder access',
    badge: 'SHA256SUMS Verified',
    highlights: [
      'Global hotkeys Ctrl+Shift+Alt+P (pause) & N (next)',
      '1-click SHA-256 verified updater with automatic rollback',
      'Launch silently at startup & open local config folder',
    ],
    brandSrc: '/brand/chalzwall-icon-settings.png',
  },
];

export interface ShowcaseCallout {
  label: string;
  detail: string;
}

export const SHOWCASE_CALLOUTS: ShowcaseCallout[] = [
  { label: 'Win11 24H2+ & Win10 Host', detail: 'Progman raised desktop + classic WorkerW fallback' },
  { label: 'Zero-Copy DXVA Pipeline', detail: 'IMFMediaEngine straight to DirectComposition VRAM' },
  { label: 'Active-Only Playlist Clock', detail: 'Rotation stopwatch freezes while paused or occluded' },
  { label: '100% Offline Media Core', detail: 'MFSTARTUP_NOSOCKET with local non-remote drives' },
  { label: 'Instant Tab & Close Keys', detail: '1–4 switches tabs; Esc trims UI swapchain to 0 MB' },
  { label: 'No Shell Injection', detail: 'Native ShellExecuteW only — never cmd /c start' },
];

export interface BenchmarkSpecCard {
  id: 'binary' | 'closed-ui' | 'auto-pause';
  metricValue: number;
  prefix?: string;
  suffix: string;
  title: string;
  detail: string;
  source: string;
}

export const BENCHMARK_SPEC_CARDS: BenchmarkSpecCard[] = [
  {
    id: 'binary',
    metricValue: 888,
    suffix: ' KB',
    title: 'Single Portable Rust EXE',
    detail: '908,800 bytes with all 5 mascots embedded and 0 child processes.',
    source: 'ChalzWall.exe',
  },
  {
    id: 'closed-ui',
    metricValue: 0,
    suffix: ' MB',
    title: 'Closed-UI GPU Overhead',
    detail: 'Destroys DComp swapchain, D2D bitmaps, and thumbnails, then calls IDXGIDevice3::Trim().',
    source: 'src/main.rs · src/gfx/dcomp.rs',
  },
  {
    id: 'auto-pause',
    metricValue: 0,
    prefix: '~',
    suffix: '%',
    title: 'Paused Playback Load',
    detail: 'Suspends DXVA within ~400 ms on apps, games, battery, or lock; ~400 ms poll continues.',
    source: 'src/sys/power_guard.rs',
  },
];

export interface CompareLaneRow {
  label: string;
  chalz: string;
  chalzPct: number;
  webview: string;
  webviewPct: number;
  chromium: string;
  chromiumPct: number;
}

export const BENCHMARKS_CLOSED: CompareLaneRow[] = [
  {
    label: 'Private Memory — Tray Idle (UI Closed + IDXGIDevice3::Trim)',
    chalz: '~22–24 MB measured',
    chalzPct: 10,
    webview: '~90–140 MB (Illustrative)',
    webviewPct: 50,
    chromium: '~180–300 MB (Illustrative)',
    chromiumPct: 96,
  },
];

export const BENCHMARKS_OPEN: CompareLaneRow[] = [
  {
    label: 'Private Memory — Library UI Open (D2D / DirectComposition)',
    chalz: '~24–31 MB measured',
    chalzPct: 12,
    webview: '~110–160 MB (Illustrative)',
    webviewPct: 58,
    chromium: '~200–320 MB (Illustrative)',
    chromiumPct: 100,
  },
];

export interface ArchSpecRow {
  id: 'packaging' | 'lifecycle';
  label: string;
  chalz: string;
  webview: string;
  chromium: string;
}

export const ARCH_SPEC_ROWS_CLOSED: ArchSpecRow[] = [
  {
    id: 'packaging',
    label: 'Packaging / Runtime',
    chalz: '888 KB portable Rust EXE · 0 child processes',
    webview: '~120+ MiB WebView2 / .NET + mpv (Illustrative)',
    chromium: '~200+ MiB Chromium / CEF bundle (Illustrative)',
  },
  {
    id: 'lifecycle',
    label: 'Closed-UI & Idle Footprint',
    chalz: '0 MB closed-UI GPU · ~22–24 MB private (23.94 MB sample)',
    webview: 'Managed tray host + external player runtime',
    chromium: 'Persistent browser + GPU subprocess tree',
  },
];

export const ARCH_SPEC_ROWS_OPEN: ArchSpecRow[] = [
  {
    id: 'packaging',
    label: 'UI Stack & Video Decode',
    chalz: 'Native D2D/DComp + zero-copy IMFMediaEngine DXVA',
    webview: 'WebView2 DOM UI + external mpv pipeline',
    chromium: 'Chromium renderer + Blink/V8 compositor',
  },
  {
    id: 'lifecycle',
    label: 'Open-UI & Auto-Pause Behavior',
    chalz: '~24–31 MB private · ~0% paused playback (~400 ms poll)',
    webview: 'Retained managed GC heap + WebView2 cache',
    chromium: 'Retained Chromium backing store in RAM',
  },
];

export type ArchNodeId = 'root' | 'host' | 'dxva' | 'guard' | 'ui' | 'updater';

export interface ArchSchematicNode {
  id: ArchNodeId;
  title: string;
  shortLabel: string;
  badge: string;
  file: string;
  primitive: string;
  role: string;
  mascotSrc: string;
}

export const ARCH_SCHEMATIC_NODES: ArchSchematicNode[] = [
  {
    id: 'root',
    title: 'ChalzWall.exe Core Loop',
    shortLabel: 'ChalzWall.exe',
    badge: '888 KB Single EXE',
    file: 'src/main.rs',
    primitive: 'WndBridge · Single-Instance Mutex',
    role: 'Re-entrancy-safe Win32 event loop orchestrating tray controls, lazy UI creation, and clean desktop restoration on exit.',
    mascotSrc: '/brand/chalzwall-logo.png',
  },
  {
    id: 'host',
    title: 'Progman / WorkerW Desktop Host',
    shortLabel: 'Progman / WorkerW Host',
    badge: 'Win11 24H2+ & Win10',
    file: 'src/desktop/host.rs',
    primitive: 'SHELLDLL_DefView · WS_EX_LAYERED',
    role: 'Detects SHELLDLL_DefView under Progman on Windows 11 24H2+ raised desktops, falls back to classic WorkerW on older builds, and restores cleanly.',
    mascotSrc: '/brand/chalzwall-icon-display.png',
  },
  {
    id: 'dxva',
    title: 'IMFMediaEngine DXVA + 1×1 Dimmer',
    shortLabel: 'IMFMediaEngine DXVA + Dimmer',
    badge: 'Zero-Copy GPU · 0.25×–2.0×',
    file: 'src/media/player.rs',
    primitive: 'IMFDXGIDeviceManager · DComp 1×1',
    role: 'Decodes frames straight into GPU memory via Direct3D 11 DXVA, composites through DirectComposition with Fill/Fit/Stretch, speed, and zero-shader 1×1 dimmer.',
    mascotSrc: '/brand/chalzwall-icon-display.png',
  },
  {
    id: 'guard',
    title: '4×4 Z-Order Auto-Pause Guard',
    shortLabel: '4×4 Z-Order Auto-Pause',
    badge: '~400 ms · WTS Lock',
    file: 'src/sys/power_guard.rs',
    primitive: 'WindowFromPoint 4×4 · WTS · Power',
    role: 'Suspends DXVA decode within ~400 ms on maximized windows (>=80% work area), fullscreen games, battery power, and immediately on WTS session lock.',
    mascotSrc: '/brand/chalzwall-icon-power.png',
  },
  {
    id: 'ui',
    title: '0 MB Lazy UI + STA Thumbnailer',
    shortLabel: '0 MB Lazy UI + STA Thumbs',
    badge: 'IDXGIDevice3::Trim()',
    file: 'src/main.rs · src/gfx/dcomp.rs · src/sys/thumbnails.rs',
    primitive: 'D2D/DComp Window · MsgWait(INFINITE)',
    role: 'Builds the 860×560 smoked-glass UI on demand, extracts thumbnails on a 0%-idle COM STA thread, and destroys swapchain + trims DXGI on close.',
    mascotSrc: '/brand/chalzwall-icon-library.png',
  },
  {
    id: 'updater',
    title: 'SHA-256 Self-Updater + Playlist & Hotkeys',
    shortLabel: 'SHA-256 Updater + Playlist & Hotkeys',
    badge: 'Atomic Swap · Rollback',
    file: 'src/sys/updater.rs · src/config.rs',
    primitive: 'SHA256SUMS.txt · RegisterHotKey',
    role: 'Verifies release binaries against SHA256SUMS.txt with automatic rollback, runs active-playback-only playlist rotation, and manages Ctrl+Shift+Alt+P/N.',
    mascotSrc: '/brand/chalzwall-icon-settings.png',
  },
];

export interface SuiteAppCard {
  id: 'chalzwall' | 'chalzdock';
  name: string;
  tagline: string;
  statusLabel: string;
  isCurrent: boolean;
  version: string;
  stackNote: string;
  summary: string;
  highlights: [string, string, string];
  primaryHref: string;
  primaryLabel: string;
  secondaryHref: string;
  secondaryLabel: string;
}

export const SUITE_APPS: SuiteAppCard[] = [
  {
    id: 'chalzwall',
    name: 'ChalzWall',
    tagline: 'Pure-Rust Live Wallpaper Engine',
    statusLabel: 'Active App',
    isCurrent: true,
    version: 'v0.2.0 · 888 KB EXE',
    stackNote: 'Media Foundation DXVA · DirectComposition',
    summary:
      'Hardware-accelerated live video wallpapers behind Windows 10 & 11 icons with 0 MB closed-UI trim, desktop dimmer, playlist rotation, and 4×4 auto-pause.',
    highlights: [
      '~22–24 MB closed-UI private RAM · 0 child processes',
      'Win11 24H2+ Progman + classic WorkerW host safety',
      'Local-first GPL-3.0-only with zero telemetry',
    ],
    primaryHref: WINDOWS_RELEASE.downloadUrl,
    primaryLabel: 'Download ChalzWall',
    secondaryHref: WINDOWS_RELEASE.repoUrl,
    secondaryLabel: 'GitHub',
  },
  {
    id: 'chalzdock',
    name: 'ChalzDock',
    tagline: 'Native Rust Dock & Dynamic Island',
    statusLabel: 'Companion App',
    isCurrent: false,
    version: 'Windows 10 & 11 · Pure Rust',
    stackNote: 'Direct3D 11 HLSL Liquid Glass · Dynamic Island',
    summary:
      'Smoked obsidian Liquid Glass dock and 12-module Dynamic Island built in pure Rust with Floating App Exposé, QR Drop, DDC/CI displays, and zero Electron bloat.',
    highlights: [
      'Shared monochrome smoked-glass design language',
      'Direct3D 11 HLSL shaders + 10s lazy surface reaping',
      'Zero Chromium, WebView2, or .NET runtime overhead',
    ],
    primaryHref: WINDOWS_RELEASE.chalzDockUrl,
    primaryLabel: 'Visit ChalzDock',
    secondaryHref: WINDOWS_RELEASE.chalzDockRepoUrl,
    secondaryLabel: 'GitHub',
  },
];

export interface ShortcutGuarantee {
  id: string;
  category: string;
  title: string;
  shortcut?: string;
  summary: string;
}

export const SHORTCUT_GUARANTEES: ShortcutGuarantee[] = [
  {
    id: 'pause-hotkey',
    category: 'Global Hotkey',
    title: 'Pause / Resume Wallpaper',
    shortcut: 'Ctrl+Shift+Alt+P',
    summary: 'Toggle hardware playback from anywhere on Windows; disable anytime in General.',
  },
  {
    id: 'next-hotkey',
    category: 'Global Hotkey',
    title: 'Next Playlist Wallpaper',
    shortcut: 'Ctrl+Shift+Alt+N',
    summary: 'Jump sequentially or by Shuffle when 2+ clips are in your local library.',
  },
  {
    id: 'tab-keys',
    category: 'Library Window',
    title: 'Instant Tab Navigation',
    shortcut: '1 · 2 · 3 · 4',
    summary: 'Switch between Library, Display, Performance, and General with zero delay.',
  },
  {
    id: 'esc-trim',
    category: '0 MB Idle UI',
    title: 'Close & Trim Swapchain',
    shortcut: 'Esc',
    summary: 'Dismisses popovers first, then tears down the D2D/DComp window and trims DXGI.',
  },
  {
    id: 'offline-core',
    category: 'Privacy',
    title: 'Offline-First Media Core',
    shortcut: 'MFSTARTUP_NOSOCKET',
    summary: 'Enforces local non-remote drives with zero analytics, accounts, or crash dumps.',
  },
  {
    id: 'safe-win32',
    category: 'Security',
    title: 'Native Win32 Execution',
    shortcut: 'ShellExecuteW',
    summary: 'Opens folders and starter links directly via Win32 APIs — never cmd /c start.',
  },
];
