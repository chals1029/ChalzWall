use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

use crate::config::{
    clamp_dimmer, clamp_playback_speed, AppConfig, FitMode, HotkeyState, MonitorTarget,
    WallpaperItem, DIMMER_MAX, PLAYBACK_SPEED_MAX, PLAYBACK_SPEED_MIN, PLAYLIST_INTERVALS,
};
use crate::desktop::{target_rect_for, MonitorInfo};
use crate::gfx::dcomp::{point_in_rect, rect_f, CompositionSurface, GfxContext};
use crate::media::{PauseReason, PlaybackState};
use crate::sys::thumbnails::ThumbnailLoader;
use crate::sys::updater::{UpdateInfo, UpdateStatus};

pub const BASE_W: u32 = 860;
pub const BASE_H: u32 = 560;
pub const CORNER_RADIUS: f32 = 18.0;

const SIDEBAR_W: f32 = 200.0;
const HEADER_H: f32 = 48.0;
const STAGE_X: f32 = 228.0;
const STAGE_W: f32 = 604.0;

const GALLERY_TOP: f32 = 64.0;
const GALLERY_BOTTOM: f32 = 544.0;
const CARD_W: f32 = 292.0;
const CARD_H: f32 = 164.0;
const CARD_GAP: f32 = 20.0;
const COLS: usize = 2;

const VOL_SPEAKER_ZONE_W: f32 = 36.0;

const LOGO_PNG: &[u8] = include_bytes!("../../assets/chalzwall-logo.png");
const ICON_LIBRARY_PNG: &[u8] = include_bytes!("../../assets/chalzwall-icon-library.png");
const ICON_DISPLAY_PNG: &[u8] = include_bytes!("../../assets/chalzwall-icon-display.png");
const ICON_POWER_PNG: &[u8] = include_bytes!("../../assets/chalzwall-icon-power.png");
const ICON_SETTINGS_PNG: &[u8] = include_bytes!("../../assets/chalzwall-icon-settings.png");

// Color palette tokens
const SIDEBAR_GLASS: (f32, f32, f32, f32) = (0.038, 0.042, 0.050, 0.94);
const STAGE_GLASS: (f32, f32, f32, f32) = (0.055, 0.058, 0.064, 0.91);
const PANE_DIVIDER: (f32, f32, f32, f32) = (1.0, 1.0, 1.0, 0.10);
const NAV_ACTIVE_FILL: (f32, f32, f32, f32) = (0.190, 0.205, 0.245, 0.88);
const CARD_BG: (f32, f32, f32, f32) = (0.045, 0.048, 0.058, 0.62);
const CARD_BORDER: (f32, f32, f32, f32) = (1.0, 1.0, 1.0, 0.095);
const TEXT_HERO: (f32, f32, f32, f32) = (0.955, 0.965, 0.985, 0.98);
const TEXT_MUTED: (f32, f32, f32, f32) = (0.620, 0.660, 0.730, 0.88);
const TEXT_SUBTLE: (f32, f32, f32, f32) = (0.500, 0.545, 0.615, 0.82);
const PLATINUM_FILL: (f32, f32, f32, f32) = (0.915, 0.935, 0.965, 1.0);
const PLATINUM_HOVER: (f32, f32, f32, f32) = (0.965, 0.975, 0.995, 1.0);
const PLATINUM_PRESS: (f32, f32, f32, f32) = (0.820, 0.850, 0.900, 1.0);
const OBSIDIAN_INK: (f32, f32, f32, f32) = (0.060, 0.070, 0.090, 1.0);
const ACCENT_CYAN: (f32, f32, f32) = (0.345, 0.722, 1.0); // #58B8FF
const ICY_CYAN: (f32, f32, f32) = (0.486, 0.894, 1.0); // #7CE4FF
const GREEN_PLAYING: (f32, f32, f32) = (0.204, 0.827, 0.600); // #34D399
const SLATE_PAUSED: (f32, f32, f32) = (0.580, 0.639, 0.722); // #94A3B8
const AMBER_AUTO: (f32, f32, f32) = (0.984, 0.749, 0.141); // #FBBF24
const CORAL_ERR: (f32, f32, f32) = (0.973, 0.443, 0.443); // #F87171

pub fn fitted_ui_scale(dpi_scale: f32, work_w: i32, work_h: i32) -> (f32, i32, i32) {
    let max_w_scale = (work_w - 32).max(320) as f32 / BASE_W as f32;
    let max_h_scale = (work_h - 32).max(240) as f32 / BASE_H as f32;
    let scale = dpi_scale.min(max_w_scale).min(max_h_scale).max(0.5);
    let pw = (BASE_W as f32 * scale).round() as i32;
    let ph = (BASE_H as f32 * scale).round() as i32;
    (scale, pw, ph)
}

pub const SPEED_PRESETS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

/// Strict HTTPS allowlist for the Curated Free 4K Wallpapers Starter Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarterSource {
    MotionBgs,
    Pexels,
    Pixabay,
}

impl StarterSource {
    pub const ALL: [Self; 3] = [Self::MotionBgs, Self::Pexels, Self::Pixabay];

