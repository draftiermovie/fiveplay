//! Cover geometry and spawn scoring shared by the client and dedicated server.

use crate::{
    MAP_DOWNTOWN, MAP_FOUNDRY, MAP_GLACIER, MAP_METRO, MAP_RANGE, MAP_SKYREACH, MAP_TIMBERLINE, V3,
};
use std::cmp::Ordering;

#[derive(Clone, Copy)]
pub struct SpawnSafety {
    exposed_to: usize,
    nearest: f32,
}

/// Enemies this near (m) take a spawn point.
const TAKEN: f32 = 4.;

impl SpawnSafety {
    pub fn compare(self, other: Self) -> Ordering {
        // Never on top of an enemy, however well hidden from the others.
        let taken = |s: &Self| s.nearest < TAKEN;
        taken(&other)
            .cmp(&taken(&self))
            .then_with(|| other.exposed_to.cmp(&self.exposed_to))
            .then_with(|| self.nearest.total_cmp(&other.nearest))
    }
}

/// A spawn seen by fewer enemies wins. Equal exposure favours distance.
pub fn spawn_safety(threats: impl Iterator<Item = (bool, f32)>) -> SpawnSafety {
    threats.fold(
        SpawnSafety {
            exposed_to: 0,
            nearest: f32::INFINITY,
        },
        |mut safety, (exposed, distance)| {
            safety.exposed_to += exposed as usize;
            safety.nearest = safety.nearest.min(distance);
            safety
        },
    )
}

/// Two low roofs with side supports and a route through each.
pub fn low_passages() -> [(V3, V3); 6] {
    let roof = [5., 0.3, 3.];
    let support = [0.4, 1.4, 3.];
    [
        ([0., 1.55, -10.], roof),
        ([-2.3, 0.7, -10.], support),
        ([2.3, 0.7, -10.], support),
        ([0., 1.55, 10.], roof),
        ([-2.3, 0.7, 10.], support),
        ([2.3, 0.7, 10.], support),
    ]
}

