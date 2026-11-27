//! The Sidekicks window (pets.html): a see-through strip that stands on the top edge of the taskbar.
//! Clicks fall through it except on a figure; Rust follows the mouse 20 times a second to decide that.
//! No Windows calls here: those live in win/overlay.rs (macOS later gets its own counterpart there).
use crate::win::overlay;
use crate::Shared;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, WebviewWindow};

/// What the page told us: where a click must land, whether it has drawn, and since when a figure is held.
#[derive(Default)]
pub struct Overlay(Mutex<Inner>);

#[derive(Default)]
struct Inner { rects: Vec<[i32; 4]>, ready: bool, held_since: Option<u64>, resized: bool }

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// `rects` are [x, y, w, h]; the right and bottom edge are outside.
pub fn hit(rects: &[[i32; 4]], x: i32, y: i32) -> bool {
    rects.iter().any(|&[rx, ry, w, h]| x >= rx && x < rx + w && y >= ry && y < ry + h)
}

/// A hold whose release never arrived ends after 10 s, so the window cannot keep eating clicks.
pub fn held(now_ms: u64, since_ms: Option<u64>) -> bool {
    since_ms.is_some_and(|s| now_ms.saturating_sub(s) < 10_000)
}

/// Top-left corner in screen pixels: `offset` from the left of the work area, the bottom on the taskbar's top edge.
pub fn position(work: (i32, i32, u32, u32), size: (u32, u32), offset: i32) -> (i32, i32) {
    (work.0 + offset, work.1 + work.3 as i32 - size.1 as i32)
}

/// Keeps the whole window inside the work area; 0 when it is wider than the work area.
pub fn clamp_offset(offset: i32, work_w: u32, win_w: u32) -> i32 {
    offset.clamp(0, work_w.saturating_sub(win_w) as i32)
}

/// Whether a window rect (left, top, right, bottom) covers the whole monitor (x, y, w, h): full screen.
pub fn covers(rect: [i32; 4], monitor: (i32, i32, u32, u32)) -> bool {
    let (x, y, w, h) = monitor;
    rect[0] <= x && rect[1] <= y && rect[2] >= x + w as i32 && rect[3] >= y + h as i32
}

pub fn shown(on: bool, ready: bool, fullscreen: bool) -> bool { on && ready && !fullscreen }

/// The page's size in CSS pixels, kept within what the largest Sidekicks need (Large: 1600 × 204).
pub fn fit(width: u32, height: u32) -> (u32, u32) { (width.clamp(50, 1600), height.clamp(50, 240)) }

/// Where the window belongs for `offset` logical pixels, and the whole primary monitor (x, y, w, h).
fn spot(app: &AppHandle, win: &WebviewWindow, offset: i32) -> Option<((i32, i32), (i32, i32, u32, u32))> {
    let m = app.primary_monitor().ok()??;
    let (wa, size) = (m.work_area(), win.outer_size().ok()?);
    let work = (wa.position.x, wa.position.y, wa.size.width, wa.size.height);
    let px = (offset as f64 * m.scale_factor()).round() as i32;
    let at = position(work, (size.width, size.height), clamp_offset(px, work.2, size.width));
    Some((at, (m.position().x, m.position().y, m.size().width, m.size().height)))
}

/// The window handle the overlay calls take: the HWND on Windows, the NSWindow pointer on the Mac.
#[cfg(windows)]
pub(crate) fn native_id(w: &WebviewWindow) -> Option<isize> { w.hwnd().ok().map(|h| h.0 as isize) }
#[cfg(target_os = "macos")]
pub(crate) fn native_id(w: &WebviewWindow) -> Option<isize> { w.ns_window().ok().map(|p| p as isize) }
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn native_id(_: &WebviewWindow) -> Option<isize> { Some(0) }

