//! Touch controls (tablets, touch Chromebooks, the browser version on a
//! phone): a stick wherever the left thumb lands, drag on the right to look,
//! and round buttons for fire, aim, jump, crouch, reload, weapon, grenades
//! and pause. They show up after the first touch in a match and hide again
//! when a key is pressed.
//!
//! Touch acts like a controller: it adds to `gamepad::Pad`, which movement,
//! weapons and menus already read (looking turns the view directly).
use crate::{game::*, gamepad::Pad};
use bevy::{input::touch::Touches, prelude::*, window::PrimaryWindow};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Component)]
pub enum TouchButton {
    Fire,
    Aim,
    Jump,
    Crouch,
    Reload,
    Weapon,
    Frag,
    Smoke,
    Flash,
    Melee,
    Hook,
    Pause,
}
impl TouchButton {
    const ALL: [TouchButton; 12] = [
        TouchButton::Fire,
        TouchButton::Aim,
        TouchButton::Jump,
        TouchButton::Crouch,
        TouchButton::Reload,
        TouchButton::Weapon,
        TouchButton::Frag,
        TouchButton::Smoke,
        TouchButton::Flash,
        TouchButton::Melee,
        TouchButton::Hook,
        TouchButton::Pause,
    ];
    fn label(self) -> &'static str {
        match self {
            TouchButton::Fire => "FIRE",
            TouchButton::Aim => "AIM",
            TouchButton::Jump => "JUMP",
            TouchButton::Crouch => "SLIDE",
            TouchButton::Reload => "R",
            TouchButton::Weapon => "GUN",
            TouchButton::Frag => "FRAG",
            TouchButton::Smoke => "SMOKE",
            TouchButton::Flash => "FLASH",
            TouchButton::Melee => "KNIFE",
            TouchButton::Hook => "HOOK",
            TouchButton::Pause => "II",
        }
    }
    /// Its name while moving it: written out where the caption is a sign.
    fn name(self) -> &'static str {
        match self {
            TouchButton::Reload => "RELOAD",
            TouchButton::Weapon => "NEXT WEAPON",
            TouchButton::Pause => "PAUSE",
            other => other.label(),
        }
    }
    /// Where it is to begin with and how big.
    fn place(self) -> Spot {
        let (x, y, r) = match self {
            TouchButton::Fire => (130., 270., 60.),
            TouchButton::Aim => (262., 210., 40.),
            TouchButton::Reload => (262., 320., 34.),
            TouchButton::Jump => (90., 410., 40.),
            TouchButton::Crouch => (195., 410., 36.),
            TouchButton::Weapon => (360., 280., 32.),
            TouchButton::Frag => (360., 365., 30.),
            TouchButton::Smoke => (360., 440., 30.),
            TouchButton::Flash => (360., 515., 30.),
            TouchButton::Melee => (290., 440., 32.),
            TouchButton::Hook => (290., 515., 32.),
            TouchButton::Pause => (-60., -240., 28.),
        };
        Spot { x, y, r }
    }
    /// The caption's size at the button's own size (interface px).
    fn caption(self) -> f32 {
        if self == TouchButton::Fire { 16. } else { 12. }
    }
}