/// Surface of a Foundry block.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Concrete,
    Wall,
    Metal,
    Rust,
    Teal,
    Hazard,
    Lamp,
}
/// The practice range: a firing line at z = 22 looking down -z, stripes at
/// every target's distance, a wall to spray at on the left and ledges to
/// climb on the right.
pub fn range_blocks() -> Vec<(V3, V3, Paint)> {
    use Paint::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Concrete),
        ([0., 3.5, -30.], [60., 7., 1.], Wall),
        ([0., 3.5, 30.], [60., 7., 1.], Wall),
        ([-30., 3.5, 0.], [1., 7., 60.], Wall),
        ([30., 3.5, 0.], [1., 7., 60.], Wall),
        // The firing line.
        ([0., 0.02, 22.], [40., 0.04, 0.3], Hazard),
        // The wall to spray at, with a mark to aim for.
        ([-15., 3., 10.], [9., 6., 0.6], Metal),
        ([-15., 1.6, 10.31], [0.22, 0.22, 0.04], Lamp),
        // Ledges of 1, 1.6 and 2.2 m.
        ([24., 0.5, 10.], [4., 1., 4.], Teal),
        ([24., 0.8, 4.], [4., 1.6, 4.], Rust),
        ([24., 1.1, -2.], [4., 2.2, 4.], Metal),
    ];
    for distance in [8., 15., 20., 25., 35., 45.] {
        blocks.push(([1.5, 0.02, 22. - distance], [25., 0.04, 0.12], Teal));
    }
    blocks
}
/// Foundry's collidable geometry: (centre, size, paint). Floor top is y = 0.
/// The layout is point-symmetric (x, z) -> (-x, -z), so neither side has an
/// advantage, and it keeps every spawn point, both flag bases and the hill
/// clear (see the test below).
pub fn foundry_blocks() -> Vec<(V3, V3, Paint)> {
    use Paint::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Concrete),
        ([0., 3.5, -30.], [60., 7., 1.], Wall),
        ([0., 3.5, 30.], [60., 7., 1.], Wall),
        ([-30., 3.5, 0.], [1., 7., 60.], Wall),
        ([30., 3.5, 0.], [1., 7., 60.], Wall),
        // The furnace deck in the middle (the hill) with a crate on top.
        ([0., 0.5, 0.], [10., 1., 10.], Metal),
        ([0., 1.5, 0.], [2., 1., 2.], Hazard),
    ];
    // Hazard stripes around the deck (flat, walkable).
    for (pos, size) in [
        ([0., 0.02, 6.], [12.3, 0.04, 0.3]),
        ([0., 0.02, -6.], [12.3, 0.04, 0.3]),
        ([6., 0.02, 0.], [0.3, 0.04, 12.3]),
        ([-6., 0.02, 0.], [0.3, 0.04, 12.3]),
    ] {
        blocks.push((pos, size, Hazard));
    }
    // One half of the yard; the other half is the same turned 180 degrees.
    let half = [
        // Gantry: a 2 m deck along the end wall, reached by a 1 m step at
        // each end, with chest-high plates along its front edge.
        ([0., 1., 24.], [18., 2., 5.], Metal),
        ([10.5, 0.5, 24.], [3., 1., 5.], Metal),
        ([-10.5, 0.5, 24.], [3., 1., 5.], Metal),
        ([4.5, 2.55, 21.7], [4., 1.1, 0.4], Hazard),
        ([-4.5, 2.55, 21.7], [4., 1.1, 0.4], Hazard),
        // Shipping containers: lane blockers and a two-high stack.
        ([12., 1.4, 9.], [2.6, 2.8, 6.5], Teal),
        ([-7., 1.4, 14.], [6.5, 2.8, 2.6], Rust),
        ([-16., 1.4, 4.], [2.6, 2.8, 6.5], Rust),
        ([-16., 4.2, 4.], [2.6, 2.8, 6.5], Teal),
        // Concrete pillars that break the long sightlines.
        ([6., 2., 18.], [1.5, 4., 1.5], Wall),
        ([-6., 2., 18.], [1.5, 4., 1.5], Wall),
        // Waist-high crates and the walls beside each flag base.
        ([8., 0.55, -3.], [1.6, 1.1, 1.6], Hazard),
        ([20., 0.55, 12.], [1.6, 1.1, 1.6], Rust),
        ([-20., 0.55, 12.], [1.6, 1.1, 1.6], Teal),
        ([25., 0.55, 4.], [3., 1.1, 0.4], Hazard),
        ([25., 0.55, -4.], [3., 1.1, 0.4], Hazard),
        // Lamp strips high on the walls.
        ([0., 5.5, 29.4], [50., 0.15, 0.1], Lamp),
        ([29.4, 5.5, 0.], [0.1, 0.15, 50.], Lamp),
    ];
    for (pos, size, paint) in half {
        blocks.push((pos, size, paint));
        blocks.push(([-pos[0], pos[1], -pos[2]], size, paint));
    }
    blocks
}

