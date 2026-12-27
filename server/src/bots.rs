//! Server bots: while at least one person is playing, bots fill the match up
//! to `Config::bots` combatants (the same soldiers clients show for anyone
//! else). Each person who joins takes a bot's place; when the last person
//! leaves, the bots go too.
//!
//! They play like the offline bots, on the navigation grid in `nav`: target
//! the nearest enemy they notice (preferring whoever shot them), keep their
//! distance and strafe while shooting or go for the knife, otherwise run
//! towards the objective, a medkit or an enemy, climbing what is in the way.
//! Their shots hit by chance (less at range and against moving targets) for a
//! small amount of damage, and show as tracers. How well each bot does all
//! that is its `fiveplay_net::skill::Skill`, dealt out anew every match.
use crate::{game::Game, objective::feet};
use fiveplay_net::{
    combat::*,
    rules::*,
    skill::{Blunder, CLIMB_TIME, Mistake, Skill, climb_at},
    *,
};

/// Speeds and ranges of the offline bots (see the client's `ai`).
const RUN: f32 = 3.4;
const STRAFE: f32 = 2.8;
const SHOT_RANGE: f32 = 40.;
const DAMAGE: f32 = 9.;
/// How close a bot gets for the knife (m).
const KNIFE_REACH: f32 = 2.;
/// Seconds between target choices and between path searches.
const THINK: f32 = 0.25;
const REPATH: f32 = 1.;
const NAMES: [&str; 16] = [
    "VIPER", "NOVA", "RAVEN", "ONYX", "BLITZ", "EMBER", "ROOK", "SABLE", "FLINT", "ECHO", "JINX",
    "COBRA", "MAKO", "ORBIT", "PIKE", "WREN",
];
/// How near another bot has to be before a bot in battle royale fights it.
const BOTS_APART: f32 = 11.;
/// Bots in battle royale jog when nobody is about: it is a long way.
const JOG: f32 = 5.4;

/// What a bot is thinking.
pub struct Brain {
    /// Which bot this is (its name, and its role in Capture the Flag).
    pub index: usize,
    path: Vec<[f32; 2]>,
    path_goal: Option<[f32; 2]>,
    repath: f32,
    /// No way there: do not look again before `repath` is up.
    lost: bool,
    think: f32,
    cooldown: f32,
    target: Option<usize>,
    strafe: f32,
    strafe_time: f32,
    /// Preferred fighting distance; differs per bot.
    range: f32,
    /// Seconds left blinded by a flashbang.
    blind: f32,
    pub skill: Skill,
    blunder: Blunder,
    /// Seconds since it noticed its target (it reacts after a moment).
    noticed: f32,
    /// Where it wanders when it has no idea where anyone is, and seconds
    /// until it thinks again about where to go.
    roam: Option<[f32; 2]>,
    roam_time: f32,
    /// Going for the knife.
    charge: bool,
    /// Pulling itself up a ledge: from, to (feet) and for how long.
    climb: Option<(V3, V3, f32)>,
    /// Seconds of killstreak radar left: it knows where everyone is.
    pub radar: f32,
    /// Where it wants to land (battle royale).
    pub landing: Option<[f32; 2]>,
}
/// What a bot did to someone this tick.
struct Attack {
    shooter: usize,
    victim: usize,
    from: V3,
    to: V3,
    hit: bool,
    /// Knife damage; `None` for a shot.
    knife: Option<f32>,
}
impl Brain {
    /// A flashbang: loses its target and sees nothing for `seconds`.
    pub fn dazzle(&mut self, seconds: f32) {
        self.blind = self.blind.max(seconds);
        self.target = None;
        self.think = 0.;
    }
    /// A fresh start for a new life (the skill stays for the match).
    pub fn revive(&mut self) {
        *self = Self::new(self.index, self.skill.level);
    }
    pub fn new(index: usize, level: f32) -> Self {
        Self {
            index,
            path: Vec::new(),
            path_goal: None,
            repath: 0.,
            lost: false,
            think: index as f32 * 0.05,
            cooldown: 1. + index as f32 * 0.15,
            target: None,
            strafe: if index % 2 == 0 { 1. } else { -1. },
            strafe_time: 0.,
            range: 8. + (index as f32 * 3.7) % 10.,
            blind: 0.,
            skill: Skill::new(level),
            blunder: Blunder::default(),
            noticed: 0.,
            roam: None,
            roam_time: 0.,
            charge: false,
            climb: None,
            radar: 0.,
            landing: None,
        }
    }
    pub fn name(&self) -> String {
        format!("BOT {}", NAMES[self.index % NAMES.len()])
    }
}

