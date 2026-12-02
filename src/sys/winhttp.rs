use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::ptr;

use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

const MAX_REDIRECTS: usize = 5;

pub fn get_text(
    url: &str,
    accept: &str,
    max_bytes: usize,
    service: &str,
) -> Result<String, String> {
    let response = get(url, accept, service)?;
    let mut bytes = Vec::new();
    response.copy_to(&mut bytes, max_bytes)?;
    String::from_utf8(bytes).map_err(|err| format!("Invalid {service} response: {err}"))
}

pub fn download_file(url: &str, max_bytes: usize, dest: &Path) -> Result<(), String> {
    let response = get(url, "application/octet-stream", "Update download")?;
    let mut file = create_download(dest).map_err(|err| format!("Create download: {err}"))?;
    let result = response.copy_to(&mut file, max_bytes).and_then(|()| {
        file.sync_all()
            .map_err(|err| format!("Flush download: {err}"))
    });
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(dest);
    }
    result
}

fn create_download(dest: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(dest)
}

struct InternetHandle(*mut c_void);

impl InternetHandle {
    fn new(raw: *mut c_void, operation: &str) -> Result<Self, String> {
        if raw.is_null() {
            Err(format!("{operation}: {}", io::Error::last_os_error()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

struct Response {
    // The request must close before its parent connection.
    request: InternetHandle,
    _connection: InternetHandle,
}

impl Response {
    fn copy_to(&self, dest: &mut impl Write, max_bytes: usize) -> Result<(), String> {
        let mut chunk = [0; 65_536];
        let mut remaining = max_bytes;
        loop {
            let mut read = 0;
            unsafe {
                WinHttpReadData(
                    self.request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                )
            }
            .map_err(|err| format!("Read HTTP response: {err}"))?;
            let read = read as usize;
            if read == 0 {
                return Ok(());
            }
            remaining = remaining
                .checked_sub(read)
                .ok_or_else(|| format!("HTTP response exceeds {max_bytes} bytes"))?;
            dest.write_all(&chunk[..read])
                .map_err(|err| format!("Write HTTP response: {err}"))?;
        }
    }

    fn status(&self) -> Result<u32, String> {
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&mut status as *mut u32).cast()),
                &mut size,
                ptr::null_mut(),
            )
        }
        .map_err(|err| format!("Read HTTP status: {err}"))?;
        Ok(status)
    }

    fn redirect(&self) -> Result<String, String> {
        let mut location = [0u16; 8192];
        let mut size = std::mem::size_of_val(&location) as u32;
        unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(location.as_mut_ptr().cast()),
                &mut size,
                ptr::null_mut(),
            )
        }
        .map_err(|err| format!("Read update redirect: {err}"))?;
        let location = &location[..size as usize / 2];
        String::from_utf16(location.strip_suffix(&[0]).unwrap_or(location))
            .map_err(|err| format!("Invalid update redirect: {err}"))
    }
}

// Keep the session alive until the response and its connection have closed.
struct Download {
    response: Response,
    _session: InternetHandle,
}

impl Download {
    fn copy_to(&self, dest: &mut impl Write, max_bytes: usize) -> Result<(), String> {
        self.response.copy_to(dest, max_bytes)
    }
}

fn https_parts(url: &str) -> Result<(&str, &str), String> {
    let (authority, path) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .ok_or("Update requests require an absolute HTTPS URL")?;
    if !matches!(
        authority,
        "api.github.com"
            | "github.com"
            | "release-assets.githubusercontent.com"
            | "objects.githubusercontent.com"
    ) || !path
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'#'))
    {
        return Err("Untrusted update URL".into());
    }
    Ok((authority, path))
}

fn get(url: &str, accept: &str, service: &str) -> Result<Download, String> {
    let session = unsafe {
        let session = InternetHandle::new(
            WinHttpOpen(
                w!("ChalzWall-Updater"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        WinHttpSetTimeouts(session.0, 10_000, 15_000, 30_000, 30_000)
            .map_err(|err| format!("Set update request timeouts: {err}"))?;
        session
    };
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        let (host, path) = https_parts(&url)?;
        let response = open_response(&session, host, path, accept)?;
        match response.status()? {
            200 => {
                return Ok(Download {
                    response,
                    _session: session,
                });
            }
            301 | 302 | 303 | 307 | 308 => url = response.redirect()?,
            status => return Err(format!("{service} returned HTTP {status}")),
        }
    }
    Err("Too many update redirects".into())
}

fn open_response(
    session: &InternetHandle,
    host: &str,
    path: &str,
    accept: &str,
) -> Result<Response, String> {
    let host: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let path: Vec<u16> = "/"
        .encode_utf16()
        .chain(path.encode_utf16())
        .chain([0])
        .collect();
    let header: Vec<u16> = format!("Accept: {accept}\r\n").encode_utf16().collect();
    unsafe {
        let connection = InternetHandle::new(
            WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0),
            "WinHttpConnect",
        )?;
        let request = InternetHandle::new(
            WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            ),
            "WinHttpOpenRequest",
        )?;
        let disabled =
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&disabled.to_ne_bytes()),
        )
        .map_err(|err| format!("Set update request policy: {err}"))?;
        WinHttpAddRequestHeaders(request.0, &header, WINHTTP_ADDREQ_FLAG_ADD)
            .map_err(|err| format!("Add HTTP request header: {err}"))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|err| format!("Send HTTP request: {err}"))?;
        WinHttpReceiveResponse(request.0, ptr::null_mut())
            .map_err(|err| format!("Receive HTTP response: {err}"))?;
        Ok(Response {
            request,
            _connection: connection,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_creation_cannot_overwrite_an_existing_file() {
        let mut nonce = [0; 16];
        getrandom::getrandom(&mut nonce).unwrap();
        let path = std::env::temp_dir().join(format!(
            "chalzwall-download-{:032x}.part",
            u128::from_ne_bytes(nonce)
        ));
        let mut original = File::create_new(&path).unwrap();
        original.write_all(b"original").unwrap();
        drop(original);

        let error = create_download(&path).unwrap_err();
        let contents = fs::read(&path);
        fs::remove_file(path).unwrap();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(contents.unwrap(), b"original");
    }

    #[test]
    fn update_urls_keep_queries_and_require_allowlisted_https_hosts() {
        assert_eq!(
            https_parts("https://api.github.com/repos/chals1029/ChalzWall/releases?per_page=5"),
            Ok((
                "api.github.com",
                "repos/chals1029/ChalzWall/releases?per_page=5"
            ))
        );
        assert!(https_parts("https://release-assets.githubusercontent.com/a?sig=a%2Bb").is_ok());
        for url in [
            "http://github.com/file",
            "https://github.com.evil.example/file",
            "https://github.com@evil.example/file",
            "https://github.com:444/file",
            "https://github.com\\evil.example/file",
            "https://github.com/a\\b",
            "https://github.com/a\n",
            "https://github.com/a#fragment",
            "//github.com/file",
        ] {
            assert!(https_parts(url).is_err(), "{url:?}");
        }
    }
}
