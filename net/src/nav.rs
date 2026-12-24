//! Walkable ground for server bots and zombies, built from the cover boxes the client and
//! server share (`fiveplay_net::arena::spawn_cover`); the server has no
//! physics world. A 1 m grid over the arena stores the floor height of each
//! cell. Cells under a low roof or too close to a wall are blocked; bots
//! take steps up to 1.05 m, pull themselves up ledges up to `CLIMB_MAX` and
//! drop down any height, like the offline bots.
use crate::{
    V3, arena,
    skill::{CLIMB_MAX, CLIMB_TOP},
};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Highest step a bot just takes.
pub const STEP: f32 = 1.05;
/// Head room a bot needs.
const HEADROOM: f32 = 1.9;
/// Head room for crawling (a crouching player fits there too).
const CRAWL: f32 = 1.05;
/// How far a bot keeps its centre from a wall.
const MARGIN: f32 = 0.35;
/// How far from the arena's edge bots stay.
const EDGE: f32 = 1.4;

pub struct Nav {
    /// Cells per side: one for every metre of the arena.
    pub size: usize,
    /// How far the arena reaches from the middle.
    half: f32,
    /// Floor height per cell; `None` where a bot cannot stand.
    height: Vec<Option<f32>>,
    /// Cells with a roof too low to stand under.
    low: Vec<bool>,
    /// Cells with any roof over them.
    roofed: Vec<bool>,
    /// Can be walked or climbed to from the ground.
    reached: Vec<bool>,
    /// Cover boxes, for line of sight.
    pub cover: Vec<(V3, V3)>,
}

pub type Cell = (usize, usize);

