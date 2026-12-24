//! Grenades, shared by the game and the server so a throw flies the same
//! path everywhere: frag grenades (a timed blast that hurts everyone in
//! range and in sight, thrower included), smoke grenades (a cloud that blocks
//! sight for a while) and flashbangs (blind whoever sees them go off).
//!
//! The flight is a small deterministic simulation: gravity, bounces off the
//! ground, the map's cover boxes (`arena::spawn_cover`) and the arena walls,
//! rolling to a stop. The server runs it for real; clients run the same
//! steps from the thrown position and velocity to draw the grenade.
use crate::V3;

pub const KIND_FRAG: u8 = 0;
pub const KIND_SMOKE: u8 = 1;
pub const KIND_FLASH: u8 = 2;
pub const KINDS: usize = 3;
/// A grenade launcher's shell (not carried like the others): it goes off
/// where it lands.
pub const KIND_SHELL: u8 = 3;
/// Grenades each life starts with: frags, smokes, flashbangs.
pub const CARRY: [u8; KINDS] = [2, 1, 1];
/// Seconds from the throw to the blast (frag), the cloud (smoke) or the
/// flash (flashbang); a shell flies this long at most.
pub const FUSE: [f32; KINDS + 1] = [2.2, 1.2, 1.5, 4.];
/// Frag: full damage within `INNER`, falling to nothing at `RADIUS` (m).
pub const FRAG_DAMAGE: f32 = 120.;
pub const FRAG_INNER: f32 = 1.5;
pub const FRAG_RADIUS: f32 = 6.;
/// A shell in someone's face, how fast it leaves, and what its blast does
/// compared with a frag's.
pub const SHELL_DAMAGE: f32 = 100.;
pub const SHELL_SPEED: f32 = 32.;
/// Smoke cloud radius (m) and how long it lasts (s).
pub const SMOKE_RADIUS: f32 = 4.5;
pub const SMOKE_TIME: f32 = 14.;
/// Flashbang: how far it blinds (m) and for how long at most (s).
pub const FLASH_RADIUS: f32 = 20.;
pub const FLASH_TIME: f32 = 3.5;
/// Throw speed (m/s) and seconds between throws.
pub const THROW_SPEED: f32 = 15.;
pub const THROW_COOLDOWN: f32 = 0.9;
/// The kill-feed weapon index of a frag grenade (after the guns).
pub const WEAPON_FRAG: u8 = crate::GUNS as u8;
/// Simulation step (s).
pub const STEP: f32 = 1. / 120.;

const GRAVITY: f32 = 16.;
const SIZE: f32 = 0.08;
const BOUNCE: f32 = 0.42;
const FRICTION: f32 = 0.72;
/// Grenades stay this far from the arena's edge.
const EDGE: f32 = 0.6;

/// A grenade in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grenade {
    pub kind: u8,
    /// Combatant (server player id) who threw it.
    pub owner: u8,
    pub pos: V3,
    pub vel: V3,
    /// Seconds since the throw.
    pub age: f32,
}

/// Where and how fast a grenade leaves the hand: from the eye, along the
/// view raised a little, plus the thrower's own movement.
pub fn launch(eye: V3, yaw: f32, pitch: f32, carrier_vel: V3) -> (V3, V3) {
    let pitch = (pitch + 0.18).clamp(-1.4, 1.4);
    let dir = [
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ];
    let pos = [
        eye[0] + dir[0] * 0.5,
        eye[1] + dir[1] * 0.5 - 0.1,
        eye[2] + dir[2] * 0.5,
    ];
    let vel = [
        dir[0] * THROW_SPEED + carrier_vel[0] * 0.6,
        dir[1] * THROW_SPEED + carrier_vel[1].max(0.) * 0.6,
        dir[2] * THROW_SPEED + carrier_vel[2] * 0.6,
    ];
    (pos, vel)
}

/// The same for a launcher's shell: straight along the view, faster.
pub fn launch_shell(eye: V3, yaw: f32, pitch: f32) -> (V3, V3) {
    let pitch = (pitch + 0.03).clamp(-1.5, 1.5);
    let dir = [
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ];
    let pos = [0, 1, 2].map(|i| eye[i] + dir[i] * 0.6 - if i == 1 { 0.08 } else { 0. });
    (pos, dir.map(|d| d * SHELL_SPEED))
}

