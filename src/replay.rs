//! Replays: while a match runs the last seconds are kept in memory, the
//! player's best kill of the match is cut out of them, and it can be watched
//! again (from behind or through the player's eyes, slowed down around the
//! kill) and saved to a file.
//!
//! A replay is what happened, not a video: where everyone was twenty times a
//! second, the shots, blasts and kills. The game's own soldiers act it out.
use crate::{
    combat::{Bot, FALLEN_TIME},
    files,
    game::*,
    player::{FEET_OFFSET, Player},
    score::{self, COMBATANTS, PLAYER},
    theme::{self, Kind},
    ui::{self, Action, UiState},
    weapons::{Arsenal, WEAPONS},
    world::{ArenaCamera, LoadedMap},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use fiveplay_net::pose;
use std::sync::Mutex;

/// Where replays are kept (see `files`), and how many at most.
const FOLDER: &str = "replays";
const MOST: usize = 24;
/// Seconds between two moments, how much is remembered, and how much of it
/// a replay shows before and after the kill.
const STEP: f32 = 0.05;
const MEMORY: f32 = 16.;
const BEFORE: f32 = 6.;
const AFTER: f32 = 1.8;
/// Kills this close together are one feat.
const CHAIN: f32 = 4.5;

/// One combatant at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Actor {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub speed: Vec2,
    pub weapon: u8,
    pub pose: u8,
    pub alive: bool,
    pub hook: Option<Vec3>,
}
#[derive(Clone, Debug, PartialEq, Default)]
struct Moment {
    time: f32,
    actors: Vec<(u8, Actor)>,
}
/// Something that happened between two moments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shot {
        id: u8,
        from: Vec3,
        to: Vec3,
    },
    Blast {
        kind: u8,
        at: Vec3,
    },
    Kill {
        killer: u8,
        victim: u8,
        weapon: u8,
        headshot: bool,
    },
}
/// Who somebody was: id, team, suit and name.
#[derive(Clone, Debug, PartialEq, Default)]
struct Cast {
    id: u8,
    team: u8,
    suit: u8,
    name: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Clip {
    map: Map,
    mode: Mode,
    /// What the player did, e.g. `DOUBLE KILL  /  SPECTRE  /  43 M`.
    title: String,
    /// When the (last) kill was.
    kill: f32,
    cast: Vec<Cast>,
    moments: Vec<Moment>,
    events: Vec<(f32, Event)>,
}

static HAPPENED: Mutex<Vec<Event>> = Mutex::new(Vec::new());
/// Tells the recorder about something (from wherever it happens).
pub fn note(event: Event) {
    if let Ok(mut list) = HAPPENED.lock()
        && list.len() < 512
    {
        list.push(event);
    }
}
/// Names the weapon of the kill just noted.
pub fn note_weapon(index: usize) {
    if let Ok(mut list) = HAPPENED.lock()
        && let Some(Event::Kill { weapon, .. }) = list.last_mut()
    {
        *weapon = index as u8;
    }
}

/// A replay being watched.
struct View {
    clip: Clip,
    time: f32,
    paused: bool,
    /// Through the player's eyes rather than from behind.
    eyes: bool,
    /// Already in a file.
    saved: bool,
    /// The bot whose soldier plays the player.
    double: Option<usize>,
    /// The menu's choices, put back afterwards.
    before: (Map, Mode, usize),
    fresh: bool,
}
#[derive(Resource, Default)]
pub struct Replays {
    clock: f32,
    since: f32,
    moments: Vec<Moment>,
    events: Vec<(f32, Event)>,
    /// The kill waiting for its aftermath: (score, time, title).
    pending: Option<(f32, f32, String)>,
    best: Option<(f32, Clip)>,
    best_saved: bool,
    /// The match before's, not saved yet: online the next match starts soon.
    last: Option<Clip>,
    view: Option<View>,
    /// Names of the saved ones and what is in them, while their list is open.
    saved: Vec<(String, String)>,
}
impl Replays {
    /// A new match: forget the last one, but for an unsaved best kill.
    pub fn reset(&mut self) {
        let best = self.best.take().filter(|_| !self.best_saved);
        *self = Self {
            last: best.map(|b| b.1).or(self.last.take()),
            ..default()
        };
    }
    /// The best kill that is not in a file yet.
    fn unsaved(&self) -> Option<&Clip> {
        match &self.best {
            Some((_, clip)) => (!self.best_saved).then_some(clip),
            None => self.last.as_ref(),
        }
    }
    /// What the best kill of the match was, if there was one.
    pub fn best(&self) -> Option<(&str, bool)> {
        self.best
            .as_ref()
            .map(|(_, clip)| (clip.title.as_str(), self.best_saved))
    }
    pub fn refresh(&mut self) {
        self.saved = files::list(FOLDER)
            .into_iter()
            .map(|name| {
                let text = files::read(FOLDER, &name).unwrap_or_default();
                let title = text.lines().take(5).find_map(|l| l.strip_prefix("title "));
                let title = title.unwrap_or_default().chars().take(60).collect();
                (name, title)
            })
            .collect();
    }
    pub fn watch_best(&mut self, session: &mut Session, selected: usize) {
        if let Some(clip) = self.best.as_ref().map(|b| &b.1).or(self.last.as_ref()) {
            let clip = clip.clone();
            let saved = self.unsaved().is_none();
            self.watch(clip, saved, session, selected);
        }
    }
    pub fn watch_saved(&mut self, index: usize, session: &mut Session, selected: usize) {
        let clip = self
            .saved
            .get(index)
            .and_then(|(name, _)| files::read(FOLDER, name))
            .and_then(|text| Clip::parse(&text));
        match clip {
            Some(clip) => self.watch(clip, true, session, selected),
            None => warn!("That replay cannot be read"),
        }
    }
    fn watch(&mut self, clip: Clip, saved: bool, session: &mut Session, selected: usize) {
        let taken = |bot: usize| clip.cast.iter().any(|c| c.id as usize == bot + 1);
        let double = (0..COMBATANTS - 1).rev().find(|&bot| !taken(bot));
        let before = (session.map, session.mode, selected);
        session.map = clip.map;
        session.mode = clip.mode;
        session.replay_from = session.screen;
        session.screen = Screen::Replay;
        self.view = Some(View {
            clip,
            time: 0.,
            paused: false,
            eyes: double.is_none(),
            saved,
            double,
            before,
            fresh: true,
        });
    }
    /// Saves the one being watched, or else the best of the match.
    pub fn save(&mut self) {
        let watched = self.view.is_some();
        let clip = match (&self.view, &self.best) {
            (Some(view), _) if !view.saved => &view.clip,
            (None, Some((_, clip))) if !self.best_saved => clip,
            _ => return,
        };
        if files::list(FOLDER).len() >= MOST {
            warn!("No room for more than {MOST} replays");
            return;
        }
        let name = files::free_name(FOLDER, clip.map.name());
        let own = self.best.as_ref().is_some_and(|(_, best)| best == clip);
        if !files::write(FOLDER, &name, &clip.write()) {
            warn!("Could not save the replay");
            return;
        }
        info!("Saved replay {name}");
        let last = self.last.as_ref().is_some_and(|last| last == clip);
        self.best_saved |= !watched || own;
        if last {
            self.last = None;
        }
        if let Some(view) = &mut self.view {
            view.saved = true;
        }
    }
    pub fn delete(&mut self, index: usize) {
        if let Some((name, _)) = self.saved.get(index) {
            files::delete(FOLDER, name);
        }
        self.refresh();
    }
    pub fn toggle_pause(&mut self) {
        if let Some(view) = &mut self.view {
            view.paused = !view.paused;
        }
    }
    pub fn toggle_eyes(&mut self) {
        if let Some(view) = &mut self.view {
            view.eyes = !view.eyes || view.double.is_none();
        }
    }
    /// The weapon in the player's hands is shown in first person.
    pub fn through_eyes(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.eyes)
    }
    /// Weighs a kill by the player, given what came before it.
    fn weigh(&self, now: f32, victim: u8, weapon: u8, headshot: bool) -> (f32, String) {
        let last = self.moments.last();
        let find = |id: u8| last.and_then(|m| m.actors.iter().find(|a| a.0 == id));
        let me = find(PLAYER as u8).map(|a| a.1).unwrap_or_default();
        let distance = find(victim).map_or(0., |a| a.1.feet.distance(me.feet));
        let chain = 1 + self
            .events
            .iter()
            .filter(|(t, e)| {
                now - t < CHAIN
                    && matches!(e, Event::Kill { killer, .. } if *killer == PLAYER as u8)
            })
            .count();
        let doing = me.pose & !pose::RELOADING;
        let flying =
            me.hook.is_some() || matches!(doing, pose::AIR | pose::WALL_LEFT | pose::WALL_RIGHT);
        let mut score = 10. + distance.min(60.) * 0.25 + (chain - 1) as f32 * 14.;
        score += if headshot { 6. } else { 0. };
        score += if flying { 7. } else { 0. };
        score += match weapon as usize {
            crate::weapons::CROSSBOW | crate::weapons::SHIELD => 6.,
            w if w >= WEAPONS.len() => 5.,
            _ => 0.,
        };
        let feat = match chain {
            1 if headshot => "HEADSHOT",
            1 => "ELIMINATED",
            2 => "DOUBLE KILL",
            3 => "TRIPLE KILL",
            _ => "MULTI KILL",
        };
        let with = ui::weapon_short(weapon as usize);
        (score, format!("{feat}  /  {with}  /  {distance:.0} M"))
    }
    /// Cuts the pending kill out of the memory if it beats the best so far.
    fn cut(&mut self, session: &Session, suits: &[(u8, u8)]) {
        let Some((score, kill, title)) = self.pending.take() else {
            return;
        };
        if self.best.as_ref().is_some_and(|b| b.0 >= score) {
            return;
        }
        let from = (kill - BEFORE).max(self.moments.first().map_or(0., |m| m.time));
        let to = kill + AFTER;
        let moments: Vec<Moment> = self
            .moments
            .iter()
            .filter(|m| m.time >= from && m.time <= to)
            .map(|m| Moment {
                time: m.time - from,
                actors: m.actors.clone(),
            })
            .collect();
        let mut ids: Vec<u8> = moments
            .iter()
            .flat_map(|m| m.actors.iter().map(|a| a.0))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let cast = ids
            .iter()
            .map(|&id| Cast {
                id,
                team: score::team(id as usize) as u8,
                suit: suits.iter().find(|s| s.0 == id).map_or(0, |s| s.1),
                name: score::name(id as usize),
            })
            .collect();
        let events = self
            .events
            .iter()
            .filter(|(t, _)| *t >= from && *t <= to)
            .map(|(t, e)| (t - from, *e))
            .collect();
        self.best = Some((
            score,
            Clip {
                map: session.map,
                mode: session.mode,
                title,
                kill: kill - from,
                cast,
                moments,
                events,
            },
        ));
        self.best_saved = false;
    }
}

