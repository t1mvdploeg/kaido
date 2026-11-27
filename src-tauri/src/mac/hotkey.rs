//! The global shortcut Ctrl+Option+K through Carbon's RegisterEventHotKey: needs no Accessibility permission (unlike an event tap).
use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, Once};

const OFF: u8 = 0;
const ON: u8 = 1;
const TAKEN: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(OFF);

type Callback = Box<dyn Fn() + Send>;
/// The registration (EventHotKeyRef) and the function to call when the key is pressed.
static HELD: Mutex<(usize, Option<Callback>)> = Mutex::new((0, None));
static INSTALL: Once = Once::new();

#[repr(C)]
struct EventTypeSpec { class: u32, kind: u32 }
#[repr(C)]
struct EventHotKeyId { signature: u32, id: u32 }

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, handler: extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32, n: u32, types: *const EventTypeSpec, data: *mut c_void, out: *mut c_void) -> i32;
    fn RegisterEventHotKey(code: u32, modifiers: u32, id: EventHotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(hotkey: *mut c_void) -> i32;
}

const KEY_K: u32 = 40;
const MODIFIERS: u32 = 0x1000 | 0x0800; // controlKey | optionKey
const HOTKEY_EXISTS: i32 = -9878; // eventHotKeyExistsErr

/// Runs on the main thread, so `pressed` must not block.
extern "C" fn on_press(_next: *mut c_void, _event: *mut c_void, _data: *mut c_void) -> i32 {
    if let Some(f) = &HELD.lock().unwrap_or_else(|e| e.into_inner()).1 { f() }
    0
}

/// "on", "off" or "taken" (another app holds Ctrl+Option+K).
pub fn state() -> &'static str {
    match STATE.load(Ordering::Relaxed) { ON => "on", TAKEN => "taken", _ => "off" }
}

/// Switch the shortcut on or off. `pressed` runs on the main thread.
pub fn set(on: bool, pressed: impl Fn() + Send + 'static) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if !on {
        if held.0 != 0 { unsafe { UnregisterEventHotKey(held.0 as *mut c_void); } }
        *held = (0, None);
        STATE.store(OFF, Ordering::Relaxed);
        return;
    }
    if held.0 != 0 { return }
    unsafe {
        INSTALL.call_once(|| {
            let spec = EventTypeSpec { class: u32::from_be_bytes(*b"keyb"), kind: 5 }; // kEventHotKeyPressed
            InstallEventHandler(GetApplicationEventTarget(), on_press, 1, &spec, std::ptr::null_mut(), std::ptr::null_mut());
        });
        let mut r: *mut c_void = std::ptr::null_mut();
        let id = EventHotKeyId { signature: u32::from_be_bytes(*b"kaid"), id: 1 };
        match RegisterEventHotKey(KEY_K, MODIFIERS, id, GetApplicationEventTarget(), 1 /* kEventHotKeyExclusive */, &mut r) {
            0 => { *held = (r as usize, Some(Box::new(pressed))); STATE.store(ON, Ordering::Relaxed); eprintln!("Kaido: Ctrl+Option+K registered") }
            HOTKEY_EXISTS => { STATE.store(TAKEN, Ordering::Relaxed); eprintln!("Kaido: Ctrl+Option+K is taken by another app") }
            e => { STATE.store(OFF, Ordering::Relaxed); eprintln!("Kaido: Ctrl+Option+K could not be registered: {e}") }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Registers the key for a moment; presses no keys.
    #[test]
    fn switches_on_and_off() {
        set(false, || {});
        assert_eq!(state(), "off");
        set(true, || {});
        let st = state();
        assert!(st == "on" || st == "taken", "{st}");
        set(true, || {}); // already on: keeps the registration
        assert_eq!(state(), st);
        set(false, || {});
        assert_eq!(state(), "off");
        set(true, || {}); // free again after switching off
        assert_eq!(state(), st);
        set(false, || {});
    }
}