/// What a Timberline block is made of (how the client draws it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ground {
    /// The forest floor.
    Earth,
    /// The outcrop in the middle (the hill) and the ridges at both ends.
    Stone,
    /// A boulder: waist- to chest-high cover.
    Boulder,
    /// A pine's trunk (the client draws the whole tree around it).
    Trunk,
    /// A fallen log.
    Log,
    /// The cliffs around the clearing.
    Cliff,
}
/// Timberline's collidable geometry: (centre, size, ground). A woodland
/// clearing at golden hour: a two-step rock outcrop in the middle (the hill,
/// tops 1 m and 2 m), a 1 m stone ridge along each end, pines, boulders and
/// fallen logs for cover. Point-symmetric like Foundry, and it keeps every
/// spawn point, both flag bases, the hill and the supply boxes clear (see the
/// tests).
pub fn timberline_blocks() -> Vec<(V3, V3, Ground)> {
    use Ground::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Earth),
        ([0., 3., -30.5], [62., 6., 1.], Cliff),
        ([0., 3., 30.5], [62., 6., 1.], Cliff),
        ([-30.5, 3., 0.], [1., 6., 62.], Cliff),
        ([30.5, 3., 0.], [1., 6., 62.], Cliff),
        ([0., 0.5, 0.], [10., 1., 10.], Stone),
        ([0., 1.5, 0.], [4., 1., 4.], Stone),
    ];
    // One half of the clearing; the other is the same turned 180 degrees.
    let half = [
        // A 1 m ridge along the end, climbed in one step.
        ([0., 0.5, 23.], [16., 1., 5.], Stone),
        // Pines.
        ([9., 4., 17.], [1.2, 8., 1.2], Trunk),
        ([-6., 4., 14.], [1.2, 8., 1.2], Trunk),
        ([15., 4., 8.], [1.2, 8., 1.2], Trunk),
        ([-17., 4., 6.], [1.2, 8., 1.2], Trunk),
        ([3., 4., 9.], [1.2, 8., 1.2], Trunk),
        // Boulders.
        ([12., 1., 13.], [3., 2., 2.4], Boulder),
        ([-12., 0.7, 16.], [2.6, 1.4, 2.6], Boulder),
        ([17., 0.6, 3.], [2., 1.2, 3.], Boulder),
        ([-8., 0.8, 22.], [3., 1.6, 2.], Boulder),
        // Fallen logs: waist-high cover.
        ([-2., 0.4, 19.], [6., 0.8, 1.], Log),
        ([20., 0.4, 13.], [1., 0.8, 5.], Log),
    ];
    for (pos, size, ground) in half {
        blocks.push((pos, size, ground));
        blocks.push(([-pos[0], pos[1], -pos[2]], size, ground));
    }
    blocks
}

/// What a Glacier block is made of (how the client draws it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Frost {
    /// The snowfield.
    Snow,
    /// The glacier's walls around the station.
    Cliff,
    /// The landing pad in the middle (the hill).
    Pad,
    /// A station module; its roof can be climbed from a crate.
    Cabin,
    Crate,
    /// A fuel tank.
    Tank,
    /// A block of ice.
    Ice,
    /// A bank of packed snow, 1 m high.
    Ridge,
    /// The radio mast.
    Mast,
}
/// Glacier's collidable geometry: (centre, size, frost). A polar station at
/// night: a landing pad in the middle (the hill), station modules, fuel tanks
/// and blocks of ice around it. Point-symmetric like the other layouts, and
/// it keeps the same places clear (see the tests).
pub fn glacier_blocks() -> Vec<(V3, V3, Frost)> {
    use Frost::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Snow),
        ([0., 3., -30.5], [62., 6., 1.], Cliff),
        ([0., 3., 30.5], [62., 6., 1.], Cliff),
        ([-30.5, 3., 0.], [1., 6., 62.], Cliff),
        ([30.5, 3., 0.], [1., 6., 62.], Cliff),
        ([0., 0.5, 0.], [12., 1., 8.], Pad),
    ];
    // One half of the station; the other is the same turned 180 degrees.
    let half = [
        // Two modules, and the crate that leads onto the first one's roof.
        ([-11., 1.6, 12.], [9., 3.2, 4.5], Cabin),
        ([13., 1.6, 12.], [4.5, 3.2, 9.], Cabin),
        ([-11., 0.55, 8.9], [1.6, 1.1, 1.6], Crate),
        // A bank of snow along the end, climbed in one step.
        ([0., 0.5, 24.5], [14., 1., 4.], Ridge),
        // Cover on the pad, and beside it.
        ([3.4, 1.55, 2.2], [1.6, 1.1, 1.6], Crate),
        ([5.5, 1.1, 9.5], [2.2, 2.2, 5.], Tank),
        // Ice.
        ([12.5, 0.9, -2.8], [2.6, 1.8, 3.], Ice),
        ([-18.5, 1.5, 6.], [3., 3., 2.6], Ice),
        ([18.6, 0.7, 13.5], [2.6, 1.4, 2.4], Ice),
        ([-15., 0.6, 24.], [3., 1.2, 2.4], Ice),
        ([25., 0.6, -4.8], [3., 1.2, 1.], Ice),
        ([-3., 4.5, 16.5], [1., 9., 1.], Mast),
        ([19., 0.55, 2.4], [1.6, 1.1, 1.6], Crate),
    ];
    for (pos, size, frost) in half {
        blocks.push((pos, size, frost));
        blocks.push(([-pos[0], pos[1], -pos[2]], size, frost));
    }
    blocks
}

