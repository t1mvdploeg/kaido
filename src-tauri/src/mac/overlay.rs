//! The Mac side of the Sidekicks window (and the flyout's native id): showing without focus, moving and click-through
//! on the NSWindow. `hwnd` is the NSWindow pointer (see pets::native_id). AppKit wants the main thread, and the
//! Sidekicks thread is not it, so every call hops there (run_on_main runs in place when already on it).
use dispatch2::run_on_main;
use objc2_app_kit::{NSPanel, NSScreen, NSWindow, NSWindowStyleMask};
use objc2_foundation::NSPoint;

pub struct Front { pub hwnd: isize, pub rect: [i32; 4] } // left, top, right, bottom

// shortcut: no "full screen" check here; the window has no fullScreenAuxiliary behaviour, so macOS itself keeps it out of
// a full-screen app's Space (⌃⌘F). A borderless window that merely covers the screen is not noticed; upgrade via CGWindowList.
pub fn front() -> Option<Front> { None }

fn with_window<R: Send>(hwnd: isize, f: impl FnOnce(&NSWindow) -> R + Send) -> R {
    // SAFETY: hwnd comes from WebviewWindow::ns_window() and the window lives as long as Kaido.
    run_on_main(move |_| f(unsafe { &*(hwnd as *const NSWindow) }))
}

/// Show without taking the focus: orderFrontRegardless neither activates the app nor makes the window key.
pub fn show_quietly(hwnd: isize) { with_window(hwnd, |w| w.orderFrontRegardless()) }

/// Whether the window is on screen, asked of AppKit: after show_quietly tao still thinks it is hidden.
pub fn is_shown(hwnd: isize) -> bool { with_window(hwnd, |w| w.isVisible()) }

pub fn hide(hwnd: isize) { with_window(hwnd, |w| w.orderOut(None)) }

/// Move the top-left corner to (x, y) in physical pixels of the primary screen (where Sidekicks live).
pub fn place(hwnd: isize, x: i32, y: i32) {
    run_on_main(move |mtm| {
        let Some(screen) = NSScreen::screens(mtm).firstObject() else { return };
        let (s, h) = (screen.backingScaleFactor(), screen.frame().size.height);
        // AppKit's y runs up from the bottom of the primary screen
        with_window(hwnd, |w| w.setFrameTopLeftPoint(NSPoint::new(x as f64 / s, h - y as f64 / s)));
    })
}

/// The Flyout is sized with tao's own calls on the Mac (shell::set_bounds); nothing to do here.
pub fn bounds(_hwnd: isize, _x: i32, _y: i32, _w: u32, _h: u32) {}

/// Clicks fall through to what is below (true) or land in the window (false).
pub fn pass_through(hwnd: isize, on: bool) { with_window(hwnd, move |w| w.setIgnoresMouseEvents(on)) }

/// A click on a plain NSWindow activates Kaido, and AppKit then brings Kaido's other open windows forward too.
/// A non-activating panel takes the click without activating the app (the trick tauri-nspanel uses).
pub fn make_panel(hwnd: isize) {
    use objc2::ClassType;
    with_window(hwnd, |w| unsafe {
        objc2::ffi::object_setClass((w as *const NSWindow).cast_mut().cast(), NSPanel::class());
        w.setStyleMask(w.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        // a panel hides whenever its app is not active, which Kaido almost never is
        (*(w as *const NSWindow as *const NSPanel)).setHidesOnDeactivate(false);
    })
}
