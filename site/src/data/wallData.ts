export type WallpaperSceneId = 'borealis' | 'horizon' | 'caustics' | 'rain';
export type FitMode = 'fill' | 'fit' | 'stretch';
export type MonitorTarget = 'all' | 'primary' | 'display2';
export type ProfileId = '1080p-closed' | '4k-dxva' | 'auto-paused';

export interface WallpaperScene {
  id: WallpaperSceneId;
  filename: string;
  title: string;
  resolution: string;
  codec: string;
  decoderState: string;
  accent: string;
  previewGradient: string;
}

export const WALLPAPER_SCENES: readonly WallpaperScene[] = [
  {
    id: 'borealis',
    filename: 'Borealis_Ridge_4K.mp4',
    title: 'Borealis Ridge',
    resolution: '3840×2160',
    codec: 'H.265 DXVA',
    decoderState: 'DXVA Ready',
    accent: '#7CE4FF',
    previewGradient: 'linear-gradient(145deg, #06131C 0%, #0C2534 52%, #08121B 100%)',
  },
  {
    id: 'horizon',
    filename: 'Cyber_Horizon_60fps.webm',
    title: 'Cyber Horizon',
    resolution: '2560×1440',
    codec: 'VP9 DXVA',
    decoderState: 'DXVA Ready',
    accent: '#58B8FF',
    previewGradient: 'linear-gradient(155deg, #070D17 0%, #0D2038 58%, #070B12 100%)',
  },
  {
    id: 'caustics',
    filename: 'Abyssal_Caustics_HDR.mov',
    title: 'Abyssal Caustics',
    resolution: '3840×2160',
    codec: 'HEVC Main10',
    decoderState: 'DXVA Ready',
    accent: '#34D399',
    previewGradient: 'linear-gradient(150deg, #041317 0%, #092B34 55%, #060E14 100%)',
  },
  {
    id: 'rain',
    filename: 'Midnight_Rain_Loop.mp4',
    title: 'Midnight Rain',
    resolution: '1920×1080',
    codec: 'H.264 DXVA',
    decoderState: 'DXVA Ready',
    accent: '#9CC6E8',
    previewGradient: 'linear-gradient(160deg, #090D14 0%, #141E2B 56%, #080A0F 100%)',
  },
] as const;

export const BINARY_STATS = {
  version: 'v0.1.1-beta',
  exeBytes: 876_544,
  exeSizeLabel: '856 KB',
  exeSizeMbLabel: '0.84 MB',
  sha256: '1B94CE9E71E1DC0ACFCC9BA0A92E9B4786B95216BF9A0FC8127A8D0C90771330',
  downloadHref: '/ChalzWall.exe',
  downloadFilename: 'ChalzWall.exe',
  closedUiRam: '0 MB',
  license: 'GPL-3.0-only',
  repoHref: 'https://github.com/chals1029/ChalzWall',
  releaseHref: 'https://github.com/chals1029/ChalzWall/releases/tag/v0.1.1-beta',
  licenseHref: 'https://github.com/chals1029/ChalzWall/blob/main/LICENSE',
  chalzDockHref: 'https://chalzdock.vercel.app',
} as const;

export interface VerifiedStateLane {
  id: 'closed-ui' | 'portable-exe' | 'idle-1080p' | 'active-4k';
  label: string;
  tag: string;
  valueLabel: string;
  detailNote: string;
  barPct: number;
  highlight: boolean;
  tone: 'emerald' | 'ice' | 'cyan' | 'slate';
}

export const VERIFIED_STATE_LANES: readonly VerifiedStateLane[] = [
  {
    id: 'closed-ui',
    label: 'Closed-UI Overhead',
    tag: 'IDXGIDevice3::Trim()',
    valueLabel: '0 MB',
    detailNote: 'DComp swapchain, D2D bitmaps, and Shell thumbnails fully torn down on window close',
    barPct: 0,
    highlight: false,
    tone: 'emerald',
  },
  {
    id: 'portable-exe',
    label: 'Single Portable Binary',
    tag: 'Measured v0.1.1-beta',
    valueLabel: '856 KB (0.84 MB)',
    detailNote: '0.84 MB vs ~100–150 MB 4K GPU decode buffers (~0.6–0.8%)',
    barPct: 0.7,
    highlight: true,
    tone: 'ice',
  },
  {
    id: 'idle-1080p',
    label: '1080p / Idle Process RAM',
    tag: 'Closed UI Target',
    valueLabel: '~15–25 MB',
    detailNote: '< 1% CPU working set with DXVA hardware surface presentation',
    barPct: 16,
    highlight: false,
    tone: 'cyan',
  },
  {
    id: 'active-4k',
    label: '4K DXVA Active Buffers',
    tag: 'GPU / Media Foundation',
    valueLabel: '~100–150 MB GPU/MF',
    detailNote: '~0–1% CPU via zero-copy IMFMediaEngine → ID3D11Texture2D pipeline',
    barPct: 100,
    highlight: false,
    tone: 'slate',
  },
] as const;