/// What a Downtown block is made of (how the client draws it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Street {
    Asphalt,
    /// The street fronts around the crossroads.
    Front,
    /// The square in the middle (the hill), one step up.
    Plaza,
    /// A corner shop; its roof can be climbed from the dumpster beside it.
    Shop,
    /// An apartment block, too tall to climb.
    Tower,
    Bus,
    /// A parked car.
    Car,
    Dumpster,
    Barrier,
    Planter,
    Fountain,
    Kiosk,
    /// A street lamp.
    Lamp,
    /// A traffic light.
    Signal,
}
/// Downtown's collidable geometry: (centre, size, street). A city crossroads
/// at nightfall: a square with fountains in the middle (the hill), a shop or
/// an apartment block on each corner, and buses, cars and roadworks in the
/// streets. Point-symmetric like the other layouts, and it keeps the same
/// places clear (see the tests).
pub fn downtown_blocks() -> Vec<(V3, V3, Street)> {
    use Street::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Asphalt),
        ([0., 6., -30.5], [62., 12., 1.], Front),
        ([0., 6., 30.5], [62., 12., 1.], Front),
        ([-30.5, 6., 0.], [1., 12., 62.], Front),
        ([30.5, 6., 0.], [1., 12., 62.], Front),
        ([0., 0.2, 0.], [12., 0.4, 12.], Plaza),
    ];
    // One half of the city; the other is the same turned 180 degrees.
    let half = [
        // The corners: a shop with the dumpster that leads onto its roof, and
        // an apartment block.
        ([-11.5, 1.6, 12.], [9., 3.2, 5.], Shop),
        ([-12.5, 0.55, 8.7], [2.2, 1.1, 1.4], Dumpster),
        ([12.5, 4.5, 12.5], [7., 9., 7.], Tower),
        ([16.8, 0.55, 12.], [1.4, 1.1, 2.2], Dumpster),
        // On the square.
        ([3.6, 1.05, 3.4], [2.8, 1.3, 2.8], Fountain),
        ([-4.6, 0.9, 4.6], [2., 1., 2.], Planter),
        // In the streets.
        // Behind the bus stands a dumpster, the step onto its roof.
        ([4.5, 1.4, 14.], [2.6, 2.8, 9.], Bus),
        ([4.5, 0.55, 19.2], [2.2, 1.1, 1.4], Dumpster),
        ([-3.4, 0.55, 18.4], [3.4, 1.1, 0.8], Barrier),
        ([13.6, 0.75, -3.4], [4.4, 1.5, 2.], Car),
        ([19., 0.75, 3.4], [2., 1.5, 4.4], Car),
        ([25.2, 0.55, -5.], [3.4, 1.1, 0.8], Barrier),
        // Along the pavements.
        ([-21.2, 1.1, 9.4], [2.6, 2.2, 2.], Kiosk),
        ([-10., 0.5, 24.4], [2., 1., 2.], Planter),
        ([8., 0.75, 25.], [4.4, 1.5, 2.], Car),
        ([7.6, 3., 8.2], [0.3, 6., 0.3], Lamp),
        ([-17.6, 3., 8.4], [0.3, 6., 0.3], Lamp),
        ([-6.8, 1.8, 7.6], [0.3, 3.6, 0.3], Signal),
    ];
    for (pos, size, street) in half {
        blocks.push((pos, size, street));
        blocks.push(([-pos[0], pos[1], -pos[2]], size, street));
    }
    blocks
}

