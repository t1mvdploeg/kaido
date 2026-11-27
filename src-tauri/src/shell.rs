//! The windows around the deck: the icon next to the clock, the Flyout, the main window and starting with Windows.
use crate::Shared;
use crate::settings::SettingsView;
use base64::Engine;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

/// When the Flyout last hid because it lost the focus (0 = never).
static HIDDEN_AT: AtomicU64 = AtomicU64::new(0);
/// The Flyout's content height in logical px, from flyout.js; 800 (tauri.conf.json) until it first reports.
static CONTENT_H: AtomicU32 = AtomicU32::new(800);

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

/// Top-left corner for the Flyout: bottom right in the work area (x, y, width, height), so above the taskbar.
pub fn flyout_position(work: (i32, i32, u32, u32), size: (u32, u32), margin: i32) -> (i32, i32) {
    let (x, y, w, h) = work;
    (x + w as i32 - size.0 as i32 - margin, (y + h as i32 - size.1 as i32 - margin).max(y))
}

/// Mac: top-left corner for the Flyout, left-aligned under the menu-bar icon and pushed inside the screen by `margin`.
/// `icon` and `screen` are (x, y, width, height).
pub fn flyout_position_mac(icon: (i32, i32, u32, u32), size: (u32, u32), screen: (i32, i32, u32, u32), margin: i32) -> (i32, i32) {
    let (sx, sy, sw, sh) = screen;
    let right = (sx + sw as i32 - size.0 as i32 - margin).max(sx);
    let bottom = (sy + sh as i32 - size.1 as i32).max(sy);
    (icon.0.clamp(sx + margin, right.max(sx + margin)), (icon.1 + icon.3 as i32).clamp(sy, bottom))
}

/// Move and size the Flyout in one step. Windows: outer bounds through the native window; Mac: no frame, so the plain calls do.
/// `scale`: of the screen the bounds are on. Mac: set in logical points, since tao turns physical ones into points
/// with the scale of the screen the window is on now, which is wrong when it moves between a Retina and a plain screen.
fn set_bounds(fly: &tauri::WebviewWindow, hwnd: isize, scale: f64, x: i32, y: i32, w: u32, h: u32) {
    #[cfg(windows)]
    { let _ = (fly, scale); crate::win::overlay::bounds(hwnd, x, y, w, h); }
    #[cfg(target_os = "macos")]
    {
        let _ = hwnd;
        let _ = fly.set_size(tauri::LogicalSize::new(w as f64 / scale, h as f64 / scale));
        let _ = fly.set_position(tauri::LogicalPosition::new(x as f64 / scale, y as f64 / scale));
    }
}

/// The screen under a click in physical px. Mac: tao's monitor_from_point takes logical points, so look it up here.
fn monitor_at(app: &AppHandle, click: PhysicalPosition<f64>) -> tauri::Result<Option<tauri::Monitor>> {
    #[cfg(windows)]
    return app.monitor_from_point(click.x, click.y);
    #[cfg(target_os = "macos")]
    Ok(app.available_monitors()?.into_iter().find(|m| contains((m.position().x, m.position().y, m.size().width, m.size().height), click.x, click.y)))
}

/// Whether the rect (x, y, width, height) holds the point.
pub fn contains(r: (i32, i32, u32, u32), x: f64, y: f64) -> bool {
    x >= r.0 as f64 && y >= r.1 as f64 && x < r.0 as f64 + r.2 as f64 && y < r.1 as f64 + r.3 as f64
}

/// Window height in physical px for a content height in logical px: at least 200, at most the work area less 24 px.
pub fn flyout_px(content: f64, scale: f64, work_h: u32) -> u32 {
    ((content.max(200.0) * scale).round() as u32).min(work_h.saturating_sub(24)) // a low work area: the list scrolls, the buttons stay reachable
}

/// A click on the icon hides the Flyout through its focus loss first; that same click must not open it again.
pub fn reopens(now_ms: u64, hidden_at_ms: Option<u64>) -> bool {
    hidden_at_ms.is_none_or(|at| now_ms.saturating_sub(at) >= 250)
}

pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    if let Some(main) = app.get_webview_window("main") {
        // The window stays alive when closed: it draws the deck. Kaido quits from the icon's menu.
        let (hide, handle) = (main.clone(), app.handle().clone());
        main.on_window_event(move |e| if let WindowEvent::CloseRequested { api, .. } = e { api.prevent_close(); let _ = hide.hide(); first_close(&handle); });
        if !std::env::args().any(|a| a == "--tray") { main.show()?; }
    }
    if let Some(fly) = app.get_webview_window("flyout") {
        let hide = fly.clone();
        fly.on_window_event(move |e| if let WindowEvent::Focused(false) = e {
            let _ = hide.hide();
            HIDDEN_AT.store(now_ms(), Ordering::Relaxed);
        });
    }
    // The id is the view the main window opens on ("about": Settings scrolled to About, see ui/app/setup.js).
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let (open, new, settings, about, quit) = (item("open", "Open Kaido")?, item("new", "New session…")?, item("settings", "Settings")?, item("about", "About Kaido")?, item("quit", "Quit Kaido")?);
    let menu = Menu::with_items(app, &[&open, &new, &settings, &about, &PredefinedMenuItem::separator(app)?, &quit])?;
    let mut tray = TrayIconBuilder::with_id("kaido").tooltip("Kaido").menu(&menu).show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => open_main(app, None, None),
            "quit" => app.exit(0),
            view @ ("new" | "settings" | "about") => open_main(app, Some(view.into()), None),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, position, rect, .. } = e {
                toggle_flyout(tray.app_handle(), position, rect);
            }
        });
    // Until main.js sends the drawn icon.
    #[cfg(target_os = "macos")]
    { tray = tray.icon(Image::from_bytes(include_bytes!("../icons/tray-template@2x.png"))?).icon_as_template(true); }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
    tray.build(app)?;
    Ok(())
}

fn toggle_flyout(app: &AppHandle, click: PhysicalPosition<f64>, icon: tauri::Rect) {
    let Some(fly) = app.get_webview_window("flyout") else { return };
    if fly.is_visible().unwrap_or(false) { let _ = fly.hide(); return }
    let hidden = HIDDEN_AT.load(Ordering::Relaxed);
    if !reopens(now_ms(), (hidden != 0).then_some(hidden)) { return }
    if let (Ok(Some(screen)), Ok(size), Ok(inner), Some(hwnd)) = (monitor_at(app, click), fly.outer_size(), fly.inner_size(), crate::pets::native_id(&fly)) {
        let work = screen.work_area();
        // this screen's cap, not the one an earlier screen left; plus the window's invisible frame, so the content gets all of it
        let h = flyout_px(CONTENT_H.load(Ordering::Relaxed) as f64, screen.scale_factor(), work.size.height) + size.height.saturating_sub(inner.height);
        let work = (work.position.x, work.position.y, work.size.width, work.size.height);
        #[cfg(windows)]
        let (x, y) = { let _ = &icon; flyout_position(work, (size.width, h), 12) };
        #[cfg(target_os = "macos")]
        let (x, y) = {
            let (at, wh) = (icon.position.to_physical::<f64>(screen.scale_factor()), icon.size.to_physical::<f64>(screen.scale_factor()));
            flyout_position_mac((at.x as i32, at.y as i32, wh.width as u32, wh.height as u32), (size.width, h), work, 12)
        };
        // Outer bounds in one move: set_size takes the inner size, so the outer width grew by the frame on every open.
        set_bounds(&fly, hwnd, screen.scale_factor(), x, y, size.width, h);
    }
    let _ = fly.show();
    let _ = fly.set_focus();
}

/// The first close only: tell that Kaido keeps running next to the clock, and remember it was told.
fn first_close(app: &AppHandle) {
    let shared = app.state::<Arc<Shared>>();
    let now = { let mut s = shared.settings.lock().unwrap(); if s.closed_once { return } s.closed_once = true; s.clone() };
    if let Some(dir) = shared.data_dir.get() { let _ = now.save(&dir.join("settings.json")); }
    // Shown on a task of the plugin's own; notifications turned off in Windows end in an ignored error.
    let _ = app.notification().builder().title("Kaido is still running").body(if cfg!(target_os = "macos") { "It lives in the menu bar. Quit from its menu there." } else { "It lives next to the clock. Quit from its menu there." }).show();
}

/// Only after a click of Tim's: show the main window, give it the focus and tell it what to show.
pub(crate) fn open_main(app: &AppHandle, view: Option<String>, select: Option<u32>) {
    if let Some(fly) = app.get_webview_window("flyout") { let _ = fly.hide(); }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
    let _ = app.emit_to("main", "app:view", serde_json::json!({ "view": view, "select": select }));
}

#[tauri::command]
pub(crate) fn show_main(view: Option<String>, select: Option<u32>, app: AppHandle) { open_main(&app, view, select); }

#[tauri::command]
pub(crate) fn hide_flyout(app: AppHandle) {
    if let Some(fly) = app.get_webview_window("flyout") { let _ = fly.hide(); }
}

/// `height`: the Flyout's content in logical px. Resizes the window and keeps its bottom edge, so it stays above the taskbar.
#[tauri::command]
pub(crate) fn flyout_height(height: f64, app: AppHandle) {
    if !height.is_finite() { return }
    CONTENT_H.store(height.clamp(0.0, 10_000.0) as u32, Ordering::Relaxed);
    let Some(fly) = app.get_webview_window("flyout") else { return };
    let (Ok(Some(screen)), Ok(scale), Ok(at), Ok(size), Ok(inner), Some(hwnd)) = (fly.current_monitor(), fly.scale_factor(), fly.outer_position(), fly.outer_size(), fly.inner_size(), crate::pets::native_id(&fly)) else { return };
    let work = screen.work_area();
    let h = flyout_px(height, scale, work.size.height) + size.height.saturating_sub(inner.height); // outer: content plus the invisible frame
    if h == size.height { return }
    // Windows keeps the bottom edge above the taskbar; the Mac Flyout hangs from the menu bar, so its top stays.
    let y = if cfg!(target_os = "macos") { at.y } else { (at.y + size.height as i32 - h as i32).max(work.position.y) };
    // One move: set_size then set_position would show the window one frame too low or too high.
    set_bounds(&fly, hwnd, scale, at.x, y, size.width, h);
}

