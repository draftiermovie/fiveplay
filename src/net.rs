//! Client side of online play against a dedicated `fiveplay-server`.
//!
//! The six bot entities double as the avatars of remote players: while
//! connected, `ai::bots` stands down and this module drives each avatar from
//! server snapshots (bot index `k` shows the player in `Net::slots[k]`). That
//! keeps hit detection, nameplates, the spectator camera and the standings
//! working unchanged. The local player moves freely; the server owns health,
//! deaths, kills, the clock and respawns, and validates every reported hit.
//!
//! The socket itself lives on the background Tokio runtime (see
//! `background`): a connection task looks up the address, then moves
//! datagrams between the socket and two small bounded channels. The game
//! thread only ever does non-blocking channel reads and writes.
// The browser version has no UDP: the connection task is a stub there.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
use crate::{
    combat::{Bot, Effect},
    game::*,
    objective::Objective,
    player::Player,
    save::Career,
    score::{self, BLUE, COMBATANTS, PLAYER, RED, Roster, Scoreboard},
    spectate::Spectate,
    ui::{Action, Actions, UiState},
    weapons::Arsenal,
    world::{ArenaCamera, LoadedMap},
};
use avian3d::prelude::*;
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};
use fiveplay_net::{self as proto, ClientMsg, ServerMsg, Snapshot};
use fiveplay_server::game::{Config, Game};
use std::net::{SocketAddr, UdpSocket};
use tokio::sync::mpsc::{self, error::TrySendError};

/// Remote avatars: one per bot entity.
const SLOTS: usize = COMBATANTS - 1;
/// Feet sit this far below the capsule centre the protocol sends.
const CENTRE_TO_FEET: f32 = crate::player::FEET_OFFSET;
/// Channel sizes between the game and the connection task. The game drains
/// both every frame (about 30 messages a second each way), so these only
/// fill during a long stall; then new messages are dropped, as UDP would,
/// instead of piling up in memory.
const OUT_QUEUE: usize = 64;
const IN_QUEUE: usize = 32;
/// Seconds between round-trip measurements.
const PING_EVERY: f32 = 2.;
/// Chat lines kept on screen, and for how long.
const CHAT_LINES: usize = 6;
const CHAT_TIME: f32 = 12.;
/// Largest datagram read (snapshots are a few hundred bytes).
const RECV_BYTES: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Link {
    #[default]
    Offline,
    /// Waiting for the server's welcome.
    Connecting,
    /// Welcomed; waiting for the match's map to load (also between matches
    /// when the next map differs).
    Joining,
    Online,
}

/// Remote players are shown this far in the past, between two snapshots
/// (two snapshot intervals at 20 Hz), so they move smoothly; a lost packet
/// is bridged rather than seen as a stop.
const INTERP_DELAY: f32 = 0.1;
/// How much snapshot history is kept.
const HISTORY: f32 = 1.;

/// One remote player in one snapshot.
#[derive(Clone, Copy)]
struct Pose {
    id: u8,
    life: u16,
    feet: Vec3,
    yaw: f32,
    pitch: f32,
}
/// Recent snapshots in server time, for interpolation.
#[derive(Default)]
struct Timeline {
    /// (server seconds, every player's pose), oldest first.
    frames: std::collections::VecDeque<(f32, Vec<Pose>)>,
    /// Server time minus the local clock, from the fastest recent packet.
    offset: Option<f32>,
}
impl Timeline {
    fn push(&mut self, snap: &Snapshot, clock: f32) {
        let time = snap.tick as f32 / proto::TICK_RATE;
        if self.frames.back().is_some_and(|(t, _)| time <= *t) {
            return; // late or repeated
        }
        // A packet that arrived quickly moves the estimate forward at once;
        // slower ones only nudge it (clock drift), so jitter does not shake
        // the picture.
        let sample = time - clock;
        self.offset = Some(match self.offset {
            Some(o) if sample <= o => o + (sample - o) * 0.02,
            _ => sample,
        });
        let poses = snap
            .players
            .iter()
            .map(|p| Pose {
                id: p.id,
                life: p.life,
                feet: Vec3::from(p.pos) - Vec3::Y * CENTRE_TO_FEET,
                yaw: p.yaw,
                pitch: p.pitch,
            })
            // Zombies have ids of their own.
            .chain(snap.horde.iter().flat_map(|h| &h.zombies).map(|z| Pose {
                id: z.id,
                life: 0,
                feet: Vec3::from(z.feet),
                yaw: z.yaw,
                pitch: 0.,
            }))
            .collect();
        self.frames.push_back((time, poses));
        while self.frames.front().is_some_and(|(t, _)| time - t > HISTORY) {
            self.frames.pop_front();
        }
    }
    /// The server time being shown.
    fn view_time(&self, clock: f32) -> Option<f32> {
        Some(clock + self.offset? - INTERP_DELAY)
    }
    /// Player `id` at server time `time`: between the snapshots around it
    /// (or the nearest one), jumping instead of sliding across a respawn.
    fn sample(&self, id: u8, time: f32) -> Option<(Vec3, f32, f32)> {
        let find =
            |frame: &(f32, Vec<Pose>)| frame.1.iter().find(|p| p.id == id).map(|p| (frame.0, *p));
        let before = self
            .frames
            .iter()
            .rev()
            .filter(|f| f.0 <= time)
            .find_map(find);
        let after = self.frames.iter().filter(|f| f.0 > time).find_map(find);
        let pose = |p: Pose| (p.feet, p.yaw, p.pitch);
        match (before, after) {
            (Some((ta, a)), Some((tb, b))) if a.life == b.life => {
                let k = ((time - ta) / (tb - ta)).clamp(0., 1.);
                let turn = (b.yaw - a.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                Some((
                    a.feet.lerp(b.feet, k),
                    a.yaw + turn * k,
                    a.pitch.lerp(b.pitch, k),
                ))
            }
            (_, Some((_, b))) if before.is_none() => Some(pose(b)),
            (Some((_, a)), None) => Some(pose(a)),
            (_, Some((_, b))) => Some(pose(b)),
            (None, None) => None,
        }
    }
}

/// A rejoin in progress: until when to keep trying, and the match the player
/// was in (to carry on its stats).
#[derive(Clone, Copy)]
struct Rejoin {
    until: f32,
    match_id: Option<u16>,
    seen: (u16, u16),
    results_counted: bool,
}
impl Rejoin {
    fn status(&self, clock: f32) -> String {
        format!(
            "CONNECTION LOST  /  REJOINING ({:.0}s)",
            (self.until - clock).max(0.).ceil()
        )
    }
}
/// A random, non-zero token for this copy of the game.
fn new_token() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(crate::platform::unix_nanos());
    h.write_u32(crate::platform::process_id());
    h.finish().max(1)
}

/// Where a remote avatar should be, from the latest snapshot.
#[derive(Clone, Copy)]
struct Target {
    feet: Vec3,
    velocity: Vec3,
    yaw: f32,
    pitch: f32,
}

#[derive(Resource, Default)]
pub struct Net {
    /// Player-made maps: the server's id and the one here (see `plan`).
    plans: Vec<(u8, u8)>,
    plan_wait: f32,
    /// `host` or `host:port`, edited on the main menu and saved.
    pub address: String,
    pub name: String,
    /// Servers joined before, newest first (saved; for the browser).
    pub recent: Vec<String>,
    pub link: Link,
    /// One line for the main menu (connection progress or the last error).
    pub status: String,
    pub failed: bool,
    /// The server address is being typed.
    pub editing: bool,
    /// The player name shown to others online is being typed.
    pub editing_name: bool,
    /// The chat line is open (in a match) and `chat_draft` is being typed.
    pub chat_open: bool,
    pub chat_draft: String,
    /// Recent chat lines, newest last: (text, seconds left on screen).
    pub chat_log: Vec<(String, f32)>,
    /// Grenade throws and blasts from the server, for `grenades` to draw.
    pub grenade_events: Vec<crate::grenades::Event>,
    /// Connect as soon as the main menu is reached (`--connect`).
    pub auto_connect: bool,
    conn: Option<Conn>,
    /// The match runs in this game: battle royale against bots.
    local: Option<Box<Home>>,
    my_id: u8,
    clock: f32,
    since_hello: f32,
    started: f32,
    last_recv: f32,
    send_timer: f32,
    /// Life counter last applied; `None` teleports on the next snapshot.
    life: Option<u16>,
    match_id: Option<u16>,
    latest: Option<Snapshot>,
    /// Bot index -> server id of the remote player it shows.
    pub slots: [Option<u8>; SLOTS],
    targets: [Option<Target>; SLOTS],
    timeline: Timeline,
    was_alive: [bool; SLOTS],
    outbox: Vec<ClientMsg>,
    /// A match has been joined on this connection.
    in_match: bool,
    /// This match's vote screen has been opened.
    vote_shown: bool,
    launch_pending: bool,
    results_counted: bool,
    seen: (u16, u16),
    /// Round trip to the server (ms), measured every `PING_EVERY` seconds.
    ping_ms: Option<u16>,
    ping_timer: f32,
    /// Random per copy of the game, sent when joining, so the server can
    /// give this player their place back after a dropout.
    pub token: u64,
    /// Rejoining after the connection dropped mid-match.
    rejoin: Option<Rejoin>,
}

