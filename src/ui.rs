use crate::{
    attachments::Attachment,
    audio::AudioBank,
    controls::Bind,
    game::*,
    player::Player,
    save::Career,
    score::{self, Outcome, PLAYER, Scoreboard},
    weapons::{Arsenal, WEAPONS},
    world::BuildProgress,
};
use bevy::prelude::*;
use bevy::{
    picking::hover::Hovered,
    ui_widgets::{
        Activate, Button, Slider, SliderPrecision, SliderRange, SliderStep, SliderThumb,
        SliderValue, TrackClick, ValueChange,
    },
    window::{MonitorSelection, WindowMode},
};
#[derive(Resource, Default)]
pub struct Actions(pub Vec<Action>);
pub fn activate(
    event: On<Activate>,
    buttons: Query<&Action>,
    touch: Res<crate::touch::Touch>,
    mut actions: ResMut<Actions>,
) {
    // Letting go after scrolling with a finger is not a tap.
    if touch.dragged() {
        return;
    }
    if let Ok(action) = buttons.get(event.entity) {
        actions.0.push(*action);
    }
}
/// The pack's frames are light, so hover and selection are expressed as a tint
/// on the image node instead of swapping textures.
#[derive(Component, Clone, Copy)]
pub struct ButtonTint {
    base: Color,
    hover: Color,
}
pub fn hover(
    time: Res<Time>,
    focus: Res<crate::gamepad::PadFocus>,
    mut buttons: Query<(Entity, &Hovered, &mut ImageNode, &ButtonTint), With<Button>>,
) {
    let blend = 1.0 - (-18.0 * time.delta_secs()).exp();
    for (entity, hovered, mut image, tint) in &mut buttons {
        let lit = hovered.get() || focus.0 == Some(entity);
        let target = if lit { tint.hover } else { tint.base };
        image.color = image.color.mix(&target, blend);
    }
}
/// Scrolls a menu taller than the window (a phone's screen) with a finger
/// or the mouse wheel.
pub fn scroll(
    touch: Res<crate::touch::Touch>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut root: Query<(&mut ScrollPosition, &ComputedNode, &Node), With<UiRoot>>,
    kinds: Query<&SliderKind>,
    mut settings: ResMut<Settings>,
    mut commands: Commands,
) {
    // A finger that came down on a slider only to scroll puts it back.
    if touch.scrolling()
        && let Some((entity, before)) = touch.slid
        && let Ok(kind) = kinds.get(entity)
        && kind.get(&settings) != before
    {
        kind.set(&mut settings, before);
        commands.entity(entity).insert(SliderValue(before));
    }
    let step = match wheel.unit {
        bevy::input::mouse::MouseScrollUnit::Line => 60.,
        bevy::input::mouse::MouseScrollUnit::Pixel => 1.,
    };
    let by = touch.scroll + wheel.delta.y * step;
    if by == 0. {
        return;
    }
    for (mut at, node, style) in &mut root {
        if style.overflow.y != OverflowAxis::Scroll {
            continue;
        }
        let room = (node.content_size().y - node.size().y) * node.inverse_scale_factor();
        at.0.y = (at.0.y - by).clamp(0., room.max(0.));
    }
}
#[derive(Component)]
pub struct UiRoot(Screen);
#[derive(Component)]
pub struct Label(pub u8);
#[derive(Component)]
pub struct LoadingBar;
#[derive(Component)]
pub struct Crosshair;
#[derive(Component, Clone, Copy)]
pub enum Action {
    Play,
    Loadout,
    Settings,
    Profile,
    Quit,
    Back,
    Resume,
    Respawn,
    Shadows,
    Fullscreen,
    PadInvert,
    Controls,
    Rebind(Bind),
    PrevTarget,
    /// Vote for option 0..3 on the vote screen.
    Vote(usize),
    /// Start the match (pushed by the vote once the map is ready).
    Launch,
    NextTarget,
    ResetControls,
    Touch(crate::touch::Edit),
    Fps,
    Weapon(usize),
    /// Fit an attachment to the selected weapon.
    Attach(Attachment),
    /// Paint the selected weapon with a skin (see `skins`).
    Skin(usize),
    /// Wear an armour paint or a helmet (see `suits`).
    SuitPaint(usize),
    SuitHelmet(usize),
    /// Go to the practice range.
    Practice,
    /// The practice range with the tutorial, and skipping one of its steps.
    Tutorial,
    SkipStep,
    /// Connect to the server address shown on the main menu.
    Online,
    /// Start or finish typing the server address.
    EditServer,
    /// Start or finish typing the name other players see online.
    EditName,
    /// Install (or open the page of) the newer release on offer.
    Update,
    Minimap,
    HeadshotDing,
    /// Open the server browser, ask the servers again, or join row `n`.
    Browser,
    RefreshServers,
    JoinServer(usize),
    /// Step a choice back (`false`) or forward (`true`).
    Cycle(Pick, bool),
    /// Choose a map (main menu strip) or a reticle (loadout).
    PickMap(Map),
    PickCrosshair(usize),
    /// Settings back to their defaults (key bindings stay).
    ResetSettings,
    /// Open the project's page (or the download page in the browser).
    Github,
    /// Replays: watch or keep the match's best kill, the saved ones, and the
    /// controls while watching.
    WatchBest,
    SaveReplay,
    Replays,
    WatchReplay(usize),
    DeleteReplay(usize),
    ReplayPause,
    ReplayEyes,
    /// The map editor and the list of player-made maps.
    Editor(crate::editor::Act),
}
/// Window sizes offered in Settings (physical pixels).
const RESOLUTIONS: [(u32, u32); 3] = [(1920, 1080), (2560, 1440), (3840, 2160)];
/// Settings and menu choices with ‹ › arrows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Mode,
    Map,
    Weather,
    Quality,
    RenderScale,
    FpsCap,
    Resolution,
    Crosshair,
    TeamColours,
    TextSize,
    Language,
}
/// The choice after (or before) `current` in `list`, wrapping around.
pub fn step<T: PartialEq + Copy>(list: &[T], current: T, forward: bool) -> T {
    let i = list.iter().position(|&x| x == current).unwrap_or(0);
    let n = list.len();
    list[if forward {
        (i + 1) % n
    } else {
        (i + n - 1) % n
    }]
}
#[derive(Resource)]
pub struct UiState(pub Screen);
fn help(settings: &Settings) -> String {
    let b = &settings.bindings;
    format!(
        "{}{}{}{} MOVE    {} SPRINT    {} SLIDE    {} JUMP    LMB FIRE    RMB AIM    {} RELOAD    0-9 WEAPONS    {} KNIFE    {} HOOK    {} FRAG    {} SMOKE    {} FLASH    {} SCORES    T CHAT    ESC PAUSE",
        b.name(Bind::Forward),
        b.name(Bind::Left),
        b.name(Bind::Back),
        b.name(Bind::Right),
        b.name(Bind::Sprint),
        b.name(Bind::Crouch),
        b.name(Bind::Jump),
        b.name(Bind::Reload),
        b.name(Bind::Melee),
        b.name(Bind::Hook),
        b.name(Bind::Grenade),
        b.name(Bind::Smoke),
        b.name(Bind::Flash),
        b.name(Bind::Scoreboard),
    )
}
/// Crosshairs, in selection order (drawn by `tools/make_crosshairs.py`). The
/// dark outline keeps them legible on dark floors and bright trim alike.
pub const CROSSHAIRS: [(&str, &str); 9] = [
    ("CROSS", "ui/crosshairs/cross.png"),
    ("CROSS + DOT", "ui/crosshairs/cross_dot.png"),
    ("CIRCLE", "ui/crosshairs/circle_dot.png"),
    ("TARGET", "ui/crosshairs/target.png"),
    ("BRACKETS", "ui/crosshairs/brackets.png"),
    ("CHEVRONS", "ui/crosshairs/chevrons.png"),
    ("RETICLE", "ui/crosshairs/reticle.png"),
    ("DOT", "ui/crosshairs/dot.png"),
    ("STANDARD", "ui/crosshairs/standard.png"),
];
/// The design's own reticle (four bars), the default.
pub const STANDARD_CROSSHAIR: usize = 8;
#[derive(Resource)]
pub struct Crosshairs {
    pub images: Vec<Handle<Image>>,
}
impl Crosshairs {
    /// Every texture the loading screen waits on.
    pub fn handles(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.images.iter()
    }
}
/// The interface's pictures and heading font.
#[derive(Resource)]
pub struct UiAssets {
    /// The FivePlay logo and word mark.
    pub banner: Handle<Image>,
    /// Montserrat (headings).
    pub display_font: Handle<Font>,
    /// Slanted HUD shapes (HP bar, match bar).
    pub hud: HudShapes,
    /// The live view of the player's soldier (see `suits`).
    pub player_preview: Handle<Image>,
    /// Vote card images.
    pub map_sector05: Handle<Image>,
    pub map_skyreach: Handle<Image>,
    pub map_foundry: Handle<Image>,
    pub map_timberline: Handle<Image>,
    pub map_glacier: Handle<Image>,
    pub map_downtown: Handle<Image>,
    pub map_metro: Handle<Image>,
    pub map_haven: Handle<Image>,
}
impl UiAssets {
    /// Every texture the loading screen waits on.
    pub fn handles(&self) -> impl Iterator<Item = &Handle<Image>> {
        [
            &self.banner,
            &self.map_sector05,
            &self.map_skyreach,
            &self.map_foundry,
            &self.map_timberline,
            &self.map_glacier,
            &self.map_downtown,
            &self.map_metro,
            &self.map_haven,
        ]
        .into_iter()
    }
}
use crate::theme::{self, Kind};
/// A flat panel: surface fill with a 1 px border (FivePlay UI v0.13).
fn panel(tint: Color, mut node: Node) -> impl Bundle {
    if node.border == UiRect::DEFAULT {
        node.border = UiRect::all(px(1));
    }
    let fill = if tint == Color::WHITE {
        theme::SURFACE
    } else {
        theme::hud_plate()
    };
    (
        node,
        BackgroundColor(fill),
        BorderColor::all(theme::BORDER),
        UiTransform::IDENTITY,
    )
}
/// A column of rows on a flat panel.
fn column_panel(
    parent: &mut ChildSpawnerCommands,
    padding: f32,
    children: impl FnOnce(&mut ChildSpawnerCommands),
) {
    sized_panel(parent, padding, 520., children);
}
/// A `column_panel` of another width (the server browser's is wide).
fn sized_panel(
    parent: &mut ChildSpawnerCommands,
    padding: f32,
    width: f32,
    children: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                width: px(width),
                max_width: percent(100),
                padding: UiRect::all(px(padding.min(28.))),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BORDER),
        ))
        .with_children(children);
}
pub fn text(parent: &mut ChildSpawnerCommands, value: &str, size: f32, color: Color) {
    parent.spawn((
        Text::new(crate::lang::tr(value)),
        theme::mono(size, 700),
        TextColor(color),
    ));
}
/// Body copy (JetBrains Mono medium).
pub fn body(parent: &mut ChildSpawnerCommands, value: &str, size: f32, color: Color) {
    parent.spawn((
        Text::new(crate::lang::tr(value)),
        theme::mono(size, 500),
        TextColor(color),
    ));
}
/// Small spaced capitals above a field or a section.
pub fn kicker(parent: &mut ChildSpawnerCommands, value: &str, color: Color) {
    parent.spawn((
        Text::new(crate::lang::tr(value)),
        theme::mono(12., 700),
        TextColor(color),
        bevy::text::LetterSpacing::Px(1.4),
    ));
}
/// A Montserrat ExtraBold heading.
fn heading(parent: &mut ChildSpawnerCommands, ui: &UiAssets, value: &str, size: f32, color: Color) {
    parent.spawn((
        Text::new(crate::lang::tr(value)),
        theme::display(&ui.display_font, size),
        TextColor(color),
    ));
}
fn label(parent: &mut ChildSpawnerCommands, value: &str, size: f32, color: Color, tag: u8) {
    parent.spawn((
        Text::new(value),
        theme::mono(size, 700),
        TextColor(color),
        Label(tag),
    ));
}
/// A flat button of `kind`, `height` px tall, filling its container's width.
pub fn flat_button(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    action: Action,
    kind: Kind,
    height: f32,
    size: f32,
) {
    let look = kind.look();
    parent
        .spawn((
            Button,
            Hovered::default(),
            action,
            look,
            Node {
                width: percent(100),
                min_height: px(height.max(44.)),
                padding: UiRect::axes(px(16), px(6)),
                border: UiRect::all(px(look.width)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(look.fill),
            BorderColor::all(look.edge),
            UiTransform::IDENTITY,
        ))
        .with_children(|p| text(p, title, size, kind.ink()));
}
pub fn button(parent: &mut ChildSpawnerCommands, _ui: &UiAssets, title: &str, action: Action) {
    flat_button(parent, title, action, Kind::Secondary, 50., 15.);
}
pub fn primary_button(
    parent: &mut ChildSpawnerCommands,
    _ui: &UiAssets,
    title: &str,
    action: Action,
) {
    flat_button(parent, title, action, Kind::Primary, 56., 15.);
}
fn online_button(parent: &mut ChildSpawnerCommands, title: &str, action: Action) {
    flat_button(parent, title, action, Kind::Multiplayer, 50., 14.);
}
pub fn danger_button(
    parent: &mut ChildSpawnerCommands,
    _ui: &UiAssets,
    title: &str,
    action: Action,
) {
    flat_button(parent, title, action, Kind::Danger, 50., 15.);
}
/// A small square icon button (the back arrow).
fn icon_button(parent: &mut ChildSpawnerCommands, icon: &str, action: Action) {
    let look = Kind::Secondary.look();
    parent
        .spawn((
            Button,
            Hovered::default(),
            action,
            look,
            Node {
                width: px(48),
                height: px(48),
                border: UiRect::all(px(1)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(theme::BORDER),
        ))
        .with_children(|p| text(p, icon, 20., theme::TEXT));
}
/// A screen's header: back arrow, kicker and title, with optional buttons
/// on the right (Kit3: ScreenHeader).
fn screen_header(
    parent: &mut ChildSpawnerCommands,
    ui: &UiAssets,
    kicker_text: &str,
    title: &str,
    back: bool,
    right: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            width: percent(100),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(20),
            ..default()
        })
        .with_children(|row| {
            if back {
                icon_button(row, "<-", Action::Back);
            }
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                flex_grow: 1.,
                ..default()
            })
            .with_children(|col| {
                if !kicker_text.is_empty() {
                    kicker(col, kicker_text, theme::ONLINE_TEXT);
                }
                heading(col, ui, title, 44., theme::TEXT);
            });
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(10),
                ..default()
            })
            .with_children(right);
        });
}
/// A fixed-width cell holding a button (rows of buttons side by side).
pub fn cell(
    parent: &mut ChildSpawnerCommands,
    width: Val,
    children: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            width,
            flex_grow: if width == Val::Auto { 1. } else { 0. },
            flex_shrink: if width == Val::Auto { 1. } else { 0. },
            flex_basis: if width == Val::Auto { px(0) } else { Val::Auto },
            ..default()
        })
        .with_children(children);
}
/// A settings row: a label on the left and the control on the right.
pub fn setting_row(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    control: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                width: percent(100),
                min_height: px(58),
                padding: UiRect::axes(px(20), px(6)),
                border: UiRect::all(px(1)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(16),
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BORDER),
        ))
        .with_children(|row| {
            row.spawn(Node {
                width: px(190),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|p| text(p, title, 14., theme::TEXT));
            row.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::End,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(control);
        });
}
/// `‹ value ›`: the arrows step back and forward through the choices.
pub fn selector(parent: &mut ChildSpawnerCommands, value: &str, prev: Action, next: Action) {
    let arrow = |p: &mut ChildSpawnerCommands, glyph: &str, action: Action| {
        let mut look = Kind::Secondary.look();
        look.fill = Color::NONE;
        look.edge = Color::NONE;
        p.spawn((
            Button,
            Hovered::default(),
            action,
            look,
            Node {
                width: px(44),
                height: px(44),
                border: UiRect::all(px(0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
        ))
        .with_children(|p| text(p, glyph, 18., theme::TEXT_MUTED));
    };
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|p| {
            arrow(p, "<", prev);
            p.spawn(Node {
                min_width: px(150),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|p| text(p, value, 14., theme::TEXT));
            arrow(p, ">", next);
        });
}
/// ON / OFF: the lit half is purple; clicking the other half switches.
fn toggle(parent: &mut ChildSpawnerCommands, on: bool, action: Action) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            ..default()
        })
        .with_children(|p| {
            for (caption, lit) in [("ON", on), ("OFF", !on)] {
                let mut look = Kind::Secondary.look();
                look.fill = if lit { theme::BRAND } else { theme::TRACK };
                look.hover_fill = if lit { theme::BRAND } else { theme::SELECTED };
                look.edge = look.fill;
                look.hover_edge = if lit { theme::BRAND } else { theme::BRAND };
                look.width = 0.;
                let ink = if lit { Color::WHITE } else { theme::HUD_DIM };
                let mut cmd = p.spawn((
                    Node {
                        width: px(56),
                        height: px(44),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(look.fill),
                    BorderColor::all(look.edge),
                ));
                if !lit {
                    cmd.insert((Button, Hovered::default(), action, look));
                }
                cmd.with_children(|p| text(p, caption, 13., ink));
            }
        });
}
/// The FivePlay banner (logo and word mark).
fn banner_title(parent: &mut ChildSpawnerCommands, ui: &UiAssets, _title: &str) {
    parent.spawn((
        ImageNode::new(ui.banner.clone()),
        Node {
            width: px(400),
            height: px(110),
            max_width: percent(100),
            ..default()
        },
    ));
}
/// A stat tile: big number with a caption (Kit3: StatTile).
fn stat_badge(parent: &mut ChildSpawnerCommands, _ui: &UiAssets, value: &str, caption: &str) {
    parent
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                padding: UiRect::axes(px(16), px(14)),
                border: UiRect::all(px(1)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BORDER),
        ))
        .with_children(|p| {
            kicker(p, caption, theme::TEXT_MUTED);
            p.spawn((
                Text::new(value),
                theme::mono(30., 800),
                TextColor(theme::TEXT),
            ));
        });
}
fn screen_title(screen: Screen, session: &Session, board: &Scoreboard) -> String {
    let title = match screen {
        Screen::Loading => "DEPLOYMENT SYSTEMS",
        Screen::Menu => "F I V E P L A Y",
        Screen::Loadout => "SELECT PRIMARY",
        Screen::Settings => "OPERATIONS / SETTINGS",
        Screen::Controls | Screen::TouchEdit => "OPERATIONS / CONTROLS",
        Screen::Vote => "VOTE FOR THE NEXT MATCH",
        Screen::Servers => "SERVER BROWSER",
        Screen::Profile => "SERVICE RECORD",
        Screen::Replay | Screen::Replays => "REPLAYS",
        Screen::Editor | Screen::EditorMenu | Screen::Maps => "MAP EDITOR",
        Screen::Paused => "MATCH PAUSED",
        Screen::Dead => {
            return match board.killed_by {
                Some(id) => format!("ELIMINATED BY {}", score::name(id)),
                None => "YOU WERE ELIMINATED".into(),
            };
        }
        Screen::Results => match (board.outcome(session), session.mode) {
            (Outcome::Win, _) => "VICTORY",
            (Outcome::Draw, _) => "DRAW",
            (Outcome::Loss, mode) if !mode.teams() => {
                return format!("{} PLACE", score::ordinal(board.place(PLAYER)));
            }
            (Outcome::Loss, _) => "DEFEAT",
        },
        Screen::Playing => "",
    };
    title.into()
}
/// How a mode is won, for the map preview line.
fn mode_goal(mode: Mode) -> String {
    match mode {
        Mode::FreeForAll => format!("first to {} kills", score::FFA_LIMIT),
        Mode::TeamDeathmatch => format!("first team to {} kills", score::TDM_LIMIT),
        Mode::CaptureTheFlag => format!("first to {} captures", crate::objective::CTF_LIMIT),
        Mode::KingOfTheHill => format!("first to {} s on the hill", crate::objective::KOTH_LIMIT),
        Mode::GunGame => "a kill with every weapon".into(),
        Mode::KillConfirmed => format!("first to {} tags", crate::objective::KC_LIMIT),
        Mode::Zombies => format!("survive {} waves", fiveplay_net::horde::LAST_WAVE),
        Mode::Royale => "the last one alive wins".into(),
        Mode::Range => String::new(),
    }
}
fn map_image(ui: &UiAssets, map: Map) -> Handle<Image> {
    match map {
        Map::Sector05 => ui.map_sector05.clone(),
        Map::Skyreach => ui.map_skyreach.clone(),
        Map::Foundry => ui.map_foundry.clone(),
        Map::Timberline => ui.map_timberline.clone(),
        Map::Glacier => ui.map_glacier.clone(),
        Map::Downtown => ui.map_downtown.clone(),
        Map::Metro => ui.map_metro.clone(),
        Map::Haven => ui.map_haven.clone(),
        Map::Custom(id) => match fiveplay_net::plan::get(id).map_or(0, |p| p.theme) {
            1 => ui.map_downtown.clone(),
            2 => ui.map_glacier.clone(),
            3 => ui.map_timberline.clone(),
            _ => ui.map_foundry.clone(),
        },
        // Never shown: the range is not on the map strip.
        Map::Range => ui.map_sector05.clone(),
    }
}
/// A text field look-alike: clicking it starts typing (Kit1: TextField).
pub fn text_field(
    parent: &mut ChildSpawnerCommands,
    caption: &str,
    value: &str,
    placeholder: &str,
    typing: bool,
    action: Action,
    width: Val,
) {
    parent
        .spawn(Node {
            width,
            flex_grow: if width == Val::Auto { 1. } else { 0. },
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        })
        .with_children(|col| {
            kicker(col, caption, theme::TEXT_MUTED);
            let mut look = Kind::Secondary.look();
            look.fill = theme::BG;
            look.hover_fill = theme::BG;
            if typing {
                look.edge = theme::BRAND;
                look.width = 2.;
            }
            col.spawn((
                Button,
                Hovered::default(),
                action,
                look,
                Node {
                    height: px(44),
                    padding: UiRect::horizontal(px(12)),
                    border: UiRect::all(px(look.width)),
                    align_items: AlignItems::Center,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(theme::BG),
                BorderColor::all(look.edge),
            ))
            .with_children(|p| {
                let (shown, colour) = if value.is_empty() && !typing {
                    (crate::lang::tr(placeholder), theme::DISABLED_TEXT)
                } else {
                    (
                        format!("{value}{}", if typing { "_" } else { "" }),
                        theme::TEXT,
                    )
                };
                p.spawn((Text::new(shown), theme::mono(14., 500), TextColor(colour)));
            });
        });
}
/// The row of buttons to the other screens.
fn nav(col: &mut ChildSpawnerCommands) {
    let web = cfg!(target_arch = "wasm32");
    col.spawn(Node {
        flex_direction: FlexDirection::Row,
        column_gap: px(10),
        ..default()
    })
    .with_children(|nav| {
        for (title, action) in [
            ("LOADOUT", Action::Loadout),
            ("SETTINGS", Action::Settings),
            ("PROFILE", Action::Profile),
        ] {
            cell(nav, Val::Auto, |p| {
                flat_button(p, title, action, Kind::Secondary, 68., 17.)
            });
        }
        if !web {
            cell(nav, Val::Auto, |p| {
                flat_button(p, "QUIT", Action::Quit, Kind::Danger, 68., 17.)
            });
        }
    });
}
fn main_menu(
    root: &mut ChildSpawnerCommands,
    ui: &UiAssets,
    session: &Session,
    net: &crate::net::Net,
    updater: &crate::update::Updater,
    career: &Career,
) {
    let web = cfg!(target_arch = "wasm32");
    root.spawn(Node {
        flex_direction: FlexDirection::Row,
        column_gap: px(48),
        flex_grow: 1.,
        // A low window (a phone) scrolls.
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|row| {
        // Left column.
        row.spawn(Node {
            width: px(600),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Column,
            row_gap: px(18),
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            })
            .with_children(|top| {
                banner_title(top, ui, "");
                top.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(14),
                    ..default()
                })
                .with_children(|line| {
                    text(
                        line,
                        &format!("v{}", crate::update::VERSION),
                        13.,
                        theme::TEXT,
                    );
                    body(line, "/   A FAST ARENA SHOOTER", 13., theme::TEXT_MUTED);
                    line.spawn(Node {
                        flex_grow: 1.,
                        ..default()
                    });
                    line.spawn(Node {
                        min_width: px(130),
                        flex_shrink: 0.,
                        ..default()
                    })
                    .with_children(|p| {
                        flat_button(p, "</> GITHUB", Action::Github, Kind::Secondary, 36., 13.)
                    });
                });
            });
            if let Some(caption) = updater.button() {
                primary_button(col, ui, &caption, Action::Update);
                label(col, "", 12., theme::ONLINE_TEXT, 13);
            }
            // Singleplayer: one big button with the mode and map pickers.
            col.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            })
            .with_children(|sp| {
                let look = Kind::Primary.look();
                sp.spawn((
                    Button,
                    Hovered::default(),
                    Action::Play,
                    look,
                    Node {
                        height: px(112),
                        padding: UiRect::horizontal(px(26)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    BackgroundColor(look.fill),
                    BorderColor::all(look.edge),
                ))
                .with_children(|b| {
                    b.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|t| {
                        heading(t, ui, "SINGLEPLAYER", 38., Color::WHITE);
                        let against = if session.mode == Mode::Zombies {
                            "You against the zombies  /  offline".into()
                        } else if session.mode == Mode::Royale {
                            format!("You + {} bots  /  offline", score::COMBATANTS - 1)
                        } else {
                            format!("You + {} bots  /  offline", score::OFFLINE - 1)
                        };
                        body(t, &against, 13., Color::WHITE);
                    });
                    text(b, "->", 30., Color::WHITE);
                });
                sp.spawn(Node {
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|row| {
                    // Lit up for whoever has not played yet.
                    let new = !career.trained && career.matches == 0;
                    for (title, action, lit) in [
                        ("TUTORIAL", Action::Tutorial, new),
                        ("PRACTICE RANGE", Action::Practice, false),
                        (
                            "MAP EDITOR",
                            Action::Editor(crate::editor::Act::List),
                            false,
                        ),
                    ] {
                        let kind = if lit { Kind::Selected } else { Kind::Secondary };
                        cell(row, Val::Auto, |p| {
                            flat_button(p, title, action, kind, 46., 14.)
                        });
                    }
                });
                let picks = vec![
                        (
                            "MODE",
                            session.mode.name(),
                            Action::Cycle(Pick::Mode, false),
                            Action::Cycle(Pick::Mode, true),
                        ),
                        (
                            "MAP",
                            session.map.name(),
                            Action::Cycle(Pick::Map, false),
                            Action::Cycle(Pick::Map, true),
                        ),
];
                let sky = vec![                        (
                            "WEATHER",
                            crate::weather::name(session.weather, session.map),
                            Action::Cycle(Pick::Weather, false),
                            Action::Cycle(Pick::Weather, true),
                        ),
                    ];
                for picks in [picks, sky] {
                sp.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|pick| {
for (caption, value, prev, next) in picks {
                        pick.spawn((
                            Node {
                                flex_grow: 1.,
                                flex_basis: px(0),
                                height: px(50),
                                padding: UiRect::left(px(16)),
                                border: UiRect::all(px(1)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                ..default()
                            },
                            BackgroundColor(theme::SURFACE),
                            BorderColor::all(theme::BORDER),
                        ))
                        .with_children(|p| {
                            kicker(p, caption, theme::TEXT_MUTED);
                            p.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|p| {
                                for (glyph, action) in [("<", prev), (">", next)] {
                                    if glyph == ">" {
                                        text(p, value, 14., theme::TEXT);
                                    }
                                    let mut look = Kind::Secondary.look();
                                    look.fill = Color::NONE;
                                    look.edge = Color::NONE;
                                    look.width = 0.;
                                    p.spawn((
                                        Button,
                                        Hovered::default(),
                                        action,
                                        look,
                                        Node {
                                            width: px(36),
                                            height: px(46),
                                            align_items: AlignItems::Center,
                                            justify_content: JustifyContent::Center,
                                            ..default()
                                        },
                                        BackgroundColor(Color::NONE),
                                        BorderColor::all(Color::NONE),
                                    ))
                                    .with_children(|p| text(p, glyph, 15., theme::TEXT_MUTED));
                                }
                            });
                        });
                    }
                });
                }
            });
            if web {
                nav(col);
            }
            // Multiplayer panel (Kit3: browser builds show the download note).
            col.spawn((
                Node {
                    padding: UiRect::axes(px(20), px(18)),
                    border: UiRect::all(px(2)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(14),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.063, 0.075, 0.106)),
                BorderColor::all(if web { theme::BORDER } else { theme::ONLINE }),
            ))
            .with_children(|mp| {
                mp.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::End,
                    ..default()
                })
                .with_children(|h| {
                    heading(h, ui, "MULTIPLAYER", 30., theme::TEXT);
                    body(h, "Up to 16 players per server", 13., theme::TEXT_MUTED);
                });
                if web {
                    body(
                        mp,
                        "Online play needs the downloaded game: Windows, macOS, Linux and Chromebook (Linux).",
                        13.,
                        theme::TEXT_MUTED,
                    );
                    flat_button(
                        mp,
                        "DOWNLOAD FIVEPLAY",
                        Action::Github,
                        Kind::Multiplayer,
                        50.,
                        14.,
                    );
                    return;
                }
                mp.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|fields| {
                    text_field(
                        fields,
                        "NAME",
                        &net.name,
                        "PLAYER",
                        net.editing_name,
                        Action::EditName,
                        px(180),
                    );
                    text_field(
                        fields,
                        "SERVER ADDRESS",
                        &net.address,
                        "host:7777  /  Ctrl+V pastes",
                        net.editing,
                        Action::EditServer,
                        Val::Auto,
                    );
                });
                mp.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10),
                    ..default()
                })
                .with_children(|buttons| {
                    cell(buttons, Val::Auto, |p| {
                        flat_button(
                            p,
                            "=  SERVER BROWSER",
                            Action::Browser,
                            Kind::Secondary,
                            50.,
                            14.,
                        )
                    });
                    cell(buttons, Val::Auto, |p| {
                        online_button(
                            p,
                            if net.failed {
                                "RETRY CONNECTION  ->"
                            } else {
                                "PLAY ONLINE  ->"
                            },
                            Action::Online,
                        )
                    });
                });
                label(mp, &net.status, 13., theme::ONLINE_TEXT, 12);
            });
            if !web {
            col.spawn(Node {
                flex_grow: 1.,
                ..default()
            });
                nav(col);
            }
        });
        // Right side: the selected map.
        row.spawn(Node {
            flex_grow: 1.,
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            padding: UiRect::top(px(30)),
            ..default()
        })
        .with_children(|col| {
            col.spawn((
                ImageNode {
                    image: map_image(ui, session.map),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    // As high as the left column, not as the picture.
                    height: px(0),
                    flex_grow: 1.,
                    border: UiRect::all(px(1)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::End,
                    ..default()
                },
                BorderColor::all(theme::BORDER),
            ))
            .with_children(|preview| {
                preview
                    .spawn((
                        Node {
                            padding: UiRect::axes(px(28), px(22)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            ..default()
                        },
                        BackgroundColor(theme::BG.with_alpha(0.88)),
                    ))
                    .with_children(|cap| {
                        heading(cap, ui, session.map.name(), 36., theme::TEXT);
                        body(
                            cap,
                            &format!(
                                "{}  /  {}{}",
                                session.mode.name(),
                                mode_goal(session.mode),
                                // These have no clock.
                                if matches!(session.mode, Mode::Zombies | Mode::Royale) {
                                    ""
                                } else {
                                    "  /  5 min"
                                }
                            ),
                            14.,
                            Color::srgb(0.77, 0.78, 0.82),
                        );
                    });
            });
            col.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(12),
                ..default()
            })
            .with_children(|strip| {
                for map in Map::MENU {
                    let chosen = map == session.map;
                    let look = theme::Look {
                        fill: Color::NONE,
                        hover_fill: Color::NONE,
                        edge: if chosen { theme::BRAND } else { theme::BORDER },
                        hover_edge: theme::BRAND_TEXT,
                        width: 2.,
                    };
                    strip
                        .spawn((
                            Button,
                            Hovered::default(),
                            Action::PickMap(map),
                            look,
                            ImageNode {
                                image: map_image(ui, map),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                flex_grow: 1.,
                                flex_basis: px(0),
                                height: px(104),
                                border: UiRect::all(px(2)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::End,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(look.edge),
                        ))
                        .with_children(|tile| {
                            tile.spawn((
                                Node {
                                    padding: UiRect::axes(px(10), px(6)),
                                    ..default()
                                },
                                BackgroundColor(theme::BG.with_alpha(0.85)),
                            ))
                            .with_children(|p| text(p, map.name(), 12., theme::TEXT));
                        });
                }
            });
        });
    });
}
#[allow(clippy::too_many_arguments)]
fn menu_screen(
    root: &mut ChildSpawnerCommands,
    ui: &UiAssets,
    crosshairs: &Crosshairs,
    settings: &Settings,
    session: &Session,
    arsenal: &Arsenal,
    career: &Career,
    board: &Scoreboard,
    rebind: &Rebind,
    pad: &crate::gamepad::Pad,
    vote: &crate::vote::Vote,
    net: &crate::net::Net,
    updater: &crate::update::Updater,
    browser: &crate::browser::Browser,
    replays: &crate::replay::Replays,
    editor: &crate::editor::Editor,
    lesson: bool,
    window_size: UVec2,
) {
    let screen = session.screen;
    let title = screen_title(screen, session, board);
    let from_match = session.settings_from == Screen::Paused;
    match screen {
        Screen::Menu => main_menu(root, ui, session, net, updater, career),
        Screen::Loading => {
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(28),
                ..default()
            })
            .with_children(|p| {
                banner_title(p, ui, "");
                p.spawn(Node {
                    width: px(520),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(14),
                    ..default()
                })
                .with_children(|p| {
                    label(p, "", 14., theme::TEXT, 5);
                    p.spawn((
                        Node {
                            width: percent(100),
                            height: px(8),
                            ..default()
                        },
                        BackgroundColor(theme::TRACK),
                    ))
                    .with_children(|track| {
                        track.spawn((
                            LoadingBar,
                            Node {
                                width: percent(0),
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(theme::BRAND),
                        ));
                    });
                    label(p, "", 12., theme::TEXT_MUTED, 14);
                });
            });
            root.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|p| {
                kicker(
                    p,
                    &format!("TACTICAL ARENA  /  V{}", crate::update::VERSION),
                    theme::TEXT_MUTED,
                )
            });
            return;
        }
        Screen::Loadout => {
            screen_header(root, ui, "PROFILE", "SELECT PRIMARY", true, |_| {});
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Row,
                column_gap: px(24),
                padding: UiRect::top(px(24)),
                align_items: AlignItems::Start,
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    width: px(720),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    ..default()
                })
                .with_children(|list| {
                    for i in 0..WEAPONS.len() {
                        let weapon = arsenal.gun(i);
                        let selected = i == arsenal.selected;
                        let kind = if selected { Kind::Selected } else { Kind::Secondary };
                        let look = kind.look();
                        list.spawn((
                            Button,
                            Hovered::default(),
                            Action::Weapon(i),
                            look,
                            Node {
                                padding: UiRect::axes(px(20), px(7)),
                                border: UiRect::all(px(look.width)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: px(18),
                                ..default()
                            },
                            BackgroundColor(look.fill),
                            BorderColor::all(look.edge),
                        ))
                        .with_children(|item| {
                            text(
                                item,
                                &format!("{}", (i + 1) % 10),
                                14.,
                                if selected { theme::BRAND_TEXT } else { theme::HUD_DIM },
                            );
                            item.spawn(Node {
                                flex_grow: 1.,
                                flex_direction: FlexDirection::Column,
                                row_gap: px(2),
                                ..default()
                            })
                            .with_children(|c| {
                                text(c, weapon.name, 16., theme::TEXT);
                                let rpm = 60. / weapon.interval;
                                let stats = if i == crate::weapons::SHIELD {
                                    "STOPS SHOTS FROM THE FRONT  /  FIRE TO SHOVE".to_string()
                                } else {
                                    format!(
                                        "DMG {:.0}{}  /  {:.0} RPM  /  MAG {}  /  RELOAD {:.1} S  /  RANGE {:.0} M",
                                        weapon.damage,
                                        if weapon.pellets > 1 {
                                            format!(" x{}", weapon.pellets)
                                        } else {
                                            String::new()
                                        },
                                        rpm,
                                        weapon.magazine,
                                        weapon.reload,
                                        weapon.range
                                    )
                                };
                                body(c, &stats, 12., theme::TEXT_MUTED);
                            });
                            if selected {
                                kicker(item, "EQUIPPED", theme::BRAND_TEXT);
                            } else if arsenal.fitted(i) != Attachment::None {
                                kicker(item, arsenal.fitted(i).label(), theme::TEXT_MUTED);
                            }
                        });
                    }
                    list.spawn(Node {
                        margin: UiRect::top(px(6)),
                        ..default()
                    })
                    .with_children(|p| {
                        kicker(
                            p,
                            &format!("ATTACHMENT  /  {}", weapon_short(arsenal.selected)),
                            theme::TEXT_MUTED,
                        )
                    });
                    list.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|row| {
                        for a in Attachment::ALL
                            .into_iter()
                            .filter(|a| a.fits(arsenal.selected))
                        {
                            let kind = if a == arsenal.attachment() {
                                Kind::Selected
                            } else {
                                Kind::Secondary
                            };
                            cell(row, px(174), |p| {
                                flat_button(p, a.label(), Action::Attach(a), kind, 44., 12.)
                            });
                        }
                    });
                    body(list, arsenal.attachment().about(), 12., theme::TEXT_MUTED);
                });
                row.spawn((
                    Node {
                        flex_grow: 1.,
                        padding: UiRect::all(px(20)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(14),
                        ..default()
                    },
                    BackgroundColor(theme::SURFACE),
                    BorderColor::all(theme::BORDER),
                ))
                .with_children(|card| {
                    kicker(card, "SENTINEL  /  PLAYER MODEL", theme::ONLINE_TEXT);
                    card.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(24),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceEvenly,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            ImageNode::new(ui.player_preview.clone()),
                            Node {
                                height: px(270),
                                aspect_ratio: Some(640. / 732.),
                                ..default()
                            },
                        ));
                        recoil_card(row, arsenal);
                    });
                    kicker(card, "RETICLE", theme::TEXT_MUTED);
                    card.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(8),
                        row_gap: px(8),
                        ..default()
                    })
                    .with_children(|grid| {
                        for (i, image) in crosshairs.images.iter().enumerate() {
                            let chosen = i == settings.crosshair;
                            let kind = if chosen { Kind::Selected } else { Kind::Secondary };
                            let look = kind.look();
                            grid.spawn((
                                Button,
                                Hovered::default(),
                                Action::PickCrosshair(i),
                                look,
                                Node {
                                    width: px(56),
                                    height: px(56),
                                    border: UiRect::all(px(look.width)),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                },
                                BackgroundColor(look.fill),
                                BorderColor::all(look.edge),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    ImageNode::new(image.clone()),
                                    Node {
                                        width: px(36),
                                        height: px(36),
                                        ..default()
                                    },
                                ));
                            });
                        }
                    });
                    body(
                        card,
                        &format!("{} RETICLE", CROSSHAIRS[settings.crosshair].0),
                        12.,
                        theme::TEXT_MUTED,
                    );
                    skin_picker(card, arsenal, career);
                    suit_picker(card, arsenal, career);
                });
            });
        }
        Screen::Settings => {
            screen_header(root, ui, "OPERATIONS", "SETTINGS", true, |right| {
                cell(right, px(150), |p| {
                    flat_button(p, "CONTROLS", Action::Controls, Kind::Secondary, 48., 14.)
                });
                cell(right, px(220), |p| {
                    flat_button(
                        p,
                        "RESET TO DEFAULTS",
                        Action::ResetSettings,
                        Kind::Danger,
                        48.,
                        14.,
                    )
                });
            });
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Row,
                column_gap: px(48),
                padding: UiRect::top(px(20)),
                ..default()
            })
            .with_children(|cols| {
                cols.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|c| {
                    kicker(c, "INPUT + AUDIO", theme::TEXT_MUTED);
                    for kind in SliderKind::ALL {
                        setting_slider(c, kind, settings);
                    }
                    setting_row(c, "INVERT Y (PAD)", |p| {
                        toggle(p, settings.pad_invert, Action::PadInvert)
                    });
                    setting_row(c, "FPS COUNTER", |p| {
                        toggle(p, settings.show_fps, Action::Fps)
                    });
                    setting_row(c, "HEADSHOT DING", |p| {
                        toggle(p, settings.headshot_ding, Action::HeadshotDing)
                    });
                    setting_row(c, "LANGUAGE", |p| {
                        selector(
                            p,
                            settings.language.label(),
                            Action::Cycle(Pick::Language, false),
                            Action::Cycle(Pick::Language, true),
                        )
                    });
                    setting_row(c, "TEXT SIZE", |p| {
                        selector(
                            p,
                            &format!("{}%", settings.text_size),
                            Action::Cycle(Pick::TextSize, false),
                            Action::Cycle(Pick::TextSize, true),
                        )
                    });
                });
                cols.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|c| {
                    kicker(c, "GRAPHICS + HUD", theme::TEXT_MUTED);
                    let pick = |c: &mut ChildSpawnerCommands, title: &str, value: &str, p: Pick| {
                        setting_row(c, title, |row| {
                            selector(row, value, Action::Cycle(p, false), Action::Cycle(p, true))
                        });
                    };
                    pick(c, "QUALITY", settings.quality.name(), Pick::Quality);
                    pick(
                        c,
                        "RENDER SCALE",
                        &format!("{}%", settings.render_scale),
                        Pick::RenderScale,
                    );
                    pick(
                        c,
                        "FPS LIMIT",
                        &crate::graphics::fps_cap_name(settings.fps_cap),
                        Pick::FpsCap,
                    );
                    pick(
                        c,
                        "RESOLUTION",
                        &format!("{} X {}", window_size.x, window_size.y),
                        Pick::Resolution,
                    );
                    pick(
                        c,
                        "CROSSHAIR",
                        CROSSHAIRS[settings.crosshair].0,
                        Pick::Crosshair,
                    );
                    pick(
                        c,
                        "TEAM COLOURS",
                        settings.colour_mode.name(),
                        Pick::TeamColours,
                    );
                    setting_row(c, "SHADOWS", |p| {
                        toggle(
                            p,
                            settings.quality.shadows(settings.shadows),
                            Action::Shadows,
                        )
                    });
                    setting_row(c, "FULLSCREEN", |p| {
                        toggle(p, settings.fullscreen, Action::Fullscreen)
                    });
                    setting_row(c, "MINIMAP", |p| {
                        toggle(p, settings.minimap, Action::Minimap)
                    });
                });
            });
            body(
                root,
                if from_match {
                    "Saved automatically  /  back returns to the match menu"
                } else {
                    "Saved automatically  /  first start picks Quality, Render scale and FPS limit from your graphics card"
                },
                13.,
                theme::TEXT_MUTED,
            );
            return;
        }
        // `touch` draws its own.
        Screen::TouchEdit => return,
        Screen::Controls => {
            screen_header(root, ui, "OPERATIONS", "CONTROLS", true, |right| {
                cell(right, px(220), |p| {
                    flat_button(
                        p,
                        "TOUCH BUTTONS",
                        Action::Touch(crate::touch::Edit::Open),
                        Kind::Secondary,
                        48.,
                        14.,
                    )
                });
                cell(right, px(220), |p| {
                    flat_button(
                        p,
                        "RESET TO DEFAULTS",
                        Action::ResetControls,
                        Kind::Danger,
                        48.,
                        14.,
                    )
                });
            });
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Row,
                column_gap: px(48),
                padding: UiRect::top(px(20)),
                ..default()
            })
            .with_children(|cols| {
                cols.spawn(Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                    ..default()
                })
                .with_children(|c| {
                    kicker(
                        c,
                        "KEYBOARD  /  CLICK AN ACTION, THEN PRESS A KEY  /  ESC CANCELS",
                        theme::TEXT_MUTED,
                    );
                    if cfg!(target_arch = "wasm32") {
                        body(
                            c,
                            "In the browser Ctrl can't be used (Ctrl+W closes the tab).",
                            12.,
                            theme::TEXT_MUTED,
                        );
                    }
                    for bind in Bind::ALL {
                        let waiting = rebind.0 == Some(bind);
                        let key = if waiting {
                            "PRESS A KEY..."
                        } else {
                            settings.bindings.name(bind)
                        };
                        let kind = if waiting {
                            Kind::Selected
                        } else {
                            Kind::Secondary
                        };
                        let look = kind.look();
                        c.spawn((
                            Button,
                            Hovered::default(),
                            Action::Rebind(bind),
                            look,
                            Node {
                                min_height: px(48),
                                padding: UiRect::horizontal(px(20)),
                                border: UiRect::all(px(look.width)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                ..default()
                            },
                            BackgroundColor(look.fill),
                            BorderColor::all(look.edge),
                        ))
                        .with_children(|r| {
                            text(r, bind.label(), 14., theme::TEXT);
                            text(
                                r,
                                key,
                                14.,
                                if waiting {
                                    theme::BRAND_TEXT
                                } else {
                                    theme::TEXT
                                },
                            );
                        });
                    }
                });
                cols.spawn((
                    Node {
                        flex_grow: 1.,
                        flex_basis: px(0),
                        align_self: AlignSelf::Start,
                        padding: UiRect::all(px(24)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(10),
                        ..default()
                    },
                    BackgroundColor(theme::SURFACE),
                    BorderColor::all(theme::BORDER),
                ))
                .with_children(|c| {
                    kicker(
                        c,
                        &format!("CONTROLLER  /  {:?} LAYOUT", pad.style).to_uppercase(),
                        theme::ONLINE_TEXT,
                    );
                    for line in pad.style.help().replace('\n', "   /   ").split("   /   ") {
                        text(c, line, 14., theme::TEXT);
                    }
                    body(
                        c,
                        "Menus: d-pad or stick to move, confirm / back with the face buttons",
                        12.,
                        theme::TEXT_MUTED,
                    );
                });
            });
            return;
        }
        Screen::Profile => {
            screen_header(root, ui, "PROFILE", "SERVICE RECORD", true, |right| {
                cell(right, px(200), |p| {
                    flat_button(p, "REPLAYS", Action::Replays, Kind::Secondary, 48., 14.)
                });
            });
            let kd = |k: u32, d: u32| format!("{:.2}", k as f32 / d.max(1) as f32);
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Row,
                column_gap: px(24),
                padding: UiRect::top(px(24)),
                align_items: AlignItems::Start,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: px(340),
                        padding: UiRect::all(px(20)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(12),
                        ..default()
                    },
                    BackgroundColor(theme::SURFACE),
                    BorderColor::all(theme::BORDER),
                ))
                .with_children(|card| {
                    kicker(card, "OPERATOR", theme::ONLINE_TEXT);
                    heading(card, ui, &net.name.to_uppercase(), 30., theme::TEXT);
                    card.spawn((
                        ImageNode::new(ui.player_preview.clone()),
                        Node {
                            width: percent(100),
                            aspect_ratio: Some(640. / 732.),
                            ..default()
                        },
                    ));
                });
                row.spawn(Node {
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(14),
                    ..default()
                })
                .with_children(|col| {
                    kicker(col, "CAREER", theme::TEXT_MUTED);
                    col.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(12),
                        ..default()
                    })
                    .with_children(|tiles| {
                        stat_badge(tiles, ui, &career.kills.to_string(), "KILLS");
                        stat_badge(tiles, ui, &career.deaths.to_string(), "DEATHS");
                        stat_badge(tiles, ui, &kd(career.kills, career.deaths), "K/D");
                        stat_badge(tiles, ui, &career.wins.to_string(), "WINS");
                    });
                    body(
                        col,
                        &format!(
                            "{} matches  /  {:.0}% win rate  /  best zombie wave {}",
                            career.matches,
                            career.wins as f32 * 100. / career.matches.max(1) as f32,
                            career.best_wave
                        ),
                        14.,
                        theme::TEXT_MUTED,
                    );
                    kicker(col, "LAST MATCH", theme::TEXT_MUTED);
                    col.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(12),
                        ..default()
                    })
                    .with_children(|tiles| {
                        stat_badge(tiles, ui, &session.kills.to_string(), "KILLS");
                        stat_badge(tiles, ui, &session.deaths.to_string(), "DEATHS");
                        stat_badge(tiles, ui, &kd(session.kills, session.deaths), "K/D");
                        stat_badge(tiles, ui, session.map.name(), "MAP");
                    });
                });
            });
        }
        Screen::Paused => {
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(12),
                width: px(420),
                ..default()
            })
            .with_children(|p| {
                kicker(
                    p,
                    &format!("{}  /  {}", session.map.name(), session.mode.name()),
                    theme::ONLINE_TEXT,
                );
                heading(p, ui, "PAUSED", 44., theme::TEXT);
                p.spawn(Node {
                    height: px(8),
                    ..default()
                });
                primary_button(p, ui, "RESUME", Action::Resume);
                button(p, ui, "SETTINGS", Action::Settings);
                button(p, ui, "CONTROLS", Action::Controls);
                if net.online() {
                    let act = crate::editor::Act::List;
                    button(p, ui, "SUGGEST A MAP", Action::Editor(act));
                }
                if lesson {
                    button(p, ui, "SKIP THIS STEP", Action::SkipStep);
                }
                danger_button(p, ui, "LEAVE MATCH", Action::Back);
            });
        }
        Screen::Results => {
            let outcome = board.outcome(session);
            let colour = match outcome {
                Outcome::Win => theme::GOLD,
                Outcome::Draw => theme::TEXT,
                Outcome::Loss => theme::DANGER_TEXT,
            };
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(14),
                ..default()
            })
            .with_children(|p| {
                kicker(
                    p,
                    &format!("{}  /  {}", session.map.name(), session.mode.name()),
                    theme::ONLINE_TEXT,
                );
                heading(p, ui, &title, 64., colour);
                let summary = match session.mode {
                    Mode::Zombies if outcome == Outcome::Win => {
                        format!("All {} waves survived", session.blue)
                    }
                    Mode::Zombies => format!("You fell in wave {}", session.blue + 1),
                    mode if !mode.teams() => format!(
                        "You placed {}  /  winner {}",
                        score::ordinal(board.place(PLAYER)),
                        score::name(board.leader())
                    ),
                    _ => format!("Blue {}  /  Red {}", session.blue, session.red),
                };
                body(p, &summary, 16., theme::TEXT_MUTED);
                p.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(12),
                    width: px(640),
                    ..default()
                })
                .with_children(|tiles| {
                    stat_badge(tiles, ui, &session.kills.to_string(), "KILLS");
                    stat_badge(tiles, ui, &session.deaths.to_string(), "DEATHS");
                    stat_badge(
                        tiles,
                        ui,
                        &format!("{:.2}", session.kills as f32 / session.deaths.max(1) as f32),
                        "K/D",
                    );
                });
                p.spawn((
                    Node {
                        padding: UiRect::axes(px(24), px(16)),
                        border: UiRect::all(px(1)),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(theme::SURFACE),
                    BorderColor::all(theme::BORDER),
                ))
                .with_children(standings_table);
                if let Some((title, saved)) = replays.best() {
                    p.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        width: px(640),
                        ..default()
                    })
                    .with_children(|b| {
                        b.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(4),
                            flex_grow: 1.,
                            ..default()
                        })
                        .with_children(|p| {
                            kicker(p, "YOUR BEST KILL", theme::ONLINE_TEXT);
                            text(p, title, 13., theme::TEXT);
                        });
                        cell(b, px(120), |p| {
                            flat_button(p, "WATCH", Action::WatchBest, Kind::Primary, 46., 14.)
                        });
                        cell(b, px(150), |p| {
                            let word = if saved { "SAVED" } else { "SAVE REPLAY" };
                            flat_button(p, word, Action::SaveReplay, Kind::Secondary, 46., 13.)
                        });
                    });
                }
                p.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: px(10),
                    width: px(640),
                    ..default()
                })
                .with_children(|b| {
                    if net.online() {
                        cell(b, Val::Auto, |p| {
                            text(p, "NEXT MATCH STARTS SHORTLY", 15., theme::ONLINE_TEXT)
                        });
                    } else {
                        cell(b, Val::Auto, |p| {
                            primary_button(p, ui, "PLAY AGAIN", Action::Play)
                        });
                    }
                    cell(b, Val::Auto, |p| button(p, ui, "MAIN MENU", Action::Back));
                });
            });
        }
        Screen::Editor => crate::editor::building(root),
        Screen::EditorMenu => crate::editor::menu(root, ui, editor, session),
        Screen::Maps => {
            let online = net.online();
            let title = if online { "SUGGEST A MAP" } else { "MY MAPS" };
            screen_header(root, ui, "MAP EDITOR", title, true, |_| {});
            crate::editor::list(root, editor, session, online);
        }
        Screen::Replay => crate::replay::watching(root, replays),
        Screen::Replays => {
            screen_header(root, ui, "PROFILE", "REPLAYS", true, |_| {});
            crate::replay::list(root, replays);
        }
        Screen::Servers => {
            screen_header(root, ui, "MULTIPLAYER", "SERVER BROWSER", true, |right| {
                cell(right, px(150), |p| {
                    flat_button(
                        p,
                        "REFRESH",
                        Action::RefreshServers,
                        Kind::Secondary,
                        48.,
                        14.,
                    )
                });
            });
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::top(px(20)),
                ..default()
            })
            .with_children(|table| {
                let columns = |r: &mut ChildSpawnerCommands, cells: [&str; 5], colour: Color, size: f32| {
                    for (i, (value, width)) in cells
                        .iter()
                        .zip([Val::Auto, px(190), px(230), px(150), px(90)])
                        .enumerate()
                    {
                        r.spawn(Node {
                            width,
                            flex_grow: if i == 0 { 1. } else { 0. },
                            justify_content: if i == 4 {
                                JustifyContent::End
                            } else {
                                JustifyContent::Start
                            },
                            ..default()
                        })
                        .with_children(|c| text(c, value, size, colour));
                    }
                };
                table
                    .spawn(Node {
                        padding: UiRect::horizontal(px(20)),
                        flex_direction: FlexDirection::Row,
                        ..default()
                    })
                    .with_children(|r| {
                        columns(r, ["SERVER", "MAP", "MODE", "PLAYERS", "PING"], theme::TEXT_MUTED, 11.)
                    });
                let entries = browser.entries();
                if entries.is_empty() {
                    body(table, "Looking for servers...", 14., theme::TEXT_MUTED);
                }
                for (i, entry) in entries.iter().enumerate() {
                    let joinable = crate::browser::joinable(entry);
                    let row = crate::browser::columns(entry);
                    let look = Kind::Secondary.look();
                    let mut r = table.spawn((
                        Node {
                            min_height: px(52),
                            padding: UiRect::horizontal(px(20)),
                            border: UiRect::all(px(1)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(theme::SURFACE),
                        BorderColor::all(theme::BORDER),
                    ));
                    if joinable {
                        r.insert((Button, Hovered::default(), Action::JoinServer(i), look));
                    }
                    r.with_children(|r| {
                        let colour = if joinable { theme::TEXT } else { theme::DISABLED_TEXT };
                        columns(
                            r,
                            [&row[0], &row[1], &row[2], &row[3], &row[4]],
                            colour,
                            14.,
                        )
                    });
                }
                body(
                    table,
                    "Recent servers, this game's server and the public list  /  refreshes every 10 s",
                    12.,
                    theme::TEXT_MUTED,
                );
            });
        }
        Screen::Vote => {
            screen_header(
                root,
                ui,
                &format!(
                    "{}  /  VOTE",
                    if vote.online { "ONLINE" } else { "OFFLINE" }
                ),
                "NEXT MATCH",
                false,
                |_| {},
            );
            root.spawn(Node {
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(18),
                ..default()
            })
            .with_children(|p| {
                vote_cards(p, ui, vote);
                p.spawn(Node {
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|p| label(p, "", 16., theme::ONLINE_TEXT, 11));
            });
        }
        Screen::Dead | Screen::Playing => {}
    }
    let own_help = matches!(screen, Screen::Replay | Screen::Editor | Screen::EditorMenu);
    if !own_help && (!from_match || screen != Screen::Settings) {
        label(root, &help(settings), 12., theme::HUD_DIM, 10);
    }
}
/// Full standings, shown while the scoreboard key is held.
fn score_overlay(root: &mut ChildSpawnerCommands) {
    root.spawn((
        ScorePanel,
        Node {
            position_type: PositionType::Absolute,
            left: percent(0),
            top: percent(22.),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Visibility::Hidden,
    ))
    .with_children(|p| {
        p.spawn(panel(Color::WHITE, Node::default()))
            .with_children(|p| {
                p.spawn(Node {
                    padding: UiRect::axes(px(26), px(18)),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(standings_table);
            });
    });
}
/// While dead: who killed you, the spectator line, and redeploy controls.
/// The view stays visible behind it (kill-cam, then chase camera).
fn death_hud(root: &mut ChildSpawnerCommands, ui: &UiAssets, title: &str, mode: Mode) {
    root.spawn(Node {
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(8),
        ..default()
    })
    .with_children(|p| {
        p.spawn(panel(Color::WHITE, Node::default()))
            .with_children(|p| {
                p.spawn(Node {
                    padding: UiRect::axes(px(28), px(12)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    ..default()
                })
                .with_children(|p| {
                    heading(p, ui, title, 30., theme::DANGER_TEXT);
                    label(p, "", 14., theme::TEXT, 7);
                });
            });
        // Notices and the objective, when there is anything to say.
        let node = Node {
            padding: UiRect::axes(px(18), px(7)),
            ..default()
        };
        let plate = Color::srgba(0.4, 0.48, 0.56, 0.94);
        p.spawn((StatusPlate, panel(plate, node), Visibility::Hidden))
            .with_children(|p| label(p, "", 15., theme::ONLINE_TEXT, 4));
    });
    kill_feed(root);
    chat_box(root);
    score_overlay(root);
    root.spawn(Node {
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|p| {
        column_panel(p, 22., |p| {
            label(p, "", 15., Color::WHITE, 8);
            p.spawn(Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                column_gap: px(10),
                ..default()
            })
            .with_children(|row| {
                for (title, action) in [
                    ("<  PREV", Action::PrevTarget),
                    ("NEXT  >", Action::NextTarget),
                ] {
                    row.spawn(Node {
                        width: percent(50),
                        ..default()
                    })
                    .with_children(|cell| button(cell, ui, title, action));
                }
            });
            label(p, "", 14., theme::ONLINE_TEXT, 9);
            if !matches!(mode, Mode::Zombies | Mode::Royale) {
                primary_button(p, ui, "REDEPLOY", Action::Respawn);
            }
            button(p, ui, "MAIN MENU", Action::Back);
        });
    });
}
/// HUD shapes the interface cannot clip itself, drawn once at start-up as
/// anti-aliased white masks and tinted: the HP bar's slanted right end and
/// the match bar's slanted sides (FivePlay UI v0.13 HUD).
#[derive(Resource, Clone)]
pub struct HudShapes {
    /// 300 x 26, right edge slanting in by 10 px at the bottom (drawn at 2x).
    pub hp: Handle<Image>,
    /// A trapezoid, 10 px narrower at the top on each side (sliced).
    pub plate: Handle<Image>,
}
/// HP bar size (logical px) and its texture scale.
const HP_W: f32 = 300.;
const HP_H: f32 = 26.;
const HP_SCALE: f32 = 2.;
const PLATE_H: f32 = 40.;
const PLATE_SLANT: f32 = 10.;

/// A white mask image where `inside(x, y)` (in mask pixels, 4x4 samples per
/// pixel) is covered.
fn mask(width: u32, height: u32, inside: impl Fn(f32, f32) -> bool) -> Image {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let mut hits = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let px = x as f32 + (sx as f32 + 0.5) / 4.;
                    let py = y as f32 + (sy as f32 + 0.5) / 4.;
                    if inside(px, py) {
                        hits += 1;
                    }
                }
            }
            data.extend_from_slice(&[255, 255, 255, (hits * 255 / 16) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}
pub fn hud_shapes(images: &mut Assets<Image>) -> HudShapes {
    let (w, h) = ((HP_W * HP_SCALE) as u32, (HP_H * HP_SCALE) as u32);
    let slant = PLATE_SLANT * HP_SCALE;
    let hp = mask(w, h, |x, y| x < w as f32 - slant * (y / h as f32));
    // polygon(10px 0, 100% - 10px 0, 100% 100%, 0 100%): slanted sides,
    // narrower at the top. 3 slant widths across so the middle can stretch.
    let (pw, ph) = ((PLATE_SLANT * 3.) as u32, PLATE_H as u32);
    let plate = mask(pw, ph, |x, y| {
        let inset = PLATE_SLANT * (1. - y / ph as f32);
        x >= inset && x <= pw as f32 - inset
    });
    HudShapes {
        hp: images.add(hp),
        plate: images.add(plate),
    }
}

/// HUD pieces updated every frame by `hud_widgets`.
#[derive(Component)]
pub struct HpFill;
#[derive(Component)]
pub struct HpText;
#[derive(Component)]
pub struct WeaponSlot(usize);
#[derive(Component)]
pub struct WeaponSlotKey(usize);
#[derive(Component)]
pub struct WeaponSlotName(usize);
#[derive(Component)]
pub struct FeedRow(usize);
/// Kill-feed span `part` of row `row`: 0 killer, 1 weapon, 2 victim, 3 HS.
#[derive(Component)]
pub struct FeedSpan {
    row: usize,
    part: usize,
}
#[derive(Component)]
pub struct ChatRow(usize);
/// Chat span `part` of row `row`: 0 name, 1 text.
#[derive(Component)]
pub struct ChatSpan {
    row: usize,
    part: usize,
}
#[derive(Component)]
pub struct ChatInput;
/// Chat input spans: 0 "SAY: text", 1 cursor, 2 hint.
#[derive(Component)]
pub struct ChatInputSpan(usize);
/// The status plate under the score line (notices, flag and hill state).
#[derive(Component)]
pub struct StatusPlate;
/// Team score blocks (`score::BLUE` / `score::RED`), tinted by the team
/// colour mode.
#[derive(Component)]
pub struct TeamBlock(usize);

/// HUD text colours (FivePlay UI v0.13 HUD).
const HUD_TEXT: Color = Color::srgb(0.949, 0.953, 0.969);
const HUD_LABEL: Color = Color::srgb(0.725, 0.741, 0.788);
const HUD_SEP: Color = Color::srgb(0.357, 0.376, 0.439);
const HUD_ENEMY: Color = Color::srgb(1., 0.541, 0.502);
const HP_INK: Color = Color::srgb(0.024, 0.125, 0.063);

/// Short mode names for the match bar.
fn mode_short(mode: Mode) -> &'static str {
    match mode {
        Mode::FreeForAll => "FFA",
        Mode::TeamDeathmatch => "TDM",
        Mode::CaptureTheFlag => "CTF",
        Mode::KingOfTheHill => "KOTH",
        Mode::GunGame => "GUN GAME",
        Mode::KillConfirmed => "KC",
        Mode::Zombies => "ZOMBIES",
        Mode::Royale => "ROYALE",
        Mode::Range => "PRACTICE",
    }
}
/// A weapon's short name: `AR-05 / ASSAULT` is `AR-05` (and the frag
/// grenade's kill-feed index is `FRAG`).
pub fn weapon_short(index: usize) -> &'static str {
    let Some(weapon) = WEAPONS.get(index) else {
        return if index == fiveplay_net::combat::WEAPON_MELEE as usize {
            "KNIFE"
        } else {
            "FRAG"
        };
    };
    let name = weapon.name;
    name.split(" / ").next().unwrap_or(name)
}
/// The skins of the selected gun; locked ones say what they take.
fn skin_picker(card: &mut ChildSpawnerCommands, arsenal: &Arsenal, career: &Career) {
    kicker(
        card,
        &format!("SKIN  /  {}", weapon_short(arsenal.selected)),
        theme::TEXT_MUTED,
    );
    swatch_row(
        card,
        arsenal.skins[arsenal.selected],
        crate::skins::SKINS.iter().enumerate().map(|(i, skin)| {
            let open = crate::skins::unlocked(i, career.kills);
            Swatch {
                action: Action::Skin(i),
                colour: Some(skin.tint.unwrap_or(Color::srgb(0.45, 0.48, 0.58))),
                open,
                label: if open {
                    skin.name.into()
                } else {
                    format!("{} KILLS", skin.kills)
                },
            }
        }),
    );
}
/// The soldier's armour paints and helmets.
fn suit_picker(card: &mut ChildSpawnerCommands, arsenal: &Arsenal, career: &Career) {
    use crate::suits::{HELMETS, PAINTS, helmet_unlocked, paint_unlocked};
    kicker(card, "ARMOUR  /  SENTINEL", theme::TEXT_MUTED);
    swatch_row(
        card,
        arsenal.suit.paint,
        PAINTS.iter().enumerate().map(|(i, paint)| {
            let open = paint_unlocked(i, career);
            Swatch {
                action: Action::SuitPaint(i),
                colour: Some(paint.swatch()),
                open,
                label: if open {
                    paint.name.into()
                } else {
                    format!("{} KILLS", paint.kills)
                },
            }
        }),
    );
    swatch_row(
        card,
        arsenal.suit.helmet,
        HELMETS.iter().enumerate().map(|(i, helmet)| {
            let open = helmet_unlocked(i, career);
            Swatch {
                action: Action::SuitHelmet(i),
                colour: None,
                open,
                label: if open {
                    helmet.name.into()
                } else {
                    format!("{} WINS", helmet.wins)
                },
            }
        }),
    );
}
/// One choice in a `swatch_row`.
struct Swatch {
    action: Action,
    /// A bar of colour over the name.
    colour: Option<Color>,
    open: bool,
    label: String,
}
fn swatch_row(
    card: &mut ChildSpawnerCommands,
    chosen: usize,
    swatches: impl Iterator<Item = Swatch>,
) {
    card.spawn(Node {
        flex_direction: FlexDirection::Row,
        column_gap: px(8),
        ..default()
    })
    .with_children(|row| {
        for (i, swatch) in swatches.enumerate() {
            let kind = if i == chosen {
                Kind::Selected
            } else {
                Kind::Secondary
            };
            let look = kind.look();
            row.spawn((
                Button,
                Hovered::default(),
                swatch.action,
                look,
                Node {
                    flex_grow: 1.,
                    flex_basis: px(0),
                    height: px(if swatch.colour.is_some() { 58. } else { 38. }),
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(look.width)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                BackgroundColor(look.fill),
                BorderColor::all(look.edge),
            ))
            .with_children(|b| {
                if let Some(colour) = swatch.colour {
                    b.spawn((
                        Node {
                            width: percent(100),
                            height: px(14),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        BackgroundColor(colour.with_alpha(if swatch.open { 1. } else { 0.25 })),
                        BorderColor::all(theme::TEXT_MUTED.with_alpha(0.4)),
                    ));
                }
                let tint = if swatch.open {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                };
                text(b, &swatch.label, 11., tint);
            });
        }
    });
}
/// The selected gun's recoil pattern, drawn as the path the crosshair
/// climbs over one magazine (at most `SHOTS` rounds).
fn recoil_card(parent: &mut ChildSpawnerCommands, arsenal: &Arsenal) {
    const SHOTS: usize = 30;
    const SIZE: f32 = 220.;
    let i = arsenal.selected;
    let gun = arsenal.gun(i);
    let (mut x, mut y) = (0f32, 0f32);
    let mut points = vec![(x, y)];
    for shot in 1..SHOTS.min(gun.magazine as usize) {
        let (up, right) = crate::weapons::recoil_step(i, shot - 1);
        x += right;
        y += up;
        points.push((x, y));
    }
    // One scale for both directions, so the shape is true.
    let (left, right) = points
        .iter()
        .fold((0f32, 0f32), |(l, r), p| (l.min(p.0), r.max(p.0)));
    let scale = ((SIZE - 40.) / (right - left).max(y).max(4.)).min(14.);
    let middle = (left + right) * 0.5;
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        })
        .with_children(|col| {
            kicker(
                col,
                &format!("RECOIL  /  {}", weapon_short(i)),
                theme::TEXT_MUTED,
            );
            col.spawn((
                Node {
                    width: px(SIZE),
                    height: px(SIZE),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(theme::BG),
                BorderColor::all(theme::BORDER),
            ))
            .with_children(|area| {
                for (n, (x, y)) in points.iter().enumerate() {
                    let size = if n == 0 { 9. } else { 6. };
                    area.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(SIZE * 0.5 + (x - middle) * scale - size * 0.5),
                            bottom: px(18. + y * scale - size * 0.5),
                            width: px(size),
                            height: px(size),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(if n == 0 {
                            theme::TEXT
                        } else {
                            theme::BRAND_TEXT
                        }),
                    ));
                }
            });
            body(col, "Pull against it.", 12., theme::TEXT_MUTED);
        });
}
/// The score limit of team modes.
fn team_limit(mode: Mode) -> u32 {
    match mode {
        Mode::CaptureTheFlag => crate::objective::CTF_LIMIT,
        Mode::KingOfTheHill => crate::objective::KOTH_LIMIT,
        Mode::KillConfirmed => crate::objective::KC_LIMIT,
        _ => score::TDM_LIMIT,
    }
}
/// The design's plate opacities are for a browser, which blends in sRGB;
/// the game blends in linear light, where the same opacity lets a bright
/// background show through far more. This gives the opacity that looks the
/// same here.
fn css_alpha(alpha: f32) -> f32 {
    1. - (1. - alpha).powf(1.8)
}
/// The HUD plate colour at the design's `alpha` (82% for plates, 70% for
/// lighter ones).
fn plate_colour(alpha: f32) -> Color {
    Color::srgb(0.031, 0.035, 0.051).with_alpha(css_alpha(alpha))
}
fn plate_at(alpha: f32) -> BackgroundColor {
    BackgroundColor(plate_colour(alpha))
}
fn plate(light: bool) -> BackgroundColor {
    plate_at(if light { 0.7 } else { 0.82 })
}
/// A text with mono `size` / `weight` / `color`, tagged `tag`.
fn hud_label(p: &mut ChildSpawnerCommands, size: f32, weight: u16, color: Color, tag: u8) {
    p.spawn((
        Text::new(""),
        theme::mono(size, weight),
        TextColor(color),
        Label(tag),
    ));
}
fn hud_text(p: &mut ChildSpawnerCommands, value: &str, size: f32, weight: u16, color: Color) {
    p.spawn((
        Text::new(crate::lang::tr(value)),
        theme::mono(size, weight),
        TextColor(color),
    ));
}
/// The kill feed, top right under the FPS counter: `KILLER [WEAPON]
/// VICTIM` on 70% plates, `HS` in gold for headshots.
fn kill_feed(root: &mut ChildSpawnerCommands) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        right: px(20),
        top: px(40),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::End,
        row_gap: px(3),
        ..default()
    })
    .with_children(|p| {
        for row in 0..4 {
            p.spawn((
                FeedRow(row),
                Node {
                    padding: UiRect::axes(px(10), px(4)),
                    ..default()
                },
                plate(true),
                Visibility::Hidden,
            ))
            .with_children(|r| {
                r.spawn((Text::new(""), theme::mono(13., 700), TextColor(HUD_TEXT)))
                    .with_children(|t| {
                        for (part, weight, colour) in [
                            (0, 700, HUD_TEXT),
                            (1, 500, theme::HUD_DIM),
                            (2, 700, HUD_TEXT),
                            (3, 800, theme::GOLD),
                        ] {
                            t.spawn((
                                FeedSpan { row, part },
                                TextSpan::new(""),
                                theme::mono(13., weight),
                                TextColor(colour),
                            ));
                        }
                    });
            });
        }
    });
}
/// Online chat, bottom left above the HP bar: up to three lines on 60%
/// plates, and the input line (`SAY:`) with a blue outline while typing.
fn chat_box(root: &mut ChildSpawnerCommands) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: px(28),
        bottom: px(70),
        width: px(520),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Start,
        row_gap: px(2),
        ..default()
    })
    .with_children(|p| {
        for row in 0..3 {
            p.spawn((
                ChatRow(row),
                Node {
                    padding: UiRect::axes(px(10), px(3)),
                    ..default()
                },
                plate_at(0.6),
                Visibility::Hidden,
            ))
            .with_children(|r| {
                r.spawn((Text::new(""), theme::mono(13., 500), TextColor(HUD_TEXT)))
                    .with_children(|t| {
                        t.spawn((
                            ChatSpan { row, part: 0 },
                            TextSpan::new(""),
                            theme::mono(13., 700),
                            TextColor(theme::ONLINE_TEXT),
                        ));
                        t.spawn((
                            ChatSpan { row, part: 1 },
                            TextSpan::new(""),
                            theme::mono(13., 500),
                            TextColor(HUD_TEXT),
                        ));
                    });
            });
        }
        p.spawn((
            ChatInput,
            Node {
                margin: UiRect::top(px(4)),
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1)),
                ..default()
            },
            plate_at(0.88),
            BorderColor::all(theme::ONLINE_TEXT),
            Visibility::Hidden,
        ))
        .with_children(|r| {
            r.spawn((
                Text::new(""),
                theme::mono(13., 700),
                TextColor(theme::ONLINE_TEXT),
            ))
            .with_children(|t| {
                for (part, weight, colour) in [
                    (0, 700, theme::ONLINE_TEXT),
                    (1, 700, HUD_TEXT),
                    (2, 500, theme::HUD_DIM),
                ] {
                    t.spawn((
                        ChatInputSpan(part),
                        TextSpan::new(""),
                        theme::mono(13., weight),
                        TextColor(colour),
                    ));
                }
            });
        });
    });
}
/// Fills the chat rows and the input line.
pub fn chat(
    net: Res<crate::net::Net>,
    time: Res<Time>,
    mut rows: Query<(&ChatRow, &mut Visibility), Without<ChatInput>>,
    mut spans: Query<(&ChatSpan, &mut TextSpan), Without<ChatInputSpan>>,
    mut input: Query<&mut Visibility, (With<ChatInput>, Without<ChatRow>)>,
    mut input_spans: Query<(&ChatInputSpan, &mut TextSpan), Without<ChatSpan>>,
) {
    let lines: Vec<&str> = net
        .chat_log
        .iter()
        .rev()
        .take(3)
        .rev()
        .map(|(l, _)| l.as_str())
        .collect();
    for (row, mut visibility) in &mut rows {
        let want = if row.0 < lines.len() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    for (span, mut value) in &mut spans {
        let line = lines.get(span.row).copied().unwrap_or("");
        let (name, text) = match line.split_once(": ") {
            Some((name, text)) => (format!("{name}:"), format!(" {text}")),
            None => (String::new(), line.to_string()),
        };
        let want = if span.part == 0 { name } else { text };
        if value.0 != want {
            value.0 = want;
        }
    }
    for mut visibility in &mut input {
        let want = if net.chat_open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    if net.chat_open {
        let cursor = if time.elapsed_secs().fract() < 0.5 {
            "▌"
        } else {
            " "
        };
        for (span, mut value) in &mut input_spans {
            let want = match span.0 {
                0 => format!("SAY: {}", net.chat_draft),
                1 => cursor.to_string(),
                _ => "  ENTER SEND / ESC CANCEL".to_string(),
            };
            if value.0 != want {
                value.0 = want;
            }
        }
    }
}
/// Fills the HP bar, weapon slots, team blocks, status plate and kill feed.
#[allow(clippy::too_many_arguments)]
pub fn hud_widgets(
    player: Single<&Player>,
    (arsenal, board, settings, session): (
        Res<Arsenal>,
        Res<Scoreboard>,
        Res<Settings>,
        Res<Session>,
    ),
    mut fills: Query<(&mut Node, &mut ImageNode), (With<HpFill>, Without<WeaponSlot>)>,
    mut hp_texts: Query<&mut TextColor, (With<HpText>, Without<WeaponSlotKey>)>,
    mut slots: Query<(&WeaponSlot, &mut BackgroundColor, &mut Node), Without<HpFill>>,
    mut keys: Query<(&WeaponSlotKey, &mut TextColor), Without<HpText>>,
    mut names: Query<(&WeaponSlotName, &mut Node), (Without<HpFill>, Without<WeaponSlot>)>,
    mut rows: Query<(&FeedRow, &mut Visibility), Without<StatusPlate>>,
    mut spans: Query<
        (&FeedSpan, &mut TextSpan, &mut TextColor),
        (Without<HpText>, Without<WeaponSlotKey>),
    >,
    mut blocks: Query<(&TeamBlock, &mut BackgroundColor), Without<WeaponSlot>>,
    mut status: Query<(&mut Visibility, &Children), (With<StatusPlate>, Without<FeedRow>)>,
    status_texts: Query<&Text>,
) {
    // HP: the fill shows the left part of the slanted bar (like a clip).
    let hp = player.health.clamp(0., 100.);
    let low = hp < 30.;
    for (mut node, mut image) in &mut fills {
        node.width = px(HP_W * hp / 100.);
        image.rect = Some(Rect::new(
            0.,
            0.,
            HP_W * HP_SCALE * hp / 100.,
            HP_H * HP_SCALE,
        ));
        image.color = settings.colour_mode.health(low);
    }
    for mut colour in &mut hp_texts {
        colour.0 = if low { Color::WHITE } else { HP_INK };
    }
    // Weapon slots: only the active one is purple and shows its name.
    for (slot, mut fill, mut node) in &mut slots {
        let active = slot.0 == arsenal.selected;
        fill.0 = if active {
            theme::BRAND
        } else {
            plate_colour(0.7)
        };
        // In battle royale, only what one has found.
        let shown = if arsenal.has(slot.0) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != shown {
            node.display = shown;
        }
        let pad = px(if active { 10. } else { 0. });
        if node.padding.left != pad {
            node.padding = UiRect::horizontal(pad);
            node.width = if active { Val::Auto } else { px(30) };
        }
    }
    for (key, mut colour) in &mut keys {
        colour.0 = if key.0 == arsenal.selected {
            Color::WHITE
        } else {
            theme::HUD_DIM
        };
    }
    for (name, mut node) in &mut names {
        let want = if name.0 == arsenal.selected {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != want {
            node.display = want;
        }
    }
    // Team blocks follow the team colour mode.
    for (block, mut fill) in &mut blocks {
        fill.0 = settings.colour_mode.hud_fill(block.0 == score::BLUE);
    }
    for (mut visibility, children) in &mut status {
        let empty = children
            .iter()
            .filter_map(|c| status_texts.get(c).ok())
            .all(|t| t.0.is_empty());
        let want = if empty {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    // Kill feed, newest first.
    let lines: Vec<&score::FeedLine> = board.feed.iter().rev().map(|(l, _)| l).collect();
    for (row, mut visibility) in &mut rows {
        let want = if row.0 < lines.len() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    let marked = |id: usize| {
        let ally = id == PLAYER || !score::enemies(session.mode, PLAYER, id);
        format!("{}{}", settings.colour_mode.mark(ally), score::name(id))
    };
    let side = |id: usize| {
        let ally = id == PLAYER || !score::enemies(session.mode, PLAYER, id);
        if ally {
            settings.colour_mode.text(true)
        } else if settings.colour_mode == crate::colours::ColourMode::Standard {
            HUD_ENEMY
        } else {
            settings.colour_mode.text(false)
        }
    };
    for (span, mut value, mut colour) in &mut spans {
        let (text, tint) = match lines.get(span.row) {
            None => (String::new(), HUD_TEXT),
            Some(score::FeedLine::Note(note)) => {
                if span.part == 0 {
                    (crate::lang::tr(note), HUD_TEXT)
                } else {
                    (String::new(), HUD_TEXT)
                }
            }
            Some(score::FeedLine::Kill {
                killer,
                victim,
                weapon,
                headshot,
            }) => match span.part {
                0 => (marked(*killer), side(*killer)),
                1 => (
                    weapon.map_or(" > ".into(), |w| format!(" [{}] ", weapon_short(w))),
                    theme::HUD_DIM,
                ),
                2 => (marked(*victim), side(*victim)),
                _ => (
                    if *headshot {
                        " HS".into()
                    } else {
                        String::new()
                    },
                    theme::GOLD,
                ),
            },
        };
        if value.0 != text {
            value.0 = text;
        }
        if colour.0 != tint {
            colour.0 = tint;
        }
    }
}
fn hud(
    root: &mut ChildSpawnerCommands,
    ui: &UiAssets,
    crosshairs: &Crosshairs,
    settings: &Settings,
    session: &Session,
) {
    let shapes = &ui.hud;
    // Match bar, top centre: MAP / MODE / time on a plate with slanted
    // sides, the score line under it, then the status plate.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: percent(0),
        top: px(18),
        width: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(4),
        ..default()
    })
    .with_children(|p| {
        p.spawn((
            ImageNode {
                image: shapes.plate.clone(),
                color: plate_colour(0.82),
                image_mode: NodeImageMode::Sliced(TextureSlicer {
                    border: BorderRect::axes(PLATE_SLANT, 0.),
                    center_scale_mode: SliceScaleMode::Stretch,
                    sides_scale_mode: SliceScaleMode::Stretch,
                    max_corner_scale: 1.,
                }),
                ..default()
            },
            // The image fills the node's content box, so the padding lives on
            // the child below.
            Node {
                height: px(PLATE_H),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn(Node {
                height: percent(100),
                padding: UiRect::horizontal(px(18)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(14),
                ..default()
            })
            .with_children(|bar| {
                hud_label(bar, 13., 700, HUD_LABEL, 20);
                hud_text(bar, "/", 13., 700, HUD_SEP);
                hud_label(bar, 13., 700, HUD_LABEL, 26);
                hud_text(bar, "/", 13., 700, HUD_SEP);
                hud_label(bar, 22., 800, HUD_TEXT, 21);
            });
        });
        if session.mode.teams() && session.mode != Mode::Zombies {
            // BLUE 12 | TO 30 | 09 RED
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    TeamBlock(score::BLUE),
                    Node {
                        padding: UiRect::axes(px(14), px(5)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(theme::ONLINE),
                ))
                .with_children(|b| hud_label(b, 15., 800, theme::ONLINE_INK, 27));
                row.spawn((
                    Node {
                        padding: UiRect::axes(px(12), px(5)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    plate_at(0.8),
                ))
                .with_children(|b| hud_label(b, 12., 800, HUD_LABEL, 28));
                row.spawn((
                    TeamBlock(score::RED),
                    Node {
                        padding: UiRect::axes(px(14), px(5)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(theme::DANGER),
                ))
                .with_children(|b| hud_label(b, 15., 800, Color::srgb(0.122, 0.024, 0.016), 29));
            });
        } else {
            // YOU 07 / VIPER 06 / TO 20
            p.spawn((
                Node {
                    padding: UiRect::axes(px(14), px(4)),
                    flex_direction: FlexDirection::Row,
                    column_gap: px(14),
                    ..default()
                },
                plate_at(0.6),
            ))
            .with_children(|line| {
                hud_label(line, 13., 700, HUD_TEXT, 27);
                hud_text(line, "/", 13., 700, HUD_SEP);
                hud_label(line, 13., 700, HUD_LABEL, 28);
                hud_text(line, "/", 13., 700, HUD_SEP);
                hud_label(line, 13., 700, HUD_LABEL, 29);
            });
        }
        // Notices (HEADSHOT / ...) and objective state, when there is any.
        p.spawn((
            StatusPlate,
            Node {
                padding: UiRect::axes(px(12), px(4)),
                ..default()
            },
            plate_at(0.6),
            Visibility::Hidden,
        ))
        .with_children(|s| hud_label(s, 12., 700, HUD_LABEL, 4));
    });
    // TAKING FIRE, a third of the way down.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: percent(0),
        top: percent(33.3),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|p| {
        p.spawn((
            Text::new(""),
            theme::mono(14., 800),
            TextColor(theme::DANGER_TEXT),
            bevy::text::LetterSpacing::Px(1.7),
            Label(6),
        ));
    });
    kill_feed(root);
    chat_box(root);
    score_overlay(root);
    // Crosshair.
    let standard = settings.crosshair == STANDARD_CROSSHAIR;
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: percent(0),
        top: percent(0),
        width: percent(100),
        height: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|p| {
        p.spawn((
            Crosshair,
            ImageNode::new(crosshairs.images[settings.crosshair].clone()),
            UiTransform::IDENTITY,
            Node {
                width: px(if standard { 36. } else { 48. }),
                height: px(if standard { 36. } else { 48. }),
                ..default()
            },
        ));
    });
    // Killstreak, above the HP bar: what is running, or the next reward.
    root.spawn((
        StatusPlate,
        Node {
            position_type: PositionType::Absolute,
            left: px(28),
            bottom: px(28. + HP_H + 6.),
            padding: UiRect::axes(px(8), px(2)),
            ..default()
        },
        plate(true),
        Visibility::Hidden,
    ))
    .with_children(|p| hud_label(p, 12., 700, HUD_LABEL, 31));
    // HP bar, bottom left: 300 x 26, slanted right end; `72 / HP` inside.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: px(28),
        bottom: px(28),
        width: px(HP_W),
        height: px(HP_H),
        ..default()
    })
    .with_children(|bar| {
        bar.spawn((
            ImageNode {
                image: shapes.hp.clone(),
                color: plate_colour(0.82),
                image_mode: NodeImageMode::Stretch,
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(HP_W),
                height: px(HP_H),
                ..default()
            },
        ));
        bar.spawn((
            HpFill,
            ImageNode {
                image: shapes.hp.clone(),
                color: theme::HEALTH,
                image_mode: NodeImageMode::Stretch,
                rect: Some(Rect::new(0., 0., HP_W * HP_SCALE, HP_H * HP_SCALE)),
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: px(HP_W),
                height: px(HP_H),
                ..default()
            },
        ));
        bar.spawn(Node {
            position_type: PositionType::Absolute,
            left: px(10),
            top: px(0),
            bottom: px(0),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                HpText,
                Text::new(""),
                theme::mono(13., 800),
                TextColor(HP_INK),
                Label(22),
            ))
            .with_child((TextSpan::new(" / HP"), theme::mono(13., 700)));
        });
    });
    // Weapon slots, bottom centre: 30 px tabs; the active one is purple
    // and shows its name.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        left: percent(0),
        bottom: px(28),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|p| {
        p.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::End,
            column_gap: px(4),
            ..default()
        })
        .with_children(|row| {
            for i in 0..WEAPONS.len() {
                row.spawn((
                    WeaponSlot(i),
                    Node {
                        height: px(30),
                        width: px(30),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        column_gap: px(8),
                        ..default()
                    },
                    plate(true),
                ))
                .with_children(|s| {
                    s.spawn((
                        WeaponSlotKey(i),
                        Text::new(format!("{}", (i + 1) % 10)),
                        theme::mono(12., 700),
                        TextColor(theme::HUD_DIM),
                    ));
                    s.spawn((
                        WeaponSlotName(i),
                        Text::new(weapon_short(i)),
                        theme::mono(12., 700),
                        TextColor(Color::WHITE),
                        Node {
                            display: Display::None,
                            ..default()
                        },
                    ));
                });
            }
        });
    });
    // Ammo, bottom right: weapon plate, then magazine / reserve.
    root.spawn(Node {
        position_type: PositionType::Absolute,
        right: px(28),
        bottom: px(28),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::End,
        row_gap: px(2),
        ..default()
    })
    .with_children(|p| {
        // Grenades left: G FRAG 2   H SMOKE 1.
        p.spawn((
            Node {
                padding: UiRect::axes(px(8), px(2)),
                margin: UiRect::bottom(px(2)),
                ..default()
            },
            plate(true),
        ))
        .with_children(|p| hud_label(p, 12., 700, HUD_LABEL, 30));
        p.spawn((
            Node {
                padding: UiRect::axes(px(8), px(2)),
                margin: UiRect::bottom(px(2)),
                ..default()
            },
            plate(true),
        ))
        .with_children(|p| hud_label(p, 12., 700, HUD_LABEL, 33));
        p.spawn((
            Node {
                padding: UiRect::axes(px(8), px(2)),
                ..default()
            },
            plate(true),
        ))
        .with_children(|p| hud_label(p, 12., 700, HUD_LABEL, 23));
        p.spawn((
            Node {
                padding: UiRect::new(px(8), px(8), px(2), px(4)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: px(6),
                ..default()
            },
            plate(false),
        ))
        .with_children(|p| {
            hud_label(p, 40., 800, HUD_TEXT, 24);
            hud_label(p, 16., 700, theme::HUD_DIM, 25);
        });
    });
}
pub fn setup(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(UiState(Screen::Results));
    let player_preview = crate::suits::setup_view(&mut commands, &mut images);
    commands.insert_resource(UiAssets {
        banner: assets.load("ui/banner.png"),
        display_font: assets.load("fonts/Montserrat.ttf"),
        hud: hud_shapes(&mut images),
        player_preview,
        map_sector05: assets.load("ui/maps/sector05.png"),
        map_skyreach: assets.load("ui/maps/skyreach.png"),
        map_foundry: assets.load("ui/maps/foundry.png"),
        map_timberline: assets.load("ui/maps/timberline.png"),
        map_glacier: assets.load("ui/maps/glacier.png"),
        map_downtown: assets.load("ui/maps/downtown.png"),
        map_metro: assets.load("ui/maps/metro.png"),
        map_haven: assets.load("ui/maps/haven.png"),
    });
    commands.insert_resource(Crosshairs {
        images: CROSSHAIRS
            .iter()
            .map(|(_, path)| assets.load(*path))
            .collect(),
    });
    commands.insert_resource(crate::models::Models::load(&assets));
    spawn_fps(&mut commands);
    commands.insert_resource(AudioBank {
        shots: std::array::from_fn(|index| assets.load(format!("audio/shot{index}.wav"))),
        reload_start: assets.load("audio/reload_start.wav"),
        reload_ready: assets.load("audio/reload_ready.wav"),
        enemy_attack: assets.load("audio/enemy_attack.wav"),
        hit: assets.load("audio/hit.wav"),
        kill: assets.load("audio/kill.wav"),
        headshot: assets.load("audio/headshot.wav"),
        explosion: assets.load("audio/explosion.wav"),
        flash: assets.load("audio/flash.wav"),
        silenced: assets.load("audio/silenced.wav"),
        shield: assets.load("audio/shield.wav"),
        hook: assets.load("audio/hook.wav"),
        knife: assets.load("audio/knife.wav"),
        streak: assets.load("audio/streak.wav"),
        jumps: [
            assets.load("audio/jump_a.wav"),
            assets.load("audio/jump_b.wav"),
            assets.load("audio/jump_c.wav"),
        ],
        land: assets.load("audio/land.wav"),
        walking: assets.load("audio/walking.wav"),
        rain: assets.load("audio/rain.wav"),
        storm: assets.load("audio/storm.wav"),
        steps: std::array::from_fn(|i| assets.load(format!("audio/step{i}.wav"))),
        growls: std::array::from_fn(|i| assets.load(format!("audio/growl{i}.wav"))),
        claw: assets.load("audio/claw.wav"),
        groan: assets.load("audio/groan.wav"),
        wave: assets.load("audio/wave.wav"),
        music: assets.load("audio/menu.wav"),
    });
}
pub fn refresh(
    mut commands: Commands,
    session: Res<Session>,
    settings: Res<Settings>,
    arsenal: Res<Arsenal>,
    career: Res<Career>,
    progress: Res<BuildProgress>,
    me: Single<(&Player, &Transform)>,
    crosshairs: Res<Crosshairs>,
    ui: Res<UiAssets>,
    (mut state, mut failed): (ResMut<UiState>, Local<bool>),
    roots: Query<(Entity, &UiRoot, &ScrollPosition)>,
    mut labels: Query<(&Label, &mut Text)>,
    mut bars: Query<&mut Node, With<LoadingBar>>,
    (mut reticles, window): (
        Query<(&mut ImageNode, &mut UiTransform), With<Crosshair>>,
        Single<&Window, With<bevy::window::PrimaryWindow>>,
    ),
    (
        board,
        rebind,
        objective,
        spectate,
        pad,
        vote,
        net,
        updater,
        browser,
        streaks,
        range,
        waves,
        replays,
        editor,
    ): (
        Res<Scoreboard>,
        Res<Rebind>,
        Res<crate::objective::Objective>,
        Res<crate::spectate::Spectate>,
        Res<crate::gamepad::Pad>,
        Res<crate::vote::Vote>,
        Res<crate::net::Net>,
        Res<crate::update::Updater>,
        Res<crate::browser::Browser>,
        Res<crate::streaks::Streaks>,
        Res<crate::practice::Range>,
        Res<crate::horde::Waves>,
        Res<crate::replay::Replays>,
        Res<crate::editor::Editor>,
    ),
) {
    let (player, at) = *me;
    let screen = session.screen;
    for mut bar in &mut bars {
        bar.width = percent(progress.done as f32 / progress.total.max(1) as f32 * 100.);
    }
    if state.0 == screen && (screen != Screen::Menu || *failed == net.failed) {
        for (tag, mut text) in &mut labels {
            let value = match tag.0 {
                20 => session.map.name().to_string(),
                21 if session.mode == Mode::Range => {
                    format!("HEADSHOTS {}", range.heads)
                }
                21 if session.mode == Mode::Zombies => format!("WAVE {}", waves.wave()),
                21 => format!(
                    "{:02}:{:02}",
                    session.remaining as u32 / 60,
                    session.remaining as u32 % 60
                ),
                23 => format!(
                    "{}{}",
                    WEAPONS[arsenal.selected].name,
                    if arsenal.reload > 0. {
                        "  /  RELOADING"
                    } else {
                        ""
                    }
                ),
                24 if arsenal.selected == crate::weapons::SHIELD => "--".into(),
                24 => format!("{:02}", arsenal.ammo[arsenal.selected]),
                30 => format!(
                    "{}  FRAG {}   {}  SMOKE {}   {}  FLASH {}",
                    settings.bindings.name(Bind::Grenade),
                    player.grenades[0],
                    settings.bindings.name(Bind::Smoke),
                    player.grenades[1],
                    settings.bindings.name(Bind::Flash),
                    player.grenades[2]
                ),
                33 => {
                    let key = settings.bindings.name(Bind::Hook);
                    if player.hook_wait > 0. {
                        format!("{key}  HOOK {:.0}", player.hook_wait.ceil())
                    } else if !player.hook_hold {
                        format!("{key}  HOOK TOO FAR")
                    } else {
                        format!("{key}  HOOK READY")
                    }
                }
                31 if session.mode == Mode::Royale => {
                    if player.gliding {
                        format!("{}  DIVE", settings.bindings.name(Bind::Crouch))
                    } else if player.plates > 0. {
                        format!("ARMOUR {:.0}", player.plates)
                    } else {
                        String::new()
                    }
                }
                31 => streaks.status(player.armour),
                25 if arsenal.selected == crate::weapons::SHIELD => String::new(),
                25 => format!("/ {:03}", arsenal.reserve[arsenal.selected]),
                2 => format!(
                    "{}\n{:02} / {:03}{}",
                    WEAPONS[arsenal.selected].name,
                    arsenal.ammo[arsenal.selected],
                    arsenal.reserve[arsenal.selected],
                    if arsenal.reload > 0. {
                        "  RELOADING"
                    } else {
                        ""
                    }
                ),
                4 => {
                    if session.notice_time > 0. {
                        session.notice.clone()
                    } else if session.mode == Mode::GunGame {
                        let kills = board.kills[PLAYER].min(u16::MAX as u32) as u16;
                        let step = (kills / fiveplay_net::GUN_STEP) as usize;
                        let ladder = fiveplay_net::GUN_LADDER.len();
                        let next = match fiveplay_net::GUN_LADDER.get(step + 1) {
                            Some(&w) => weapon_short(w as usize),
                            None => "WIN",
                        };
                        format!(
                            "WEAPON {} OF {ladder}  /  NEXT: {next}",
                            (step + 1).min(ladder)
                        )
                    } else if let Some(r) = net.royale().filter(|_| session.mode == Mode::Royale) {
                        crate::royale::status(r, at.translation)
                    } else {
                        objective.hud_status(&session).unwrap_or_default()
                    }
                }
                26 => mode_short(session.mode).to_string(),
                22 => format!("{:.0}", player.health.clamp(0., 100.).ceil()),
                27 | 28 | 29 => {
                    let part = tag.0 - 27;
                    if session.mode == Mode::Range {
                        crate::practice::status(&range, part)
                    } else if session.mode == Mode::Zombies {
                        waves.status(
                            part,
                            session.remaining,
                            board.kills[PLAYER],
                            career.best_wave,
                        )
                    } else if session.mode == Mode::Royale {
                        let kills = board.kills[PLAYER];
                        match (part, kills) {
                            (0, _) => format!("{} LEFT", net.alive()),
                            (1, 1) => "1 KILL".into(),
                            (1, _) => format!("{kills} KILLS"),
                            _ => format!("ZONE {}", net.royale().map_or(1, |r| r.zone.stage + 1)),
                        }
                    } else if session.mode.teams() {
                        match part {
                            0 => format!("BLUE {:02}", session.blue),
                            1 => format!("TO {}", team_limit(session.mode)),
                            _ => format!("{:02} RED", session.red),
                        }
                    } else {
                        // You against the best other player.
                        let rival = board
                            .standings()
                            .into_iter()
                            .find(|&id| id != PLAYER)
                            .unwrap_or(PLAYER);
                        let limit = if session.mode == Mode::GunGame {
                            score::GUN_GAME_LIMIT
                        } else {
                            score::FFA_LIMIT
                        };
                        match part {
                            0 => format!("YOU {:02}", board.kills[PLAYER]),
                            1 => format!("{} {:02}", score::name(rival), board.kills[rival]),
                            _ => format!("TO {limit}"),
                        }
                    }
                }
                5 => format!(
                    "{}%  /  {}",
                    progress.done * 100 / progress.total.max(1),
                    if progress.done == progress.total {
                        "Ready to Play"
                    } else {
                        match progress.built {
                            0 => "Loading Models",
                            1 => "Spawning Targets",
                            _ => "Loading Assets",
                        }
                    }
                ),
                6 => {
                    if session.damage > 0. {
                        format!(
                            "TAKING FIRE {}",
                            if session.damage_angle.sin() > 0. {
                                "→"
                            } else {
                                "←"
                            }
                        )
                    } else {
                        String::new()
                    }
                }
                14 => {
                    // Loading steps, done ones ticked.
                    let at = if progress.done == progress.total {
                        4
                    } else {
                        match progress.built {
                            0 => 2,
                            1 => 3,
                            _ => 1,
                        }
                    };
                    [
                        "INITIALIZING ENGINE",
                        "LOADING ASSETS",
                        "LOADING MODELS",
                        "SPAWNING TARGETS",
                        "READY TO PLAY",
                    ]
                    .iter()
                    .enumerate()
                    .map(|(i, step)| {
                        let mark = if i < at {
                            "[x]"
                        } else if i == at {
                            "[>]"
                        } else {
                            "[ ]"
                        };
                        format!("{mark} {step}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                }
                7 if session.mode == Mode::Zombies => "THE ZOMBIES GOT YOU".into(),
                7 if session.mode == Mode::Royale && spectate.killer.is_none() => {
                    "THE ZONE GOT YOU".into()
                }
                7 => spectate.killer_line(),
                8 => spectate.focus_line(&settings, &pad),
                9 if session.mode == Mode::Zombies => if net.active() {
                    "BACK WHEN THIS WAVE IS OVER"
                } else {
                    "THE ZOMBIES WIN"
                }
                .into(),
                9 if session.mode == Mode::Royale => {
                    format!("YOU PLACED {}", score::ordinal(board.place(PLAYER)))
                }
                9 => spectate.redeploy_line(&settings, &pad),
                11 => vote.status(&pad),
                12 => net.status.clone(),
                13 => updater.status(),
                10 => {
                    if pad.active {
                        pad.style.help()
                    } else {
                        help(&settings)
                    }
                }
                _ => continue,
            };
            let value = crate::lang::tr(&value);
            if **text != value {
                **text = value;
            }
        }
        // Hit feedback is driven here so the reticle stays a single image
        // node. It keeps its size while aiming: smaller, its thin lines fade
        // away in a small window.
        let hit = session.hit > 0.;
        for (mut image, mut transform) in &mut reticles {
            image.color = if hit {
                Color::srgb(1., 0.45, 0.2)
            } else {
                Color::WHITE
            };
            transform.scale = Vec2::splat(if hit { 1.3 } else { 1. });
        }
        return;
    }
    // Rebuilding the same screen (a setting changed) stays where it was.
    let mut scrolled = ScrollPosition::default();
    for (entity, shown, at) in &roots {
        if shown.0 == screen {
            scrolled = at.clone();
        }
        commands.entity(entity).despawn();
    }
    state.0 = screen;
    *failed = net.failed;
    let playing = screen == Screen::Playing;
    let dead = screen == Screen::Dead;
    commands
        .spawn((
            UiRoot(screen),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                padding: if playing || dead {
                    UiRect::all(px(24))
                } else {
                    UiRect::new(px(64), px(64), px(40), px(28))
                },
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(if playing || dead { 0. } else { 16. }),
                overflow: if playing || dead || matches!(screen, Screen::Replay | Screen::Editor) {
                    Overflow::DEFAULT
                } else {
                    Overflow::scroll_y()
                },
                ..default()
            },
            scrolled,
            BackgroundColor(if playing {
                Color::NONE
            } else if dead {
                // A faint red wash over the kill-cam and spectator view.
                Color::srgba(0.35, 0.02, 0.02, 0.12)
            } else if matches!(screen, Screen::Replay | Screen::Editor) {
                Color::NONE
            } else if screen == Screen::EditorMenu {
                theme::BG.with_alpha(0.6)
            } else if screen == Screen::Paused {
                theme::BG.with_alpha(0.86)
            } else {
                theme::BG
            }),
        ))
        .with_children(|root| {
            if playing {
                hud(root, &ui, &crosshairs, &settings, &session);
            } else if dead {
                death_hud(
                    root,
                    &ui,
                    &screen_title(screen, &session, &board),
                    session.mode,
                );
            } else {
                menu_screen(
                    root,
                    &ui,
                    &crosshairs,
                    &settings,
                    &session,
                    &arsenal,
                    &career,
                    &board,
                    &rebind,
                    &pad,
                    &vote,
                    &net,
                    &updater,
                    &browser,
                    &replays,
                    &editor,
                    range.lesson.as_ref().is_some_and(|l| !l.finished()),
                    window.physical_size(),
                );
            }
        });
}
pub fn interact(
    mut actions: ResMut<Actions>,
    mut session: ResMut<Session>,
    mut settings: ResMut<Settings>,
    mut state: ResMut<UiState>,
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<(&mut Player, &mut Transform)>,
    mut window: Single<&mut Window>,
    mut exit: MessageWriter<AppExit>,
    spatial: avian3d::prelude::SpatialQuery,
    mut bots: Query<(&mut crate::combat::Bot, &mut Transform, &mut Visibility), Without<Player>>,
    (
        mut board,
        mut rebind,
        mut objective,
        mut spectate,
        mut vote,
        mut net,
        mut supplies,
        mut updater,
        mut browser,
        mut range,
        career,
        mut waves,
        mut replays,
        mut editor,
        mut clipboard,
        mut touch,
    ): (
        ResMut<Scoreboard>,
        ResMut<Rebind>,
        ResMut<crate::objective::Objective>,
        ResMut<crate::spectate::Spectate>,
        ResMut<crate::vote::Vote>,
        ResMut<crate::net::Net>,
        ResMut<crate::supply::Supplies>,
        ResMut<crate::update::Updater>,
        ResMut<crate::browser::Browser>,
        ResMut<crate::practice::Range>,
        Res<Career>,
        ResMut<crate::horde::Waves>,
        ResMut<crate::replay::Replays>,
        ResMut<crate::editor::Editor>,
        Option<ResMut<bevy::clipboard::Clipboard>>,
        ResMut<crate::touch::Touch>,
    ),
) {
    for action in actions.0.drain(..) {
        match action {
            // Online, the server starts every match.
            Action::Play if net.online() => {}
            // Battle royale again: everyone drops once more.
            Action::Play if net.active() => net.host(session.weather),
            // Singleplayer starts the mode and map picked on the main menu.
            Action::Play => {
                vote.start_direct(session.map, session.mode);
            }
            Action::SkipStep => {
                let (hits, heads) = (range.hits, range.heads);
                if let Some(lesson) = &mut range.lesson {
                    lesson.next(hits, heads);
                }
                session.screen = session.paused_from;
            }
            Action::Practice | Action::Tutorial
                if net.active() || vote.phase != crate::vote::Phase::Idle => {}
            Action::Practice | Action::Tutorial => {
                range.lesson = matches!(action, Action::Tutorial).then(Default::default);
                range.before = Some((session.map, session.mode));
                vote.start_direct(Map::Range, Mode::Range);
            }
            Action::Cycle(pick, forward) => {
                match pick {
                    Pick::Mode => {
                        session.mode = step(&Mode::ALL, session.mode, forward);
                        // A player-made map stays: it has every other mode.
                        let own = matches!(session.screen, Screen::EditorMenu | Screen::Maps);
                        if own && session.mode == Mode::Royale {
                            session.mode = step(&Mode::ALL, session.mode, forward);
                        }
                        session.map = map_for(session.mode, session.map);
                    }
                    Pick::Map => {
                        session.map = step(&Map::MENU, session.map, forward);
                        session.mode = mode_for(session.map, session.mode);
                    }
                    Pick::Weather => {
                        session.weather =
                            crate::weather::step(session.weather, session.map, forward)
                    }
                    Pick::Quality => {
                        settings.quality =
                            step(&crate::graphics::Quality::ALL, settings.quality, forward)
                    }
                    Pick::RenderScale => {
                        settings.render_scale = step(
                            &crate::graphics::RENDER_SCALES,
                            settings.render_scale,
                            forward,
                        )
                    }
                    Pick::FpsCap => {
                        settings.fps_cap =
                            step(&crate::graphics::FPS_CAPS, settings.fps_cap, forward)
                    }
                    Pick::Crosshair => {
                        let all: Vec<usize> = (0..CROSSHAIRS.len()).collect();
                        settings.crosshair = step(&all, settings.crosshair, forward);
                    }
                    Pick::Language => {
                        settings.language =
                            step(&crate::lang::Language::ALL, settings.language, forward);
                        crate::lang::set(settings.language);
                    }
                    Pick::TeamColours => {
                        settings.colour_mode = step(
                            &crate::colours::ColourMode::ALL,
                            settings.colour_mode,
                            forward,
                        )
                    }
                    Pick::TextSize => {
                        settings.text_size = step(&theme::TEXT_SIZES, settings.text_size, forward)
                    }
                    Pick::Resolution => {
                        let now = (
                            window.resolution.physical_width(),
                            window.resolution.physical_height(),
                        );
                        let (w, h) = step(&RESOLUTIONS, now, forward);
                        window.resolution.set_physical_resolution(w, h);
                    }
                }
                state.0 = Screen::Loading;
            }
            Action::PickMap(map) => {
                session.map = map;
                session.mode = mode_for(map, session.mode);
                state.0 = Screen::Loading;
            }
            Action::PickCrosshair(i) => {
                settings.crosshair = i.min(CROSSHAIRS.len() - 1);
                state.0 = Screen::Loading;
            }
            Action::ResetSettings => {
                let (bindings, touch) = (settings.bindings, settings.touch);
                *settings = Settings::default();
                (settings.bindings, settings.touch) = (bindings, touch);
                state.0 = Screen::Loading;
            }
            Action::Github => crate::update::open_page(if cfg!(target_arch = "wasm32") {
                "https://github.com/draftiermovie/fiveplay/releases/latest"
            } else {
                "https://github.com/draftiermovie/fiveplay"
            }),
            Action::Vote(option) => {
                if vote.online && vote.phase == crate::vote::Phase::Voting {
                    net.queue(fiveplay_net::ClientMsg::Vote {
                        option: option as u8,
                    });
                }
                vote.cast(PLAYER, option);
                state.0 = Screen::Loading;
            }
            Action::Launch => {
                board.reset();
                if session.mode == Mode::Royale && !net.active() {
                    // The match runs like a server's, which launches this
                    // again once it is there (see `Net::host`).
                    net.host(session.weather);
                }
                if !net.active() {
                    session.sky =
                        crate::weather::choose(session.weather, session.map, session.elapsed);
                }
                if !net.active() {
                    // Offline, Blue's base is always on the east side.
                    crate::objective::set_blue_west(false);
                }
                objective.reset();
                supplies.reset();
                waves.launch();
                replays.reset();
                *spectate = default();
                session.notice_time = 0.;
                session.damage = 0.;
                session.hit = 0.;
                session.kills = 0;
                session.deaths = 0;
                session.blue = 0;
                session.red = 0;
                session.remaining = 300.;
                session.screen = Screen::Playing;
                player.0.redeploy();
                player.0.yaw = 0.;
                player.0.pitch = 0.;
                player.1.translation = crate::world::player_spawn(session.map, session.mode);
                arsenal.deploy();
                // Every match deals out other skills: some bots are sharp,
                // some are hopeless.
                let levels = fiveplay_net::skill::lineup(session.elapsed.to_bits() as u64);
                for (mut bot, mut transform, mut visibility) in &mut bots {
                    bot.skill = fiveplay_net::skill::Skill::new(levels[bot.index % levels.len()]);
                    bot.revive();
                    transform.translation = crate::world::spawn_point(bot.index);
                    *visibility = Visibility::Inherited;
                    // Only the player and the dead.
                    if session.mode == Mode::Zombies || bot.id() >= score::OFFLINE {
                        bot.bench();
                        *visibility = Visibility::Hidden;
                    }
                }
            }
            Action::Loadout => session.screen = Screen::Loadout,
            Action::Settings => {
                session.settings_from = if session.screen == Screen::Paused {
                    Screen::Paused
                } else {
                    Screen::Menu
                };
                session.screen = Screen::Settings;
            }
            Action::Controls => session.screen = Screen::Controls,
            Action::Rebind(bind) => {
                rebind.0 = Some(bind);
                state.0 = Screen::Loading;
            }
            Action::Touch(act) => touch.act(act, &mut session, &mut settings),
            Action::ResetControls => {
                settings.bindings = default();
                rebind.0 = None;
                state.0 = Screen::Loading;
            }
            Action::Fullscreen => {
                settings.fullscreen = !settings.fullscreen;
                window.mode = window_mode(settings.fullscreen);
                state.0 = Screen::Loading;
            }
            Action::Profile => session.screen = Screen::Profile,
            Action::WatchBest => replays.watch_best(&mut session, arsenal.selected),
            Action::SaveReplay => {
                replays.save();
                state.0 = Screen::Loading;
            }
            Action::Replays => {
                replays.refresh();
                session.screen = Screen::Replays;
            }
            Action::WatchReplay(i) => replays.watch_saved(i, &mut session, arsenal.selected),
            Action::DeleteReplay(i) => {
                replays.delete(i);
                state.0 = Screen::Loading;
            }
            Action::ReplayPause => {
                replays.toggle_pause();
                state.0 = Screen::Loading;
            }
            Action::ReplayEyes => {
                replays.toggle_eyes();
                state.0 = Screen::Loading;
            }
            Action::Editor(act) => {
                let clipboard = clipboard.as_mut().map(|c| c.reborrow());
                editor.act(act, &mut session, &mut vote, &mut net, clipboard);
                state.0 = Screen::Loading;
            }
            Action::Quit => {
                exit.write(AppExit::Success);
            }
            Action::Back => {
                rebind.0 = None;
                session.screen = match session.screen {
                    Screen::Settings => session.settings_from,
                    Screen::Controls => Screen::Settings,
                    Screen::TouchEdit => Screen::Controls,
                    Screen::Replay => session.replay_from,
                    Screen::Replays => Screen::Profile,
                    Screen::Maps => session.maps_from,
                    _ => Screen::Menu,
                };
            }
            Action::Resume => session.screen = session.paused_from,
            Action::PrevTarget => spectate.cycle -= 1,
            Action::NextTarget => spectate.cycle += 1,
            Action::Respawn => {
                // Not before the kill-cam and countdown are over.
                // Among zombies, only the end of a wave brings you back.
                if !spectate.ready() || matches!(session.mode, Mode::Zombies | Mode::Royale) {
                    continue;
                }
                if net.active() {
                    // The server picks the spawn; `net` redeploys on its reply.
                    net.queue(fiveplay_net::ClientMsg::Respawn);
                    continue;
                }
                *spectate = default();
                session.damage = 0.;
                let threats = bots.iter().filter_map(|(bot, tr, _)| {
                    (bot.health > 0. && crate::score::enemies(session.mode, PLAYER, bot.id()))
                        .then_some((tr.translation + Vec3::Y * 1.5, tr.translation))
                });
                let spawn = crate::world::covered_spawn(session.mode, PLAYER, threats, &spatial);
                player.0.redeploy();
                player.1.translation = spawn + Vec3::Y * (crate::player::FEET_OFFSET + 0.05);
                arsenal.deploy();
                session.screen = Screen::Playing;
            }
            Action::Shadows => {
                // On Low there are no shadows: turning them on raises the
                // preset to Medium.
                if settings.quality == crate::graphics::Quality::Low {
                    settings.quality = crate::graphics::Quality::Medium;
                    settings.shadows = true;
                } else {
                    settings.shadows = !settings.shadows;
                }
                state.0 = Screen::Loading;
            }
            Action::Minimap => {
                settings.minimap = !settings.minimap;
                state.0 = Screen::Loading;
            }
            Action::HeadshotDing => {
                settings.headshot_ding = !settings.headshot_ding;
                state.0 = Screen::Loading;
            }
            Action::PadInvert => {
                settings.pad_invert = !settings.pad_invert;
                state.0 = Screen::Loading;
            }
            Action::Fps => {
                settings.show_fps = !settings.show_fps;
                state.0 = Screen::Loading;
            }
            Action::Online if net.active() => {}
            Action::Online => {
                net.connect();
                state.0 = Screen::Loading;
            }
            Action::EditServer => {
                net.toggle_editing(false);
                state.0 = Screen::Loading;
            }
            Action::Update => updater.activate(),
            Action::Browser => {
                session.screen = Screen::Servers;
                browser.refresh(browser_addresses(&net));
            }
            Action::RefreshServers => browser.refresh(browser_addresses(&net)),
            Action::JoinServer(i) => {
                if let Some(entry) = browser.entries().get(i) {
                    net.address = entry.address.clone();
                    net.connect();
                    session.screen = Screen::Menu;
                    state.0 = Screen::Loading;
                }
            }
            Action::EditName => {
                net.toggle_editing(true);
                state.0 = Screen::Loading;
            }
            Action::Attach(attachment) => {
                let i = arsenal.selected;
                arsenal.attachments[i] = attachment;
                state.0 = Screen::Loading;
            }
            Action::SuitPaint(i) => {
                if crate::suits::paint_unlocked(i, &career) {
                    arsenal.suit.paint = i;
                    state.0 = Screen::Loading;
                }
            }
            Action::SuitHelmet(i) => {
                if crate::suits::helmet_unlocked(i, &career) {
                    arsenal.suit.helmet = i;
                    state.0 = Screen::Loading;
                }
            }
            Action::Skin(i) => {
                if crate::skins::unlocked(i, career.kills) {
                    let gun = arsenal.selected;
                    arsenal.skins[gun] = i;
                    state.0 = Screen::Loading;
                }
            }
            Action::Weapon(i) => {
                arsenal.selected = i;
                state.0 = Screen::Loading;
            }
        }
    }
}

/// Servers the browser asks: the one on the main menu, recent ones and the
/// server built into this copy of the game (the public list is added by the
/// browser itself).
fn browser_addresses(net: &crate::net::Net) -> Vec<String> {
    let mut list = vec![net.address.clone()];
    list.extend(net.recent.iter().cloned());
    if let Some(builtin) = option_env!("FIVEPLAY_DEFAULT_SERVER") {
        list.push(builtin.into());
    }
    list
}
/// Keeps an open server browser fresh: rebuilds it when answers arrive and
/// asks again every few seconds.
pub fn browser(
    time: Res<Time>,
    session: Res<Session>,
    net: Res<crate::net::Net>,
    mut browser: ResMut<crate::browser::Browser>,
    mut state: ResMut<UiState>,
) {
    if session.screen != Screen::Servers {
        return;
    }
    browser.since_refresh += time.delta_secs();
    if browser.since_refresh > crate::browser::REFRESH_EVERY {
        browser.refresh(browser_addresses(&net));
    }
    if browser.changed() {
        state.0 = Screen::Loading;
    }
}

/// Root of the frame-rate overlay; lives outside `UiRoot` so screen changes
/// never rebuild it.
#[derive(Component)]
pub struct FpsCounter;
#[derive(Component)]
pub struct FpsText;
fn spawn_fps(commands: &mut Commands) {
    commands
        .spawn((
            FpsCounter,
            Node {
                position_type: PositionType::Absolute,
                top: px(8),
                right: px(10),
                ..default()
            },
            // Above menus, the HUD and nameplates.
            GlobalZIndex(50),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                FpsText,
                Text::new("-- FPS"),
                theme::mono(12., 700),
                TextColor(theme::FPS_GOOD),
            ));
        });
}
/// Shows the smoothed frame rate and frame time, refreshed four times a
/// second so the digits stay readable. Green at 60+, amber at 30+, red below.
pub fn fps(
    time: Res<Time>,
    settings: Res<Settings>,
    diagnostics: Res<bevy::diagnostic::DiagnosticsStore>,
    mut root: Single<&mut Visibility, With<FpsCounter>>,
    mut text: Single<(&mut Text, &mut TextColor), With<FpsText>>,
    mut since: Local<f32>,
) {
    use bevy::diagnostic::FrameTimeDiagnosticsPlugin as Frames;
    let target = if settings.show_fps {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **root != target {
        **root = target;
    }
    *since += time.delta_secs();
    if !settings.show_fps || *since < 0.25 {
        return;
    }
    *since = 0.;
    let Some(fps) = diagnostics.get(&Frames::FPS).and_then(|d| d.smoothed()) else {
        return;
    };
    let ms = diagnostics
        .get(&Frames::FRAME_TIME)
        .and_then(|d| d.smoothed())
        .unwrap_or(1000. / fps.max(1.));
    text.0.0 = format!("{fps:.0} FPS / {ms:.1} MS");
    text.1.0 = if fps >= 60. {
        theme::FPS_GOOD
    } else if fps >= 30. {
        theme::GOLD
    } else {
        theme::DANGER_TEXT
    };
}

/// The HUD's TAB standings overlay.
#[derive(Component)]
pub struct ScorePanel;
/// One cell of a standings table: `row` 0 is the header, 1.. are places.
#[derive(Component)]
pub struct ScoreCell {
    row: usize,
    col: usize,
}
/// A row of a standings table, gone while nobody is in that place.
#[derive(Component)]
pub struct ScoreRow(usize);
/// A standings table whose cells `standings` fills every frame.
fn standings_table(p: &mut ChildSpawnerCommands) {
    for row in 0..=score::COMBATANTS {
        p.spawn((
            ScoreRow(row),
            Node {
                flex_direction: FlexDirection::Row,
                padding: UiRect::vertical(px(2)),
                ..default()
            },
        ))
        .with_children(|r| {
            for (col, width) in [(0, 230.), (1, 80.), (2, 80.), (3, 70.), (4, 80.)] {
                r.spawn(Node {
                    width: px(width),
                    justify_content: if col == 0 {
                        JustifyContent::Start
                    } else {
                        JustifyContent::End
                    },
                    ..default()
                })
                .with_children(|c| {
                    c.spawn((
                        ScoreCell { row, col },
                        Text::new(""),
                        theme::mono(if row == 0 { 11. } else { 15. }, 700),
                        TextColor(theme::TEXT_MUTED),
                    ));
                });
            }
        });
    }
}
/// Fills standings tables, shows the TAB overlay and writes the kill feed.
pub fn standings(
    session: Res<Session>,
    settings: Res<Settings>,
    pad: Res<crate::gamepad::Pad>,
    board: Res<Scoreboard>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cells: Query<(&ScoreCell, &mut Text, &mut TextColor)>,
    mut rows: Query<(&ScoreRow, &mut Node)>,
    mut panels: Query<&mut Visibility, With<ScorePanel>>,
) {
    // Empty places (named `-`) stay empty rows at the bottom.
    let empty = |id: usize| score::name(id) == "-";
    let mut order = board.standings();
    order.sort_by_key(|&id| empty(id));
    let present = order.iter().filter(|&&id| !empty(id)).count();
    for (row, mut node) in &mut rows {
        // Never fewer than the usual places, so the table keeps its size.
        let display = if row.0 <= present.max(score::OFFLINE) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (cell, mut text, mut color) in &mut cells {
        let value = if cell.row == 0 {
            color.0 = theme::TEXT_MUTED;
            crate::lang::tr(["#  PLAYER", "KILLS", "DEATHS", "K/D", "PING"][cell.col])
        } else {
            let id = order[cell.row - 1];
            color.0 = if id == PLAYER {
                theme::BRAND_TEXT
            } else if session.mode.teams() {
                settings.colour_mode.text(score::team(id) == score::BLUE)
            } else {
                Color::WHITE
            };
            match cell.col {
                _ if empty(id) => String::new(),
                0 => {
                    let mark = if session.mode.teams() {
                        settings.colour_mode.mark(score::team(id) == score::BLUE)
                    } else {
                        ""
                    };
                    format!("{}  {mark}{}", board.place(id), score::name(id))
                }
                1 => board.kills[id].to_string(),
                2 => board.deaths[id].to_string(),
                3 => format!(
                    "{:.2}",
                    board.kills[id] as f32 / board.deaths[id].max(1) as f32
                ),
                _ => score::tag(id),
            }
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    // FIVEPLAY_TEST_SCORES keeps it open (for screenshots in tests).
    let held = settings.bindings.pressed(&keys, Bind::Scoreboard)
        || pad.scoreboard
        || std::env::var_os("FIVEPLAY_TEST_SCORES").is_some();
    let show = matches!(session.screen, Screen::Playing | Screen::Dead) && held;
    for mut visibility in &mut panels {
        let target = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != target {
            *visibility = target;
        }
    }
}

pub fn window_mode(fullscreen: bool) -> WindowMode {
    if fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

/// The action waiting for a key on the Controls screen.
#[derive(Resource, Default)]
pub struct Rebind(pub Option<Bind>);
/// Assigns the next key press to the waiting action. Runs before
/// `game::input` and consumes the key, so Escape cancels the capture instead
/// of leaving the screen.
pub fn capture_key(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut rebind: ResMut<Rebind>,
    mut settings: ResMut<Settings>,
    mut state: ResMut<UiState>,
    session: Res<Session>,
    mut pad: ResMut<crate::gamepad::Pad>,
) {
    let Some(bind) = rebind.0 else {
        return;
    };
    if session.screen != Screen::Controls {
        rebind.0 = None;
        return;
    }
    if pad.back {
        // Consume B so it does not also leave the screen.
        pad.back = false;
        rebind.0 = None;
        state.0 = Screen::Loading;
        return;
    }
    let Some(&key) = keys.get_just_pressed().next() else {
        return;
    };
    keys.clear_just_pressed(key);
    if key == KeyCode::Escape {
        rebind.0 = None;
    } else if cfg!(target_arch = "wasm32") && crate::controls::browser_reserved(key) {
        // Ctrl+W would close the browser tab: keep waiting.
        return;
    } else if crate::controls::key_label(key).is_some() {
        settings.bindings.set(bind, key);
        rebind.0 = None;
    } else {
        // Reserved (weapon keys 0-9) or unsupported: keep waiting.
        return;
    }
    state.0 = Screen::Loading;
}

/// The settings adjusted with a slider.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum SliderKind {
    Sensitivity,
    PadSensitivity,
    Fov,
    Volume,
}
impl SliderKind {
    const ALL: [SliderKind; 4] = [
        SliderKind::Sensitivity,
        SliderKind::PadSensitivity,
        SliderKind::Fov,
        SliderKind::Volume,
    ];
    /// (min, max, step, decimal places) in display units.
    fn range(self) -> (f32, f32, f32, i32) {
        match self {
            SliderKind::Sensitivity => (0.5, 10., 0.1, 1),
            SliderKind::Fov => (60., 120., 1., 0),
            SliderKind::Volume => (0., 100., 1., 0),
            SliderKind::PadSensitivity => (0.2, 3., 0.1, 1),
        }
    }
    fn get(self, s: &Settings) -> f32 {
        match self {
            SliderKind::Sensitivity => s.sensitivity * 1000.,
            SliderKind::Fov => s.fov,
            SliderKind::Volume => s.volume * 100.,
            SliderKind::PadSensitivity => s.pad_sensitivity,
        }
    }
    fn set(self, s: &mut Settings, v: f32) {
        match self {
            SliderKind::Sensitivity => s.sensitivity = v / 1000.,
            SliderKind::Fov => s.fov = v,
            SliderKind::Volume => s.volume = v / 100.,
            SliderKind::PadSensitivity => s.pad_sensitivity = v,
        }
    }
    fn title(self) -> &'static str {
        match self {
            SliderKind::Sensitivity => "SENSITIVITY",
            SliderKind::Fov => "FIELD OF VIEW",
            SliderKind::Volume => "AUDIO",
            SliderKind::PadSensitivity => "TOUCH + CONTROLLER",
        }
    }
    fn value_text(self, s: &Settings) -> String {
        let v = self.get(s);
        match self {
            SliderKind::Sensitivity | SliderKind::PadSensitivity => format!("{v:.1}"),
            SliderKind::Fov => format!("{v:.0}"),
            SliderKind::Volume => format!("{v:.0}%"),
        }
    }
}
#[derive(Component)]
pub struct SliderCaption(SliderKind);
#[derive(Component)]
pub struct SliderKnob;
const KNOB: f32 = 18.;
/// A caption plus a draggable slider (click the rail to jump, drag the knob,
/// or use the arrow keys once it has focus).
fn setting_slider(p: &mut ChildSpawnerCommands, kind: SliderKind, settings: &Settings) {
    let (min, max, step, places) = kind.range();
    setting_row(p, kind.title(), |p| {
        p.spawn((
            kind,
            Slider {
                track_click: TrackClick::Snap,
                ..default()
            },
            SliderValue(kind.get(settings)),
            SliderRange::new(min, max),
            SliderStep(step),
            SliderPrecision(places),
            Hovered::default(),
            bevy::input_focus::tab_navigation::TabIndex(0),
            Node {
                width: percent(100),
                height: px(KNOB),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|p| {
            // Rail.
            p.spawn((
                Node {
                    height: px(6),
                    ..default()
                },
                BackgroundColor(theme::BORDER),
            ));
            // Travel area, short by the knob width so the knob never overhangs.
            p.spawn(Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(KNOB),
                top: px(0),
                bottom: px(0),
                ..default()
            })
            .with_children(|p| {
                p.spawn((
                    SliderKnob,
                    SliderThumb,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(KNOB),
                        height: px(KNOB),
                        left: percent(0),
                        ..default()
                    },
                    BackgroundColor(theme::TEXT),
                ));
            });
        });
        p.spawn(Node {
            width: px(84),
            justify_content: JustifyContent::End,
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                SliderCaption(kind),
                Text::new(kind.value_text(settings)),
                theme::mono(14., 700),
                TextColor(theme::TEXT),
            ));
        });
    });
}
/// Applies a slider move to the settings as it happens.
pub fn slider_changed(
    change: On<ValueChange<f32>>,
    kinds: Query<&SliderKind>,
    mut touch: ResMut<crate::touch::Touch>,
    mut settings: ResMut<Settings>,
    mut commands: Commands,
) {
    if touch.scrolling() {
        return;
    }
    if let Ok(kind) = kinds.get(change.source) {
        if touch.slid.is_none() {
            touch.slid = Some((change.source, kind.get(&settings)));
        }
        kind.set(&mut settings, change.value);
        commands
            .entity(change.source)
            .insert(SliderValue(change.value));
    }
}
/// Moves each knob to its value and keeps the captions current.
pub fn sliders(
    settings: Res<Settings>,
    focus: Res<crate::gamepad::PadFocus>,
    sliders: Query<(Entity, &SliderValue, &SliderRange, &Hovered, &Children), With<SliderKind>>,
    travel: Query<&Children, Without<SliderKind>>,
    mut knobs: Query<(&mut Node, &mut BackgroundColor), With<SliderKnob>>,
    mut captions: Query<(&SliderCaption, &mut Text)>,
) {
    for (entity, value, range, hovered, children) in &sliders {
        let lit = hovered.get() || focus.0 == Some(entity);
        for child in children.iter() {
            let Ok(grandchildren) = travel.get(child) else {
                continue;
            };
            for knob in grandchildren.iter() {
                if let Ok((mut node, mut color)) = knobs.get_mut(knob) {
                    node.left = percent(range.thumb_position(value.0) * 100.);
                    color.0 = if lit { theme::BRAND_TEXT } else { theme::TEXT };
                }
            }
        }
    }
    if settings.is_changed() {
        for (caption, mut text) in &mut captions {
            text.0 = caption.0.value_text(&settings);
        }
    }
}

/// The three vote cards: map image, name and mode on top, and (once
/// revealed) a voter icon for everyone who picked it in the bottom left.
fn vote_cards(p: &mut ChildSpawnerCommands, ui: &UiAssets, vote: &crate::vote::Vote) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(18),
        row_gap: px(18),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|row| {
        for (i, (map, mode)) in vote.options.iter().enumerate() {
            let revealed = vote.revealed();
            let winner = revealed && vote.winner == i;
            let chosen = vote.votes[PLAYER] == Some(i);
            let base = if revealed && !winner {
                Color::srgb(0.38, 0.4, 0.45)
            } else {
                Color::WHITE
            };
            let image = map_image(ui, *map);
            let mut frame = ImageNode::new(image);
            frame.color = base;
            let outline = if winner {
                theme::GOLD
            } else if chosen {
                theme::BRAND
            } else {
                Color::srgba(1., 1., 1., 0.15)
            };
            row.spawn((
                Button,
                Hovered::default(),
                Action::Vote(i),
                ButtonTint {
                    base,
                    hover: if revealed {
                        base
                    } else {
                        Color::srgb(0.8, 0.92, 1.05)
                    },
                },
                frame,
                Node {
                    width: px(448),
                    height: px(252),
                    border: UiRect::all(px(if winner || chosen { 5. } else { 2. })),
                    border_radius: BorderRadius::all(px(10)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                BorderColor::all(outline),
                UiTransform::IDENTITY,
            ))
            .with_children(|card| {
                // Name band across the top of the image.
                card.spawn((
                    Node {
                        width: percent(100),
                        padding: UiRect::axes(px(12), px(8)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(2),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.68)),
                ))
                .with_children(|band| {
                    text(
                        band,
                        map.name(),
                        24.,
                        if winner { theme::GOLD } else { Color::WHITE },
                    );
                    text(
                        band,
                        &format!("{}   /   {}", mode.name(), i + 1),
                        13.,
                        theme::ONLINE_TEXT,
                    );
                });
                // Voter icons, bottom left, once everyone has voted.
                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(5),
                    row_gap: px(5),
                    padding: UiRect::all(px(9)),
                    ..default()
                })
                .with_children(|chips| {
                    if !revealed {
                        return;
                    }
                    for (voter, choice) in vote.votes.iter().enumerate() {
                        if *choice == Some(i) {
                            vote_chip(chips, voter, vote.online);
                        }
                    }
                });
            });
        }
    });
}
/// A small round icon for one voter: YOU, or the bot's number (online, the
/// first letters of the player's name) in its colour.
fn vote_chip(p: &mut ChildSpawnerCommands, voter: usize, online: bool) {
    let (name, fill) = if voter == PLAYER {
        ("YOU".to_string(), theme::ONLINE_TEXT)
    } else if online {
        let name: String = score::name(voter).chars().take(3).collect();
        (name, crate::soldier::colour(voter - 1))
    } else {
        (format!("{voter:02}"), crate::soldier::colour(voter - 1))
    };
    p.spawn((
        Node {
            width: px(34),
            height: px(34),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(fill),
        BorderColor::all(Color::srgba(1., 1., 1., 0.9)),
    ))
    .with_children(|chip| {
        let size = if voter == PLAYER || name.len() > 2 {
            10.
        } else {
            13.
        };
        text(chip, &name, size, theme::ONLINE_INK);
    });
}
