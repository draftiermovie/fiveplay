//! Named arena areas. Signs and the spectator location share these names.

use crate::game::Map;
use bevy::prelude::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

pub struct Sign {
    pub position: Vec3,
    /// Rotation around Y, with the face pointing along +Z at zero.
    pub yaw: f32,
}

struct Area {
    name: &'static str,
    x: [f32; 2],
    z: [f32; 2],
    height: [f32; 2],
    signs: &'static [Sign],
}

const FLOOR: [f32; 2] = [-0.4, f32::INFINITY];
const PASSAGE: [f32; 2] = [-0.4, 1.4];
const DECK: [f32; 2] = [1.7, f32::INFINITY];

const fn sign(x: f32, y: f32, z: f32, yaw: f32) -> Sign {
    Sign {
        position: Vec3::new(x, y, z),
        yaw,
    }
}

const fn area(
    name: &'static str,
    x: [f32; 2],
    z: [f32; 2],
    height: [f32; 2],
    signs: &'static [Sign],
) -> Area {
    Area {
        name,
        x,
        z,
        height,
        signs,
    }
}

// More specific areas come first, so a passage or deck wins over its hall or yard.
const SECTOR_05: &[Area] = &[
    area(
        "NORTH UNDERPASS",
        [-2.5, 2.5],
        [-12., -8.],
        PASSAGE,
        &[sign(0., 1.78, -11.55, PI), sign(0., 1.78, -8.45, 0.)],
    ),
    area(
        "SOUTH UNDERPASS",
        [-2.5, 2.5],
        [8., 12.],
        PASSAGE,
        &[sign(0., 1.78, 8.45, PI), sign(0., 1.78, 11.55, 0.)],
    ),
    area(
        "WEST CARGO",
        [-10., 0.],
        [-7., 7.],
        FLOOR,
        &[sign(-5., 1.65, -4.56, PI), sign(-5., 1.65, 4.56, 0.)],
    ),
    area(
        "EAST CARGO",
        [0., 10.],
        [-7., 7.],
        FLOOR,
        &[sign(5., 1.65, -4.56, PI), sign(5., 1.65, 4.56, 0.)],
    ),
    area(
        "NORTH HALL",
        [-30., 30.],
        [-30., -7.],
        FLOOR,
        &[sign(0., 2.7, -29.29, 0.)],
    ),
    area(
        "SOUTH HALL",
        [-30., 30.],
        [7., 30.],
        FLOOR,
        &[sign(0., 2.7, 29.29, PI)],
    ),
    area(
        "WEST HALL",
        [-30., -10.],
        [-7., 7.],
        FLOOR,
        &[sign(-29.29, 2.7, 0., FRAC_PI_2)],
    ),
    area(
        "EAST HALL",
        [10., 30.],
        [-7., 7.],
        FLOOR,
        &[sign(29.29, 2.7, 0., -FRAC_PI_2)],
    ),
];

const SKYREACH: &[Area] = &[
    area(
        "HILL",
        [-13., 13.],
        [-9., 9.],
        FLOOR,
        &[sign(0., 2.12, -2.25, PI), sign(0., 2.12, 2.25, 0.)],
    ),
    area(
        "WEST PERCHES",
        [-30., -13.],
        [-30., 30.],
        FLOOR,
        &[
            sign(-20.86, 1.75, -10., FRAC_PI_2),
            sign(-20.86, 1.75, 10., FRAC_PI_2),
        ],
    ),
    area(
        "EAST PERCHES",
        [13., 30.],
        [-30., 30.],
        FLOOR,
        &[
            sign(20.86, 1.75, -10., -FRAC_PI_2),
            sign(20.86, 1.75, 10., -FRAC_PI_2),
        ],
    ),
    area(
        "NORTH WALL",
        [-13., 13.],
        [-30., -9.],
        FLOOR,
        &[sign(0., 1.78, -13.74, PI), sign(0., 1.78, -12.26, 0.)],
    ),
    area(
        "SOUTH WALL",
        [-13., 13.],
        [9., 30.],
        FLOOR,
        &[sign(0., 1.78, 12.26, PI), sign(0., 1.78, 13.74, 0.)],
    ),
];

const FOUNDRY: &[Area] = &[
    area(
        "NORTH UPPER DECK",
        [-9.3, 9.3],
        [-26.7, -21.3],
        DECK,
        &[sign(-4.5, 2.78, -21.46, 0.), sign(0., 3.65, -29.43, 0.)],
    ),
    area(
        "SOUTH UPPER DECK",
        [-9.3, 9.3],
        [21.3, 26.7],
        DECK,
        &[sign(4.5, 2.78, 21.46, PI), sign(0., 3.65, 29.43, PI)],
    ),
    area(
        "FURNACE",
        [-6.2, 6.2],
        [-6.2, 6.2],
        FLOOR,
        &[sign(0., 1.66, -1.06, PI), sign(0., 1.66, 1.06, 0.)],
    ),
    area(
        "WEST CONTAINERS",
        [-30., -6.2],
        [-18., 18.],
        FLOOR,
        &[sign(-14.65, 3.3, 4., FRAC_PI_2)],
    ),
    area(
        "EAST CONTAINERS",
        [6.2, 30.],
        [-18., 18.],
        FLOOR,
        &[sign(14.65, 3.3, -4., -FRAC_PI_2)],
    ),
    area(
        "NORTH YARD",
        [-30., 30.],
        [-30., -6.2],
        FLOOR,
        &[sign(-15., 2.25, -29.43, 0.)],
    ),
    area(
        "SOUTH YARD",
        [-30., 30.],
        [6.2, 30.],
        FLOOR,
        &[sign(15., 2.25, 29.43, PI)],
    ),
];

fn areas(map: Map) -> &'static [Area] {
    match map {
        Map::Sector05 => SECTOR_05,
        Map::Skyreach => SKYREACH,
        Map::Foundry => FOUNDRY,
    }
}

pub fn signs(map: Map) -> impl Iterator<Item = (&'static str, &'static Sign)> {
    areas(map)
        .iter()
        .flat_map(|area| area.signs.iter().map(move |sign| (area.name, sign)))
}

/// Looks up the combatant's feet so the chase camera can't pick a different area.
pub fn at(map: Map, feet: Vec3) -> Option<&'static str> {
    areas(map)
        .iter()
        .find(|area| {
            (area.x[0]..=area.x[1]).contains(&feet.x)
                && (area.z[0]..=area.z[1]).contains(&feet.z)
                && (area.height[0]..=area.height[1]).contains(&feet.y)
        })
        .map(|area| area.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_passages_and_upper_decks_from_the_area_around_them() {
        assert_eq!(
            at(Map::Sector05, Vec3::new(0., 0., -10.)),
            Some("NORTH UNDERPASS")
        );
        assert_eq!(
            at(Map::Sector05, Vec3::new(0., 1.72, -10.)),
            Some("NORTH HALL")
        );
        assert_eq!(at(Map::Foundry, Vec3::new(0., 0., 24.)), Some("SOUTH YARD"));
        assert_eq!(
            at(Map::Foundry, Vec3::new(0., 2., 24.)),
            Some("SOUTH UPPER DECK")
        );
    }

    #[test]
    fn each_landmark_shares_its_hud_name_with_its_signs() {
        for map in Map::ALL {
            for area in areas(map) {
                assert!(signs(map).any(|(name, _)| name == area.name));
            }
            assert_eq!(at(map, Vec3::new(0., -2., 0.)), None);
        }
        assert_eq!(
            at(Map::Skyreach, Vec3::new(22., 1.5, -10.)),
            Some("EAST PERCHES")
        );
    }
}