impl Net {
    /// The map behind a server's id; `Map::Custom(0)` for a player-made one
    /// whose plan has not arrived.
    fn map(&self, id: u8) -> Map {
        let known = self.plans.iter().find(|p| p.0 == id);
        known.map_or(map_of(id), |p| Map::Custom(p.1))
    }
    pub fn new(address: String, name: String) -> Self {
        Self {
            address,
            name: proto::clean_name(&name),
            token: new_token(),
            ..default()
        }
    }
    /// The connection dropped mid-match: reconnect at once and keep trying
    /// for up to `REJOIN_WINDOW` seconds (the server holds the place that
    /// long), remembering the match so its stats are not counted twice.
    fn start_rejoin(&mut self) {
        let rejoin = self.rejoin.unwrap_or(Rejoin {
            until: self.clock + proto::REJOIN_WINDOW - 1.,
            match_id: self.match_id,
            seen: self.seen,
            results_counted: self.results_counted,
        });
        // No goodbye: that would tell the server to give the place away.
        if let Some(conn) = self.conn.as_mut() {
            conn.bye = None;
        }
        self.connect();
        self.rejoin = Some(rejoin);
        self.status = rejoin.status(self.clock);
    }
    /// Starts a battle royale against bots, run right here: the same match
    /// a server runs, reached through the same messages.
    pub fn host(&mut self, sky: Option<u8>) {
        self.disconnect("");
        self.finish_name();
        let (out, from_me) = mpsc::channel(OUT_QUEUE);
        let (to_me, events) = mpsc::channel(IN_QUEUE);
        self.conn = Some(Conn {
            out,
            events,
            bye: None,
        });
        let mut game = Game::new(Config {
            rotation: vec![(proto::MAP_HAVEN, proto::MODE_ROYALE)],
            bots: proto::MAX_PLAYERS,
            vote: false,
            // Until the player leaves or plays again.
            results_seconds: 1e9,
            sky,
            watch: fiveplay_server::guard::Watch::Off,
            ..Config::default()
        });
        // Other loot and circles every time.
        game.shuffle(u64::from(self.clock.to_bits()));
        self.local = Some(Box::new(Home {
            game,
            from_me,
            to_me,
            step: 0.,
            send: 0.,
        }));
        self.link = Link::Connecting;
        self.started = self.clock;
        self.last_recv = self.clock;
        self.since_hello = 99.;
    }
    /// Connected (or connecting) to a server, or playing a match run by the
    /// server's rules in this game (see `host`).
    pub fn active(&self) -> bool {
        self.link != Link::Offline
    }
    /// On a real server, with others.
    pub fn online(&self) -> bool {
        self.active() && self.local.is_none()
    }
    /// In a match on a real server.
    pub fn playing(&self) -> bool {
        self.link == Link::Online && self.local.is_none()
    }
    /// Battle royale: the match in the latest snapshot.
    pub fn royale(&self) -> Option<&proto::royale::RoyaleState> {
        self.latest.as_ref()?.royale.as_ref()
    }
    /// How many are alive in the latest snapshot.
    pub fn alive(&self) -> usize {
        let players = self.latest.iter().flat_map(|s| &s.players);
        players.filter(|p| p.alive).count()
    }
    /// Puts a server at the top of the recent list (at most eight).
    pub fn remember(&mut self, address: String) {
        let key = Self::endpoint(&address).to_lowercase();
        if key.is_empty() {
            return;
        }
        self.recent
            .retain(|a| Self::endpoint(a).to_lowercase() != key);
        self.recent.insert(0, address);
        self.recent.truncate(8);
    }
    /// The server tick remote players are being shown at (sent with hits so
    /// the server can check them against that moment).
    pub fn view_tick(&self) -> u32 {
        self.timeline.view_time(self.clock).map_or_else(
            || self.latest.as_ref().map_or(0, |s| s.tick),
            |t| (t.max(0.) * proto::TICK_RATE).round() as u32,
        )
    }
    /// The zombies in the latest snapshot.
    pub fn horde(&self) -> Option<&proto::horde::HordeState> {
        self.latest.as_ref()?.horde.as_ref()
    }
    /// Where zombie `id` is shown: (feet, yaw).
    pub fn zombie_pose(&self, id: u8) -> Option<(Vec3, f32)> {
        let time = self.timeline.view_time(self.clock)?;
        let (feet, yaw, _) = self.timeline.sample(id, time)?;
        Some((feet, yaw))
    }
    /// Queues a message for the server (hits, tracers, respawn requests).
    pub fn queue(&mut self, msg: ClientMsg) {
        if self.active() {
            self.outbox.push(msg);
        }
    }
    /// Server id of the remote player shown by bot `index`.
    pub fn server_id(&self, index: usize) -> Option<u8> {
        self.slots.get(index).copied().flatten()
    }
    /// Combatant id (see `score`) of server player `id`.
    fn local_id(&self, id: u8) -> Option<usize> {
        if id == self.my_id {
            return Some(PLAYER);
        }
        self.slots
            .iter()
            .position(|s| *s == Some(id))
            .map(|k| k + 1)
    }
    /// The address with the default port added when none is given.
    pub fn endpoint(address: &str) -> String {
        let a = address.trim();
        let has_port = a.rsplit_once(':').is_some_and(|(host, port)| {
            !host.is_empty() && !host.ends_with(':') && port.parse::<u16>().is_ok()
        }) || (a.starts_with('[') && a.contains("]:"));
        if has_port || a.is_empty() {
            a.to_string()
        } else if a.contains(':') && !a.starts_with('[') {
            format!("[{a}]:{}", proto::DEFAULT_PORT)
        } else {
            format!("{a}:{}", proto::DEFAULT_PORT)
        }
    }
    /// A server address as copied from anywhere: the first line, without a
    /// `udp://`-style scheme, a trailing path or surrounding spaces, and only
    /// the characters an address can contain.
    pub fn clean_pasted_address(text: &str) -> String {
        let line = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let line = line.split_once("://").map_or(line, |(_, rest)| rest);
        let line = line.split('/').next().unwrap_or("");
        line.chars()
            .filter(|c| c.is_ascii_alphanumeric() || ".:-_[]".contains(*c))
            .take(96)
            .collect()
    }
    pub fn connect(&mut self) {
        self.disconnect("");
        self.editing = false;
        self.finish_name();
        let endpoint = Self::endpoint(&self.address);
        if endpoint.is_empty() {
            self.fail("ENTER A SERVER ADDRESS FIRST");
            return;
        }
        let Some(runtime) = crate::background::handle() else {
            self.fail(if cfg!(target_arch = "wasm32") {
                "ONLINE PLAY NEEDS THE DOWNLOADED GAME: THE BROWSER VERSION IS OFFLINE ONLY"
            } else {
                "COULD NOT START NETWORK I/O. RETRY OR RESTART THE GAME."
            });
            return;
        };
        // The address lookup can take seconds; it happens in the task.
        let (out, out_rx) = mpsc::channel(OUT_QUEUE);
        let (events_tx, events) = mpsc::channel(IN_QUEUE);
        runtime.spawn(connection(endpoint.clone(), out_rx, events_tx));
        info!("Connecting to {endpoint}");
        self.conn = Some(Conn {
            out,
            events,
            bye: None,
        });
        self.link = Link::Connecting;
        self.started = self.clock;
        self.last_recv = self.clock;
        self.since_hello = 99.;
        self.status = format!("CONNECTING TO {}", endpoint.to_uppercase());
    }
    /// Leaves the server (if connected) and shows `status` on the menu.
    pub fn disconnect(&mut self, status: &str) {
        // Dropping the connection says goodbye to the server.
        if self.conn.take().is_some() {
            info!("Left the server: {status}");
        }
        let (address, name, recent, token, clock) = (
            std::mem::take(&mut self.address),
            std::mem::take(&mut self.name),
            std::mem::take(&mut self.recent),
            self.token,
            self.clock,
        );
        *self = Self {
            address,
            name,
            recent,
            token,
            clock,
            status: status.into(),
            ..default()
        };
        score::set_roster(None);
    }
    fn fail(&mut self, reason: &str) {
        self.disconnect(reason);
        self.failed = !self.address.trim().is_empty();
    }
    /// Starts or stops typing one of the two main-menu text fields; only
    /// one is edited at a time.
    pub fn toggle_editing(&mut self, name: bool) {
        if name {
            let start = !self.editing_name;
            self.editing = false;
            if start {
                self.editing_name = true;
            } else {
                self.finish_name();
            }
        } else {
            self.finish_name();
            self.editing = !self.editing;
        }
    }
    /// Adds a received chat line.
    fn add_chat(&mut self, line: String) {
        self.chat_log.push((line, CHAT_TIME));
        if self.chat_log.len() > CHAT_LINES {
            self.chat_log.remove(0);
        }
    }
    /// Applies one typed key to the open chat line; Enter sends it.
    fn chat_key(&mut self, key: &Key) {
        match key {
            Key::Character(text) => {
                for c in text.chars() {
                    if (c.is_ascii_graphic() || c == ' ') && self.chat_draft.len() < proto::CHAT_LEN
                    {
                        self.chat_draft.push(c);
                    }
                }
            }
            Key::Space => self.chat_key(&Key::Character(" ".into())),
            Key::Backspace => {
                self.chat_draft.pop();
            }
            Key::Enter => {
                if let Some(text) = proto::clean_chat(&self.chat_draft) {
                    self.queue(ClientMsg::Chat { text });
                }
                self.chat_open = false;
                self.chat_draft.clear();
            }
            Key::Escape => {
                self.chat_open = false;
                self.chat_draft.clear();
            }
            _ => {}
        }
    }
    /// Ends name entry, keeping the name in the form the server accepts.
    fn finish_name(&mut self) {
        self.editing_name = false;
        self.name = proto::clean_name(&self.name);
    }
    /// Applies one typed key to the field being edited. Returns whether
    /// anything changed.
    fn type_key(&mut self, key: &Key) -> bool {
        let name = self.editing_name;
        match key {
            Key::Character(text) => {
                let mut changed = false;
                for c in text.chars() {
                    let ok = if name {
                        (c.is_ascii_alphanumeric() || " -_".contains(c))
                            && self.name.len() < proto::NAME_LEN
                    } else {
                        (c.is_ascii_alphanumeric() || ".:-_[]".contains(c))
                            && self.address.len() < 96
                    };
                    if ok {
                        let field = if name {
                            &mut self.name
                        } else {
                            &mut self.address
                        };
                        field.push(if name { c.to_ascii_uppercase() } else { c });
                        changed = true;
                    }
                }
                changed
            }
            Key::Space if name => self.type_key(&Key::Character(" ".into())),
            Key::Backspace => {
                if name {
                    self.name.pop();
                } else {
                    self.address.pop();
                }
                true
            }
            Key::Enter | Key::Escape => {
                self.editing = false;
                self.finish_name();
                true
            }
            _ => false,
        }
    }
    fn send_now(&self, msg: &ClientMsg) {
        if let Some(c) = &self.conn {
            // Full only if the I/O thread is stuck: drop, as UDP would.
            let _ = c.out.try_send(msg.clone());
        }
    }
    /// Everything the server sent since last frame, or why the connection
    /// failed (the address could not be found or no socket could be opened).
    fn receive(&mut self) -> Result<Vec<ServerMsg>, String> {
        let mut out = Vec::new();
        let Some(conn) = &mut self.conn else {
            return Ok(out);
        };
        while let Ok(event) = conn.events.try_recv() {
            match event {
                Event::Ready { server, bye } => {
                    info!("Socket open to {server}");
                    conn.bye = Some((bye, server));
                }
                Event::Failed(reason) => return Err(reason),
                // The server speaks another protocol version (its own reply,
                // which this game cannot read, says so in its header).
                Event::Version(theirs) => return Err(proto::version_advice(theirs, true)),
                Event::Message(msg) => out.push(msg),
            }
        }
        if !out.is_empty() {
            self.last_recv = self.clock;
        }
        Ok(out)
    }
    /// Keeps each remote player in the same avatar for as long as they stay.
    fn assign_slots(&mut self, snap: &Snapshot) {
        for slot in &mut self.slots {
            if slot.is_some_and(|id| !snap.players.iter().any(|p| p.id == id)) {
                *slot = None;
            }
        }
        for p in snap.players.iter().filter(|p| p.id != self.my_id) {
            if self.slots.contains(&Some(p.id)) {
                continue;
            }
            if let Some(free) = self.slots.iter().position(|s| s.is_none()) {
                self.slots[free] = Some(p.id);
                self.was_alive[free] = false;
            }
        }
    }
    /// Names and teams for the standings, nameplates and friend-or-foe
    /// checks. Your own team always shows as Blue.
    fn roster(&self, snap: &Snapshot) -> Roster {
        let my_team = snap
            .players
            .iter()
            .find(|p| p.id == self.my_id)
            .map(|p| p.team);
        let mut roster = Roster {
            names: std::array::from_fn(|_| "-".to_string()),
            teams: std::array::from_fn(|i| if i == PLAYER { BLUE } else { RED }),
            tags: std::array::from_fn(|_| String::new()),
        };
        roster.names[PLAYER] = format!("{} (YOU)", self.name);
        for p in &snap.players {
            let Some(id) = self.local_id(p.id) else {
                continue;
            };
            if id != PLAYER {
                roster.names[id] = p.name.clone();
            }
            roster.teams[id] = if Some(p.team) == my_team { BLUE } else { RED };
            // Our own ping is measured here and fresher than the server's copy.
            let ping = if self.local.is_some() {
                0
            } else if id == PLAYER {
                self.ping_ms.unwrap_or(p.ping)
            } else {
                p.ping
            };
            roster.tags[id] = match p.kind {
                proto::KIND_BOT => "BOT".into(),
                proto::KIND_AWAY => "AWAY".into(),
                _ if ping == 0 => "-".into(),
                _ => format!("{ping} MS"),
            };
        }
        roster
    }
}