impl Clip {
    fn length(&self) -> f32 {
        self.moments.last().map_or(0., |m| m.time)
    }
    /// Somebody at `time`, between the two moments around it.
    fn actor(&self, id: u8, time: f32) -> Option<Actor> {
        let next = self.moments.partition_point(|m| m.time <= time);
        let at = |i: usize| {
            let m = self.moments.get(i)?;
            Some((m.time, m.actors.iter().find(|a| a.0 == id)?.1))
        };
        let before = next.checked_sub(1).and_then(at);
        match (before, at(next)) {
            // A respawn is a jump, not a slide across the map.
            (Some((ta, a)), Some((tb, b)))
                if a.alive == b.alive && a.feet.distance(b.feet) < 4. =>
            {
                let k = ((time - ta) / (tb - ta)).clamp(0., 1.);
                let turn = (b.yaw - a.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                Some(Actor {
                    feet: a.feet.lerp(b.feet, k),
                    yaw: a.yaw + turn * k,
                    pitch: a.pitch.lerp(b.pitch, k),
                    speed: a.speed.lerp(b.speed, k),
                    ..a
                })
            }
            (Some((_, a)), _) => Some(a),
            (None, b) => b.map(|b| b.1),
        }
    }
    /// The file: a line per moment, in centimetres and hundredths of a radian.
    fn write(&self) -> String {
        use std::fmt::Write;
        let map = match self.map {
            Map::Custom(id) => {
                let plan = fiveplay_net::plan::get(id).unwrap_or_default();
                format!("plan {}", plan.code())
            }
            map => format!("map {}", map.key()),
        };
        let mut out = format!(
            "fiveplay-replay 1\n{map}\nmode {}\ntitle {}\nkill {:.2}\n",
            self.mode.key(),
            self.title,
            self.kill
        );
        let cm = |v: f32| (v * 100.).round() as i32;
        for c in &self.cast {
            let _ = writeln!(out, "who {} {} {} {}", c.id, c.team, c.suit, c.name);
        }
        for m in &self.moments {
            let _ = write!(out, "at {:.2}", m.time);
            for (id, a) in &m.actors {
                let turn = a.yaw.rem_euclid(std::f32::consts::TAU);
                let _ = write!(
                    out,
                    " {id},{},{},{},{},{},{},{},{},{},{}",
                    cm(a.feet.x),
                    cm(a.feet.y),
                    cm(a.feet.z),
                    cm(turn),
                    cm(a.pitch),
                    cm(a.speed.x),
                    cm(a.speed.y),
                    a.weapon,
                    a.pose,
                    a.alive as u8
                );
                if let Some(h) = a.hook {
                    let _ = write!(out, ",{},{},{}", cm(h.x), cm(h.y), cm(h.z));
                }
            }
            out.push('\n');
        }
        let place = |v: Vec3| format!("{} {} {}", cm(v.x), cm(v.y), cm(v.z));
        for (t, event) in &self.events {
            let _ = match event {
                Event::Shot { id, from, to } => {
                    writeln!(out, "shot {t:.2} {id} {} {}", place(*from), place(*to))
                }
                Event::Blast { kind, at } => writeln!(out, "blast {t:.2} {kind} {}", place(*at)),
                Event::Kill {
                    killer,
                    victim,
                    weapon,
                    headshot,
                } => writeln!(
                    out,
                    "dead {t:.2} {killer} {victim} {weapon} {}",
                    *headshot as u8
                ),
            };
        }
        out
    }
    /// Reads a file back; `None` if it is not a replay this game can show.
    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.trim() != "fiveplay-replay 1" {
            return None;
        }
        let mut clip = Self::default();
        let metres = |v: &str| v.parse::<i32>().ok().map(|v| v as f32 / 100.);
        let known = |id: u8| ((id as usize) < COMBATANTS).then_some(id);
        for line in lines {
            let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
            let words: Vec<&str> = rest.split(' ').collect();
            let whole = |i: usize| words.get(i)?.parse::<u8>().ok();
            let time = || {
                words
                    .first()?
                    .parse::<f32>()
                    .ok()
                    .filter(|t| (0. ..600.).contains(t))
            };
            let place = |i: usize| {
                Some(Vec3::new(
                    metres(words.get(i)?)?,
                    metres(words.get(i + 1)?)?,
                    metres(words.get(i + 2)?)?,
                ))
            };
            match what {
                "map" => clip.map = Map::from_key(rest)?,
                // A player-made map comes along in the file.
                "plan" => {
                    let plan = fiveplay_net::plan::Plan::from_code(rest)?;
                    clip.map = Map::Custom(fiveplay_net::plan::install(&plan));
                }
                "mode" => clip.mode = Mode::from_key(rest)?,
                "title" => clip.title = rest.chars().take(60).collect(),
                "kill" => clip.kill = time()?,
                "who" => clip.cast.push(Cast {
                    id: known(whole(0)?)?,
                    team: whole(1)?.min(1),
                    suit: whole(2)?,
                    name: words.get(3..)?.join(" ").chars().take(20).collect(),
                }),
                "at" => {
                    let mut actors = Vec::new();
                    for word in &words[1..] {
                        let v: Vec<&str> = word.split(',').collect();
                        if v.len() < 11 {
                            return None;
                        }
                        let spot = |i: usize| {
                            Some(Vec3::new(
                                metres(v[i])?,
                                metres(v[i + 1])?,
                                metres(v[i + 2])?,
                            ))
                        };
                        actors.push((
                            known(v[0].parse().ok()?)?,
                            Actor {
                                feet: spot(1)?,
                                yaw: metres(v[4])?,
                                pitch: metres(v[5])?,
                                speed: Vec2::new(metres(v[6])?, metres(v[7])?),
                                weapon: v[8]
                                    .parse::<u8>()
                                    .ok()
                                    .filter(|w| (*w as usize) < WEAPONS.len())?,
                                pose: v[9].parse().ok()?,
                                alive: v[10] == "1",
                                hook: if v.len() >= 14 { Some(spot(11)?) } else { None },
                            },
                        ));
                    }
                    let time = time()?;
                    if clip.moments.last().is_some_and(|m| m.time > time) {
                        return None;
                    }
                    clip.moments.push(Moment { time, actors });
                }
                "shot" => clip.events.push((
                    time()?,
                    Event::Shot {
                        id: known(whole(1)?)?,
                        from: place(2)?,
                        to: place(5)?,
                    },
                )),
                "blast" => clip.events.push((
                    time()?,
                    Event::Blast {
                        kind: whole(1)?.min(3),
                        at: place(2)?,
                    },
                )),
                "dead" => clip.events.push((
                    time()?,
                    Event::Kill {
                        killer: known(whole(1)?)?,
                        victim: known(whole(2)?)?,
                        weapon: whole(3)?,
                        headshot: whole(4)? != 0,
                    },
                )),
                _ => {}
            }
        }
        (clip.moments.len() > 1).then_some(clip)
    }
}

