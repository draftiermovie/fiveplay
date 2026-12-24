//! Battle royale as the player sees it: the gliders of the drop, the loot
//! lying around, the closing zone and the lines about it on the screen. The
//! match itself runs on the server, or in `net::Net::host` against bots; its
//! rules and what lies where are in `fiveplay_net::{royale, haven}`.
use crate::{
    combat::Bot,
    game::*,
    models::{Model, Models},
    net::Net,
    player::Player,
    weapons::{Arsenal, WEAPONS},
    world::ArenaCamera,
};
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use fiveplay_net::{
    self as proto, ClientMsg,
    haven::haven,
    royale::{AMMO, GRENADES, LOOT, MEDKIT, PLATE, PLATES, PLATES_MAX, RoyaleState, is_gun, loot},
};

/// Seconds between requests for the same loot.
const ASK_AGAIN: f32 = 0.5;
/// Loot further away than this is not drawn.
const SEEN: f32 = 75.;
/// Height of the zone's wall, and how many sides it has.
const WALL: f32 = 70.;
const SIDES: u32 = 96;

/// What everyone still in it is told on the way out of the zone.
pub fn status(r: &RoyaleState, at: Vec3) -> String {
    let zone = &r.zone;
    let time = zone.timer.max(0.).ceil();
    if zone.outside(at.x, at.z) {
        let (dx, dz) = (at.x - zone.centre[0], at.z - zone.centre[1]);
        let away = (dx.hypot(dz) - zone.radius).ceil();
        format!("OUTSIDE THE ZONE  /  {away:.0} M TO GO")
    } else if zone.closing {
        format!("THE ZONE IS CLOSING  /  {time:.0}")
    } else if zone.timer > 0. {
        format!("THE ZONE CLOSES IN {time:.0}")
    } else {
        String::new()
    }
}

/// Would loot of this `kind` help the player now?
fn useful(kind: u8, player: &Player, arsenal: &Arsenal) -> bool {
    match kind {
        MEDKIT => player.health < 100.,
        PLATES => player.plates < PLATES_MAX,
        GRENADES => player.grenades != proto::grenade::CARRY,
        AMMO => arsenal.needs_ammo(),
        gun => !arsenal.has(gun as usize) || arsenal.needs_rounds(gun as usize),
    }
}
/// The server gave this player loot of this `kind` (it keeps count of health
/// and armour itself).
pub fn collect(kind: u8, player: &mut Player, arsenal: &mut Arsenal, session: &mut Session) {
    session.notice = match kind {
        MEDKIT => format!("MEDKIT  /  +{:.0} HEALTH", proto::SUPPLY_HEAL),
        PLATES => format!("ARMOUR PLATE  /  +{PLATE:.0} ARMOUR"),
        GRENADES => {
            player.grenades = proto::grenade::CARRY;
            "GRENADES".into()
        }
        AMMO => {
            arsenal.refill();
            "AMMO CRATE  /  RESUPPLIED".into()
        }
        gun => {
            let gun = (gun as usize).min(WEAPONS.len() - 1);
            arsenal.find(gun);
            WEAPONS[gun].name.into()
        }
    };
    session.notice_time = 1.8;
}

/// Asks the server for loot the player walks over.
pub fn pick_up(
    time: Res<Time>,
    session: Res<Session>,
    arsenal: Res<Arsenal>,
    mut net: ResMut<Net>,
    player: Single<(&Player, &Transform)>,
    mut asked: Local<Option<(usize, f32)>>,
) {
    if session.mode != Mode::Royale || session.screen != Screen::Playing {
        return;
    }
    let now = time.elapsed_secs();
    let (p, tr) = *player;
    let feet = tr.translation - Vec3::Y * crate::player::FEET_OFFSET;
    let Some((seed, taken)) = net.royale().map(|r| (r.seed, r.taken)) else {
        return;
    };
    let found = haven().loot.iter().enumerate().position(|(i, l)| {
        taken & (1 << i) == 0
            && (l[0] - feet.x).hypot(l[2] - feet.z) < proto::SUPPLY_TOUCH
            && (l[1] - feet.y).abs() < 1.6
            && useful(loot(seed, i), p, &arsenal)
            && asked.is_none_or(|(last, at)| last != i || now - at > ASK_AGAIN)
    });
    if let Some(index) = found {
        *asked = Some((index, now));
        net.queue(ClientMsg::Pickup { index: index as u8 });
    }
}

/// Something lying at a loot spot, and the disc of light under it.
#[derive(Component)]
pub struct Loot(usize);
#[derive(Component)]
pub struct Spin;
/// The wall of the zone.
#[derive(Component)]
pub struct ZoneWall;
/// The glider of a combatant (`score` id).
#[derive(Component)]
pub struct Wing(usize);

