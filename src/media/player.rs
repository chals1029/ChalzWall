use crate::config::{clamp_dimmer, clamp_playback_speed, clamp_volume, FitMode};
use std::{
    os::windows::{
        ffi::OsStrExt,
        io::{FromRawHandle, OwnedHandle},
    },
    path::Path,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
};
use windows::{
    core::{implement, Error, IUnknown, Interface, Result, BSTR},
    Win32::{
        Foundation::{DuplicateHandle, DUPLICATE_SAME_ACCESS, E_FAIL, HANDLE, HWND, POINT, RECT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D10::ID3D10Multithread,
            Direct3D11::{
                D3D11CreateDevice, ID3D11Texture2D, D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
            },
            DirectComposition::{
                DCompositionCreateDevice, IDCompositionDevice, IDCompositionEffectGroup,
                IDCompositionScaleTransform, IDCompositionSurface, IDCompositionTarget,
                IDCompositionVisual, DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            },
            Dxgi::{
                Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM},
                IDXGIDevice, IDXGIDevice3,
            },
        },
        Media::MediaFoundation::*,
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            Threading::GetCurrentProcess,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    Maximized,
    Fullscreen,
    Battery,
    SessionLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    Playing,
    PausedManual,
    PausedAuto(PauseReason),
    Error,
}

const METADATA: u32 = 1;
const CAN_PLAY: u32 = 2;
const PLAYING: u32 = 4;
const ERROR: u32 = 8;
const FIRST_FRAME: u32 = 16;

#[implement(IMFMediaEngineNotify)]
struct Notify(Arc<AtomicU32>);

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        let flag = match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => METADATA,
            MF_MEDIA_ENGINE_EVENT_CANPLAY => CAN_PLAY,
            MF_MEDIA_ENGINE_EVENT_PLAYING => PLAYING,
            MF_MEDIA_ENGINE_EVENT_ERROR => ERROR,
            MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => FIRST_FRAME,
            _ => return Ok(()),
        };
        self.0.fetch_or(flag, Ordering::Release);
        Ok(())
    }
}

struct Foundation;

impl Foundation {
    fn start() -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)?;
        }
        Ok(Self)
    }
}

impl Drop for Foundation {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}

struct Source {
    engine: IMFMediaEngineEx,
    events: Arc<AtomicU32>,
    bound: bool,
}

impl Source {
    fn new(manager: &IMFDXGIDeviceManager) -> Result<Self> {
        unsafe {
            let events = Arc::new(AtomicU32::new(0));
            let callback: IMFMediaEngineNotify = Notify(Arc::clone(&events)).into();
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 3)?;
            let attrs = required(attrs, "Media Foundation attributes")?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &callback)?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, manager)?;
            attrs.SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let base = factory.CreateInstance(0, &attrs)?;
            let engine = match base.cast::<IMFMediaEngineEx>() {
                Ok(engine) => engine,
                Err(error) => {
                    let _ = base.Shutdown();
                    return Err(error);
                }
            };
            let source = Self {
                engine,
                events,
                bound: false,
            };
            source.engine.EnableWindowlessSwapchainMode(true)?;
            source.engine.SetLoop(true)?;
            source
                .engine
                .SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
            Ok(source)
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
        }
    }
}

struct DimmerScrim {
    visual: IDCompositionVisual,
    _surface: IDCompositionSurface,
    scale: IDCompositionScaleTransform,
    effect: IDCompositionEffectGroup,
    attached: bool,
}

impl DimmerScrim {
    unsafe fn new(
        composition: &IDCompositionDevice,
        context: &windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    ) -> Result<Self> {
        let surface = composition.CreateSurface(
            1,
            1,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let mut offset = POINT::default();
        let texture: ID3D11Texture2D = surface.BeginDraw(None, &mut offset)?;
        let left = u32::try_from(offset.x).unwrap_or(0);
        let top = u32::try_from(offset.y).unwrap_or(0);
        let region = D3D11_BOX {
            left,
            top,
            front: 0,
            right: left + 1,
            bottom: top + 1,
            back: 1,
        };
        let opaque_black: [u8; 4] = [0, 0, 0, 255];
        context.UpdateSubresource(
            &texture,
            0,
            Some(&region),
            opaque_black.as_ptr().cast(),
            4,
            4,
        );
        surface.EndDraw()?;

        let scale = composition.CreateScaleTransform()?;
        scale.SetScaleX2(1.0)?;
        scale.SetScaleY2(1.0)?;
        let effect = composition.CreateEffectGroup()?;
        effect.SetOpacity2(0.0)?;

        let visual = composition.CreateVisual()?;
        visual
            .SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR)?;
        visual.SetContent(&surface)?;
        visual.SetTransform(&scale)?;
        visual.SetEffect(&effect)?;

        Ok(Self {
            visual,
            _surface: surface,
            scale,
            effect,
            attached: false,
        })
    }
}

