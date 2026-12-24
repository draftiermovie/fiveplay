//! FivePlay's 3D models: the maps' pieces, guns, supplies and the drone.
//!
//! They are made in Blender by the scripts in `tools/blender`, which write
//! `assets/models/*.glb`. Every file carries its own materials; ones with the
//! same name (see `MATERIALS` in `tools/blender/kit.py`) are shared here.
use bevy::{
    asset::{LoadState, RecursiveDependencyLoadState, UntypedAssetId},
    gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode},
    pbr::gltf::standard_material_from_gltf_material,
    platform::collections::{HashMap, HashSet},
    prelude::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model {
    PlatformLargeGrass,
    GroundTile,
    Platform,
    WallHigh,
    WallLow,
    Grass,
    GrassSmall,
    Cloud,
    EnemyFlying,
    SectorWall,
    SectorRoof,
    SectorDeck,
    SectorGenerator,
    SectorCrate,
    ContainerRust,
    ContainerTeal,
    CrateRust,
    CrateTeal,
    CrateHazard,
    YardPillar,
    YardBarricade,
    YardDeck,
    Smokestack,
    SkyCliff,
    SkyTree,
    SkyPine,
    SkyRocks,
    Log,
    StoneBlock,
    GunAssault,
    GunSmg,
    GunSniper,
    GunShotgun,
    GunSidearm,
    GunMachine,
    GunBurst,
    GunCrossbow,
    GunLauncher,
    GunShield,
    Scope,
    Silencer,
    Magazine,
    Knife,
    RightArm,
    LeftArm,
    Frag,
    Smoke,
    Flash,
    Shell,
    Bolt,
    SupplyHealth,
    SupplyAmmo,
    IceCabin,
    IceTank,
    IcePad,
    IceRock,
    SnowRidge,
    IceMast,
    IceCliff,
    SnowPine,
    RadarDome,
    CityShop,
    CityTower,
    CityCar,
    CityTaxi,
    CityBus,
    CityDumpster,
    CityBarrier,
    CityPlanter,
    CityKiosk,
    CityPlaza,
    CityFountain,
    CityLamp,
    CityLights,
    CityRowA,
    CityRowB,
    CitySkyscraperA,
    CitySkyscraperB,
    MetroTrain,
    MetroPlatform,
    MetroSteps,
    MetroPillar,
    MetroBench,
    MetroOffice,
    MetroGates,
    MetroVending,
    MetroCart,
    MetroWall,
    MetroWallSign,
    MetroTunnel,
    MetroTrack,
    MetroCeiling,
    HavenHouse,
    HavenHouseRed,
    HavenHouseBlue,
    HavenBarn,
    HavenHay,
    HavenFence,
    HavenStep,
    Glider,
    ArmourPlate,
}
impl Model {
    pub const ALL: [Model; 101] = [
        Model::PlatformLargeGrass,
        Model::GroundTile,
        Model::Platform,
        Model::WallHigh,
        Model::WallLow,
        Model::Grass,
        Model::GrassSmall,
        Model::Cloud,
        Model::EnemyFlying,
        Model::SectorWall,
        Model::SectorRoof,
        Model::SectorDeck,
        Model::SectorGenerator,
        Model::SectorCrate,
        Model::ContainerRust,
        Model::ContainerTeal,
        Model::CrateRust,
        Model::CrateTeal,
        Model::CrateHazard,
        Model::YardPillar,
        Model::YardBarricade,
        Model::YardDeck,
        Model::Smokestack,
        Model::SkyCliff,
        Model::SkyTree,
        Model::SkyPine,
        Model::SkyRocks,
        Model::Log,
        Model::StoneBlock,
        Model::GunAssault,
        Model::GunSmg,
        Model::GunSniper,
        Model::GunShotgun,
        Model::GunSidearm,
        Model::GunMachine,
        Model::GunBurst,
        Model::GunCrossbow,
        Model::GunLauncher,
        Model::GunShield,
        Model::Scope,
        Model::Silencer,
        Model::Magazine,
        Model::Knife,
        Model::RightArm,
        Model::LeftArm,
        Model::Frag,
        Model::Smoke,
        Model::Flash,
        Model::Shell,
        Model::Bolt,
        Model::SupplyHealth,
        Model::SupplyAmmo,
        Model::IceCabin,
        Model::IceTank,
        Model::IcePad,
        Model::IceRock,
        Model::SnowRidge,
        Model::IceMast,
        Model::IceCliff,
        Model::SnowPine,
        Model::RadarDome,
        Model::CityShop,
        Model::CityTower,
        Model::CityCar,
        Model::CityTaxi,
        Model::CityBus,
        Model::CityDumpster,
        Model::CityBarrier,
        Model::CityPlanter,
        Model::CityKiosk,
        Model::CityPlaza,
        Model::CityFountain,
        Model::CityLamp,
        Model::CityLights,
        Model::CityRowA,
        Model::CityRowB,
        Model::CitySkyscraperA,
        Model::CitySkyscraperB,
        Model::MetroTrain,
        Model::MetroPlatform,
        Model::MetroSteps,
        Model::MetroPillar,
        Model::MetroBench,
        Model::MetroOffice,
        Model::MetroGates,
        Model::MetroVending,
        Model::MetroCart,
        Model::MetroWall,
        Model::MetroWallSign,
        Model::MetroTunnel,
        Model::MetroTrack,
        Model::MetroCeiling,
        Model::HavenHouse,
        Model::HavenHouseRed,
        Model::HavenHouseBlue,
        Model::HavenBarn,
        Model::HavenHay,
        Model::HavenFence,
        Model::HavenStep,
        Model::Glider,
        Model::ArmourPlate,
    ];
    pub fn path(self) -> &'static str {
        match self {
            Model::PlatformLargeGrass => "models/platform-large-grass.glb",
            Model::GroundTile => "models/ground-tile.glb",
            Model::Platform => "models/platform.glb",
            Model::WallHigh => "models/wall-high.glb",
            Model::WallLow => "models/wall-low.glb",
            Model::Grass => "models/grass.glb",
            Model::GrassSmall => "models/grass-small.glb",
            Model::Cloud => "models/cloud.glb",
            Model::EnemyFlying => "models/enemy-flying.glb",
            Model::SectorWall => "models/sector-corridor-wall.glb",
            Model::SectorRoof => "models/sector-corridor-roof.glb",
            Model::SectorDeck => "models/sector-platform-large.glb",
            Model::SectorGenerator => "models/sector-machine-generator.glb",
            Model::SectorCrate => "models/sector-crate.glb",
            Model::ContainerRust => "models/container-rust.glb",
            Model::ContainerTeal => "models/container-teal.glb",
            Model::CrateRust => "models/crate-rust.glb",
            Model::CrateTeal => "models/crate-teal.glb",
            Model::CrateHazard => "models/crate-hazard.glb",
            Model::YardPillar => "models/yard-pillar.glb",
            Model::YardBarricade => "models/yard-barricade.glb",
            Model::YardDeck => "models/yard-deck.glb",
            Model::Smokestack => "models/yard-smokestack.glb",
            Model::SkyCliff => "models/skyreach-cliff.glb",
            Model::SkyTree => "models/skyreach-tree.glb",
            Model::SkyPine => "models/skyreach-pine.glb",
            Model::SkyRocks => "models/skyreach-rocks.glb",
            Model::Log => "models/log.glb",
            Model::StoneBlock => "models/stone-block.glb",
            Model::GunAssault => "models/gun-assault.glb",
            Model::GunSmg => "models/gun-smg.glb",
            Model::GunSniper => "models/gun-sniper.glb",
            Model::GunShotgun => "models/gun-shotgun.glb",
            Model::GunSidearm => "models/gun-sidearm.glb",
            Model::GunMachine => "models/gun-machinegun.glb",
            Model::GunBurst => "models/gun-burst.glb",
            Model::GunCrossbow => "models/gun-crossbow.glb",
            Model::GunLauncher => "models/gun-launcher.glb",
            Model::GunShield => "models/gun-shield.glb",
            Model::Scope => "models/attach-scope.glb",
            Model::Silencer => "models/attach-silencer.glb",
            Model::Magazine => "models/attach-magazine.glb",
            Model::Knife => "models/knife.glb",
            Model::RightArm => "models/view-arm-right.glb",
            Model::LeftArm => "models/view-arm-left.glb",
            Model::Frag => "models/grenade-frag.glb",
            Model::Smoke => "models/grenade-smoke.glb",
            Model::Flash => "models/grenade-flash.glb",
            Model::Shell => "models/grenade-shell.glb",
            Model::Bolt => "models/bolt.glb",
            Model::SupplyHealth => "models/supply-health.glb",
            Model::SupplyAmmo => "models/supply-ammo.glb",
            Model::IceCabin => "models/ice-cabin.glb",
            Model::IceTank => "models/ice-tank.glb",
            Model::IcePad => "models/ice-pad.glb",
            Model::IceRock => "models/ice-rock.glb",
            Model::SnowRidge => "models/snow-ridge.glb",
            Model::IceMast => "models/ice-mast.glb",
            Model::IceCliff => "models/ice-cliff.glb",
            Model::SnowPine => "models/snow-pine.glb",
            Model::RadarDome => "models/radar-dome.glb",
            Model::CityShop => "models/city-shop.glb",
            Model::CityTower => "models/city-tower.glb",
            Model::CityCar => "models/city-car.glb",
            Model::CityTaxi => "models/city-taxi.glb",
            Model::CityBus => "models/city-bus.glb",
            Model::CityDumpster => "models/city-dumpster.glb",
            Model::CityBarrier => "models/city-barrier.glb",
            Model::CityPlanter => "models/city-planter.glb",
            Model::CityKiosk => "models/city-kiosk.glb",
            Model::CityPlaza => "models/city-plaza.glb",
            Model::CityFountain => "models/city-fountain.glb",
            Model::CityLamp => "models/city-lamp.glb",
            Model::CityLights => "models/city-lights.glb",
            Model::CityRowA => "models/city-row-a.glb",
            Model::CityRowB => "models/city-row-b.glb",
            Model::CitySkyscraperA => "models/city-skyscraper-a.glb",
            Model::CitySkyscraperB => "models/city-skyscraper-b.glb",
            Model::MetroTrain => "models/metro-train.glb",
            Model::MetroPlatform => "models/metro-platform.glb",
            Model::MetroSteps => "models/metro-steps.glb",
            Model::MetroPillar => "models/metro-pillar.glb",
            Model::MetroBench => "models/metro-bench.glb",
            Model::MetroOffice => "models/metro-office.glb",
            Model::MetroGates => "models/metro-gates.glb",
            Model::MetroVending => "models/metro-vending.glb",
            Model::MetroCart => "models/metro-cart.glb",
            Model::MetroWall => "models/metro-wall.glb",
            Model::MetroWallSign => "models/metro-wall-sign.glb",
            Model::MetroTunnel => "models/metro-tunnel.glb",
            Model::MetroTrack => "models/metro-track.glb",
            Model::MetroCeiling => "models/metro-ceiling.glb",
            Model::HavenHouse => "models/haven-house.glb",
            Model::HavenHouseRed => "models/haven-house-red.glb",
            Model::HavenHouseBlue => "models/haven-house-blue.glb",
            Model::HavenBarn => "models/haven-barn.glb",
            Model::HavenHay => "models/haven-hay.glb",
            Model::HavenFence => "models/haven-fence.glb",
            Model::HavenStep => "models/haven-step.glb",
            Model::Glider => "models/glider.glb",
            Model::ArmourPlate => "models/armour-plate.glb",
        }
    }
    /// Unscaled bounds for models fitted to arena collision geometry. The
    /// Blender scripts stretch the models to exactly these.
    pub fn size(self) -> Vec3 {
        match self {
            Model::PlatformLargeGrass | Model::GroundTile => Vec3::new(5.2, 0.5, 5.2),
            Model::Platform => Vec3::new(2.2, 0.5, 2.2),
            Model::WallHigh => Vec3::new(1.5, 1.7, 0.7),
            Model::WallLow => Vec3::new(2.2, 0.8, 0.7),
            Model::SectorRoof => Vec3::new(1., 0.24142136, 1.),
            Model::SectorCrate => Vec3::splat(0.5),
            Model::SkyRocks => Vec3::new(0.654, 0.4, 0.661),
            Model::HavenFence => Vec3::new(1., 1., 0.55),
            _ => Vec3::ONE,
        }
    }
}

