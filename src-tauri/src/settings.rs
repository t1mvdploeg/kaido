use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SummaryModel { #[default] Haiku, Sonnet }

impl SummaryModel {
    pub fn id(self) -> &'static str {
        match self { SummaryModel::Haiku => "claude-haiku-5-5", SummaryModel::Sonnet => "claude-sonnet-5-5" }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Saver { #[default] Shuffle, Dance, Catch, Ring, Giant }

impl Saver { pub const KINDS: [Saver; 4] = [Saver::Dance, Saver::Catch, Saver::Ring, Saver::Giant]; }

/// What a folder under the project root is: a project, a group whose subfolders are projects (like `clients`), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderRole { Project, Group, Ignore }

pub const WIDGET_IDS: [&str; 9] = ["a1", "a2", "a3", "b1", "b2", "c1", "c2", "c3", "c4"];

/// A string that {:?} never shows; stored as a plain string.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("<set>") }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look { pub accessory: String, pub color: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub summary_model: SummaryModel,
    pub asks_enabled: bool,
    pub ask_wait_s: u32,
    pub sound: bool,
    pub limit_warning: bool,
    pub limit_warning_percent: u8,
    pub screensaver_min: u32,
    pub brightness: u8,
    pub wardrobe: BTreeMap<String, Look>,
    pub pets: bool,
    pub pets_offset: i32,
    /// Screen pixels per deck block for the Sidekicks: 4 small, 6 medium, 8 large.
    pub pets_scale: u8,
    pub widgets: Vec<String>,
    pub widget_rotate_min: u32,
    pub screensaver: Saver,
    pub strip_seam: u8,
    /// Folder whose subfolders are the projects; None: no projects until a folder is picked.
    pub project_root: Option<String>,
    /// Per folder under project_root (path relative to it, `/` between parts): what it is. Missing: guessed.
    pub project_folders: BTreeMap<String, FolderRole>,
    /// Night mode: dim deck, no sound, no screensaver between the two times (minutes after midnight).
    pub night: bool,
    pub night_start_min: u16,
    pub night_end_min: u16,
    /// Ctrl+Alt+K brings the session that waits longest to the front.
    pub hotkey: bool,
    /// The main window was closed once, so the notice that Kaido keeps running was shown.
    pub closed_once: bool,
    /// "system" (follow Windows), "light" or "dark"; anything else becomes "system".
    pub theme: String,
    /// Never leaves Rust: the view only carries a hint.
    pub api_key: Option<Secret>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            summary_model: SummaryModel::Haiku, asks_enabled: true, ask_wait_s: 30, sound: false,
            limit_warning: true, limit_warning_percent: 80, screensaver_min: 10, brightness: 100,
            wardrobe: BTreeMap::new(), pets: false, pets_offset: 12, pets_scale: 6, api_key: None,
            widgets: WIDGET_IDS.iter().map(|s| s.to_string()).collect(), widget_rotate_min: 5, screensaver: Saver::Shuffle, strip_seam: 68,
            project_root: None, project_folders: BTreeMap::new(), night: false, night_start_min: night_start(), night_end_min: night_end(), hotkey: true, closed_once: false, theme: "system".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SettingsView {
    pub summary_model: SummaryModel,
    pub asks_enabled: bool,
    pub ask_wait_s: u32,
    pub sound: bool,
    pub limit_warning: bool,
    pub limit_warning_percent: u8,
    pub screensaver_min: u32,
    pub brightness: u8,
    pub wardrobe: BTreeMap<String, Look>,
    pub pets: bool,
    pub pets_offset: i32,
    pub pets_scale: u8,
    pub widgets: Vec<String>,
    pub widget_rotate_min: u32,
    pub screensaver: Saver,
    pub strip_seam: u8,
    /// Folder whose subfolders are the projects; None: no projects until a folder is picked.
    pub project_root: Option<String>,
    /// Per folder under project_root (path relative to it, `/` between parts): what it is. Missing: guessed.
    pub project_folders: BTreeMap<String, FolderRole>,
    /// Night mode: dim deck, no sound, no screensaver between the two times (minutes after midnight).
    pub night: bool,
    pub night_start_min: u16,
    pub night_end_min: u16,
    /// Ctrl+Alt+K brings the session that waits longest to the front.
    pub hotkey: bool,
    pub theme: String,
    pub autostart: bool,
    pub api_key_hint: Option<String>,
    /// Whether ANTHROPIC_API_KEY or .env has a key (never the key itself).
    pub env_key: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SettingsIn {
    pub summary_model: SummaryModel,
    pub asks_enabled: bool,
    pub ask_wait_s: u32,
    pub sound: bool,
    pub limit_warning: bool,
    pub limit_warning_percent: u8,
    pub screensaver_min: u32,
    pub brightness: u8,
    pub wardrobe: BTreeMap<String, Look>,
    pub pets: bool,
    pub pets_offset: i32,
    pub pets_scale: u8,
    pub widgets: Vec<String>,
    pub widget_rotate_min: u32,
    pub screensaver: Saver,
    pub strip_seam: u8,
    /// Folder whose subfolders are the projects; None: no projects until a folder is picked.
    #[serde(default)] pub project_root: Option<String>,
    /// Per folder under project_root (path relative to it, `/` between parts): what it is. Missing: guessed.
    #[serde(default)] pub project_folders: BTreeMap<String, FolderRole>,
    /// Night mode: dim deck, no sound, no screensaver between the two times (minutes after midnight).
    #[serde(default)] pub night: bool,
    #[serde(default = "night_start")] pub night_start_min: u16,
    #[serde(default = "night_end")] pub night_end_min: u16,
    /// Ctrl+Alt+K brings the session that waits longest to the front.
    #[serde(default = "yes")] pub hotkey: bool,
    #[serde(default = "system")] pub theme: String,
    /// None keeps the key, Some("") removes it, anything else is trimmed and set.
    pub api_key: Option<Secret>,
}

// defaults for a SettingsIn without the newer fields: the same as Settings::default(), never "off"
fn night_start() -> u16 { 23 * 60 }
fn night_end() -> u16 { 7 * 60 }
fn yes() -> bool { true }
fn system() -> String { "system".into() }

fn is_hex_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else { return Settings::default() };
        match Settings::parse(&text) {
            Some(s) => s.clamped(),
            None => {
                let mut bad = path.as_os_str().to_owned();
                bad.push(".bad");
                let _ = std::fs::write(bad, text);
                Settings::default()
            }
        }
    }

    /// `api_key_enc` (DPAPI) wins; a plain `api_key` from an older file is kept and gets encrypted on the next save.
    /// A key that cannot be decrypted counts as no key.
    fn parse(text: &str) -> Option<Settings> {
        let mut v: serde_json::Value = serde_json::from_str(text).ok()?;
        let enc = v.as_object_mut().and_then(|o| o.remove("api_key_enc"));
        let mut s: Settings = serde_json::from_value(v).ok()?;
        if let Some(e) = enc {
            s.api_key = e.as_str().and_then(crate::secret::decrypt).map(Secret);
        }
        Some(s)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut v = serde_json::to_value(self).map_err(std::io::Error::other)?;
        let o = v.as_object_mut().expect("settings is an object");
        o.remove("api_key");
        // if encryption fails the key is not saved at all, never in plain text
        if let Some(e) = self.api_key.as_ref().and_then(|k| crate::secret::encrypt(&k.0)) {
            o.insert("api_key_enc".into(), e.into());
        }
        write_atomic(path, &serde_json::to_vec_pretty(&v).map_err(std::io::Error::other)?)
    }

    pub fn clamped(mut self) -> Settings {
        self.ask_wait_s = self.ask_wait_s.clamp(5, 30);
        self.limit_warning_percent = self.limit_warning_percent.clamp(50, 99);
        self.screensaver_min = self.screensaver_min.clamp(1, 120);
        self.brightness = self.brightness.clamp(10, 100);
        self.pets_offset = self.pets_offset.clamp(0, 10_000);
        self.pets_scale = match self.pets_scale { 0..=4 => 4, 5..=6 => 6, _ => 8 };
        let mut seen: Vec<String> = vec![];
        for w in std::mem::take(&mut self.widgets) {
            if WIDGET_IDS.contains(&w.as_str()) && !seen.contains(&w) { seen.push(w); }
        }
        self.widgets = seen;
        self.widget_rotate_min = self.widget_rotate_min.clamp(1, 120);
        self.strip_seam = self.strip_seam.clamp(8, 96);
        self.wardrobe.retain(|_, l| is_hex_color(&l.color));
        self.project_root = self.project_root.map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
        // only plain relative paths: no drive, no root, no `..`
        self.project_folders.retain(|k, _| !k.is_empty() && !k.contains(':') && !k.starts_with(['/', '\\']) && !k.split(['/', '\\']).any(|p| p == ".." || p.is_empty()));
        self.night_start_min = self.night_start_min.min(24 * 60 - 1);
        self.night_end_min = self.night_end_min.min(24 * 60 - 1);
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") { self.theme = system(); }
        self
    }

    pub fn view(&self, autostart: bool, env_key: bool) -> SettingsView {
        SettingsView {
            summary_model: self.summary_model, asks_enabled: self.asks_enabled, ask_wait_s: self.ask_wait_s,
            sound: self.sound, limit_warning: self.limit_warning, limit_warning_percent: self.limit_warning_percent,
            screensaver_min: self.screensaver_min, brightness: self.brightness, wardrobe: self.wardrobe.clone(),
            pets: self.pets, pets_offset: self.pets_offset, pets_scale: self.pets_scale, autostart,
            widgets: self.widgets.clone(), widget_rotate_min: self.widget_rotate_min, screensaver: self.screensaver, strip_seam: self.strip_seam,
            project_root: self.project_root.clone(), project_folders: self.project_folders.clone(), night: self.night,
            night_start_min: self.night_start_min, night_end_min: self.night_end_min, hotkey: self.hotkey, theme: self.theme.clone(),
            env_key,
            api_key_hint: self.api_key.as_ref().map(|k| &k.0).map(|k| match k.char_indices().rev().nth(3) {
                Some((i, _)) if k.chars().count() >= 8 => format!("…{}", &k[i..]),
                _ => "…".to_string(),
            }),
        }
    }

    pub fn ambient(&self) -> crate::ambient::Config {
        crate::ambient::Config { widgets: self.widgets.clone(), rotate_min: self.widget_rotate_min, saver: self.screensaver, saver_min: self.screensaver_min, night: crate::night::active(self) }
    }

    /// The key set in the app; callers add `.or_else(summary::api_key)` after releasing the lock.
    pub fn own_key(&self) -> Option<String> { self.api_key.as_ref().map(|k| k.0.clone()) }

    pub fn apply(&mut self, i: SettingsIn) {
        let api_key = match i.api_key.as_ref().map(|k| k.0.trim()) {
            None => self.api_key.take(),
            Some("") => {
                // Only when Tim empties the field: a key the Keychain could not hand over at start must survive a save.
                #[cfg(all(target_os = "macos", not(test)))]
                crate::secret::forget();
                None
            }
            Some(k) => Some(Secret(k.to_string())),
        };
        *self = Settings {
            summary_model: i.summary_model, asks_enabled: i.asks_enabled, ask_wait_s: i.ask_wait_s, sound: i.sound,
            limit_warning: i.limit_warning, limit_warning_percent: i.limit_warning_percent,
            screensaver_min: i.screensaver_min, brightness: i.brightness, wardrobe: i.wardrobe,
            pets: i.pets, pets_offset: i.pets_offset, pets_scale: i.pets_scale, api_key,
            widgets: i.widgets, widget_rotate_min: i.widget_rotate_min, screensaver: i.screensaver, strip_seam: i.strip_seam,
            project_root: i.project_root, project_folders: i.project_folders, night: i.night,
            night_start_min: i.night_start_min, night_end_min: i.night_end_min, hotkey: i.hotkey, closed_once: self.closed_once, theme: i.theme,
        }.clamped();
    }
}

/// Write via a temp file in the same folder, then rename; creates the folder.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kaido-settings-{}-{}", name, std::process::id()))
    }

    #[test]
    fn defaults() {
        let s = Settings::default();
        assert_eq!(s.summary_model, SummaryModel::Haiku);
        assert!(s.asks_enabled);
        assert_eq!(s.ask_wait_s, 30);
        assert!(!s.sound);
        assert!(s.limit_warning);
        assert_eq!(s.limit_warning_percent, 80);
        assert_eq!(s.screensaver_min, 10);
        assert_eq!(s.brightness, 100);
        assert!(s.wardrobe.is_empty());
        assert_eq!(SummaryModel::Haiku.id(), "claude-haiku-5-5");
        assert_eq!(SummaryModel::Sonnet.id(), "claude-sonnet-5-5");
    }

    #[test]
    fn theme_defaults_to_system_and_rejects_unknown() {
        assert_eq!(Settings::default().theme, "system");
        assert_eq!(Settings { theme: "light".into(), ..Settings::default() }.clamped().theme, "light");
        assert_eq!(Settings { theme: "pink".into(), ..Settings::default() }.clamped().theme, "system");
        let old: Settings = serde_json::from_str(r#"{"sound":true}"#).unwrap();
        assert_eq!(old.theme, "system");
    }

    #[test]
    fn closed_once_defaults_off_and_survives_save_and_apply() {
        assert!(!Settings::default().closed_once);
        let dir = tmp("closed");
        let p = dir.join("settings.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&p, r#"{"sound":true}"#).unwrap(); // an old file without the field
        assert!(!Settings::load(&p).closed_once);
        let mut s = Settings { closed_once: true, ..Settings::default() };
        s.save(&p).unwrap();
        assert!(Settings::load(&p).closed_once);
        s.apply(serde_json::from_value(serde_json::to_value(s.view(false, false)).unwrap()).unwrap()); // saving from Settings keeps it
        assert!(s.closed_once);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pets_are_off_by_default() {
        let s = Settings::default();
        assert!(!s.pets);
        assert_eq!(s.pets_offset, 12);
        let dir = tmp("pets");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, r#"{"sound":true}"#).unwrap();
        let l = Settings::load(&p);
        assert!(!l.pets && l.pets_offset == 12);
        std::fs::write(&p, r#"{"pets":true,"pets_offset":300}"#).unwrap();
        let l = Settings::load(&p);
        assert!(l.pets && l.pets_offset == 300);
        std::fs::remove_dir_all(&dir).ok();
        let c = |n| Settings { pets_offset: n, ..Settings::default() }.clamped().pets_offset;
        assert_eq!((c(-5), c(99_999)), (0, 10_000));
        let v = Settings { pets: true, pets_offset: 40, ..Settings::default() }.view(false, false);
        assert!(v.pets && v.pets_offset == 40);
        let mut input: SettingsIn = serde_json::from_str(&serde_json::to_string(&Settings::default().view(false, false)).unwrap()).unwrap();
        input.pets = true;
        input.pets_offset = 40;
        let mut s = Settings::default();
        s.apply(input);
        assert!(s.pets && s.pets_offset == 40);
    }

    #[test]
    fn pets_scale_is_small_medium_or_large() {
        assert_eq!(Settings::default().pets_scale, 6);
        let dir = tmp("scale");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, r#"{"pets":true}"#).unwrap();
        assert_eq!(Settings::load(&p).pets_scale, 6);
        std::fs::write(&p, r#"{"pets_scale":8}"#).unwrap();
        assert_eq!(Settings::load(&p).pets_scale, 8);
        std::fs::remove_dir_all(&dir).ok();
        let c = |n| Settings { pets_scale: n, ..Settings::default() }.clamped().pets_scale;
        assert_eq!([0, 4, 5, 6, 7, 8, 9, 255].map(c), [4, 4, 6, 6, 8, 8, 8, 8]);
        assert_eq!(Settings { pets_scale: 4, ..Settings::default() }.view(false, false).pets_scale, 4);
        let mut input: SettingsIn = serde_json::from_str(&serde_json::to_string(&Settings::default().view(false, false)).unwrap()).unwrap();
        input.pets_scale = 7;
        let mut s = Settings::default();
        s.apply(input);
        assert_eq!(s.pets_scale, 8);
    }

    #[test]
    fn an_older_file_keeps_its_values() {
        let dir = tmp("older");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, r##"{"sound":true,"wardrobe":{"harbor-tool":{"accessory":"crown","color":"#e5534b"}},"unknown_field":1}"##).unwrap();
        let s = Settings::load(&p);
        assert!(s.sound);
        assert_eq!(s.wardrobe["harbor-tool"], Look { accessory: "crown".into(), color: "#e5534b".into() });
        assert_eq!(Settings { sound: false, wardrobe: Default::default(), ..s }, Settings::default());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_broken_file_gives_defaults_and_is_kept() {
        let dir = tmp("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, "{ not json").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        assert_eq!(std::fs::read_to_string(dir.join("settings.json.bad")).unwrap(), "{ not json");
        let missing = dir.join("none.json");
        assert_eq!(Settings::load(&missing), Settings::default());
        assert!(!dir.join("none.json.bad").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn clamps_out_of_range_values() {
        let c = |f: fn(&mut Settings)| { let mut s = Settings::default(); f(&mut s); s.clamped() };
        assert_eq!(c(|s| s.ask_wait_s = 2).ask_wait_s, 5);
        assert_eq!(c(|s| s.ask_wait_s = 90).ask_wait_s, 30);
        assert_eq!(c(|s| s.limit_warning_percent = 10).limit_warning_percent, 50);
        assert_eq!(c(|s| s.limit_warning_percent = 100).limit_warning_percent, 99);
        assert_eq!(c(|s| s.screensaver_min = 0).screensaver_min, 1);
        assert_eq!(c(|s| s.screensaver_min = 500).screensaver_min, 120);
        assert_eq!(c(|s| s.brightness = 0).brightness, 10);
        assert_eq!(c(|s| s.brightness = 250).brightness, 100);
        let mut s = Settings::default();
        s.wardrobe.insert("a".into(), Look { accessory: "hat".into(), color: "red".into() });
        s.wardrobe.insert("b".into(), Look { accessory: "hat".into(), color: "#4f7fe8".into() });
        let s = s.clamped();
        assert!(!s.wardrobe.contains_key("a"));
        assert!(s.wardrobe.contains_key("b"));
    }

    #[test]
    fn saves_and_loads() {
        let dir = tmp("save").join("not").join("yet");
        let p = dir.join("settings.json");
        let mut s = Settings::default();
        s.sound = true;
        s.brightness = 40;
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1);
        std::fs::remove_dir_all(tmp("save")).ok();
    }

    #[test]
    fn view_and_apply() {
        let mut s = Settings::default();
        s.wardrobe.insert("x".into(), Look { accessory: "hat".into(), color: "#112233".into() });
        let v = s.view(true, false);
        assert!(v.autostart);
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("\"api_key\""));
        assert!(json.contains("\"summary_model\":\"haiku\""));
        let mut input: SettingsIn = serde_json::from_str(&json).unwrap();
        input.sound = true;
        input.brightness = 5;
        s.apply(input);
        assert!(s.sound);
        assert_eq!(s.brightness, 10);
        assert!(s.wardrobe.contains_key("x"));
    }

    #[test]
    fn api_key_hint_apply_and_no_leak() {
        let mut s = Settings::default();
        assert_eq!(s.view(false, false).api_key_hint, None);
        let mut i: SettingsIn = serde_json::from_str(&serde_json::to_string(&s.view(false, false)).unwrap()).unwrap();
        assert_eq!(i.api_key, None);
        i.api_key = Some(Secret("  sk-ant-secret-wxyz ".into()));
        s.apply(i.clone());
        assert_eq!(s.api_key.as_ref().map(|k| k.0.as_str()), Some("sk-ant-secret-wxyz"));
        let v = s.view(false, false);
        assert_eq!(v.api_key_hint.as_deref(), Some("\u{2026}wxyz"));
        assert!(!serde_json::to_string(&v).unwrap().contains("secret"));
        assert!(!format!("{s:?}").contains("secret") && !format!("{i:?}").contains("secret"));
        s.apply(SettingsIn { api_key: Some(Secret("abc1234".into())), ..i.clone() });
        assert_eq!(s.view(false, false).api_key_hint.as_deref(), Some("…"));
        s.apply(SettingsIn { api_key: Some(Secret("sk-ant-secret-wxyz".into())), ..i.clone() });
        i.api_key = None;
        s.apply(i.clone());
        assert_eq!(s.api_key.as_ref().map(|k| k.0.as_str()), Some("sk-ant-secret-wxyz"));
        i.api_key = Some(Secret("".into()));
        s.apply(i);
        assert_eq!(s.api_key, None);
        assert_eq!(s.view(false, false).api_key_hint, None);
    }

    // On the Mac this would write the fake key into the real Keychain item (account api_key); run by hand only.
    #[cfg_attr(target_os = "macos", ignore)]
    #[test]
    fn api_key_is_encrypted_on_disk_and_old_plain_migrates() {
        let dir = tmp("enc");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        // old format: plain key still loads, and is rewritten encrypted
        std::fs::write(&p, r#"{"api_key":"sk-ant-old-key"}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.own_key().as_deref(), Some("sk-ant-old-key"));
        s.save(&p).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(!text.contains("sk-ant-old-key") && !text.contains("\"api_key\"") && text.contains("\"api_key_enc\""));
        assert_eq!(Settings::load(&p).own_key().as_deref(), Some("sk-ant-old-key"));
        // garbage ciphertext: no key, no panic
        std::fs::write(&p, r#"{"api_key_enc":"AAAA"}"#).unwrap();
        #[cfg(windows)]
        assert_eq!(Settings::load(&p).own_key(), None);
        std::fs::write(&p, r#"{"api_key_enc":"@@@@"}"#).unwrap();
        assert_eq!(Settings::load(&p).own_key(), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn side_display_defaults_and_clamps() {
        let s = Settings::default();
        assert_eq!(s.widgets, WIDGET_IDS.iter().map(|w| w.to_string()).collect::<Vec<_>>()); // ruling: all nine on, in turn
        assert_eq!((s.widget_rotate_min, s.screensaver, s.strip_seam), (5, Saver::Shuffle, 68));
        let c = |f: fn(&mut Settings)| { let mut s = Settings::default(); f(&mut s); s.clamped() };
        assert_eq!(c(|s| s.widgets = vec!["c4".into(), "zz".into(), "a1".into(), "c4".into()]).widgets, vec!["c4".to_string(), "a1".to_string()]);
        assert!(c(|s| s.widgets.clear()).widgets.is_empty()); // an empty list is a choice: the side display stays black
        assert_eq!(c(|s| s.widget_rotate_min = 0).widget_rotate_min, 1);
        assert_eq!(c(|s| s.widget_rotate_min = 999).widget_rotate_min, 120);
        assert_eq!(c(|s| s.strip_seam = 2).strip_seam, 8);
        assert_eq!(c(|s| s.strip_seam = 200).strip_seam, 96);
    }

    #[test]
    fn side_display_survives_view_and_apply() {
        let mut s = Settings::default();
        let json = serde_json::to_string(&s.view(false, false)).unwrap();
        assert!(json.contains(r#""screensaver":"shuffle""#) && json.contains(r#""widgets":["a1","a2","a3","b1","b2","c1","c2","c3","c4"]"#));
        let mut input: SettingsIn = serde_json::from_str(&json).unwrap();
        input.screensaver = Saver::Giant;
        input.widgets = vec!["b2".into(), "c1".into()];
        input.strip_seam = 32;
        s.apply(input);
        assert_eq!((s.screensaver, s.strip_seam), (Saver::Giant, 32));
        assert_eq!(s.widgets, vec!["b2".to_string(), "c1".to_string()]);
        assert_eq!(s.ambient(), crate::ambient::Config { widgets: s.widgets.clone(), rotate_min: 5, saver: Saver::Giant, saver_min: 10, night: false });
    }

    #[test]
    fn new_settings_have_safe_defaults_and_bounds() {
        let d = Settings::default();
        assert_eq!((d.project_root.as_deref(), d.night, d.night_start_min, d.night_end_min, d.hotkey), (None, false, 1380, 420, true));
        let mut s = Settings { project_root: Some("  ".into()), night_start_min: 5000, night_end_min: 1440, ..Settings::default() };
        for k in ["clients", "personal/kaido", "../up", "C:/x", "/abs", "a//b", ""] { s.project_folders.insert(k.into(), FolderRole::Group); }
        let s = s.clamped();
        assert_eq!(s.project_root, None);
        assert_eq!(s.project_folders.keys().cloned().collect::<Vec<_>>(), vec!["clients", "personal/kaido"]);
        assert_eq!((s.night_start_min, s.night_end_min), (1439, 1439));
        // an old settings.json without the new fields still loads
        let old: Settings = serde_json::from_str(r#"{"sound":true}"#).unwrap();
        assert!(old.sound && old.hotkey && old.project_folders.is_empty());
    }
}