/// A round control: its centre (interface px from the right and bottom
/// edges, or below zero from the left and top, so it keeps to its corner on
/// any screen) and radius.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    x: f32,
    y: f32,
    r: f32,
}
/// All buttons (in the order of `TouchButton::ALL`) and the resting stick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layout([Spot; SPOTS]);
const SPOTS: usize = TouchButton::ALL.len() + 1;
const STICK_SPOT: usize = SPOTS - 1;
/// How small and big a control can be made, in percent, and one press.
const SIZES: (f32, f32) = (60., 200.);
const SIZE_STEP: f32 = 10.;
impl Default for Layout {
    fn default() -> Self {
        Self(std::array::from_fn(|i| {
            TouchButton::ALL.get(i).map_or(REST, |b| b.place())
        }))
    }
}
impl Layout {
    /// Control `i`'s centre (interface px from the top left) and radius on
    /// a screen of `size`; always wholly on it.
    fn centre(&self, i: usize, size: Vec2) -> (Vec2, f32) {
        let Spot { x, y, r } = self.0[i];
        let from = |at: f32, all: f32| if at < 0. { -at } else { all - at };
        let at = Vec2::new(from(x, size.x), from(y, size.y));
        let r = Vec2::splat(r);
        (at.max(r).min((size - r).max(r)), r.x)
    }
    /// Moves control `i`; it keeps to the edges it is nearest to.
    fn put(&mut self, i: usize, at: Vec2, size: Vec2) {
        let r = Vec2::splat(self.0[i].r);
        let at = at.max(r).min((size - r).max(r));
        let from = |at: f32, all: f32| if at < all * 0.5 { -at } else { all - at };
        self.0[i].x = from(at.x, size.x);
        self.0[i].y = from(at.y, size.y);
    }
    /// Control `i`'s size in percent of how it began.
    fn percent(&self, i: usize) -> f32 {
        (self.0[i].r / Self::default().0[i].r * 100.).round()
    }
    fn resize(&mut self, i: usize, by: f32) {
        let to = (self.percent(i) + by).clamp(SIZES.0, SIZES.1);
        self.0[i].r = Self::default().0[i].r * to / 100.;
    }
    /// Left and right swapped, for playing left-handed.
    pub fn mirrored(mut self) -> Self {
        for spot in &mut self.0 {
            spot.x = -spot.x;
        }
        self
    }
    /// The control nearest to `at`, with room around it for a thumb; of the
    /// first `n`.
    fn hit(&self, at: Vec2, size: Vec2, n: usize) -> Option<usize> {
        (0..n)
            .map(|i| {
                let (c, r) = self.centre(i, size);
                (i, at.distance(c) / r)
            })
            .filter(|(_, d)| *d <= 1.3)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    /// The side of the screen fingers land on to walk: the stick's.
    fn walks(&self, x: f32, size: Vec2) -> bool {
        if self.centre(STICK_SPOT, size).0.x < size.x * 0.5 {
            x < size.x * WALK_SIDE
        } else {
            x > size.x * (1. - WALK_SIDE)
        }
    }
    /// How the save file has it: `x:y:r` for each control.
    pub fn save(&self) -> String {
        let spots = self.0.iter();
        let spots: Vec<String> = spots.map(|s| format!("{}:{}:{}", s.x, s.y, s.r)).collect();
        spots.join(",")
    }
    /// Reads `save`'s text; what is missing or makes no sense stays as it
    /// began.
    pub fn load(text: &str) -> Self {
        let mut layout = Self::default();
        for (i, spot) in text.split(',').enumerate().take(SPOTS) {
            let n: Vec<f32> = spot.split(':').filter_map(|v| v.parse().ok()).collect();
            let &[x, y, r] = n.as_slice() else { continue };
            if !(x.is_finite() && y.is_finite() && r.is_finite()) {
                continue;
            }
            let own = layout.0[i].r;
            layout.0[i] = Spot {
                x,
                y,
                r: r.clamp(own * SIZES.0 / 100., own * SIZES.1 / 100.),
            };
        }
        layout
    }
}
/// The part of the screen's width where a finger that lands walks.
const WALK_SIDE: f32 = 0.42;

/// How far the stick reaches (interface px), but never less than a thumb
/// needs on a phone, where the interface is small (window px).
const STICK: f32 = 64.;
const STICK_MIN: f32 = 50.;
/// Movement below this part of the reach is a resting thumb; from `FULL` on
/// it is full walking speed, and from `SPRINT` on sprinting.
const DEAD: f32 = 0.12;
const FULL: f32 = 0.8;
const SPRINT: f32 = 0.95;
/// Where the stick rests.
const REST: Spot = Spot {
    x: -230.,
    y: 300.,
    r: STICK,
};
const PANEL: Color = Color::srgb(0.031, 0.035, 0.051);
/// How far dragging looks: radians per window px, so the same on a phone as
/// on a big screen, times `swipe`.
const LOOK: f32 = 0.0045;
/// Slow drags aim finely and quick swipes turn around (`speed`: px/s).
fn swipe(speed: f32) -> f32 {
    0.6 + 0.9 * ((speed - 120.) / 1100.).clamp(0., 1.)
}
/// Walking speed left while firing: steadier to aim than a full run.
const FIRE_WALK: f32 = 0.65;

/// The stick's reach in interface px, for a stick of radius `r`.
fn reach(r: f32, scale: f32) -> f32 {
    r.max(STICK_MIN * r / STICK / scale)
}
/// A thumb at `now` on a stick centred on `origin`: where the centre goes
/// (it follows a thumb that slides past the edge, so turning back works at
/// once), the movement (y down) and whether it sprints.
fn push(origin: Vec2, now: Vec2, reach: f32) -> (Vec2, Vec2, bool) {
    let offset = (now - origin) / reach;
    let len = offset.length();
    if len < DEAD {
        return (origin, Vec2::ZERO, false);
    }
    let dir = offset / len;
    let centre = if len > 1.1 {
        now - dir * reach * 1.1
    } else {
        origin
    };
    let amount = ((len - DEAD) / (FULL - DEAD)).min(1.);
    (centre, dir * amount, len > SPRINT)
}

#[derive(Resource, Default)]
pub struct Touch {
    /// Touch is the input in use (shows the controls).
    pub active: bool,
    /// The stick's finger and where it landed.
    stick: Option<(u64, Vec2)>,
    stick_now: Vec2,
    /// Fingers dragging to look, and fingers on buttons.
    look: Vec<u64>,
    held: HashMap<u64, TouchButton>,
    /// Aiming down the sights: a tap on AIM starts and ends it.
    aiming: bool,
    /// How far dragging turns the view this frame (radians, x right and y
    /// down); `player::look` turns it.
    pub turn: Vec2,
    /// Where each finger on the screen is (window pixels).
    fingers: HashMap<u64, Vec2>,
    /// In menus: how far fingers moved up or down this frame (interface px)
    /// and since the last one landed.
    pub scroll: f32,
    travel: Vec2,
    /// Which way they went once that was more than a tap: up or down
    /// (scrolling) or sideways (a slider). Decided once, until they lift.
    upright: Option<bool>,
    /// No finger was down last frame either.
    lifted: bool,
    /// How fast looking around is being dragged (px/s), evened out.
    speed: f32,
    /// The slider these fingers moved, and its value before.
    pub slid: Option<(Entity, f32)>,
    /// The control being moved or resized (its place in `Layout`).
    picked: usize,
}
impl Touch {
    /// The finger moved too far to count as a tap on a button.
    pub fn dragged(&self) -> bool {
        self.upright.is_some()
    }
    /// The finger is scrolling the menu.
    pub fn scrolling(&self) -> bool {
        self.upright == Some(true)
    }
    /// Follows the fingers in a menu: how they moved this frame (interface
    /// px) and whether any is down.
    fn menu_drag(&mut self, step: Vec2, down: bool) {
        if !down && self.lifted {
            // One frame late: buttons hear of the lift around the same time.
            self.travel = Vec2::ZERO;
            self.upright = None;
            self.slid = None;
        }
        self.lifted = !down;
        self.travel += step;
        if self.upright.is_none() && self.travel.length() > TAP {
            self.upright = Some(self.travel.y.abs() > self.travel.x.abs());
        }
        self.scroll = if self.scrolling() { step.y } else { 0. };
    }
}
/// A finger moving less than this (interface px) still taps.
const TAP: f32 = 16.;

#[derive(Component)]
pub struct TouchRoot;
/// A button's caption, in the chosen language.
#[derive(Component)]
pub struct TouchLabel(TouchButton);
#[derive(Component)]
pub struct StickBase;
#[derive(Component)]
pub struct StickKnob;

pub fn setup(mut commands: Commands) {
    commands
        .spawn((
            TouchRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(4),
            bevy::picking::Pickable::IGNORE,
        ))
        .with_children(|root| {
            for button in TouchButton::ALL {
                let r = button.place().r;
                root.spawn((
                    button,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(r * 2.),
                        height: px(r * 2.),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::MAX,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.031, 0.035, 0.051, 0.45)),
                    BorderColor::all(Color::srgba(1., 1., 1., 0.35)),
                    bevy::picking::Pickable::IGNORE,
                ))
                .with_children(|b| {
                    b.spawn((
                        TouchLabel(button),
                        Text::new(button.label()),
                        crate::theme::mono(button.caption(), 800),
                        TextColor(Color::srgba(1., 1., 1., 0.85)),
                    ));
                });
            }
            root.spawn((
                StickBase,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(STICK * 2.),
                    height: px(STICK * 2.),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.031, 0.035, 0.051, 0.3)),
                BorderColor::all(Color::srgba(1., 1., 1., 0.3)),
            ));
            root.spawn((
                StickKnob,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(52),
                    height: px(52),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(crate::theme::BRAND.with_alpha(0.7)),
            ));
            edit_panel(root);
        });
}