/// Where a shell flying from `from` to `to` runs into someone `height` tall
/// standing at `feet`.
pub fn runs_into(from: V3, to: V3, feet: V3, height: f32) -> Option<V3> {
    (0..=4)
        .map(|k| {
            let t = k as f32 / 4.;
            [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t)
        })
        .find(|p| {
            (p[0] - feet[0]).hypot(p[2] - feet[2]) < 0.5
                && p[1] > feet[1]
                && p[1] < feet[1] + height
        })
}

/// Blast damage of a grenade of `kind` at `distance` metres.
pub fn blast_damage(kind: u8, distance: f32) -> f32 {
    let full = if kind == KIND_SHELL {
        SHELL_DAMAGE / FRAG_DAMAGE
    } else {
        1.
    };
    frag_damage(distance) * full
}
/// The kill-feed weapon index of a blast.
pub fn blast_weapon(kind: u8) -> u8 {
    if kind == KIND_SHELL {
        crate::WEAPON_LAUNCHER
    } else {
        WEAPON_FRAG
    }
}

impl Grenade {
    /// Advances by `dt` seconds (in `STEP`s) against `boxes` (centre, size)
    /// in an arena reaching `half` metres from the middle.
    /// Returns true when the fuse runs out: the blast or cloud is at `pos`.
    pub fn advance(&mut self, dt: f32, boxes: &[(V3, V3)], half: f32) -> bool {
        let steps = (dt / STEP).round().max(1.) as u32;
        for _ in 0..steps {
            let landed = self.step(boxes, half - EDGE);
            if self.age >= FUSE[(self.kind as usize).min(KINDS)]
                || (landed && self.kind == KIND_SHELL)
            {
                return true;
            }
        }
        false
    }
    /// One step; true if it touched something.
    fn step(&mut self, boxes: &[(V3, V3)], wall: f32) -> bool {
        let mut landed = false;
        self.age += STEP;
        self.vel[1] -= GRAVITY * STEP;
        for i in 0..3 {
            self.pos[i] += self.vel[i] * STEP;
        }
        // Ground.
        if self.pos[1] < SIZE {
            self.pos[1] = SIZE;
            self.land(1);
            landed = true;
        }
        // Arena walls.
        for axis in [0, 2] {
            if self.pos[axis].abs() > wall {
                self.pos[axis] = wall.copysign(self.pos[axis]);
                self.land(axis);
                landed = true;
            }
        }
        // Cover: push out along the shallowest side and bounce off it.
        for (centre, size) in boxes {
            let mut depth = [0f32; 3];
            let mut inside = true;
            for i in 0..3 {
                let half = size[i] * 0.5 + SIZE;
                let d = self.pos[i] - centre[i];
                if d.abs() >= half {
                    inside = false;
                    break;
                }
                depth[i] = half - d.abs();
            }
            if !inside {
                continue;
            }
            let axis = (0..3)
                .min_by(|&a, &b| depth[a].total_cmp(&depth[b]))
                .unwrap_or(1);
            let side = if self.pos[axis] >= centre[axis] {
                1.
            } else {
                -1.
            };
            self.pos[axis] = centre[axis] + side * (size[axis] * 0.5 + SIZE);
            self.land(axis);
            landed = true;
        }
        landed
    }
    /// Bounces off a surface across `axis`, losing speed (and rolling to a
    /// stop on the ground).
    fn land(&mut self, axis: usize) {
        if self.vel[axis].abs() < 0.6 && axis == 1 {
            self.vel[1] = 0.;
        } else {
            self.vel[axis] = -self.vel[axis] * BOUNCE;
        }
        for i in 0..3 {
            if i != axis {
                self.vel[i] *= FRICTION;
            }
        }
    }
}

/// Frag damage at `distance` metres from the blast.
pub fn frag_damage(distance: f32) -> f32 {
    if distance >= FRAG_RADIUS {
        0.
    } else if distance <= FRAG_INNER {
        FRAG_DAMAGE
    } else {
        FRAG_DAMAGE * (1. - (distance - FRAG_INNER) / (FRAG_RADIUS - FRAG_INNER))
    }
}