/// The thread that keeps the window shown, hidden, in place and clickable only on a figure.
pub(crate) fn spawn(app: AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let Some(win) = app.get_webview_window("pets") else { return };
        let Some(hwnd) = native_id(&win) else { return };
        let overlay = app.state::<Overlay>();
        let (mut last_on, mut checked, mut visible, mut over) = (None, 0u64, false, false);
        while !shared.quitting.load(Ordering::Relaxed) {
            let now = now_ms();
            let (on, offset) = { let s = shared.settings.lock().unwrap(); (s.pets, s.pets_offset) };
            // pets_ready sets `resized`: place and show again at once (lock released right away)
            let kick = std::mem::take(&mut overlay.0.lock().unwrap().resized);
            if kick || last_on != Some(on) || now.saturating_sub(checked) >= 1000 {
                (last_on, checked) = (Some(on), now);
                let ready = overlay.0.lock().unwrap().ready;
                let spot = if on && ready { spot(&app, &win, offset) } else { None };
                let full = spot.is_some_and(|(_, screen)| overlay::front().is_some_and(|f| covers(f.rect, screen)));
                let want = shown(on, ready, full) && spot.is_some();
                // Asked every time: a DPI change or a resize can hide it behind our back (see win/overlay.rs).
                let up = overlay::is_shown(hwnd);
                match spot.filter(|_| want) {
                    Some((at, _)) => {
                        if win.outer_position().ok().map(|p| (p.x, p.y)) != Some(at) { overlay::place(hwnd, at.0, at.1); }
                        if !up { overlay::show_quietly(hwnd); }
                    }
                    None => if up { overlay::hide(hwnd); },
                }
                visible = want;
            }
            // Copy out and release the lock first: the getters wait on the main thread, whose commands want this lock (deadlock).
            let (held_since, rects) = if visible { let o = overlay.0.lock().unwrap(); (o.held_since, o.rects.clone()) } else { (None, Vec::new()) };
            let local = match (app.cursor_position(), win.outer_position()) {
                (Ok(c), Ok(p)) if visible => Some((c.x.floor() as i32 - p.x, c.y.floor() as i32 - p.y)),
                _ => None,
            };
            let solid = visible && (held(now, held_since) || local.is_some_and(|(x, y)| hit(&rects, x, y)));
            // The Mac sends no mouse moves to a window of an app that is not active, so the hover card goes by this cursor.
            #[cfg(target_os = "macos")]
            if let (true, Some((x, y)), Ok(s)) = (solid, local, win.scale_factor()) {
                let _ = app.emit_to("pets", "pets:cursor", (x as f64 / s, y as f64 / s));
            }
            if solid != over {
                over = solid;
                overlay::pass_through(hwnd, !over);
                let _ = app.emit_to("pets", "pets:over", over);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

/// The drawing's size in CSS pixels; only after this does the window show. Sent again when the size setting changes.
#[tauri::command]
pub(crate) fn pets_ready(width: u32, height: u32, window: WebviewWindow, overlay: State<Overlay>) {
    // Hide first: tao's resize re-applies its "hidden" flag anyway (see win/overlay.rs), and the thread shows the
    // window again within a second, with its bottom back on the taskbar's top edge.
    let _ = window.hide();
    let (w, h) = fit(width, height);
    let _ = window.set_size(LogicalSize::new(w, h));
    let mut o = overlay.0.lock().unwrap();
    (o.ready, o.resized) = (true, true);
}

#[tauri::command]
pub(crate) fn pets_solid(rects: Vec<[i32; 4]>, overlay: State<Overlay>) {
    if rects.len() > 64 { return }
    overlay.0.lock().unwrap().rects = rects;
}

#[tauri::command]
pub(crate) fn pets_hold(on: bool, overlay: State<Overlay>) {
    overlay.0.lock().unwrap().held_since = on.then(now_ms);
}

/// `x`: logical screen x for the window's left edge. Kept in memory until pets_drop saves it.
#[tauri::command]
pub(crate) fn pets_drag(x: f64, app: AppHandle, window: WebviewWindow, shared: State<Arc<Shared>>) {
    let (Ok(Some(m)), Ok(size), Some(hwnd)) = (app.primary_monitor(), window.outer_size(), native_id(&window)) else { return };
    let (wa, scale) = (m.work_area(), m.scale_factor());
    let px = clamp_offset((x * scale).round() as i32 - wa.position.x, wa.size.width, size.width);
    let offset = (px as f64 / scale).round() as i32;
    shared.settings.lock().unwrap().pets_offset = offset;
    // The same sum as the thread, so it does not move the window back by a rounding pixel.
    if let Some((at, _)) = spot(&app, &window, offset) { overlay::place(hwnd, at.0, at.1); }
}

#[tauri::command]
pub(crate) fn pets_drop(app: AppHandle, shared: State<Arc<Shared>>) -> Result<(), String> {
    let now = shared.settings.lock().unwrap().clone();
    if let Some(dir) = shared.data_dir.get() { now.save(&dir.join("settings.json")).map_err(|e| format!("Could not save settings: {e}"))?; }
    let _ = app.emit("settings:changed", now.view(crate::shell::autostart(&app), crate::asks::summary::api_key().is_some()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn hit_test() {
        let r = [[10, 20, 30, 40]];
        assert!(hit(&r, 10, 20) && hit(&r, 39, 59));
        assert!(!hit(&r, 40, 20) && !hit(&r, 10, 60) && !hit(&r, 9, 20));
        assert!(!hit(&[], 10, 20));
    }

    #[test] fn a_lost_hold_ends() {
        assert!(held(5_000, Some(1_000)));
        assert!(!held(11_000, Some(1_000)));
        assert!(!held(5_000, None));
    }

    #[test] fn stands_on_the_taskbar_edge() {
        assert_eq!(position((0, 0, 5120, 1392), (380, 190), 12), (12, 1202));
        assert_eq!(position((-1920, 0, 1920, 1040), (380, 190), 0), (-1920, 850));
        assert_eq!(clamp_offset(4000, 1920, 380), 1540);
        assert_eq!(clamp_offset(-20, 1920, 380), 0);
        assert_eq!(clamp_offset(50, 300, 380), 0);
    }

    #[test] fn stands_on_the_dock_edge() {
        // Tauri's work_area on the Mac is NSScreen.visibleFrame in physical px (1440 x 900 points, scale 2)
        assert_eq!(position((0, 50, 2880, 1650 - 140), (760, 380), 24), (24, 1180)); // Dock below, 70 pt high
        assert_eq!(position((160, 50, 2880 - 160, 1750), (760, 380), 24), (184, 1420)); // Dock left, 80 pt wide: screen bottom
        assert_eq!(position((0, 50, 2880, 1750), (760, 380), 24), (24, 1420)); // Dock hidden: screen bottom
        assert_eq!(clamp_offset(5000, 2880 - 160, 760), 1960); // Dock left: the window stays right of it
    }

    #[test] fn fullscreen_means_the_whole_monitor() {
        let m = (0, 0, 5120, 1440);
        assert!(covers([0, 0, 5120, 1440], m) && covers([-8, -8, 5128, 1448], m));
        assert!(!covers([0, 0, 5120, 1392], m));
        assert!(!covers([5120, 0, 7040, 1080], m));
    }

    #[test] fn the_window_fits_every_size() {
        // draw.js: 200 px per block scale wide, 15.5 blocks plus 80 px high; Large (8) is the biggest
        for scale in [4u32, 6, 8] { let w = 200 * scale; let h = (scale * 31).div_ceil(2) + 80; assert_eq!(fit(w, h), (w, h)); }
        assert_eq!(fit(9_000, 9_000), (1600, 240));
        assert_eq!(fit(0, 0), (50, 50));
    }

    #[test] fn shown_rule() {
        assert!(shown(true, true, false));
        assert!(!shown(false, true, false) && !shown(true, false, false) && !shown(true, true, true));
    }
}
