//! The practice range: a firing line with targets at known distances, one of
//! them moving, a wall to spray at, endless ammunition and no clock. A panel
//! draws the gun's recoil pattern with your last spray over it, so the
//! pattern can be learned: pull against it until your shots stay together.
use crate::{
    combat::Bot,
    game::*,
    player::Player,
    score::{self, OFFLINE, Roster},
    theme,
    weapons::{Arsenal, recoil_step},
};
use bevy::prelude::*;

/// Distance from the firing line (z = `LINE`) and x of each target.
const TARGETS: [(f32, f32); OFFLINE - 1] = [
    (8., -5.),
    (15., 0.),
    (20., 10.),
    (25., -6.),
    (35., 3.),
    (45., -2.),
];
const LINE: f32 = 22.;
/// The target that walks, how far to each side, and how fast.
const MOVING: usize = 2;
const SWAY: f32 = 5.;
const PACE: f32 = 3.;
/// Seconds a target stays down, and unhurt before it is whole again.
const DOWN: f32 = 1.2;
const MEND: f32 = 2.;
/// Rounds of a spray the panel draws, and its size (px).
const DRAWN: usize = 40;
const BOX: f32 = 240.;

#[derive(Resource, Default)]
pub struct Range {
    /// The map and mode picked on the main menu, put back afterwards.
    pub before: Option<(Map, Mode)>,
    pub fired: u32,
    pub hits: u32,
    pub heads: u32,
    /// The tutorial, while it is on (see `tutorial`).
    pub lesson: Option<crate::tutorial::Lesson>,
    /// The view when the current spray began, and where each of its shots
    /// went from there (radians right and up), hit or not.
    origin: Vec2,
    spray: Vec<(Vec2, bool)>,
}
impl Range {
    /// Counts the `shot`th round of a spray, fired along `yaw` and `pitch`.
    pub fn shot(&mut self, shot: usize, yaw: f32, pitch: f32, hit: bool, head: bool) {
        self.fired += 1;
        self.hits += hit as u32;
        self.heads += head as u32;
        let view = Vec2::new(-yaw, pitch);
        if shot == 0 || self.spray.is_empty() {
            self.origin = view;
            self.spray.clear();
        }
        self.spray.push((view - self.origin, hit));
    }
    pub fn accuracy(&self) -> u32 {
        self.hits * 100 / self.fired.max(1)
    }
}

/// Where the first `n` rounds of gun `i` go if nobody pulls against them.
fn pattern(arsenal: &Arsenal, i: usize, n: usize) -> Vec<Vec2> {
    let recoil = arsenal.gun(i).recoil;
    let mut at = Vec2::ZERO;
    (0..n)
        .map(|shot| {
            let here = at;
            let (up, right) = recoil_step(i, shot);
            at += Vec2::new(right, up) * recoil;
            here
        })
        .collect()
}

