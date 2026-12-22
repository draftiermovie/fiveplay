//! Grenades in the game: throwing (G frag, H smoke, F flashbang; D-pad up,
//! down, left on a controller), drawing them in flight, blasts and smoke clouds.
//!
//! The flight, fuse and damage rules are shared with the server
//! (`fiveplay_net::grenade`). Offline this module runs them itself and
//! applies the damage (bots throw frags too); online the server does, and
//! this only draws what it reports (`net` passes the events on). Smoke
//! hides players from bots, name tags and the minimap.
use crate::{
    combat::{Bot, Effect},
    controls::Bind,
    game::*,
    player::Player,
    save::Career,
    score::{self, PLAYER, Scoreboard},
    spectate::Spectate,
    world::{ArenaCamera, LoadedMap},
};
use bevy::prelude::*;
use fiveplay_net::{
    V3, arena,
    grenade::{self, Grenade},
};
use std::sync::Mutex;

/// What the server reported, for `update` to draw.
pub enum Event {
    Throw {
        kind: u8,
        pos: V3,
        vel: V3,
    },
    /// `owner`: the thrower's combatant id, if still in the match.
    Blast {
        owner: Option<usize>,
        kind: u8,
        pos: V3,
    },
}

/// Smoke cloud centres, for sight checks anywhere (bots, name tags, the
/// minimap).
static SMOKE: Mutex<Vec<V3>> = Mutex::new(Vec::new());
/// Is the line between two points hidden by smoke?
pub fn smoke_hides(from: Vec3, to: Vec3) -> bool {
    SMOKE
        .lock()
        .is_ok_and(|c| grenade::smoke_blocks(from.to_array(), to.to_array(), &c))
}

struct Flying {
    g: Grenade,
    entity: Entity,
    /// Offline: this game applies its blast.
    local: bool,
}
struct Cloud {
    pos: Vec3,
    left: f32,
    entity: Entity,
}
/// One ball of a smoke cloud (children of the cloud, which scales them).
#[derive(Component)]
pub struct SmokePuff;

