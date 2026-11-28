//! Windows OpenGL backend for textured 3D scenes.
//!
//! The caller owns the window and describes the camera, geometry, and
//! materials. The backend manages the context and texture resources.
use crate::mesh::Mesh;
use std::{cell::Cell, ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

type Handle = *mut c_void;
#[repr(C)]
struct PixelFormat {
    size: u16,
    version: u16,
    flags: u32,
    pixel_type: u8,
    color_bits: u8,
    red_bits: u8,
    red_shift: u8,
    green_bits: u8,
    green_shift: u8,
    blue_bits: u8,
    blue_shift: u8,
    alpha_bits: u8,
    alpha_shift: u8,
    accum_bits: u8,
    accum_red: u8,
    accum_green: u8,
    accum_blue: u8,
    accum_alpha: u8,
    depth: u8,
    stencil: u8,
    aux: u8,
    layer: u8,
    reserved: u8,
    layer_mask: u32,
    visible_mask: u32,
    damage_mask: u32,
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn ChoosePixelFormat(dc: Handle, p: *const PixelFormat) -> i32;
    fn SetPixelFormat(dc: Handle, n: i32, p: *const PixelFormat) -> i32;
    fn SwapBuffers(dc: Handle) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
}
#[link(name = "opengl32")]
unsafe extern "system" {
    fn wglCreateContext(dc: Handle) -> Handle;
    fn wglGetCurrentContext() -> Handle;
    fn wglMakeCurrent(dc: Handle, context: Handle) -> i32;
    fn wglDeleteContext(context: Handle) -> i32;
    fn wglGetProcAddress(name: *const u8) -> *mut c_void;
    fn glGetError() -> u32;
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
    fn glEnable(flag: u32);
    fn glBlendFunc(a: u32, b: u32);
    fn glMatrixMode(mode: u32);
    fn glLoadIdentity();
    fn glFrustum(l: f64, r: f64, b: f64, t: f64, n: f64, f: f64);
    fn glRotatef(angle: f32, x: f32, y: f32, z: f32);
    fn glTranslatef(x: f32, y: f32, z: f32);
    fn glPushMatrix();
    fn glPopMatrix();
    fn glBegin(mode: u32);
    fn glEnd();
    fn glVertex3f(x: f32, y: f32, z: f32);
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glTexCoord2f(u: f32, v: f32);
    fn glGenTextures(n: i32, t: *mut u32);
    fn glDeleteTextures(n: i32, t: *const u32);
    fn glBindTexture(target: u32, id: u32);
    fn glTexParameteri(target: u32, name: u32, value: i32);
    fn glTexImage2D(
        target: u32,
        level: i32,
        internal: i32,
        w: i32,
        h: i32,
        border: i32,
        format: u32,
        kind: u32,
        data: *const c_void,
    );
    fn glFinish();
}
#[repr(C)]
struct GdiStartup {
    version: u32,
    callback: *mut c_void,
    suppress_thread: i32,
    suppress_codecs: i32,
}
#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, config: *const GdiStartup, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipLoadImageFromFile(path: *const u16, image: *mut Handle) -> i32;
    fn GdipGetImageWidth(image: Handle, w: *mut u32) -> i32;
    fn GdipGetImageHeight(image: Handle, h: *mut u32) -> i32;
    fn GdipBitmapGetPixel(image: Handle, x: i32, y: i32, color: *mut u32) -> i32;
    fn GdipDisposeImage(image: Handle) -> i32;
}

const TEXTURE_2D: u32 = 0x0DE1;
const COLOR_AND_DEPTH_BUFFERS: u32 = 0x4100;
const PROJECTION: u32 = 0x1701;
const MODEL_VIEW: u32 = 0x1700;
const TRIANGLES: u32 = 0x0004;
const QUADS: u32 = 0x0007;
const PIXEL_FORMAT_FLAGS: u32 = 0x25; // Draw to a window, support OpenGL, double buffer.

struct GdiPlus(usize);

impl GdiPlus {
    fn new() -> Result<Self, String> {
        let mut token = 0;
        let config = GdiStartup {
            version: 1,
            callback: null_mut(),
            suppress_thread: 0,
            suppress_codecs: 0,
        };
        let status = unsafe { GdiplusStartup(&mut token, &config, null_mut()) };
        if status != 0 {
            return Err(format!("GDI+ initialization failed (status {status})"));
        }
        Ok(Self(token))
    }
}

impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) };
    }
}

struct Bitmap(Handle);

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.0) };
    }
}

/// A texture loaded by one graphics context. Keep the context alive while using it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextureId {
    owner: Handle,
    index: usize,
}

/// Centered perspective projection. The horizontal extent follows the viewport aspect ratio.
#[derive(Clone, Copy, Debug)]
pub struct Perspective {
    pub half_height_at_near: f64,
    pub near: f64,
    pub far: f64,
}

/// Transform operations applied in the given order.
#[derive(Clone, Copy, Debug)]
pub enum Transform {
    Translate([f32; 3]),
    Rotate { degrees: f32, axis: [f32; 3] },
}

