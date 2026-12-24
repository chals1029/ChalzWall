#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod desktop;
mod gfx;
mod media;
mod sys;
mod ui;

use std::collections::VecDeque;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, ScreenToClient, HBRUSH, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, HOT_KEY_MODIFIERS,
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, ShellExecuteW, HDROP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetSystemMetrics, GetWindowLongPtrW, LoadCursorW, MsgWaitForMultipleObjects, PeekMessageW,
    PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA, HICON, HTCAPTION, HTCLIENT, HWND_BROADCAST,
    ICON_BIG, ICON_SMALL, IDC_ARROW, MSG, PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, SW_SHOWNORMAL, WM_APP, WM_CANCELMODE, WM_CAPTURECHANGED,
    WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCHITTEST, WM_QUIT, WM_RBUTTONUP, WM_SETICON, WM_WTSSESSION_CHANGE, WNDCLASSW,
    WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_POPUP,
};

use crate::config::{AppConfig, HotkeyState, PlaylistErrorRecovery, PlaylistTimer};
use crate::desktop::{enumerate_monitors, target_rect_for, DesktopHost, MonitorInfo};
use crate::gfx::dcomp::{apply_dwm_acrylic, GfxContext};
use crate::media::{PauseReason, PlaybackState, VideoPlayer};
use crate::sys::power_guard::{check_auto_pause, current_private_memory_mb};
use crate::sys::thumbnails::{
    browse_for_video, is_startup_enabled, is_supported_video_path, set_startup_enabled,
    ThumbnailLoader,
};
use crate::sys::tray::{create_app_icon, TrayCommand, TrayIcon, UpdateTrayState, WM_TRAY_CALLBACK};
use crate::sys::updater::{self, InstallableUpdate, StagedUpdate, UpdateStatus};
use crate::ui::library::{
    compute_layout, fitted_ui_scale, is_header_drag_zone, LibraryView, StarterSource, Tab, UiEvent,
};

const WM_APP_BROWSE_DONE: u32 = WM_APP + 1;
const WM_APP_UPDATE_DONE: u32 = WM_APP + 2;
const FIRST_UPDATE_CHECK: Duration = Duration::from_secs(5);
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;

const HOTKEY_ID_TOGGLE_PAUSE: i32 = 1;
const HOTKEY_ID_NEXT_WALLPAPER: i32 = 2;
// Ctrl+Shift+Alt avoids colliding with AltGr layouts and ChalzDock's Ctrl+Alt+P picker.
const HOTKEY_MODIFIERS: HOT_KEY_MODIFIERS =
    HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_ALT.0 | MOD_NOREPEAT.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeyAction {
    TogglePause,
    NextWallpaper,
}

fn hotkey_action_from_id(id: i32) -> Option<HotkeyAction> {
    match id {
        HOTKEY_ID_TOGGLE_PAUSE => Some(HotkeyAction::TogglePause),
        HOTKEY_ID_NEXT_WALLPAPER => Some(HotkeyAction::NextWallpaper),
        _ => None,
    }
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

struct BrowseResult {
    generation: u64,
    path: Option<PathBuf>,
}

enum UpdateResult {
    Checked {
        quiet: bool,
        result: Result<Option<InstallableUpdate>, String>,
    },
    Staged {
        version: String,
        result: Result<StagedUpdate, String>,
    },
}

#[derive(Debug)]
enum AppEvent {
    OpenLibrary,
    ShowTrayMenu,
    GlobalHotkey(HotkeyAction),
    SessionLock(bool),
    DisplayChange,
    BrowseDone,
    UpdateDone,
    UiMouseMove(f32, f32),
    UiMouseDown(f32, f32),
    UiMouseUp(f32, f32),
    UiCaptureChanged,
    UiWheel(i16),
    UiEscape,
    UiCloseRequested,
    UiSwitchTab(Tab),
    DropFiles(Vec<PathBuf>),
    DpiChanged {
        scale: f32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    },
}

struct WndBridge {
    show_library_msg: u32,
    ui_scale_bits: AtomicU32,
    tab: AtomicU8,
    multi_monitor: AtomicBool,
    starter_menu_open: AtomicBool,
    queue: Mutex<VecDeque<AppEvent>>,
}

impl WndBridge {
    fn new(show_library_msg: u32, multi_monitor: bool) -> Arc<Self> {
        Arc::new(Self {
            show_library_msg,
            ui_scale_bits: AtomicU32::new(1.0_f32.to_bits()),
            tab: AtomicU8::new(0),
            multi_monitor: AtomicBool::new(multi_monitor),
            starter_menu_open: AtomicBool::new(false),
            queue: Mutex::new(VecDeque::new()),
        })
    }

    fn set_starter_menu_open(&self, open: bool) {
        self.starter_menu_open.store(open, Ordering::Relaxed);
    }

    fn starter_menu_open(&self) -> bool {
        self.starter_menu_open.load(Ordering::Relaxed)
    }

    fn push(&self, ev: AppEvent) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(ev);
        }
    }

    fn drain(&self) -> Vec<AppEvent> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        q.drain(..).collect()
    }

    fn ui_scale(&self) -> f32 {
        f32::from_bits(self.ui_scale_bits.load(Ordering::Relaxed)).max(0.25)
    }

    fn set_ui_scale(&self, scale: f32) {
        self.ui_scale_bits
            .store(scale.max(0.25).to_bits(), Ordering::Relaxed);
    }

    fn set_tab(&self, tab: Tab) {
        let v = match tab {
            Tab::Library => 0,
            Tab::Display => 1,
            Tab::Performance => 2,
            Tab::General => 3,
        };
        self.tab.store(v, Ordering::Relaxed);
    }

    fn get_tab(&self) -> Tab {
        match self.tab.load(Ordering::Relaxed) {
            1 => Tab::Display,
            2 => Tab::Performance,
            3 => Tab::General,
            _ => Tab::Library,
        }
    }
}

struct LibraryUi {
    hwnd: HWND,
    view: LibraryView,
    dpi_scale: f32,
    icon_big: Option<HICON>,
    icon_small: Option<HICON>,
}

impl Drop for LibraryUi {
    fn drop(&mut self) {
        unsafe {
            if let Some(h) = self.icon_big.take() {
                let _ = DestroyIcon(h);
            }
            if let Some(h) = self.icon_small.take() {
                let _ = DestroyIcon(h);
            }
        }
    }
}

