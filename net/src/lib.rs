//! FivePlay multiplayer: the UDP wire protocol and the match rules the
//! dedicated server and the game client must agree on.
//!
//! Every datagram starts with `F`, `P`, the protocol version and a message
//! tag, followed by little-endian fields. Packets with another magic or
//! version, or that end early, decode to `None` and are dropped.
//!
//! Authority (first multiplayer stage): clients own their own movement and
//! report hits; the server owns health, deaths, kills, team scores, the match
//! clock, spawn points and respawns, and validates every reported hit
//! (alive, enemies, range, fire rate) before applying damage.

pub const MAGIC: [u8; 2] = *b"FP";
pub const VERSION: u8 = 10;
pub const DEFAULT_PORT: u16 = 7777;
/// Places a server has at most (battle royale fills them all).
pub const MAX_PLAYERS: usize = 16;
/// Places in the other modes, unless the server's owner wants more.
pub const ARENA_PLAYERS: usize = 6;
/// Server simulation and client state-send rate (Hz).
pub const TICK_RATE: f32 = 30.;
/// How often the server sends snapshots (Hz).
pub const SNAPSHOT_RATE: f32 = 20.;
/// Seconds of silence before either side drops the other.
pub const TIMEOUT: f32 = 6.;
/// Seconds a player who dropped out can rejoin and take their place back
/// (a bot plays it meanwhile).
pub const REJOIN_WINDOW: f32 = 30.;
/// Seconds a dead player waits before the server accepts a respawn.
pub const RESPAWN_DELAY: f32 = 3.;
/// Marks "nobody" in id fields (no attacker, fell to death).
pub const NONE: u8 = u8::MAX;
/// Longest player name kept (ASCII letters, digits, space, `-`, `_`).
pub const NAME_LEN: usize = 14;

pub const MODE_FFA: u8 = 0;
pub const MODE_TDM: u8 = 1;
/// Free-for-all where every kill moves you up `GUN_LADDER`.
pub const MODE_GUN: u8 = 2;
/// Team objective modes (see `objective` on the server and client).
pub const MODE_CTF: u8 = 3;
pub const MODE_KOTH: u8 = 4;
pub const MODE_KC: u8 = 5;
/// Everyone together against waves of zombies (see `horde`).
pub const MODE_HORDE: u8 = 6;
/// Battle royale: one life each on a large map, the last one alive wins (see
/// `royale`). Played on `MAP_HAVEN` only, and nothing else is played there.
pub const MODE_ROYALE: u8 = 7;
/// Blue against Red (everything but Free For All and Gun Game); against
/// zombies everyone is Blue.
pub const fn team_mode(mode: u8) -> bool {
    !matches!(mode, MODE_FFA | MODE_GUN | MODE_ROYALE)
}
pub const MAP_SECTOR05: u8 = 0;
pub const MAP_SKYREACH: u8 = 1;
pub const MAP_FOUNDRY: u8 = 2;
pub const MAP_TIMBERLINE: u8 = 3;
/// The offline practice range; servers never run it.
pub const MAP_RANGE: u8 = 4;
pub const MAP_GLACIER: u8 = 5;
pub const MAP_DOWNTOWN: u8 = 6;
/// The large island for battle royale.
pub const MAP_HAVEN: u8 = 8;
pub const MAP_METRO: u8 = 7;
/// Every map, in menu order.
pub const MAPS: [u8; 7] = [
    MAP_SECTOR05,
    MAP_SKYREACH,
    MAP_FOUNDRY,
    MAP_TIMBERLINE,
    MAP_GLACIER,
    MAP_DOWNTOWN,
    MAP_METRO,
];

/// What a soldier is doing, for everyone else's animations.
pub mod pose {
    pub const STAND: u8 = 0;
    pub const CROUCH: u8 = 1;
    pub const SLIDE: u8 = 2;
    pub const AIR: u8 = 3;
    pub const CLIMB: u8 = 4;
    pub const WALL_LEFT: u8 = 5;
    pub const WALL_RIGHT: u8 = 6;
    /// Gliding down at the start of a battle royale.
    pub const GLIDE: u8 = 7;
    /// Added while reloading.
    pub const RELOADING: u8 = 0x80;
}

/// How far the playable ground of `map` reaches from the middle (m).
pub fn arena_half(map: u8) -> f32 {
    if map == MAP_HAVEN { haven::HALF } else { 30. }
}

/// What a player's soldier wears, in one byte: the armour's paint in the low
/// half, the helmet in the high half. The server only passes it on.
pub mod suit {
    pub fn pack(paint: u8, helmet: u8) -> u8 {
        (paint & 15) | (helmet & 15) << 4
    }
    pub fn unpack(byte: u8) -> (u8, u8) {
        (byte & 15, byte >> 4)
    }
}

/// Gun Game weapon order (weapon numbers): assault rifle, SMG, burst rifle,
/// shotgun, machine gun, sniper, sidearm. `GUN_STEP` kills on each; a kill on the last one wins.
pub const GUN_LADDER: [u8; 7] = [0, 1, 6, 3, 5, 2, 4];
pub const GUN_STEP: u16 = 2;
/// The weapon a Gun Game player must use after `kills` kills.
pub fn gun_weapon(kills: u16) -> u8 {
    GUN_LADDER[((kills / GUN_STEP) as usize).min(GUN_LADDER.len() - 1)]
}

/// Kills (FFA, Gun Game), team kills (TDM), captures (CTF), seconds on the
/// hill (KOTH) or confirmed kills (KC) that end a match.
pub const fn score_limit(mode: u8) -> u16 {
    match mode {
        MODE_TDM => 30,
        MODE_GUN => GUN_STEP * GUN_LADDER.len() as u16,
        MODE_CTF => 3,
        MODE_KOTH => 100,
        MODE_KC => 25,
        _ => 20,
    }
}

