use crate::{
    config::{AppConfig, MonitorTarget},
    desktop::{target_rect_for, MonitorInfo},
    media::PauseReason,
};
use std::{collections::HashSet, mem::size_of};
use windows::Win32::{
    Foundation::{GetLastError, SetLastError, BOOL, ERROR_SUCCESS, HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONULL},
    },
    System::{
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::*,
};

pub fn check_auto_pause(
    cfg: &AppConfig,
    monitors: &[MonitorInfo],
    host_hwnd: HWND,
    ui_hwnd: Option<HWND>,
    session_locked: bool,
) -> Option<PauseReason> {
    choose_pause(cfg, session_locked, is_on_battery, || {
        inspect_windows(
            monitors,
            cfg.monitor_target,
            host_hwnd,
            ui_hwnd,
            cfg.pause_on_fullscreen,
            cfg.pause_on_maximized,
        )
    })
}

fn choose_pause(
    cfg: &AppConfig,
    session_locked: bool,
    on_battery: impl FnOnce() -> bool,
    windows: impl FnOnce() -> (bool, bool),
) -> Option<PauseReason> {
    if session_locked {
        return Some(PauseReason::SessionLocked);
    }
    if cfg.pause_on_battery && on_battery() {
        return Some(PauseReason::Battery);
    }
    if !cfg.pause_on_fullscreen && !cfg.pause_on_maximized {
        return None;
    }
    let (fullscreen, maximized) = windows();
    if cfg.pause_on_fullscreen && fullscreen {
        Some(PauseReason::Fullscreen)
    } else if cfg.pause_on_maximized && maximized {
        Some(PauseReason::Maximized)
    } else {
        None
    }
}

fn is_on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).is_ok() && status.ACLineStatus == 0 }
}

fn inspect_windows(
    monitors: &[MonitorInfo],
    target: MonitorTarget,
    host: HWND,
    ui: Option<HWND>,
    check_fullscreen: bool,
    check_maximized: bool,
) -> (bool, bool) {
    let coverage: Vec<_> = target_rects(monitors, target)
        .into_iter()
        .map(|screen| MonitorCoverage {
            screen,
            work_area: check_maximized.then(|| monitor_work_area(screen)).flatten(),
            fullscreen: false,
            maximized: false,
        })
        .collect();
    if coverage.is_empty() {
        return (false, false);
    }

    struct Scan {
        host: HWND,
        ui: Option<HWND>,
        check_fullscreen: bool,
        check_maximized: bool,
        coverage: Vec<MonitorCoverage>,
        seen_above: HashSet<isize>,
    }

    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let scan = unsafe { &mut *(data.0 as *mut Scan) };
        if hwnd != scan.host && Some(hwnd) != scan.ui {
            observe_window(
                hwnd,
                scan.check_fullscreen,
                scan.check_maximized,
                &mut scan.coverage,
                &scan.seen_above,
            );
        }
        // Even windows ineligible for pause can occlude a later candidate.
        scan.seen_above.insert(hwnd.0 as isize);
        // With fullscreen enabled, keep looking for a higher-priority match.
        let (fullscreen, covered) = coverage_summary(&scan.coverage);
        (!(fullscreen || (!scan.check_fullscreen && covered))).into()
    }

    let mut scan = Scan {
        host,
        ui,
        check_fullscreen,
        check_maximized,
        coverage,
        seen_above: HashSet::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM((&mut scan as *mut Scan) as isize));
    }
    coverage_summary(&scan.coverage)
}

fn observe_window(
    hwnd: HWND,
    check_fullscreen: bool,
    check_maximized: bool,
    coverage: &mut [MonitorCoverage],
    seen_above: &HashSet<isize>,
) {
    let Some((style, ex_style)) = application_window_styles(hwnd) else {
        return;
    };
    let Some(rect) = window_rect(hwnd) else {
        return;
    };
    let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
    // An auto-hidden taskbar can let a captioned maximized window fill the screen.
    let captioned = zoomed && style.contains(WS_CAPTION);
    let mut opacity = None;
    for monitor in coverage {
        let (fullscreen, maximized) = monitor.matches(
            rect,
            check_fullscreen && !captioned,
            check_maximized && zoomed,
        );
        if !fullscreen && !maximized {
            continue;
        }
        let opacity = *opacity.get_or_insert_with(|| window_opacity(hwnd, ex_style));
        let visible = match opacity {
            WindowOpacity::Transparent => return,
            WindowOpacity::Visible => true,
            WindowOpacity::PerPixel => {
                layered_window_hits(hwnd, overlap(rect, monitor.screen), seen_above)
            }
        };
        if visible {
            monitor.fullscreen |= fullscreen;
            monitor.maximized |= maximized;
        }
    }
}

