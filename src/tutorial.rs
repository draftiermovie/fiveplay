//! The tutorial: a course on the practice range that teaches moving, wall
//! running, the grappling hook and shooting, one step at a time. A step is
//! done as soon as the player has done it; `Range::lesson` says which one is
//! next. The panel names the keys, controller or touch buttons in use.
use crate::{
    controls::Bind,
    game::*,
    gamepad::Pad,
    lang::tr,
    player::{FEET_OFFSET, Player},
    practice::Range,
    save::Career,
    theme,
    touch::Touch,
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Walk,
    Sprint,
    Jump,
    Climb,
    Slide,
    WallRun,
    WallJump,
    Hook,
    Shoot,
    Headshot,
    Reload,
    Grenade,
}
use Step::*;
const STEPS: [Step; 12] = [
    Walk, Sprint, Jump, Climb, Slide, WallRun, WallJump, Hook, Shoot, Headshot, Reload, Grenade,
];
/// Hits it takes to finish `Shoot`.
const HITS: u32 = 5;
/// Seconds of running (on the floor, and on a wall) that count.
const RUN: f32 = 1.;
const ON_WALL: f32 = 0.5;
/// How far the hook has to bring the player (m).
const PULLED: f32 = 4.;

impl Step {
    fn title(self) -> &'static str {
        match self {
            Walk => "WALK",
            Sprint => "SPRINT",
            Jump => "JUMP",
            Climb => "CLIMB",
            Slide => "SLIDE",
            WallRun => "WALL RUN",
            WallJump => "WALL JUMP",
            Hook => "GRAPPLING HOOK",
            Shoot => "SHOOT",
            Headshot => "HEADSHOT",
            Reload => "RELOAD",
            Grenade => "GRENADE",
        }
    }
    fn tip(self) -> &'static str {
        match self {
            Walk => "Look around and walk into the light.",
            Sprint => "Run for a moment. Aiming or shooting stops the sprint.",
            Jump => "Jump over whatever is in your way.",
            Climb => "Jump at the block in the light and hold jump to pull yourself up.",
            Slide => "Crouch while you sprint: you slide, low and fast.",
            WallRun => "Sprint along the wall in the light and jump: you run on along it.",
            WallJump => "Jump again while you run on the wall, to fly off it.",
            Hook => "Look at a wall far away and throw the hook. It pulls you there.",
            Shoot => "Shoot the targets past the yellow line.",
            Headshot => "Aim down the sights and hit a target in the head.",
            Reload => "Reload before a fight, not in the middle of it.",
            Grenade => "Throw a frag grenade. It bounces, and explodes after two seconds.",
        }
    }
    /// Where the light stands (its foot), if the step has a place.
    fn light(self) -> Option<Vec3> {
        match self {
            Walk => Some(Vec3::new(7., 0., 13.)),
            Climb => Some(Vec3::new(24., 1.6, 4.)),
            WallRun | WallJump => Some(Vec3::new(28.7, 0., 0.)),
            _ => None,
        }
    }
}

