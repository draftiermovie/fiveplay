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
    /// Centre (interface px from the right and bottom edges; Pause from
    /// the left and top) and radius.
    fn place(self) -> (Vec2, f32) {
        match self {
            TouchButton::Fire => (Vec2::new(130., 270.), 60.),
            TouchButton::Aim => (Vec2::new(262., 210.), 40.),
            TouchButton::Reload => (Vec2::new(262., 320.), 34.),
            TouchButton::Jump => (Vec2::new(90., 410.), 40.),
            TouchButton::Crouch => (Vec2::new(195., 410.), 36.),
            TouchButton::Weapon => (Vec2::new(360., 280.), 32.),
            TouchButton::Frag => (Vec2::new(360., 365.), 30.),
            TouchButton::Smoke => (Vec2::new(360., 440.), 30.),
            TouchButton::Flash => (Vec2::new(360., 515.), 30.),
            TouchButton::Melee => (Vec2::new(290., 440.), 32.),
            TouchButton::Hook => (Vec2::new(290., 515.), 32.),
            TouchButton::Pause => (Vec2::new(60., 240.), 28.),
        }
    }
    /// Centre in interface px from the top left, for a screen of `size`.
    fn centre(self, size: Vec2) -> (Vec2, f32) {
        let (p, r) = self.place();
        if self == TouchButton::Pause {
            (p, r)
        } else {
            (Vec2::new(size.x - p.x, size.y - p.y), r)
        }
    }
}

/// How far the stick reaches (interface px), but never less than a thumb
/// needs on a phone, where the interface is small (window px).
const STICK: f32 = 64.;
const STICK_MIN: f32 = 50.;
/// Movement below this part of the reach is a resting thumb; from `FULL` on
/// it is full walking speed, and from `SPRINT` on sprinting.
const DEAD: f32 = 0.12;
const FULL: f32 = 0.8;
const SPRINT: f32 = 0.95;
/// Where the stick rests (interface px from the left and bottom edges).
const REST: Vec2 = Vec2::new(230., 300.);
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

/// The stick's reach in interface px.
fn reach(scale: f32) -> f32 {
    STICK.max(STICK_MIN / scale)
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
                let (_, r) = button.place();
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
                        crate::theme::mono(if r > 50. { 16. } else { 12. }, 800),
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
        });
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
    let hit = |at: Vec2| {
        // The nearest one, with room around it for a thumb.
        TouchButton::ALL
            .into_iter()
            .map(|b| {
                let (c, r) = b.centre(size);
                (b, at.distance(c) / r)
            })
            .filter(|(_, d)| *d <= 1.3)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(b, _)| b)
    };
    // New fingers: a button, the stick (left side) or looking.
    for (id, position) in started {
        let at = position / scale;
        if let Some(button) = hit(at) {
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
        } else if at.x < size.x * 0.42 && touch.stick.is_none() {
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
        let (centre, v, sprint) = push(origin, now, reach(scale));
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
    session: Res<Session>,
    ui_scale: Res<UiScale>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut root: Single<&mut Visibility, (With<TouchRoot>, Without<StickBase>, Without<StickKnob>)>,
    mut buttons: Query<
        (&TouchButton, &mut Node, &mut BackgroundColor),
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
    mut labels: Query<(&TouchLabel, &mut Text)>,
) {
    let shown = touch.active && session.screen == Screen::Playing;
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
    for (label, mut text) in &mut labels {
        let value = crate::lang::tr(label.0.label());
        if text.0 != value {
            text.0 = value;
        }
    }
    let size = Vec2::new(window.width(), window.height()) / ui_scale.0.max(0.01);
    for (button, mut node, mut fill) in &mut buttons {
        let (c, r) = button.centre(size);
        node.left = px(c.x - r);
        node.top = px(c.y - r);
        let held = touch.held.values().any(|b| b == button)
            || (*button == TouchButton::Aim && touch.aiming);
        fill.0 = if held {
            crate::theme::BRAND.with_alpha(0.6)
        } else {
            Color::srgba(0.031, 0.035, 0.051, 0.45)
        };
    }
    // Without a thumb on it the stick rests, fainter, where one fits.
    let reach = reach(ui_scale.0.max(0.01));
    let held = touch.stick.is_some();
    let origin = touch
        .stick
        .map_or(Vec2::new(REST.x, size.y - REST.y), |(_, origin)| origin);
    let knob_at = if held {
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
        assert!(reach(0.55) * 0.55 >= STICK_MIN - 0.01);
    }
    #[test]
    fn buttons_do_not_overlap() {
        let size = Vec2::new(1600., 900.);
        for a in TouchButton::ALL {
            for b in TouchButton::ALL {
                if a == b {
                    continue;
                }
                let ((ca, ra), (cb, rb)) = (a.centre(size), b.centre(size));
                assert!(ca.distance(cb) > ra + rb, "{a:?} overlaps {b:?}");
            }
        }
    }
}