/// Server-side weapon numbers. Must match the client's `weapons::WEAPONS`
/// (a client test checks this).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponRule {
    pub damage: f32,
    pub interval: f32,
    pub range: f32,
    pub pellets: u32,
    /// Rounds per magazine and seconds to change it (without attachments).
    pub magazine: u32,
    pub reload: f32,
}
/// How many weapons there are (numbers 0 to 9).
pub const GUNS: usize = 10;
/// Its bolts fly, so a hit is reported a moment after the shot.
pub const WEAPON_CROSSBOW: u8 = 7;
/// Fires `grenade::KIND_SHELL`s (sent as `Throw`, never as a hit).
pub const WEAPON_LAUNCHER: u8 = 8;
/// Stops shots from the front while held (`combat::shield_blocks`).
pub const WEAPON_SHIELD: u8 = 9;
pub const WEAPON_RULES: [WeaponRule; GUNS] = [
    WeaponRule {
        damage: 28.,
        interval: 0.105,
        range: 100.,
        pellets: 1,
        magazine: 30,
        reload: 2.1,
    },
    WeaponRule {
        damage: 19.,
        interval: 0.067,
        range: 65.,
        pellets: 1,
        magazine: 35,
        reload: 1.7,
    },
    WeaponRule {
        damage: 90.,
        interval: 1.1,
        range: 200.,
        pellets: 1,
        magazine: 5,
        reload: 2.8,
    },
    WeaponRule {
        damage: 16.,
        interval: 0.8,
        range: 35.,
        pellets: 8,
        magazine: 8,
        reload: 2.5,
    },
    WeaponRule {
        damage: 34.,
        interval: 0.26,
        range: 75.,
        pellets: 1,
        magazine: 12,
        reload: 1.3,
    },
    // Light machine gun.
    WeaponRule {
        damage: 25.,
        interval: 0.09,
        range: 110.,
        pellets: 1,
        magazine: 80,
        reload: 4.2,
    },
    // Burst rifle: the average over a three-round burst and its pause.
    WeaponRule {
        damage: 31.,
        interval: 0.15,
        range: 120.,
        pellets: 1,
        magazine: 27,
        reload: 2.2,
    },
    // Crossbow.
    WeaponRule {
        damage: 100.,
        interval: 1.5,
        range: 90.,
        pellets: 1,
        magazine: 1,
        reload: 1.6,
    },
    // Grenade launcher: the damage of a direct hit.
    WeaponRule {
        damage: grenade::SHELL_DAMAGE,
        interval: 0.9,
        range: 80.,
        pellets: 1,
        magazine: 4,
        reload: 3.2,
    },
    // Riot shield: a shove.
    WeaponRule {
        damage: 50.,
        interval: 0.8,
        range: 2.6,
        pellets: 1,
        magazine: 1,
        reload: 1.,
    },
];
/// Hit zones reported by clients: head, body, legs.
pub const ZONE_HEAD: u8 = 0;
pub fn zone_multiplier(zone: u8) -> f32 {
    match zone {
        ZONE_HEAD => 2.5,
        1 => 1.,
        _ => 0.75,
    }
}

/// Six spawn spots shared by both maps (feet on the ground plane): even
/// indexes on the west side, odd on the east.
pub fn spawn_point(i: usize) -> [f32; 3] {
    [
        if i % 2 == 0 { -22. } else { 22. },
        0.,
        -20. + (i % 6 / 2) as f32 * 20.,
    ]
}

/// Keeps a name printable and short; empty becomes `PLAYER`.
pub fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(NAME_LEN)
        .collect::<String>()
        .trim()
        .to_ascii_uppercase();
    if cleaned.is_empty() {
        "PLAYER".into()
    } else {
        cleaned
    }
}

/// Supply boxes: six spots per map, the first two medkits, the rest ammo.
/// Walking into an available box collects it; it comes back after
/// `SUPPLY_RESPAWN` seconds.
pub const SUPPLY_COUNT: usize = 6;
pub const SUPPLY_RESPAWN: f32 = 20.;
/// Health a medkit restores (up to 100).
pub const SUPPLY_HEAL: f32 = 50.;
/// How close (horizontally) a player must get to collect a box; the server
/// allows some extra for positions a few packets old.
pub const SUPPLY_TOUCH: f32 = 1.4;
pub const SUPPLY_SLACK: f32 = 2.;
pub const SUPPLY_HEALTH: u8 = 0;
pub const SUPPLY_AMMO: u8 = 1;
pub fn supply_kind(index: usize) -> u8 {
    if index < 2 {
        SUPPLY_HEALTH
    } else {
        SUPPLY_AMMO
    }
}
/// Where supply box `index` sits on `map` (x, z on the floor). Each map's
/// spots are point-symmetric so neither side is favoured, and stay clear of
/// spawn points and cover (a client test checks the floor is open there).
pub fn supply_spot(map: u8, index: usize) -> [f32; 2] {
    const SECTOR05: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 20.],
        [0., -20.],
        [8., 12.],
        [-8., -12.],
        [8., -12.],
        [-8., 12.],
    ];
    const SKYREACH: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 20.],
        [0., -20.],
        [18., 0.],
        [-18., 0.],
        [7., -7.],
        [-7., 7.],
    ];
    const FOUNDRY: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 12.],
        [0., -12.],
        [10., 3.],
        [-10., -3.],
        [14., 19.],
        [-14., -19.],
    ];
    const TIMBERLINE: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 13.],
        [0., -13.],
        [10., 0.],
        [-10., 0.],
        [14., -20.],
        [-14., 20.],
    ];
    const GLACIER: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 20.],
        [0., -20.],
        [9., 0.],
        [-9., 0.],
        [18., -20.],
        [-18., 20.],
    ];
    const DOWNTOWN: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 21.],
        [0., -21.],
        [9., 0.],
        [-9., 0.],
        [18., -20.],
        [-18., 20.],
    ];
    const METRO: [[f32; 2]; SUPPLY_COUNT] = [
        [0., 23.],
        [0., -23.],
        [17., 0.],
        [-17., 0.],
        [18., -21.],
        [-18., 21.],
    ];
    let spots = match map {
        MAP_SKYREACH => &SKYREACH,
        MAP_FOUNDRY => &FOUNDRY,
        MAP_TIMBERLINE => &TIMBERLINE,
        MAP_GLACIER => &GLACIER,
        MAP_DOWNTOWN => &DOWNTOWN,
        MAP_METRO => &METRO,
        _ if map >= plan::FIRST => &plan::SUPPLIES,
        _ => &SECTOR05,
    };
    spots[index % SUPPLY_COUNT]
}

/// Server map vote: how long players have to choose, and how long the
/// winner is shown before the match starts.
pub const VOTE_SECONDS: f32 = 12.;
pub const VOTE_REVEAL: f32 = 3.;
/// Modes a server can run (the objective modes are offline only).
pub const ONLINE_MODES: [u8; 7] = [
    MODE_FFA, MODE_TDM, MODE_GUN, MODE_CTF, MODE_KOTH, MODE_KC, MODE_HORDE,
];

/// Objective rules shared by the server and the offline game.
pub mod plan;
pub mod skill;
pub mod rules {
    /// Team 0 spawns on the west side (even spawn points), team 1 on the
    /// east; each team's flag base is on its own side.
    pub fn base(team: u8) -> [f32; 3] {
        [if team == 0 { -26. } else { 26. }, 0., 0.]
    }
    /// Reach to take or return a flag, and to score at your base.
    pub const FLAG_TOUCH: f32 = 1.6;
    pub const CAPTURE: f32 = 2.2;
    /// A dropped flag goes home on its own after this many seconds.
    pub const AUTO_RETURN: f32 = 15.;
    /// The hill: a circle around the arena centre, below this height.
    pub const HILL_RADIUS: f32 = 4.5;
    pub const HILL_TOP: f32 = 4.;
    /// Kill Confirmed tags: lifetime, pick-up reach, how many at once.
    pub const TAG_TIME: f32 = 30.;
    pub const TAG_TOUCH: f32 = 1.5;
    pub const MAX_TAGS: usize = 16;
}

