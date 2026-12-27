use crate::{
    combat::Bot,
    game::*,
    models::{Model, Models},
    player::Player,
};
use avian3d::prelude::*;
use bevy::prelude::*;
use fiveplay_net::arena::{Paint, foundry_blocks as shared_foundry_blocks, range_blocks};
/// Build steps on the loading screen: arena, bots, settle.
pub const STAGES: usize = 3;
#[derive(Resource, Default)]
pub struct BuildProgress {
    pub done: usize,
    pub total: usize,
    pub built: usize,
    pub ready_for: f32,
}
/// The map whose geometry currently exists in the world.
#[derive(Resource, Default)]
pub struct LoadedMap(pub Option<Map>);
/// Everything belonging to one map; despawned when the map changes.
#[derive(Component)]
pub struct MapPiece;
/// Slowly moving scenery (Skyreach clouds).
#[derive(Component)]
pub struct Drift(pub f32);
/// Patrol drones circling high above Skyreach: (radius, height, speed, phase).
#[derive(Component)]
pub struct Orbit(f32, f32, f32, f32);
#[derive(Component)]
pub struct ArenaCamera;
#[derive(Component)]
pub struct Sun;
#[derive(Resource)]
pub struct Palette {
    pub floor: Handle<StandardMaterial>,
    pub wall: Handle<StandardMaterial>,
    pub blue: Handle<StandardMaterial>,
    pub orange: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    /// Foundry: concrete, container paints, hazard yellow and lamp strips.
    pub concrete: Handle<StandardMaterial>,
    pub rust: Handle<StandardMaterial>,
    pub teal: Handle<StandardMaterial>,
    pub hazard: Handle<StandardMaterial>,
    pub lamp: Handle<StandardMaterial>,
    /// Timberline: forest floor, bark and weathered stone.
    pub earth: Handle<StandardMaterial>,
    pub bark: Handle<StandardMaterial>,
    pub stone: Handle<StandardMaterial>,
}
pub fn setup(
    mut commands: Commands,
    mut mats: ResMut<Assets<StandardMaterial>>,
    settings: Res<Settings>,
) {
    let palette = Palette {
        floor: mats.add(Color::srgb(0.055, 0.068, 0.085)),
        wall: mats.add(Color::srgb(0.16, 0.19, 0.23)),
        blue: mats.add(StandardMaterial {
            base_color: Color::srgb(0.02, 0.5, 0.9),
            emissive: LinearRgba::rgb(0., 2., 5.),
            ..default()
        }),
        orange: mats.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.18, 0.07),
            emissive: LinearRgba::rgb(2., 0.1, 0.),
            ..default()
        }),
        metal: mats.add(Color::srgb(0.035, 0.045, 0.06)),
        concrete: mats.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.3, 0.31),
            perceptual_roughness: 0.95,
            ..default()
        }),
        rust: mats.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.16, 0.07),
            perceptual_roughness: 0.8,
            ..default()
        }),
        teal: mats.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.38, 0.42),
            perceptual_roughness: 0.8,
            ..default()
        }),
        hazard: mats.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.75, 0.08),
            perceptual_roughness: 0.7,
            ..default()
        }),
        lamp: mats.add(StandardMaterial {
            base_color: Color::srgb(1., 0.62, 0.25),
            emissive: LinearRgba::rgb(6., 2.6, 0.6),
            ..default()
        }),
        earth: mats.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.34, 0.14),
            perceptual_roughness: 0.95,
            ..default()
        }),
        bark: mats.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.19, 0.11),
            perceptual_roughness: 0.9,
            ..default()
        }),
        stone: mats.add(StandardMaterial {
            base_color: Color::srgb(0.44, 0.42, 0.39),
            perceptual_roughness: 0.92,
            ..default()
        }),
    };
    commands.insert_resource(palette);
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(26., 20., 26.).looking_at(Vec3::ZERO, Vec3::Y),
        ArenaCamera,
        SpatialListener::new(crate::audio::EAR_GAP),
    ));
    commands.spawn((
        Sun,
        DirectionalLight {
            illuminance: 6500.,
            shadow_maps_enabled: settings.shadows,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.5, 0.)),
    ));
    commands.spawn((Player::default(), Transform::from_xyz(0., 1., 14.)));
}
/// A visible, collidable box (Sector 05 geometry).
pub fn solid(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos),
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
        MapPiece,
    ));
}
/// An invisible collision box.
fn barrier(commands: &mut Commands, center: Vec3, size: Vec3, yaw: f32) {
    commands.spawn((
        Transform::from_translation(center).with_rotation(Quat::from_rotation_y(yaw)),
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
        MapPiece,
    ));
}
/// A model placed on the ground at `pos` (its bottom centre), without collision.
fn prop(
    commands: &mut Commands,
    models: &Models,
    model: Model,
    pos: Vec3,
    yaw: f32,
    scale: Vec3,
) -> Entity {
    commands
        .spawn((
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            MapPiece,
        ))
        .with_children(|p| {
            p.spawn((Transform::from_scale(scale), Visibility::default()))
                .with_children(|p| models.add(p, model));
        })
        .id()
}
/// A piece of an indoor map's shell: like `prop`, but casts no shadow.
fn shell(commands: &mut Commands, models: &Models, model: Model, pos: Vec3, yaw: f32, scale: Vec3) {
    commands
        .spawn((
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(scale),
            Visibility::default(),
            MapPiece,
        ))
        .with_children(|p| models.add_unshadowed(p, model));
}
/// A model with a matching box collider.
fn block(commands: &mut Commands, models: &Models, model: Model, pos: Vec3, yaw: f32, scale: f32) {
    prop(commands, models, model, pos, yaw, Vec3::splat(scale));
    let size = model.size() * scale;
    barrier(commands, pos + Vec3::Y * size.y * 0.5, size, yaw);
}
/// Draw a model at the dimensions of a fixed play-space box.
fn fit_model(commands: &mut Commands, models: &Models, model: Model, centre: Vec3, size: Vec3) {
    prop(
        commands,
        models,
        model,
        centre - Vec3::Y * size.y * 0.5,
        0.,
        size / model.size(),
    );
}
/// The same for a model that lies along X: turned for boxes longer in Z.
fn fit_along(commands: &mut Commands, models: &Models, model: Model, centre: Vec3, size: Vec3) {
    let across = size.z > size.x;
    prop(
        commands,
        models,
        model,
        centre - Vec3::Y * size.y * 0.5,
        if across {
            std::f32::consts::FRAC_PI_2
        } else {
            0.
        },
        if across {
            Vec3::new(size.z, size.y, size.x)
        } else {
            size
        } / model.size(),
    );
}