/// A match run in this game, at the other end of a `Conn`.
struct Home {
    game: Game,
    from_me: mpsc::Receiver<ClientMsg>,
    to_me: mpsc::Sender<Event>,
    step: f32,
    send: f32,
}
impl Home {
    /// Goes on `dt` seconds, as the server's main loop does.
    fn run(&mut self, dt: f32) {
        // Any address will do: there is only one player.
        const ADDRESS: ([u8; 4], u16) = ([127, 0, 0, 1], 1);
        while let Ok(msg) = self.from_me.try_recv() {
            self.game.handle(ADDRESS.into(), msg);
        }
        let tick = 1. / proto::TICK_RATE;
        self.step = (self.step + dt).min(0.2);
        while self.step >= tick {
            self.step -= tick;
            self.game.step(tick);
        }
        self.send += dt;
        if self.send >= 0.05 {
            self.send = (self.send - 0.05).min(0.05);
            self.game.send_snapshots();
        }
        for (_, msg) in self.game.outbox.drain(..) {
            let _ = self.to_me.try_send(Event::Message(msg));
        }
        self.game.log.clear();
    }
}

/// The game's end of a connection task. Dropping it (leaving, or closing
/// the game) closes the channels, which ends the task, and says goodbye
/// right away so the server does not wait for a timeout. The goodbye is sent
/// from this thread because the game may be exiting.
struct Conn {
    out: mpsc::Sender<ClientMsg>,
    events: mpsc::Receiver<Event>,
    /// A copy of the task's socket, once it is open.
    bye: Option<(UdpSocket, SocketAddr)>,
}
impl Drop for Conn {
    fn drop(&mut self) {
        if let Some((socket, server)) = &self.bye {
            let _ = socket.send_to(&ClientMsg::Bye.encode(), server);
        }
    }
}

/// What the connection task reports to the game.
enum Event {
    Ready { server: SocketAddr, bye: UdpSocket },
    Failed(String),
    Message(ServerMsg),
    Version(u8),
}

/// The browser has no UDP sockets.
#[cfg(target_arch = "wasm32")]
async fn connection(_: String, _: mpsc::Receiver<ClientMsg>, _: mpsc::Sender<Event>) {}

/// Looks up `endpoint`, opens a socket and relays datagrams until the game
/// drops its end. Runs on the background runtime.
#[cfg(not(target_arch = "wasm32"))]
async fn connection(
    endpoint: String,
    mut out: mpsc::Receiver<ClientMsg>,
    events: mpsc::Sender<Event>,
) {
    let found = tokio::net::lookup_host(endpoint.as_str())
        .await
        .ok()
        .and_then(|addrs| {
            let all: Vec<SocketAddr> = addrs.collect();
            all.iter().find(|a| a.is_ipv4()).or(all.first()).copied()
        });
    let Some(server) = found else {
        let reason = format!(
            "CANNOT FIND {}. CHECK THE HOSTNAME AND PORT.",
            endpoint.to_uppercase()
        );
        let _ = events.send(Event::Failed(reason)).await;
        return;
    };
    let bind: SocketAddr = if server.is_ipv4() {
        ([0, 0, 0, 0], 0).into()
    } else {
        (std::net::Ipv6Addr::UNSPECIFIED, 0).into()
    };
    let opened = UdpSocket::bind(bind).and_then(|s| {
        s.set_nonblocking(true)?;
        let bye = s.try_clone()?;
        Ok((tokio::net::UdpSocket::from_std(s)?, bye))
    });
    let (socket, bye) = match opened {
        Ok(pair) => pair,
        Err(err) => {
            let reason = format!("NETWORK ERROR: {err}").to_uppercase();
            let _ = events.send(Event::Failed(reason)).await;
            return;
        }
    };
    if events.send(Event::Ready { server, bye }).await.is_err() {
        return;
    }
    let mut buf = vec![0u8; RECV_BYTES];
    loop {
        tokio::select! {
            msg = out.recv() => match msg {
                Some(msg) => {
                    let _ = socket.send_to(&msg.encode(), server).await;
                }
                // The game closed the connection (and said goodbye).
                None => return,
            },
            received = socket.recv_from(&mut buf) => match received {
                Ok((n, from)) if from == server => {
                    if let Some(theirs) =
                        proto::wire_version(&buf[..n]).filter(|&v| v != proto::VERSION)
                    {
                        let _ = events.try_send(Event::Version(theirs));
                    } else if let Some(msg) = ServerMsg::decode(&buf[..n]) {
                        match events.try_send(Event::Message(msg)) {
                            Err(TrySendError::Closed(_)) => return,
                            // A stalled game frame: drop instead of piling up.
                            Err(TrySendError::Full(_)) | Ok(()) => {}
                        }
                    }
                }
                Ok(_) => {}
                // "Port unreachable" (no server there yet): keep trying until
                // the game gives up on the connection attempt.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(20)).await,
            },
        }
    }
}