/// What a Metro block is made of (how the client draws it).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Metro {
    Floor,
    /// The tiled walls around the station.
    Wall,
    /// The island platform between the tracks (the hill) and the side ones.
    Platform,
    /// A big step up to something higher.
    Steps,
    /// A subway car.
    Train,
    /// A tiled column up to the ceiling.
    Pillar,
    /// The news stand on the platform.
    Kiosk,
    Bench,
    /// The ticket office; the steps beside it lead onto its roof.
    Office,
    /// Ticket gates.
    Gates,
    Vending,
    /// A track workers' cart.
    Cart,
    Barrier,
}
/// The underside of the Metro's ceiling (m).
pub const METRO_CEILING: f32 = 7.;
/// Metro's collidable geometry: (centre, size, metro). The subway station
/// under Downtown: an island platform (the hill) between two tracks with
/// trains standing in them, side platforms, and ticket halls whose offices
/// can be climbed. Point-symmetric like the other layouts, and it keeps the
/// same places clear (see the tests).
pub fn metro_blocks() -> Vec<(V3, V3, Metro)> {
    use Metro::*;
    let mut blocks = vec![
        ([0., -0.5, 0.], [60., 1., 60.], Floor),
        ([0., 6., -30.5], [62., 12., 1.], Wall),
        ([0., 6., 30.5], [62., 12., 1.], Wall),
        ([-30.5, 6., 0.], [1., 12., 62.], Wall),
        ([30.5, 6., 0.], [1., 12., 62.], Wall),
        ([0., 0.5, 0.], [10., 1., 24.], Platform),
    ];
    // One half of the station; the other is the same turned 180 degrees.
    let half = [
        // The island platform.
        ([0., 0.25, 12.7], [6., 0.5, 1.4], Steps),
        ([-3.4, 3.5, 7.5], [0.8, 7., 0.8], Pillar),
        ([3.4, 3.5, 7.5], [0.8, 7., 0.8], Pillar),
        ([0., 2.2, 5.6], [2.4, 2.4, 1.8], Kiosk),
        ([-3.4, 1.25, 3.2], [0.7, 0.5, 2.2], Bench),
        // On the tracks: two coupled cars, and beyond them the work cart.
        ([-8.2, 1.7, 5.], [2.8, 3.4, 12.], Train),
        ([-8.2, 1.7, 18.], [2.8, 3.4, 12.], Train),
        ([-8.2, 0.6, -12.], [2., 1.2, 3.4], Cart),
        // The side platform.
        ([-14.2, 0.5, -11.], [4.4, 1., 12.], Platform),
        ([-14.2, 3.5, -7.], [0.8, 7., 0.8], Pillar),
        ([-14.2, 3.5, -15.], [0.8, 7., 0.8], Pillar),
        ([-15.6, 1.25, -11.], [0.7, 0.5, 2.2], Bench),
        // The ticket hall.
        ([-18.4, 1.6, 10.], [5., 3.2, 5.], Office),
        ([-18.4, 1.1, 13.5], [3., 2.2, 2.], Steps),
        ([-18.4, 0.55, 15.5], [3., 1.1, 2.], Steps),
        ([-20., 0.55, -5.2], [3.6, 1.1, 0.6], Gates),
        ([-28.4, 1.05, 11.], [1.1, 2.1, 2.6], Vending),
        ([-24.6, 3.5, 13.], [0.8, 7., 0.8], Pillar),
        ([-24.6, 3.5, -9.], [0.8, 7., 0.8], Pillar),
        ([-13., 3.5, 5.], [0.8, 7., 0.8], Pillar),
        ([-12.6, 0.55, 22.], [3.4, 1.1, 0.8], Barrier),
        ([3.6, 0.55, 19.6], [3.4, 1.1, 0.8], Barrier),
        ([-13., 0.55, 11.6], [0.8, 1.1, 3.4], Barrier),
    ];
    for (pos, size, metro) in half {
        blocks.push((pos, size, metro));
        blocks.push(([-pos[0], pos[1], -pos[2]], size, metro));
    }
    blocks
}

/// Everything a grenade bounces off: the cover, and the ceiling of a map
/// that has one (bots neither see nor walk on ceilings).
pub fn solids(map: u8) -> Vec<(V3, V3)> {
    let mut boxes = spawn_cover(map);
    if map == MAP_METRO {
        boxes.push(([0., METRO_CEILING + 5., 0.], [62., 10., 62.]));
    }
    boxes
}