/// Flag states in snapshots.
pub const FLAG_HOME: u8 = 0;
pub const FLAG_CARRIED: u8 = 1;
pub const FLAG_DROPPED: u8 = 2;
/// One team's flag: where it is (feet height) and who carries it.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FlagState {
    pub state: u8,
    pub carrier: u8,
    pub pos: V3,
    /// Seconds until a dropped flag returns on its own.
    pub return_in: f32,
}
/// Hill control in snapshots.
pub const HILL_NEUTRAL: u8 = 0;
pub const HILL_TEAM0: u8 = 1;
pub const HILL_TEAM1: u8 = 2;
pub const HILL_CONTESTED: u8 = 3;

/// Objective events, broadcast so every client can announce them.
pub const EV_FLAG_TAKEN: u8 = 0;
pub const EV_FLAG_DROPPED: u8 = 1;
pub const EV_FLAG_RETURNED: u8 = 2;
pub const EV_FLAG_RESET: u8 = 3;
pub const EV_FLAG_CAPTURED: u8 = 4;
pub const EV_TAG_CONFIRMED: u8 = 5;
pub const EV_TAG_DENIED: u8 = 6;

/// Longest chat message kept.
pub const CHAT_LEN: usize = 80;
/// Chat messages a player may send in a burst, and how many seconds it
/// takes to earn one more.
pub const CHAT_BURST: f32 = 4.;
pub const CHAT_REFILL: f32 = 1.5;

/// Keeps a chat message printable ASCII, single line and short; `None` when
/// nothing is left.
pub fn clean_chat(text: &str) -> Option<String> {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(CHAT_LEN)
        .collect();
    let cleaned = cleaned.trim();
    (!cleaned.is_empty()).then(|| cleaned.to_string())
}

pub type V3 = [f32; 3];

pub mod arena;
pub mod combat;
pub mod grenade;
pub mod haven;
pub mod horde;
pub mod nav;
pub mod royale;
pub mod sky;

#[derive(Clone, Debug, PartialEq)]
pub enum ClientMsg {
    /// Join (or rejoin) the server. `token` is random per copy of the game;
    /// it lets a player who dropped out take their place back (0: none).
    Hello {
        name: String,
        token: u64,
    },
    /// Sent every tick. `life` echoes the server's life counter so stale
    /// positions from before a respawn are ignored.
    State {
        life: u16,
        pos: V3,
        vel: V3,
        yaw: f32,
        pitch: f32,
        weapon: u8,
        /// See `suit`.
        suit: u8,
        /// Where the grappling hook holds, while it does.
        hook: Option<V3>,
        /// See `pose`.
        pose: u8,
    },
    /// A tracer, relayed to everyone else.
    Shot {
        from: V3,
        to: V3,
        /// Fired with a silencer: quieter, and kept off enemy minimaps.
        silent: bool,
    },
    /// A claimed hit on another player (server id), validated by the server.
    Hit {
        victim: u8,
        weapon: u8,
        zone: u8,
        /// The server tick the shooter was seeing (its interpolated view of
        /// the world); the server rewinds the victim to then to check the hit.
        tick: u32,
    },
    Respawn,
    /// Fell out of the world.
    Fall,
    Bye,
    /// A chat message for everyone on the server.
    Chat {
        text: String,
    },
    /// A vote for one of the three options of the server's map vote.
    Vote {
        option: u8,
    },
    /// Walked into supply box `index`; the server decides who gets it.
    Pickup {
        index: u8,
    },
    /// Throw a grenade (`grenade::KIND_*`) where this player looks; the
    /// server launches it from where it has the player.
    Throw {
        kind: u8,
        yaw: f32,
        pitch: f32,
    },
    /// The server browser asks what is playing (no join needed); `nonce`
    /// comes back in the reply.
    Query {
        nonce: u32,
    },
    /// Measures the round trip: the server answers `Pong` with `stamp`.
    /// `ping` is this player's last measurement (ms), shown to everyone.
    Ping {
        stamp: u32,
        ping: u16,
    },
    /// Asks for the floor plan of a player-made map (see `plan`).
    WantPlan {
        map: u8,
    },
    /// Suggests a player-made map for the next vote.
    OfferPlan {
        plan: Vec<u8>,
    },
}

/// Size of a server-browser query (padded; see `ClientMsg::Query`).
pub const QUERY_BYTES: usize = 96;
/// Longest server name shown in the browser.
pub const SERVER_NAME_LEN: usize = 24;
/// Keeps a server name printable and short; empty becomes `FIVEPLAY SERVER`.
pub fn clean_server_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " -_.!'#".contains(*c))
        .take(SERVER_NAME_LEN)
        .collect::<String>()
        .trim()
        .to_ascii_uppercase();
    if cleaned.is_empty() {
        "FIVEPLAY SERVER".into()
    } else {
        cleaned
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ServerMsg {
    Welcome {
        id: u8,
    },
    Reject {
        reason: String,
    },
    Snapshot(Snapshot),
    Shot {
        shooter: u8,
        from: V3,
        to: V3,
        silent: bool,
    },
    Kill {
        killer: u8,
        victim: u8,
        headshot: bool,
        /// The killing weapon (a gun index, `grenade::WEAPON_FRAG`), or
        /// `NONE`.
        weapon: u8,
    },
    /// A chat message, relayed to everyone (the sender included).
    Chat {
        from: u8,
        text: String,
    },
    /// Something happened to an objective: `event` (`EV_*`), the team whose
    /// flag or tag it is, and the player involved (`NONE` if nobody).
    Objective {
        event: u8,
        team: u8,
        player: u8,
    },
    /// `player` collected supply box `index`.
    Pickup {
        player: u8,
        index: u8,
    },
    /// A grenade left `player`'s hand: clients fly it with the same
    /// `grenade` simulation to draw it.
    Throw {
        player: u8,
        kind: u8,
        pos: V3,
        vel: V3,
    },
    /// `player`'s grenade went off at `pos`: a frag's blast, a flashbang's
    /// flash or the start of a smoke cloud.
    Blast {
        player: u8,
        kind: u8,
        pos: V3,
    },
    /// `player` earned a killstreak reward (`combat::STREAK_*`).
    Streak {
        player: u8,
        reward: u8,
    },
    /// Reply to a server-browser query.
    Info(ServerInfo),
    /// Answer to a `Ping`.
    Pong {
        stamp: u32,
    },
    /// The floor plan of a player-made map this server uses.
    Plan {
        map: u8,
        plan: Vec<u8>,
    },
    /// The server refused a move no player can make: back to `pos`, if this
    /// is still life `life`.
    Correct {
        life: u16,
        pos: V3,
    },
}

/// What a server tells the browser.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ServerInfo {
    pub nonce: u32,
    pub name: String,
    pub map: u8,
    pub mode: u8,
    pub phase: u8,
    pub players: u8,
    pub bots: u8,
    pub max_players: u8,
}