impl Nav {
    pub fn index(&self, (i, j): Cell) -> usize {
        j * self.size + i
    }
    pub fn centre(&self, (i, j): Cell) -> [f32; 2] {
        [i, j].map(|c| c as f32 + 0.5 - self.half)
    }
    pub fn cell_of(&self, x: f32, z: f32) -> Option<Cell> {
        let (i, j) = ((x + self.half).floor(), (z + self.half).floor());
        (i >= 0. && j >= 0. && (i as usize) < self.size && (j as usize) < self.size)
            .then_some((i as usize, j as usize))
    }
    /// The ground a bot can walk on, upright.
    pub fn new(map: u8) -> Self {
        Self::with_headroom(map, HEADROOM)
    }
    /// The same, and everywhere one can crawl.
    pub fn crawling(map: u8) -> Self {
        Self::with_headroom(map, CRAWL)
    }
    /// Upright, on a map that is not installed (yet).
    pub fn with_cover(cover: Vec<(V3, V3)>) -> Self {
        Self::build(cover, HEADROOM, 30.)
    }
    fn with_headroom(map: u8, headroom: f32) -> Self {
        Self::build(arena::spawn_cover(map), headroom, crate::arena_half(map))
    }
    fn build(cover: Vec<(V3, V3)>, headroom: f32, half: f32) -> Self {
        let size = (half * 2.) as usize;
        // Floor slabs and painted stripes (tops at or below 0.1 m) are not
        // obstacles.
        let cover: Vec<(V3, V3)> = cover
            .into_iter()
            .filter(|(c, s)| c[1] + s[1] * 0.5 > 0.1)
            .collect();
        let mut nav = Self {
            size,
            half,
            height: vec![None; size * size],
            low: vec![false; size * size],
            roofed: vec![false; size * size],
            reached: vec![false; size * size],
            cover,
        };
        for j in 0..size {
            for i in 0..size {
                let [x, z] = nav.centre((i, j));
                if x.abs() > half - EDGE || z.abs() > half - EDGE {
                    continue;
                }
                let (floor, room) = floor_at(&nav.cover, x, z);
                if room >= headroom {
                    let k = nav.index((i, j));
                    nav.height[k] = Some(floor);
                    nav.low[k] = room < HEADROOM;
                    nav.roofed[k] = room.is_finite();
                }
            }
        }
        nav.explore();
        nav
    }
    /// Marks every cell one can walk or climb to from the ground: some roofs
    /// are too high.
    fn explore(&mut self) {
        let mut seen = vec![false; self.size * self.size];
        let mut most = 0;
        for start in 0..seen.len() {
            if seen[start] || self.height[start].is_none_or(|h| h > 0.1) {
                continue;
            }
            let mut found = vec![start];
            seen[start] = true;
            let mut at = 0;
            while at < found.len() {
                let cell = (found[at] % self.size, found[at] / self.size);
                at += 1;
                for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (i, j) = (cell.0 as i32 + di, cell.1 as i32 + dj);
                    if i < 0 || j < 0 || i >= self.size as i32 || j >= self.size as i32 {
                        continue;
                    }
                    let next = (i as usize, j as usize);
                    let k = self.index(next);
                    if !seen[k] && (self.passable(cell, next) || self.climbable(cell, next)) {
                        seen[k] = true;
                        found.push(k);
                    }
                }
            }
            // The arena itself, not a gap behind some wall.
            if found.len() > most {
                most = found.len();
                self.reached.fill(false);
                for k in found {
                    self.reached[k] = true;
                }
            }
        }
    }
    pub fn height(&self, cell: Cell) -> Option<f32> {
        self.height[self.index(cell)]
    }
    /// Floor height under a point, if a bot can stand there.
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        self.cell_of(x, z).and_then(|c| self.height(c))
    }
    /// Is the roof over a point too low to stand under?
    pub fn low_at(&self, x: f32, z: f32) -> bool {
        self.cell_of(x, z).is_some_and(|c| self.low[self.index(c)])
    }
    /// The nearest standable cell to a point (searching outwards).
    pub fn nearest(&self, x: f32, z: f32) -> Option<Cell> {
        self.search(x, z, |k| self.height[k].is_some())
    }
    /// The nearest one that can be reached on foot.
    pub fn nearest_reached(&self, x: f32, z: f32) -> Option<Cell> {
        self.search(x, z, |k| self.reached[k])
    }
    /// The nearest one under the open sky.
    pub fn nearest_open(&self, x: f32, z: f32) -> Option<Cell> {
        self.search(x, z, |k| self.height[k].is_some() && !self.roofed[k])
    }
    fn search(&self, x: f32, z: f32, fits: impl Fn(usize) -> bool) -> Option<Cell> {
        let edge = self.half - 0.6;
        let (ci, cj) = self.cell_of(x.clamp(-edge, edge), z.clamp(-edge, edge))?;
        for r in 0..self.size as i32 {
            let mut best: Option<(f32, Cell)> = None;
            for dj in -r..=r {
                for di in -r..=r {
                    if di.abs() != r && dj.abs() != r {
                        continue;
                    }
                    let (i, j) = (ci as i32 + di, cj as i32 + dj);
                    if i < 0 || j < 0 || i >= self.size as i32 || j >= self.size as i32 {
                        continue;
                    }
                    let cell = (i as usize, j as usize);
                    if fits(self.index(cell)) {
                        let [cx, cz] = self.centre(cell);
                        let d = (cx - x).hypot(cz - z);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, cell));
                        }
                    }
                }
            }
            if let Some((_, cell)) = best {
                return Some(cell);
            }
        }
        None
    }
    /// Can a bot step from cell `a` to its neighbour `b`?
    fn passable(&self, a: Cell, b: Cell) -> bool {
        match (self.height(a), self.height(b)) {
            (Some(ha), Some(hb)) => hb - ha <= STEP,
            _ => false,
        }
    }
    /// Can a bot at `a` pull itself up onto its (straight) neighbour `b`?
    fn climbable(&self, a: Cell, b: Cell) -> bool {
        match (self.height(a), self.height(b)) {
            (Some(ha), Some(hb)) => hb - ha > STEP && hb - ha <= CLIMB_MAX && hb <= CLIMB_TOP,
            _ => false,
        }
    }
    /// A* over the grid (8 directions, no corner cutting). Returns the cells
    /// after `from`, ending at `to`.
    pub fn path(&self, from: Cell, to: Cell) -> Option<Vec<Cell>> {
        if self.height(to).is_none() {
            return None;
        }
        let estimate = |c: Cell| {
            let (dx, dz) = (c.0.abs_diff(to.0) as f32, c.1.abs_diff(to.1) as f32);
            dx.max(dz) + (std::f32::consts::SQRT_2 - 1.) * dx.min(dz)
        };
        let mut cost = vec![f32::INFINITY; self.size * self.size];
        let mut came = vec![usize::MAX; self.size * self.size];
        let mut open = BinaryHeap::new();
        cost[self.index(from)] = 0.;
        // Scores are kept as integers (millimetres) so the heap can order them.
        let key = |f: f32| Reverse((f * 1000.) as u64);
        open.push((key(estimate(from)), from));
        while let Some((_, cell)) = open.pop() {
            if cell == to {
                let mut out = vec![to];
                let mut at = self.index(to);
                while came[at] != usize::MAX && came[at] != self.index(from) {
                    at = came[at];
                    out.push((at % self.size, at / self.size));
                }
                out.reverse();
                return Some(out);
            }
            let here = cost[self.index(cell)];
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
                let (i, j) = (cell.0 as i32 + di, cell.1 as i32 + dj);
                if i < 0 || j < 0 || i >= self.size as i32 || j >= self.size as i32 {
                    continue;
                }
                let next = (i as usize, j as usize);
                // Pulling up takes a while: only worth it for a shortcut.
                let climb = (di == 0 || dj == 0) && self.climbable(cell, next);
                if !climb && !self.passable(cell, next) {
                    continue;
                }
                // Diagonals need both side cells open.
                if di != 0
                    && dj != 0
                    && !(self.passable(cell, (next.0, cell.1))
                        && self.passable(cell, (cell.0, next.1)))
                {
                    continue;
                }
                let step = if di != 0 && dj != 0 {
                    std::f32::consts::SQRT_2
                } else {
                    1.
                } + if climb { 4. } else { 0. };
                let total = here + step;
                if total < cost[self.index(next)] {
                    cost[self.index(next)] = total;
                    came[self.index(next)] = self.index(cell);
                    open.push((key(total + estimate(next)), next));
                }
            }
        }
        None
    }
    /// Does any cover box block the straight line from `a` to `b`?
    pub fn blocked(&self, a: V3, b: V3) -> bool {
        self.cover
            .iter()
            .any(|&(centre, size)| arena::blocks_sight(a, b, centre, size))
    }
}