export interface OperatingProfile {
  id: ProfileId;
  label: string;
  shortLabel: string;
  ram: string;
  closedUiOverhead: string;
  cpu: string;
  gpu: string;
  childProcesses: string;
  note: string;
}

export const OPERATING_PROFILES: readonly OperatingProfile[] = [
  {
    id: '1080p-closed',
    label: '1080p / Closed UI',
    shortLabel: '1080p / Closed UI',
    ram: '~15–25 MB',
    closedUiOverhead: '0 MB',
    cpu: '< 1%',
    gpu: 'Low DXVA',
    childProcesses: '0',
    note: 'Closing the library window tears down the DComp swapchain, D2D bitmaps, and thumbnails, then calls IDXGIDevice3::Trim().',
  },
  {
    id: '4k-dxva',
    label: '4K Hardware Decode',
    shortLabel: '4K Hardware Decode',
    ram: '~100–150 MB GPU/MF buffers',
    closedUiOverhead: '0 MB',
    cpu: '~0–1%',
    gpu: 'DXVA Video Engine',
    childProcesses: '0',
    note: 'IMFMediaEngine decodes directly into an ID3D11Texture2D surface and composites straight onto the desktop DComp target.',
  },
  {
    id: 'auto-paused',
    label: 'Maximized / Game Auto-Pause',
    shortLabel: 'Auto-Paused',
    ram: '~15–25 MB',
    closedUiOverhead: '0 MB',
    cpu: '0%',
    gpu: '0%',
    childProcesses: '0',
    note: 'Maximized, fullscreen, and battery (GetSystemPowerStatus) states are polled every 400 ms (with 4×4 WindowFromPoint Z-order sampling applied specifically to per-pixel UpdateLayeredWindow surfaces), while Session Lock pauses directly via WTSRegisterSessionNotification.',
  },
] as const;

export interface SpecMatrixRow {
  metric: string;
  chalzwall: string;
  webviewStacks: string;
  cefStacks: string;
}

export const SPEC_MATRIX_ROWS: readonly SpecMatrixRow[] = [
  {
    metric: 'Binary & Runtime Stack',
    chalzwall: '856 KB portable Rust EXE',
    webviewStacks: '.NET runtime + WebView2 + mpv',
    cefStacks: 'Bundled Chromium / CEF runtime',
  },
  {
    metric: 'Closed-Window UI Overhead',
    chalzwall: '0 MB (IDXGIDevice3::Trim)',
    webviewStacks: 'Persistent managed UI / tray host',
    cefStacks: 'Persistent CEF / tray helper host',
  },
  {
    metric: 'Video Decode & Host',
    chalzwall: 'Media Foundation DXVA + DComp',
    webviewStacks: 'External mpv / WebView2 media pipeline',
    cefStacks: 'Chromium compositor / DirectX bridge',
  },
  {
    metric: 'Child Processes',
    chalzwall: '0 child processes',
    webviewStacks: 'Multiple helper & renderer processes',
    cefStacks: 'Browser + GPU + renderer subprocesses',
  },
  {
    metric: 'Win11 24H2+ Host Support',
    chalzwall: 'Progman layered child + WorkerW',
    webviewStacks: 'WorkerW / Progman window host',
    cefStacks: 'WorkerW / Progman window host',
  },
  {
    metric: 'Source & Licensing',
    chalzwall: 'GPL-3.0-only (Open Source Rust)',
    webviewStacks: 'Mixed managed + native stacks',
    cefStacks: 'Proprietary or bundled web engines',
  },
] as const;

export interface PipelineStage {
  id: string;
  step: string;
  title: string;
  modulePath: string;
  shortDesc: string;
  detail: string;
  chips: readonly [string, string, string];
}