/// Remembers the match while it runs, and cuts out the best kill.
pub fn record(
    time: Res<Time>,
    session: Res<Session>,
    net: Res<crate::net::Net>,
    arsenal: Res<Arsenal>,
    mut replays: ResMut<Replays>,
    player: Single<(&Player, &Transform)>,
    bots: Query<(&Bot, &Transform)>,
) {
    let happened = HAPPENED
        .lock()
        .map(|mut list| std::mem::take(&mut *list))
        .unwrap_or_default();
    // Menus over a running online match do not stop it.
    let running = matches!(session.screen, Screen::Playing | Screen::Dead)
        || (net.online() && match_paused(&session));
    let over = session.screen == Screen::Results;
    if session.mode == Mode::Range || !(running || over) {
        return;
    }
    let r = &mut *replays;
    if over && r.pending.is_none() {
        return;
    }
    r.clock += time.delta_secs();
    let now = r.clock;
    let suits: Vec<(u8, u8)> = bots
        .iter()
        .map(|(b, _)| {
            let suit = if net.active() {
                b.suit
            } else {
                crate::suits::Suit::of_bot(b.index).to_byte()
            };
            (b.id() as u8, suit)
        })
        .chain([(PLAYER as u8, arsenal.suit.to_byte())])
        .collect();
    for event in happened {
        if let Event::Kill {
            killer,
            victim,
            weapon,
            headshot,
        } = event
            && killer as usize == PLAYER
            && victim as usize != PLAYER
            && running
        {
            let (score, title) = r.weigh(now, victim, weapon, headshot);
            // A better one so soon after takes its place: it is the same
            // feat, or outshines it.
            if r.pending.as_ref().is_none_or(|p| p.0 <= score) {
                r.pending = Some((score, now, title));
            }
        }
        r.events.push((now, event));
    }
    r.since += time.delta_secs();
    if r.since >= STEP && running {
        r.since %= STEP;
        let (p, tr) = *player;
        let mut actors = vec![(
            PLAYER as u8,
            Actor {
                feet: tr.translation - Vec3::Y * FEET_OFFSET,
                yaw: p.yaw,
                pitch: p.pitch,
                speed: Vec2::new(p.velocity.x, p.velocity.z),
                weapon: arsenal.selected as u8,
                pose: p.pose(arsenal.reload > 0.),
                alive: p.health > 0.,
                hook: p.hook.map(|h| h.at),
            },
        )];
        for (bot, tr) in &bots {
            // Out of the match, or long dead.
            if bot.health <= 0. && bot.fallen <= 0. {
                continue;
            }
            actors.push((
                bot.id() as u8,
                Actor {
                    feet: tr.translation,
                    yaw: bot.yaw,
                    pitch: bot.aim_pitch,
                    speed: Vec2::new(bot.velocity.x, bot.velocity.z),
                    weapon: bot.weapon as u8,
                    pose: if bot.climb.is_some() {
                        pose::CLIMB
                    } else {
                        bot.pose
                    },
                    alive: bot.health > 0.,
                    hook: bot.hook,
                },
            ));
        }
        r.moments.push(Moment { time: now, actors });
        let old = now - MEMORY;
        let gone = r.moments.partition_point(|m| m.time < old);
        // In batches: taking one off the front moves all the rest.
        if gone > 40 {
            r.moments.drain(..gone);
            r.events.retain(|e| e.0 >= old);
        }
    }
    if r.pending
        .as_ref()
        .is_some_and(|p| now - p.1 > AFTER || over)
    {
        r.cut(&session, &suits);
    }
}

