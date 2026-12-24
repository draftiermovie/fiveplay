//! The Sentinel avatar for remote players and offline bots, made in Blender by
//! `tools/blender/sentinel.py`.
use crate::{
    combat::Bot,
    game::Session,
    models::{Model, Models},
};
use bevy::{
    asset::UntypedAssetId,
    gltf::{Gltf, GltfAssetLabel, GltfMaterialName},
    prelude::*,
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use std::{f32::consts::PI, time::Duration};

const SENTINEL: &str = "models/characters/sentinel.glb";
/// The rifle's grip, seen from the right shoulder (`GRIP` - `SHOULDER` in the
/// Blender script). The arms are modelled holding it level.
const GRIP: Vec3 = Vec3::new(0.095, -0.09, 0.30);

/// The clips in the file, in order (`animate` in the Blender script).
const CLIPS: usize = 12;
const IDLE: usize = 0;
const WALK: usize = 1;
const RUN: usize = 2;
const CROUCH: usize = 3;
const CROUCH_WALK: usize = 4;
const SLIDE: usize = 5;
const AIR: usize = 6;
const CLIMB: usize = 7;
const WALL_LEFT: usize = 8;
const WALL_RIGHT: usize = 9;
const DEATH: usize = 10;
const GLIDE: usize = 11;
/// The clip for a soldier moving at `speed`, in `pose`.
fn clip_for(alive: bool, climbing: bool, pose: u8, speed: f32) -> usize {
    use fiveplay_net::pose;
    if !alive {
        return DEATH;
    }
    if climbing {
        return CLIMB;
    }
    match pose & !pose::RELOADING {
        pose::CLIMB => CLIMB,
        pose::WALL_LEFT => WALL_LEFT,
        pose::WALL_RIGHT => WALL_RIGHT,
        pose::SLIDE => SLIDE,
        pose::AIR => AIR,
        pose::GLIDE => GLIDE,
        pose::CROUCH if speed > 0.5 => CROUCH_WALK,
        pose::CROUCH => CROUCH,
        _ if speed > 6. => RUN,
        _ if speed > 0.5 => WALK,
        _ => IDLE,
    }
}

/// Is this soldier still on the way down?
pub fn gliding(bot: &Bot) -> bool {
    bot.health > 0. && bot.pose & !fiveplay_net::pose::RELOADING == fiveplay_net::pose::GLIDE
}

/// The weapon in a soldier's hand: whose, and which is shown.
#[derive(Component)]
pub struct Held(Entity, usize);
/// Puts the right weapon in everyone's hands.
pub fn hold(
    mut commands: Commands,
    models: Res<Models>,
    arsenal: Res<crate::weapons::Arsenal>,
    bots: Query<&Bot>,
    mut held: Query<(Entity, &mut Held)>,
) {
    for (entity, mut held) in &mut held {
        // The soldier of the Loadout shows the player's pick.
        let weapon = bots.get(held.0).map_or(arsenal.selected, |b| b.weapon);
        if weapon != held.1 {
            held.1 = weapon;
            commands
                .entity(entity)
                .despawn_children()
                .with_children(|gun| models.add(gun, crate::weapons::model(weapon)));
        }
    }
}

#[derive(Component)]
struct AvatarOwner(Entity);

#[derive(Component)]
pub struct AvatarAnimation {
    owner: Entity,
    clip: usize,
}

#[derive(Component)]
pub struct AimArm(Entity, bool);

#[derive(Component)]
pub struct Paint(Entity);

#[derive(Resource)]
pub struct SoldierKit {
    source: Handle<Gltf>,
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    clips: [AnimationNodeIndex; CLIPS],
    colours: [Handle<StandardMaterial>; 8],
}

const COLOURS: [(f32, f32, f32); 8] = [
    (0.85, 0.25, 0.12), // Red team
    (0.12, 0.45, 0.9),  // Blue team
    (0.9, 0.3, 0.12),   // FFA: orange
    (0.75, 0.2, 0.7),   // magenta
    (0.9, 0.78, 0.15),  // yellow
    (0.25, 0.75, 0.3),  // green
    (0.2, 0.75, 0.8),   // teal
    (0.55, 0.35, 0.9),  // violet
];

/// Bot `index`'s Free For All colour (also used for its vote icon).
pub fn colour(index: usize) -> Color {
    let (r, g, b) = COLOURS[2 + index % 6];
    Color::srgb(r, g, b)
}

impl SoldierKit {
    /// The team stripe material of team `team` (`score::RED` / `score::BLUE`).
    pub fn team_colour(&self, team: usize) -> Handle<StandardMaterial> {
        self.colours[team].clone()
    }
    pub fn handles(&self) -> impl Iterator<Item = UntypedAssetId> {
        [self.source.id().untyped()].into_iter()
    }
}

pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (graph, clips) = AnimationGraph::from_clips(
        std::array::from_fn::<usize, CLIPS, _>(|i| i)
            .map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(SENTINEL))),
    );
    let colours = COLOURS.map(|(r, g, b)| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            emissive: LinearRgba::rgb(r * 1.7, g * 1.7, b * 1.7),
            ..default()
        })
    });
    commands.insert_resource(SoldierKit {
        source: assets.load(SENTINEL),
        scene: assets.load(GltfAssetLabel::Scene(0).from_asset(SENTINEL)),
        graph: graphs.add(graph),
        clips: std::array::from_fn(|i| clips[i]),
        colours,
    });
}