fn sector05(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
) {
    use std::f32::consts::{FRAC_PI_2, PI};

    solid(
        commands,
        meshes,
        palette.floor.clone(),
        Vec3::new(0., -0.5, 0.),
        Vec3::new(60., 1., 60.),
    );
    for (p, s) in [
        (Vec3::new(0., 3., -30.), Vec3::new(60., 6., 1.)),
        (Vec3::new(0., 3., 30.), Vec3::new(60., 6., 1.)),
        (Vec3::new(-30., 3., 0.), Vec3::new(1., 6., 60.)),
        (Vec3::new(30., 3., 0.), Vec3::new(1., 6., 60.)),
    ] {
        solid(commands, meshes, palette.wall.clone(), p, s);
    }
    // The station kit dresses the original wall and floor collision planes.
    if models.available(Model::SectorWall) {
        for side in [-1., 1.] {
            for index in 0..12 {
                let lane = -27.5 + index as f32 * 5.;
                let edge = side * 29.42;
                prop(
                    commands,
                    models,
                    Model::SectorWall,
                    Vec3::new(edge, 0.65, lane),
                    if side > 0. { PI } else { 0. },
                    Vec3::new(1.4, 6., 5.),
                );
                prop(
                    commands,
                    models,
                    Model::SectorWall,
                    Vec3::new(lane, 0.65, edge),
                    side * FRAC_PI_2,
                    Vec3::new(1.4, 6., 5.),
                );
            }
        }
    }
    if models.available(Model::SectorDeck) {
        for lane in [-18., 0., 18.] {
            for index in 0..12 {
                prop(
                    commands,
                    models,
                    Model::SectorDeck,
                    Vec3::new(lane, -0.094, -27.5 + index as f32 * 5.),
                    0.,
                    Vec3::new(2.2, 1., 2.5),
                );
            }
        }
    }
    let cargo = models.available(Model::SectorCrate);
    for side in [-1., 1.] {
        for z in [-18., -6., 6., 18.] {
            let centre = Vec3::new(side * 13., 1.8, z);
            let size = Vec3::new(5., 3.6, 5.);
            if cargo {
                barrier(commands, centre, size, 0.);
                fit_model(commands, models, Model::SectorCrate, centre, size);
            } else {
                solid(commands, meshes, palette.wall.clone(), centre, size);
            }
            solid(
                commands,
                meshes,
                palette.blue.clone(),
                Vec3::new(side * 13., 3.65, z),
                Vec3::new(5.1, 0.1, 5.1),
            );
        }
    }
    for x in [-5., 5.] {
        let centre = Vec3::new(x, 1.1, 0.);
        let size = Vec3::new(3., 2.2, 9.);
        if cargo {
            barrier(commands, centre, size, 0.);
            for z in [-3., 0., 3.] {
                fit_model(
                    commands,
                    models,
                    Model::SectorCrate,
                    Vec3::new(x, 1.1, z),
                    Vec3::new(3., 2.2, 3.),
                );
            }
        } else {
            solid(commands, meshes, palette.metal.clone(), centre, size);
        }
    }
    for z in [-24., 24.] {
        solid(
            commands,
            meshes,
            palette.blue.clone(),
            Vec3::new(0., 0.02, z),
            Vec3::new(55., 0.04, 0.15),
        );
    }
    for (centre, size) in fiveplay_net::arena::low_passages() {
        let centre = Vec3::from(centre);
        let size = Vec3::from(size);
        if size.x > size.y && models.available(Model::SectorRoof) {
            barrier(commands, centre, size, 0.);
            for z in [-1., 0., 1.] {
                fit_model(
                    commands,
                    models,
                    Model::SectorRoof,
                    centre + Vec3::Z * z,
                    Vec3::new(size.x, size.y, 1.),
                );
            }
        } else {
            solid(commands, meshes, palette.metal.clone(), centre, size);
        }
    }
    if models.available(Model::SectorGenerator) {
        for x in [-18., 18.] {
            for side in [-1., 1.] {
                prop(
                    commands,
                    models,
                    Model::SectorGenerator,
                    Vec3::new(x, 0., side * 35.),
                    if side > 0. { PI } else { 0. },
                    Vec3::splat(18.),
                );
            }
        }
    }
    for x in [-24., 24.] {
        commands.spawn((
            PointLight {
                color: Color::srgb(0.1, 0.5, 1.),
                intensity: 500000.,
                range: 35.,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(x, 5., 0.),
            MapPiece,
        ));
    }
}
/// Open-air grass arena: a raised central hill, low and high walls for cover
/// and two-step sniper perches on the flanks. Kit models are scaled ×2 so a
/// low wall is chest-high cover and each platform step is jumpable (1 m).
fn skyreach(commands: &mut Commands, meshes: &mut Assets<Mesh>, models: &Models) {
    use std::f32::consts::FRAC_PI_2;
    const S: f32 = 2.;
    // Ground: a 6×6 grid of large grass platforms, top surface at y = 0.
    let tile = Model::PlatformLargeGrass.size().x * S;
    for i in 0..6 {
        for j in 0..6 {
            let x = (i as f32 - 2.5) * tile;
            let z = (j as f32 - 2.5) * tile;
            prop(
                commands,
                models,
                Model::GroundTile,
                Vec3::new(x, -1., z),
                0.,
                Vec3::splat(S),
            );
        }
    }
    barrier(
        commands,
        Vec3::new(0., -0.5, 0.),
        Vec3::new(tile * 6., 1., tile * 6.),
        0.,
    );
    // The tiles have bevelled edges; a slab just below their tops fills the
    // seams so the sky never shows through the floor.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(tile * 6., 0.2, tile * 6.))),
        MeshMaterial3d(models.material("grass")),
        Transform::from_xyz(0., -0.112, 0.),
        MapPiece,
    ));
    // Perimeter: high walls with a tall invisible barrier behind them so the
    // arena cannot be left by jumping from cover.
    let wall = Model::WallHigh.size().x * S;
    for k in 0..20 {
        let t = -30. + wall * 0.5 + k as f32 * wall;
        for side in [-1., 1.] {
            let edge = side * 30.2;
            prop(
                commands,
                models,
                Model::WallHigh,
                Vec3::new(t, 0., edge),
                0.,
                Vec3::splat(S),
            );
            prop(
                commands,
                models,
                Model::WallHigh,
                Vec3::new(edge, 0., t),
                FRAC_PI_2,
                Vec3::splat(S),
            );
        }
    }
    for side in [-1., 1.] {
        barrier(
            commands,
            Vec3::new(0., 10., side * 30.2),
            Vec3::new(62., 20., 1.4),
            0.,
        );
        barrier(
            commands,
            Vec3::new(side * 30.2, 10., 0.),
            Vec3::new(1.4, 20., 62.),
            0.,
        );
    }
    for (model, pos, yaw, scale) in skyreach_blocks() {
        block(commands, models, model, pos, yaw, scale);
    }
    skyreach_rim(commands, models);
    // Decoration: grass tufts on open ground and drifting clouds overhead.
    let mut seed = 0x5eed_u32;
    let mut rand = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut placed = 0;
    while placed < 90 {
        let x = rand() * 56. - 28.;
        let z = rand() * 56. - 28.;
        let yaw = rand() * std::f32::consts::TAU;
        let size = 1.6 + rand() * 0.8;
        if x.abs() < 6. && z.abs() < 6. {
            continue;
        }
        let model = if placed % 3 == 0 {
            Model::Grass
        } else {
            Model::GrassSmall
        };
        prop(
            commands,
            models,
            model,
            Vec3::new(x, 0., z),
            yaw,
            Vec3::splat(size),
        );
        placed += 1;
    }
    for i in 0..16 {
        let angle = i as f32 / 16. * std::f32::consts::TAU + rand();
        let radius = 38. + rand() * 30.;
        let pos = Vec3::new(
            angle.cos() * radius,
            14. + rand() * 12.,
            angle.sin() * radius,
        );
        let scale = Vec3::new(7. + rand() * 7., 2.5 + rand() * 2.5, 5. + rand() * 5.);
        let cloud = prop(commands, models, Model::Cloud, pos, rand() * 3., scale);
        commands.entity(cloud).insert(Drift(0.6 + rand() * 0.8));
    }
    for k in 0..3 {
        let orbit = Orbit(
            18. + k as f32 * 9.,
            9. + k as f32 * 2.5,
            0.12 - k as f32 * 0.025,
            k as f32 * 2.1,
        );
        let drone = prop(
            commands,
            models,
            Model::EnemyFlying,
            Vec3::new(orbit.0, orbit.1, 0.),
            0.,
            Vec3::splat(2.2),
        );
        commands.entity(drone).insert(orbit);
    }
}

/// Skyreach's collidable pieces: (model, base position, yaw, scale). Each
/// gets a box collider of the model's size (see `block`); the server's copy
/// of this cover (`fiveplay_net::arena::spawn_cover`) must match, which a
/// test checks.
fn skyreach_blocks() -> Vec<(Model, Vec3, f32, f32)> {
    use std::f32::consts::FRAC_PI_2;
    const S: f32 = 2.;
    // Central hill: a large platform (top 1 m) with a small one on top (2 m).
    let mut blocks = vec![
        (Model::PlatformLargeGrass, Vec3::ZERO, 0., S),
        (Model::Platform, Vec3::Y, 0., S),
    ];
    // Low cover around the hill and along the lanes.
    for (x, z, yaw) in [
        (0., 13., 0.),
        (0., -13., 0.),
        (13., 0., FRAC_PI_2),
        (-13., 0., FRAC_PI_2),
        (8., 20., 0.),
        (-8., 20., 0.),
        (8., -20., 0.),
        (-8., -20., 0.),
    ] {
        blocks.push((Model::WallLow, Vec3::new(x, 0., z), yaw, S));
    }
    for sx in [-1., 1.] {
        for sz in [-1., 1.] {
            // High-wall corners: two pieces forming an L in each quadrant.
            blocks.push((Model::WallHigh, Vec3::new(sx * 12., 0., sz * 10.5), 0., S));
            blocks.push((
                Model::WallHigh,
                Vec3::new(sx * 12.8, 0., sz * 12.7),
                FRAC_PI_2,
                S,
            ));
            // Flank perches: platform (1 m) topped with a smaller one
            // (1.5 m), leaving a 1 m ledge all round so they can be climbed
            // step by step.
            let base = Vec3::new(sx * 22., 0., sz * 10.);
            blocks.push((Model::Platform, base, 0., S));
            blocks.push((Model::Platform, base + Vec3::Y, 0., 1.));
        }
    }
    blocks
}
/// Cliff faces and vegetation frame the playable platform from beyond its walls.
fn skyreach_rim(commands: &mut Commands, models: &Models) {
    use std::f32::consts::FRAC_PI_2;

    let cliffs = models.available(Model::SkyCliff);
    for face in 0..4 {
        let yaw = face as f32 * FRAC_PI_2;
        let rotation = Quat::from_rotation_y(yaw);
        for index in 0..7 {
            let lane = (index as f32 - 3.) * 9.1;
            let ledge = rotation * Vec3::new(lane, -0.7, 33.4);
            if cliffs {
                let depth = 8. + ((index + face) % 4) as f32 * 1.6;
                prop(
                    commands,
                    models,
                    Model::SkyCliff,
                    ledge - Vec3::Y * depth,
                    yaw,
                    Vec3::new(9.15, depth, 8.8),
                );
            }
            let tree = if (face + index) % 3 == 0 {
                Model::SkyTree
            } else {
                Model::SkyPine
            };
            if cliffs && models.available(tree) {
                let scale = 2.2 + ((face * 2 + index) % 5) as f32 * 0.32;
                prop(
                    commands,
                    models,
                    tree,
                    ledge + rotation * Vec3::new(-1.2, 0., 1.7),
                    yaw + index as f32 * 0.71,
                    Vec3::splat(scale),
                );
            }
            if cliffs && index % 2 == 0 && models.available(Model::SkyRocks) {
                prop(
                    commands,
                    models,
                    Model::SkyRocks,
                    ledge + rotation * Vec3::new(2.8, 0., 2.4),
                    yaw + 0.6,
                    Vec3::splat(3.5),
                );
            }
        }
    }
}