struct AppState {
    tray_hwnd: HWND,
    bridge: Arc<WndBridge>,
    cfg: AppConfig,
    monitors: Vec<MonitorInfo>,
    host: DesktopHost,
    player: VideoPlayer,
    thumbs: ThumbnailLoader,
    tray: TrayIcon,
    gfx: Option<GfxContext>,
    ui: Option<LibraryUi>,
    session_locked: bool,
    auto_pause_reason: Option<PauseReason>,
    dirty: bool,
    last_thumb_version: u64,
    last_ram_sample: Instant,
    browse_gen: u64,
    browse_in_progress: bool,
    browse_owner_raw: Option<isize>,
    browse_tx: mpsc::Sender<BrowseResult>,
    browse_rx: Receiver<BrowseResult>,
    update_tx: mpsc::Sender<UpdateResult>,
    update_rx: Receiver<UpdateResult>,
    update_status: UpdateStatus,
    available_update: Option<InstallableUpdate>,
    next_auto_check: Instant,
    playlist_timer: PlaylistTimer,
    error_recovery: PlaylistErrorRecovery,
    last_applied_active_id: Option<String>,
    last_playlist_interval_mins: u32,
    last_library_len: usize,
    hotkey_state: HotkeyState,
    ui_recovery_attempted: bool,
    quit_requested: bool,
}

impl AppState {
    fn update_busy(&self) -> bool {
        matches!(
            self.update_status,
            UpdateStatus::Checking | UpdateStatus::Downloading(_) | UpdateStatus::Installing(_)
        )
    }

    fn spawn_update_task(
        &self,
        task: impl FnOnce() -> UpdateResult + Send + 'static,
    ) -> Result<(), String> {
        let tx = self.update_tx.clone();
        let hwnd = self.tray_hwnd.0 as isize;
        std::thread::Builder::new()
            .name("ChalzWall updater".into())
            .spawn(move || {
                if tx.send(task()).is_ok() {
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd as *mut _),
                            WM_APP_UPDATE_DONE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            })
            .map(|_| ())
            .map_err(|err| format!("Start update worker: {err}"))
    }

    fn set_update_status(&mut self, status: UpdateStatus, notify: bool) {
        self.update_status = status;
        self.dirty = true;
        self.update_tray_tooltip();
        if notify {
            match &self.update_status {
                UpdateStatus::UpToDate => self.tray.notify_update("ChalzWall is up to date."),
                UpdateStatus::Available(info) => self.tray.notify_update(&format!(
                    "ChalzWall v{} is available from the tray menu.",
                    info.version
                )),
                UpdateStatus::Error(err) => self.tray.notify_update(err),
                _ => {}
            }
        }
    }

    fn check_for_updates(&mut self, quiet: bool) {
        if self.update_busy() {
            return;
        }
        self.next_auto_check = Instant::now() + UPDATE_CHECK_INTERVAL;
        match self.spawn_update_task(move || UpdateResult::Checked {
            quiet,
            result: updater::check_latest_release(),
        }) {
            Ok(()) => self.set_update_status(UpdateStatus::Checking, false),
            Err(err) => self.set_update_status(UpdateStatus::Error(err), !quiet),
        }
    }

    fn install_update(&mut self) {
        if self.update_busy() {
            return;
        }
        let Some(info) = self.available_update.clone() else {
            return;
        };
        let version = info.release().version.clone();
        let staged_version = version.clone();
        match self.spawn_update_task(move || UpdateResult::Staged {
            result: updater::download_and_stage_update(&info),
            version: staged_version,
        }) {
            Ok(()) => self.set_update_status(UpdateStatus::Downloading(version), false),
            Err(err) => self.set_update_status(UpdateStatus::Error(err), true),
        }
    }

    fn handle_update_done(&mut self) {
        while let Ok(result) = self.update_rx.try_recv() {
            match result {
                UpdateResult::Checked { quiet, result } => {
                    self.available_update = None;
                    let status = match result {
                        Ok(Some(update)) => {
                            let status = UpdateStatus::Available(update.release().clone());
                            self.available_update = Some(update);
                            status
                        }
                        Ok(None) => UpdateStatus::UpToDate,
                        Err(err) => UpdateStatus::Error(err),
                    };
                    self.set_update_status(status, !quiet);
                }
                UpdateResult::Staged { version, result } => {
                    let result = result.and_then(|staged| {
                        self.set_update_status(UpdateStatus::Installing(version), false);
                        updater::launch_apply_helper(&staged)
                    });
                    match result {
                        Ok(()) => self.quit_requested = true,
                        Err(err) => self.set_update_status(UpdateStatus::Error(err), true),
                    }
                }
            }
        }
    }