/// Text entry: the server address and player name on the main menu, and
/// the chat line in an online match (T or Enter opens it, Enter sends,
/// Escape cancels). Runs before `game::input` and the player systems, and
/// consumes the keys it uses; while the chat line is open no key or mouse
/// button reaches the game.
pub fn edit_address(
    mut net: ResMut<Net>,
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut state: ResMut<UiState>,
    session: Res<Session>,
    settings: Res<Settings>,
    clipboard: Option<ResMut<bevy::clipboard::Clipboard>>,
    mut modifier: Local<bool>,
) {
    // Ctrl+V (Cmd+V on macOS) or a Paste key: the clipboard's text, typed
    // into whichever field is being edited. The modifier is tracked from the
    // raw key events because the chat line clears the game's key state.
    let mut events = Vec::new();
    let mut paste_key = false;
    for e in typed.read() {
        let down = e.state == ButtonState::Pressed;
        if matches!(
            e.key_code,
            KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight
        ) {
            *modifier = down;
            continue;
        }
        if !down {
            continue;
        }
        if e.logical_key == Key::Paste || (*modifier && e.key_code == KeyCode::KeyV) {
            paste_key = true;
        } else if !(*modifier && matches!(e.logical_key, Key::Character(_))) {
            // Typed text, without the letter of other Ctrl/Cmd shortcuts.
            events.push(e.logical_key.clone());
        }
    }
    let mut pasted = None;
    if paste_key
        && let Some(mut clipboard) = clipboard
        && let Some(Ok(text)) = clipboard.fetch_text().poll_result()
    {
        pasted = Some(text);
    }
    let can_chat = net.link == Link::Online
        && net.online()
        && matches!(session.screen, Screen::Playing | Screen::Dead);
    if !can_chat && net.chat_open {
        net.chat_open = false;
        net.chat_draft.clear();
    }
    if net.chat_open {
        if let Some(text) = &pasted {
            let line = text.lines().next().unwrap_or_default();
            net.chat_key(&Key::Character(line.into()));
        }
        for key in &events {
            net.chat_key(key);
        }
        keys.reset_all();
        mouse.reset_all();
        return;
    }
    // T opens the chat unless a control is bound to it; Enter always does.
    let t_free = !crate::controls::Bind::ALL
        .iter()
        .any(|&b| settings.bindings.get(b) == KeyCode::KeyT);
    if can_chat
        && (keys.just_pressed(KeyCode::Enter) || (t_free && keys.just_pressed(KeyCode::KeyT)))
    {
        net.chat_open = true;
        net.chat_draft.clear();
        // The key that opened the chat is not part of the message.
        keys.reset_all();
        mouse.reset_all();
        return;
    }
    // Pasting on the main menu outside the name field replaces the server
    // address.
    let mut changed = false;
    if let Some(text) = &pasted
        && session.screen == Screen::Menu
        && !net.editing_name
    {
        if !net.editing {
            net.toggle_editing(false);
        }
        net.address = Net::clean_pasted_address(text);
        changed = true;
        pasted = None;
        events.clear();
    }
    if !net.editing && !net.editing_name {
        if changed {
            state.0 = Screen::Loading;
        }
        return;
    }
    if session.screen != Screen::Menu {
        net.editing = false;
        net.finish_name();
        return;
    }
    if let Some(text) = &pasted {
        changed |= net.type_key(&Key::Character(text.trim().into()));
    }
    for key in &events {
        changed |= net.type_key(key);
    }
    for key in [
        KeyCode::Escape,
        KeyCode::Enter,
        KeyCode::Backspace,
        KeyCode::Space,
    ] {
        keys.clear_just_pressed(key);
    }
    if changed {
        state.0 = Screen::Loading;
    }
}

/// Everything `update` touches besides the network state, grouped because a
/// system takes at most 16 parameters.
type World3d<'w, 's> = (
    Query<
        'w,
        's,
        (
            &'static mut Bot,
            &'static mut Transform,
            &'static mut Visibility,
        ),
        Without<Player>,
    >,
    Single<
        'w,
        's,
        (&'static mut Player, &'static mut Transform),
        (Without<Bot>, Without<ArenaCamera>),
    >,
    SpatialQuery<'w, 's>,
);
type Match<'w> = (
    ResMut<'w, Scoreboard>,
    ResMut<'w, Career>,
    ResMut<'w, Spectate>,
    ResMut<'w, Arsenal>,
    ResMut<'w, Actions>,
    ResMut<'w, crate::streaks::Streaks>,
);

pub(crate) fn map_of(id: u8) -> Map {
    match id {
        proto::MAP_SKYREACH => Map::Skyreach,
        proto::MAP_FOUNDRY => Map::Foundry,
        proto::MAP_TIMBERLINE => Map::Timberline,
        proto::MAP_GLACIER => Map::Glacier,
        proto::MAP_DOWNTOWN => Map::Downtown,
        proto::MAP_METRO => Map::Metro,
        proto::MAP_HAVEN => Map::Haven,
        // A player-made map, not known here (yet).
        _ if id >= proto::plan::FIRST => Map::Custom(0),
        _ => Map::Sector05,
    }
}
pub(crate) fn mode_of(id: u8) -> Mode {
    match id {
        proto::MODE_TDM => Mode::TeamDeathmatch,
        proto::MODE_GUN => Mode::GunGame,
        proto::MODE_CTF => Mode::CaptureTheFlag,
        proto::MODE_KOTH => Mode::KingOfTheHill,
        proto::MODE_KC => Mode::KillConfirmed,
        proto::MODE_HORDE => Mode::Zombies,
        proto::MODE_ROYALE => Mode::Royale,
        _ => Mode::FreeForAll,
    }
}
/// This client's server team in the latest snapshot.
fn my_team(net: &Net) -> Option<u8> {
    let snap = net.latest.as_ref()?;
    snap.players
        .iter()
        .find(|p| p.id == net.my_id)
        .map(|p| p.team)
}
/// Shows the server's flags, hill and tags in the objective resource, in
/// this client's colours (its own team is Blue).
fn mirror_objective(net: &Net, snap: &Snapshot, my_team: u8, obj: &mut Objective) {
    use crate::objective::{Flag, FlagState, Tag};
    let colour = |team: u8| if team == my_team { BLUE } else { RED };
    crate::objective::set_blue_west(my_team == 0);
    for t in 0..2u8 {
        let f = snap.flags[t as usize];
        let state = match f.state {
            proto::FLAG_CARRIED => net
                .local_id(f.carrier)
                .map_or(FlagState::Dropped, FlagState::Carried),
            proto::FLAG_DROPPED => FlagState::Dropped,
            _ => FlagState::Home,
        };
        obj.flags[colour(t)] = Flag {
            state,
            pos: Vec3::from(f.pos),
            return_time: f.return_in,
        };
    }
    obj.hill_owner = match snap.hill {
        proto::HILL_TEAM0 => Some(colour(0)),
        proto::HILL_TEAM1 => Some(colour(1)),
        _ => None,
    };
    obj.contested = snap.hill == proto::HILL_CONTESTED;
    obj.tags = snap
        .tags
        .iter()
        .map(|&(pos, team)| Tag {
            pos: Vec3::from(pos),
            team: colour(team),
            time: proto::rules::TAG_TIME,
        })
        .collect();
}
/// The kill-feed line (and, for this player, the notice) for an objective
/// event, in this client's colours.
fn objective_text(net: &Net, event: u8, team: u8, player: u8) -> (String, Option<&'static str>) {
    let mine = my_team(net) == Some(team);
    let flag = if mine { "BLUE" } else { "RED" };
    let who = net.local_id(player).map_or("?".into(), score::name);
    let me = player == net.my_id;
    match event {
        proto::EV_FLAG_TAKEN => (
            format!("{who} TOOK THE {flag} FLAG"),
            me.then_some("YOU HAVE THE FLAG  /  RETURN TO BASE"),
        ),
        proto::EV_FLAG_DROPPED => (format!("{who} DROPPED THE {flag} FLAG"), None),
        proto::EV_FLAG_RETURNED => (format!("{who} RETURNED THE {flag} FLAG"), None),
        proto::EV_FLAG_RESET => (format!("THE {flag} FLAG RETURNED"), None),
        proto::EV_FLAG_CAPTURED => (
            format!("{who} CAPTURED THE {flag} FLAG"),
            Some(if mine {
                "THE ENEMY CAPTURED YOUR FLAG"
            } else {
                "FLAG CAPTURED"
            }),
        ),
        proto::EV_TAG_CONFIRMED => (
            format!("{who} CONFIRMED A KILL"),
            me.then_some("KILL CONFIRMED  +1"),
        ),
        _ => (format!("{who} DENIED A KILL"), me.then_some("KILL DENIED")),
    }
}
type Extras<'w> = (
    ResMut<'w, Objective>,
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, crate::supply::Supplies>,
    ResMut<'w, crate::vote::Vote>,
    ResMut<'w, UiState>,
    Res<'w, crate::colours::TeamMaterials>,
    Res<'w, crate::models::Models>,
);

