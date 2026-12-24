use std::{
    collections::{HashMap, VecDeque},
    ffi::OsString,
    mem::size_of,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, HANDLE, HWND, SIZE, WAIT_OBJECT_0},
        Graphics::Gdi::*,
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            Registry::*,
            Threading::{CreateEventW, SetEvent, INFINITE},
        },
        UI::{
            Controls::Dialogs::{
                GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OPENFILENAMEW,
            },
            Shell::{
                IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
                SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY,
            },
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Debug, Clone)]
pub struct RawThumb {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<String, Option<RawThumb>>,
    pending: VecDeque<String>,
    generation: u64,
    version: u64,
    stopped: bool,
}

pub struct ThumbnailLoader {
    cache: Arc<Mutex<Cache>>,
    wake: Option<Arc<OwnedHandle>>,
    worker: Option<JoinHandle<()>>,
}

impl ThumbnailLoader {
    pub fn new() -> Self {
        let cache = Arc::new(Mutex::new(Cache::default()));
        let wake = unsafe { CreateEventW(None, false, false, None) }
            .ok()
            .map(|event| Arc::new(unsafe { OwnedHandle::from_raw_handle(event.0) }));
        let worker = wake.as_ref().and_then(|event| {
            let event = Arc::clone(event);
            let cache = Arc::clone(&cache);
            thread::Builder::new()
                .name("ChalzWall thumbnails".into())
                .spawn(move || {
                    if let Ok(_sta) = Sta::enter() {
                        run_loader(&cache, &event);
                    }
                    cache.lock().unwrap().stopped = true;
                })
                .ok()
        });
        if worker.is_none() {
            cache.lock().unwrap().stopped = true;
        }
        Self {
            cache,
            wake,
            worker,
        }
    }

    pub fn version(&self) -> u64 {
        self.cache.lock().unwrap().version
    }

    pub fn get_async(&self, path: &str) -> Option<RawThumb> {
        let mut cache = self.cache.lock().unwrap();
        if let Some(entry) = cache.entries.get(path) {
            return entry.clone();
        }
        if !cache.stopped {
            cache.entries.insert(path.to_owned(), None);
            cache.pending.push_back(path.to_owned());
            self.signal();
        }
        None
    }

    pub fn clear_cache(&self) {
        let mut cache = self.cache.lock().unwrap();
        cache.entries.clear();
        cache.pending.clear();
        cache.generation = cache.generation.wrapping_add(1);
        cache.version = cache.version.wrapping_add(1);
    }

    fn signal(&self) {
        if let Some(event) = &self.wake {
            unsafe {
                let _ = SetEvent(HANDLE(event.as_raw_handle()));
            }
        }
    }
}

impl Drop for ThumbnailLoader {
    fn drop(&mut self) {
        self.cache.lock().unwrap().stopped = true;
        self.signal();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Sta;

impl Sta {
    fn enter() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Sta {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn run_loader(cache: &Mutex<Cache>, event: &OwnedHandle) {
    let handles = [HANDLE(event.as_raw_handle())];
    loop {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let request = {
            let mut cache = cache.lock().unwrap();
            if cache.stopped {
                return;
            }
            cache
                .pending
                .pop_front()
                .map(|path| (path, cache.generation))
        };
        if let Some((path, generation)) = request {
            let thumbnail = load_thumbnail(&path);
            let mut cache = cache.lock().unwrap();
            if cache.generation == generation && !cache.stopped {
                cache.entries.insert(path, thumbnail);
                cache.version = cache.version.wrapping_add(1);
            }
        } else {
            let ready =
                unsafe { MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT) };
            if ready.0 != WAIT_OBJECT_0.0 && ready.0 != WAIT_OBJECT_0.0 + 1 {
                return;
            }
        }
    }
}

fn load_thumbnail(path: &str) -> Option<RawThumb> {
    if !is_local_video_path(Path::new(path)) {
        return None;
    }
    unsafe {
        let path: Vec<_> = path.encode_utf16().chain([0]).collect();
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
        let size = SIZE { cx: 320, cy: 180 };
        let bitmap = factory
            .GetImage(size, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)
            .or_else(|_| factory.GetImage(size, SIIGBF_RESIZETOFIT))
            .ok()?;
        let result = read_bitmap(bitmap);
        let _ = DeleteObject(bitmap);
        result
    }
}

fn read_bitmap(bitmap: HBITMAP) -> Option<RawThumb> {
    let mut description = BITMAP::default();
    unsafe {
        if GetObjectW(
            bitmap,
            size_of::<BITMAP>() as i32,
            Some((&mut description as *mut BITMAP).cast()),
        ) == 0
        {
            return None;
        }
    }
    let width = description.bmWidth;
    let height = description.bmHeight.checked_abs()?;
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0; width as usize * height as usize * 4];
    unsafe {
        let dc = GetDC(None);
        if dc.is_invalid() {
            return None;
        }
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(bgra.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        if rows != height {
            return None;
        }
    }
    // GDI can return an unused zero alpha byte for opaque Shell bitmaps.
    if bgra.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
    }
    Some(RawThumb {
        width: width as u32,
        height: height as u32,
        bgra,
    })
}

pub fn browse_for_video(owner: HWND) -> Option<PathBuf> {
    let _sta = Sta::enter().ok()?;
    let mut path = vec![0u16; 32768];
    let filter: Vec<_> = "Video files\0*.mp4;*.mov;*.webm;*.mkv;*.wmv;*.m4v\0\0"
        .encode_utf16()
        .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let end = path.iter().position(|&unit| unit == 0)?;
    let path = PathBuf::from(OsString::from_wide(&path[..end]));
    is_supported_video_path(&path).then_some(path)
}

pub fn is_supported_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["mp4", "mov", "webm", "mkv", "wmv", "m4v"]
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
}

/// Enforces strictly local absolute Windows drive paths (`C:\...`, `\\?\C:\...`) on
/// non-remote local volumes (`GetDriveTypeW` rejects mapped network drives `DRIVE_REMOTE`),
/// rejecting URLs (`http://`, `https://`, `file://`), UNC shares, and drive-relative paths.
pub fn is_local_video_path(path: &Path) -> bool {
    is_local_video_path_with(path, is_local_drive_volume)
}

fn is_local_video_path_with<F>(path: &Path, is_local_drive: F) -> bool
where
    F: FnOnce(u8) -> bool,
{
    if !is_supported_video_path(path) {
        return false;
    }
    let Some(s) = path.to_str() else {
        return false;
    };
    if s.contains("://") {
        return false;
    }
    let mut comps = path.components();
    let drive_letter = match comps.next() {
        Some(std::path::Component::Prefix(prefix)) => match prefix.kind() {
            std::path::Prefix::Disk(letter) | std::path::Prefix::VerbatimDisk(letter) => letter,
            _ => return false,
        },
        _ => return false,
    };
    if !matches!(comps.next(), Some(std::path::Component::RootDir)) {
        return false;
    }
    is_local_drive(drive_letter)
}

fn is_local_drive_volume(drive_letter: u8) -> bool {
    let root = [drive_letter as u16, b':' as u16, b'\\' as u16, 0];
    let drive_type =
        unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(PCWSTR(root.as_ptr())) };
    // DRIVE_REMOVABLE(2), DRIVE_FIXED(3), DRIVE_CDROM(5), DRIVE_RAMDISK(6); excludes DRIVE_REMOTE(4).
    matches!(drive_type, 2 | 3 | 5 | 6)
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("ChalzWall");

pub fn is_startup_enabled() -> bool {
    let mut size = 0;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
    }
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    let mut key = HKEY::default();
    unsafe {
        let result = if enabled {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, KEY_SET_VALUE, &mut key)
        };
        if !enabled && result == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        result.ok().map_err(|error| error.to_string())?;