pub struct VideoPlayer {
    source: Option<Source>,
    manager: IMFDXGIDeviceManager,
    dxgi: IDXGIDevice3,
    composition: IDCompositionDevice,
    root_visual: IDCompositionVisual,
    visual: IDCompositionVisual,
    scrim: Option<DimmerScrim>,
    _target: IDCompositionTarget,
    dimensions: (u32, u32),
    fit: FitMode,
    playback_speed: f32,
    dimmer: f32,
    video_size: Option<(u32, u32)>,
    last_error: Option<String>,
    _foundation: Foundation,
}

fn required<T>(value: Option<T>, name: &'static str) -> Result<T> {
    value.ok_or_else(|| Error::new(E_FAIL, format!("Missing {name}")))
}

pub(crate) fn scrim_opacity(dimmer: f32) -> f32 {
    clamp_dimmer(dimmer)
}

pub(crate) fn scrim_is_active(dimmer: f32) -> bool {
    scrim_opacity(dimmer) > 0.0005
}

pub(crate) fn scrim_scale_for_bounds(width: u32, height: u32) -> (f32, f32) {
    (width.max(1) as f32, height.max(1) as f32)
}

impl VideoPlayer {
    pub fn new(host_hwnd: HWND) -> std::result::Result<Self, String> {
        Self::initialize(host_hwnd).map_err(|error| format!("Initialize video player: {error}"))
    }

