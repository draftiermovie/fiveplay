//! Anti-cheat: does what a player's game reports fit what the game lets
//! anyone do? The game moves its own player and says where it aims, so the
//! server checks every step (how far, how high, through what) and every hit
//! (aimed at, enough rounds). An impossible step is refused and the player
//! put back; an impossible hit does nothing. Only someone who keeps it up is
//! removed: lag and lost packets look odd for a moment too.
//!
//! What it cannot see: a game that only draws more than it should (enemies
//! through walls), or help that aims no better than a person could.
use fiveplay_net::{arena::blocks_sight, royale::*, *};
use std::collections::VecDeque;

/// What the server does about impossible moves and hits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Watch {
    #[default]
    Off,
    /// Refuse them.
    Correct,
    /// Refuse them, and remove who keeps trying.
    Kick,
}
impl Watch {
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "off" | "0" => Some(Watch::Off),
            "correct" => Some(Watch::Correct),
            "kick" | "1" => Some(Watch::Kick),
            _ => None,
        }
    }
}

/// Centre of the body to its feet.
const FEET: f32 = 0.87;
/// Top speeds (m/s) with some room: a slide is 12, a wall jump 10.7, the
/// hook 20 and a glider `GLIDE_SPEED`.
const RUN: f32 = 12.5;
const HOOKED: f32 = 21.5;
/// How far the hook reaches, how long it pulls and rests, with some room.
const HOOK_REACH: f32 = 34.;
const HOOK_TIME: f32 = 2.2;
const HOOK_REST: f32 = 5.;
/// Seconds of still flying fast after letting go.
const FLING: f32 = 1.2;
/// Speed upwards (m/s) on foot: jumps and pull-ups, over a while.
const RISE: f32 = 8.;
/// Seconds of movement that may arrive at once after a hiccup.
const HICCUP: f32 = 0.6;
/// The most one report counts as time in the air: a slow computer moves its
/// player this much per frame at most.
const FRAME: f32 = 0.05;
/// Strikes wear off, and this many at once mean it is no accident.
const FORGIVE: f32 = 0.15;
const LIMIT: f32 = 20.;
/// How long someone removed stays out (s).
pub const BAN: f32 = 600.;

/// One person's record: where they were, and what they may still do.
#[derive(Default)]
pub struct Guard {
    pos: V3,
    at: f32,
    /// The last report, right or wrong.
    heard: f32,
    /// Metres they may still move, sideways and up.
    budget: [f32; 2],
    /// Since they last had something under or beside them: the height then,
    /// the fastest they could go up, and the time in the air.
    base: f32,
    leap: f32,
    air: f32,
    /// Still under the glider, for how long, and from how high.
    glide: Option<(f32, f32)>,
    /// The hook's hold and since when, and when they may throw it again.
    hook: Option<(V3, f32)>,
    hook_ready: f32,
    fast_until: f32,
    /// Corners that may be cut because reports went missing.
    corners: f32,
    /// Where they aimed lately: when, yaw, pitch.
    aims: VecDeque<(f32, f32, f32)>,
    /// Hits left in each magazine, and how long the current reload took.
    rounds: [u32; GUNS],
    reload: (u8, f32),
    /// Tracers that may still be passed on.
    tracers: f32,
    strikes: f32,
    forgiven: f32,
    /// Until the correction arrived, more of the same is no news.
    told: f32,
}

/// A step the game cannot make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wrong {
    TooFast,
    TooHigh,
    Flying,
    InWall,
    ThroughWall,
    Outside,
}

/// What a report says.
pub struct Step {
    pub pos: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub weapon: u8,
    pub pose: u8,
    pub hook: Option<V3>,
}