#[derive(Resource, Default)]
pub struct Grenades {
    flying: Vec<Flying>,
    clouds: Vec<Cloud>,
    cooldown: f32,
    /// Offline bots: frags left, alive last frame, seconds until they may
    /// throw again.
    bot_frags: [u8; score::COMBATANTS],
    bot_alive: [bool; score::COMBATANTS],
    bot_wait: [f32; score::COMBATANTS],
    cover: Option<(Map, Vec<(V3, V3)>)>,
    seed: u64,
    /// Meshes and materials, made on first use.
    looks: Option<Looks>,
    /// The test throw (FIVEPLAY_TEST_GRENADE) has happened.
    tested: bool,
    /// Seconds the player is still blinded by a flashbang.
    pub blind: f32,
}
/// The white-out over the screen while blinded.
#[derive(Component)]
pub struct WhiteOut;
pub fn setup(mut commands: Commands) {
    commands.spawn((
        WhiteOut,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::NONE),
        Visibility::Hidden,
        GlobalZIndex(3),
        bevy::picking::Pickable::IGNORE,
    ));
}
/// Fades the white-out as sight comes back.
pub fn white_out(
    time: Res<Time>,
    session: Res<Session>,
    mut state: ResMut<Grenades>,
    mut overlay: Single<(&mut BackgroundColor, &mut Visibility), With<WhiteOut>>,
) {
    if session.screen != Screen::Paused {
        state.blind = (state.blind - time.delta_secs()).max(0.);
    }
    if !matches!(session.screen, Screen::Playing | Screen::Paused) {
        state.blind = 0.;
    }
    let want = if state.blind > 0. && session.screen == Screen::Playing {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if *overlay.1 != want {
        *overlay.1 = want;
    }
    // Solid at first, thinning out over the last second and a half.
    overlay.0.0 = Color::srgba(0.95, 0.96, 0.98, (state.blind / 1.5).min(1.) * 0.97);
}
struct Looks {
    ball: Handle<Mesh>,
    frag: Handle<StandardMaterial>,
    smoke_ball: Handle<StandardMaterial>,
    flash_ball: Handle<StandardMaterial>,
    puff: Handle<Mesh>,
    puff_material: Handle<StandardMaterial>,
    flash: Handle<StandardMaterial>,
}
impl Grenades {
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
    fn boxes(&mut self, map: Option<Map>) -> Vec<(V3, V3)> {
        let Some(map) = map else {
            return Vec::new();
        };
        if self.cover.as_ref().is_none_or(|(m, _)| *m != map) {
            self.cover = Some((map, arena::spawn_cover(crate::supply::map_id(map))));
        }
        self.cover.as_ref().map(|c| c.1.clone()).unwrap_or_default()
    }
}

/// The view (yaw, pitch) that lobs a grenade `range` metres towards `dir`
/// on level ground (as the server's bots do).
fn lob(dir: Vec3) -> (f32, f32) {
    let range = dir.x.hypot(dir.z);
    let yaw = (-dir.x).atan2(-dir.z);
    let v = grenade::THROW_SPEED;
    let angle = 0.5 * (range * 16. / (v * v)).min(1.).asin();
    (yaw, angle - 0.18)
}

/// Nothing solid between two points (the map's cover boxes).
fn clear(boxes: &[(V3, V3)], from: V3, to: V3) -> bool {
    !boxes
        .iter()
        .any(|&(c, s)| arena::blocks_sight(from, to, c, s))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    (settings, pad, loaded): (Res<Settings>, Res<crate::gamepad::Pad>, Res<LoadedMap>),
    mut state: ResMut<Grenades>,
    mut session: ResMut<Session>,
    mut player: Single<(&mut Player, &Transform), (Without<Bot>, Without<ArenaCamera>)>,
    camera: Single<&Transform, With<ArenaCamera>>,
    mut bots: Query<(&mut Bot, &Transform), (Without<ArenaCamera>, Without<SmokePuff>)>,
    mut net: ResMut<crate::net::Net>,
    (mut board, mut career, mut spectate): (ResMut<Scoreboard>, ResMut<Career>, ResMut<Spectate>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut transforms: Query<
        &mut Transform,
        (
            Without<Bot>,
            Without<ArenaCamera>,
            Without<Player>,
            Without<SmokePuff>,
        ),
    >,
) {
    let dt = time.delta_secs().min(0.1);
    if state.looks.is_none() {
        state.seed = 0x5eed_1234_abcd;
        state.looks = Some(Looks {
            ball: meshes.add(Sphere::new(0.09).mesh().uv(12, 8)),
            frag: materials.add(StandardMaterial {
                base_color: Color::srgb(0.22, 0.3, 0.18),
                perceptual_roughness: 0.6,
                ..default()
            }),
            smoke_ball: materials.add(StandardMaterial {
                base_color: Color::srgb(0.6, 0.62, 0.66),
                perceptual_roughness: 0.6,
                ..default()
            }),
            flash_ball: materials.add(StandardMaterial {
                base_color: Color::srgb(0.75, 0.7, 0.35),
                perceptual_roughness: 0.4,
                ..default()
            }),
            puff: meshes.add(Sphere::new(1.).mesh().uv(16, 10)),
            puff_material: materials.add(StandardMaterial {
                base_color: Color::srgba(0.72, 0.74, 0.78, 0.9),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.,
                ..default()
            }),
            flash: materials.add(StandardMaterial {
                base_color: Color::srgb(1., 0.7, 0.3),
                emissive: LinearRgba::rgb(40., 18., 4.),
                unlit: true,
                ..default()
            }),
        });
    }
    let online = net.active();
    let playing = session.screen == Screen::Playing;
    let boxes = state.boxes(loaded.0);
    state.cooldown = (state.cooldown - dt).max(0.);

    // Throwing.
    let (p, _) = &mut *player;
    // FIVEPLAY_TEST_GRENADE=frag|smoke|flash: throw one 1.5 s into the first match
    // (screenshot tests).
    let test = std::env::var("FIVEPLAY_TEST_GRENADE").ok().filter(|_| {
        playing && !state.tested && session.remaining < 298.5 && session.remaining > 290.
    });
    if test.is_some() {
        state.tested = true;
    }
    let wants = [
        settings.bindings.just_pressed(&keys, Bind::Grenade)
            || pad.grenade
            || test.as_deref() == Some("frag"),
        settings.bindings.just_pressed(&keys, Bind::Smoke)
            || pad.smoke
            || test.as_deref() == Some("smoke"),
        settings.bindings.just_pressed(&keys, Bind::Flash)
            || pad.flash
            || test.as_deref() == Some("flash"),
    ];
    for (kind, want) in wants.into_iter().enumerate() {
        if !want || !playing || net.chat_open || p.health <= 0. || state.cooldown > 0. {
            continue;
        }
        if p.grenades[kind] == 0 {
            continue;
        }
        p.grenades[kind] -= 1;
        state.cooldown = grenade::THROW_COOLDOWN;
        if online {
            net.queue(fiveplay_net::ClientMsg::Throw {
                kind: kind as u8,
                yaw: p.yaw,
                pitch: p.pitch,
            });
        } else {
            // The test throw rolls it under Sector 05's low overpass.
            let pitch = if test.is_some() {
                p.pitch - 0.3
            } else {
                p.pitch
            };
            let (pos, vel) = grenade::launch(
                camera.translation.to_array(),
                p.yaw,
                pitch,
                p.velocity.to_array(),
            );
            spawn_flying(
                &mut commands,
                &mut state,
                kind as u8,
                PLAYER as u8,
                pos,
                vel,
                true,
            );
        }
    }

    // Offline bots lob a frag now and then at who they are fighting.
    if !online && playing {
        let mut throws = Vec::new();
        let targets: Vec<(usize, Vec3)> = bots
            .iter()
            .filter(|(b, _)| b.health > 0.)
            .map(|(b, t)| (b.id(), t.translation))
            .chain(std::iter::once((
                PLAYER,
                player.1.translation - Vec3::Y * 0.87,
            )))
            .collect();
        for (bot, tr) in &bots {
            let id = bot.id();
            let alive = bot.health > 0.;
            if alive && !state.bot_alive[id] {
                state.bot_frags[id] = 1;
                state.bot_wait[id] = 4.;
            }
            state.bot_alive[id] = alive;
            state.bot_wait[id] = (state.bot_wait[id] - dt).max(0.);
            let Some(target) = bot.target else {
                continue;
            };
            let Some(&(_, at)) = targets.iter().find(|(t, _)| *t == target) else {
                continue;
            };
            let dir = at - tr.translation;
            let range = dir.x.hypot(dir.z);
            if !alive
                || state.bot_frags[id] == 0
                || state.bot_wait[id] > 0.
                || !(7. ..22.).contains(&range)
            {
                continue;
            }
            if state.rand() < dt * 0.1 {
                throws.push((id, tr.translation, dir));
            }
        }
        for (id, feet, dir) in throws {
            state.bot_frags[id] -= 1;
            state.bot_wait[id] = 8.;
            let (yaw, pitch) = lob(dir);
            let eye = feet + Vec3::Y * 1.52;
            let (pos, vel) = grenade::launch(eye.to_array(), yaw, pitch, [0.; 3]);
            spawn_flying(
                &mut commands,
                &mut state,
                grenade::KIND_FRAG,
                id as u8,
                pos,
                vel,
                true,
            );
        }
    }

    // What the server reported.
    let events: Vec<Event> = net.grenade_events.drain(..).collect();
    for event in events {
        match event {
            Event::Throw { kind, pos, vel } => {
                spawn_flying(&mut commands, &mut state, kind, 0, pos, vel, false)
            }
            Event::Blast { owner, kind, pos } => {
                // Drop the drawn grenade nearest to where it went off.
                let at = Vec3::from(pos);
                if let Some(i) = state
                    .flying
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.g.kind == kind)
                    .min_by(|a, b| {
                        Vec3::from(a.1.g.pos)
                            .distance(at)
                            .total_cmp(&Vec3::from(b.1.g.pos).distance(at))
                    })
                    .map(|(i, _)| i)
                {
                    let f = state.flying.remove(i);
                    commands.entity(f.entity).despawn();
                }
                burst(
                    &mut commands,
                    &mut state,
                    &settings,
                    kind,
                    at,
                    camera.translation,
                );
                if kind == grenade::KIND_FLASH && playing {
                    let ally = owner
                        .is_some_and(|o| o != PLAYER && !score::enemies(session.mode, o, PLAYER));
                    if !ally {
                        let seconds = dazzle(&boxes, pos, camera.translation, *camera.forward());
                        state.blind = state.blind.max(seconds);
                    }
                }
            }
        }
    }

    // Flight.
    let mut blasts = Vec::new();
    let mut i = 0;
    while i < state.flying.len() {
        let f = &mut state.flying[i];
        let done = f.g.advance(dt, &boxes);
        if let Ok(mut tr) = transforms.get_mut(f.entity) {
            tr.translation = Vec3::from(f.g.pos);
        }
        // Online the server says when it goes off; keep drawing until then
        // (or a little past the fuse, if the message was lost).
        if done && (f.local || f.g.age > grenade::FUSE[grenade::KIND_FRAG as usize] + 1.) {
            let f = state.flying.remove(i);
            commands.entity(f.entity).despawn();
            if f.local {
                blasts.push(f.g);
            }
        } else {
            i += 1;
        }
    }
    for g in blasts {
        let at = Vec3::from(g.pos);
        burst(
            &mut commands,
            &mut state,
            &settings,
            g.kind,
            at,
            camera.translation,
        );
        if g.kind == grenade::KIND_FLASH && playing {
            let owner = g.owner as usize;
            // The thrower and their enemies; teammates are spared.
            let hits = |id: usize| id == owner || score::enemies(session.mode, owner, id);
            if hits(PLAYER) {
                let seconds = dazzle(&boxes, g.pos, camera.translation, *camera.forward());
                state.blind = state.blind.max(seconds);
            }
            for (mut bot, tr) in &mut bots {
                if bot.health > 0. && hits(bot.id()) {
                    let view = Quat::from_rotation_y(bot.yaw) * Vec3::NEG_Z;
                    let eye = tr.translation + Vec3::Y * 1.52;
                    bot.blind = bot.blind.max(dazzle(&boxes, g.pos, eye, view));
                }
            }
        }
        if g.kind == grenade::KIND_FRAG && playing {
            frag_damage(
                g,
                &boxes,
                session.mode,
                &mut session,
                &mut player,
                &mut bots,
                &mut board,
                &mut career,
                &mut spectate,
            );
        }
    }

    // Smoke clouds swell, hold and thin out.
    for cloud in &mut state.clouds {
        cloud.left -= dt;
    }
    let mut gone = Vec::new();
    state.clouds.retain(|c| {
        if c.left <= 0. {
            gone.push(c.entity);
        }
        c.left > 0.
    });
    for e in gone {
        commands.entity(e).despawn();
    }
    if let Ok(mut centres) = SMOKE.lock() {
        *centres = state.clouds.iter().map(|c| c.pos.to_array()).collect();
    }
    for cloud in &state.clouds {
        let age = grenade::SMOKE_TIME - cloud.left;
        let grow = (age / 1.2).clamp(0., 1.);
        let fade = (cloud.left / 2.5).clamp(0., 1.);
        let scale = grow.sqrt() * (0.6 + 0.4 * fade);
        if let Ok(mut tr) = transforms.get_mut(cloud.entity) {
            tr.scale = Vec3::splat(scale.max(0.01));
            tr.translation = cloud.pos;
        }
    }
}

fn spawn_flying(
    commands: &mut Commands,
    state: &mut Grenades,
    kind: u8,
    owner: u8,
    pos: V3,
    vel: V3,
    local: bool,
) {
    let looks = state.looks.as_ref().unwrap();
    let entity = commands
        .spawn((
            Mesh3d(looks.ball.clone()),
            MeshMaterial3d(match kind {
                grenade::KIND_FRAG => looks.frag.clone(),
                grenade::KIND_SMOKE => looks.smoke_ball.clone(),
                _ => looks.flash_ball.clone(),
            }),
            Transform::from_translation(Vec3::from(pos)),
        ))
        .id();
    state.flying.push(Flying {
        g: Grenade {
            kind,
            owner,
            pos,
            vel,
            age: 0.,
        },
        entity,
        local,
    });
}

/// Seconds a flashbang at `pos` blinds someone whose eye is at `eye`,
/// looking along `view`: nothing behind cover or smoke.
fn dazzle(boxes: &[(V3, V3)], pos: V3, eye: Vec3, view: Vec3) -> f32 {
    let at = Vec3::from(pos) + Vec3::Y * 0.3;
    if !clear(boxes, at.to_array(), eye.to_array()) || smoke_hides(at, eye) {
        return 0.;
    }
    let to = at - eye;
    let d = to.length();
    grenade::flash_seconds(d, view.dot(to / d.max(0.01)))
}

/// A frag's flash and bang, a flashbang, or a smoke cloud.
fn burst(
    commands: &mut Commands,
    state: &mut Grenades,
    settings: &Settings,
    kind: u8,
    at: Vec3,
    listener: Vec3,
) {
    if kind == grenade::KIND_SMOKE {
        let looks = state.looks.as_ref().unwrap();
        let (puff, material) = (looks.puff.clone(), looks.puff_material.clone());
        let mut offsets = Vec::new();
        for i in 0..9 {
            let a = i as f32 * 2.399;
            let r = if i == 0 { 0. } else { 1.6 + state.rand() * 1.4 };
            offsets.push((
                Vec3::new(a.cos() * r, 1.0 + state.rand() * 1.4, a.sin() * r),
                1.6 + state.rand() * 0.9,
            ));
        }
        let entity = commands
            .spawn((
                Transform::from_translation(at).with_scale(Vec3::splat(0.01)),
                Visibility::Inherited,
            ))
            .with_children(|c| {
                for (offset, size) in offsets {
                    c.spawn((
                        SmokePuff,
                        Mesh3d(puff.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(offset).with_scale(Vec3::splat(size)),
                    ));
                }
            })
            .id();
        state.clouds.push(Cloud {
            pos: at,
            left: grenade::SMOKE_TIME,
            entity,
        });
        crate::audio::play(commands, settings, 0.35, |bank| bank.reload_start.clone());
        return;
    }
    if kind == grenade::KIND_FLASH {
        commands.spawn((
            PointLight {
                color: Color::WHITE,
                intensity: 12_000_000.,
                range: 22.,
                ..default()
            },
            Transform::from_translation(at + Vec3::Y * 0.6),
            Effect(0.15),
        ));
        let gain = (1. - at.distance(listener) / 50.).max(0.15);
        crate::audio::play(commands, settings, gain, |bank| bank.flash.clone());
        return;
    }
    let looks = state.looks.as_ref().unwrap();
    commands.spawn((
        Mesh3d(looks.puff.clone()),
        MeshMaterial3d(looks.flash.clone()),
        Transform::from_translation(at + Vec3::Y * 0.4).with_scale(Vec3::splat(1.4)),
        Effect(0.12),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1., 0.62, 0.25),
            intensity: 4_000_000.,
            range: 14.,
            ..default()
        },
        Transform::from_translation(at + Vec3::Y * 0.8),
        Effect(0.18),
    ));
    let gain = (1. - at.distance(listener) / 60.).max(0.2);
    crate::audio::play(commands, settings, gain, |bank| bank.explosion.clone());
}

