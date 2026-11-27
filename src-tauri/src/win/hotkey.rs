//! The global shortcut Ctrl+Alt+K: one thread holds the registration and runs the message loop that receives it.
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::thread::JoinHandle;
use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_HOTKEY, WM_QUIT};

const OFF: u8 = 0;
const ON: u8 = 1;
const TAKEN: u8 = 2;
static STATE: AtomicU8 = AtomicU8::new(OFF);
/// The running loop: its thread id (for WM_QUIT) and handle.
static LOOP: Mutex<Option<(u32, JoinHandle<()>)>> = Mutex::new(None);

/// "on", "off" or "taken" (another app holds Ctrl+Alt+K).
pub fn state() -> &'static str {
    match STATE.load(Ordering::Relaxed) { ON => "on", TAKEN => "taken", _ => "off" }
}

/// Switch the shortcut on or off; returns once the registration has succeeded or failed. `pressed` runs on the loop's thread.
pub fn set(on: bool, pressed: impl Fn() + Send + 'static) {
    let mut held = LOOP.lock().unwrap_or_else(|e| e.into_inner());
    if !on {
        if let Some((tid, thread)) = held.take() {
            unsafe { let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0)); }
            let _ = thread.join();
        }
        STATE.store(OFF, Ordering::Relaxed);
        return;
    }
    if held.is_some() { return }
    let (tx, rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || unsafe {
        let mut msg = MSG::default();
        // Creates this thread's message queue, so a WM_QUIT posted right after the answer is not lost.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let reg = RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'K' as u32);
        let ok = reg.is_ok();
        match reg {
            Ok(()) => eprintln!("Kaido: Ctrl+Alt+K registered"),
            Err(e) if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() => eprintln!("Kaido: Ctrl+Alt+K is taken by another app"),
            Err(e) => eprintln!("Kaido: Ctrl+Alt+K could not be registered: {e}"),
        }
        let _ = tx.send((GetCurrentThreadId(), ok));
        if !ok { return }
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_HOTKEY { pressed() }
        }
        let _ = UnregisterHotKey(None, 1);
    });
    let Ok((tid, ok)) = rx.recv() else { STATE.store(OFF, Ordering::Relaxed); return };
    STATE.store(if ok { ON } else { TAKEN }, Ordering::Relaxed);
    if ok { *held = Some((tid, thread)) } else { let _ = thread.join(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicU32, Arc};

    // Registers Ctrl+Alt+K for a moment; presses no keys: a WM_HOTKEY is posted straight to the loop.
    #[test]
    fn switches_on_and_off_and_calls_back() {
        let calls = Arc::new(AtomicU32::new(0));
        let c = calls.clone();
        set(true, move || { c.fetch_add(1, Ordering::SeqCst); });
        let st = state();
        assert!(st == "on" || st == "taken", "{st}");
        if st == "on" {
            set(true, || {}); // already on: keeps the running loop
            let tid = LOOP.lock().unwrap().as_ref().map(|(t, _)| *t).unwrap();
            unsafe { PostThreadMessageW(tid, WM_HOTKEY, WPARAM(1), LPARAM(0)).unwrap(); }
            let start = std::time::Instant::now();
            while calls.load(Ordering::SeqCst) == 0 && start.elapsed().as_secs() < 2 { std::thread::sleep(std::time::Duration::from_millis(10)); }
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }
        set(false, || {});
        assert_eq!(state(), "off");
        assert!(LOOP.lock().unwrap().is_none());
        // Free again after switching off: a second registration works.
        set(true, || {});
        if st == "on" { assert_eq!(state(), "on") }
        set(false, || {});
    }
}