/// Runs the replay being watched: the bots' soldiers act it out.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    (time, keys, settings, loaded, net, models): (
        Res<Time>,
        Res<ButtonInput<KeyCode>>,
        Res<Settings>,
        Res<LoadedMap>,
        Res<crate::net::Net>,
        Res<crate::models::Models>,
    ),
    mut session: ResMut<Session>,
    mut replays: ResMut<Replays>,
    mut arsenal: ResMut<Arsenal>,
    mut state: ResMut<UiState>,
    mut grenades: ResMut<crate::grenades::Grenades>,
    mut bots: Query<(&mut Bot, &mut Transform, &mut Visibility), Without<ArenaCamera>>,
    mut player: Single<&mut Player>,
    mut camera: Single<(&mut Transform, &mut Projection), With<ArenaCamera>>,
    spatial: SpatialQuery,
    (mut meshes, teams): (ResMut<Assets<Mesh>>, Res<crate::colours::TeamMaterials>),
) {
    if session.screen != Screen::Replay {
        // Left, or thrown out by the next online match: tidy up.
        if let Some(view) = replays.view.take() {
            arsenal.selected = view.before.2;
            if !net.active() {
                (session.map, session.mode) = (view.before.0, view.before.1);
                score::set_roster(None);
            }
            for (mut bot, _, mut visibility) in &mut bots {
                bot.pose = 0;
                bot.hook = None;
                if !net.active() {
                    bot.weapon = 0;
                    bot.bench();
                    *visibility = Visibility::Hidden;
                }
            }
        }
        return;
    }
    let Some(view) = &mut replays.view else {
        session.screen = Screen::Menu;
        return;
    };
    if loaded.0 != Some(view.clip.map) {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        view.paused = !view.paused;
        state.0 = Screen::Loading;
    }
    if keys.just_pressed(KeyCode::KeyV) && view.double.is_some() {
        view.eyes = !view.eyes;
        state.0 = Screen::Loading;
    }
    let dt = time.delta_secs().min(0.05);
    let length = view.clip.length();
    // Slow motion around the kill.
    let near = (view.time - view.clip.kill).abs();
    let speed = if near < 0.5 { 0.35 } else { 1. };
    let step = if view.paused { 0. } else { dt * speed };
    let was = if view.fresh { -1. } else { view.time };
    view.time += step;
    if view.time > length + 0.8 {
        // Once more from the start.
        view.time = 0.;
        view.fresh = true;
        return;
    }
    let clip = &view.clip;
    let now = view.time;

    // Names and colours are the replay's own.
    let mut roster = score::Roster {
        names: std::array::from_fn(|_| "-".to_string()),
        teams: [score::RED; COMBATANTS],
        tags: default(),
    };
    for c in &clip.cast {
        roster.names[c.id as usize] = c.name.clone();
        roster.teams[c.id as usize] = c.team as usize;
    }
    if let Some(double) = view.double {
        roster.teams[double + 1] = roster.teams[PLAYER];
    }
    let my_team = roster.teams[PLAYER];
    score::set_roster(Some(roster));

    let me = clip.actor(PLAYER as u8, now).unwrap_or_default();
    for (mut bot, mut tr, mut visibility) in &mut bots {
        let id = if view.double == Some(bot.index) {
            if view.eyes { None } else { Some(PLAYER as u8) }
        } else {
            Some(bot.id() as u8)
        };
        let actor = id.and_then(|id| Some((id, clip.actor(id, now)?)));
        // Someone who is no longer in the moment has gone.
        let there = id.is_some_and(|id| {
            let i = clip.moments.partition_point(|m| m.time <= now);
            clip.moments
                .get(i.max(1) - 1)
                .is_some_and(|m| m.actors.iter().any(|a| a.0 == id))
        });
        bot.kick = (bot.kick - dt).max(0.);
        bot.cooldown = 9.;
        let Some((id, a)) = actor.filter(|_| there) else {
            bot.health = 0.;
            bot.fallen = 0.;
            bot.hook = None;
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        if !a.alive && (bot.health > 0. || view.fresh) {
            bot.fallen = FALLEN_TIME;
        }
        bot.fallen = (bot.fallen - step).max(0.);
        bot.health = if a.alive { 100. } else { 0. };
        bot.climb = None;
        bot.team = if id as usize == PLAYER {
            my_team
        } else {
            score::team(id as usize)
        };
        bot.suit = clip.cast.iter().find(|c| c.id == id).map_or(0, |c| c.suit);
        bot.weapon = a.weapon as usize;
        bot.pose = a.pose;
        bot.hook = a.hook;
        bot.yaw = a.yaw;
        bot.aim_pitch = a.pitch;
        bot.velocity = Vec3::new(a.speed.x, 0., a.speed.y);
        tr.translation = a.feet;
        tr.rotation = Quat::from_rotation_y(a.yaw);
        visibility.set_if_neq(Visibility::Inherited);
        for (t, event) in &clip.events {
            if let Event::Shot { id: shooter, .. } = event
                && *shooter == id
                && *t > was
                && *t <= now
            {
                bot.kick = 0.15;
            }
        }
    }
    for (t, event) in &clip.events {
        if *t <= was || *t > now {
            continue;
        }
        match *event {
            Event::Shot { id, from, to } => {
                let actor = clip.actor(id, now).unwrap_or_default();
                let weapon = actor.weapon as usize;
                if id as usize == PLAYER {
                    arsenal.kick = 1.;
                }
                let dir = (to - from).normalize_or(Vec3::NEG_Z);
                crate::audio::play_at(&mut commands, &settings, from, (0.9, 45., 0.15), move |b| {
                    b.shots[weapon].clone()
                });
                if weapon == crate::weapons::CROSSBOW {
                    crate::bolts::spawn(&mut commands, &models, from, dir, false);
                } else if from.distance(to) > 0.1 {
                    commands.spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.02, 0.02, from.distance(to)))),
                        MeshMaterial3d(teams.team[score::team(id as usize)].clone()),
                        Transform::from_translation((from + to) * 0.5).looking_at(to, Vec3::Y),
                        crate::combat::Effect(0.05),
                    ));
                }
            }
            Event::Blast { kind, at } => {
                crate::grenades::burst(&mut commands, &mut grenades, &settings, kind, at);
            }
            Event::Kill { killer, .. } => {
                if killer as usize == PLAYER {
                    crate::feedback::kill_sound(&mut commands, &settings);
                }
            }
        }
    }

    // The camera: the player's eyes, or behind the player's shoulder.
    let (cam, projection) = &mut *camera;
    let look = Quat::from_euler(EulerRot::YXZ, me.yaw, me.pitch, 0.);
    let low = matches!(me.pose & !pose::RELOADING, pose::CROUCH | pose::SLIDE);
    let eye = me.feet + Vec3::Y * (FEET_OFFSET + if low { 0.22 } else { 0.65 });
    if view.eyes {
        arsenal.selected = me.weapon as usize;
        player.yaw = me.yaw;
        player.pitch = me.pitch;
        player.velocity = Vec3::new(me.speed.x, 0., me.speed.y);
        player.grounded = me.pose & !pose::RELOADING != pose::AIR;
        cam.translation = eye;
        cam.rotation = look;
    } else {
        let offset = look * Vec3::new(0.75, 0.55, 3.1);
        let wall = Dir3::new(offset).ok().and_then(|dir| {
            let filter = SpatialQueryFilter::default();
            spatial.cast_ray(eye, dir, offset.length(), true, &filter)
        });
        let reach = wall.map_or(1., |hit| {
            ((hit.distance - 0.3) / offset.length()).clamp(0.1, 1.)
        });
        let ease = if view.fresh {
            1.
        } else {
            1. - (-10. * dt).exp()
        };
        cam.translation = cam.translation.lerp(eye + offset * reach, ease);
        cam.rotation = cam.rotation.slerp(look, ease);
    }
    if let Projection::Perspective(p) = &mut **projection {
        p.fov = settings.fov.to_radians();
    }
    view.fresh = false;
}

