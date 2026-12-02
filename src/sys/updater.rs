use super::winhttp;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{w, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, DuplicateHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS,
    ERROR_UNABLE_TO_MOVE_REPLACEMENT, ERROR_UNABLE_TO_MOVE_REPLACEMENT_2, HANDLE, WAIT_ABANDONED,
    WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};
use windows::Win32::Storage::FileSystem::{
    FileIdInfo, GetFileInformationByHandleEx, MoveFileExW, ReplaceFileW,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_ID_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, MOVEFILE_REPLACE_EXISTING,
    MOVEFILE_WRITE_THROUGH, MOVE_FILE_FLAGS,
};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, CreateProcessW, DeleteProcThreadAttributeList, GetCurrentProcess,
    GetProcessId, InitializeProcThreadAttributeList, OpenEventW, QueryFullProcessImageNameW,
    ReleaseMutex, SetEvent, TerminateProcess, UpdateProcThreadAttribute, WaitForMultipleObjects,
    WaitForSingleObject, CREATE_NO_WINDOW, EVENT_MODIFY_STATE, EXTENDED_STARTUPINFO_PRESENT,
    INFINITE, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    STARTUPINFOEXW,
};

const RELEASES_URL_PREFIX: &str = "https://github.com/chals1029/ChalzWall/releases/";

const UPDATE_ASSET: &str = "ChalzWall.exe";
const CHECKSUM_ASSET: &str = "SHA256SUMS.txt";
const MAX_RELEASE_BYTES: usize = 2 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: usize = 64 * 1024;
const REPLACEMENT_READY_PREFIX: &str = r"Local\ChalzWall_ReplacementReady_";
const MAX_UPDATE_BYTES: usize = 16 * 1024 * 1024;
const READY_TIMEOUT_MS: u32 = 10_000;
const STALE_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
const APPLY_MUTEX: PCWSTR = w!("Global\\ChalzWall_UpdateApply");
const LOCAL_APPLY_MUTEX: PCWSTR = w!("Local\\ChalzWall_UpdateApply");
static STAGING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub url: String,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct InstallableUpdate {
    release: UpdateInfo,
    expected_sha256: String,
}

impl InstallableUpdate {
    pub fn release(&self) -> &UpdateInfo {
        &self.release
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading(String),
    Installing(String),
    Error(String),
}

#[derive(Debug)]
pub struct StagedUpdate {
    staged_exe: PathBuf,
    target_exe: PathBuf,
    verified_file: File,
    expected_sha256: String,
    _directories: Vec<File>,
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (Version::parse(current), Version::parse(candidate)) {
        (Some(current), Some(candidate)) => candidate > current,
        _ => false,
    }
}

pub fn is_safe_release_url(url: &str) -> bool {
    url.strip_prefix(RELEASES_URL_PREFIX).is_some_and(|path| {
        path.split('/')
            .all(|segment| segment != "." && is_safe_tag(segment))
    })
}

/// Performs a synchronous network request. Call this off the UI thread.
pub fn check_latest_release() -> Result<Option<InstallableUpdate>, String> {
    let body = winhttp::get_text(
        "https://api.github.com/repos/chals1029/ChalzWall/releases?per_page=5",
        "application/vnd.github+json",
        MAX_RELEASE_BYTES,
        "GitHub Releases",
    )?;
    parse_releases(&body, current_version())?
        .map(|release| {
            verify_release_checksum(release, |url| {
                winhttp::get_text(
                    url,
                    "application/octet-stream",
                    MAX_CHECKSUM_BYTES,
                    "Update checksums",
                )
            })
        })
        .transpose()
}

fn verify_release_checksum(
    release: UpdateInfo,
    fetch_manifest: impl FnOnce(&str) -> Result<String, String>,
) -> Result<InstallableUpdate, String> {
    let (_, checksum_url) = validated_download(&release)?;
    let expected_sha256 = parse_sha256_sums(&fetch_manifest(checksum_url)?)?;
    Ok(InstallableUpdate {
        release,
        expected_sha256,
    })
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Version<'a> {
    // Length first lets decimal components compare numerically without integer overflow.
    core: [(usize, &'a str); 3],
    stage: ReleaseStage<'a>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum ReleaseStage<'a> {
    Prerelease(Vec<PrereleaseIdentifier<'a>>),
    Stable,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum PrereleaseIdentifier<'a> {
    Numeric(usize, &'a str),
    Text(&'a str),
}

impl<'a> Version<'a> {
    fn parse(tag: &'a str) -> Option<Self> {
        let tag = without_tag_prefix(tag);
        let (version, build) = tag
            .split_once('+')
            .map_or((tag, None), |(version, build)| (version, Some(build)));
        if build.is_some_and(|build| !build.split('.').all(valid_identifier)) {
            return None;
        }
        let (core, stage) = match version.split_once('-') {
            Some((core, pre)) => {
                let identifiers = pre
                    .split('.')
                    .map(PrereleaseIdentifier::parse)
                    .collect::<Option<Vec<_>>>()?;
                (core, ReleaseStage::Prerelease(identifiers))
            }
            None => (version, ReleaseStage::Stable),
        };
        let mut components = core.split('.');
        let mut core = [(0, ""); 3];
        for component in &mut core {
            let digits = components.next()?;
            if digits.is_empty()
                || has_leading_zero(digits)
                || !digits.bytes().all(|byte| byte.is_ascii_digit())
            {
                return None;
            }
            *component = (digits.len(), digits);
        }
        if components.next().is_some() {
            return None;
        }
        Some(Self { core, stage })
    }
}

impl<'a> PrereleaseIdentifier<'a> {
    fn parse(id: &'a str) -> Option<Self> {
        if !valid_identifier(id) {
            return None;
        }
        if id.bytes().all(|byte| byte.is_ascii_digit()) {
            return (!has_leading_zero(id)).then_some(Self::Numeric(id.len(), id));
        }
        Some(Self::Text(id))
    }
}

fn without_tag_prefix(tag: &str) -> &str {
    tag.strip_prefix(['v', 'V']).unwrap_or(tag)
}

fn has_leading_zero(digits: &str) -> bool {
    digits.len() > 1 && digits.starts_with('0')
}

fn valid_identifier(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn is_safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.contains("..")
        && tag
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[derive(Deserialize)]
struct Release {
    #[serde(default)]
    draft: bool,
    tag_name: Option<String>,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
}

fn asset_url(tag: &str, asset: &str) -> String {
    format!("{RELEASES_URL_PREFIX}download/{tag}/{asset}")
}

fn normalize_sha256(value: &str) -> Option<String> {
    (value.len() == 64 && valid_hex(value)).then(|| value.to_ascii_lowercase())
}

fn parse_sha256_sums(manifest: &str) -> Result<String, String> {
    let mut checksum = None;
    for line in manifest.trim_start_matches('\u{feff}').lines() {
        let Some((hash, filename)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        let filename = filename.trim_start();
        if filename.strip_prefix('*').unwrap_or(filename) != UPDATE_ASSET {
            continue;
        }
        if checksum.is_some() {
            return Err("SHA256SUMS.txt contains multiple entries for ChalzWall.exe".into());
        }
        checksum = Some(normalize_sha256(hash).ok_or("Invalid SHA-256 for ChalzWall.exe")?);
    }
    checksum.ok_or_else(|| "SHA256SUMS.txt has no SHA-256 entry for ChalzWall.exe".into())
}

fn parse_releases(payload: &str, current: &str) -> Result<Option<UpdateInfo>, String> {
    let releases: Vec<Release> = serde_json::from_str(payload)
        .map_err(|err| format!("Invalid GitHub releases data: {err}"))?;
    let latest = releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let tag = release.tag_name.as_deref().filter(|tag| is_safe_tag(tag))?;
            Some((Version::parse(tag)?, tag, release))
        })
        .max_by(|a, b| a.0.cmp(&b.0));

    Ok(latest
        .filter(|(_, tag, _)| is_newer_version(current, tag))
        .map(|(_, tag, release)| {
            let has_asset = |name| release.assets.iter().any(|asset| asset.name == name);
            UpdateInfo {
                version: without_tag_prefix(tag).to_owned(),
                tag: tag.to_owned(),
                url: format!("{RELEASES_URL_PREFIX}tag/{tag}"),
                download_url: has_asset(UPDATE_ASSET).then(|| asset_url(tag, UPDATE_ASSET)),
                checksum_url: has_asset(CHECKSUM_ASSET).then(|| asset_url(tag, CHECKSUM_ASSET)),
            }
        }))
}

fn validated_download(info: &UpdateInfo) -> Result<(&str, &str), String> {
    let url = info
        .download_url
        .as_deref()
        .ok_or("Release has no ChalzWall.exe asset")?;
    let checksum_url = info
        .checksum_url
        .as_deref()
        .ok_or("Release has no SHA256SUMS.txt asset")?;
    if !is_safe_release_url(&info.url)
        || !is_newer_version(current_version(), &info.tag)
        || !is_safe_tag(&info.tag)
        || url != asset_url(&info.tag, UPDATE_ASSET)
        || checksum_url != asset_url(&info.tag, CHECKSUM_ASSET)
    {
        return Err("Unsafe update release or download URL".into());
    }
    Ok((url, checksum_url))
}

fn updates_dir() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(path).join("ChalzWall").join("updates"))
        .ok_or_else(|| "LOCALAPPDATA is unavailable".into())
}

fn random_suffix() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes).map_err(|err| io::Error::other(err.to_string()))?;
    Ok(format!("{:032x}", u128::from_ne_bytes(bytes)))
}

fn probe_install_folder(folder: &Path) -> io::Result<()> {
    let path = folder.join(format!("{}.update-probe", random_suffix()?));
    drop(File::create_new(&path)?);
    fs::remove_file(path)
}

pub fn download_and_stage_update(update: &InstallableUpdate) -> Result<StagedUpdate, String> {
    let info = update.release();
    let (url, _) = validated_download(info)?;
    let target_exe =
        std::env::current_exe().map_err(|err| format!("Find installed executable: {err}"))?;
    let mut directories = pin_target_directories(&target_exe)
        .map_err(|err| format!("Validate installed executable: {err}"))?;
    validate_executable(&target_exe)
        .map_err(|err| format!("Validate installed executable: {err}"))?;
    let folder = target_exe.parent().ok_or("Install folder is unavailable")?;
    probe_install_folder(folder)
        .map_err(|_| "Install folder is read-only — download from GitHub instead")?;

    let _staging = STAGING
        .lock()
        .map_err(|_| "Update staging is unavailable")?;
    let dir = updates_dir()?;
    directories.extend(
        open_staging_directories(&dir, true).map_err(|err| format!("Open update folder: {err}"))?,
    );
    let nonce = random_suffix().map_err(|err| format!("Generate update filename: {err}"))?;
    let staged_exe = dir.join(format!("ChalzWall-{}-{nonce}.exe", info.tag));
    let part_path = append_suffix(&staged_exe, ".part");

    winhttp::download_file(url, MAX_UPDATE_BYTES, &part_path)?;
    let verified_file =
        match pin_verified_download(&part_path, &staged_exe, &update.expected_sha256) {
            Ok(file) => file,
            Err(err) => {
                let _ = remove_if_present(&part_path);
                return Err(err);
            }
        };

    Ok(StagedUpdate {
        staged_exe,
        target_exe,
        verified_file,
        expected_sha256: update.expected_sha256.clone(),
        _directories: directories,
    })
}

fn reject_reparse(attributes: u32) -> io::Result<()> {
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected reparse point",
        ));
    }
    Ok(())
}