fn target_rects(monitors: &[MonitorInfo], target: MonitorTarget) -> Vec<RECT> {
    let to_rect = |(x, y, width, height)| RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    match target {
        MonitorTarget::All => monitors
            .iter()
            .map(|m| to_rect((m.x, m.y, m.width, m.height)))
            .collect(),
        _ if monitors.is_empty() => Vec::new(),
        _ => vec![to_rect(target_rect_for(monitors, target))],
    }
}

struct MonitorCoverage {
    screen: RECT,
    work_area: Option<RECT>,
    fullscreen: bool,
    maximized: bool,
}

impl MonitorCoverage {
    #[cfg(test)]
    fn observe(&mut self, rect: RECT, can_be_fullscreen: bool, can_be_maximized: bool) {
        let (fullscreen, maximized) = self.matches(rect, can_be_fullscreen, can_be_maximized);
        self.fullscreen |= fullscreen;
        self.maximized |= maximized;
    }

    fn matches(&self, rect: RECT, can_be_fullscreen: bool, can_be_maximized: bool) -> (bool, bool) {
        let screen = self.screen;
        let fullscreen = can_be_fullscreen
            && rect.left <= screen.left
            && rect.top <= screen.top
            && rect.right >= screen.right
            && rect.bottom >= screen.bottom;
        let maximized = can_be_maximized
            && self.work_area.is_some_and(|work| {
                let work_area = rect_area(work);
                // Round the 80% threshold up to a whole pixel.
                work_area > 0 && rect_area(overlap(rect, work)) >= work_area - work_area / 5
            });
        (fullscreen, maximized)
    }
}

fn overlap(a: RECT, b: RECT) -> RECT {
    RECT {
        left: a.left.max(b.left),
        top: a.top.max(b.top),
        right: a.right.min(b.right),
        bottom: a.bottom.min(b.bottom),
    }
}

fn rect_area(rect: RECT) -> u64 {
    let width = (i64::from(rect.right) - i64::from(rect.left)).max(0) as u64;
    let height = (i64::from(rect.bottom) - i64::from(rect.top)).max(0) as u64;
    width * height
}

fn coverage_summary(monitors: &[MonitorCoverage]) -> (bool, bool) {
    let fullscreen = !monitors.is_empty() && monitors.iter().all(|monitor| monitor.fullscreen);
    let covered = !monitors.is_empty()
        && monitors
            .iter()
            .all(|monitor| monitor.fullscreen || monitor.maximized);
    (fullscreen, covered)
}

fn monitor_work_area(screen: RECT) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromRect(&screen, MONITOR_DEFAULTTONULL);
        if GetMonitorInfoW(monitor, &mut info).as_bool() && info.rcMonitor == screen {
            return Some(info.rcWork);
        }
    }
    None
}

fn window_style_bits(hwnd: HWND, index: WINDOW_LONG_PTR_INDEX) -> Option<u32> {
    unsafe {
        // A zero extended style is valid. Clear stale errors before reading it.
        SetLastError(ERROR_SUCCESS);
        let bits = GetWindowLongW(hwnd, index);
        (bits != 0 || GetLastError() == ERROR_SUCCESS).then_some(bits as u32)
    }
}

fn application_window_styles(hwnd: HWND) -> Option<(WINDOW_STYLE, WINDOW_EX_STYLE)> {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || hwnd == GetShellWindow()
        {
            return None;
        }
        let style = WINDOW_STYLE(window_style_bits(hwnd, GWL_STYLE)?);
        let ex_style = WINDOW_EX_STYLE(window_style_bits(hwnd, GWL_EXSTYLE)?);
        if ex_style.0 & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE).0 != 0 {
            return None;
        }
        let mut name = [0u16; 64];
        let length = GetClassNameW(hwnd, &mut name);
        if length == 0 {
            return None;
        }
        let class_name = String::from_utf16_lossy(&name[..length as usize]);
        if is_shell_class(&class_name) {
            return None;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
        .ok()?;
        (cloaked == 0).then_some((style, ex_style))
    }
}

fn is_shell_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) || class_name.starts_with("ChalzWall_")
        || class_name.starts_with("ChalzDock")
}

#[derive(Clone, Copy)]
enum WindowOpacity {
    Visible,
    Transparent,
    PerPixel,
}

