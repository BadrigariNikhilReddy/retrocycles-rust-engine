//! Win32 window ownership and input collection for a continuous render loop.

#![cfg(windows)]

use crate::input::DigitalInput;
use std::cell::{Cell, RefCell, RefMut};
use std::ffi::c_void;
use std::io;
use std::mem::MaybeUninit;
use std::ptr::{NonNull, null, null_mut};
use std::sync::OnceLock;

type Handle = *mut c_void;
type WParam = usize;
type LParam = isize;

const CLASS_NAME: &str = "ArenaEngine.Win32Window";
const CS_OWNDC: u32 = 0x0020;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const SW_SHOW: i32 = 5;
const IDC_ARROW: *const u16 = 32512_usize as *const u16;
const GWLP_USERDATA: i32 = -21;
const PM_REMOVE: u32 = 1;
const WM_DESTROY: u32 = 0x0002;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_QUIT: u32 = 0x0012;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_CANCELMODE: u32 = 0x001F;
const WM_NCCREATE: u32 = 0x0081;
const WM_NCDESTROY: u32 = 0x0082;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const PREVIOUSLY_PRESSED: LParam = 1 << 30;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Message {
    hwnd: Handle,
    message: u32,
    wparam: WParam,
    lparam: LParam,
    time: u32,
    point: Point,
    private: u32,
}

#[repr(C)]
struct WindowClass {
    style: u32,
    proc: unsafe extern "system" fn(Handle, u32, WParam, LParam) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        create_params: *mut c_void,
    ) -> Handle;
    fn DefWindowProcW(hwnd: Handle, message: u32, wparam: WParam, lparam: LParam) -> isize;
    fn AdjustWindowRect(rect: *mut Rect, style: u32, menu: i32) -> i32;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn ShowWindow(hwnd: Handle, command: i32) -> i32;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn GetClientRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn SetWindowTextW(hwnd: Handle, title: *const u16) -> i32;
    fn ValidateRect(hwnd: Handle, rect: *const Rect) -> i32;
    fn PeekMessageW(message: *mut Message, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;

    #[cfg_attr(target_pointer_width = "32", link_name = "SetWindowLongW")]
    fn SetWindowLongPtrW(hwnd: Handle, index: i32, value: isize) -> isize;
    #[cfg_attr(target_pointer_width = "32", link_name = "GetWindowLongW")]
    fn GetWindowLongPtrW(hwnd: Handle, index: i32) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}

enum KeyEvent {
    Press(i32, bool),
    Release(i32),
    Clear,
}

#[derive(Default)]
struct WindowState {
    input: RefCell<DigitalInput<i32>>,
    key_events: RefCell<Vec<KeyEvent>>,
    close_requested: Cell<bool>,
    destroyed: Cell<bool>,
}

impl WindowState {
    fn flush_keys(&self) {
        // No callbacks run while applying these events. If an input guard
        // already exists, retain the events until that guard is released.
        let Ok(mut input) = self.input.try_borrow_mut() else {
            return;
        };
        for event in self.key_events.borrow_mut().drain(..) {
            match event {
                KeyEvent::Press(key, repeat) => input.press(key, repeat),
                KeyEvent::Release(key) => input.release(key),
                KeyEvent::Clear => input.clear(),
            }
        }
    }
}

thread_local! {
    static THREAD_QUIT: Cell<bool> = const { Cell::new(false) };
}

/// A window owned by the thread that created it. Keep it alive until after
/// destroying any rendering context that uses its native handle.
pub struct Window {
    hwnd: Handle,
    state: NonNull<WindowState>,
}