        let result = if enabled {
            (|| {
                let path = std::env::current_exe().map_err(|error| error.to_string())?;
                let value: Vec<_> = [u16::from(b'"')]
                    .into_iter()
                    .chain(path.as_os_str().encode_wide())
                    .chain([u16::from(b'"'), 0])
                    .flat_map(u16::to_le_bytes)
                    .collect();
                RegSetValueExW(key, RUN_VALUE, 0, REG_SZ, Some(&value))
                    .ok()
                    .map_err(|error| error.to_string())
            })()
        } else {
            let status = RegDeleteValueW(key, RUN_VALUE);
            if status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                status.ok().map_err(|error| error.to_string())
            }
        };
        let _ = RegCloseKey(key);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn matches_supported_extensions_case_insensitively() {
        for extension in ["MP4", "mov", "webM", "mkv", "WMV", "m4v"] {
            assert!(is_supported_video_path(Path::new(&format!(
                "wallpaper.{extension}"
            ))));
        }
        for name in ["wallpaper", "wallpaper.mp4.exe", "wallpaper.avi"] {
            assert!(!is_supported_video_path(Path::new(name)));
        }
    }

    #[test]
    fn rejects_network_urls_unc_shares_and_relative_paths() {
        let local_only = |letter: u8| matches!(letter.to_ascii_uppercase(), b'C' | b'D');
        for allowed in [r"C:\Videos\clip.mp4", r"D:\wall\loop.WebM", r"\\?\C:\clip.mov"] {
            assert!(
                is_local_video_path_with(Path::new(allowed), local_only),
                "expected local: {allowed}"
            );
        }
        // Mapped remote drive letter (e.g. Z:) rejected by drive-type check.
        assert!(!is_local_video_path_with(
            Path::new(r"Z:\shared\clip.mp4"),
            local_only
        ));
        for rejected in [
            "https://example.com/video.mp4",
            "http://127.0.0.1/video.mp4",
            "file:///C:/Videos/clip.mp4",
            r"\\server\share\clip.mp4",
            r"\\?\UNC\server\share\clip.mp4",
            r"C:relative.mp4",
            r"relative\clip.mp4",
            r"C:\Videos\not_a_video.exe",
        ] {
            assert!(
                !is_local_video_path_with(Path::new(rejected), |_| true),
                "expected rejected: {rejected}"
            );
        }
    }

    #[test]
    fn a_request_wakes_the_sta_worker_and_drop_joins_it() {
        let loader = ThumbnailLoader::new();
        assert!(loader.worker.is_some());
        let version = loader.version();
        // An invalid Windows file name ensures the Shell lookup fails without decoding.
        assert!(loader.get_async("?:/invalid*.mp4").is_none());
        let deadline = Instant::now() + Duration::from_secs(5);
        while loader.version() == version && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(loader.version(), version);
        loader.clear_cache();
        let cache = Arc::clone(&loader.cache);
        assert!(cache.lock().unwrap().entries.is_empty());
        drop(loader);
        assert!(cache.lock().unwrap().stopped);
    }
}