/// What the player is doing this frame.
#[derive(Default, Clone, Copy)]
struct Doing {
    feet: Vec3,
    velocity: Vec3,
    grounded: bool,
    sliding: bool,
    wall: bool,
    hooked: bool,
    reloading: bool,
    threw: bool,
    hits: u32,
    heads: u32,
}
#[derive(Default, Clone, Debug)]
pub struct Lesson {
    /// Index into `STEPS`; past the end the course is finished.
    at: usize,
    /// Seconds or metres of the step done, and counts when it began.
    done: f32,
    hits: u32,
    heads: u32,
    /// On a wall last frame.
    wall: bool,
    feet: Vec3,
    /// Seconds the panel still shows the last step was right.
    cheer: f32,
}
impl Lesson {
    fn step(&self) -> Option<Step> {
        STEPS.get(self.at).copied()
    }
    pub fn finished(&self) -> bool {
        self.at >= STEPS.len()
    }
    /// The recoil panel is for the steps with a gun.
    pub fn shooting(&self) -> bool {
        self.step().is_none_or(|s| matches!(s, Shoot | Headshot))
    }
    /// On to the next step; `Range` counts on.
    pub fn next(&mut self, hits: u32, heads: u32) {
        self.at = (self.at + 1).min(STEPS.len());
        (self.done, self.hits, self.heads) = (0., hits, heads);
    }
    /// Follows the player; true when a step has just been completed.
    fn follow(&mut self, now: Doing, dt: f32) -> bool {
        self.cheer = (self.cheer - dt).max(0.);
        let Some(step) = self.step() else {
            return false;
        };
        let speed = now.velocity.xz().length();
        let moved = now.feet.distance(self.feet);
        let jumped_off = self.wall && !now.wall && !now.grounded && now.velocity.y > 3.;
        (self.wall, self.feet) = (now.wall, now.feet);
        let complete = match step {
            Walk => now.feet.xz().distance(Vec2::new(7., 13.)) < 1.6,
            Sprint => {
                self.done += if speed > 7. && now.grounded { dt } else { 0. };
                self.done > RUN
            }
            Jump => !now.grounded && now.velocity.y > 2.,
            // The 1.6 m block, or a higher one.
            Climb => now.grounded && now.feet.y > 1.4,
            Slide => {
                self.done += if now.sliding { dt } else { 0. };
                self.done > 0.25
            }
            WallRun => {
                self.done += if now.wall { dt } else { 0. };
                self.done > ON_WALL
            }
            WallJump => jumped_off,
            Hook => {
                self.done += if now.hooked { moved } else { 0. };
                self.done > PULLED
            }
            Shoot => now.hits >= self.hits + HITS,
            Headshot => now.heads > self.heads,
            Reload => now.reloading,
            Grenade => now.threw,
        };
        if complete {
            self.next(now.hits, now.heads);
            self.cheer = 0.8;
        }
        complete
    }
    /// How far a step with something to count is.
    fn count(&self, hits: u32) -> Option<(u32, u32)> {
        (self.step() == Some(Shoot)).then(|| ((hits - self.hits).min(HITS), HITS))
    }
}

/// The buttons for `step` on whatever the player uses now.
fn keys(step: Step, settings: &Settings, pad: &Pad, touch: &Touch) -> String {
    let b = |bind| settings.bindings.name(bind);
    let list: Vec<&str> = if touch.active {
        match step {
            Walk => vec!["LEFT SIDE: WALK", "RIGHT SIDE: LOOK"],
            Sprint => vec!["PUSH THE STICK ALL THE WAY"],
            Slide => vec!["PUSH THE STICK ALL THE WAY", "SLIDE"],
            Jump | Climb | WallJump => vec!["JUMP"],
            WallRun => vec!["PUSH THE STICK ALL THE WAY", "JUMP"],
            Hook => vec!["HOOK"],
            Shoot => vec!["FIRE"],
            Headshot => vec!["AIM", "FIRE"],
            Reload => vec!["R"],
            Grenade => vec!["FRAG"],
        }
    } else if pad.active {
        use GamepadButton as G;
        let l = |button| pad.label(button);
        match step {
            Walk => vec!["LEFT STICK", "RIGHT STICK"],
            Sprint => vec!["LEFT STICK", l(G::LeftThumb)],
            Slide => vec![l(G::LeftThumb), l(G::East)],
            Jump | Climb | WallJump => vec![l(G::South)],
            WallRun => vec![l(G::LeftThumb), l(G::South)],
            Hook => vec!["D-PAD RIGHT"],
            Shoot => vec![l(G::RightTrigger2)],
            Headshot => vec![l(G::LeftTrigger2), l(G::RightTrigger2)],
            Reload => vec![l(G::West)],
            Grenade => vec!["D-PAD UP"],
        }
    } else {
        match step {
            Walk => vec![
                b(Bind::Forward),
                b(Bind::Left),
                b(Bind::Back),
                b(Bind::Right),
                "MOUSE",
            ],
            Sprint => vec![b(Bind::Forward), b(Bind::Sprint)],
            Slide => vec![b(Bind::Sprint), b(Bind::Crouch)],
            Jump | Climb | WallJump => vec![b(Bind::Jump)],
            WallRun => vec![b(Bind::Sprint), b(Bind::Jump)],
            Hook => vec![b(Bind::Hook)],
            Shoot => vec!["LEFT MOUSE BUTTON"],
            Headshot => vec!["RIGHT MOUSE BUTTON", "LEFT MOUSE BUTTON"],
            Reload => vec![b(Bind::Reload)],
            Grenade => vec![b(Bind::Grenade)],
        }
    };
    let list: Vec<String> = list.into_iter().map(tr).collect();
    list.join("  +  ")
}

