//! Crossbow bolts: they fly, drop a little and stay stuck where they land.
//!
//! The player's own hit people and zombies on the way (offline the damage is
//! applied here, online the hit is reported to the server); everyone else's
//! are only drawn.
use crate::{
    combat::{Bot, Effect},
    game::*,
    models::{Model, Models},
    score::{self, PLAYER, Scoreboard},
    weapons::{CROSSBOW, WEAPONS},
    world::ArenaCamera,
};
use avian3d::prelude::*;
use bevy::prelude::*;
use fiveplay_net::ClientMsg;

const SPEED: f32 = 90.;
const GRAVITY: f32 = 9.;
/// Seconds a bolt flies at most, and stays stuck in something.
const FLIGHT: f32 = 1.2;
const STUCK: f32 = 8.;

#[derive(Component)]
pub struct Bolt {
    velocity: Vec3,
    age: f32,
    mine: bool,
}

/// A bolt leaving `from` along `dir`; `mine` for the player's own.
pub fn spawn(commands: &mut Commands, models: &Models, from: Vec3, dir: Vec3, mine: bool) {
    commands
        .spawn((
            Bolt {
                velocity: dir * SPEED,
                age: 0.,
                mine,
            },
            facing(from, dir),
            Visibility::Inherited,
        ))
        .with_children(|b| models.add(b, Model::Bolt));
}
/// The model flies along its own +Z.
fn facing(at: Vec3, dir: Vec3) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Z, dir))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    spatial: SpatialQuery,
    mut session: ResMut<Session>,
    (mut career, mut board, mut waves, mut net): (
        ResMut<crate::save::Career>,
        ResMut<Scoreboard>,
        ResMut<crate::horde::Waves>,
        ResMut<crate::net::Net>,
    ),
    mut bots: Query<(&mut Bot, &Transform), (Without<ArenaCamera>, Without<Bolt>)>,
    mut bolts: Query<(Entity, &mut Bolt, &mut Transform)>,
) {
    if session.screen == Screen::Paused && !net.active() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for (entity, mut bolt, mut tr) in &mut bolts {
        bolt.age += dt;
        bolt.velocity.y -= GRAVITY * dt;
        let from = tr.translation;
        let step = bolt.velocity.length() * dt;
        let dir = bolt.velocity.normalize();
        let filter = SpatialQueryFilter::default();
        let wall = Dir3::new(dir)
            .ok()
            .and_then(|d| spatial.cast_ray(from, d, step, true, &filter))
            .map(|h| h.distance);
        let mut nearest = wall.unwrap_or(step);
        let mut victim = None;
        for (bot, at) in &bots {
            let seen = if bolt.mine {
                score::enemies(session.mode, PLAYER, bot.id())
            } else {
                // Someone else's: stop at anyone but the archer.
                bolt.age > 0.05
            };
            if bot.health <= 0. || !seen {
                continue;
            }
            if let Some((d, mult, head)) = crate::combat::hit_soldier(from, dir, at.translation)
                && d < nearest
            {
                nearest = d;
                victim = Some((bot.index, mult, head));
            }
        }
        if let Some((d, mult, head, id)) = waves.hit(from, dir)
            && d < nearest
        {
            nearest = d;
            victim = Some((id, mult, head));
        }
        let at = from + dir * nearest;
        let Some((id, mult, head)) = victim else {
            *tr = facing(at, dir);
            if wall.is_some() {
                commands
                    .entity(entity)
                    .remove::<Bolt>()
                    .insert(Effect(STUCK));
                crate::audio::play_at(&mut commands, &settings, at, (0.35, 18., 0.), |b| {
                    b.land.clone()
                });
            } else if bolt.age > FLIGHT {
                commands.entity(entity).despawn();
            }
            continue;
        };
        commands.entity(entity).despawn();
        if !bolt.mine {
            continue;
        }
        if crate::weapons::blocked(&bots, id, from) {
            crate::audio::play_at(&mut commands, &settings, at, (0.8, 30., 0.), |b| {
                b.shield.clone()
            });
            continue;
        }
        let damage = WEAPONS[CROSSBOW].damage * mult;
        let mut dealt = crate::feedback::Dealt::default();
        dealt.add(id, damage, head, at);
        dealt.show(&mut commands);
        session.hit = 0.15;
        let mut killed = false;
        if net.active() {
            if let Some(victim) = crate::horde::zombie(id).or(net.server_id(id)) {
                let tick = net.view_tick();
                net.queue(ClientMsg::Hit {
                    victim,
                    weapon: CROSSBOW as u8,
                    zone: crate::weapons::zone(head, mult),
                    tick,
                });
            }
        } else if crate::horde::zombie(id).is_some() {
            killed = waves.hurt(id, damage, &mut session, &mut board);
        } else {
            killed = crate::weapons::strike(
                &mut bots,
                (&mut session, &mut career, &mut board),
                id,
                damage,
                head,
                CROSSBOW,
            );
        }
        crate::feedback::hit_sound(&mut commands, &settings, killed, head);
    }
}
