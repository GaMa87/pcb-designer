//! User settings, saved as JSON in the configuration folder:
//! macOS `~/Library/Application Support/pcb-designer`, Windows `%APPDATA%\pcb-designer`,
//! elsewhere `$XDG_CONFIG_HOME/pcb-designer` (or `~/.config/pcb-designer`).
//! `PCB_DESIGNER_CONFIG` overrides the folder (tests, scripted screenshots).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use view::style::{LayerColor, LayerColors, Theme, parse_color_hex};

use crate::keymap::{Action, Keymap, Shortcut};
use crate::units::Unit;

const RECENT: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// Editors with a theme of their own (the others follow `theme`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub editor_themes: BTreeMap<view::style::Editor, Theme>,
    /// Display unit of lengths.
    pub unit: Unit,
    /// Recently opened or saved projects, newest first.
    pub recent: Vec<PathBuf>,
    /// Key bindings that differ from the defaults.
    pub keymap: BTreeMap<Action, Vec<Shortcut>>,
    pub mcp: McpSettings,
    /// The drawing tools' remembered style choices, by tool family (`schematic`,
    /// `board`, `library`, `array_pads`, `array_pins`; see `view::tool_memory`). Only the
    /// library editors' are saved here: the schematic's and board's are the project's
    /// (`workspace::PROJECT_TOOLS`, in its workspace).
    #[serde(skip_serializing_if = "no_app_tools", serialize_with = "app_tools", deserialize_with = "read_app_tools")]
    pub tools: BTreeMap<String, serde_json::Value>,
    /// The project of the last window closed: the app opens it when started without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_project: Option<PathBuf>,
    /// Where downloaded libraries are kept, KiCad's in `kicad/` and LCSC's parts in
    /// `lcsc/`; `None`: [`default_library_cache`].
    pub library_cache: Option<PathBuf>,
    /// An older setting: where KiCad's libraries were downloaded to. Still used until a
    /// [`Self::library_cache`] is chosen (which clears it).
    pub kicad_dir: Option<PathBuf>,
    /// More KiCad library folders searched (symbols or footprints folders, or single
    /// libraries), besides the downloaded ones.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kicad_folders: Vec<PathBuf>,
    /// The settings window's page and size.
    pub settings_window: crate::settings_ui::WindowMemory,
    /// Size of the user interface (egui's zoom factor; the canvases keep their zoom);
    /// `None`: 100 %.
    pub ui_scale: Option<f32>,
    /// Changed board layer colours per theme, as `#rrggbb[aa]`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub layer_colors: BTreeMap<Theme, BTreeMap<LayerColor, String>>,
    /// The most library item tabs open at once; `None`: [`LIBRARY_TABS`].
    pub library_tabs: Option<usize>,
    /// The ngspice shared library (libngspice); `None`: `NGSPICE_LIBRARY`, else the one
    /// that comes with the app.
    pub ngspice_library: Option<PathBuf>,
    /// Every simulation in a worker process (the library never loads into the app).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub simulation_process_only: bool,
    /// The editors show a crosshair at the pointer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub crosshair: bool,
    /// LCSC parts are left out: not offered for import, never searched online.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_lcsc: bool,
}

/// Tool families saved with the settings (not a project's).
fn is_app_tool(family: &str) -> bool {
    !crate::workspace::PROJECT_TOOLS.contains(&family)
}

fn no_app_tools(tools: &BTreeMap<String, serde_json::Value>) -> bool {
    !tools.keys().any(|k| is_app_tool(k))
}

fn app_tools<S: serde::Serializer>(tools: &BTreeMap<String, serde_json::Value>, s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(tools.iter().filter(|(k, _)| is_app_tool(k)))
}

/// Older files have the schematic and board ones too: left out.
fn read_app_tools<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, serde_json::Value>, D::Error> {
    let mut tools: BTreeMap<String, serde_json::Value> = Deserialize::deserialize(d)?;
    tools.retain(|k, _| is_app_tool(k));
    Ok(tools)
}

/// The default and the range of [`Settings::library_tabs`].
pub const LIBRARY_TABS: usize = 10;
pub const LIBRARY_TABS_RANGE: std::ops::RangeInclusive<usize> = 1..=50;

/// The UI scales offered.
pub const UI_SCALES: [f32; 8] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// The main window as last closed (points).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub fullscreen: bool,
}