impl Window {
    /// Open a resizable window with the requested initial client dimensions.
    pub fn new(title: &str, width: i32, height: i32) -> io::Result<Self> {
        if width <= 0 || height <= 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "window dimensions must be positive",
            ));
        }
        let title = wide(title)?;
        let instance = unsafe { GetModuleHandleW(null()) };
        if instance.is_null() {
            return Err(io::Error::last_os_error());
        }
        let class_name: Vec<u16> = CLASS_NAME.encode_utf16().chain([0]).collect();
        register_class(instance, &class_name)?;
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        if unsafe { AdjustWindowRect(&mut rect, WS_OVERLAPPEDWINDOW, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let width = dimension(rect.right, rect.left)?;
        let height = dimension(rect.bottom, rect.top)?;
        let state = NonNull::from(Box::leak(Box::<WindowState>::default()));
        // The state remains at this address for the entire HWND lifetime.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                width,
                height,
                null_mut(),
                null_mut(),
                instance,
                state.as_ptr().cast(),
            )
        };
        if hwnd.is_null() {
            let error = io::Error::last_os_error();
            unsafe { drop(Box::from_raw(state.as_ptr())) };
            return Err(error);
        }
        unsafe { ShowWindow(hwnd, SW_SHOW) };
        Ok(Self { hwnd, state })
    }

    pub fn raw_handle(&self) -> *mut c_void {
        self.hwnd
    }

    /// Dispatch pending messages on the owning thread. A close request makes
    /// this return false while keeping the HWND alive for renderer teardown.
    pub fn poll(&self) -> bool {
        let state = self.state();
        if !state.close_requested.get() && !THREAD_QUIT.get() {
            // Zero any reserved members that Win32 might leave unwritten.
            let mut message = MaybeUninit::<Message>::zeroed();
            while unsafe { PeekMessageW(message.as_mut_ptr(), null_mut(), 0, 0, PM_REMOVE) } != 0 {
                let message = unsafe { message.assume_init_ref() };
                if message.message == WM_QUIT {
                    THREAD_QUIT.set(true);
                    break;
                }
                unsafe {
                    TranslateMessage(message);
                    DispatchMessageW(message);
                }
                if state.close_requested.get() {
                    break;
                }
            }
        }
        state.flush_keys();
        !state.close_requested.get() && !THREAD_QUIT.get()
    }

    pub fn client_size(&self) -> (i32, i32) {
        if self.state().destroyed.get() {
            return (0, 0);
        }
        let mut rect = MaybeUninit::<Rect>::uninit();
        if unsafe { GetClientRect(self.hwnd, rect.as_mut_ptr()) } == 0 {
            return (0, 0);
        }
        let rect = unsafe { rect.assume_init() };
        (rect.right - rect.left, rect.bottom - rect.top)
    }

    pub fn set_title(&self, title: &str) -> io::Result<()> {
        self.check_alive()?;
        let title = wide(title)?;
        if unsafe { SetWindowTextW(self.hwnd, title.as_ptr()) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Borrow keyboard state keyed by Win32 virtual-key codes.
    pub fn input(&self) -> RefMut<'_, DigitalInput<i32>> {
        let state = self.state();
        state.flush_keys();
        state.input.borrow_mut()
    }

    fn state(&self) -> &WindowState {
        // This allocation is owned by Window until Drop.
        unsafe { self.state.as_ref() }
    }

    fn check_alive(&self) -> io::Result<()> {
        if self.state().destroyed.get() {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "window is destroyed",
            ))
        } else {
            Ok(())
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        if !self.state().destroyed.get() {
            // Clear userdata before releasing its backing allocation. This
            // also protects against a window externally marked for teardown.
            unsafe {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
            }
        }
        unsafe { drop(Box::from_raw(self.state.as_ptr())) };
    }
}

fn wide(text: &str) -> io::Result<Vec<u16>> {
    if text.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "embedded NUL in window title",
        ));
    }
    Ok(text.encode_utf16().chain([0]).collect())
}

fn dimension(high: i32, low: i32) -> io::Result<i32> {
    high.checked_sub(low)
        .filter(|&size| size > 0)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "window dimensions are out of range",
            )
        })
}

fn register_class(instance: Handle, class_name: &[u16]) -> io::Result<()> {
    static REGISTERED: OnceLock<Result<(), i32>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let class = WindowClass {
                // Keep a private device context for the renderer's lifetime.
                style: CS_OWNDC,
                proc: window_proc,
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: null_mut(),
                cursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
                background: null_mut(),
                menu_name: null(),
                class_name: class_name.as_ptr(),
            };
            if unsafe { RegisterClassW(&class) } != 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error().raw_os_error().unwrap_or(1))
            }
        })
        .map_err(io::Error::from_raw_os_error)
}

unsafe extern "system" fn window_proc(
    hwnd: Handle,
    message: u32,
    wparam: WParam,
    lparam: LParam,
) -> isize {
    if message == WM_NCCREATE {
        if lparam == 0 {
            return 0;
        }
        // lpCreateParams is the first field of Win32's CREATESTRUCTW.
        let state = unsafe { (lparam as *const *mut WindowState).read() };
        if state.is_null() {
            return 0;
        }
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize) };
        if unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } != state as isize {
            return 0;
        }
    }
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    // Only the creating thread can destroy the HWND. Window clears this
    // pointer before freeing the box, so native messages never outlive it.
    if let Some(state) = unsafe { state.as_ref() } {
        match message {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                unsafe { ValidateRect(hwnd, null()) };
                return 0;
            }
            WM_CLOSE => {
                state.close_requested.set(true);
                return 0;
            }
            WM_DESTROY => state.close_requested.set(true),
            WM_NCDESTROY => {
                state.destroyed.set(true);
                state.close_requested.set(true);
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                state.key_events.borrow_mut().push(KeyEvent::Press(
                    wparam as i32,
                    lparam & PREVIOUSLY_PRESSED != 0,
                ));
                if message == WM_KEYDOWN {
                    return 0;
                }
            }
            WM_KEYUP | WM_SYSKEYUP => {
                state
                    .key_events
                    .borrow_mut()
                    .push(KeyEvent::Release(wparam as i32));
            }
            WM_KILLFOCUS | WM_CANCELMODE => state.key_events.borrow_mut().push(KeyEvent::Clear),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::{KeyEvent, WindowState};

    #[test]
    fn defers_key_delivery_during_a_borrow_and_keeps_focus_clear_in_order() {
        let state = WindowState::default();
        let guard = state.input.borrow_mut();
        state.key_events.borrow_mut().extend([
            KeyEvent::Press(1, false),
            KeyEvent::Clear,
            KeyEvent::Press(2, false),
            KeyEvent::Release(2),
            KeyEvent::Press(3, false),
            KeyEvent::Press(3, true),
        ]);
        state.flush_keys();
        assert_eq!(guard.peek_press(), None);
        drop(guard);

        state.flush_keys();
        let mut input = state.input.borrow_mut();
        assert_eq!(input.pop_press(), Some(2));
        assert_eq!(input.pop_press(), Some(3));
        assert_eq!(input.pop_press(), None);
        assert!(!input.is_held(2));
        assert!(input.is_held(3));
    }
}
