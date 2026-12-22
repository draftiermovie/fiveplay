//! Server bots: while at least one person is playing, bots fill the match up
//! to `Config::bots` combatants (the same soldiers clients show for anyone
//! else). Each person who joins takes a bot's place; when the last person
//! leaves, the bots go too.
//!
//! They play like the offline bots, on the navigation grid in `nav`: target
//! the nearest enemy they can see (preferring whoever shot them), keep their
//! distance and strafe while shooting, otherwise run towards the objective or
//! the nearest enemy. Their shots hit by chance (less at range and against
//! moving targets) for a small amount of damage, and show as tracers.
use crate::{game::Game, nav, objective::feet};
use fiveplay_net::{rules::*, *};

/// Speeds and ranges of the offline bots (see the client's `ai`).
const RUN: f32 = 3.4;
const STRAFE: f32 = 2.8;
const SIGHT: f32 = 45.;
const SHOT_RANGE: f32 = 40.;
const DAMAGE: f32 = 9.;
/// Seconds between target choices and between path searches.
const THINK: f32 = 0.25;
const REPATH: f32 = 1.;
const NAMES: [&str; 6] = ["VIPER", "NOVA", "RAVEN", "ONYX", "BLITZ", "EMBER"];

/// What a bot is thinking.
pub struct Brain {
    /// Which bot this is (its name, and its role in Capture the Flag).
    pub index: usize,
    path: Vec<[f32; 2]>,
    path_goal: Option<[f32; 2]>,
    repath: f32,
    think: f32,
    cooldown: f32,
    target: Option<usize>,
    strafe: f32,
    strafe_time: f32,
    /// Preferred fighting distance; differs per bot.
    range: f32,
    /// Seconds left blinded by a flashbang.
    blind: f32,
}
impl Brain {
    /// A flashbang: loses its target and sees nothing for `seconds`.
    pub fn dazzle(&mut self, seconds: f32) {
        self.blind = self.blind.max(seconds);
        self.target = None;
        self.think = 0.;
    }
    pub fn new(index: usize) -> Self {
        Self {
            index,
            path: Vec::new(),
            path_goal: None,
            repath: 0.,
            think: index as f32 * 0.05,
            cooldown: 1. + index as f32 * 0.15,
            target: None,
            strafe: if index % 2 == 0 { 1. } else { -1. },
            strafe_time: 0.,
            range: 8. + (index as f32 * 3.7) % 10.,
            blind: 0.,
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
}

/// Facing angle for a direction on the floor (the protocol's yaw: 0 looks
/// down -z).
fn yaw_towards(dx: f32, dz: f32) -> f32 {
    (-dx).atan2(-dz)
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
    /// Adds or removes bots so the match has `cfg.bots` combatants while
    /// anyone is playing, and none when nobody is.
    pub(crate) fn manage_bots(&mut self) {
        let slots = self.cfg.max_players.min(MAX_PLAYERS);
        let want = if self.humans() == 0 {
            0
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
            let index = (0..).find(|i| !used.contains(i)).unwrap_or(0);
            let brain = Brain::new(index);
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
        // Dead bots come back once the respawn delay is over.
        for &id in &bots {
            let ready = self.players[id]
                .as_ref()
                .is_some_and(|p| !p.alive && now - p.died_at >= RESPAWN_DELAY);
            if ready && playing {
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
                })
            })
            .collect();
        let mut shots: Vec<(usize, usize, V3, V3, bool)> = Vec::new();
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
            .map(|&(shooter, _, from, to, _)| (shooter, from, to))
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
        for (shooter, victim, from, to, hit) in shots {
            self.broadcast(
                ServerMsg::Shot {
                    shooter: shooter as u8,
                    from,
                    to,
                    silent: false,
                },
                None,
            );
            if hit {
                self.damage(victim, shooter, DAMAGE, false);
            }
        }
    }

    /// One bot's tick. Returns a shot (shooter, victim, from, to, hit).
    fn bot_tick(
        &mut self,
        id: usize,
        bodies: &[Body],
        dt: f32,
        nav: &nav::Nav,
    ) -> Option<(usize, usize, V3, V3, bool)> {
        let (map, mode) = self.current();
        let me = *bodies.iter().find(|b| b.id == id)?;
        let eye = [me.feet[0], me.feet[1] + 1.5, me.feet[2]];
        let enemies = |b: &&Body| b.id != id && (!team_mode(mode) || b.team != me.team);
        // Smoke hides players from bots as it does from people.
        let clouds = self.smoke_centres();
        let blind = self.players[id]
            .as_mut()
            .and_then(|p| p.bot.as_mut())
            .is_some_and(|b| {
                b.blind = (b.blind - dt).max(0.);
                b.blind > 0.
            });
        let visible = |b: &Body| {
            if blind {
                return false;
            }
            let d = ((b.chest[0] - eye[0]).powi(2) + (b.chest[2] - eye[2]).powi(2)).sqrt();
            d < SIGHT && !nav.blocked(eye, b.chest) && !grenade::smoke_blocks(eye, b.chest, &clouds)
        };
        let goal = self.bot_goal(id, me, bodies);
        let attacker = self.players[id].as_ref().map_or(NONE, |p| p.attacker);
        let health = self.players[id].as_ref().map_or(0., |p| p.health);
        let mut rand = || self.random() as f32 / (1u64 << 31) as f32;
        let r1 = rand();
        let r2 = rand();
        let r3 = rand();
        let r4 = rand();
        let brain = self.players[id].as_mut()?.bot.as_mut()?;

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
        }
        let target = brain
            .target
            .and_then(|t| bodies.iter().find(|b| b.id == t))
            .copied();
        // Where to go when not fighting: the objective, else the nearest
        // enemy.
        let hunt = goal.or_else(|| {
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
                let radial = if d > brain.range + 2. {
                    1.
                } else if d < brain.range - 2. {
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
                let (mx, mz) = (nx * radial + lx * 0.9, nz * radial + lz * 0.9);
                let m = mx.hypot(mz).max(0.01);
                want = [mx / m * STRAFE, mz / m * STRAFE];
            }
            _ => {
                if let Some(g) = hunt.filter(|g| flat_to(g.pos) > g.radius) {
                    brain.repath -= dt;
                    let moved_goal = brain
                        .path_goal
                        .is_none_or(|p| (p[0] - g.pos[0]).hypot(p[1] - g.pos[1]) > 2.);
                    if brain.path.is_empty() || brain.repath <= 0. || moved_goal {
                        brain.repath = REPATH;
                        brain.path_goal = Some(g.pos);
                        brain.path = match (
                            nav.nearest(me.feet[0], me.feet[2]),
                            nav.nearest(g.pos[0], g.pos[1]),
                        ) {
                            (Some(a), Some(b)) => nav
                                .path(a, b)
                                .unwrap_or_default()
                                .into_iter()
                                .map(nav::centre)
                                .collect(),
                            _ => Vec::new(),
                        };
                    }
                    while brain.path.first().is_some_and(|p| flat_to(*p) < 0.4) {
                        brain.path.remove(0);
                    }
                    if let Some(next) = brain.path.first() {
                        let (dx, dz) = (next[0] - me.feet[0], next[1] - me.feet[2]);
                        let d = dx.hypot(dz).max(0.01);
                        want = [dx / d * RUN, dz / d * RUN];
                    }
                }
            }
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
        let mut pos = [me.feet[0], me.feet[2]];
        match nav.height_at(next[0], next[1]) {
            Some(h) if h - floor_here <= 1.05 => pos = next,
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
        // Shoot: needs sight, range and the cooldown.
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
            if cooldown_done && distance <= SHOT_RANGE {
                brain.cooldown = 0.55 + r3 * 0.35;
                let own_speed = want[0].hypot(want[1]);
                let chance =
                    (0.8 - distance * 0.012 - t.speed * 0.045 - own_speed * 0.02).clamp(0.12, 0.85);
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
                shot = Some((id, t.id, eye, end, hit));
            }
        }
        let p = self.players[id].as_mut()?;
        p.pos = [pos[0], floor + 0.87, pos[1]];
        p.vel = [moved[0] / dt.max(1e-4), 0., moved[1] / dt.max(1e-4)];
        if let Some((dx, dz)) = facing.filter(|(x, z)| x.hypot(*z) > 0.01) {
            p.yaw = yaw_towards(dx, dz);
        }
        p.pitch = pitch;
        p.weapon = if mode == MODE_GUN {
            gun_weapon(p.kills)
        } else {
            0
        };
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
