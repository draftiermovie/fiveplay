//! Match simulation for the dedicated server, independent of sockets so it
//! can be tested directly: feed it messages and ticks, read what it sends.
use fiveplay_net::{combat::*, *};
use std::net::SocketAddr;

/// Map + mode pairs played in order, one per match.
pub type Rotation = Vec<(u8, u8)>;

pub struct Config {
    pub rotation: Rotation,
    pub match_seconds: f32,
    pub results_seconds: f32,
    pub max_players: usize,
    /// Players vote on the next map and mode after each match; otherwise
    /// the rotation is played in order.
    pub vote: bool,
    /// Bots fill the match up to this many combatants while anyone plays
    /// (0: no bots).
    pub bots: usize,
    /// Shown in players' server browsers.
    pub name: String,
    /// Player-made maps this server offers (installed `plan` ids), and
    /// whether players may suggest theirs for the vote.
    pub customs: Vec<u8>,
    pub suggestions: bool,
    /// What happens to impossible moves and hits (see `guard`).
    pub watch: crate::guard::Watch,
    /// The weather of every match (`sky`), or `None` for a random one each.
    pub sky: Option<u8>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            rotation: vec![(MAP_SECTOR05, MODE_FFA)],
            match_seconds: 300.,
            results_seconds: 10.,
            max_players: ARENA_PLAYERS,
            vote: true,
            bots: 4,
            name: clean_server_name(""),
            customs: Vec::new(),
            suggestions: true,
            watch: Default::default(),
            sky: Some(sky::USUAL),
        }
    }
}

/// Parses `sector05:ffa,skyreach:tdm,custom1:ffa`; unknown entries are
/// skipped.
pub fn parse_rotation(text: &str, customs: &[u8]) -> Rotation {
    text.split(',')
        .filter_map(|entry| {
            let (map, mode) = entry
                .trim()
                .split_once(':')
                .unwrap_or((entry.trim(), "ffa"));
            let map = match map.trim().to_ascii_lowercase().as_str() {
                // Maps from `FIVEPLAY_MAPS`, by their place in it.
                name if name.starts_with("custom") => {
                    let place: usize = name[6..].parse().ok()?;
                    *customs.get(place.checked_sub(1)?)?
                }
                "sector05" => MAP_SECTOR05,
                "skyreach" => MAP_SKYREACH,
                "foundry" => MAP_FOUNDRY,
                "timberline" => MAP_TIMBERLINE,
                "glacier" => MAP_GLACIER,
                "downtown" => MAP_DOWNTOWN,
                "metro" => MAP_METRO,
                "haven" => MAP_HAVEN,
                _ => return None,
            };
            let mode = match mode.trim().to_ascii_lowercase().as_str() {
                "ffa" => MODE_FFA,
                "tdm" => MODE_TDM,
                "gun" | "gungame" => MODE_GUN,
                "ctf" => MODE_CTF,
                "koth" => MODE_KOTH,
                "kc" => MODE_KC,
                "zombies" => MODE_HORDE,
                "royale" | "br" => MODE_ROYALE,
                _ => return None,
            };
            // Battle royale and its island go together.
            Some(if map == MAP_HAVEN || mode == MODE_ROYALE {
                (MAP_HAVEN, MODE_ROYALE)
            } else {
                (map, mode)
            })
        })
        .collect()
}
pub fn map_name(map: u8) -> &'static str {
    match map {
        MAP_SKYREACH => "skyreach",
        MAP_FOUNDRY => "foundry",
        MAP_TIMBERLINE => "timberline",
        MAP_GLACIER => "glacier",
        MAP_DOWNTOWN => "downtown",
        MAP_METRO => "metro",
        MAP_HAVEN => "haven",
        _ if map >= plan::FIRST => plan::name(map),
        _ => "sector05",
    }
}
pub fn mode_name(mode: u8) -> &'static str {
    match mode {
        MODE_TDM => "tdm",
        MODE_GUN => "gun",
        MODE_CTF => "ctf",
        MODE_KOTH => "koth",
        MODE_KC => "kc",
        MODE_HORDE => "zombies",
        MODE_ROYALE => "royale",
        _ => "ffa",
    }
}

pub struct Player {
    /// Where this player's datagrams come from; `None` for a bot.
    pub addr: Option<SocketAddr>,
    pub name: String,
    pub team: u8,
    pub alive: bool,
    pub health: f32,
    pub kills: u16,
    pub deaths: u16,
    pub life: u16,
    pub attacker: u8,
    pub pos: V3,
    pub vel: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub weapon: u8,
    /// What the soldier wears (`suit`), passed on to everyone.
    pub suit: u8,
    /// Where the grappling hook holds, for drawing its rope.
    pub hook: Option<V3>,
    /// What it is doing (`pose`), passed on to everyone.
    pub pose: u8,
    pub last_seen: f32,
    pub hurt_time: f32,
    pub died_at: f32,
    /// Hit allowance per weapon (token bucket), refilled at the fire rate.
    pub ammo: [f32; GUNS],
    /// Chat allowance (token bucket), so nobody can flood the chat.
    pub chat: f32,
    /// Option chosen in the map vote, or `NONE`.
    pub vote: u8,
    /// A server bot's mind (`None` for people).
    pub bot: Option<crate::bots::Brain>,
    /// Round trip this player last measured (ms).
    pub ping: u16,
    /// The joining game's random token, so a player who drops out can take
    /// their place back (0: none).
    pub token: u64,
    /// When this person dropped out; a bot plays their place until they
    /// rejoin or `REJOIN_WINDOW` passes.
    pub held_since: Option<f32>,
    /// Where this player was on each recent tick (newest last), so hits can
    /// be checked against what the shooter saw.
    pub history: std::collections::VecDeque<(u32, V3)>,
    /// Grenades left this life (frag, smoke, flash) and seconds until the
    /// next throw is allowed.
    pub grenades: [u8; grenade::KINDS],
    pub throw_cooldown: f32,
    /// Seconds until the next knife swing counts.
    pub melee_cooldown: f32,
    /// Kills this life, and seconds of killstreak armour left.
    pub streak: u16,
    pub armour: f32,
    /// Checks what a person's game reports.
    pub(crate) guard: crate::guard::Guard,
}

/// Everyone's team against zombies.
const HORDE_TEAM: u8 = 1;
/// How far back hits are checked (ticks: half a second).
pub const REWIND_TICKS: u32 = 15;
/// Extra reach allowed on top of a weapon's range for a rewound hit.
const HIT_SLACK: f32 = 1.5;

pub struct Game {
    pub cfg: Config,
    pub players: [Option<Player>; MAX_PLAYERS],
    pub now: f32,
    pub tick: u32,
    pub match_id: u16,
    /// This match's weather and time of day.
    pub sky: u8,
    /// A player's map for the next vote.
    suggested: Option<u8>,
    pub rotation_index: usize,
    pub phase: u8,
    pub remaining: f32,
    pub team_score: [u16; 2],
    spawn_turn: usize,
    /// The map and mode the vote picked for this match (overrides the
    /// rotation).
    pub playing: Option<(u8, u8)>,
    pub vote_options: [(u8, u8); 3],
    pub vote_winner: u8,
    /// Seconds until each supply box is back (0 = available).
    pub supplies: [f32; SUPPLY_COUNT],
    /// Flags, hill and tags of the objective modes.
    pub objective: crate::objective::Objective,
    /// The bots' navigation grid for the current map.
    pub(crate) nav: Option<(u8, fiveplay_net::nav::Nav)>,
    seed: u64,
    /// Datagrams waiting to be sent.
    pub outbox: Vec<(SocketAddr, ServerMsg)>,
    /// Human-readable log lines.
    pub log: Vec<String>,
    /// Grenades in flight, smoke clouds (centre, seconds left) and the map
    /// cover they bounce off.
    pub grenades: Vec<grenade::Grenade>,
    pub smokes: Vec<(V3, f32)>,
    cover: Option<(u8, Vec<(V3, V3)>)>,
    /// The weapon of the damage being applied, for the kill message.
    pub(crate) kill_weapon: u8,
    /// How good each bot is this match (see `skill::lineup`).
    pub(crate) lineup: [f32; skill::BOTS],
    /// The zombies of a zombie match.
    pub(crate) horde: Option<horde::Horde>,
    pub(crate) royale: Option<crate::royale::Royale>,
    /// Games (their token) that were removed for cheating, and until when.
    banned: Vec<(u64, f32)>,
}

