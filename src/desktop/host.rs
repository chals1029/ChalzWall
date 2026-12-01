use crate::config::MonitorTarget;
use std::mem::size_of;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let monitors = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
            let rect = info.monitorInfo.rcMonitor;
            let end = info
                .szDevice
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(info.szDevice.len());
            monitors.push(MonitorInfo {
                index: monitors.len(),
                name: String::from_utf16_lossy(&info.szDevice[..end]),
                x: rect.left,
                y: rect.top,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
                is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        true.into()
    }

    let mut monitors = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&mut monitors as *mut Vec<MonitorInfo>) as isize),
        );
    }
    monitors
}

pub fn target_rect_for(monitors: &[MonitorInfo], target: MonitorTarget) -> (i32, i32, i32, i32) {
    let primary = || {
        monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .or_else(|| monitors.first())
    };
    let selected = match target {
        MonitorTarget::All => None,
        MonitorTarget::Primary => primary(),
        MonitorTarget::Index(index) => monitors
            .iter()
            .find(|monitor| monitor.index == index)
            .or_else(primary),
    };
    if let Some(monitor) = selected {
        return (monitor.x, monitor.y, monitor.width, monitor.height);
    }
    let Some(first) = monitors.first() else {
        return unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
            )
        };
    };
    let (left, top, right, bottom) = monitors.iter().fold(
        (
            first.x,
            first.y,
            first.x + first.width,
            first.y + first.height,
        ),
        |(left, top, right, bottom), monitor| {
            (
                left.min(monitor.x),
                top.min(monitor.y),
                right.max(monitor.x + monitor.width),
                bottom.max(monitor.y + monitor.height),
            )
        },
    );
    (left, top, right - left, bottom - top)
}

struct DesktopLayer {
    parent: HWND,
    behind: HWND,
}

unsafe fn find_layer(progman: HWND) -> Option<DesktopLayer> {
    unsafe {
        if let Ok(def_view) = FindWindowExW(progman, None, w!("SHELLDLL_DefView"), None) {
            // Keep the visual directly below the raised icon surface.
            return Some(DesktopLayer {
                parent: progman,
                behind: def_view,
            });
        }

        let mut worker = HWND::default();
        while let Ok(window) = FindWindowExW(None, worker, w!("WorkerW"), None) {
            worker = window;
            if FindWindowExW(worker, None, w!("SHELLDLL_DefView"), None).is_ok() {
                let parent = FindWindowExW(None, worker, w!("WorkerW"), None).ok()?;
                return Some(DesktopLayer {
                    parent,
                    behind: HWND_BOTTOM,
                });
            }
        }
        None
    }
}

pub struct DesktopHost {
    pub hwnd: HWND,
    layer: DesktopLayer,
}

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

impl DesktopHost {
    pub fn create(rect: (i32, i32, i32, i32)) -> Result<Self, String> {
        unsafe {
            let progman = FindWindowW(w!("Progman"), None)
                .map_err(|error| format!("Find Explorer desktop: {error}"))?;
            SendMessageTimeoutW(
                progman,
                0x052C,
                WPARAM(0x0D),
                LPARAM(1),
                SMTO_NORMAL,
                1000,
                None,
            );
            let layer = find_layer(progman)
                .or_else(|| {
                    SendMessageTimeoutW(
                        progman,
                        0x052C,
                        WPARAM(0),
                        LPARAM(0),
                        SMTO_NORMAL,
                        1000,
                        None,
                    );
                    find_layer(progman)
                })
                .ok_or("Explorer did not provide a wallpaper layer")?;

            let instance = GetModuleHandleW(None).map_err(|error| error.to_string())?;
            let class = w!("ChalzWall_DesktopHost");
            let window_class = WNDCLASSW {
                hInstance: instance.into(),
                lpszClassName: class,
                lpfnWndProc: Some(host_proc),
                ..Default::default()
            };
            if RegisterClassW(&window_class) == 0 {
                let error = windows::core::Error::from_win32();
                if error.code() != windows::core::HRESULT::from_win32(1410) {
                    return Err(format!("Register desktop host: {error}"));
                }
            }

            let raised_desktop = layer.parent == progman;
            let mut ex_style =
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
            if raised_desktop {
                ex_style |= WS_EX_LAYERED;
            }
            let hwnd = CreateWindowExW(
                ex_style,
                class,
                PCWSTR::null(),
                WS_CHILD | WS_CLIPSIBLINGS | WS_DISABLED,
                0,
                0,
                0,
                0,
                layer.parent,
                None,
                instance,
                None,
            )
            .map_err(|error| format!("Create desktop host: {error}"))?;
            let host = Self { hwnd, layer };
            if raised_desktop {
                SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)
                    .map_err(|error| format!("Configure raised desktop host opacity: {error}"))?;
            }
            host.position(rect)
                .map_err(|error| format!("Position desktop host: {error}"))?;
            host.show();
            Ok(host)
        }
    }

    fn position(&self, (x, y, width, height): (i32, i32, i32, i32)) -> windows::core::Result<()> {
        let mut point = [POINT { x, y }];
        unsafe {
            MapWindowPoints(None, self.layer.parent, &mut point);
            SetWindowPos(
                self.hwnd,
                self.layer.behind,
                point[0].x,
                point[0].y,
                width.max(1),
                height.max(1),
                SWP_NOACTIVATE,
            )
        }
    }

    pub fn set_bounds(&self, rect: (i32, i32, i32, i32)) {
        let _ = self.position(rect);
    }

    pub fn show(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                self.layer.behind,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for DesktopHost {
    fn drop(&mut self) {
        self.hide();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = RedrawWindow(
                self.layer.parent,
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
            let _ = RedrawWindow(GetDesktopWindow(), None, None, RDW_INVALIDATE | RDW_ERASE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_targets_cover_negative_coordinates_and_disconnected_indices() {
        let monitor = |index, x, y, width, height, is_primary| MonitorInfo {
            index,
            name: String::new(),
            x,
            y,
            width,
            height,
            is_primary,
        };
        let monitors = [
            monitor(0, -1280, -200, 1280, 1024, false),
            monitor(2, 0, 0, 1920, 1080, true),
        ];
        assert_eq!(
            target_rect_for(&monitors, MonitorTarget::All),
            (-1280, -200, 3200, 1280)
        );
        assert_eq!(
            target_rect_for(&monitors, MonitorTarget::Primary),
            (0, 0, 1920, 1080)
        );
        assert_eq!(
            target_rect_for(&monitors, MonitorTarget::Index(0)),
            (-1280, -200, 1280, 1024)
        );
        assert_eq!(
            target_rect_for(&monitors, MonitorTarget::Index(1)),
            (0, 0, 1920, 1080)
        );
    }
}
