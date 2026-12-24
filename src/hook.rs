//! The grappling hook's rope, for the player and everyone else (the pull
//! itself is in `player::movement`).
use crate::{combat::Bot, game::*, player::Player, world::ArenaCamera};
use bevy::prelude::*;

/// Combatant slot 0 is the player, 1.. the bots.
#[derive(Component)]
pub struct Rope(usize);

#[allow(clippy::type_complexity)]
pub fn ropes(
    mut commands: Commands,
    session: Res<Session>,
    player: Single<&Player>,
    camera: Single<&Transform, (With<ArenaCamera>, Without<Rope>)>,
    bots: Query<(&Bot, &Transform), (Without<Rope>, Without<ArenaCamera>)>,
    mut ropes: Query<(Entity, &Rope, &mut Transform), Without<ArenaCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut looks: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
) {
    let mut wanted: Vec<(usize, Vec3, Vec3)> = Vec::new();
    if let Some(hook) = player.hook.filter(|_| session.screen == Screen::Playing) {
        // From the left hand, just under the view.
        let hand = camera.translation + camera.rotation * Vec3::new(-0.28, -0.3, -0.45);
        wanted.push((0, hand, hook.at));
    }
    for (bot, tr) in &bots {
        if let Some(at) = bot.hook.filter(|_| bot.health > 0.) {
            wanted.push((bot.id(), tr.translation + Vec3::Y * 1.3, at));
        }
    }
    let stretch = |from: Vec3, to: Vec3| {
        let along = to - from;
        Transform {
            translation: (from + to) * 0.5,
            rotation: Quat::from_rotation_arc(Vec3::Z, along.normalize_or(Vec3::Z)),
            scale: Vec3::new(1., 1., along.length()),
        }
    };
    for (entity, rope, mut tr) in &mut ropes {
        match wanted.iter().position(|w| w.0 == rope.0) {
            Some(i) => {
                let (_, from, to) = wanted.swap_remove(i);
                *tr = stretch(from, to);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    if wanted.is_empty() {
        return;
    }
    let (mesh, material) = looks.get_or_insert_with(|| {
        (
            meshes.add(Cuboid::new(0.014, 0.014, 1.)),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.12, 0.13, 0.16),
                emissive: LinearRgba::rgb(0.02, 0.1, 0.14),
                ..default()
            }),
        )
    });
    for (id, from, to) in wanted {
        commands.spawn((
            Rope(id),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            stretch(from, to),
        ));
    }
}