/// Seconds a flashbang `distance` metres away blinds someone. `facing` is
/// the cosine between their view and the direction to the flash: turning
/// away in time saves most of your sight.
pub fn flash_seconds(distance: f32, facing: f32) -> f32 {
    if distance >= FLASH_RADIUS {
        return 0.;
    }
    let near = 1. - distance / FLASH_RADIUS;
    let turned = if facing > 0.5 {
        1.
    } else if facing > -0.2 {
        0.6
    } else {
        0.25
    };
    FLASH_TIME * (0.3 + 0.7 * near) * turned
}

/// Does the line from `from` to `to` pass through a smoke cloud (centres)?
pub fn smoke_blocks(from: V3, to: V3, clouds: &[V3]) -> bool {
    clouds.iter().any(|c| {
        // Closest point on the segment to the cloud's centre.
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let t = if len2 > 0. {
            (((c[0] - from[0]) * d[0] + (c[1] - from[1]) * d[1] + (c[2] - from[2]) * d[2]) / len2)
                .clamp(0., 1.)
        } else {
            0.
        };
        let p = [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t];
        let dist2 = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
        dist2 < (SMOKE_RADIUS * 0.85).powi(2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_thrown_grenade_lands_bounces_and_goes_off_on_time() {
        let (pos, vel) = launch([0., 1.6, 0.], 0., 0., [0.; 3]);
        let mut g = Grenade {
            kind: KIND_FRAG,
            owner: 0,
            pos,
            vel,
            age: 0.,
        };
        let mut t = 0.;
        let mut blew = false;
        while t < 3. && !blew {
            blew = g.advance(1. / 30., &[], 30.);
            t += 1. / 30.;
        }
        assert!(blew);
        assert!((g.age - FUSE[0]).abs() < 0.05, "age {}", g.age);
        // Thrown forward (-Z) and come to rest on the ground.
        assert!(g.pos[2] < -8., "{:?}", g.pos);
        assert!(g.pos[1] < 0.2, "{:?}", g.pos);
    }
    #[test]
    fn a_shell_goes_off_where_it_lands() {
        let wall = ([0., 2., -10.], [6., 4., 1.]);
        let (pos, vel) = launch_shell([0., 1.6, 0.], 0., 0.);
        let mut g = Grenade {
            kind: KIND_SHELL,
            owner: 0,
            pos,
            vel,
            age: 0.,
        };
        assert!(g.advance(1.5, &[wall], 30.));
        assert!(g.age < 1., "at once: {}", g.age);
        assert!((g.pos[2] + 9.4).abs() < 0.3, "{:?}", g.pos);
        assert!(blast_damage(KIND_SHELL, 1.) >= 100.);
        assert!(blast_damage(KIND_SHELL, 3.) < blast_damage(KIND_FRAG, 3.));
    }
    #[test]
    fn grenades_bounce_off_cover_and_walls() {
        let wall = ([0., 2., -4.], [6., 4., 1.]);
        let (pos, vel) = launch([0., 1.6, 0.], 0., -0.1, [0.; 3]);
        let mut g = Grenade {
            kind: KIND_SMOKE,
            owner: 0,
            pos,
            vel,
            age: 0.,
        };
        g.advance(1.2, &[wall], 30.);
        assert!(g.pos[2] > -3.4, "stayed in front of the wall: {:?}", g.pos);
        let mut far = g;
        far.pos = [28., 1., 0.];
        far.vel = [30., 0., 0.];
        far.age = 0.;
        far.advance(0.5, &[], 30.);
        assert!(far.pos[0] <= 29.4);
    }
    #[test]
    fn flashbangs_blind_most_up_close_and_when_looked_at() {
        assert!(flash_seconds(1., 1.) > flash_seconds(12., 1.));
        assert!(flash_seconds(5., 1.) > 3. * flash_seconds(5., -1.));
        assert_eq!(flash_seconds(FLASH_RADIUS, 1.), 0.);
    }
    #[test]
    fn frag_damage_falls_off_and_smoke_blocks_sight() {
        assert_eq!(frag_damage(1.), FRAG_DAMAGE);
        assert!(frag_damage(4.) < FRAG_DAMAGE && frag_damage(4.) > 0.);
        assert_eq!(frag_damage(FRAG_RADIUS), 0.);
        let cloud = [[0., 1., 0.]];
        assert!(smoke_blocks([-10., 1., 0.], [10., 1., 0.], &cloud));
        assert!(!smoke_blocks([-10., 1., 10.], [10., 1., 10.], &cloud));
    }
}