#[derive(Resource)]
pub struct Models {
    files: Vec<Handle<Gltf>>,
    /// Per model: every mesh primitive with its transform inside the model.
    parts: Vec<Vec<ModelPart>>,
    /// The models' materials by name.
    materials: HashMap<String, Handle<StandardMaterial>>,
}
struct ModelPart {
    mesh: Handle<Mesh>,
    transform: Transform,
    material: Handle<StandardMaterial>,
}
impl Models {
    pub fn load(assets: &AssetServer) -> Self {
        Self {
            files: Model::ALL.iter().map(|m| assets.load(m.path())).collect(),
            parts: Vec::new(),
            materials: default(),
        }
    }
    /// Every file the loading screen waits on.
    pub fn handles(&self) -> impl Iterator<Item = UntypedAssetId> + '_ {
        self.files.iter().map(|h| h.id().untyped())
    }
    /// The shared material called `name`; Bevy's plain one if no model has it.
    pub fn material(&self, name: &str) -> Handle<StandardMaterial> {
        self.materials.get(name).cloned().unwrap_or_default()
    }
    pub fn ready(&self) -> bool {
        !self.parts.is_empty()
    }
    pub fn available(&self, model: Model) -> bool {
        self.parts
            .get(model as usize)
            .is_some_and(|parts| !parts.is_empty())
    }
    /// The same as `add`, casting no shadow: ceilings, and walls that stand
    /// between the light and the room.
    pub fn add_unshadowed(&self, parent: &mut ChildSpawnerCommands, model: Model) {
        for part in self.parts.get(model as usize).into_iter().flatten() {
            parent.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
                part.transform,
                bevy::light::NotShadowCaster,
            ));
        }
    }
    /// Spawns the meshes of `model` as children of the entity being built.
    pub fn add(&self, parent: &mut ChildSpawnerCommands, model: Model) {
        for part in self.parts.get(model as usize).into_iter().flatten() {
            parent.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
                part.transform,
            ));
        }
    }
}

