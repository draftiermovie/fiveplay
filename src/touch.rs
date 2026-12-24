//! Touch controls (tablets, touch Chromebooks, the browser version on a
//! phone): a stick wherever the left thumb lands, drag on the right to look,
//! and round buttons for fire, aim, jump, crouch, reload, weapon, grenades
//! and pause. They show up after the first touch in a match and hide again
//! when a key is pressed.
//!
//! Touch acts like a controller: it adds to `gamepad::Pad`, which movement,
//! weapons and menus already read (looking turns the view directly).
use crate::{game::*, gamepad::Pad, player::Player};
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

/// How far the stick reaches (interface px) and how fast dragging looks.
const STICK: f32 = 64.;
const LOOK: f32 = 0.0055;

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
    /// Where each finger on the screen is (window pixels).
    fingers: HashMap<u64, Vec2>,
}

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
                Visibility::Hidden,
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
                Visibility::Hidden,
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
    mut player: Single<&mut Player>,
) {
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
    if !started.is_empty() {
        touch.active = true;
    }
    if keys.get_just_pressed().next().is_some() {
        touch.active = false;
    }
    let playing = session.screen == Screen::Playing;
    if !touch.active || !playing {
        touch.stick = None;
        touch.look.clear();
        touch.held.clear();
        return;
    }
    let scale = ui_scale.0.max(0.01);
    let size = Vec2::new(window.width(), window.height()) / scale;
    let hit = |at: Vec2| {
        TouchButton::ALL.into_iter().find(|b| {
            let (c, r) = b.centre(size);
            at.distance(c) <= r * 1.15
        })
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
                TouchButton::Aim => {}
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
    // Held buttons.
    for button in touch.held.values() {
        match button {
            TouchButton::Fire => pad.fire = true,
            TouchButton::Aim => pad.aim = true,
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
        let offset = (now - origin) / STICK;
        let v = offset.clamp_length_max(1.);
        pad.moving = Vec2::new(v.x, -v.y);
        if offset.length() > 0.95 && !pad.aim {
            pad.sprint = true;
        }
    }
    // Dragging looks around (slower while aiming).
    let aim = if pad.aim { 0.5 } else { 1. };
    let invert = if settings.pad_invert { -1. } else { 1. };
    for id in &touch.look {
        if let Some(delta) = moved.get(id) {
            let d = *delta / scale;
            player.yaw -= d.x * LOOK * settings.pad_sensitivity * aim;
            player.pitch = (player.pitch - d.y * LOOK * settings.pad_sensitivity * aim * invert)
                .clamp(-1.5, 1.5);
        }
    }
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
        (&mut Node, &mut Visibility),
        (With<StickBase>, Without<TouchButton>, Without<StickKnob>),
    >,
    mut knob: Single<
        (&mut Node, &mut Visibility),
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
        let held = touch.held.values().any(|b| b == button);
        fill.0 = if held {
            crate::theme::BRAND.with_alpha(0.6)
        } else {
            Color::srgba(0.031, 0.035, 0.051, 0.45)
        };
    }
    let stick = touch.stick.map(|(_, origin)| origin);
    let vis = if stick.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if *base.1 != vis {
        *base.1 = vis;
        *knob.1 = vis;
    }
    if let Some(origin) = stick {
        base.0.left = px(origin.x - STICK);
        base.0.top = px(origin.y - STICK);
        let knob_at = origin + (touch.stick_now - origin).clamp_length_max(STICK);
        knob.0.left = px(knob_at.x - 26.);
        knob.0.top = px(knob_at.y - 26.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
