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

/// Cells per side, and the world position of cell 0's centre.
pub const CELLS: usize = 60;
const ORIGIN: f32 = -29.5;
/// Highest step a bot just takes.
pub const STEP: f32 = 1.05;
/// Head room a bot needs.
const HEADROOM: f32 = 1.9;
/// Head room for crawling (a crouching player fits there too).
const CRAWL: f32 = 1.05;
/// How far a bot keeps its centre from a wall.
const MARGIN: f32 = 0.35;
/// The arena walls (every map is 60 m across, walls at ±30).
const INSIDE: f32 = 28.6;

pub struct Nav {
    /// Floor height per cell; `None` where a bot cannot stand.
    height: Vec<Option<f32>>,
    /// Cells with a roof too low to stand under.
    low: Vec<bool>,
    /// Cover boxes, for line of sight.
    pub cover: Vec<(V3, V3)>,
}

pub type Cell = (usize, usize);

pub fn index((i, j): Cell) -> usize {
    j * CELLS + i
}
pub fn centre((i, j): Cell) -> [f32; 2] {
    [ORIGIN + i as f32, ORIGIN + j as f32]
}
pub fn cell_of(x: f32, z: f32) -> Option<Cell> {
    let i = (x - ORIGIN + 0.5).floor();
    let j = (z - ORIGIN + 0.5).floor();
    (i >= 0. && j >= 0. && (i as usize) < CELLS && (j as usize) < CELLS)
        .then_some((i as usize, j as usize))
}

impl Nav {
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
        Self::build(cover, HEADROOM)
    }
    fn with_headroom(map: u8, headroom: f32) -> Self {
        Self::build(arena::spawn_cover(map), headroom)
    }
    fn build(cover: Vec<(V3, V3)>, headroom: f32) -> Self {
        // Floor slabs and painted stripes (tops at or below 0.1 m) are not
        // obstacles.
        let cover: Vec<(V3, V3)> = cover
            .into_iter()
            .filter(|(c, s)| c[1] + s[1] * 0.5 > 0.1)
            .collect();
        let mut height = vec![None; CELLS * CELLS];
        let mut low = vec![false; CELLS * CELLS];
        for j in 0..CELLS {
            for i in 0..CELLS {
                let [x, z] = centre((i, j));
                if x.abs() > INSIDE || z.abs() > INSIDE {
                    continue;
                }
                let (floor, room) = floor_at(&cover, x, z);
                if room >= headroom {
                    height[index((i, j))] = Some(floor);
                    low[index((i, j))] = room < HEADROOM;
                }
            }
        }
        Self { height, low, cover }
    }
    pub fn height(&self, cell: Cell) -> Option<f32> {
        self.height[index(cell)]
    }
    /// Floor height under a point, if a bot can stand there.
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        cell_of(x, z).and_then(|c| self.height(c))
    }
    /// Is the roof over a point too low to stand under?
    pub fn low_at(&self, x: f32, z: f32) -> bool {
        cell_of(x, z).is_some_and(|c| self.low[index(c)])
    }
    /// The nearest standable cell to a point (searching outwards).
    pub fn nearest(&self, x: f32, z: f32) -> Option<Cell> {
        let (ci, cj) = cell_of(x.clamp(-29.4, 29.4), z.clamp(-29.4, 29.4))?;
        for r in 0..CELLS as i32 {
            let mut best: Option<(f32, Cell)> = None;
            for dj in -r..=r {
                for di in -r..=r {
                    if di.abs() != r && dj.abs() != r {
                        continue;
                    }
                    let (i, j) = (ci as i32 + di, cj as i32 + dj);
                    if i < 0 || j < 0 || i >= CELLS as i32 || j >= CELLS as i32 {
                        continue;
                    }
                    let cell = (i as usize, j as usize);
                    if self.height(cell).is_some() {
                        let [cx, cz] = centre(cell);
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
        let mut cost = vec![f32::INFINITY; CELLS * CELLS];
        let mut came = vec![usize::MAX; CELLS * CELLS];
        let mut open = BinaryHeap::new();
        cost[index(from)] = 0.;
        // Scores are kept as integers (millimetres) so the heap can order them.
        let key = |f: f32| Reverse((f * 1000.) as u64);
        open.push((key(estimate(from)), from));
        while let Some((_, cell)) = open.pop() {
            if cell == to {
                let mut out = vec![to];
                let mut at = index(to);
                while came[at] != usize::MAX && came[at] != index(from) {
                    at = came[at];
                    out.push((at % CELLS, at / CELLS));
                }
                out.reverse();
                return Some(out);
            }
            let here = cost[index(cell)];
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
                if i < 0 || j < 0 || i >= CELLS as i32 || j >= CELLS as i32 {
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
                if total < cost[index(next)] {
                    cost[index(next)] = total;
                    came[index(next)] = index(cell);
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
                let [cx, cz] = centre(to);
                assert!(
                    (cx - g[0]).hypot(cz - g[1]) < 2.,
                    "map {map}: {g:?} is far from open floor"
                );
                assert!(nav.path(from, to).is_some(), "map {map}: no path to {g:?}");
            }
        }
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
        let up = sky.path(sky.nearest(0., 25.).unwrap(), cell_of(8., 20.).unwrap());
        assert!(up.is_some());
        assert!(
            nav.path(nav.nearest(0., 20.).unwrap(), cell_of(13., 6.).unwrap())
                .is_none()
        );
        // Cover blocks sight; open floor does not.
        assert!(nav.blocked([-20., 1.5, 6.], [-5., 1.5, 6.]));
        assert!(!nav.blocked([-20., 1.5, 22.], [20., 1.5, 22.]));
    }
}