fn window_opacity(hwnd: HWND, ex_style: WINDOW_EX_STYLE) -> WindowOpacity {
    if !ex_style.contains(WS_EX_LAYERED) {
        return WindowOpacity::Visible;
    }
    let mut alpha = 0;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
    if unsafe { GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), Some(&mut flags)) }
        .is_err()
    {
        // UpdateLayeredWindow supplies pixels directly, so this attribute query fails.
        WindowOpacity::PerPixel
    } else if flags.contains(LWA_ALPHA) && alpha == 0 {
        WindowOpacity::Transparent
    } else {
        WindowOpacity::Visible
    }
}

fn layered_window_hits(hwnd: HWND, rect: RECT, seen_above: &HashSet<isize>) -> bool {
    // WindowFromPoint skips zero-alpha pixels without asking another thread to paint
    // or sending it WM_NCHITTEST. Occluded points cannot establish visibility.
    let sample = |start: i32, end: i32, index: i64| {
        (i64::from(start) + (i64::from(end) - i64::from(start)) * (2 * index + 1) / 8) as i32
    };
    let mut opaque_hits = 0;
    let mut transparent_misses = 0;
    for y in 0..4 {
        for x in 0..4 {
            let hit = unsafe {
                WindowFromPoint(POINT {
                    x: sample(rect.left, rect.right, x),
                    y: sample(rect.top, rect.bottom, y),
                })
            };
            let hit_root = if hit.is_invalid() {
                hit
            } else {
                unsafe { GetAncestor(hit, GA_ROOT) }
            };
            if hit_root == hwnd {
                opaque_hits += 1;
            } else if !seen_above.contains(&(hit_root.0 as isize)) {
                transparent_misses += 1;
            }
        }
    }
    let exposed = opaque_hits + transparent_misses;
    exposed > 0 && opaque_hits * 100 >= exposed * 80
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .is_err()
            && GetWindowRect(hwnd, &mut rect).is_err()
        {
            return None;
        }
        Some(rect)
    }
}