/// The bar under a replay that fills as it plays.
#[derive(Component)]
pub struct Bar;
pub fn progress(replays: Res<Replays>, mut bars: Query<&mut Node, With<Bar>>) {
    if let Some(view) = &replays.view {
        for mut bar in &mut bars {
            bar.width = percent((view.time / view.clip.length().max(0.1) * 100.).min(100.));
        }
    }
}

/// The controls while watching.
pub fn watching(root: &mut ChildSpawnerCommands, replays: &Replays) {
    let Some(view) = &replays.view else {
        return;
    };
    root.spawn(Node {
        flex_grow: 1.,
        ..default()
    });
    root.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            padding: UiRect::all(px(20)),
            border: UiRect::all(px(1)),
            align_self: AlignSelf::Center,
            width: px(980),
            ..default()
        },
        BackgroundColor(theme::SURFACE.with_alpha(0.9)),
        BorderColor::all(theme::BORDER),
    ))
    .with_children(|p| {
        ui::kicker(
            p,
            &format!("REPLAY  /  {}", view.clip.map.name()),
            theme::ONLINE_TEXT,
        );
        ui::text(p, &view.clip.title, 24., theme::TEXT);
        p.spawn((
            Node {
                width: percent(100),
                height: px(4),
                ..default()
            },
            BackgroundColor(theme::BORDER),
        ))
        .with_children(|track| {
            track.spawn((
                Bar,
                Node {
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(theme::BRAND),
            ));
        });
        p.spawn(Node {
            column_gap: px(10),
            ..default()
        })
        .with_children(|row| {
            let mut add = |title: &str, action, kind| {
                ui::cell(row, Val::Auto, |p| {
                    ui::flat_button(p, title, action, kind, 46., 14.);
                });
            };
            add(
                if view.paused { "PLAY" } else { "PAUSE" },
                Action::ReplayPause,
                Kind::Secondary,
            );
            if view.double.is_some() {
                add(
                    if view.eyes {
                        "FROM BEHIND"
                    } else {
                        "FIRST PERSON"
                    },
                    Action::ReplayEyes,
                    Kind::Secondary,
                );
            }
            if view.saved {
                add("SAVED", Action::SaveReplay, Kind::Secondary);
            } else {
                add("SAVE REPLAY", Action::SaveReplay, Kind::Primary);
            }
            add("BACK", Action::Back, Kind::Secondary);
        });
    });
}

