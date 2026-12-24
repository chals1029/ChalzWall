use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON, ICONINFO,
    MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SM_CXICON, TPM_BOTTOMALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, WM_NULL,
};

use crate::gfx::dcomp::decode_png_to_pbgra;

const LOGO_PNG: &[u8] = include_bytes!("../../assets/chalzwall-logo.png");

pub const WM_TRAY_CALLBACK: u32 = 0x8000 + 20;

const TRAY_ICON_ID: u32 = 2;

const IDM_OPEN_LIBRARY: usize = 1001;
const IDM_ADD_VIDEO: usize = 1002;
const IDM_TOGGLE_PAUSE: usize = 1003;
const IDM_TOGGLE_MUTE: usize = 1004;
const IDM_TOGGLE_STARTUP: usize = 1005;
const IDM_QUIT: usize = 1006;
const IDM_CHECK_UPDATES: usize = 1007;
const IDM_INSTALL_UPDATE: usize = 1008;
const IDM_NEXT_WALLPAPER: usize = 1009;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    OpenLibrary,
    AddVideo,
    NextWallpaper,
    TogglePause,
    ToggleMute,
    ToggleStartup,
    CheckUpdates,
    InstallUpdate,
    Quit,
}

pub enum UpdateTrayState<'a> {
    Idle,
    Busy(PCWSTR),
    Available(&'a str),
}

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> windows::core::Result<Self> {
        let size = unsafe { GetSystemMetrics(SM_CXICON) }.clamp(32, 64) as u32;
        let hicon = create_app_icon(size).or_else(|_| create_fallback_tray_icon())?;
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: hicon,
            ..Default::default()
        };
        write_wide_tip(&mut nid.szTip, "ChalzWall");

        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                let _ = DestroyIcon(hicon);
                return Err(windows::core::Error::from_win32());
            }
        }

        Ok(Self { hwnd, hicon })
    }

    pub fn set_tooltip(&self, tip: &str) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        write_wide_tip(&mut nid.szTip, tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(
        &self,
        paused: bool,
        muted: bool,
        startup: bool,
        can_next: bool,
        update: UpdateTrayState<'_>,
    ) -> Option<TrayCommand> {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return None;
            };

            let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN_LIBRARY, w!("Open Library"));
            let _ = AppendMenuW(menu, MF_STRING, IDM_ADD_VIDEO, w!("Add Video..."));
            let _ = AppendMenuW(
                menu,
                if can_next {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                },
                IDM_NEXT_WALLPAPER,
                w!("Next Wallpaper"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING | if paused { MF_CHECKED } else { MF_UNCHECKED },
                IDM_TOGGLE_PAUSE,
                w!("Paused"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | if muted { MF_CHECKED } else { MF_UNCHECKED },
                IDM_TOGGLE_MUTE,
                w!("Muted"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | if startup { MF_CHECKED } else { MF_UNCHECKED },
                IDM_TOGGLE_STARTUP,
                w!("Launch at Startup"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            match update {
                UpdateTrayState::Idle => {
                    let _ = AppendMenuW(menu, MF_STRING, IDM_CHECK_UPDATES, w!("Check for Updates"));
                }
                UpdateTrayState::Busy(label) => {
                    let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, label);
                }
                UpdateTrayState::Available(version) => {
                    let label: Vec<u16> = format!("Update to v{version}...")
                        .encode_utf16()
                        .chain([0])
                        .collect();
                    let _ = AppendMenuW(menu, MF_STRING, IDM_INSTALL_UPDATE, PCWSTR(label.as_ptr()));
                }
            }
            let _ = AppendMenuW(menu, MF_STRING, IDM_QUIT, w!("Quit ChalzWall"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);

            match cmd.0 as usize {
                IDM_OPEN_LIBRARY => Some(TrayCommand::OpenLibrary),
                IDM_ADD_VIDEO => Some(TrayCommand::AddVideo),
                IDM_NEXT_WALLPAPER if can_next => Some(TrayCommand::NextWallpaper),
                IDM_TOGGLE_PAUSE => Some(TrayCommand::TogglePause),
                IDM_TOGGLE_MUTE => Some(TrayCommand::ToggleMute),
                IDM_TOGGLE_STARTUP => Some(TrayCommand::ToggleStartup),
                IDM_CHECK_UPDATES => Some(TrayCommand::CheckUpdates),
                IDM_INSTALL_UPDATE => Some(TrayCommand::InstallUpdate),
                IDM_QUIT => Some(TrayCommand::Quit),
                _ => None,
            }
        }
    }

    pub fn notify_update(&self, text: &str) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..Default::default()
        };
        write_wide_tip(&mut nid.szInfoTitle, "ChalzWall Updates");
        write_wide_tip(&mut nid.szInfo, text);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = DestroyIcon(self.hicon);
        }
    }
}

