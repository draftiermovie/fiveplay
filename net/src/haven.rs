//! HAVEN: the 200 m island battle royale is played on. A town on a
//! crossroads, a container port, a forest, a farm and a radar station, with
//! houses one can walk into. What stands where is worked out once, for the
//! server (boxes, loot) and the game (models) alike.
use crate::V3;
use std::sync::OnceLock;

/// How far the island reaches from the middle (m).
pub const HALF: f32 = 100.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    House,
    Barn,
    /// One step of the station's hill.
    Terrace,
    Radar,
    Container,
    Crate,
    Hay,
    Fence,
    Pine,
    Rock,
    Car,
    Bus,
    Kiosk,
    /// Only painted on the ground.
    Road,
}
impl Kind {
    /// Width, height and depth before turning.
    pub fn size(self) -> V3 {
        match self {
            Kind::House => [8., 3.5, 7.],
            Kind::Barn => [14., 5.3, 9.],
            Kind::Terrace => [20., 1., 20.],
            Kind::Radar => [4., 3.5, 4.],
            Kind::Container => [6., 2.5, 2.5],
            Kind::Crate => [2., 1.5, 2.],
            Kind::Hay => [2., 1.5, 1.5],
            Kind::Fence => [4., 1., 0.4],
            Kind::Pine => [1., 7., 1.],
            Kind::Rock => [3., 1.5, 3.],
            Kind::Car => [4.5, 1.5, 2.],
            Kind::Bus => [9.5, 3., 2.5],
            Kind::Kiosk => [2.5, 2.5, 2.],
            Kind::Road => [1., 0., 1.],
        }
    }
}
/// Something standing on the island: its foot, a quarter turned or not.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: Kind,
    pub at: V3,
    pub turned: bool,
    pub size: V3,
}
impl Prop {
    /// Its outline, turned: the middle and the size.
    pub fn outline(&self) -> (V3, V3) {
        let [w, h, d] = self.size;
        let size = if self.turned { [d, h, w] } else { [w, h, d] };
        ([self.at[0], self.at[1] + h * 0.5, self.at[2]], size)
    }
}
#[derive(Default)]
pub struct Haven {
    pub props: Vec<Prop>,
    /// Everything solid (middle, size).
    pub boxes: Vec<(V3, V3)>,
    /// Where loot lies (on the floor).
    pub loot: Vec<V3>,
}

pub fn haven() -> &'static Haven {
    static HAVEN: OnceLock<Haven> = OnceLock::new();
    HAVEN.get_or_init(build)
}

/// The walls and flat roof of a building with a door in the front and the
/// back and a window in both sides, around the middle of its floor.
pub fn walls(kind: Kind) -> Vec<(V3, V3)> {
    const T: f32 = 0.3;
    let [w, top, d] = kind.size();
    let h = top - T;
    let (door, door_top) = if kind == Kind::Barn {
        (3., 3.2)
    } else {
        (2., 2.4)
    };
    let mut out = vec![([0., h + T * 0.5, 0.], [w, T, d])];
    for side in [-1., 1.] {
        let z = side * (d - T) * 0.5;
        let part = (w - door) * 0.5;
        for end in [-1., 1.] {
            let x = end * (door + part) * 0.5;
            out.push(([x, h * 0.5, z], [part, h, T]));
        }
        out.push(([0., (h + door_top) * 0.5, z], [door, h - door_top, T]));
        let (x, long) = (side * (w - T) * 0.5, d - 2. * T);
        out.push(([x, 0.5, 0.], [T, 1., long]));
        out.push(([x, (h + 2.2) * 0.5, 0.], [T, h - 2.2, long]));
        let part = (long - 2.) * 0.5;
        for end in [-1., 1.] {
            out.push(([x, 1.6, end * (2. + part) * 0.5], [T, 1.2, part]));
        }
    }
    out
}
/// `v` a quarter turned (as a yaw of 90 degrees does).
fn turn(v: V3, turned: bool) -> V3 {
    if turned { [v[2], v[1], -v[0]] } else { v }
}