/// What the buttons on the panel of `Screen::TouchEdit` do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Open,
    Smaller,
    Bigger,
    Mirror,
    Reset,
}
#[derive(Component)]
pub struct EditPanel;
/// The picked control's name and size.
#[derive(Component)]
pub enum EditText {
    Name,
    Size,
}
fn edit_panel(root: &mut ChildSpawnerCommands) {
    use crate::{
        theme::{self, Kind},
        ui::{Action, cell, flat_button},
    };
    root.spawn((
        EditPanel,
        Node {
            position_type: PositionType::Absolute,
            top: px(24),
            left: percent(50),
            width: px(PANEL_WIDTH),
            margin: UiRect::left(px(-PANEL_WIDTH * 0.5)),
            padding: UiRect::all(px(16)),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(10),
            ..default()
        },
        BackgroundColor(theme::SURFACE),
        BorderColor::all(theme::BORDER),
        Visibility::Hidden,
        ZIndex(1),
    ))
    .with_children(|p| {
        p.spawn((
            Text::new("Drag a button to move it. Yellow ones overlap."),
            theme::mono(14., 500),
            TextColor(theme::TEXT_MUTED),
        ));
        let row = || Node {
            width: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(10),
            ..default()
        };
        p.spawn(row()).with_children(|p| {
            p.spawn(Node {
                flex_grow: 1.,
                ..default()
            })
            .with_children(|p| {
                p.spawn((
                    EditText::Name,
                    Text::new(""),
                    theme::mono(18., 800),
                    TextColor(theme::BRAND_TEXT),
                ));
            });
            let mut size = |title: &str, act: Edit| {
                cell(p, px(64), |p| {
                    flat_button(p, title, Action::Touch(act), Kind::Secondary, 52., 20.)
                });
            };
            size("-", Edit::Smaller);
            size("+", Edit::Bigger);
            p.spawn((
                EditText::Size,
                Text::new(""),
                theme::mono(18., 800),
                TextColor(theme::TEXT),
                Node {
                    width: px(64),
                    ..default()
                },
            ));
        });
        p.spawn(row()).with_children(|p| {
            for (title, action, kind) in [
                ("MIRROR", Action::Touch(Edit::Mirror), Kind::Secondary),
                ("RESET", Action::Touch(Edit::Reset), Kind::Danger),
                ("DONE", Action::Back, Kind::Primary),
            ] {
                cell(p, Val::Auto, |p| {
                    flat_button(p, title, action, kind, 52., 14.)
                });
            }
        });
    });
}
const PANEL_WIDTH: f32 = 480.;

