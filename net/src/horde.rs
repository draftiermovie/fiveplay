//! Zombie waves: everyone together against waves of the undead. The server
//! runs this for online matches and the game itself runs it offline, so both
//! play the same.
//!
//! Zombies come out of the ground at the arena's edges and take the shortest
//! way to the nearest living player over the navigation grid, clambering
//! over whatever is in the way (nowhere is out of reach). They only have
//! their claws. A wave ends when its last zombie is down; then there is a
//! short break, the dead come back and everyone is resupplied. Surviving
//! `LAST_WAVE` waves wins; everyone down at once loses.
use crate::{
    V3,
    nav::{Cell, Nav, STEP},
};
use std::{cmp::Reverse, collections::BinaryHeap};

pub const LAST_WAVE: u8 = 15;
/// Most zombies in the arena at once; the rest of the wave waits.
pub const MAX_ZOMBIES: usize = 24;
/// Seconds between waves, and before the first.
pub const BREAK: f32 = 10.;
const FIRST_BREAK: f32 = 6.;
/// Seconds a zombie takes to climb out of the ground.
pub const RISE: f32 = 1.2;
/// Zombie ids, apart from the players' (they share `ClientMsg::Hit` and
/// `ServerMsg::Kill`). Each new zombie gets the next free one.
const IDS: std::ops::RangeInclusive<u8> = 32..=250;
pub fn is_zombie(id: u8) -> bool {
    IDS.contains(&id)
}

pub const WALKER: u8 = 0;
/// Quick and frail, from wave 3.
pub const RUNNER: u8 = 1;
/// Big, slow and tough, from wave 5.
pub const BRUTE: u8 = 2;
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub health: f32,
    pub speed: f32,
    pub damage: f32,
    /// How far its claws reach (m), and its size.
    pub reach: f32,
    pub scale: f32,
    /// Seconds from raising its arm to the blow.
    pub swing: f32,
}
pub const fn rule(kind: u8) -> Rule {
    match kind {
        RUNNER => Rule {
            health: 60.,
            speed: 4.3,
            damage: 10.,
            reach: 1.4,
            scale: 0.94,
            swing: 0.35,
        },
        BRUTE => Rule {
            health: 480.,
            speed: 1.9,
            damage: 34.,
            reach: 2.,
            scale: 1.4,
            swing: 0.65,
        },
        _ => Rule {
            health: 90.,
            speed: 2.3,
            damage: 14.,
            reach: 1.5,
            scale: 1.,
            swing: 0.45,
        },
    }
}
/// Hit areas above a zombie's feet: (height, radius, damage multiplier), the
/// head first. `low`: crawling under a low roof.
pub fn hitboxes(kind: u8, low: bool) -> [(f32, f32, f32); 4] {
    let scale = rule(kind).scale;
    let height = scale * if low { 0.5 } else { 1. };
    [
        (1.62, 0.19, 2.5),
        (1.25, 0.31, 1.),
        (0.88, 0.27, 1.),
        (0.42, 0.25, 0.75),
    ]
    .map(|(y, r, m)| (y * height, r * scale, m))
}

/// How many zombies wave `wave` has for `people` players.
pub fn wave_size(wave: u8, people: usize) -> u16 {
    let (wave, mates) = (wave as u16, people.max(1) as u16 - 1);
    (4 + 2 * wave) + mates * (2 + wave)
}
/// How many of them may be in the arena at once.
fn crowd(wave: u8, people: usize) -> usize {
    (7 + wave as usize + 3 * (people.max(1) - 1)).min(MAX_ZOMBIES)
}