/// An open cylinder of radius and height 1 that fades out upwards.
fn wall_mesh() -> Mesh {
    let (mut at, mut normals, mut colours, mut order) = (vec![], vec![], vec![], vec![]);
    let rings = [(0., 0.55), (0.12, 0.3), (1., 0.02)];
    for (y, alpha) in rings {
        for i in 0..=SIDES {
            let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
            at.push([a.cos(), y, a.sin()]);
            normals.push([-a.cos(), 0., -a.sin()]);
            // Stripes, so one can see it move.
            let stripe = if i % 4 == 0 { 1. } else { 0.72 };
            colours.push([1., 1., 1., alpha * stripe]);
        }
    }
    let row = SIDES + 1;
    for ring in 0..rings.len() as u32 - 1 {
        for i in 0..SIDES {
            let a = ring * row + i;
            order.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(order))
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        ZoneWall,
        Mesh3d(meshes.add(wall_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.3, 1.),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
        // Its bounds are the whole island.
        bevy::camera::visibility::NoFrustumCulling,
    ));
}

/// The model of a kind of loot, its size and the colour of its light.
fn looks(kind: u8) -> (Model, f32, Color) {
    match kind {
        MEDKIT => (Model::SupplyHealth, 1., Color::srgb(0.2, 0.95, 0.45)),
        AMMO => (Model::SupplyAmmo, 1., Color::srgb(1., 0.65, 0.2)),
        PLATES => (Model::ArmourPlate, 1.5, Color::srgb(0.25, 0.7, 1.)),
        GRENADES => (Model::Frag, 3., Color::srgb(1., 0.4, 0.25)),
        gun => (
            crate::weapons::model(gun as usize),
            1.35,
            Color::srgb(0.72, 0.45, 1.),
        ),
    }
}

/// Lays the loot of a new match out, and shows what is still there.
#[allow(clippy::too_many_arguments)]
pub fn lay(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    net: Res<Net>,
    models: Res<Models>,
    camera: Single<&Transform, With<ArenaCamera>>,
    mut spots: Query<(Entity, &Loot, &mut Visibility), Without<Spin>>,
    mut spinning: Query<&mut Transform, (With<Spin>, Without<ArenaCamera>)>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut laid: Local<Option<u32>>,
) {
    let state = net.royale().filter(|_| session.mode == Mode::Royale);
    let Some(r) = state.filter(|_| models.ready()) else {
        if laid.take().is_some() {
            for (entity, ..) in &spots {
                commands.entity(entity).despawn();
            }
        }
        return;
    };
    if *laid != Some(r.seed) {
        *laid = Some(r.seed);
        for (entity, ..) in &spots {
            commands.entity(entity).despawn();
        }
        let disc = meshes.add(Cylinder::new(0.55, 0.02));
        let mut lights: Vec<(Color, Handle<StandardMaterial>)> = Vec::new();
        for (i, at) in haven().loot.iter().take(LOOT).enumerate() {
            let kind = loot(r.seed, i);
            let (model, size, colour) = looks(kind);
            let light = match lights.iter().find(|l| l.0 == colour) {
                Some(l) => l.1.clone(),
                None => {
                    let light = materials.add(StandardMaterial {
                        base_color: colour.with_alpha(0.55),
                        unlit: true,
                        alpha_mode: AlphaMode::Blend,
                        ..default()
                    });
                    lights.push((colour, light.clone()));
                    light
                }
            };
            commands
                .spawn((
                    Loot(i),
                    Transform::from_translation(Vec3::from(*at)),
                    Visibility::Hidden,
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(disc.clone()),
                        MeshMaterial3d(light),
                        Transform::from_xyz(0., 0.07, 0.),
                        NotShadowCaster,
                    ));
                    // Guns lie on their side a little, turning.
                    let tip = if is_gun(kind) { 0.35 } else { 0. };
                    p.spawn((
                        Spin,
                        Transform::from_xyz(0., 0.65, 0.),
                        Visibility::Inherited,
                    ))
                    .with_children(|p| {
                        p.spawn((
                            Transform::from_rotation(Quat::from_rotation_z(tip))
                                .with_scale(Vec3::splat(size)),
                            Visibility::Inherited,
                        ))
                        .with_children(|p| models.add(p, model));
                    });
                });
        }
        return;
    }
    for (_, spot, mut visibility) in &mut spots {
        let at = Vec3::from(haven().loot[spot.0]);
        let there = r.taken & (1 << spot.0) == 0;
        let want = if there && at.distance(camera.translation) < SEEN {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(want);
    }
    let t = time.elapsed_secs();
    for mut tr in &mut spinning {
        tr.rotation = Quat::from_rotation_y(t * 1.3);
        tr.translation.y = 0.65 + (t * 2.2).sin() * 0.06;
    }
}

