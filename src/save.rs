//! Persists settings, loadout, mode and career stats to a small `key=value`
//! file in the user's data directory. Unknown or malformed lines are ignored
//! so an old or hand-edited save never prevents the game from starting.
use crate::{
    attachments::Attachment,
    controls::{Bind, Bindings, key_from_id, key_id},
    game::*,
    skins::{self, SKINS},
    suits::{self, HELMETS, PAINTS, Suit},
    ui::CROSSHAIRS,
    weapons::{Arsenal, WEAPONS},
};
use bevy::prelude::*;
use fiveplay_net::sky::KEYS;
use std::path::PathBuf;

/// Lifetime totals across every match.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Career {
    pub kills: u32,
    pub deaths: u32,
    pub matches: u32,
    pub wins: u32,
    /// The furthest wave of zombies reached.
    pub best_wave: u32,
    /// Has finished the tutorial.
    pub trained: bool,
}

/// Everything the save file holds.
#[derive(Clone, PartialEq, Debug)]
pub struct SaveData {
    pub settings: SettingsData,
    pub weapon: usize,
    pub attachments: [Attachment; WEAPONS.len()],
    pub skins: [usize; WEAPONS.len()],
    pub suit: Suit,
    pub mode: Mode,
    pub map: Map,
    /// The weather offline; none is a random one each match.
    pub weather: Option<u8>,
    pub career: Career,
    /// Multiplayer server address and player name.
    pub server: String,
    pub name: String,
    /// Servers joined before, newest first.
    pub recent: Vec<String>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SettingsData {
    pub sensitivity: f32,
    pub fov: f32,
    pub volume: f32,
    pub shadows: bool,
    pub crosshair: usize,
    pub show_fps: bool,
    pub fullscreen: bool,
    pub bindings: Bindings,
    pub pad_sensitivity: f32,
    pub pad_invert: bool,
    pub touch: crate::touch::Layout,
    pub quality: crate::graphics::Quality,
    pub fps_cap: u32,
    pub render_scale: u32,
    pub colour_mode: crate::colours::ColourMode,
    pub language: crate::lang::Language,
    pub text_size: u32,
    pub minimap: bool,
    pub headshot_ding: bool,
}
impl From<&Settings> for SettingsData {
    fn from(s: &Settings) -> Self {
        Self {
            sensitivity: s.sensitivity,
            fov: s.fov,
            volume: s.volume,
            shadows: s.shadows,
            crosshair: s.crosshair,
            show_fps: s.show_fps,
            fullscreen: s.fullscreen,
            bindings: s.bindings,
            pad_sensitivity: s.pad_sensitivity,
            pad_invert: s.pad_invert,
            touch: s.touch,
            quality: s.quality,
            fps_cap: s.fps_cap,
            render_scale: s.render_scale,
            colour_mode: s.colour_mode,
            language: s.language,
            text_size: s.text_size,
            minimap: s.minimap,
            headshot_ding: s.headshot_ding,
        }
    }
}
impl SettingsData {
    pub fn apply(&self, s: &mut Settings) {
        s.sensitivity = self.sensitivity;
        s.fov = self.fov;
        s.volume = self.volume;
        s.shadows = self.shadows;
        s.crosshair = self.crosshair;
        s.show_fps = self.show_fps;
        s.fullscreen = self.fullscreen;
        s.bindings = self.bindings;
        s.pad_sensitivity = self.pad_sensitivity;
        s.pad_invert = self.pad_invert;
        s.touch = self.touch;
        s.quality = self.quality;
        s.fps_cap = self.fps_cap;
        s.render_scale = self.render_scale;
        s.colour_mode = self.colour_mode;
        s.language = self.language;
        s.text_size = self.text_size;
        s.minimap = self.minimap;
        s.headshot_ding = self.headshot_ding;
    }
}
impl Default for SaveData {
    fn default() -> Self {
        Self {
            settings: SettingsData::from(&Settings::default()),
            weapon: 0,
            attachments: Default::default(),
            skins: Default::default(),
            suit: Suit::default(),
            mode: Mode::FreeForAll,
            map: Map::Sector05,
            weather: None,
            career: Career::default(),
            server: String::new(),
            name: String::new(),
            recent: Vec::new(),
        }
    }
}

impl SaveData {
    pub fn serialize(&self) -> String {
        let s = &self.settings;
        let c = &self.career;
        let mut out = format!(
            "version=1\nsensitivity={}\nfov={}\nvolume={}\nshadows={}\ncrosshair={}\nfps={}\nweapon={}\nmode={}\nmap={}\nkills={}\ndeaths={}\nmatches={}\nwins={}\nbest_wave={}\n",
            s.sensitivity,
            s.fov,
            s.volume,
            s.shadows,
            s.crosshair,
            s.show_fps,
            self.weapon,
            self.mode.key(),
            self.map.key(),
            c.kills,
            c.deaths,
            c.matches,
            c.wins,
            c.best_wave,
        );
        out.push_str(&format!(
            "fullscreen={}\ntutorial={}\n",
            s.fullscreen, c.trained
        ));
        out.push_str(&format!(
            "pad_sensitivity={}\npad_invert={}\nquality={}\nfps_cap={}\nrender_scale={}\n",
            s.pad_sensitivity,
            s.pad_invert,
            s.quality.key(),
            s.fps_cap,
            s.render_scale
        ));
        out.push_str(&format!(
            "touch={}\ncolours={}\ntext_size={}\nminimap={}\nheadshot_ding={}\n",
            s.touch.save(),
            s.colour_mode.key(),
            s.text_size,
            s.minimap,
            s.headshot_ding
        ));
        out.push_str(&format!(
            "server={}
name={}
",
            self.server, self.name
        ));
        out.push_str(&format!(
            "weather={}\n",
            self.weather.map_or("random", |w| KEYS[w as usize])
        ));
        out.push_str(&format!("language={}\n", s.language.key()));
        let fitted: Vec<&str> = self.attachments.iter().map(|a| a.key()).collect();
        out.push_str(&format!("attachments={}\n", fitted.join(",")));
        let skins: Vec<&str> = self.skins.iter().map(|&i| SKINS[i].key).collect();
        out.push_str(&format!("skins={}\n", skins.join(",")));
        out.push_str(&format!(
            "armour={}\nhelmet={}\n",
            PAINTS[self.suit.paint].key, HELMETS[self.suit.helmet].key
        ));
        if !self.recent.is_empty() {
            out.push_str(&format!("recent={}\n", self.recent.join(",")));
        }
        for bind in Bind::ALL {
            if let Some(id) = key_id(s.bindings.get(bind)) {
                out.push_str(&format!("{}={id}\n", bind.save_key()));
            }
        }
        out
    }