/// A combatant as the bots see it this tick.
#[derive(Clone, Copy)]
struct Body {
    id: usize,
    team: u8,
    feet: V3,
    chest: V3,
    speed: f32,
    yaw: f32,
    bot: bool,
}

/// Facing angle for a direction on the floor (the protocol's yaw: 0 looks
/// down -z).
fn yaw_towards(dx: f32, dz: f32) -> f32 {
    (-dx).atan2(-dz)
}
/// Turns `current` towards `target` by at most `max`, the short way round.
fn turn(current: f32, target: f32, max: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let diff = (target - current + PI).rem_euclid(TAU) - PI;
    current + diff.clamp(-max, max)
}

impl Game {
    /// People in the match, counting those who dropped out and may still
    /// come back (their place is held).
    pub fn humans(&self) -> usize {
        self.players
            .iter()
            .flatten()
            .filter(|p| p.bot.is_none() || p.held_since.is_some())
            .count()
    }
    /// Bots proper (not people's held places).
    fn bot_ids(&self) -> Vec<usize> {
        (0..MAX_PLAYERS)
            .filter(|&i| {
                self.players[i]
                    .as_ref()
                    .is_some_and(|p| p.bot.is_some() && p.held_since.is_none())
            })
            .collect()
    }
    /// Everyone a bot brain drives: bots and held places.
    fn driven_ids(&self) -> Vec<usize> {
        (0..MAX_PLAYERS)
            .filter(|&i| self.players[i].as_ref().is_some_and(|p| p.bot.is_some()))
            .collect()
    }
    /// Removes one bot, from the larger team in team modes. Returns its slot.
    pub(crate) fn drop_bot(&mut self) -> Option<usize> {
        let bots = self.bot_ids();
        let mut size = [0; 2];
        for p in self.players.iter().flatten() {
            size[p.team as usize & 1] += 1;
        }
        let bigger = (size[1] > size[0]) as u8;
        let id = bots
            .iter()
            .rev()
            .find(|&&i| self.players[i].as_ref().is_some_and(|p| p.team == bigger))
            .or(bots.last())
            .copied()?;
        let name = self.players[id].as_ref().map(|p| p.name.clone());
        self.players[id] = None;
        self.log.push(format!("{} left", name.unwrap_or_default()));
        Some(id)
    }
    /// New skills for the match's bots (people's held places stay average).
    pub(crate) fn deal_skills(&mut self) {
        let seed = self.random() as u64 ^ u64::from(self.now.to_bits());
        self.lineup = skill::lineup(seed);
        let lineup = self.lineup;
        for p in self.players.iter_mut().flatten() {
            if p.held_since.is_none()
                && let Some(brain) = &mut p.bot
            {
                brain.skill = Skill::new(lineup[brain.index % lineup.len()]);
            }
        }
    }
    /// Adds or removes bots so the match has `cfg.bots` combatants while
    /// anyone is playing, and none when nobody is.
    pub(crate) fn manage_bots(&mut self) {
        let slots = self.slots();
        // Against zombies people are on their own.
        let want = if self.humans() == 0 || self.mode() == MODE_HORDE {
            0
        } else if let Some(r) = self.royale.as_ref().filter(|_| self.cfg.bots > 0) {
            // A full island, but nobody new once the zone is closing.
            if r.open() && self.phase == PHASE_PLAYING {
                slots
            } else {
                self.count()
            }
        } else {
            self.cfg.bots.min(slots)
        };
        while self.count() > want.max(self.humans()) && self.drop_bot().is_some() {}
        while self.count() < want {
            let Some(id) = (0..slots).find(|&i| self.players[i].is_none()) else {
                break;
            };
            let used: Vec<usize> = self
                .players
                .iter()
                .flatten()
                .filter_map(|p| p.bot.as_ref().map(|b| b.index))
                .collect();
            if used.is_empty() {
                self.deal_skills();
            }
            let index = (0..).find(|i| !used.contains(i)).unwrap_or(0);
            let brain = Brain::new(index, self.lineup[index % self.lineup.len()]);
            let name = brain.name();
            let team = self.smallest_team();
            self.add_player(id, None, name.clone(), team, Some(brain));
            self.spawn(id);
            self.log.push(format!("{name} joined as #{id}"));
        }
    }