    pub const fn title(self) -> &'static str {
        match self {
            Self::MotionBgs => "MotionBgs",
            Self::Pexels => "Pexels Videos",
            Self::Pixabay => "Pixabay Videos",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::MotionBgs => "Curated free 4K loops",
            Self::Pexels => "Free 4K stock videos",
            Self::Pixabay => "Free looping backgrounds",
        }
    }

    pub const fn domain(self) -> &'static str {
        match self {
            Self::MotionBgs => "motionbgs.com",
            Self::Pexels => "pexels.com",
            Self::Pixabay => "pixabay.com",
        }
    }

    pub const fn url(self) -> &'static str {
        match self {
            Self::MotionBgs => "https://motionbgs.com",
            Self::Pexels => "https://www.pexels.com/search/videos/4k%20wallpaper/",
            Self::Pixabay => "https://pixabay.com/videos/search/4k%20wallpaper/",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Library,
    Display,
    Performance,
    General,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitAction {
    CloseWindow,
    SwitchTab(Tab),
    HeaderAddVideo,
    HeaderStarterHub,
    EmptyHeroAddVideo,
    EmptyStarterSource(StarterSource),
    PopoverStarterSource(StarterSource),
    TogglePause,
    SidebarNextBtn,
    SidebarMuteBtn,
    DisplayQuickMuteBtn,
    GeneralMuteToggle,
    SelectWallpaper(String),
    RemoveWallpaper(String),
    VolumeSpeakerMute,
    VolumeSlider,
    SpeedSlider,
    SpeedPreset(usize),
    DimmerSlider,
    DimmerReset,
    SetPlaylistInterval(u32),
    TogglePlaylistShuffle,
    DisplayNextWallpaper,
    SetFit(FitMode),
    SetMonitor(MonitorTarget),
    CycleDisplay,
    ToggleAutoPauseMaximized,
    ToggleAutoPauseFullscreen,
    ToggleAutoPauseBattery,
    ToggleStartup,
    ToggleGlobalHotkeys,
    GeneralCheckUpdates,
    GeneralInstallUpdate,
    GeneralAutoUpdateToggle,
    SidebarUpdatePill,
    OpenConfigFolder,
    QuitApp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiEvent {
    CloseRequested,
    AddVideoRequested,
    ConfigChanged,
    NextWallpaperRequested,
    PlaylistSettingsChanged,
    TogglePauseRequested,
    ToggleMuteRequested,
    VolumeChanged(f32),
    VolumeCommitted,
    PlaybackSpeedChanged(f32),
    PlaybackSpeedCommitted,
    DimmerChanged(f32),
    DimmerCommitted,
    StartupToggled(bool),
    GlobalHotkeysToggled(bool),
    OpenStarterSource(StarterSource),
    CheckForUpdates,
    InstallUpdate,
    ToggleAutoCheckUpdates(bool),
    OpenConfigFolder,
    QuitRequested,
}

#[derive(Debug, Clone)]
pub struct LayoutSnapshot {
    pub tab: Tab,
    pub nav_rects: [(Tab, D2D_RECT_F); 4],
    pub sidebar_update_pill_rect: D2D_RECT_F,
    pub dock_card_rect: D2D_RECT_F,
    pub play_btn_rect: D2D_RECT_F,
    pub next_btn_rect: D2D_RECT_F,
    pub mute_btn_rect: D2D_RECT_F,
    pub close_rect: D2D_RECT_F,
    pub header_add_btn_rect: Option<D2D_RECT_F>,
    pub header_starter_btn_rect: Option<D2D_RECT_F>,
    // Library
    pub gallery_clip_rect: D2D_RECT_F,
    pub empty_cta_rect: D2D_RECT_F,
    pub empty_starter_card_rect: D2D_RECT_F,
    pub empty_starter_rects: [(StarterSource, D2D_RECT_F); 3],
    pub starter_popover_rect: D2D_RECT_F,
    pub starter_popover_item_rects: [(StarterSource, D2D_RECT_F); 3],
    // Display
    pub audio_card_rect: D2D_RECT_F,
    pub volume_capsule_rect: D2D_RECT_F,
    pub display_mute_rect: D2D_RECT_F,
    pub speed_capsule_rect: D2D_RECT_F,
    pub speed_preset_rects: [(f32, D2D_RECT_F); 4],
    pub dimmer_capsule_rect: D2D_RECT_F,
    pub dimmer_reset_rect: D2D_RECT_F,
    pub playlist_card_rect: D2D_RECT_F,
    pub playlist_interval_rects: [(u32, D2D_RECT_F); 4],
    pub playlist_shuffle_rect: D2D_RECT_F,
    pub playlist_next_rect: D2D_RECT_F,
    pub fit_rects: [(FitMode, D2D_RECT_F); 3],
    pub target_card_rect: D2D_RECT_F,
    pub mon_all_rect: D2D_RECT_F,
    pub mon_primary_rect: D2D_RECT_F,
    pub mon_cycle_rect: Option<D2D_RECT_F>,
    // Performance
    pub metric_rects: [D2D_RECT_F; 3],
    pub autopause_card_rect: D2D_RECT_F,
    pub toggle_maximized_rect: D2D_RECT_F,
    pub toggle_fullscreen_rect: D2D_RECT_F,
    pub toggle_battery_rect: D2D_RECT_F,
    // General
    pub brand_card_rect: D2D_RECT_F,
    pub updates_card_rect: D2D_RECT_F,
    pub update_action_rect: D2D_RECT_F,
    pub toggle_auto_update_rect: D2D_RECT_F,
    pub prefs_card_rect: D2D_RECT_F,
    pub toggle_startup_rect: D2D_RECT_F,
    pub toggle_mute_rect: D2D_RECT_F,
    pub toggle_hotkeys_rect: D2D_RECT_F,
    pub open_config_rect: D2D_RECT_F,
    pub quit_btn_rect: D2D_RECT_F,
}

pub fn compute_layout(tab: Tab, multi_monitor: bool) -> LayoutSnapshot {
    let nav_rects = [
        (Tab::Library, rect_f(12.0, 74.0, 176.0, 38.0)),
        (Tab::Display, rect_f(12.0, 117.0, 176.0, 38.0)),
        (Tab::Performance, rect_f(12.0, 160.0, 176.0, 38.0)),
        (Tab::General, rect_f(12.0, 203.0, 176.0, 38.0)),
    ];
    let sidebar_update_pill_rect = rect_f(12.0, 424.0, 176.0, 32.0);
    let dock_card_rect = rect_f(12.0, 464.0, 176.0, 84.0);
    let play_btn_rect = rect_f(20.0, 508.0, 50.0, 30.0);
    let next_btn_rect = rect_f(75.0, 508.0, 50.0, 30.0);
    let mute_btn_rect = rect_f(130.0, 508.0, 50.0, 30.0);

    let close_rect = rect_f(804.0, 10.0, 28.0, 28.0);
    let header_add_btn_rect = (tab == Tab::Library).then(|| rect_f(688.0, 10.0, 104.0, 28.0));
    let header_starter_btn_rect = (tab == Tab::Library).then(|| rect_f(580.0, 10.0, 98.0, 28.0));

    // Library tab
    let gallery_clip_rect = rect_f(226.0, 62.0, 608.0, 482.0);
    let empty_cta_rect = rect_f(460.0, 222.0, 140.0, 36.0);
    let empty_starter_card_rect = rect_f(STAGE_X, 324.0, STAGE_W, 170.0);
    let empty_starter_rects = [
        (StarterSource::ALL[0], rect_f(248.0, 374.0, 180.0, 102.0)),
        (StarterSource::ALL[1], rect_f(440.0, 374.0, 180.0, 102.0)),
        (StarterSource::ALL[2], rect_f(632.0, 374.0, 180.0, 102.0)),
    ];
    let starter_popover_rect = rect_f(542.0, 44.0, 250.0, 172.0);
    let starter_popover_item_rects = [
        (StarterSource::ALL[0], rect_f(550.0, 74.0, 234.0, 42.0)),
        (StarterSource::ALL[1], rect_f(550.0, 120.0, 234.0, 42.0)),
        (StarterSource::ALL[2], rect_f(550.0, 166.0, 234.0, 42.0)),
    ];

    // Display tab
    let audio_card_rect = rect_f(STAGE_X, 72.0, STAGE_W, 156.0);
    let volume_capsule_rect = rect_f(422.0, 83.0, 316.0, 30.0);
    let display_mute_rect = rect_f(748.0, 83.0, 68.0, 30.0);
    let speed_capsule_rect = rect_f(422.0, 135.0, 184.0, 30.0);
    let speed_preset_rects = [
        (SPEED_PRESETS[0], rect_f(614.0, 135.0, 47.0, 30.0)),
        (SPEED_PRESETS[1], rect_f(665.0, 135.0, 47.0, 30.0)),
        (SPEED_PRESETS[2], rect_f(716.0, 135.0, 47.0, 30.0)),
        (SPEED_PRESETS[3], rect_f(767.0, 135.0, 49.0, 30.0)),
    ];
    let dimmer_capsule_rect = rect_f(422.0, 187.0, 316.0, 30.0);
    let dimmer_reset_rect = rect_f(748.0, 187.0, 68.0, 30.0);

    let playlist_card_rect = rect_f(STAGE_X, 254.0, STAGE_W, 56.0);
    let playlist_interval_rects = [
        (PLAYLIST_INTERVALS[0], rect_f(444.0, 269.0, 46.0, 26.0)),
        (PLAYLIST_INTERVALS[1], rect_f(490.0, 269.0, 46.0, 26.0)),
        (PLAYLIST_INTERVALS[2], rect_f(536.0, 269.0, 46.0, 26.0)),
        (PLAYLIST_INTERVALS[3], rect_f(582.0, 269.0, 46.0, 26.0)),
    ];
    let playlist_shuffle_rect = rect_f(640.0, 266.0, 82.0, 32.0);
    let playlist_next_rect = rect_f(730.0, 266.0, 86.0, 32.0);

    let fit_rects = [
        (FitMode::Fill, rect_f(228.0, 336.0, 192.0, 100.0)),
        (FitMode::Fit, rect_f(434.0, 336.0, 192.0, 100.0)),
        (FitMode::Stretch, rect_f(640.0, 336.0, 192.0, 100.0)),
    ];

    let target_card_rect = rect_f(STAGE_X, 462.0, STAGE_W, 82.0);
    let (mon_all_rect, mon_primary_rect, mon_cycle_rect) = if multi_monitor {
        let item_w = 98.0;
        let x0 = 816.0 - 3.0 - item_w * 3.0;
        (
            rect_f(x0, 475.0, item_w, 26.0),
            rect_f(x0 + item_w, 475.0, item_w, 26.0),
            Some(rect_f(x0 + item_w * 2.0, 475.0, item_w, 26.0)),
        )
    } else {
        let item_w = 112.0;
        let x0 = 816.0 - 3.0 - item_w * 2.0;
        (
            rect_f(x0, 475.0, item_w, 26.0),
            rect_f(x0 + item_w, 475.0, item_w, 26.0),
            None,
        )
    };

    // Performance tab
    let metric_rects = [
        rect_f(228.0, 84.0, 192.0, 74.0),
        rect_f(434.0, 84.0, 192.0, 74.0),
        rect_f(640.0, 84.0, 192.0, 74.0),
    ];
    let autopause_card_rect = rect_f(STAGE_X, 200.0, STAGE_W, 192.0);
    let toggle_maximized_rect = rect_f(776.0, 221.5, 38.0, 21.0);
    let toggle_fullscreen_rect = rect_f(776.0, 285.5, 38.0, 21.0);
    let toggle_battery_rect = rect_f(776.0, 349.5, 38.0, 21.0);

    // General tab
    let brand_card_rect = rect_f(STAGE_X, 58.0, STAGE_W, 56.0);
    let updates_card_rect = rect_f(STAGE_X, 140.0, STAGE_W, 104.0);
    let update_action_rect = rect_f(726.0, 152.0, 88.0, 28.0);
    let toggle_auto_update_rect = rect_f(776.0, 207.5, 38.0, 21.0);
    let prefs_card_rect = rect_f(STAGE_X, 270.0, STAGE_W, 208.0);
    let toggle_startup_rect = rect_f(776.0, 285.5, 38.0, 21.0);
    let toggle_mute_rect = rect_f(776.0, 337.5, 38.0, 21.0);
    let toggle_hotkeys_rect = rect_f(776.0, 389.5, 38.0, 21.0);
    let open_config_rect = rect_f(740.0, 438.0, 74.0, 28.0);
    let quit_btn_rect = rect_f(698.0, 498.0, 134.0, 34.0);

    LayoutSnapshot {
        tab,
        nav_rects,
        sidebar_update_pill_rect,
        dock_card_rect,
        play_btn_rect,
        next_btn_rect,
        mute_btn_rect,
        close_rect,
        header_add_btn_rect,
        header_starter_btn_rect,
        gallery_clip_rect,
        empty_cta_rect,
        empty_starter_card_rect,
        empty_starter_rects,
        starter_popover_rect,
        starter_popover_item_rects,
        audio_card_rect,
        volume_capsule_rect,
        display_mute_rect,
        speed_capsule_rect,
        speed_preset_rects,
        dimmer_capsule_rect,
        dimmer_reset_rect,
        playlist_card_rect,
        playlist_interval_rects,
        playlist_shuffle_rect,
        playlist_next_rect,
        fit_rects,
        target_card_rect,
        mon_all_rect,
        mon_primary_rect,
        mon_cycle_rect,
        metric_rects,
        autopause_card_rect,
        toggle_maximized_rect,
        toggle_fullscreen_rect,
        toggle_battery_rect,
        brand_card_rect,
        updates_card_rect,
        update_action_rect,
        toggle_auto_update_rect,
        prefs_card_rect,
        toggle_startup_rect,
        toggle_mute_rect,
        toggle_hotkeys_rect,
        open_config_rect,
        quit_btn_rect,
    }
}

pub fn card_rects_at(index: usize, scroll_y: f32) -> (D2D_RECT_F, D2D_RECT_F) {
    let col = (index % COLS) as f32;
    let row = (index / COLS) as f32;
    let x = STAGE_X + col * (CARD_W + CARD_GAP);
    let y = GALLERY_TOP + row * (CARD_H + CARD_GAP) - scroll_y;
    let card = rect_f(x, y, CARD_W, CARD_H);
    let remove = rect_f(card.right - 32.0, card.top + 10.0, 22.0, 22.0);
    (card, remove)
}

pub fn max_scroll_for(item_count: usize) -> f32 {
    if item_count == 0 {
        return 0.0;
    }
    let rows = item_count.div_ceil(COLS);
    let content_h = rows as f32 * CARD_H + (rows.saturating_sub(1)) as f32 * CARD_GAP;
    let view_h = GALLERY_BOTTOM - GALLERY_TOP;
    (content_h - view_h).max(0.0)
}

pub fn volume_from_x(px: f32, capsule: D2D_RECT_F) -> f32 {
    let track_left = capsule.left + VOL_SPEAKER_ZONE_W;
    let track_right = capsule.right - 12.0;
    let span = (track_right - track_left).max(1.0);
    ((px - track_left) / span).clamp(0.0, 1.0)
}

pub fn speed_from_x(px: f32, capsule: D2D_RECT_F) -> f32 {
    let track_left = capsule.left + 12.0;
    let track_right = capsule.right - 12.0;
    let span = (track_right - track_left).max(1.0);
    let t = ((px - track_left) / span).clamp(0.0, 1.0);
    let raw = PLAYBACK_SPEED_MIN + t * (PLAYBACK_SPEED_MAX - PLAYBACK_SPEED_MIN);
    clamp_playback_speed((raw * 20.0).round() / 20.0)
}

pub fn dimmer_from_x(px: f32, capsule: D2D_RECT_F) -> f32 {
    let track_left = capsule.left + 12.0;
    let track_right = capsule.right - 12.0;
    let span = (track_right - track_left).max(1.0);
    let t = ((px - track_left) / span).clamp(0.0, 1.0);
    let raw = t * DIMMER_MAX;
    clamp_dimmer((raw * 100.0).round() / 100.0)
}

/// Splits a slider capsule rect along `fill_right` into `(filled_clip, unfilled_clip)` so
/// overlaid value labels render dark ink over the bright fill bar and light ink over the dark
/// track with full contrast at every slider position.
pub fn split_capsule_clip_rects(
    capsule: D2D_RECT_F,
    fill_right: f32,
) -> (Option<D2D_RECT_F>, Option<D2D_RECT_F>) {
    let split = fill_right.clamp(capsule.left, capsule.right);
    let filled = (split > capsule.left + 0.5).then_some(D2D_RECT_F {
        left: capsule.left,
        top: capsule.top,
        right: split,
        bottom: capsule.bottom,
    });
    let unfilled = (split < capsule.right - 0.5).then_some(D2D_RECT_F {
        left: split,
        top: capsule.top,
        right: capsule.right,
        bottom: capsule.bottom,
    });
    (filled, unfilled)
}

fn update_has_checksum(info: &UpdateInfo) -> bool {
    info.checksum_url.is_some()
}

#[allow(clippy::too_many_arguments)]
pub fn hit_test(
    px: f32,
    py: f32,
    layout: &LayoutSnapshot,
    items: &[WallpaperItem],
    scroll_y: f32,
    rendered_hover_card: Option<usize>,
    update_status: &UpdateStatus,
    starter_menu_open: bool,
) -> Option<HitAction> {
    if starter_menu_open && layout.tab == Tab::Library {
        if let Some(starter_r) = layout.header_starter_btn_rect {
            if point_in_rect(px, py, starter_r) {
                return Some(HitAction::HeaderStarterHub);
            }
        }
        for (source, r) in &layout.starter_popover_item_rects {
            if point_in_rect(px, py, *r) {
                return Some(HitAction::PopoverStarterSource(*source));
            }
        }
        if point_in_rect(px, py, layout.starter_popover_rect) {
            return None;
        }
        // Outside click closes the popover in InteractionState without firing underlying cards.
        return None;
    }

    if point_in_rect(px, py, layout.close_rect) {
        return Some(HitAction::CloseWindow);
    }
    if let Some(add_r) = layout.header_add_btn_rect {
        if point_in_rect(px, py, add_r) {
            return Some(HitAction::HeaderAddVideo);
        }
    }
    if let Some(starter_r) = layout.header_starter_btn_rect {
        if point_in_rect(px, py, starter_r) {
            return Some(HitAction::HeaderStarterHub);
        }
    }
    for (tab, r) in &layout.nav_rects {
        if point_in_rect(px, py, *r) {
            return Some(HitAction::SwitchTab(*tab));
        }
    }
    if matches!(
        update_status,
        UpdateStatus::Available(info) if update_has_checksum(info)
    ) && point_in_rect(px, py, layout.sidebar_update_pill_rect)
    {
        return Some(HitAction::SidebarUpdatePill);
    }
    if !items.is_empty() && point_in_rect(px, py, layout.play_btn_rect) {
        return Some(HitAction::TogglePause);
    }
    if items.len() >= 2 && point_in_rect(px, py, layout.next_btn_rect) {
        return Some(HitAction::SidebarNextBtn);
    }
    if point_in_rect(px, py, layout.mute_btn_rect) {
        return Some(HitAction::SidebarMuteBtn);
    }

    match layout.tab {
        Tab::Library => {
            if items.is_empty() {
                if point_in_rect(px, py, layout.empty_cta_rect) {
                    return Some(HitAction::EmptyHeroAddVideo);
                }
                for (source, r) in &layout.empty_starter_rects {
                    if point_in_rect(px, py, *r) {
                        return Some(HitAction::EmptyStarterSource(*source));
                    }
                }
            } else if point_in_rect(px, py, layout.gallery_clip_rect) {
                for (idx, item) in items.iter().enumerate() {
                    let (card, remove) = card_rects_at(idx, scroll_y);
                    if card.bottom < GALLERY_TOP || card.top > GALLERY_BOTTOM {
                        continue;
                    }
                    if rendered_hover_card == Some(idx) && point_in_rect(px, py, remove) {
                        return Some(HitAction::RemoveWallpaper(item.id.clone()));
                    }
                    if point_in_rect(px, py, card) {
                        return Some(HitAction::SelectWallpaper(item.id.clone()));
                    }
                }
            }
        }
        Tab::Display => {
            if point_in_rect(px, py, layout.volume_capsule_rect) {
                if px <= layout.volume_capsule_rect.left + VOL_SPEAKER_ZONE_W {
                    return Some(HitAction::VolumeSpeakerMute);
                }
                return Some(HitAction::VolumeSlider);
            }
            if point_in_rect(px, py, layout.display_mute_rect) {
                return Some(HitAction::DisplayQuickMuteBtn);
            }
            if point_in_rect(px, py, layout.speed_capsule_rect) {
                return Some(HitAction::SpeedSlider);
            }
            for (idx, (_, r)) in layout.speed_preset_rects.iter().enumerate() {
                if point_in_rect(px, py, *r) {
                    return Some(HitAction::SpeedPreset(idx));
                }
            }
            if point_in_rect(px, py, layout.dimmer_capsule_rect) {
                return Some(HitAction::DimmerSlider);
            }
            if point_in_rect(px, py, layout.dimmer_reset_rect) {
                return Some(HitAction::DimmerReset);
            }
            for (mins, r) in &layout.playlist_interval_rects {
                if point_in_rect(px, py, *r) {
                    return Some(HitAction::SetPlaylistInterval(*mins));
                }
            }
            if point_in_rect(px, py, layout.playlist_shuffle_rect) {
                return Some(HitAction::TogglePlaylistShuffle);
            }
            if items.len() >= 2 && point_in_rect(px, py, layout.playlist_next_rect) {
                return Some(HitAction::DisplayNextWallpaper);
            }
            for (mode, r) in &layout.fit_rects {
                if point_in_rect(px, py, *r) {
                    return Some(HitAction::SetFit(*mode));
                }
            }
            if point_in_rect(px, py, layout.mon_all_rect) {
                return Some(HitAction::SetMonitor(MonitorTarget::All));
            }
            if point_in_rect(px, py, layout.mon_primary_rect) {
                return Some(HitAction::SetMonitor(MonitorTarget::Primary));
            }
            if let Some(cycle_r) = layout.mon_cycle_rect {
                if point_in_rect(px, py, cycle_r) {
                    return Some(HitAction::CycleDisplay);
                }
            }
        }
        Tab::Performance => {
            if point_in_rect(px, py, layout.toggle_maximized_rect) {
                return Some(HitAction::ToggleAutoPauseMaximized);
            }
            if point_in_rect(px, py, layout.toggle_fullscreen_rect) {
                return Some(HitAction::ToggleAutoPauseFullscreen);
            }
            if point_in_rect(px, py, layout.toggle_battery_rect) {
                return Some(HitAction::ToggleAutoPauseBattery);
            }
        }
        Tab::General => {
            if point_in_rect(px, py, layout.update_action_rect) {
                match update_status {
                    UpdateStatus::Idle | UpdateStatus::UpToDate | UpdateStatus::Error(_) => {
                        return Some(HitAction::GeneralCheckUpdates);
                    }
                    UpdateStatus::Available(info) if update_has_checksum(info) => {
                        return Some(HitAction::GeneralInstallUpdate);
                    }
                    UpdateStatus::Available(_)
                    | UpdateStatus::Checking
                    | UpdateStatus::Downloading(_)
                    | UpdateStatus::Installing(_) => {}
                }
            }
            if point_in_rect(px, py, layout.toggle_auto_update_rect) {
                return Some(HitAction::GeneralAutoUpdateToggle);
            }
            if point_in_rect(px, py, layout.toggle_startup_rect) {
                return Some(HitAction::ToggleStartup);
            }
            if point_in_rect(px, py, layout.toggle_mute_rect) {
                return Some(HitAction::GeneralMuteToggle);
            }
            if point_in_rect(px, py, layout.toggle_hotkeys_rect) {
                return Some(HitAction::ToggleGlobalHotkeys);
            }
            if point_in_rect(px, py, layout.open_config_rect) {
                return Some(HitAction::OpenConfigFolder);
            }
            if point_in_rect(px, py, layout.quit_btn_rect) {
                return Some(HitAction::QuitApp);
            }
        }
    }

    None
}

pub fn is_header_drag_zone(
    px: f32,
    py: f32,
    layout: &LayoutSnapshot,
    starter_menu_open: bool,
) -> bool {
    if py < 0.0 || px < 0.0 || px > BASE_W as f32 {
        return false;
    }
    // While the Starter Hub popover is open on Library, keep clicks in HTCLIENT so the
    // popover's top 4 px never drag the window and clicking the header dismisses the popover.
    if starter_menu_open && layout.tab == Tab::Library {
        return false;
    }
    // Left sidebar brand lockup area above the first nav tab
    if px < SIDEBAR_W && py <= 64.0 {
        return true;
    }
    // Right stage header minus interactive buttons
    if px >= SIDEBAR_W && py <= HEADER_H {
        if point_in_rect(px, py, layout.close_rect) {
            return false;
        }
        if let Some(add_r) = layout.header_add_btn_rect {
            if point_in_rect(px, py, add_r) {
                return false;
            }
        }
        if let Some(starter_r) = layout.header_starter_btn_rect {
            if point_in_rect(px, py, starter_r) {
                return false;
            }
        }
        return true;
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragSlider {
    Volume,
    Speed,
    Dimmer,
}

impl DragSlider {
    fn committed_event(self) -> UiEvent {
        match self {
            Self::Volume => UiEvent::VolumeCommitted,
            Self::Speed => UiEvent::PlaybackSpeedCommitted,
            Self::Dimmer => UiEvent::DimmerCommitted,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InteractionState {
    pub tab: Tab,
    pub scroll_y: f32,
    pub target_scroll_y: f32,
    pub hover_action: Option<HitAction>,
    pub pressed_action: Option<HitAction>,
    pub rendered_hover_card: Option<usize>,
    dragging_slider: Option<DragSlider>,
    pub starter_menu_open: bool,
    pub startup_enabled: bool,
    pub update_status: UpdateStatus,
}

impl InteractionState {
    pub fn new(startup_enabled: bool) -> Self {
        Self {
            tab: Tab::Library,
            scroll_y: 0.0,
            target_scroll_y: 0.0,
            hover_action: None,
            pressed_action: None,
            rendered_hover_card: None,
            dragging_slider: None,
            starter_menu_open: false,
            startup_enabled,
            update_status: UpdateStatus::Idle,
        }
    }

    pub fn switch_tab(&mut self, tab: Tab) -> Option<UiEvent> {
        let committed = self.dragging_slider.take().map(DragSlider::committed_event);
        self.tab = tab;
        self.hover_action = None;
        self.pressed_action = None;
        self.rendered_hover_card = None;
        self.starter_menu_open = false;
        committed
    }

    pub fn dismiss_popover(&mut self) -> bool {
        if self.starter_menu_open {
            self.starter_menu_open = false;
            self.hover_action = None;
            self.pressed_action = None;
            return true;
        }
        false
    }

    pub fn is_animating(&self) -> bool {
        self.dragging_slider.is_some() || (self.target_scroll_y - self.scroll_y).abs() > 0.35
    }

    pub fn tick_scroll(&mut self, item_count: usize) -> bool {
        let max_s = max_scroll_for(item_count);
        self.target_scroll_y = self.target_scroll_y.clamp(0.0, max_s);
        let diff = self.target_scroll_y - self.scroll_y;
        if diff.abs() <= 0.35 {
            if (self.scroll_y - self.target_scroll_y).abs() > 0.001 {
                self.scroll_y = self.target_scroll_y;
                return true;
            }
            return false;
        }
        self.scroll_y += diff * 0.28;
        true
    }

    pub fn on_wheel(&mut self, delta: i16, item_count: usize) {
        if self.tab != Tab::Library || self.starter_menu_open {
            return;
        }
        let max_s = max_scroll_for(item_count);
        let step = -(delta as f32 / 120.0) * 56.0;
        self.target_scroll_y = (self.target_scroll_y + step).clamp(0.0, max_s);
        self.rendered_hover_card = None;
    }

    pub fn hovered_card_index(&self, items: &[WallpaperItem]) -> Option<usize> {
        let hovered_id = match &self.hover_action {
            Some(HitAction::SelectWallpaper(id)) | Some(HitAction::RemoveWallpaper(id)) => {
                id.as_str()
            }
            _ => return None,
        };
        items.iter().position(|item| item.id == hovered_id)
    }

    pub fn on_mouse_move(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        let layout = compute_layout(self.tab, monitors.len() > 1);
        match self.dragging_slider {
            Some(DragSlider::Volume) => {
                let new_vol = volume_from_x(px, layout.volume_capsule_rect);
                if (cfg.volume - new_vol).abs() > 0.004 {
                    cfg.volume = new_vol;
                    if new_vol > 0.01 && cfg.muted {
                        cfg.muted = false;
                    }
                    return Some(UiEvent::VolumeChanged(new_vol));
                }
                return None;
            }
            Some(DragSlider::Speed) => {
                let new_speed = speed_from_x(px, layout.speed_capsule_rect);
                if (cfg.playback_speed - new_speed).abs() > 0.004 {
                    cfg.playback_speed = new_speed;
                    return Some(UiEvent::PlaybackSpeedChanged(new_speed));
                }
                return None;
            }
            Some(DragSlider::Dimmer) => {
                let new_dimmer = dimmer_from_x(px, layout.dimmer_capsule_rect);
                if (cfg.dimmer - new_dimmer).abs() > 0.004 {
                    cfg.dimmer = new_dimmer;
                    return Some(UiEvent::DimmerChanged(new_dimmer));
                }
                return None;
            }
            None => {}
        }
        self.hover_action = hit_test(
            px,
            py,
            &layout,
            &cfg.library,
            self.scroll_y,
            self.rendered_hover_card,
            &self.update_status,
            self.starter_menu_open,
        );
        if self.hovered_card_index(&cfg.library) != self.rendered_hover_card {
            self.rendered_hover_card = None;
        }
        None
    }

    pub fn on_mouse_down(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        let layout = compute_layout(self.tab, monitors.len() > 1);
        if self.starter_menu_open && self.tab == Tab::Library {
            let on_btn = layout
                .header_starter_btn_rect
                .is_some_and(|r| point_in_rect(px, py, r));
            let in_pop = point_in_rect(px, py, layout.starter_popover_rect);
            if !on_btn && !in_pop {
                self.starter_menu_open = false;
                self.hover_action = None;
                self.pressed_action = None;
                return None;
            }
        }
        let action = hit_test(
            px,
            py,
            &layout,
            &cfg.library,
            self.scroll_y,
            self.rendered_hover_card,
            &self.update_status,
            self.starter_menu_open,
        );
        self.pressed_action = action.clone();

        match action {
            Some(HitAction::VolumeSlider) => {
                self.dragging_slider = Some(DragSlider::Volume);
                let new_vol = volume_from_x(px, layout.volume_capsule_rect);
                cfg.volume = new_vol;
                if new_vol > 0.01 && cfg.muted {
                    cfg.muted = false;
                }
                return Some(UiEvent::VolumeChanged(new_vol));
            }
            Some(HitAction::SpeedSlider) => {
                self.dragging_slider = Some(DragSlider::Speed);
                let new_speed = speed_from_x(px, layout.speed_capsule_rect);
                cfg.playback_speed = new_speed;
                return Some(UiEvent::PlaybackSpeedChanged(new_speed));
            }
            Some(HitAction::DimmerSlider) => {
                self.dragging_slider = Some(DragSlider::Dimmer);
                let new_dimmer = dimmer_from_x(px, layout.dimmer_capsule_rect);
                cfg.dimmer = new_dimmer;
                return Some(UiEvent::DimmerChanged(new_dimmer));
            }
            _ => {}
        }
        None
    }

    pub fn on_mouse_up(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        let dragged = self.dragging_slider.take();
        let pressed = self.pressed_action.take();
        if let Some(slider) = dragged {
            return Some(slider.committed_event());
        }

        let layout = compute_layout(self.tab, monitors.len() > 1);
        let released = hit_test(
            px,
            py,
            &layout,
            &cfg.library,
            self.scroll_y,
            self.rendered_hover_card,
            &self.update_status,
            self.starter_menu_open,
        );
        let action = match (pressed, released) {
            (Some(p), Some(r)) if p == r => p,
            _ => return None,
        };

        match action {
            HitAction::CloseWindow => Some(UiEvent::CloseRequested),
            HitAction::SwitchTab(t) => self.switch_tab(t),
            HitAction::HeaderAddVideo | HitAction::EmptyHeroAddVideo => {
                Some(UiEvent::AddVideoRequested)
            }
            HitAction::HeaderStarterHub => {
                self.starter_menu_open = !self.starter_menu_open;
                self.hover_action = None;
                None
            }
            HitAction::EmptyStarterSource(source) => Some(UiEvent::OpenStarterSource(source)),
            HitAction::PopoverStarterSource(source) => {
                self.starter_menu_open = false;
                self.hover_action = None;
                Some(UiEvent::OpenStarterSource(source))
            }
            HitAction::TogglePause => {
                if cfg.library.is_empty() {
                    None
                } else {
                    Some(UiEvent::TogglePauseRequested)
                }
            }
            HitAction::SidebarNextBtn | HitAction::DisplayNextWallpaper => {
                if cfg.library.len() >= 2 {
                    Some(UiEvent::NextWallpaperRequested)
                } else {
                    None
                }
            }
            HitAction::SidebarMuteBtn
            | HitAction::VolumeSpeakerMute
            | HitAction::DisplayQuickMuteBtn
            | HitAction::GeneralMuteToggle => Some(UiEvent::ToggleMuteRequested),
            HitAction::SelectWallpaper(id) => {
                cfg.active_id = Some(id);
                Some(UiEvent::ConfigChanged)
            }
            HitAction::RemoveWallpaper(id) => {
                cfg.remove_item(&id);
                self.rendered_hover_card = None;
                self.hover_action = None;
                if cfg.active_id.is_none() {
                    cfg.active_id = cfg.library.first().map(|w| w.id.clone());
                }
                let max_s = max_scroll_for(cfg.library.len());
                self.scroll_y = self.scroll_y.min(max_s);
                self.target_scroll_y = self.target_scroll_y.min(max_s);
                Some(UiEvent::ConfigChanged)
            }
            HitAction::VolumeSlider | HitAction::SpeedSlider | HitAction::DimmerSlider => None,
            HitAction::SpeedPreset(idx) => {
                if let Some(&rate) = SPEED_PRESETS.get(idx) {
                    cfg.playback_speed = clamp_playback_speed(rate);
                    Some(UiEvent::PlaybackSpeedCommitted)
                } else {
                    None
                }
            }
            HitAction::DimmerReset => {
                cfg.dimmer = 0.0;
                Some(UiEvent::DimmerCommitted)
            }
            HitAction::SetPlaylistInterval(mins) => {
                cfg.playlist_interval_mins = mins;
                Some(UiEvent::PlaylistSettingsChanged)
            }
            HitAction::TogglePlaylistShuffle => {
                cfg.playlist_shuffle = !cfg.playlist_shuffle;
                Some(UiEvent::PlaylistSettingsChanged)
            }
            HitAction::SetFit(fit) => {
                cfg.fit_mode = fit;
                Some(UiEvent::ConfigChanged)
            }
            HitAction::SetMonitor(target) => {
                cfg.monitor_target = target;
                Some(UiEvent::ConfigChanged)
            }
            HitAction::CycleDisplay => {
                let count = monitors.len();
                if count > 1 {
                    let next = match cfg.monitor_target {
                        MonitorTarget::Index(i) if i < count - 1 => i + 1,
                        _ => 0,
                    };
                    cfg.monitor_target = MonitorTarget::Index(next);
                    Some(UiEvent::ConfigChanged)
                } else {
                    None
                }
            }
            HitAction::ToggleAutoPauseMaximized => {
                cfg.pause_on_maximized = !cfg.pause_on_maximized;
                Some(UiEvent::ConfigChanged)
            }
            HitAction::ToggleAutoPauseFullscreen => {
                cfg.pause_on_fullscreen = !cfg.pause_on_fullscreen;
                Some(UiEvent::ConfigChanged)
            }
            HitAction::ToggleAutoPauseBattery => {
                cfg.pause_on_battery = !cfg.pause_on_battery;
                Some(UiEvent::ConfigChanged)
            }
            HitAction::ToggleStartup => {
                self.startup_enabled = !self.startup_enabled;
                Some(UiEvent::StartupToggled(self.startup_enabled))
            }
            HitAction::ToggleGlobalHotkeys => {
                cfg.global_hotkeys = !cfg.global_hotkeys;
                Some(UiEvent::GlobalHotkeysToggled(cfg.global_hotkeys))
            }
            HitAction::GeneralCheckUpdates => match self.update_status {
                UpdateStatus::Idle | UpdateStatus::UpToDate | UpdateStatus::Error(_) => {
                    Some(UiEvent::CheckForUpdates)
                }
                _ => None,
            },
            HitAction::GeneralInstallUpdate | HitAction::SidebarUpdatePill => {
                if matches!(
                    &self.update_status,
                    UpdateStatus::Available(info) if update_has_checksum(info)
                ) {
                    Some(UiEvent::InstallUpdate)
                } else {
                    None
                }
            }
            HitAction::GeneralAutoUpdateToggle => {
                cfg.auto_check_updates = !cfg.auto_check_updates;
                Some(UiEvent::ToggleAutoCheckUpdates(cfg.auto_check_updates))
            }
            HitAction::OpenConfigFolder => Some(UiEvent::OpenConfigFolder),
            HitAction::QuitApp => Some(UiEvent::QuitRequested),
        }
    }

    pub fn cancel_capture(&mut self) -> Option<UiEvent> {
        let committed = self.dragging_slider.take().map(DragSlider::committed_event);
        self.pressed_action = None;
        self.hover_action = None;
        self.rendered_hover_card = None;
        committed
    }
}

pub struct LibraryView {
    pub surface: CompositionSurface,
    pub input: InteractionState,
    pub ram_mb: f32,
    thumb_bitmaps: HashMap<String, ID2D1Bitmap1>,
    cached_library_sig: Vec<(String, String)>,
    missing_ids: HashSet<String>,
    last_missing_refresh: Instant,
    logo_bmp: ID2D1Bitmap1,
    icon_library_bmp: ID2D1Bitmap1,
    icon_display_bmp: ID2D1Bitmap1,
    icon_power_bmp: ID2D1Bitmap1,
    icon_settings_bmp: ID2D1Bitmap1,
    fmt_hero: IDWriteTextFormat,
    fmt_metric: IDWriteTextFormat,
    fmt_stage_title: IDWriteTextFormat,
    fmt_brand: IDWriteTextFormat,
    fmt_row_title: IDWriteTextFormat,
    fmt_fit_title: IDWriteTextFormat,
    fmt_nav: IDWriteTextFormat,
    fmt_cta: IDWriteTextFormat,
    fmt_card_name: IDWriteTextFormat,
    fmt_empty_sub: IDWriteTextFormat,
    fmt_body: IDWriteTextFormat,
    fmt_sub: IDWriteTextFormat,
    fmt_status: IDWriteTextFormat,
    fmt_pill: IDWriteTextFormat,
    fmt_right: IDWriteTextFormat,
    fmt_chip: IDWriteTextFormat,
    fmt_section: IDWriteTextFormat,
}

impl LibraryView {
    pub fn new(
        gfx: &GfxContext,
        hwnd: HWND,
        dpi_scale: f32,
        startup_enabled: bool,
        ram_mb: f32,
    ) -> windows::core::Result<Self> {
        let phys_w = ((BASE_W as f32) * dpi_scale).round() as u32;
        let phys_h = ((BASE_H as f32) * dpi_scale).round() as u32;
        let surface = CompositionSurface::new(gfx, hwnd, phys_w, phys_h, dpi_scale)?;

        let logo_bmp = surface.load_bitmap_from_bytes(gfx, LOGO_PNG)?;
        let icon_library_bmp = surface.load_bitmap_from_bytes(gfx, ICON_LIBRARY_PNG)?;
        let icon_display_bmp = surface.load_bitmap_from_bytes(gfx, ICON_DISPLAY_PNG)?;
        let icon_power_bmp = surface.load_bitmap_from_bytes(gfx, ICON_POWER_PNG)?;
        let icon_settings_bmp = surface.load_bitmap_from_bytes(gfx, ICON_SETTINGS_PNG)?;

        let disp = "Segoe UI Variable Display";
        let text = "Segoe UI Variable Text";
        let fmt_hero = gfx.create_ui_text_format(
            disp,
            19.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_metric = gfx.create_ui_text_format(
            disp,
            18.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_stage_title = gfx.create_ui_text_format(
            disp,
            16.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_brand = gfx.create_ui_text_format(
            disp,
            15.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_row_title = gfx.create_ui_text_format(
            text,
            13.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_fit_title = gfx.create_ui_text_format(
            text,
            13.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_nav = gfx.create_ui_text_format(
            text,
            13.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_cta = gfx.create_ui_text_format(
            text,
            13.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_card_name = gfx.create_ui_text_format(
            text,
            12.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_empty_sub = gfx.create_ui_text_format(
            text,
            12.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_body = gfx.create_ui_text_format(
            text,
            12.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_sub = gfx.create_ui_text_format(
            text,
            11.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_status = gfx.create_ui_text_format(
            text,
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let fmt_pill = gfx.create_ui_text_format(
            text,
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_right = gfx.create_ui_text_format(
            text,
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;
        let fmt_chip = gfx.create_ui_text_format(
            text,
            11.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        let fmt_section = gfx.create_ui_text_format(
            text,
            10.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        Ok(Self {
            surface,
            input: InteractionState::new(startup_enabled),
            ram_mb,
            thumb_bitmaps: HashMap::new(),
            cached_library_sig: Vec::new(),
            missing_ids: HashSet::new(),
            last_missing_refresh: Instant::now(),
            logo_bmp,
            icon_library_bmp,
            icon_display_bmp,
            icon_power_bmp,
            icon_settings_bmp,
            fmt_hero,
            fmt_metric,
            fmt_stage_title,
            fmt_brand,
            fmt_row_title,
            fmt_fit_title,
            fmt_nav,
            fmt_cta,
            fmt_card_name,
            fmt_empty_sub,
            fmt_body,
            fmt_sub,
            fmt_status,
            fmt_pill,
            fmt_right,
            fmt_chip,
            fmt_section,
        })
    }

    pub fn resize_scale(
        &mut self,
        gfx: &GfxContext,
        phys_w: u32,
        phys_h: u32,
        new_scale: f32,
    ) -> std::result::Result<(), String> {
        self.surface
            .resize(gfx, phys_w.max(2), phys_h.max(2), new_scale)
            .map_err(|err| format!("Resize UI surface: {err}"))
    }

    pub fn tab(&self) -> Tab {
        self.input.tab
    }

    pub fn starter_menu_open(&self) -> bool {
        self.input.starter_menu_open
    }

    pub fn switch_tab(&mut self, tab: Tab, library: &[WallpaperItem]) -> Option<UiEvent> {
        let ev = self.input.switch_tab(tab);
        if tab == Tab::Library {
            self.refresh_missing_files(library);
        }
        ev
    }

    pub fn is_animating(&self) -> bool {
        self.input.is_animating()
    }

    pub fn tick_scroll(&mut self, item_count: usize) -> bool {
        self.input.tick_scroll(item_count)
    }

    pub fn on_wheel(&mut self, delta: i16, item_count: usize) {
        self.input.on_wheel(delta, item_count);
    }

    pub fn on_mouse_move(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        self.input.on_mouse_move(px, py, cfg, monitors)
    }

    pub fn on_mouse_down(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        self.input.on_mouse_down(px, py, cfg, monitors)
    }

    pub fn on_mouse_up(
        &mut self,
        px: f32,
        py: f32,
        cfg: &mut AppConfig,
        monitors: &[MonitorInfo],
    ) -> Option<UiEvent> {
        let prev_tab = self.input.tab;
        let prev_ids: Vec<String> = cfg.library.iter().map(|i| i.id.clone()).collect();
        let ev = self.input.on_mouse_up(px, py, cfg, monitors);
        if self.input.tab == Tab::Library && prev_tab != Tab::Library {
            self.refresh_missing_files(&cfg.library);
        }
        if cfg.library.len() < prev_ids.len() {
            let live: HashSet<&str> = cfg.library.iter().map(|i| i.id.as_str()).collect();
            self.thumb_bitmaps.retain(|id, _| live.contains(id.as_str()));
            self.missing_ids.retain(|id| live.contains(id.as_str()));
        }
        ev
    }

    pub fn cancel_capture(&mut self) -> Option<UiEvent> {
        self.input.cancel_capture()
    }

    pub fn dismiss_popover(&mut self) -> bool {
        self.input.dismiss_popover()
    }

    /// Refreshes the cached file-existence map unconditionally and returns whether anything changed.
    pub fn refresh_missing_files(&mut self, library: &[WallpaperItem]) -> bool {
        let mut next_sig = Vec::with_capacity(library.len());
        let mut next_missing = HashSet::new();
        for item in library {
            next_sig.push((item.id.clone(), item.path.clone()));
            let p = Path::new(&item.path);
            if !crate::sys::thumbnails::is_local_video_path(p) || !p.exists() {
                next_missing.insert(item.id.clone());
            }
        }
        let changed = next_missing != self.missing_ids || next_sig != self.cached_library_sig;
        self.cached_library_sig = next_sig;
        self.missing_ids = next_missing;
        self.last_missing_refresh = Instant::now();
        changed
    }

    /// Refreshes the cached file-existence map every ~2s while on the Library tab.
    pub fn refresh_missing_files_if_due(&mut self, library: &[WallpaperItem]) -> bool {
        if self.input.tab != Tab::Library
            || self.last_missing_refresh.elapsed() < Duration::from_secs(2)
        {
            return false;
        }
        let prev = self.missing_ids.clone();
        self.refresh_missing_files(library);
        self.missing_ids != prev
    }

    /// Refreshes the cached file-existence map only when the library list changes (never stats per frame).
    fn sync_missing_cache(&mut self, library: &[WallpaperItem]) {
        let changed = self.cached_library_sig.len() != library.len()
            || self
                .cached_library_sig
                .iter()
                .zip(library.iter())
                .any(|((id, path), item)| id != &item.id || path != &item.path);
        if changed {
            self.refresh_missing_files(library);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        gfx: &GfxContext,
        cfg: &AppConfig,
        monitors: &[MonitorInfo],
        playback: PlaybackState,
        thumbs: &ThumbnailLoader,
        update_status: &UpdateStatus,
        hotkey_state: HotkeyState,
    ) -> std::result::Result<(), String> {
        self.sync_missing_cache(&cfg.library);
        self.input.update_status = update_status.clone();
        let layout = compute_layout(self.input.tab, monitors.len() > 1);
        self.surface.begin_draw()?;

        let shell = rect_f(0.0, 0.0, BASE_W as f32, BASE_H as f32);
        let clipped = self.surface.push_rounded_clip(shell, CORNER_RADIUS);

        // Two-layer smoked-glass shell
        self.surface
            .fill_rounded_rect(rect_f(0.0, 0.0, SIDEBAR_W, BASE_H as f32), 0.0, SIDEBAR_GLASS);
        self.surface.fill_rounded_rect(
            rect_f(SIDEBAR_W, 0.0, BASE_W as f32 - SIDEBAR_W, BASE_H as f32),
            0.0,
            STAGE_GLASS,
        );
        self.surface
            .draw_line(200.5, 0.0, 200.5, BASE_H as f32, 1.0, PANE_DIVIDER);

        self.render_sidebar(&layout, cfg, playback, update_status);
        self.render_stage_header(&layout, cfg.library.is_empty());

        match self.input.tab {
            Tab::Library => {
                self.render_library_tab(gfx, &layout, cfg, playback, thumbs);
                if self.input.starter_menu_open {
                    self.render_starter_popover(&layout);
                }
            }
            Tab::Display => {
                self.input.rendered_hover_card = None;
                self.render_display_tab(&layout, cfg, monitors);
            }
            Tab::Performance => {
                self.input.rendered_hover_card = None;
                self.render_performance_tab(&layout, cfg, playback);
            }
            Tab::General => {
                self.input.rendered_hover_card = None;
                self.render_general_tab(&layout, cfg, update_status, hotkey_state);
            }
        }

        if clipped {
            self.surface.pop_rounded_clip();
        }

        // Inset 1px specular outer rim + subtle top bevel glint
        self.surface.stroke_rounded_rect(
            rect_f(0.5, 0.5, BASE_W as f32 - 1.0, BASE_H as f32 - 1.0),
            CORNER_RADIUS - 0.5,
            1.0,
            (1.0, 1.0, 1.0, 0.14),
        );
        self.surface
            .draw_line(18.0, 1.0, BASE_W as f32 - 18.0, 1.0, 1.0, (1.0, 1.0, 1.0, 0.06));

        self.surface.end_draw()
    }

    fn render_sidebar(
        &self,
        layout: &LayoutSnapshot,
        cfg: &AppConfig,
        playback: PlaybackState,
        update_status: &UpdateStatus,
    ) {
        let s = &self.surface;

        // Brand lockup (y: 16..56)
        s.fill_radial_glow(
            34.0,
            34.0,
            28.0,
            28.0,
            (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.14),
            (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.0),
        );
        s.draw_bitmap(&self.logo_bmp, rect_f(16.0, 16.0, 36.0, 36.0), 1.0);
        s.draw_text(
            "ChalzWall",
            &self.fmt_brand,
            rect_f(60.0, 15.0, 128.0, 22.0),
            TEXT_HERO,
        );
        let ver_pill = rect_f(60.0, 37.0, 68.0, 17.0);
        s.fill_rounded_rect(ver_pill, 8.5, (1.0, 1.0, 1.0, 0.065));
        s.stroke_rounded_rect(ver_pill, 8.5, 1.0, (1.0, 1.0, 1.0, 0.10));
        s.draw_text(
            concat!("v", env!("CARGO_PKG_VERSION")),
            &self.fmt_chip,
            ver_pill,
            TEXT_MUTED,
        );

        // 4 Navigation tabs
        let nav_meta = [
            (Tab::Library, "Library", &self.icon_library_bmp),
            (Tab::Display, "Display", &self.icon_display_bmp),
            (Tab::Performance, "Performance", &self.icon_power_bmp),
            (Tab::General, "General", &self.icon_settings_bmp),
        ];
        for ((_, r), (tab, label, icon)) in layout.nav_rects.iter().zip(nav_meta.iter()) {
            let active = self.input.tab == *tab;
            let hovered = self.input.hover_action == Some(HitAction::SwitchTab(*tab));
            if active {
                s.fill_rounded_rect(*r, 10.0, NAV_ACTIVE_FILL);
                s.stroke_rounded_rect(*r, 10.0, 1.0, (1.0, 1.0, 1.0, 0.14));
            } else if hovered {
                s.fill_rounded_rect(*r, 10.0, (1.0, 1.0, 1.0, 0.055));
            }

            let icon_rect = rect_f(22.0, r.top + 8.0, 22.0, 22.0);
            s.draw_bitmap(icon, icon_rect, if active || hovered { 1.0 } else { 0.78 });

            s.draw_text(
                label,
                &self.fmt_nav,
                rect_f(52.0, r.top, 124.0, 38.0),
                if active { TEXT_HERO } else { TEXT_MUTED },
            );
        }

        // Contextual Sidebar Update Pill (above Bottom Docked Telemetry Card)
        self.render_sidebar_update_pill(layout.sidebar_update_pill_rect, update_status);

        // Bottom docked playback & telemetry card
        let dock = layout.dock_card_rect;
        s.fill_rounded_rect(dock, 12.0, (0.035, 0.040, 0.050, 0.78));
        s.stroke_rounded_rect(dock, 12.0, 1.0, (1.0, 1.0, 1.0, 0.11));

        let (dot_col, status_label) = match playback {
            PlaybackState::Playing => (GREEN_PLAYING, "Playing"),
            PlaybackState::Stopped => (ICY_CYAN, "Ready"),
            PlaybackState::PausedManual => (SLATE_PAUSED, "Paused"),
            PlaybackState::PausedAuto(_) => (AMBER_AUTO, "Auto-Paused"),
            PlaybackState::Error => (CORAL_ERR, "Error"),
        };
        s.fill_ellipse(24.0, 484.0, 6.5, 6.5, (dot_col.0, dot_col.1, dot_col.2, 0.18));
        s.fill_ellipse(24.0, 484.0, 3.5, 3.5, (dot_col.0, dot_col.1, dot_col.2, 1.0));
        s.draw_text(
            status_label,
            &self.fmt_status,
            rect_f(34.0, 474.0, 84.0, 20.0),
            (dot_col.0, dot_col.1, dot_col.2, 0.96),
        );
        let ram_text = format!("{:.1} MB", self.ram_mb);
        s.draw_text(
            &ram_text,
            &self.fmt_right,
            rect_f(114.0, 474.0, 64.0, 20.0),
            TEXT_MUTED,
        );

        s.draw_line(22.0, 500.0, 178.0, 500.0, 1.0, (1.0, 1.0, 1.0, 0.08));

        // Transport row: Play/Pause + Next Wallpaper + Mute/Unmute pills
        let empty = cfg.library.is_empty();
        let can_next = cfg.library.len() >= 2;
        let play_r = layout.play_btn_rect;
        let play_hover = !empty && self.input.hover_action == Some(HitAction::TogglePause);
        let play_press = !empty && self.input.pressed_action == Some(HitAction::TogglePause);
        let play_bg = if empty {
            (1.0, 1.0, 1.0, 0.03)
        } else if play_press {
            (1.0, 1.0, 1.0, 0.16)
        } else if play_hover {
            (1.0, 1.0, 1.0, 0.11)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(play_r, 8.0, play_bg);
        s.stroke_rounded_rect(
            play_r,
            8.0,
            1.0,
            (1.0, 1.0, 1.0, if empty { 0.05 } else { 0.11 }),
        );

        let pcx = (play_r.left + play_r.right) * 0.5;
        let pcy = (play_r.top + play_r.bottom) * 0.5;
        let play_alpha = if empty { 0.35 } else { 0.95 };
        let play_icon_col = (0.93, 0.95, 0.98, play_alpha);
        let show_play = cfg.paused_manual || playback != PlaybackState::Playing;
        if show_play {
            s.fill_triangle(
                (pcx - 4.0, pcy - 5.5),
                (pcx - 4.0, pcy + 5.5),
                (pcx + 5.5, pcy),
                play_icon_col,
            );
        } else {
            s.fill_rounded_rect(rect_f(pcx - 4.5, pcy - 5.0, 3.0, 10.0), 1.0, play_icon_col);
            s.fill_rounded_rect(rect_f(pcx + 1.5, pcy - 5.0, 3.0, 10.0), 1.0, play_icon_col);
        }

        let next_r = layout.next_btn_rect;
        let next_hover = can_next && self.input.hover_action == Some(HitAction::SidebarNextBtn);
        let next_press = can_next && self.input.pressed_action == Some(HitAction::SidebarNextBtn);
        let next_bg = if !can_next {
            (1.0, 1.0, 1.0, 0.03)
        } else if next_press {
            (1.0, 1.0, 1.0, 0.16)
        } else if next_hover {
            (1.0, 1.0, 1.0, 0.11)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(next_r, 8.0, next_bg);
        s.stroke_rounded_rect(
            next_r,
            8.0,
            1.0,
            (1.0, 1.0, 1.0, if can_next { 0.11 } else { 0.05 }),
        );
        let ncx = (next_r.left + next_r.right) * 0.5;
        let ncy = (next_r.top + next_r.bottom) * 0.5;
        let next_col = (0.93, 0.95, 0.98, if can_next { 0.95 } else { 0.32 });
        s.fill_triangle(
            (ncx - 5.5, ncy - 5.0),
            (ncx - 5.5, ncy + 5.0),
            (ncx + 2.0, ncy),
            next_col,
        );
        s.fill_rounded_rect(rect_f(ncx + 3.0, ncy - 5.0, 2.4, 10.0), 1.0, next_col);

        let mute_r = layout.mute_btn_rect;
        let mute_hover = self.input.hover_action == Some(HitAction::SidebarMuteBtn);
        let mute_press = self.input.pressed_action == Some(HitAction::SidebarMuteBtn);
        let mute_bg = if mute_press {
            (1.0, 1.0, 1.0, 0.16)
        } else if mute_hover {
            (1.0, 1.0, 1.0, 0.11)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(mute_r, 8.0, mute_bg);
        s.stroke_rounded_rect(mute_r, 8.0, 1.0, (1.0, 1.0, 1.0, 0.11));
        let sp_col = if cfg.muted {
            TEXT_MUTED
        } else {
            (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.96)
        };
        let mcx = (mute_r.left + mute_r.right) * 0.5;
        let mcy = (mute_r.top + mute_r.bottom) * 0.5;
        s.draw_speaker_icon(
            mcx - 7.5,
            mcy,
            if cfg.muted { 0.0 } else { 0.8 },
            cfg.muted,
            sp_col,
        );
    }

    fn render_sidebar_update_pill(&self, r: D2D_RECT_F, update_status: &UpdateStatus) {
        let s = &self.surface;
        let cy = (r.top + r.bottom) * 0.5;
        let text_r = rect_f(r.left + 26.0, r.top, r.right - r.left - 34.0, r.bottom - r.top);

        match update_status {
            UpdateStatus::Available(info) if update_has_checksum(info) => {
                let hover = self.input.hover_action == Some(HitAction::SidebarUpdatePill);
                let press = self.input.pressed_action == Some(HitAction::SidebarUpdatePill);
                let bg = if press {
                    (0.045, 0.115, 0.185, 0.92)
                } else if hover {
                    (0.075, 0.175, 0.275, 0.90)
                } else {
                    (0.055, 0.135, 0.215, 0.84)
                };
                let rim_alpha = if hover { 0.85 } else { 0.65 };
                s.fill_rounded_rect(r, 10.0, bg);
                s.stroke_rounded_rect(
                    r,
                    10.0,
                    1.0,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, rim_alpha),
                );
                s.fill_ellipse(
                    r.left + 15.0,
                    cy,
                    6.0,
                    6.0,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.24),
                );
                s.fill_ellipse(
                    r.left + 15.0,
                    cy,
                    3.2,
                    3.2,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 1.0),
                );
                let label = format!("Update · v{}", info.version);
                s.draw_text(&label, &self.fmt_status, text_r, (0.847, 0.965, 1.0, 0.98));
            }
            UpdateStatus::Downloading(_) | UpdateStatus::Installing(_) => {
                s.fill_rounded_rect(r, 10.0, (0.045, 0.095, 0.150, 0.72));
                s.stroke_rounded_rect(
                    r,
                    10.0,
                    1.0,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.30),
                );
                s.fill_ellipse(
                    r.left + 15.0,
                    cy,
                    6.0,
                    6.0,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.12),
                );
                s.fill_ellipse(
                    r.left + 15.0,
                    cy,
                    3.0,
                    3.0,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.60),
                );
                let label = if matches!(update_status, UpdateStatus::Downloading(_)) {
                    "Downloading..."
                } else {
                    "Restarting..."
                };
                s.draw_text(label, &self.fmt_status, text_r, (0.760, 0.890, 0.965, 0.80));
            }
            UpdateStatus::Idle
            | UpdateStatus::Checking
            | UpdateStatus::UpToDate
            | UpdateStatus::Available(_)
            | UpdateStatus::Error(_) => {}
        }
    }

    fn render_stage_header(&self, layout: &LayoutSnapshot, library_empty: bool) {
        let s = &self.surface;
        let title = match self.input.tab {
            Tab::Library => "Library",
            Tab::Display => "Display & Audio",
            Tab::Performance => "Performance",
            Tab::General => "General",
        };
        s.draw_text(
            title,
            &self.fmt_stage_title,
            rect_f(STAGE_X, 10.0, 260.0, 28.0),
            TEXT_HERO,
        );

        if let Some(starter_r) = layout.header_starter_btn_rect {
            let open = self.input.starter_menu_open;
            let hover = self.input.hover_action == Some(HitAction::HeaderStarterHub);
            let press = self.input.pressed_action == Some(HitAction::HeaderStarterHub);
            let bg = if press {
                (1.0, 1.0, 1.0, 0.16)
            } else if open {
                (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.18)
            } else if hover {
                (1.0, 1.0, 1.0, 0.12)
            } else {
                (1.0, 1.0, 1.0, 0.065)
            };
            s.fill_rounded_rect(starter_r, 8.5, bg);
            s.stroke_rounded_rect(
                starter_r,
                8.5,
                1.0,
                if open {
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.55)
                } else {
                    (1.0, 1.0, 1.0, 0.11)
                },
            );
            s.draw_text(
                "Get Free 4K",
                &self.fmt_pill,
                starter_r,
                if open {
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
                } else {
                    TEXT_HERO
                },
            );
        }

        if let Some(add_r) = layout.header_add_btn_rect {
            let hover = self.input.hover_action == Some(HitAction::HeaderAddVideo);
            let press = self.input.pressed_action == Some(HitAction::HeaderAddVideo);
            if !library_empty {
                let bg = if press {
                    PLATINUM_PRESS
                } else if hover {
                    PLATINUM_HOVER
                } else {
                    PLATINUM_FILL
                };
                s.fill_rounded_rect(add_r, 8.5, bg);
                s.draw_text("+ Add Video", &self.fmt_pill, add_r, OBSIDIAN_INK);
            } else {
                let bg = if press {
                    (1.0, 1.0, 1.0, 0.16)
                } else if hover {
                    (1.0, 1.0, 1.0, 0.12)
                } else {
                    (1.0, 1.0, 1.0, 0.07)
                };
                s.fill_rounded_rect(add_r, 8.5, bg);
                s.stroke_rounded_rect(add_r, 8.5, 1.0, (1.0, 1.0, 1.0, 0.12));
                s.draw_text("+ Add Video", &self.fmt_pill, add_r, TEXT_HERO);
            }
        }

        // Circular close button
        let c_r = layout.close_rect;
        let c_hover = self.input.hover_action == Some(HitAction::CloseWindow);
        let c_press = self.input.pressed_action == Some(HitAction::CloseWindow);
        let c_bg = if c_press {
            (0.90, 0.30, 0.32, 0.36)
        } else if c_hover {
            (1.0, 1.0, 1.0, 0.13)
        } else {
            (1.0, 1.0, 1.0, 0.06)
        };
        let cx = (c_r.left + c_r.right) * 0.5;
        let cy = (c_r.top + c_r.bottom) * 0.5;
        s.fill_ellipse(cx, cy, 14.0, 14.0, c_bg);
        s.stroke_ellipse(cx, cy, 14.0, 14.0, 1.0, (1.0, 1.0, 1.0, 0.10));
        let x_col = if c_hover { TEXT_HERO } else { TEXT_MUTED };
        s.draw_line(cx - 4.0, cy - 4.0, cx + 4.0, cy + 4.0, 1.5, x_col);
        s.draw_line(cx + 4.0, cy - 4.0, cx - 4.0, cy + 4.0, 1.5, x_col);

        s.draw_line(
            STAGE_X,
            HEADER_H,
            BASE_W as f32 - 28.0,
            HEADER_H,
            1.0,
            (1.0, 1.0, 1.0, 0.055),
        );
    }

    fn render_library_tab(
        &mut self,
        gfx: &GfxContext,
        layout: &LayoutSnapshot,
        cfg: &AppConfig,
        playback: PlaybackState,
        thumbs: &ThumbnailLoader,
    ) {
        if cfg.library.is_empty() {
            self.input.rendered_hover_card = None;
            let s = &self.surface;
            // Smooth radial studio glow behind mascot
            s.fill_radial_glow(
                530.0,
                114.0,
                104.0,
                72.0,
                (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.16),
                (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.0),
            );

            s.draw_bitmap(&self.logo_bmp, rect_f(498.0, 82.0, 64.0, 64.0), 1.0);
            s.draw_text(
                "Your desktop, alive.",
                &self.fmt_hero,
                rect_f(330.0, 156.0, 400.0, 28.0),
                TEXT_HERO,
            );
            s.draw_text(
                "Drop an MP4, WebM, or MOV anywhere here — hardware DXVA decoded.",
                &self.fmt_empty_sub,
                rect_f(290.0, 188.0, 480.0, 20.0),
                TEXT_MUTED,
            );

            let cta = layout.empty_cta_rect;
            let cta_hover = self.input.hover_action == Some(HitAction::EmptyHeroAddVideo);
            let cta_press = self.input.pressed_action == Some(HitAction::EmptyHeroAddVideo);
            let cta_bg = if cta_press {
                PLATINUM_PRESS
            } else if cta_hover {
                PLATINUM_HOVER
            } else {
                PLATINUM_FILL
            };
            s.fill_rounded_rect(cta, 10.0, cta_bg);
            s.draw_text("+ Add Video", &self.fmt_cta, cta, OBSIDIAN_INK);

            let chips = [
                (rect_f(387.0, 272.0, 100.0, 22.0), "Hardware DXVA"),
                (rect_f(495.0, 272.0, 82.0, 22.0), "Auto-Pause"),
                (rect_f(585.0, 272.0, 88.0, 22.0), "Zero-Idle UI"),
            ];
            for (chip_r, chip_text) in chips {
                s.fill_rounded_rect(chip_r, 11.0, (1.0, 1.0, 1.0, 0.045));
                s.stroke_rounded_rect(chip_r, 11.0, 1.0, (1.0, 1.0, 1.0, 0.09));
                s.draw_text(chip_text, &self.fmt_chip, chip_r, TEXT_MUTED);
            }

            // Curated Free 4K Wallpapers Starter Hub Card
            let hub = layout.empty_starter_card_rect;
            s.fill_rounded_rect(hub, 14.0, CARD_BG);
            s.stroke_rounded_rect(hub, 14.0, 1.0, CARD_BORDER);
            s.draw_text(
                "Get Free 4K Wallpapers",
                &self.fmt_row_title,
                rect_f(hub.left + 20.0, hub.top + 14.0, 250.0, 22.0),
                TEXT_HERO,
            );
            s.draw_text(
                "Opens in browser · Zero background traffic",
                &self.fmt_right,
                rect_f(hub.right - 290.0, hub.top + 15.0, 270.0, 20.0),
                TEXT_SUBTLE,
            );

            for (source, r) in &layout.empty_starter_rects {
                let hover = self.input.hover_action == Some(HitAction::EmptyStarterSource(*source));
                let press =
                    self.input.pressed_action == Some(HitAction::EmptyStarterSource(*source));
                let bg = if press {
                    (1.0, 1.0, 1.0, 0.12)
                } else if hover {
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.09)
                } else {
                    (0.032, 0.036, 0.044, 0.72)
                };
                let rim = if hover {
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.55)
                } else {
                    (1.0, 1.0, 1.0, 0.09)
                };
                s.fill_rounded_rect(*r, 10.0, bg);
                s.stroke_rounded_rect(*r, 10.0, 1.0, rim);

                s.fill_ellipse(
                    r.left + 18.0,
                    r.top + 22.0,
                    3.5,
                    3.5,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, if hover { 1.0 } else { 0.75 }),
                );
                s.draw_text(
                    source.title(),
                    &self.fmt_card_name,
                    rect_f(r.left + 28.0, r.top + 12.0, r.right - r.left - 38.0, 20.0),
                    TEXT_HERO,
                );
                s.draw_text(
                    source.subtitle(),
                    &self.fmt_sub,
                    rect_f(r.left + 14.0, r.top + 40.0, r.right - r.left - 28.0, 18.0),
                    TEXT_MUTED,
                );
                let domain_label = format!("{}  ↗", source.domain());
                s.draw_text(
                    &domain_label,
                    &self.fmt_status,
                    rect_f(r.left + 14.0, r.bottom - 28.0, r.right - r.left - 28.0, 18.0),
                    if hover {
                        (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
                    } else {
                        TEXT_SUBTLE
                    },
                );
            }
            return;
        }

        self.surface.push_axis_clip(layout.gallery_clip_rect);
        let mut painted_hover_card = None;

        for (idx, item) in cfg.library.iter().enumerate() {
            let (card, remove_rect) = card_rects_at(idx, self.input.scroll_y);
            if card.bottom < GALLERY_TOP - 8.0 || card.top > GALLERY_BOTTOM + 8.0 {
                continue;
            }

            let is_active = cfg.active_id.as_deref() == Some(item.id.as_str());
            let is_hovered = matches!(
                &self.input.hover_action,
                Some(HitAction::SelectWallpaper(id)) | Some(HitAction::RemoveWallpaper(id))
                    if id == &item.id
            );

            if !self.thumb_bitmaps.contains_key(&item.id) {
                if let Some(raw) = thumbs.get_async(&item.path) {
                    if let Ok(bmp) = self.surface.load_bitmap_from_bgra(
                        gfx,
                        raw.width,
                        raw.height,
                        &raw.bgra,
                    ) {
                        self.thumb_bitmaps.insert(item.id.clone(), bmp);
                    }
                }
            }

            let card_clipped = self.surface.push_rounded_clip(card, 12.0);
            self.surface
                .fill_rounded_rect(card, 0.0, (0.075, 0.082, 0.105, 0.96));

            if let Some(bmp) = self.thumb_bitmaps.get(&item.id) {
                self.surface.draw_bitmap_cover_rounded(bmp, card, 0.0, 1.0);
            } else {
                let cx = (card.left + card.right) * 0.5;
                let cy = (card.top + card.bottom) * 0.5 - 8.0;
                self.surface.stroke_rounded_rect(
                    rect_f(cx - 18.0, cy - 12.0, 36.0, 24.0),
                    4.0,
                    1.4,
                    (1.0, 1.0, 1.0, 0.22),
                );
                self.surface.fill_triangle(
                    (cx - 4.0, cy - 5.5),
                    (cx - 4.0, cy + 5.5),
                    (cx + 6.0, cy),
                    (1.0, 1.0, 1.0, 0.28),
                );
            }

            // Bottom linear-gradient scrim for clean filename legibility
            self.surface.fill_vertical_gradient_rounded(
                rect_f(card.left, card.bottom - 52.0, CARD_W, 52.0),
                0.0,
                (0.035, 0.040, 0.052, 0.0),
                (0.035, 0.040, 0.052, 0.86),
            );

            if is_hovered {
                self.surface
                    .fill_rounded_rect(card, 0.0, (1.0, 1.0, 1.0, 0.035));
            }
            if card_clipped {
                self.surface.pop_rounded_clip();
            }

            // Card rim
            if is_active {
                self.surface.stroke_rounded_rect(
                    card,
                    12.0,
                    1.5,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.96),
                );
            } else {
                self.surface.stroke_rounded_rect(
                    card,
                    12.0,
                    1.0,
                    if is_hovered {
                        (1.0, 1.0, 1.0, 0.22)
                    } else {
                        CARD_BORDER
                    },
                );
            }

            // Top-left frosted Active badge
            let mut badge_right = card.left + 10.0;
            if is_active {
                let badge = rect_f(card.left + 10.0, card.top + 10.0, 58.0, 22.0);
                self.surface
                    .fill_rounded_rect(badge, 11.0, (0.04, 0.07, 0.13, 0.82));
                self.surface.stroke_rounded_rect(
                    badge,
                    11.0,
                    1.0,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.60),
                );
                self.surface.fill_ellipse(
                    badge.left + 11.0,
                    badge.top + 11.0,
                    3.0,
                    3.0,
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 1.0),
                );
                self.surface.draw_text(
                    "Active",
                    &self.fmt_pill,
                    rect_f(badge.left + 14.0, badge.top, badge.right - badge.left - 18.0, 22.0),
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98),
                );
                badge_right = badge.right + 6.0;
            }

            // Missing file or active decode error badge (uses cached existence map)
            let is_missing = self.missing_ids.contains(&item.id);
            let is_decode_err = is_active && playback == PlaybackState::Error;
            if is_decode_err || is_missing {
                let (err_text, err_col, err_w) = if is_missing {
                    ("Missing File", AMBER_AUTO, 82.0)
                } else {
                    ("Decode Error", CORAL_ERR, 86.0)
                };
                let err_badge = rect_f(badge_right, card.top + 10.0, err_w, 22.0);
                self.surface
                    .fill_rounded_rect(err_badge, 11.0, (0.08, 0.04, 0.05, 0.86));
                self.surface.stroke_rounded_rect(
                    err_badge,
                    11.0,
                    1.0,
                    (err_col.0, err_col.1, err_col.2, 0.65),
                );
                self.surface.draw_text(
                    err_text,
                    &self.fmt_pill,
                    err_badge,
                    (err_col.0, err_col.1, err_col.2, 0.98),
                );
            }

            // Hover-revealed circular remove (x) button
            if is_hovered {
                painted_hover_card = Some(idx);
                let rm_hover =
                    self.input.hover_action == Some(HitAction::RemoveWallpaper(item.id.clone()));
                let rx = (remove_rect.left + remove_rect.right) * 0.5;
                let ry = (remove_rect.top + remove_rect.bottom) * 0.5;
                self.surface.fill_ellipse(
                    rx,
                    ry,
                    11.0,
                    11.0,
                    if rm_hover {
                        (0.88, 0.26, 0.28, 0.92)
                    } else {
                        (0.05, 0.06, 0.08, 0.82)
                    },
                );
                self.surface
                    .stroke_ellipse(rx, ry, 11.0, 11.0, 1.0, (1.0, 1.0, 1.0, 0.18));
                let col = (0.96, 0.97, 0.99, 0.95);
                self.surface
                    .draw_line(rx - 3.3, ry - 3.3, rx + 3.3, ry + 3.3, 1.4, col);
                self.surface
                    .draw_line(rx + 3.3, ry - 3.3, rx - 3.3, ry + 3.3, 1.4, col);
            }

            // Single-line ellipsized filename
            let label = display_name(item);
            self.surface.draw_text(
                &label,
                &self.fmt_card_name,
                rect_f(card.left + 12.0, card.bottom - 30.0, CARD_W - 24.0, 22.0),
                TEXT_HERO,
            );
        }

        self.input.rendered_hover_card = painted_hover_card;
        self.surface.pop_axis_clip();

        // Thin 4px pill scrollbar when scrollable
        let max_s = max_scroll_for(cfg.library.len());
        if max_s > 0.5 {
            let track_top = GALLERY_TOP + 2.0;
            let track_h = (GALLERY_BOTTOM - GALLERY_TOP) - 4.0;
            let total_h = track_h + max_s;
            let thumb_h = (track_h * (track_h / total_h)).max(28.0);
            let frac = (self.input.scroll_y / max_s).clamp(0.0, 1.0);
            let thumb_y = track_top + (track_h - thumb_h) * frac;
            self.surface.fill_rounded_rect(
                rect_f(842.0, thumb_y, 4.0, thumb_h),
                2.0,
                (1.0, 1.0, 1.0, 0.24),
            );
        }
    }

    fn render_starter_popover(&self, layout: &LayoutSnapshot) {
        let s = &self.surface;
        let pop = layout.starter_popover_rect;
        // Soft drop shadow
        s.fill_rounded_rect(
            rect_f(pop.left - 2.0, pop.top + 4.0, pop.right - pop.left + 4.0, pop.bottom - pop.top + 4.0),
            14.0,
            (0.0, 0.0, 0.0, 0.45),
        );
        s.fill_rounded_rect(pop, 12.0, (0.048, 0.052, 0.064, 0.98));
        s.stroke_rounded_rect(pop, 12.0, 1.0, (1.0, 1.0, 1.0, 0.16));

        s.draw_text(
            "GET FREE 4K WALLPAPERS",
            &self.fmt_section,
            rect_f(pop.left + 12.0, pop.top + 10.0, pop.right - pop.left - 24.0, 16.0),
            TEXT_SUBTLE,
        );

        for (source, r) in &layout.starter_popover_item_rects {
            let hover = self.input.hover_action == Some(HitAction::PopoverStarterSource(*source));
            let press =
                self.input.pressed_action == Some(HitAction::PopoverStarterSource(*source));
            if press {
                s.fill_rounded_rect(*r, 8.0, (1.0, 1.0, 1.0, 0.14));
            } else if hover {
                s.fill_rounded_rect(*r, 8.0, (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.12));
                s.stroke_rounded_rect(
                    *r,
                    8.0,
                    1.0,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.45),
                );
            } else {
                s.fill_rounded_rect(*r, 8.0, (1.0, 1.0, 1.0, 0.035));
            }

            s.draw_text(
                source.title(),
                &self.fmt_card_name,
                rect_f(r.left + 10.0, r.top + 4.0, r.right - r.left - 40.0, 18.0),
                TEXT_HERO,
            );
            s.draw_text(
                source.subtitle(),
                &self.fmt_sub,
                rect_f(r.left + 10.0, r.top + 21.0, r.right - r.left - 40.0, 16.0),
                TEXT_MUTED,
            );
            s.draw_text(
                "↗",
                &self.fmt_right,
                rect_f(r.right - 26.0, r.top, 16.0, r.bottom - r.top),
                if hover {
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
                } else {
                    TEXT_SUBTLE
                },
            );
        }
    }

    fn render_display_tab(
        &self,
        layout: &LayoutSnapshot,
        cfg: &AppConfig,
        monitors: &[MonitorInfo],
    ) {
        let s = &self.surface;

        self.draw_section_label("AUDIO & PLAYBACK", 56.0);
        let ac = layout.audio_card_rect;
        s.fill_rounded_rect(ac, 12.0, CARD_BG);
        s.stroke_rounded_rect(ac, 12.0, 1.0, CARD_BORDER);

        // Row 1: Volume (y: 72..124)
        s.draw_text(
            "Wallpaper Volume",
            &self.fmt_row_title,
            rect_f(246.0, 79.0, 166.0, 19.0),
            TEXT_HERO,
        );
        s.draw_text(
            "Hardware audio stream",
            &self.fmt_sub,
            rect_f(246.0, 99.0, 166.0, 17.0),
            TEXT_MUTED,
        );

        let cap = layout.volume_capsule_rect;
        s.fill_rounded_rect(cap, 15.0, (0.0, 0.0, 0.0, 0.36));
        s.stroke_rounded_rect(cap, 15.0, 1.0, (1.0, 1.0, 1.0, 0.11));

        let eff_vol = if cfg.muted {
            0.0
        } else {
            cfg.volume.clamp(0.0, 1.0)
        };
        let cap_w = cap.right - cap.left;
        let fill_w = cap_w * eff_vol;
        let vol_fill_right = if eff_vol > 0.01 {
            let actual_w = (fill_w - 2.0).max(28.0);
            s.fill_rounded_rect(
                rect_f(cap.left + 1.0, cap.top + 1.0, actual_w, 28.0),
                14.0,
                (0.90, 0.93, 0.97, 0.90),
            );
            cap.left + 1.0 + actual_w
        } else {
            cap.left
        };

        let speaker_light = vol_fill_right < cap.left + 32.0;
        let sp_col = if speaker_light {
            (0.84, 0.88, 0.94, 0.92)
        } else {
            OBSIDIAN_INK
        };
        s.draw_speaker_icon(
            cap.left + 11.0,
            (cap.top + cap.bottom) * 0.5,
            cfg.volume,
            cfg.muted,
            sp_col,
        );

        let pct = format!("{}%", (eff_vol * 100.0).round() as u32);
        self.draw_split_contrast_text(
            &pct,
            &self.fmt_right,
            rect_f(cap.right - 52.0, cap.top, 40.0, 30.0),
            cap,
            vol_fill_right,
            OBSIDIAN_INK,
            (0.88, 0.91, 0.96, 0.95),
        );

        let dm = layout.display_mute_rect;
        let dm_hover = self.input.hover_action == Some(HitAction::DisplayQuickMuteBtn);
        let dm_press = self.input.pressed_action == Some(HitAction::DisplayQuickMuteBtn);
        let dm_bg = if dm_press {
            (1.0, 1.0, 1.0, 0.18)
        } else if cfg.muted {
            (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, if dm_hover { 0.20 } else { 0.14 })
        } else if dm_hover {
            (1.0, 1.0, 1.0, 0.12)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(dm, 9.0, dm_bg);
        s.stroke_rounded_rect(
            dm,
            9.0,
            1.0,
            if cfg.muted {
                (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.40)
            } else {
                (1.0, 1.0, 1.0, 0.11)
            },
        );
        s.draw_text(
            if cfg.muted { "Muted" } else { "Mute" },
            &self.fmt_pill,
            dm,
            if cfg.muted {
                (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
            } else {
                TEXT_HERO
            },
        );

        s.draw_line(246.0, 124.0, 816.0, 124.0, 1.0, (1.0, 1.0, 1.0, 0.065));

        // Row 2: Playback Speed (y: 124..176)
        s.draw_text(
            "Playback Speed",
            &self.fmt_row_title,
            rect_f(246.0, 131.0, 166.0, 19.0),
            TEXT_HERO,
        );
        s.draw_text(
            "0.25× – 2.0× native rate",
            &self.fmt_sub,
            rect_f(246.0, 151.0, 166.0, 17.0),
            TEXT_MUTED,
        );

        let sp = layout.speed_capsule_rect;
        s.fill_rounded_rect(sp, 15.0, (0.0, 0.0, 0.0, 0.36));
        s.stroke_rounded_rect(sp, 15.0, 1.0, (1.0, 1.0, 1.0, 0.11));
        let speed = clamp_playback_speed(cfg.playback_speed);
        let speed_frac =
            ((speed - PLAYBACK_SPEED_MIN) / (PLAYBACK_SPEED_MAX - PLAYBACK_SPEED_MIN)).clamp(0.0, 1.0);
        let sp_w = sp.right - sp.left;
        let sp_actual_w = (sp_w * speed_frac - 2.0).max(26.0);
        s.fill_rounded_rect(
            rect_f(sp.left + 1.0, sp.top + 1.0, sp_actual_w, 28.0),
            14.0,
            (0.90, 0.93, 0.97, 0.90),
        );
        let speed_fill_right = sp.left + 1.0 + sp_actual_w;
        let speed_label = format!("{speed:.2}×");
        self.draw_split_contrast_text(
            &speed_label,
            &self.fmt_right,
            rect_f(sp.right - 56.0, sp.top, 46.0, 30.0),
            sp,
            speed_fill_right,
            OBSIDIAN_INK,
            (0.88, 0.91, 0.96, 0.95),
        );

        for (idx, (preset, r)) in layout.speed_preset_rects.iter().enumerate() {
            let active = (speed - *preset).abs() < 0.01;
            let hover = self.input.hover_action == Some(HitAction::SpeedPreset(idx));
            let press = self.input.pressed_action == Some(HitAction::SpeedPreset(idx));
            let bg = if press {
                (1.0, 1.0, 1.0, 0.18)
            } else if active {
                (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.16)
            } else if hover {
                (1.0, 1.0, 1.0, 0.11)
            } else {
                (1.0, 1.0, 1.0, 0.055)
            };
            s.fill_rounded_rect(*r, 8.0, bg);
            s.stroke_rounded_rect(
                *r,
                8.0,
                1.0,
                if active {
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.48)
                } else {
                    (1.0, 1.0, 1.0, 0.10)
                },
            );
            let label = match idx {
                0 => "0.5×",
                1 => "1.0×",
                2 => "1.5×",
                _ => "2.0×",
            };
            s.draw_text(
                label,
                &self.fmt_pill,
                *r,
                if active {
                    (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
                } else {
                    TEXT_MUTED
                },
            );
        }

        s.draw_line(246.0, 176.0, 816.0, 176.0, 1.0, (1.0, 1.0, 1.0, 0.065));

        // Row 3: Desktop Dimmer (y: 176..228)
        s.draw_text(
            "Desktop Dimmer",
            &self.fmt_row_title,
            rect_f(246.0, 183.0, 166.0, 19.0),
            TEXT_HERO,
        );
        s.draw_text(
            "Zero-cost DComp scrim",
            &self.fmt_sub,
            rect_f(246.0, 203.0, 166.0, 17.0),
            TEXT_MUTED,
        );

        let dim_cap = layout.dimmer_capsule_rect;
        s.fill_rounded_rect(dim_cap, 15.0, (0.0, 0.0, 0.0, 0.36));
        s.stroke_rounded_rect(dim_cap, 15.0, 1.0, (1.0, 1.0, 1.0, 0.11));
        let dimmer = clamp_dimmer(cfg.dimmer);
        let dim_frac = (dimmer / DIMMER_MAX).clamp(0.0, 1.0);
        let dim_w = dim_cap.right - dim_cap.left;
        let dim_fill_right = if dim_frac > 0.005 {
            let actual_w = (dim_w * dim_frac - 2.0).max(28.0);
            s.fill_rounded_rect(
                rect_f(dim_cap.left + 1.0, dim_cap.top + 1.0, actual_w, 28.0),
                14.0,
                (0.90, 0.93, 0.97, 0.90),
            );
            dim_cap.left + 1.0 + actual_w
        } else {
            dim_cap.left
        };
        let dim_pct = format!("{}%", (dimmer * 100.0).round() as u32);
        self.draw_split_contrast_text(
            &dim_pct,
            &self.fmt_right,
            rect_f(dim_cap.right - 52.0, dim_cap.top, 40.0, 30.0),
            dim_cap,
            dim_fill_right,
            OBSIDIAN_INK,
            (0.88, 0.91, 0.96, 0.95),
        );

        let dr = layout.dimmer_reset_rect;
        let dim_active = dimmer > 0.001;
        let dr_hover = self.input.hover_action == Some(HitAction::DimmerReset);
        let dr_press = self.input.pressed_action == Some(HitAction::DimmerReset);
        let dr_bg = if dr_press {
            (1.0, 1.0, 1.0, 0.18)
        } else if dr_hover {
            (1.0, 1.0, 1.0, 0.12)
        } else if dim_active {
            (1.0, 1.0, 1.0, 0.07)
        } else {
            (1.0, 1.0, 1.0, 0.035)
        };
        s.fill_rounded_rect(dr, 9.0, dr_bg);
        s.stroke_rounded_rect(
            dr,
            9.0,
            1.0,
            (1.0, 1.0, 1.0, if dim_active { 0.12 } else { 0.07 }),
        );
        s.draw_text(
            if dim_active { "Reset" } else { "Off" },
            &self.fmt_pill,
            dr,
            if dim_active { TEXT_HERO } else { TEXT_SUBTLE },
        );

        // Playlist Rotation card (y: 254..310)
        self.draw_section_label("PLAYLIST ROTATION", 238.0);
        let pc = layout.playlist_card_rect;
        s.fill_rounded_rect(pc, 12.0, CARD_BG);
        s.stroke_rounded_rect(pc, 12.0, 1.0, CARD_BORDER);
        s.draw_text(
            "Auto-Rotate",
            &self.fmt_row_title,
            rect_f(246.0, 263.0, 180.0, 19.0),
            TEXT_HERO,
        );
        s.draw_text(
            "Advances only while playing",
            &self.fmt_sub,
            rect_f(246.0, 283.0, 184.0, 17.0),
            TEXT_MUTED,
        );

        let iv_outer = rect_f(441.0, 266.0, 190.0, 32.0);
        s.fill_rounded_rect(iv_outer, 10.0, (0.0, 0.0, 0.0, 0.36));
        s.stroke_rounded_rect(iv_outer, 10.0, 1.0, (1.0, 1.0, 1.0, 0.10));
        for (mins, r) in &layout.playlist_interval_rects {
            let label = match mins {
                0 => "Off",
                15 => "15m",
                30 => "30m",
                _ => "60m",
            };
            self.draw_seg_item(
                *r,
                label,
                cfg.playlist_interval_mins == *mins,
                self.input.hover_action == Some(HitAction::SetPlaylistInterval(*mins)),
            );
        }

        let sh_r = layout.playlist_shuffle_rect;
        let sh_hover = self.input.hover_action == Some(HitAction::TogglePlaylistShuffle);
        let sh_press = self.input.pressed_action == Some(HitAction::TogglePlaylistShuffle);
        let sh_bg = if sh_press {
            (1.0, 1.0, 1.0, 0.18)
        } else if cfg.playlist_shuffle {
            (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, if sh_hover { 0.22 } else { 0.15 })
        } else if sh_hover {
            (1.0, 1.0, 1.0, 0.12)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(sh_r, 9.0, sh_bg);
        s.stroke_rounded_rect(
            sh_r,
            9.0,
            1.0,
            if cfg.playlist_shuffle {
                (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.45)
            } else {
                (1.0, 1.0, 1.0, 0.11)
            },
        );
        s.draw_text(
            "Shuffle",
            &self.fmt_pill,
            sh_r,
            if cfg.playlist_shuffle {
                (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98)
            } else {
                TEXT_HERO
            },
        );

        let can_next = cfg.library.len() >= 2;
        let nx_r = layout.playlist_next_rect;
        let nx_hover = can_next && self.input.hover_action == Some(HitAction::DisplayNextWallpaper);
        let nx_press =
            can_next && self.input.pressed_action == Some(HitAction::DisplayNextWallpaper);
        let nx_bg = if !can_next {
            (1.0, 1.0, 1.0, 0.03)
        } else if nx_press {
            (1.0, 1.0, 1.0, 0.18)
        } else if nx_hover {
            (1.0, 1.0, 1.0, 0.12)
        } else {
            (1.0, 1.0, 1.0, 0.065)
        };
        s.fill_rounded_rect(nx_r, 9.0, nx_bg);
        s.stroke_rounded_rect(
            nx_r,
            9.0,
            1.0,
            (1.0, 1.0, 1.0, if can_next { 0.12 } else { 0.06 }),
        );
        s.draw_text(
            "Next ▸",
            &self.fmt_pill,
            nx_r,
            if can_next { TEXT_HERO } else { TEXT_SUBTLE },
        );

        // Scaling & Aspect section (y: 320..436)
        self.draw_section_label("SCALING & ASPECT", 320.0);
        for (mode, card) in &layout.fit_rects {
            let active = cfg.fit_mode == *mode;
            let hovered = self.input.hover_action == Some(HitAction::SetFit(*mode));
            let fill = if active {
                (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.08)
            } else if hovered {
                (1.0, 1.0, 1.0, 0.075)
            } else {
                CARD_BG
            };
            s.fill_rounded_rect(*card, 12.0, fill);
            if active {
                s.stroke_rounded_rect(
                    *card,
                    12.0,
                    1.5,
                    (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.92),
                );
            } else {
                s.stroke_rounded_rect(*card, 12.0, 1.0, CARD_BORDER);
            }

            self.draw_fit_diagram(*card, *mode, active);

            let (title, caption) = match mode {
                FitMode::Fill => ("Fill", "Fills screen, crops edges"),
                FitMode::Fit => ("Fit", "Whole frame, letterboxed"),
                FitMode::Stretch => ("Stretch", "Stretches to fill screen"),
            };
            s.draw_text(
                title,
                &self.fmt_fit_title,
                rect_f(card.left + 12.0, card.top + 61.0, 168.0, 18.0),
                if active { TEXT_HERO } else { (0.86, 0.89, 0.94, 0.95) },
            );
            s.draw_text(
                caption,
                &self.fmt_chip,
                rect_f(card.left + 10.0, card.top + 79.0, 172.0, 16.0),
                TEXT_MUTED,
            );
        }

        // Target Display section (y: 446..544)
        self.draw_section_label("TARGET DISPLAY", 446.0);
        let tc = layout.target_card_rect;
        s.fill_rounded_rect(tc, 12.0, CARD_BG);
        s.stroke_rounded_rect(tc, 12.0, 1.0, CARD_BORDER);

        s.draw_text(
            "Active Surface",
            &self.fmt_row_title,
            rect_f(246.0, 477.0, 200.0, 22.0),
            TEXT_HERO,
        );

        let mon_right = layout
            .mon_cycle_rect
            .map(|r| r.right)
            .unwrap_or(layout.mon_primary_rect.right);
        let mon_outer = rect_f(
            layout.mon_all_rect.left - 3.0,
            layout.mon_all_rect.top - 3.0,
            (mon_right - layout.mon_all_rect.left) + 6.0,
            32.0,
        );
        s.fill_rounded_rect(mon_outer, 10.0, (0.0, 0.0, 0.0, 0.36));
        s.stroke_rounded_rect(mon_outer, 10.0, 1.0, (1.0, 1.0, 1.0, 0.10));

        self.draw_seg_item(
            layout.mon_all_rect,
            "All Monitors",
            cfg.monitor_target == MonitorTarget::All,
            self.input.hover_action == Some(HitAction::SetMonitor(MonitorTarget::All)),
        );
        self.draw_seg_item(
            layout.mon_primary_rect,
            "Primary Only",
            cfg.monitor_target == MonitorTarget::Primary,
            self.input.hover_action == Some(HitAction::SetMonitor(MonitorTarget::Primary)),
        );
        if let Some(cycle_r) = layout.mon_cycle_rect {
            let idx_label = format_display_pill_label(monitors, cfg.monitor_target);
            self.draw_seg_item(
                cycle_r,
                &idx_label,
                matches!(cfg.monitor_target, MonitorTarget::Index(_)),
                self.input.hover_action == Some(HitAction::CycleDisplay),
            );
        }

        s.draw_line(246.0, 511.0, 816.0, 511.0, 1.0, (1.0, 1.0, 1.0, 0.07));

        s.fill_ellipse(
            250.0,
            527.0,
            3.5,
            3.5,
            (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.96),
        );
        let summary = format_monitor_summary(monitors, cfg.monitor_target);
        s.draw_text(
            &summary,
            &self.fmt_body,
            rect_f(262.0, 516.0, 550.0, 22.0),
            TEXT_MUTED,
        );
    }

    fn draw_fit_diagram(&self, card: D2D_RECT_F, mode: FitMode, active: bool) {
        let s = &self.surface;
        let mon = rect_f(card.left + 58.0, card.top + 10.0, 76.0, 42.0);
        // Stand neck and base
        let mcx = (mon.left + mon.right) * 0.5;
        s.fill_rounded_rect(
            rect_f(mcx - 2.5, mon.bottom, 5.0, 5.0),
            1.0,
            (1.0, 1.0, 1.0, 0.18),
        );
        s.fill_rounded_rect(
            rect_f(mcx - 13.0, mon.bottom + 5.0, 26.0, 2.5),
            1.2,
            (1.0, 1.0, 1.0, 0.24),
        );

        // Monitor bezel
        s.fill_rounded_rect(mon, 5.0, (0.03, 0.04, 0.06, 0.90));
        s.stroke_rounded_rect(
            mon,
            5.0,
            1.2,
            if active {
                (1.0, 1.0, 1.0, 0.36)
            } else {
                (1.0, 1.0, 1.0, 0.18)
            },
        );

        let screen = rect_f(mon.left + 4.0, mon.top + 4.0, 68.0, 34.0);
        let cyan_fill = if active {
            (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.28)
        } else {
            (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.14)
        };
        let cyan_stroke = if active {
            (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.95)
        } else {
            (ACCENT_CYAN.0, ACCENT_CYAN.1, ACCENT_CYAN.2, 0.65)
        };

        match mode {
            FitMode::Fill => {
                s.fill_rounded_rect(screen, 2.5, cyan_fill);
                s.stroke_rounded_rect(screen, 2.5, 1.1, cyan_stroke);
                s.draw_line(screen.left + 10.0, screen.top + 2.5, screen.right - 10.0, screen.top + 2.5, 1.1, (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.55));
                s.draw_line(screen.left + 10.0, screen.bottom - 2.5, screen.right - 10.0, screen.bottom - 2.5, 1.1, (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.55));
            }
            FitMode::Fit => {
                s.fill_rounded_rect(screen, 2.5, (0.015, 0.02, 0.03, 0.95));
                let inner = rect_f(screen.left + 12.0, screen.top + 3.0, 44.0, 28.0);
                s.fill_rounded_rect(inner, 2.0, cyan_fill);
                s.stroke_rounded_rect(inner, 2.0, 1.1, cyan_stroke);
            }
            FitMode::Stretch => {
                s.fill_rounded_rect(screen, 2.5, cyan_fill);
                s.stroke_rounded_rect(screen, 2.5, 1.1, cyan_stroke);
                let c = cyan_stroke;
                s.draw_line(screen.left + 5.0, screen.top + 5.0, screen.left + 10.0, screen.top + 5.0, 1.3, c);
                s.draw_line(screen.left + 5.0, screen.top + 5.0, screen.left + 5.0, screen.top + 10.0, 1.3, c);
                s.draw_line(screen.right - 5.0, screen.top + 5.0, screen.right - 10.0, screen.top + 5.0, 1.3, c);
                s.draw_line(screen.right - 5.0, screen.top + 5.0, screen.right - 5.0, screen.top + 10.0, 1.3, c);
                s.draw_line(screen.left + 5.0, screen.bottom - 5.0, screen.left + 10.0, screen.bottom - 5.0, 1.3, c);
                s.draw_line(screen.left + 5.0, screen.bottom - 5.0, screen.left + 5.0, screen.bottom - 10.0, 1.3, c);
                s.draw_line(screen.right - 5.0, screen.bottom - 5.0, screen.right - 10.0, screen.bottom - 5.0, 1.3, c);
                s.draw_line(screen.right - 5.0, screen.bottom - 5.0, screen.right - 5.0, screen.bottom - 10.0, 1.3, c);
            }
        }
    }

    fn render_performance_tab(
        &self,
        layout: &LayoutSnapshot,
        cfg: &AppConfig,
        playback: PlaybackState,
    ) {
        let s = &self.surface;
        self.draw_section_label("LIVE ENGINE TELEMETRY", 64.0);

        let [m1, m2, m3] = layout.metric_rects;
        for cell in [m1, m2, m3] {
            s.fill_rounded_rect(cell, 12.0, CARD_BG);
            s.stroke_rounded_rect(cell, 12.0, 1.0, CARD_BORDER);
        }

        // Cell 1: MEMORY
        s.draw_text("MEMORY", &self.fmt_section, rect_f(m1.left + 16.0, m1.top + 8.0, 160.0, 16.0), TEXT_SUBTLE);
        let ram_val = format!("{:.1} MB", self.ram_mb);
        s.draw_text(&ram_val, &self.fmt_metric, rect_f(m1.left + 16.0, m1.top + 24.0, 160.0, 24.0), TEXT_HERO);
        s.draw_text("0 MB idle UI", &self.fmt_sub, rect_f(m1.left + 16.0, m1.top + 54.0, 160.0, 16.0), (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.92));

        // Cell 2: DECODER
        s.draw_text("DECODER", &self.fmt_section, rect_f(m2.left + 16.0, m2.top + 8.0, 160.0, 16.0), TEXT_SUBTLE);
        s.draw_text("DXVA GPU", &self.fmt_metric, rect_f(m2.left + 16.0, m2.top + 24.0, 160.0, 24.0), (ICY_CYAN.0, ICY_CYAN.1, ICY_CYAN.2, 0.98));
        s.draw_text("Zero WebView", &self.fmt_sub, rect_f(m2.left + 16.0, m2.top + 54.0, 160.0, 16.0), TEXT_MUTED);

        // Cell 3: PLAYBACK
        s.draw_text("PLAYBACK", &self.fmt_section, rect_f(m3.left + 16.0, m3.top + 8.0, 160.0, 16.0), TEXT_SUBTLE);
        let (p_col, p_main, p_sub) = match playback {
            PlaybackState::Playing => (GREEN_PLAYING, "Active", "Hardware pipeline"),
            PlaybackState::Stopped => (ICY_CYAN, "Ready", "Awaiting video"),
            PlaybackState::PausedManual => (SLATE_PAUSED, "Paused · Manual", "Suspended by user"),
            PlaybackState::PausedAuto(PauseReason::Maximized) => {
                (AMBER_AUTO, "Paused · Maximized", "0% GPU · Auto-paused")
            }
            PlaybackState::PausedAuto(PauseReason::Fullscreen) => {
                (AMBER_AUTO, "Paused · Fullscreen", "0% GPU · Auto-paused")
            }
            PlaybackState::PausedAuto(PauseReason::Battery) => {
                (AMBER_AUTO, "Paused · Battery", "0% GPU · Auto-paused")
            }
            PlaybackState::PausedAuto(PauseReason::SessionLocked) => {
                (AMBER_AUTO, "Paused · Locked", "0% GPU · Auto-paused")
            }
            PlaybackState::Error => (CORAL_ERR, "Decode Error", "Check video file"),
        };
        s.fill_ellipse(
            m3.left + 21.0,
            m3.top + 36.0,
            4.0,
            4.0,
            (p_col.0, p_col.1, p_col.2, 1.0),
        );
        s.draw_text(
            p_main,
            &self.fmt_row_title,
            rect_f(m3.left + 32.0, m3.top + 25.0, 148.0, 22.0),
            TEXT_HERO,
        );
        s.draw_text(
            p_sub,
            &self.fmt_sub,
            rect_f(m3.left + 16.0, m3.top + 54.0, 160.0, 16.0),
            TEXT_MUTED,
        );

        // Smart Auto-Pause card
        self.draw_section_label("SMART AUTO-PAUSE", 180.0);
        let card = layout.autopause_card_rect;
        s.fill_rounded_rect(card, 12.0, CARD_BG);
        s.stroke_rounded_rect(card, 12.0, 1.0, CARD_BORDER);

        self.draw_setting_toggle_row(
            200.0,
            64.0,
            "Pause on Maximized App",
            "Drops to 0% GPU & CPU whenever a foreground window is maximized.",
            layout.toggle_maximized_rect,
            cfg.pause_on_maximized,
            HitAction::ToggleAutoPauseMaximized,
        );
        s.draw_line(246.0, 264.0, 814.0, 264.0, 1.0, (1.0, 1.0, 1.0, 0.065));
        self.draw_setting_toggle_row(
            264.0,
            64.0,
            "Pause on Fullscreen / Game",
            "Suspends decode instantly during borderless or fullscreen apps.",
            layout.toggle_fullscreen_rect,
            cfg.pause_on_fullscreen,
            HitAction::ToggleAutoPauseFullscreen,
        );
        s.draw_line(246.0, 328.0, 814.0, 328.0, 1.0, (1.0, 1.0, 1.0, 0.065));
        self.draw_setting_toggle_row(
            328.0,
            64.0,
            "On Battery Power",
            "Preserves laptop battery life automatically when unplugged.",
            layout.toggle_battery_rect,
            cfg.pause_on_battery,
            HitAction::ToggleAutoPauseBattery,
        );

        s.draw_text(
            "Closing this window destroys its DirectComposition swapchain and trims DXGI memory to 0 MB.",
            &self.fmt_sub,
            rect_f(STAGE_X, 408.0, STAGE_W, 20.0),
            TEXT_SUBTLE,
        );
    }

    fn render_general_tab(
        &self,
        layout: &LayoutSnapshot,
        cfg: &AppConfig,
        update_status: &UpdateStatus,
        hotkey_state: HotkeyState,
    ) {
        let s = &self.surface;

        // Brand card (y: 58..114)
        let bc = layout.brand_card_rect;
        s.fill_rounded_rect(bc, 12.0, CARD_BG);
        s.stroke_rounded_rect(bc, 12.0, 1.0, CARD_BORDER);
        s.draw_bitmap(&self.logo_bmp, rect_f(244.0, 67.0, 38.0, 38.0), 1.0);
        s.draw_text(
            "ChalzWall",
            &self.fmt_brand,
            rect_f(294.0, 66.0, 240.0, 20.0),
            TEXT_HERO,
        );
        s.draw_text(
            "Pure-Rust DirectComposition Live Wallpaper Engine",
            &self.fmt_body,
            rect_f(294.0, 88.0, 420.0, 18.0),
            TEXT_MUTED,
        );
        let ver_badge = rect_f(734.0, 74.0, 80.0, 24.0);
        s.fill_rounded_rect(ver_badge, 12.0, (1.0, 1.0, 1.0, 0.065));
        s.stroke_rounded_rect(ver_badge, 12.0, 1.0, (1.0, 1.0, 1.0, 0.11));
        s.draw_text(
            concat!("v", env!("CARGO_PKG_VERSION")),
            &self.fmt_pill,
            ver_badge,
            TEXT_MUTED,
        );

        // Updates Bento Card (label y = 124, card y: 140..244)
        self.draw_section_label("UPDATES", 124.0);
        let uc = layout.updates_card_rect;
        s.fill_rounded_rect(uc, 12.0, CARD_BG);
        s.stroke_rounded_rect(uc, 12.0, 1.0, CARD_BORDER);

        enum UpdateBtnStyle {
            Frosted(HitAction, &'static str),
            Platinum(HitAction, &'static str),
            Dimmed(&'static str),
        }

        let (dot_col, title, subtitle, btn) = match update_status {
            UpdateStatus::Idle => (
                None,
                "Software Updates".to_string(),
                "SHA-256 verified GitHub Releases".to_string(),
                UpdateBtnStyle::Frosted(HitAction::GeneralCheckUpdates, "Check"),
            ),
            UpdateStatus::Checking => (
                None,
                "Checking for Updates...".to_string(),
                "Contacting GitHub Releases".to_string(),
                UpdateBtnStyle::Dimmed("Checking"),
            ),
            UpdateStatus::UpToDate => (
                Some(GREEN_PLAYING),
                "Up to Date".to_string(),
                concat!("Running latest v", env!("CARGO_PKG_VERSION")).to_string(),
                UpdateBtnStyle::Frosted(HitAction::GeneralCheckUpdates, "Check"),
            ),
            UpdateStatus::Available(info) if update_has_checksum(info) => (
                Some(ICY_CYAN),
                format!("Update Available · v{}", info.version),
                "SHA-256 verified · auto-restarts on apply".to_string(),
                UpdateBtnStyle::Platinum(HitAction::GeneralInstallUpdate, "Update"),
            ),
            UpdateStatus::Available(info) => (
                Some(AMBER_AUTO),
                format!("Update Available · v{}", info.version),
                "Checksum missing — one-click install disabled".to_string(),
                UpdateBtnStyle::Dimmed("No SHA-256"),
            ),
            UpdateStatus::Downloading(_) => (
                None,
                "Downloading Update...".to_string(),
                "Verifying SHA256SUMS.txt checksum".to_string(),
                UpdateBtnStyle::Dimmed("Loading"),
            ),
            UpdateStatus::Installing(_) => (
                None,
                "Applying Update...".to_string(),
                "Replacing binary & restarting ChalzWall".to_string(),
                UpdateBtnStyle::Dimmed("Restarting"),
            ),
            UpdateStatus::Error(msg) => (
                Some(CORAL_ERR),
                "Update Check Failed".to_string(),
                msg.replace(['\r', '\n'], " "),
                UpdateBtnStyle::Frosted(HitAction::GeneralCheckUpdates, "Retry"),
            ),
        };

        let row1_title_y = 140.0 + (52.0 - 38.0) * 0.5;
        let title_x = if let Some(dot) = dot_col {
            let dot_cy = row1_title_y + 10.0;
            s.fill_ellipse(250.5, dot_cy, 6.0, 6.0, (dot.0, dot.1, dot.2, 0.18));
            s.fill_ellipse(250.5, dot_cy, 3.2, 3.2, (dot.0, dot.1, dot.2, 1.0));
            262.0
        } else {
            246.0
        };
        s.draw_text(
            &title,
            &self.fmt_row_title,
            rect_f(title_x, row1_title_y, 714.0 - title_x, 20.0),
            TEXT_HERO,
        );
        s.draw_text(
            &subtitle,
            &self.fmt_sub,
            rect_f(246.0, row1_title_y + 21.0, 468.0, 17.0),
            TEXT_MUTED,
        );

        let btn_r = layout.update_action_rect;
        match btn {
            UpdateBtnStyle::Frosted(action, label) => {
                let hover = self.input.hover_action.as_ref() == Some(&action);
                let press = self.input.pressed_action.as_ref() == Some(&action);
                let bg = if press {
                    (1.0, 1.0, 1.0, 0.18)
                } else if hover {
                    (1.0, 1.0, 1.0, 0.12)
                } else {
                    (1.0, 1.0, 1.0, 0.07)
                };
                s.fill_rounded_rect(btn_r, 8.5, bg);
                s.stroke_rounded_rect(btn_r, 8.5, 1.0, (1.0, 1.0, 1.0, 0.12));
                s.draw_text(label, &self.fmt_pill, btn_r, TEXT_HERO);
            }
            UpdateBtnStyle::Platinum(action, label) => {
                let hover = self.input.hover_action.as_ref() == Some(&action);
                let press = self.input.pressed_action.as_ref() == Some(&action);
                let bg = if press {
                    PLATINUM_PRESS
                } else if hover {
                    PLATINUM_HOVER
                } else {
                    PLATINUM_FILL
                };
                s.fill_rounded_rect(btn_r, 8.5, bg);
                s.draw_text(label, &self.fmt_pill, btn_r, OBSIDIAN_INK);
            }
            UpdateBtnStyle::Dimmed(label) => {
                s.fill_rounded_rect(btn_r, 8.5, (1.0, 1.0, 1.0, 0.035));
                s.stroke_rounded_rect(btn_r, 8.5, 1.0, (1.0, 1.0, 1.0, 0.075));
                s.draw_text(label, &self.fmt_pill, btn_r, TEXT_SUBTLE);
            }
        }

        s.draw_line(246.0, 192.0, 814.0, 192.0, 1.0, (1.0, 1.0, 1.0, 0.065));
        self.draw_setting_toggle_row(
            192.0,
            52.0,
            "Check for Updates Automatically",
            "Quietly check GitHub Releases on launch",
            layout.toggle_auto_update_rect,
            cfg.auto_check_updates,
            HitAction::GeneralAutoUpdateToggle,
        );

        // Preferences Bento Card (label y = 254, card y: 270..478)
        self.draw_section_label("PREFERENCES", 254.0);
        let pc = layout.prefs_card_rect;
        s.fill_rounded_rect(pc, 12.0, CARD_BG);
        s.stroke_rounded_rect(pc, 12.0, 1.0, CARD_BORDER);

        self.draw_setting_toggle_row(
            270.0,
            52.0,
            "Launch at Windows Startup",
            "Start silently in the system tray when signing in.",
            layout.toggle_startup_rect,
            self.input.startup_enabled,
            HitAction::ToggleStartup,
        );
        s.draw_line(246.0, 322.0, 814.0, 322.0, 1.0, (1.0, 1.0, 1.0, 0.065));
        self.draw_setting_toggle_row(
            322.0,
            52.0,
            "Mute Audio by Default",
            "Keep live wallpaper audio muted unless unmuted.",
            layout.toggle_mute_rect,
            cfg.muted,
            HitAction::GeneralMuteToggle,
        );
        s.draw_line(246.0, 374.0, 814.0, 374.0, 1.0, (1.0, 1.0, 1.0, 0.065));

        // Row 3: Global Hotkeys (y: 374..426)
        let (hk_sub, hk_conflict) = hotkey_state.summary();
        self.draw_setting_toggle_row_colored(
            374.0,
            52.0,
            "Global Hotkeys (Ctrl+Shift+Alt+P / N)",
            hk_sub,
            if hk_conflict {
                (AMBER_AUTO.0, AMBER_AUTO.1, AMBER_AUTO.2, 0.94)
            } else {
                TEXT_MUTED
            },
            layout.toggle_hotkeys_rect,
            cfg.global_hotkeys,
            HitAction::ToggleGlobalHotkeys,
        );
        s.draw_line(246.0, 426.0, 814.0, 426.0, 1.0, (1.0, 1.0, 1.0, 0.065));

        // Row 4: Open Config Folder (y: 426..478)
        s.draw_text(
            "Open Config Folder",
            &self.fmt_row_title,
            rect_f(246.0, 433.0, 460.0, 20.0),
            TEXT_HERO,
        );
        s.draw_text(
            "View saved config.json and library manifest.",
            &self.fmt_sub,
            rect_f(246.0, 454.0, 460.0, 17.0),
            TEXT_MUTED,
        );
        let open_r = layout.open_config_rect;
        let open_hover = self.input.hover_action == Some(HitAction::OpenConfigFolder);
        let open_press = self.input.pressed_action == Some(HitAction::OpenConfigFolder);
        let open_bg = if open_press {
            (1.0, 1.0, 1.0, 0.18)
        } else if open_hover {
            (1.0, 1.0, 1.0, 0.12)
        } else {
            (1.0, 1.0, 1.0, 0.07)
        };
        s.fill_rounded_rect(open_r, 8.0, open_bg);
        s.stroke_rounded_rect(open_r, 8.0, 1.0, (1.0, 1.0, 1.0, 0.12));
        s.draw_text("Open", &self.fmt_pill, open_r, TEXT_HERO);

        // Footer (y: 498..532)
        s.draw_text(
            concat!(
                "ChalzWall v",
                env!("CARGO_PKG_VERSION"),
                " · Pure Rust + DirectComposition · GPL-3.0-only"
            ),
            &self.fmt_sub,
            rect_f(STAGE_X, 498.0, 456.0, 34.0),
            TEXT_SUBTLE,
        );

        let quit_r = layout.quit_btn_rect;
        let quit_hover = self.input.hover_action == Some(HitAction::QuitApp);
        let quit_press = self.input.pressed_action == Some(HitAction::QuitApp);
        let quit_bg = if quit_press {
            (0.95, 0.30, 0.32, 0.34)
        } else if quit_hover {
            (0.95, 0.30, 0.32, 0.24)
        } else {
            (0.95, 0.30, 0.32, 0.14)
        };
        s.fill_rounded_rect(quit_r, 9.0, quit_bg);
        s.stroke_rounded_rect(
            quit_r,
            9.0,
            1.0,
            (CORAL_ERR.0, CORAL_ERR.1, CORAL_ERR.2, 0.38),
        );
        s.draw_text(
            "Quit ChalzWall",
            &self.fmt_cta,
            quit_r,
            (CORAL_ERR.0, CORAL_ERR.1, CORAL_ERR.2, 0.98),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_split_contrast_text(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        text_rect: D2D_RECT_F,
        capsule: D2D_RECT_F,
        fill_right: f32,
        dark_ink: (f32, f32, f32, f32),
        light_ink: (f32, f32, f32, f32),
    ) {
        let (filled_clip, unfilled_clip) = split_capsule_clip_rects(capsule, fill_right);
        if let Some(clip) = filled_clip {
            self.surface.push_axis_clip(clip);
            self.surface.draw_text(text, fmt, text_rect, dark_ink);
            self.surface.pop_axis_clip();
        }
        if let Some(clip) = unfilled_clip {
            self.surface.push_axis_clip(clip);
            self.surface.draw_text(text, fmt, text_rect, light_ink);
            self.surface.pop_axis_clip();
        }
    }

    fn draw_section_label(&self, text: &str, y: f32) {
        self.surface.draw_text(
            text,
            &self.fmt_section,
            rect_f(STAGE_X, y, STAGE_W, 16.0),
            TEXT_SUBTLE,
        );
    }

    fn draw_seg_item(&self, r: D2D_RECT_F, label: &str, active: bool, hovered: bool) {
        let s = &self.surface;
        if active {
            s.fill_rounded_rect(r, 7.5, (1.0, 1.0, 1.0, 0.14));
            s.stroke_rounded_rect(r, 7.5, 1.0, (1.0, 1.0, 1.0, 0.16));
        } else if hovered {
            s.fill_rounded_rect(r, 7.5, (1.0, 1.0, 1.0, 0.06));
        }
        s.draw_text(
            label,
            &self.fmt_pill,
            r,
            if active { TEXT_HERO } else { TEXT_MUTED },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_setting_toggle_row(
        &self,
        row_top: f32,
        row_h: f32,
        title: &str,
        subtitle: &str,
        toggle_rect: D2D_RECT_F,
        on: bool,
        action: HitAction,
    ) {
        self.draw_setting_toggle_row_colored(
            row_top,
            row_h,
            title,
            subtitle,
            TEXT_MUTED,
            toggle_rect,
            on,
            action,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_setting_toggle_row_colored(
        &self,
        row_top: f32,
        row_h: f32,
        title: &str,
        subtitle: &str,
        subtitle_col: (f32, f32, f32, f32),
        toggle_rect: D2D_RECT_F,
        on: bool,
        action: HitAction,
    ) {
        let s = &self.surface;
        let title_y = row_top + (row_h - 38.0) * 0.5;
        s.draw_text(
            title,
            &self.fmt_row_title,
            rect_f(246.0, title_y, 512.0, 20.0),
            TEXT_HERO,
        );
        s.draw_text(
            subtitle,
            &self.fmt_sub,
            rect_f(246.0, title_y + 21.0, 512.0, 17.0),
            subtitle_col,
        );

        let hovered = self.input.hover_action.as_ref() == Some(&action);
        let track_col = if on {
            if hovered {
                PLATINUM_HOVER
            } else {
                PLATINUM_FILL
            }
        } else if hovered {
            (1.0, 1.0, 1.0, 0.16)
        } else {
            (1.0, 1.0, 1.0, 0.10)
        };
        let border_col = if on {
            (1.0, 1.0, 1.0, 0.28)
        } else {
            (1.0, 1.0, 1.0, 0.14)
        };
        s.fill_rounded_rect(toggle_rect, 10.5, track_col);
        s.stroke_rounded_rect(toggle_rect, 10.5, 1.0, border_col);

        let knob_cx = if on {
            toggle_rect.right - 10.5
        } else {
            toggle_rect.left + 10.5
        };
        let knob_cy = (toggle_rect.top + toggle_rect.bottom) * 0.5;
        let knob_col = if on {
            OBSIDIAN_INK
        } else {
            (0.97, 0.98, 1.0, 0.96)
        };
        s.fill_ellipse(knob_cx, knob_cy, 7.5, 7.5, knob_col);
    }
}

fn display_name(item: &WallpaperItem) -> String {
    if !item.name.is_empty() {
        return item.name.clone();
    }
    Path::new(&item.path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Wallpaper")
        .to_string()
}

pub fn format_display_pill_label(monitors: &[MonitorInfo], target: MonitorTarget) -> String {
    match target {
        MonitorTarget::Index(i) => {
            let display_num = monitors
                .iter()
                .find(|m| m.index == i)
                .map(|m| m.index)
                .unwrap_or_else(|| {
                    monitors
                        .iter()
                        .find(|m| m.is_primary)
                        .or_else(|| monitors.first())
                        .map(|m| m.index)
                        .unwrap_or(0)
                })
                .saturating_add(1);
            format!("Display {display_num}")
        }
        _ => format!("Display 1/{}", monitors.len().max(1)),
    }
}

pub fn format_monitor_summary(monitors: &[MonitorInfo], target: MonitorTarget) -> String {
    if monitors.is_empty() {
        return "No display detected".to_string();
    }
    match target {
        MonitorTarget::All => {
            if monitors.len() == 1 {
                let m = &monitors[0];
                format!(
                    "Display {} · {}×{}{}",
                    m.index.saturating_add(1),
                    m.width,
                    m.height,
                    if m.is_primary { " (Primary)" } else { "" }
                )
            } else {
                let (_, _, w, h) = target_rect_for(monitors, MonitorTarget::All);
                format!("{} Displays · Spanning {}×{}", monitors.len(), w, h)
            }
        }
        MonitorTarget::Primary => {
            let m = monitors
                .iter()
                .find(|m| m.is_primary)
                .unwrap_or(&monitors[0]);
            format!(
                "Display {} · {}×{} (Primary)",
                m.index.saturating_add(1),
                m.width,
                m.height
            )
        }
        MonitorTarget::Index(idx) => {
            let m = monitors
                .iter()
                .find(|m| m.index == idx)
                .or_else(|| monitors.iter().find(|m| m.is_primary))
                .unwrap_or(&monitors[0]);
            format!(
                "Display {} · {}×{}{}",
                m.index.saturating_add(1),
                m.width,
                m.height,
                if m.is_primary { " (Primary)" } else { "" }
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_inside_window(r: D2D_RECT_F) -> bool {
        r.left >= 0.0
            && r.top >= 0.0
            && r.right <= BASE_W as f32
            && r.bottom <= BASE_H as f32
            && r.right > r.left
            && r.bottom > r.top
    }

    fn rects_overlap(a: D2D_RECT_F, b: D2D_RECT_F) -> bool {
        a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
    }

    fn assert_non_overlapping(rects: &[D2D_RECT_F]) {
        for r in rects {
            assert!(rect_inside_window(*r), "rect out of bounds: {:?}", r);
        }
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects_overlap(rects[i], rects[j]),
                    "rects overlap: {:?} and {:?}",
                    rects[i],
                    rects[j]
                );
            }
        }
    }

    #[test]
    fn library_tab_bounds_and_non_overlap_empty_and_populated() {
        let layout = compute_layout(Tab::Library, true);
        let shared_and_empty = [
            layout.nav_rects[0].1,
            layout.nav_rects[1].1,
            layout.nav_rects[2].1,
            layout.nav_rects[3].1,
            layout.play_btn_rect,
            layout.next_btn_rect,
            layout.mute_btn_rect,
            layout.close_rect,
            layout.header_starter_btn_rect.unwrap(),
            layout.header_add_btn_rect.unwrap(),
            layout.empty_cta_rect,
            layout.empty_starter_card_rect,
        ];
        assert_non_overlapping(&shared_and_empty);
        assert_non_overlapping(&[
            layout.empty_starter_rects[0].1,
            layout.empty_starter_rects[1].1,
            layout.empty_starter_rects[2].1,
        ]);
        for (_, r) in &layout.empty_starter_rects {
            assert!(rect_contains(layout.empty_starter_card_rect, *r));
        }
        assert!(rect_inside_window(layout.starter_popover_rect));
        assert_non_overlapping(&[
            layout.starter_popover_item_rects[0].1,
            layout.starter_popover_item_rects[1].1,
            layout.starter_popover_item_rects[2].1,
        ]);
        for (_, r) in &layout.starter_popover_item_rects {
            assert!(rect_contains(layout.starter_popover_rect, *r));
        }

        // Populated: grid cards must fit inside gallery_clip_rect and never overlap each other or sidebar/header
        let (card0, rm0) = card_rects_at(0, 0.0);
        let (card1, rm1) = card_rects_at(1, 0.0);
        let (card2, _) = card_rects_at(2, 0.0);
        let (card3, _) = card_rects_at(3, 0.0);
        for c in [card0, card1, card2, card3] {
            assert!(rect_inside_window(c));
            assert!(c.left >= layout.gallery_clip_rect.left);
            assert!(c.right <= layout.gallery_clip_rect.right);
            assert!(c.top >= layout.gallery_clip_rect.top);
            assert!(c.bottom <= layout.gallery_clip_rect.bottom);
        }
        assert!(rect_inside_window(rm0));
        assert!(rect_inside_window(rm1));
        assert_non_overlapping(&[
            layout.nav_rects[0].1,
            layout.nav_rects[1].1,
            layout.nav_rects[2].1,
            layout.nav_rects[3].1,
            layout.dock_card_rect,
            layout.close_rect,
            layout.header_starter_btn_rect.unwrap(),
            layout.header_add_btn_rect.unwrap(),
            card0,
            card1,
            card2,
            card3,
        ]);
    }

    #[test]
    fn display_tab_bounds_and_non_overlap() {
        let layout = compute_layout(Tab::Display, true);
        assert!(layout.header_add_btn_rect.is_none());
        assert!(layout.header_starter_btn_rect.is_none());
        assert_non_overlapping(&[
            layout.nav_rects[0].1,
            layout.nav_rects[1].1,
            layout.nav_rects[2].1,
            layout.nav_rects[3].1,
            layout.dock_card_rect,
            layout.close_rect,
            layout.audio_card_rect,
            layout.playlist_card_rect,
            layout.fit_rects[0].1,
            layout.fit_rects[1].1,
            layout.fit_rects[2].1,
            layout.target_card_rect,
        ]);
        assert_non_overlapping(&[
            layout.volume_capsule_rect,
            layout.display_mute_rect,
            layout.speed_capsule_rect,
            layout.speed_preset_rects[0].1,
            layout.speed_preset_rects[1].1,
            layout.speed_preset_rects[2].1,
            layout.speed_preset_rects[3].1,
            layout.dimmer_capsule_rect,
            layout.dimmer_reset_rect,
            layout.playlist_interval_rects[0].1,
            layout.playlist_interval_rects[1].1,
            layout.playlist_interval_rects[2].1,
            layout.playlist_interval_rects[3].1,
            layout.playlist_shuffle_rect,
            layout.playlist_next_rect,
            layout.mon_all_rect,
            layout.mon_primary_rect,
            layout.mon_cycle_rect.unwrap(),
        ]);
        assert!(rect_contains(layout.audio_card_rect, layout.volume_capsule_rect));
        assert!(rect_contains(layout.audio_card_rect, layout.speed_capsule_rect));
        assert!(rect_contains(layout.audio_card_rect, layout.dimmer_capsule_rect));
        assert!(rect_contains(layout.playlist_card_rect, layout.playlist_shuffle_rect));
        assert!(rect_contains(layout.playlist_card_rect, layout.playlist_next_rect));
        assert!(rect_contains(layout.target_card_rect, layout.mon_all_rect));
    }

    #[test]
    fn performance_tab_bounds_and_non_overlap() {
        let layout = compute_layout(Tab::Performance, false);
        assert!(layout.header_add_btn_rect.is_none());
        assert_non_overlapping(&[
            layout.nav_rects[0].1,
            layout.nav_rects[1].1,
            layout.nav_rects[2].1,
            layout.nav_rects[3].1,
            layout.dock_card_rect,
            layout.close_rect,
            layout.metric_rects[0],
            layout.metric_rects[1],
            layout.metric_rects[2],
            layout.autopause_card_rect,
        ]);
        assert_non_overlapping(&[
            layout.toggle_maximized_rect,
            layout.toggle_fullscreen_rect,
            layout.toggle_battery_rect,
        ]);
    }

    fn rect_contains(outer: D2D_RECT_F, inner: D2D_RECT_F) -> bool {
        inner.left >= outer.left
            && inner.top >= outer.top
            && inner.right <= outer.right
            && inner.bottom <= outer.bottom
    }

    #[test]
    fn general_tab_bounds_and_non_overlap() {
        let layout = compute_layout(Tab::General, false);
        assert!(layout.header_add_btn_rect.is_none());
        assert_non_overlapping(&[
            layout.nav_rects[0].1,
            layout.nav_rects[1].1,
            layout.nav_rects[2].1,
            layout.nav_rects[3].1,
            layout.sidebar_update_pill_rect,
            layout.dock_card_rect,
            layout.close_rect,
            layout.brand_card_rect,
            layout.updates_card_rect,
            layout.prefs_card_rect,
            layout.quit_btn_rect,
        ]);
        assert_non_overlapping(&[
            layout.sidebar_update_pill_rect,
            layout.update_action_rect,
            layout.toggle_auto_update_rect,
            layout.toggle_startup_rect,
            layout.toggle_mute_rect,
            layout.toggle_hotkeys_rect,
            layout.open_config_rect,
            layout.quit_btn_rect,
        ]);
        assert!(rect_contains(layout.updates_card_rect, layout.update_action_rect));
        assert!(rect_contains(layout.updates_card_rect, layout.toggle_auto_update_rect));
        assert!(layout.update_action_rect.bottom <= 192.0);
        assert!(layout.toggle_auto_update_rect.top >= 192.0);
        assert!(rect_contains(layout.prefs_card_rect, layout.toggle_startup_rect));
        assert!(rect_contains(layout.prefs_card_rect, layout.toggle_mute_rect));
        assert!(rect_contains(layout.prefs_card_rect, layout.toggle_hotkeys_rect));
        assert!(rect_contains(layout.prefs_card_rect, layout.open_config_rect));
        assert!(layout.toggle_startup_rect.bottom <= 322.0);
        assert!(layout.toggle_mute_rect.top >= 322.0);
        assert!(layout.toggle_mute_rect.bottom <= 374.0);
        assert!(layout.toggle_hotkeys_rect.top >= 374.0);
        assert!(layout.toggle_hotkeys_rect.bottom <= 426.0);
        assert!(layout.open_config_rect.top >= 426.0);
    }

    #[test]
    fn slider_math_clamps_and_maps_linearly() {
        let disp = compute_layout(Tab::Display, false);
        let cap = disp.volume_capsule_rect;
        assert_eq!(volume_from_x(cap.left, cap), 0.0);
        assert_eq!(volume_from_x(cap.right + 50.0, cap), 1.0);
        let mid = (cap.left + VOL_SPEAKER_ZONE_W + cap.right - 12.0) * 0.5;
        assert!((volume_from_x(mid, cap) - 0.5).abs() < 0.01);

        let sp = disp.speed_capsule_rect;
        assert_eq!(speed_from_x(sp.left - 20.0, sp), PLAYBACK_SPEED_MIN);
        assert_eq!(speed_from_x(sp.right + 20.0, sp), PLAYBACK_SPEED_MAX);
        let sp_mid = (sp.left + sp.right) * 0.5;
        assert!((speed_from_x(sp_mid, sp) - 1.15).abs() <= 0.05);

        let dm = disp.dimmer_capsule_rect;
        assert_eq!(dimmer_from_x(dm.left - 20.0, dm), 0.0);
        assert_eq!(dimmer_from_x(dm.right + 20.0, dm), DIMMER_MAX);
        let dm_mid = (dm.left + dm.right) * 0.5;
        assert!((dimmer_from_x(dm_mid, dm) - 0.38).abs() <= 0.02);
    }

    #[test]
    fn press_release_identity_prevents_misfire() {
        let layout = compute_layout(Tab::Library, false);
        let items = vec![
            WallpaperItem {
                id: "a".into(),
                path: "C:\\a.mp4".into(),
                name: "Alpha".into(),
            },
            WallpaperItem {
                id: "b".into(),
                path: "C:\\b.mp4".into(),
                name: "Beta".into(),
            },
        ];
        let (card_a, rm_a) = card_rects_at(0, 0.0);
        let (card_b, _) = card_rects_at(1, 0.0);
        let hit_a = hit_test(
            card_a.left + 20.0,
            card_a.top + 20.0,
            &layout,
            &items,
            0.0,
            None,
            &UpdateStatus::Idle,
            false,
        );
        let hit_b = hit_test(
            card_b.left + 20.0,
            card_b.top + 20.0,
            &layout,
            &items,
            0.0,
            None,
            &UpdateStatus::Idle,
            false,
        );
        assert_eq!(hit_a, Some(HitAction::SelectWallpaper("a".into())));
        assert_eq!(hit_b, Some(HitAction::SelectWallpaper("b".into())));
        assert_ne!(hit_a, hit_b);

        // Hidden remove (x) button must NOT intercept clicks unless that card is hovered
        let rm_cx = (rm_a.left + rm_a.right) * 0.5;
        let rm_cy = (rm_a.top + rm_a.bottom) * 0.5;
        assert_eq!(
            hit_test(
                rm_cx,
                rm_cy,
                &layout,
                &items,
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            Some(HitAction::SelectWallpaper("a".into()))
        );
        assert_eq!(
            hit_test(
                rm_cx,
                rm_cy,
                &layout,
                &items,
                0.0,
                Some(0),
                &UpdateStatus::Idle,
                false,
            ),
            Some(HitAction::RemoveWallpaper("a".into()))
        );

        // Distinct controls that share the same UiEvent must produce distinct HitAction IDs
        let add_hdr = layout.header_add_btn_rect.unwrap();
        assert_ne!(
            hit_test(
                add_hdr.left + 5.0,
                add_hdr.top + 5.0,
                &layout,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            hit_test(
                layout.empty_cta_rect.left + 5.0,
                layout.empty_cta_rect.top + 5.0,
                &layout,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            )
        );
        let disp = compute_layout(Tab::Display, true);
        let gen_tab = compute_layout(Tab::General, true);
        let mute_hits = [
            hit_test(
                layout.mute_btn_rect.left + 5.0,
                layout.mute_btn_rect.top + 5.0,
                &layout,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            hit_test(
                disp.volume_capsule_rect.left + 5.0,
                disp.volume_capsule_rect.top + 5.0,
                &disp,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            hit_test(
                disp.display_mute_rect.left + 5.0,
                disp.display_mute_rect.top + 5.0,
                &disp,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            hit_test(
                gen_tab.toggle_mute_rect.left + 5.0,
                gen_tab.toggle_mute_rect.top + 5.0,
                &gen_tab,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
        ];
        for i in 0..mute_hits.len() {
            assert!(mute_hits[i].is_some());
            for j in (i + 1)..mute_hits.len() {
                assert_ne!(mute_hits[i], mute_hits[j]);
            }
        }
    }

    #[test]
    fn empty_library_disables_play_button_hit() {
        let layout = compute_layout(Tab::Library, false);
        let play = layout.play_btn_rect;
        assert_eq!(
            hit_test(
                play.left + 10.0,
                play.top + 10.0,
                &layout,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            None
        );
        let next = layout.next_btn_rect;
        assert_eq!(
            hit_test(
                next.left + 10.0,
                next.top + 10.0,
                &layout,
                &[],
                0.0,
                None,
                &UpdateStatus::Idle,
                false,
            ),
            None
        );
    }

    #[test]
    fn update_controls_emit_expected_events_and_respect_status() {
        use crate::sys::updater::UpdateInfo;

        let layout = compute_layout(Tab::General, false);
        let center = |r: D2D_RECT_F| ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let (ax, ay) = center(layout.update_action_rect);
        let (sx, sy) = center(layout.sidebar_update_pill_rect);
        let (tx, ty) = center(layout.toggle_auto_update_rect);

        let available = UpdateStatus::Available(UpdateInfo {
            version: "0.2.0".into(),
            tag: "v0.2.0".into(),
            url: "https://github.com/chals1029/ChalzWall/releases/tag/v0.2.0".into(),
            download_url: Some(
                "https://github.com/chals1029/ChalzWall/releases/download/v0.2.0/ChalzWall.exe"
                    .into(),
            ),
            checksum_url: Some(
                "https://github.com/chals1029/ChalzWall/releases/download/v0.2.0/SHA256SUMS.txt"
                    .into(),
            ),
        });
        let available_unverified = UpdateStatus::Available(UpdateInfo {
            version: "0.2.0".into(),
            tag: "v0.2.0".into(),
            url: "https://github.com/chals1029/ChalzWall/releases/tag/v0.2.0".into(),
            download_url: Some(
                "https://github.com/chals1029/ChalzWall/releases/download/v0.2.0/ChalzWall.exe"
                    .into(),
            ),
            checksum_url: None,
        });

        let mut cfg = AppConfig::default();
        let mut input = InteractionState::new(false);
        input.switch_tab(Tab::General);

        // Idle -> GeneralCheckUpdates -> UiEvent::CheckForUpdates
        input.update_status = UpdateStatus::Idle;
        assert_eq!(
            hit_test(ax, ay, &layout, &[], 0.0, None, &input.update_status, false),
            Some(HitAction::GeneralCheckUpdates)
        );
        input.on_mouse_down(ax, ay, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(ax, ay, &mut cfg, &[]),
            Some(UiEvent::CheckForUpdates)
        );

        // UpToDate -> SidebarUpdatePill must NOT fire; General Check still fires
        input.update_status = UpdateStatus::UpToDate;
        assert_eq!(
            hit_test(sx, sy, &layout, &[], 0.0, None, &input.update_status, false),
            None
        );
        input.on_mouse_down(sx, sy, &mut cfg, &[]);
        assert_eq!(input.on_mouse_up(sx, sy, &mut cfg, &[]), None);

        // Available without expected_sha256 -> neither General button nor SidebarUpdatePill fires
        input.update_status = available_unverified;
        assert_eq!(
            hit_test(ax, ay, &layout, &[], 0.0, None, &input.update_status, false),
            None
        );
        assert_eq!(
            hit_test(sx, sy, &layout, &[], 0.0, None, &input.update_status, false),
            None
        );
        input.on_mouse_down(ax, ay, &mut cfg, &[]);
        assert_eq!(input.on_mouse_up(ax, ay, &mut cfg, &[]), None);
        input.on_mouse_down(sx, sy, &mut cfg, &[]);
        assert_eq!(input.on_mouse_up(sx, sy, &mut cfg, &[]), None);

        // Available with expected_sha256 -> GeneralInstallUpdate & SidebarUpdatePill both emit InstallUpdate
        input.update_status = available;
        let gen_hit = hit_test(ax, ay, &layout, &[], 0.0, None, &input.update_status, false);
        let side_hit = hit_test(sx, sy, &layout, &[], 0.0, None, &input.update_status, false);
        assert_eq!(gen_hit, Some(HitAction::GeneralInstallUpdate));
        assert_eq!(side_hit, Some(HitAction::SidebarUpdatePill));
        assert_ne!(gen_hit, side_hit);

        input.on_mouse_down(ax, ay, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(ax, ay, &mut cfg, &[]),
            Some(UiEvent::InstallUpdate)
        );

        input.on_mouse_down(sx, sy, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(sx, sy, &mut cfg, &[]),
            Some(UiEvent::InstallUpdate)
        );

        // Downloading -> neither button fires
        input.update_status = UpdateStatus::Downloading("0.2.0".into());
        assert_eq!(
            hit_test(ax, ay, &layout, &[], 0.0, None, &input.update_status, false),
            None
        );
        assert_eq!(
            hit_test(sx, sy, &layout, &[], 0.0, None, &input.update_status, false),
            None
        );

        // GeneralAutoUpdateToggle flips cfg.auto_check_updates
        let initial = cfg.auto_check_updates;
        assert_eq!(
            hit_test(tx, ty, &layout, &[], 0.0, None, &input.update_status, false),
            Some(HitAction::GeneralAutoUpdateToggle)
        );
        input.on_mouse_down(tx, ty, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(tx, ty, &mut cfg, &[]),
            Some(UiEvent::ToggleAutoCheckUpdates(!initial))
        );
        assert_eq!(cfg.auto_check_updates, !initial);
    }

    #[test]
    fn large_monitor_index_never_overflows() {
        let monitors = vec![
            MonitorInfo {
                index: 0,
                name: "Primary".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
            },
            MonitorInfo {
                index: 1,
                name: "Secondary".into(),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                is_primary: false,
            },
        ];
        let pill = format_display_pill_label(&monitors, MonitorTarget::Index(usize::MAX));
        assert_eq!(pill, "Display 1");
        let summary = format_monitor_summary(&monitors, MonitorTarget::Index(usize::MAX));
        assert_eq!(summary, "Display 1 · 1920×1080 (Primary)");

        // Even if a monitor itself had usize::MAX index, saturating_add(1) will not panic
        let corrupt = vec![MonitorInfo {
            index: usize::MAX,
            name: "Corrupt".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            is_primary: true,
        }];
        let _ = format_display_pill_label(&corrupt, MonitorTarget::Index(usize::MAX));
        let _ = format_monitor_summary(&corrupt, MonitorTarget::Index(usize::MAX));
    }

    #[test]
    fn rapid_move_down_up_without_render_never_removes_wallpaper() {
        let mut cfg = AppConfig {
            library: vec![
                WallpaperItem {
                    id: "a".into(),
                    path: "C:\\a.mp4".into(),
                    name: "Alpha".into(),
                },
                WallpaperItem {
                    id: "b".into(),
                    path: "C:\\b.mp4".into(),
                    name: "Beta".into(),
                },
            ],
            ..AppConfig::default()
        };
        let (_card_a, rm_a) = card_rects_at(0, 0.0);
        let rx = (rm_a.left + rm_a.right) * 0.5;
        let ry = (rm_a.top + rm_a.bottom) * 0.5;

        // Rapid move -> down -> up over the remove corner BEFORE a frame renders (rendered_hover_card == None)
        let mut input = InteractionState::new(false);
        assert_eq!(input.on_mouse_move(rx, ry, &mut cfg, &[]), None);
        assert_eq!(input.rendered_hover_card, None);
        assert_eq!(input.on_mouse_down(rx, ry, &mut cfg, &[]), None);
        let ev = input.on_mouse_up(rx, ry, &mut cfg, &[]);
        assert_eq!(ev, Some(UiEvent::ConfigChanged));
        assert_eq!(cfg.library.len(), 2);
        assert_eq!(cfg.active_id.as_deref(), Some("a"));

        // Once render() draws card 0's (x) button (rendered_hover_card == Some(0)), clicking it removes card 0
        input.rendered_hover_card = Some(0);
        assert_eq!(input.on_mouse_move(rx, ry, &mut cfg, &[]), None);
        assert_eq!(input.on_mouse_down(rx, ry, &mut cfg, &[]), None);
        let ev2 = input.on_mouse_up(rx, ry, &mut cfg, &[]);
        assert_eq!(ev2, Some(UiEvent::ConfigChanged));
        assert_eq!(cfg.library.len(), 1);
        assert_eq!(cfg.library[0].id, "b");
    }

    #[test]
    fn cycling_displays_with_usize_max_never_panics() {
        let two_monitors = vec![
            MonitorInfo {
                index: 0,
                name: "Primary".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                is_primary: true,
            },
            MonitorInfo {
                index: 1,
                name: "Secondary".into(),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
                is_primary: false,
            },
        ];
        let layout = compute_layout(Tab::Display, true);
        let cycle_r = layout.mon_cycle_rect.unwrap();
        let cx = (cycle_r.left + cycle_r.right) * 0.5;
        let cy = (cycle_r.top + cycle_r.bottom) * 0.5;

        let mut cfg = AppConfig {
            monitor_target: MonitorTarget::Index(usize::MAX),
            ..AppConfig::default()
        };
        let mut input = InteractionState::new(false);
        input.switch_tab(Tab::Display);
        input.on_mouse_down(cx, cy, &mut cfg, &two_monitors);
        let ev = input.on_mouse_up(cx, cy, &mut cfg, &two_monitors);
        assert_eq!(ev, Some(UiEvent::ConfigChanged));
        assert_eq!(cfg.monitor_target, MonitorTarget::Index(0));

        // Cycling again advances 0 -> 1 -> 0
        input.on_mouse_down(cx, cy, &mut cfg, &two_monitors);
        input.on_mouse_up(cx, cy, &mut cfg, &two_monitors);
        assert_eq!(cfg.monitor_target, MonitorTarget::Index(1));
        input.on_mouse_down(cx, cy, &mut cfg, &two_monitors);
        input.on_mouse_up(cx, cy, &mut cfg, &two_monitors);
        assert_eq!(cfg.monitor_target, MonitorTarget::Index(0));

        // Single monitor: clicking same coords must not panic
        let one_monitor = &two_monitors[..1];
        cfg.monitor_target = MonitorTarget::Index(usize::MAX);
        input.on_mouse_down(cx, cy, &mut cfg, one_monitor);
        let ev_one = input.on_mouse_up(cx, cy, &mut cfg, one_monitor);
        assert!(ev_one.is_none() || matches!(cfg.monitor_target, MonitorTarget::Index(_) | MonitorTarget::All | MonitorTarget::Primary));
    }

    #[test]
    fn fitted_ui_scale_handles_1280x700_1366x768_150pct_and_1920x1080_100pct() {
        // 1280x700 work area at 150% DPI must clamp to fit within (work_w - 32, work_h - 32)
        let (scale_small, pw_small, ph_small) = fitted_ui_scale(1.5, 1280, 700);
        assert!(pw_small <= 1280 - 32);
        assert!(ph_small <= 700 - 32);
        assert!((pw_small as f32 - BASE_W as f32 * scale_small).abs() <= 1.0);
        assert!((ph_small as f32 - BASE_H as f32 * scale_small).abs() <= 1.0);

        // 1366x768 work area at 150% DPI
        let (scale_1366, pw_1366, ph_1366) = fitted_ui_scale(1.5, 1366, 768);
        assert!(pw_1366 <= 1366 - 32);
        assert!(ph_1366 <= 768 - 32);
        assert!((pw_1366 as f32 - BASE_W as f32 * scale_1366).abs() <= 1.0);
        assert!((ph_1366 as f32 - BASE_H as f32 * scale_1366).abs() <= 1.0);

        // Moving to a 1920x1080 work area at 100% DPI gives exact 1.0 scale and 860x560
        let (scale_std, pw_std, ph_std) = fitted_ui_scale(1.0, 1920, 1080);
        assert!((scale_std - 1.0).abs() < 0.001);
        assert_eq!((pw_std, ph_std), (BASE_W as i32, BASE_H as i32));
    }

    #[test]
    fn starter_source_allowlist_is_strictly_https_and_wired_in_empty_and_popover() {
        for source in StarterSource::ALL {
            let url = source.url();
            assert!(url.starts_with("https://"), "must be HTTPS: {url}");
            assert!(!url.contains(' '), "must not contain spaces: {url}");
            assert!(!url.contains('&') && !url.contains('|') && !url.contains(';'));
        }
        assert_eq!(StarterSource::MotionBgs.url(), "https://motionbgs.com");
        assert_eq!(
            StarterSource::Pexels.url(),
            "https://www.pexels.com/search/videos/4k%20wallpaper/"
        );
        assert_eq!(StarterSource::Pexels.subtitle(), "Free 4K stock videos");
        assert!(!StarterSource::Pexels.subtitle().contains("CC0"));
        assert_eq!(
            StarterSource::Pixabay.url(),
            "https://pixabay.com/videos/search/4k%20wallpaper/"
        );

        let center = |r: D2D_RECT_F| ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let layout = compute_layout(Tab::Library, false);
        let mut cfg = AppConfig::default();
        let mut input = InteractionState::new(false);

        // Header drag zone works normally when popover is closed, and yields HTCLIENT when open
        assert!(is_header_drag_zone(400.0, 20.0, &layout, false));
        assert!(!is_header_drag_zone(400.0, 20.0, &layout, true));
        assert!(!is_header_drag_zone(
            layout.starter_popover_rect.left + 20.0,
            layout.starter_popover_rect.top + 2.0,
            &layout,
            true
        ));

        // Empty state direct card click opens StarterSource
        let (ex, ey) = center(layout.empty_starter_rects[1].1);
        input.on_mouse_down(ex, ey, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(ex, ey, &mut cfg, &[]),
            Some(UiEvent::OpenStarterSource(StarterSource::Pexels))
        );

        // Header button opens popover; clicking a popover row opens source & closes popover
        let (hx, hy) = center(layout.header_starter_btn_rect.unwrap());
        input.on_mouse_down(hx, hy, &mut cfg, &[]);
        assert_eq!(input.on_mouse_up(hx, hy, &mut cfg, &[]), None);
        assert!(input.starter_menu_open);

        let (px, py) = center(layout.starter_popover_item_rects[2].1);
        input.on_mouse_down(px, py, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(px, py, &mut cfg, &[]),
            Some(UiEvent::OpenStarterSource(StarterSource::Pixabay))
        );
        assert!(!input.starter_menu_open);

        // Real mouse-down outside popover (on header AND over underlying empty CTA) dismisses
        // popover without firing underlying controls
        input.on_mouse_down(hx, hy, &mut cfg, &[]);
        input.on_mouse_up(hx, hy, &mut cfg, &[]);
        assert!(input.starter_menu_open);
        assert_eq!(input.on_mouse_down(400.0, 20.0, &mut cfg, &[]), None);
        assert_eq!(input.on_mouse_up(400.0, 20.0, &mut cfg, &[]), None);
        assert!(!input.starter_menu_open);

        input.on_mouse_down(hx, hy, &mut cfg, &[]);
        input.on_mouse_up(hx, hy, &mut cfg, &[]);
        assert!(input.starter_menu_open);
        let (cx, cy) = center(layout.empty_cta_rect);
        assert_eq!(input.on_mouse_down(cx, cy, &mut cfg, &[]), None);
        assert_eq!(input.on_mouse_up(cx, cy, &mut cfg, &[]), None);
        assert!(!input.starter_menu_open);
    }

    #[test]
    fn split_capsule_clip_rects_partition_slider_for_full_contrast() {
        let cap = compute_layout(Tab::Display, false).speed_capsule_rect;

        // 0% fill: only unfilled clip exists covering full capsule
        let (filled0, unfilled0) = split_capsule_clip_rects(cap, cap.left - 10.0);
        assert!(filled0.is_none());
        let u0 = unfilled0.unwrap();
        assert_eq!((u0.left, u0.right), (cap.left, cap.right));

        // Mid-label split (e.g. 1.70x): exact partition with zero overlap and zero gap
        let split_x = cap.right - 24.0;
        let (filled_mid, unfilled_mid) = split_capsule_clip_rects(cap, split_x);
        let fm = filled_mid.unwrap();
        let um = unfilled_mid.unwrap();
        assert_eq!((fm.left, fm.right), (cap.left, split_x));
        assert_eq!((um.left, um.right), (split_x, cap.right));
        assert_eq!((fm.top, fm.bottom), (cap.top, cap.bottom));
        assert_eq!((um.top, um.bottom), (cap.top, cap.bottom));

        // 100% fill: only filled clip exists covering full capsule
        let (filled1, unfilled1) = split_capsule_clip_rects(cap, cap.right + 10.0);
        assert!(unfilled1.is_none());
        let f1 = filled1.unwrap();
        assert_eq!((f1.left, f1.right), (cap.left, cap.right));
    }

    #[test]
    fn interrupted_slider_drags_emit_committed_save_event() {
        let center = |r: D2D_RECT_F| ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let disp = compute_layout(Tab::Display, false);
        let mut cfg = AppConfig::default();
        let mut input = InteractionState::new(false);
        input.switch_tab(Tab::Display);

        // Capture loss mid-volume-drag commits volume
        let (vx, vy) = (disp.volume_capsule_rect.left + 120.0, (disp.volume_capsule_rect.top + disp.volume_capsule_rect.bottom) * 0.5);
        assert!(matches!(input.on_mouse_down(vx, vy, &mut cfg, &[]), Some(UiEvent::VolumeChanged(_))));
        assert_eq!(input.cancel_capture(), Some(UiEvent::VolumeCommitted));
        assert_eq!(input.cancel_capture(), None);

        // Keyboard tab switch mid-speed-drag commits speed
        let (sx, sy) = center(disp.speed_capsule_rect);
        assert!(matches!(input.on_mouse_down(sx, sy, &mut cfg, &[]), Some(UiEvent::PlaybackSpeedChanged(_))));
        assert_eq!(input.switch_tab(Tab::Library), Some(UiEvent::PlaybackSpeedCommitted));

        // Capture loss mid-dimmer-drag commits dimmer
        input.switch_tab(Tab::Display);
        let (dx, dy) = center(disp.dimmer_capsule_rect);
        assert!(matches!(input.on_mouse_down(dx, dy, &mut cfg, &[]), Some(UiEvent::DimmerChanged(_))));
        assert_eq!(input.cancel_capture(), Some(UiEvent::DimmerCommitted));
    }

    #[test]
    fn phase1_display_and_general_controls_emit_expected_events() {
        let center = |r: D2D_RECT_F| ((r.left + r.right) * 0.5, (r.top + r.bottom) * 0.5);
        let disp = compute_layout(Tab::Display, false);
        let mut cfg = AppConfig::default();
        let mut input = InteractionState::new(false);
        input.switch_tab(Tab::Display);

        // Speed preset 1.5x
        let (sx, sy) = center(disp.speed_preset_rects[2].1);
        input.on_mouse_down(sx, sy, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(sx, sy, &mut cfg, &[]),
            Some(UiEvent::PlaybackSpeedCommitted)
        );
        assert!((cfg.playback_speed - 1.5).abs() < 0.001);

        // Dimmer slider drag + reset
        let (dx, dy) = center(disp.dimmer_capsule_rect);
        let drag_ev = input.on_mouse_down(dx, dy, &mut cfg, &[]);
        assert!(matches!(drag_ev, Some(UiEvent::DimmerChanged(v)) if v > 0.0));
        assert_eq!(
            input.on_mouse_up(dx, dy, &mut cfg, &[]),
            Some(UiEvent::DimmerCommitted)
        );
        let (rx, ry) = center(disp.dimmer_reset_rect);
        input.on_mouse_down(rx, ry, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(rx, ry, &mut cfg, &[]),
            Some(UiEvent::DimmerCommitted)
        );
        assert_eq!(cfg.dimmer, 0.0);

        // Playlist interval 30m + shuffle toggle
        let (ix, iy) = center(disp.playlist_interval_rects[2].1);
        input.on_mouse_down(ix, iy, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(ix, iy, &mut cfg, &[]),
            Some(UiEvent::PlaylistSettingsChanged)
        );
        assert_eq!(cfg.playlist_interval_mins, 30);

        let (shx, shy) = center(disp.playlist_shuffle_rect);
        input.on_mouse_down(shx, shy, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(shx, shy, &mut cfg, &[]),
            Some(UiEvent::PlaylistSettingsChanged)
        );
        assert!(cfg.playlist_shuffle);

        // Next Wallpaper disabled with <2 items, enabled with >=2 items
        let (nx, ny) = center(disp.playlist_next_rect);
        input.on_mouse_down(nx, ny, &mut cfg, &[]);
        assert_eq!(input.on_mouse_up(nx, ny, &mut cfg, &[]), None);

        cfg.library = vec![
            WallpaperItem {
                id: "1".into(),
                name: "One".into(),
                path: r"C:\1.mp4".into(),
            },
            WallpaperItem {
                id: "2".into(),
                name: "Two".into(),
                path: r"C:\2.mp4".into(),
            },
        ];
        input.on_mouse_down(nx, ny, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(nx, ny, &mut cfg, &[]),
            Some(UiEvent::NextWallpaperRequested)
        );

        // General tab Global Hotkeys toggle
        let gen_tab = compute_layout(Tab::General, false);
        input.switch_tab(Tab::General);
        let (gx, gy) = center(gen_tab.toggle_hotkeys_rect);
        assert!(cfg.global_hotkeys);
        input.on_mouse_down(gx, gy, &mut cfg, &[]);
        assert_eq!(
            input.on_mouse_up(gx, gy, &mut cfg, &[]),
            Some(UiEvent::GlobalHotkeysToggled(false))
        );
        assert!(!cfg.global_hotkeys);
    }
}