/// Where a bot standing at (x, z) would have its feet: the top of whatever
/// stack of boxes rises from the floor there (0 if none), and the head room
/// above that.
fn floor_at(cover: &[(V3, V3)], x: f32, z: f32) -> (f32, f32) {
    let here: Vec<(f32, f32)> = cover
        .iter()
        .filter(|(c, s)| {
            (x - c[0]).abs() < s[0] * 0.5 + MARGIN && (z - c[2]).abs() < s[2] * 0.5 + MARGIN
        })
        .map(|(c, s)| (c[1] - s[1] * 0.5, c[1] + s[1] * 0.5))
        .collect();
    let mut floor = 0f32;
    // Climb stacked boxes: anything starting at (or below) the current floor
    // and rising above it lifts the floor to its top.
    loop {
        let top = here
            .iter()
            .filter(|(bottom, top)| *bottom <= floor + 0.05 && *top > floor + 0.05)
            .map(|(_, top)| *top)
            .fold(floor, f32::max);
        if top <= floor {
            break;
        }
        floor = top;
    }
    let ceiling = here
        .iter()
        .filter(|(bottom, _)| *bottom > floor + 0.05)
        .map(|(bottom, _)| *bottom)
        .fold(f32::INFINITY, f32::min);
    (floor, ceiling - floor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn every_spawn_and_supply_box_is_reachable_from_every_spawn() {
        for map in MAPS {
            let nav = Nav::new(map);
            let mut goals: Vec<[f32; 2]> = (0..6)
                .map(|k| {
                    let p = spawn_point(k);
                    [p[0], p[2]]
                })
                .collect();
            goals.extend((0..SUPPLY_COUNT).map(|i| supply_spot(map, i)));
            goals.extend([0, 1].map(|t| {
                let b = rules::base(t);
                [b[0], b[2]]
            }));
            goals.push([0., 0.]);
            let from = nav.nearest(-22., -20.).unwrap();
            for g in goals {
                let to = nav.nearest(g[0], g[1]).unwrap();
                let [cx, cz] = nav.centre(to);
                assert!(
                    (cx - g[0]).hypot(cz - g[1]) < 2.,
                    "map {map}: {g:?} is far from open floor"
                );
                assert!(nav.path(from, to).is_some(), "map {map}: no path to {g:?}");
            }
        }
    }
    #[test]
    fn goals_on_a_roof_too_high_become_the_ground_beside_it() {
        // A 4 m block, and a 2 m one that can be climbed.
        let nav = Nav::with_cover(vec![
            ([0., 2., 0.], [6., 4., 6.]),
            ([15., 1., 0.], [6., 2., 6.]),
        ]);
        let from = nav.nearest(-10., 0.).unwrap();
        let top = nav.nearest(0., 0.).unwrap();
        assert_eq!(nav.height(top), Some(4.));
        assert!(nav.path(from, top).is_none());
        let beside = nav.nearest_reached(0., 0.).unwrap();
        assert_eq!(nav.height(beside), Some(0.));
        assert!(nav.path(from, beside).is_some());
        let low = nav.nearest_reached(15., 0.).unwrap();
        assert_eq!(nav.height(low), Some(2.));
        assert!(nav.path(from, low).is_some());
    }
    #[test]
    fn walls_and_low_roofs_block_and_steps_are_climbed() {
        let nav = Nav::new(MAP_SECTOR05);
        // A pillar (3.7 m) is not standable from the floor; a low passage
        // roof leaves no head room.
        let pillar = nav.height_at(13., 6.);
        assert!(pillar.is_none_or(|h| h > 3.), "{pillar:?}");
        assert_eq!(nav.height_at(0., 10.), None);
        assert_eq!(nav.height_at(0., 20.), Some(0.));
        // Skyreach: the hill top (2 m) is reachable in two 1 m steps.
        let sky = Nav::new(MAP_SKYREACH);
        assert_eq!(sky.height_at(0., 0.), Some(2.));
        let path = sky
            .path(sky.nearest(0., 20.).unwrap(), sky.nearest(0., 0.).unwrap())
            .unwrap();
        assert_eq!(*path.last().unwrap(), sky.nearest(0., 0.).unwrap());
        // The 1.6 m crates near its spawns are climbed onto; a 3.6 m
        // block stays out of reach.
        assert_eq!(sky.height_at(8., 20.), Some(1.6));
        let up = sky.path(sky.nearest(0., 25.).unwrap(), sky.cell_of(8., 20.).unwrap());
        assert!(up.is_some());
        assert!(
            nav.path(nav.nearest(0., 20.).unwrap(), nav.cell_of(13., 6.).unwrap())
                .is_none()
        );
        // Cover blocks sight; open floor does not.
        assert!(nav.blocked([-20., 1.5, 6.], [-5., 1.5, 6.]));
        assert!(!nav.blocked([-20., 1.5, 22.], [20., 1.5, 22.]));
    }
}