fn open_pinned_directory(path: &Path) -> io::Result<File> {
    let file = File::options()
        .read(true)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let metadata = file.metadata()?;
    reject_reparse(metadata.file_attributes())?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "Expected an update directory",
        ));
    }
    Ok(file)
}

fn validate_drive_path(path: &Path) -> io::Result<()> {
    let mut components = path.components();
    if matches!(
        components.next(),
        Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    ) && components.next() == Some(Component::RootDir)
        && components.all(|component| {
            matches!(component, Component::Normal(name)
            if !name.encode_wide().any(|ch| ch == u16::from(b':') || ch == 0))
        })
    {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an absolute drive path",
        ))
    }
}

/// Pins each directory in order so an already-checked ancestor cannot be renamed
/// while the next component is opened. Executable and sidecar leaves are checked separately.
fn verify_no_reparse_ancestry(directory: &Path) -> io::Result<Vec<File>> {
    open_ancestor_chain(directory, open_pinned_directory)
}

fn open_ancestor_chain<T>(
    directory: &Path,
    open: impl FnMut(&Path) -> io::Result<T>,
) -> io::Result<Vec<T>> {
    validate_drive_path(directory)?;
    let ancestors: Vec<_> = directory
        .ancestors()
        .take_while(|path| path.has_root())
        .collect();
    ancestors.into_iter().rev().map(open).collect()
}

fn open_staging_directories(dir: &Path, create: bool) -> io::Result<Vec<File>> {
    validate_drive_path(dir)?;
    let app = dir.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let base = app.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut directories = verify_no_reparse_ancestry(base)?;
    for path in [app, dir] {
        if create {
            match fs::create_dir(path) {
                Ok(()) => {}
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err),
            }
        }
        directories.push(open_pinned_directory(path)?);
    }
    Ok(directories)
}

fn open_verified_candidate(path: &Path, sharing: u32) -> io::Result<File> {
    let file = File::options()
        .read(true)
        .share_mode(sharing)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let metadata = file.metadata()?;
    reject_reparse(metadata.file_attributes())?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Expected an executable file",
        ));
    }
    Ok(file)
}

type FileIdentity = (u64, [u8; 16]);

#[derive(Debug, PartialEq, Eq)]
struct ExecutableFingerprint {
    id: FileIdentity,
    sha256: String,
}

fn encode_file_id((volume, id): FileIdentity) -> String {
    format!("{volume:016x}:{:032x}", u128::from_be_bytes(id))
}

fn parse_file_id(text: &str) -> Option<FileIdentity> {
    let (volume, id) = text.split_once(':')?;
    if volume.len() != 16 || id.len() != 32 || !valid_hex(volume) || !valid_hex(id) {
        return None;
    }
    Some((
        u64::from_str_radix(volume, 16).ok()?,
        u128::from_str_radix(id, 16).ok()?.to_be_bytes(),
    ))
}

fn valid_hex(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn file_identity(file: &File) -> windows::core::Result<FileIdentity> {
    let mut id = FILE_ID_INFO::default();
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )?;
    }
    Ok((id.VolumeSerialNumber, id.FileId.Identifier))
}

fn pin_verified_download(
    part_path: &Path,
    staged_exe: &Path,
    expected: &str,
) -> Result<File, String> {
    let mut file = open_verified_candidate(part_path, (FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .map_err(|err| format!("Open downloaded update: {err}"))?;
    verify_download(&mut file, expected)?;
    let id = file_identity(&file).map_err(|err| format!("Identify verified download: {err}"))?;
    move_file(part_path, staged_exe, MOVEFILE_WRITE_THROUGH)
        .map_err(|err| format!("Stage verified update: {err}"))?;

    // The rename needs delete sharing on the first handle. Pin the same file
    // under its final name with both write and delete sharing disabled.
    let pinned = open_verified_candidate(staged_exe, FILE_SHARE_READ.0)
        .map_err(|err| format!("Lock staged executable: {err}"))?;
    if file_identity(&pinned).map_err(|err| format!("Identify staged executable: {err}"))? != id {
        return Err("The staged executable changed after verification".into());
    }
    Ok(pinned)
}

fn sha256_file(file: &mut File) -> io::Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = Sha256::new();
    io::copy(file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn verify_download(file: &mut File, expected: &str) -> Result<(), String> {
    if sha256_file(file).map_err(|err| format!("Hash downloaded update: {err}"))? != expected {
        return Err("Update SHA-256 does not match the release checksum".into());
    }
    let len = file
        .metadata()
        .map_err(|err| format!("Read update size: {err}"))?
        .len();
    validate_pe(file, len).map_err(|err| format!("Invalid update executable: {err}"))
}

fn validate_pe(file: &mut (impl Read + Seek), len: u64) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid PE header");
    let mut dos = [0; 64];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut dos)?;
    if &dos[..2] != b"MZ" {
        return Err(invalid());
    }
    let offset = u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]) as u64;
    if offset < dos.len() as u64 || offset + 4 > len {
        return Err(invalid());
    }
    let mut signature = [0; 4];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut signature)?;
    if &signature != b"PE\0\0" {
        return Err(invalid());
    }
    Ok(())
}