#[derive(Clone, Debug)]
pub struct Zombie {
    pub id: u8,
    pub kind: u8,
    pub health: f32,
    full: f32,
    speed: f32,
    pub feet: V3,
    pub yaw: f32,
    /// Seconds since it appeared; it lies in the ground for the first `RISE`.
    age: f32,
    /// Seconds until the raised arm comes down (0: arm not raised), and
    /// until it can be raised again.
    swing: f32,
    rest: f32,
    /// Where it stood about a quarter of a second ago, for hits that arrive
    /// a little late.
    pub before: V3,
}
/// A player, as the zombies see them.
#[derive(Clone, Copy, Debug)]
pub struct Prey {
    pub id: u8,
    pub alive: bool,
    pub feet: V3,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A wave starts.
    Wave(u8),
    /// It is over: bring back the dead and resupply everyone.
    Cleared(u8),
    /// A zombie's claws hit a player.
    Claw {
        zombie: u8,
        player: u8,
        damage: f32,
    },
    Won,
    Lost,
}

/// A zombie as the clients see it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ZombieState {
    pub id: u8,
    pub kind: u8,
    /// Its arm is raised for a blow.
    pub swing: bool,
    /// Percent.
    pub health: u8,
    pub feet: V3,
    pub yaw: f32,
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct HordeState {
    /// 0 before the first wave.
    pub wave: u8,
    /// Zombies left in this wave, in the arena or still to come.
    pub left: u16,
    pub zombies: Vec<ZombieState>,
}

pub struct Horde {
    pub wave: u8,
    /// Seconds until the next wave (0 while one is on).
    pub pause: f32,
    pub zombies: Vec<Zombie>,
    /// Still to come this wave.
    waiting: u16,
    /// Won or lost, once it is over.
    pub over: Option<bool>,
    nav: Nav,
    /// The way to the nearest player: per cell, the cell to go to next.
    way: Vec<Option<Cell>>,
    think: f32,
    spawn: f32,
    next_id: u8,
    seed: u64,
}