#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct Line(u8);
/// The light that shows where to go.
#[derive(Component)]
pub struct Light;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Light,
        Mesh3d(meshes.add(Cylinder::new(0.8, 7.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: theme::BRAND.with_alpha(0.35),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
    ));
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: px(132),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
            bevy::picking::Pickable::IGNORE,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(620),
                    padding: UiRect::axes(px(24), px(16)),
                    border: UiRect::all(px(2)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(6),
                    ..default()
                },
                BackgroundColor(theme::BG.with_alpha(0.88)),
                BorderColor::all(theme::BRAND),
                bevy::picking::Pickable::IGNORE,
            ))
            .with_children(|p| {
                for (tag, size, colour) in [
                    (0, 12., theme::TEXT_MUTED),
                    (1, 26., theme::TEXT),
                    (2, 15., theme::TEXT),
                    (3, 17., theme::GOLD),
                ] {
                    p.spawn((
                        Line(tag),
                        Text::new(""),
                        theme::mono(size, 700),
                        TextColor(colour),
                        TextLayout::justify(Justify::Center),
                    ));
                }
            });
        });
}

/// Follows the player through the course.
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    (session, settings): (Res<Session>, Res<Settings>),
    mut range: ResMut<Range>,
    mut career: ResMut<Career>,
    (arsenal, grenades): (Res<crate::weapons::Arsenal>, Res<crate::grenades::Grenades>),
    mut player: Single<(&mut Player, &Transform), Without<Light>>,
    mut light: Single<(&mut Transform, &mut Visibility), With<Light>>,
) {
    let (hits, heads) = (range.hits, range.heads);
    let running = session.mode == Mode::Range && session.screen == Screen::Playing;
    let mut at = None;
    if running && let Some(lesson) = &mut range.lesson {
        let (p, tr) = &mut *player;
        let now = Doing {
            feet: tr.translation - Vec3::Y * FEET_OFFSET,
            velocity: p.velocity,
            grounded: p.grounded,
            sliding: p.slide > 0.,
            wall: p.wall.is_some(),
            hooked: p.hook.is_some(),
            reloading: arsenal.reload > 0.,
            threw: grenades.airborne(),
            hits,
            heads,
        };
        if lesson.follow(now, time.delta_secs()) {
            crate::audio::play(&mut commands, &settings, 0.5, |b| b.kill.clone());
        }
        // A throw that did not get far may be tried again soon.
        if lesson.step() == Some(Hook) {
            p.hook_wait = p.hook_wait.min(1.);
        }
        if lesson.finished() && !career.trained {
            career.trained = true;
        }
        at = lesson.step().and_then(Step::light);
    }
    light.1.set_if_neq(if at.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(at) = at {
        light.0.translation = at + Vec3::Y * 3.5;
    }
}

pub fn panel(
    session: Res<Session>,
    settings: Res<Settings>,
    range: Res<Range>,
    (pad, touch): (Res<Pad>, Res<Touch>),
    panel: Single<(&mut Visibility, &Children), With<Panel>>,
    mut boxes: Query<&mut BorderColor>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    let (mut visibility, children) = panel.into_inner();
    let lesson = range
        .lesson
        .as_ref()
        .filter(|_| session.mode == Mode::Range && session.screen == Screen::Playing);
    let Some(lesson) = lesson else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    for child in children.iter() {
        if let Ok(mut border) = boxes.get_mut(child) {
            border.set_if_neq(BorderColor::all(if lesson.cheer > 0. {
                theme::HEALTH
            } else {
                theme::BRAND
            }));
        }
    }
    for (line, mut text) in &mut lines {
        let value = match (line.0, lesson.step()) {
            (0, Some(_)) => tr(&format!("STEP {} / {}", lesson.at + 1, STEPS.len())),
            (1, Some(step)) => tr(step.title()),
            (2, Some(step)) => tr(step.tip()),
            (_, Some(step)) => {
                let keys = keys(step, &settings, &pad, &touch);
                match lesson.count(range.hits) {
                    Some((n, of)) => format!("{keys}   {n} / {of}"),
                    None => keys,
                }
            }
            (0, None) => tr("TUTORIAL"),
            (1, None) => tr("YOU ARE READY"),
            (2, None) => tr("Keep practising here, or pause to leave."),
            (_, None) => String::new(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What finishes each step.
    fn does(step: Step) -> Doing {
        let base = Doing {
            feet: Vec3::new(0., 0., 23.),
            grounded: true,
            ..default()
        };
        match step {
            Walk => Doing {
                feet: Vec3::new(7., 0., 13.),
                ..base
            },
            Sprint => Doing {
                velocity: Vec3::X * 9.,
                ..base
            },
            Jump => Doing {
                velocity: Vec3::Y * 6.,
                grounded: false,
                ..base
            },
            Climb => Doing {
                feet: Vec3::new(24., 1.6, 4.),
                ..base
            },
            Slide => Doing {
                sliding: true,
                ..base
            },
            WallRun | WallJump => Doing {
                wall: true,
                grounded: false,
                ..base
            },
            Hook => Doing {
                hooked: true,
                grounded: false,
                ..base
            },
            Shoot => Doing { hits: 5, ..base },
            Headshot => Doing {
                hits: 6,
                heads: 1,
                ..base
            },
            Reload => Doing {
                reloading: true,
                ..base
            },
            Grenade => Doing {
                threw: true,
                ..base
            },
        }
    }
    #[test]
    fn each_step_waits_for_what_it_teaches() {
        let mut lesson = Lesson::default();
        let idle = Doing {
            feet: Vec3::new(0., 0., 23.),
            grounded: true,
            ..default()
        };
        let mut seen = (0, 0);
        for (i, step) in STEPS.into_iter().enumerate() {
            let idle = Doing {
                hits: seen.0,
                heads: seen.1,
                ..idle
            };
            for _ in 0..100 {
                assert!(!lesson.follow(idle, 0.05), "{step:?} finished by itself");
            }
            assert_eq!(lesson.step(), Some(step));
            let mut now = does(step);
            now.hits = now.hits.max(seen.0);
            now.heads = now.heads.max(seen.1);
            for _ in 0..40 {
                if step == Hook {
                    now.feet.z -= 1.;
                }
                if lesson.follow(now, 0.05) {
                    break;
                }
            }
            if step == WallJump {
                let off = Doing {
                    velocity: Vec3::new(-6., 6., 0.),
                    grounded: false,
                    ..idle
                };
                assert!(lesson.follow(off, 0.05));
            }
            assert_eq!(lesson.at, i + 1, "{step:?} was done");
            seen = (now.hits, now.heads);
        }
        assert!(lesson.finished() && lesson.shooting());
        lesson.next(0, 0);
        assert!(lesson.finished());
    }
    #[test]
    fn every_way_to_play_has_its_buttons() {
        let settings = Settings::default();
        for step in STEPS {
            for (touch, stick) in [(false, false), (true, false), (false, true)] {
                let mut t = Touch::default();
                t.active = touch;
                let pad = Pad {
                    active: stick,
                    ..default()
                };
                let text = keys(step, &settings, &pad, &t);
                assert!(!text.is_empty() && !text.contains('?'), "{step:?}: {text}");
            }
        }
    }
    #[test]
    fn the_lights_stand_where_one_can_go() {
        let solids = fiveplay_net::arena::spawn_cover(fiveplay_net::MAP_RANGE);
        for at in STEPS.into_iter().filter_map(Step::light) {
            let inside = solids.iter().any(|&(c, s)| {
                (0..3).all(|k| (at[k] + if k == 1 { 0.5 } else { 0. } - c[k]).abs() < s[k] * 0.5)
            });
            assert!(!inside, "{at}");
        }
    }
}