    /// One tick of every bot: respawn, choose targets, move and shoot.
    pub(crate) fn step_bots(&mut self, dt: f32) {
        let bots = self.driven_ids();
        if bots.is_empty() {
            return;
        }
        let map = self.current().0;
        if self.nav.as_ref().is_none_or(|(m, _)| *m != map) {
            self.nav = Some((map, nav::Nav::new(map)));
        }
        // Lent out for this tick so the bots can change the game meanwhile.
        let Some((nav_map, nav)) = self.nav.take() else {
            return;
        };
        let playing = self.phase == PHASE_PLAYING;
        let now = self.now;
        let respawns = self.respawns();
        // Dead bots come back once the respawn delay is over.
        for &id in &bots {
            let ready = self.players[id]
                .as_ref()
                .is_some_and(|p| !p.alive && now - p.died_at >= RESPAWN_DELAY);
            if ready && playing && respawns {
                self.spawn(id);
            }
        }
        let bodies: Vec<Body> = self
            .players
            .iter()
            .enumerate()
            .filter_map(|(id, p)| {
                let p = p.as_ref().filter(|p| p.alive)?;
                let feet = feet(p.pos);
                Some(Body {
                    id,
                    team: p.team,
                    feet,
                    chest: [feet[0], feet[1] + 1.2, feet[2]],
                    speed: p.vel[0].hypot(p.vel[2]),
                    yaw: p.yaw,
                    bot: p.bot.is_some(),
                })
            })
            .collect();
        let mut shots: Vec<Attack> = Vec::new();
        for &id in &bots {
            if !playing {
                if let Some(p) = self.players[id].as_mut() {
                    p.vel = [0.; 3];
                }
                continue;
            }
            if let Some(shot) = self.bot_tick(id, &bodies, dt, &nav) {
                shots.push(shot);
            }
        }
        self.nav = Some((nav_map, nav));
        // Now and then a bot in a firefight lobs a frag instead.
        let throws: Vec<(usize, V3, V3)> = shots
            .iter()
            .filter(|a| a.knife.is_none())
            .map(|a| (a.shooter, a.from, a.to))
            .collect();
        for (shooter, from, to) in throws {
            let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
            let range = dx.hypot(dz);
            let has_frag = self.players[shooter]
                .as_ref()
                .is_some_and(|p| p.grenades[0] > 0 && p.throw_cooldown <= 0.);
            if !has_frag || !(7. ..22.).contains(&range) || self.random() % 30 != 0 {
                continue;
            }
            let (yaw, pitch) = lob(dx, dz, range);
            self.throw(shooter, grenade::KIND_FRAG, yaw, pitch);
        }
        // Tracers for everyone, then damage.
        for attack in shots {
            let Attack {
                shooter,
                victim,
                from,
                to,
                hit,
                knife,
            } = attack;
            if let Some(damage) = knife {
                self.kill_weapon = WEAPON_MELEE;
                if !self.shielded(victim, from) {
                    self.damage(victim, shooter, damage, false);
                }
                self.kill_weapon = NONE;
                continue;
            }
            self.broadcast(
                ServerMsg::Shot {
                    shooter: shooter as u8,
                    from,
                    to,
                    silent: false,
                },
                None,
            );
            let damage = self
                .royale
                .as_ref()
                .map_or(DAMAGE, |r| r.best_gun(shooter).1);
            if hit && !self.shielded(victim, from) {
                self.damage(victim, shooter, damage, false);
            }
        }
    }