/// Runs the range: targets, ammunition, and tidying up after leaving.
pub fn update(
    time: Res<Time>,
    mut session: ResMut<Session>,
    vote: Res<crate::vote::Vote>,
    mut range: ResMut<Range>,
    mut arsenal: ResMut<Arsenal>,
    mut state: ResMut<crate::ui::UiState>,
    mut player: Single<&mut Player>,
    mut bots: Query<(&mut Bot, &mut Transform, &mut Visibility)>,
    mut running: Local<bool>,
) {
    if session.mode != Mode::Range {
        return;
    }
    if session.screen == Screen::Menu {
        // Back on the menu (not just on the way in): restore its choices.
        if vote.phase == crate::vote::Phase::Idle {
            let (map, mode) = range.before.take().unwrap_or_default();
            session.map = map;
            session.mode = mode;
            *range = Range::default();
            score::set_roster(None);
            *running = false;
            state.0 = Screen::Loading;
        }
        return;
    }
    if session.screen != Screen::Playing {
        return;
    }
    if !*running {
        *running = true;
        let mut names = std::array::from_fn(score::name);
        for (i, (distance, _)) in TARGETS.iter().enumerate() {
            names[i + 1] = format!("{distance:.0} M");
        }
        score::set_roster(Some(Roster {
            names,
            teams: std::array::from_fn(score::team),
            tags: default(),
        }));
    }
    arsenal.refill();
    player.grenades = fiveplay_net::grenade::CARRY;
    player.health = 100.;
    let dt = time.delta_secs();
    for (mut bot, mut tr, mut visibility) in &mut bots {
        let i = bot.index;
        if i >= TARGETS.len() {
            continue;
        }
        if bot.health <= 0. {
            // `hurt` sets the respawn time of a match; targets are quicker.
            bot.respawn = bot.respawn.min(DOWN) - dt;
            if bot.respawn > 0. {
                bot.fallen -= dt;
                if bot.fallen <= 0. {
                    visibility.set_if_neq(Visibility::Hidden);
                }
                continue;
            }
            bot.revive();
        }
        bot.hurt_time += dt;
        if bot.hurt_time > MEND {
            bot.health = 100.;
        }
        visibility.set_if_neq(Visibility::Inherited);
        let (distance, x) = TARGETS[i];
        let mut at = Vec3::new(x, 0., LINE - distance);
        bot.velocity = Vec3::ZERO;
        if i == MOVING {
            // Back and forth at a steady walk.
            let t = session.elapsed * PACE / (4. * SWAY);
            let wave = (t.fract() * 4. - 2.).abs() - 1.;
            at.x += wave * SWAY;
            let way = if t.fract() < 0.5 { -1. } else { 1. };
            bot.velocity = Vec3::X * way * PACE;
        }
        tr.translation = at;
        // Facing the firing line.
        bot.yaw = std::f32::consts::PI;
        bot.aim_pitch = 0.;
        tr.rotation = Quat::from_rotation_y(bot.yaw);
    }
}

/// The panel at the right of the screen.
#[derive(Component)]
pub struct Panel;
/// A dot of the panel: (yours rather than the pattern's, round).
#[derive(Component)]
pub struct Dot(bool, usize);
#[derive(Component)]
pub struct PanelText(u8);