impl Guard {
    /// The server put them here.
    pub fn place(&mut self, pos: V3, now: f32, gliding: bool) {
        self.pos = pos;
        self.at = now;
        self.heard = now;
        // The game finds the exact floor under a spawn point itself.
        self.budget = [RUN * HICCUP, 5.];
        self.land(pos[1], 8.);
        self.glide = gliding.then_some((0., pos[1]));
        self.hook = None;
        self.hook_ready = 0.;
        self.fast_until = 0.;
        self.corners = 2.;
        self.rounds = std::array::from_fn(full);
        self.reload = (NONE, 0.);
        self.told = 0.;
    }
    /// Not checked right now: only keeps track.
    pub fn follow(&mut self, pos: V3, now: f32) {
        (self.pos, self.at, self.heard) = (pos, now, now);
        self.land(pos[1], 8.);
    }
    /// A full magazine for `weapon` from something else than a reload.
    pub fn refill(&mut self, weapon: usize) {
        self.rounds[weapon] = full(weapon);
    }
    fn land(&mut self, height: f32, leap: f32) {
        (self.base, self.leap, self.air) = (height, leap, 0.);
    }

    /// Checks a report. `half` is how far the arena goes, `cover` its solid
    /// boxes.
    pub fn step(&mut self, s: &Step, now: f32, half: f32, cover: &[(V3, V3)]) -> Result<(), Wrong> {
        self.aims.push_back((now, s.yaw, s.pitch));
        while self.aims.front().is_some_and(|a| now - a.0 > 2.) {
            self.aims.pop_front();
        }
        let gap = (now - self.at).max(0.);
        let silence = (now - self.heard).max(0.);
        self.heard = now;
        self.watch_reload(s, silence);
        let hooked = self.hold(s, now, half, cover);
        let glide = self.glide.is_some();
        let speed = if hooked || now < self.fast_until {
            HOOKED
        } else if glide {
            GLIDE_SPEED + 2.
        } else {
            RUN
        };
        let rise = if hooked || now < self.fast_until {
            HOOKED
        } else {
            RISE
        };
        // Whoever was quiet for a while may have moved all that time.
        let room = HICCUP.max(gap.min(3.));
        let across = (self.budget[0] + speed * gap).min(speed * room);
        let up = (self.budget[1] + rise * gap).min((rise * room).max(5.));
        self.corners = (self.corners + gap * 0.1).min(2.);

        let moved = (s.pos[0] - self.pos[0]).hypot(s.pos[2] - self.pos[2]);
        let climbed = (s.pos[1] - self.pos[1]).max(0.);
        if s.pos[0].abs().max(s.pos[2].abs()) > half || s.pos[1] > DROP_HEIGHT + 30. {
            return Err(Wrong::Outside);
        }
        if moved > across + 0.4 {
            return Err(Wrong::TooFast);
        }
        if climbed > up + 0.3 {
            return Err(Wrong::TooHigh);
        }
        if cover.iter().any(|&b| inside(s.pos, b)) {
            return Err(Wrong::InWall);
        }
        let mut corners = self.corners;
        if cover
            .iter()
            .any(|&(c, size)| blocks_sight(self.pos, s.pos, c, core(size)))
        {
            // With reports missing they may have gone around.
            if silence < 0.12 || corners < 1. {
                return Err(Wrong::ThroughWall);
            }
            corners -= 1.;
        }

        let beside = supported(s.pos, half, cover);
        let mut lands = None;
        let mut air = self.air + gap.min(FRAME);
        if hooked {
            lands = Some(13.);
        } else if beside {
            lands = Some(8.);
        } else if let Some((time, from)) = &mut self.glide {
            *time += gap.min(FRAME);
            // Under the glider they come down, at `GLIDE_FALL` or faster.
            if s.pose & !pose::RELOADING == pose::GLIDE {
                if s.pos[1] > *from + 1. - (*time - 1.5).max(0.) * GLIDE_FALL * 0.6 {
                    air = self.air;
                    self.air = air;
                    self.refused(now);
                    return Err(Wrong::Flying);
                }
                lands = Some(2.);
            }
        }
        if lands.is_none() {
            // A free fall, a little late.
            let t = (air - 0.15).max(0.);
            let top = self.leap / 20.;
            let height = if t < top {
                self.leap * self.leap / 40.
            } else {
                self.leap * t - 10. * t * t
            };
            if s.pos[1] > self.base + height + 0.7 {
                self.refused(now);
                return Err(Wrong::Flying);
            }
        }
        if beside {
            self.glide = None;
        }
        match lands {
            Some(leap) => self.land(s.pos[1], leap),
            None => self.air = air,
        }
        self.budget = [(across - moved).max(0.), (up - climbed).max(0.)];
        self.corners = corners;
        self.pos = s.pos;
        self.at = now;
        Ok(())
    }
    /// They fall on from where they are put back to.
    fn refused(&mut self, now: f32) {
        if now >= self.told {
            self.land(self.pos[1], 0.);
            if let Some((time, from)) = &mut self.glide {
                (*time, *from) = (1.5, self.pos[1]);
            }
        }
    }
    /// Does the hook pull them, as far as the rules allow it to?
    fn hold(&mut self, s: &Step, now: f32, half: f32, cover: &[(V3, V3)]) -> bool {
        let Some(at) = s.hook else {
            if self.hook.take().is_some() {
                self.fast_until = now + FLING;
            }
            return false;
        };
        if let Some((held, since)) = self.hook
            && held == at
        {
            if now - since < HOOK_TIME {
                self.fast_until = now + FLING;
                return true;
            }
            return false;
        }
        let far = (0..3).map(|i| (at[i] - self.pos[i]).powi(2)).sum::<f32>();
        // On something: the ground, the outer walls, a ceiling or cover.
        let near = |&(c, size): &(V3, V3)| {
            (0..3).all(|i| (at[i] - c[i]).abs() < size[i] * 0.5 + 0.3)
                && !(0..3).all(|i| (at[i] - c[i]).abs() < size[i] * 0.5 - 0.3)
        };
        let grabs = at[1] < 0.3
            || at[0].abs().max(at[2].abs()) > half - 1.8
            || cover.iter().any(near)
            || (at[1] - arena::METRO_CEILING).abs() < 0.3;
        if now < self.hook_ready || far > HOOK_REACH * HOOK_REACH || !grabs {
            return false;
        }
        self.hook = Some((at, now));
        self.hook_ready = now + HOOK_REST;
        self.fast_until = now + FLING;
        true
    }
    /// A reload seen for at least half its time fills the magazine.
    fn watch_reload(&mut self, s: &Step, gap: f32) {
        let gun = s.weapon as usize;
        if s.pose & pose::RELOADING == 0 || gun >= GUNS {
            self.reload = (NONE, 0.);
            return;
        }
        if self.reload.0 != s.weapon {
            self.reload = (s.weapon, 0.);
        }
        self.reload.1 += gap.min(0.2);
        if self.reload.1 > WEAPON_RULES[gun].reload * 0.5 {
            self.refill(gun);
        }
    }
    /// Takes a round for a hit; `false` if the magazine must be empty.
    pub fn spend(&mut self, weapon: usize) -> bool {
        let left = &mut self.rounds[weapon];
        *left = left.saturating_sub(1);
        *left > 0
    }
    /// Did they aim (just now, or while the bolt flew) from one of `eyes` at
    /// one of `parts`?
    pub fn aimed(&self, now: f32, weapon: u8, eyes: &[V3], parts: &[V3]) -> bool {
        // Spread and recoil, in radians; a knife reaches further aside.
        let (loose, back) = match weapon {
            combat::WEAPON_MELEE | WEAPON_SHIELD => (1.05, 0.3),
            WEAPON_CROSSBOW => (0.2, 1.8),
            3 => (0.3, 0.3),
            2 => (0.2, 0.3),
            _ => (0.16, 0.3),
        };
        let recent = self.aims.iter().rev().take_while(|a| now - a.0 <= back);
        // Always at least the last one, however long ago.
        recent.chain(self.aims.back()).any(|&(_, yaw, pitch)| {
            let ahead = [
                -yaw.sin() * pitch.cos(),
                pitch.sin(),
                -yaw.cos() * pitch.cos(),
            ];
            eyes.iter().any(|eye| {
                parts.iter().any(|part| {
                    let to: V3 = std::array::from_fn(|i| part[i] - eye[i]);
                    let d = to.iter().map(|c| c * c).sum::<f32>().sqrt().max(0.01);
                    let along = (0..3).map(|i| ahead[i] * to[i]).sum::<f32>() / d;
                    along.clamp(-1., 1.).acos() < loose + (0.9 / d).atan()
                })
            })
        })
    }
    /// May this tracer be passed on? It has to start at the shooter.
    pub fn tracer(&mut self, from: V3) -> bool {
        let near = (0..3).map(|i| (from[i] - self.pos[i]).powi(2)).sum::<f32>() < 25.;
        if !near || self.tracers < 1. {
            return false;
        }
        self.tracers -= 1.;
        true
    }
    pub fn rest(&mut self, dt: f32) {
        self.tracers = (self.tracers + 40. * dt).min(40.);
    }
    /// Notes something impossible. Returns whether to tell them now.
    pub fn strike(&mut self, now: f32, ping: u16) -> bool {
        if now < self.told {
            return false;
        }
        self.told = now + 0.3 + ping as f32 / 1000.;
        self.count(now, 1.);
        true
    }
    pub fn count(&mut self, now: f32, weight: f32) {
        self.strikes = (self.strikes - (now - self.forgiven) * FORGIVE).max(0.) + weight;
        self.forgiven = now;
    }
    pub fn out(&self) -> bool {
        self.strikes >= LIMIT
    }
}