/// The icon's pixels from the webview: base64 of size × size × 4 bytes; anything else is ignored.
fn icon_rgba(rgba: &str, size: u32) -> Option<Vec<u8>> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(rgba).ok()?;
    let want = (size as usize).checked_mul(size as usize)?.checked_mul(4)?;
    (size > 0 && bytes.len() == want).then_some(bytes)
}

#[tauri::command]
pub(crate) fn tray_icon(rgba: String, size: u32, tooltip: String, app: AppHandle) {
    let (Some(bytes), Some(tray)) = (icon_rgba(&rgba, size), app.tray_by_id("kaido")) else { return };
    // Mac: the template icon stays, so it follows the menu bar's light and dark; only the tooltip changes.
    if !cfg!(target_os = "macos") { let _ = tray.set_icon(Some(Image::new_owned(bytes, size, size))); }
    let _ = tray.set_tooltip(Some(tooltip));
}

/// Always asked from Windows, never kept in settings.json.
pub(crate) fn autostart(app: &AppHandle) -> bool { app.autolaunch().is_enabled().unwrap_or(false) }

/// The only place that turns starting with Windows on.
#[tauri::command]
pub(crate) fn set_autostart(on: bool, app: AppHandle, shared: State<Arc<Shared>>) -> Result<SettingsView, String> {
    // A debug build would register an exe inside a work folder.
    if on && cfg!(debug_assertions) { return Err("Only in the installed app".into()) }
    let manager = app.autolaunch();
    if on { manager.enable() } else { manager.disable() }.map_err(|e| format!("Could not change starting with Windows: {e}"))?;
    let env_key = crate::asks::summary::api_key().is_some();
    let view = shared.settings.lock().unwrap().view(autostart(&app), env_key);
    let _ = app.emit("settings:changed", view.clone());
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flyout_sits_bottom_right() {
        assert_eq!(flyout_position((0, 0, 5120, 1392), (380, 600), 12), (4728, 780));
        // A second screen to the left of the main one.
        assert_eq!(flyout_position((-1920, 0, 1920, 1040), (380, 600), 12), (-392, 428));
        // Taller than the work area: the top stays on screen.
        assert_eq!(flyout_position((0, 40, 1920, 600), (380, 800), 12).1, 40);
    }

    #[test]
    fn mac_flyout_hangs_under_the_icon() {
        let screen = (0, 0, 1920, 1080);
        assert_eq!(flyout_position_mac((900, 0, 36, 24), (380, 600), screen, 12), (900, 24));
        // Icon at the far right: slides left, `margin` from the edge.
        assert_eq!(flyout_position_mac((1880, 0, 36, 24), (380, 600), screen, 12), (1528, 24));
    }

    #[test]
    fn click_finds_its_screen_with_a_retina_and_plain_screens() {
        // Tim's laptop: Retina 3024×1964 at 0, two 1680×1050 screens above it (27 nov).
        let (retina, left, right) = ((0, 0, 3024, 1964), (-894, -1050, 1680, 1050), (786, -1050, 1680, 1050));
        assert!(contains(retina, 1771.6, 32.3));
        assert!(!contains(left, 1771.6, 32.3) && !contains(right, 1771.6, 32.3));
        assert!(contains(right, 1000.0, -10.0) && !contains(retina, 1000.0, -10.0));
    }

    #[test]
    fn flyout_height_follows_content_within_the_work_area() {
        assert_eq!(flyout_px(500.0, 1.0, 1392), 500);
        assert_eq!(flyout_px(500.0, 1.5, 2088), 750); // 150%: physical px
        assert_eq!(flyout_px(50.0, 1.0, 1392), 200); // never smaller than the minimum
        assert_eq!(flyout_px(2000.0, 1.5, 1000), 976); // never taller than the work area less 24 px
    }

    #[test]
    fn a_click_right_after_losing_focus_does_not_reopen() {
        assert!(!reopens(1_000, Some(900)));
        assert!(reopens(1_000, Some(700)));
        assert!(reopens(1_000, None));
    }

    #[test]
    fn a_wrong_icon_length_is_ignored() {
        let engine = base64::engine::general_purpose::STANDARD;
        assert_eq!(icon_rgba(&engine.encode([7u8; 16]), 2).map(|b| b.len()), Some(16));
        assert!(icon_rgba(&engine.encode([7u8; 15]), 2).is_none());
        assert!(icon_rgba("not base64!", 2).is_none());
        assert!(icon_rgba("", 0).is_none());
        assert!(icon_rgba("", u32::MAX).is_none());
    }
}