impl Haven {
    fn put(&mut self, kind: Kind, x: f32, y: f32, z: f32, turned: bool) {
        self.sized(kind, [x, y, z], turned, kind.size());
    }
    fn sized(&mut self, kind: Kind, at: V3, turned: bool, size: V3) {
        let prop = Prop {
            kind,
            at,
            turned,
            size,
        };
        self.props.push(prop);
        match kind {
            Kind::Road => {}
            Kind::House | Kind::Barn => {
                for (c, s) in walls(kind) {
                    let c = turn(c, turned);
                    let s = if turned { [s[2], s[1], s[0]] } else { s };
                    let c = [c[0] + at[0], c[1] + at[1], c[2] + at[2]];
                    self.boxes.push((c, s));
                }
            }
            _ => self.boxes.push(prop.outline()),
        }
    }
    fn loot(&mut self, x: f32, y: f32, z: f32) {
        self.loot.push([x, y, z]);
    }
    /// A house with loot inside, and a crate to get on the roof from.
    fn house(&mut self, x: f32, z: f32, turned: bool) {
        self.put(Kind::House, x, 0., z, turned);
        for spot in [[-2., 0., -1.], [2., 0., 1.]] {
            let p = turn(spot, turned);
            self.loot(x + p[0], 0., z + p[2]);
        }
        let c = turn([-5.2, 0., 1.6], turned);
        self.put(Kind::Crate, x + c[0], 0., z + c[2], turned);
    }
    fn barn(&mut self, x: f32, z: f32, turned: bool) {
        self.put(Kind::Barn, x, 0., z, turned);
        for spot in [[-5., 0., -2.], [5., 0., 2.], [-5., 0., 2.]] {
            let p = turn(spot, turned);
            self.loot(x + p[0], 0., z + p[2]);
        }
        for spot in [[4.8, 0., -2.6], [-2., 0., 0.4]] {
            let p = turn(spot, turned);
            self.put(Kind::Hay, x + p[0], 0., z + p[2], turned);
        }
    }
    /// Is there room for something `r` metres around (x, z)?
    fn free(&self, x: f32, z: f32, r: f32) -> bool {
        self.props.iter().all(|p| {
            let (c, s) = p.outline();
            (x - c[0]).abs() > s[0] * 0.5 + r || (z - c[2]).abs() > s[2] * 0.5 + r
        }) && self
            .loot
            .iter()
            .all(|l| (l[0] - x).hypot(l[2] - z) > r + 1.)
    }
}