export const PIPELINE_STAGES: readonly PipelineStage[] = [
  {
    id: 'drop',
    step: '01',
    title: 'Drop Any Video',
    modulePath: 'src/sys/thumbnails.rs · src/config.rs',
    shortDesc: 'Local MP4, MOV, WebM, MKV, WMV, and M4V clips indexed on demand.',
    detail:
      'Pick a video via the native Win32 file dialog or save it in your local config. Thumbnails are extracted asynchronously through Windows Shell IShellItemImageFactory only while the window is open—then released cleanly on close.',
    chips: ['MP4 · MOV · WebM · MKV · WMV · M4V', 'IShellItemImageFactory', '%LOCALAPPDATA%\\ChalzWall\\config.json'],
  },
  {
    id: 'decode',
    step: '02',
    title: 'Zero-Copy DXVA Decode',
    modulePath: 'src/media/player.rs',
    shortDesc: 'Media Foundation hardware decode straight to GPU textures.',
    detail:
      'IMFMediaEngine binds directly to a multithreaded ID3D11Device via IMFDXGIDeviceManager. Frames stay on the GPU as ID3D11Texture2D surfaces with zero CPU readbacks and ~0–1% CPU usage.',
    chips: ['IMFMediaEngine', 'IMFDXGIDeviceManager', 'ID3D11Texture2D (0 CPU copy)'],
  },
  {
    id: 'host',
    step: '03',
    title: 'Native Desktop Layer',
    modulePath: 'src/desktop/host.rs · src/gfx/dcomp.rs',
    shortDesc: 'DirectComposition host behind desktop icons on Win10 & Win11 24H2+.',
    detail:
      'Probes Windows 11 24H2+ (Build ≥ 26100) raised Progman architecture where SHELLDLL_DefView lives under Progman, and seamlessly falls back to classic WorkerW on Windows 10 and earlier Win11 builds—restoring the desktop cleanly on exit.',
    chips: ['Progman (Build ≥ 26100)', 'WorkerW fallback', 'IDCompositionTarget'],
  },
  {
    id: 'guard',
    step: '04',
    title: 'Smart Guard & 0 MB Idle UI',
    modulePath: 'src/sys/power_guard.rs · src/ui/library.rs',
    shortDesc: '4×4 WindowFromPoint occlusion + Windows power/session guards, plus 0 MB idle UI.',
    detail:
      'Maximized, fullscreen, and battery (GetSystemPowerStatus) states are polled every 400 ms—with 4×4 WindowFromPoint Z-order sampling applied specifically to per-pixel UpdateLayeredWindow surfaces—while Session Lock pauses via WTSRegisterSessionNotification. Closing the library window drops DComp swapchains, D2D bitmaps, and thumbnails, then calls IDXGIDevice3::Trim().',
    chips: [
      '4×4 WindowFromPoint Z-order',
      'GetSystemPowerStatus + WTSRegisterSessionNotification',
      'IDXGIDevice3::Trim() → 0 MB',
    ],
  },
] as const;

export interface MascotSuiteItem {
  id: 'logo' | 'library' | 'display' | 'power' | 'settings';
  name: string;
  src: string;
  role: string;
  embeddedSymbol: string;
  description: string;
}

export const MASCOT_SUITE: readonly MascotSuiteItem[] = [
  {
    id: 'logo',
    name: 'ChalzWall Core',
    src: '/brand/chalzwall-logo.png',
    role: 'App Emblem · System Tray · Window Icon',
    embeddedSymbol: 'include_bytes!("../assets/chalzwall-logo.png")',
    description: 'Primary tray icon, taskbar badge, and library window identity compiled straight into the 856 KB executable.',
  },
  {
    id: 'library',
    name: 'Library',
    src: '/brand/chalzwall-icon-library.png',
    role: 'Video Shelf & Thumbnail Indexer',
    embeddedSymbol: 'include_bytes!("../assets/chalzwall-icon-library.png")',
    description: 'Drives the 2×2 smoked-glass video shelf with on-demand Shell thumbnails that purge when the window closes.',
  },
  {
    id: 'display',
    name: 'Display',
    src: '/brand/chalzwall-icon-display.png',
    role: 'PerMonitorV2 Fit & Audio Controls',
    embeddedSymbol: 'include_bytes!("../assets/chalzwall-icon-display.png")',
    description: 'Controls Fill, Fit, and Stretch geometry, monitor targeting across multi-DPI displays, and per-clip volume.',
  },
  {
    id: 'power',
    name: 'Performance',
    src: '/brand/chalzwall-icon-power.png',
    role: 'PowerGuard & DXVA Telemetry',
    embeddedSymbol: 'include_bytes!("../assets/chalzwall-icon-power.png")',
    description: 'Monitors DXVA hardware decode state and triggers 0% GPU/CPU pauses on maximized apps, fullscreen games, battery, and session lock.',
  },
  {
    id: 'settings',
    name: 'General',
    src: '/brand/chalzwall-icon-settings.png',
    role: 'Startup & Config Persistence',
    embeddedSymbol: 'include_bytes!("../assets/chalzwall-icon-settings.png")',
    description: 'Handles Windows startup registration, default mute state, config folder opening via ShellExecuteW, and clean exit.',
  },
] as const;

export const CARGO_MANIFEST_LINES = [
  '[package]',
  'name = "chalz-wall"',
  'version = "0.1.1-beta"',
  'edition = "2021"',
  'license = "GPL-3.0-only"',
  '',
  '[profile.release]',
  'opt-level = "s"       # 856 KB (876,544 B) single EXE',
  'lto = "thin"          # Zero external DLLs or runtime',
  'codegen-units = 1',
  'strip = true',
  'panic = "abort"       # SHA-256 updater · ShellExecuteW only',
] as const;