/// Interior cover bounding boxes. The server has no physics world, so the
/// spawn check uses the same Foundry blocks and interior cover dimensions.
pub fn spawn_cover(map: u8) -> Vec<(V3, V3)> {
    if map >= crate::plan::FIRST {
        return crate::plan::get(map).unwrap_or_default().blocks();
    }
    if map == crate::MAP_HAVEN {
        return crate::haven::haven().boxes.clone();
    }
    if map == MAP_RANGE {
        return range_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_TIMBERLINE {
        return timberline_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_GLACIER {
        return glacier_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_DOWNTOWN {
        return downtown_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_METRO {
        return metro_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_FOUNDRY {
        return foundry_blocks()
            .into_iter()
            .map(|(p, size, _)| (p, size))
            .collect();
    }
    if map == MAP_SKYREACH {
        let mut boxes = vec![
            ([0., 0.5, 0.], [10.4, 1., 10.4]),
            ([0., 1.5, 0.], [4.4, 1., 4.4]),
        ];
        for (x, z) in [
            (0., 13.),
            (0., -13.),
            (8., 20.),
            (-8., 20.),
            (8., -20.),
            (-8., -20.),
        ] {
            boxes.push(([x, 0.8, z], [4.4, 1.6, 1.4]));
        }
        for x in [-13., 13.] {
            boxes.push(([x, 0.8, 0.], [1.4, 1.6, 4.4]));
        }
        for x in [-1., 1.] {
            for z in [-1., 1.] {
                boxes.push(([x * 12., 1.7, z * 10.5], [3., 3.4, 1.4]));
                boxes.push(([x * 12.8, 1.7, z * 12.7], [1.4, 3.4, 3.]));
                boxes.push(([x * 22., 0.5, z * 10.], [4.4, 1., 4.4]));
                boxes.push(([x * 22., 1.25, z * 10.], [2.2, 0.5, 2.2]));
            }
        }
        return boxes;
    }
    let mut boxes = Vec::from(low_passages());
    for x in [-13., 13.] {
        for z in [-18., -6., 6., 18.] {
            boxes.push(([x, 1.8, z], [5., 3.6, 5.]));
            boxes.push(([x, 3.65, z], [5.1, 0.1, 5.1]));
        }
    }
    for x in [-5., 5.] {
        boxes.push(([x, 1.1, 0.], [3., 2.2, 9.]));
    }
    boxes
}

/// Segment versus an axis-aligned box, using a shared interval along the ray.
pub fn blocks_sight(from: V3, to: V3, centre: V3, size: V3) -> bool {
    let (mut near, mut far) = (0_f32, 1_f32);
    for axis in 0..3 {
        let min = centre[axis] - size[axis] * 0.5;
        let max = centre[axis] + size[axis] * 0.5;
        let delta = to[axis] - from[axis];
        if delta.abs() < f32::EPSILON {
            if from[axis] < min || from[axis] > max {
                return false;
            }
        } else {
            let a = (min - from[axis]) / delta;
            let b = (max - from[axis]) / delta;
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        if near > far {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_spawn_beats_distance_and_ties_use_distance() {
        let hidden = spawn_safety([(false, 5.)].into_iter());
        let exposed = spawn_safety([(true, 30.)].into_iter());
        let exposed_near = spawn_safety([(true, 10.)].into_iter());
        assert!(hidden.compare(exposed).is_gt());
        // Someone standing there sees only that spot, but it is taken.
        let open = spawn_safety([(true, 20.), (true, 25.), (true, 30.)].into_iter());
        let occupied = spawn_safety([(true, 0.1), (false, 25.)].into_iter());
        assert!(open.compare(occupied).is_gt());
        assert!(exposed.compare(exposed_near).is_gt());
    }

    #[test]
    fn sight_segment_must_reach_the_cover() {
        let (centre, size) = ([0., 1., 0.], [2., 2., 2.]);
        assert!(blocks_sight([-2., 1., 0.], [2., 1., 0.], centre, size));
        assert!(!blocks_sight([-3., 1., 0.], [-2., 1., 0.], centre, size));
        assert!(!blocks_sight([-2., 3., 0.], [2., 3., 0.], centre, size));
    }
}
