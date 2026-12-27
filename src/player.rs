use crate::{controls::Bind, game::*, world::ArenaCamera};
use avian3d::prelude::*;
use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};
use fiveplay_net::royale::{DIVE_FALL, GLIDE_FALL, GLIDE_SPEED};
#[derive(Component)]
pub struct Player {
    pub health: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub velocity: Vec3,
    pub slide: f32,
    pub crouched: bool,
    pub grounded: bool,
    pub hurt_time: f32,
    /// Grenades left this life: frag, smoke, flash (see `grenades`).
    pub grenades: [u8; fiveplay_net::grenade::KINDS],
    /// Seconds of killstreak armour left (see `streaks`).
    pub armour: f32,
    /// Battle royale: hanging under the glider on the way down, and the
    /// armour from plates found.
    pub gliding: bool,
    pub plates: f32,
    /// Pulling up onto a ledge.
    pub climb: Option<Climb>,
    /// Running along a wall, and the last wall run on since the ground (its
    /// normal): not the same one twice.
    pub wall: Option<WallRun>,
    pub last_wall: Vec3,
    /// The grappling hook while it pulls, and seconds until the next.
    pub hook: Option<Hook>,
    pub hook_wait: f32,
    /// The crosshair is on something the hook can grab from here.
    pub hook_hold: bool,
    /// Seconds left of flying on with little say in the direction, after a
    /// wall jump or letting go of the hook.
    pub fling: f32,
    /// The view's lean while running on a wall.
    pub tilt: f32,
    /// Holding the riot shield (set by `weapons`).
    pub shield: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallRun {
    /// Out of the wall.
    pub normal: Vec3,
    /// The wall is on the player's right.
    pub right: bool,
    pub age: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hook {
    pub at: Vec3,
    pub age: f32,
}
/// Seconds a wall run lasts, how fast, and how near the wall has to be.
const WALL_TIME: f32 = 1.4;
const WALL_SPEED: f32 = 9.5;
const WALL_REACH: f32 = 0.8;
/// The grappling hook: reach (m), pull (m/s), longest pull and wait (s).
const HOOK_REACH: f32 = 32.;
const HOOK_SPEED: f32 = 20.;
const HOOK_TIME: f32 = 1.8;
pub const HOOK_WAIT: f32 = 6.;
/// No hold for the hook above the outer walls (only the sky is there).
const SKY: f32 = 6.2;

/// A wall beside the player at `centre` looking along `yaw`, tall enough to
/// run on: (its normal, is it on the right).
fn wall_beside(spatial: &SpatialQuery, centre: Vec3, yaw: f32) -> Option<(Vec3, bool)> {
    let filter = SpatialQueryFilter::default();
    let right = Quat::from_rotation_y(yaw) * Vec3::X;
    [(right, true), (-right, false)]
        .into_iter()
        .filter_map(|(side, is_right)| {
            let dir = Dir3::new(side).ok()?;
            let hit =
                |up: f32| spatial.cast_ray(centre + Vec3::Y * up, dir, WALL_REACH, true, &filter);
            // Chest and head height: not a low crate.
            hit(0.6)?;
            let h = hit(-0.2)?;
            (h.normal.y.abs() < 0.2 && h.distance > 0.).then_some((h.distance, h.normal, is_right))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, normal, is_right)| (normal, is_right))
}
/// The way along a wall for someone looking along `ahead`.
fn along_wall(ahead: Vec3, normal: Vec3) -> Vec3 {
    let flat = Vec3::new(ahead.x, 0., ahead.z);
    (flat - normal * flat.dot(normal)).normalize_or_zero()
}
/// Up at first, then sinking: a wall run ends about as high as it began.
fn wall_rise(age: f32) -> f32 {
    2.2 * (1. - 2. * age / WALL_TIME)
}
/// A pull-up onto a ledge: straight up, then over the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    pub from: Vec3,
    pub to: Vec3,
    pub age: f32,
}
/// Seconds a pull-up takes, and how high above the feet a ledge may be.
const CLIMB_TIME: f32 = 0.42;
const CLIMB_MIN: f32 = 0.5;
const CLIMB_MAX: f32 = 2.3;
/// How near the wall has to be (m from the player's centre).
const CLIMB_REACH: f32 = 0.75;
impl Climb {
    /// Where the player is now.
    fn at(&self) -> Vec3 {
        let k = (self.age / CLIMB_TIME).clamp(0., 1.);
        // Up during the first two thirds, forward during the last half.
        let up = (k / 0.66).min(1.);
        let over = ((k - 0.5) / 0.5).max(0.);
        Vec3::new(
            self.from.x.lerp(self.to.x, over),
            self.from.y.lerp(self.to.y, up * (2. - up)),
            self.from.z.lerp(self.to.z, over),
        )
    }
}
/// A ledge the player at `centre` can pull up onto, looking along `yaw`:
/// a wall within reach whose top is between `CLIMB_MIN` and `CLIMB_MAX`
/// above the feet, with room to stand on it. Returns where to stand.
fn find_ledge(spatial: &SpatialQuery, centre: Vec3, yaw: f32, half: f32) -> Option<Vec3> {
    let filter = SpatialQueryFilter::default();
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    let feet = centre.y - FEET_OFFSET;
    // A wall in front, at knee, chest or head height.
    let wall = [0.35, 0.9, 1.5]
        .into_iter()
        .filter_map(|h| {
            let from = Vec3::new(centre.x, feet + h, centre.z);
            spatial.cast_ray(from, Dir3::new(ahead).ok()?, CLIMB_REACH, true, &filter)
        })
        .map(|hit| hit.distance)
        .min_by(f32::total_cmp)?;
    // The top of it, a little past its face.
    let over = centre + ahead * (wall + RADIUS + 0.08);
    let from = Vec3::new(over.x, feet + CLIMB_MAX + 0.3, over.z);
    let hit = spatial.cast_ray(
        from,
        Dir3::NEG_Y,
        CLIMB_MAX + 0.3 - CLIMB_MIN,
        false,
        &filter,
    )?;
    let top = from.y - hit.distance;
    if hit.distance < 0.3 || hit.normal.y < 0.7 || over.x.abs().max(over.z.abs()) > half {
        return None;
    }
    let to = Vec3::new(over.x, top + FEET_OFFSET + COLLISION_SKIN, over.z);
    // Room for the body there, and for the way up.
    let body = Collider::capsule(RADIUS, STANDING_SEGMENT);
    let free = |at: Vec3| {
        spatial
            .shape_intersections(&body, at, Quat::IDENTITY, &filter)
            .is_empty()
    };
    (free(to + Vec3::Y * 0.02) && free(Vec3::new(centre.x, to.y + 0.02, centre.z))).then_some(to)
}
impl Default for Player {
    fn default() -> Self {
        Self {
            health: 100.,
            yaw: 0.,
            pitch: 0.,
            velocity: Vec3::ZERO,
            slide: 0.,
            crouched: false,
            grounded: true,
            hurt_time: 0.,
            grenades: fiveplay_net::grenade::CARRY,
            armour: 0.,
            gliding: false,
            plates: 0.,
            climb: None,
            wall: None,
            last_wall: Vec3::ZERO,
            hook: None,
            hook_wait: 0.,
            hook_hold: false,
            fling: 0.,
            tilt: 0.,
            shield: false,
        }
    }
}
impl Player {
    /// Fresh state for a (re)deploy. Clears an unfinished slide too: a slide
    /// in progress when the player died would otherwise pin the new life's
    /// horizontal speed at zero (and roll the camera) until it ran out.
    pub fn redeploy(&mut self) {
        *self = Self {
            yaw: self.yaw,
            pitch: self.pitch,
            ..default()
        };
    }
}
pub const FEET_OFFSET: f32 = 0.87;
const RADIUS: f32 = 0.32;
const STANDING_SEGMENT: f32 = 1.1;
const CROUCH_SEGMENT: f32 = 0.54;
const CROUCH_DROP: f32 = (STANDING_SEGMENT - CROUCH_SEGMENT) * 0.5;
const COLLISION_SKIN: f32 = 0.02;

impl Player {
    /// Stands still, letting go of everything (the server put the player
    /// back).
    pub fn halt(&mut self) {
        self.velocity = Vec3::ZERO;
        self.climb = None;
        self.wall = None;
        self.hook = None;
        self.slide = 0.;
        self.fling = 0.;
    }
    /// How much of a hit gets through (killstreak armour).
    pub fn hit_factor(&self) -> f32 {
        if self.armour > 0. {
            fiveplay_net::combat::ARMOUR_FACTOR
        } else {
            1.
        }
    }
    /// Is the riot shield between the player at `at` and `from`?
    pub fn shielded(&self, at: Vec3, from: Vec3) -> bool {
        self.shield && fiveplay_net::combat::shield_blocks(self.yaw, [at.x, at.z], [from.x, from.z])
    }
    /// What others see the player do (`fiveplay_net::pose`).
    pub fn pose(&self, reloading: bool) -> u8 {
        use fiveplay_net::pose;
        let doing = if self.gliding {
            pose::GLIDE
        } else if self.climb.is_some() {
            pose::CLIMB
        } else if let Some(wall) = self.wall {
            if wall.right {
                pose::WALL_RIGHT
            } else {
                pose::WALL_LEFT
            }
        } else if self.slide > 0. {
            pose::SLIDE
        } else if !self.grounded {
            pose::AIR
        } else if self.crouched {
            pose::CROUCH
        } else {
            pose::STAND
        };
        doing | if reloading { pose::RELOADING } else { 0 }
    }
    pub fn eye_height(&self) -> f32 {
        if self.crouched { 0.22 } else { 0.65 }
    }
}

/// Radians per second at full right-stick deflection and sensitivity 1.
const PAD_TURN: f32 = 3.;

/// Aim help on a touch screen, where a thumb is no mouse: how far away it
/// works (m) and how far beside the crosshair an enemy may be (radians).
const HELP_REACH: f32 = 45.;
const HELP_CONE: f32 = 0.12;
/// The yaw and pitch that look along `to`.
fn facing(to: Vec3) -> Vec2 {
    Vec2::new((-to.x).atan2(-to.z), to.y.atan2(to.x.hypot(to.z)))
}
/// `b - a` for two views, the short way around.
fn view_gap(a: Vec2, b: Vec2) -> Vec2 {
    use std::f32::consts::{PI, TAU};
    Vec2::new((b.x - a.x + PI).rem_euclid(TAU) - PI, b.y - a.y)
}
/// Turns a view for a drag of `turn` with an enemy `distance` away at
/// `now` (and `before`, a frame ago): dragging slows down over them, the
/// view goes along with most of how they shift while the player does
/// something (`busy`), and firing draws it in gently until it is on them.
/// It never holds on: dragging away stops the drawing in, and where on
/// them to aim, such as the head, stays up to the thumb.
#[allow(clippy::too_many_arguments)]
fn helped(
    view: Vec2,
    turn: Vec2,
    now: Vec2,
    before: Option<Vec2>,
    distance: f32,
    (firing, busy): (bool, bool),
    dt: f32,
) -> Vec2 {
    let gap = view_gap(view, now);
    let body = (0.45 / distance).atan();
    let over = gap.x.abs() < body * 1.3 && gap.y.abs() < body * 2.5;
    let mut by = turn * if over { 0.5 } else { 1. };
    if let Some(before) = before.filter(|_| busy) {
        let shift = view_gap(before, now);
        // A jump is a respawn or a teleport, not movement.
        if shift.length() < 0.2 {
            by += shift * 0.8;
        }
    }
    if firing {
        // Their middle from side to side; from the belly up to the head
        // is up to the thumb.
        let edge = |m: f32| (m / distance).atan();
        let off = Vec2::new(gap.x, gap.y - gap.y.clamp(-edge(0.55), edge(0.25)));
        if turn.dot(off) >= 0. {
            by += off * (1. - (-6. * dt).exp());
        }
    }
    by
}
pub fn look(
    time: Res<Time>,
    mouse: Res<AccumulatedMouseMotion>,
    settings: Res<Settings>,
    session: Res<Session>,
    (pad, arsenal, touch): (
        Res<crate::gamepad::Pad>,
        Res<crate::weapons::Arsenal>,
        Res<crate::touch::Touch>,
    ),
    waves: Res<crate::horde::Waves>,
    buttons: Res<ButtonInput<MouseButton>>,
    spatial: SpatialQuery,
    // The enemy touch aiming helps with and where they were, seen from here.
    mut helping: Local<Option<(usize, Vec2)>>,
    mut player: Single<&mut Player>,
    camera: Single<&Transform, With<ArenaCamera>>,
    bots: Query<(&crate::combat::Bot, &Transform), Without<ArenaCamera>>,
) {
    if session.screen != Screen::Playing {
        *helping = None;
        return;
    }
    // A scope's stronger zoom turns the view slower.
    let scoped = arsenal.attachment() == crate::attachments::Attachment::Scope
        && (buttons.pressed(MouseButton::Right) || pad.aim);
    let zoom = if scoped { 0.5 } else { 1. };
    player.yaw -= mouse.delta.x * settings.sensitivity * zoom;
    player.pitch = (player.pitch - mouse.delta.y * settings.sensitivity * zoom).clamp(-1.5, 1.5);
    if touch.active {
        let slow = zoom * if pad.aim { 0.6 } else { 1. };
        // Right and down on the screen are less yaw and less pitch.
        let turn = -touch.turn * slow;
        let view = Vec2::new(player.yaw, player.pitch);
        // The best placed enemy that can be seen (zombies are no bots).
        let mut near: Vec<(f32, usize, Vec2, f32, Vec3)> = bots
            .iter()
            .filter(|(bot, _)| {
                bot.health > 0.
                    && crate::score::enemies(session.mode, crate::score::PLAYER, bot.id())
            })
            .map(|(bot, tr)| (bot.id(), tr.translation + Vec3::Y * 1.1))
            .chain(waves.targets().map(|(id, chest, _)| (id, chest)))
            .filter_map(|(id, chest)| {
                let to = chest - camera.translation;
                let now = facing(to);
                let off = view_gap(view, now).length();
                // Stays with the same enemy when others are about as near the
                // crosshair, and prefers closer ones.
                let same = helping.is_some_and(|h| h.0 == id);
                let rank = off + to.length() * 0.0015 - if same { 0.06 } else { 0. };
                (to.length() < HELP_REACH && off < HELP_CONE).then_some((
                    rank,
                    id,
                    now,
                    to.length(),
                    chest,
                ))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let target = near
            .into_iter()
            .find(|t| crate::ai::visible(&spatial, camera.translation, t.4));
        // Nobody touching anything: the view stays put.
        let busy = pad.fire || pad.moving != Vec2::ZERO || turn != Vec2::ZERO;
        let by = match target {
            Some((_, id, now, distance, _)) => {
                let before = helping.filter(|h| h.0 == id).map(|h| h.1);
                *helping = Some((id, now));
                helped(
                    view,
                    turn,
                    now,
                    before,
                    distance,
                    (pad.fire, busy),
                    time.delta_secs(),
                )
            }
            None => {
                *helping = None;
                turn
            }
        };
        player.yaw += by.x;
        player.pitch = (player.pitch + by.y).clamp(-1.5, 1.5);
    } else {
        *helping = None;
    }
    if pad.look == Vec2::ZERO {
        return;
    }
    // Controller: stick rate, halved while aiming, with light aim assist
    // (slower turning while the crosshair is over an enemy).
    let forward = camera.forward();
    let over_enemy = bots.iter().any(|(bot, tr)| {
        bot.health > 0. && crate::score::enemies(session.mode, crate::score::PLAYER, bot.id()) && {
            let to = tr.translation + Vec3::Y * 1.2 - camera.translation;
            let d = to.length();
            d > 0.5 && d < 60. && forward.dot(to / d) > (0.7 / d).atan().cos()
        }
    });
    let speed = PAD_TURN
        * settings.pad_sensitivity
        * if pad.aim { 0.5 } else { 1. }
        * zoom
        * if over_enemy { 0.55 } else { 1. }
        * time.delta_secs();
    let invert = if settings.pad_invert { -1. } else { 1. };
    player.yaw -= pad.look.x * speed;
    player.pitch = (player.pitch + pad.look.y * speed * invert).clamp(-1.5, 1.5);
}
pub fn movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    session: Res<Session>,
    settings: Res<Settings>,
    mut commands: Commands,
    spatial: SpatialQuery,
    mut player: Single<(&mut Player, &mut Transform), Without<ArenaCamera>>,
    mut camera: Single<(&mut Transform, &mut Projection), With<ArenaCamera>>,
    mut jump_flip: Local<u8>,
    (pad, arsenal): (Res<crate::gamepad::Pad>, Res<crate::weapons::Arsenal>),
    mut net: ResMut<crate::net::Net>,
) {
    // An online match goes on behind a menu: no keys, but still falling.
    let idle = session.screen != Screen::Playing;
    if idle && !(net.playing() && match_paused(&session) && player.0.health > 0.) {
        return;
    }
    let (no_keys, no_mouse, no_pad) = default();
    let (keys, mouse, pad): (&ButtonInput<KeyCode>, &ButtonInput<MouseButton>, _) = if idle {
        (&no_keys, &no_mouse, &no_pad)
    } else {
        (&keys, &mouse, &*pad)
    };
    let dt = time.delta_secs().min(0.05);
    let (p, tr) = &mut *player;
    let binds = settings.bindings;
    let aiming = mouse.pressed(MouseButton::Right) || pad.aim;
    let down = binds.pressed(keys, Bind::Crouch) || pad.crouch;
    // Under the glider that key dives.
    let wants_crouch = down && !p.gliding;
    let sprint = (binds.pressed(keys, Bind::Sprint) || pad.sprint) && !aiming;
    if (binds.just_pressed(keys, Bind::Crouch) || pad.crouch_just) && sprint && p.grounded {
        // Launch the slide at slide speed along the current direction of travel;
        // horizontal velocity is then held (not steered) until the slide ends.
        let horizontal = Vec2::new(p.velocity.x, p.velocity.z);
        if horizontal.length() > 1. {
            let boosted = horizontal.normalize() * 12.;
            p.velocity.x = boosted.x;
            p.velocity.z = boosted.y;
            p.slide = 0.65;
        }
    }
    p.slide = (p.slide - dt).max(0.);
    let filter = SpatialQueryFilter::default();
    let crouched_shape = Collider::capsule(RADIUS, CROUCH_SEGMENT);
    if wants_crouch || p.slide > 0. {
        p.crouched = true;
    } else if p.crouched {
        // Sweep the short capsule up to the standing head height. The
        // swept volume covers the entire standing capsule at the same feet.
        let hit = spatial.cast_shape(
            &crouched_shape,
            tr.translation - Vec3::Y * CROUCH_DROP,
            Quat::IDENTITY,
            Dir3::Y,
            &ShapeCastConfig {
                max_distance: 2. * CROUCH_DROP + COLLISION_SKIN,
                ..default()
            },
            &filter,
        );
        p.crouched = hit.is_some();
    }
    let speed = if p.crouched {
        3.
    } else if sprint {
        9.
    } else {
        5.5
    } * crate::weapons::WEAPONS[arsenal.selected].speed;
    let speed = if p.gliding { GLIDE_SPEED } else { speed };
    let axis = Vec3::new(
        (binds.pressed(keys, Bind::Right) as i32 - binds.pressed(keys, Bind::Left) as i32) as f32,
        0.,
        (binds.pressed(keys, Bind::Back) as i32 - binds.pressed(keys, Bind::Forward) as i32)
            as f32,
    )
    .normalize_or_zero()
    // The left stick adds analogue movement (half-tilt walks slower).
    + Vec3::new(pad.moving.x, 0., -pad.moving.y);
    let axis = axis.clamp_length_max(1.);
    let desired = Quat::from_rotation_y(p.yaw) * axis * speed;
    p.fling = (p.fling - dt).max(0.);
    p.hook_wait = (p.hook_wait - dt).max(0.);
    if p.grounded {
        p.last_wall = Vec3::ZERO;
        p.fling = p.fling.min(0.1);
    }
    let grip = match (p.gliding, p.fling > 0.) {
        (true, _) => 2.5,
        (_, true) => 1.6,
        _ => 14.,
    };
    let blend = 1. - (-grip * dt).exp();
    if p.slide <= 0. && p.hook.is_none() {
        p.velocity.x = p.velocity.x.lerp(desired.x, blend);
        p.velocity.z = p.velocity.z.lerp(desired.z, blend);
    }
    let jump_now = binds.just_pressed(keys, Bind::Jump) || pad.jump;
    let half = fiveplay_net::arena_half(crate::supply::map_id(session.map)) - 0.7;
    // The grappling hook: grabs what the crosshair is on and pulls there.
    let throw = (binds.just_pressed(keys, Bind::Hook) || pad.hook) && !net.chat_open && !p.gliding;
    let hold = if p.hook.is_none() && p.hook_wait == 0. && !p.gliding {
        let eye = camera.0.translation;
        let ahead = camera.0.forward();
        spatial
            .cast_ray(eye, ahead, HOOK_REACH, true, &filter)
            .map(|h| eye + *ahead * h.distance)
            .filter(|at| {
                let edge = at.x.abs().max(at.z.abs()) > half;
                at.distance(tr.translation) > 2.5 && !(edge && at.y > SKY)
            })
    } else {
        None
    };
    p.hook_hold = hold.is_some();
    let mut let_go = false;
    if let Some(mut hook) = p.hook {
        hook.age += dt;
        let to = hook.at - tr.translation;
        let stuck = hook.age > 0.35 && p.velocity.length() < 3.;
        if throw || jump_now || to.length() < 1.7 || hook.age > HOOK_TIME || stuck {
            let_go = true;
            p.hook = None;
            p.fling = 0.7;
            // Up and over an edge that was the target.
            let lift = if to.y > -0.5 { 6.5 } else { 2. };
            p.velocity.y = (p.velocity.y * 0.6).max(lift);
            p.velocity.x *= 0.75;
            p.velocity.z *= 0.75;
        } else {
            let pull = to.normalize() * HOOK_SPEED;
            p.velocity = p.velocity.lerp(pull, 1. - (-9. * dt).exp());
            p.hook = Some(hook);
        }
    } else if throw && p.hook_wait == 0. && p.climb.is_none() {
        match hold {
            Some(at) => {
                p.hook = Some(Hook { at, age: 0. });
                p.hook_wait = HOOK_WAIT;
                p.wall = None;
                p.slide = 0.;
                p.velocity.y = p.velocity.y.max(3.);
                crate::audio::play(&mut commands, &settings, 0.8, |b| b.hook.clone());
            }
            None => p.hook_wait = 0.4,
        }
    }
    // Ledges: jump at a wall, or hold jump in the air next to one, to pull
    // up onto its top.
    let forward = axis.z < -0.1;
    let jumping = binds.pressed(keys, Bind::Jump) || pad.jump_held;
    if p.climb.is_none()
        && jumping
        && forward
        && !p.grounded
        && !p.gliding
        && p.hook.is_none()
        && p.velocity.y < 5.
        && let Some(to) = find_ledge(&spatial, tr.translation, p.yaw, half)
    {
        p.climb = Some(Climb {
            from: tr.translation,
            to,
            age: 0.,
        });
        p.slide = 0.;
        p.wall = None;
        crate::audio::play(&mut commands, &settings, 0.6, |b| b.land.clone());
    }
    if let Some(mut climb) = p.climb {
        climb.age += dt;
        tr.translation = climb.at();
        p.velocity = Vec3::ZERO;
        p.grounded = false;
        p.climb = (climb.age < CLIMB_TIME).then_some(climb);
    }
    let climbing = p.climb.is_some();
    // Running along a wall: jump beside one with some speed.
    let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
    let beside =
        (!p.grounded && !p.gliding && forward && !climbing && p.hook.is_none() && !wants_crouch)
            .then(|| wall_beside(&spatial, tr.translation, p.yaw))
            .flatten()
            .filter(|(n, _)| ahead.dot(*n).abs() < 0.8);
    match (p.wall, beside) {
        (Some(mut run), Some((normal, right))) if run.age < WALL_TIME => {
            run.age += dt;
            run.normal = normal;
            run.right = right;
            let way = along_wall(ahead, normal);
            if jump_now {
                p.velocity = way * WALL_SPEED * 0.9 + normal * 6.5 + Vec3::Y * 7.;
                p.fling = 0.55;
                p.last_wall = normal;
                p.wall = None;
                crate::audio::play(&mut commands, &settings, 0.8, |b| b.jumps[1].clone());
            } else {
                // A little into the wall, so corners do not shake it off.
                p.velocity = way * WALL_SPEED * crate::weapons::WEAPONS[arsenal.selected].speed
                    - normal
                    + Vec3::Y * wall_rise(run.age);
                p.last_wall = normal;
                p.wall = Some(run);
            }
        }
        (Some(_), _) => p.wall = None,
        (None, Some((normal, right))) => {
            let quick = Vec2::new(p.velocity.x, p.velocity.z).length() > 4.;
            let fresh = p.last_wall.dot(normal) < 0.7;
            if quick && fresh && p.velocity.y < 4.5 && p.velocity.y > -9. && !jump_now {
                p.wall = Some(WallRun {
                    normal,
                    right,
                    age: 0.,
                });
            }
        }
        _ => {}
    }
    let tilt = match p.wall {
        Some(w) if w.right => 0.2,
        Some(_) => -0.2,
        None => 0.,
    };
    p.tilt = p.tilt.lerp(tilt, 1. - (-10. * dt).exp());
    let was_grounded = p.grounded;
    p.grounded = spatial
        .cast_ray(tr.translation, Dir3::NEG_Y, 1.08, true, &filter)
        .is_some();
    if p.grounded && p.gliding {
        p.gliding = false;
        p.velocity.y = p.velocity.y.max(-4.);
    }
    if p.grounded && !was_grounded && p.velocity.y < -3. {
        crate::audio::play(&mut commands, &settings, 0.9, |b| b.land.clone());
    }
    if p.grounded && p.velocity.y < 0. {
        p.velocity.y = 0.;
    }
    if jump_now && p.grounded && !let_go {
        p.velocity.y = 7.;
        let variant = (*jump_flip % 3) as usize;
        *jump_flip = (*jump_flip + 1) % 3;
        crate::audio::play(&mut commands, &settings, 0.8, move |b| {
            b.jumps[variant].clone()
        });
    }
    if p.gliding {
        let fall = if down { DIVE_FALL } else { GLIDE_FALL };
        p.velocity.y = p.velocity.y.lerp(-fall, 1. - (-2.5 * dt).exp());
        // Leaning into the turn.
        let aside = Quat::from_rotation_y(p.yaw) * Vec3::X;
        let lean = -p.velocity.dot(aside) / GLIDE_SPEED * 0.12;
        p.tilt = p.tilt.lerp(lean, 1. - (-4. * dt).exp());
    } else if !climbing && p.wall.is_none() && p.hook.is_none() {
        p.velocity.y -= 20. * dt;
    }
    // Keep the player transform anchored to the standing centre for spawns
    // and networking. Only the swept collider changes size and centre.
    let (shape, offset) = if p.crouched {
        (crouched_shape, Vec3::NEG_Y * CROUCH_DROP)
    } else {
        (Collider::capsule(RADIUS, STANDING_SEGMENT), Vec3::ZERO)
    };
    for axis in [Vec3::X, Vec3::Z, Vec3::Y] {
        let delta = axis * p.velocity.dot(axis) * dt;
        let distance = delta.length();
        if let Ok(dir) = Dir3::new(delta) {
            let hit = spatial.cast_shape(
                &shape,
                tr.translation + offset,
                Quat::IDENTITY,
                dir,
                &ShapeCastConfig {
                    max_distance: distance + COLLISION_SKIN,
                    ..default()
                },
                &filter,
            );
            let allowed = hit.map_or(distance, |h| {
                (h.distance - COLLISION_SKIN).clamp(0., distance)
            });
            tr.translation += *dir * allowed;
            if allowed < distance {
                let blocked_velocity = axis * p.velocity.dot(axis);
                p.velocity -= blocked_velocity;
            }
        }
    }
    // Over the top of a map is not out of it.
    tr.translation.x = tr.translation.x.clamp(-half, half);
    tr.translation.z = tr.translation.z.clamp(-half, half);
    if tr.translation.y < -10. {
        // Online the server counts the fall as a death.
        net.queue(fiveplay_net::ClientMsg::Fall);
        tr.translation = crate::world::player_spawn(session.map, session.mode);
        p.velocity = Vec3::ZERO;
        p.slide = 0.;
        p.crouched = false;
    }
    let eye = p.eye_height();
    let bob = if p.grounded {
        (time.elapsed_secs() * 12.).sin() * axis.length() * 0.025
    } else {
        0.
    };
    camera.0.translation = tr.translation + Vec3::Y * (eye + bob);
    camera.0.rotation = Quat::from_euler(
        EulerRot::YXZ,
        p.yaw,
        p.pitch,
        if p.slide > 0. { -0.06 } else { p.tilt },
    );
    if let Projection::Perspective(proj) = &mut *camera.1 {
        let fov = if aiming {
            settings.fov * arsenal.attachment().aim_zoom()
        } else {
            settings.fov
        };
        let ease = 1. - (-arsenal.attachment().aim_speed() * dt).exp();
        proj.fov = proj.fov.lerp(fov.to_radians(), ease);
    }
    p.hurt_time += dt;
    if p.hurt_time > 5. && session.mode != Mode::Royale {
        p.health = (p.health + dt * 8.).min(100.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// How far off the crosshair ends up (m) after strafing past a still
    /// enemy 15 m away for a second, without touching the look side.
    fn strafe(help: bool, firing: bool) -> f32 {
        let enemy = Vec3::new(0., 0.4, -15.);
        let (mut at, mut view, mut before) = (Vec3::ZERO, facing(enemy), None);
        for _ in 0..60 {
            at.x += 3.5 / 60.;
            let to = enemy - at;
            let now = facing(to);
            if help {
                view += helped(
                    view,
                    Vec2::ZERO,
                    now,
                    before,
                    to.length(),
                    (firing, true),
                    1. / 60.,
                );
                before = Some(now);
            }
        }
        view_gap(view, facing(enemy - at)).length() * 15.
    }
    #[test]
    fn touch_aim_stays_with_an_enemy_while_moving() {
        assert!(strafe(false, true) > 3.);
        assert!(strafe(true, false) < 1.2);
        assert!(strafe(true, true) < 0.2);
        // A drag away still gets away, also while firing.
        let (now, mut view) = (Vec2::ZERO, Vec2::ZERO);
        for _ in 0..60 {
            view += helped(
                view,
                Vec2::new(0.004, 0.),
                now,
                Some(now),
                15.,
                (true, true),
                1. / 60.,
            );
        }
        assert!(view.x > 0.12);
        // A slow drag up to the head while firing stays there.
        let head = Vec2::new(0., (0.5f32 / 15.).atan());
        let still = helped(head, Vec2::ZERO, now, Some(now), 15., (true, true), 0.1);
        assert_eq!(still, Vec2::ZERO);
        // Someone walking past does not turn the view of an idle player.
        let past = Vec2::new(0.02, 0.);
        let idle = helped(now, Vec2::ZERO, past, Some(now), 15., (false, false), 0.1);
        assert_eq!(idle, Vec2::ZERO);
        // Across the seam at the back is a small step, not a full turn.
        assert!(view_gap(Vec2::new(3.1, 0.), Vec2::new(-3.1, 0.)).x.abs() < 0.1);
        // `facing` agrees with how the camera turns.
        let turn = Quat::from_euler(EulerRot::YXZ, 0.7, 0.2, 0.);
        assert!((facing(turn * Vec3::NEG_Z) - Vec2::new(0.7, 0.2)).length() < 1e-4);
    }
    /// `find_ledge` against real colliders: the floor and boxes given as
    /// (centre, size), for a player standing (or `up` metres above) at the
    /// origin and looking along -Z.
    fn ledge(boxes: &[(Vec3, Vec3)], up: f32) -> Option<Vec3> {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            PhysicsPlugins::default(),
        ));
        let floor = (Vec3::new(0., -0.5, 0.), Vec3::new(60., 1., 60.));
        for (at, size) in boxes.iter().chain([&floor]) {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_translation(*at),
            ));
        }
        app.finish();
        app.cleanup();
        for _ in 0..4 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        #[derive(Resource, Default)]
        struct Found(Option<Vec3>);
        app.init_resource::<Found>();
        app.add_systems(
            Last,
            move |spatial: SpatialQuery, mut found: ResMut<Found>| {
                found.0 = find_ledge(&spatial, Vec3::Y * (FEET_OFFSET + up), 0., 28.8);
            },
        );
        app.update();
        app.world().resource::<Found>().0
    }
    #[test]
    fn ledges_within_reach_can_be_climbed_and_others_cannot() {
        let crate_at = |height: f32| (Vec3::new(0., height * 0.5, -1.5), Vec3::new(2., height, 2.));
        // A 2 m crate from the ground: stand on top of it.
        let to = ledge(&[crate_at(2.)], 0.).expect("a 2 m ledge");
        assert!((to.y - 2. - FEET_OFFSET).abs() < 0.05, "{to:?}");
        assert!(to.z < -0.5, "past the edge: {to:?}");
        // 3 m is out of reach, until a jump closes the gap.
        assert_eq!(ledge(&[crate_at(3.)], 0.), None);
        assert!(ledge(&[crate_at(3.)], 1.).is_some());
        // Nothing in front, too low to need it, or no room on top.
        assert_eq!(ledge(&[], 0.5), None);
        assert_eq!(ledge(&[crate_at(0.4)], 0.), None);
        let roof = (Vec3::new(0., 3.2, -1.5), Vec3::new(2., 0.4, 2.));
        assert_eq!(ledge(&[crate_at(2.), roof], 0.), None);
    }
    #[test]
    fn a_climb_goes_up_before_it_goes_over() {
        let mut c = Climb {
            from: Vec3::new(0., 1., 0.),
            to: Vec3::new(0., 3., -0.9),
            age: 0.,
        };
        assert_eq!(c.at(), c.from);
        c.age = CLIMB_TIME * 0.5;
        assert!(c.at().y > 2.8 && c.at().z == 0., "{:?}", c.at());
        c.age = CLIMB_TIME;
        assert_eq!(c.at(), c.to);
    }
    #[test]
    fn a_wall_run_follows_the_wall_and_ends_where_it_began() {
        // Looking mostly along -Z, with a wall on the right (normal -X).
        let ahead = Vec3::new(0.4, 0.3, -0.9);
        let way = along_wall(ahead, Vec3::NEG_X);
        assert!((way - Vec3::NEG_Z).length() < 1e-4, "{way:?}");
        let height: f32 = (0..140).map(|i| wall_rise(i as f32 * 0.01) * 0.01).sum();
        assert!(height.abs() < 0.05, "{height}");
    }
    #[test]
    fn others_see_what_the_player_does() {
        use fiveplay_net::pose;
        let mut p = Player::default();
        assert_eq!(p.pose(false), pose::STAND);
        assert_eq!(p.pose(true), pose::RELOADING);
        p.grounded = false;
        assert_eq!(p.pose(false), pose::AIR);
        p.wall = Some(WallRun {
            normal: Vec3::X,
            right: false,
            age: 0.,
        });
        assert_eq!(p.pose(false), pose::WALL_LEFT);
    }
    #[test]
    fn redeploy_clears_slide_and_keeps_view() {
        let mut p = Player {
            health: -5.,
            yaw: 1.2,
            pitch: -0.3,
            velocity: Vec3::new(12., -4., 0.),
            slide: 0.5,
            crouched: true,
            grounded: false,
            hurt_time: 0.,
            grenades: [0; 3],
            armour: 4.,
            climb: Some(Climb {
                from: Vec3::ZERO,
                to: Vec3::ONE,
                age: 0.1,
            }),
            hook: Some(Hook {
                at: Vec3::ONE,
                age: 0.,
            }),
            hook_wait: 4.,
            ..default()
        };
        p.redeploy();
        assert_eq!(p.health, 100.);
        assert_eq!(p.grenades, fiveplay_net::grenade::CARRY, "grenades back");
        assert_eq!(p.slide, 0.);
        assert!(!p.crouched && p.climb.is_none());
        assert!(p.hook.is_none() && p.hook_wait == 0.);
        assert_eq!(p.hit_factor(), 1.);
        assert_eq!(p.velocity, Vec3::ZERO);
        assert_eq!((p.yaw, p.pitch), (1.2, -0.3));
    }
}