#[cfg(test)]
fn foundry_blocks() -> impl Iterator<Item = (Vec3, Vec3, Paint)> {
    shared_foundry_blocks()
        .into_iter()
        .map(|(centre, size, paint)| (Vec3::from(centre), Vec3::from(size), paint))
}
/// The model that stands for a painted box, going by its shape.
fn dressing(size: Vec3, paint: Paint) -> Option<Model> {
    let (long, short) = (size.x.max(size.z), size.x.min(size.z));
    if size.y < 0.5 || long > 20. {
        return None;
    }
    match paint {
        Paint::Hazard if short < 0.5 => Some(Model::YardBarricade),
        Paint::Hazard => Some(Model::CrateHazard),
        Paint::Rust if size.y > 2.5 => Some(Model::ContainerRust),
        Paint::Teal if size.y > 2.5 => Some(Model::ContainerTeal),
        Paint::Rust => Some(Model::CrateRust),
        Paint::Teal => Some(Model::CrateTeal),
        Paint::Wall => Some(Model::YardPillar),
        Paint::Metal if short >= 3. => Some(Model::YardDeck),
        _ => None,
    }
}
/// Boxes from a shared layout, each as its model or in its paint.
fn painted(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
    blocks: impl IntoIterator<Item = ([f32; 3], [f32; 3], Paint)>,
) {
    for (pos, size, paint) in blocks {
        let (centre, bounds) = (Vec3::from(pos), Vec3::from(size));
        if let Some(model) = dressing(bounds, paint).filter(|m| models.available(*m)) {
            barrier(commands, centre, bounds, 0.);
            fit_along(commands, models, model, centre, bounds);
            continue;
        }
        let material = match paint {
            Paint::Concrete => palette.concrete.clone(),
            Paint::Wall => palette.wall.clone(),
            Paint::Metal => palette.metal.clone(),
            Paint::Rust => palette.rust.clone(),
            Paint::Teal => palette.teal.clone(),
            Paint::Hazard => palette.hazard.clone(),
            Paint::Lamp => palette.lamp.clone(),
        };
        if bounds.y < PAINTED {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(bounds))),
                MeshMaterial3d(material),
                Transform::from_translation(centre),
                MapPiece,
            ));
            continue;
        }
        solid(commands, meshes, material, centre, bounds);
    }
}
/// Lines this thin (m) are paint on the floor, not something to trip over.
const PAINTED: f32 = 0.1;
/// Dusk-lit container yard: a furnace deck in the middle, raised gantries at
/// both ends, containers and pillars for cover.
fn foundry(commands: &mut Commands, meshes: &mut Assets<Mesh>, palette: &Palette, models: &Models) {
    painted(commands, meshes, palette, models, shared_foundry_blocks());
    // Smokestacks outside the walls, seen from the yard and the menu camera.
    for (x, z) in [(-38., -18.), (38., 20.), (-24., 40.), (22., -40.)] {
        prop(
            commands,
            models,
            Model::Smokestack,
            Vec3::new(x, 0., z),
            0.,
            Vec3::ONE,
        );
    }
    // Warm work lights over the gantries and the furnace deck.
    for (pos, intensity, range) in [
        (Vec3::new(0., 6., 24.), 400000., 26.),
        (Vec3::new(0., 6., -24.), 400000., 26.),
        (Vec3::new(0., 5., 0.), 600000., 22.),
        (Vec3::new(24., 5., 0.), 300000., 18.),
        (Vec3::new(-24., 5., 0.), 300000., 18.),
    ] {
        commands.spawn((
            PointLight {
                color: Color::srgb(1., 0.62, 0.3),
                intensity,
                range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(pos),
            MapPiece,
        ));
    }
}
/// Woodland clearing at golden hour, from the shared layout
/// (`fiveplay_net::arena::timberline_blocks`): a rock outcrop in the middle,
/// stone ridges at the ends, pines, boulders and logs, ringed by cliffs and
/// forest.
fn timberline(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
) {
    use fiveplay_net::arena::{Ground, timberline_blocks};
    let pines = models.available(Model::SkyPine);
    let rocks = models.available(Model::SkyRocks);
    let cliffs = models.available(Model::SkyCliff);
    let mut tree = 0;
    for (centre, size, ground) in timberline_blocks() {
        let (centre, size) = (Vec3::from(centre), Vec3::from(size));
        match ground {
            Ground::Earth => solid(commands, meshes, palette.earth.clone(), centre, size),
            Ground::Stone if models.available(Model::StoneBlock) => {
                barrier(commands, centre, size, 0.);
                fit_model(commands, models, Model::StoneBlock, centre, size);
            }
            Ground::Stone => solid(commands, meshes, palette.stone.clone(), centre, size),
            Ground::Log if models.available(Model::Log) => {
                barrier(commands, centre, size, 0.);
                fit_along(commands, models, Model::Log, centre, size);
            }
            Ground::Log => solid(commands, meshes, palette.bark.clone(), centre, size),
            Ground::Boulder if rocks => {
                barrier(commands, centre, size, 0.);
                fit_model(commands, models, Model::SkyRocks, centre, size);
            }
            Ground::Boulder => solid(commands, meshes, palette.stone.clone(), centre, size),
            Ground::Trunk => {
                // The trunk box blocks; the pine drawn around it is taller.
                barrier(commands, centre, size, 0.);
                let base = centre - Vec3::Y * size.y * 0.5;
                if pines {
                    let model = if tree % 3 == 1 {
                        Model::SkyTree
                    } else {
                        Model::SkyPine
                    };
                    let scale = 3.4 + (tree % 4) as f32 * 0.3;
                    prop(
                        commands,
                        models,
                        model,
                        base,
                        tree as f32 * 1.3,
                        Vec3::splat(scale),
                    );
                } else {
                    solid(
                        commands,
                        meshes,
                        palette.bark.clone(),
                        centre,
                        Vec3::new(0.6, size.y, 0.6),
                    );
                }
                tree += 1;
            }
            Ground::Cliff => {
                // A tall invisible wall, so the clearing cannot be left by
                // jumping from a rock, dressed with cliff faces.
                barrier(commands, centre + Vec3::Y * 7., size + Vec3::Y * 14., 0.);
                if !cliffs {
                    solid(commands, meshes, palette.stone.clone(), centre, size);
                }
            }
        }
    }
    if cliffs {
        use std::f32::consts::FRAC_PI_2;
        for face in 0..4 {
            let rotation = Quat::from_rotation_y(face as f32 * FRAC_PI_2);
            for index in 0..7 {
                let lane = (index as f32 - 3.) * 9.1;
                let height = 6. + ((index + face) % 3) as f32 * 1.5;
                let pos = rotation * Vec3::new(lane, -0.1, 31.35);
                prop(
                    commands,
                    models,
                    Model::SkyCliff,
                    pos,
                    face as f32 * FRAC_PI_2,
                    Vec3::new(9.15, height, 3.),
                );
            }
        }
    }
    // A ring of forest beyond the cliffs, seen from the arena and the menu.
    if pines {
        for k in 0..36 {
            let angle = k as f32 / 36. * std::f32::consts::TAU;
            let radius = 37. + (k * 7 % 5) as f32 * 1.6;
            let pos = Vec3::new(
                angle.cos() * radius,
                4. + (k % 3) as f32,
                angle.sin() * radius,
            );
            let model = if k % 4 == 0 {
                Model::SkyTree
            } else {
                Model::SkyPine
            };
            prop(
                commands,
                models,
                model,
                pos,
                k as f32,
                Vec3::splat(5. + (k % 5) as f32 * 0.6),
            );
        }
    }
    // Grass tufts on the open floor (no collision).
    if models.available(Model::Grass) {
        let mut seed = 0x7135_u32;
        let mut rand = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        for _ in 0..70 {
            let (x, z) = (rand() * 56. - 28., rand() * 56. - 28.);
            if x.abs() < 6. && z.abs() < 6. {
                continue;
            }
            let model = if rand() < 0.4 {
                Model::Grass
            } else {
                Model::GrassSmall
            };
            prop(
                commands,
                models,
                model,
                Vec3::new(x, 0., z),
                rand() * 6.,
                Vec3::splat(1.6 + rand()),
            );
        }
    }
}
/// A polar station at night, from the shared layout
/// (`fiveplay_net::arena::glacier_blocks`), ringed by the glacier's walls,
/// with snowy pines, a radar dome and northern lights beyond them.
fn glacier(commands: &mut Commands, meshes: &mut Assets<Mesh>, palette: &Palette, models: &Models) {
    use fiveplay_net::arena::{Frost, glacier_blocks};
    use std::f32::consts::{FRAC_PI_2, TAU};
    for (centre, size, frost) in glacier_blocks() {
        let (centre, size) = (Vec3::from(centre), Vec3::from(size));
        let (model, paint) = match frost {
            Frost::Snow => {
                solid(commands, meshes, models.material("snow"), centre, size);
                continue;
            }
            Frost::Cliff => {
                // Too tall to leave the arena from a roof.
                barrier(commands, centre + Vec3::Y * 7., size + Vec3::Y * 14., 0.);
                continue;
            }
            Frost::Mast => {
                barrier(commands, centre, size, 0.);
                let foot = centre - Vec3::Y * size.y * 0.5;
                prop(commands, models, Model::IceMast, foot, 0.4, Vec3::ONE);
                continue;
            }
            Frost::Pad => (Model::IcePad, &palette.metal),
            Frost::Cabin => (Model::IceCabin, &palette.wall),
            Frost::Crate => (Model::CrateHazard, &palette.hazard),
            Frost::Tank => (Model::IceTank, &palette.metal),
            Frost::Ice => (Model::IceRock, &palette.stone),
            Frost::Ridge => (Model::SnowRidge, &palette.stone),
        };
        if models.available(model) {
            barrier(commands, centre, size, 0.);
            fit_along(commands, models, model, centre, size);
        } else {
            solid(commands, meshes, paint.clone(), centre, size);
        }
    }
    // Snow on under the walls, whose feet are uneven.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(72., 0.5, 72.))),
        MeshMaterial3d(models.material("snow")),
        Transform::from_xyz(0., -0.27, 0.),
        MapPiece,
    ));
    for face in 0..4 {
        let yaw = face as f32 * FRAC_PI_2;
        let rotation = Quat::from_rotation_y(yaw);
        for index in 0..7 {
            let lane = (index as f32 - 3.) * 9.1;
            let height = 7. + ((index * 3 + face) % 4) as f32 * 1.4;
            prop(
                commands,
                models,
                Model::IceCliff,
                rotation * Vec3::new(lane, -0.1, 31.6),
                yaw,
                Vec3::new(9.15, height, 3.4),
            );
        }
    }
    for k in 0..30 {
        let angle = k as f32 / 30. * TAU;
        let radius = 39. + (k * 7 % 5) as f32 * 1.8;
        prop(
            commands,
            models,
            Model::SnowPine,
            Vec3::new(
                angle.cos() * radius,
                4.5 + (k % 3) as f32,
                angle.sin() * radius,
            ),
            k as f32,
            Vec3::splat(4.4 + (k % 5) as f32 * 0.7),
        );
    }
    for (x, z) in [(-46., -34.), (44., 40.)] {
        prop(
            commands,
            models,
            Model::RadarDome,
            Vec3::new(x, 3., z),
            0.3,
            Vec3::splat(1.25),
        );
    }
    // Lamplight from the modules, and the pad's cooler glow.
    let warm = Color::srgb(1., 0.66, 0.34);
    for (pos, colour, intensity, range) in [
        (Vec3::new(-11., 2.6, 8.4), warm, 260_000., 15.),
        (Vec3::new(11., 2.6, -8.4), warm, 260_000., 15.),
        (Vec3::new(17., 2.6, 12.), warm, 260_000., 15.),
        (Vec3::new(-17., 2.6, -12.), warm, 260_000., 15.),
        (
            Vec3::new(0., 4., 0.),
            Color::srgb(0.5, 0.85, 1.),
            380_000.,
            18.,
        ),
    ] {
        commands.spawn((
            PointLight {
                color: colour,
                intensity,
                range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(pos),
            MapPiece,
        ));
    }
    commands.queue(northern_lights);
    // Snow in the air: flakes that drift around whoever is looking.
    let flake = meshes.add(Cuboid::new(0.035, 0.035, 0.035));
    for k in 0..FLAKES {
        commands.spawn((
            Flake(k as f32),
            Mesh3d(flake.clone()),
            MeshMaterial3d(models.material("cloud")),
            Transform::default(),
            bevy::light::NotShadowCaster,
            MapPiece,
        ));
    }
}
const FLAKES: usize = 140;
/// One snowflake of Glacier's air.
#[derive(Component)]
pub struct Flake(f32);
/// Keeps the snowflakes falling in a box around the camera.
pub fn snowfall(
    time: Res<Time>,
    camera: Single<&Transform, (With<ArenaCamera>, Without<Flake>)>,
    mut flakes: Query<(&Flake, &mut Transform)>,
) {
    const BOX: Vec3 = Vec3::new(26., 14., 26.);
    let t = time.elapsed_secs();
    for (&Flake(k), mut tr) in &mut flakes {
        let start = Vec3::new(k * 7.31, k * 3.77, k * 11.93);
        let drift = Vec3::new(
            t * 1.1 + (t * 0.7 + k).sin() * 0.5,
            -t * (1.1 + (k * 0.37).fract() * 0.7),
            t * 0.4 + (t * 0.9 + k * 1.7).cos() * 0.5,
        );
        // Wrapped, so the flakes stay put in the world as the camera moves.
        let local = (start + drift - camera.translation + BOX * 0.5).rem_euclid(BOX);
        tr.translation = camera.translation - BOX * 0.5 + local;
    }
}
/// Three glowing curtains high in the northern sky.
fn northern_lights(world: &mut World) {
    use bevy::{
        asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology,
    };
    const STEPS: usize = 48;
    let mut pieces = Vec::new();
    for (band, (radius, low, tall, from)) in [
        (95., 34., 26., 3.5_f32),
        (110., 44., 30., 4.1),
        (90., 38., 22., 0.6),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut points, mut colours, mut faces) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..=STEPS {
            let k = i as f32 / STEPS as f32;
            let angle = from + k * 1.9;
            let r = radius + (k * 17. + band as f32).sin() * 7. + (k * 41.).sin() * 2.5;
            let foot = low + (k * 9. + band as f32 * 2.).sin() * 4.;
            // Fades out at both ends and upwards, with bright folds.
            let light = (k * std::f32::consts::PI).sin() * (0.6 + 0.4 * (k * 37.).sin());
            for (height, alpha) in [(0., 0.), (0.16, 0.34), (0.5, 0.15), (1., 0.)] {
                points.push([angle.cos() * r, foot + height * tall, angle.sin() * r]);
                colours.push([
                    0.12 + 0.5 * height,
                    1. - 0.62 * height,
                    0.55 + 0.4 * height,
                    alpha * light,
                ]);
            }
            if i < STEPS {
                for row in 0..3 {
                    let a = (i * 4 + row) as u32;
                    faces.extend([a, a + 1, a + 4, a + 4, a + 1, a + 5]);
                }
            }
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(faces));
        pieces.push(world.resource_mut::<Assets<Mesh>>().add(mesh));
    }
    let glow = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Add,
            fog_enabled: false,
            ..default()
        });
    for mesh in pieces {
        world.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(glow.clone()),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            bevy::light::NotShadowCaster,
            crate::weather::AtNight,
            MapPiece,
        ));
    }
}
/// A city crossroads at nightfall, from the shared layout
/// (`fiveplay_net::arena::downtown_blocks`), closed in by street fronts with
/// the skyline behind them.
fn downtown(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
) {
    use fiveplay_net::arena::{Street, downtown_blocks};
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut cars = 0;
    for (centre, size, street) in downtown_blocks() {
        let (centre, size) = (Vec3::from(centre), Vec3::from(size));
        let foot = centre - Vec3::Y * size.y * 0.5;
        // Things on the other half of the map are turned around with it.
        let turned = if centre.z < 0. { PI } else { 0. };
        let (model, paint) = match street {
            Street::Asphalt => {
                solid(commands, meshes, models.material("asphalt"), centre, size);
                continue;
            }
            Street::Front => {
                // Too tall to leave the arena from a roof.
                barrier(commands, centre + Vec3::Y * 4., size + Vec3::Y * 8., 0.);
                continue;
            }
            Street::Lamp => {
                barrier(commands, centre, size, 0.);
                // The arm reaches over the street.
                let yaw = turned + FRAC_PI_2;
                prop(commands, models, Model::CityLamp, foot, yaw, Vec3::ONE);
                let over = foot + Quat::from_rotation_y(yaw) * Vec3::new(1.2, 5.4, 0.);
                glow(commands, over, Color::srgb(1., 0.74, 0.44), 1_500_000., 20.);
                continue;
            }
            Street::Signal => {
                barrier(commands, centre, size, 0.);
                prop(
                    commands,
                    models,
                    Model::CityLights,
                    foot,
                    turned + 0.8,
                    Vec3::ONE,
                );
                continue;
            }
            Street::Car => {
                cars += 1;
                // Each pair is a taxi and a red car.
                let model = if cars % 2 == 0 {
                    Model::CityTaxi
                } else {
                    Model::CityCar
                };
                (model, &palette.orange)
            }
            Street::Plaza => (Model::CityPlaza, &palette.concrete),
            Street::Shop => (Model::CityShop, &palette.wall),
            Street::Tower => (Model::CityTower, &palette.wall),
            Street::Bus => (Model::CityBus, &palette.metal),
            Street::Dumpster => (Model::CityDumpster, &palette.teal),
            Street::Barrier => (Model::CityBarrier, &palette.concrete),
            Street::Planter => (Model::CityPlanter, &palette.stone),
            Street::Fountain => (Model::CityFountain, &palette.stone),
            Street::Kiosk => (Model::CityKiosk, &palette.teal),
        };
        if models.available(model) {
            barrier(commands, centre, size, 0.);
            fit_along(commands, models, model, centre, size);
        } else {
            solid(commands, meshes, paint.clone(), centre, size);
        }
    }
    // Pavements and road paint: flat, just above the asphalt, no collision.
    let paving = models.material("paving");
    let paint = models.material("armour");
    let mut slab = |material: &Handle<StandardMaterial>, x: f32, z: f32, w: f32, d: f32, y: f32| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(w, 0.04, d))),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(x, y - 0.02, z),
            bevy::light::NotShadowCaster,
            MapPiece,
        ));
    };
    for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
        // The corners' pavements, and the strip along the fronts.
        slab(&paving, sx * 12.25, sz * 12.25, 11.5, 11.5, 0.03);
        for k in 0..2 {
            // Lane marks out to the edges.
            let far = 21. + k as f32 * 4.;
            slab(&paint, sx * 1.9, sz * far, 0.16, 2., 0.012);
            slab(&paint, sx * far, sz * 1.9, 2., 0.16, 0.012);
        }
    }
    for side in [-1., 1.] {
        slab(&paving, 0., side * 28.6, 60., 2.8, 0.03);
        slab(&paving, side * 28.6, 0., 2.8, 54.4, 0.03);
        // Zebra crossings where the streets meet the square.
        for k in 0..9 {
            let lane = (k as f32 - 4.) * 1.2;
            slab(&paint, lane, side * 8., 0.6, 2.2, 0.012);
            slab(&paint, side * 8., lane, 2.2, 0.6, 0.012);
        }
    }
    // The street fronts.
    for face in 0..4 {
        let yaw = face as f32 * FRAC_PI_2;
        let rotation = Quat::from_rotation_y(yaw);
        for index in 0..6 {
            let lane = (index as f32 - 2.5) * 10.4;
            let height = 11. + ((index * 5 + face * 2) % 4) as f32 * 1.6;
            let model = if (index + face) % 2 == 0 {
                Model::CityRowA
            } else {
                Model::CityRowB
            };
            prop(
                commands,
                models,
                model,
                rotation * Vec3::new(lane, 0., 31.5),
                yaw,
                Vec3::new(10.42, height, 3.2),
            );
        }
    }
    // The skyline.
    for k in 0..22 {
        let angle = k as f32 / 22. * TAU;
        let radius = 52. + (k * 7 % 5) as f32 * 7.;
        let width = 9. + (k * 3 % 4) as f32 * 1.5;
        let model = if k % 2 == 0 {
            Model::CitySkyscraperA
        } else {
            Model::CitySkyscraperB
        };
        prop(
            commands,
            models,
            model,
            Vec3::new(angle.cos() * radius, 0., angle.sin() * radius),
            k as f32 * 0.4,
            Vec3::new(width, 9. + (k * 5 % 7) as f32 * 1.9, width),
        );
    }
    // Neon over the shop doors, and the square's own light.
    let pink = Color::srgb(1., 0.3, 0.7);
    let blue = Color::srgb(0.3, 0.75, 1.);
    for side in [-1., 1.] {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z * side);
        glow(commands, at(-11.5, 2.4, 15.6), pink, 320_000., 13.);
        glow(commands, at(-11.5, 2.4, 8.4), blue, 320_000., 13.);
    }
    glow(commands, Vec3::new(0., 4.5, 0.), blue, 700_000., 18.);
}
/// Metro: the subway station under Downtown, from the same blocks as the
/// server (`fiveplay_net::arena::metro_blocks`), with tiled walls, tracks
/// that vanish into tunnels, and a ceiling (which hooks hold on to).
fn metro(commands: &mut Commands, meshes: &mut Assets<Mesh>, palette: &Palette, models: &Models) {
    use fiveplay_net::arena::{METRO_CEILING, Metro, metro_blocks};
    use std::f32::consts::FRAC_PI_2;
    for (centre, size, metro) in metro_blocks() {
        let (centre, size) = (Vec3::from(centre), Vec3::from(size));
        let (model, paint) = match metro {
            Metro::Floor => {
                solid(commands, meshes, models.material("paving"), centre, size);
                continue;
            }
            Metro::Wall => {
                barrier(commands, centre, size, 0.);
                continue;
            }
            Metro::Platform => (Model::MetroPlatform, &palette.concrete),
            Metro::Steps => (Model::MetroSteps, &palette.concrete),
            Metro::Train => (Model::MetroTrain, &palette.metal),
            Metro::Pillar => (Model::MetroPillar, &palette.wall),
            Metro::Kiosk => (Model::CityKiosk, &palette.teal),
            Metro::Bench => (Model::MetroBench, &palette.stone),
            Metro::Office => (Model::MetroOffice, &palette.wall),
            Metro::Gates => (Model::MetroGates, &palette.metal),
            Metro::Vending => (Model::MetroVending, &palette.teal),
            Metro::Cart => (Model::MetroCart, &palette.hazard),
            Metro::Barrier => (Model::CityBarrier, &palette.concrete),
        };
        if models.available(model) {
            barrier(commands, centre, size, 0.);
            fit_along(commands, models, model, centre, size);
        } else {
            solid(commands, meshes, paint.clone(), centre, size);
        }
    }
    // The tracks, on a darker bed.
    let bed = models.material("asphalt");
    for side in [-1., 1.] {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(3.4, 0.02, 60.))),
            MeshMaterial3d(bed.clone()),
            Transform::from_xyz(side * 8.2, 0.01, 0.),
            bevy::light::NotShadowCaster,
            MapPiece,
        ));
        for k in 0..15 {
            let at = Vec3::new(side * 8.2, 0., -28. + k as f32 * 4.);
            let scale = Vec3::new(4., 0.1, 2.6);
            prop(commands, models, Model::MetroTrack, at, FRAC_PI_2, scale);
        }
    }
    // The walls, with a tunnel where a track runs into one.
    for face in 0..4 {
        let yaw = face as f32 * FRAC_PI_2;
        let rotation = Quat::from_rotation_y(yaw);
        let mut stretch = |model, x: f32, width: f32, deep: f32| {
            let at = rotation * Vec3::new(x, 0., 30. - 0.05);
            let scale = Vec3::new(width, METRO_CEILING, deep);
            shell(commands, models, model, at, yaw, scale);
        };
        if face % 2 == 0 {
            for x in [-8.2, 8.2] {
                stretch(Model::MetroTunnel, x, 5., 0.6);
            }
            stretch(Model::MetroWallSign, 0., 11.4, 0.4);
            for side in [-1., 1.] {
                stretch(Model::MetroWall, side * 15.35, 9.3, 0.4);
                stretch(Model::MetroWallSign, side * 25., 10., 0.4);
            }
        } else {
            for index in 0..6 {
                let model = if index % 2 == 0 {
                    Model::MetroWall
                } else {
                    Model::MetroWallSign
                };
                stretch(model, (index as f32 - 2.5) * 10., 10., 0.4);
            }
        }
    }
    // The ceiling with its strip lights.
    barrier(
        commands,
        Vec3::Y * (METRO_CEILING + 0.5),
        Vec3::new(62., 1., 62.),
        0.,
    );
    for i in 0..6 {
        for k in 0..6 {
            let at = Vec3::new((i as f32 - 2.5) * 10., 0., (k as f32 - 2.5) * 10.);
            shell(
                commands,
                models,
                Model::MetroCeiling,
                at + Vec3::Y * (METRO_CEILING - 0.15),
                0.,
                Vec3::new(10., 0.6, 10.),
            );
        }
    }
    let white = Color::srgb(0.86, 0.93, 1.);
    let warm = Color::srgb(1., 0.72, 0.42);
    for side in [-1., 1.] {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z * side);
        glow(commands, at(0., 5.8, 6.), white, 900_000., 20.);
        glow(commands, at(-20., 5.8, 12.), white, 900_000., 22.);
        glow(commands, at(-20., 5.8, -14.), white, 700_000., 20.);
        glow(commands, at(-18.4, 2., 6.6), warm, 220_000., 9.);
        // A train's headlights down the open track.
        glow(commands, at(-8.2, 1.4, -2.4), warm, 300_000., 12.);
    }
}
/// A coloured light without shadows.
/// Floor and walls of a player-made map, in one of its themes.
fn planned(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
    theme: u8,
) {
    use std::f32::consts::FRAC_PI_2;
    let (floor, wall, face) = match theme {
        1 => (palette.floor.clone(), palette.wall.clone(), Model::CityRowA),
        2 => (
            models.material("snow"),
            palette.stone.clone(),
            Model::IceCliff,
        ),
        3 => (
            palette.earth.clone(),
            palette.stone.clone(),
            Model::SkyCliff,
        ),
        _ => (
            palette.concrete.clone(),
            palette.metal.clone(),
            Model::Smokestack,
        ),
    };
    for (centre, size) in fiveplay_net::plan::Plan::default().blocks() {
        let (centre, size) = (Vec3::from(centre), Vec3::from(size));
        if size.y <= 1. {
            solid(commands, meshes, floor.clone(), centre, size);
            continue;
        }
        // The walls look 6 m high, but nobody gets over them.
        barrier(commands, centre, size, 0.);
        if matches!(theme, 1..=3) {
            continue;
        }
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, 6., size.z))),
            MeshMaterial3d(wall.clone()),
            Transform::from_translation(centre.with_y(3.)),
            MapPiece,
        ));
    }
    if !models.available(face) || !matches!(theme, 1..=3) {
        return;
    }
    for side in 0..4 {
        let yaw = side as f32 * FRAC_PI_2;
        for index in 0..7 {
            let lane = (index as f32 - 3.) * 9.1;
            let height = 7. + ((index * 3 + side) % 4) as f32 * 1.4;
            let (scale, out) = if theme == 1 {
                (Vec3::new(9.1, height + 4., 1.2), 30.6)
            } else {
                (Vec3::new(9.15, height, 3.2), 31.5)
            };
            let pos = Quat::from_rotation_y(yaw) * Vec3::new(lane, -0.1, out);
            prop(commands, models, face, pos, yaw, scale);
        }
    }
}
/// The pieces of a player-made map, each as its model or a plain box.
pub fn plan_pieces(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
    models: &Models,
    plan: &fiveplay_net::plan::Plan,
) {
    let wall = match plan.theme {
        2 | 3 => &palette.stone,
        _ => &palette.concrete,
    };
    for (i, piece) in plan.pieces.iter().enumerate() {
        let (centre, size) = (Vec3::from(piece.centre()), Vec3::from(piece.size()));
        let (model, paint) = match piece.kind {
            0 => (Some(Model::CrateTeal), &palette.teal),
            1 => (Some(Model::CrateHazard), &palette.hazard),
            2 if i % 4 < 2 => (Some(Model::ContainerRust), &palette.rust),
            2 => (Some(Model::ContainerTeal), &palette.teal),
            4 => (Some(Model::YardBarricade), &palette.hazard),
            5 => (Some(Model::YardPillar), &palette.wall),
            6 => (Some(Model::YardDeck), &palette.metal),
            7 => (None, &palette.metal),
            10 => (Some(Model::SkyPine), &palette.bark),
            11 if plan.theme == 2 => (Some(Model::IceRock), &palette.stone),
            11 => (Some(Model::SkyRocks), &palette.stone),
            12 if i % 4 < 2 => (Some(Model::CityTaxi), &palette.orange),
            12 => (Some(Model::CityCar), &palette.rust),
            13 => (Some(Model::CityBus), &palette.blue),
            14 => (Some(Model::CityKiosk), &palette.teal),
            15 => (Some(Model::IceCabin), &palette.wall),
            _ => (None, wall),
        };
        let mut entity = commands.spawn((
            crate::editor::PlanPiece,
            MapPiece,
            Transform::from_translation(centre),
            Visibility::default(),
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
        ));
        let Some(model) = model.filter(|m| models.available(*m)) else {
            entity.insert((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(paint.clone()),
            ));
            continue;
        };
        entity.with_children(|p| {
            // Models stand on their base and lie along X.
            let foot = Vec3::NEG_Y * size.y * 0.5;
            let (yaw, scale) = if piece.kind == 10 {
                let tall = 3.4 + (i % 4) as f32 * 0.3;
                (i as f32 * 1.3, Vec3::splat(tall))
            } else if size.z > size.x {
                let along = Vec3::new(size.z, size.y, size.x);
                (std::f32::consts::FRAC_PI_2, along / model.size())
            } else {
                (0., size / model.size())
            };
            p.spawn((
                Transform::from_translation(foot)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(scale),
                Visibility::default(),
            ))
            .with_children(|p| models.add(p, model));
        });
    }
}
/// Haven, the island of battle royale, from the shared layout
/// (`fiveplay_net::haven`).
fn haven(commands: &mut Commands, meshes: &mut Assets<Mesh>, models: &Models) {
    use fiveplay_net::haven::{HALF, Kind};
    let island = fiveplay_net::haven::haven();
    for (centre, size) in &island.boxes {
        barrier(commands, Vec3::from(*centre), Vec3::from(*size), 0.);
    }
    let mut paint =
        |commands: &mut Commands, material: &str, centre: Vec3, size: Vec3, yaw: f32| {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(models.material(material)),
                Transform::from_translation(centre).with_rotation(Quat::from_rotation_y(yaw)),
                bevy::light::NotShadowCaster,
                MapPiece,
            ));
        };
    // Sea, beach and land.
    let wide = 2. * HALF;
    for (material, top, across) in [
        ("water", -1.3, 1500.),
        ("hay", -0.7, wide + 26.),
        ("grass", 0., wide + 6.),
    ] {
        let size = Vec3::new(across, 1., across);
        paint(commands, material, Vec3::Y * (top - 0.5), size, 0.);
    }
    // Patches: the wood's floor, fields, the port's concrete, the town's
    // paving. Each a little higher than the last, so they do not flicker.
    let patches = [
        ("leaf", -66., -66., 66., 66.),
        ("soil", -66., 70., 52., 36.),
        ("concrete", 66., -70., 64., 38.),
        ("paving", 0., 0., 30., 30.),
        ("paving", 0., 0., 82., 11.),
        ("paving", 0., 0., 11., 60.),
    ];
    for (i, (material, x, z, w, d)) in patches.into_iter().enumerate() {
        let centre = Vec3::new(x, i as f32 * 0.006 - 0.005, z);
        paint(commands, material, centre, Vec3::new(w, 0.03, d), 0.);
    }
    for i in 0..11 {
        // The field's rows.
        let centre = Vec3::new(-66., 0.03, 55. + i as f32 * 3.);
        paint(commands, "cut-wood", centre, Vec3::new(50., 0.02, 0.7), 0.);
    }
    let quarter = std::f32::consts::FRAC_PI_2;
    for (count, p) in island.props.iter().enumerate() {
        let at = Vec3::from(p.at);
        let size = Vec3::from(p.size);
        let yaw = if p.turned { quarter } else { 0. };
        let (model, yaw, scale) = match p.kind {
            Kind::House => {
                let paints = [
                    Model::HavenHouse,
                    Model::HavenHouseRed,
                    Model::HavenHouseBlue,
                ];
                (paints[count % 3], yaw, Vec3::ONE)
            }
            Kind::Barn => (Model::HavenBarn, yaw, Vec3::ONE),
            Kind::Pine => {
                let model = if count % 4 == 0 {
                    Model::SkyTree
                } else {
                    Model::SkyPine
                };
                let scale = 3.6 + (count % 5) as f32 * 0.35;
                (model, count as f32 * 1.7, Vec3::splat(scale))
            }
            // The dome is made 12 m wide.
            Kind::Radar => (Model::RadarDome, 0.6, Vec3::splat(size.x / 12.)),
            Kind::Road => {
                let up = Vec3::Y * if p.turned { 0.034 } else { 0.03 };
                let flat = Vec3::new(size.x, 0.02, size.z);
                paint(commands, "asphalt", at + up, flat, yaw);
                // The line down the middle, not over the crossing.
                for k in 0..(size.x / 6.) as i32 {
                    let along = -size.x * 0.5 + 3. + k as f32 * 6.;
                    if along.abs() > 6. {
                        let way = Quat::from_rotation_y(yaw) * Vec3::X;
                        let centre = at + way * along + Vec3::Y * 0.042;
                        let dash = Vec3::new(2.6, 0.015, 0.16);
                        paint(commands, "barn-white", centre, dash, yaw);
                    }
                }
                continue;
            }
            // Models that fill a box, stretched to the size.
            kind => {
                let model = match kind {
                    Kind::Terrace => Model::HavenStep,
                    Kind::Container if count % 2 == 0 => Model::ContainerRust,
                    Kind::Container => Model::ContainerTeal,
                    Kind::Crate => Model::CrateTeal,
                    Kind::Hay => Model::HavenHay,
                    Kind::Fence => Model::HavenFence,
                    Kind::Car if count % 2 == 0 => Model::CityCar,
                    Kind::Car => Model::CityTaxi,
                    Kind::Bus => Model::CityBus,
                    Kind::Kiosk => Model::CityKiosk,
                    _ => Model::SkyRocks,
                };
                (model, yaw, size / model.size())
            }
        };
        prop(commands, models, model, at, yaw, scale);
    }
    let mut seed = 0x4a7e_u32;
    let mut rand = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    // Grass, where nothing stands or is paved.
    for _ in 0..320 {
        let (x, z) = (rand() * 192. - 96., rand() * 192. - 96.);
        let taken = x.abs().min(z.abs()) < 7.
            || (x > 34. && z < -48.)
            || island.props.iter().any(|p| {
                let (c, s) = p.outline();
                (x - c[0]).abs() < s[0] * 0.5 + 0.6 && (z - c[2]).abs() < s[2] * 0.5 + 0.6
            });
        if taken {
            continue;
        }
        let model = if rand() < 0.5 {
            Model::Grass
        } else {
            Model::GrassSmall
        };
        let scale = Vec3::splat(1.8 + rand() * 1.4);
        let at = Vec3::new(x, 0., z);
        prop(commands, models, model, at, rand() * 6., scale);
    }
    // Rocks along the beach, and clouds over the sea.
    for k in 0..44 {
        let along = (k / 4) as f32 * 19. - 95. + rand() * 8.;
        let at = Quat::from_rotation_y((k % 4) as f32 * quarter)
            * Vec3::new(along, -1.2, HALF + 6. + rand() * 5.);
        let size = Vec3::new(3. + rand() * 4., 1.4 + rand() * 1.6, 2.5 + rand() * 3.);
        let scale = size / Model::SkyRocks.size();
        prop(commands, models, Model::SkyRocks, at, rand() * 6., scale);
    }
    for k in 0..16 {
        let a = k as f32 / 16. * std::f32::consts::TAU;
        let away = 150. + rand() * 90.;
        let at = Vec3::new(a.cos() * away, 55. + rand() * 40., a.sin() * away);
        let scale = Vec3::splat(12. + rand() * 10.);
        prop(commands, models, Model::Cloud, at, a, scale);
    }
}
fn glow(commands: &mut Commands, pos: Vec3, color: Color, intensity: f32, range: f32) {
    commands.spawn((
        PointLight {
            color,
            intensity,
            range,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(pos),
        MapPiece,
    ));
}
/// Builds the selected map once models are ready, and rebuilds it whenever the
/// selection changes. Also sets the matching sky and lighting.
pub fn switch_map(
    mut commands: Commands,
    session: Res<Session>,
    mut loaded: ResMut<LoadedMap>,
    models: Res<Models>,
    palette: Res<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
    pieces: Query<Entity, With<MapPiece>>,
    mut clear: ResMut<ClearColor>,
    mut sun: Single<&mut DirectionalLight, With<Sun>>,
) {
    if loaded.0 == Some(session.map) || !models.ready() {
        return;
    }
    for entity in &pieces {
        commands.entity(entity).despawn();
    }
    match session.map {
        Map::Sector05 => {
            sector05(&mut commands, &mut meshes, &palette, &models);
            clear.0 = Color::srgb(0.008, 0.015, 0.025);
            sun.illuminance = 6500.;
            sun.color = Color::WHITE;
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.35, 0.55, 0.8),
                brightness: 120.,
                ..default()
            });
        }
        Map::Foundry => {
            foundry(&mut commands, &mut meshes, &palette, &models);
            // Dusk: a low warm sun and cool sky light, so the lamps and
            // container paints stand out against grey concrete.
            clear.0 = Color::srgb(0.16, 0.13, 0.2);
            sun.illuminance = 5500.;
            sun.color = Color::srgb(1., 0.78, 0.58);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.55, 0.62, 0.85),
                brightness: 260.,
                ..default()
            });
        }
        Map::Range => {
            painted(
                &mut commands,
                &mut meshes,
                &palette,
                &models,
                range_blocks(),
            );
            // Plain daylight, so targets and marks are easy to see.
            clear.0 = Color::srgb(0.42, 0.55, 0.7);
            sun.illuminance = 8000.;
            sun.color = Color::srgb(1., 0.97, 0.92);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.8, 0.88, 1.),
                brightness: 420.,
                ..default()
            });
        }
        Map::Timberline => {
            timberline(&mut commands, &mut meshes, &palette, &models);
            // Golden hour: a low warm sun, a peach sky and soft blue fill.
            clear.0 = Color::srgb(0.96, 0.68, 0.46);
            sun.illuminance = 7500.;
            sun.color = Color::srgb(1., 0.74, 0.48);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.56, 0.62, 0.84),
                brightness: 380.,
                ..default()
            });
        }
        Map::Glacier => {
            glacier(&mut commands, &mut meshes, &palette, &models);
            // Moonlight on snow under a deep blue sky.
            clear.0 = Color::srgb(0.035, 0.07, 0.15);
            sun.illuminance = 3200.;
            sun.color = Color::srgb(0.66, 0.8, 1.);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.42, 0.58, 0.95),
                brightness: 240.,
                ..default()
            });
        }
        Map::Downtown => {
            downtown(&mut commands, &mut meshes, &palette, &models);
            // Nightfall: a violet sky, cool light, and the city's own lamps.
            clear.0 = Color::srgb(0.14, 0.11, 0.27);
            sun.illuminance = 4200.;
            sun.color = Color::srgb(0.74, 0.76, 1.);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.66, 0.66, 0.95),
                brightness: 620.,
                ..default()
            });
        }
        Map::Metro => {
            metro(&mut commands, &mut meshes, &palette, &models);
            // Underground: strip lights, and a cool even fill. The "sun" has
            // no ceiling to get through, as the ceiling casts no shadow.
            clear.0 = Color::srgb(0.01, 0.01, 0.015);
            sun.illuminance = 2600.;
            sun.color = Color::srgb(0.9, 0.95, 1.);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.8, 0.86, 1.),
                brightness: 420.,
                ..default()
            });
        }
        Map::Haven => {
            haven(&mut commands, &mut meshes, &models);
            // A clear morning over the sea.
            clear.0 = Color::srgb(0.53, 0.75, 0.93);
            sun.illuminance = 8500.;
            sun.color = Color::srgb(1., 0.94, 0.83);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.82, 0.9, 1.),
                brightness: 480.,
                ..default()
            });
        }
        Map::Custom(id) => {
            let plan = fiveplay_net::plan::get(id).unwrap_or_default();
            planned(&mut commands, &mut meshes, &palette, &models, plan.theme);
            plan_pieces(&mut commands, &mut meshes, &palette, &models, &plan);
            // Sky, sun strength and colour, and fill light per theme.
            let (sky, lux, warm, fill, bright) = match plan.theme {
                0 => (
                    (0.16, 0.13, 0.2),
                    5500.,
                    (1., 0.78, 0.58),
                    (0.55, 0.62, 0.85),
                    260.,
                ),
                1 => (
                    (0.14, 0.11, 0.27),
                    4200.,
                    (0.74, 0.76, 1.),
                    (0.66, 0.66, 0.95),
                    620.,
                ),
                2 => (
                    (0.035, 0.07, 0.15),
                    3200.,
                    (0.66, 0.8, 1.),
                    (0.42, 0.58, 0.95),
                    240.,
                ),
                3 => (
                    (0.96, 0.68, 0.46),
                    7500.,
                    (1., 0.74, 0.48),
                    (0.56, 0.62, 0.84),
                    380.,
                ),
                _ => (
                    (0.42, 0.55, 0.7),
                    8000.,
                    (1., 0.97, 0.92),
                    (0.8, 0.88, 1.),
                    420.,
                ),
            };
            let color = |(r, g, b): (f32, f32, f32)| Color::srgb(r, g, b);
            clear.0 = color(sky);
            sun.illuminance = lux;
            sun.color = color(warm);
            commands.insert_resource(GlobalAmbientLight {
                color: color(fill),
                brightness: bright,
                ..default()
            });
        }
        Map::Skyreach => {
            skyreach(&mut commands, &mut meshes, &models);
            clear.0 = Color::srgb(0.47, 0.71, 0.94);
            sun.illuminance = 9000.;
            sun.color = Color::srgb(1., 0.96, 0.88);
            commands.insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.85, 0.9, 1.),
                brightness: 450.,
                ..default()
            });
        }
    }
    loaded.0 = Some(session.map);
}
pub fn build(
    mut commands: Commands,
    mut progress: ResMut<BuildProgress>,
    mut session: ResMut<Session>,
    loaded: Res<LoadedMap>,
    (soldiers, zombies): (Res<crate::soldier::SoldierKit>, Res<crate::horde::Kit>),
    models: Res<Models>,
    assets: Res<AssetServer>,
    bank: Res<crate::audio::AudioBank>,
    crosshairs: Res<crate::ui::Crosshairs>,
    ui_assets: Res<crate::ui::UiAssets>,
    time: Res<Time>,
) {
    if session.screen != Screen::Loading {
        return;
    }
    progress.total = STAGES
        + bank.handles().count()
        + crosshairs.handles().count()
        + ui_assets.handles().count()
        + models.handles().count()
        + soldiers.handles().count()
        + zombies.handles().count();
    match progress.built {
        // The arena is built by `switch_map` once the models have loaded.
        0 if loaded.0.is_none() => {}
        1 => {
            for i in 0..crate::score::COMBATANTS - 1 {
                let p = spawn_point(i);
                commands
                    .spawn((
                        Bot::new(i),
                        Transform::from_translation(p),
                        Visibility::Inherited,
                    ))
                    .with_children(|c| crate::soldier::spawn(c, &soldiers));
            }
        }
        _ => {}
    }
    if progress.built > 0 || loaded.0.is_some() {
        progress.built = (progress.built + 1).min(STAGES);
    }
    // A texture, clip or model counts once it is fully loaded. A missing or
    // broken file counts as settled too, so an incomplete asset pack can never
    // hang the loading screen.
    let settled = |id: bevy::asset::UntypedAssetId| crate::models::settled(&assets, id);
    let loaded_assets = bank.handles().filter(|h| settled(h.id().into())).count()
        + crosshairs
            .handles()
            .filter(|h| settled(h.id().into()))
            .count()
        + ui_assets
            .handles()
            .filter(|h| settled(h.id().into()))
            .count()
        + models.handles().filter(|id| settled(*id)).count()
        + soldiers.handles().filter(|&id| settled(id)).count()
        + zombies.handles().filter(|&id| settled(id)).count();
    progress.done = progress.built + loaded_assets;
    if progress.done == progress.total {
        progress.ready_for += time.delta_secs();
        // Hold the completed status briefly; this never changes the measured percentage.
        if progress.ready_for > 0.4 {
            session.screen = Screen::Menu;
        }
    }
}
/// Bot spawn points; both maps keep these spots clear.
pub fn spawn_point(i: usize) -> Vec3 {
    Vec3::new(
        if i % 2 == 0 { -22. } else { 22. },
        0.,
        -20. + (i % 6 / 2) as f32 * 20.,
    )
}
/// Where the player (re)deploys on each map.
/// In team modes the player deploys on Blue's side, near the Blue flag.
pub fn player_spawn(map: Map, mode: Mode) -> Vec3 {
    if mode.teams() {
        return Vec3::new(24., 1., 6.);
    }
    match map {
        Map::Sector05 => Vec3::new(0., 1., 14.),
        Map::Skyreach => Vec3::new(0., 1., 24.),
        Map::Foundry => Vec3::new(0., 1., 16.),
        Map::Timberline | Map::Glacier | Map::Downtown | Map::Metro => Vec3::new(0., 1., 16.),
        Map::Haven => Vec3::new(0.5, 1., 0.5),
        Map::Custom(_) => Vec3::new(0., 1., 16.),
        Map::Range => Vec3::new(0., 1., 23.),
    }
}
/// Rank spawn points by enemy sightlines, then distance to the nearest enemy.
pub fn covered_spawn(
    mode: Mode,
    id: usize,
    threats: impl Iterator<Item = (Vec3, Vec3)>,
    spatial: &SpatialQuery,
) -> Vec3 {
    let threats: Vec<_> = threats.collect();
    (0..6)
        .filter(|k| !mode.teams() || k % 2 == crate::score::team(id))
        .map(|k| {
            let feet = spawn_point(k);
            let safety = fiveplay_net::arena::spawn_safety(threats.iter().map(|&(eye, body)| {
                let distance = feet.distance(body);
                let exposed = crate::ai::visible(spatial, eye, feet + Vec3::Y * 1.52);
                (exposed, distance)
            }));
            (feet, safety)
        })
        .max_by(|a, b| a.1.compare(b.1))
        .map_or(spawn_point(0), |(feet, _)| feet)
}
pub fn animate(
    time: Res<Time>,
    session: Res<Session>,
    mut camera: Single<&mut Transform, With<ArenaCamera>>,
    mut clouds: Query<(&mut Transform, &Drift), Without<ArenaCamera>>,
    mut drones: Query<(&mut Transform, &Orbit), (Without<ArenaCamera>, Without<Drift>)>,
) {
    for (mut tr, orbit) in &mut drones {
        let a = time.elapsed_secs() * orbit.2 + orbit.3;
        tr.translation = Vec3::new(
            a.cos() * orbit.0,
            orbit.1 + (time.elapsed_secs() * 1.3 + orbit.3).sin() * 0.4,
            a.sin() * orbit.0,
        );
        // Face along the circle (the kit model faces +Z).
        tr.rotation = Quat::from_rotation_y(-a);
    }
    for (mut tr, drift) in &mut clouds {
        tr.translation.x += drift.0 * time.delta_secs();
        if tr.translation.x > 75. {
            tr.translation.x -= 150.;
        }
    }
    // Orbit behind menus, but hold the player's view while a match is paused.
    let steered = matches!(
        session.screen,
        Screen::Playing | Screen::Replay | Screen::Editor | Screen::EditorMenu
    );
    if !steered && !match_paused(&session) {
        let t = time.elapsed_secs() * 0.07;
        // Under the ceiling where there is one.
        let (radius, height, target) = if session.map == Map::Metro {
            (22.5, 5.6, Vec3::Y * 2.2)
        } else if session.map == Map::Haven {
            (78., 40., Vec3::ZERO)
        } else {
            (27., 18., Vec3::ZERO)
        };
        camera.translation = Vec3::new(t.cos() * radius, height, t.sin() * radius);
        camera.look_at(target, Vec3::Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{objective::base, score};
    #[test]
    fn skyreach_colliders_match_the_servers_cover() {
        // What `block` builds: a box of the model's size times the scale,
        // turned with the model, standing on its base position.
        let mut ours: Vec<(Vec3, Vec3)> = skyreach_blocks()
            .into_iter()
            .map(|(model, pos, yaw, scale)| {
                let mut size = model.size() * scale;
                if (yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-3 {
                    size = Vec3::new(size.z, size.y, size.x);
                }
                (pos + Vec3::Y * size.y * 0.5, size)
            })
            .collect();
        let shared = fiveplay_net::arena::spawn_cover(fiveplay_net::MAP_SKYREACH);
        assert_eq!(ours.len(), shared.len());
        for (centre, size) in shared {
            let (c, s) = (Vec3::from(centre), Vec3::from(size));
            let i = ours
                .iter()
                .position(|(oc, os)| oc.distance(c) < 1e-3 && os.distance(s) < 1e-3)
                .unwrap_or_else(|| panic!("server box {c} {s} has no collider"));
            ours.remove(i);
        }
    }
    #[test]
    fn foundry_keeps_spawns_bases_and_the_hill_clear() {
        let mut points: Vec<Vec3> = (0..6).map(spawn_point).collect();
        points.push(player_spawn(Map::Foundry, Mode::FreeForAll));
        points.push(player_spawn(Map::Foundry, Mode::TeamDeathmatch));
        points.push(base(score::BLUE));
        points.push(base(score::RED));
        // The navigation probe needs open floor here on every map.
        points.push(Vec3::new(20., 0., 25.));
        // Supply boxes stand on open floor.
        for i in 0..fiveplay_net::SUPPLY_COUNT {
            let [x, z] = fiveplay_net::supply_spot(fiveplay_net::MAP_FOUNDRY, i);
            points.push(Vec3::new(x, 0., z));
        }
        let blocks: Vec<_> = foundry_blocks().collect();
        for (pos, size, paint) in &blocks {
            let top = pos.y + size.y * 0.5;
            if top < 0.1 || *paint == Paint::Lamp {
                continue;
            }
            for p in &points {
                let inside = (p.x - pos.x).abs() < size.x * 0.5 + 0.8
                    && (p.z - pos.z).abs() < size.z * 0.5 + 0.8;
                assert!(!inside, "{p} is blocked by {pos} {size}");
            }
        }
        // Inside the arena walls, and the hill (furnace deck) stays below the
        // King of the Hill height limit.
        assert!(blocks.iter().all(|(p, s, _)| p.x.abs() - s.x * 0.5 <= 30.5));
        assert!(blocks.iter().all(|(p, s, _)| p.z.abs() - s.z * 0.5 <= 30.5));
        let deck = blocks[5];
        assert!(deck.0.y + deck.1.y * 0.5 < 4.);
    }
}