/// Hits a full magazine is good for: the extended one, and one to spare.
fn full(weapon: usize) -> u32 {
    let rule = &WEAPON_RULES[weapon];
    (rule.magazine + rule.magazine.div_ceil(2) + 1) * rule.pellets + 1
}
/// A box without its outer layer, so touching it is not being in it.
fn core(size: V3) -> V3 {
    size.map(|s| (s - 0.24).max(s * 0.2))
}
fn inside(p: V3, (c, size): (V3, V3)) -> bool {
    let size = core(size);
    (0..3).all(|i| (p[i] - c[i]).abs() < size[i] * 0.5)
}
/// Something to stand on, or a wall to run along or climb?
fn supported(p: V3, half: f32, cover: &[(V3, V3)]) -> bool {
    let feet = p[1] - FEET;
    if feet < 0.4 || p[0].abs().max(p[2].abs()) > half - 1.2 {
        return true;
    }
    cover.iter().any(|&(c, size)| {
        let aside = |i: usize| (p[i] - c[i]).abs() - size[i] * 0.5;
        let (bottom, top) = (c[1] - size[1] * 0.5, c[1] + size[1] * 0.5);
        let away = aside(0).max(aside(2));
        let on = away < 0.45 && (top - 0.3..top + 0.5).contains(&feet);
        let wall = away < 1. && feet < top && feet + 1.75 > bottom;
        on || wall
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Config, Game};
    use std::net::SocketAddr;

    const TICK: f32 = 1. / 30.;
    fn addr() -> SocketAddr {
        ([127, 0, 0, 1], 5000).into()
    }
    /// One person on an otherwise empty Sector 05, at `at`.
    struct Match {
        game: Game,
        id: usize,
        at: V3,
        yaw: f32,
        pose: u8,
        hook: Option<V3>,
    }
    impl Match {
        fn new(at: V3) -> Self {
            Self::on((MAP_SECTOR05, MODE_FFA), at)
        }
        fn on(what: (u8, u8), at: V3) -> Self {
            let mut game = Game::new(Config {
                rotation: vec![what],
                bots: 0,
                watch: Watch::Kick,
                ..Default::default()
            });
            let hello = ClientMsg::Hello {
                name: "ME".into(),
                token: 7,
            };
            game.handle(addr(), hello);
            let id = game.players.iter().position(|p| p.is_some()).unwrap();
            let gliding = what.1 == MODE_ROYALE;
            let p = game.players[id].as_mut().unwrap();
            p.pos = at;
            p.guard.place(at, game.now, gliding);
            Self {
                game,
                id,
                at,
                yaw: 0.,
                pose: 0,
                hook: None,
            }
        }
        fn send(&mut self) {
            let msg = ClientMsg::State {
                life: self.game.players[self.id].as_ref().map_or(0, |p| p.life),
                pos: self.at,
                vel: [0.; 3],
                yaw: self.yaw,
                pitch: 0.,
                weapon: 0,
                suit: 0,
                hook: self.hook,
                pose: self.pose,
            };
            self.game.handle(addr(), msg);
            self.game.step(TICK);
        }
        /// Moves by `step(time)` for `seconds`; returns the corrections.
        fn go(&mut self, seconds: f32, mut step: impl FnMut(&mut Self, f32)) -> usize {
            self.game.outbox.clear();
            for i in 0..(seconds / TICK) as usize {
                step(self, i as f32 * TICK);
                self.send();
                if self.game.players[self.id].is_none() {
                    break;
                }
            }
            self.corrections()
        }
        fn corrections(&self) -> usize {
            let told = |m: &&(SocketAddr, ServerMsg)| matches!(m.1, ServerMsg::Correct { .. });
            self.game.outbox.iter().filter(told).count()
        }
        fn seen(&self) -> V3 {
            self.game.players[self.id].as_ref().unwrap().pos
        }
    }

    #[test]
    fn running_sliding_and_jumping_are_fine() {
        let mut m = Match::new([-25., FEET, 0.]);
        assert_eq!(m.go(1.4, |m, _| m.at[0] += 12. * TICK), 0);
        // Jumps: up at 7 m/s, back down.
        let mut up = 0.;
        let jumps = m.go(4., |m, _| {
            if m.at[1] <= FEET {
                up = 7.;
            }
            up -= 20. * TICK;
            m.at[1] = (m.at[1] + up * TICK).max(FEET);
            m.at[2] += 9. * TICK * 0.3;
        });
        assert_eq!(jumps, 0);
        assert_eq!(m.seen(), m.at);
    }
    #[test]
    fn a_hiccup_is_no_reason() {
        let mut m = Match::new([-26., FEET, 0.]);
        // Half a second of steps arriving at once, and one after silence.
        for _ in 0..15 {
            m.game.step(TICK);
        }
        for _ in 0..15 {
            m.at[0] += 9. * TICK;
            let life = m.game.players[m.id].as_ref().unwrap().life;
            let state = ClientMsg::State {
                life,
                pos: m.at,
                vel: [0.; 3],
                yaw: 0.,
                pitch: 0.,
                weapon: 0,
                suit: 0,
                hook: None,
                pose: 0,
            };
            m.game.handle(addr(), state);
        }
        for _ in 0..60 {
            m.game.step(TICK);
        }
        m.at[0] += 9. * 2.;
        m.at[2] += 4.;
        m.send();
        assert_eq!(m.corrections(), 0);
        assert_eq!(m.seen(), m.at);
    }
    #[test]
    fn speeding_and_jumping_across_the_map_are_undone() {
        let mut m = Match::new([-25., FEET, 0.]);
        assert!(m.go(1.5, |m, _| m.at[0] += 30. * TICK) > 0);
        assert!(m.seen()[0] < -25. + 12.5 * 1.5 + 8.);
        let mut m = Match::new([-25., FEET, 0.]);
        m.at = [25., FEET, 0.];
        m.send();
        assert_eq!((m.corrections(), m.seen()), (1, [-25., FEET, 0.]));
    }
    #[test]
    fn flying_is_undone_and_ends_with_the_door() {
        let mut m = Match::new([20., FEET, 25.]);
        // Up slowly, then hanging there.
        let told = m.go(40., |m, t| m.at[1] = FEET + (t * 3.).min(4.));
        assert!(told > 5, "{told}");
        assert!(m.game.players[m.id].is_none(), "still in");
        let reject = |m: &(SocketAddr, ServerMsg)| matches!(&m.1, ServerMsg::Reject { .. });
        assert!(m.game.outbox.iter().any(reject));
        // And stays out for now.
        let hello = ClientMsg::Hello {
            name: "ME".into(),
            token: 7,
        };
        m.game.handle(addr(), hello);
        assert_eq!(m.game.count(), 0);
    }
    #[test]
    fn walls_are_solid() {
        // Through the long block at x = 5 (3 m wide), at a walk.
        let mut m = Match::new([2.5, FEET, 0.]);
        assert!(m.go(2., |m, _| m.at[0] += 3. * TICK) > 0);
        assert!(m.seen()[0] < 3.8, "{:?}", m.seen());
        // Crouching through a low passage is fine.
        let mut m = Match::new([0., FEET, -13.]);
        assert_eq!(m.go(2., |m, _| m.at[2] += 3. * TICK), 0);
    }
    #[test]
    fn the_hook_pulls_only_as_far_and_as_often_as_it_may() {
        let pull = |m: &mut Match, to: V3| {
            m.hook = Some(to);
            let told = m.go(1., |m, _| {
                let way: V3 = std::array::from_fn(|i| to[i] - m.at[i]);
                let d = way.iter().map(|c| c * c).sum::<f32>().sqrt();
                if d > 1.7 {
                    m.at = std::array::from_fn(|i| m.at[i] + way[i] / d * 20. * TICK);
                }
            });
            m.hook = None;
            told
        };
        let mut m = Match::new([-20., FEET, 0.]);
        // Onto the edge of a pillar's top.
        assert_eq!(pull(&mut m, [-10.6, 3.5, -4.]), 0);
        // Again at once, into thin air.
        assert!(pull(&mut m, [0., 6., 20.]) > 0);
    }
    #[test]
    fn a_glider_comes_down() {
        let drop = |fall: f32| {
            let at = [10., DROP_HEIGHT, 10.];
            let mut m = Match::on((MAP_HAVEN, MODE_ROYALE), at);
            m.pose = pose::GLIDE;
            m.go(6., |m, _| {
                m.at[0] += 15. * TICK;
                m.at[1] -= fall * TICK;
            })
        };
        assert_eq!(drop(GLIDE_FALL), 0);
        assert_eq!(drop(DIVE_FALL * 0.6), 0);
        assert!(drop(0.) > 0);
    }
    #[test]
    fn hits_need_aim_and_rounds() {
        let mut g = Guard::default();
        g.place([0., FEET, 0.], 0., false);
        let look = |yaw: f32, pose: u8| Step {
            pos: [0., FEET, 0.],
            yaw,
            pitch: 0.,
            weapon: 0,
            pose,
            hook: None,
        };
        let (eye, chest) = ([[0., 1.5, 0.]], [[0., 1.3, -20.]]);
        g.step(&look(0., 0), 0.1, 30., &[]).unwrap();
        assert!(g.aimed(0.1, 0, &eye, &chest));
        g.step(&look(3., 0), 1., 30., &[]).unwrap();
        assert!(!g.aimed(1., 0, &eye, &chest));
        // The bolt was on its way.
        assert!(g.aimed(1., WEAPON_CROSSBOW, &eye, &chest));
        // 45 rounds at most, then a reload has to be seen.
        let hits = (0..99).take_while(|_| g.spend(0)).count();
        assert!((45..50).contains(&hits), "{hits}");
        for i in 0..45 {
            let now = 1. + i as f32 * TICK;
            g.step(&look(0., pose::RELOADING), now, 30., &[]).unwrap();
        }
        assert!(g.spend(0));
    }
}