/// The bot's transform tracks its feet, facing -Z. The GLB faces +Z.
pub fn spawn(parent: &mut ChildSpawnerCommands, kit: &SoldierKit) {
    let owner = parent.target_entity();
    parent
        .spawn((
            AvatarOwner(owner),
            WorldAssetRoot(kit.scene.clone()),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            Visibility::Inherited,
        ))
        .observe(prepare_avatar);
}

fn prepare_avatar(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    owners: Query<&AvatarOwner>,
    children: Query<&Children>,
    names: Query<&Name>,
    materials: Query<&GltfMaterialName>,
    kit: Res<SoldierKit>,
    models: Res<Models>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(&AvatarOwner(owner)) = owners.get(ready.entity) else {
        return;
    };
    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, kit.clips[0], Duration::ZERO)
                .repeat();
            commands.entity(child).insert((
                AnimationGraphHandle(kit.graph.clone()),
                transitions,
                AvatarAnimation { owner, clip: 0 },
            ));
        }
        crate::suits::mark(
            &mut commands,
            child,
            owner,
            names.get(child).ok(),
            materials.get(child).ok(),
        );
        // The suit's stripes carry the team and free-for-all colours.
        if materials.get(child).is_ok_and(|m| m.0 == "team") {
            commands.entity(child).insert(Paint(owner));
        }
        match names.get(child).map(Name::as_str) {
            Ok("arm-right") => {
                commands
                    .entity(child)
                    .insert(AimArm(owner, false))
                    .with_children(|arm| {
                        arm.spawn((
                            Held(owner, 0),
                            Transform::from_translation(GRIP),
                            Visibility::Inherited,
                        ))
                        .with_children(|gun| models.add(gun, Model::GunAssault));
                    });
            }
            Ok("arm-left") => {
                commands.entity(child).insert(AimArm(owner, true));
            }
            _ => {}
        }
    }
}

