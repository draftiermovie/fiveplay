//! Capture the Flag, King of the Hill and Kill Confirmed on the server: the
//! same rules as the offline game (`src/objective.rs` in the client), run on
//! the players' reported positions. Scores go into `Game::team_score`; every
//! flag and tag event is broadcast so clients can announce it.
use crate::game::Game;
use fiveplay_net::{rules::*, *};

/// Feet sit this far below the capsule centre the protocol carries.
const CENTRE_TO_FEET: f32 = 0.87;

pub struct Objective {
    pub flags: [FlagState; 2],
    pub hill: u8,
    /// Seconds each team has held the hill alone.
    hill_time: [f32; 2],
    /// Kill Confirmed tags: feet position, team of the fallen, seconds left.
    pub tags: Vec<(V3, u8, f32)>,
}
impl Default for Objective {
    fn default() -> Self {
        Self {
            flags: [0, 1].map(home),
            hill: HILL_NEUTRAL,
            hill_time: [0.; 2],
            tags: Vec::new(),
        }
    }
}
fn home(team: u8) -> FlagState {
    FlagState {
        state: FLAG_HOME,
        carrier: NONE,
        pos: base(team),
        return_in: 0.,
    }
}
pub fn feet(pos: V3) -> V3 {
    [pos[0], pos[1] - CENTRE_TO_FEET, pos[2]]
}
fn flat(a: V3, b: V3) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}
/// Close enough to `spot` (and on roughly the same floor) to touch it.
fn touching(feet: V3, spot: V3, reach: f32) -> bool {
    flat(feet, spot) < reach && (feet[1] - spot[1]).abs() < 2.
}

impl Game {
    /// Living players: (id, team, feet).
    fn bodies(&self) -> Vec<(usize, u8, V3)> {
        self.players
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.as_ref()
                    .filter(|p| p.alive)
                    .map(|p| (i, p.team, feet(p.pos)))
            })
            .collect()
    }
    fn event(&mut self, event: u8, team: u8, player: Option<usize>) {
        self.broadcast(
            ServerMsg::Objective {
                event,
                team,
                player: player.map_or(NONE, |p| p as u8),
            },
            None,
        );
    }

    /// Runs the current mode's objective for `dt` seconds.
    pub(crate) fn objective_step(&mut self, dt: f32) {
        match self.mode() {
            MODE_CTF => self.capture_the_flag(dt),
            MODE_KOTH => self.king_of_the_hill(dt),
            MODE_KC => self.kill_confirmed(dt),
            _ => {}
        }
    }

    fn capture_the_flag(&mut self, dt: f32) {
        let bodies = self.bodies();
        let alive = |id: u8| bodies.iter().find(|b| b.0 == id as usize);
        for t in 0..2u8 {
            let mut flag = self.objective.flags[t as usize];
            match flag.state {
                FLAG_CARRIED => match alive(flag.carrier) {
                    // A carrier who dies (or leaves) drops it where they were.
                    None => {
                        let who = flag.carrier as usize;
                        flag.state = FLAG_DROPPED;
                        flag.carrier = NONE;
                        flag.return_in = AUTO_RETURN;
                        self.objective.flags[t as usize] = flag;
                        self.event(EV_FLAG_DROPPED, t, Some(who));
                        continue;
                    }
                    Some(&(id, own, at)) => {
                        flag.pos = at;
                        let own_home = self.objective.flags[own as usize & 1].state == FLAG_HOME;
                        if own_home && flat(at, base(own)) < CAPTURE {
                            self.team_score[own as usize & 1] += 1;
                            flag = home(t);
                            self.objective.flags[t as usize] = flag;
                            self.log.push(format!("team {own} captured the flag"));
                            self.event(EV_FLAG_CAPTURED, t, Some(id));
                            continue;
                        }
                    }
                },
                _ => {
                    if flag.state == FLAG_DROPPED {
                        flag.return_in -= dt;
                        if flag.return_in <= 0. {
                            self.objective.flags[t as usize] = home(t);
                            self.event(EV_FLAG_RESET, t, None);
                            continue;
                        }
                    }
                    let carrying = |id: usize| {
                        self.objective
                            .flags
                            .iter()
                            .any(|f| f.state == FLAG_CARRIED && f.carrier as usize == id)
                    };
                    let toucher = bodies
                        .iter()
                        .find(|b| touching(b.2, flag.pos, FLAG_TOUCH) && !carrying(b.0))
                        .copied();
                    if let Some((id, team, _)) = toucher {
                        if team != t {
                            flag.state = FLAG_CARRIED;
                            flag.carrier = id as u8;
                            self.objective.flags[t as usize] = flag;
                            self.event(EV_FLAG_TAKEN, t, Some(id));
                            continue;
                        } else if flag.state == FLAG_DROPPED {
                            self.objective.flags[t as usize] = home(t);
                            self.event(EV_FLAG_RETURNED, t, Some(id));
                            continue;
                        }
                    }
                }
            }
            self.objective.flags[t as usize] = flag;
        }
    }

    fn king_of_the_hill(&mut self, dt: f32) {
        let mut present = [false; 2];
        for (_, team, at) in self.bodies() {
            if flat(at, [0.; 3]) < HILL_RADIUS && at[1] < HILL_TOP {
                present[team as usize & 1] = true;
            }
        }
        self.objective.hill = match present {
            [true, true] => HILL_CONTESTED,
            [true, false] => HILL_TEAM0,
            [false, true] => HILL_TEAM1,
            _ => HILL_NEUTRAL,
        };
        let holder = match self.objective.hill {
            HILL_TEAM0 => Some(0),
            HILL_TEAM1 => Some(1),
            _ => None,
        };
        if let Some(t) = holder {
            self.objective.hill_time[t] += dt;
            self.team_score[t] = self.objective.hill_time[t] as u16;
        }
    }

    fn kill_confirmed(&mut self, dt: f32) {
        for tag in &mut self.objective.tags {
            tag.2 -= dt;
        }
        self.objective.tags.retain(|t| t.2 > 0.);
        let bodies = self.bodies();
        let mut k = 0;
        while k < self.objective.tags.len() {
            let (pos, tag_team, _) = self.objective.tags[k];
            let Some(&(id, team, _)) = bodies.iter().find(|b| touching(b.2, pos, TAG_TOUCH)) else {
                k += 1;
                continue;
            };
            self.objective.tags.remove(k);
            if team != tag_team {
                self.team_score[team as usize & 1] += 1;
                self.event(EV_TAG_CONFIRMED, tag_team, Some(id));
            } else {
                self.event(EV_TAG_DENIED, tag_team, Some(id));
            }
        }
    }

    /// A player was killed by another: in Kill Confirmed they drop a tag.
    pub(crate) fn objective_kill(&mut self, victim: usize) {
        if self.mode() != MODE_KC {
            return;
        }
        let Some(v) = self.players[victim].as_ref() else {
            return;
        };
        let tag = (feet(v.pos), v.team, TAG_TIME);
        if self.objective.tags.len() >= MAX_TAGS {
            self.objective.tags.remove(0);
        }
        self.objective.tags.push(tag);
    }
}