/// Offline frag damage: everyone in range and in sight, the thrower at half
/// (never killed by their own grenade), never teammates.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn frag_damage(
    g: Grenade,
    boxes: &[(V3, V3)],
    mode: Mode,
    session: &mut Session,
    player: &mut (Mut<Player>, &Transform),
    bots: &mut Query<(&mut Bot, &Transform), (Without<ArenaCamera>, Without<SmokePuff>)>,
    board: &mut Scoreboard,
    career: &mut Career,
    spectate: &mut Spectate,
) {
    let owner = g.owner as usize;
    let centre = [g.pos[0], g.pos[1] + 0.3, g.pos[2]];
    let hurt = |victim: usize, chest: Vec3| -> f32 {
        let chest = chest.to_array();
        let d = ((chest[0] - centre[0]).powi(2)
            + (chest[1] - centre[1]).powi(2)
            + (chest[2] - centre[2]).powi(2))
        .sqrt();
        let damage = grenade::frag_damage(d);
        if damage <= 0. || !clear(boxes, centre, chest) {
            return 0.;
        }
        if victim == owner {
            damage * 0.5
        } else if score::enemies(mode, owner, victim) {
            damage
        } else {
            0.
        }
    };
    // The player.
    let (p, tr) = player;
    if p.health > 0. && session.screen == Screen::Playing {
        let damage = hurt(PLAYER, tr.translation + Vec3::Y * 0.2);
        if damage > 0. {
            let floor = if owner == PLAYER { 1. } else { 0. };
            p.health = (p.health - damage * p.hit_factor()).max(floor);
            p.hurt_time = 0.;
            session.damage = 0.45;
            let from = Vec3::from(centre) - tr.translation;
            session.damage_angle = from.x.atan2(from.z) - p.yaw;
            if p.health <= 0. {
                board.record(session, career, owner, PLAYER, false);
                board.set_last_weapon(grenade::WEAPON_FRAG as usize);
                spectate.begin(owner);
                session.screen = Screen::Dead;
            }
        }
    }
    // Bots.
    for (mut bot, tr) in bots.iter_mut() {
        if bot.health <= 0. {
            continue;
        }
        let id = bot.id();
        let damage = hurt(id, tr.translation + Vec3::Y * 1.07);
        if damage <= 0. {
            continue;
        }
        let floor = if owner == id { 1. } else { 0. };
        bot.health = (bot.health - damage).max(floor);
        bot.hurt_time = 0.;
        if owner != id {
            bot.attacker = Some(owner);
        }
        if bot.health <= 0. {
            bot.respawn = 3.;
            board.record(session, career, owner, id, false);
            board.set_last_weapon(grenade::WEAPON_FRAG as usize);
        }
    }
}