impl Touch {
    /// A press on the panel.
    pub fn act(&mut self, act: Edit, session: &mut Session, settings: &mut Settings) {
        let layout = &mut settings.touch;
        match act {
            Edit::Open => {
                self.picked = TouchButton::Fire as usize;
                session.screen = Screen::TouchEdit;
            }
            Edit::Smaller => layout.resize(self.picked, -SIZE_STEP),
            Edit::Bigger => layout.resize(self.picked, SIZE_STEP),
            Edit::Mirror => *layout = layout.mirrored(),
            Edit::Reset => *layout = Layout::default(),
        }
    }
}

/// On `Screen::TouchEdit`: picks the control under a finger (or the mouse)
/// and drags it along.
#[allow(clippy::too_many_arguments)]
pub fn edit(
    mut touch: ResMut<Touch>,
    session: Res<Session>,
    mut settings: ResMut<Settings>,
    mouse: Res<ButtonInput<MouseButton>>,
    ui_scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    panel: Single<(&ComputedNode, &UiGlobalTransform), With<EditPanel>>,
    mut grab: Local<Option<(u64, Vec2)>>,
    mut known: Local<Vec<u64>>,
) {
    const MOUSE: u64 = u64::MAX;
    let mut down: Vec<(u64, Vec2)> = touch.fingers.iter().map(|(&id, &at)| (id, at)).collect();
    if down.is_empty()
        && mouse.pressed(MouseButton::Left)
        && let Some(at) = window.cursor_position()
    {
        down.push((MOUSE, at));
    }
    if session.screen != Screen::TouchEdit {
        *grab = None;
    } else {
        let scale = ui_scale.0.max(0.01);
        let size = Vec2::new(window.width(), window.height()) / scale;
        for (id, at) in &down {
            let on_panel = panel
                .0
                .contains_point(*panel.1, *at * window.scale_factor());
            if known.contains(id) || grab.is_some() || on_panel {
                continue;
            }
            if let Some(i) = settings.touch.hit(*at / scale, size, SPOTS) {
                touch.picked = i;
                *grab = Some((*id, settings.touch.centre(i, size).0 - *at / scale));
            }
        }
        if let Some((id, offset)) = *grab {
            if let Some((_, at)) = down.iter().find(|d| d.0 == id) {
                let mut layout = settings.touch;
                layout.put(touch.picked, *at / scale + offset, size);
                if layout != settings.touch {
                    settings.touch = layout;
                }
            } else {
                *grab = None;
            }
        }
    }
    *known = down.into_iter().map(|d| d.0).collect();
}