pub(crate) fn distance(a: V3, b: V3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
fn bucket(rule: &WeaponRule) -> f32 {
    // Room for a few shots of network jitter, never a sustained excess.
    rule.pellets as f32 * 3.
}

impl Game {
    pub fn new(cfg: Config) -> Self {
        let remaining = cfg.match_seconds;
        Self {
            cfg,
            players: Default::default(),
            now: 0.,
            tick: 0,
            match_id: 1,
            sky: sky::USUAL,
            suggested: None,
            rotation_index: 0,
            phase: PHASE_PLAYING,
            remaining,
            team_score: [0; 2],
            spawn_turn: 0,
            playing: None,
            vote_options: [(MAP_SECTOR05, MODE_FFA); 3],
            vote_winner: NONE,
            supplies: [0.; SUPPLY_COUNT],
            objective: Default::default(),
            nav: None,
            grenades: Vec::new(),
            smokes: Vec::new(),
            cover: None,
            kill_weapon: NONE,
            lineup: [0.5; skill::BOTS],
            horde: None,
            royale: None,
            banned: Vec::new(),
            seed: 0x9e37_79b9_7f4a_7c15,
            outbox: Vec::new(),
            log: Vec::new(),
        }
    }
    pub fn current(&self) -> (u8, u8) {
        if let Some(choice) = self.playing {
            return choice;
        }
        let r = &self.cfg.rotation;
        r[self.rotation_index % r.len().max(1)]
    }
    pub(crate) fn mode(&self) -> u8 {
        self.current().1
    }
    /// Against zombies the dead wait for the end of the wave, in battle
    /// royale for the next match.
    pub(crate) fn respawns(&self) -> bool {
        !matches!(self.mode(), MODE_HORDE | MODE_ROYALE)
    }
    pub fn count(&self) -> usize {
        self.players.iter().flatten().count()
    }
    fn id_of(&self, addr: SocketAddr) -> Option<usize> {
        self.players
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| p.addr == Some(addr)))
    }
    fn enemies(&self, a: usize, b: usize) -> bool {
        if self.mode() == MODE_HORDE {
            return false;
        }
        match (&self.players[a], &self.players[b]) {
            (Some(pa), Some(pb)) => a != b && (!team_mode(self.mode()) || pa.team != pb.team),
            _ => false,
        }
    }
    fn send(&mut self, addr: SocketAddr, msg: ServerMsg) {
        self.outbox.push((addr, msg));
    }
    pub(crate) fn broadcast(&mut self, msg: ServerMsg, except: Option<usize>) {
        let targets: Vec<SocketAddr> = self
            .players
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != except)
            .filter_map(|(_, p)| p.as_ref().and_then(|p| p.addr))
            .collect();
        for addr in targets {
            self.send(addr, msg.clone());
        }
    }

    /// Handles one decoded datagram from `addr`.
    pub fn handle(&mut self, addr: SocketAddr, msg: ClientMsg) {
        if let ClientMsg::Hello { name, token } = &msg {
            self.join(addr, name, *token);
            return;
        }
        if let ClientMsg::Query { nonce } = msg {
            let info = self.info(nonce);
            self.send(addr, ServerMsg::Info(info));
            return;
        }
        let Some(id) = self.id_of(addr) else {
            return;
        };
        let now = self.now;
        if let Some(p) = self.players[id].as_mut() {
            p.last_seen = now;
        }
        match msg {
            ClientMsg::Hello { .. } => {}
            ClientMsg::State {
                life,
                pos,
                vel,
                yaw,
                pitch,
                weapon,
                suit,
                hook,
                pose,
            } => {
                let p = self.players[id].as_mut().unwrap();
                p.suit = suit;
                let current = p.alive && life == p.life;
                let step = crate::guard::Step {
                    pos,
                    yaw,
                    pitch,
                    weapon,
                    pose,
                    hook,
                };
                if current && self.allowed(id, &step, vel) {
                    let p = self.players[id].as_mut().unwrap();
                    p.pos = pos;
                    p.vel = vel;
                    p.yaw = yaw;
                    p.pitch = pitch.clamp(-1.6, 1.6);
                    p.weapon = weapon.min(GUNS as u8 - 1);
                    p.pose = pose;
                    p.hook = hook.filter(|h| h.iter().all(|c| c.is_finite()));
                }
            }
            ClientMsg::Shot { from, to, silent } => {
                let watched = self.cfg.watch != crate::guard::Watch::Off;
                let fine = |v: &V3| v.iter().all(|c| c.is_finite());
                if self.players[id].as_mut().is_some_and(|p| {
                    p.alive && fine(&from) && fine(&to) && (!watched || p.guard.tracer(from))
                }) {
                    self.broadcast(
                        ServerMsg::Shot {
                            shooter: id as u8,
                            from,
                            to,
                            silent,
                        },
                        Some(id),
                    );
                }
            }
            ClientMsg::Hit {
                victim,
                weapon,
                zone,
                tick,
            } => self.hit(id, victim as usize, weapon, zone, tick),
            ClientMsg::Query { .. } => {}
            ClientMsg::Ping { stamp, ping } => {
                if let Some(p) = self.players[id].as_mut() {
                    p.ping = ping.min(999);
                }
                self.send(addr, ServerMsg::Pong { stamp });
            }
            ClientMsg::Respawn => {
                let ready = self.players[id]
                    .as_ref()
                    .is_some_and(|p| !p.alive && now - p.died_at >= RESPAWN_DELAY - 0.1);
                if ready && self.phase == PHASE_PLAYING && self.respawns() {
                    self.spawn(id);
                }
            }
            ClientMsg::Fall => {
                if self.players[id].as_ref().is_some_and(|p| p.alive) {
                    self.kill(id, None, false);
                }
            }
            ClientMsg::Bye => self.leave(id, "left"),
            ClientMsg::Chat { text } => self.chat(id, &text),
            ClientMsg::Vote { option } => self.vote(id, option),
            ClientMsg::WantPlan { map } => {
                if let Some(plan) = plan::get(map) {
                    let plan = plan.to_bytes();
                    self.send(addr, ServerMsg::Plan { map, plan });
                }
            }
            ClientMsg::OfferPlan { plan } => self.suggest(id, &plan),
            ClientMsg::Pickup { index } => self.pickup(id, index as usize),
            ClientMsg::Throw { kind, yaw, pitch } => self.throw(id, kind, yaw, pitch),
        }
    }

    /// Someone's own map for the next vote. The last one suggested counts.
    fn suggest(&mut self, id: usize, bytes: &[u8]) {
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        // Checking a map takes a moment: a few at a time.
        if p.chat < 1. {
            return;
        }
        p.chat -= 1.;
        let (addr, name) = (p.addr, p.name.clone());
        let problem = if !self.cfg.suggestions || !self.cfg.vote {
            Some("THIS SERVER TAKES NO PLAYER MAPS")
        } else {
            match plan::Plan::from_bytes(bytes) {
                None => Some("THAT MAP CANNOT BE READ"),
                Some(plan) => {
                    let problem = plan.problem();
                    if problem.is_none() {
                        self.suggested = Some(plan::install(&plan));
                        self.log.push(format!("{name} suggested map {}", plan.name));
                    }
                    problem
                }
            }
        };
        if let Some(problem) = problem {
            if let Some(addr) = addr {
                let text = problem.to_string();
                self.send(addr, ServerMsg::Chat { from: NONE, text });
            }
            return;
        }
        let map = self.suggested.map_or("", plan::name);
        let text = format!("MY MAP {map} IS IN THE NEXT VOTE");
        let from = id as u8;
        self.broadcast(ServerMsg::Chat { from, text }, None);
    }

    /// Relays a cleaned chat message to everyone, within the sender's
    /// allowance; anything beyond it is dropped.
    fn chat(&mut self, id: usize, text: &str) {
        let Some(text) = clean_chat(text) else {
            return;
        };
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        if p.chat < 1. {
            return;
        }
        p.chat -= 1.;
        let name = p.name.clone();
        self.log.push(format!("{name}: {text}"));
        self.broadcast(
            ServerMsg::Chat {
                from: id as u8,
                text,
            },
            None,
        );
    }

    /// Records a vote while voting is open; the vote closes early once
    /// everyone has voted.
    fn vote(&mut self, id: usize, option: u8) {
        if self.phase != PHASE_VOTE || self.vote_winner != NONE || option > 2 {
            return;
        }
        if let Some(p) = self.players[id].as_mut() {
            p.vote = option;
        }
        // Bots do not vote: the vote closes once every person has.
        if self
            .players
            .iter()
            .flatten()
            .filter(|p| p.bot.is_none())
            .all(|p| p.vote != NONE)
        {
            self.remaining = 0.;
        }
    }
    /// Gives supply box `index` to player `id` if it is available and the
    /// player is (nearly) standing on it.
    pub(crate) fn pickup(&mut self, id: usize, index: usize) {
        if self.royale.is_some() {
            self.take_loot(id, index);
            return;
        }
        if self.phase != PHASE_PLAYING || index >= SUPPLY_COUNT || self.supplies[index] > 0. {
            return;
        }
        let spot = supply_spot(self.current().0, index);
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        let reach = SUPPLY_TOUCH + SUPPLY_SLACK;
        if !p.alive || (p.pos[0] - spot[0]).hypot(p.pos[2] - spot[1]) > reach {
            return;
        }
        if supply_kind(index) == SUPPLY_HEALTH {
            p.health = (p.health + SUPPLY_HEAL).min(100.);
        }
        self.supplies[index] = SUPPLY_RESPAWN;
        self.broadcast(
            ServerMsg::Pickup {
                player: id as u8,
                index: index as u8,
            },
            None,
        );
    }
    /// Other luck than the last time the server started: without this the
    /// votes, the loot and the weather would come in the same order.
    pub fn shuffle(&mut self, luck: u64) {
        self.seed ^= luck.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.random();
    }
    pub(crate) fn random(&mut self) -> usize {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) as usize
    }
    /// Opens the map vote: three different maps, each with a different mode.
    fn start_vote(&mut self) {
        let mut maps = MAPS;
        let mut modes = ONLINE_MODES;
        for i in (1..maps.len()).rev() {
            let j = self.random() % (i + 1);
            maps.swap(i, j);
        }
        for i in (1..modes.len()).rev() {
            let j = self.random() % (i + 1);
            modes.swap(i, j);
        }
        self.vote_options = [
            (maps[0], modes[0]),
            (maps[1], modes[1]),
            (maps[2], modes[2]),
        ];
        // Battle royale has a map of its own.
        if self.random() % 2 == 0 {
            self.vote_options[1] = (MAP_HAVEN, MODE_ROYALE);
        }
        // A player's own map comes first, and the server's own now and then.
        let own = self.cfg.customs.len();
        let custom = match self.suggested.take() {
            Some(map) => Some(map),
            None if own == 0 => None,
            None => {
                let k = self.random() % (own + 1);
                self.cfg.customs.get(k).copied()
            }
        };
        if let Some(map) = custom {
            self.vote_options[2].0 = map;
        }
        self.vote_winner = NONE;
        for p in self.players.iter_mut().flatten() {
            p.vote = NONE;
        }
        self.phase = PHASE_VOTE;
        self.remaining = VOTE_SECONDS;
    }
    /// Most votes wins; ties (or no votes) are settled at random.
    fn tally(&mut self) -> u8 {
        let mut totals = [0; 3];
        for p in self.players.iter().flatten() {
            if let Some(t) = totals.get_mut(p.vote as usize) {
                *t += 1;
            }
        }
        let best = *totals.iter().max().unwrap();
        let tied: Vec<u8> = (0..3).filter(|&i| totals[i as usize] == best).collect();
        tied[self.random() % tied.len()]
    }

    /// Places in the match being played.
    pub(crate) fn slots(&self) -> usize {
        if self.mode() == MODE_ROYALE {
            return MAX_PLAYERS;
        }
        self.cfg.max_players.min(MAX_PLAYERS)
    }
    fn join(&mut self, addr: SocketAddr, name: &str, token: u64) {
        if let Some(id) = self.id_of(addr) {
            // A resent hello: the welcome was probably lost.
            self.send(addr, ServerMsg::Welcome { id: id as u8 });
            return;
        }
        let now = self.now;
        self.banned.retain(|b| b.1 > now);
        if token != 0 && self.banned.iter().any(|b| b.0 == token) {
            self.reject(addr);
            return;
        }
        // The same game coming back (from any address): its place, score
        // and team are waiting.
        let returning = (token != 0)
            .then(|| {
                (0..MAX_PLAYERS).find(|&i| {
                    self.players[i].as_ref().is_some_and(|p| {
                        p.token == token && (p.addr.is_some() || p.held_since.is_some())
                    })
                })
            })
            .flatten();
        if let Some(id) = returning {
            let now = self.now;
            let p = self.players[id].as_mut().unwrap();
            p.addr = Some(addr);
            p.bot = None;
            p.held_since = None;
            p.last_seen = now;
            p.vote = NONE;
            p.guard.place(p.pos, now, p.pose == pose::GLIDE);
            let name = p.name.clone();
            self.log
                .push(format!("{name} rejoined from {addr} as #{id}"));
            self.send(addr, ServerMsg::Welcome { id: id as u8 });
            return;
        }
        let slots = self.slots();
        // Battle royale under way: into the shoes of a bot still in it.
        let late = self.humans() > 0 && self.royale.as_ref().is_some_and(|r| !r.open());
        let shoes = if late && self.phase == PHASE_PLAYING {
            self.take_over_bot()
        } else {
            None
        };
        let free = (0..slots).find(|&i| self.players[i].is_none());
        // A full server makes room by sending a bot home.
        let Some(id) = free.or_else(|| self.drop_bot()) else {
            self.send(
                addr,
                ServerMsg::Reject {
                    reason: "SERVER FULL".into(),
                },
            );
            return;
        };
        if self.humans() == 0 {
            // First player in an empty server gets a fresh match.
            self.restart_match(false);
        }
        let team = self.smallest_team();
        let name = clean_name(name);
        self.log.push(format!("{name} joined from {addr} as #{id}"));
        self.add_player(id, Some(addr), name, team, None);
        if let Some(p) = self.players[id].as_mut() {
            p.token = token;
        }
        let kept = self.royale.as_ref().map(|r| (r.guns[id], r.plates[id]));
        if !late {
            self.spawn(id);
        } else if let Some((_, pos, health)) = shoes {
            self.spawn(id);
            if let (Some(p), Some(r), Some((guns, plates))) =
                (self.players[id].as_mut(), self.royale.as_mut(), kept)
            {
                (p.pos, p.health) = (pos, health);
                (r.guns[id], r.plates[id]) = (guns, plates);
                p.guard.place(pos, now, pos[1] > 12.);
            }
        } else if let Some(r) = &mut self.royale {
            // Nobody left to be: they watch until the next match.
            r.places[id] = MAX_PLAYERS as u8;
        }
        self.send(addr, ServerMsg::Welcome { id: id as u8 });
    }
    /// Puts a new person or bot in slot `id` (not yet spawned).
    pub(crate) fn add_player(
        &mut self,
        id: usize,
        addr: Option<SocketAddr>,
        name: String,
        team: u8,
        bot: Option<crate::bots::Brain>,
    ) {
        self.players[id] = Some(Player {
            addr,
            name,
            team,
            alive: false,
            health: 0.,
            kills: 0,
            deaths: 0,
            life: 0,
            attacker: NONE,
            pos: [0.; 3],
            vel: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            weapon: 0,
            // People send theirs; bots vary, in the plainer paints.
            suit: if bot.is_some() {
                suit::pack([0, 2, 1, 3, 0, 6][id % 6], [0, 1, 2, 0, 3, 1][id % 6])
            } else {
                0
            },
            last_seen: self.now,
            hurt_time: 99.,
            died_at: -99.,
            hook: None,
            pose: 0,
            ammo: [0.; GUNS],
            chat: CHAT_BURST,
            vote: NONE,
            bot,
            ping: 0,
            token: 0,
            held_since: None,
            history: Default::default(),
            grenades: [0; grenade::KINDS],
            throw_cooldown: 0.,
            melee_cooldown: 0.,
            streak: 0,
            armour: 0.,
            guard: Default::default(),
        });
    }
    pub(crate) fn smallest_team(&self) -> u8 {
        if self.mode() == MODE_HORDE {
            return HORDE_TEAM;
        }
        let mut size = [0; 2];
        for p in self.players.iter().flatten() {
            size[p.team as usize & 1] += 1;
        }
        match size[0].cmp(&size[1]) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => (self.team_score[1] < self.team_score[0]) as u8,
        }
    }
    fn leave(&mut self, id: usize, why: &str) {
        if let Some(p) = self.players[id].take() {
            self.log.push(format!("{} {why}", p.name));
        }
    }

    /// Prefer cover from living enemies, then distance (own side in TDM).
    pub(crate) fn spawn(&mut self, id: usize) {
        let mode = self.mode();
        let team = self.players[id].as_ref().map_or(0, |p| p.team);
        let threats: Vec<V3> = (0..MAX_PLAYERS)
            .filter(|&o| self.enemies(id, o))
            .filter_map(|o| self.players[o].as_ref())
            .filter(|p| p.alive)
            .map(|p| p.pos)
            .collect();
        let cover = arena::spawn_cover(self.current().0);
        self.spawn_turn = self.spawn_turn.wrapping_add(1);
        let turn = self.spawn_turn;
        let best = (0..6)
            .filter(|k| !team_mode(mode) || k % 2 == team as usize)
            .map(|k| {
                let feet = spawn_point(k);
                let head = [feet[0], feet[1] + 1.52, feet[2]];
                let safety = arena::spawn_safety(threats.iter().map(|&body| {
                    let eye = [body[0], body[1] + 0.65, body[2]];
                    let exposed = !cover
                        .iter()
                        .any(|&(centre, size)| arena::blocks_sight(eye, head, centre, size));
                    (exposed, distance(body, [feet[0], feet[1] + 1., feet[2]]))
                }));
                // Equal spots take turns, so players do not stack.
                let order = (k + turn % 6) % 6;
                (safety, order, feet)
            })
            .max_by(|a, b| a.0.compare(b.0).then(b.1.cmp(&a.1)))
            .map(|s| s.2)
            .unwrap_or(spawn_point(0));
        let p = self.players[id].as_mut().unwrap();
        p.alive = true;
        p.health = 100.;
        p.history.clear();
        p.grenades = grenade::CARRY;
        p.throw_cooldown = 0.;
        p.melee_cooldown = 0.;
        p.streak = 0;
        p.armour = 0.;
        if let Some(brain) = &mut p.bot {
            brain.revive();
        }
        p.life = p.life.wrapping_add(1);
        p.attacker = NONE;
        p.hurt_time = 99.;
        p.pos = [best[0], best[1] + 1., best[2]];
        p.vel = [0.; 3];
        p.hook = None;
        // Face the arena centre.
        p.yaw = (best[0]).atan2(best[2]);
        p.pitch = 0.;
        for (w, rule) in WEAPON_RULES.iter().enumerate() {
            p.ammo[w] = bucket(rule);
        }
        self.royale_spawn(id);
        let (now, gliding) = (self.now, self.royale.is_some());
        if let Some(p) = self.players[id].as_mut() {
            p.guard.place(p.pos, now, gliding);
        }
    }
    /// Checks a person's step (see `guard`). A wrong one is not taken over,
    /// and their game is told where they are.
    fn allowed(&mut self, id: usize, step: &crate::guard::Step, vel: V3) -> bool {
        use crate::guard::Watch;
        let numbers = step.pos.iter().chain(&vel).chain([&step.yaw, &step.pitch]);
        if !numbers.copied().all(f32::is_finite) {
            return false;
        }
        if self.cfg.watch == Watch::Off || self.phase != PHASE_PLAYING {
            if let Some(p) = self.players[id].as_mut() {
                p.guard.follow(step.pos, self.now);
            }
            return true;
        }
        let half = arena_half(self.current().0) - 0.5;
        self.load_cover();
        let cover = self.cover.as_ref().map_or(&[][..], |c| &c.1);
        let Some(p) = self.players[id].as_mut() else {
            return false;
        };
        let Err(wrong) = p.guard.step(step, self.now, half, cover) else {
            return true;
        };
        if p.guard.strike(self.now, p.ping) {
            let line = format!("{}: {wrong:?} at {:.1?}, put back", p.name, step.pos);
            let msg = ServerMsg::Correct {
                life: p.life,
                pos: p.pos,
            };
            let addr = p.addr;
            self.log.push(line);
            if let Some(addr) = addr {
                self.send(addr, msg);
            }
            self.judge(id);
        }
        false
    }
    /// Removes `id` if their game did too many impossible things.
    fn judge(&mut self, id: usize) {
        let Some(p) = self.players[id].as_ref() else {
            return;
        };
        if self.cfg.watch != crate::guard::Watch::Kick || !p.guard.out() {
            return;
        }
        if p.token != 0 {
            self.banned.push((p.token, self.now + crate::guard::BAN));
        }
        if let Some(addr) = p.addr {
            self.reject(addr);
        }
        self.leave(id, "was removed for cheating");
    }
    fn reject(&mut self, addr: SocketAddr) {
        let reason = "REMOVED FOR IMPOSSIBLE MOVES OR SHOTS. TRY AGAIN IN 10 MINUTES".into();
        self.send(addr, ServerMsg::Reject { reason });
    }
    /// Did `id` aim at one of `parts` (seen from one of `eyes`), with a round
    /// left to fire? Bots are the server's own.
    pub(crate) fn fair_shot(&mut self, id: usize, weapon: u8, eyes: &[V3], parts: &[V3]) -> bool {
        let now = self.now;
        if self.cfg.watch == crate::guard::Watch::Off {
            return true;
        }
        let Some(p) = self.players[id].as_mut().filter(|p| p.bot.is_none()) else {
            return true;
        };
        let gun = weapon as usize;
        // The shield needs no rounds.
        let loaded = gun >= GUNS || weapon == WEAPON_SHIELD || p.guard.spend(gun);
        if loaded && p.guard.aimed(now, weapon, eyes, parts) {
            return true;
        }
        p.guard.count(now, 0.7);
        let what = if loaded {
            "aim was elsewhere"
        } else {
            "magazine was empty"
        };
        self.log.push(format!("{}: hit refused, {what}", p.name));
        self.judge(id);
        false
    }

    /// Where player `id` was at server `tick` (within the last
    /// `REWIND_TICKS`; older or future ticks use the nearest kept).
    pub fn position_at(&self, id: usize, tick: u32) -> Option<V3> {
        let p = self.players[id].as_ref()?;
        let oldest = self.tick.saturating_sub(REWIND_TICKS);
        let tick = tick.clamp(oldest, self.tick);
        Some(
            p.history
                .iter()
                .rev()
                .find(|(t, _)| *t <= tick)
                .or(p.history.front())
                .map_or(p.pos, |(_, pos)| *pos),
        )
    }
    /// Is the straight line between two points clear of the map's cover?
    pub(crate) fn clear_sight(&mut self, from: V3, to: V3) -> bool {
        let map = self.current().0;
        if self.nav.as_ref().is_none_or(|(m, _)| *m != map) {
            self.nav = Some((map, fiveplay_net::nav::Nav::new(map)));
        }
        self.nav
            .as_ref()
            .is_some_and(|(_, nav)| !nav.blocked(from, to))
    }

    /// A reported hit, checked against where the victim was on the tick the
    /// shooter saw (lag compensation): in range, in sight past the map's
    /// cover, within the weapon's fire rate.
    fn hit(&mut self, attacker: usize, victim: usize, weapon: u8, zone: u8, tick: u32) {
        if horde::is_zombie(victim as u8) {
            self.hit_zombie(attacker, victim as u8, weapon, zone);
            return;
        }
        let melee = weapon == WEAPON_MELEE;
        if self.phase != PHASE_PLAYING
            || victim >= MAX_PLAYERS
            || (weapon as usize >= GUNS && !melee)
            || weapon == WEAPON_LAUNCHER
        {
            return;
        }
        if !self.enemies(attacker, victim) {
            return;
        }
        let range = if melee {
            MELEE_RANGE
        } else {
            WEAPON_RULES[weapon as usize].range
        };
        let seen = self.position_at(victim, tick).unwrap_or_default();
        let (a, v) = (
            self.players[attacker].as_ref().unwrap(),
            self.players[victim].as_ref().unwrap(),
        );
        if !a.alive || !v.alive || distance(a.pos, seen) > range + HIT_SLACK {
            return;
        }
        // Some part of the victim (legs, chest or head) must be in sight of
        // the shooter's eye; crouching lowers the eye, so try that too.
        let feet = seen[1] - 0.87;
        let eyes = |p: V3| [[p[0], p[1] + 0.65, p[2]], [p[0], p[1] + 0.22, p[2]]];
        let from = a.pos;
        let mut eyes = eyes(from).to_vec();
        if weapon == WEAPON_CROSSBOW {
            // The bolt was on its way for a while: where it was shot from.
            eyes.extend(
                a.history
                    .iter()
                    .step_by(3)
                    .map(|(_, p)| [p[0], p[1] + 0.65, p[2]]),
            );
        }
        let parts = [0.5, 1.2, 1.7].map(|h| [seen[0], feet + h, seen[2]]);
        let visible = eyes
            .iter()
            .any(|&eye| parts.iter().any(|&part| self.clear_sight(eye, part)));
        if !visible {
            return;
        }
        // A hit on the head has to be aimed near it, standing or crouched.
        let aim = if zone == ZONE_HEAD {
            &[1.15, 1.7][..]
        } else {
            &[0.5, 1.2, 1.7]
        };
        let aim: Vec<V3> = aim.iter().map(|h| [seen[0], feet + h, seen[2]]).collect();
        if !self.fair_shot(attacker, weapon, &eyes, &aim) {
            return;
        }
        let blocked = self.shielded(victim, from);
        if melee {
            let facing = self.players[victim].as_ref().unwrap().yaw;
            let a = self.players[attacker].as_mut().unwrap();
            if a.melee_cooldown > 0. {
                return;
            }
            // A little under the game's own pause, for network jitter.
            a.melee_cooldown = MELEE_COOLDOWN * 0.8;
            let damage = melee_damage(a.yaw, facing);
            if blocked {
                return;
            }
            self.kill_weapon = weapon;
            self.damage(victim, attacker, damage, false);
            self.kill_weapon = NONE;
            return;
        }
        let rule = WEAPON_RULES[weapon as usize];
        let a = self.players[attacker].as_ref().unwrap();
        // Gun Game: only the weapon the attacker's kill count allows.
        if self.mode() == MODE_GUN && weapon != gun_weapon(a.kills) {
            return;
        }
        if self
            .royale
            .as_ref()
            .is_some_and(|r| !r.has(attacker, weapon))
        {
            return;
        }
        let a = self.players[attacker].as_mut().unwrap();
        if a.ammo[weapon as usize] < 1. {
            return;
        }
        a.ammo[weapon as usize] -= 1.;
        if blocked {
            return;
        }
        let damage = rule.damage * zone_multiplier(zone);
        self.kill_weapon = weapon;
        self.damage(victim, attacker, damage, zone == ZONE_HEAD);
        self.kill_weapon = NONE;
    }
    /// Does `victim` hold a riot shield towards `from`?
    pub(crate) fn shielded(&self, victim: usize, from: V3) -> bool {
        self.players[victim].as_ref().is_some_and(|v| {
            v.weapon == WEAPON_SHIELD
                && shield_blocks(v.yaw, [v.pos[0], v.pos[2]], [from[0], from[2]])
        })
    }
    /// `attacker` hurts `victim` (a validated hit or a bot's shot).
    pub(crate) fn damage(&mut self, victim: usize, attacker: usize, amount: f32, headshot: bool) {
        let mut amount = amount;
        if let Some(r) = &mut self.royale {
            let soaked = amount.min(r.plates[victim]);
            r.plates[victim] -= soaked;
            amount -= soaked;
        }
        let Some(v) = self.players[victim].as_mut().filter(|v| v.alive) else {
            return;
        };
        v.health -= if v.armour > 0. {
            amount * ARMOUR_FACTOR
        } else {
            amount
        };
        v.attacker = attacker as u8;
        v.hurt_time = 0.;
        if v.health <= 0. {
            self.kill(victim, Some(attacker), headshot);
        }
    }

    pub(crate) fn kill(&mut self, victim: usize, killer: Option<usize>, headshot: bool) {
        let now = self.now;
        let mode = self.mode();
        let v = self.players[victim].as_mut().unwrap();
        v.alive = false;
        v.health = 0.;
        v.deaths += 1;
        v.died_at = now;
        let victim_name = v.name.clone();
        let mut line = format!("{victim_name} fell");
        if let Some(k) = killer {
            let kp = self.players[k].as_mut().unwrap();
            kp.kills += 1;
            if mode == MODE_GUN {
                // The next weapon comes loaded.
                kp.guard.refill(gun_weapon(kp.kills) as usize);
            }
            line = format!("{} killed {victim_name}", kp.name);
            if mode == MODE_TDM {
                let team = kp.team as usize & 1;
                self.team_score[team] += 1;
            }
            self.objective_kill(victim);
            // No radar or free armour in battle royale.
            if mode != MODE_ROYALE {
                self.streak(k);
            }
        }
        self.royale_out(victim);
        self.log.push(line);
        // The weapon: a validated hit's or a grenade's, else what the
        // killer holds (bots).
        let weapon = match (self.kill_weapon, killer) {
            (NONE, Some(k)) => self.players[k].as_ref().map_or(NONE, |p| p.weapon),
            (w, _) => w,
        };
        self.broadcast(
            ServerMsg::Kill {
                killer: killer.map_or(NONE, |k| k as u8),
                victim: victim as u8,
                headshot,
                weapon,
            },
            None,
        );
    }

    /// Counts a kill towards the killer's streak and gives any reward it
    /// earns, people and bots alike.
    pub(crate) fn streak(&mut self, id: usize) {
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        if !p.alive {
            return;
        }
        p.streak += 1;
        let Some(reward) = streak_reward(p.streak) else {
            return;
        };
        match reward {
            STREAK_RESUPPLY => {
                p.health = 100.;
                p.grenades = grenade::CARRY;
            }
            STREAK_ARMOUR => p.armour = ARMOUR_TIME,
            _ => {
                if let Some(brain) = &mut p.bot {
                    brain.radar = RADAR_TIME;
                }
            }
        }
        self.broadcast(
            ServerMsg::Streak {
                player: id as u8,
                reward,
            },
            None,
        );
    }
    /// Blinds bots who saw a flashbang go off (people's own games do it for
    /// them). Teammates are spared, the thrower is not.
    fn flash_bots(&mut self, owner: usize, centre: V3) {
        for id in 0..MAX_PLAYERS {
            let Some(p) = self.players[id].as_ref().filter(|p| p.alive) else {
                continue;
            };
            if p.bot.is_none()
                || (id != owner && self.players[owner].is_some() && !self.enemies(owner, id))
            {
                continue;
            }
            let eye = [p.pos[0], p.pos[1] + 0.65, p.pos[2]];
            let d = distance(eye, centre).max(0.01);
            let facing =
                (-p.yaw.sin() * (centre[0] - eye[0]) - p.yaw.cos() * (centre[2] - eye[2])) / d;
            let seconds = grenade::flash_seconds(d, facing);
            if seconds > 0.
                && self.clear_sight(centre, eye)
                && let Some(brain) = self.players[id].as_mut().and_then(|p| p.bot.as_mut())
            {
                brain.dazzle(seconds);
            }
        }
    }

    /// The current map's cover boxes (what grenades bounce off).
    fn cover_boxes(&mut self) -> Vec<(V3, V3)> {
        self.load_cover();
        self.cover.as_ref().map(|c| c.1.clone()).unwrap_or_default()
    }
    fn load_cover(&mut self) {
        let map = self.current().0;
        if self.cover.as_ref().is_none_or(|(m, _)| *m != map) {
            self.cover = Some((map, arena::solids(map)));
        }
    }
    /// Smoke cloud centres now.
    pub(crate) fn smoke_centres(&self) -> Vec<V3> {
        self.smokes.iter().map(|s| s.0).collect()
    }
    /// A player throws a grenade where they look (validated: alive, one
    /// left, not too soon after the last).
    pub(crate) fn throw(&mut self, id: usize, kind: u8, yaw: f32, pitch: f32) {
        if kind == grenade::KIND_SHELL {
            self.launch(id, yaw, pitch);
            return;
        }
        if self.phase != PHASE_PLAYING
            || kind as usize >= grenade::KINDS
            || !yaw.is_finite()
            || !pitch.is_finite()
        {
            return;
        }
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        let k = kind as usize;
        if !p.alive || p.grenades[k] == 0 || p.throw_cooldown > 0. {
            return;
        }
        p.grenades[k] -= 1;
        p.throw_cooldown = grenade::THROW_COOLDOWN;
        let line = format!("{} threw a {}", p.name, ["frag", "smoke", "flashbang"][k]);
        self.log.push(line);
        let p = self.players[id].as_mut().unwrap();
        let eye = [p.pos[0], p.pos[1] + 0.65, p.pos[2]];
        let (pos, vel) = grenade::launch(eye, yaw, pitch, p.vel);
        self.grenades.push(grenade::Grenade {
            kind,
            owner: id as u8,
            pos,
            vel,
            age: 0.,
        });
        self.broadcast(
            ServerMsg::Throw {
                player: id as u8,
                kind,
                pos,
                vel,
            },
            None,
        );
    }
    /// A player fires the grenade launcher.
    fn launch(&mut self, id: usize, yaw: f32, pitch: f32) {
        if self.phase != PHASE_PLAYING
            || self.mode() == MODE_GUN
            || self
                .royale
                .as_ref()
                .is_some_and(|r| !r.has(id, WEAPON_LAUNCHER))
            || !yaw.is_finite()
            || !pitch.is_finite()
        {
            return;
        }
        let gun = WEAPON_LAUNCHER as usize;
        let Some(p) = self.players[id]
            .as_mut()
            .filter(|p| p.alive && p.ammo[gun] >= 1.)
        else {
            return;
        };
        p.ammo[gun] -= 1.;
        let eye = [p.pos[0], p.pos[1] + 0.65, p.pos[2]];
        let (pos, vel) = grenade::launch_shell(eye, yaw, pitch);
        self.grenades.push(grenade::Grenade {
            kind: grenade::KIND_SHELL,
            owner: id as u8,
            pos,
            vel,
            age: 0.,
        });
        self.broadcast(
            ServerMsg::Throw {
                player: id as u8,
                kind: grenade::KIND_SHELL,
                pos,
                vel,
            },
            None,
        );
    }
    /// Flies grenades; frags hurt everyone in range and in sight (the
    /// thrower too, but not teammates), smoke starts a cloud.
    fn step_grenades(&mut self, dt: f32) {
        for s in &mut self.smokes {
            s.1 -= dt;
        }
        self.smokes.retain(|s| s.1 > 0.);
        for p in self.players.iter_mut().flatten() {
            p.throw_cooldown = (p.throw_cooldown - dt).max(0.);
            p.melee_cooldown = (p.melee_cooldown - dt).max(0.);
            p.armour = (p.armour - dt).max(0.);
        }
        if self.grenades.is_empty() {
            return;
        }
        let boxes = self.cover_boxes();
        let half = arena_half(self.current().0);
        let mut blasts = Vec::new();
        // A shell goes off against whoever it runs into.
        let mut bodies: Vec<(usize, V3, f32)> = (0..MAX_PLAYERS)
            .filter_map(|i| {
                let p = self.players[i].as_ref().filter(|p| p.alive)?;
                Some((i, [p.pos[0], p.pos[1] - 0.87, p.pos[2]], 1.85))
            })
            .collect();
        if let Some(horde) = &self.horde {
            bodies.extend(
                horde
                    .zombies
                    .iter()
                    .map(|z| (usize::MAX, z.feet, 1.8 * horde::rule(z.kind).scale)),
            );
        }
        let teams: Vec<Option<u8>> = (0..MAX_PLAYERS)
            .map(|i| self.players[i].as_ref().map(|p| p.team))
            .collect();
        let mode = self.mode();
        let foe = |a: usize, b: usize| {
            b == usize::MAX
                || (a != b && mode != MODE_HORDE && (!team_mode(mode) || teams[a] != teams[b]))
        };
        self.grenades.retain_mut(|g| {
            let from = g.pos;
            let mut done = g.advance(dt, &boxes, half);
            if g.kind == grenade::KIND_SHELL {
                let into = bodies
                    .iter()
                    .filter(|(id, _, _)| foe(g.owner as usize, *id))
                    .find_map(|&(_, feet, height)| grenade::runs_into(from, g.pos, feet, height));
                if let Some(at) = into {
                    g.pos = at;
                    done = true;
                }
            }
            if done {
                blasts.push(*g);
                false
            } else {
                true
            }
        });
        for g in blasts {
            self.broadcast(
                ServerMsg::Blast {
                    player: g.owner,
                    kind: g.kind,
                    pos: g.pos,
                },
                None,
            );
            if g.kind == grenade::KIND_SMOKE {
                self.smokes.push((g.pos, grenade::SMOKE_TIME));
                continue;
            }
            if self.phase != PHASE_PLAYING {
                continue;
            }
            let owner = g.owner as usize;
            let centre = [g.pos[0], g.pos[1] + 0.3, g.pos[2]];
            if g.kind == grenade::KIND_FLASH {
                self.flash_bots(owner, centre);
                continue;
            }
            self.blast_zombies(owner, centre, g.kind);
            for victim in 0..MAX_PLAYERS {
                let Some(v) = self.players[victim].as_ref().filter(|v| v.alive) else {
                    continue;
                };
                let chest = [v.pos[0], v.pos[1] + 0.2, v.pos[2]];
                let mut damage = grenade::blast_damage(g.kind, distance(centre, chest));
                if damage <= 0. {
                    continue;
                }
                if victim == owner {
                    damage *= 0.5;
                } else if self.players[owner].is_some() && !self.enemies(owner, victim) {
                    continue;
                }
                if !self.clear_sight(centre, chest) {
                    continue;
                }
                if self.shielded(victim, centre) {
                    damage *= SHIELD_FACTOR;
                }
                self.kill_weapon = grenade::blast_weapon(g.kind);
                if victim == owner {
                    // Your own grenade: no kill to credit.
                    let v = self.players[victim].as_mut().unwrap();
                    v.health -= damage;
                    v.hurt_time = 0.;
                    if v.health <= 0. {
                        self.kill(victim, None, false);
                    }
                } else if self.players[owner].is_some() {
                    self.damage(victim, owner, damage, false);
                }
                self.kill_weapon = NONE;
            }
        }
    }

    fn finished(&self) -> bool {
        if let Some(horde) = &self.horde {
            return horde.over.is_some();
        }
        if self.royale.is_some() {
            return self.royale_over();
        }
        let limit = score_limit(self.mode());
        self.remaining <= 0.
            || if team_mode(self.mode()) {
                self.team_score.iter().any(|&s| s >= limit)
            } else {
                self.players.iter().flatten().any(|p| p.kills >= limit)
            }
    }

    /// Starts the next match: scores reset, teams rebalanced, everyone respawns.
    pub(crate) fn restart_match(&mut self, advance: bool) {
        self.grenades.clear();
        self.smokes.clear();
        if advance {
            if self.vote_winner != NONE {
                self.playing = Some(self.vote_options[self.vote_winner as usize]);
            } else {
                self.playing = None;
                self.rotation_index = (self.rotation_index + 1) % self.cfg.rotation.len().max(1);
            }
        }
        self.vote_winner = NONE;
        self.supplies = [0.; SUPPLY_COUNT];
        self.match_id = self.match_id.wrapping_add(1);
        self.phase = PHASE_PLAYING;
        self.remaining = self.cfg.match_seconds;
        self.team_score = [0; 2];
        self.objective = Default::default();
        let (map, mode) = self.current();
        self.horde = (mode == MODE_HORDE).then(|| horde::Horde::new(map, self.random() as u64));
        self.royale =
            (mode == MODE_ROYALE).then(|| crate::royale::Royale::new(self.random() as u32));
        let roll = self.random() / 7;
        self.sky = match self.cfg.sky {
            Some(sky) => sky::fit(map, sky),
            None => sky::roll(map, roll),
        };
        self.deal_skills();
        // People alternate between the teams, then bots even them out.
        let mut n = 0;
        for p in self.players.iter_mut().flatten() {
            p.kills = 0;
            p.deaths = 0;
            if p.bot.is_none() {
                p.team = n % 2;
                n += 1;
            }
        }
        let mut size = [n.div_ceil(2), n / 2];
        for p in self.players.iter_mut().flatten() {
            if p.bot.is_some() {
                p.team = (size[1] < size[0]) as u8;
                size[p.team as usize] += 1;
            }
        }
        if mode == MODE_HORDE {
            for p in self.players.iter_mut().flatten() {
                p.team = HORDE_TEAM;
            }
        }
        for i in 0..MAX_PLAYERS {
            if self.players[i].is_some() {
                self.spawn(i);
            }
        }
        self.log.push(format!(
            "match {} started: {} {} ({})",
            self.match_id,
            map_name(map),
            mode_name(mode),
            sky::KEYS[self.sky as usize]
        ));
    }

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.now += dt;
        self.tick = self.tick.wrapping_add(1);
        let now = self.now;
        for id in 0..MAX_PLAYERS {
            let Some(p) = self.players[id].as_mut() else {
                continue;
            };
            if let Some(since) = p.held_since {
                if now - since > REJOIN_WINDOW {
                    self.leave(id, "did not come back");
                }
            } else if p.bot.is_none() && now - p.last_seen > TIMEOUT {
                // Hold their place: a bot plays it until they rejoin.
                p.addr = None;
                p.held_since = Some(now);
                p.bot = Some(crate::bots::Brain::new(100 + id, 0.5));
                let name = p.name.clone();
                self.log.push(format!(
                    "{name} lost connection; holding their place for {REJOIN_WINDOW:.0} s"
                ));
            }
        }
        for p in self.players.iter_mut().flatten() {
            for (w, rule) in WEAPON_RULES.iter().enumerate() {
                let refill = rule.pellets as f32 / rule.interval * dt;
                p.ammo[w] = (p.ammo[w] + refill).min(bucket(rule));
            }
            p.guard.rest(dt);
            p.chat = (p.chat + dt / CHAT_REFILL).min(CHAT_BURST);
            p.hurt_time += dt;
            if p.alive && p.hurt_time > 5. && self.royale.is_none() {
                p.health = (p.health + 8. * dt).min(100.);
            }
        }
        self.manage_bots();
        if self.humans() == 0 {
            return;
        }
        if self.phase == PHASE_PLAYING {
            self.objective_step(dt);
            self.horde_step(dt);
            self.royale_step(dt);
        }
        self.step_bots(dt);
        self.step_grenades(dt);
        // Remember where everyone was this tick, for lag-compensated hits.
        let tick = self.tick;
        for p in self.players.iter_mut().flatten() {
            if p.alive {
                p.history.push_back((tick, p.pos));
                while p
                    .history
                    .front()
                    .is_some_and(|(t, _)| tick - t > REWIND_TICKS)
                {
                    p.history.pop_front();
                }
            }
        }
        for t in &mut self.supplies {
            *t = (*t - dt).max(0.);
        }
        let playing = self.phase == PHASE_PLAYING;
        self.remaining = match (&self.horde, &self.royale) {
            // No clock: the time until the next wave, or for the zone.
            (Some(horde), _) if playing => horde.pause,
            (_, Some(royale)) if playing => royale.zone.timer,
            _ => (self.remaining - dt).max(0.),
        };
        match self.phase {
            PHASE_PLAYING => {
                if self.finished() {
                    self.royale_places();
                    self.phase = PHASE_RESULTS;
                    self.remaining = self.cfg.results_seconds;
                    self.log.push(format!("match {} over", self.match_id));
                }
            }
            _ if self.remaining > 0. => {}
            PHASE_RESULTS if self.cfg.vote => self.start_vote(),
            PHASE_VOTE if self.vote_winner == NONE => {
                self.vote_winner = self.tally();
                self.remaining = VOTE_REVEAL;
                let (map, mode) = self.vote_options[self.vote_winner as usize];
                self.log
                    .push(format!("vote picked {} {}", map_name(map), mode_name(mode)));
            }
            _ => self.restart_match(true),
        }
    }

    /// What the server browser shows.
    pub fn info(&self, nonce: u32) -> ServerInfo {
        let (map, mode) = self.current();
        ServerInfo {
            nonce,
            name: self.cfg.name.clone(),
            map,
            mode,
            phase: self.phase,
            players: self.humans() as u8,
            bots: (self.count() - self.humans()) as u8,
            max_players: self.slots() as u8,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let (map, mode) = self.current();
        Snapshot {
            tick: self.tick,
            match_id: self.match_id,
            phase: self.phase,
            remaining: self.remaining,
            mode,
            map,
            sky: self.sky,
            team_score: self.team_score,
            supplies: (0..SUPPLY_COUNT)
                .filter(|&i| self.supplies[i] <= 0.)
                .fold(0, |bits, i| bits | 1 << i),
            vote_options: self.vote_options,
            vote_winner: self.vote_winner,
            flags: self.objective.flags,
            hill: self.objective.hill,
            tags: self
                .objective
                .tags
                .iter()
                .map(|&(pos, team, _)| (pos, team))
                .collect(),
            horde: self.horde.as_ref().map(|h| h.state()),
            royale: self.royale.as_ref().map(|r| r.state()),
            players: self
                .players
                .iter()
                .enumerate()
                .filter_map(|(i, p)| p.as_ref().map(|p| (i, p)))
                .map(|(i, p)| PlayerState {
                    id: i as u8,
                    name: p.name.clone(),
                    team: p.team,
                    alive: p.alive,
                    health: p.health.clamp(0., 100.).ceil() as u8,
                    kills: p.kills,
                    deaths: p.deaths,
                    life: p.life,
                    attacker: p.attacker,
                    pos: p.pos,
                    vel: p.vel,
                    yaw: p.yaw,
                    pitch: p.pitch,
                    weapon: p.weapon,
                    suit: p.suit,
                    hook: p.hook.filter(|_| p.alive),
                    pose: p.pose,
                    vote: p.vote,
                    ping: if p.bot.is_some() { 0 } else { p.ping },
                    kind: match (&p.bot, p.held_since) {
                        (_, Some(_)) => KIND_AWAY,
                        (Some(_), None) => KIND_BOT,
                        (None, None) => KIND_PERSON,
                    },
                })
                .collect(),
        }
    }
    /// Queues a snapshot for every connected player.
    pub fn send_snapshots(&mut self) {
        if self.humans() > 0 {
            let snap = ServerMsg::Snapshot(self.snapshot());
            self.broadcast(snap, None);
        }
    }
    /// One-line JSON for the HTTP status endpoint.
    pub fn status_json(&self) -> String {
        let (map, mode) = self.current();
        let names: Vec<String> = self
            .players
            .iter()
            .flatten()
            .map(|p| {
                format!(
                    "{{\"name\":\"{}\",\"kills\":{},\"deaths\":{},\"bot\":{}}}",
                    p.name,
                    p.kills,
                    p.deaths,
                    p.bot.is_some()
                )
            })
            .collect();
        format!(
            "{{\"game\":\"fiveplay\",\"protocol\":{VERSION},\"map\":\"{}\",\"mode\":\"{}\",\"phase\":\"{}\",\"remaining\":{:.0},\"players\":{},\"bots\":{},\"max_players\":{},\"roster\":[{}]}}",
            map_name(map),
            mode_name(mode),
            match self.phase {
                PHASE_PLAYING => "playing",
                PHASE_VOTE => "vote",
                _ => "results",
            },
            self.remaining,
            self.humans(),
            self.count() - self.humans(),
            self.slots(),
            names.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn addr(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }
    fn hello(g: &mut Game, port: u16, name: &str) -> usize {
        g.handle(
            addr(port),
            ClientMsg::Hello {
                name: name.into(),
                token: port as u64,
            },
        );
        g.id_of(addr(port)).unwrap()
    }
    fn place(g: &mut Game, id: usize, pos: V3) {
        g.players[id].as_mut().unwrap().pos = pos;
    }
    /// Advances `seconds` while the players on `ports` keep talking.
    fn run(g: &mut Game, ports: &[u16], seconds: f32) {
        for _ in 0..(seconds * 10.).ceil() as usize {
            for &port in ports {
                g.handle(addr(port), ClientMsg::Respawn);
            }
            g.step(0.1);
        }
    }
    /// A game without bots (the bot tests add their own).
    fn game(mode: u8) -> Game {
        Game::new(Config {
            rotation: vec![(MAP_SECTOR05, mode)],
            bots: 0,
            ..Default::default()
        })
    }
    /// Objective events as the player on port 1 receives them.
    fn events(g: &Game) -> Vec<(u8, u8, u8)> {
        g.outbox
            .iter()
            .filter(|(to, _)| *to == addr(1))
            .filter_map(|(_, m)| match m {
                ServerMsg::Objective {
                    event,
                    team,
                    player,
                } => Some((*event, *team, *player)),
                _ => None,
            })
            .collect()
    }
    fn team_of(g: &Game, id: usize) -> u8 {
        g.players[id].as_ref().unwrap().team
    }
    /// Standing at a spot on the floor (the protocol's capsule centre).
    fn stand(g: &mut Game, id: usize, at: V3) {
        place(g, id, [at[0], at[1] + 0.87, at[2]]);
    }

    #[test]
    fn every_start_of_the_server_has_its_own_luck() {
        let draw = |luck: u64| {
            let mut g = Game::new(Config::default());
            g.shuffle(luck);
            (0..8).map(|_| g.random() % 5).collect::<Vec<_>>()
        };
        assert_eq!(draw(7), draw(7));
        let seen: std::collections::HashSet<_> = (1..40).map(draw).collect();
        assert!(seen.len() > 35);
    }
    #[test]
    fn frag_grenades_are_counted_and_hurt_enemies_in_sight() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        run(&mut g, &[1, 2], 0.3);
        // Open lane at z = 24; B stands 8 m in front of A (A faces -X).
        stand(&mut g, a, [-12., 0., 24.]);
        stand(&mut g, b, [-20., 0., 24.]);
        let throw = |g: &mut Game| {
            g.handle(
                addr(1),
                ClientMsg::Throw {
                    kind: grenade::KIND_FRAG,
                    yaw: std::f32::consts::FRAC_PI_2,
                    pitch: -0.25,
                },
            )
        };
        throw(&mut g);
        throw(&mut g); // too soon after the first
        assert_eq!(g.grenades.len(), 1);
        assert_eq!(g.players[a].as_ref().unwrap().grenades, [1, 1, 1]);
        // Hold both still while it flies (no client updates in this test).
        for _ in 0..30 {
            stand(&mut g, a, [-12., 0., 24.]);
            stand(&mut g, b, [-20., 0., 24.]);
            g.step(0.1);
        }
        assert!(g.grenades.is_empty(), "it went off");
        let blast = g
            .outbox
            .iter()
            .find_map(|(_, m)| match m {
                ServerMsg::Blast { pos, .. } => Some(*pos),
                _ => None,
            })
            .expect("a blast was sent");
        let hurt = 100. - g.players[b].as_ref().unwrap().health;
        assert!(hurt > 0., "b was hurt (blast at {blast:?})");
        // Grenades run out.
        let p = g.players[a].as_mut().unwrap();
        p.grenades = [0, 1, 0];
        p.throw_cooldown = 0.;
        throw(&mut g);
        assert!(g.grenades.is_empty(), "none left");
    }

    #[test]
    fn a_shield_stops_the_front_and_shells_blow_up() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        run(&mut g, &[1, 2], 0.3);
        let stay = |g: &mut Game, yaw: f32| {
            stand(g, a, [-12., 0., 24.]);
            stand(g, b, [-20., 0., 24.]);
            let v = g.players[b].as_mut().unwrap();
            v.weapon = WEAPON_SHIELD;
            v.yaw = yaw;
            v.health = 100.;
            v.alive = true;
        };
        let shoot = |g: &mut Game, weapon: u8| {
            let tick = g.tick;
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: b as u8,
                    weapon,
                    zone: 1,
                    tick,
                },
            )
        };
        let health = |g: &Game| g.players[b].as_ref().unwrap().health;
        // B looks at A (+X), then away.
        let facing = -std::f32::consts::FRAC_PI_2;
        stay(&mut g, facing);
        g.step(0.1);
        shoot(&mut g, 0);
        assert_eq!(health(&g), 100., "the shield holds");
        stay(&mut g, -facing);
        g.step(0.1);
        shoot(&mut g, 0);
        assert!(health(&g) < 100., "not from behind");
        // The launcher never reports hits; its shells do the work.
        stay(&mut g, -facing);
        shoot(&mut g, WEAPON_LAUNCHER);
        assert_eq!(health(&g), 100.);
        g.handle(
            addr(1),
            ClientMsg::Throw {
                kind: grenade::KIND_SHELL,
                yaw: std::f32::consts::FRAC_PI_2,
                pitch: -0.1,
            },
        );
        assert_eq!(g.grenades.len(), 1);
        for _ in 0..12 {
            g.step(0.05);
        }
        assert!(g.grenades.is_empty(), "it went off on landing");
        assert!(g.players[b].as_ref().unwrap().health < 60.);
        assert_eq!(
            g.players[a].as_ref().unwrap().grenades,
            grenade::CARRY,
            "shells are not hand grenades"
        );
        // And only so many of them.
        for _ in 0..9 {
            g.handle(
                addr(1),
                ClientMsg::Throw {
                    kind: grenade::KIND_SHELL,
                    yaw: 0.,
                    pitch: 1.,
                },
            );
        }
        assert!(g.grenades.len() <= 3, "{}", g.grenades.len());
    }

    #[test]
    fn the_knife_needs_reach_and_time_and_streaks_pay_out() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        run(&mut g, &[1, 2], 0.3);
        let swing = |g: &mut Game| {
            let tick = g.tick;
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: b as u8,
                    weapon: WEAPON_MELEE,
                    zone: 1,
                    tick,
                },
            )
        };
        let health = |g: &Game| g.players[b].as_ref().unwrap().health;
        // Too far away.
        stand(&mut g, a, [-12., 0., 24.]);
        stand(&mut g, b, [-20., 0., 24.]);
        g.step(0.1);
        swing(&mut g);
        assert_eq!(health(&g), 100.);
        // Face to face: one swing counts, a second at once does not.
        stand(&mut g, b, [-13.5, 0., 24.]);
        g.players[a].as_mut().unwrap().yaw = 0.;
        g.players[b].as_mut().unwrap().yaw = std::f32::consts::PI;
        g.step(0.1);
        swing(&mut g);
        swing(&mut g);
        assert_eq!(health(&g), 100. - MELEE_DAMAGE);
        // Armour halves it.
        let p = g.players[b].as_mut().unwrap();
        p.health = 100.;
        p.armour = 5.;
        g.players[a].as_mut().unwrap().melee_cooldown = 0.;
        swing(&mut g);
        assert_eq!(health(&g), 100. - MELEE_DAMAGE * ARMOUR_FACTOR);
        // From behind it kills; the third kill in one life earns the radar,
        // the fifth refills grenades.
        g.players[a].as_mut().unwrap().grenades = [0; grenade::KINDS];
        for n in 1..=5 {
            g.spawn(b);
            stand(&mut g, b, [-13.5, 0., 24.]);
            g.players[b].as_mut().unwrap().yaw = 0.;
            g.players[a].as_mut().unwrap().melee_cooldown = 0.;
            swing(&mut g);
            assert!(!g.players[b].as_ref().unwrap().alive, "kill {n}");
        }
        let rewards: Vec<u8> = g
            .outbox
            .iter()
            .filter(|(to, _)| *to == addr(1))
            .filter_map(|(_, m)| match m {
                ServerMsg::Streak { reward, .. } => Some(*reward),
                _ => None,
            })
            .collect();
        assert_eq!(rewards, [STREAK_RADAR, STREAK_RESUPPLY]);
        assert_eq!(g.players[a].as_ref().unwrap().grenades, grenade::CARRY);
        // Dying ends the streak.
        g.spawn(a);
        assert_eq!(g.players[a].as_ref().unwrap().streak, 0);
    }

    #[test]
    fn smoke_clouds_last_and_block_sight() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        run(&mut g, &[1], 0.3);
        stand(&mut g, a, [0., 0., 24.]);
        g.handle(
            addr(1),
            ClientMsg::Throw {
                kind: grenade::KIND_SMOKE,
                yaw: 0.,
                pitch: 0.,
            },
        );
        for _ in 0..20 {
            g.step(0.1);
        }
        assert_eq!(g.smokes.len(), 1);
        let c = g.smokes[0].0;
        let left = [c[0] - 8., 1.2, c[2]];
        let right = [c[0] + 8., 1.2, c[2]];
        assert!(grenade::smoke_blocks(left, right, &g.smoke_centres()));
        for _ in 0..(grenade::SMOKE_TIME * 10.) as usize {
            g.step(0.1);
        }
        assert!(g.smokes.is_empty(), "the cloud clears");
    }

    #[test]
    fn hits_are_checked_where_the_shooter_saw_the_victim() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let hit = |g: &mut Game, tick| {
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: b as u8,
                    weapon: 4,
                    zone: 1,
                    tick,
                },
            );
            100. - g.players[b].as_ref().unwrap().health
        };
        // B runs along the open lane at z = 24, away from A.
        place(&mut g, a, [-20., 0.87, 24.]);
        place(&mut g, b, [0., 0.87, 24.]);
        g.step(0.01);
        let seen = g.tick;
        for k in 1..=10 {
            place(&mut g, b, [k as f32 * 6., 0.87, 24.]);
            g.step(0.01);
        }
        // B is now 80 m away, beyond the sidearm's 75 m: a hit on where B
        // is now fails, but A saw B 20 m away ten ticks ago, and that hit
        // counts.
        let now = g.tick;
        assert_eq!(hit(&mut g, now), 0.);
        assert!(hit(&mut g, seen) > 0.);
        // Claims older than half a second use the oldest position kept.
        assert_eq!(
            g.position_at(b, 0),
            g.players[b].as_ref().unwrap().history.front().map(|h| h.1)
        );
    }

    #[test]
    fn hits_through_walls_are_refused() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        // A pillar on Sector 05 (x 10.5..15.5, z 3.5..8.5) stands between them.
        place(&mut g, a, [13., 0.87, 1.]);
        place(&mut g, b, [13., 0.87, 11.]);
        g.step(0.01);
        let tick = g.tick;
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: b as u8,
                weapon: 0,
                zone: 1,
                tick,
            },
        );
        assert_eq!(g.players[b].as_ref().unwrap().health, 100.);
        // In the open it counts.
        place(&mut g, a, [20., 0.87, 1.]);
        place(&mut g, b, [20., 0.87, 11.]);
        g.step(0.01);
        let tick = g.tick;
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: b as u8,
                weapon: 0,
                zone: 1,
                tick,
            },
        );
        assert!(g.players[b].as_ref().unwrap().health < 100.);
    }

    #[test]
    fn the_browser_query_needs_no_join() {
        let mut g = Game::new(Config {
            name: clean_server_name("ben's arena"),
            bots: 3,
            rotation: vec![(MAP_TIMBERLINE, MODE_CTF)],
            ..Default::default()
        });
        hello(&mut g, 1, "a");
        g.step(0.01);
        g.outbox.clear();
        g.handle(addr(50), ClientMsg::Query { nonce: 9 });
        assert_eq!(g.count(), 3, "querying does not join");
        assert_eq!(
            g.outbox,
            [(
                addr(50),
                ServerMsg::Info(ServerInfo {
                    nonce: 9,
                    name: "BEN'S ARENA".into(),
                    map: MAP_TIMBERLINE,
                    mode: MODE_CTF,
                    phase: PHASE_PLAYING,
                    players: 1,
                    bots: 2,
                    max_players: 6,
                })
            )]
        );
    }

    #[test]
    fn bots_fill_the_match_and_make_room_for_people() {
        let mut g = Game::new(Config {
            bots: 4,
            ..Default::default()
        });
        g.step(0.1);
        assert_eq!(g.count(), 0, "no bots on an empty server");
        hello(&mut g, 1, "a");
        g.step(0.1);
        assert_eq!((g.humans(), g.count()), (1, 4));
        assert!(g.status_json().contains("\"players\":1,\"bots\":3"));
        // People take bots' places, even on a full server.
        for port in 2..=6 {
            hello(&mut g, port, "p");
            g.step(0.01);
        }
        assert_eq!((g.humans(), g.count()), (6, 6));
        // As people leave, bots come back up to four combatants.
        for port in 2..=6 {
            g.handle(addr(port), ClientMsg::Bye);
        }
        g.step(0.01);
        assert_eq!((g.humans(), g.count()), (1, 4));
        g.handle(addr(1), ClientMsg::Bye);
        g.step(0.01);
        assert_eq!(g.count(), 0, "the bots leave with the last person");
    }

    #[test]
    fn bots_balance_teams_move_and_fight() {
        let mut g = Game::new(Config {
            rotation: vec![(MAP_SECTOR05, MODE_TDM)],
            bots: 4,
            ..Default::default()
        });
        let a = hello(&mut g, 1, "a");
        g.step(0.01);
        let teams: Vec<u8> = g.players.iter().flatten().map(|p| p.team).collect();
        assert_eq!(teams.iter().filter(|&&t| t == 0).count(), 2, "{teams:?}");
        let start: Vec<V3> = g.players.iter().flatten().map(|p| p.pos).collect();
        let mut hurt = false;
        for _ in 0..300 {
            g.handle(addr(1), ClientMsg::Respawn);
            // Stand in the open in the middle of the arena.
            if g.players[a].as_ref().unwrap().alive {
                stand(&mut g, a, [0., 0., 18.]);
            }
            g.step(0.1);
            let p = g.players[a].as_ref().unwrap();
            hurt |= p.health < 100. || !p.alive;
        }
        let end: Vec<V3> = g.players.iter().flatten().map(|p| p.pos).collect();
        assert!(start.iter().zip(&end).any(|(s, e)| s != e), "bots moved");
        assert!(hurt, "the enemy bots found and shot the player");
        assert!(
            g.outbox
                .iter()
                .any(|(_, m)| matches!(m, ServerMsg::Shot { .. })),
            "bot shots show as tracers"
        );
    }

    /// Plays `seconds` of bots against each other (the one person stays
    /// dead) and returns what was sent and each bot's (level, kills).
    fn watch_bots(map: u8, seconds: f32) -> (Vec<ServerMsg>, Vec<(f32, u16)>, usize) {
        let mut g = Game::new(Config {
            rotation: vec![(map, MODE_FFA)],
            match_seconds: 9999.,
            bots: 6,
            ..Default::default()
        });
        g.seed ^= u64::from(map) << 7;
        let me = hello(&mut g, 1, "ACE");
        let mut msgs = Vec::new();
        let mut climbs = 0;
        for _ in 0..(seconds * TICK_RATE) as usize {
            let watcher = g.players[me].as_mut().unwrap();
            watcher.last_seen = g.now;
            watcher.alive = false;
            let before: Vec<f32> = (0..MAX_PLAYERS)
                .map(|i| g.players[i].as_ref().map_or(0., |p| p.pos[1]))
                .collect();
            g.step(1. / TICK_RATE);
            for i in 0..MAX_PLAYERS {
                let p = g.players[i].as_ref();
                climbs += p
                    .is_some_and(|p| p.alive && p.pos[1] > 1.2 + 0.87 && before[i] <= 1.2 + 0.87)
                    as usize;
            }
            msgs.extend(g.outbox.drain(..).map(|m| m.1));
            if g.phase != PHASE_PLAYING {
                break;
            }
        }
        let levels = g
            .players
            .iter()
            .flatten()
            .filter_map(|p| Some((p.bot.as_ref()?.skill.level, p.kills)))
            .collect();
        (msgs, levels, climbs)
    }
    #[test]
    fn bots_differ_use_the_knife_climb_and_earn_streaks() {
        let (mut knifed, mut streaks, mut climbed) = (0, 0, 0);
        let (mut sharp, mut dull) = (0, 0);
        for map in MAPS {
            let (msgs, mut bots, climbs) = watch_bots(map, 240.);
            let kills = msgs
                .iter()
                .filter(|m| matches!(m, ServerMsg::Kill { .. }))
                .count();
            let knives = msgs
                .iter()
                .filter(|m| matches!(m, ServerMsg::Kill { weapon, .. } if *weapon == WEAPON_MELEE))
                .count();
            let rewards = msgs
                .iter()
                .filter(|m| matches!(m, ServerMsg::Streak { .. }))
                .count();
            bots.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!(
                "map {map}: {kills} kills, {knives} knife, {rewards} streaks, {climbs} climbs, {bots:?}"
            );
            assert!(kills > 15, "map {map}: only {kills} kills");
            knifed += knives;
            streaks += rewards;
            climbed += climbs;
            dull += bots[0].1;
            sharp += bots[bots.len() - 1].1;
        }
        assert!(knifed > 3 && streaks > 2 && climbed > 3);
        assert!(sharp > 2 * dull, "best {sharp}, worst {dull}");
    }
    #[test]
    fn capture_the_flag() {
        let mut g = game(MODE_CTF);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let (ta, tb) = (team_of(&g, a), team_of(&g, b));
        assert_ne!(ta, tb);
        // A takes B's flag at B's base...
        stand(&mut g, a, rules::base(tb));
        stand(&mut g, b, [0., 0., 20.]);
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_FLAG_TAKEN, tb, a as u8)]);
        assert_eq!(g.snapshot().flags[tb as usize].state, FLAG_CARRIED);
        // ...dies on the way: the flag drops where A fell; B returns it.
        stand(&mut g, a, [5., 0., 20.]);
        g.step(0.05);
        g.kill(a, Some(b), false);
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_FLAG_DROPPED, tb, a as u8)]);
        assert_eq!(g.objective.flags[tb as usize].pos, [5., 0., 20.]);
        stand(&mut g, b, [5., 0., 20.]);
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_FLAG_RETURNED, tb, b as u8)]);
        // A respawns, takes it again and brings it home: a capture.
        g.handle(addr(1), ClientMsg::Respawn);
        run(&mut g, &[1, 2], RESPAWN_DELAY + 0.5);
        stand(&mut g, b, [0., 0., 20.]);
        stand(&mut g, a, rules::base(tb));
        g.step(0.05);
        stand(&mut g, a, rules::base(ta));
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_FLAG_CAPTURED, tb, a as u8)]);
        assert_eq!(g.team_score[ta as usize], 1);
        assert_eq!(g.objective.flags[tb as usize].state, FLAG_HOME);
    }

    #[test]
    fn a_dropped_flag_goes_home_on_its_own() {
        let mut g = game(MODE_CTF);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let tb = team_of(&g, b);
        stand(&mut g, a, rules::base(tb));
        stand(&mut g, b, [0., 0., 20.]);
        g.step(0.05);
        g.kill(a, Some(b), false);
        g.outbox.clear();
        run(&mut g, &[1, 2], rules::AUTO_RETURN + 0.5);
        assert!(events(&g).contains(&(EV_FLAG_RESET, tb, NONE)));
        assert_eq!(g.objective.flags[tb as usize].state, FLAG_HOME);
    }

    #[test]
    fn king_of_the_hill_scores_only_an_uncontested_hill() {
        let mut g = game(MODE_KOTH);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let ta = team_of(&g, a) as usize;
        stand(&mut g, b, [0., 0., 20.]);
        stand(&mut g, a, [1., 0., 1.]);
        for _ in 0..35 {
            g.step(0.1);
        }
        assert_eq!(g.team_score[ta], 3);
        assert_eq!(
            g.snapshot().hill,
            if ta == 0 { HILL_TEAM0 } else { HILL_TEAM1 }
        );
        stand(&mut g, b, [-1., 0., 0.]);
        for _ in 0..30 {
            g.step(0.1);
        }
        assert_eq!(g.snapshot().hill, HILL_CONTESTED);
        assert_eq!(g.team_score, if ta == 0 { [3, 0] } else { [0, 3] });
    }

    #[test]
    fn kill_confirmed_tags_score_or_are_denied() {
        let mut g = game(MODE_KC);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let (ta, tb) = (team_of(&g, a), team_of(&g, b));
        stand(&mut g, a, [0., 0., 20.]);
        stand(&mut g, b, [4., 0., 20.]);
        g.kill(b, Some(a), false);
        assert_eq!(g.snapshot().tags, vec![([4., 0., 20.], tb)]);
        assert_eq!(g.team_score, [0, 0], "a kill alone does not score");
        stand(&mut g, a, [4., 0., 20.]);
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_TAG_CONFIRMED, tb, a as u8)]);
        assert_eq!(g.team_score[ta as usize], 1);
        // A fall leaves no tag; a teammate's tag is denied.
        g.handle(addr(1), ClientMsg::Fall);
        assert!(g.objective.tags.is_empty());
        g.handle(addr(2), ClientMsg::Respawn);
        run(&mut g, &[1, 2], RESPAWN_DELAY + 0.5);
        stand(&mut g, a, [-8., 0., 12.]);
        stand(&mut g, b, [8., 0., 12.]);
        g.kill(a, Some(b), false);
        g.handle(addr(1), ClientMsg::Respawn);
        run(&mut g, &[1, 2], RESPAWN_DELAY + 0.5);
        stand(&mut g, a, [-8., 0., 12.]);
        g.outbox.clear();
        g.step(0.05);
        assert_eq!(events(&g), [(EV_TAG_DENIED, ta, a as u8)]);
        assert_eq!(g.team_score[tb as usize], 0);
    }

    #[test]
    fn the_vote_offers_the_objective_modes_too() {
        let mut g = game(MODE_FFA);
        hello(&mut g, 1, "a");
        let mut seen = Vec::new();
        for _ in 0..60 {
            g.start_vote();
            seen.extend(g.vote_options.iter().map(|o| o.1));
        }
        for mode in ONLINE_MODES {
            assert!(seen.contains(&mode), "mode {mode} never offered");
        }
        let mut maps = Vec::new();
        for _ in 0..60 {
            g.start_vote();
            let o = g.vote_options;
            assert!(o[0].0 != o[1].0 && o[1].0 != o[2].0 && o[0].0 != o[2].0);
            maps.extend(o.iter().map(|o| o.0));
        }
        assert!(maps.contains(&MAP_TIMBERLINE));
        assert_eq!(
            parse_rotation("timberline:koth", &[]),
            [(MAP_TIMBERLINE, MODE_KOTH)]
        );
        assert_eq!(
            parse_rotation("foundry:ctf, skyreach:koth, sector05:kc", &[]),
            [
                (MAP_FOUNDRY, MODE_CTF),
                (MAP_SKYREACH, MODE_KOTH),
                (MAP_SECTOR05, MODE_KC)
            ]
        );
    }

    #[test]
    fn chat_is_relayed_cleaned_and_rate_limited() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        hello(&mut g, 2, "b");
        g.outbox.clear();
        g.handle(
            addr(1),
            ClientMsg::Chat {
                text: " gg\n".into(),
            },
        );
        let chats: Vec<_> = g
            .outbox
            .iter()
            .filter(|(_, m)| matches!(m, ServerMsg::Chat { .. }))
            .collect();
        assert_eq!(chats.len(), 2, "everyone, the sender included");
        assert_eq!(
            chats[0].1,
            ServerMsg::Chat {
                from: a as u8,
                text: "gg".into()
            }
        );
        // Blank messages are dropped; a flood stops at the burst size.
        g.outbox.clear();
        g.handle(addr(1), ClientMsg::Chat { text: "   ".into() });
        assert!(g.outbox.is_empty());
        for _ in 0..20 {
            g.handle(
                addr(1),
                ClientMsg::Chat {
                    text: "spam".into(),
                },
            );
        }
        assert_eq!(g.outbox.len(), 2 * (CHAT_BURST as usize - 1));
        // The allowance comes back over time.
        g.outbox.clear();
        g.step(CHAT_REFILL + 0.01);
        g.outbox.clear();
        g.handle(
            addr(1),
            ClientMsg::Chat {
                text: "again".into(),
            },
        );
        assert_eq!(g.outbox.len(), 2);
        // Strangers cannot chat.
        g.outbox.clear();
        g.handle(addr(9), ClientMsg::Chat { text: "hi".into() });
        assert!(g.outbox.is_empty());
    }
    #[test]
    fn join_welcome_full_and_resend() {
        let mut g = game(MODE_FFA);
        for i in 0..ARENA_PLAYERS {
            hello(&mut g, 1000 + i as u16, "p");
        }
        g.outbox.clear();
        g.handle(
            addr(2000),
            ClientMsg::Hello {
                name: "late".into(),
                token: 2000,
            },
        );
        assert!(matches!(&g.outbox[0].1, ServerMsg::Reject { .. }));
        g.outbox.clear();
        g.handle(
            addr(1000),
            ClientMsg::Hello {
                name: "p".into(),
                token: 1000,
            },
        );
        assert_eq!(g.outbox[0].1, ServerMsg::Welcome { id: 0 });
        assert_eq!(g.count(), ARENA_PLAYERS);
    }

    #[test]
    fn validated_hits_kill_and_score() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        place(&mut g, a, [0., 1., 0.]);
        place(&mut g, b, [0., 1., -10.]);
        // Sniper headshot: 90 * 2.5 kills outright.
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: b as u8,
                weapon: 2,
                zone: ZONE_HEAD,
                tick: g.tick,
            },
        );
        let pb = g.players[b].as_ref().unwrap();
        assert!(!pb.alive);
        assert_eq!((pb.deaths, g.players[a].as_ref().unwrap().kills), (1, 1));
        assert!(
            g.outbox
                .iter()
                .any(|(_, m)| matches!(m, ServerMsg::Kill { headshot: true, .. }))
        );
        // Respawn only after the delay, with a new life.
        let life = g.players[b].as_ref().unwrap().life;
        g.handle(addr(2), ClientMsg::Respawn);
        assert!(!g.players[b].as_ref().unwrap().alive);
        for _ in 0..100 {
            g.step(1. / 30.);
        }
        g.handle(addr(2), ClientMsg::Respawn);
        let pb = g.players[b].as_ref().unwrap();
        assert!(pb.alive && pb.life == life + 1 && pb.health == 100.);
    }

    #[test]
    fn invalid_hits_are_ignored() {
        let mut g = game(MODE_TDM);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let c = hello(&mut g, 3, "c");
        assert_ne!(
            g.players[a].as_ref().unwrap().team,
            g.players[b].as_ref().unwrap().team
        );
        place(&mut g, a, [0., 1., 0.]);
        place(&mut g, b, [0., 1., -150.]);
        place(&mut g, c, [0., 1., -5.]);
        // Out of shotgun range.
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: b as u8,
                weapon: 3,
                zone: 1,
                tick: g.tick,
            },
        );
        assert_eq!(g.players[b].as_ref().unwrap().health, 100.);
        // Teammate (a and c share team 0).
        assert_eq!(
            g.players[a].as_ref().unwrap().team,
            g.players[c].as_ref().unwrap().team
        );
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: c as u8,
                weapon: 0,
                zone: 1,
                tick: g.tick,
            },
        );
        assert_eq!(g.players[c].as_ref().unwrap().health, 100.);
        // Fire-rate cap: a burst far beyond the bucket only partly lands.
        place(&mut g, b, [0., 1., -5.]);
        for _ in 0..50 {
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: b as u8,
                    weapon: 4,
                    zone: 2,
                    tick: g.tick,
                },
            );
        }
        let health = g.players[b].as_ref().unwrap().health;
        assert!(health < 100. && health > 0., "health {health}");
        // Strangers and self-hits do nothing.
        g.handle(
            addr(9),
            ClientMsg::Hit {
                victim: a as u8,
                weapon: 0,
                zone: 0,
                tick: g.tick,
            },
        );
        g.handle(
            addr(1),
            ClientMsg::Hit {
                victim: a as u8,
                weapon: 0,
                zone: 0,
                tick: g.tick,
            },
        );
        assert_eq!(g.players[a].as_ref().unwrap().health, 100.);
    }

    #[test]
    fn tdm_limit_ends_match_and_next_one_rotates() {
        let mut g = Game::new(Config {
            rotation: parse_rotation("sector05:tdm, skyreach:ffa, moon:ffa", &[]),
            results_seconds: 1.,
            vote: false,
            ..Default::default()
        });
        assert_eq!(g.cfg.rotation.len(), 2);
        let a = hello(&mut g, 1, "a");
        hello(&mut g, 2, "b");
        g.team_score[g.players[a].as_ref().unwrap().team as usize] = score_limit(MODE_TDM);
        g.step(0.1);
        assert_eq!(g.phase, PHASE_RESULTS);
        let id = g.match_id;
        for _ in 0..40 {
            g.step(0.05);
        }
        assert_eq!(g.phase, PHASE_PLAYING);
        assert_eq!(g.match_id, id + 1);
        assert_eq!(g.current(), (MAP_SKYREACH, MODE_FFA));
        assert_eq!(g.team_score, [0, 0]);
    }

    #[test]
    fn players_vote_on_the_next_match() {
        let mut g = Game::new(Config {
            results_seconds: 1.,
            ..Default::default()
        });
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        let _c = hello(&mut g, 3, "c");
        // No voting during a match.
        g.handle(addr(1), ClientMsg::Vote { option: 1 });
        assert_eq!(g.players[a].as_ref().unwrap().vote, NONE);
        g.players[a].as_mut().unwrap().kills = score_limit(MODE_FFA);
        g.step(0.1);
        assert_eq!(g.phase, PHASE_RESULTS);
        for _ in 0..12 {
            g.step(0.1);
        }
        assert_eq!(g.phase, PHASE_VOTE);
        let o = g.vote_options;
        assert!(o[0].0 != o[1].0 && o[1].0 != o[2].0 && o[0].0 != o[2].0);
        assert!(o[0].1 != o[1].1 && o[1].1 != o[2].1 && o[0].1 != o[2].1);
        assert!(g.snapshot().vote_options == o);
        g.handle(addr(1), ClientMsg::Vote { option: 2 });
        g.handle(addr(2), ClientMsg::Vote { option: 0 });
        g.handle(addr(2), ClientMsg::Vote { option: 2 });
        g.handle(addr(2), ClientMsg::Vote { option: 7 });
        assert_eq!(g.players[b].as_ref().unwrap().vote, 2);
        assert!(g.remaining > 0., "c has not voted yet");
        run(&mut g, &[1, 2, 3], VOTE_SECONDS + 0.1);
        assert_eq!(g.vote_winner, 2);
        assert!(g.status_json().contains("\"phase\":\"vote\""));
        // Too late to change the result.
        g.handle(addr(1), ClientMsg::Vote { option: 0 });
        assert_eq!(g.vote_winner, 2);
        let id = g.match_id;
        run(&mut g, &[1, 2, 3], VOTE_REVEAL + 0.1);
        assert_eq!(g.phase, PHASE_PLAYING);
        assert_eq!(g.match_id, id + 1);
        assert_eq!(g.current(), o[2]);
        assert_eq!(g.snapshot().vote_winner, NONE);
        assert!(g.players.iter().flatten().all(|p| p.kills == 0 && p.alive));
    }

    #[test]
    fn a_players_own_map_goes_to_the_vote_and_is_played() {
        let plan = plan::Plan {
            name: "TESTVILLE".into(),
            theme: 1,
            pieces: vec![plan::Piece {
                kind: 2,
                x: 24,
                z: 20,
                ..Default::default()
            }],
        };
        let mut g = game(MODE_FFA);
        hello(&mut g, 1, "a");
        hello(&mut g, 2, "b");
        let offer = |plan: &plan::Plan| ClientMsg::OfferPlan {
            plan: plan.to_bytes(),
        };
        // One that nobody could play: only its maker hears about it.
        let mut bad = plan.clone();
        bad.pieces[0].x = 44;
        bad.pieces[0].z = 0;
        g.outbox.clear();
        g.handle(addr(1), offer(&bad));
        assert_eq!(g.outbox.len(), 1);
        g.start_vote();
        assert!(g.vote_options.iter().all(|o| o.0 < plan::FIRST));
        g.handle(addr(1), offer(&plan));
        g.start_vote();
        let map = g.vote_options[2].0;
        assert_eq!(map_name(map), "TESTVILLE");
        g.outbox.clear();
        g.handle(addr(2), ClientMsg::WantPlan { map });
        assert!(g.outbox.iter().any(|(_, m)| *m
            == ServerMsg::Plan {
                map,
                plan: plan.to_bytes()
            }));
        g.handle(addr(1), ClientMsg::Vote { option: 2 });
        g.handle(addr(2), ClientMsg::Vote { option: 2 });
        run(&mut g, &[1, 2], VOTE_REVEAL + 0.3);
        assert_eq!((g.phase, g.current().0), (PHASE_PLAYING, map));
        // It is offered once.
        g.start_vote();
        assert!(g.vote_options.iter().all(|o| o.0 < plan::FIRST));
        // The server's own maps have names in the rotation.
        assert_eq!(
            parse_rotation("custom1:tdm,custom2", &[map]),
            [(map, MODE_TDM)]
        );
    }

    #[test]
    fn a_full_vote_closes_early() {
        let mut g = game(MODE_FFA);
        hello(&mut g, 1, "a");
        hello(&mut g, 2, "b");
        g.start_vote();
        g.handle(addr(1), ClientMsg::Vote { option: 1 });
        g.handle(addr(2), ClientMsg::Vote { option: 1 });
        g.step(0.05);
        assert_eq!(g.vote_winner, 1);
    }

    #[test]
    fn supply_boxes_heal_once_and_come_back() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let medkit = supply_spot(MAP_SECTOR05, 0);
        place(&mut g, a, [medkit[0] + 0.5, 1., medkit[1]]);
        g.players[a].as_mut().unwrap().health = 20.;
        // Too far from the ammo box: refused.
        g.outbox.clear();
        g.handle(addr(1), ClientMsg::Pickup { index: 2 });
        assert!(g.outbox.is_empty());
        g.handle(addr(1), ClientMsg::Pickup { index: 0 });
        assert_eq!(g.players[a].as_ref().unwrap().health, 20. + SUPPLY_HEAL);
        assert_eq!(
            g.outbox[0].1,
            ServerMsg::Pickup {
                player: a as u8,
                index: 0
            }
        );
        assert_eq!(g.snapshot().supplies, 0b111110);
        // Gone until it respawns.
        g.handle(addr(1), ClientMsg::Pickup { index: 0 });
        assert_eq!(g.players[a].as_ref().unwrap().health, 20. + SUPPLY_HEAL);
        run(&mut g, &[1], SUPPLY_RESPAWN + 0.5);
        assert_eq!(g.snapshot().supplies, 0b111111);
        g.handle(addr(1), ClientMsg::Pickup { index: 0 });
        assert_eq!(g.players[a].as_ref().unwrap().health, 100.);
    }

    #[test]
    fn silent_players_time_out_and_falls_count() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        g.handle(addr(1), ClientMsg::Fall);
        assert_eq!(g.players[a].as_ref().unwrap().deaths, 1);
        for _ in 0..((TIMEOUT + 1.) * 30.) as usize {
            g.step(1. / 30.);
        }
        // Silent: their place is held (a bot plays it)...
        assert!(g.players[a].as_ref().unwrap().held_since.is_some());
        // ...until the rejoin window passes.
        for _ in 0..((REJOIN_WINDOW + 1.) * 30.) as usize {
            g.step(1. / 30.);
        }
        assert_eq!(g.count(), 0);
        assert!(g.status_json().contains("\"players\":0"));
    }

    #[test]
    fn a_dropped_player_rejoins_with_score_and_team() {
        let mut g = Game::new(Config {
            rotation: vec![(MAP_SECTOR05, MODE_TDM)],
            bots: 4,
            ..Default::default()
        });
        let a = hello(&mut g, 1, "ace");
        hello(&mut g, 2, "bo");
        g.step(0.01);
        {
            let p = g.players[a].as_mut().unwrap();
            p.kills = 7;
            p.deaths = 2;
        }
        let team = team_of(&g, a);
        // Ace's connection dies; Bo keeps playing.
        for _ in 0..((TIMEOUT + 1.) * 10.) as usize {
            g.handle(addr(2), ClientMsg::Respawn);
            g.step(0.1);
        }
        let p = g.players[a].as_ref().unwrap();
        assert!(p.held_since.is_some() && p.bot.is_some() && p.addr.is_none());
        assert_eq!(
            (g.humans(), g.count()),
            (2, 4),
            "the place is held, not filled"
        );
        // Snapshots stop going to the lost address.
        g.outbox.clear();
        g.send_snapshots();
        assert!(g.outbox.iter().all(|(to, _)| *to != addr(1)));
        // Ace comes back from a new address with the same token.
        g.handle(
            addr(77),
            ClientMsg::Hello {
                name: "ace".into(),
                token: 1,
            },
        );
        assert_eq!(
            g.outbox.last().unwrap(),
            &(addr(77), ServerMsg::Welcome { id: a as u8 })
        );
        let p = g.players[a].as_ref().unwrap();
        assert!(p.held_since.is_none() && p.bot.is_none());
        assert_eq!((p.kills, p.deaths, p.team), (7, 2, team));
        assert_eq!(g.id_of(addr(77)), Some(a));
        // Someone else's token does not take it.
        g.handle(
            addr(78),
            ClientMsg::Hello {
                name: "ace".into(),
                token: 999,
            },
        );
        assert_ne!(g.id_of(addr(78)), Some(a));
    }

    #[test]
    fn pings_are_answered_shared_and_bots_marked() {
        let mut g = Game::new(Config {
            bots: 3,
            ..Default::default()
        });
        let a = hello(&mut g, 1, "a");
        g.step(0.01);
        g.outbox.clear();
        g.handle(
            addr(1),
            ClientMsg::Ping {
                stamp: 4242,
                ping: 37,
            },
        );
        assert_eq!(g.outbox, [(addr(1), ServerMsg::Pong { stamp: 4242 })]);
        let snap = g.snapshot();
        let me = snap.players.iter().find(|p| p.id == a as u8).unwrap();
        assert_eq!((me.ping, me.kind), (37, KIND_PERSON));
        assert_eq!(
            snap.players.iter().filter(|p| p.kind == KIND_BOT).count(),
            2
        );
        // A dropped player's held place shows as away.
        for _ in 0..((TIMEOUT + 1.) * 10.) as usize {
            g.step(0.1);
        }
        let snap = g.snapshot();
        let me = snap.players.iter().find(|p| p.id == a as u8).unwrap();
        assert_eq!(me.kind, KIND_AWAY);
    }

    #[test]
    fn leaving_on_purpose_frees_the_place_at_once() {
        let mut g = game(MODE_FFA);
        hello(&mut g, 1, "a");
        hello(&mut g, 2, "b");
        g.handle(addr(1), ClientMsg::Bye);
        assert_eq!(g.count(), 1);
        // A new hello with the old token is simply a new player.
        g.handle(
            addr(1),
            ClientMsg::Hello {
                name: "a".into(),
                token: 1,
            },
        );
        let p = g.players[g.id_of(addr(1)).unwrap()].as_ref().unwrap();
        assert_eq!(p.kills, 0);
    }

    #[test]
    fn stale_states_after_respawn_are_ignored() {
        let mut g = game(MODE_FFA);
        let a = hello(&mut g, 1, "a");
        let life = g.players[a].as_ref().unwrap().life;
        let spawn = g.players[a].as_ref().unwrap().pos;
        let state = |life| ClientMsg::State {
            life,
            pos: [5., 1., 5.],
            vel: [0.; 3],
            yaw: 0.,
            pitch: 0.,
            weapon: 0,
            suit: 0x21,
            hook: None,
            pose: 0,
        };
        g.handle(addr(1), state(life.wrapping_sub(1)));
        assert_eq!(g.players[a].as_ref().unwrap().pos, spawn);
        g.handle(addr(1), state(life));
        assert_eq!(g.players[a].as_ref().unwrap().pos, [5., 1., 5.]);
    }

    #[test]
    fn gun_game_only_accepts_the_ladder_weapon() {
        let mut g = game(MODE_GUN);
        let a = hello(&mut g, 1, "a");
        let b = hello(&mut g, 2, "b");
        place(&mut g, a, [0., 1., 0.]);
        place(&mut g, b, [0., 1., -10.]);
        let hit = |g: &mut Game, weapon| {
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: b as u8,
                    weapon,
                    zone: ZONE_HEAD,
                    tick: g.tick,
                },
            )
        };
        // No kills yet: the sniper is not allowed, the assault rifle is.
        hit(&mut g, 2);
        assert_eq!(g.players[b].as_ref().unwrap().health, 100.);
        hit(&mut g, 0);
        assert!(g.players[b].as_ref().unwrap().health < 100.);
        // Everyone is an enemy, as in Free For All, whatever the teams.
        let c = hello(&mut g, 3, "c");
        assert!(g.enemies(a, c));
        assert_eq!(
            parse_rotation("foundry:gun, skyreach:gungame", &[]),
            vec![(MAP_FOUNDRY, MODE_GUN), (MAP_SKYREACH, MODE_GUN)]
        );
        assert_eq!(
            (map_name(MAP_FOUNDRY), mode_name(MODE_GUN)),
            ("foundry", "gun")
        );
    }
}