fn build() -> Haven {
    use Kind::*;
    let mut h = Haven {
        boxes: vec![([0., -0.5, 0.], [2. * HALF + 8., 1., 2. * HALF + 8.])],
        ..Default::default()
    };
    // The crossroads.
    h.sized(Road, [0., 0., 0.], false, [2. * HALF, 0., 8.]);
    h.sized(Road, [0., 0., 0.], true, [2. * HALF, 0., 8.]);

    // The town.
    for (x, z, turned) in [
        (-16.5, -14.5, false),
        (16.5, -14.5, false),
        (-16.5, 14.5, false),
        (16.5, 14.5, false),
        (-32.5, -15.5, true),
        (32.5, 15.5, true),
        (-32.5, 15.5, true),
        (32.5, -15.5, true),
    ] {
        h.house(x, z, turned);
    }
    h.put(Bus, -24., 0., -2.2, false);
    for (x, z, turned) in [
        (-9., 2.2, false),
        (12., -2.3, false),
        (26., 2.1, false),
        (2.2, -20., true),
        (-2.2, 24., true),
    ] {
        h.put(Car, x, 0., z, turned);
    }
    h.put(Kiosk, 6.5, 0., 7., false);
    h.put(Kiosk, -6.5, 0., -7., false);
    h.loot(8.5, 0., 5.5);
    h.loot(-8.5, 0., -5.5);

    // The port: rows of containers, some two high.
    for row in 0..4 {
        for i in 0..5 {
            if (row * 5 + i) % 7 == 3 {
                continue;
            }
            let (x, z) = (42. + i as f32 * 11., -84. + row as f32 * 9.);
            let turned = (row + i) % 3 == 1;
            h.put(Container, x, 0., z, turned);
            if (row * 3 + i) % 4 == 0 {
                h.put(Container, x, 2.5, z, turned);
                h.put(Crate, x + 4.4, 0., z + 1.4, false);
            }
        }
    }
    for (x, z) in [
        (47.5, -79.5),
        (58.5, -70.5),
        (69.5, -79.5),
        (80.5, -61.5),
        (91.5, -88.5),
        (36.5, -61.5),
    ] {
        h.loot(x, 0., z);
    }
    h.house(86.5, -40.5, true);
    h.house(52.5, -40.5, false);

    // The forest.
    h.house(-58.5, -58.5, false);
    h.house(-80.5, -80.5, true);
    h.house(-44.5, -84.5, false);
    for (x, z) in [(-70.5, -68.5), (-88.5, -56.5), (-60.5, -88.5)] {
        h.loot(x, 0., z);
    }

    // The farm.
    h.barn(-62.5, 66.5, false);
    h.barn(-84.5, 48.5, true);
    h.house(-42.5, 48.5, false);
    for (x, z) in [
        (-70., 82.),
        (-66., 84.),
        (-52., 82.),
        (-74., 52.),
        (-58., 50.),
        (-46., 74.),
    ] {
        h.put(Hay, x, 0., z, x > -60.);
    }
    for i in 0..5 {
        h.put(Fence, -78. + i as f32 * 8., 0., 90., false);
        h.put(Fence, -36., 0., 58. + i as f32 * 7., true);
    }
    h.loot(-60.5, 0., 84.5);

    // The radar station on its hill.
    for step in 0..4 {
        let wide = 20. - step as f32 * 4.;
        h.sized(Terrace, [64., step as f32, 64.], false, [wide, 1., wide]);
    }
    h.put(Radar, 64., 4., 64., false);
    h.loot(60.5, 4., 61.5);
    h.loot(67.5, 4., 66.5);
    h.house(42.5, 50.5, true);
    h.house(86.5, 50.5, true);
    h.house(62.5, 88.5, false);
    h.put(Container, 82., 0., 70., true);
    h.put(Container, 46., 0., 76., false);

    // Lone houses along the roads out.
    h.house(12.5, -62.5, false);
    h.house(-12.5, 62.5, false);
    h.house(-66.5, 11.5, true);
    h.house(66.5, -11.5, true);
    h.put(Car, -2.2, 0., -48., true);
    h.put(Car, 2.3, 0., 70., true);
    h.put(Car, -52., 0., -2.2, false);
    h.put(Bus, 56., 0., 2.2, false);

    // Trees and rocks: thick in the forest, here and there elsewhere.
    let mut seed = 0x51ab_u64;
    let mut rand = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut plant = |h: &mut Haven, step: usize, area: [i32; 4], chance: f32| {
        for x in (area[0]..area[1]).step_by(step) {
            for z in (area[2]..area[3]).step_by(step) {
                let wide = step as f32 * 0.5;
                let (px, pz) = (x as f32 + rand() * wide, z as f32 + rand() * wide);
                let (keep, rock) = (rand() < chance, rand() < 0.25);
                let kind = if rock { Rock } else { Pine };
                if keep && h.free(px, pz, if rock { 3. } else { 2.4 }) {
                    h.put(kind, px, 0., pz, false);
                }
            }
        }
    };
    plant(&mut h, 7, [-96, -34, -96, -34], 0.9);
    plant(&mut h, 12, [-94, 94, -94, 94], 0.6);
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAP_HAVEN, nav::Nav, royale::LOOT};

    #[test]
    fn everyone_can_reach_all_the_loot() {
        let island = haven();
        assert!(island.loot.len() <= LOOT, "{} spots", island.loot.len());
        assert!(island.loot.len() > 50);
        let nav = Nav::new(MAP_HAVEN);
        let start = nav.nearest(0.5, 0.5).unwrap();
        for &[x, y, z] in &island.loot {
            let floor = nav.height_at(x, z);
            assert_eq!(floor, Some(y), "the floor at {x} {z}");
            let spot = nav.nearest(x, z).unwrap();
            assert!(nav.path(start, spot).is_some(), "no way to {x} {z}");
        }
    }
    #[test]
    fn doors_line_up_with_the_walls() {
        for kind in [Kind::House, Kind::Barn] {
            for (c, s) in walls(kind) {
                for i in [0, 2] {
                    assert!(c[i].abs() + s[i] * 0.5 <= kind.size()[i] * 0.5 + 1e-3);
                }
                assert!(c[1] + s[1] * 0.5 <= kind.size()[1] + 1e-3);
                // Nobody stands in the doorway.
                let door = c[0].abs() < s[0] * 0.5 + 0.9 && c[1] - s[1] * 0.5 < 2.3;
                assert!(!(door && c[2].abs() > 2.), "{c:?} {s:?}");
            }
        }
    }
}