/// Reads the fingers into `Pad` (after `gamepad::read` rebuilt it) and turns
/// the view for dragging fingers.
#[allow(clippy::too_many_arguments)]
pub fn read(
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<Session>,
    settings: Res<Settings>,
    ui_scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut touch: ResMut<Touch>,
    mut pad: ResMut<Pad>,
    time: Res<Time>,
) {
    touch.turn = Vec2::ZERO;
    // This frame's fingers, in window pixels: new ones, lifted ones, and
    // where each held one is now with how far it moved.
    let mut started: Vec<(u64, Vec2)> = Vec::new();
    let mut ended: Vec<u64> = Vec::new();
    let mut moved: HashMap<u64, Vec2> = HashMap::new();
    #[cfg(target_arch = "wasm32")]
    {
        crate::platform::web_touch::install();
        for (kind, id, x, y) in crate::platform::web_touch::drain() {
            let at = Vec2::new(x, y);
            match kind {
                0 => {
                    started.push((id, at));
                    touch.fingers.insert(id, at);
                }
                1 => {
                    if let Some(old) = touch.fingers.insert(id, at) {
                        *moved.entry(id).or_default() += at - old;
                    }
                }
                _ => {
                    touch.fingers.remove(&id);
                    ended.push(id);
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        touch.fingers.clear();
        for t in touches.iter() {
            touch.fingers.insert(t.id(), t.position());
            if t.delta() != Vec2::ZERO {
                moved.insert(t.id(), t.delta());
            }
        }
        for t in touches.iter_just_pressed() {
            started.push((t.id(), t.position()));
        }
        for t in touches
            .iter_just_released()
            .chain(touches.iter_just_canceled())
        {
            ended.push(t.id());
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = &touches;
    // Playing on with a controller, as with a key, puts touch away.
    if pad.moving != Vec2::ZERO || pad.look != Vec2::ZERO || pad.fire || pad.aim {
        touch.active = false;
    }
    if !started.is_empty() {
        touch.active = true;
    }
    if keys.get_just_pressed().next().is_some() {
        touch.active = false;
    }
    let scale = ui_scale.0.max(0.01);
    let playing = session.screen == Screen::Playing;
    if playing {
        // Thumbs playing are not dragging a menu, also not the next one.
        touch.travel = Vec2::ZERO;
        touch.upright = None;
        touch.scroll = 0.;
    } else {
        let step = moved.values().copied().sum::<Vec2>() / scale;
        let down = !touch.fingers.is_empty();
        touch.menu_drag(step, down);
    }
    if !touch.active || !playing {
        touch.stick = None;
        touch.look.clear();
        touch.held.clear();
        touch.aiming = false;
        return;
    }
    let size = Vec2::new(window.width(), window.height()) / scale;
    let layout = settings.touch;
    // New fingers: a button, the stick (left side) or looking.
    for (id, position) in started {
        let at = position / scale;
        let hit = layout.hit(at, size, STICK_SPOT);
        if let Some(button) = hit.map(|i| TouchButton::ALL[i]) {
            touch.held.insert(id, button);
            match button {
                TouchButton::Fire => pad.fire_just = true,
                TouchButton::Jump => pad.jump = true,
                TouchButton::Crouch => pad.crouch_just = true,
                TouchButton::Reload => pad.reload = true,
                TouchButton::Weapon => pad.next_weapon = true,
                TouchButton::Frag => pad.grenade = true,
                TouchButton::Smoke => pad.smoke = true,
                TouchButton::Flash => pad.flash = true,
                TouchButton::Melee => pad.melee = true,
                TouchButton::Hook => pad.hook = true,
                TouchButton::Pause => pad.pause = true,
                TouchButton::Aim => touch.aiming = !touch.aiming,
            }
        } else if layout.walks(at.x, size) && touch.stick.is_none() {
            touch.stick = Some((id, at));
            touch.stick_now = at;
        } else {
            touch.look.push(id);
        }
    }
    // Lifted fingers.
    for id in ended {
        touch.held.remove(&id);
        touch.look.retain(|&l| l != id);
        if touch.stick.is_some_and(|(s, _)| s == id) {
            touch.stick = None;
        }
    }
    pad.aim |= touch.aiming;
    // Held buttons.
    for button in touch.held.values() {
        match button {
            TouchButton::Fire => pad.fire = true,
            TouchButton::Jump => pad.jump_held = true,
            TouchButton::Crouch => pad.crouch = true,
            _ => {}
        }
    }
    // The stick: push to move, all the way to sprint.
    if let Some((id, origin)) = touch.stick
        && let Some(&position) = touch.fingers.get(&id)
    {
        let now = position / scale;
        touch.stick_now = now;
        let (centre, v, sprint) = push(origin, now, reach(layout.0[STICK_SPOT].r, scale));
        touch.stick = Some((id, centre));
        pad.moving = Vec2::new(v.x, -v.y);
        if pad.fire {
            pad.moving *= FIRE_WALK;
        }
        pad.sprint |= sprint && !pad.aim && !pad.fire;
    }
    // Dragging looks around; a thumb on fire or aim turns the view too, to
    // track while shooting.
    let holding = touch
        .held
        .iter()
        .filter(|(_, b)| matches!(b, TouchButton::Fire | TouchButton::Aim))
        .map(|(id, _)| id);
    let drag: Vec2 = touch
        .look
        .iter()
        .chain(holding)
        .filter_map(|id| moved.get(id))
        .sum();
    let invert = if settings.pad_invert { -1. } else { 1. };
    // Screens report fingers at their own pace: some frames bring two moves
    // and others none, so the speed is taken over a few of them.
    let dt = time.delta_secs().max(0.001);
    let blend = 1. - (-dt / 0.05).exp();
    touch.speed += (drag.length() / dt - touch.speed) * blend;
    touch.turn =
        drag * LOOK * swipe(touch.speed) * Vec2::new(1., invert) * settings.pad_sensitivity;
}

/// Shows the touch controls while they are in use, lights held buttons and
/// draws the stick under the thumb.
#[allow(clippy::type_complexity)]
pub fn draw(
    touch: Res<Touch>,
    (session, settings): (Res<Session>, Res<Settings>),
    ui_scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut root: Single<&mut Visibility, (With<TouchRoot>, Without<StickBase>, Without<StickKnob>)>,
    mut buttons: Query<
        (
            &TouchButton,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (Without<StickBase>, Without<StickKnob>),
    >,
    mut base: Single<
        (&mut Node, &mut BackgroundColor),
        (With<StickBase>, Without<TouchButton>, Without<StickKnob>),
    >,
    mut knob: Single<
        (&mut Node, &mut BackgroundColor),
        (With<StickKnob>, Without<TouchButton>, Without<StickBase>),
    >,
    mut labels: Query<(&TouchLabel, &mut Text, &mut TextFont), Without<EditText>>,
    mut panel: Single<
        &mut Visibility,
        (
            With<EditPanel>,
            Without<TouchRoot>,
            Without<StickBase>,
            Without<StickKnob>,
        ),
    >,
    mut captions: Query<(&EditText, &mut Text), Without<TouchLabel>>,
) {
    let editing = session.screen == Screen::TouchEdit;
    let shown = editing || touch.active && session.screen == Screen::Playing;
    let want = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **root != want {
        **root = want;
    }
    if !shown {
        return;
    }
    let layout = settings.touch;
    let want = if editing {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if **panel != want {
        **panel = want;
    }
    if editing {
        for (caption, mut text) in &mut captions {
            let value = match caption {
                EditText::Name => {
                    let button = TouchButton::ALL.get(touch.picked);
                    crate::lang::tr(button.map_or("STICK", |b| b.name()))
                }
                EditText::Size => format!("{}%", layout.percent(touch.picked)),
            };
            if text.0 != value {
                text.0 = value;
            }
        }
    }
    for (label, mut text, mut font) in &mut labels {
        let value = crate::lang::tr(label.0.label());
        if text.0 != value {
            text.0 = value;
        }
        // Captions grow with their button instead of the text size.
        let part = layout.percent(label.0 as usize) / 100.;
        let want = FontSize::Px((label.0.caption() * part).max(9.));
        if font.font_size != want {
            font.font_size = want;
        }
    }
    let size = Vec2::new(window.width(), window.height()) / ui_scale.0.max(0.01);
    for (button, mut node, mut fill, mut edge) in &mut buttons {
        let i = *button as usize;
        let (c, r) = layout.centre(i, size);
        node.left = px(c.x - r);
        node.top = px(c.y - r);
        node.width = px(r * 2.);
        node.height = px(r * 2.);
        let covered = || {
            (0..STICK_SPOT).filter(|&o| o != i).any(|o| {
                let (at, other) = layout.centre(o, size);
                at.distance(c) < r + other - 1.
            })
        };
        let want = if editing && covered() {
            crate::theme::GOLD
        } else if editing && touch.picked == i {
            crate::theme::BRAND_TEXT
        } else {
            Color::srgba(1., 1., 1., 0.35)
        };
        if edge.top != want {
            *edge = BorderColor::all(want);
        }
        let held = touch.held.values().any(|b| b == button)
            || (*button == TouchButton::Aim && touch.aiming)
            || (editing && touch.picked == i);
        fill.0 = if held {
            crate::theme::BRAND.with_alpha(0.6)
        } else {
            Color::srgba(0.031, 0.035, 0.051, 0.45)
        };
    }
    // Without a thumb on it the stick rests, fainter, where one fits.
    let (rest, r) = layout.centre(STICK_SPOT, size);
    let reach = reach(r, ui_scale.0.max(0.01));
    let held = touch.stick.is_some() || editing && touch.picked == STICK_SPOT;
    let origin = touch.stick.map_or(rest, |(_, origin)| origin);
    let knob_at = if touch.stick.is_some() {
        origin + (touch.stick_now - origin).clamp_length_max(reach)
    } else {
        origin
    };
    let (base, base_fill) = &mut *base;
    base.left = px(origin.x - reach);
    base.top = px(origin.y - reach);
    base.width = px(reach * 2.);
    base.height = px(reach * 2.);
    base_fill.0 = PANEL.with_alpha(if held { 0.3 } else { 0.15 });
    let r = reach * 0.4;
    let (knob, knob_fill) = &mut *knob;
    knob.left = px(knob_at.x - r);
    knob.top = px(knob_at.y - r);
    knob.width = px(r * 2.);
    knob.height = px(r * 2.);
    knob_fill.0 = crate::theme::BRAND.with_alpha(if held { 0.7 } else { 0.25 });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrolling_does_not_tap_and_ends_with_the_finger() {
        let mut touch = Touch::default();
        // A finger that wobbles a little still taps.
        touch.menu_drag(Vec2::new(3., 5.), true);
        assert!(!touch.dragged() && touch.scroll == 0.);
        // Up and down scrolls, and going back does not make it a tap.
        touch.menu_drag(Vec2::new(0., -40.), true);
        assert!(touch.scrolling() && touch.scroll == -40.);
        touch.menu_drag(Vec2::new(30., 35.), true);
        assert!(touch.scrolling() && touch.scroll == 35.);
        // The lift itself is no tap; after it a mouse clicks as always.
        touch.menu_drag(Vec2::ZERO, false);
        assert!(touch.dragged());
        touch.menu_drag(Vec2::ZERO, false);
        assert!(!touch.dragged());
        // Sideways is a slider, also when it drifts later on.
        touch.menu_drag(Vec2::new(30., 5.), true);
        touch.menu_drag(Vec2::new(0., 60.), true);
        assert!(touch.dragged() && !touch.scrolling() && touch.scroll == 0.);
    }
    #[test]
    fn the_stick_follows_the_thumb() {
        let o = Vec2::new(200., 500.);
        // A resting thumb does not creep; a small push walks slowly.
        assert_eq!(push(o, o + Vec2::X * 5., 64.).1, Vec2::ZERO);
        let slow = push(o, o + Vec2::X * 25., 64.);
        assert!(slow.1.x > 0.1 && slow.1.x < 0.6 && !slow.2);
        // Full walking speed comes before sprinting.
        let walk = push(o, o + Vec2::X * 55., 64.);
        assert!(walk.1.x > 0.99 && !walk.2);
        // Far past the edge the centre comes along, so a short pull back
        // the other way already turns around.
        let far = push(o, o + Vec2::X * 300., 64.);
        assert!(far.2 && far.0.x > o.x + 200.);
        let back = push(far.0, o + Vec2::X * 200., 64.);
        assert!(back.1.x < 0.);
        // Fine aim when slow, a quick turn when fast.
        assert!(swipe(50.) < 0.7 && swipe(3000.) > 1.4);
        // On a phone the reach stays a thumb's size.
        assert!(reach(STICK, 0.55) * 0.55 >= STICK_MIN - 0.01);
    }
    #[test]
    fn buttons_do_not_overlap() {
        // A big screen, and a phone on its side.
        for size in [Vec2::new(1600., 900.), Vec2::new(1534., 709.)] {
            for layout in [Layout::default(), Layout::default().mirrored()] {
                for a in 0..STICK_SPOT {
                    for b in 0..a {
                        let ((ca, ra), (cb, rb)) = (layout.centre(a, size), layout.centre(b, size));
                        assert!(ca.distance(cb) > ra + rb, "{a} overlaps {b}");
                    }
                }
            }
        }
        for (i, b) in TouchButton::ALL.iter().enumerate() {
            assert_eq!(*b as usize, i);
        }
    }
    #[test]
    fn buttons_go_where_they_are_dragged() {
        let (big, small) = (Vec2::new(1600., 900.), Vec2::new(1000., 700.));
        let mut layout = Layout::default();
        let fire = TouchButton::Fire as usize;
        // Dropped at the bottom left, it stays there on another screen.
        layout.put(fire, Vec2::new(200., 800.), big);
        assert_eq!(layout.centre(fire, big).0, Vec2::new(200., 800.));
        assert_eq!(layout.centre(fire, small).0, Vec2::new(200., 600.));
        // Never off the screen, whatever its size.
        layout.put(fire, Vec2::new(-500., 5000.), big);
        layout.resize(fire, 1000.);
        assert_eq!(layout.percent(fire), 200.);
        let (at, r) = layout.centre(fire, small);
        assert!(at.x >= r && at.y <= small.y - r);
        assert_eq!(layout.hit(at, small, SPOTS), Some(fire));
        // Saved and read back; nonsense is left out.
        assert_eq!(Layout::load(&layout.save()), layout);
        assert_eq!(Layout::load("NaN:1:2,x,,3:4,1:2:3:4"), Layout::default());
        assert_eq!(Layout::load("100:100:1e9").percent(fire), 200.);
    }
    #[test]
    fn walking_is_on_the_side_of_the_stick() {
        let size = Vec2::new(1600., 900.);
        let layout = Layout::default();
        assert!(layout.walks(100., size) && !layout.walks(1500., size));
        let left = layout.mirrored();
        assert!(!left.walks(100., size) && left.walks(1500., size));
        assert_eq!(left.mirrored(), layout);
    }
}
