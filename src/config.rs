use serde::{Deserialize, Serialize};
use std::os::windows::ffi::OsStrExt;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows::{
    core::PCWSTR,
    Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
};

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
        }
    }
}

fn default_true() -> bool {
    true
}

pub(crate) fn clamp_volume(volume: f32) -> f32 {
    if volume.is_nan() {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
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
            ..self.clone()
        }
    }

    pub fn active_item(&self) -> Option<&WallpaperItem> {
        let id = self.active_id.as_deref()?;
        self.library.iter().find(|item| item.id == id)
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
}
