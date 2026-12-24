use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::ffi::OsStrExt;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::PCWSTR,
    Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
};

pub const PLAYLIST_INTERVALS: [u32; 4] = [0, 15, 30, 60];
pub const PLAYBACK_SPEED_MIN: f32 = 0.25;
pub const PLAYBACK_SPEED_MAX: f32 = 2.0;
pub const DIMMER_MAX: f32 = 0.75;
pub const ERROR_RETRY_DELAY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    #[default]
    Fill,
    Fit,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonitorTarget {
    #[default]
    All,
    Primary,
    Index(usize),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WallpaperItem {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub active_id: Option<String>,
    pub library: Vec<WallpaperItem>,
    pub volume: f32,
    pub muted: bool,
    pub paused_manual: bool,
    pub pause_on_maximized: bool,
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub fit_mode: FitMode,
    pub monitor_target: MonitorTarget,
    #[serde(default)]
    pub playlist_interval_mins: u32,
    #[serde(default)]
    pub playlist_shuffle: bool,
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f32,
    #[serde(default)]
    pub dimmer: f32,
    #[serde(default = "default_true")]
    pub global_hotkeys: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            active_id: None,
            library: Vec::new(),
            volume: 0.0,
            muted: true,
            paused_manual: false,
            pause_on_maximized: true,
            pause_on_fullscreen: true,
            pause_on_battery: true,
            auto_check_updates: default_true(),
            fit_mode: FitMode::Fill,
            monitor_target: MonitorTarget::All,
            playlist_interval_mins: 0,
            playlist_shuffle: false,
            playback_speed: default_playback_speed(),
            dimmer: 0.0,
            global_hotkeys: default_true(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_playback_speed() -> f32 {
    1.0
}

pub(crate) fn clamp_volume(volume: f32) -> f32 {
    if volume.is_nan() {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
    }
}

pub(crate) fn clamp_playback_speed(speed: f32) -> f32 {
    if !speed.is_finite() {
        1.0
    } else {
        speed.clamp(PLAYBACK_SPEED_MIN, PLAYBACK_SPEED_MAX)
    }
}

pub(crate) fn clamp_dimmer(dimmer: f32) -> f32 {
    if !dimmer.is_finite() {
        0.0
    } else {
        dimmer.clamp(0.0, DIMMER_MAX)
    }
}

pub(crate) fn normalize_playlist_interval(mins: u32) -> u32 {
    match mins {
        0 => 0,
        1..=22 => 15,
        23..=45 => 30,
        _ => 60,
    }
}

/// Deterministically selects the next valid wallpaper ID from `library`, skipping any IDs in
/// `excluded` (such as recently failed items during automatic error recovery).
///
/// - Sequential mode wraps around `library`, skipping invalid/missing/excluded items.
/// - Shuffle mode picks a valid non-excluded item different from `active_id` whenever at least one
///   other eligible item exists.
/// - Returns `None` when no eligible item exists or when the only eligible item is already active.
pub(crate) fn select_next_wallpaper_id_excluding<F, R>(
    library: &[WallpaperItem],
    active_id: Option<&str>,
    shuffle: bool,
    excluded: &HashSet<String>,
    mut is_valid: F,
    mut random_index: R,
) -> Option<String>
where
    F: FnMut(&Path) -> bool,
    R: FnMut(usize) -> usize,
{
    if library.is_empty() {
        return None;
    }

    if shuffle {
        let candidates: Vec<&WallpaperItem> = library
            .iter()
            .filter(|item| {
                active_id != Some(item.id.as_str())
                    && !excluded.contains(&item.id)
                    && is_valid(Path::new(&item.path))
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let chosen = random_index(candidates.len()) % candidates.len();
        return Some(candidates[chosen].id.clone());
    }

    let len = library.len();
    let start = active_id
        .and_then(|id| library.iter().position(|item| item.id == id))
        .map(|idx| (idx + 1) % len)
        .unwrap_or(0);

    for offset in 0..len {
        let item = &library[(start + offset) % len];
        if !excluded.contains(&item.id) && is_valid(Path::new(&item.path)) {
            if active_id == Some(item.id.as_str()) {
                return None;
            }
            return Some(item.id.clone());
        }
    }
    None
}

#[cfg(test)]
pub(crate) fn select_next_wallpaper_id<F, R>(
    library: &[WallpaperItem],
    active_id: Option<&str>,
    shuffle: bool,
    is_valid: F,
    random_index: R,
) -> Option<String>
where
    F: FnMut(&Path) -> bool,
    R: FnMut(usize) -> usize,
{
    let empty = HashSet::new();
    select_next_wallpaper_id_excluding(library, active_id, shuffle, &empty, is_valid, random_index)
}

fn random_usize_below(bound: usize) -> usize {
    if bound <= 1 {
        return 0;
    }
    let bound_u64 = bound as u64;
    let limit = u64::MAX - (u64::MAX % bound_u64);
    let mut buf = [0u8; 8];
    for _ in 0..8 {
        if getrandom::getrandom(&mut buf).is_ok() {
            let value = u64::from_le_bytes(buf);
            if value < limit {
                return (value % bound_u64) as usize;
            }
        }
    }
    (u64::from_le_bytes(buf) % bound_u64) as usize
}

/// Active-playback-only stopwatch for playlist rotation.
/// Freezes cleanly while paused or auto-paused so idle pause stays at 0% CPU/GPU.
#[derive(Debug, Clone)]
pub struct PlaylistTimer {
    accumulated: Duration,
    playing_since: Option<Instant>,
}

impl PlaylistTimer {
    pub fn new() -> Self {
        Self {
            accumulated: Duration::ZERO,
            playing_since: None,
        }
    }

    pub fn reset(&mut self, now: Instant, actively_playing: bool) {
        self.accumulated = Duration::ZERO;
        self.playing_since = actively_playing.then_some(now);
    }

    pub fn sync_playing(&mut self, now: Instant, actively_playing: bool) {
        if actively_playing {
            if self.playing_since.is_none() {
                self.playing_since = Some(now);
            }
        } else if let Some(started) = self.playing_since.take() {
            self.accumulated = self
                .accumulated
                .saturating_add(now.saturating_duration_since(started));
        }
    }

    pub fn is_due(&self, now: Instant, interval_mins: u32) -> bool {
        let mins = normalize_playlist_interval(interval_mins);
        if mins == 0 {
            return false;
        }
        let Some(started) = self.playing_since else {
            return false;
        };
        let elapsed = self
            .accumulated
            .saturating_add(now.saturating_duration_since(started));
        elapsed >= Duration::from_secs(u64::from(mins) * 60)
    }
}

/// Bounded error-recovery tracker for playlist auto-rotation.
/// When an active item fails to decode/load while rotation is enabled and not paused, schedules
/// a short bounded retry to skip to the next non-failed valid item. Once no eligible item remains,
/// stops retrying immediately so it never spins.
#[derive(Debug, Clone, Default)]
pub struct PlaylistErrorRecovery {
    failed_ids: HashSet<String>,
    retry_at: Option<Instant>,
    exhausted: bool,
}

impl PlaylistErrorRecovery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.failed_ids.clear();
        self.retry_at = None;
        self.exhausted = false;
    }

    pub fn failed_ids(&self) -> &HashSet<String> {
        &self.failed_ids
    }

    pub fn sync_error_state(
        &mut self,
        now: Instant,
        active_id: Option<&str>,
        has_error: bool,
        can_rotate_on_error: bool,
    ) {
        if !has_error || !can_rotate_on_error {
            self.retry_at = None;
            return;
        }
        if let Some(id) = active_id {
            self.failed_ids.insert(id.to_owned());
        }
        if !self.exhausted && self.retry_at.is_none() {
            self.retry_at = Some(now + ERROR_RETRY_DELAY);
        }
    }

    pub fn take_due_retry(&mut self, now: Instant) -> bool {
        if self.exhausted {
            self.retry_at = None;
            return false;
        }
        if self.retry_at.is_some_and(|at| now >= at) {
            self.retry_at = None;
            return true;
        }
        false
    }

    pub fn mark_exhausted(&mut self) {
        self.exhausted = true;
        self.retry_at = None;
    }

    #[cfg(test)]
    pub fn is_exhausted(&self) -> bool {
        self.exhausted
    }

    #[cfg(test)]
    pub fn has_pending_retry(&self) -> bool {
        self.retry_at.is_some()
    }
}

/// Runtime registration state of global Win32 hotkeys (`Ctrl+Shift+Alt+P`, `Ctrl+Shift+Alt+N`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HotkeyState {
    pub enabled: bool,
    pub pause_registered: bool,
    pub next_registered: bool,
}

impl HotkeyState {
    pub fn summary(&self) -> (&'static str, bool) {
        if !self.enabled {
            return ("Disabled — global shortcuts are unregistered.", false);
        }
        match (self.pause_registered, self.next_registered) {
            (true, true) => (
                "Pause/Resume (Ctrl+Shift+Alt+P) · Next Wallpaper (Ctrl+Shift+Alt+N)",
                false,
            ),
            (false, false) => (
                "Ctrl+Shift+Alt+P and Ctrl+Shift+Alt+N are in use by another app.",
                true,
            ),
            (false, true) => (
                "Ctrl+Shift+Alt+P in use by another app · Ctrl+Shift+Alt+N active.",
                true,
            ),
            (true, false) => (
                "Ctrl+Shift+Alt+N in use by another app · Ctrl+Shift+Alt+P active.",
                true,
            ),
        }
    }
}

static SAVE_NUMBER: AtomicU64 = AtomicU64::new(0);

impl AppConfig {
    pub fn config_path() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("ChalzWall")
            .join("config.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    fn load_from(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default()
            .clamped()
    }

    pub fn save(&self) {
        if let Err(error) = self.save_to(&Self::config_path()) {
            eprintln!("Could not save ChalzWall configuration: {error}");
        }
    }

    fn save_to(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let dir = path.parent().ok_or("Missing configuration directory")?;
        fs::create_dir_all(dir)?;
        let data = serde_json::to_vec_pretty(&self.clamped())?;
        let (temp, mut file) = loop {
            let temp = dir.join(format!(
                "config-{}-{}.tmp",
                std::process::id(),
                SAVE_NUMBER.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
            {
                Ok(file) => break (temp, file),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        };
        let result = (|| {
            let written = file.write_all(&data).and_then(|()| file.sync_all());
            drop(file);
            written?;
            let source: Vec<_> = temp.as_os_str().encode_wide().chain([0]).collect();
            let destination: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
            unsafe {
                MoveFileExW(
                    PCWSTR(source.as_ptr()),
                    PCWSTR(destination.as_ptr()),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }

    pub fn clamped(&self) -> Self {
        Self {
            volume: clamp_volume(self.volume),
            playlist_interval_mins: normalize_playlist_interval(self.playlist_interval_mins),
            playback_speed: clamp_playback_speed(self.playback_speed),
            dimmer: clamp_dimmer(self.dimmer),
            ..self.clone()
        }
    }

    pub fn active_item(&self) -> Option<&WallpaperItem> {
        let id = self.active_id.as_deref()?;
        self.library.iter().find(|item| item.id == id)
    }

    pub fn next_wallpaper_id_excluding(&self, excluded: &HashSet<String>) -> Option<String> {
        select_next_wallpaper_id_excluding(
            &self.library,
            self.active_id.as_deref(),
            self.playlist_shuffle,
            excluded,
            |path| crate::sys::thumbnails::is_local_video_path(path) && path.exists(),
            random_usize_below,
        )
    }

    pub fn add_video(&mut self, path: &Path) -> Option<String> {
        let name = path.file_stem()?.to_str()?.to_owned();
        let path = path.to_str()?.to_owned();
        let path_key = path.replace('/', "\\").to_lowercase();
        if let Some(item) = self
            .library
            .iter()
            .find(|item| item.path.replace('/', "\\").to_lowercase() == path_key)
        {
            return Some(item.id.clone());
        }
        let slug = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .to_ascii_lowercase();
        let base = if slug.is_empty() { "video" } else { &slug };
        let mut id = base.to_owned();
        let mut suffix = 2;
        while self.library.iter().any(|item| item.id == id) {
            id = format!("{base}-{suffix}");
            suffix += 1;
        }
        self.library.push(WallpaperItem {
            id: id.clone(),
            name,
            path,
        });
        Some(id)
    }

    pub fn remove_item(&mut self, id: &str) {
        self.library.retain(|item| item.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_and_round_trips_with_atomic_replacement() {
        let dir = std::env::temp_dir().join(format!(
            "chalzwall-test-{}-{}",
            std::process::id(),
            SAVE_NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("config.json");
        assert!(AppConfig::load_from(&path).muted);
        let mut config = AppConfig {
            volume: 2.0,
            muted: false,
            ..AppConfig::default()
        };
        config.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path).volume, 1.0);
        config.volume = -0.25;
        config.auto_check_updates = false;
        config.save_to(&path).unwrap();
        let loaded = AppConfig::load_from(&path);
        assert_eq!(loaded.volume, 0.0);
        assert!(!loaded.muted);
        assert!(!loaded.auto_check_updates);
        fs::write(&path, r#"{"volume":0.5}"#).unwrap();
        assert!(AppConfig::load_from(&path).pause_on_battery);
        assert!(AppConfig::load_from(&path).auto_check_updates);
        fs::write(&path, b"invalid").unwrap();
        assert!(AppConfig::load_from(&path).muted);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deduplication_preserves_id_and_removing_active_item_clears_selection() {
        let mut config = AppConfig::default();
        let id = config.add_video(Path::new("A/Blue Sky.mp4")).unwrap();
        assert_eq!(id, "blue-sky");
        assert_eq!(
            config.add_video(Path::new(r"a\BLUE SKY.MP4")),
            Some(id.clone())
        );
        assert_eq!(
            config.add_video(Path::new("B/Blue Sky.mp4")).as_deref(),
            Some("blue-sky-2")
        );
        config.active_id = Some(id.clone());
        assert_eq!(config.active_item().unwrap().name, "Blue Sky");
        config.remove_item(&id);
        assert!(config.active_id.is_none());
        assert_eq!(config.library.len(), 1);
    }

    #[test]
    fn phase1_config_defaults_clamping_and_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "chalzwall-phase1-cfg-{}-{}",
            std::process::id(),
            SAVE_NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("config.json");

        // Missing new fields in legacy JSON deserialize to safe defaults
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, r#"{"volume":0.5}"#).unwrap();
        let legacy = AppConfig::load_from(&path);
        assert_eq!(legacy.playlist_interval_mins, 0);
        assert!(!legacy.playlist_shuffle);
        assert_eq!(legacy.playback_speed, 1.0);
        assert_eq!(legacy.dimmer, 0.0);
        assert!(legacy.global_hotkeys);

        // Out-of-range, NaN, and infinity values clamp safely
        let dirty = AppConfig {
            playlist_interval_mins: 99,
            playlist_shuffle: true,
            playback_speed: f32::NAN,
            dimmer: f32::INFINITY,
            global_hotkeys: false,
            ..AppConfig::default()
        }
        .clamped();
        assert_eq!(dirty.playlist_interval_mins, 60);
        assert!(dirty.playlist_shuffle);
        assert_eq!(dirty.playback_speed, 1.0);
        assert_eq!(dirty.dimmer, 0.0);
        assert!(!dirty.global_hotkeys);

        assert_eq!(clamp_playback_speed(0.05), 0.25);
        assert_eq!(clamp_playback_speed(5.0), 2.0);
        assert_eq!(clamp_playback_speed(f32::NEG_INFINITY), 1.0);
        assert_eq!(clamp_dimmer(-0.2), 0.0);
        assert_eq!(clamp_dimmer(0.95), 0.75);
        assert_eq!(clamp_dimmer(f32::NAN), 0.0);
        assert_eq!(normalize_playlist_interval(0), 0);
        assert_eq!(normalize_playlist_interval(5), 15);
        assert_eq!(normalize_playlist_interval(15), 15);
        assert_eq!(normalize_playlist_interval(29), 30);
        assert_eq!(normalize_playlist_interval(30), 30);
        assert_eq!(normalize_playlist_interval(60), 60);
        assert_eq!(normalize_playlist_interval(180), 60);

        // Round-trip save & load
        let custom = AppConfig {
            playlist_interval_mins: 30,
            playlist_shuffle: true,
            playback_speed: 1.5,
            dimmer: 0.45,
            global_hotkeys: false,
            ..AppConfig::default()
        };
        custom.save_to(&path).unwrap();
        let reloaded = AppConfig::load_from(&path);
        assert_eq!(reloaded.playlist_interval_mins, 30);
        assert!(reloaded.playlist_shuffle);
        assert!((reloaded.playback_speed - 1.5).abs() < 0.001);
        assert!((reloaded.dimmer - 0.45).abs() < 0.001);
        assert!(!reloaded.global_hotkeys);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn playlist_sequential_wraps_and_skips_missing_or_remote_items() {
        let items = vec![
            WallpaperItem {
                id: "a".into(),
                name: "A".into(),
                path: r"C:\valid-a.mp4".into(),
            },
            WallpaperItem {
                id: "b".into(),
                name: "B".into(),
                path: r"\\server\share\remote.mp4".into(),
            },
            WallpaperItem {
                id: "c".into(),
                name: "C".into(),
                path: r"C:\valid-c.mp4".into(),
            },
            WallpaperItem {
                id: "d".into(),
                name: "D".into(),
                path: r"C:\missing-d.mp4".into(),
            },
        ];
        let is_valid = |p: &Path| {
            p == Path::new(r"C:\valid-a.mp4") || p == Path::new(r"C:\valid-c.mp4")
        };

        // From A -> skips B (remote) -> C
        assert_eq!(
            select_next_wallpaper_id(&items, Some("a"), false, is_valid, |_| 0).as_deref(),
            Some("c")
        );
        // From C -> skips D (missing) -> wraps to A
        assert_eq!(
            select_next_wallpaper_id(&items, Some("c"), false, is_valid, |_| 0).as_deref(),
            Some("a")
        );
        // From None -> picks first valid (A)
        assert_eq!(
            select_next_wallpaper_id(&items, None, false, is_valid, |_| 0).as_deref(),
            Some("a")
        );
        // Only one valid item and it is already active -> None
        let only_a = |p: &Path| p == Path::new(r"C:\valid-a.mp4");
        assert_eq!(
            select_next_wallpaper_id(&items, Some("a"), false, only_a, |_| 0),
            None
        );
        // Only one valid item, active is missing -> recovers to A
        assert_eq!(
            select_next_wallpaper_id(&items, Some("d"), false, only_a, |_| 0).as_deref(),
            Some("a")
        );
        // Zero valid items -> None
        assert_eq!(
            select_next_wallpaper_id(&items, Some("a"), false, |_| false, |_| 0),
            None
        );
    }

    #[test]
    fn playlist_shuffle_never_repeats_active_when_other_valid_items_exist() {
        let items = vec![
            WallpaperItem {
                id: "a".into(),
                name: "A".into(),
                path: r"C:\a.mp4".into(),
            },
            WallpaperItem {
                id: "b".into(),
                name: "B".into(),
                path: r"C:\missing.mp4".into(),
            },
            WallpaperItem {
                id: "c".into(),
                name: "C".into(),
                path: r"C:\c.mp4".into(),
            },
            WallpaperItem {
                id: "d".into(),
                name: "D".into(),
                path: r"C:\d.mp4".into(),
            },
        ];
        let is_valid = |p: &Path| p != Path::new(r"C:\missing.mp4");

        for draw in 0..8 {
            let next =
                select_next_wallpaper_id(&items, Some("a"), true, is_valid, |_| draw).unwrap();
            assert_ne!(next, "a");
            assert_ne!(next, "b");
            assert!(next == "c" || next == "d");
        }

        // Only 2 valid items (A, C): from A must always pick C
        let two_valid =
            |p: &Path| p == Path::new(r"C:\a.mp4") || p == Path::new(r"C:\c.mp4");
        for draw in 0..5 {
            assert_eq!(
                select_next_wallpaper_id(&items, Some("a"), true, two_valid, |_| draw).as_deref(),
                Some("c")
            );
        }

        // Only 1 valid item and already active -> None
        let one_valid = |p: &Path| p == Path::new(r"C:\a.mp4");
        assert_eq!(
            select_next_wallpaper_id(&items, Some("a"), true, one_valid, |_| 0),
            None
        );
    }

    #[test]
    fn playlist_timer_only_advances_while_playing_and_resets_on_manual_switch() {
        let t0 = Instant::now();
        let mut timer = PlaylistTimer::new();

        // Off interval never fires
        timer.reset(t0, true);
        assert!(!timer.is_due(t0 + Duration::from_secs(3600), 0));

        // 10m playing -> pause for 30m -> still not due (only 10m elapsed)
        let t1 = t0 + Duration::from_secs(10 * 60);
        timer.sync_playing(t1, false);
        assert!(!timer.is_due(t1 + Duration::from_secs(30 * 60), 15));

        // Resume at t2, play 4m -> 14m total (not due), play 1m more -> 15m (due!)
        let t2 = t1 + Duration::from_secs(30 * 60);
        timer.sync_playing(t2, true);
        assert!(!timer.is_due(t2 + Duration::from_secs(4 * 60), 15));
        assert!(timer.is_due(t2 + Duration::from_secs(5 * 60), 15));

        // Manual switch resets accumulated clock
        let t3 = t2 + Duration::from_secs(5 * 60);
        timer.reset(t3, true);
        assert!(!timer.is_due(t3 + Duration::from_secs(14 * 60), 15));
        assert!(timer.is_due(t3 + Duration::from_secs(15 * 60), 15));
    }

    #[test]
    fn playlist_error_recovery_advances_past_failed_items_and_stops_when_all_fail() {
        let items = vec![
            WallpaperItem {
                id: "broken-1".into(),
                name: "Broken 1".into(),
                path: r"C:\broken-1.mp4".into(),
            },
            WallpaperItem {
                id: "broken-2".into(),
                name: "Broken 2".into(),
                path: r"C:\broken-2.mp4".into(),
            },
            WallpaperItem {
                id: "healthy".into(),
                name: "Healthy".into(),
                path: r"C:\healthy.mp4".into(),
            },
        ];
        let all_exist = |_: &Path| true;
        let t0 = Instant::now();
        let mut recovery = PlaylistErrorRecovery::new();
        let mut active = Some("broken-1".to_string());

        // Pause/auto-pause suppresses retry scheduling completely
        recovery.sync_error_state(t0, active.as_deref(), true, false);
        assert!(!recovery.has_pending_retry());
        assert!(!recovery.take_due_retry(t0 + ERROR_RETRY_DELAY));

        // Active item fails while rotation is active -> schedules bounded 3s retry
        recovery.sync_error_state(t0, active.as_deref(), true, true);
        assert!(recovery.has_pending_retry());
        assert!(!recovery.take_due_retry(t0 + Duration::from_secs(2)));
        assert!(recovery.take_due_retry(t0 + ERROR_RETRY_DELAY));

        // Advances to broken-2, skipping broken-1
        active = select_next_wallpaper_id_excluding(
            &items,
            active.as_deref(),
            false,
            recovery.failed_ids(),
            all_exist,
            |_| 0,
        );
        assert_eq!(active.as_deref(), Some("broken-2"));

        // broken-2 also fails -> after 3s advances to healthy, skipping both broken-1 and broken-2
        let t1 = t0 + ERROR_RETRY_DELAY;
        recovery.sync_error_state(t1, active.as_deref(), true, true);
        assert!(recovery.take_due_retry(t1 + ERROR_RETRY_DELAY));
        active = select_next_wallpaper_id_excluding(
            &items,
            active.as_deref(),
            false,
            recovery.failed_ids(),
            all_exist,
            |_| 0,
        );
        assert_eq!(active.as_deref(), Some("healthy"));

        // Healthy plays cleanly -> no pending retry
        let t2 = t1 + ERROR_RETRY_DELAY;
        recovery.sync_error_state(t2, active.as_deref(), false, true);
        assert!(!recovery.has_pending_retry());

        // Now suppose healthy ALSO fails -> all 3 items failed -> marks exhausted and stops forever
        recovery.sync_error_state(t2, active.as_deref(), true, true);
        assert!(recovery.take_due_retry(t2 + ERROR_RETRY_DELAY));
        let next = select_next_wallpaper_id_excluding(
            &items,
            active.as_deref(),
            false,
            recovery.failed_ids(),
            all_exist,
            |_| 0,
        );
        assert_eq!(next, None);
        recovery.mark_exhausted();
        assert!(recovery.is_exhausted());

        // Subsequent ticks NEVER reschedule or spin
        let t3 = t2 + ERROR_RETRY_DELAY;
        recovery.sync_error_state(t3, active.as_deref(), true, true);
        assert!(!recovery.has_pending_retry());
        assert!(!recovery.take_due_retry(t3 + Duration::from_secs(60)));

        // Manual intervention / library change clears failed set & exhausted flag
        recovery.clear();
        assert!(!recovery.is_exhausted());
        assert!(recovery.failed_ids().is_empty());
    }
}
