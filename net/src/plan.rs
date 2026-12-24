//! Maps made in the map editor: a floor plan of ready-made pieces on a
//! half-metre grid inside the usual 60 m arena. Small enough to share as a
//! line of text and to send in one datagram, so servers can run them too.
//!
//! Installed plans get a map id from `FIRST` up; the rest of the game treats
//! that id like any other map's (`arena::spawn_cover`).
use crate::{V3, nav::Nav, rules, spawn_point};
use std::sync::Mutex;

/// The first map id used for plans.
pub const FIRST: u8 = 16;
pub const MOST_PIECES: usize = 160;
pub const NAME_LEN: usize = 20;
/// Highest a piece may reach (metres).
pub const HIGHEST: f32 = 12.;

pub struct Kind {
    pub name: &'static str,
    /// Width, height and depth before turning.
    pub size: V3,
}
const fn kind(name: &'static str, w: f32, h: f32, d: f32) -> Kind {
    Kind {
        name,
        size: [w, h, d],
    }
}
/// Never reorder: saved and shared maps use the numbers.
pub const KINDS: [Kind; 16] = [
    kind("CRATE", 2., 1.5, 2.),
    kind("SMALL CRATE", 1.5, 1., 1.5),
    kind("CONTAINER", 6., 2.5, 2.5),
    kind("WALL", 4., 3., 0.5),
    kind("LOW WALL", 3., 1., 0.5),
    kind("PILLAR", 1., 6., 1.),
    kind("DECK", 5., 1., 5.),
    kind("ROOF", 5., 0.5, 5.),
    kind("STEP", 3., 0.5, 1.),
    kind("BIG BLOCK", 5., 3.5, 5.),
    kind("PINE", 1., 6., 1.),
    kind("ROCK", 3., 1.5, 3.),
    kind("CAR", 4.5, 1.5, 2.),
    kind("BUS", 9.5, 3., 2.5),
    kind("KIOSK", 2.5, 2.5, 2.),
    kind("CABIN", 6., 3., 4.),
];
pub const THEMES: [&str; 5] = ["YARD", "CITY", "SNOW", "FOREST", "DAYLIGHT"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Piece {
    pub kind: u8,
    /// Turned a quarter.
    pub turned: bool,
    /// The middle, in half metres.
    pub x: i8,
    pub z: i8,
    /// The underside, in half metres above the floor.
    pub up: u8,
}
impl Piece {
    pub fn size(&self) -> V3 {
        let [w, h, d] = KINDS[self.kind as usize % KINDS.len()].size;
        if self.turned { [d, h, w] } else { [w, h, d] }
    }
    pub fn centre(&self) -> V3 {
        [
            self.x as f32 * 0.5,
            self.up as f32 * 0.5 + self.size()[1] * 0.5,
            self.z as f32 * 0.5,
        ]
    }
    /// The same piece on the other side of the map (turned half round).
    pub fn opposite(&self) -> Self {
        Self {
            x: -self.x,
            z: -self.z,
            ..*self
        }
    }
    fn fits(&self) -> bool {
        let (c, s) = (self.centre(), self.size());
        (self.kind as usize) < KINDS.len()
            && c[0].abs() + s[0] * 0.5 <= 30.
            && c[2].abs() + s[2] * 0.5 <= 30.
            && c[1] + s[1] * 0.5 <= HIGHEST
    }
    /// Stands in a spot that has to stay open: somebody would spawn in it.
    pub fn in_the_way(&self) -> bool {
        let (c, s) = (self.centre(), self.size());
        c[1] - s[1] * 0.5 < 2.2
            && open_spots().iter().any(|p| {
                (p[0] - c[0]).abs() < s[0] * 0.5 + 0.8 && (p[1] - c[2]).abs() < s[2] * 0.5 + 0.8
            })
    }
}
/// Spawns, bases and supply boxes: floor that stays free of pieces.
pub fn open_spots() -> Vec<[f32; 2]> {
    let mut spots: Vec<[f32; 2]> = (0..6)
        .map(spawn_point)
        .chain([rules::base(0), rules::base(1)])
        .map(|p| [p[0], p[2]])
        .collect();
    spots.extend(SUPPLIES);
    spots.extend([[0., 16.], [0., -16.], [24., 6.], [-24., -6.]]);
    spots
}
pub const SUPPLIES: [[f32; 2]; crate::SUPPLY_COUNT] = [
    [0., 22.],
    [0., -22.],
    [12., 0.],
    [-12., 0.],
    [18., -14.],
    [-18., 14.],
];

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Plan {
    pub name: String,
    pub theme: u8,
    pub pieces: Vec<Piece>,
}
impl Plan {
    /// Capitals, digits, spaces and dashes.
    pub fn clean_name(name: &str) -> String {
        let kept: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " -".contains(*c))
            .take(NAME_LEN)
            .collect();
        kept.trim().to_ascii_uppercase()
    }
    pub fn blocks(&self) -> Vec<(V3, V3)> {
        let mut boxes = vec![
            ([0., -0.5, 0.], [62., 1., 62.]),
            ([0., 8., -30.5], [62., 16., 1.]),
            ([0., 8., 30.5], [62., 16., 1.]),
            ([-30.5, 8., 0.], [1., 16., 62.]),
            ([30.5, 8., 0.], [1., 16., 62.]),
        ];
        boxes.extend(self.pieces.iter().map(|p| (p.centre(), p.size())));
        boxes
    }
    /// What is wrong with it, if it cannot be played.
    pub fn problem(&self) -> Option<&'static str> {
        if self.name.is_empty() || Self::clean_name(&self.name) != self.name {
            return Some("GIVE THE MAP A NAME");
        }
        if self.pieces.len() > MOST_PIECES || self.theme as usize >= THEMES.len() {
            return Some("TOO MANY PIECES");
        }
        if !self.pieces.iter().all(Piece::fits) {
            return Some("A PIECE STICKS OUT OF THE ARENA");
        }
        if self.pieces.iter().any(Piece::in_the_way) {
            return Some("A PIECE IS IN THE WAY OF A SPAWN");
        }
        let nav = Nav::with_cover(self.blocks());
        let from = nav.nearest(-22., -20.)?;
        let mut goals = open_spots();
        goals.push([0., 0.]);
        for g in goals {
            let to = nav.nearest(g[0], g[1])?;
            if nav.path(from, to).is_none() {
                return Some("PART OF THE MAP IS WALLED OFF");
            }
        }
        None
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![1, self.theme, self.name.len() as u8];
        out.extend_from_slice(self.name.as_bytes());
        out.push(self.pieces.len() as u8);
        for p in &self.pieces {
            out.extend([p.kind | (p.turned as u8) << 7, p.x as u8, p.z as u8, p.up]);
        }
        out
    }
    /// Reads a plan; anything out of bounds is refused.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let [1, theme, len, rest @ ..] = bytes else {
            return None;
        };
        let (name, rest) = rest.split_at_checked(*len as usize)?;
        let (count, rest) = rest.split_first()?;
        if rest.len() != *count as usize * 4 || *count as usize > MOST_PIECES {
            return None;
        }
        let plan = Self {
            name: String::from_utf8(name.to_vec()).ok()?,
            theme: *theme,
            pieces: rest
                .chunks_exact(4)
                .map(|p| Piece {
                    kind: p[0] & 127,
                    turned: p[0] & 128 != 0,
                    x: p[1] as i8,
                    z: p[2] as i8,
                    up: p[3],
                })
                .collect(),
        };
        (Self::clean_name(&plan.name) == plan.name
            && (plan.theme as usize) < THEMES.len()
            && plan.pieces.iter().all(Piece::fits))
        .then_some(plan)
    }
    /// The line of text that shares a map.
    pub fn code(&self) -> String {
        let mut bytes = self.to_bytes();
        let sum = checksum(&bytes);
        bytes.extend(sum);
        let mut out = PREFIX.to_string();
        for three in bytes.chunks(3) {
            let v = three.iter().fold(0u32, |v, b| v << 8 | *b as u32) << (8 * (3 - three.len()));
            for i in 0..=three.len() {
                out.push(LETTERS[(v >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        out
    }
    pub fn from_code(code: &str) -> Option<Self> {
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let text = code.strip_prefix(PREFIX)?;
        if text.len() > 2000 {
            return None;
        }
        let mut bytes = Vec::new();
        for four in text.as_bytes().chunks(4) {
            let mut v = 0u32;
            for c in four {
                v = v << 6 | LETTERS.iter().position(|l| l == c)? as u32;
            }
            v <<= 6 * (4 - four.len());
            bytes.extend((0..four.len().checked_sub(1)?).map(|i| (v >> (16 - 8 * i)) as u8));
        }
        let (plan, sum) = bytes.split_at_checked(bytes.len().checked_sub(2)?)?;
        (checksum(plan) == *sum).then(|| Self::from_bytes(plan))?
    }
}
const PREFIX: &str = "FPMAP-";
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
fn checksum(bytes: &[u8]) -> [u8; 2] {
    let sum = bytes.iter().fold(0x811cu16, |h, b| {
        (h ^ *b as u16).wrapping_mul(0x0193).rotate_left(3)
    });
    sum.to_le_bytes()
}

struct Installed {
    plan: Plan,
    name: &'static str,
}
static PLANS: Mutex<(u8, Vec<(u8, Installed)>)> = Mutex::new((FIRST, Vec::new()));
/// Gives a plan a map id; the same plan gets the same one. Old ones go once
/// all ids have been used.
pub fn install(plan: &Plan) -> u8 {
    let mut plans = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((id, _)) = plans.1.iter().find(|(_, p)| p.plan == *plan) {
        return *id;
    }
    let id = plans.0;
    plans.0 = if id == u8::MAX - 1 { FIRST } else { id + 1 };
    let known = plans.1.iter().find(|(_, p)| p.name == plan.name);
    let name = known.map_or_else(
        || &*Box::leak(plan.name.clone().into_boxed_str()),
        |p| p.1.name,
    );
    plans.1.retain(|(old, _)| *old != id);
    plans.1.push((
        id,
        Installed {
            plan: plan.clone(),
            name,
        },
    ));
    id
}
pub fn get(id: u8) -> Option<Plan> {
    let plans = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    plans
        .1
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, p)| p.plan.clone())
}
pub fn name(id: u8) -> &'static str {
    let plans = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    let found = plans.1.iter().find(|(i, _)| *i == id);
    found.map_or("CUSTOM MAP", |(_, p)| p.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let piece = |kind, x, z, up, turned| Piece {
            kind,
            turned,
            x,
            z,
            up,
        };
        Plan {
            name: "MY MAP-2".into(),
            theme: 2,
            pieces: vec![
                piece(0, 10, -16, 0, false),
                piece(2, -20, 21, 3, true),
                piece(6, 0, 0, 0, false),
            ],
        }
    }
    #[test]
    fn a_map_survives_the_code_and_broken_codes_are_refused() {
        let plan = plan();
        assert_eq!(plan.problem(), None);
        let code = plan.code();
        assert_eq!(Plan::from_code(&format!(" {code}\n")), Some(plan.clone()));
        for i in 6..code.len() {
            let mut broken = code.clone();
            broken.replace_range(i..=i, if &code[i..=i] == "A" { "B" } else { "A" });
            assert_ne!(Plan::from_code(&broken), Some(plan.clone()));
        }
        for bad in ["", "FPMAP-", "FPMAP-A", "hello", &code[..code.len() - 3]] {
            assert_eq!(Plan::from_code(bad), None, "{bad}");
        }
        // A full one still fits in a datagram.
        let mut full = plan.clone();
        full.pieces = vec![plan.pieces[0]; MOST_PIECES];
        assert!(full.to_bytes().len() < 700);
        assert_eq!(Plan::from_code(&full.code()), Some(full));
    }
    #[test]
    fn maps_nobody_could_play_are_refused() {
        let with = |piece| {
            let mut p = plan();
            p.pieces.push(piece);
            p.problem()
        };
        let at = |x, z| Piece {
            kind: 2,
            x,
            z,
            ..Default::default()
        };
        assert_eq!(with(at(44, 0)), Some("A PIECE IS IN THE WAY OF A SPAWN"));
        assert!(with(at(59, 30)).is_some());
        assert_eq!(with(at(24, 20)), None);
        // A closed ring of walls round a spawn.
        let mut p = plan();
        for (x, z, turned) in [
            (-44, -30, false),
            (-44, -50, false),
            (-52, -40, true),
            (-36, -40, true),
        ] {
            for k in -3..=3 {
                p.pieces.push(Piece {
                    kind: 3,
                    turned,
                    x: if turned {
                        x
                    } else {
                        (x + k * 8i32).clamp(-56, 0) as i8 as i32
                    } as i8,
                    z: if turned {
                        (z + k * 8i32).clamp(-56, 0)
                    } else {
                        z
                    } as i8,
                    up: 0,
                });
            }
        }
        assert_eq!(p.problem(), Some("PART OF THE MAP IS WALLED OFF"));
    }
    #[test]
    fn installed_maps_have_cover_like_any_other() {
        let plan = plan();
        let id = install(&plan);
        assert!(id >= FIRST && install(&plan) == id);
        assert_eq!((get(id), name(id)), (Some(plan.clone()), "MY MAP-2"));
        assert_eq!(crate::arena::spawn_cover(id).len(), 5 + 3);
        assert!(Nav::new(id).height_at(5., -8.).is_some_and(|h| h == 1.5));
    }
}