/// The list of saved replays.
pub fn list(root: &mut ChildSpawnerCommands, replays: &Replays) {
    root.spawn(Node {
        flex_grow: 1.,
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::FlexStart,
        column_gap: px(16),
        row_gap: px(10),
        padding: UiRect::top(px(20)),
        ..default()
    })
    .with_children(|p| {
        if let Some(clip) = replays.unsaved() {
            p.spawn(Node {
                width: percent(100),
                ..default()
            })
            .with_children(|row| {
                ui::cell(row, px(1176), |p| {
                    let line = format!("YOUR BEST KILL  /  {}", clip.title);
                    ui::flat_button(p, &line, Action::WatchBest, Kind::Primary, 48., 14.);
                });
            });
        } else if replays.saved.is_empty() {
            ui::body(
                p,
                "No replays yet. After a match, save your best kill from the results.",
                17.,
                theme::TEXT_MUTED,
            );
        }
        for (i, (name, title)) in replays.saved.iter().enumerate() {
            p.spawn(Node {
                width: px(580),
                column_gap: px(8),
                ..default()
            })
            .with_children(|row| {
                ui::cell(row, Val::Auto, |p| {
                    let line = format!("{name}  /  {title}");
                    ui::flat_button(p, &line, Action::WatchReplay(i), Kind::Secondary, 48., 14.);
                });
                ui::cell(row, px(120), |p| {
                    ui::flat_button(p, "DELETE", Action::DeleteReplay(i), Kind::Danger, 48., 13.);
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn moment(time: f32, x: f32) -> Moment {
        let actor = |x: f32, alive| Actor {
            feet: Vec3::new(x, 0., -3.25),
            yaw: 1.5,
            pitch: -0.2,
            speed: Vec2::new(5.5, 0.),
            weapon: 7,
            pose: pose::AIR,
            alive,
            hook: alive.then_some(Vec3::new(1., 6., 2.5)),
        };
        Moment {
            time,
            actors: vec![(0, actor(x, true)), (3, actor(20., time < 7.))],
        }
    }
    #[test]
    fn the_best_kill_is_cut_out_and_survives_the_file() {
        let mut r = Replays::default();
        for i in 0..200 {
            let t = i as f32 * STEP;
            r.moments.push(moment(t, i as f32 * 0.25));
        }
        r.clock = 10.;
        r.events = vec![
            (
                0.2,
                Event::Blast {
                    kind: 1,
                    at: Vec3::Y,
                },
            ),
            (
                6.9,
                Event::Shot {
                    id: 0,
                    from: Vec3::Y,
                    to: Vec3::new(20., 1., -3.),
                },
            ),
        ];
        let (plain, _) = r.weigh(7., 3, 0, false);
        let (head, title) = r.weigh(7., 3, 7, true);
        assert!(head > plain && title.contains("HEADSHOT"), "{title}");
        let kill = Event::Kill {
            killer: 0,
            victim: 3,
            weapon: 7,
            headshot: true,
        };
        r.events.push((7., kill));
        // A second one soon after counts for more.
        let (double, title) = r.weigh(8., 3, 0, false);
        assert!(double > head && title.contains("DOUBLE"));
        r.pending = Some((head, 7., "HEADSHOT".into()));
        let session = Session {
            map: Map::Metro,
            ..default()
        };
        r.cut(&session, &[(0, 9)]);
        let clip = r.best.as_ref().unwrap().1.clone();
        assert!((clip.kill - BEFORE).abs() < 0.01 && clip.events.len() == 2);
        assert!((clip.length() - BEFORE - AFTER).abs() < 0.06);
        assert_eq!(clip.cast[0].suit, 9);
        // Halfway between two moments.
        let a = clip.actor(0, 1.025).unwrap();
        assert!((a.feet.x - (20. + 20.5) * 0.25).abs() < 0.02, "{a:?}");
        // The file holds the same, to the centimetre.
        let read = Clip::parse(&clip.write()).unwrap();
        assert_eq!(
            (read.map, read.cast.clone()),
            (Map::Metro, clip.cast.clone())
        );
        assert_eq!(read.events.len(), 2);
        assert_eq!(read.moments.len(), clip.moments.len());
        let (x, y) = (read.actor(0, 3.).unwrap(), clip.actor(0, 3.).unwrap());
        assert!(x.feet.distance(y.feet) < 0.03 && x.hook == y.hook);
        // A worse kill does not replace it.
        r.pending = Some((1., 9., "ELIMINATED".into()));
        r.cut(&session, &[]);
        assert_eq!(r.best().unwrap().0, "HEADSHOT");
    }
    #[test]
    fn broken_files_are_refused() {
        for text in [
            "",
            "hello",
            "fiveplay-replay 2\nmap metro",
            "fiveplay-replay 1\nmap nowhere",
            "fiveplay-replay 1\nmap metro\nat 0 99,0,0,0,0,0,0,0,0,0,1",
            "fiveplay-replay 1\nmap metro\nat 0 1,2,3",
            "fiveplay-replay 1\nmap metro\nshot 1 0 1 2",
            "fiveplay-replay 1\nmap metro\nat 0 1,0,0,0,0,0,0,0,200,0,1",
        ] {
            assert!(Clip::parse(text).is_none(), "{text}");
        }
    }
}