pub const PHASE_PLAYING: u8 = 0;
pub const PHASE_RESULTS: u8 = 1;
/// Players vote on the next match's map and mode.
pub const PHASE_VOTE: u8 = 2;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub tick: u32,
    /// Changes whenever a new match starts.
    pub match_id: u16,
    pub phase: u8,
    /// Seconds left in the match (or until the next one, in results).
    pub remaining: f32,
    pub mode: u8,
    pub map: u8,
    /// Weather and time of day (`sky`).
    pub sky: u8,
    pub team_score: [u16; 2],
    /// Supply boxes available right now (bit `i` = box `i`).
    pub supplies: u8,
    /// The vote's three (map, mode) options (`PHASE_VOTE` only).
    pub vote_options: [(u8, u8); 3],
    /// The winning option once the vote is decided, else `NONE`.
    pub vote_winner: u8,
    /// Objective modes: both teams' flags (CTF), who holds the hill (KOTH,
    /// `HILL_*`) and the tags on the ground (KC: feet position, team).
    pub flags: [FlagState; 2],
    pub hill: u8,
    pub tags: Vec<(V3, u8)>,
    /// Zombie waves only.
    pub horde: Option<horde::HordeState>,
    /// Battle royale only.
    pub royale: Option<royale::RoyaleState>,
    pub players: Vec<PlayerState>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct PlayerState {
    pub id: u8,
    pub name: String,
    pub team: u8,
    pub alive: bool,
    pub health: u8,
    pub kills: u16,
    pub deaths: u16,
    /// Increments on every (re)spawn; the client teleports when it changes.
    pub life: u16,
    /// Who last damaged this player (`NONE` if nobody).
    pub attacker: u8,
    /// Capsule centre, as the client's player transform.
    pub pos: V3,
    pub vel: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub weapon: u8,
    pub suit: u8,
    /// Where the grappling hook holds, while it does.
    pub hook: Option<V3>,
    pub pose: u8,
    /// Option voted for in the map vote, or `NONE`.
    pub vote: u8,
    /// Round trip to the server in ms (people only).
    pub ping: u16,
    /// `KIND_PERSON`, `KIND_BOT` or `KIND_AWAY` (a person's held place).
    pub kind: u8,
}
pub const KIND_PERSON: u8 = 0;
pub const KIND_BOT: u8 = 1;
pub const KIND_AWAY: u8 = 2;

/// Steps per metre of a zombie's position on the wire, and the angle of one
/// step of its heading.
const FINE: f32 = 256.;
const TURN: f32 = std::f32::consts::TAU / 256.;

