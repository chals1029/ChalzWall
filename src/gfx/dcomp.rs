use windows::core::{s, w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1Geometry, ID2D1GradientStopCollection, ID2D1LinearGradientBrush,
    ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum FontWeight {
    Normal,
    SemiBold,
    Bold,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Shared GPU graphics context for the lazy UI window (dropped completely when closed).
pub struct GfxContext {
    pub d3d_device: ID3D11Device,
    pub dxgi_factory: IDXGIFactory2,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub dcomp_device: IDCompositionDevice,
    pub dwrite: IDWriteFactory,
    pub wic: IWICImagingFactory,
}

impl GfxContext {
    pub fn new() -> Result<Self> {
        unsafe {
            let mut d3d_device = None;
            let feature_levels = [D3D_FEATURE_LEVEL_11_0];
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            )?;
            let d3d_device = d3d_device.unwrap();
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = adapter.GetParent()?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi_device)?;
            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;

            Ok(Self {
                d3d_device,
                dxgi_factory,
                d2d_factory,
                d2d_device,
                dcomp_device,
                dwrite,
                wic,
            })
        }
    }

    /// Asks DXGI to release temporary GPU/staging allocations.
    pub fn trim(&self) {
        unsafe {
            if let Ok(dxgi3) = self.d3d_device.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
            }
            let _ = self.dcomp_device.Commit();
        }
    }

    pub fn create_ui_text_format(
        &self,
        family: &str,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextFormat> {
        let wide_family = wide_null(family);
        unsafe {
            let fmt = self.dwrite.CreateTextFormat(
                PCWSTR(wide_family.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            if let Ok(ellipsis) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                let _ = fmt.SetTrimming(&trimming, &ellipsis);
            }
            Ok(fmt)
        }
    }

    #[allow(dead_code)]
    pub fn create_text_format(
        &self,
        size: f32,
        weight: FontWeight,
        align: TextAlign,
        wrap: bool,
    ) -> Result<IDWriteTextFormat> {
        unsafe {
            let dw_weight: DWRITE_FONT_WEIGHT = match weight {
                FontWeight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
                FontWeight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
                FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
            };
            let fmt = self.dwrite.CreateTextFormat(
                w!("Segoe UI Variable Display"),
                None,
                dw_weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            let ta = match align {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            fmt.SetTextAlignment(ta)?;
            fmt.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            })?;
            fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let ellipsis = self.dwrite.CreateEllipsisTrimmingSign(&fmt)?;
            fmt.SetTrimming(&trimming, &ellipsis)?;
            Ok(fmt)
        }
    }

    /// Decodes an in-memory PNG/JPEG/ICO byte slice directly into a GPU `ID2D1Bitmap1`.
    pub fn load_bitmap_from_bytes(
        &self,
        dc: &ID2D1DeviceContext,
        bytes: &[u8],
    ) -> Result<ID2D1Bitmap1> {
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = self.wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            dc.CreateBitmapFromWicBitmap(&converter, None)
        }
    }

    /// Creates a GPU `ID2D1Bitmap1` from raw premultiplied BGRA pixels.
    pub fn load_bitmap_from_bgra(
        &self,
        dc: &ID2D1DeviceContext,
        width: u32,
        height: u32,
        bgra: &[u8],
    ) -> Result<ID2D1Bitmap1> {
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            dc.CreateBitmap(
                D2D_SIZE_U { width, height },
                Some(bgra.as_ptr() as *const _),
                width * 4,
                &props,
            )
        }
    }
}

/// Hardware-accelerated DirectComposition surface bound to a `WS_EX_NOREDIRECTIONBITMAP` HWND.
pub struct CompositionSurface {
    #[allow(dead_code)]
    pub width: u32,
    #[allow(dead_code)]
    pub height: u32,
    pub dpi_scale: f32,
    pub swapchain: IDXGISwapChain1,
    pub dc: ID2D1DeviceContext,
    d2d_factory: ID2D1Factory1,
    solid_brush: ID2D1SolidColorBrush,
    pub _target: IDCompositionTarget,
    pub _visual: IDCompositionVisual,
    target_bound: bool,
}

