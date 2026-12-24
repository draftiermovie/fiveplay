//! Battle royale: everyone drops onto `haven` with a sidearm, finds the rest
//! there, and has one life. A zone closes in; the last one alive wins.
use crate::{GUNS, WEAPON_CROSSBOW, WEAPON_LAUNCHER, WEAPON_SHIELD, haven::HALF};

/// Bits in the snapshot for loot taken; `haven` has no more spots.
pub const LOOT: usize = 64;
/// How high the drop starts, and how fast one glides down and along.
pub const DROP_HEIGHT: f32 = 75.;
pub const GLIDE_FALL: f32 = 7.;
pub const DIVE_FALL: f32 = 18.;
pub const GLIDE_SPEED: f32 = 16.;
/// The gun everyone starts with.
pub const FIRST_GUN: usize = 4;
/// Armour a plate gives, and the most one can wear.
pub const PLATE: f32 = 50.;
pub const PLATES_MAX: f32 = 100.;
/// Seconds the match goes on once only bots are left.
pub const BOTS_LEFT: f32 = 5.;

/// What a loot spot holds besides guns (their weapon numbers).
pub const MEDKIT: u8 = 20;
pub const PLATES: u8 = 21;
pub const GRENADES: u8 = 22;
pub const AMMO: u8 = 23;

fn mix(seed: u32, i: u32) -> u32 {
    let mut x = (seed ^ i.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ x >> 16
}
/// What lies at loot spot `index` in the match with this `seed`.
pub fn loot(seed: u32, index: usize) -> u8 {
    const TABLE: [(u8, u32); 13] = [
        (0, 13),
        (1, 12),
        (2, 7),
        (3, 11),
        (5, 6),
        (6, 9),
        (WEAPON_CROSSBOW, 6),
        (WEAPON_LAUNCHER, 3),
        (WEAPON_SHIELD, 4),
        (MEDKIT, 11),
        (PLATES, 9),
        (GRENADES, 5),
        (AMMO, 4),
    ];
    let mut roll = mix(seed, index as u32) % 100;
    for (kind, chance) in TABLE {
        if roll < chance {
            return kind;
        }
        roll -= chance;
    }
    AMMO
}
pub fn is_gun(kind: u8) -> bool {
    (kind as usize) < GUNS
}

/// One round of the zone: seconds it waits, seconds it closes, the radius it
/// ends at, and what being outside costs (health a second).
const STAGES: [(f32, f32, f32, f32); 6] = [
    (45., 35., 70., 2.),
    (30., 28., 42., 4.),
    (25., 22., 24., 6.),
    (20., 18., 12., 9.),
    (15., 15., 5., 12.),
    (15., 20., 0., 16.),
];

/// The safe circle, now and next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zone {
    pub centre: [f32; 2],
    pub radius: f32,
    pub next: [f32; 2],
    pub next_radius: f32,
    /// Seconds until it starts closing, or until it is there.
    pub timer: f32,
    pub stage: u8,
    pub closing: bool,
    /// Where it started closing from.
    from: ([f32; 2], f32),
    seed: u32,
}
impl Zone {
    pub fn new(seed: u32) -> Self {
        let mut zone = Self {
            // Reaches every corner.
            radius: HALF * 1.45,
            seed,
            ..Default::default()
        };
        zone.plan();
        zone
    }
    /// From the parts in a snapshot.
    pub fn shown(
        centre: [f32; 2],
        radius: f32,
        next: [f32; 2],
        next_radius: f32,
        timer: f32,
        stage: u8,
        closing: bool,
    ) -> Self {
        Self {
            centre,
            radius,
            next,
            next_radius,
            timer,
            stage,
            closing,
            ..Default::default()
        }
    }
    /// Picks the next circle, inside this one and on the island.
    fn plan(&mut self) {
        let Some(&(wait, _, radius, _)) = STAGES.get(self.stage as usize) else {
            return;
        };
        let roll = |i| mix(self.seed, 1000 + self.stage as u32 * 2 + i) as f32 / u32::MAX as f32;
        let (angle, away) = (roll(0) * std::f32::consts::TAU, roll(1).sqrt());
        let room = (self.radius - radius).max(0.) * away;
        let land = HALF - radius.min(HALF * 0.8);
        self.next = [
            (self.centre[0] + angle.cos() * room).clamp(-land, land),
            (self.centre[1] + angle.sin() * room).clamp(-land, land),
        ];
        self.next_radius = radius;
        self.timer = wait;
        self.closing = false;
    }
    pub fn step(&mut self, dt: f32) {
        let Some(&(_, close, ..)) = STAGES.get(self.stage as usize) else {
            self.timer = 0.;
            return;
        };
        self.timer -= dt;
        if self.closing {
            let k = (1. - self.timer / close).clamp(0., 1.);
            let (centre, radius) = self.from;
            self.radius = radius + (self.next_radius - radius) * k;
            self.centre = [0, 1].map(|i| centre[i] + (self.next[i] - centre[i]) * k);
        }
        if self.timer > 0. {
            return;
        }
        if self.closing {
            self.stage += 1;
            self.closing = false;
            self.timer = 0.;
            self.plan();
        } else {
            self.from = (self.centre, self.radius);
            self.closing = true;
            self.timer = close;
        }
    }
    pub fn outside(&self, x: f32, z: f32) -> bool {
        (x - self.centre[0]).hypot(z - self.centre[1]) > self.radius
    }
    /// Health a second lost outside.
    pub fn damage(&self) -> f32 {
        STAGES[(self.stage as usize).min(STAGES.len() - 1)].3
    }
}