/// Receives server traffic, applies it, and sends this frame's state.
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    mut net: ResMut<Net>,
    mut session: ResMut<Session>,
    settings: Res<Settings>,
    loaded: Res<LoadedMap>,
    (mut bots, mut player, spatial): World3d,
    (mut board, mut career, mut spectate, mut arsenal, mut actions, mut streaks): Match,
    (mut objective, mut meshes, mut supplies, mut vote, mut state, teams, models): Extras,
) {
    let dt = time.delta_secs();
    if let Some(local) = &mut net.local {
        // Pausing stops a match that runs here.
        if match_paused(&session) && session.screen != Screen::Dead {
            return;
        }
        local.run(dt);
    }
    net.clock += dt;
    if net.auto_connect && session.screen == Screen::Menu {
        net.auto_connect = false;
        net.connect();
    }
    if !net.active() {
        return;
    }
    // Leaving to the main menu ends the online session.
    if net.in_match && session.screen == Screen::Menu {
        let online = net.online();
        net.disconnect(if online { "LEFT THE SERVER" } else { "" });
        return;
    }
    let messages = match net.receive() {
        Ok(messages) => messages,
        Err(reason) => {
            net.fail(&reason);
            session.screen = Screen::Menu;
            return;
        }
    };
    for msg in messages {
        match msg {
            ServerMsg::Welcome { id } => {
                if net.link == Link::Connecting {
                    info!("Joined as player {id}");
                    net.my_id = id;
                    // Another server's player-made maps have the same ids.
                    net.plans.clear();
                    net.link = Link::Joining;
                    net.status = "JOINING MATCH".into();
                    if net.online() {
                        let joined = net.address.trim().to_string();
                        net.remember(joined);
                    }
                }
            }
            ServerMsg::Reject { reason } => {
                net.fail(&format!("SERVER REJECTED THE CONNECTION: {reason}"));
                if session.screen != Screen::Menu {
                    session.screen = Screen::Menu;
                }
                return;
            }
            ServerMsg::Snapshot(snap) => {
                if net.link != Link::Connecting
                    && net
                        .latest
                        .as_ref()
                        .is_none_or(|l| snap.tick.wrapping_sub(l.tick) < u32::MAX / 2)
                {
                    let clock = net.clock;
                    net.timeline.push(&snap, clock);
                    net.latest = Some(snap);
                }
            }
            ServerMsg::Shot {
                shooter,
                from,
                to,
                silent,
            } => {
                let Some(id) = net.local_id(shooter).filter(|&id| id != PLAYER) else {
                    continue;
                };
                let (from, to) = (Vec3::from(from), Vec3::from(to));
                crate::replay::note(crate::replay::Event::Shot {
                    id: id as u8,
                    from,
                    to,
                });
                let mut weapon = 0;
                for (mut bot, _, _) in &mut bots {
                    if bot.id() == id {
                        bot.kick = 0.15;
                        bot.silent = silent;
                        weapon = bot.weapon;
                    }
                }
                if weapon == crate::weapons::CROSSBOW {
                    let dir = (to - from).normalize_or(Vec3::NEG_Z);
                    crate::bolts::spawn(&mut commands, &models, from, dir, false);
                    crate::audio::play_at(&mut commands, &settings, from, (0.6, 20., 0.), |b| {
                        b.shots[crate::weapons::CROSSBOW].clone()
                    });
                    continue;
                }
                let me = player.1.translation;
                if to.distance(me) < 1.2 && player.0.shielded(me, from) {
                    crate::audio::play(&mut commands, &settings, 0.8, |b| b.shield.clone());
                }
                let length = from.distance(to);
                if length > 0.1 {
                    let enemy = score::enemies(session.mode, PLAYER, id);
                    commands.spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.02, 0.02, length))),
                        MeshMaterial3d(
                            teams.team[if enemy { score::RED } else { score::BLUE }].clone(),
                        ),
                        Transform::from_translation((from + to) * 0.5).looking_at(to, Vec3::Y),
                        Effect(0.05),
                    ));
                }
                if silent {
                    // Only heard from close by.
                    crate::audio::play_at(&mut commands, &settings, from, (0.6, 14., 0.), |b| {
                        b.silenced.clone()
                    });
                } else {
                    crate::audio::play_at(&mut commands, &settings, from, (0.9, 45., 0.15), |b| {
                        b.enemy_attack.clone()
                    });
                }
            }
            ServerMsg::Kill {
                killer,
                victim,
                headshot,
                ..
            } if proto::horde::is_zombie(victim) => {
                // Only your own: there are far too many for the feed.
                if killer == net.my_id {
                    crate::feedback::kill_sound(&mut commands, &settings);
                    if headshot {
                        session.notice = "HEADSHOT".into();
                        session.notice_time = 1.2;
                    }
                }
            }
            ServerMsg::Kill { killer, victim, .. } if proto::horde::is_zombie(killer) => {
                let name = net.local_id(victim).map_or("?".into(), score::name);
                board.announce(format!("THE ZOMBIES GOT {name}"));
            }
            ServerMsg::Kill {
                killer,
                victim,
                headshot,
                weapon: killed_with,
            } => {
                let name = |id: u8| net.local_id(id).map_or("?".into(), score::name);
                // The killing weapon (gun index or the frag grenade).
                let weapon = (killed_with != proto::NONE).then_some(killed_with as usize);
                if killer == net.my_id && victim != net.my_id {
                    crate::feedback::kill_sound(&mut commands, &settings);
                    session.notice = format!(
                        "{}  /  {}",
                        if headshot { "HEADSHOT" } else { "ELIMINATED" },
                        name(victim)
                    );
                    session.notice_time = 2.5;
                }
                match (net.local_id(killer), net.local_id(victim)) {
                    (Some(k), Some(v)) if killer != proto::NONE => {
                        board.kill_line(k, v, weapon, headshot)
                    }
                    _ => board.announce(format!("{}  FELL", name(victim))),
                }
            }
            ServerMsg::Throw { kind, pos, vel, .. } => {
                net.grenade_events
                    .push(crate::grenades::Event::Throw { kind, pos, vel });
            }
            ServerMsg::Blast {
                player: who,
                kind,
                pos,
            } => {
                // A thrower who already left counts as an enemy.
                let owner = net.local_id(who);
                net.grenade_events
                    .push(crate::grenades::Event::Blast { owner, kind, pos });
            }
            ServerMsg::Streak {
                player: who,
                reward,
            } => {
                if let Some(id) = net.local_id(who) {
                    streaks.earned.push((id, reward));
                }
            }
            ServerMsg::Pickup { player: who, index } => {
                let index = index as usize;
                if session.mode == Mode::Royale {
                    if who == net.my_id
                        && let Some(seed) = net.royale().map(|r| r.seed)
                    {
                        let kind = proto::royale::loot(seed, index);
                        let (p, _) = &mut *player;
                        crate::royale::collect(kind, p, &mut arsenal, &mut session);
                        crate::audio::play(&mut commands, &settings, 0.7, |b| b.land.clone());
                    }
                } else if index < proto::SUPPLY_COUNT {
                    supplies.timers[index] = proto::SUPPLY_RESPAWN;
                    if who == net.my_id {
                        let (p, _) = &mut *player;
                        crate::supply::collect(index, true, p, &mut arsenal, &mut session);
                        crate::audio::play(&mut commands, &settings, 0.7, |b| b.land.clone());
                    }
                }
            }
            ServerMsg::Plan { map, plan } => {
                if let Some(plan) = proto::plan::Plan::from_bytes(&plan) {
                    net.plans.retain(|p| p.0 != map);
                    net.plans.push((map, proto::plan::install(&plan)));
                }
            }
            // Browser replies go to the browser's own socket.
            ServerMsg::Info(_) => {}
            ServerMsg::Correct { life, pos } => {
                if net.life == Some(life) {
                    let (p, tr) = &mut *player;
                    p.halt();
                    tr.translation = pos.into();
                }
            }
            ServerMsg::Pong { stamp } => {
                let now = (net.clock * 1000.) as u32;
                let rtt = now.saturating_sub(stamp).min(999) as u16;
                net.ping_ms = Some(rtt);
            }
            ServerMsg::Objective {
                event,
                team,
                player,
            } => {
                let (line, notice) = objective_text(&net, event, team, player);
                board.announce(line);
                if let Some(notice) = notice {
                    session.notice = notice.into();
                    session.notice_time = 3.;
                }
            }
            ServerMsg::Chat { from, text } => {
                let who = if from == proto::NONE {
                    "SERVER".into()
                } else if from == net.my_id {
                    net.name.clone()
                } else {
                    net.local_id(from).map_or("?".into(), score::name)
                };
                net.add_chat(format!("{who}: {text}"));
            }
        }
    }
    for line in &mut net.chat_log {
        line.1 -= dt;
    }
    net.chat_log.retain(|l| l.1 > 0.);

    // Give up on silent servers.
    let silent = net.clock - net.last_recv;
    if net.link == Link::Connecting && net.clock - net.started > proto::TIMEOUT {
        // Rejoining: keep trying until the server stops holding the place.
        if net.rejoin.is_some_and(|r| net.clock < r.until) {
            net.start_rejoin();
            return;
        }
        let endpoint = Net::endpoint(&net.address).to_uppercase();
        if net.rejoin.is_some() {
            net.fail(&format!(
                "COULD NOT REJOIN {endpoint}. RETRY TO JOIN AGAIN."
            ));
        } else {
            net.fail(&format!(
                "NO RESPONSE FROM {endpoint}. CHECK THE ADDRESS, THAT THE SERVER IS RUNNING AND THAT ITS UDP PORT IS OPEN."
            ));
        }
        return;
    }
    if net.link != Link::Connecting && silent > proto::TIMEOUT {
        if session.screen != Screen::Menu {
            session.screen = Screen::Menu;
        }
        if net.in_match {
            // Mid-match: the server holds this player's place for a while.
            info!("Connection lost; rejoining");
            net.start_rejoin();
        } else {
            net.fail("CONNECTION LOST. RETRY TO REJOIN THE SERVER.");
        }
        return;
    }
    if let Some(rejoin) = net.rejoin.filter(|_| net.link == Link::Connecting) {
        net.status = rejoin.status(net.clock);
    }

    if net.link == Link::Connecting {
        net.since_hello += dt;
        if net.since_hello > 0.5 {
            net.since_hello = 0.;
            let hello = ClientMsg::Hello {
                name: net.name.clone(),
                token: net.token,
            };
            net.send_now(&hello);
        }
        return;
    }

    if let Some(snap) = net.latest.clone() {
        // Player-made maps: ask the server for the ones not known yet.
        net.plan_wait -= dt;
        if net.plan_wait <= 0. {
            net.plan_wait = 0.4;
            let voting = snap.phase == proto::PHASE_VOTE;
            let options = snap.vote_options.iter().filter(|_| voting).map(|o| o.0);
            for map in options.chain([snap.map]) {
                if net.map(map) == Map::Custom(0) {
                    net.send_now(&ClientMsg::WantPlan { map });
                }
            }
        }
        if net.map(snap.map) == Map::Custom(0) {
            return;
        }
        // A new match (or the first one): switch to its map and mode, then
        // start it through the normal launch path once the map is built.
        if net.match_id != Some(snap.match_id) {
            net.match_id = Some(snap.match_id);
            net.link = Link::Joining;
            net.results_counted = false;
            net.seen = (0, 0);
            // Back in the match that was interrupted: its stats so far are
            // already in the career, and its results may have been counted.
            if let Some(rejoin) = net.rejoin.take()
                && rejoin.match_id == Some(snap.match_id)
            {
                net.seen = rejoin.seen;
                net.results_counted = rejoin.results_counted;
            }
            net.slots = [None; SLOTS];
            net.vote_shown = false;
            vote.end_online();
            session.mode = mode_of(snap.mode);
            session.map = net.map(snap.map);
            session.sky = snap.sky;
        }
        if net.link == Link::Joining && loaded.0 == Some(session.map) {
            actions.0.push(Action::Launch);
            net.link = Link::Online;
            net.in_match = true;
            net.launch_pending = true;
            net.life = None;
            net.status = String::new();
        } else if net.launch_pending {
            // `ui::interact` ran the launch earlier this frame.
            net.launch_pending = false;
        }
        if net.link == Link::Online && !net.launch_pending {
            apply(
                &mut net,
                &snap,
                &mut session,
                (&mut board, &mut career, &mut spectate, &mut arsenal),
                &mut bots,
                &mut player,
                &spatial,
            );
            supplies.set_available(snap.supplies);
            if let Some(team) = my_team(&net) {
                mirror_objective(&net, &snap, team, &mut objective);
            }
            if snap.phase == proto::PHASE_VOTE {
                let options = snap
                    .vote_options
                    .map(|(map, mode)| (net.map(map), mode_of(mode)));
                let mut votes = [None; COMBATANTS];
                for p in &snap.players {
                    if let Some(id) = net.local_id(p.id) {
                        votes[id] = (p.vote < 3).then_some(p.vote as usize);
                    }
                }
                let winner = (snap.vote_winner < 3).then_some(snap.vote_winner as usize);
                let mut changed =
                    vote.sync_online(options, votes, winner, snap.remaining, snap.players.len());
                if !net.vote_shown {
                    net.vote_shown = true;
                    session.screen = Screen::Vote;
                    changed = true;
                }
                if changed && session.screen == Screen::Vote {
                    state.0 = Screen::Loading;
                }
            }
        }
    }

    // Avatars follow the snapshots, shown slightly in the past and
    // interpolated between them.
    let view = net.timeline.view_time(net.clock);
    let ease = 1. - (-16. * dt).exp();
    for (mut bot, mut tr, _) in &mut bots {
        let Some(target) = net.targets.get(bot.index).copied().flatten() else {
            continue;
        };
        if bot.health <= 0. {
            // It lies where it fell.
            bot.fallen -= dt;
            continue;
        }
        let pose = view
            .zip(net.server_id(bot.index))
            .and_then(|(time, id)| net.timeline.sample(id, time));
        let (feet, yaw, pitch) = match pose {
            Some(pose) => pose,
            None => (
                tr.translation.lerp(target.feet, ease),
                target.yaw,
                target.pitch,
            ),
        };
        tr.translation = feet;
        bot.yaw = yaw;
        bot.aim_pitch = pitch;
        bot.velocity = target.velocity;
        bot.kick = (bot.kick - dt).max(0.);
        tr.rotation = Quat::from_rotation_y(yaw);
    }

    // Send this frame's state and anything queued.
    let outbox = std::mem::take(&mut net.outbox);
    net.send_timer -= dt;
    // Before a hit or a throw the server has to know where this one looks.
    let aimed = |m: &ClientMsg| matches!(m, ClientMsg::Hit { .. } | ClientMsg::Throw { .. });
    if net.send_timer <= 0. || outbox.iter().any(aimed) {
        net.send_timer = 1. / proto::TICK_RATE;
        let (p, tr) = &*player;
        let state = ClientMsg::State {
            life: net.life.unwrap_or(0),
            pos: tr.translation.to_array(),
            vel: p.velocity.to_array(),
            yaw: p.yaw,
            pitch: p.pitch,
            weapon: arsenal.selected as u8,
            suit: arsenal.suit.to_byte(),
            hook: p.hook.map(|h| h.at.to_array()),
            pose: p.pose(arsenal.reload > 0.),
        };
        net.send_now(&state);
    }
    for msg in &outbox {
        net.send_now(msg);
    }
    net.ping_timer -= dt;
    if net.ping_timer <= 0. {
        net.ping_timer = PING_EVERY;
        let ping = ClientMsg::Ping {
            stamp: (net.clock * 1000.) as u32,
            ping: net.ping_ms.unwrap_or(0),
        };
        net.send_now(&ping);
    }
}