impl CompositionSurface {
    pub fn new(
        gfx: &GfxContext,
        hwnd: HWND,
        width: u32,
        height: u32,
        dpi_scale: f32,
    ) -> Result<Self> {
        let width = width.max(2);
        let height = height.max(2);
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swapchain = gfx.dxgi_factory.CreateSwapChainForComposition(
                &gfx.d3d_device,
                &desc,
                None,
            )?;

            let dc = gfx
                .d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetDpi(96.0 * dpi_scale, 96.0 * dpi_scale);

            let white = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let solid_brush = dc.CreateSolidColorBrush(&white, None)?;

            let target = gfx.dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let visual = gfx.dcomp_device.CreateVisual()?;
            visual.SetContent(&swapchain)?;
            target.SetRoot(&visual)?;
            gfx.dcomp_device.Commit()?;

            let mut surface = Self {
                width,
                height,
                dpi_scale,
                swapchain,
                dc,
                d2d_factory: gfx.d2d_factory.clone(),
                solid_brush,
                _target: target,
                _visual: visual,
                target_bound: false,
            };
            surface.bind_backbuffer_for(&surface.swapchain.clone(), dpi_scale)?;
            surface.target_bound = true;
            Ok(surface)
        }
    }

    fn bind_backbuffer_for(&self, swapchain: &IDXGISwapChain1, dpi_scale: f32) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = swapchain.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * dpi_scale,
                dpiY: 96.0 * dpi_scale,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = self.dc.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.dc.SetTarget(&bitmap);
            Ok(())
        }
    }

    pub fn resize(
        &mut self,
        gfx: &GfxContext,
        width: u32,
        height: u32,
        dpi_scale: f32,
    ) -> Result<()> {
        let width = width.max(2);
        let height = height.max(2);
        let current_matches = unsafe {
            self.swapchain
                .GetDesc1()
                .is_ok_and(|desc| desc.Width == width && desc.Height == height)
        };
        if current_matches
            && self.target_bound
            && self.width == width
            && self.height == height
            && (self.dpi_scale - dpi_scale).abs() < 0.001
        {
            return Ok(());
        }
        unsafe {
            self.dc.SetTarget(None);
            self.target_bound = false;
            self.dc.SetDpi(96.0 * dpi_scale, 96.0 * dpi_scale);
            let resized = self
                .swapchain
                .ResizeBuffers(
                    2,
                    width,
                    height,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    Default::default(),
                )
                .and_then(|()| self.bind_backbuffer_for(&self.swapchain, dpi_scale));
            if resized.is_ok() {
                self.width = width;
                self.height = height;
                self.dpi_scale = dpi_scale;
                self.target_bound = true;
                return Ok(());
            }

            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let recreated = gfx
                .dxgi_factory
                .CreateSwapChainForComposition(&gfx.d3d_device, &desc, None)
                .and_then(|new_swapchain| {
                    self.bind_backbuffer_for(&new_swapchain, dpi_scale)?;
                    self._visual.SetContent(&new_swapchain)?;
                    gfx.dcomp_device.Commit()?;
                    self.swapchain = new_swapchain;
                    Ok(())
                });
            match recreated {
                Ok(()) => {
                    self.width = width;
                    self.height = height;
                    self.dpi_scale = dpi_scale;
                    self.target_bound = true;
                    Ok(())
                }
                Err(err) => {
                    self.dc.SetDpi(96.0 * self.dpi_scale, 96.0 * self.dpi_scale);
                    if self
                        .bind_backbuffer_for(&self.swapchain, self.dpi_scale)
                        .is_ok()
                    {
                        self.target_bound = true;
                        if let Ok(desc) = self.swapchain.GetDesc1() {
                            self.width = desc.Width;
                            self.height = desc.Height;
                        }
                    }
                    Err(err)
                }
            }
        }
    }

    pub fn load_bitmap_from_bytes(&self, gfx: &GfxContext, bytes: &[u8]) -> Result<ID2D1Bitmap1> {
        gfx.load_bitmap_from_bytes(&self.dc, bytes)
    }

    pub fn load_bitmap_from_bgra(
        &self,
        gfx: &GfxContext,
        width: u32,
        height: u32,
        bgra: &[u8],
    ) -> Result<ID2D1Bitmap1> {
        gfx.load_bitmap_from_bgra(&self.dc, width, height, bgra)
    }

    pub fn ensure_bound(&mut self) -> bool {
        if self.target_bound {
            return true;
        }
        unsafe {
            self.dc.SetDpi(96.0 * self.dpi_scale, 96.0 * self.dpi_scale);
            if self
                .bind_backbuffer_for(&self.swapchain, self.dpi_scale)
                .is_ok()
            {
                self.target_bound = true;
                if let Ok(desc) = self.swapchain.GetDesc1() {
                    self.width = desc.Width;
                    self.height = desc.Height;
                }
                return true;
            }
        }
        false
    }

    pub fn begin_draw(&mut self) -> std::result::Result<(), String> {
        if !self.ensure_bound() {
            return Err("Backbuffer target is not bound".to_string());
        }
        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
        Ok(())
    }

    pub fn end_draw(&mut self) -> std::result::Result<(), String> {
        unsafe {
            let end_res = self.dc.EndDraw(None, None);
            if let Err(err) = end_res {
                self.target_bound = false;
                return Err(format!("EndDraw failed: {err}"));
            }
            let hr = self.swapchain.Present(1, Default::default());
            if let Err(err) = hr.ok() {
                self.target_bound = false;
                return Err(format!("Present failed: {err}"));
            }
        }
        Ok(())
    }

    pub fn brush(&self, r: f32, g: f32, b: f32, a: f32) -> Option<ID2D1SolidColorBrush> {
        unsafe {
            self.solid_brush.SetColor(&D2D1_COLOR_F { r, g, b, a });
        }
        Some(self.solid_brush.clone())
    }

    /// Draws a Smoked Black Glass rounded surface with optional soft shadow and hairline silver rim.
    #[allow(dead_code)]
    pub fn draw_smoked_glass(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        opacity: f32,
        draw_shadow: bool,
    ) {
        unsafe {
            if draw_shadow {
                for i in (1..=4).rev() {
                    let spread = i as f32 * 2.8;
                    let y_off = i as f32 * 1.4;
                    let alpha = 0.085 * (5 - i) as f32 / 4.0;
                    if let Some(sb) = self.brush(0.0, 0.0, 0.0, alpha) {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: rect.left - spread,
                                top: rect.top - spread * 0.4 + y_off,
                                right: rect.right + spread,
                                bottom: rect.bottom + spread + y_off,
                            },
                            radiusX: radius + spread * 0.6,
                            radiusY: radius + spread * 0.6,
                        };
                        self.dc.FillRoundedRectangle(&rr, &sb);
                    }
                }
            }

            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };

            if let Some(fill) = self.brush(0.055, 0.058, 0.064, opacity.clamp(0.15, 0.96)) {
                self.dc.FillRoundedRectangle(&rr, &fill);
            }

            if let Some(rim) = self.brush(1.0, 1.0, 1.0, 0.14) {
                let inset = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: rect.left + 0.5,
                        top: rect.top + 0.5,
                        right: rect.right - 0.5,
                        bottom: rect.bottom - 0.5,
                    },
                    radiusX: (radius - 0.5).max(0.0),
                    radiusY: (radius - 0.5).max(0.0),
                };
                self.dc.DrawRoundedRectangle(&inset, &rim, 1.0, None);
            }
        }
    }

    pub fn fill_rounded_rect(&self, rect: D2D_RECT_F, radius: f32, rgba: (f32, f32, f32, f32)) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.dc.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    pub fn stroke_rounded_rect(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        width: f32,
        rgba: (f32, f32, f32, f32),
    ) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.dc.DrawRoundedRectangle(&rr, &b, width, None);
            }
        }
    }

    pub fn fill_ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, rgba: (f32, f32, f32, f32)) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                let el = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rx,
                    radiusY: ry,
                };
                self.dc.FillEllipse(&el, &b);
            }
        }
    }

    pub fn stroke_ellipse(
        &self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        width: f32,
        rgba: (f32, f32, f32, f32),
    ) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                let ell = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rx,
                    radiusY: ry,
                };
                self.dc.DrawEllipse(&ell, &b, width, None);
            }
        }
    }

    pub fn draw_line(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        width: f32,
        rgba: (f32, f32, f32, f32),
    ) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                self.dc.DrawLine(
                    D2D_POINT_2F { x: x0, y: y0 },
                    D2D_POINT_2F { x: x1, y: y1 },
                    &b,
                    width,
                    None,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_arc(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        start_deg: f32,
        sweep_deg: f32,
        stroke: f32,
        rgba: (f32, f32, f32, f32),
    ) {
        if radius <= 0.0 || stroke <= 0.0 || sweep_deg.abs() <= 0.001 {
            return;
        }
        if sweep_deg.abs() >= 359.99 {
            self.stroke_ellipse(cx, cy, radius, radius, stroke, rgba);
            return;
        }
        let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) else {
            return;
        };

        let start_rad = start_deg.to_radians();
        let end_rad = (start_deg + sweep_deg).to_radians();
        let start_pt = D2D_POINT_2F {
            x: cx + radius * start_rad.cos(),
            y: cy + radius * start_rad.sin(),
        };
        let end_pt = D2D_POINT_2F {
            x: cx + radius * end_rad.cos(),
            y: cy + radius * end_rad.sin(),
        };

        let arc = D2D1_ARC_SEGMENT {
            point: end_pt,
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: if sweep_deg >= 0.0 {
                D2D1_SWEEP_DIRECTION_CLOCKWISE
            } else {
                D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
            },
            arcSize: if sweep_deg.abs() > 180.0 {
                D2D1_ARC_SIZE_LARGE
            } else {
                D2D1_ARC_SIZE_SMALL
            },
        };

        let stroke_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };

        unsafe {
            let Ok(path) = self.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else {
                return;
            };
            sink.BeginFigure(start_pt, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&arc);
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                let style: Option<ID2D1StrokeStyle> = self
                    .d2d_factory
                    .CreateStrokeStyle(&stroke_props, None)
                    .ok()
                    .and_then(|s| s.cast().ok());
                self.dc.DrawGeometry(&path, &b, stroke, style.as_ref());
            }
        }
    }

    pub fn fill_triangle(
        &self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        rgba: (f32, f32, f32, f32),
    ) {
        let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) else {
            return;
        };
        unsafe {
            let Ok(path) = self.d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else {
                return;
            };
            sink.BeginFigure(D2D_POINT_2F { x: p0.0, y: p0.1 }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(D2D_POINT_2F { x: p1.0, y: p1.1 });
            sink.AddLine(D2D_POINT_2F { x: p2.0, y: p2.1 });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.dc.FillGeometry(&path, &b, None);
            }
        }
    }

    pub fn draw_speaker_icon(
        &self,
        x: f32,
        mid_y: f32,
        level: f32,
        muted: bool,
        rgba: (f32, f32, f32, f32),
    ) {
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            unsafe {
                if let Ok(path) = self.d2d_factory.CreatePathGeometry() {
                    if let Ok(sink) = path.Open() {
                        sink.BeginFigure(
                            D2D_POINT_2F { x, y: mid_y - 2.5 },
                            D2D1_FIGURE_BEGIN_FILLED,
                        );
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 3.3,
                            y: mid_y - 2.5,
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 7.7,
                            y: mid_y - 5.9,
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 8.3,
                            y: mid_y - 5.5,
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 8.3,
                            y: mid_y + 5.5,
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 7.7,
                            y: mid_y + 5.9,
                        });
                        sink.AddLine(D2D_POINT_2F {
                            x: x + 3.3,
                            y: mid_y + 2.5,
                        });
                        sink.AddLine(D2D_POINT_2F { x, y: mid_y + 2.5 });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        if sink.Close().is_ok() {
                            self.dc.FillGeometry(&path, &b, None);
                        }
                    }
                }
            }
        }

        if muted || level <= 0.005 {
            self.draw_line(x + 10.6, mid_y - 2.8, x + 15.4, mid_y + 2.8, 1.6, rgba);
            self.draw_line(x + 15.4, mid_y - 2.8, x + 10.6, mid_y + 2.8, 1.6, rgba);
        } else {
            self.draw_arc(x + 8.2, mid_y, 3.8, -42.0, 84.0, 1.5, rgba);
            if level > 0.45 {
                self.draw_arc(
                    x + 8.2,
                    mid_y,
                    6.7,
                    -46.0,
                    92.0,
                    1.5,
                    (rgba.0, rgba.1, rgba.2, rgba.3 * 0.80),
                );
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        rect: D2D_RECT_F,
        rgba: (f32, f32, f32, f32),
    ) {
        if text.is_empty() {
            return;
        }
        if let Some(b) = self.brush(rgba.0, rgba.1, rgba.2, rgba.3) {
            let wide: Vec<u16> = text.encode_utf16().collect();
            unsafe {
                self.dc.DrawText(
                    &wide,
                    fmt,
                    &rect,
                    &b,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }

    pub fn draw_bitmap(&self, bmp: &ID2D1Bitmap1, dest: D2D_RECT_F, opacity: f32) {
        unsafe {
            self.dc.DrawBitmap(
                bmp,
                Some(&dest),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
        }
    }

    pub fn push_rounded_clip(&self, rect: D2D_RECT_F, radius: f32) -> bool {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            if let Ok(geom) = self.d2d_factory.CreateRoundedRectangleGeometry(&rr) {
                let clip: ID2D1Geometry = geom.into();
                let params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect,
                    geometricMask: std::mem::ManuallyDrop::new(Some(clip)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: windows::Foundation::Numerics::Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: std::mem::ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.dc.PushLayer(&params, None);
                std::mem::ManuallyDrop::into_inner(params.geometricMask);
                return true;
            }
            false
        }
    }

    pub fn pop_rounded_clip(&self) {
        unsafe {
            self.dc.PopLayer();
        }
    }

    pub fn fill_vertical_gradient_rounded(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        top_rgba: (f32, f32, f32, f32),
        bot_rgba: (f32, f32, f32, f32),
    ) {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: top_rgba.0,
                    g: top_rgba.1,
                    b: top_rgba.2,
                    a: top_rgba.3,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F {
                    r: bot_rgba.0,
                    g: bot_rgba.1,
                    b: bot_rgba.2,
                    a: bot_rgba.3,
                },
            },
        ];
        unsafe {
            let Ok(rt): Result<ID2D1RenderTarget> = self.dc.cast() else {
                return;
            };
            let Ok(stop_collection): Result<ID2D1GradientStopCollection> =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.top,
                },
                endPoint: D2D_POINT_2F {
                    x: rect.left,
                    y: rect.bottom,
                },
            };
            let Ok(brush): Result<ID2D1LinearGradientBrush> =
                self.dc.CreateLinearGradientBrush(&props, None, &stop_collection)
            else {
                return;
            };
            if radius > 0.0 {
                let rr = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                self.dc.FillRoundedRectangle(&rr, &brush);
            } else {
                self.dc.FillRectangle(&rect, &brush);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_radial_glow(
        &self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        center_rgba: (f32, f32, f32, f32),
        edge_rgba: (f32, f32, f32, f32),
    ) {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: D2D1_COLOR_F {
                    r: center_rgba.0,
                    g: center_rgba.1,
                    b: center_rgba.2,
                    a: center_rgba.3,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.5,
                color: D2D1_COLOR_F {
                    r: (center_rgba.0 + edge_rgba.0) * 0.5,
                    g: (center_rgba.1 + edge_rgba.1) * 0.5,
                    b: (center_rgba.2 + edge_rgba.2) * 0.5,
                    a: center_rgba.3 * 0.40,
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F {
                    r: edge_rgba.0,
                    g: edge_rgba.1,
                    b: edge_rgba.2,
                    a: edge_rgba.3,
                },
            },
        ];
        unsafe {
            let Ok(rt): Result<ID2D1RenderTarget> = self.dc.cast() else {
                return;
            };
            let Ok(stop_collection): Result<ID2D1GradientStopCollection> =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F { x: cx, y: cy },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rx,
                radiusY: ry,
            };
            let Ok(brush): Result<ID2D1RadialGradientBrush> =
                self.dc.CreateRadialGradientBrush(&props, None, &stop_collection)
            else {
                return;
            };
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: rx,
                radiusY: ry,
            };
            self.dc.FillEllipse(&el, &brush);
        }
    }

    pub fn draw_bitmap_cover_rounded(
        &self,
        bmp: &ID2D1Bitmap1,
        dest: D2D_RECT_F,
        radius: f32,
        opacity: f32,
    ) {
        let bmp_size = unsafe { bmp.GetSize() };
        let bw = bmp_size.width.max(1.0);
        let bh = bmp_size.height.max(1.0);
        let dw = (dest.right - dest.left).max(1.0);
        let dh = (dest.bottom - dest.top).max(1.0);
        let src_ar = bw / bh;
        let dst_ar = dw / dh;

        let (sx, sy, cw, ch) = if src_ar > dst_ar {
            let crop_w = bh * dst_ar;
            ((bw - crop_w) * 0.5, 0.0, crop_w, bh)
        } else {
            let crop_h = bw / dst_ar;
            (0.0, (bh - crop_h) * 0.5, bw, crop_h)
        };
        let src = D2D_RECT_F {
            left: sx,
            top: sy,
            right: sx + cw,
            bottom: sy + ch,
        };

        let clipped = radius > 0.0 && self.push_rounded_clip(dest, radius);
        unsafe {
            self.dc.DrawBitmap(
                bmp,
                Some(&dest),
                opacity,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                Some(&src),
                None,
            );
        }
        if clipped {
            self.pop_rounded_clip();
        }
    }

    #[allow(dead_code)]
    pub fn draw_bitmap_rounded(
        &self,
        bmp: &ID2D1Bitmap1,
        dest: D2D_RECT_F,
        radius: f32,
        opacity: f32,
    ) {
        let clipped = radius > 0.0 && self.push_rounded_clip(dest, radius);
        self.draw_bitmap(bmp, dest, opacity);
        if clipped {
            self.pop_rounded_clip();
        }
    }

    pub fn push_axis_clip(&self, rect: D2D_RECT_F) {
        unsafe {
            self.dc
                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_axis_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }
}

/// Decodes a PNG byte slice via WIC into premultiplied BGRA pixels scaled to `target_w x target_h`.
pub fn decode_png_to_pbgra(bytes: &[u8], target_w: u32, target_h: u32) -> Result<Vec<u8>> {
    let w = target_w.max(1);
    let h = target_h.max(1);
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = wic.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnLoad,
        )?;
        let frame = decoder.GetFrame(0)?;
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let converter = wic.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let stride = w * 4;
        let mut buf = vec![0u8; (stride * h) as usize];
        converter.CopyPixels(std::ptr::null(), stride, &mut buf)?;
        Ok(buf)
    }
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    data: *mut std::ffi::c_void,
    size_of_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

fn set_window_composition_acrylic(hwnd: HWND, enabled: bool) {
    static SWCA: std::sync::OnceLock<Option<SetWindowCompositionAttributeFn>> =
        std::sync::OnceLock::new();
    let func = *SWCA.get_or_init(|| unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(user32, s!("SetWindowCompositionAttribute"))?;
        Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            SetWindowCompositionAttributeFn,
        >(proc))
    });
    let Some(swca) = func else {
        return;
    };

    let mut policy = if enabled {
        AccentPolicy {
            accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
            accent_flags: 2,
            gradient_color: 0x1010_1216,
            animation_id: 0,
        }
    } else {
        AccentPolicy {
            accent_state: 0,
            accent_flags: 0,
            gradient_color: 0,
            animation_id: 0,
        }
    };
    let mut data = WindowCompositionAttribData {
        attrib: 19, // WCA_ACCENT_POLICY
        data: (&mut policy as *mut AccentPolicy).cast(),
        size_of_data: std::mem::size_of::<AccentPolicy>(),
    };
    unsafe {
        let _ = swca(hwnd, &mut data);
    }
}

pub fn apply_dwm_acrylic(hwnd: HWND, enabled: bool) {
    unsafe {
        let backdrop_auto: i32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop_auto as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        if enabled {
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            set_window_composition_acrylic(hwnd, true);
        } else {
            set_window_composition_acrylic(hwnd, false);
            let corner = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
            let margins = MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 0,
                cyBottomHeight: 0,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        }
    }
}

pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub fn point_in_rect(px: f32, py: f32, r: D2D_RECT_F) -> bool {
    px >= r.left && px <= r.right && py >= r.top && py <= r.bottom
}

#[allow(dead_code)]
pub fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