    fn open_or_focus_ui(&mut self) {
        if let Some(ui) = &self.ui {
            unsafe {
                let _ = ShowWindow(ui.hwnd, SW_SHOW);
                let _ = SetForegroundWindow(ui.hwnd);
            }
            self.dirty = true;
            return;
        }

        if self.gfx.is_none() {
            let Ok(gfx) = GfxContext::new() else {
                return;
            };
            self.gfx = Some(gfx);
        }
        let (ui_scale, x, y, phys_w, phys_h) = compute_ui_scale_and_pos();
        self.bridge.set_ui_scale(ui_scale);
        let bridge_ptr = Arc::as_ptr(&self.bridge);
        let Ok(hwnd) = create_library_window(self.tray_hwnd, bridge_ptr, x, y, phys_w, phys_h)
        else {
            self.gfx = None;
            return;
        };
        let startup = is_startup_enabled();
        let ram_mb = current_private_memory_mb();

        let Some(gfx) = self.gfx.as_ref() else {
            return;
        };
        match LibraryView::new(gfx, hwnd, ui_scale, startup, ram_mb) {
            Ok(view) => {
                self.bridge.set_tab(view.tab());
                self.bridge.set_starter_menu_open(view.starter_menu_open());
                apply_dwm_acrylic(hwnd, false);
                let icon_big = create_app_icon(64).ok();
                let icon_small = create_app_icon(32).ok();
                unsafe {
                    if let Some(h) = icon_big {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            WPARAM(ICON_BIG as usize),
                            LPARAM(h.0 as isize),
                        );
                    }
                    if let Some(h) = icon_small {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            WPARAM(ICON_SMALL as usize),
                            LPARAM(h.0 as isize),
                        );
                    }
                    DragAcceptFiles(hwnd, true);
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
                self.ui = Some(LibraryUi {
                    hwnd,
                    view,
                    dpi_scale: ui_scale,
                    icon_big,
                    icon_small,
                });
                self.dirty = true;
            }
            Err(_) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                self.gfx = None;
            }
        }
    }

    fn close_ui(&mut self) {
        let had_ui = self.ui.is_some();
        self.bridge.set_starter_menu_open(false);
        if let Some(mut ui) = self.ui.take() {
            self.browse_gen = self.browse_gen.wrapping_add(1);
            self.browse_owner_raw = None;
            unsafe {
                SetWindowLongPtrW(ui.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(ui.hwnd);
                if let Some(h) = ui.icon_big.take() {
                    let _ = DestroyIcon(h);
                }
                if let Some(h) = ui.icon_small.take() {
                    let _ = DestroyIcon(h);
                }
            }
            drop(ui);
        }
        self.ui = None;
        if let Some(gfx) = &self.gfx {
            unsafe {
                let _ = gfx.dcomp_device.Commit();
            }
            gfx.trim();
        }
        self.gfx = None;
        if had_ui {
            self.thumbs.clear_cache();
        }
    }

    fn start_browse_video(&mut self) {
        if self.browse_in_progress {
            return;
        }
        self.browse_in_progress = true;
        self.browse_gen = self.browse_gen.wrapping_add(1);
        let generation = self.browse_gen;
        let tx = self.browse_tx.clone();
        let notify_hwnd = self.tray_hwnd.0 as isize;
        let owner_raw = self
            .ui
            .as_ref()
            .map(|u| u.hwnd.0 as isize)
            .unwrap_or(notify_hwnd);
        self.browse_owner_raw = Some(owner_raw);

        if let Some(ui) = &self.ui {
            let hwnd = ui.hwnd;
            unsafe {
                let _ = EnableWindow(hwnd, false);
            }
        }

        std::thread::spawn(move || {
            let path = browse_for_video(HWND(owner_raw as *mut _));
            let _ = tx.send(BrowseResult { generation, path });
            unsafe {
                let _ = PostMessageW(
                    HWND(notify_hwnd as *mut _),
                    WM_APP_BROWSE_DONE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
    }

    fn handle_browse_done(&mut self) {
        while let Ok(res) = self.browse_rx.try_recv() {
            self.browse_in_progress = false;
            if res.generation != self.browse_gen {
                continue;
            }
            if let Some(ui) = &self.ui {
                if Some(ui.hwnd.0 as isize) == self.browse_owner_raw {
                    let hwnd = ui.hwnd;
                    unsafe {
                        let _ = EnableWindow(hwnd, true);
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
            }
            self.browse_owner_raw = None;
            if let Some(path) = res.path {
                self.add_video_path(path, true);
            }
        }
    }

    fn add_video_path(&mut self, path: PathBuf, activate: bool) {
        if !is_supported_video_path(&path) {
            return;
        }
        let Some(id) = self.cfg.add_video(&path) else {
            return;
        };
        self.last_library_len = self.cfg.library.len();
        self.error_recovery.clear();
        if activate || self.cfg.active_id.is_none() {
            self.cfg.active_id = Some(id);
            self.apply_active_wallpaper(true);
        }
        self.cfg.save();
        self.dirty = true;
    }

    fn apply_active_wallpaper(&mut self, force_reset_timer: bool) {
        let active_changed = self.cfg.active_id != self.last_applied_active_id;
        self.last_applied_active_id = self.cfg.active_id.clone();
        let active_path = self.cfg.active_item().map(|w| w.path.clone());

        match active_path {
            Some(path) => {
                let (_, _, w, h) = target_rect_for(&self.monitors, self.cfg.monitor_target);
                let _ = self.player.load(
                    std::path::Path::new(&path),
                    w.max(1) as u32,
                    h.max(1) as u32,
                    self.cfg.fit_mode,
                    self.cfg.volume,
                    self.cfg.muted,
                    self.cfg.playback_speed,
                    self.cfg.dimmer,
                );
                if self.cfg.paused_manual || self.auto_pause_reason.is_some() || self.session_locked
                {
                    self.player.pause();
                } else {
                    self.player.play();
                }
            }
            None => {
                self.player.stop();
            }
        }
        let actively_playing = self.current_playback_state() == PlaybackState::Playing;
        if force_reset_timer || active_changed {
            self.playlist_timer.reset(Instant::now(), actively_playing);
        } else {
            self.playlist_timer
                .sync_playing(Instant::now(), actively_playing);
        }
    }

    fn sync_playlist_timer(&mut self) {
        let actively_playing = self.current_playback_state() == PlaybackState::Playing;
        self.playlist_timer
            .sync_playing(Instant::now(), actively_playing);
    }

    fn advance_next_wallpaper(&mut self, manual: bool) {
        if manual {
            self.error_recovery.clear();
        }
        if let Some(next_id) = self
            .cfg
            .next_wallpaper_id_excluding(self.error_recovery.failed_ids())
        {
            self.cfg.active_id = Some(next_id);
            self.apply_active_wallpaper(true);
            self.cfg.save();
            self.update_tray_tooltip();
            self.dirty = true;
        } else if !manual && self.player.last_error().is_some() {
            // Every eligible item has failed (or none remain): halt retries with zero spin.
            self.error_recovery.mark_exhausted();
        } else {
            let actively_playing = self.current_playback_state() == PlaybackState::Playing;
            self.playlist_timer.reset(Instant::now(), actively_playing);
        }
    }

    fn unregister_hotkeys(&mut self) {
        unsafe {
            if self.hotkey_state.pause_registered {
                let _ = UnregisterHotKey(self.tray_hwnd, HOTKEY_ID_TOGGLE_PAUSE);
            }
            if self.hotkey_state.next_registered {
                let _ = UnregisterHotKey(self.tray_hwnd, HOTKEY_ID_NEXT_WALLPAPER);
            }
        }
        self.hotkey_state.pause_registered = false;
        self.hotkey_state.next_registered = false;
    }

    fn sync_hotkeys(&mut self) {
        self.unregister_hotkeys();
        self.hotkey_state.enabled = self.cfg.global_hotkeys;
        if !self.cfg.global_hotkeys {
            return;
        }
        unsafe {
            self.hotkey_state.pause_registered = RegisterHotKey(
                self.tray_hwnd,
                HOTKEY_ID_TOGGLE_PAUSE,
                HOTKEY_MODIFIERS,
                u32::from(b'P'),
            )
            .is_ok();
            self.hotkey_state.next_registered = RegisterHotKey(
                self.tray_hwnd,
                HOTKEY_ID_NEXT_WALLPAPER,
                HOTKEY_MODIFIERS,
                u32::from(b'N'),
            )
            .is_ok();
        }
    }

    fn open_starter_source(&self, source: StarterSource) {
        let wide: Vec<u16> = source
            .url()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let owner = self.ui.as_ref().map(|u| u.hwnd).unwrap_or(self.tray_hwnd);
        unsafe {
            let _ = ShellExecuteW(
                owner,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            );
        }
    }

    fn toggle_manual_pause(&mut self) {
        self.cfg.paused_manual = !self.cfg.paused_manual;
        self.sync_playback_pause();
        self.cfg.save();
        self.update_tray_tooltip();
        self.dirty = true;
    }

    fn handle_tray_command(&mut self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::OpenLibrary => {
                self.ui_recovery_attempted = false;
                self.open_or_focus_ui();
            }
            TrayCommand::AddVideo => {
                self.ui_recovery_attempted = false;
                self.open_or_focus_ui();
                self.start_browse_video();
            }
            TrayCommand::NextWallpaper => self.advance_next_wallpaper(true),
            TrayCommand::TogglePause => self.toggle_manual_pause(),
            TrayCommand::ToggleMute => {
                self.cfg.muted = !self.cfg.muted;
                self.player.set_volume(self.cfg.volume, self.cfg.muted);
                self.cfg.save();
                self.dirty = true;
            }
            TrayCommand::ToggleStartup => {
                let next = !is_startup_enabled();
                let _ = set_startup_enabled(next);
                if let Some(ui) = &mut self.ui {
                    ui.view.input.startup_enabled = next;
                }
                self.dirty = true;
            }
            TrayCommand::CheckUpdates => self.check_for_updates(false),
            TrayCommand::InstallUpdate => self.install_update(),
            TrayCommand::Quit => {
                self.quit_requested = true;
                unsafe {
                    PostQuitMessage(0);
                }
            }
        }
    }

    fn sync_playback_pause(&mut self) {
        if self.cfg.paused_manual || self.session_locked || self.auto_pause_reason.is_some() {
            self.player.pause();
        } else if self.cfg.active_id.is_some() {
            self.player.play();
        }
        self.sync_playlist_timer();
    }

    fn handle_ui_event(&mut self, ev: UiEvent) {
        match ev {
            UiEvent::CloseRequested => self.close_ui(),
            UiEvent::AddVideoRequested => self.start_browse_video(),
            UiEvent::ConfigChanged => {
                self.apply_monitor_rect();
                let active_changed = self.cfg.active_id != self.last_applied_active_id;
                let library_changed = self.cfg.library.len() != self.last_library_len;
                self.last_library_len = self.cfg.library.len();
                if active_changed || library_changed {
                    self.error_recovery.clear();
                }
                let retry_errored_active =
                    self.cfg.active_id.is_some() && self.player.last_error().is_some();
                let unload_cleared = self.cfg.active_id.is_none() && self.player.is_loaded();
                if active_changed || retry_errored_active || unload_cleared {
                    self.apply_active_wallpaper(true);
                }
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::NextWallpaperRequested => self.advance_next_wallpaper(true),
            UiEvent::PlaylistSettingsChanged => {
                if self.cfg.playlist_interval_mins != self.last_playlist_interval_mins {
                    self.last_playlist_interval_mins = self.cfg.playlist_interval_mins;
                    self.error_recovery.clear();
                    let actively_playing = self.current_playback_state() == PlaybackState::Playing;
                    self.playlist_timer.reset(Instant::now(), actively_playing);
                }
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::TogglePauseRequested => self.toggle_manual_pause(),
            UiEvent::ToggleMuteRequested => {
                self.cfg.muted = !self.cfg.muted;
                self.player.set_volume(self.cfg.volume, self.cfg.muted);
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::VolumeChanged(v) => {
                self.player.set_volume(v, self.cfg.muted);
                self.dirty = true;
            }
            UiEvent::VolumeCommitted => {
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::PlaybackSpeedChanged(rate) => {
                self.player.set_playback_speed(rate);
                self.dirty = true;
            }
            UiEvent::PlaybackSpeedCommitted => {
                self.player.set_playback_speed(self.cfg.playback_speed);
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::DimmerChanged(dimmer) => {
                self.player.set_dimmer(dimmer);
                self.dirty = true;
            }
            UiEvent::DimmerCommitted => {
                self.player.set_dimmer(self.cfg.dimmer);
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::StartupToggled(enabled) => {
                let _ = set_startup_enabled(enabled);
                self.dirty = true;
            }
            UiEvent::GlobalHotkeysToggled(enabled) => {
                self.cfg.global_hotkeys = enabled;
                self.sync_hotkeys();
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::OpenStarterSource(source) => self.open_starter_source(source),
            UiEvent::CheckForUpdates => self.check_for_updates(false),
            UiEvent::InstallUpdate => self.install_update(),
            UiEvent::ToggleAutoCheckUpdates(enabled) => {
                self.cfg.auto_check_updates = enabled;
                self.next_auto_check = Instant::now() + FIRST_UPDATE_CHECK;
                self.cfg.save();
                self.dirty = true;
            }
            UiEvent::OpenConfigFolder => {
                if let Some(dir) = AppConfig::config_path().parent() {
                    let _ = std::fs::create_dir_all(dir);
                    let wide: Vec<u16> = dir
                        .as_os_str()
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    let owner = self.ui.as_ref().map(|u| u.hwnd).unwrap_or(self.tray_hwnd);
                    unsafe {
                        let _ = ShellExecuteW(
                            owner,
                            w!("open"),
                            PCWSTR(wide.as_ptr()),
                            None,
                            None,
                            SW_SHOWNORMAL,
                        );
                    }
                }
            }
            UiEvent::QuitRequested => {
                self.close_ui();
                self.quit_requested = true;
                unsafe {
                    PostQuitMessage(0);
                }
            }
        }
    }

    fn handle_app_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::OpenLibrary => {
                self.ui_recovery_attempted = false;
                self.open_or_focus_ui();
            }
            AppEvent::ShowTrayMenu => {
                let paused = self.cfg.paused_manual || self.auto_pause_reason.is_some();
                let muted = self.cfg.muted;
                let startup = is_startup_enabled();
                let can_next = self.cfg.library.len() >= 2;
                let update = match self.update_status {
                    UpdateStatus::Checking => UpdateTrayState::Busy(w!("Checking for Updates...")),
                    UpdateStatus::Downloading(_) | UpdateStatus::Installing(_) => {
                        UpdateTrayState::Busy(w!("Updating ChalzWall..."))
                    }
                    _ => self
                        .available_update
                        .as_ref()
                        .map_or(UpdateTrayState::Idle, |update| {
                            UpdateTrayState::Available(&update.release().version)
                        }),
                };
                if let Some(cmd) =
                    self.tray
                        .show_context_menu(paused, muted, startup, can_next, update)
                {
                    self.handle_tray_command(cmd);
                }
            }
            AppEvent::GlobalHotkey(action) => match action {
                HotkeyAction::TogglePause => {
                    if !self.cfg.library.is_empty() {
                        self.toggle_manual_pause();
                    }
                }
                HotkeyAction::NextWallpaper => {
                    if self.cfg.library.len() >= 2 {
                        self.advance_next_wallpaper(true);
                    }
                }
            },
            AppEvent::SessionLock(locked) => {
                self.session_locked = locked;
                self.sync_playback_pause();
                self.update_tray_tooltip();
                self.dirty = true;
            }
            AppEvent::DisplayChange => self.on_display_change(),
            AppEvent::BrowseDone => self.handle_browse_done(),
            AppEvent::UpdateDone => self.handle_update_done(),
            AppEvent::UiMouseMove(px, py) => {
                if let Some(ui) = &mut self.ui {
                    let ev = ui.view.on_mouse_move(px, py, &mut self.cfg, &self.monitors);
                    self.dirty = true;
                    if let Some(ev) = ev {
                        self.handle_ui_event(ev);
                    }
                }
            }
            AppEvent::UiMouseDown(px, py) => {
                if let Some(ui) = &mut self.ui {
                    let ev = ui.view.on_mouse_down(px, py, &mut self.cfg, &self.monitors);
                    self.bridge
                        .set_starter_menu_open(ui.view.starter_menu_open());
                    self.dirty = true;
                    if let Some(ev) = ev {
                        self.handle_ui_event(ev);
                    }
                }
            }
            AppEvent::UiMouseUp(px, py) => {
                if let Some(ui) = &mut self.ui {
                    let ev = ui.view.on_mouse_up(px, py, &mut self.cfg, &self.monitors);
                    self.bridge.set_tab(ui.view.tab());
                    self.bridge
                        .set_starter_menu_open(ui.view.starter_menu_open());
                    self.dirty = true;
                    if let Some(ev) = ev {
                        self.handle_ui_event(ev);
                    }
                }
            }
            AppEvent::UiCaptureChanged => {
                if let Some(ui) = &mut self.ui {
                    let ev = ui.view.cancel_capture();
                    self.dirty = true;
                    if let Some(ev) = ev {
                        self.handle_ui_event(ev);
                    }
                }
            }
            AppEvent::UiWheel(delta) => {
                if let Some(ui) = &mut self.ui {
                    ui.view.on_wheel(delta, self.cfg.library.len());
                    self.dirty = true;
                }
            }
            AppEvent::UiEscape => {
                if let Some(ui) = &mut self.ui {
                    if ui.view.dismiss_popover() {
                        self.bridge.set_starter_menu_open(false);
                        self.dirty = true;
                        return;
                    }
                }
                self.close_ui();
            }
            AppEvent::UiCloseRequested => self.close_ui(),
            AppEvent::UiSwitchTab(tab) => {
                if let Some(ui) = &mut self.ui {
                    let ev = ui.view.switch_tab(tab, &self.cfg.library);
                    self.bridge.set_tab(tab);
                    self.bridge
                        .set_starter_menu_open(ui.view.starter_menu_open());
                    self.dirty = true;
                    if let Some(ev) = ev {
                        self.handle_ui_event(ev);
                    }
                }
            }
            AppEvent::DropFiles(paths) => {
                let mut activated = false;
                for p in paths {
                    if is_supported_video_path(&p) {
                        self.add_video_path(p, !activated);
                        activated = true;
                    }
                }
            }
            AppEvent::DpiChanged { scale, x, y, w, h } => {
                if let (Some(ui), Some(gfx)) = (&mut self.ui, &self.gfx) {
                    if ui
                        .view
                        .resize_scale(gfx, w.max(2) as u32, h.max(2) as u32, scale)
                        .is_ok()
                    {
                        ui.dpi_scale = scale;
                        self.bridge.set_ui_scale(scale);
                        let hwnd = ui.hwnd;
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                None,
                                x,
                                y,
                                w,
                                h,
                                SWP_NOZORDER | SWP_NOACTIVATE,
                            );
                        }
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn apply_monitor_rect(&mut self) {
        let rect = target_rect_for(&self.monitors, self.cfg.monitor_target);
        self.host.set_bounds(rect);
        self.player.set_bounds_and_fit(
            rect.2.max(1) as u32,
            rect.3.max(1) as u32,
            self.cfg.fit_mode,
        );
    }

    fn on_display_change(&mut self) {
        self.monitors = enumerate_monitors();
        self.bridge
            .multi_monitor
            .store(self.monitors.len() > 1, Ordering::Relaxed);
        self.apply_monitor_rect();
        self.dirty = true;
    }

    fn current_playback_state(&self) -> PlaybackState {
        if self.player.last_error().is_some() {
            return PlaybackState::Error;
        }
        if self.session_locked {
            return PlaybackState::PausedAuto(PauseReason::SessionLocked);
        }
        if let Some(reason) = self.auto_pause_reason {
            return PlaybackState::PausedAuto(reason);
        }
        if self.cfg.paused_manual {
            return PlaybackState::PausedManual;
        }
        if self.player.is_loaded() {
            PlaybackState::Playing
        } else {
            PlaybackState::Stopped
        }
    }

    fn update_tray_tooltip(&self) {
        match &self.update_status {
            UpdateStatus::Downloading(version) => {
                self.tray.set_tooltip(&format!("ChalzWall — Downloading v{version}"));
                return;
            }
            UpdateStatus::Installing(version) => {
                self.tray.set_tooltip(&format!("ChalzWall — Installing v{version}"));
                return;
            }
            _ => {}
        }
        let tip = match self.current_playback_state() {
            PlaybackState::Playing => "ChalzWall — Playing",
            PlaybackState::PausedAuto(PauseReason::Maximized) => {
                "ChalzWall — Auto-Paused (Maximized)"
            }
            PlaybackState::PausedAuto(PauseReason::Fullscreen) => {
                "ChalzWall — Auto-Paused (Fullscreen)"
            }
            PlaybackState::PausedAuto(PauseReason::Battery) => "ChalzWall — Auto-Paused (Battery)",
            PlaybackState::PausedAuto(PauseReason::SessionLocked) => "ChalzWall — Paused (Locked)",
            PlaybackState::PausedManual => "ChalzWall — Paused",
            PlaybackState::Stopped => "ChalzWall — Stopped",
            PlaybackState::Error => "ChalzWall — Error",
        };
        self.tray.set_tooltip(tip);
    }
}

fn main() {
    if let Some(code) = updater::apply_update_exit_code() {
        std::process::exit(code);
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _com = ComGuard(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() });

    let show_library_msg = unsafe { RegisterWindowMessageW(w!("ChalzWall_ShowLibrary")) };
    let update_guard = updater::lock_startup_against_update();
    let mutex = unsafe { CreateMutexW(None, false, w!("Global\\ChalzWall_SingleInstance")) };
    if let Ok(handle) = &mutex {
        if unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = PostMessageW(HWND_BROADCAST, show_library_msg, WPARAM(0), LPARAM(0));
                let _ = CloseHandle(*handle);
            }
            return;
        }
    }
    drop(update_guard);
    std::thread::spawn(updater::cleanup_stale_staging);

    let cfg = AppConfig::load();
    let monitors = enumerate_monitors();
    let target_rect = target_rect_for(&monitors, cfg.monitor_target);

    let Ok(host) = DesktopHost::create(target_rect) else {
        if let Ok(h) = mutex {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        return;
    };

    let Ok(player) = VideoPlayer::new(host.hwnd) else {
        drop(host);
        if let Ok(h) = mutex {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        return;
    };

    let bridge = WndBridge::new(show_library_msg, monitors.len() > 1);
    let Ok(tray_hwnd) = create_tray_host_window(Arc::as_ptr(&bridge)) else {
        drop(player);
        drop(host);
        if let Ok(h) = mutex {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        return;
    };

    let Ok(tray) = TrayIcon::new(tray_hwnd) else {
        unsafe {
            SetWindowLongPtrW(tray_hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(tray_hwnd);
        }
        drop(player);
        drop(host);
        if let Ok(h) = mutex {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
        return;
    };

    unsafe {
        let _ = WTSRegisterSessionNotification(tray_hwnd, NOTIFY_FOR_THIS_SESSION);
    }

    let (browse_tx, browse_rx) = mpsc::channel();
    let (update_tx, update_rx) = mpsc::channel();
    let first_run_empty = cfg.library.is_empty();
    let initial_interval = cfg.playlist_interval_mins;
    let initial_library_len = cfg.library.len();

    let mut state = AppState {
        tray_hwnd,
        bridge: Arc::clone(&bridge),
        cfg,
        monitors,
        host,
        player,
        thumbs: ThumbnailLoader::new(),
        tray,
        gfx: None,
        ui: None,
        session_locked: false,
        auto_pause_reason: None,
        dirty: false,
        last_thumb_version: 0,
        last_ram_sample: Instant::now(),
        browse_gen: 0,
        browse_in_progress: false,
        browse_owner_raw: None,
        browse_tx,
        browse_rx,
        update_tx,
        update_rx,
        update_status: UpdateStatus::Idle,
        available_update: None,
        next_auto_check: Instant::now() + FIRST_UPDATE_CHECK,
        playlist_timer: PlaylistTimer::new(),
        error_recovery: PlaylistErrorRecovery::new(),
        last_applied_active_id: None,
        last_playlist_interval_mins: initial_interval,
        last_library_len: initial_library_len,
        hotkey_state: HotkeyState::default(),
        ui_recovery_attempted: false,
        quit_requested: false,
    };

    state.sync_hotkeys();
    state.apply_active_wallpaper(true);
    state.update_tray_tooltip();
    updater::signal_update_ready();
    if first_run_empty {
        state.open_or_focus_ui();
    }

    let mut last_auto_pause_check = Instant::now();
    let mut msg = MSG::default();

    loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    state.quit_requested = true;
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if state.quit_requested {
            break;
        }

        for ev in bridge.drain() {
            state.handle_app_event(ev);
            if state.quit_requested {
                break;
            }
        }
        if state.quit_requested {
            break;
        }

        if state.cfg.auto_check_updates && Instant::now() >= state.next_auto_check {
            state.check_for_updates(true);
        }

        if state.player.tick_media() {
            state.sync_playlist_timer();
            state.update_tray_tooltip();
            state.dirty = true;
        }

        if last_auto_pause_check.elapsed() >= Duration::from_millis(400) {
            last_auto_pause_check = Instant::now();
            let ui_hwnd = state.ui.as_ref().map(|u| u.hwnd);
            let new_reason = check_auto_pause(
                &state.cfg,
                &state.monitors,
                state.host.hwnd,
                ui_hwnd,
                state.session_locked,
            );
            if new_reason != state.auto_pause_reason {
                state.auto_pause_reason = new_reason;
                state.sync_playback_pause();
                state.update_tray_tooltip();
                state.dirty = true;
            }
        }

        let now = Instant::now();
        state.sync_playlist_timer();
        if state.current_playback_state() == PlaybackState::Playing
            && state
                .playlist_timer
                .is_due(now, state.cfg.playlist_interval_mins)
        {
            state.advance_next_wallpaper(false);
        }

        // Bounded error recovery: when playlist rotation is active and not manually/auto paused,
        // skip unplayable or missing items instead of stalling rotation permanently.
        let can_rotate_on_error = state.cfg.playlist_interval_mins > 0
            && !state.cfg.paused_manual
            && !state.session_locked
            && state.auto_pause_reason.is_none();
        let has_error = state.player.last_error().is_some()
            || (state.cfg.active_item().is_none() && !state.cfg.library.is_empty());
        state.error_recovery.sync_error_state(
            now,
            state.cfg.active_id.as_deref(),
            has_error,
            can_rotate_on_error,
        );
        if state.error_recovery.take_due_retry(now) {
            state.advance_next_wallpaper(false);
        }

        let thumb_ver = state.thumbs.version();
        if thumb_ver != state.last_thumb_version {
            state.last_thumb_version = thumb_ver;
            state.dirty = true;
        }

        let playback = state.current_playback_state();
        let mut render_failed_tab = None;
        if let (Some(ui), Some(gfx)) = (&mut state.ui, &state.gfx) {
            if state.last_ram_sample.elapsed() >= Duration::from_millis(1500) {
                state.last_ram_sample = Instant::now();
                ui.view.ram_mb = current_private_memory_mb();
                state.dirty = true;
            }
            if ui.view.refresh_missing_files_if_due(&state.cfg.library) {
                state.dirty = true;
            }
            if ui.view.tick_scroll(state.cfg.library.len()) {
                state.dirty = true;
            }
            if state.dirty {
                match ui.view.render(
                    gfx,
                    &state.cfg,
                    &state.monitors,
                    playback,
                    &state.thumbs,
                    &state.update_status,
                    state.hotkey_state,
                ) {
                    Ok(()) => {
                        state.dirty = false;
                        state.ui_recovery_attempted = false;
                    }
                    Err(_) => {
                        render_failed_tab = Some(ui.view.tab());
                    }
                }
            }
        } else {
            state.dirty = false;
        }
        if let Some(prev_tab) = render_failed_tab {
            state.close_ui();
            if !state.ui_recovery_attempted {
                state.ui_recovery_attempted = true;
                state.open_or_focus_ui();
                if let Some(ui) = &mut state.ui {
                    let _ = ui.view.switch_tab(prev_tab, &state.cfg.library);
                    state.bridge.set_tab(prev_tab);
                    state
                        .bridge
                        .set_starter_menu_open(ui.view.starter_menu_open());
                    state.dirty = true;
                }
            } else {
                state.dirty = false;
            }
        }

        let wait_ms = if state.ui.as_ref().is_some_and(|u| u.view.is_animating()) {
            16
        } else {
            400
        };
        unsafe {
            let _ = MsgWaitForMultipleObjects(None, false, wait_ms, QS_ALLINPUT);
        }
    }

    // Clean shutdown: unregister hotkeys & drop TrayIcon (NIM_DELETE) before DestroyWindow(tray_hwnd)
    state.unregister_hotkeys();
    state.close_ui();
    state.player.stop();
    unsafe {
        let _ = WTSUnRegisterSessionNotification(tray_hwnd);
        SetWindowLongPtrW(tray_hwnd, GWLP_USERDATA, 0);
    }
    drop(state);
    drop(bridge);
    unsafe {
        let _ = DestroyWindow(tray_hwnd);
    }

    if let Ok(handle) = mutex {
        unsafe {
            let _ = CloseHandle(handle);
        }
    }
}

fn compute_ui_scale_and_pos() -> (f32, i32, i32, i32, i32) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (work_x, work_y, work_w, work_h) = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let r = mi.rcWork;
            (
                r.left,
                r.top,
                (r.right - r.left).max(320),
                (r.bottom - r.top).max(240),
            )
        } else {
            (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN).max(320),
                GetSystemMetrics(SM_CYSCREEN).max(240),
            )
        };
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let dpi_scale =
            if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() {
                (dpi_x.max(96) as f32) / 96.0
            } else {
                1.0
            };
        let (ui_scale, phys_w, phys_h) = fitted_ui_scale(dpi_scale, work_w, work_h);
        let x = work_x + ((work_w - phys_w) / 2).max(0);
        let y = work_y + ((work_h - phys_h) / 2).max(0);
        (ui_scale, x, y, phys_w, phys_h)
    }
}

fn create_tray_host_window(bridge_ptr: *const WndBridge) -> windows::core::Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("ChalzWall_TrayHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);
        CreateWindowExW(
            Default::default(),
            class_name,
            w!("ChalzWall Tray Host"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinstance,
            Some(bridge_ptr.cast()),
        )
    }
}

fn create_library_window(
    owner: HWND,
    bridge_ptr: *const WndBridge,
    x: i32,
    y: i32,
    phys_w: i32,
    phys_h: i32,
) -> windows::core::Result<HWND> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("ChalzWall_LibraryUI");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(library_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH::default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            class_name,
            w!("ChalzWall"),
            WS_POPUP,
            x,
            y,
            phys_w,
            phys_h,
            owner,
            None,
            hinstance,
            Some(bridge_ptr.cast()),
        )
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(1);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WndBridge;
    if !ptr.is_null() {
        let bridge = &*ptr;
        if msg == bridge.show_library_msg && msg != 0 {
            bridge.push(AppEvent::OpenLibrary);
            return LRESULT(0);
        }
        match msg {
            WM_TRAY_CALLBACK => {
                let mouse_msg = (lparam.0 as u32) & 0xFFFF;
                if mouse_msg == WM_LBUTTONDBLCLK || mouse_msg == WM_LBUTTONUP {
                    bridge.push(AppEvent::OpenLibrary);
                } else if mouse_msg == WM_RBUTTONUP {
                    bridge.push(AppEvent::ShowTrayMenu);
                }
                return LRESULT(0);
            }
            WM_WTSSESSION_CHANGE => {
                if wparam.0 == WTS_SESSION_LOCK {
                    bridge.push(AppEvent::SessionLock(true));
                } else if wparam.0 == WTS_SESSION_UNLOCK {
                    bridge.push(AppEvent::SessionLock(false));
                }
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => {
                bridge.push(AppEvent::DisplayChange);
                return LRESULT(0);
            }
            WM_HOTKEY => {
                if let Some(action) = hotkey_action_from_id(wparam.0 as i32) {
                    bridge.push(AppEvent::GlobalHotkey(action));
                }
                return LRESULT(0);
            }
            WM_APP_BROWSE_DONE => {
                bridge.push(AppEvent::BrowseDone);
                return LRESULT(0);
            }
            WM_APP_UPDATE_DONE => {
                bridge.push(AppEvent::UpdateDone);
                return LRESULT(0);
            }
            _ => {}
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn library_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(1);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WndBridge;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let bridge = &*ptr;

    match msg {
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            let scale = bridge.ui_scale();
            let px = pt.x as f32 / scale;
            let py = pt.y as f32 / scale;
            let layout = compute_layout(
                bridge.get_tab(),
                bridge.multi_monitor.load(Ordering::Relaxed),
            );
            if is_header_drag_zone(px, py, &layout, bridge.starter_menu_open()) {
                return LRESULT(HTCAPTION as isize);
            }
            return LRESULT(HTCLIENT as isize);
        }
        WM_MOUSEMOVE => {
            let (px, py) = lp_to_logical(lparam, bridge.ui_scale());
            bridge.push(AppEvent::UiMouseMove(px, py));
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let _ = SetCapture(hwnd);
            let (px, py) = lp_to_logical(lparam, bridge.ui_scale());
            bridge.push(AppEvent::UiMouseDown(px, py));
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (px, py) = lp_to_logical(lparam, bridge.ui_scale());
            bridge.push(AppEvent::UiMouseUp(px, py));
            let _ = ReleaseCapture();
            return LRESULT(0);
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            bridge.push(AppEvent::UiCaptureChanged);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            bridge.push(AppEvent::UiWheel(delta));
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_ESCAPE.0 {
                bridge.push(AppEvent::UiEscape);
                return LRESULT(0);
            }
            let switched = match vk {
                0x31 => Some(Tab::Library),
                0x32 => Some(Tab::Display),
                0x33 => Some(Tab::Performance),
                0x34 => Some(Tab::General),
                _ => None,
            };
            if let Some(tab) = switched {
                bridge.push(AppEvent::UiSwitchTab(tab));
                return LRESULT(0);
            }
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            let mut paths = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; (len + 1) as usize];
                let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                if copied > 0 {
                    let s = String::from_utf16_lossy(&buf[..copied as usize]);
                    paths.push(PathBuf::from(s));
                }
            }
            DragFinish(hdrop);
            if !paths.is_empty() {
                bridge.push(AppEvent::DropFiles(paths));
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam.0 >> 16) & 0xFFFF) as f32;
            let new_dpi_scale = (new_dpi / 96.0).max(0.5);
            let suggested = *(lparam.0 as *const RECT);
            let hmon = MonitorFromRect(&suggested, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let (work_x, work_y, work_w, work_h) = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let r = mi.rcWork;
                (
                    r.left,
                    r.top,
                    (r.right - r.left).max(320),
                    (r.bottom - r.top).max(240),
                )
            } else {
                (
                    0,
                    0,
                    GetSystemMetrics(SM_CXSCREEN).max(320),
                    GetSystemMetrics(SM_CYSCREEN).max(240),
                )
            };
            let (scale, pw, ph) = fitted_ui_scale(new_dpi_scale, work_w, work_h);
            let max_x = work_x + (work_w - pw).max(0);
            let max_y = work_y + (work_h - ph).max(0);
            let x = suggested.left.clamp(work_x, max_x);
            let y = suggested.top.clamp(work_y, max_y);
            bridge.push(AppEvent::DpiChanged {
                scale,
                x,
                y,
                w: pw,
                h: ph,
            });
            return LRESULT(0);
        }
        WM_CLOSE => {
            bridge.push(AppEvent::UiCloseRequested);
            return LRESULT(0);
        }
        WM_DESTROY => {
            return LRESULT(0);
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn lp_to_logical(lparam: LPARAM, dpi_scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32 / dpi_scale;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / dpi_scale;
    (x, y)
}

#[allow(dead_code)]
fn _unused_pcwstr(_: PCWSTR, _: i32) -> i32 {
    CW_USEDEFAULT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_ids_map_to_expected_actions_and_reject_unknown() {
        assert_ne!(HOTKEY_ID_TOGGLE_PAUSE, HOTKEY_ID_NEXT_WALLPAPER);
        assert!(HOTKEY_MODIFIERS.contains(MOD_CONTROL));
        assert!(HOTKEY_MODIFIERS.contains(MOD_SHIFT));
        assert!(HOTKEY_MODIFIERS.contains(MOD_ALT));
        assert!(HOTKEY_MODIFIERS.contains(MOD_NOREPEAT));
        assert_eq!(
            hotkey_action_from_id(HOTKEY_ID_TOGGLE_PAUSE),
            Some(HotkeyAction::TogglePause)
        );
        assert_eq!(
            hotkey_action_from_id(HOTKEY_ID_NEXT_WALLPAPER),
            Some(HotkeyAction::NextWallpaper)
        );
        assert_eq!(hotkey_action_from_id(0), None);
        assert_eq!(hotkey_action_from_id(99), None);
    }

    #[test]
    fn hotkey_state_summary_reports_disabled_active_and_conflict_states() {
        let disabled = HotkeyState {
            enabled: false,
            pause_registered: false,
            next_registered: false,
        };
        assert!(!disabled.summary().1);

        let all_ok = HotkeyState {
            enabled: true,
            pause_registered: true,
            next_registered: true,
        };
        assert!(!all_ok.summary().1);
        assert!(all_ok.summary().0.contains("Ctrl+Shift+Alt+P"));
        assert!(all_ok.summary().0.contains("Ctrl+Shift+Alt+N"));

        let pause_conflict = HotkeyState {
            enabled: true,
            pause_registered: false,
            next_registered: true,
        };
        assert!(pause_conflict.summary().1);
        assert!(pause_conflict.summary().0.contains("Ctrl+Shift+Alt+P"));

        let next_conflict = HotkeyState {
            enabled: true,
            pause_registered: true,
            next_registered: false,
        };
        assert!(next_conflict.summary().1);
        assert!(next_conflict.summary().0.contains("Ctrl+Shift+Alt+N"));

        let both_conflict = HotkeyState {
            enabled: true,
            pause_registered: false,
            next_registered: false,
        };
        assert!(both_conflict.summary().1);
    }
}
