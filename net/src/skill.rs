//! How good each bot is, shared by the offline bots and the server's. A
//! match gets a mix, like real players: some are sharp, some are hopeless,
//! and all of them have a bad moment now and then (a sharp one rarely).

/// Bots a line-up is dealt for.
pub const BOTS: usize = 6;
/// Highest ledge a bot pulls itself up onto (a step of 1 m it just takes),
/// and the seconds that takes. Players climb as high.
pub const CLIMB_MAX: f32 = 2.3;
pub const CLIMB_TIME: f32 = 0.8;
/// Nothing above this is climbed onto (wall tops).
pub const CLIMB_TOP: f32 = 2.5;

/// What a bot can do. Made from one number, 0 (worst) to 1 (best).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    pub level: f32,
    /// Seconds between noticing someone and the first shot.
    pub reaction: f32,
    /// Seconds between shots (plus up to half as much again).
    pub interval: f32,
    /// Multiplies the chance to hit.
    pub aim: f32,
    /// Radians per second.
    pub turn: f32,
    /// How far it notices people (m), and the cosine of half its view.
    pub sight: f32,
    pub view: f32,
    /// Chance to know where its prey went instead of wandering off.
    pub sense: f32,
    /// Share of the full sidestep speed it uses in a fight.
    pub dodge: f32,
    /// Below this health it looks for cover or a medkit (0: never).
    pub careful: f32,
    /// Chance per second of a mistake.
    pub blunder: f32,
    /// Chance to go for the knife when a fight starts close by.
    pub knife: f32,
}

fn mix(worst: f32, best: f32, level: f32) -> f32 {
    worst + (best - worst) * level
}

impl Skill {
    pub fn new(level: f32) -> Self {
        let level = level.clamp(0., 1.);
        Self {
            level,
            reaction: mix(1.1, 0.2, level),
            interval: mix(0.95, 0.27, level),
            aim: mix(0.4, 1.2, level),
            turn: mix(2.6, 11., level),
            sight: mix(26., 45., level),
            view: mix(0.55, -0.35, level),
            sense: mix(0.35, 1., level),
            dodge: mix(0.25, 1., level),
            careful: if level < 0.3 { 0. } else { 40. },
            blunder: mix(0.14, 0.02, level),
            // The worst charge in, the best know when it pays.
            knife: mix(0.45, 0.35, level),
        }
    }
    /// Chance that a shot lands: less at range and when either side moves.
    pub fn hit_chance(&self, distance: f32, target_speed: f32, own_speed: f32) -> f32 {
        ((0.8 - distance * 0.012 - target_speed * 0.045 - own_speed * 0.02) * self.aim)
            .clamp(0.05, 0.9)
    }
    /// Could it notice someone `distance` away, `facing` being the cosine of
    /// the angle between its view and them?
    pub fn notices(&self, distance: f32, facing: f32) -> bool {
        // Footsteps give away anyone right behind a decent bot.
        distance < self.sight && (facing > self.view || distance < 1.5 + 3. * self.level)
    }
}

/// Levels for a match's bots: spread evenly from hopeless to sharp (so there
/// is always some of each) and dealt out at random.
pub fn lineup(seed: u64) -> [f32; BOTS] {
    let mut seed = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut rand = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut levels: [f32; BOTS] = std::array::from_fn(|i| (i as f32 + rand()) / BOTS as f32);
    for i in (1..BOTS).rev() {
        let j = ((rand() * (i + 1) as f32) as usize).min(i);
        levels.swap(i, j);
    }
    levels
}

/// The dumb things bots do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mistake {
    /// Does not notice anybody.
    Daydream,
    /// Stands still.
    Freeze,
    /// Sprays without aiming.
    Panic,
}