impl Transform {
    fn apply(self) {
        unsafe {
            match self {
                Self::Translate([x, y, z]) => glTranslatef(x, y, z),
                Self::Rotate {
                    degrees,
                    axis: [x, y, z],
                } => glRotatef(degrees, x, y, z),
            }
        }
    }
}

/// An OpenGL context and its textures, bound to a single Win32 window.
pub struct Graphics {
    hwnd: Handle,
    dc: Handle,
    context: Handle,
    textures: Vec<u32>,
    frame_active: Cell<bool>,
    _gdiplus: GdiPlus,
}

impl Graphics {
    /// Block until submitted graphics work completes. Intended for profiling only.
    pub fn finish_gpu(&self) {
        let _ = self.make_current();
        unsafe { glFinish() };
    }
    /// Create a double-buffered graphics context. This sets the window's pixel format.
    ///
    /// # Safety
    ///
    /// The caller must pass a valid HWND whose window class uses a private
    /// device context (`CS_OWNDC`) and for which the pixel format has not been
    /// set. The window must remain alive until the graphics context is dropped.
    /// Create, use, and drop this object on the thread that owns the window.
    pub unsafe fn new(hwnd: *mut c_void) -> Result<Self, String> {
        let gdiplus = GdiPlus::new()?;
        unsafe {
            let dc = GetDC(hwnd);
            if dc.is_null() {
                return Err("OpenGL window DC failed".into());
            }
            let mut format: PixelFormat = std::mem::zeroed();
            format.size = std::mem::size_of::<PixelFormat>() as u16;
            format.version = 1;
            format.flags = PIXEL_FORMAT_FLAGS;
            format.color_bits = 32;
            format.depth = 24;
            let chosen = ChoosePixelFormat(dc, &format);
            if chosen == 0 || SetPixelFormat(dc, chosen, &format) == 0 {
                ReleaseDC(hwnd, dc);
                return Err("OpenGL pixel format failed".into());
            }
            let context = wglCreateContext(dc);
            if context.is_null() || wglMakeCurrent(dc, context) == 0 {
                if !context.is_null() {
                    wglDeleteContext(context);
                }
                ReleaseDC(hwnd, dc);
                return Err("OpenGL context creation failed".into());
            }
            glEnable(0x0B71); // Depth test
            glEnable(TEXTURE_2D);
            glEnable(0x0BE2); // Blending
            glBlendFunc(0x0302, 0x0303); // Source alpha, one minus source alpha
            let vsync = std::env::var("RETROCYCLES_VSYNC")
                .ok()
                .is_some_and(|value| matches!(value.as_str(), "1" | "true" | "on"));
            type SwapInterval = unsafe extern "system" fn(i32) -> i32;
            let address = wglGetProcAddress(c"wglSwapIntervalEXT".as_ptr().cast());
            if !address.is_null() {
                let set_swap_interval: SwapInterval = std::mem::transmute(address);
                if set_swap_interval(i32::from(vsync)) == 0 {
                    return Err("Could not configure the OpenGL swap interval".into());
                }
            } else if vsync {
                return Err("V-Sync was requested but WGL_EXT_swap_control is unavailable".into());
            }
            Ok(Self {
                hwnd,
                dc,
                context,
                textures: Vec::new(),
                frame_active: Cell::new(false),
                _gdiplus: gdiplus,
            })
        }
    }

    fn make_current(&self) -> Result<(), String> {
        if unsafe {
            wglGetCurrentContext() == self.context || wglMakeCurrent(self.dc, self.context) != 0
        } {
            Ok(())
        } else {
            Err("Could not activate OpenGL context".into())
        }
    }

    /// Load an RGBA texture with linear filtering. Texture coordinates start at
    /// the lower left of the image.
    pub fn load_texture(&mut self, path: &Path) -> Result<TextureId, String> {
        let mut path_wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        if path_wide.contains(&0) {
            return Err(format!("Invalid texture path: {}", path.display()));
        }
        path_wide.push(0);
        let mut image = null_mut();
        if unsafe { GdipLoadImageFromFile(path_wide.as_ptr(), &mut image) } != 0 || image.is_null()
        {
            return Err(format!("Texture load failed: {}", path.display()));
        }
        let image = Bitmap(image);
        let (mut width, mut height) = (0, 0);
        unsafe {
            if GdipGetImageWidth(image.0, &mut width) != 0
                || GdipGetImageHeight(image.0, &mut height) != 0
                || !(1..=4096).contains(&width)
                || !(1..=4096).contains(&height)
            {
                return Err(format!("Invalid texture dimensions: {}", path.display()));
            }
        }
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in (0..height).rev() {
            for x in 0..width {
                let mut color = 0u32;
                if unsafe { GdipBitmapGetPixel(image.0, x as i32, y as i32, &mut color) } != 0 {
                    return Err(format!(
                        "Could not decode texture pixels: {}",
                        path.display()
                    ));
                }
                let [alpha, red, green, blue] = color.to_be_bytes();
                pixels.extend_from_slice(&[red, green, blue, alpha]);
            }
        }
        self.make_current()?;
        let mut texture = 0;
        unsafe {
            glGenTextures(1, &mut texture);
            if texture == 0 {
                return Err("OpenGL texture allocation failed".into());
            }
            glBindTexture(TEXTURE_2D, texture);
            glTexParameteri(TEXTURE_2D, 0x2801, 0x2601);
            glTexParameteri(TEXTURE_2D, 0x2800, 0x2601);
            glTexImage2D(
                TEXTURE_2D,
                0,
                0x1908,
                width as i32,
                height as i32,
                0,
                0x1908,
                0x1401,
                pixels.as_ptr().cast(),
            );
            let status = glGetError();
            if status != 0 {
                glDeleteTextures(1, &texture);
                return Err(format!(
                    "Texture upload failed for {} (GL error {status:#x})",
                    path.display()
                ));
            }
        }
        let id = TextureId {
            owner: self.context,
            index: self.textures.len(),
        };
        self.textures.push(texture);
        Ok(id)
    }