pub fn launch_apply_helper(staged: &StagedUpdate) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| format!("Find installed executable: {err}"))?;
    if exe != staged.target_exe {
        return Err("The installed executable path changed after staging".into());
    }
    validate_executable(&exe).map_err(|err| format!("Validate installed executable: {err}"))?;
    let candidate = open_verified_candidate(&staged.staged_exe, FILE_SHARE_READ.0)
        .map_err(|err| format!("Open staged executable: {err}"))?;
    let identity =
        |file| file_identity(file).map_err(|err| format!("Identify staged executable: {err}"));
    let source_id = identity(&staged.verified_file)?;
    if identity(&candidate)? != source_id {
        return Err("The staged executable changed after verification".into());
    }

    let parent = duplicate_parent_handle()
        .map_err(|err| format!("Duplicate update parent handle: {err}"))?;
    let nonce = random_suffix().map_err(|err| format!("Generate update handoff nonce: {err}"))?;
    let name = ready_event_name(std::process::id(), &nonce);
    let ready = unsafe {
        let handle = CreateEventW(None, true, false, PCWSTR(name.as_ptr()))
            .map_err(|err| format!("Create update handoff event: {err}"))?;
        let handle = OwnedHandle(handle);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("Update handoff event is already in use".into());
        }
        handle
    };
    let child = launch_with_handle(staged, source_id, &nonce, parent.0)
        .map_err(|err| format!("Launch update helper: {err}"))?;

    // Keep the parent running until the helper resolves the executable path.
    match unsafe { WaitForMultipleObjects(&[child.0, ready.0], false, 5_000) } {
        result if result.0 == WAIT_OBJECT_0.0 + 1 => Ok(()),
        WAIT_TIMEOUT => {
            unsafe {
                let _ = TerminateProcess(child.0, 1);
            }
            Err("Timed out waiting for the update helper".into())
        }
        _ => Err("The update helper could not prepare the update".into()),
    }
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn duplicate_parent_handle() -> windows::core::Result<OwnedHandle> {
    unsafe {
        let current = GetCurrentProcess();
        let mut handle = HANDLE::default();
        DuplicateHandle(
            current,
            current,
            current,
            &mut handle,
            (PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION).0,
            true,
            Default::default(),
        )?;
        Ok(OwnedHandle(handle))
    }
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

fn ready_event_name(pid: u32, nonce: &str) -> Vec<u16> {
    wide(OsStr::new(&format!(
        "Local\\ChalzWall_UpdateReady_{pid}_{nonce}"
    )))
}

struct HandleList {
    raw: LPPROC_THREAD_ATTRIBUTE_LIST,
    _storage: Vec<usize>,
}

impl Drop for HandleList {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.raw);
        }
    }
}

fn launch_with_handle(
    staged: &StagedUpdate,
    source_id: FileIdentity,
    nonce: &str,
    handle: HANDLE,
) -> windows::core::Result<OwnedHandle> {
    let mut size = 0;
    unsafe {
        // Windows reports the required buffer size on the initial null call.
        let _ = InitializeProcThreadAttributeList(
            LPPROC_THREAD_ATTRIBUTE_LIST::default(),
            1,
            0,
            &mut size,
        );
        let mut storage = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
        let raw = LPPROC_THREAD_ATTRIBUTE_LIST(storage.as_mut_ptr().cast());
        InitializeProcThreadAttributeList(raw, 1, 0, &mut size)?;
        // Attribute values must remain live until after the list is destroyed.
        let inherited = [handle];
        let attributes = HandleList {
            raw,
            _storage: storage,
        };
        UpdateProcThreadAttribute(
            attributes.raw,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            Some(inherited.as_ptr().cast()),
            std::mem::size_of_val(&inherited),
            None,
            None,
        )?;
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = attributes.raw;
        let mut process = PROCESS_INFORMATION::default();
        let exe = staged.staged_exe.as_os_str();
        let exe_wide = wide(exe);
        let parent_argument = format!("\" --apply-update {} --target-exe \"", handle.0 as usize);
        let binding_arguments = format!(
            "\" --expected-sha256 {} --staged-file-id {} --handoff {}",
            staged.expected_sha256,
            encode_file_id(source_id),
            nonce,
        );
        // Preserve spaces and non-Unicode Windows file names.
        let mut command: Vec<u16> = [b'"' as u16]
            .into_iter()
            .chain(exe.encode_wide())
            .chain(parent_argument.encode_utf16())
            .chain(staged.target_exe.as_os_str().encode_wide())
            .chain(binding_arguments.encode_utf16())
            .chain([0])
            .collect();
        CreateProcessW(
            PCWSTR(exe_wide.as_ptr()),
            PWSTR(command.as_mut_ptr()),
            None,
            None,
            true,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
            None,
            PCWSTR::null(),
            &startup.StartupInfo,
            &mut process,
        )?;
        drop(OwnedHandle(process.hThread));
        Ok(OwnedHandle(process.hProcess))
    }
}

pub fn apply_update_exit_code() -> Option<i32> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_none_or(|arg| arg != "--apply-update") {
        return None;
    }
    Some(match apply_update(&args) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("ChalzWall update failed: {err}");
            1
        }
    })
}

fn validate_target_path(target: &Path) -> io::Result<()> {
    validate_drive_path(target)?;
    if !target
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid target executable",
        ));
    }
    Ok(())
}

fn validate_executable(target: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(target)?;
    reject_reparse(metadata.file_attributes())?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an executable file",
        ));
    }
    Ok(())
}

fn pin_target_directories(target: &Path) -> io::Result<Vec<File>> {
    validate_target_path(target)?;
    verify_no_reparse_ancestry(target.parent().ok_or(io::ErrorKind::InvalidInput)?)
}

fn same_windows_path(left: &Path, right: &Path) -> io::Result<bool> {
    let left: Vec<_> = left.canonicalize()?.as_os_str().encode_wide().collect();
    let right: Vec<_> = right.canonicalize()?.as_os_str().encode_wide().collect();
    Ok(unsafe { CompareStringOrdinal(&left, &right, true) } == CSTR_EQUAL)
}

fn parent_image(parent: HANDLE) -> windows::core::Result<PathBuf> {
    let mut path = vec![0u16; 32_768];
    let mut size = path.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            parent,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut size,
        )?;
    }
    use std::os::windows::ffi::OsStringExt;
    Ok(PathBuf::from(OsString::from_wide(&path[..size as usize])))
}

struct ApplyArgs<'a> {
    parent: OwnedHandle,
    target: &'a Path,
    staged: ExecutableFingerprint,
    handoff: &'a str,
}

impl<'a> ApplyArgs<'a> {
    fn parse(args: &'a [OsString]) -> Result<Self, String> {
        let [_, _, parent, target_flag, target, hash_flag, hash, id_flag, id, handoff_flag, handoff] =
            args
        else {
            return Err("Invalid update helper arguments".into());
        };
        if target_flag != "--target-exe"
            || hash_flag != "--expected-sha256"
            || id_flag != "--staged-file-id"
            || handoff_flag != "--handoff"
        {
            return Err("Invalid update helper argument flags".into());
        }
        let sha256 = hash
            .to_str()
            .and_then(normalize_sha256)
            .ok_or("Invalid expected SHA-256")?;
        let id = id
            .to_str()
            .and_then(parse_file_id)
            .ok_or("Invalid staged file identity")?;
        let handoff = handoff
            .to_str()
            .filter(|value| value.len() == 32 && valid_hex(value))
            .ok_or("Invalid update handoff nonce")?;
        Ok(Self {
            parent: parse_handle(parent).ok_or("Invalid update parent handle")?,
            target: Path::new(target),
            staged: ExecutableFingerprint { id, sha256 },
            handoff,
        })
    }
}