/// A bot's current mistake, if it is making one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blunder {
    now: Option<Mistake>,
    left: f32,
}
impl Blunder {
    /// Advances by `dt`; `a`, `b` and `c` are fresh random numbers (0..1).
    pub fn tick(&mut self, skill: &Skill, dt: f32, a: f32, b: f32, c: f32) {
        if self.now.is_some() {
            self.left -= dt;
            if self.left <= 0. {
                self.now = None;
            }
        } else if a < skill.blunder * dt {
            self.now = Some(if b < 0.4 {
                Mistake::Daydream
            } else if b < 0.65 {
                Mistake::Freeze
            } else {
                Mistake::Panic
            });
            self.left = mix(2.5, 0.6, skill.level) * (0.5 + c);
        }
    }
    pub fn is(&self, mistake: Mistake) -> bool {
        self.now == Some(mistake)
    }
    /// Being shot at ends a daydream.
    pub fn wake(&mut self) {
        if self.is(Mistake::Daydream) {
            self.now = None;
        }
    }
}

/// Where a bot is on its way up a ledge, `k` (0..1) through the climb: up to
/// the wall (`approach` of the way), straight up, then over the edge.
pub fn climb_at(from: [f32; 3], to: [f32; 3], approach: f32, k: f32) -> [f32; 3] {
    let k = k.clamp(0., 1.);
    let part = |a: f32, b: f32| ((k - a) / (b - a)).clamp(0., 1.);
    let start = if approach > 0. { 0.25 } else { 0. };
    let near = if approach > 0. { part(0., 0.25) } else { 0. };
    let along = approach * near + (1. - approach) * part(0.7, 1.);
    let up = part(start, 0.75);
    [
        mix(from[0], to[0], along),
        mix(from[1], to[1], up * (2. - up)),
        mix(from[2], to[2], along),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_match_mixes_good_and_bad_bots() {
        let mut firsts = Vec::new();
        for seed in 0..200 {
            let levels = lineup(seed);
            assert!(levels.iter().any(|&l| l > 0.8), "{levels:?}");
            assert!(levels.iter().any(|&l| l < 0.2), "{levels:?}");
            assert!(levels.iter().all(|l| (0. ..=1.).contains(l)));
            firsts.push(levels[0] > 0.5);
        }
        // Not the same bot every time.
        let sharp = firsts.iter().filter(|&&s| s).count();
        assert!((40..160).contains(&sharp), "{sharp}");
    }
    #[test]
    fn a_better_bot_is_better_at_everything() {
        let (bad, good) = (Skill::new(0.), Skill::new(1.));
        assert!(good.reaction < bad.reaction && good.interval < bad.interval);
        assert!(good.hit_chance(12., 3., 2.) > 2. * bad.hit_chance(12., 3., 2.));
        assert!(good.notices(20., 0.) && !bad.notices(20., 0.));
        assert!(!good.notices(20., -0.9), "nobody sees behind them");
        assert!(good.blunder < bad.blunder);
        // The best still miss, the worst still hit.
        assert!(good.hit_chance(0., 0., 0.) <= 0.9);
        assert!(bad.hit_chance(60., 9., 9.) >= 0.05);
    }
    #[test]
    fn mistakes_start_end_and_a_shot_ends_a_daydream() {
        let skill = Skill::new(0.);
        let mut b = Blunder::default();
        b.tick(&skill, 0.03, 0.9, 0., 0.);
        assert_eq!(b, Blunder::default());
        b.tick(&skill, 0.03, 0., 0.1, 0.5);
        assert!(b.is(Mistake::Daydream));
        b.wake();
        assert!(!b.is(Mistake::Daydream));
        b.tick(&skill, 0.03, 0., 0.9, 0.5);
        assert!(b.is(Mistake::Panic));
        b.wake();
        assert!(b.is(Mistake::Panic));
        b.tick(&skill, 9., 0., 0.9, 0.5);
        assert!(!b.is(Mistake::Panic));
    }
    #[test]
    fn climbing_goes_up_before_it_goes_over() {
        let (from, to) = ([0., 0., 0.], [2., 2., 0.]);
        assert_eq!(climb_at(from, to, 0.4, 0.), from);
        assert_eq!(climb_at(from, to, 0.4, 1.), to);
        let half = climb_at(from, to, 0.4, 0.6);
        assert!((half[0] - 0.8).abs() < 1e-3 && half[1] > 1.);
        let straight = climb_at(from, to, 0., 0.5);
        assert!(straight[0] == 0. && straight[1] > 1.);
    }
}