/// The MCP server (agent access).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct McpSettings {
    pub port: u16,
    /// Start the server when the app starts.
    pub start: bool,
}

impl Default for McpSettings {
    fn default() -> Self {
        McpSettings { port: crate::agent::DEFAULT_PORT, start: false }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    // The browser's storage (`model::fs`).
    if cfg!(target_arch = "wasm32") {
        return Some("/config".into());
    }
    if let Some(dir) = std::env::var_os("PCB_DESIGNER_CONFIG") {
        return Some(dir.into());
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".config")))
    };
    base.map(|b| b.join("pcb-designer"))
}

/// Where downloaded libraries are kept by default: `<config>/library-cache`.
pub fn default_library_cache() -> Option<PathBuf> {
    config_dir().map(|d| d.join("library-cache"))
}

/// Moves downloads from where older versions kept them (`<config>/kicad`,
/// `<config>/easyeda`) into the default library cache, once (desktop only).
pub fn migrate_library_cache() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(config) = config_dir() {
        migrate_library_cache_in(&config);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn migrate_library_cache_in(config: &std::path::Path) {
    let cache = config.join("library-cache");
    for (old, new) in [("kicad", "kicad"), ("easyeda", "lcsc")] {
        let (from, to) = (config.join(old), cache.join(new));
        if from.is_dir() && !to.exists() {
            match std::fs::create_dir_all(&cache).and_then(|()| std::fs::rename(&from, &to)) {
                Ok(()) => log::info!("moved {} to {}", from.display(), to.display()),
                Err(e) => log::warn!("cannot move {} to {}: {e}", from.display(), to.display()),
            }
        }
    }
}

impl Settings {
    /// The most library item tabs open at once.
    pub fn max_library_tabs(&self) -> usize {
        self.library_tabs.unwrap_or(LIBRARY_TABS).clamp(*LIBRARY_TABS_RANGE.start(), *LIBRARY_TABS_RANGE.end())
    }

    pub fn path() -> Option<PathBuf> {
        config_dir().map(|d| d.join("settings.json"))
    }

    /// The saved settings (defaults if there are none or they can't be read).
    pub fn load() -> Settings {
        Self::path().map_or_else(Settings::default, |p| Self::load_from(&p))
    }

    pub fn load_from(path: &Path) -> Settings {
        match model::fs::read_to_string(path) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_else(|e| {
                log::warn!("ignoring settings {}: {e}", path.display());
                Settings::default()
            }),
            Err(_) => Settings::default(),
        }
    }

    /// Save what changed since `base` (the settings as this app loaded or last saved
    /// them), keeping what other running instances of the app saved meanwhile.
    pub fn save_changes(&self, base: &mut Settings) -> Result<(), String> {
        let path = Self::path().ok_or("no configuration folder")?;
        self.save_changes_to(base, &path, &[])
    }

    /// [`save_changes`](Self::save_changes), writing the top-level settings `always`
    /// even when this app didn't change them (the last project of a closing window).
    pub fn save_changes_always(&self, base: &mut Settings, always: &[&str]) -> Result<(), String> {
        let path = Self::path().ok_or("no configuration folder")?;
        self.save_changes_to(base, &path, always)
    }

    /// [`save_changes`](Self::save_changes) to `path`. Each top-level setting is
    /// written when this app changed it, else the file's is kept; the recent projects
    /// are merged (the ones added here first, the ones removed here left out).
    pub fn save_changes_to(&self, base: &mut Settings, path: &Path, always: &[&str]) -> Result<(), String> {
        use serde_json::{Map, Value};
        let object = |s: &Settings| match serde_json::to_value(s) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        let (ours, before) = (object(self), object(base));
        // Unreadable or missing: all of ours.
        let on_disk = model::fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str::<Settings>(&json).ok())
            .map(|s| (object(&s), s.recent));
        let merged = match on_disk {
            None => self.clone(),
            Some((mut disk, disk_recent)) => {
                let keys = ours.keys().chain(before.keys()).map(String::as_str).chain(always.iter().copied());
                let keys: Vec<String> = keys.map(str::to_string).collect();
                for key in &keys {
                    if ours.get(key) != before.get(key) || always.contains(&key.as_str()) {
                        match ours.get(key) {
                            Some(v) => disk.insert(key.clone(), v.clone()),
                            None => disk.remove(key),
                        };
                    }
                }
                let mut merged: Settings = serde_json::from_value(Value::Object(disk)).unwrap_or_else(|_| self.clone());
                if self.recent != base.recent {
                    let added = self.recent.iter().filter(|p| !base.recent.contains(p));
                    let kept = disk_recent.iter().filter(|p| !base.recent.contains(p) || self.recent.contains(p));
                    let mut recent: Vec<PathBuf> = Vec::new();
                    for p in added.chain(kept).chain(&self.recent) {
                        if !recent.contains(p) {
                            recent.push(p.clone());
                        }
                    }
                    recent.truncate(RECENT);
                    merged.recent = recent;
                }
                merged
            }
        };
        merged.save_to(path)?;
        *base = self.clone();
        Ok(())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            model::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let json = serde_json::to_string_pretty(self).expect("settings serialize");
        model::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Remember a project as the most recent one.
    pub fn add_recent(&mut self, path: &Path) {
        let path = model::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent.retain(|p| p != &path);
        self.recent.insert(0, path);
        self.recent.truncate(RECENT);
    }

    /// The layer colours (unreadable ones left out).
    pub fn layer_colors(&self) -> LayerColors {
        self.layer_colors
            .iter()
            .map(|(&t, m)| (t, m.iter().filter_map(|(&l, hex)| Some((l, parse_color_hex(hex)?))).collect()))
            .collect()
    }

    /// A UI scale within the offered range.
    pub fn ui_scale(&self) -> f32 {
        self.ui_scale.filter(|s| s.is_finite()).map_or(1.0, |s| s.clamp(UI_SCALES[0], UI_SCALES[7]))
    }

    /// Where KiCad's libraries are downloaded to.
    /// Where ngspice is and how to run it.
    pub fn engine(&self) -> sim::EngineSettings {
        sim::EngineSettings {
            library: self.ngspice_library.clone(),
            process_only: self.simulation_process_only,
            // The app is its own worker (main.rs).
            worker: sim::WorkerCommand::current_exe("--sim-worker"),
        }
    }

    /// Where downloaded libraries are kept.
    pub fn library_cache(&self) -> Option<PathBuf> {
        self.library_cache.clone().or_else(default_library_cache)
    }

    /// Where KiCad's libraries are downloaded to (`<cache>/kicad/<version>/`).
    pub fn kicad_dir(&self) -> Option<PathBuf> {
        self.kicad_dir.clone().or_else(|| self.library_cache().map(|d| d.join("kicad")))
    }

    /// Where fetched LCSC parts are kept.
    pub fn lcsc_cache(&self) -> Option<PathBuf> {
        self.library_cache().map(|d| d.join("lcsc"))
    }

    /// The default key bindings with the saved changes.
    pub fn keymap(&self) -> Keymap {
        let mut map = Keymap::default();
        for (&action, keys) in &self.keymap {
            map.set(action, keys.clone());
        }
        map
    }

    /// Remember the bindings of `map` that differ from the defaults.
    pub fn set_keymap(&mut self, map: &Keymap) {
        let defaults = Keymap::default();
        self.keymap = Action::ALL
            .iter()
            .filter(|&&a| map.shortcuts(a) != defaults.shortcuts(a))
            .map(|&a| (a, map.shortcuts(a).to_vec()))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use egui::Key;

    use super::*;

    #[test]
    fn old_downloads_move_into_the_library_cache() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path();
        std::fs::create_dir_all(config.join("kicad/10.0.8/symbols")).unwrap();
        std::fs::create_dir_all(config.join("easyeda/C1")).unwrap();
        // Already there: left alone.
        std::fs::create_dir_all(config.join("library-cache/lcsc")).unwrap();
        migrate_library_cache_in(config);
        assert!(config.join("library-cache/kicad/10.0.8/symbols").is_dir());
        assert!(!config.join("kicad").exists());
        assert!(config.join("easyeda/C1").is_dir());
        migrate_library_cache_in(config);

        let s = Settings { library_cache: Some("/cache".into()), ..Default::default() };
        assert_eq!(s.kicad_dir(), Some("/cache/kicad".into()));
        assert_eq!(s.lcsc_cache(), Some("/cache/lcsc".into()));
        let old = Settings { kicad_dir: Some("/old".into()), ..s };
        assert_eq!(old.kicad_dir(), Some("/old".into()), "the older setting still counts");
    }

    #[test]
    fn two_running_apps_keep_each_others_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (p1, p2, p3) = (dir.path().join("p1"), dir.path().join("p2"), dir.path().join("p3"));
        Settings { recent: vec![p1.clone()], ..Default::default() }.save_to(&path).unwrap();
        // Both start with the same file.
        let mut a = Settings::load_from(&path);
        let mut a_base = a.clone();
        let mut b = Settings::load_from(&path);
        let mut b_base = b.clone();

        a.theme = Theme::Light;
        a.add_recent(&p2);
        a.save_changes_to(&mut a_base, &path, &[]).unwrap();
        b.unit = Unit::Mil;
        b.add_recent(&p3);
        b.save_changes_to(&mut b_base, &path, &[]).unwrap();
        let saved = Settings::load_from(&path);
        assert_eq!((saved.theme, saved.unit), (Theme::Light, Unit::Mil));
        assert_eq!(saved.recent, vec![p3.clone(), p2.clone(), p1.clone()]);

        // A list cleared in one app keeps what the other added since.
        a.recent.clear();
        a.save_changes_to(&mut a_base, &path, &[]).unwrap();
        assert_eq!(Settings::load_from(&path).recent, vec![p3]);
        // Unchanged settings aren't written back: b's theme stays the file's.
        b.crosshair = true;
        b.save_changes_to(&mut b_base, &path, &[]).unwrap();
        assert_eq!(Settings::load_from(&path).theme, Theme::Light);
        // The window closed last names the last project, changed or not.
        a.last_project = Some(p1.clone());
        a.save_changes_to(&mut a_base, &path, &[]).unwrap();
        b.save_changes_to(&mut b_base, &path, &["last_project"]).unwrap();
        assert_eq!(Settings::load_from(&path).last_project, None);
    }

    #[test]
    fn project_settings_of_older_files_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let old = r#"{"theme": "light", "dock": {"left_width": 300}, "window": {"size": [900, 700]},
            "tools": {"board": {"route_mode": "walkaround"}, "library": {"x": 1}}}"#;
        std::fs::write(&path, old).unwrap();
        let mut s = Settings::load_from(&path);
        assert_eq!(s.theme, Theme::Light, "the rest still loads");
        assert_eq!(s.tools.keys().collect::<Vec<_>>(), ["library"]);
        // In memory the app keeps the project's families; they aren't written.
        let mut base = s.clone();
        s.tools.insert("board".into(), serde_json::json!({"route_mode": "shove"}));
        s.unit = Unit::Mil;
        s.save_changes_to(&mut base, &path, &[]).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(!["\"dock\"", "\"window\"", "\"board\""].iter().any(|k| json.contains(k)), "{json}");
        assert!(json.contains("library"), "{json}");
    }

    #[test]
    fn round_trip_and_recent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/settings.json");
        assert_eq!(Settings::load_from(&path), Settings::default());
        let mut s = Settings {
            theme: Theme::Light,
            unit: Unit::Mil,
            editor_themes: BTreeMap::from([(view::style::Editor::Pcb, Theme::Dark)]),
            kicad_folders: vec![dir.path().join("my.pretty")],
            ..Default::default()
        };
        for i in 0..12 {
            s.add_recent(&dir.path().join(format!("p{i}")));
        }
        s.add_recent(&dir.path().join("p5"));
        assert_eq!(s.recent.len(), RECENT);
        assert_eq!(s.recent[0], dir.path().join("p5"));
        let mut map = Keymap::default();
        map.set(Action::PcbZone, vec![Shortcut::shift(Key::Z)]);
        s.set_keymap(&map);
        assert_eq!(s.keymap.len(), 1, "only changes are stored");
        s.save_to(&path).unwrap();
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded, s);
        assert_eq!(loaded.keymap().shortcuts(Action::PcbZone), &[Shortcut::shift(Key::Z)]);
        assert_eq!(loaded.keymap().shortcuts(Action::Undo), Keymap::default().shortcuts(Action::Undo));
        // Unknown or broken files fall back to the defaults.
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Settings::load_from(&path), Settings::default());
    }
}