pub fn current_private_memory_mb() -> f32 {
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size,
        ..Default::default()
    };
    unsafe {
        let _ = GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size,
        );
    }
    counters.PrivateUsage as f32 / (1024.0 * 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitors() -> [MonitorInfo; 2] {
        let monitor = |index, x| MonitorInfo {
            index,
            name: String::new(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            is_primary: index == 0,
        };
        [monitor(0, 0), monitor(1, -1920)]
    }

    fn coverage(target: MonitorTarget) -> Vec<MonitorCoverage> {
        target_rects(&monitors(), target)
            .into_iter()
            .map(|screen| MonitorCoverage {
                screen,
                work_area: Some(RECT {
                    bottom: 1040,
                    ..screen
                }),
                fullscreen: false,
                maximized: false,
            })
            .collect()
    }

    fn pause_for(coverage: &[MonitorCoverage]) -> Option<PauseReason> {
        choose_pause(
            &AppConfig::default(),
            false,
            || false,
            || coverage_summary(coverage),
        )
    }

    #[test]
    fn native_windows_pause_only_when_they_cover_the_screen_and_are_visible() {
        use windows::{
            core::w,
            Win32::{
                Foundation::{COLORREF, SIZE},
                Graphics::Gdi::{
                    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
                    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
                    DIB_RGB_COLORS,
                },
            },
        };

        const SIDE: i32 = 48;

        struct TestWindow(HWND);

        impl Drop for TestWindow {
            fn drop(&mut self) {
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }

        enum Layering {
            None,
            PerPixel(u8),
            OccludedOpaque,
            OpaquePatch(i32),
            ConstantAlpha(u8),
        }

        fn update_layered_pixels(hwnd: HWND, alpha: u8, patch_center: Option<i32>) {
            let bitmap_info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: SIDE,
                    biHeight: -SIDE,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                let mut pixels = std::ptr::null_mut();
                let bitmap =
                    CreateDIBSection(None, &bitmap_info, DIB_RGB_COLORS, &mut pixels, None, 0)
                        .expect("create fixture bitmap");
                let dc = CreateCompatibleDC(None);
                if dc.is_invalid() {
                    let _ = DeleteObject(bitmap);
                    panic!("create fixture DC");
                }
                let previous_bitmap = SelectObject(dc, bitmap);
                let result = if previous_bitmap.is_invalid() {
                    Err(windows::core::Error::from_win32())
                } else {
                    // Equal RGB and alpha bytes produce valid premultiplied white at every pixel.
                    pixels
                        .cast::<u8>()
                        .write_bytes(alpha, (SIDE * SIDE * 4) as usize);
                    if let Some(center) = patch_center {
                        for y in center - 1..=center + 1 {
                            let offset = (y * SIDE + center - 1) * 4;
                            pixels
                                .cast::<u8>()
                                .add(offset as usize)
                                .write_bytes(255, 12);
                        }
                    }
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let result = UpdateLayeredWindow(
                        hwnd,
                        None,
                        None,
                        Some(&SIZE { cx: SIDE, cy: SIDE }),
                        dc,
                        Some(&POINT::default()),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    );
                    SelectObject(dc, previous_bitmap);
                    result
                };
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bitmap);
                result.expect("set fixture per-pixel alpha");
                assert!(GetLayeredWindowAttributes(hwnd, None, None, None).is_err());
            }
        }

        let fullscreen = Some(PauseReason::Fullscreen);
        for (label, style, ex_style, layering, expected) in [
            (
                "per-pixel alpha 0",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::PerPixel(0),
                None,
            ),
            (
                "per-pixel alpha 255",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::PerPixel(255),
                fullscreen,
            ),
            (
                "opaque layered window partly covered by a 14x14 popup",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::OccludedOpaque,
                fullscreen,
            ),
            (
                "3x3 opaque patch on the center sample of the old grid",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::OpaquePatch(24),
                None,
            ),
            (
                "3x3 opaque patch on a sample of the 4x4 grid",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::OpaquePatch(18),
                None,
            ),
            (
                "constant alpha 0",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::ConstantAlpha(0),
                None,
            ),
            (
                "constant alpha 255",
                WS_POPUP,
                WS_EX_LAYERED,
                Layering::ConstantAlpha(255),
                fullscreen,
            ),
            (
                "click-through overlay",
                WS_POPUP,
                WS_EX_TRANSPARENT | WS_EX_LAYERED,
                Layering::PerPixel(255),
                None,
            ),
            (
                "no-activate overlay",
                WS_POPUP,
                WS_EX_NOACTIVATE | WS_EX_LAYERED,
                Layering::PerPixel(255),
                None,
            ),
            (
                "opaque tool window",
                WS_POPUP,
                WS_EX_TOOLWINDOW,
                Layering::None,
                fullscreen,
            ),
            (
                "modal-disabled owner",
                WS_POPUP | WS_DISABLED,
                WINDOW_EX_STYLE::default(),
                Layering::None,
                fullscreen,
            ),
        ] {
            let window = TestWindow(unsafe {
                CreateWindowExW(
                    ex_style,
                    w!("BUTTON"),
                    w!("ChalzWall pause test"),
                    style,
                    32,
                    32,
                    SIDE,
                    SIDE,
                    None,
                    None,
                    None,
                    None,
                )
                .expect("create native test window")
            });
            let hwnd = window.0;
            match layering {
                Layering::None => {}
                Layering::PerPixel(alpha) => update_layered_pixels(hwnd, alpha, None),
                Layering::OccludedOpaque => update_layered_pixels(hwnd, 255, None),
                Layering::OpaquePatch(center) => update_layered_pixels(hwnd, 0, Some(center)),
                Layering::ConstantAlpha(alpha) => unsafe {
                    SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA)
                        .expect("set fixture constant alpha");
                },
            }
            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                )
                .expect("show test window without activation");
            }

            // Give the small popup a matching synthetic monitor, and probe from another
            // thread while the owner does not pump messages.
            let screen = window_rect(hwnd).expect("read test window bounds");
            let occluder = matches!(layering, Layering::OccludedOpaque).then(|| {
                const POPUP_SIDE: i32 = 14;
                let offset = (SIDE - POPUP_SIDE) / 2;
                TestWindow(unsafe {
                    CreateWindowExW(
                        WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                        w!("BUTTON"),
                        w!("ChalzWall pause test occluder"),
                        WS_POPUP | WS_VISIBLE,
                        screen.left + offset,
                        screen.top + offset,
                        POPUP_SIDE,
                        POPUP_SIDE,
                        hwnd,
                        None,
                        None,
                        None,
                    )
                    .expect("create centered popup above the layered window")
                })
            });
            let seen_above = occluder
                .iter()
                .map(|&TestWindow(hwnd)| hwnd.0 as isize)
                .collect();
            let raw_hwnd = hwnd.0 as usize;
            let (send, receive) = std::sync::mpsc::channel();
            let probe = std::thread::spawn(move || {
                let mut coverage = [MonitorCoverage {
                    screen,
                    work_area: None,
                    fullscreen: false,
                    maximized: false,
                }];
                observe_window(
                    HWND(raw_hwnd as *mut _),
                    true,
                    false,
                    &mut coverage,
                    &seen_above,
                );
                let _ = send.send(pause_for(&coverage));
            });
            let actual = receive
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("cross-thread window probe should finish without a message pump");
            probe.join().unwrap();
            assert_eq!(actual, expected, "{label}");
        }
    }

    #[test]
    fn shell_windows_do_not_qualify_for_pause() {
        for class_name in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "ChalzWall_DesktopHost",
            "ChalzWall_TestWindow",
            "ChalzDock_Bar",
            "ChalzDockIsland",
        ] {
            assert!(is_shell_class(class_name), "{class_name}");
        }
        assert!(!is_shell_class("Chrome_WidgetWin_1"));
        assert!(!is_shell_class("SDL_app"));
    }

    #[test]
    fn maximized_window_must_cover_at_least_eighty_percent_of_the_selected_work_area() {
        let mut targeted = coverage(MonitorTarget::Primary);
        let primary = &mut targeted[0];
        let work = primary.work_area.unwrap();
        let taskbar = RECT {
            top: work.bottom,
            ..primary.screen
        };
        primary.observe(taskbar, false, true);
        assert_eq!(pause_for(&targeted), None);

        targeted[0].observe(
            RECT {
                right: 1535,
                ..work
            },
            false,
            true,
        );
        assert_eq!(pause_for(&targeted), None);

        targeted[0].observe(
            RECT {
                right: 1536,
                ..work
            },
            false,
            true,
        );
        assert_eq!(pause_for(&targeted), Some(PauseReason::Maximized));
    }

    #[test]
    fn fullscreen_window_must_fill_the_indexed_monitor() {
        let mut targeted = coverage(MonitorTarget::Index(1));
        let screen = targeted[0].screen;
        assert_eq!(screen.left, -1920);
        targeted[0].observe(
            RECT {
                bottom: 1079,
                ..screen
            },
            true,
            false,
        );
        assert_eq!(pause_for(&targeted), None);

        targeted[0].observe(screen, true, false);
        assert_eq!(pause_for(&targeted), Some(PauseReason::Fullscreen));
    }

    #[test]
    fn partial_multi_monitor_coverage_keeps_wallpaper_playing() {
        let mut targeted = coverage(MonitorTarget::All);
        let screen = targeted[1].screen;
        for monitor in &mut targeted {
            monitor.observe(screen, true, true);
        }
        assert_eq!(pause_for(&targeted), None);
        assert_eq!(pause_for(&[]), None);
    }

    #[test]
    fn maximized_window_spilling_eight_pixels_onto_a_neighbor_only_covers_its_own_monitor() {
        let window = RECT {
            left: -8,
            top: 0,
            right: 1920,
            bottom: 1040,
        };

        for (target, expected) in [
            (MonitorTarget::All, None),
            (MonitorTarget::Index(1), None),
            (MonitorTarget::Index(0), Some(PauseReason::Maximized)),
        ] {
            let mut targeted = coverage(target);
            for monitor in &mut targeted {
                monitor.observe(window, false, true);
            }
            assert_eq!(pause_for(&targeted), expected, "target {target:?}");
        }
    }

    #[test]
    fn full_multi_monitor_coverage_pauses_for_the_matching_reason() {
        let mut targeted = coverage(MonitorTarget::All);
        for monitor in &mut targeted {
            monitor.observe(monitor.work_area.unwrap(), false, true);
        }
        assert_eq!(pause_for(&targeted), Some(PauseReason::Maximized));

        let second = &mut targeted[1];
        second.observe(second.screen, true, false);
        assert_eq!(pause_for(&targeted), Some(PauseReason::Maximized));

        let screen = RECT {
            left: -1920,
            ..targeted[0].screen
        };
        for monitor in &mut targeted {
            monitor.observe(screen, true, false);
        }
        assert_eq!(pause_for(&targeted), Some(PauseReason::Fullscreen));
    }

    #[test]
    fn session_lock_then_battery_then_fullscreen_then_maximized() {
        let mut cfg = AppConfig::default();
        assert_eq!(
            choose_pause(&cfg, true, || panic!(), || panic!()),
            Some(PauseReason::SessionLocked)
        );
        assert_eq!(
            choose_pause(&cfg, false, || true, || panic!()),
            Some(PauseReason::Battery)
        );
        assert_eq!(
            choose_pause(&cfg, false, || false, || (true, true)),
            Some(PauseReason::Fullscreen)
        );
        assert_eq!(
            choose_pause(&cfg, false, || false, || (false, true)),
            Some(PauseReason::Maximized)
        );
        cfg.pause_on_fullscreen = false;
        cfg.pause_on_maximized = false;
        cfg.pause_on_battery = false;
        assert_eq!(choose_pause(&cfg, false, || panic!(), || panic!()), None);
    }
}