struct Writer(Vec<u8>);
impl Writer {
    fn new(tag: u8) -> Self {
        let mut v = Vec::with_capacity(64);
        v.extend_from_slice(&MAGIC);
        v.push(VERSION);
        v.push(tag);
        Self(v)
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn v3(&mut self, v: V3) {
        v.iter().for_each(|c| self.f32(*c));
    }
    fn spot(&mut self, v: Option<V3>) {
        self.u8(v.is_some() as u8);
        if let Some(v) = v {
            self.v3(v);
        }
    }
    /// Positions and speeds take six bytes instead of twelve, as a full
    /// snapshot has to fit in one datagram: steps of 1/256 m up to 128 m.
    fn near(&mut self, v: V3) {
        for c in v {
            self.u16((c * FINE).round() as i16 as u16);
        }
    }
    /// An angle in 1/65536 turns.
    fn angle(&mut self, v: f32) {
        self.u16((v / std::f32::consts::TAU * 65536.).round() as i64 as u16);
    }
    fn near_spot(&mut self, v: Option<V3>) {
        self.u8(v.is_some() as u8);
        if let Some(v) = v {
            self.near(v);
        }
    }
    fn str(&mut self, s: &str) {
        let bytes = &s.as_bytes()[..s.len().min(255)];
        self.u8(bytes.len() as u8);
        self.0.extend_from_slice(bytes);
    }
}

impl Writer {
    fn bytes(&mut self, v: &[u8]) {
        self.u16(v.len() as u16);
        self.0.extend_from_slice(v);
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f32(&mut self) -> Option<f32> {
        self.take(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .filter(|v| v.is_finite())
    }
    fn v3(&mut self) -> Option<V3> {
        Some([self.f32()?, self.f32()?, self.f32()?])
    }
    /// The outer `None` is a broken message, the inner one "nowhere".
    fn spot(&mut self) -> Option<Option<V3>> {
        Some(if self.u8()? == 0 {
            None
        } else {
            Some(self.v3()?)
        })
    }
    fn near(&mut self) -> Option<V3> {
        let mut v = [0.; 3];
        for c in &mut v {
            *c = self.u16()? as i16 as f32 / FINE;
        }
        Some(v)
    }
    /// Between minus and plus half a turn.
    fn angle(&mut self) -> Option<f32> {
        Some(self.u16()? as i16 as f32 / 65536. * std::f32::consts::TAU)
    }
    fn near_spot(&mut self) -> Option<Option<V3>> {
        Some(if self.u8()? == 0 {
            None
        } else {
            Some(self.near()?)
        })
    }
    fn bytes(&mut self) -> Option<Vec<u8>> {
        let n = self.u16()? as usize;
        Some(self.take(n)?.to_vec())
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    /// Checks magic and version; returns the message tag.
    fn header(&mut self) -> Option<u8> {
        let h = self.take(4)?;
        (h[0..2] == MAGIC && h[2] == VERSION).then_some(h[3])
    }
}

/// True when a datagram is FivePlay traffic of another protocol version.
pub fn version_mismatch(bytes: &[u8]) -> bool {
    wire_version(bytes).is_some_and(|v| v != VERSION)
}
/// The protocol version a FivePlay message was written in.
pub fn wire_version(bytes: &[u8]) -> Option<u8> {
    (bytes.len() >= 3 && bytes[0..2] == MAGIC).then(|| bytes[2])
}
/// What a player is told when the other side speaks protocol `theirs`:
/// which side needs updating.
pub fn version_advice(theirs: u8, server_side: bool) -> String {
    let (older, newer) = if server_side {
        (
            "THIS SERVER RUNS AN OLDER FIVEPLAY. ITS OWNER NEEDS TO UPDATE IT",
            "THIS SERVER RUNS A NEWER FIVEPLAY. UPDATE YOUR GAME TO JOIN",
        )
    } else {
        (
            "YOUR GAME IS OLDER THAN THIS SERVER. UPDATE FIVEPLAY TO JOIN",
            "YOUR GAME IS NEWER THAN THIS SERVER. ITS OWNER NEEDS TO UPDATE IT",
        )
    };
    let text = if theirs < VERSION { older } else { newer };
    format!("{text} (PROTOCOL {theirs}, YOURS {VERSION})")
}

impl ClientMsg {
    pub fn encode(&self) -> Vec<u8> {
        let w = match self {
            ClientMsg::Hello { name, token } => {
                let mut w = Writer::new(1);
                w.str(name);
                w.u32(*token as u32);
                w.u32((*token >> 32) as u32);
                w
            }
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
                let mut w = Writer::new(2);
                w.u16(*life);
                w.v3(*pos);
                w.v3(*vel);
                w.f32(*yaw);
                w.f32(*pitch);
                w.u8(*weapon);
                w.u8(*suit);
                w.spot(*hook);
                w.u8(*pose);
                w
            }
            ClientMsg::Shot { from, to, silent } => {
                let mut w = Writer::new(3);
                w.v3(*from);
                w.v3(*to);
                w.u8(*silent as u8);
                w
            }
            ClientMsg::Hit {
                victim,
                weapon,
                zone,
                tick,
            } => {
                let mut w = Writer::new(4);
                w.u8(*victim);
                w.u8(*weapon);
                w.u8(*zone);
                w.u32(*tick);
                w
            }
            ClientMsg::Ping { stamp, ping } => {
                let mut w = Writer::new(12);
                w.u32(*stamp);
                w.u16(*ping);
                w
            }
            ClientMsg::WantPlan { map } => {
                let mut w = Writer::new(20);
                w.u8(*map);
                w
            }
            ClientMsg::OfferPlan { plan } => {
                let mut w = Writer::new(21);
                w.bytes(plan);
                w
            }
            ClientMsg::Query { nonce } => {
                let mut w = Writer::new(11);
                w.u32(*nonce);
                // Padding: a query is never smaller than the reply, so a
                // server cannot be used to amplify traffic at someone else.
                w.0.resize(QUERY_BYTES, 0);
                w
            }
            ClientMsg::Respawn => Writer::new(5),
            ClientMsg::Fall => Writer::new(6),
            ClientMsg::Bye => Writer::new(7),
            ClientMsg::Chat { text } => {
                let mut w = Writer::new(8);
                w.str(text);
                w
            }
            ClientMsg::Vote { option } => {
                let mut w = Writer::new(9);
                w.u8(*option);
                w
            }
            ClientMsg::Pickup { index } => {
                let mut w = Writer::new(10);
                w.u8(*index);
                w
            }
            ClientMsg::Throw { kind, yaw, pitch } => {
                let mut w = Writer::new(13);
                w.u8(*kind);
                w.f32(*yaw);
                w.f32(*pitch);
                w
            }
        };
        w.0
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes);
        Some(match r.header()? {
            1 => ClientMsg::Hello {
                name: r.str()?,
                token: r.u32()? as u64 | (r.u32()? as u64) << 32,
            },
            2 => ClientMsg::State {
                life: r.u16()?,
                pos: r.v3()?,
                vel: r.v3()?,
                yaw: r.f32()?,
                pitch: r.f32()?,
                weapon: r.u8()?,
                suit: r.u8()?,
                hook: r.spot()?,
                pose: r.u8()?,
            },
            3 => ClientMsg::Shot {
                from: r.v3()?,
                to: r.v3()?,
                silent: r.u8()? != 0,
            },
            4 => ClientMsg::Hit {
                victim: r.u8()?,
                weapon: r.u8()?,
                zone: r.u8()?,
                tick: r.u32()?,
            },
            11 if bytes.len() >= QUERY_BYTES => ClientMsg::Query { nonce: r.u32()? },
            12 => ClientMsg::Ping {
                stamp: r.u32()?,
                ping: r.u16()?,
            },
            20 => ClientMsg::WantPlan { map: r.u8()? },
            21 => ClientMsg::OfferPlan { plan: r.bytes()? },
            5 => ClientMsg::Respawn,
            6 => ClientMsg::Fall,
            7 => ClientMsg::Bye,
            8 => ClientMsg::Chat { text: r.str()? },
            9 => ClientMsg::Vote { option: r.u8()? },
            10 => ClientMsg::Pickup { index: r.u8()? },
            13 => ClientMsg::Throw {
                kind: r.u8()?,
                yaw: r.f32()?,
                pitch: r.f32()?,
            },
            _ => return None,
        })
    }
}

impl ServerMsg {
    pub fn encode(&self) -> Vec<u8> {
        let w = match self {
            ServerMsg::Welcome { id } => {
                let mut w = Writer::new(1);
                w.u8(*id);
                w
            }
            ServerMsg::Reject { reason } => {
                let mut w = Writer::new(2);
                w.str(reason);
                w
            }
            ServerMsg::Snapshot(s) => {
                let mut w = Writer::new(3);
                w.u32(s.tick);
                w.u16(s.match_id);
                w.u8(s.phase);
                w.f32(s.remaining);
                w.u8(s.mode);
                w.u8(s.map);
                w.u8(s.sky);
                w.u16(s.team_score[0]);
                w.u16(s.team_score[1]);
                w.u8(s.supplies);
                for (map, mode) in s.vote_options {
                    w.u8(map);
                    w.u8(mode);
                }
                w.u8(s.vote_winner);
                for f in &s.flags {
                    w.u8(f.state);
                    w.u8(f.carrier);
                    w.v3(f.pos);
                    w.f32(f.return_in);
                }
                w.u8(s.hill);
                w.u8(s.tags.len().min(rules::MAX_TAGS) as u8);
                for (pos, team) in s.tags.iter().take(rules::MAX_TAGS) {
                    w.v3(*pos);
                    w.u8(*team);
                }
                w.u8(s.horde.is_some() as u8);
                if let Some(h) = &s.horde {
                    w.u8(h.wave);
                    w.u16(h.left);
                    let count = h.zombies.len().min(horde::MAX_ZOMBIES);
                    w.u8(count as u8);
                    for z in &h.zombies[..count] {
                        w.u8(z.id);
                        w.u8(z.kind & 3 | (z.swing as u8) << 2);
                        w.u8(z.health);
                        // Small: there are many of them.
                        for c in z.feet {
                            w.u16((c * FINE).round() as i16 as u16);
                        }
                        w.u8((z.yaw / TURN).round() as i32 as u8);
                    }
                }
                w.u8(s.royale.is_some() as u8);
                if let Some(r) = &s.royale {
                    w.u32(r.seed);
                    w.u32(r.taken as u32);
                    w.u32((r.taken >> 32) as u32);
                    let z = &r.zone;
                    // The first circle reaches past what two bytes hold.
                    for v in [z.centre[0], z.centre[1], z.radius] {
                        w.f32(v);
                    }
                    w.near([z.next[0], z.next[1], z.next_radius]);
                    w.f32(z.timer);
                    w.u8(z.stage << 1 | z.closing as u8);
                    r.guns.iter().for_each(|g| w.u16(*g));
                    r.plates.iter().chain(&r.places).for_each(|b| w.u8(*b));
                }
                w.u8(s.players.len() as u8);
                for p in &s.players {
                    w.u8(p.id);
                    w.str(&p.name);
                    w.u8(p.team);
                    w.u8(p.alive as u8);
                    w.u8(p.health);
                    w.u16(p.kills);
                    w.u16(p.deaths);
                    w.u16(p.life);
                    w.u8(p.attacker);
                    w.near(p.pos);
                    w.near(p.vel);
                    w.angle(p.yaw);
                    w.angle(p.pitch);
                    w.u8(p.weapon);
                    w.u8(p.suit);
                    w.near_spot(p.hook);
                    w.u8(p.pose);
                    w.u8(p.vote);
                    w.u16(p.ping);
                    w.u8(p.kind);
                }
                w
            }
            ServerMsg::Shot {
                shooter,
                from,
                to,
                silent,
            } => {
                let mut w = Writer::new(4);
                w.u8(*shooter);
                w.v3(*from);
                w.v3(*to);
                w.u8(*silent as u8);
                w
            }
            ServerMsg::Kill {
                killer,
                victim,
                headshot,
                weapon,
            } => {
                let mut w = Writer::new(5);
                w.u8(*killer);
                w.u8(*victim);
                w.u8(*headshot as u8);
                w.u8(*weapon);
                w
            }
            ServerMsg::Chat { from, text } => {
                let mut w = Writer::new(6);
                w.u8(*from);
                w.str(text);
                w
            }
            ServerMsg::Objective {
                event,
                team,
                player,
            } => {
                let mut w = Writer::new(8);
                w.u8(*event);
                w.u8(*team);
                w.u8(*player);
                w
            }
            ServerMsg::Pong { stamp } => {
                let mut w = Writer::new(10);
                w.u32(*stamp);
                w
            }
            ServerMsg::Plan { map, plan } => {
                let mut w = Writer::new(20);
                w.u8(*map);
                w.bytes(plan);
                w
            }
            ServerMsg::Correct { life, pos } => {
                let mut w = Writer::new(21);
                w.u16(*life);
                w.v3(*pos);
                w
            }
            ServerMsg::Info(i) => {
                let mut w = Writer::new(9);
                w.u32(i.nonce);
                w.str(&i.name);
                w.u8(i.map);
                w.u8(i.mode);
                w.u8(i.phase);
                w.u8(i.players);
                w.u8(i.bots);
                w.u8(i.max_players);
                w
            }
            ServerMsg::Pickup { player, index } => {
                let mut w = Writer::new(7);
                w.u8(*player);
                w.u8(*index);
                w
            }
            ServerMsg::Throw {
                player,
                kind,
                pos,
                vel,
            } => {
                let mut w = Writer::new(11);
                w.u8(*player);
                w.u8(*kind);
                w.v3(*pos);
                w.v3(*vel);
                w
            }
            ServerMsg::Blast { player, kind, pos } => {
                let mut w = Writer::new(12);
                w.u8(*player);
                w.u8(*kind);
                w.v3(*pos);
                w
            }
            ServerMsg::Streak { player, reward } => {
                let mut w = Writer::new(13);
                w.u8(*player);
                w.u8(*reward);
                w
            }
        };
        w.0
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut r = Reader(bytes);
        Some(match r.header()? {
            1 => ServerMsg::Welcome { id: r.u8()? },
            2 => ServerMsg::Reject { reason: r.str()? },
            3 => {
                let mut s = Snapshot {
                    tick: r.u32()?,
                    match_id: r.u16()?,
                    phase: r.u8()?,
                    remaining: r.f32()?,
                    mode: r.u8()?,
                    map: r.u8()?,
                    sky: r.u8()?,
                    team_score: [r.u16()?, r.u16()?],
                    supplies: r.u8()?,
                    vote_options: [(r.u8()?, r.u8()?), (r.u8()?, r.u8()?), (r.u8()?, r.u8()?)],
                    vote_winner: r.u8()?,
                    flags: Default::default(),
                    hill: 0,
                    tags: Vec::new(),
                    horde: None,
                    royale: None,
                    players: Vec::new(),
                };
                for f in &mut s.flags {
                    *f = FlagState {
                        state: r.u8()?,
                        carrier: r.u8()?,
                        pos: r.v3()?,
                        return_in: r.f32()?,
                    };
                }
                s.hill = r.u8()?;
                let tags = r.u8()? as usize;
                if tags > rules::MAX_TAGS {
                    return None;
                }
                for _ in 0..tags {
                    s.tags.push((r.v3()?, r.u8()?));
                }
                if r.u8()? != 0 {
                    let (wave, left) = (r.u8()?, r.u16()?);
                    let count = r.u8()? as usize;
                    if count > horde::MAX_ZOMBIES {
                        return None;
                    }
                    let mut zombies = Vec::with_capacity(count);
                    for _ in 0..count {
                        let (id, bits, health) = (r.u8()?, r.u8()?, r.u8()?);
                        let mut feet = [0.; 3];
                        for c in &mut feet {
                            *c = r.u16()? as i16 as f32 / FINE;
                        }
                        zombies.push(horde::ZombieState {
                            id,
                            kind: bits & 3,
                            swing: bits & 4 != 0,
                            health,
                            feet,
                            yaw: r.u8()? as f32 * TURN,
                        });
                    }
                    s.horde = Some(horde::HordeState {
                        wave,
                        left,
                        zombies,
                    });
                }
                if r.u8()? != 0 {
                    let seed = r.u32()?;
                    let taken = r.u32()? as u64 | (r.u32()? as u64) << 32;
                    let (x, z, radius) = (r.f32()?, r.f32()?, r.f32()?);
                    let next = r.near()?;
                    let (timer, stage) = (r.f32()?, r.u8()?);
                    let zone = royale::Zone::shown(
                        [x, z],
                        radius,
                        [next[0], next[1]],
                        next[2],
                        timer,
                        stage >> 1,
                        stage & 1 != 0,
                    );
                    let mut state = royale::RoyaleState {
                        seed,
                        taken,
                        zone,
                        ..Default::default()
                    };
                    for g in &mut state.guns {
                        *g = r.u16()?;
                    }
                    for b in state.plates.iter_mut().chain(&mut state.places) {
                        *b = r.u8()?;
                    }
                    s.royale = Some(state);
                }
                let count = r.u8()? as usize;
                if count > MAX_PLAYERS {
                    return None;
                }
                for _ in 0..count {
                    s.players.push(PlayerState {
                        id: r.u8()?,
                        name: r.str()?,
                        team: r.u8()?,
                        alive: r.u8()? != 0,
                        health: r.u8()?,
                        kills: r.u16()?,
                        deaths: r.u16()?,
                        life: r.u16()?,
                        attacker: r.u8()?,
                        pos: r.near()?,
                        vel: r.near()?,
                        yaw: r.angle()?,
                        pitch: r.angle()?,
                        weapon: r.u8()?,
                        suit: r.u8()?,
                        hook: r.near_spot()?,
                        pose: r.u8()?,
                        vote: r.u8()?,
                        ping: r.u16()?,
                        kind: r.u8()?,
                    });
                }
                ServerMsg::Snapshot(s)
            }
            4 => ServerMsg::Shot {
                shooter: r.u8()?,
                from: r.v3()?,
                to: r.v3()?,
                silent: r.u8()? != 0,
            },
            5 => ServerMsg::Kill {
                killer: r.u8()?,
                victim: r.u8()?,
                headshot: r.u8()? != 0,
                weapon: r.u8()?,
            },
            6 => ServerMsg::Chat {
                from: r.u8()?,
                text: r.str()?,
            },
            10 => ServerMsg::Pong { stamp: r.u32()? },
            20 => ServerMsg::Plan {
                map: r.u8()?,
                plan: r.bytes()?,
            },
            21 => ServerMsg::Correct {
                life: r.u16()?,
                pos: r.v3()?,
            },
            9 => ServerMsg::Info(ServerInfo {
                nonce: r.u32()?,
                name: r.str()?,
                map: r.u8()?,
                mode: r.u8()?,
                phase: r.u8()?,
                players: r.u8()?,
                bots: r.u8()?,
                max_players: r.u8()?,
            }),
            8 => ServerMsg::Objective {
                event: r.u8()?,
                team: r.u8()?,
                player: r.u8()?,
            },
            7 => ServerMsg::Pickup {
                player: r.u8()?,
                index: r.u8()?,
            },
            11 => ServerMsg::Throw {
                player: r.u8()?,
                kind: r.u8()?,
                pos: r.v3()?,
                vel: r.v3()?,
            },
            12 => ServerMsg::Blast {
                player: r.u8()?,
                kind: r.u8()?,
                pos: r.v3()?,
            },
            13 => ServerMsg::Streak {
                player: r.u8()?,
                reward: r.u8()?,
            },
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// One of every client message, every field set.
    fn sample_client() -> Vec<ClientMsg> {
        vec![
            ClientMsg::Hello {
                name: "ACE".into(),
                token: 0x1234_5678_9abc_def0,
            },
            ClientMsg::State {
                life: 3,
                pos: [1., 2., 3.],
                vel: [0., -1., 0.5],
                yaw: 1.5,
                pitch: -0.2,
                weapon: 4,
                suit: 0x21,
                hook: Some([1., 5., -9.]),
                pose: pose::SLIDE,
            },
            ClientMsg::Shot {
                from: [0.; 3],
                to: [9., 1., -4.],
                silent: true,
            },
            ClientMsg::Hit {
                victim: 2,
                weapon: 3,
                zone: ZONE_HEAD,
                tick: 123_456,
            },
            ClientMsg::Query { nonce: 77 },
            ClientMsg::Ping {
                stamp: 123_456,
                ping: 48,
            },
            ClientMsg::WantPlan { map: 17 },
            ClientMsg::OfferPlan {
                plan: vec![1, 2, 250],
            },
            ClientMsg::Respawn,
            ClientMsg::Fall,
            ClientMsg::Bye,
            ClientMsg::Chat {
                text: "gg all".into(),
            },
            ClientMsg::Vote { option: 2 },
            ClientMsg::Pickup { index: 5 },
            ClientMsg::Throw {
                kind: grenade::KIND_SMOKE,
                yaw: 0.5,
                pitch: -0.2,
            },
        ]
    }
    #[test]
    fn client_messages_round_trip() {
        for m in sample_client() {
            assert_eq!(ClientMsg::decode(&m.encode()), Some(m));
        }
    }
    /// One of every server message, every field set.
    fn sample_server() -> Vec<ServerMsg> {
        let snap = Snapshot {
            tick: 99,
            match_id: 4,
            phase: PHASE_RESULTS,
            remaining: 12.5,
            mode: MODE_TDM,
            map: MAP_SKYREACH,
            sky: sky::FOG,
            team_score: [7, 9],
            supplies: 0b101101,
            vote_options: [
                (MAP_FOUNDRY, MODE_GUN),
                (MAP_SECTOR05, MODE_FFA),
                (MAP_SKYREACH, MODE_TDM),
            ],
            vote_winner: 1,
            flags: [
                FlagState {
                    state: FLAG_CARRIED,
                    carrier: 5,
                    pos: [3., 0., -2.],
                    return_in: 0.,
                },
                FlagState {
                    state: FLAG_DROPPED,
                    carrier: NONE,
                    pos: [-4., 1., 6.],
                    return_in: 11.5,
                },
            ],
            hill: HILL_CONTESTED,
            tags: vec![([1., 0., 1.], 0), ([-7., 2., 3.], 1)],
            royale: Some(royale::RoyaleState {
                seed: 77,
                taken: 1 << 40 | 5,
                zone: royale::Zone::shown([1.5, -2.], 145., [20., -30.], 70., 12.5, 1, true),
                guns: [16; MAX_PLAYERS],
                plates: [50; MAX_PLAYERS],
                places: [3; MAX_PLAYERS],
            }),
            horde: Some(horde::HordeState {
                wave: 5,
                left: 300,
                zombies: vec![
                    horde::ZombieState {
                        id: 32,
                        kind: horde::BRUTE,
                        swing: true,
                        health: 80,
                        feet: [-28.25, 1.5, 0.125],
                        yaw: 64. * TURN,
                    },
                    horde::ZombieState {
                        id: 250,
                        kind: horde::WALKER,
                        swing: false,
                        health: 1,
                        feet: [3., 0., -29.],
                        yaw: 200. * TURN,
                    },
                ],
            }),
            players: vec![PlayerState {
                id: 5,
                name: "NOVA".into(),
                team: 1,
                alive: true,
                health: 64,
                kills: 3,
                deaths: 1,
                life: 2,
                attacker: NONE,
                pos: [1., 0.8984375, -3.],
                vel: [4., 0., 0.],
                yaw: 0.,
                pitch: 0.,
                weapon: 2,
                suit: 0x13,
                hook: None,
                pose: pose::CLIMB | pose::RELOADING,
                vote: 0,
                ping: 37,
                kind: KIND_AWAY,
            }],
        };
        vec![
            ServerMsg::Welcome { id: 3 },
            ServerMsg::Reject {
                reason: "SERVER FULL".into(),
            },
            ServerMsg::Snapshot(snap),
            ServerMsg::Shot {
                shooter: 1,
                from: [0.; 3],
                to: [1.; 3],
                silent: true,
            },
            ServerMsg::Kill {
                killer: 1,
                victim: 0,
                headshot: true,
                weapon: 2,
            },
            ServerMsg::Throw {
                player: 1,
                kind: grenade::KIND_FRAG,
                pos: [1., 1.5, 2.],
                vel: [0., 4., -14.],
            },
            ServerMsg::Blast {
                player: 1,
                kind: grenade::KIND_SMOKE,
                pos: [3., 0.1, -6.],
            },
            ServerMsg::Streak {
                player: 2,
                reward: combat::STREAK_ARMOUR,
            },
            ServerMsg::Chat {
                from: 2,
                text: "nice shot".into(),
            },
            ServerMsg::Pickup {
                player: 3,
                index: 1,
            },
            ServerMsg::Objective {
                event: EV_FLAG_CAPTURED,
                team: 1,
                player: 4,
            },
            ServerMsg::Pong { stamp: 99 },
            ServerMsg::Plan {
                map: 18,
                plan: vec![9; 300],
            },
            ServerMsg::Correct {
                life: 4,
                pos: [1., 2.5, -3.],
            },
            ServerMsg::Info(ServerInfo {
                nonce: 5,
                name: "BEN'S ARENA".into(),
                map: MAP_TIMBERLINE,
                mode: MODE_KOTH,
                phase: PHASE_PLAYING,
                players: 2,
                bots: 2,
                max_players: 6,
            }),
        ]
    }
    #[test]
    fn server_messages_round_trip() {
        // The reply never outgrows the query, even with the longest name.
        let reply = ServerMsg::Info(ServerInfo {
            name: "X".repeat(SERVER_NAME_LEN),
            ..Default::default()
        });
        assert!(reply.encode().len() <= QUERY_BYTES);
        assert_eq!(clean_server_name("  ben's <arena>  "), "BEN'S ARENA");
        assert_eq!(clean_server_name(""), "FIVEPLAY SERVER");
        for m in sample_server() {
            assert_eq!(ServerMsg::decode(&m.encode()), Some(m));
        }
    }
    /// The bytes of every sample message, hashed (FNV-1a, so it is the same
    /// on every machine and Rust version).
    fn fingerprint() -> u64 {
        let mut bytes = Vec::new();
        for m in sample_client() {
            bytes.extend(m.encode());
        }
        for m in sample_server() {
            bytes.extend(m.encode());
        }
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)
        })
    }
    /// The wire layout of each released protocol version. Released games and
    /// servers check only the version number, so changing how any message is
    /// written without bumping `VERSION` would let them connect and then
    /// misread each other. When this fails: if the change is wanted, bump
    /// `VERSION` and add a line for it (old lines stay as a record).
    const RELEASED: &[(u8, u64)] = &[
        (7, FINGERPRINT_V7),
        (8, FINGERPRINT_V8),
        (9, FINGERPRINT_V9),
        (10, FINGERPRINT_V10),
    ];
    const FINGERPRINT_V7: u64 = 0x632b_21b8_24ad_374d;
    const FINGERPRINT_V8: u64 = 0x9cae_b04e_a740_80ef;
    const FINGERPRINT_V9: u64 = 0xd85c_a55b_997c_715b;
    const FINGERPRINT_V10: u64 = 0x9a42_69fc_f4d9_d712;
    #[test]
    fn the_wire_layout_matches_the_protocol_version() {
        let now = fingerprint();
        match RELEASED.iter().find(|(v, _)| *v == VERSION) {
            Some((_, known)) => assert_eq!(
                *known,
                now,
                "the message layout changed but VERSION is still {VERSION}: bump VERSION \
                 and record ({}, {now:#018x}) in RELEASED",
                VERSION + 1
            ),
            None => panic!("record ({VERSION}, {now:#018x}) in RELEASED"),
        }
    }
    #[test]
    fn junk_and_truncation_are_rejected() {
        let bytes = ClientMsg::Hit {
            victim: 1,
            weapon: 0,
            zone: 1,
            tick: 9,
        }
        .encode();
        // A query shorter than the padding is ignored.
        let query = ClientMsg::Query { nonce: 1 }.encode();
        assert!(query.len() == QUERY_BYTES);
        assert!(ClientMsg::decode(&query[..40]).is_none());
        assert!(ClientMsg::decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(ClientMsg::decode(b"XX\x01\x05").is_none());
        let mut old = bytes.clone();
        old[2] = VERSION + 1;
        assert!(ClientMsg::decode(&old).is_none());
        assert!(version_mismatch(&old));
        let mut nan = ClientMsg::Shot {
            from: [0.; 3],
            to: [0.; 3],
            silent: false,
        }
        .encode();
        nan[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(ClientMsg::decode(&nan).is_none());
    }
    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  ben<script>  "), "BENSCRIPT");
        assert_eq!(clean_name(""), "PLAYER");
        assert_eq!(clean_name("abcdefghijklmnopqrstuvwxyz").len(), NAME_LEN);
    }
    #[test]
    fn supply_spots_are_symmetric_and_split_by_kind() {
        for map in MAPS {
            let spots: Vec<_> = (0..SUPPLY_COUNT).map(|i| supply_spot(map, i)).collect();
            for s in &spots {
                assert!(spots.contains(&[-s[0], -s[1]]), "{s:?} has no mirror");
            }
        }
        // Every box stands on open floor: clear of all cover on its map
        // (by a box's half width plus a little room to walk up to it).
        for map in MAPS {
            for i in 0..SUPPLY_COUNT {
                let [x, z] = supply_spot(map, i);
                for (centre, size) in arena::spawn_cover(map) {
                    let top = centre[1] + size[1] * 0.5;
                    if top < 0.1 {
                        continue; // floor slabs and stripes
                    }
                    let inside = (x - centre[0]).abs() < size[0] * 0.5 + 0.6
                        && (z - centre[2]).abs() < size[2] * 0.5 + 0.6;
                    assert!(
                        !inside,
                        "map {map} box {i} at {x},{z} is in {centre:?} {size:?}"
                    );
                }
            }
        }
        assert_eq!(supply_kind(0), SUPPLY_HEALTH);
        assert_eq!(supply_kind(1), SUPPLY_HEALTH);
        assert!((2..SUPPLY_COUNT).all(|i| supply_kind(i) == SUPPLY_AMMO));
    }
    #[test]
    fn layouts_keep_spawns_bases_hill_and_supplies_clear() {
        let mut points: Vec<V3> = (0..6).map(spawn_point).collect();
        points.extend([rules::base(0), rules::base(1)]);
        // The offline spawns (free for all, team) and the bots' probe.
        points.extend([[0., 0., 16.], [24., 0., 6.], [20., 0., 25.]]);
        for map in [MAP_TIMBERLINE, MAP_GLACIER, MAP_DOWNTOWN, MAP_METRO] {
            let blocks = arena::spawn_cover(map);
            clear_and_symmetric(&blocks, &points);
        }
    }
    fn clear_and_symmetric(blocks: &[(V3, V3)], points: &[V3]) {
        for (pos, size) in blocks {
            // The floor and the walls around the arena.
            if pos[1] + size[1] * 0.5 < 0.1 || size[0].max(size[2]) > 60. {
                continue;
            }
            for p in points {
                let inside = (p[0] - pos[0]).abs() < size[0] * 0.5 + 0.8
                    && (p[2] - pos[2]).abs() < size[2] * 0.5 + 0.8;
                assert!(!inside, "{p:?} is blocked by {pos:?} {size:?}");
            }
        }
        // Point-symmetric, and the hill stays below King of the Hill's limit.
        for (pos, size) in blocks {
            let mirror = [-pos[0], pos[1], -pos[2]];
            assert!(blocks.iter().any(|(p, s)| *p == mirror && s == size));
        }
        assert!(blocks[6].0[1] + blocks[6].1[1] * 0.5 < rules::HILL_TOP);
    }
    #[test]
    fn chat_is_cleaned() {
        assert_eq!(clean_chat("  hi\tthere\n "), Some("hi there".into()));
        assert_eq!(clean_chat("caf\u{e9} \u{1F600}!"), Some("caf !".into()));
        assert_eq!(clean_chat(" \n\u{7}"), None);
        assert_eq!(clean_chat(&"x".repeat(500)).unwrap().len(), CHAT_LEN);
    }
    #[test]
    fn gun_game_ladder() {
        assert_eq!(gun_weapon(0), 0);
        assert_eq!(gun_weapon(1), 0);
        assert_eq!(gun_weapon(2), 1);
        assert_eq!(gun_weapon(9), 5);
        assert_eq!(gun_weapon(13), 4);
        assert_eq!(gun_weapon(500), 4);
        assert_eq!(score_limit(MODE_GUN), 14);
        assert_eq!(
            [MODE_CTF, MODE_KOTH, MODE_KC].map(score_limit),
            [3, 100, 25]
        );
        assert!(team_mode(MODE_TDM) && team_mode(MODE_KC) && !team_mode(MODE_GUN));
    }
}