fn write_wide_tip(buf: &mut [u16], text: &str) {
    buf.fill(0);
    let capacity = buf.len().saturating_sub(1);
    for (dst, ch) in buf.iter_mut().take(capacity).zip(text.encode_utf16()) {
        *dst = ch;
    }
}

/// Decodes the embedded mascot PNG at `size x size` via WIC into an `HICON`.
pub fn create_app_icon(size: u32) -> windows::core::Result<HICON> {
    let size = size.clamp(16, 256);
    let bgra = decode_png_to_pbgra(LOGO_PNG, size, size)?;
    hicon_from_pbgra(size as i32, &bgra)
}

fn hicon_from_pbgra(size: i32, bgra: &[u8]) -> windows::core::Result<HICON> {
    let mask_stride = (size as usize).div_ceil(16) * 2;
    let mask = vec![0u8; mask_stride * size as usize];
    unsafe {
        let hbm_color: HBITMAP = CreateBitmap(size, size, 1, 32, Some(bgra.as_ptr().cast()));
        if hbm_color.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }
        let hbm_mask: HBITMAP = CreateBitmap(size, size, 1, 1, Some(mask.as_ptr().cast()));
        if hbm_mask.is_invalid() {
            let _ = DeleteObject(hbm_color);
            return Err(windows::core::Error::from_win32());
        }
        let info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        icon
    }
}

/// Renders a fallback 32x32 BGRA squircle icon with a platinum frame + play triangle emblem.
fn create_fallback_tray_icon() -> windows::core::Result<HICON> {
    const SIZE: i32 = 32;
    let mut bgra = vec![0u8; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            // Squircle centered at (16, 16), half-size 14.0, corner radius 7.0
            let sd_bg = sd_rounded_box(px - 16.0, py - 16.0, 14.0, 14.0, 7.0);
            let bg_cov = (0.5 - sd_bg).clamp(0.0, 1.0);
            if bg_cov <= 0.001 {
                continue;
            }

            // Base smoked-obsidian fill (#111318) with subtle top-to-bottom sheen
            let grad = (py / 32.0).clamp(0.0, 1.0);
            let mut r = 18.0 + (1.0 - grad) * 10.0;
            let mut g = 20.0 + (1.0 - grad) * 12.0;
            let mut b = 26.0 + (1.0 - grad) * 14.0;

            // Hairline silver rim
            let rim_cov = (1.0 - (sd_bg + 0.7).abs()).clamp(0.0, 1.0) * 0.28;
            r = r * (1.0 - rim_cov) + 230.0 * rim_cov;
            g = g * (1.0 - rim_cov) + 236.0 * rim_cov;
            b = b * (1.0 - rim_cov) + 245.0 * rim_cov;

            // Outer frame stroke (landscape/monitor frame: 18x13 centered at 16,16)
            let sd_frame = sd_rounded_box(px - 16.0, py - 16.0, 9.0, 6.8, 2.2);
            let frame_ring = (1.0 - (sd_frame.abs() - 0.5).max(0.0)).clamp(0.0, 1.0);

            // Inner play triangle centered slightly right (x: 14..20, y: 12.2..19.8)
            let tri_cov = sd_play_triangle(px, py);

            let emblem_cov = frame_ring.max(tri_cov);
            if emblem_cov > 0.001 {
                // Crisp platinum (#E8EEF7) with subtle sky-blue tint
                r = r * (1.0 - emblem_cov) + 228.0 * emblem_cov;
                g = g * (1.0 - emblem_cov) + 236.0 * emblem_cov;
                b = b * (1.0 - emblem_cov) + 248.0 * emblem_cov;
            }

            let alpha = bg_cov;
            let idx = ((y * SIZE + x) * 4) as usize;
            // BGRA premultiplied
            bgra[idx] = (b * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 1] = (g * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 2] = (r * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    hicon_from_pbgra(SIZE, &bgra)
}

fn sd_rounded_box(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn sd_play_triangle(px: f32, py: f32) -> f32 {
    // Triangle vertices: (13.6, 12.4), (13.6, 19.6), (19.8, 16.0)
    let dy = (py - 16.0).abs();
    let right_edge = 19.8 - dy * (6.2 / 3.6);
    let left_dist = px - 13.6;
    let right_dist = right_edge - px;
    let min_dist = left_dist.min(right_dist).min(3.6 - dy);
    (min_dist + 0.5).clamp(0.0, 1.0)
}