fn flat(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
fn turn(from: f32, to: f32, most: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    from + ((to - from + PI).rem_euclid(TAU) - PI).clamp(-most, most)
}

impl Horde {
    pub fn new(map: u8, seed: u64) -> Self {
        Self {
            wave: 0,
            pause: FIRST_BREAK,
            zombies: Vec::new(),
            waiting: 0,
            over: None,
            way: Vec::new(),
            nav: Nav::crawling(map),
            think: 0.,
            spawn: 0.,
            next_id: *IDS.start(),
            seed: seed | 1,
        }
    }
    fn random(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn left(&self) -> u16 {
        self.waiting + self.zombies.len() as u16
    }
    pub fn get(&self, id: u8) -> Option<&Zombie> {
        self.zombies.iter().find(|z| z.id == id)
    }
    /// Is a zombie at (x, z) under a roof so low that it crawls?
    pub fn low_at(&self, x: f32, z: f32) -> bool {
        self.nav.low_at(x, z)
    }
    /// Hurts zombie `id`. Returns whether that finished it, or `None` when
    /// there is no such zombie (any more).
    pub fn hurt(&mut self, id: u8, damage: f32) -> Option<bool> {
        let k = self.zombies.iter().position(|z| z.id == id)?;
        self.zombies[k].health -= damage;
        let dead = self.zombies[k].health <= 0.;
        if dead {
            self.zombies.remove(k);
        }
        Some(dead)
    }
    pub fn state(&self) -> HordeState {
        HordeState {
            wave: self.wave,
            left: self.left(),
            zombies: self
                .zombies
                .iter()
                .map(|z| ZombieState {
                    id: z.id,
                    kind: z.kind,
                    swing: z.swing > 0.,
                    health: (z.health / z.full * 100.).ceil().clamp(1., 100.) as u8,
                    feet: z.feet,
                    yaw: z.yaw,
                })
                .collect(),
        }
    }

    /// Advances everything by `dt`. `players`: everyone in the match, dead
    /// or alive.
    pub fn step(&mut self, dt: f32, players: &[Prey]) -> Vec<Event> {
        let mut events = Vec::new();
        if self.over.is_some() || players.is_empty() {
            return events;
        }
        let prey: Vec<Prey> = players.iter().copied().filter(|p| p.alive).collect();
        if prey.is_empty() {
            self.over = Some(false);
            events.push(Event::Lost);
            return events;
        }
        let people = players.len();
        if self.pause > 0. {
            self.pause -= dt;
            if self.pause <= 0. {
                self.pause = 0.;
                self.wave += 1;
                self.waiting = wave_size(self.wave, people);
                self.spawn = 0.;
                events.push(Event::Wave(self.wave));
            }
            return events;
        }
        if self.left() == 0 {
            events.push(if self.wave >= LAST_WAVE {
                self.over = Some(true);
                Event::Won
            } else {
                self.pause = BREAK;
                Event::Cleared(self.wave)
            });
            return events;
        }
        self.spawn -= dt;
        if self.waiting > 0 && self.spawn <= 0. && self.zombies.len() < crowd(self.wave, people) {
            self.spawn = (1.1 - self.wave as f32 * 0.05).max(0.35);
            self.rise(people, &prey);
        }
        self.think -= dt;
        if self.think <= 0. {
            self.think = 0.25;
            self.find_ways(&prey);
            for z in &mut self.zombies {
                z.before = z.feet;
            }
        }
        for k in 0..self.zombies.len() {
            if let Some(event) = self.walk(k, dt, &prey) {
                events.push(event);
            }
        }
        events
    }

    /// Puts the wave's next zombie at the edge of the arena, away from the
    /// players.
    fn rise(&mut self, people: usize, prey: &[Prey]) {
        let total = wave_size(self.wave, people);
        let n = total - self.waiting;
        // Every fifth wave starts with the big ones.
        let bosses = if self.wave.is_multiple_of(5) {
            self.wave as u16 / 5 + (people as u16 - 1) / 2
        } else {
            0
        };
        let runners = match self.wave {
            0..=2 => 0.,
            w => (0.2 + (w - 3) as f32 * 0.04).min(0.55),
        };
        let kind = if n < bosses || (self.wave > 5 && n % 12 == 11) {
            BRUTE
        } else if self.random() < runners {
            RUNNER
        } else {
            WALKER
        };
        // The best of a few random places along the edge.
        let mut best: Option<(f32, V3)> = None;
        for _ in 0..6 {
            let along = self.random() * 54. - 27.;
            let edge = 25. + self.random() * 2.5;
            let (x, z) = match (self.random() * 4.) as u8 {
                0 => (along, edge),
                1 => (along, -edge),
                2 => (edge, along),
                _ => (-edge, along),
            };
            let Some(cell) = self.nav.nearest(x, z) else {
                continue;
            };
            let [x, z] = self.nav.centre(cell);
            let spot = [x, self.nav.height(cell).unwrap_or(0.), z];
            let near = prey
                .iter()
                .map(|p| flat(p.feet, spot))
                .fold(f32::INFINITY, f32::min);
            // Far enough to be fair, near enough to arrive.
            let score = near.min(30.) + self.random() * 14. - if spot[1] > 0.5 { 20. } else { 0. };
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, spot));
            }
        }
        let Some((_, feet)) = best else {
            return;
        };
        while self.zombies.iter().any(|z| z.id == self.next_id) {
            self.advance_id();
        }
        let rule = rule(kind);
        let full = rule.health * (1. + 0.05 * (self.wave - 1) as f32);
        let pace = 0.9 + self.random() * 0.2 + 0.015 * (self.wave - 1) as f32;
        self.zombies.push(Zombie {
            id: self.next_id,
            kind,
            health: full,
            full,
            speed: rule.speed * pace,
            feet,
            yaw: feet[0].atan2(feet[2]),
            age: 0.,
            swing: 0.,
            rest: 0.,
            before: feet,
        });
        self.advance_id();
        self.waiting -= 1;
    }
    fn advance_id(&mut self) {
        self.next_id = if self.next_id >= *IDS.end() {
            *IDS.start()
        } else {
            self.next_id + 1
        };
    }

    /// Fills `way` from every living player outwards.
    fn find_ways(&mut self, prey: &[Prey]) {
        let nav = &self.nav;
        let cells = nav.size * nav.size;
        let mut cost = vec![f32::INFINITY; cells];
        self.way = vec![None; cells];
        let mut open = BinaryHeap::new();
        for p in prey {
            let (x, z) = (p.feet[0], p.feet[2]);
            let cell = nav.cell_of(x, z).filter(|&c| nav.height(c).is_some());
            if let Some(cell) = cell.or_else(|| nav.nearest(x, z)) {
                cost[nav.index(cell)] = 0.;
                open.push((Reverse(0u32), cell));
            }
        }
        while let Some((Reverse(key), to)) = open.pop() {
            let here = cost[nav.index(to)];
            if key > (here * 100.) as u32 {
                continue;
            }
            let top = nav.height(to).unwrap_or(0.);
            for (di, dj) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
            ] {
                let (i, j) = (to.0 as i32 + di, to.1 as i32 + dj);
                if i < 0 || j < 0 || i >= nav.size as i32 || j >= nav.size as i32 {
                    continue;
                }
                let from = (i as usize, j as usize);
                let Some(floor) = nav.height(from) else {
                    continue;
                };
                let rise = top - floor;
                let straight = di == 0 || dj == 0;
                // Round corners only over open floor.
                if !straight
                    && ![to, (from.0, to.1), (to.0, from.1)]
                        .iter()
                        .all(|&c| nav.height(c).is_some_and(|h| (h - floor).abs() <= STEP))
                {
                    continue;
                }
                let step = if straight { 1. } else { 1.415 }
                    + if rise > STEP { 3. + rise * 2. } else { 0. };
                let total = here + step;
                if total < cost[nav.index(from)] {
                    cost[nav.index(from)] = total;
                    self.way[nav.index(from)] = Some(to);
                    open.push((Reverse((total * 100.) as u32), from));
                }
            }
        }
    }

    /// One zombie's step; its claws may land.
    fn walk(&mut self, k: usize, dt: f32, prey: &[Prey]) -> Option<Event> {
        let nav = &self.nav;
        let others: Vec<(V3, f32)> = self
            .zombies
            .iter()
            .enumerate()
            .filter(|(o, _)| *o != k)
            .map(|(_, z)| (z.feet, rule(z.kind).scale))
            .collect();
        let z = &mut self.zombies[k];
        let rule = rule(z.kind);
        z.age += dt;
        z.rest = (z.rest - dt).max(0.);
        if z.age < RISE {
            return None;
        }
        let near = |p: &Prey, reach: f32| {
            // Under a low roof everyone is down on the ground.
            let low = nav.low_at(z.feet[0], z.feet[2]) || nav.low_at(p.feet[0], p.feet[2]);
            let (mine, theirs) = if low { (0.6, 0.6) } else { (1.5, 1.4) };
            flat(p.feet, z.feet) < reach
                && (p.feet[1] - z.feet[1]).abs() < 1.8
                && !nav.blocked(
                    [z.feet[0], z.feet[1] + mine, z.feet[2]],
                    [p.feet[0], p.feet[1] + theirs, p.feet[2]],
                )
        };
        let target = prey
            .iter()
            .filter(|p| near(p, rule.reach + 0.5))
            .min_by(|a, b| flat(a.feet, z.feet).total_cmp(&flat(b.feet, z.feet)))
            .copied();
        if z.swing > 0. {
            z.swing -= dt;
            if z.swing > 0. {
                return None;
            }
            z.swing = 0.;
            z.rest = 0.8;
            return target.map(|p| Event::Claw {
                zombie: z.id,
                player: p.id,
                damage: rule.damage,
            });
        }
        if let Some(p) = target {
            let to = [p.feet[0] - z.feet[0], p.feet[2] - z.feet[2]];
            z.yaw = turn(z.yaw, (-to[0]).atan2(-to[1]), 9. * dt);
            if flat(p.feet, z.feet) < rule.reach {
                if z.rest <= 0. {
                    z.swing = rule.swing;
                }
                return None;
            }
        }
        let Some(here) = nav.cell_of(z.feet[0], z.feet[2]) else {
            return None;
        };
        let next = self.way[nav.index(here)];
        let aim = match (target, next) {
            (Some(p), _) => [p.feet[0], p.feet[2]],
            (_, Some(cell)) => nav.centre(cell),
            // In the player's own cell, or boxed in: go straight for them.
            _ => prey
                .iter()
                .min_by(|a, b| flat(a.feet, z.feet).total_cmp(&flat(b.feet, z.feet)))
                .map(|p| [p.feet[0], p.feet[2]])?,
        };
        let (dx, dz) = (aim[0] - z.feet[0], aim[1] - z.feet[2]);
        let far = dx.hypot(dz);
        let dir = if far > 0.05 {
            [dx / far, dz / far]
        } else {
            [0., 0.]
        };
        if far > 0.05 {
            z.yaw = turn(z.yaw, (-dir[0]).atan2(-dir[1]), 7. * dt);
        }
        let floor = nav.height_at(z.feet[0], z.feet[2]).unwrap_or(z.feet[1]);
        // Up a ledge: straight up, until it is only a step. Also with someone
        // close by, who may be just out of reach on top.
        if let Some(top) = next.and_then(|c| nav.height(c))
            && top - z.feet[1] > STEP
        {
            z.feet[1] += 2.4 * dt;
            return None;
        }
        // Make room for each other.
        let mut push = [0f32; 2];
        for (at, size) in others {
            let gap = 0.42 * (size + rule.scale);
            let d = flat(at, z.feet);
            if d < gap && (at[1] - z.feet[1]).abs() < 1.5 {
                // Exactly on top of each other: any way out will do.
                let (ax, az) = if d > 0.01 {
                    ((z.feet[0] - at[0]) / d, (z.feet[2] - at[2]) / d)
                } else {
                    let a = z.id as f32 * 2.4;
                    (a.cos(), a.sin())
                };
                push[0] += ax * (1. - d / gap) * 2.5;
                push[1] += az * (1. - d / gap) * 2.5;
            }
        }
        let pace = z.speed
            * if nav.low_at(z.feet[0], z.feet[2]) {
                0.6
            } else {
                1.
            };
        let step = [
            (dir[0] * pace + push[0]) * dt,
            (dir[1] * pace + push[1]) * dt,
        ];
        // Along the wall when the straight way is shut.
        for (mx, mz) in [(step[0], step[1]), (step[0], 0.), (0., step[1])] {
            let (x, y) = (z.feet[0] + mx, z.feet[2] + mz);
            if nav
                .height_at(x, y)
                .is_some_and(|h| h - z.feet[1].max(floor) <= STEP)
            {
                z.feet[0] = x;
                z.feet[2] = y;
                break;
            }
        }
        let floor = nav.height_at(z.feet[0], z.feet[2]).unwrap_or(floor);
        z.feet[1] = if floor > z.feet[1] {
            (z.feet[1] + 6. * dt).min(floor)
        } else {
            (z.feet[1] - 11. * dt).max(floor)
        };
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAPS, spawn_point};
    const DT: f32 = 1. / 30.;
    fn at(id: u8, x: f32, y: f32, z: f32) -> Prey {
        Prey {
            id,
            alive: true,
            feet: [x, y, z],
        }
    }
    /// Steps until `stop` sees an event it wants (within `seconds`).
    fn until(
        h: &mut Horde,
        players: &[Prey],
        seconds: f32,
        mut stop: impl FnMut(&Event) -> bool,
    ) -> Option<Event> {
        for _ in 0..(seconds / DT) as usize {
            if let Some(e) = h.step(DT, players).into_iter().find(|e| stop(e)) {
                return Some(e);
            }
        }
        None
    }
    fn kill_all(h: &mut Horde) {
        for id in h.zombies.iter().map(|z| z.id).collect::<Vec<_>>() {
            assert_eq!(h.hurt(id, 1e6), Some(true));
        }
    }
    #[test]
    fn zombies_reach_a_player_anywhere_on_every_map() {
        std::thread::scope(|threads| {
            for map in MAPS {
                threads.spawn(move || reach_everywhere(map));
            }
        });
    }
    fn reach_everywhere(map: u8) {
        let mut h = Horde::new(map, 7);
        // Open floor, the hill, and a spread of everything one can stand on.
        let mut spots = vec![[0., 0.], [24., 6.]];
        spots.extend((0..6).map(|k| [spawn_point(k)[0], spawn_point(k)[2]]));
        for j in (3..h.nav.size).step_by(9) {
            for i in (3 + map as usize..h.nav.size).step_by(9) {
                spots.push(h.nav.centre((i, j)));
            }
        }
        for [x, z] in spots {
            let Some(y) = h.nav.height_at(x, z) else {
                continue;
            };
            h.zombies.clear();
            h.pause = 0.;
            h.wave = 1;
            h.waiting = 2;
            h.think = 0.;
            let hit = until(&mut h, &[at(0, x, y, z)], 75., |e| {
                matches!(e, Event::Claw { .. })
            });
            assert!(hit.is_some(), "map {map}: nobody got to {x} {y} {z}");
        }
    }
    #[test]
    fn waves_grow_and_the_last_one_wins() {
        let mut h = Horde::new(MAPS[0], 3);
        let me = [at(0, 0., 0., 20.)];
        let mut kinds = [0; 3];
        for wave in 1..=LAST_WAVE {
            let e = until(&mut h, &me, 20., |e| matches!(e, Event::Wave(_)));
            assert_eq!(e, Some(Event::Wave(wave)));
            assert_eq!(h.left(), wave_size(wave, 1));
            let mut cleared = None;
            for _ in 0..6000 {
                assert!(h.zombies.len() <= crowd(wave, 1));
                for z in &h.zombies {
                    assert!(is_zombie(z.id));
                    kinds[z.kind as usize] += 1;
                }
                kill_all(&mut h);
                cleared = h.step(DT, &me).into_iter().next();
                if cleared.is_some() {
                    break;
                }
            }
            let last = wave == LAST_WAVE;
            assert_eq!(
                cleared,
                Some(if last {
                    Event::Won
                } else {
                    Event::Cleared(wave)
                })
            );
        }
        assert_eq!(h.over, Some(true));
        assert!(kinds.iter().all(|&k| k > 0), "{kinds:?}");
        assert!(wave_size(8, 4) > wave_size(8, 1) && wave_size(9, 1) > wave_size(8, 1));
    }
    #[test]
    fn it_is_lost_only_when_everyone_is_down() {
        let mut h = Horde::new(MAPS[1], 5);
        let mut players = [at(0, 0., 0., 20.), at(3, 12., 0., 25.)];
        players[0].alive = false;
        let e = until(&mut h, &players, 60., |e| matches!(e, Event::Claw { .. }));
        assert!(matches!(e, Some(Event::Claw { player: 3, .. })), "{e:?}");
        players[1].alive = false;
        assert_eq!(h.step(DT, &players), vec![Event::Lost]);
        assert_eq!(h.over, Some(false));
        assert!(h.step(DT, &players).is_empty());
    }
    #[test]
    fn damage_adds_up_and_ids_stay_unique() {
        let mut h = Horde::new(MAPS[0], 9);
        let me = [at(0, 0., 0., 20.)];
        h.wave = 9;
        h.pause = 0.01;
        h.next_id = *IDS.end() - 1;
        let _ = until(&mut h, &me, 12., |_| false);
        assert!(h.zombies.len() > 5);
        let mut ids: Vec<u8> = h.zombies.iter().map(|z| z.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), h.zombies.len());
        // They keep out of each other's way.
        let z = h.zombies[0].clone();
        assert_eq!(h.hurt(z.id, z.health - 1.), Some(false));
        assert_eq!(h.state().zombies[0].health, 1);
        assert_eq!(h.hurt(z.id, 2.), Some(true));
        assert_eq!(h.hurt(z.id, 2.), None);
        assert!((0..crate::MAX_PLAYERS as u8).all(|id| !is_zombie(id)) && !is_zombie(crate::NONE));
    }
}