    /// Parses a save, falling back to defaults for anything missing or out of range.
    pub fn parse(text: &str) -> Self {
        let mut data = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            let f = || value.parse::<f32>().ok().filter(|v| v.is_finite());
            let u = || value.parse::<u32>().ok();
            match key.trim() {
                "sensitivity" => {
                    if let Some(v) = f() {
                        data.settings.sensitivity = v.clamp(0.0005, 0.01);
                    }
                }
                "fov" => {
                    if let Some(v) = f() {
                        data.settings.fov = v.clamp(60., 120.);
                    }
                }
                "volume" => {
                    if let Some(v) = f() {
                        data.settings.volume = v.clamp(0., 1.);
                    }
                }
                "shadows" => {
                    if let Ok(v) = value.parse() {
                        data.settings.shadows = v;
                    }
                }
                "crosshair" => {
                    if let Some(v) = u().filter(|&v| (v as usize) < CROSSHAIRS.len()) {
                        data.settings.crosshair = v as usize;
                    }
                }
                "pad_sensitivity" => {
                    if let Some(v) = f() {
                        data.settings.pad_sensitivity = v.clamp(0.2, 3.);
                    }
                }
                "quality" => {
                    if let Some(q) = crate::graphics::Quality::from_key(value) {
                        data.settings.quality = q;
                    }
                }
                "language" => {
                    if let Some(l) = crate::lang::Language::from_key(value) {
                        data.settings.language = l;
                    }
                }
                "colours" => {
                    if let Some(m) = crate::colours::ColourMode::from_key(value) {
                        data.settings.colour_mode = m;
                    }
                }
                "touch" => data.settings.touch = crate::touch::Layout::load(value),
                "text_size" => {
                    if let Some(v) = crate::theme::TEXT_SIZES
                        .into_iter()
                        .find(|v| value.parse() == Ok(*v))
                    {
                        data.settings.text_size = v;
                    }
                }
                "minimap" => {
                    if let Ok(v) = value.parse() {
                        data.settings.minimap = v;
                    }
                }
                "headshot_ding" => {
                    if let Ok(v) = value.parse() {
                        data.settings.headshot_ding = v;
                    }
                }
                "render_scale" => {
                    if let Some(v) = u().filter(|v| crate::graphics::RENDER_SCALES.contains(v)) {
                        data.settings.render_scale = v;
                    }
                }
                "fps_cap" => {
                    if let Some(v) = u().filter(|v| crate::graphics::FPS_CAPS.contains(v)) {
                        data.settings.fps_cap = v;
                    }
                }
                "pad_invert" => {
                    if let Ok(v) = value.parse() {
                        data.settings.pad_invert = v;
                    }
                }
                "fullscreen" => {
                    if let Ok(v) = value.parse() {
                        data.settings.fullscreen = v;
                    }
                }
                key if key.starts_with("key_") => {
                    let bind = Bind::ALL.iter().find(|b| b.save_key() == key);
                    if let (Some(&bind), Some(code)) = (bind, key_from_id(value)) {
                        data.settings.bindings.set(bind, code);
                    }
                }
                "fps" => {
                    if let Ok(v) = value.parse() {
                        data.settings.show_fps = v;
                    }
                }
                "map" => {
                    if let Some(map) = Map::from_key(value) {
                        data.map = map;
                    }
                }
                "weather" => data.weather = fiveplay_net::sky::from_key(value),
                "weapon" => {
                    if let Some(v) = u().filter(|&v| (v as usize) < WEAPONS.len()) {
                        data.weapon = v as usize;
                    }
                }
                "attachments" => {
                    for (slot, key) in data.attachments.iter_mut().zip(value.split(',')) {
                        *slot = Attachment::from_key(key.trim()).unwrap_or_default();
                    }
                }
                "armour" => data.suit.paint = suits::paint_from_key(value).unwrap_or(0),
                "helmet" => data.suit.helmet = suits::helmet_from_key(value).unwrap_or(0),
                "skins" => {
                    for (slot, key) in data.skins.iter_mut().zip(value.split(',')) {
                        *slot = skins::from_key(key.trim()).unwrap_or(0);
                    }
                }
                "mode" => {
                    if let Some(mode) = Mode::from_key(value) {
                        data.mode = mode;
                    }
                }
                "server" => {
                    if value.len() <= 96 && value.chars().all(|c| c.is_ascii_graphic()) {
                        data.server = value.to_string();
                    }
                }
                "name" if !value.is_empty() => data.name = fiveplay_net::clean_name(value),
                "recent" => {
                    data.recent = value
                        .split(',')
                        .map(crate::net::Net::clean_pasted_address)
                        .filter(|a| !a.is_empty())
                        .take(8)
                        .collect();
                }
                "tutorial" => data.career.trained = value == "true",
                "kills" => data.career.kills = u().unwrap_or(data.career.kills),
                "deaths" => data.career.deaths = u().unwrap_or(data.career.deaths),
                "matches" => data.career.matches = u().unwrap_or(data.career.matches),
                "wins" => data.career.wins = u().unwrap_or(data.career.wins),
                "best_wave" => data.career.best_wave = u().unwrap_or(data.career.best_wave),
                _ => {}
            }
        }
        // Skins still have to be earned.
        if !data.suit.unlocked(&data.career) {
            data.suit = Suit::default();
        }
        for skin in &mut data.skins {
            if !skins::unlocked(*skin, data.career.kills) {
                *skin = 0;
            }
        }
        data
    }
}