pub fn animate(
    time: Res<Time>,
    kit: Res<SoldierKit>,
    bots: Query<&Bot>,
    mut avatars: Query<(
        &mut AvatarAnimation,
        &mut AnimationPlayer,
        &mut AnimationTransitions,
    )>,
    mut arms: Query<(&AimArm, &mut Transform)>,
) {
    for (mut avatar, mut animation, mut transitions) in &mut avatars {
        let Ok(bot) = bots.get(avatar.owner) else {
            continue;
        };
        let speed = Vec2::new(bot.velocity.x, bot.velocity.z).length();
        let clip = clip_for(bot.health > 0., bot.climb.is_some(), bot.pose, speed);
        if avatar.clip != clip {
            // Getting up again after a respawn is not a movement.
            let blend = if avatar.clip == DEATH { 0 } else { 130 };
            let playing = transitions.play(
                &mut animation,
                kit.clips[clip],
                Duration::from_millis(blend),
            );
            if clip != DEATH {
                playing.repeat();
            }
            avatar.clip = clip;
        }
    }
    let t = time.elapsed_secs();
    let ease = 1. - (-16. * time.delta_secs()).exp();
    for (&AimArm(owner, left), mut transform) in &mut arms {
        let Ok(bot) = bots.get(owner) else {
            continue;
        };
        let side = if left { 1. } else { -1. };
        let climbing = bot.climb.is_some()
            || bot.pose & !fiveplay_net::pose::RELOADING == fiveplay_net::pose::CLIMB;
        let want = if bot.health <= 0. {
            // The arms fly up and out as the body falls.
            Quat::from_euler(EulerRot::XYZ, -0.9, side * 0.3, side * 0.7)
        } else if climbing {
            // Reaching up, hand over hand.
            Quat::from_rotation_x(-1.5 + side * 0.35 * (t * 12.).sin())
        } else if gliding(bot) {
            // Both hands on the bar.
            Quat::from_rotation_x(-0.75)
        } else if bot.hook.is_some() && left {
            Quat::from_rotation_x(-0.8 - bot.aim_pitch * 0.8)
        } else {
            let pitch = -bot.aim_pitch * 0.8 - bot.kick * 0.55;
            let reloading = bot.pose & fiveplay_net::pose::RELOADING != 0;
            // The left hand goes to the belt and back; the gun tips.
            let fetch = if !reloading {
                0.
            } else if left {
                0.75 * (0.5 + 0.5 * (t * 7.).sin())
            } else {
                0.18
            };
            Quat::from_rotation_x(pitch + fetch)
        };
        // Recoil is instant, everything else moves there.
        transform.rotation = if bot.kick > 0.1 {
            want
        } else {
            transform.rotation.slerp(want, ease)
        };
    }
}

pub fn paint(
    session: Res<Session>,
    kit: Res<SoldierKit>,
    bots: Query<&Bot>,
    mut parts: Query<(&Paint, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (&Paint(owner), mut material) in &mut parts {
        let Ok(bot) = bots.get(owner) else {
            continue;
        };
        let slot = if session.mode.teams() {
            bot.team
        } else {
            2 + bot.index % 6
        };
        let want = &kit.colours[slot];
        if material.0 != *want {
            material.0 = want.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The clip numbers follow the order in the file.
    #[test]
    fn the_clips_are_in_the_file_in_this_order() {
        let glb = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/models/characters/sentinel.glb"
        ))
        .unwrap();
        let text = String::from_utf8_lossy(&glb);
        let list = &text[text.find("\"animations\"").unwrap()..];
        let names = [
            "idle",
            "walk",
            "run",
            "crouch",
            "crouchwalk",
            "slide",
            "air",
            "climb",
            "wall-left",
            "wall-right",
            "death",
            "glide",
        ];
        assert_eq!(names.len(), CLIPS);
        let mut last = 0;
        for name in names {
            let at = list.find(&format!("\"name\":\"{name}\"")).expect(name);
            assert!(at > last, "{name} is out of order");
            last = at;
        }
    }
    #[test]
    fn every_pose_has_its_clip() {
        use fiveplay_net::pose;
        assert_eq!(clip_for(false, false, pose::AIR, 9.), DEATH);
        assert_eq!(clip_for(true, true, pose::STAND, 0.), CLIMB);
        assert_eq!(clip_for(true, false, pose::CROUCH, 0.), CROUCH);
        assert_eq!(clip_for(true, false, pose::CROUCH, 3.), CROUCH_WALK);
        assert_eq!(clip_for(true, false, pose::RELOADING, 9.), RUN);
        assert_eq!(clip_for(true, false, pose::WALL_LEFT, 9.), WALL_LEFT);
        assert_eq!(clip_for(true, false, pose::GLIDE, 9.), GLIDE);
    }
}