fn verify_staged_binding(file: &mut File, expected: &ExecutableFingerprint) -> Result<(), String> {
    let id = file_identity(file).map_err(|err| format!("Identify staged executable: {err}"))?;
    if id != expected.id {
        return Err("Staged file identity does not match the update handoff".into());
    }
    verify_download(file, &expected.sha256)
}

fn apply_update(args: &[OsString]) -> Result<(), String> {
    let ApplyArgs {
        parent,
        target: expected_target,
        staged: expected_source,
        handoff,
    } = ApplyArgs::parse(args)?;
    let pid = unsafe { GetProcessId(parent.0) };
    if pid == 0 || pid == std::process::id() {
        return Err("Invalid update parent process".into());
    }

    let _lock = ApplyLock::acquire(0)?.ok_or("Another update is active")?;
    let target = parent_image(parent.0).map_err(|err| format!("Identify update parent: {err}"))?;
    let _target_directories = pin_target_directories(&target)
        .map_err(|err| format!("Pin update target directory: {err}"))?;
    let _expected_directories = pin_target_directories(expected_target)
        .map_err(|err| format!("Pin expected target directory: {err}"))?;
    let expected_target_pin = open_verified_candidate(expected_target, FILE_SHARE_READ.0)
        .map_err(|err| format!("Pin expected target: {err}"))?;
    let (original_pin, original) = open_fingerprinted_executable(&target, FILE_SHARE_READ.0)
        .map_err(|err| format!("Fingerprint installed executable: {err}"))?;
    if !same_windows_path(&target, expected_target)
        .map_err(|err| format!("Compare update target paths: {err}"))?
        || original.id
            != file_identity(&expected_target_pin)
                .map_err(|err| format!("Identify expected target: {err}"))?
    {
        return Err("Update target does not match the parent executable".into());
    }
    let staged = std::env::current_exe().map_err(|err| format!("Find update helper: {err}"))?;
    let dir = updates_dir()?;
    let staging_root_pins = open_staging_directories(&dir, false)
        .map_err(|err| format!("Open update folder: {err}"))?;
    let staged_dir = staged
        .parent()
        .ok_or("Missing staged executable directory")?;
    let staged_directories = verify_no_reparse_ancestry(staged_dir)
        .map_err(|err| format!("Pin staged executable directory: {err}"))?;
    if !same_windows_path(staged_dir, &dir)
        .map_err(|err| format!("Compare staging directories: {err}"))?
        || file_identity(
            staged_directories
                .last()
                .ok_or("Missing staged directory handle")?,
        )
        .map_err(|err| format!("Identify staged directory: {err}"))?
            != file_identity(
                staging_root_pins
                    .last()
                    .ok_or("Missing update directory handle")?,
            )
            .map_err(|err| format!("Identify update directory: {err}"))?
        || !staged
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| {
                name.strip_prefix("ChalzWall-")
                    .and_then(|name| name.strip_suffix(".exe"))
                    .is_some_and(is_safe_tag)
            })
    {
        return Err("Update helper is outside the staging directory".into());
    }
    let mut source = open_verified_candidate(&staged, FILE_SHARE_READ.0)
        .map_err(|err| format!("Pin staged executable: {err}"))?;
    verify_staged_binding(&mut source, &expected_source)?;
    if original.id == expected_source.id {
        return Err("Update helper and target are the same executable".into());
    }

    let name = ready_event_name(pid, handoff);
    let ready = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) }
        .map(OwnedHandle)
        .map_err(|err| format!("Open update handoff event: {err}"))?;
    unsafe { SetEvent(ready.0) }.map_err(|err| format!("Acknowledge update handoff: {err}"))?;
    wait_for_parent(parent.0)?;
    drop((original_pin, expected_target_pin));

    install_executable(
        &mut source,
        &expected_source,
        &target,
        &original,
        20,
        |target, pin, replacement| {
            if replacement {
                launch_and_wait_for_update(target, pin)
            } else {
                Command::new(target)
                    .spawn()
                    .map(|_| ())
                    .map_err(|err| err.to_string())
            }
        },
    )
}

fn parse_handle(raw: &OsStr) -> Option<OwnedHandle> {
    let value = raw.to_str()?.parse::<usize>().ok()?;
    (value > 0 && value <= isize::MAX as usize).then(|| OwnedHandle(HANDLE(value as *mut _)))
}

/// Holds the update mutex until the normal startup has claimed the singleton.
pub struct UpdateStartupGuard {
    _lock: ApplyLock,
}

pub fn lock_startup_against_update() -> Option<UpdateStartupGuard> {
    if replacement_event().is_some() {
        return None;
    }
    match ApplyLock::acquire(INFINITE) {
        Ok(lock) => lock.map(|lock| UpdateStartupGuard { _lock: lock }),
        Err(err) => {
            eprintln!("Guard ChalzWall startup: {err}");
            None
        }
    }
}

fn replacement_event() -> Option<String> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "--updated" || args.next()? != "--update-ready-event" {
        return None;
    }
    let name = args.next()?.into_string().ok()?;
    let nonce = name.strip_prefix(REPLACEMENT_READY_PREFIX)?;
    (args.next().is_none() && nonce.len() == 32 && nonce.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(name)
}

/// Call after the replacement has acquired the singleton and initialized playback and the tray.
pub fn signal_update_ready() {
    if let Some(name) = replacement_event() {
        let name = wide(OsStr::new(&name));
        let result = unsafe {
            OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr()))
                .map(OwnedHandle)
                .and_then(|ready| SetEvent(ready.0))
        };
        if let Err(err) = result {
            eprintln!("Acknowledge ChalzWall startup: {err}");
        }
    }
}

fn launch_and_wait_for_update(target: &Path, pin: File) -> Result<(), String> {
    let nonce = random_suffix().map_err(|err| format!("Generate readiness event name: {err}"))?;
    let name = format!("{REPLACEMENT_READY_PREFIX}{nonce}");
    let event = wide(OsStr::new(&name));
    let ready = unsafe {
        let ready = OwnedHandle(
            CreateEventW(None, true, false, PCWSTR(event.as_ptr()))
                .map_err(|err| format!("Create replacement readiness event: {err}"))?,
        );
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("Replacement readiness event is already in use".into());
        }
        ready
    };
    let mut child = Command::new(target)
        .args(["--updated", "--update-ready-event", &name])
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map_err(|err| format!("Launch updated ChalzWall: {err}"))?;
    drop(pin);
    let result = wait_for_update_ready(HANDLE(child.as_raw_handle()), ready.0, READY_TIMEOUT_MS);
    if result.is_err() {
        // Reap the process before restoring its executable.
        let _ = child.try_wait();
    }
    result
}

fn wait_for_update_ready(child: HANDLE, ready: HANDLE, timeout: u32) -> Result<(), String> {
    let failure = match unsafe { WaitForMultipleObjects(&[child, ready], false, timeout) } {
        result if result.0 == WAIT_OBJECT_0.0 + 1 => return Ok(()),
        WAIT_OBJECT_0 => {
            if unsafe { WaitForSingleObject(ready, 0) } == WAIT_OBJECT_0 {
                return Ok(());
            }
            return Err("Updated ChalzWall exited before signaling readiness".into());
        }
        WAIT_TIMEOUT => "Updated ChalzWall did not signal readiness in time".to_owned(),
        _ => format!("Wait for updated ChalzWall: {}", io::Error::last_os_error()),
    };
    // A timed-out instance may still own the executable and singleton.
    let terminated = unsafe { TerminateProcess(child, 1) };
    if unsafe { WaitForSingleObject(child, 5_000) } != WAIT_OBJECT_0 {
        return Err(format!(
            "{failure}. Could not stop replacement: {terminated:?}"
        ));
    }
    Err(failure)
}