/// Applies a snapshot to the local match.
fn apply(
    net: &mut Net,
    snap: &Snapshot,
    session: &mut Session,
    (board, career, spectate, arsenal): (&mut Scoreboard, &mut Career, &mut Spectate, &mut Arsenal),
    bots: &mut Query<(&mut Bot, &mut Transform, &mut Visibility), Without<Player>>,
    player: &mut Single<(&mut Player, &mut Transform), (Without<Bot>, Without<ArenaCamera>)>,
    spatial: &SpatialQuery,
) {
    net.assign_slots(snap);
    score::set_roster(Some(net.roster(snap)));
    let Some(me) = snap.players.iter().find(|p| p.id == net.my_id) else {
        return;
    };

    // Standings, team scores and the clock come from the server.
    board.kills = [0; COMBATANTS];
    board.deaths = [0; COMBATANTS];
    board.places = [0; COMBATANTS];
    for p in &snap.players {
        if let Some(id) = net.local_id(p.id) {
            if let Some(r) = &snap.royale {
                board.places[id] = r.places[p.id as usize];
            }
            board.kills[id] = p.kills as u32;
            board.deaths[id] = p.deaths as u32;
        }
    }
    session.kills = me.kills as u32;
    session.deaths = me.deaths as u32;
    // The career counts fights against soldiers, not zombies.
    if session.mode != Mode::Zombies {
        career.kills += me.kills.saturating_sub(net.seen.0) as u32;
        career.deaths += me.deaths.saturating_sub(net.seen.1) as u32;
    }
    net.seen = (me.kills, me.deaths);
    let (mine, theirs) = if me.team == 0 { (0, 1) } else { (1, 0) };
    if let Some(horde) = &snap.horde {
        session.blue = crate::horde::survived(horde) as u32;
        session.red = 0;
    } else if session.mode.teams() {
        session.blue = snap.team_score[mine] as u32;
        session.red = snap.team_score[theirs] as u32;
    } else {
        session.blue = 0;
        session.red = 0;
    }
    session.remaining = snap.remaining;

    // Remote avatars.
    for (mut bot, mut tr, mut visibility) in bots.iter_mut() {
        let k = bot.index;
        let state = net
            .server_id(k)
            .and_then(|id| snap.players.iter().find(|p| p.id == id));
        let Some(p) = state else {
            bot.health = 0.;
            net.targets[k] = None;
            net.was_alive[k] = false;
            *visibility = Visibility::Hidden;
            continue;
        };
        bot.team = score::team(bot.id());
        bot.suit = p.suit;
        bot.weapon = (p.weapon as usize).min(crate::weapons::WEAPONS.len() - 1);
        bot.hook = p.hook.map(Vec3::from);
        bot.pose = p.pose;
        bot.health = if p.alive { p.health.max(1) as f32 } else { 0. };
        let feet = Vec3::from(p.pos) - Vec3::Y * CENTRE_TO_FEET;
        if p.alive && !net.was_alive[k] {
            // Fresh spawn: appear there instead of sliding across the map.
            tr.translation = feet;
        }
        if net.was_alive[k] && !p.alive {
            bot.fallen = crate::combat::FALLEN_TIME;
        }
        net.was_alive[k] = p.alive;
        net.targets[k] = Some(Target {
            feet,
            velocity: Vec3::new(p.vel[0], 0., p.vel[2]),
            yaw: p.yaw,
            pitch: p.pitch,
        });
        let want = if p.alive || bot.fallen > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }

    // The local player: respawns, damage and death.
    let (p, tr) = &mut **player;
    if let Some(r) = &snap.royale {
        p.plates = r.plates[me.id as usize] as f32;
    }
    if me.alive && net.life != Some(me.life) {
        net.life = Some(me.life);
        let pos = Vec3::from(me.pos);
        // Stand on whatever floor is under the spawn point: looked for from
        // head height, as a map may have a roof.
        let above = pos.y + 1.2;
        let ground = spatial
            .cast_ray(
                Vec3::new(pos.x, above, pos.z),
                Dir3::NEG_Y,
                60.,
                true,
                &SpatialQueryFilter::default(),
            )
            .map_or(pos.y, |hit| above - hit.distance + CENTRE_TO_FEET + 0.05);
        tr.translation = Vec3::new(pos.x, ground, pos.z);
        p.redeploy();
        p.yaw = me.yaw;
        p.pitch = 0.;
        arsenal.deploy();
        if snap.royale.is_some() {
            // Out of the sky, facing the middle, with next to nothing.
            tr.translation = pos;
            p.gliding = pos.y > ground + 3.;
            if p.gliding {
                p.yaw = pos.x.atan2(pos.z);
                p.pitch = -0.35;
            }
            p.grenades = [0; proto::grenade::KINDS];
            arsenal.strip();
        }
        *spectate = default();
        session.damage = 0.;
        match session.screen {
            Screen::Dead => session.screen = Screen::Playing,
            _ if session.paused_from == Screen::Dead => session.paused_from = Screen::Playing,
            _ => {}
        }
    } else if me.alive {
        let health = me.health as f32;
        if health < p.health - 0.5 {
            session.damage = 0.45;
            let zombies = snap.horde.iter().flat_map(|h| &h.zombies);
            let attacker = snap
                .players
                .iter()
                .map(|o| (o.id, o.pos))
                .chain(zombies.map(|z| (z.id, z.feet)))
                .find(|o| o.0 == me.attacker);
            if let Some((_, from)) = attacker {
                let from = Vec3::from(from) - tr.translation;
                session.damage_angle = from.x.atan2(from.z) - p.yaw;
            }
        }
        p.health = health;
    } else if p.health > 0. {
        p.health = 0.;
        p.gliding = false;
        let killer = (me.attacker != proto::NONE)
            .then(|| net.local_id(me.attacker))
            .flatten()
            .filter(|&k| k != PLAYER);
        board.killed_by = killer;
        match killer {
            Some(k) => spectate.begin(k),
            None => *spectate = default(),
        }
        match session.screen {
            Screen::Playing => session.screen = Screen::Dead,
            _ => session.paused_from = Screen::Dead,
        }
    }

    if me.alive
        && let Some(r) = &snap.royale
    {
        arsenal.own(r.guns[me.id as usize]);
    }

    // Match over: show the results once, then wait for the next match.
    if snap.phase == proto::PHASE_RESULTS && !net.results_counted {
        net.results_counted = true;
        career.matches += 1;
        if board.outcome(session) == score::Outcome::Win {
            career.wins += 1;
        }
        session.screen = Screen::Results;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Waits for the next event from a connection task.
    fn next_event(events: &mut mpsc::Receiver<Event>) -> Event {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok(event) = events.try_recv() {
                return event;
            }
            assert!(
                Instant::now() < deadline,
                "no event from the connection task"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn a_match_against_bots_runs_without_a_server() {
        let mut net = Net::new("example.com".into(), "ANNA".into());
        net.host(None);
        assert!(net.active() && !net.online());
        net.send_now(&ClientMsg::Hello {
            name: net.name.clone(),
            token: net.token,
        });
        net.local.as_mut().unwrap().run(0.1);
        let messages = net.receive().unwrap();
        assert!(matches!(messages[0], ServerMsg::Welcome { .. }));
        let snap = messages
            .iter()
            .find_map(|m| match m {
                ServerMsg::Snapshot(s) => Some(s),
                _ => None,
            })
            .expect("a snapshot");
        assert_eq!(snap.players.len(), proto::MAX_PLAYERS);
        assert_eq!(
            (snap.map, snap.mode),
            (proto::MAP_HAVEN, proto::MODE_ROYALE)
        );
        assert!(snap.royale.is_some());
        // Leaving ends it, and the server's address is still there.
        net.disconnect("");
        assert!(net.local.is_none() && net.address == "example.com");
        assert!(net.recent.is_empty());
    }
    #[test]
    fn connection_task_relays_both_ways_and_reports_bad_addresses() {
        let runtime = crate::background::handle().unwrap();
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let endpoint = server.local_addr().unwrap().to_string();
        let (out, out_rx) = mpsc::channel(OUT_QUEUE);
        let (events_tx, mut events) = mpsc::channel(IN_QUEUE);
        runtime.spawn(connection(endpoint, out_rx, events_tx));
        let Event::Ready { server: addr, bye } = next_event(&mut events) else {
            panic!("expected the socket to open");
        };
        assert_eq!(addr, server.local_addr().unwrap());
        // Game -> server.
        out.try_send(ClientMsg::Hello {
            name: "A".into(),
            token: 1,
        })
        .unwrap();
        let mut buf = [0u8; 512];
        let (n, client) = server.recv_from(&mut buf).unwrap();
        assert_eq!(
            ClientMsg::decode(&buf[..n]),
            Some(ClientMsg::Hello {
                name: "A".into(),
                token: 1
            })
        );
        // Server -> game.
        server
            .send_to(&ServerMsg::Welcome { id: 3 }.encode(), client)
            .unwrap();
        assert!(matches!(
            next_event(&mut events),
            Event::Message(ServerMsg::Welcome { id: 3 })
        ));
        // Dropping the game's end ends the task; the kept copy says goodbye.
        drop(out);
        bye.send_to(&ClientMsg::Bye.encode(), addr).unwrap();
        let (n, _) = server.recv_from(&mut buf).unwrap();
        assert_eq!(ClientMsg::decode(&buf[..n]), Some(ClientMsg::Bye));

        let (_out, out_rx) = mpsc::channel(OUT_QUEUE);
        let (events_tx, mut events) = mpsc::channel(IN_QUEUE);
        runtime.spawn(connection(
            "no-such-host.invalid:7777".into(),
            out_rx,
            events_tx,
        ));
        match next_event(&mut events) {
            Event::Failed(reason) => assert!(reason.starts_with("CANNOT FIND"), "{reason}"),
            _ => panic!("expected the lookup to fail"),
        }
    }
    #[test]
    fn an_older_server_is_reported_as_needing_an_update() {
        // A server from an older release answers in its own protocol
        // version, which this game cannot decode: the header still says
        // which version it is, and the player is told the server is out of
        // date instead of waiting for a timeout.
        let runtime = crate::background::handle().unwrap();
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let endpoint = server.local_addr().unwrap().to_string();
        let (out, out_rx) = mpsc::channel(OUT_QUEUE);
        let (events_tx, mut events) = mpsc::channel(IN_QUEUE);
        runtime.spawn(connection(endpoint, out_rx, events_tx));
        assert!(matches!(next_event(&mut events), Event::Ready { .. }));
        out.try_send(ClientMsg::Hello {
            name: "A".into(),
            token: 1,
        })
        .unwrap();
        let mut buf = [0u8; 512];
        let (_, client) = server.recv_from(&mut buf).unwrap();
        let old = proto::VERSION - 1;
        server
            .send_to(&[proto::MAGIC[0], proto::MAGIC[1], old, 6, 0], client)
            .unwrap();
        let Event::Version(theirs) = next_event(&mut events) else {
            panic!("expected the version to be reported");
        };
        assert_eq!(theirs, old);
        let text = proto::version_advice(theirs, true);
        assert!(text.contains("OLDER") && text.contains("OWNER"), "{text}");
        let newer = proto::version_advice(proto::VERSION + 1, true);
        assert!(newer.contains("UPDATE YOUR GAME"), "{newer}");
    }
    #[test]
    fn connection_failure_keeps_address_for_retry() {
        let mut net = Net::new("arena.example:7777".into(), "Rook".into());
        net.fail("NO RESPONSE");
        assert!(net.failed);
        assert!(!net.active());
        assert_eq!(net.address, "arena.example:7777");
        assert_eq!(net.status, "NO RESPONSE");
    }
    #[test]
    fn name_entry_is_cleaned_and_exclusive_with_the_address() {
        let mut net = Net::new("x".into(), "me".into());
        net.toggle_editing(false);
        net.toggle_editing(true);
        assert!(net.editing_name && !net.editing);
        for _ in 0..3 {
            net.type_key(&Key::Backspace);
        }
        for key in ["a", "c", "e", "!", "<"] {
            net.type_key(&Key::Character(key.into()));
        }
        net.type_key(&Key::Space);
        net.type_key(&Key::Character("7-x_".into()));
        assert_eq!(net.name, "ACE 7-X_");
        for _ in 0..20 {
            net.type_key(&Key::Character("z".into()));
        }
        assert_eq!(net.name.len(), proto::NAME_LEN);
        net.type_key(&Key::Enter);
        assert!(!net.editing_name);
        // Emptied and finished: the server's default name.
        net.toggle_editing(true);
        for _ in 0..20 {
            net.type_key(&Key::Backspace);
        }
        net.toggle_editing(true);
        assert_eq!(net.name, "PLAYER");
        // A trailing space is trimmed when entry ends.
        net.toggle_editing(true);
        net.type_key(&Key::Space);
        net.type_key(&Key::Escape);
        assert_eq!(net.name, "PLAYER");
    }
    #[test]
    fn chat_line_sends_cleaned_text_and_keeps_a_short_log() {
        let mut net = Net::new("x".into(), "me".into());
        net.link = Link::Online;
        net.chat_open = true;
        for key in ["g", "g", "\u{e9}"] {
            net.chat_key(&Key::Character(key.into()));
        }
        net.chat_key(&Key::Space);
        net.chat_key(&Key::Character("all".into()));
        net.chat_key(&Key::Backspace);
        assert_eq!(net.chat_draft, "gg al");
        net.chat_key(&Key::Enter);
        assert!(!net.chat_open && net.chat_draft.is_empty());
        assert_eq!(
            net.outbox,
            [ClientMsg::Chat {
                text: "gg al".into()
            }]
        );
        // Blank or cancelled lines send nothing.
        net.outbox.clear();
        net.chat_open = true;
        net.chat_key(&Key::Space);
        net.chat_key(&Key::Enter);
        net.chat_open = true;
        net.chat_key(&Key::Character("oops".into()));
        net.chat_key(&Key::Escape);
        assert!(net.outbox.is_empty() && !net.chat_open);
        for i in 0..10 {
            net.add_chat(format!("line {i}"));
        }
        assert_eq!(net.chat_log.len(), CHAT_LINES);
        assert_eq!(net.chat_log.last().unwrap().0, "line 9");
    }
    #[test]
    fn pasted_addresses_are_cleaned() {
        assert_eq!(
            Net::clean_pasted_address("  203.0.113.7:7777\n"),
            "203.0.113.7:7777"
        );
        assert_eq!(
            Net::clean_pasted_address("\nhttps://play.example.com/status\nmore"),
            "play.example.com"
        );
        assert_eq!(Net::clean_pasted_address("[::1]:7000"), "[::1]:7000");
        assert_eq!(Net::clean_pasted_address("my server!"), "myserver");
        // Pasted into the name field, only name characters stay.
        let mut net = Net::new("x".into(), "me".into());
        net.toggle_editing(true);
        net.type_key(&Key::Character(" ace\t9!".into()));
        net.type_key(&Key::Enter);
        assert_eq!(net.name, "ME ACE9");
    }
    #[test]
    fn a_dropped_connection_rejoins_and_keeps_the_match_stats() {
        let mut net = Net::new("127.0.0.1:9".into(), "ace".into());
        let token = net.token;
        assert_ne!(token, 0);
        assert_ne!(token, Net::new("x".into(), "y".into()).token);
        net.clock = 10.;
        net.match_id = Some(5);
        net.seen = (3, 1);
        net.results_counted = false;
        net.in_match = true;
        net.start_rejoin();
        assert_eq!(net.link, Link::Connecting);
        assert_eq!(net.token, token, "the same token, so the server knows us");
        assert!(!net.in_match && net.match_id.is_none());
        let rejoin = net.rejoin.unwrap();
        assert_eq!((rejoin.match_id, rejoin.seen), (Some(5), (3, 1)));
        assert!(net.status.contains("REJOINING (29s)"), "{}", net.status);
        // Trying again keeps the original deadline.
        net.clock = 20.;
        net.start_rejoin();
        assert_eq!(net.rejoin.unwrap().until, rejoin.until);
        // Leaving on purpose forgets it.
        net.disconnect("LEFT");
        assert!(net.rejoin.is_none());
        assert_eq!(net.token, token);
    }
    #[test]
    fn remote_players_are_interpolated_between_snapshots() {
        let snap = |tick: u32, x: f32, life: u16, yaw: f32| Snapshot {
            tick,
            players: vec![proto::PlayerState {
                id: 4,
                life,
                yaw,
                pos: [x, CENTRE_TO_FEET, 0.],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut t = Timeline::default();
        // Snapshots every 3 ticks (0.1 s); each arrives 0.05 s after it was
        // sent by the local clock.
        t.push(&snap(30, 0., 1, 3.), 0.95);
        t.push(&snap(33, 3., 1, -3.), 1.05);
        // Halfway between the two: halfway along, and the yaw turned the
        // short way across +/-pi.
        let (feet, yaw, _) = t.sample(4, 1.05).unwrap();
        assert!((feet.x - 1.5).abs() < 1e-4 && feet.y.abs() < 1e-4, "{feet}");
        assert!(yaw.abs() > 3., "{yaw}");
        // Past the newest snapshot it holds the last pose (no guessing).
        assert_eq!(t.sample(4, 5.).unwrap().0.x, 3.);
        // A respawn is a jump, not a slide across the map.
        t.push(&snap(36, 40., 2, 0.), 1.15);
        assert_eq!(t.sample(4, 1.15).unwrap().0.x, 40.);
        // The view runs INTERP_DELAY behind the newest packet's server time.
        let view = t.view_time(1.15).unwrap();
        assert!((view - (1.2 - INTERP_DELAY)).abs() < 1e-3, "{view}");
        // A late or repeated snapshot is ignored.
        t.push(&snap(33, 99., 1, 0.), 1.2);
        assert_eq!(t.frames.len(), 3);
    }
    #[test]
    fn objective_rules_match_the_offline_game() {
        use crate::objective as obj;
        assert_eq!(proto::score_limit(proto::MODE_CTF) as u32, obj::CTF_LIMIT);
        assert_eq!(proto::score_limit(proto::MODE_KOTH) as u32, obj::KOTH_LIMIT);
        assert_eq!(proto::score_limit(proto::MODE_KC) as u32, obj::KC_LIMIT);
        assert_eq!(proto::rules::HILL_RADIUS, obj::HILL_RADIUS);
        assert_eq!(proto::rules::MAX_TAGS, obj::MAX_TAGS);
        // Offline Blue is east; online a team-0 player's Blue base is west.
        assert_eq!(obj::base(BLUE).x, 26.);
        assert_eq!(Vec3::from(proto::rules::base(1)), obj::base(BLUE));
        for mode in proto::ONLINE_MODES {
            assert_eq!(mode_of(mode).teams(), proto::team_mode(mode), "{mode}");
        }
    }
    #[test]
    fn default_port_is_added_only_when_missing() {
        assert_eq!(Net::endpoint("play.example.com"), "play.example.com:7777");
        assert_eq!(Net::endpoint(" 10.0.0.5:9000 "), "10.0.0.5:9000");
        assert_eq!(Net::endpoint("::1"), "[::1]:7777");
        assert_eq!(Net::endpoint("[::1]:7000"), "[::1]:7000");
        assert_eq!(Net::endpoint(""), "");
    }
    #[test]
    fn server_weapon_rules_match_the_client() {
        for (rule, weapon) in proto::WEAPON_RULES.iter().zip(crate::weapons::WEAPONS) {
            assert_eq!(rule.damage, weapon.damage, "{}", weapon.name);
            assert_eq!(rule.interval, weapon.interval, "{}", weapon.name);
            assert_eq!(rule.range, weapon.range, "{}", weapon.name);
            assert_eq!(rule.pellets, weapon.pellets, "{}", weapon.name);
            assert_eq!(rule.magazine, weapon.magazine, "{}", weapon.name);
            assert_eq!(rule.reload, weapon.reload, "{}", weapon.name);
        }
        // (zone, hit box, multiplier): head, chest, legs.
        for (zone, hitbox, mult) in [(0, 0, 2.5), (1, 1, 1.), (2, 3, 0.75)] {
            assert_eq!(proto::zone_multiplier(zone), mult);
            assert_eq!(crate::combat::HITBOXES[hitbox].2, mult);
            assert_eq!(crate::weapons::zone(hitbox == 0, mult), zone);
        }
        for i in 0..6 {
            assert_eq!(
                Vec3::from(proto::spawn_point(i)),
                crate::world::spawn_point(i)
            );
        }
    }
    #[test]
    fn slots_are_stable_and_roster_is_relative() {
        let mut net = Net::new("x".into(), "me".into());
        net.my_id = 2;
        let player = |id: u8, team: u8| proto::PlayerState {
            id,
            team,
            name: format!("P{id}"),
            ..Default::default()
        };
        let mut snap = Snapshot {
            players: vec![player(0, 1), player(2, 0), player(4, 0)],
            ..Default::default()
        };
        net.assign_slots(&snap);
        assert_eq!(net.slots[..2], [Some(0), Some(4)]);
        snap.players.remove(0);
        snap.players.push(player(5, 1));
        net.assign_slots(&snap);
        // Player 4 keeps slot 1; the newcomer takes the freed slot 0.
        assert_eq!(net.slots[..2], [Some(5), Some(4)]);
        let roster = net.roster(&snap);
        assert_eq!(roster.names[2], "P4");
        assert_eq!(roster.teams[2], BLUE, "teammate shows blue");
        assert_eq!(roster.teams[1], RED);
        assert_eq!(net.local_id(2), Some(PLAYER));
    }
}