    /// One bot's tick. Returns what it did to someone, if anything.
    fn bot_tick(&mut self, id: usize, bodies: &[Body], dt: f32, nav: &nav::Nav) -> Option<Attack> {
        let (map, mode) = self.current();
        let me = *bodies.iter().find(|b| b.id == id)?;
        let eye = [me.feet[0], me.feet[1] + 1.5, me.feet[2]];
        let enemies = |b: &&Body| b.id != id && (!team_mode(mode) || b.team != me.team);
        // Smoke hides players from bots as it does from people.
        let clouds = self.smoke_centres();
        if self.royale.is_some() && self.glide(id, me.feet, dt, nav) {
            return None;
        }
        let mut dice = || self.random() as f32 / (1u64 << 31) as f32;
        let (a, b, c, d) = (dice(), dice(), dice(), dice());
        let hurt_time = self.players[id].as_ref().map_or(99., |p| p.hurt_time);
        let p = self.players[id].as_mut()?;
        let ahead = (-p.yaw.sin(), -p.yaw.cos());
        let shot_by = if hurt_time < 1.5 { p.attacker } else { NONE };
        let brain = p.bot.as_mut()?;
        // Halfway up a ledge: finish that first.
        if let Some((from, to, age)) = brain.climb {
            let k = (age + dt) / CLIMB_TIME;
            brain.climb = (k < 1.).then_some((from, to, age + dt));
            let at = climb_at(from, to, 0., k);
            p.pos = [at[0], at[1] + 0.87, at[2]];
            p.vel = [0.; 3];
            p.yaw = turn(
                p.yaw,
                yaw_towards(to[0] - from[0], to[2] - from[2]),
                9. * dt,
            );
            return None;
        }
        brain.radar = (brain.radar - dt).max(0.);
        brain.noticed += dt;
        brain.blind = (brain.blind - dt).max(0.);
        if hurt_time < 0.1 {
            brain.blunder.wake();
        }
        let skill = brain.skill;
        brain.blunder.tick(&skill, dt, a, b, c);
        let dreaming = brain.blunder.is(Mistake::Daydream);
        let frozen = brain.blunder.is(Mistake::Freeze);
        let panic = brain.blunder.is(Mistake::Panic);
        let blind = brain.blind > 0. || dreaming;
        let (radar, before) = (brain.radar > 0., brain.target);
        let battle = self.royale.is_some();
        // Rain, fog and the dark hide people from bots too.
        let murk = fiveplay_net::sky::sight(self.current().0, self.sky);
        let visible = |b: &Body| {
            if blind {
                return false;
            }
            let (dx, dz) = (b.chest[0] - eye[0], b.chest[2] - eye[2]);
            let d = dx.hypot(dz);
            if d > murk && b.id as u8 != shot_by {
                return false;
            }
            let facing = (dx * ahead.0 + dz * ahead.1) / d.max(0.01);
            // In battle royale bots leave each other be from further off, or
            // most would be gone before the zone moves.
            if battle && b.bot && d > BOTS_APART && b.id as u8 != shot_by {
                return false;
            }
            let aware =
                radar || before == Some(b.id) || b.id as u8 == shot_by || skill.notices(d, facing);
            aware && !nav.blocked(eye, b.chest) && !grenade::smoke_blocks(eye, b.chest, &clouds)
        };
        let goal = self.bot_goal(id, me, bodies);
        // Somewhere in the next circle, to wander to.
        let royale = self.royale.as_ref().map(|r| (r.zone, r.best_gun(id).0));
        let attacker = self.players[id].as_ref().map_or(NONE, |p| p.attacker);
        let health = self.players[id].as_ref().map_or(0., |p| p.health);
        // The nearest medkit that is there, not too far away.
        let medkit = (0..SUPPLY_COUNT)
            .filter(|&i| supply_kind(i) == SUPPLY_HEALTH && self.supplies[i] <= 0.)
            .map(|i| supply_spot(map, i))
            .map(|p| ((p[0] - me.feet[0]).hypot(p[1] - me.feet[2]), p))
            .filter(|m| m.0 < 20.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|m| m.1);
        let mut rand = || self.random() as f32 / (1u64 << 31) as f32;
        let r1 = rand();
        let r2 = rand();
        let r3 = rand();
        let r4 = rand();
        let p = self.players[id].as_mut()?;
        let (yaw, knife_ready) = (p.yaw, p.melee_cooldown <= 0.);
        let brain = p.bot.as_mut()?;

        // Who to fight: whoever shot us if visible, else the nearest
        // visible enemy.
        brain.think -= dt;
        if brain.think <= 0. {
            brain.think = THINK;
            let dist = |b: &Body| (b.feet[0] - me.feet[0]).hypot(b.feet[2] - me.feet[2]);
            let seen: Vec<&Body> = bodies
                .iter()
                .filter(enemies)
                .filter(|b| visible(b))
                .collect();
            brain.target = seen
                .iter()
                .find(|b| b.id as u8 == attacker)
                .or_else(|| seen.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))))
                .map(|b| b.id);
            if let Some(t) = brain
                .target
                .filter(|t| before != Some(*t))
                .and_then(|t| bodies.iter().find(|b| b.id == t))
            {
                // Someone new: it takes a moment to react, and a fight that
                // starts this close may be one for the knife.
                brain.noticed = 0.;
                brain.charge = dist(t) < 7. && d < skill.knife;
            }
            if blind {
                brain.target = None;
            }
        }
        let target = brain
            .target
            .and_then(|t| bodies.iter().find(|b| b.id == t))
            .copied();
        // Where to go when not fighting: the objective, a medkit when hurt,
        // else the nearest enemy. The worse the bot, the more often it has
        // no idea where that is and wanders somewhere instead.
        brain.roam_time -= dt;
        let there = |p: [f32; 2]| (p[0] - me.feet[0]).hypot(p[1] - me.feet[2]) < 2.5;
        if brain.roam_time <= 0. || brain.roam.is_some_and(there) {
            brain.roam_time = 4. + r1 * 5.;
            brain.roam = (r2 > skill.sense).then(|| {
                if let Some((zone, _)) = royale {
                    let (angle, away) = (r3 * std::f32::consts::TAU, r4 * zone.next_radius * 0.8);
                    return [
                        zone.next[0] + angle.cos() * away,
                        zone.next[1] + angle.sin() * away,
                    ];
                }
                let spot = spawn_point((r3 * 5.99) as usize);
                [spot[0], spot[2]]
            });
        }
        if target.is_some() || radar {
            brain.roam = None;
        }
        let heal = medkit.filter(|_| health < skill.careful).map(|pos| Goal {
            pos,
            rush: true,
            radius: 0.4,
        });
        let wander = brain.roam.map(|pos| Goal {
            pos,
            rush: false,
            radius: 2.,
        });
        let hunt = goal.or(heal).or(wander).or_else(|| {
            bodies
                .iter()
                .filter(enemies)
                .min_by(|a, b| {
                    let da = (a.feet[0] - me.feet[0]).hypot(a.feet[2] - me.feet[2]);
                    let db = (b.feet[0] - me.feet[0]).hypot(b.feet[2] - me.feet[2]);
                    da.total_cmp(&db)
                })
                .map(|b| Goal {
                    pos: [b.feet[0], b.feet[2]],
                    rush: false,
                    radius: 2.,
                })
        });

        let mut want = [0f32; 2];
        let flat_to = |p: [f32; 2]| (p[0] - me.feet[0]).hypot(p[1] - me.feet[2]);
        let rushing = hunt.is_some_and(|g| g.rush && flat_to(g.pos) > g.radius);
        match target {
            Some(t) if !rushing => {
                // Fight: hold the preferred range and strafe.
                let (dx, dz) = (t.feet[0] - me.feet[0], t.feet[2] - me.feet[2]);
                let d = dx.hypot(dz).max(0.01);
                let (nx, nz) = (dx / d, dz / d);
                let close = if brain.charge { 1.3 } else { brain.range };
                let radial = if d > close + if brain.charge { 0. } else { 2. } {
                    1.
                } else if d < close - 2. {
                    -1.
                } else {
                    0.
                };
                brain.strafe_time -= dt;
                if brain.strafe_time <= 0. {
                    brain.strafe_time = 0.8 + r1 * 1.4;
                    if r2 < 0.5 {
                        brain.strafe = -brain.strafe;
                    }
                }
                let (lx, lz) = (-nz * brain.strafe, nx * brain.strafe);
                let side = 0.9 * skill.dodge * if brain.charge { 0.2 } else { 1. };
                let (mx, mz) = (nx * radial + lx * side, nz * radial + lz * side);
                let speed = if brain.charge {
                    RUN * 1.35
                } else if radial == 0. {
                    STRAFE * skill.dodge
                } else {
                    STRAFE
                } / mx.hypot(mz).max(0.01);
                want = [mx * speed, mz * speed];
            }
            _ => {
                if let Some(g) = hunt.filter(|g| flat_to(g.pos) > g.radius) {
                    brain.repath -= dt;
                    let moved_goal = brain
                        .path_goal
                        .is_none_or(|p| (p[0] - g.pos[0]).hypot(p[1] - g.pos[1]) > 2.);
                    let look = !brain.lost && (brain.path.is_empty() || moved_goal);
                    if look || brain.repath <= 0. {
                        brain.repath = REPATH;
                        brain.path_goal = Some(g.pos);
                        brain.path = match (
                            nav.nearest(me.feet[0], me.feet[2]),
                            nav.nearest_reached(g.pos[0], g.pos[1]),
                        ) {
                            (Some(a), Some(b)) => nav
                                .path(a, b)
                                .unwrap_or_default()
                                .into_iter()
                                .map(|c| nav.centre(c))
                                .collect(),
                            _ => Vec::new(),
                        };
                        brain.lost = brain.path.is_empty();
                    }
                    while brain.path.first().is_some_and(|p| flat_to(*p) < 0.4) {
                        brain.path.remove(0);
                    }
                    if let Some(next) = brain.path.first() {
                        let (dx, dz) = (next[0] - me.feet[0], next[1] - me.feet[2]);
                        let d = dx.hypot(dz).max(0.01);
                        let run = if royale.is_some() { JOG } else { RUN };
                        want = [dx / d * run, dz / d * run];
                    }
                }
            }
        }
        if frozen {
            want = [0.; 2];
        }
        // Keep a little space from other combatants.
        for o in bodies.iter().filter(|o| o.id != id) {
            let (ax, az) = (me.feet[0] - o.feet[0], me.feet[2] - o.feet[2]);
            let d = ax.hypot(az);
            if d < 1.2 && d > 0.001 {
                want[0] += ax / d * (1.2 - d) * 3.;
                want[1] += az / d * (1.2 - d) * 3.;
            }
        }

        // Move where the floor allows (climb up to a step, drop any height).
        let floor_here = nav.height_at(me.feet[0], me.feet[2]).unwrap_or(me.feet[1]);
        let next = [me.feet[0] + want[0] * dt, me.feet[2] + want[1] * dt];
        // A ledge on the way: pull up onto it.
        if let Some(&p) = brain.path.first().filter(|_| target.is_none() || rushing)
            && let Some(h) = nav.height_at(p[0], p[1])
            && h - me.feet[1] > nav::STEP
            && flat_to(p) < 1.5
            && !frozen
        {
            brain.climb = Some((me.feet, [p[0], h, p[1]], 0.));
            brain.path.remove(0);
            return None;
        }
        let mut pos = [me.feet[0], me.feet[2]];
        match nav.height_at(next[0], next[1]) {
            Some(h) if h - floor_here <= nav::STEP => pos = next,
            _ => {
                brain.strafe = -brain.strafe;
                brain.repath = 0.;
            }
        }
        let floor = nav.height_at(pos[0], pos[1]).unwrap_or(floor_here);
        let moved = [pos[0] - me.feet[0], pos[1] - me.feet[2]];
        let cooldown_done = {
            brain.cooldown -= dt;
            brain.cooldown <= 0.
        };

        // Face the target while fighting, otherwise the way we are going.
        let facing = match target {
            Some(t) => Some((t.feet[0] - pos[0], t.feet[2] - pos[1])),
            None if moved[0].hypot(moved[1]) > 1e-4 => Some((moved[0], moved[1])),
            None => None,
        };
        let yaw = match facing.filter(|(x, z)| x.hypot(*z) > 0.01) {
            Some((dx, dz)) => turn(yaw, yaw_towards(dx, dz), skill.turn * dt),
            None => yaw,
        };
        // Shoot: needs sight, range, roughly facing the target, a moment to
        // react and the cooldown.
        let mut shot = None;
        let mut pitch = 0.;
        if let Some(t) = target {
            let to = [
                t.chest[0] - eye[0],
                t.chest[1] - eye[1],
                t.chest[2] - eye[2],
            ];
            let distance = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
            pitch = to[1].atan2(to[0].hypot(to[2]));
            let off = turn(0., yaw_towards(to[0], to[2]) - yaw, 9.).abs();
            let aimed = off < 0.35;
            let near = to[0].hypot(to[2]) < KNIFE_REACH && (t.feet[1] - me.feet[1]).abs() < 1.2;
            if near && (brain.charge || skill.level > 0.5) {
                // The knife, for anyone this close.
                if aimed && knife_ready && brain.noticed > skill.reaction * 0.5 {
                    brain.cooldown = brain.cooldown.max(0.4);
                    shot = Some(Attack {
                        shooter: id,
                        victim: t.id,
                        from: eye,
                        to: t.chest,
                        hit: true,
                        knife: Some(melee_damage(yaw, t.yaw)),
                    });
                }
            } else if cooldown_done
                && aimed
                && distance <= SHOT_RANGE
                && (brain.noticed > skill.reaction || panic)
            {
                brain.cooldown = skill.interval * (1. + r3 * 0.5) * if panic { 0.5 } else { 1. };
                let own_speed = want[0].hypot(want[1]);
                let chance =
                    skill.hit_chance(distance, t.speed, own_speed) * if panic { 0.3 } else { 1. };
                let chance = if battle && t.bot {
                    chance * 0.35
                } else {
                    chance
                };
                let hit = r4 < chance;
                let end = if hit {
                    t.chest
                } else {
                    [
                        t.chest[0] + r1 - 0.5,
                        t.chest[1] + r2 * 0.8 - 0.3,
                        t.chest[2] + r3 - 0.5,
                    ]
                };
                shot = Some(Attack {
                    shooter: id,
                    victim: t.id,
                    from: eye,
                    to: end,
                    hit,
                    knife: None,
                });
            }
        }
        let p = self.players[id].as_mut()?;
        p.pos = [pos[0], floor + 0.87, pos[1]];
        p.vel = [moved[0] / dt.max(1e-4), 0., moved[1] / dt.max(1e-4)];
        p.yaw = yaw;
        if shot.as_ref().is_some_and(|s| s.knife.is_some()) {
            p.melee_cooldown = MELEE_COOLDOWN + (1. - skill.level) * 0.9;
        }
        p.pitch = pitch;
        p.weapon = if mode == MODE_GUN {
            gun_weapon(p.kills)
        } else {
            royale.map_or(0, |(_, gun)| gun)
        };
        if royale.is_some() {
            self.bot_loot(id);
            return shot;
        }
        // A hurt bot walking over a medkit takes it.
        if health < 100. {
            let medkit = (0..SUPPLY_COUNT).find(|&i| {
                let [x, z] = supply_spot(map, i);
                supply_kind(i) == SUPPLY_HEALTH
                    && self.supplies[i] <= 0.
                    && (x - pos[0]).hypot(z - pos[1]) < SUPPLY_TOUCH
            });
            if let Some(i) = medkit {
                self.pickup(id, i);
            }
        }
        shot
    }

    /// Still in the air at the start of a battle royale: glides on towards
    /// its landing. Returns whether it is.
    fn glide(&mut self, id: usize, feet: V3, dt: f32, nav: &nav::Nav) -> bool {
        let Some(p) = self.players[id].as_mut() else {
            return false;
        };
        if p.pose != pose::GLIDE {
            return false;
        }
        let wish = p
            .bot
            .as_ref()
            .and_then(|b| b.landing)
            .unwrap_or([feet[0], feet[2]]);
        let Some(cell) = nav.nearest_open(wish[0], wish[1]) else {
            return false;
        };
        let to = nav.centre(cell);
        let floor = nav.height(cell).unwrap_or(0.);
        let (dx, dz) = (to[0] - feet[0], to[1] - feet[2]);
        let d = dx.hypot(dz).max(0.01);
        let step = (royale::GLIDE_SPEED * 0.85 * dt).min(d);
        // Never lower than it needs to be to still get there.
        let left = (d - step) / (royale::GLIDE_SPEED * 0.85) * royale::GLIDE_FALL;
        let down = (feet[1] - royale::GLIDE_FALL * dt).max(floor + left.min(feet[1]));
        let landed = d - step < 0.05 && down <= floor + 0.05;
        let y = if landed { floor } else { down };
        p.pos = [feet[0] + dx / d * step, y + 0.87, feet[2] + dz / d * step];
        p.vel = [dx / d * step / dt, 0., dz / d * step / dt];
        p.yaw = turn(p.yaw, yaw_towards(dx, dz), 3. * dt);
        if landed {
            p.pose = pose::STAND;
        }
        true
    }

    /// Where the objective wants bot `id` (offline `bot_goal`).
    fn bot_goal(&self, id: usize, me: Body, _bodies: &[Body]) -> Option<Goal> {
        let index = self.players[id].as_ref()?.bot.as_ref()?.index;
        let team = me.team & 1;
        let enemy = 1 - team;
        let rush = |p: V3| {
            Some(Goal {
                pos: [p[0], p[2]],
                rush: true,
                radius: 0.8,
            })
        };
        match self.current().1 {
            MODE_CTF => {
                let mine = self.objective.flags[team as usize];
                let theirs = self.objective.flags[enemy as usize];
                if theirs.state == FLAG_CARRIED && theirs.carrier as usize == id {
                    return rush(base(team));
                }
                if mine.state != FLAG_HOME {
                    // Chase whoever has our flag, or return it.
                    return rush(mine.pos);
                }
                // One defender per team (the first two bots); the rest attack.
                if index < 2 {
                    let b = base(team);
                    Some(Goal {
                        pos: [b[0] - b[0].signum() * 5., b[2]],
                        rush: false,
                        radius: 5.,
                    })
                } else {
                    rush(theirs.pos)
                }
            }
            MODE_KOTH => {
                let angle = index as f32 * 1.05;
                Some(Goal {
                    pos: [angle.cos() * 2., angle.sin() * 2.],
                    rush: true,
                    radius: HILL_RADIUS - 1.2,
                })
            }
            MODE_KC => self
                .objective
                .tags
                .iter()
                .map(|t| ((t.0[0] - me.feet[0]).hypot(t.0[2] - me.feet[2]), t.0))
                .filter(|(d, _)| *d < 18.)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| Goal {
                    pos: [p[0], p[2]],
                    rush: true,
                    radius: 0.5,
                }),
            MODE_ROYALE => self.royale_goal(id, me.feet).map(|(pos, rush)| Goal {
                pos,
                rush,
                radius: 0.6,
            }),
            _ => None,
        }
    }
}

/// Where a bot wants to be: rush there even while fighting, or hold within
/// `radius` of it.
#[derive(Clone, Copy)]
struct Goal {
    pos: [f32; 2],
    rush: bool,
    radius: f32,
}

/// The view (yaw, pitch) that lobs a grenade `range` metres along (dx, dz)
/// on level ground (`grenade::launch` raises the pitch a little itself).
fn lob(dx: f32, dz: f32, range: f32) -> (f32, f32) {
    let yaw = (-dx).atan2(-dz);
    let g = 16.;
    let v = grenade::THROW_SPEED;
    let angle = 0.5 * (range * g / (v * v)).min(1.).asin();
    (yaw, angle - 0.18)
}