/// A file counts as settled once it and its dependencies finished loading, or
/// failed; a broken file must not hang the loading screen.
pub fn settled(assets: &AssetServer, id: UntypedAssetId) -> bool {
    assets.is_loaded_with_dependencies(id)
        || matches!(assets.get_load_state(id), Some(LoadState::Failed(_)))
        || matches!(
            assets.get_recursive_dependency_load_state(id),
            Some(RecursiveDependencyLoadState::Failed(_))
        )
}

/// Once every file has loaded, flattens each model's node tree into a list of
/// meshes and builds the materials.
pub fn resolve(
    mut models: ResMut<Models>,
    assets: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    meshes: Res<Assets<GltfMesh>>,
    gltf_materials: Res<Assets<GltfMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if models.ready() || !models.handles().all(|id| settled(&assets, id)) {
        return;
    }
    let mut shared: HashMap<String, Handle<StandardMaterial>> = default();
    let mut parts = Vec::new();
    for (model, file) in Model::ALL.iter().zip(&models.files) {
        let mut list = Vec::new();
        if let Some(gltf) = gltfs.get(file) {
            let mut own: HashMap<_, _> = default();
            for (name, handle) in &gltf.named_materials {
                if let Some(source) = gltf_materials.get(handle) {
                    let material = shared
                        .entry(name.to_string())
                        .or_insert_with(|| {
                            materials.add(standard_material_from_gltf_material(source))
                        })
                        .clone();
                    own.insert(handle.id(), material);
                }
            }
            let children: HashSet<_> = gltf
                .nodes
                .iter()
                .filter_map(|n| nodes.get(n))
                .flat_map(|n| n.children.iter().map(|c| c.id()))
                .collect();
            for root in gltf.nodes.iter().filter(|n| !children.contains(&n.id())) {
                collect(root, Transform::IDENTITY, &nodes, &meshes, &own, &mut list);
            }
        }
        if list.is_empty() {
            warn!("Model {:?} has no meshes or failed to load", model);
        }
        parts.push(list);
    }
    models.materials = shared;
    models.parts = parts;
}

fn collect(
    node: &Handle<GltfNode>,
    parent: Transform,
    nodes: &Assets<GltfNode>,
    meshes: &Assets<GltfMesh>,
    materials: &HashMap<AssetId<GltfMaterial>, Handle<StandardMaterial>>,
    out: &mut Vec<ModelPart>,
) {
    let Some(node) = nodes.get(node) else {
        return;
    };
    let transform = parent.mul_transform(node.transform);
    if let Some(mesh) = node.mesh.as_ref().and_then(|m| meshes.get(m)) {
        for primitive in &mesh.primitives {
            let material = primitive
                .material
                .as_ref()
                .and_then(|m| materials.get(&m.id()))
                .cloned()
                .unwrap_or_default();
            out.push(ModelPart {
                mesh: primitive.mesh.clone(),
                transform,
                material,
            });
        }
    }
    for child in &node.children {
        collect(child, transform, nodes, meshes, materials, out);
    }
}