fn wait_for_parent(parent: HANDLE) -> Result<(), String> {
    match unsafe { WaitForSingleObject(parent, 15_000) } {
        WAIT_OBJECT_0 => Ok(()),
        WAIT_TIMEOUT => Err("Timed out waiting for ChalzWall to exit".into()),
        _ => Err(format!(
            "Wait for ChalzWall to exit: {}",
            io::Error::last_os_error()
        )),
    }
}

struct ApplyLock(OwnedHandle);

impl ApplyLock {
    fn acquire(timeout: u32) -> Result<Option<Self>, String> {
        let handle = unsafe {
            match CreateMutexW(None, false, APPLY_MUTEX) {
                Err(err) if err.code() == HRESULT::from_win32(ERROR_ACCESS_DENIED.0) => {
                    CreateMutexW(None, false, LOCAL_APPLY_MUTEX)
                }
                result => result,
            }
        };
        Self::wait(handle, timeout)
    }

    fn wait(handle: windows::core::Result<HANDLE>, timeout: u32) -> Result<Option<Self>, String> {
        let handle = handle
            .map(OwnedHandle)
            .map_err(|err| format!("Open update mutex: {err}"))?;
        match unsafe { WaitForSingleObject(handle.0, timeout) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Self(handle))),
            WAIT_TIMEOUT => Ok(None),
            _ => Err(format!(
                "Acquire update mutex: {}",
                io::Error::last_os_error()
            )),
        }
    }
}

impl Drop for ApplyLock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0 .0);
        }
    }
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut full = path.as_os_str().to_os_string();
    full.push(suffix);
    full.into()
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn move_file(from: &Path, to: &Path, flags: MOVE_FILE_FLAGS) -> windows::core::Result<()> {
    let from = wide(from.as_os_str());
    let to = wide(to.as_os_str());
    unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), flags) }
}

fn move_replace(from: &Path, to: &Path) -> windows::core::Result<()> {
    move_file(from, to, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)
}

fn validate_sidecar(path: &Path) -> io::Result<()> {
    match open_verified_candidate(path, (FILE_SHARE_READ | FILE_SHARE_DELETE).0) {
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn cleanup_sidecar(path: &Path) -> io::Result<()> {
    validate_sidecar(path)?;
    remove_if_present(path)
}

fn open_fingerprinted_executable(
    path: &Path,
    sharing: u32,
) -> io::Result<(File, ExecutableFingerprint)> {
    let mut file = open_verified_candidate(path, sharing)?;
    let fingerprint = ExecutableFingerprint {
        id: file_identity(&file).map_err(io::Error::other)?,
        sha256: sha256_file(&mut file)?,
    };
    Ok((file, fingerprint))
}

fn pin_matching_executable(
    path: &Path,
    expected: &ExecutableFingerprint,
    sharing: u32,
) -> io::Result<File> {
    let (file, actual) = open_fingerprinted_executable(path, sharing)?;
    if actual != *expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Executable file identity or SHA-256 does not match",
        ));
    }
    Ok(file)
}

fn restore_original(
    target: &Path,
    backup: &Path,
    original: &ExecutableFingerprint,
) -> Result<File, String> {
    match open_fingerprinted_executable(target, FILE_SHARE_READ.0) {
        Ok((file, fingerprint)) if fingerprint == *original => return Ok(file),
        Ok(_) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("Inspect installed executable: {err}")),
    }
    let _backup =
        pin_matching_executable(backup, original, (FILE_SHARE_READ | FILE_SHARE_DELETE).0)
            .map_err(|err| format!("Verify original backup: {err}"))?;
    move_replace(backup, target)
        .map_err(|err| format!("Restore from {}: {err}", backup.display()))?;
    pin_matching_executable(target, original, FILE_SHARE_READ.0)
        .map_err(|err| format!("Verify restored executable: {err}"))
}

/// Caller holds the apply mutex and directory pins until a verified executable has launched.
fn install_executable(
    source: &mut File,
    staged: &ExecutableFingerprint,
    target: &Path,
    original: &ExecutableFingerprint,
    attempts: usize,
    mut launch: impl FnMut(&Path, File, bool) -> Result<(), String>,
) -> Result<(), String> {
    let next = append_suffix(target, ".new");
    let backup = append_suffix(target, ".old");
    let result = (|| {
        restore_original(target, &backup, original)?;
        validate_sidecar(&backup).map_err(|err| format!("Validate executable backup: {err}"))?;
        cleanup_sidecar(&next).map_err(|err| format!("Clear stale replacement: {err}"))?;
        let replacement = ExecutableFingerprint {
            id: copy_replacement(source, &next)?,
            sha256: staged.sha256.clone(),
        };
        swap_executable(target, &next, &backup, original, attempts)?;
        let _backup_pin = pin_matching_executable(&backup, original, FILE_SHARE_READ.0)
            .map_err(|err| format!("Verify original backup: {err}"))?;
        let pin = pin_matching_executable(target, &replacement, FILE_SHARE_READ.0)
            .map_err(|err| format!("Verify installed replacement: {err}"))?;
        launch(target, pin, true)
    })();

    if let Err(failure) = result {
        let restored = restore_original(target, &backup, original);
        let _ = cleanup_sidecar(&next);
        let pin =
            restored.map_err(|err| format!("{failure}. Could not restore original: {err}"))?;
        launch(target, pin, false)
            .map_err(|err| format!("{failure}. Original restored but could not relaunch: {err}"))?;
        return Err(format!(
            "{failure}. Original executable restored and relaunched"
        ));
    }
    let _ = cleanup_sidecar(&backup);
    Ok(())
}

fn copy_replacement(source: &mut File, next: &Path) -> Result<FileIdentity, String> {
    source
        .seek(SeekFrom::Start(0))
        .map_err(|err| format!("Rewind staged executable: {err}"))?;
    let mut copy = File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(next)
        .map_err(|err| format!("Create replacement: {err}"))?;
    io::copy(source, &mut copy)
        .and_then(|_| copy.sync_all())
        .map_err(|err| format!("Copy replacement executable: {err}"))?;
    file_identity(&copy).map_err(|err| format!("Identify replacement executable: {err}"))
}

