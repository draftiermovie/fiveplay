use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};
#[derive(Resource, Default)]
pub struct RunOptions {
    pub smoke_test: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Loading,
    Menu,
    Loadout,
    Settings,
    /// Key rebinding, reached from Settings.
    Controls,
    /// Moving and resizing the touch buttons, reached from Controls.
    TouchEdit,
    Profile,
    Playing,
    Paused,
    Dead,
    Results,
    /// Pre-match map + mode vote.
    Vote,
    /// The list of online servers.
    Servers,
    /// Watching a replay, and the list of saved ones.
    Replay,
    Replays,
    /// The map editor, its menu, and the list of player-made maps.
    Editor,
    EditorMenu,
    Maps,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    FreeForAll,
    TeamDeathmatch,
    CaptureTheFlag,
    KingOfTheHill,
    /// Free for all; every kill moves you to the next weapon of a fixed
    /// ladder, and a kill with the last one wins (see `fiveplay_net::GUN_LADDER`).
    GunGame,
    /// Teams; a kill only scores once a teammate picks up the dropped tag,
    /// and the victim's team can deny it (see `objective`).
    KillConfirmed,
    /// Everyone together against waves of zombies (see `horde`).
    Zombies,
    /// The last one alive wins (see `royale`): always on Haven.
    Royale,
    /// The practice range (see `practice`): not a match, so not in `ALL`.
    Range,
}
impl Mode {
    pub const ALL: [Mode; 8] = [
        Mode::FreeForAll,
        Mode::TeamDeathmatch,
        Mode::CaptureTheFlag,
        Mode::KingOfTheHill,
        Mode::GunGame,
        Mode::KillConfirmed,
        Mode::Zombies,
        Mode::Royale,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Mode::FreeForAll => "FREE FOR ALL",
            Mode::TeamDeathmatch => "TEAM DEATHMATCH",
            Mode::CaptureTheFlag => "CAPTURE THE FLAG",
            Mode::KingOfTheHill => "KING OF THE HILL",
            Mode::GunGame => "GUN GAME",
            Mode::KillConfirmed => "KILL CONFIRMED",
            Mode::Zombies => "ZOMBIES",
            Mode::Royale => "BATTLE ROYALE",
            Mode::Range => "PRACTICE",
        }
    }
    /// Short name used in the save file.
    pub fn key(self) -> &'static str {
        match self {
            Mode::FreeForAll => "ffa",
            Mode::TeamDeathmatch => "tdm",
            Mode::CaptureTheFlag => "ctf",
            Mode::KingOfTheHill => "koth",
            Mode::GunGame => "gun",
            Mode::KillConfirmed => "kc",
            Mode::Zombies => "zombies",
            Mode::Royale => "royale",
            Mode::Range => "range",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
    /// Blue against Red (with zombies, Blue against the dead).
    pub fn teams(self) -> bool {
        !matches!(
            self,
            Mode::FreeForAll | Mode::GunGame | Mode::Royale | Mode::Range
        )
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Map {
    /// The original enclosed concrete arena.
    #[default]
    Sector05,
    /// Open grass platforms with stone walls, high in the sky.
    Skyreach,
    /// A dusk-lit container yard with raised gantries at both ends.
    Foundry,
    /// A woodland clearing at golden hour: a rock outcrop, pines, boulders
    /// and fallen logs.
    Timberline,
    /// A polar station at night, snowed in and ringed by ice.
    Glacier,
    /// A city crossroads at nightfall: shops, buses, taxis and neon.
    Downtown,
    /// The subway station under it: trains, platforms and ticket halls.
    Metro,
    /// The island of battle royale: only used with `Mode::Royale`.
    Haven,
    /// One made in the map editor: its `fiveplay_net::plan` id.
    Custom(u8),
    /// The practice range: only used with `Mode::Range`, so not in `ALL`.
    Range,
}
impl Map {
    /// The maps of the main menu.
    pub const MENU: [Map; 8] = [
        Map::Sector05,
        Map::Skyreach,
        Map::Foundry,
        Map::Timberline,
        Map::Glacier,
        Map::Downtown,
        Map::Metro,
        Map::Haven,
    ];
    /// The maps every mode but battle royale can be played on.
    pub const ALL: [Map; 7] = [
        Map::Sector05,
        Map::Skyreach,
        Map::Foundry,
        Map::Timberline,
        Map::Glacier,
        Map::Downtown,
        Map::Metro,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Map::Sector05 => "SECTOR 05",
            Map::Skyreach => "SKYREACH",
            Map::Foundry => "FOUNDRY",
            Map::Timberline => "TIMBERLINE",
            Map::Glacier => "GLACIER",
            Map::Downtown => "DOWNTOWN",
            Map::Metro => "METRO",
            Map::Haven => "HAVEN",
            Map::Range => "RANGE",
            Map::Custom(id) => fiveplay_net::plan::name(id),
        }
    }
    /// Short name used in the save file.
    pub fn key(self) -> &'static str {
        match self {
            Map::Sector05 => "sector05",
            Map::Skyreach => "skyreach",
            Map::Foundry => "foundry",
            Map::Timberline => "timberline",
            Map::Glacier => "glacier",
            Map::Downtown => "downtown",
            Map::Metro => "metro",
            Map::Haven => "haven",
            Map::Range => "range",
            Map::Custom(_) => "custom",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::MENU.into_iter().find(|m| m.key() == key)
    }
}
/// Battle royale and Haven only go together: what the other one becomes
/// after picking `map` or `mode`.
pub fn mode_for(map: Map, mode: Mode) -> Mode {
    match (map, mode) {
        (Map::Haven, _) => Mode::Royale,
        (_, Mode::Royale) => Mode::FreeForAll,
        _ => mode,
    }
}
pub fn map_for(mode: Mode, map: Map) -> Map {
    match (mode, map) {
        (Mode::Royale, _) => Map::Haven,
        (_, Map::Haven) => Map::Sector05,
        _ => map,
    }
}
#[derive(Resource)]
pub struct Session {
    pub screen: Screen,
    pub mode: Mode,
    pub map: Map,
    /// The weather or time of day of this match (`fiveplay_net::sky`), and
    /// the choice for the next one offline (none: random).
    pub sky: u8,
    pub weather: Option<u8>,
    pub kills: u32,
    pub deaths: u32,
    pub blue: u32,
    pub red: u32,
    pub remaining: f32,
    pub notice: String,
    pub notice_time: f32,
    pub hit: f32,
    pub damage: f32,
    pub damage_angle: f32,
    pub elapsed: f32,
    /// Where Settings returns to: the main menu or the pause menu.
    pub settings_from: Screen,
    /// Where Resume returns to: the match, or spectating while dead.
    pub paused_from: Screen,
    /// Where a replay was started: the results or the list.
    pub replay_from: Screen,
    /// Where the list of maps was opened: the main menu or the pause menu.
    pub maps_from: Screen,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            screen: Screen::Loading,
            mode: Mode::FreeForAll,
            map: Map::Sector05,
            sky: 0,
            weather: None,
            kills: 0,
            deaths: 0,
            blue: 0,
            red: 0,
            remaining: 300.,
            notice: String::new(),
            notice_time: 0.,
            hit: 0.,
            damage: 0.,
            damage_angle: 0.,
            elapsed: 0.,
            settings_from: Screen::Menu,
            paused_from: Screen::Playing,
            replay_from: Screen::Menu,
            maps_from: Screen::Menu,
        }
    }
}
#[derive(Resource)]
pub struct Settings {
    pub sensitivity: f32,
    pub fov: f32,
    pub volume: f32,
    pub shadows: bool,
    pub crosshair: usize,
    pub show_fps: bool,
    pub fullscreen: bool,
    pub bindings: crate::controls::Bindings,
    /// Controller look speed multiplier and vertical inversion.
    pub pad_sensitivity: f32,
    pub pad_invert: bool,
    /// Where the touch buttons are and how big.
    pub touch: crate::touch::Layout,
    /// Graphics preset and frame-rate limit (0 = none); see `graphics`.
    pub quality: crate::graphics::Quality,
    pub fps_cap: u32,
    /// 3D resolution in percent of the window (see `graphics`).
    pub render_scale: u32,
    /// Team colours (colour-blind modes), the minimap and the headshot ding.
    pub colour_mode: crate::colours::ColourMode,
    pub language: crate::lang::Language,
    /// Small text in percent of its normal size (`theme::TEXT_SIZES`).
    pub text_size: u32,
    pub minimap: bool,
    pub headshot_ding: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: 0.002,
            fov: 90.,
            volume: 0.4,
            shadows: true,
            crosshair: crate::ui::STANDARD_CROSSHAIR,
            show_fps: true,
            fullscreen: false,
            bindings: default(),
            pad_sensitivity: 1.,
            pad_invert: false,
            touch: default(),
            quality: default(),
            fps_cap: 0,
            render_scale: 100,
            colour_mode: default(),
            language: default(),
            text_size: 100,
            minimap: true,
            headshot_ding: true,
        }
    }
}
pub fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut cursor: Single<&mut CursorOptions>,
    time: Res<Time>,
    options: Res<RunOptions>,
    mut career: ResMut<crate::save::Career>,
    mut board: ResMut<crate::score::Scoreboard>,
    pad: Res<crate::gamepad::Pad>,
    net: Res<crate::net::Net>,
    mut was_locked: Local<bool>,
    (mouse, touch): (Res<ButtonInput<MouseButton>>, Res<crate::touch::Touch>),
) {
    board.tick(time.delta_secs());
    // In the browser, Esc releases the mouse before the game sees the key:
    // losing the lock while playing pauses, as Esc does elsewhere.
    // The browser also only locks the mouse right after a click: a click
    // into the game while it is not locked asks again.
    let mut lock_lost = false;
    let mut relock = false;
    if let Some(locked) = crate::platform::pointer_locked().filter(|_| !touch.active) {
        lock_lost = *was_locked && !locked && session.screen == Screen::Playing;
        *was_locked = locked;
        relock =
            !locked && session.screen == Screen::Playing && mouse.just_pressed(MouseButton::Left);
    }
    session.elapsed += time.delta_secs();
    session.hit = (session.hit - time.delta_secs()).max(0.);
    session.damage = (session.damage - time.delta_secs()).max(0.);
    session.notice_time = (session.notice_time - time.delta_secs()).max(0.);
    // Start toggles pause; B backs out of menus (it crouches while playing).
    let back = pad.back && !matches!(session.screen, Screen::Playing | Screen::Dead);
    if lock_lost {
        session.paused_from = Screen::Playing;
        session.screen = Screen::Paused;
    } else if keys.just_pressed(KeyCode::Escape) || pad.pause || back {
        session.screen = match session.screen {
            Screen::Playing | Screen::Dead => {
                session.paused_from = session.screen;
                Screen::Paused
            }
            Screen::Paused => session.paused_from,
            Screen::Loading => Screen::Loading,
            Screen::Settings => session.settings_from,
            Screen::Controls => Screen::Settings,
            Screen::TouchEdit => Screen::Controls,
            Screen::Replay => session.replay_from,
            Screen::Editor => Screen::EditorMenu,
            Screen::EditorMenu => Screen::Editor,
            Screen::Maps => session.maps_from,
            Screen::Replays => Screen::Profile,
            _ => Screen::Menu,
        };
    }
    let locked = session.screen == Screen::Playing;
    // Touch controls need the pointer free: a locked pointer reports no
    // positions, for fingers too.
    let hands = locked || session.screen == Screen::Editor;
    let capture = hands && !options.smoke_test && !touch.active;
    if cursor.visible == capture {
        cursor.visible = !capture;
    }
    // Releasing for one frame makes the next frame's lock a new request.
    let grab = if capture && !relock {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
    }
    // The match (clock, limits) keeps running while the player is dead.
    // Online, the server runs the clock and ends the match (see `net`).
    // Zombies go by waves instead (see `horde`).
    let clock = !matches!(session.mode, Mode::Range | Mode::Zombies | Mode::Royale);
    if (locked || session.screen == Screen::Dead) && !net.active() && clock {
        session.remaining = (session.remaining - time.delta_secs()).max(0.);
        if board.finished(&session) {
            session.screen = Screen::Results;
            career.matches += 1;
            if board.outcome(&session) == crate::score::Outcome::Win {
                career.wins += 1;
            }
        }
    }
}
/// True while a match is in progress behind a menu (pause or its settings).
pub fn match_paused(session: &Session) -> bool {
    match session.screen {
        Screen::Paused | Screen::Dead => true,
        Screen::Settings | Screen::Controls | Screen::TouchEdit => {
            session.settings_from == Screen::Paused
        }
        Screen::Maps => session.maps_from == Screen::Paused,
        _ => false,
    }
}