/// Stands the wall where the zone ends.
pub fn zone(
    session: Res<Session>,
    net: Res<Net>,
    mut wall: Single<(&mut Transform, &mut Visibility), With<ZoneWall>>,
) {
    let zone = net
        .royale()
        .filter(|_| session.mode == Mode::Royale && session.screen != Screen::Menu)
        .map(|r| r.zone);
    let (tr, visibility) = &mut *wall;
    let Some(zone) = zone else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let radius = zone.radius.max(0.05);
    tr.translation = Vec3::new(zone.centre[0], -1., zone.centre[1]);
    tr.scale = Vec3::new(radius, WALL, radius);
}

/// Hangs a glider over everyone on the way down.
pub fn wings(
    mut commands: Commands,
    models: Res<Models>,
    session: Res<Session>,
    player: Single<(&Player, &Transform), Without<Wing>>,
    bots: Query<(&Bot, &Transform), Without<Wing>>,
    mut wings: Query<(Entity, &Wing, &mut Transform)>,
) {
    let (p, at) = *player;
    let playing = session.mode == Mode::Royale && session.screen != Screen::Menu;
    let me = (playing && p.gliding).then(|| {
        let feet = at.translation - Vec3::Y * crate::player::FEET_OFFSET;
        (crate::score::PLAYER, feet, p.yaw, p.tilt, 2.42)
    });
    let mut up: Vec<_> = bots
        .iter()
        .filter(|(b, _)| playing && crate::soldier::gliding(b))
        .map(|(b, tr)| (b.id(), tr.translation, b.yaw, 0., 2.3))
        .chain(me)
        .collect();
    let place = |tr: &mut Transform, (_, feet, yaw, tilt, high): (usize, Vec3, f32, f32, f32)| {
        // The model faces +Z.
        let turn = Quat::from_rotation_y(yaw);
        tr.rotation =
            turn * Quat::from_rotation_z(tilt) * Quat::from_rotation_y(std::f32::consts::PI);
        tr.translation = feet + Vec3::Y * high + turn * Vec3::NEG_Z * 0.5;
    };
    for (entity, wing, mut tr) in &mut wings {
        match up.iter().position(|u| u.0 == wing.0) {
            Some(i) => place(&mut tr, up.swap_remove(i)),
            None => commands.entity(entity).despawn(),
        }
    }
    for new in up {
        let mut tr = Transform::default();
        place(&mut tr, new);
        commands
            .spawn((Wing(new.0), tr, Visibility::Inherited))
            .with_children(|w| models.add(w, Model::Glider));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loot_is_only_picked_up_when_it_helps() {
        let mut p = Player {
            grenades: [0; proto::grenade::KINDS],
            ..default()
        };
        let mut a = Arsenal::default();
        a.deploy();
        a.strip();
        let mut s = Session::default();
        assert!(!useful(MEDKIT, &p, &a) && useful(PLATES, &p, &a));
        assert!(useful(0, &p, &a) && useful(GRENADES, &p, &a));
        assert!(!useful(AMMO, &p, &a), "the first gun is full");
        collect(0, &mut p, &mut a, &mut s);
        assert_eq!((a.selected, a.has(0), a.has(1)), (0, true, false));
        assert!(a.ammo[0] > 0);
        // The same gun again is ammunition for it, until that is full.
        assert!(useful(0, &p, &a));
        collect(0, &mut p, &mut a, &mut s);
        assert!(!useful(0, &p, &a));
        // The next one stays on the back.
        collect(1, &mut p, &mut a, &mut s);
        assert_eq!(a.selected, 0);
        collect(GRENADES, &mut p, &mut a, &mut s);
        assert!(!useful(GRENADES, &p, &a));
        p.plates = PLATES_MAX;
        assert!(!useful(PLATES, &p, &a));
    }
    #[test]
    fn the_zone_line_says_what_to_do() {
        let mut r = RoyaleState {
            zone: fiveplay_net::royale::Zone::new(3),
            ..default()
        };
        assert_eq!(status(&r, Vec3::ZERO), "THE ZONE CLOSES IN 45");
        r.zone.closing = true;
        assert!(status(&r, Vec3::ZERO).starts_with("THE ZONE IS CLOSING"));
        r.zone.radius = 10.;
        r.zone.centre = [0., 0.];
        assert_eq!(
            status(&r, Vec3::new(30., 0., 0.)),
            "OUTSIDE THE ZONE  /  20 M TO GO"
        );
    }
}