pub fn setup(mut commands: Commands) {
    let line = |p: &mut ChildSpawnerCommands, tag, size, color| {
        p.spawn((
            PanelText(tag),
            Text::new(""),
            theme::mono(size, 700),
            TextColor(color),
        ));
    };
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                right: px(28),
                top: percent(28),
                width: px(BOX + 34.),
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(1)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
            BackgroundColor(theme::SURFACE.with_alpha(0.92)),
            BorderColor::all(theme::BORDER),
            Visibility::Hidden,
        ))
        .with_children(|p| {
            line(p, 0, 13., theme::TEXT);
            p.spawn((
                Node {
                    width: px(BOX),
                    height: px(BOX),
                    border: UiRect::all(px(1)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(theme::BG),
                BorderColor::all(theme::BORDER),
            ))
            .with_children(|area| {
                for yours in [false, true] {
                    for i in 0..DRAWN {
                        let size = if yours { 7. } else { 5. };
                        area.spawn((
                            Dot(yours, i),
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(size),
                                height: px(size),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(theme::HUD_DIM),
                            Visibility::Hidden,
                        ));
                    }
                }
            });
            line(p, 1, 12., theme::TEXT_MUTED);
            line(p, 2, 12., theme::BRAND_TEXT);
            line(p, 3, 12., theme::TEXT);
        });
}

pub fn panel(
    session: Res<Session>,
    range: Res<Range>,
    arsenal: Res<Arsenal>,
    mut panel: Single<&mut Visibility, (With<Panel>, Without<Dot>)>,
    mut dots: Query<(&Dot, &mut Node, &mut Visibility, &mut BackgroundColor)>,
    mut texts: Query<(&PanelText, &mut Text)>,
) {
    let shown = session.mode == Mode::Range
        && session.screen == Screen::Playing
        && range.lesson.as_ref().is_none_or(|l| l.shooting());
    panel.set_if_neq(if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !shown {
        return;
    }
    let gun = arsenal.selected;
    let rounds = (arsenal.gun(gun).magazine as usize).min(DRAWN);
    let guide = pattern(&arsenal, gun, rounds);
    // One scale for the whole pattern, with room below for pulling too far.
    let (mut low, mut high) = (Vec2::ZERO, Vec2::ZERO);
    for p in &guide {
        low = low.min(*p);
        high = high.max(*p);
    }
    let span = (high - low).max_element().max(0.04) * 1.35;
    let scale = (BOX - 24.) / span;
    let middle = (low.x + high.x) * 0.5;
    let place = |p: Vec2, size: f32| {
        (
            px(BOX * 0.5 + (p.x - middle) * scale - size * 0.5),
            px(BOX * 0.18 + p.y * scale - size * 0.5),
        )
    };
    for (dot, mut node, mut visibility, mut color) in &mut dots {
        let point = if dot.0 {
            range.spray.get(dot.1).copied()
        } else {
            guide.get(dot.1).map(|&p| (p, false))
        };
        let Some((at, hit)) = point else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let (left, bottom) = place(at, if dot.0 { 7. } else { 5. });
        node.left = left;
        node.bottom = bottom;
        color.set_if_neq(BackgroundColor(match (dot.0, hit) {
            (false, _) => theme::HUD_DIM,
            (true, false) => theme::BRAND_TEXT,
            (true, true) => theme::GOLD,
        }));
    }
    for (tag, mut text) in &mut texts {
        let value = match tag.0 {
            0 => format!("RECOIL  /  {}", crate::ui::weapon_short(gun)),
            1 => "GREY: THE PATTERN".into(),
            2 => "PURPLE: YOUR SHOTS  /  GOLD: HITS".into(),
            _ => "Pull against it: keep your shots together.".into(),
        };
        let value = crate::lang::tr(&value);
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// The three parts of the line under the match bar.
pub fn status(range: &Range, part: u8) -> String {
    match part {
        0 => format!("SHOTS {}", range.fired),
        1 => format!("HITS {}", range.hits),
        _ => format!("{}%", range.accuracy()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_unpulled_spray_lands_on_the_pattern() {
        let arsenal = Arsenal::default();
        let mut range = Range::default();
        let guide = pattern(&arsenal, 0, 20);
        // As `weapons::update` kicks the view: up is pitch, right is -yaw.
        let (mut yaw, mut pitch) = (0.7, -0.1);
        for shot in 0..20 {
            range.shot(shot, yaw, pitch, shot % 2 == 0, false);
            let (up, right) = recoil_step(0, shot);
            pitch += up * arsenal.gun(0).recoil;
            yaw -= right * arsenal.gun(0).recoil;
        }
        for (mine, theirs) in range.spray.iter().zip(&guide) {
            assert!(mine.0.distance(*theirs) < 1e-4);
        }
        assert_eq!((range.fired, range.hits, range.accuracy()), (20, 10, 50));
        // The next spray starts the drawing over, not the count.
        range.shot(0, 0., 0., false, false);
        assert_eq!((range.spray.len(), range.fired), (1, 21));
    }
    #[test]
    fn every_target_can_be_seen_from_the_firing_line() {
        let boxes = fiveplay_net::arena::spawn_cover(fiveplay_net::MAP_RANGE);
        for (distance, x) in TARGETS {
            for sway in [-SWAY, 0., SWAY] {
                let x = if distance == TARGETS[MOVING].0 {
                    x + sway
                } else {
                    x
                };
                let to = [x, 1.3, LINE - distance];
                assert!(
                    !boxes
                        .iter()
                        .any(|&(c, s)| fiveplay_net::arena::blocks_sight(
                            [0., 1.5, LINE],
                            to,
                            c,
                            s
                        )),
                    "{distance} m is hidden"
                );
            }
        }
    }
}