    /// Clear the color and depth buffers, configure the viewport, and apply the camera transform.
    pub fn begin_frame(
        &self,
        dimensions: [i32; 2],
        clear: [f32; 4],
        projection: Perspective,
        camera: &[Transform],
    ) -> Result<Frame<'_>, String> {
        let [width, height] = dimensions;
        let Perspective {
            half_height_at_near,
            near,
            far,
        } = projection;
        if width <= 0 || height <= 0 {
            return Err("Viewport dimensions must be positive".into());
        }
        if ![half_height_at_near, near, far]
            .into_iter()
            .all(f64::is_finite)
            || half_height_at_near <= 0.0
            || near <= 0.0
            || far <= near
        {
            return Err("Invalid perspective projection".into());
        }
        if self.frame_active.get() {
            return Err("A frame is already active".into());
        }
        self.make_current()?;
        let half_width = half_height_at_near * (f64::from(width) / f64::from(height));
        let [red, green, blue, alpha] = clear;
        unsafe {
            glViewport(0, 0, width, height);
            glClearColor(red, green, blue, alpha);
            glClear(COLOR_AND_DEPTH_BUFFERS);
            glMatrixMode(PROJECTION);
            glLoadIdentity();
            glFrustum(
                -half_width,
                half_width,
                -half_height_at_near,
                half_height_at_near,
                near,
                far,
            );
            glMatrixMode(MODEL_VIEW);
            glLoadIdentity();
        }
        for operation in camera {
            operation.apply();
        }
        self.frame_active.set(true);
        Ok(Frame { graphics: self })
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            if wglGetCurrentContext() == self.context {
                wglMakeCurrent(null_mut(), null_mut());
            }
            // Destroying the context also releases its texture objects.
            wglDeleteContext(self.context);
            ReleaseDC(self.hwnd, self.dc);
        }
    }
}

/// Draw commands for the active frame.
pub struct Frame<'a> {
    graphics: &'a Graphics,
}

impl Frame<'_> {
    fn material(
        &self,
        texture: TextureId,
        [red, green, blue, alpha]: [f32; 4],
    ) -> Result<(), String> {
        let id = self
            .graphics
            .textures
            .get(texture.index)
            .filter(|_| texture.owner == self.graphics.context)
            .ok_or("Texture does not belong to the graphics context")?;
        self.graphics.make_current()?;
        unsafe {
            glBindTexture(TEXTURE_2D, *id);
            glColor4f(red, green, blue, alpha);
        }
        Ok(())
    }

    /// Draw a four-sided polygon with one UV pair per corner.
    pub fn draw_quad(
        &self,
        texture: TextureId,
        color: [f32; 4],
        positions: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
    ) -> Result<(), String> {
        self.material(texture, color)?;
        unsafe {
            glBegin(QUADS);
            for ([x, y, z], [u, v]) in positions.into_iter().zip(uv) {
                glTexCoord2f(u, v);
                glVertex3f(x, y, z);
            }
            glEnd();
        }
        Ok(())
    }

    /// Draw a loaded triangle mesh using a model transform. Unmapped vertices
    /// use planar texture coordinates projected along the Y axis.
    pub fn draw_mesh(
        &self,
        mesh: &Mesh,
        texture: TextureId,
        color: [f32; 4],
        transform: &[Transform],
    ) -> Result<(), String> {
        self.material(texture, color)?;
        unsafe {
            glPushMatrix();
            for operation in transform {
                operation.apply();
            }
            glBegin(TRIANGLES);
            for triangle in &mesh.triangles {
                for vertex in triangle {
                    let [x, y, z] = vertex.position;
                    let [u, v] = vertex.uv.unwrap_or([x * 0.25 + 0.5, z * 0.5]);
                    glTexCoord2f(u, v);
                    glVertex3f(x, y, z);
                }
            }
            glEnd();
            glPopMatrix();
        }
        Ok(())
    }

    /// Display the completed back buffer.
    pub fn present(self) -> Result<(), String> {
        self.graphics.make_current()?;
        if unsafe { SwapBuffers(self.graphics.dc) } == 0 {
            return Err("OpenGL buffer swap failed".into());
        }
        Ok(())
    }
}

impl Drop for Frame<'_> {
    fn drop(&mut self) {
        self.graphics.frame_active.set(false);
    }
}