/// `FIVEPLAY_SAVE` overrides the location; otherwise the platform's per-user
/// data directory, falling back to the working directory.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("FIVEPLAY_SAVE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
        });
    match base {
        Some(dir) => dir.join("fiveplay").join("save.cfg"),
        None => PathBuf::from("fiveplay_save.cfg"),
    }
}

/// The browser version keeps the save in the browser's local storage.
#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "fiveplay-save";

pub fn load() -> SaveData {
    #[cfg(target_arch = "wasm32")]
    {
        let mut data = crate::platform::storage::get(STORAGE_KEY)
            .map_or_else(SaveData::default, |text| SaveData::parse(&text));
        data.settings.bindings.make_browser_safe();
        return data;
    }
    #[allow(unreachable_code)]
    let path = path();
    match std::fs::read_to_string(&path) {
        Ok(text) => SaveData::parse(&text),
        Err(_) => SaveData::default(),
    }
}

/// Whether the save already holds a graphics quality (chosen by the player
/// or on an earlier start).
pub fn quality_saved() -> bool {
    #[cfg(target_arch = "wasm32")]
    let text = crate::platform::storage::get(STORAGE_KEY).ok_or(());
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string(path());
    text.is_ok_and(|text| text.lines().any(|l| l.trim_start().starts_with("quality=")))
}

fn write(text: &str) {
    #[cfg(target_arch = "wasm32")]
    return crate::platform::storage::set(STORAGE_KEY, text);
    #[allow(unreachable_code)]
    let path = path();
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    // Write beside the target, then rename, so a crash mid-write never
    // leaves a truncated save behind.
    let tmp = path.with_extension("cfg.tmp");
    let result = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path));
    if let Err(err) = result {
        warn!("Could not write save file {}: {err}", path.display());
    }
}

