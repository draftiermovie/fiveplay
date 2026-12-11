//! The Kenney Sentinel avatar for remote players and offline bots.
use crate::{
    combat::Bot,
    game::Session,
    models::{Model, Models},
};
use bevy::{
    asset::UntypedAssetId,
    gltf::{Gltf, GltfAssetLabel},
    prelude::*,
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use std::{
    f32::consts::{FRAC_PI_2, PI},
    time::Duration,
};

const SENTINEL: &str = "models/characters/sentinel.glb";
const POSE_SCALE: Vec3 = Vec3::new(0.54, 0.69, 0.64);

#[derive(Component)]
struct AvatarOwner(Entity);

#[derive(Component)]
pub struct AvatarAnimation {
    owner: Entity,
    clip: usize,
}

#[derive(Component)]
pub struct AimArm(Entity);

#[derive(Component)]
pub struct Paint(Entity);

#[derive(Resource)]
pub struct SoldierKit {
    source: Handle<Gltf>,
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    clips: [AnimationNodeIndex; 3],
    box_mesh: Handle<Mesh>,
    sphere: Handle<Mesh>,
    forearm: Handle<Mesh>,
    fabric: Handle<StandardMaterial>,
    glove: Handle<StandardMaterial>,
    cuff: Handle<StandardMaterial>,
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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (graph, clips) = AnimationGraph::from_clips(
        [0, 1, 2].map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(SENTINEL))),
    );
    let mut flat = |r, g, b, roughness| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: roughness,
            ..default()
        })
    };
    let fabric = flat(0.18, 0.19, 0.22, 0.9);
    let glove = flat(0.07, 0.08, 0.09, 0.8);
    let cuff = flat(0.51, 0.14, 0.13, 0.62);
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
        clips: [clips[0], clips[1], clips[2]],
        box_mesh: meshes.add(Cuboid::new(1., 1., 1.)),
        sphere: meshes.add(Sphere::new(1.).mesh().uv(16, 10)),
        forearm: meshes.add(Capsule3d::new(0.05, 0.2)),
        fabric,
        glove,
        cuff,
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
            Transform::from_rotation(Quat::from_rotation_y(PI)).with_scale(POSE_SCALE),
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
        match names.get(child).map(Name::as_str) {
            Ok("arm-right") => {
                commands
                    .entity(child)
                    .insert(AimArm(owner))
                    .with_children(|arm| {
                        arm.spawn((
                            Transform::from_xyz(-0.18, -0.70, -0.11)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(0.56)),
                            Visibility::Inherited,
                        ))
                        .with_children(|gun| models.add(gun, Model::Blaster));
                    });
            }
            Ok("arm-left") => {
                commands.entity(child).insert(AimArm(owner));
            }
            Ok("torso") => {
                commands.entity(child).with_children(|torso| {
                    // The suit keeps its textures. Small front and rear bars
                    // carry the existing team and free-for-all colours.
                    for side in [-1., 1.] {
                        torso.spawn((
                            Paint(owner),
                            Mesh3d(kit.box_mesh.clone()),
                            MeshMaterial3d(kit.colours[1].clone()),
                            Transform::from_xyz(0., 0.92, side * 0.305)
                                .with_scale(Vec3::new(0.36, 0.085, 0.024)),
                        ));
                    }
                });
            }
            _ => {}
        }
    }
}

fn limb(from: Vec3, to: Vec3) -> Transform {
    let d = to - from;
    Transform::from_translation((from + to) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()))
}

/// First-person gloves and sleeves match the Sentinel suit.
pub fn view_arms(parent: &mut ChildSpawnerCommands, kit: &SoldierKit) {
    let arms = [
        (Vec3::new(0.1, -0.1, -0.05), Vec3::new(0.3, -0.27, 0.34)),
        (Vec3::new(0.0, -0.07, -0.36), Vec3::new(-0.3, -0.28, 0.08)),
    ];
    for (hand, elbow) in arms {
        let along = (elbow - hand).normalize();
        let length = hand.distance(elbow);
        parent.spawn((
            Mesh3d(kit.forearm.clone()),
            MeshMaterial3d(kit.fabric.clone()),
            limb(hand + along * 0.03, elbow).with_scale(Vec3::new(0.9, length / 0.3, 0.9)),
        ));
        let cuff = hand + along * 0.09;
        parent.spawn((
            Mesh3d(kit.box_mesh.clone()),
            MeshMaterial3d(kit.cuff.clone()),
            limb(cuff, cuff + along * 0.06).with_scale(Vec3::new(0.105, 0.06, 0.105)),
        ));
        parent.spawn((
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.glove.clone()),
            Transform::from_translation(hand).with_scale(Vec3::new(0.045, 0.04, 0.06)),
        ));
    }
}

pub fn animate(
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
        let clip = if speed > 6. {
            2
        } else if speed > 0.5 {
            1
        } else {
            0
        };
        if avatar.clip != clip {
            transitions
                .play(&mut animation, kit.clips[clip], Duration::from_millis(120))
                .repeat();
            avatar.clip = clip;
        }
    }
    for (&AimArm(owner), mut transform) in &mut arms {
        if let Ok(bot) = bots.get(owner) {
            let pitch = -FRAC_PI_2 - bot.aim_pitch * 0.8 - bot.kick * 0.55;
            transform.rotation = Quat::from_rotation_x(pitch);
        }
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