    fn initialize(host_hwnd: HWND) -> Result<Self> {
        unsafe {
            let foundation = Foundation::start()?;
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = required(device, "D3D11 device")?;
            let context = required(context, "D3D11 immediate context")?;
            let _ = device
                .cast::<ID3D10Multithread>()?
                .SetMultithreadProtected(true);
            let dxgi = device.cast::<IDXGIDevice3>()?;
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = required(manager, "DXGI device manager")?;
            manager.ResetDevice(&device, token)?;

            let base_dxgi = device.cast::<IDXGIDevice>()?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&base_dxgi)?;
            let target = composition.CreateTargetForHwnd(host_hwnd, true)?;
            let root_visual = composition.CreateVisual()?;
            let visual = composition.CreateVisual()?;
            root_visual.AddVisual(&visual, false, None)?;

            // Zero-cost 1x1 solid-black DirectComposition scrim surface (best-effort so scrim
            // failure never prevents video playback from initializing).
            let scrim = match DimmerScrim::new(&composition, &context) {
                Ok(scrim) => Some(scrim),
                Err(error) => {
                    eprintln!("Desktop dimmer scrim unavailable: {error}");
                    None
                }
            };

            target.SetRoot(&root_visual)?;
            composition.Commit()?;
            Ok(Self {
                source: None,
                manager,
                dxgi,
                composition,
                root_visual,
                visual,
                scrim,
                _target: target,
                dimensions: (1, 1),
                fit: FitMode::Fill,
                playback_speed: 1.0,
                dimmer: 0.0,
                video_size: None,
                last_error: None,
                _foundation: foundation,
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load(
        &mut self,
        path: &Path,
        width: u32,
        height: u32,
        fit: FitMode,
        volume: f32,
        muted: bool,
        playback_speed: f32,
        dimmer: f32,
    ) -> std::result::Result<(), String> {
        self.stop();
        self.dimensions = (width, height);
        self.fit = fit;
        self.playback_speed = clamp_playback_speed(playback_speed);
        self.dimmer = clamp_dimmer(dimmer);
        if !crate::sys::thumbnails::is_local_video_path(path) {
            let message = "Load video: only local drive video files are supported".to_string();
            self.last_error = Some(message.clone());
            return Err(message);
        }
        if !path.exists() {
            let message = "Load video: file not found".to_string();
            self.last_error = Some(message.clone());
            return Err(message);
        }
        let speed = f64::from(self.playback_speed);
        let result = (|| {
            let source = Source::new(&self.manager)?;
            let path: Vec<_> = path.as_os_str().encode_wide().collect();
            let url = BSTR::from_wide(&path)?;
            unsafe {
                source.engine.SetVolume(f64::from(clamp_volume(volume)))?;
                source.engine.SetMuted(muted)?;
                let _ = source.engine.SetDefaultPlaybackRate(speed);
                let _ = source.engine.SetPlaybackRate(speed);
                source.engine.SetSource(&url)?;
                source.engine.Load()?;
            }
            self.source = Some(source);
            self.sync_scrim();
            Ok::<_, Error>(())
        })();
        result.map_err(|error| {
            let message = format!("Load video: {error}");
            self.last_error = Some(message.clone());
            message
        })
    }

    pub fn play(&mut self) {
        if let Some(source) = &self.source {
            let rate = f64::from(self.playback_speed);
            unsafe {
                let _ = source.engine.SetDefaultPlaybackRate(rate);
                let _ = source.engine.SetPlaybackRate(rate);
            }
            if let Err(error) = unsafe { source.engine.Play() } {
                self.fail(format!("Play video: {error}"));
            }
        }
    }

    pub fn pause(&mut self) {
        if let Some(source) = &self.source {
            if let Err(error) = unsafe { source.engine.Pause() } {
                self.fail(format!("Pause video: {error}"));
            } else {
                unsafe {
                    self.dxgi.Trim();
                }
            }
        }
    }

    pub fn stop(&mut self) {
        self.last_error = None;
        self.video_size = None;
        unsafe {
            let mut needs_commit = false;
            if let Some(scrim) = &mut self.scrim {
                if scrim.attached {
                    let _ = self.root_visual.RemoveVisual(&scrim.visual);
                    scrim.attached = false;
                    needs_commit = true;
                }
            }
            if let Some(source) = self.source.take() {
                let _ = source.engine.Pause();
                let _ = self.visual.SetContent(None::<&IUnknown>);
                let _ = self.composition.Commit();
                // Shutdown releases the source and its decoder and cancels its callbacks.
                drop(source);
                self.dxgi.Trim();
            } else if needs_commit {
                let _ = self.composition.Commit();
            }
        }
    }

    pub fn set_volume(&mut self, volume: f32, muted: bool) {
        if let Some(source) = &self.source {
            let result = unsafe {
                source
                    .engine
                    .SetVolume(f64::from(clamp_volume(volume)))
                    .and_then(|()| source.engine.SetMuted(muted))
            };
            if let Err(error) = result {
                self.fail(format!("Set video volume: {error}"));
            }
        }
    }

    pub fn set_playback_speed(&mut self, speed: f32) {
        let clamped = clamp_playback_speed(speed);
        self.playback_speed = clamped;
        if let Some(source) = &self.source {
            let rate = f64::from(clamped);
            unsafe {
                let _ = source.engine.SetDefaultPlaybackRate(rate);
                let _ = source.engine.SetPlaybackRate(rate);
            }
        }
    }

    pub fn set_dimmer(&mut self, dimmer: f32) {
        let clamped = clamp_dimmer(dimmer);
        let was_active = scrim_is_active(self.dimmer);
        let now_active = scrim_is_active(clamped);
        if (self.dimmer - clamped).abs() < 0.0005 && was_active == now_active {
            return;
        }
        self.dimmer = clamped;
        self.sync_scrim();
    }

    pub fn set_bounds_and_fit(&mut self, width: u32, height: u32, fit: FitMode) {
        if self.dimensions == (width, height) && self.fit == fit {
            return;
        }
        self.dimensions = (width, height);
        self.fit = fit;
        self.sync_scrim();
        if self.source.as_ref().is_some_and(|source| source.bound) {
            if let Err(error) = self.sync_visual() {
                self.fail(format!("Resize video: {error}"));
            }
        }
    }

    /// Best-effort scrim visual sync: logs any DComp failure instead of disrupting video playback.
    fn sync_scrim(&mut self) {
        let should_attach = self.source.is_some() && scrim_is_active(self.dimmer);
        let Some(scrim) = &mut self.scrim else {
            return;
        };
        let result: Result<()> = (|| unsafe {
            if !should_attach {
                if scrim.attached {
                    self.root_visual.RemoveVisual(&scrim.visual)?;
                    scrim.attached = false;
                    self.composition.Commit()?;
                }
                return Ok(());
            }
            let (sx, sy) = scrim_scale_for_bounds(self.dimensions.0, self.dimensions.1);
            scrim.scale.SetScaleX2(sx)?;
            scrim.scale.SetScaleY2(sy)?;
            scrim.effect.SetOpacity2(scrim_opacity(self.dimmer))?;
            if !scrim.attached {
                self.root_visual
                    .AddVisual(&scrim.visual, true, Some(&self.visual))?;
                scrim.attached = true;
            }
            self.composition.Commit()
        })();
        if let Err(error) = result {
            eprintln!("Desktop dimmer scrim update failed: {error}");
        }
    }

    pub fn tick_media(&mut self) -> bool {
        let Some(source) = &self.source else {
            return false;
        };
        let events = source.events.swap(0, Ordering::AcqRel);
        if events & ERROR != 0 {
            let message = unsafe { source.engine.GetError() }.map_or_else(
                |error| error.to_string(),
                |error| unsafe {
                    format!(
                        "code {} ({:?})",
                        error.GetErrorCode(),
                        error.GetExtendedErrorCode()
                    )
                },
            );
            self.fail(format!("Media Foundation playback: {message}"));
            return true;
        }
        if events & (METADATA | CAN_PLAY | PLAYING | FIRST_FRAME) == 0 {
            return false;
        }
        let rate = f64::from(self.playback_speed);
        unsafe {
            let _ = source.engine.SetDefaultPlaybackRate(rate);
            let _ = source.engine.SetPlaybackRate(rate);
        }
        let mut width = 0;
        let mut height = 0;
        if unsafe {
            source
                .engine
                .GetNativeVideoSize(Some(&mut width), Some(&mut height))
        }
        .is_ok()
            && width > 0
            && height > 0
        {
            self.video_size = Some((width, height));
        }
        if let Err(error) = self.sync_visual() {
            // Early metadata can arrive before the compositor swap chain exists.
            if events & (PLAYING | FIRST_FRAME) != 0 {
                self.fail(format!("Bind video swap chain: {error}"));
            }
        }
        true
    }

    fn sync_visual(&mut self) -> Result<()> {
        let source = self
            .source
            .as_mut()
            .expect("video source exists while updating");
        let Some((video_width, video_height)) = self.video_size else {
            return Err(Error::new(E_FAIL, "Video dimensions unavailable"));
        };
        let (width, height) = self.dimensions;
        let (crop, mut destination) =
            compute_fit_rects(video_width, video_height, width, height, self.fit);
        let (left, top) = (destination.left, destination.top);
        destination.left = 0;
        destination.top = 0;
        destination.right -= left;
        destination.bottom -= top;
        let border = MFARGB {
            rgbAlpha: 255,
            ..Default::default()
        };
        unsafe {
            source
                .engine
                .UpdateVideoStream(Some(&crop), Some(&destination), Some(&border))?;
            self.visual.SetOffsetX2(left as f32)?;
            self.visual.SetOffsetY2(top as f32)?;
            if !source.bound {
                let handle = source.engine.GetVideoSwapchainHandle()?;
                if handle.is_invalid() {
                    return Err(Error::new(
                        E_FAIL,
                        "Media Foundation swap chain is unavailable",
                    ));
                }
                let _engine_handle = OwnedHandle::from_raw_handle(handle.0);
                let process = GetCurrentProcess();
                let mut copy = HANDLE::default();
                DuplicateHandle(
                    process,
                    handle,
                    process,
                    &mut copy,
                    0,
                    false,
                    DUPLICATE_SAME_ACCESS,
                )?;
                let _owned_copy = OwnedHandle::from_raw_handle(copy.0);
                let surface = self.composition.CreateSurfaceFromHandle(copy)?;
                self.visual.SetContent(&surface)?;
                self.composition.Commit()?;
                source.bound = true;
            } else {
                self.composition.Commit()?;
            }
        }
        Ok(())
    }

    fn fail(&mut self, message: String) {
        self.stop();
        self.last_error = Some(message);
    }

    pub fn is_loaded(&self) -> bool {
        self.source.is_some()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            if let Some(scrim) = &self.scrim {
                let _ = scrim.visual.SetContent(None::<&IUnknown>);
            }
            let _ = self.root_visual.RemoveAllVisuals();
            let _ = self.composition.Commit();
        }
    }
}

fn compute_fit_rects(
    video_w: u32,
    video_h: u32,
    target_w: u32,
    target_h: u32,
    fit: FitMode,
) -> (MFVideoNormalizedRect, RECT) {
    let video_w = f64::from(video_w.max(1));
    let video_h = f64::from(video_h.max(1));
    let target_w = target_w.clamp(1, i32::MAX as u32) as i32;
    let target_h = target_h.clamp(1, i32::MAX as u32) as i32;
    let target_aspect = f64::from(target_w) / f64::from(target_h);
    let video_aspect = video_w / video_h;
    let mut crop = MFVideoNormalizedRect {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: target_w,
        bottom: target_h,
    };
    match fit {
        FitMode::Fill => {
            let left = ((1.0 - target_aspect / video_aspect).max(0.0) / 2.0) as f32;
            let top = ((1.0 - video_aspect / target_aspect).max(0.0) / 2.0) as f32;
            crop = MFVideoNormalizedRect {
                left,
                top,
                right: 1.0 - left,
                bottom: 1.0 - top,
            };
        }
        FitMode::Fit => {
            let scale = (f64::from(target_w) / video_w).min(f64::from(target_h) / video_h);
            let width = ((video_w * scale).round() as i32).clamp(1, target_w);
            let height = ((video_h * scale).round() as i32).clamp(1, target_h);
            let left = (target_w - width) / 2;
            let top = (target_h - height) / 2;
            rect = RECT {
                left,
                top,
                right: left + width,
                bottom: top + height,
            };
        }
        FitMode::Stretch => {}
    }
    (crop, rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_center_crops_ultrawide_and_portrait_sources() {
        let (wide, wide_target) = compute_fit_rects(3200, 900, 1600, 900, FitMode::Fill);
        assert_eq!(
            (wide.left, wide.top, wide.right, wide.bottom),
            (0.25, 0.0, 0.75, 1.0)
        );
        assert_eq!((wide_target.right, wide_target.bottom), (1600, 900));
        let (portrait, _) = compute_fit_rects(900, 1600, 900, 800, FitMode::Fill);
        assert_eq!(
            (portrait.left, portrait.top, portrait.right, portrait.bottom),
            (0.0, 0.25, 1.0, 0.75)
        );
    }

    #[test]
    fn fit_centers_the_entire_video_in_both_orientations() {
        let (crop, wide) = compute_fit_rects(3200, 900, 1600, 900, FitMode::Fit);
        assert_eq!(
            (crop.left, crop.top, crop.right, crop.bottom),
            (0.0, 0.0, 1.0, 1.0)
        );
        assert_eq!(
            (wide.left, wide.top, wide.right, wide.bottom),
            (0, 225, 1600, 675)
        );
        let (_, portrait) = compute_fit_rects(900, 1600, 1600, 1600, FitMode::Fit);
        assert_eq!(
            (portrait.left, portrait.top, portrait.right, portrait.bottom),
            (350, 0, 1250, 1600)
        );
    }

    #[test]
    fn stretch_uses_both_full_rectangles() {
        let (crop, target) = compute_fit_rects(900, 1600, 3440, 1440, FitMode::Stretch);
        assert_eq!(
            (crop.left, crop.top, crop.right, crop.bottom),
            (0.0, 0.0, 1.0, 1.0)
        );
        assert_eq!(
            (target.left, target.top, target.right, target.bottom),
            (0, 0, 3440, 1440)
        );
    }

    #[test]
    fn scrim_math_clamps_opacity_detaches_at_zero_and_scales_safely() {
        assert_eq!(scrim_opacity(0.0), 0.0);
        assert_eq!(scrim_opacity(-0.5), 0.0);
        assert_eq!(scrim_opacity(f32::NAN), 0.0);
        assert_eq!(scrim_opacity(0.4), 0.4);
        assert_eq!(scrim_opacity(1.2), 0.75);

        assert!(!scrim_is_active(0.0));
        assert!(!scrim_is_active(0.0001));
        assert!(!scrim_is_active(f32::NAN));
        assert!(scrim_is_active(0.01));
        assert!(scrim_is_active(0.75));

        assert_eq!(scrim_scale_for_bounds(0, 0), (1.0, 1.0));
        assert_eq!(scrim_scale_for_bounds(3840, 2160), (3840.0, 2160.0));
    }
}