fn swap_executable(
    target: &Path,
    next: &Path,
    backup: &Path,
    original: &ExecutableFingerprint,
    attempts: usize,
) -> Result<(), String> {
    let target_w = wide(target.as_os_str());
    let next_w = wide(next.as_os_str());
    let backup_w = wide(backup.as_os_str());
    for attempt in 1..=attempts {
        validate_sidecar(next)
            .and_then(|_| validate_sidecar(backup))
            .map_err(|err| format!("Validate update sidecars: {err}"))?;
        let original_pin =
            pin_matching_executable(target, original, (FILE_SHARE_READ | FILE_SHARE_DELETE).0)
                .map_err(|err| format!("Verify executable before swap: {err}"))?;
        let result = unsafe {
            ReplaceFileW(
                PCWSTR(target_w.as_ptr()),
                PCWSTR(next_w.as_ptr()),
                PCWSTR(backup_w.as_ptr()),
                Default::default(),
                None,
                None,
            )
        };
        drop(original_pin);
        match result {
            Ok(()) => return Ok(()),
            Err(err) => {
                let code = err.code();
                // In these cases retrying cannot help. The caller verifies and restores the backup.
                if code == HRESULT::from_win32(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2.0)
                    || code == HRESULT::from_win32(ERROR_UNABLE_TO_MOVE_REPLACEMENT.0)
                    || attempt == attempts
                {
                    return Err(format!("Replace installed executable: {err}"));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err("No update swap attempts configured".into())
}

/// Run on a background thread during normal startup.
pub fn cleanup_stale_staging() {
    let exe = std::env::current_exe().ok();
    let dir = updates_dir().ok();
    cleanup_update_files(exe.as_deref(), dir.as_deref(), ApplyLock::acquire(0));
}

fn cleanup_update_files(
    exe: Option<&Path>,
    dir: Option<&Path>,
    apply: Result<Option<ApplyLock>, String>,
) {
    let Ok(Some(_apply)) = apply else {
        return;
    };
    if let Some((exe, _pins)) = exe.and_then(|exe| {
        let pins = pin_target_directories(exe).ok()?;
        validate_executable(exe).ok()?;
        Some((exe, pins))
    }) {
        // The apply helper owns the backup until it confirms replacement readiness.
        let _ = cleanup_sidecar(&append_suffix(exe, ".new"));
    }
    let (Some(dir), Ok(_staging)) = (dir, STAGING.try_lock()) else {
        return;
    };
    let Ok(_directories) = open_staging_directories(dir, false) else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name
            .to_str()
            .and_then(|name| name.strip_prefix("ChalzWall-"))
        else {
            continue;
        };
        let tag = name
            .strip_suffix(".exe.part")
            .or_else(|| name.strip_suffix(".exe"));
        if tag.is_some_and(is_safe_tag)
            && fs::symlink_metadata(entry.path()).is_ok_and(|metadata| {
                reject_reparse(metadata.file_attributes()).is_ok()
                    && metadata.is_file()
                    && metadata.modified().is_ok_and(|modified| {
                        modified.elapsed().is_ok_and(|age| age >= STALE_AFTER)
                    })
            })
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update_from_release(assets: serde_json::Value) -> UpdateInfo {
        let payload = serde_json::json!([{
            "tag_name": "v9.1.4-beta",
            "assets": assets,
        }]);
        parse_releases(&payload.to_string(), "0.1.3-beta")
            .unwrap()
            .unwrap()
    }

    #[test]
    fn builds_exact_asset_urls_instead_of_trusting_release_metadata() {
        let info = update_from_release(serde_json::json!([
            {"name": "Other.exe"},
            {"name": "ChalzWall.exe", "browser_download_url": "https://example.com/ChalzWall.exe"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt"}
        ]));

        assert_eq!(info.download_url.as_deref(), Some(
            "https://github.com/chals1029/ChalzWall/releases/download/v9.1.4-beta/ChalzWall.exe"
        ));
        assert_eq!(info.checksum_url.as_deref(), Some(
            "https://github.com/chals1029/ChalzWall/releases/download/v9.1.4-beta/SHA256SUMS.txt"
        ));
        assert!(validated_download(&info).is_ok());
    }

    #[test]
    fn reads_text_and_binary_sha256_manifest_entries() {
        let hash = "AB".repeat(32);
        for marker in [" ", "*"] {
            let manifest = format!(
                "\u{feff}{}  Other.exe\r\n{hash} {marker}ChalzWall.exe\r\n",
                "11".repeat(32)
            );

            assert_eq!(parse_sha256_sums(&manifest), Ok(hash.to_ascii_lowercase()));
        }
    }

    #[test]
    fn rejects_missing_malformed_or_ambiguous_sha256_entries() {
        let hash = "ab".repeat(32);
        for manifest in [
            String::new(),
            format!("{hash}  Other.exe"),
            format!("{hash} *chalzwall.exe"),
            format!("{hash}  ChalzWall.exe.bak"),
            format!("{}  ChalzWall.exe", "a".repeat(63)),
            format!("{}  ChalzWall.exe", "g".repeat(64)),
            format!("{hash}  ChalzWall.exe\n{hash} *ChalzWall.exe"),
        ] {
            assert!(parse_sha256_sums(&manifest).is_err(), "{manifest}");
        }
    }

    #[test]
    fn requires_both_release_assets_before_installing() {
        let mut info = update_from_release(serde_json::json!([{"name": "ChalzWall.exe"}]));
        assert!(validated_download(&info)
            .unwrap_err()
            .contains("SHA256SUMS.txt"));

        info.checksum_url = Some(asset_url(&info.tag, CHECKSUM_ASSET));
        let valid_url = info.download_url.clone();
        for url in [
            None,
            Some(
                "http://github.com/chals1029/ChalzWall/releases/download/v9.1.4-beta/ChalzWall.exe"
                    .into(),
            ),
            Some("https://example.com/ChalzWall.exe".into()),
            Some(asset_url("v9.1.5-beta", UPDATE_ASSET)),
            Some(format!("{}?other", valid_url.as_deref().unwrap())),
        ] {
            info.download_url = url;
            let error = validated_download(&info).unwrap_err();
            assert!(
                error.contains("asset") || error.contains("Unsafe"),
                "{error}"
            );
        }
        info.download_url = valid_url;
        info.checksum_url = Some("https://example.com/SHA256SUMS.txt".into());
        assert!(validated_download(&info).unwrap_err().contains("Unsafe"));
    }

    #[test]
    fn release_is_installable_only_after_manifest_supplies_its_checksum() {
        let info = update_from_release(serde_json::json!([
            {"name": "ChalzWall.exe"}, {"name": "SHA256SUMS.txt"}
        ]));
        assert!(verify_release_checksum(info.clone(), |_| Ok("missing hash".into())).is_err());
        let hash = "ab".repeat(32);
        let release = verify_release_checksum(info.clone(), |url| {
            assert_eq!(Some(url), info.checksum_url.as_deref());
            Ok(format!("{hash}  ChalzWall.exe"))
        })
        .unwrap();

        assert_eq!(release.release(), &info);
        assert_eq!(release.expected_sha256, hash);
    }

    #[test]
    fn ancestry_walk_checks_the_volume_root_and_rejects_a_reparse_ancestor() {
        let mut visited = Vec::new();
        let error = open_ancestor_chain(Path::new(r"C:\safe\link\child"), |path| {
            visited.push(path.to_path_buf());
            let attributes = if path.ends_with("link") {
                FILE_ATTRIBUTE_REPARSE_POINT.0
            } else {
                0
            };
            reject_reparse(attributes)
        })
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            visited,
            [
                Path::new(r"C:\"),
                Path::new(r"C:\safe"),
                Path::new(r"C:\safe\link")
            ]
        );
    }

    fn minimal_pe() -> [u8; 68] {
        let mut pe = [0; 68];
        pe[..2].copy_from_slice(b"MZ");
        pe[60..64].copy_from_slice(&64u32.to_le_bytes());
        pe[64..].copy_from_slice(b"PE\0\0");
        pe
    }

    #[test]
    fn requires_both_pe_signatures_within_file_bounds() {
        let mut valid = minimal_pe();
        let check = |data: &[u8]| validate_pe(&mut io::Cursor::new(data), data.len() as u64);
        assert!(check(&valid).is_ok());
        assert!(check(b"junk").is_err());
        for len in [2, 63, 64, 67] {
            assert!(check(&valid[..len]).is_err());
        }
        valid[64] = b'X';
        assert!(check(&valid).is_err());
        valid[64] = b'P';
        valid[0] = b'X';
        assert!(check(&valid).is_err());
        valid[0] = b'M';
        valid[60..64].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(check(&valid).is_err());
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("chalzwall-update-{}", random_suffix().unwrap()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            for entry in fs::read_dir(&self.0).unwrap().flatten() {
                let _ = fs::remove_file(entry.path());
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn hashes_and_validates_the_download_before_accepting_it() {
        let dir = TempDir::new();
        let path = dir.0.join("ChalzWall.exe.part");
        let pe = minimal_pe();
        fs::write(&path, pe).unwrap();
        let checksum = format!("{:x}", Sha256::digest(pe));

        let verify = |checksum: &str| {
            let mut file = open_verified_candidate(&path, FILE_SHARE_READ.0).unwrap();
            verify_download(&mut file, checksum)
        };
        assert!(verify(&checksum).is_ok());
        assert!(verify(&"0".repeat(64)).unwrap_err().contains("SHA-256"));
        fs::write(&path, b"not a PE").unwrap();
        let junk_checksum = format!("{:x}", Sha256::digest(b"not a PE"));
        assert!(verify(&junk_checksum).unwrap_err().contains("executable"));
    }

    #[test]
    fn helper_rejects_mismatched_handoff_hash_or_file_identity() {
        let dir = TempDir::new();
        let staged = dir.0.join("ChalzWall-fixture.exe");
        fs::write(&staged, minimal_pe()).unwrap();
        let (mut file, expected) =
            open_fingerprinted_executable(&staged, FILE_SHARE_READ.0).unwrap();
        assert_eq!(
            parse_file_id(&encode_file_id(expected.id)),
            Some(expected.id)
        );
        assert!(verify_staged_binding(&mut file, &expected).is_ok());

        let wrong_hash = ExecutableFingerprint {
            id: expected.id,
            sha256: "00".repeat(32),
        };
        let wrong_id = ExecutableFingerprint {
            id: (expected.id.0 ^ 1, expected.id.1),
            sha256: expected.sha256,
        };
        assert!(verify_staged_binding(&mut file, &wrong_hash)
            .unwrap_err()
            .contains("SHA-256"));
        assert!(verify_staged_binding(&mut file, &wrong_id)
            .unwrap_err()
            .contains("identity"));
    }

    #[test]
    fn pins_verified_executable_against_writing_and_replacement() {
        let app_dir = TempDir::new();
        let updates_dir = app_dir.0.join("updates");
        fs::create_dir(&updates_dir).unwrap();
        let updates_dir = TempDir(updates_dir);
        let _directories = open_staging_directories(&updates_dir.0, false).unwrap();
        let part = updates_dir.0.join("ChalzWall.exe.part");
        let executable = updates_dir.0.join("ChalzWall.exe");
        let pe = minimal_pe();
        fs::write(&part, pe).unwrap();
        let checksum = format!("{:x}", Sha256::digest(pe));

        let pin = pin_verified_download(&part, &executable, &checksum).unwrap();

        assert!(!part.exists());
        assert!(File::options().write(true).open(&executable).is_err());
        assert!(move_replace(&executable, &part).is_err());
        assert_eq!(fs::read(&executable).unwrap(), pe);
        drop(pin);
        move_replace(&executable, &part).unwrap();
    }

    fn install_test_update(
        staged: &Path,
        target: &Path,
        original: &ExecutableFingerprint,
        launch: impl FnMut(&Path, File, bool) -> Result<(), String>,
    ) -> Result<(), String> {
        let _directories = pin_target_directories(target).unwrap();
        let (mut source, fingerprint) =
            open_fingerprinted_executable(staged, FILE_SHARE_READ.0).unwrap();
        source.seek(SeekFrom::End(0)).unwrap();
        install_executable(&mut source, &fingerprint, target, original, 1, launch)
    }

    fn fingerprint(path: &Path) -> ExecutableFingerprint {
        open_fingerprinted_executable(path, FILE_SHARE_READ.0)
            .unwrap()
            .1
    }

    #[test]
    fn installed_pin_rejects_bytes_that_differ_from_the_staged_source() {
        let dir = TempDir::new();
        let target = dir.0.join("installed.exe");
        fs::write(&target, b"tampered replacement").unwrap();
        let mut replacement = fingerprint(&target);
        replacement.sha256 = format!("{:x}", Sha256::digest(b"verified replacement"));

        let error = pin_matching_executable(&target, &replacement, FILE_SHARE_READ.0).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("SHA-256"), "{error}");
        // Rollback can replace the target after verification fails.
        fs::remove_file(target).unwrap();
    }

    #[test]
    fn removes_old_executable_only_after_successful_launch() {
        let dir = TempDir::new();
        let staged = dir.0.join("staged.exe");
        let target = dir.0.join("installed.exe");
        let old = append_suffix(&target, ".old");
        fs::write(&staged, b"new binary").unwrap();
        fs::write(&target, b"installed binary").unwrap();
        fs::write(&old, b"older binary").unwrap();
        let original = fingerprint(&target);

        install_test_update(&staged, &target, &original, |target, _pin, replacement| {
            assert!(replacement);
            assert_eq!(fs::read(target).unwrap(), b"new binary");
            assert!(File::options().write(true).open(target).is_err());
            assert!(move_replace(target, &append_suffix(target, ".new")).is_err());
            assert_eq!(fs::read(&old).unwrap(), b"installed binary");
            assert_eq!(fingerprint(&old), original);
            assert!(File::options().write(true).open(&old).is_err());
            Ok(())
        })
        .unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new binary");
        assert_eq!(fs::read(staged).unwrap(), b"new binary");
        assert!(!old.exists());
        assert!(!append_suffix(&target, ".new").exists());
    }

    #[test]
    fn readiness_child_fixture() {
        if std::env::var_os("CHALZWALL_TEST_WAIT_FOR_TERMINATION").is_some() {
            loop {
                std::thread::park();
            }
        }
    }

    #[test]
    fn rolls_back_atomic_replace_when_child_exits_before_ready() {
        check_failed_readiness(false, 5_000, "exited before signaling readiness");
    }

    #[test]
    fn rolls_back_atomic_replace_when_child_never_signals_ready() {
        check_failed_readiness(true, 100, "did not signal readiness in time");
    }

    fn check_failed_readiness(hang: bool, timeout: u32, expected: &str) {
        let dir = TempDir::new();
        let staged = dir.0.join("staged.exe");
        let target = dir.0.join("installed.exe");
        let backup = append_suffix(&target, ".old");
        fs::write(&staged, b"replacement executable").unwrap();
        fs::write(&target, b"original executable").unwrap();
        let original = fingerprint(&target);
        let mut launches = Vec::new();

        let error = install_test_update(&staged, &target, &original, |exe, pin, replacement| {
            launches.push(replacement);
            if replacement {
                drop(pin);
                assert_eq!(fs::read(exe).unwrap(), b"replacement executable");
                assert_eq!(fingerprint(&backup), original);
                let ready = OwnedHandle(
                    unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.unwrap(),
                );
                let mut command = Command::new(std::env::current_exe().unwrap());
                command
                    .args(["--exact", "sys::updater::tests::readiness_child_fixture"])
                    .stdout(std::process::Stdio::null());
                if hang {
                    command.env("CHALZWALL_TEST_WAIT_FOR_TERMINATION", "1");
                }
                let mut child = command.spawn().unwrap();
                let result = wait_for_update_ready(HANDLE(child.as_raw_handle()), ready.0, timeout);
                // Clean up the test child even if the wait implementation regresses.
                let _ = child.kill();
                child.wait().unwrap();
                result
            } else {
                assert_eq!(fingerprint(exe), original);
                Ok(())
            }
        })
        .unwrap_err();

        assert!(error.contains(expected), "{error}");
        assert!(
            error.contains("Original executable restored and relaunched"),
            "{error}"
        );
        assert_eq!(launches, [true, false]);
        assert_eq!(fs::read(&target).unwrap(), b"original executable");
        assert!(!backup.exists());
        assert!(!append_suffix(&target, ".new").exists());
    }

    #[test]
    fn recovers_missing_target_from_original_backup_before_replacing() {
        let dir = TempDir::new();
        let staged = dir.0.join("staged.exe");
        let target = dir.0.join("installed.exe");
        let backup = append_suffix(&target, ".old");
        fs::write(&staged, b"new binary").unwrap();
        fs::write(&backup, b"installed binary").unwrap();
        let original = fingerprint(&backup);

        install_test_update(&staged, &target, &original, |_, _pin, replacement| {
            assert!(replacement);
            assert_eq!(fingerprint(&backup), original);
            Ok(())
        })
        .unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new binary");
        assert!(!backup.exists());
    }

    #[test]
    fn rollback_rejects_modified_backup_even_if_file_identity_matches() {
        let dir = TempDir::new();
        let target = dir.0.join("installed.exe");
        let backup = append_suffix(&target, ".old");
        fs::write(&target, b"replacement executable").unwrap();
        fs::write(&backup, b"original executable").unwrap();
        let original = fingerprint(&backup);
        fs::write(&backup, b"modified original executable").unwrap();
        assert_eq!(fingerprint(&backup).id, original.id);

        let error = restore_original(&target, &backup, &original).unwrap_err();

        assert!(error.contains("Verify original backup"), "{error}");
        assert_eq!(fs::read(&target).unwrap(), b"replacement executable");
    }

    #[test]
    fn cleanup_skips_live_sidecars_while_update_mutex_is_owned() {
        let dir = TempDir::new();
        let target = dir.0.join("installed.exe");
        let old = append_suffix(&target, ".old");
        let next = append_suffix(&target, ".new");
        for path in [&target, &old, &next] {
            fs::write(path, b"binary").unwrap();
        }

        let name = format!("Local\\ChalzWall_Test_{}", random_suffix().unwrap());
        let wide_name = wide(OsStr::new(&name));
        let lock = || {
            ApplyLock::wait(
                unsafe { CreateMutexW(None, false, PCWSTR(wide_name.as_ptr())) },
                0,
            )
        };
        let guard = UpdateStartupGuard {
            _lock: lock().unwrap().unwrap(),
        };
        std::thread::scope(|scope| {
            scope
                .spawn(|| cleanup_update_files(Some(&target), None, lock()))
                .join()
                .unwrap();
        });

        assert!(old.exists());
        assert!(next.exists());
        drop(guard);
        cleanup_update_files(Some(&target), None, lock());
        assert!(target.exists());
        assert!(old.exists());
        assert!(!next.exists());
    }

    #[test]
    fn relaunches_original_when_copy_cannot_start() {
        let dir = TempDir::new();
        let staged = dir.0.join("staged.exe");
        let target = dir.0.join("installed.exe");
        let next = append_suffix(&target, ".new");
        fs::write(&staged, b"new binary").unwrap();
        fs::write(&target, b"installed binary").unwrap();
        fs::create_dir(&next).unwrap();
        let original = fingerprint(&target);

        let error = install_test_update(&staged, &target, &original, |exe, pin, replacement| {
            assert!(!replacement);
            drop(pin);
            assert_eq!(fingerprint(exe), original);
            Ok(())
        })
        .unwrap_err();

        fs::remove_dir(next).unwrap();
        assert!(error.contains("Clear stale replacement"), "{error}");
        assert!(
            error.contains("Original executable restored and relaunched"),
            "{error}"
        );
    }

    #[test]
    fn relaunches_original_when_replace_file_cannot_swap() {
        let dir = TempDir::new();
        let staged = dir.0.join("staged.exe");
        let target = dir.0.join("installed.exe");
        fs::write(&staged, b"new binary").unwrap();
        fs::write(&target, b"installed binary").unwrap();
        let original = fingerprint(&target);
        let locked = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&target)
            .unwrap();

        let error = install_test_update(&staged, &target, &original, |exe, pin, replacement| {
            assert!(!replacement);
            drop(pin);
            assert_eq!(fingerprint(exe), original);
            Ok(())
        })
        .unwrap_err();

        drop(locked);
        assert!(error.contains("Replace installed executable"), "{error}");
        assert!(
            error.contains("Original executable restored and relaunched"),
            "{error}"
        );
        assert_eq!(fs::read(target).unwrap(), b"installed binary");
    }

    #[test]
    fn compares_numeric_core_before_release_stage() {
        for (current, candidate, expected) in [
            ("0.1.0", "v0.1.1-beta", true),
            ("0.1.1", "V0.1.1-beta", false),
            ("0.1.1", "v0.1.2-beta", true),
            ("0.1.1", "v0.1.1", false),
            ("0.1.1-beta", "0.1.1", true),
            ("0.9.9", "0.10.0-beta", true),
            ("0.99.99", "1.0.0", true),
            ("2.0.0-beta", "1.99.99", false),
        ] {
            assert_eq!(
                is_newer_version(current, candidate),
                expected,
                "{current} vs {candidate}"
            );
        }
    }

    #[test]
    fn compares_prerelease_identifiers_by_semver_precedence() {
        assert!(is_newer_version("0.1.1-beta.1", "0.1.1-beta.2"));
        assert!(is_newer_version("0.1.1-beta.2", "0.1.1-beta.10"));
        assert!(!is_newer_version("0.1.1-beta.10", "0.1.1-beta.2"));
        assert!(is_newer_version("0.1.1-beta.10", "0.1.1-beta.rc"));
        assert!(is_newer_version("0.1.1-beta", "0.1.1-beta.2"));
        assert!(is_newer_version("0.1.1-beta", "0.1.1"));
        assert!(!is_newer_version("0.1.1-beta", "0.1.1-beta"));
    }

    #[test]
    fn ignores_build_metadata_for_precedence() {
        assert!(!is_newer_version("0.1.1+first", "0.1.1+second"));
        assert!(is_newer_version("0.1.1-rc.1", "0.1.1+build"));
    }

    #[test]
    fn rejects_invalid_versions() {
        for invalid in [
            "",
            "latest",
            "0.1",
            "0.1.1.0",
            "0.01.1",
            "1.0.0-",
            "1.0.0-beta.01",
            "1.0.0+.",
            "vV1.0.0",
        ] {
            assert!(!is_newer_version("0.0.0", invalid), "{invalid}");
            assert!(!is_newer_version(invalid, "1.0.0"), "{invalid}");
        }
    }

    #[test]
    fn finds_highest_valid_nondraft_release_even_if_it_is_a_prerelease() {
        let payload = r#"[
            {"draft":true,"tag_name":"v9.0.0","html_url":"https://example.com/draft"},
            {"draft":false,"tag_name":"latest","html_url":"https://example.com/invalid"},
            {"draft":false,"tag_name":"v0.1.1","html_url":"https://example.com/stable"},
            {"draft":false,"tag_name":"V0.1.2-beta","html_url":"https://example.com/beta"}
        ]"#;

        assert_eq!(
            parse_releases(payload, "0.1.1").unwrap(),
            Some(UpdateInfo {
                version: "0.1.2-beta".into(),
                tag: "V0.1.2-beta".into(),
                url: "https://github.com/chals1029/ChalzWall/releases/tag/V0.1.2-beta".into(),
                download_url: None,
                checksum_url: None,
            })
        );
    }

    #[test]
    fn ignores_equal_releases_and_drafts() {
        let payload = r#"[
            {"draft":true,"tag_name":"v1.0.0"},
            {"draft":false,"tag_name":"v0.1.1","html_url":"https://example.com/release"}
        ]"#;

        assert_eq!(parse_releases(payload, "0.1.1").unwrap(), None);
        assert_eq!(parse_releases("[]", "0.1.1").unwrap(), None);
    }

    #[test]
    fn builds_its_own_release_url_and_ignores_unsafe_tags() {
        let payload = r#"[
            {"tag_name":"v9.0.0+build"},
            {"tag_name":"v10.0.0/../../other"},
            {"tag_name":"v11.0.0-beta..2"},
            {"tag_name":"v12.0.0%2f"},
            {"tag_name":""},
            {"tag_name":"v0.1.1","html_url":"https://example.com/untrusted"}
        ]"#;

        let update = parse_releases(payload, "0.1.1-beta").unwrap().unwrap();
        assert_eq!(update.tag, "v0.1.1");
        assert_eq!(
            update.url,
            "https://github.com/chals1029/ChalzWall/releases/tag/v0.1.1"
        );
        assert!(is_safe_release_url(&update.url));
    }

    #[test]
    fn rejects_untrusted_release_urls() {
        for url in [
            "https://example.com/chals1029/ChalzWall/releases/tag/v0.1.1",
            "https://github.com/chals1029/ChalzWall/releases-other/tag/v0.1.1",
            "http://github.com/chals1029/ChalzWall/releases/tag/v0.1.1",
            "https://github.com/chals1029/ChalzWall/releases/../issues",
            "https://github.com/chals1029/ChalzWall/releases/tag/%2e%2e",
            "https://github.com/chals1029/ChalzWall/releases/tag/v0.1.1\n",
            "https://github.com/chals1029/ChalzWall/releases/tag/v0.1.1\u{2003}",
        ] {
            assert!(!is_safe_release_url(url), "{url:?}");
        }
    }

    #[test]
    fn rejects_non_array_responses() {
        assert!(parse_releases(r#"{"message":"rate limited"}"#, "0.1.1").is_err());
    }
}