fn snapshot(
    settings: &Settings,
    arsenal: &Arsenal,
    session: &Session,
    career: &Career,
    net: &crate::net::Net,
    range: &crate::practice::Range,
) -> String {
    // The practice range is not a choice to remember.
    let (map, mode) = match session.mode {
        Mode::Range => range.before.unwrap_or_default(),
        mode => (session.map, mode),
    };
    SaveData {
        settings: SettingsData::from(settings),
        weapon: arsenal.selected,
        attachments: arsenal.attachments,
        skins: arsenal.skins,
        suit: arsenal.suit,
        mode,
        map,
        weather: session.weather,
        career: *career,
        server: net.address.clone(),
        recent: net.recent.clone(),
        name: net.name.clone(),
    }
    .serialize()
}

/// Writes the save whenever its contents change, except mid-match (stats are
/// flushed on pause, death, results or exit) and during the smoke test.
pub fn autosave(
    settings: Res<Settings>,
    arsenal: Res<Arsenal>,
    session: Res<Session>,
    career: Res<Career>,
    options: Res<RunOptions>,
    (net, range): (Res<crate::net::Net>, Res<crate::practice::Range>),
    mut exits: MessageReader<AppExit>,
    mut last: Local<Option<String>>,
) {
    let exiting = exits.read().count() > 0;
    if options.smoke_test || session.screen == Screen::Loading {
        return;
    }
    // Online matches have no pause, so stats are saved as they change.
    if session.screen == Screen::Playing && !exiting && !net.active() {
        return;
    }
    let text = snapshot(&settings, &arsenal, &session, &career, &net, &range);
    if exiting {
        // Run behind any queued writes so the last snapshot wins. Wait even
        // when it is unchanged because its background write may still be queued.
        let changed = last.as_deref().is_some_and(|prev| prev != text.as_str());
        let (done, finished) = std::sync::mpsc::channel();
        crate::background::blocking(move || {
            if changed {
                write(&text);
            }
            let _ = done.send(());
        });
        let _ = finished.recv();
    } else if last.as_deref() != Some(text.as_str()) {
        // First pass after loading just records the baseline.
        if last.is_some() {
            let job = text.clone();
            crate::background::blocking(move || write(&job));
        }
        *last = Some(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let data = SaveData {
            attachments: std::array::from_fn(|i| Attachment::ALL[i % 4]),
            skins: [0, 1, 2, 0, 1, 2, 1, 0, 2, 1],
            suit: Suit {
                paint: 1,
                helmet: 1,
            },
            settings: SettingsData {
                sensitivity: 0.0035,
                fov: 105.,
                volume: 0.70000005,
                shadows: false,
                crosshair: 4,
                show_fps: false,
                fullscreen: true,
                pad_sensitivity: 1.7,
                pad_invert: true,
                touch: crate::touch::Layout::default().mirrored(),
                quality: crate::graphics::Quality::Medium,
                fps_cap: 60,
                render_scale: 70,
                colour_mode: crate::colours::ColourMode::RedGreen,
                language: crate::lang::Language::French,
                text_size: 140,
                minimap: false,
                headshot_ding: false,
                bindings: {
                    let mut b = Bindings::default();
                    b.set(Bind::Jump, KeyCode::KeyF);
                    b.set(Bind::Forward, KeyCode::ArrowUp);
                    b
                },
            },
            weapon: 3,
            mode: Mode::KillConfirmed,
            map: Map::Foundry,
            weather: Some(fiveplay_net::sky::FOG),
            career: Career {
                kills: 120,
                deaths: 45,
                matches: 9,
                wins: 6,
                best_wave: 11,
                trained: true,
            },
            server: "play.example.com:7777".into(),
            name: "ACE".into(),
            recent: vec!["play.example.com:7777".into(), "10.0.0.5".into()],
        };
        assert_eq!(SaveData::parse(&data.serialize()), data);
    }
    #[test]
    fn writes_and_loads_from_disk() {
        let dir = std::env::temp_dir().join(format!("fiveplay-test-{}", std::process::id()));
        let file = dir.join("nested").join("save.cfg");
        // Only this test touches the variable.
        unsafe { std::env::set_var("FIVEPLAY_SAVE", &file) };
        let mut data = SaveData::default();
        data.career.wins = 3;
        data.weapon = 2;
        write(&data.serialize());
        assert_eq!(load(), data);
        unsafe { std::env::remove_var("FIVEPLAY_SAVE") };
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn garbage_falls_back_to_defaults() {
        let parsed = SaveData::parse(
            "fov=NaN\nkey_jump=Escape\nkey_nope=KeyQ\nfullscreen=7\nmap=moon\nfps=maybe\nweapon=99\ncrosshair=-1\nmode=zzz\nkills=abc\nnonsense\n",
        );
        assert_eq!(parsed, SaveData::default());
        assert_eq!(SaveData::parse(""), SaveData::default());
    }
    #[test]
    fn out_of_range_values_are_clamped() {
        let parsed = SaveData::parse("fov=400\nvolume=-2\n");
        assert_eq!(parsed.settings.fov, 120.);
        assert_eq!(parsed.settings.volume, 0.);
    }
}