/// The match in a snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoyaleState {
    pub seed: u32,
    /// Loot spots emptied (bit `i` = spot `i`).
    pub taken: u64,
    pub zone: Zone,
    /// Per player: the guns they have (bits), their armour, and the place
    /// they finished in (0: still in it).
    pub guns: [u16; crate::MAX_PLAYERS],
    pub plates: [u8; crate::MAX_PLAYERS],
    pub places: [u8; crate::MAX_PLAYERS],
}
impl RoyaleState {
    pub fn has(&self, id: u8, gun: usize) -> bool {
        self.guns
            .get(id as usize)
            .is_some_and(|g| g & (1 << gun) != 0)
    }
}

/// Where player `slot` of `count` starts the drop: spread along a line over
/// the island that differs every match.
pub fn drop_point(seed: u32, slot: usize, count: usize) -> [f32; 3] {
    let angle = mix(seed, 77) as f32 / u32::MAX as f32 * std::f32::consts::TAU;
    let along = (slot as f32 + 0.5) / count.max(1) as f32 * 2. - 1.;
    let (x, z) = (angle.cos() * along * 62., angle.sin() * along * 62.);
    [x, DROP_HEIGHT, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_closes_step_by_step_within_itself() {
        for seed in 0..40 {
            let mut zone = Zone::new(seed);
            assert!(!zone.outside(HALF, HALF));
            let mut time = 0.;
            let mut before = zone;
            while (zone.stage as usize) < STAGES.len() {
                zone.step(1. / 30.);
                time += 1. / 30.;
                assert!(zone.radius <= before.radius + 1e-3);
                if zone.stage != before.stage && zone.next_radius < zone.radius {
                    let off = (zone.next[0] - zone.centre[0]).hypot(zone.next[1] - zone.centre[1]);
                    assert!(off + zone.next_radius <= zone.radius + 0.1, "seed {seed}");
                }
                assert!(zone.next.iter().all(|c| c.abs() <= HALF));
                before = zone;
                assert!(time < 400.);
            }
            assert!(zone.radius < 0.01 && time > 240.);
            assert!(zone.outside(zone.centre[0] + 1., zone.centre[1]));
        }
    }
    #[test]
    fn every_match_has_guns_and_medkits() {
        let spots = crate::haven::haven().loot.len();
        for seed in 0..60 {
            let all: Vec<u8> = (0..spots).map(|i| loot(seed, i)).collect();
            assert!(
                all.iter().filter(|k| is_gun(**k)).count() >= 24,
                "seed {seed}"
            );
            assert!(
                all.contains(&MEDKIT) && all.contains(&PLATES),
                "seed {seed}"
            );
        }
    }
    #[test]
    fn the_drop_starts_over_the_island() {
        for seed in 0..20 {
            for slot in 0..16 {
                let [x, y, z] = drop_point(seed, slot, 16);
                assert!(x.hypot(z) < 65. && y > 50.);
            }
        }
    }
}
