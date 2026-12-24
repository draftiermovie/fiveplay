//! Battle royale on the server: the drop, loot, armour, the zone and who is
//! left. The rules themselves are in `fiveplay_net::royale`.
use crate::{game::Game, objective::feet};
use fiveplay_net::{haven::haven, royale::*, *};

pub(crate) struct Royale {
    pub seed: u32,
    pub taken: u64,
    pub zone: Zone,
    pub guns: [u16; MAX_PLAYERS],
    pub plates: [f32; MAX_PLAYERS],
    pub places: [u8; MAX_PLAYERS],
    /// The most that were alive at once: a match needs two.
    entrants: usize,
    /// Seconds only bots have been left.
    bots_left: f32,
}
impl Royale {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            taken: 0,
            zone: Zone::new(seed),
            guns: [0; MAX_PLAYERS],
            plates: [0.; MAX_PLAYERS],
            places: [0; MAX_PLAYERS],
            entrants: 0,
            bots_left: 0.,
        }
    }
    pub fn state(&self) -> RoyaleState {
        RoyaleState {
            seed: self.seed,
            taken: self.taken,
            zone: self.zone,
            guns: self.guns,
            plates: self.plates.map(|p| p.ceil() as u8),
            places: self.places,
        }
    }
    pub fn has(&self, id: usize, gun: u8) -> bool {
        self.guns[id] & (1 << gun) != 0
    }
    /// Whoever comes now can still drop with the others.
    pub fn open(&self) -> bool {
        self.zone.stage == 0 && !self.zone.closing
    }
    /// The best gun bot `id` has, and what a hit with it costs.
    pub fn best_gun(&self, id: usize) -> (u8, f32) {
        const ORDER: [(u8, f32); 6] = [(5, 11.), (6, 11.), (0, 10.), (1, 9.), (2, 14.), (3, 9.)];
        ORDER
            .into_iter()
            .find(|&(gun, _)| self.has(id, gun))
            .unwrap_or((FIRST_GUN as u8, 7.))
    }
}

impl Game {
    pub(crate) fn alive(&self) -> usize {
        self.players.iter().flatten().filter(|p| p.alive).count()
    }
    /// The place of whoever is out now.
    pub(crate) fn royale_out(&mut self, id: usize) {
        let place = self.alive() as u8 + 1;
        if let Some(r) = &mut self.royale {
            r.places[id] = place;
            r.plates[id] = 0.;
        }
    }
    /// Gives player `id` what everyone starts the drop with.
    pub(crate) fn royale_spawn(&mut self, id: usize) {
        let roll = self.random();
        let Some(r) = &mut self.royale else {
            return;
        };
        r.guns[id] = 1 << FIRST_GUN;
        r.plates[id] = 0.;
        r.places[id] = 0;
        let start = drop_point(r.seed, id, MAX_PLAYERS);
        let Some(p) = self.players[id].as_mut() else {
            return;
        };
        p.pos = start;
        p.grenades = [0; grenade::KINDS];
        p.weapon = FIRST_GUN as u8;
        p.pose = pose::GLIDE;
        if p.bot.is_some() {
            // Down to some loot within reach, away from where others land.
            let near: Vec<V3> = haven()
                .loot
                .iter()
                .copied()
                .filter(|l| (l[0] - start[0]).hypot(l[2] - start[2]) < 90.)
                .collect();
            let others: Vec<[f32; 2]> = (0..MAX_PLAYERS)
                .filter(|&i| i != id)
                .filter_map(|i| self.players[i].as_ref()?.bot.as_ref()?.landing)
                .collect();
            let room = |l: &V3| {
                others
                    .iter()
                    .map(|o| (o[0] - l[0]).hypot(o[1] - l[2]))
                    .fold(30., f32::min)
            };
            let landing = (0..12)
                .filter_map(|i| near.get((roll / 7 + i * 5) % near.len().max(1)))
                .max_by(|a, b| room(a).total_cmp(&room(b)))
                .map(|l| [l[0], l[2]]);
            if let Some(brain) = self.players[id].as_mut().and_then(|p| p.bot.as_mut()) {
                brain.landing = landing;
            }
        }
    }
    pub(crate) fn royale_step(&mut self, dt: f32) {
        let Some(mut r) = self.royale.take() else {
            return;
        };
        r.zone.step(dt);
        r.entrants = r.entrants.max(self.alive());
        // Someone who lost connection does not hold the others up.
        let person = self
            .players
            .iter()
            .flatten()
            .any(|p| p.alive && p.addr.is_some());
        r.bots_left = if person { 0. } else { r.bots_left + dt };
        let zone = r.zone;
        self.royale = Some(r);
        for id in 0..MAX_PLAYERS {
            let Some(p) = self.players[id].as_mut().filter(|p| p.alive) else {
                continue;
            };
            if !zone.outside(p.pos[0], p.pos[2]) {
                continue;
            }
            // The zone goes past armour.
            p.health -= zone.damage() * dt;
            p.attacker = NONE;
            if p.health <= 0. {
                self.kill(id, None, false);
            }
        }
    }
    /// One left, or only bots.
    pub(crate) fn royale_over(&self) -> bool {
        self.royale
            .as_ref()
            .is_some_and(|r| r.entrants > 1 && (self.alive() <= 1 || r.bots_left >= BOTS_LEFT))
    }
    /// The match is over: whoever still stands gets the first places.
    pub(crate) fn royale_places(&mut self) {
        let mut left: Vec<(u16, usize)> = (0..MAX_PLAYERS)
            .filter_map(|i| {
                let p = self.players[i].as_ref().filter(|p| p.alive)?;
                Some((p.kills, i))
            })
            .collect();
        left.sort_by_key(|&(kills, id)| (std::cmp::Reverse(kills), id));
        if let Some(r) = &mut self.royale {
            for (place, (_, id)) in left.into_iter().enumerate() {
                r.places[id] = place as u8 + 1;
            }
        }
    }

    /// Would `id` pick up what lies at spot `index`?
    fn wants(&self, id: usize, index: usize) -> bool {
        let (Some(r), Some(p)) = (&self.royale, &self.players[id]) else {
            return false;
        };
        if index >= haven().loot.len() || r.taken & (1 << index) != 0 {
            return false;
        }
        match loot(r.seed, index) {
            MEDKIT => p.health < 100.,
            PLATES => r.plates[id] < PLATES_MAX,
            GRENADES => p.grenades != grenade::CARRY,
            AMMO => p.bot.is_none(),
            // The same gun again is ammo for it; bots never run out.
            gun => p.bot.is_none() || !r.has(id, gun),
        }
    }
    /// Someone takes the loot at spot `index`.
    pub(crate) fn take_loot(&mut self, id: usize, index: usize) {
        if self.phase != PHASE_PLAYING || !self.wants(id, index) {
            return;
        }
        let spot = haven().loot[index];
        let Some(p) = self.players[id].as_mut().filter(|p| p.alive) else {
            return;
        };
        let away = (p.pos[0] - spot[0]).hypot(p.pos[2] - spot[2]);
        if away > SUPPLY_TOUCH + SUPPLY_SLACK || (feet(p.pos)[1] - spot[1]).abs() > 2.5 {
            return;
        }
        let Some(r) = self.royale.as_mut() else {
            return;
        };
        r.taken |= 1 << index;
        match loot(r.seed, index) {
            MEDKIT => p.health = (p.health + SUPPLY_HEAL).min(100.),
            PLATES => r.plates[id] = (r.plates[id] + PLATE).min(PLATES_MAX),
            GRENADES => p.grenades = grenade::CARRY,
            AMMO => {}
            gun => r.guns[id] |= 1 << gun,
        }
        self.broadcast(
            ServerMsg::Pickup {
                player: id as u8,
                index: index as u8,
            },
            None,
        );
    }
    /// A bot takes what it walks over.
    pub(crate) fn bot_loot(&mut self, id: usize) {
        let Some(at) = self.players[id].as_ref().map(|p| feet(p.pos)) else {
            return;
        };
        let near = haven().loot.iter().enumerate().position(|(i, l)| {
            (l[0] - at[0]).hypot(l[2] - at[2]) < SUPPLY_TOUCH
                && (l[1] - at[1]).abs() < 1.
                && self.wants(id, i)
        });
        if let Some(index) = near {
            self.take_loot(id, index);
        }
    }
    /// Where a bot wants to go: into the zone in time, then to loot while it
    /// has little. (place, in a hurry)
    pub(crate) fn royale_goal(&self, id: usize, at: V3) -> Option<([f32; 2], bool)> {
        let r = self.royale.as_ref()?;
        let zone = &r.zone;
        let (dx, dz) = (at[0] - zone.next[0], at[2] - zone.next[1]);
        let away = dx.hypot(dz);
        let late = zone.closing || zone.timer < 14.;
        if zone.outside(at[0], at[2]) || (late && away > zone.next_radius * 0.8) {
            // Not all to the same point: straight into the circle.
            let k = zone.next_radius * 0.6 / away.max(0.1);
            let goal = [zone.next[0] + dx * k, zone.next[1] + dz * k];
            return Some((goal, zone.outside(at[0], at[2])));
        }
        let armed = r.guns[id].count_ones() > 2;
        let hurt = self.players[id].as_ref().is_some_and(|p| p.health < 60.);
        let reach = if armed && !hurt { 9. } else { 45. };
        (0..haven().loot.len())
            .filter(|&i| self.wants(id, i))
            .map(|i| haven().loot[i])
            .filter(|l| !zone.outside(l[0], l[2]))
            .map(|l| ((l[0] - at[0]).hypot(l[2] - at[2]), l))
            .filter(|(d, _)| *d < reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, l)| ([l[0], l[2]], false))
    }
    /// Someone joins a match under way: they take over the place of a bot
    /// that is still in it. Returns its slot, emptied, with where it was.
    pub(crate) fn take_over_bot(&mut self) -> Option<(usize, V3, f32)> {
        let id = (0..MAX_PLAYERS).find(|&i| {
            self.players[i]
                .as_ref()
                .is_some_and(|p| p.alive && p.bot.is_some() && p.held_since.is_none())
        })?;
        let p = self.players[id].take()?;
        self.log.push(format!("{} left", p.name));
        Some((id, p.pos, p.health))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Config;
    use std::net::SocketAddr;

    fn addr(n: u16) -> SocketAddr {
        ([127, 0, 0, 1], 9000 + n).into()
    }
    fn join(g: &mut Game, n: u16) {
        g.handle(
            addr(n),
            ClientMsg::Hello {
                name: format!("P{n}"),
                token: n as u64,
            },
        );
    }
    fn game(bots: usize) -> Game {
        let mut g = Game::new(Config {
            rotation: vec![(MAP_HAVEN, MODE_ROYALE)],
            bots,
            vote: false,
            ..Default::default()
        });
        join(&mut g, 1);
        g.step(1. / 30.);
        g
    }
    fn play(g: &mut Game, seconds: f32) {
        for _ in 0..(seconds * 30.) as usize {
            for n in 1..4 {
                // Keeps them from timing out.
                g.handle(addr(n), ClientMsg::Ping { stamp: 0, ping: 20 });
            }
            g.step(1. / 30.);
            g.outbox.clear();
        }
    }
    fn me(g: &Game) -> usize {
        (0..MAX_PLAYERS)
            .find(|&i| {
                g.players[i]
                    .as_ref()
                    .is_some_and(|p| p.addr == Some(addr(1)))
            })
            .unwrap()
    }

    #[test]
    fn a_match_fills_up_drops_and_ends_with_one_winner() {
        let mut g = game(4);
        assert_eq!(g.count(), MAX_PLAYERS);
        assert!(g.players.iter().flatten().all(|p| p.pos[1] > 40.));
        play(&mut g, 14.);
        let id = me(&g);
        let bots = |g: &Game| -> Vec<V3> {
            (0..MAX_PLAYERS)
                .filter(|i| *i != me(g))
                .filter_map(|i| g.players[i].as_ref())
                .filter(|p| p.alive)
                .map(|p| p.pos)
                .collect()
        };
        assert!(bots(&g).iter().all(|p| p[1] < 6.), "{:?}", bots(&g));
        // They arm themselves, fight, and the zone does the rest.
        play(&mut g, 60.);
        let r = g.royale.as_ref().unwrap();
        let armed = r.guns.iter().filter(|g| g.count_ones() > 1).count();
        assert!(armed >= 5, "{armed} armed");
        assert!(r.taken.count_ones() >= 8);
        let mut time = 74.;
        while g.phase == PHASE_PLAYING && time < 400. {
            play(&mut g, 1.);
            time += 1.;
        }
        assert_eq!(g.phase, PHASE_RESULTS, "still going after {time} s");
        let r = g.royale.as_ref().unwrap();
        let mut places = r.places.to_vec();
        places.sort();
        assert_eq!(places, (1..=16).collect::<Vec<u8>>());
        // Standing still in the sky is no way to win.
        assert!(r.places[id] > 1);
        play(&mut g, 11.);
        assert_eq!(g.phase, PHASE_PLAYING);
        assert_eq!(g.alive(), MAX_PLAYERS);
    }
    /// Bots alone do not finish it off before the zone matters.
    #[test]
    fn most_are_still_in_when_the_zone_moves() {
        let matches: Vec<_> = (0..4)
            .map(|round| {
                std::thread::spawn(move || {
                    let mut g = game(4);
                    for _ in 0..round * 7 {
                        g.random();
                    }
                    g.restart_match(false);
                    let id = me(&g);
                    let mut left = [0; 4];
                    for count in &mut left {
                        for _ in 0..45 {
                            if let Some(p) = g.players[id].as_mut().filter(|p| p.alive) {
                                p.health = 100.;
                            }
                            if g.phase == PHASE_PLAYING {
                                play(&mut g, 1.);
                            }
                        }
                        *count = g.alive();
                    }
                    left
                })
            })
            .collect();
        let left: Vec<[usize; 4]> = matches.into_iter().map(|m| m.join().unwrap()).collect();
        let at = |i: usize| left.iter().map(|l| l[i]).sum::<usize>() / left.len();
        assert!(at(0) >= 10, "{left:?}");
        assert!(at(3) <= 7, "{left:?}");
    }
    #[test]
    fn loot_arms_and_armour_soaks_up_damage() {
        let mut g = game(4);
        let id = me(&g);
        let r = g.royale.as_ref().unwrap();
        let seed = r.seed;
        let find = |kind: fn(u8) -> bool| (0..haven().loot.len()).find(|&i| kind(loot(seed, i)));
        let gun = find(|k| is_gun(k) && k != 8).unwrap();
        let plates = find(|k| k == PLATES).unwrap();
        // Too far away.
        g.take_loot(id, gun);
        assert_eq!(g.royale.as_ref().unwrap().taken, 0);
        for spot in [gun, plates] {
            let [x, y, z] = haven().loot[spot];
            g.players[id].as_mut().unwrap().pos = [x, y + 0.87, z];
            g.handle(addr(1), ClientMsg::Pickup { index: spot as u8 });
        }
        let r = g.royale.as_ref().unwrap();
        assert!(r.has(id, loot(seed, gun)));
        assert_eq!(r.taken.count_ones(), 2);
        assert_eq!(r.plates[id], PLATE);
        let foe = (id + 1) % MAX_PLAYERS;
        g.damage(id, foe, 60., false);
        assert_eq!(g.players[id].as_ref().unwrap().health, 90.);
        assert_eq!(g.royale.as_ref().unwrap().plates[id], 0.);
        g.damage(id, foe, 100., false);
        assert!(!g.players[id].as_ref().unwrap().alive);
        // One life.
        play(&mut g, 4.);
        g.handle(addr(1), ClientMsg::Respawn);
        assert!(!g.players[id].as_ref().unwrap().alive);
        assert_eq!(g.royale.as_ref().unwrap().places[id], 16);
    }
    #[test]
    fn late_comers_take_over_a_bot_that_is_still_in() {
        let mut g = game(4);
        play(&mut g, 85.);
        assert!(!g.royale.as_ref().unwrap().open());
        let before = g.alive();
        join(&mut g, 2);
        assert_eq!(g.alive(), before);
        let new = g
            .players
            .iter()
            .flatten()
            .find(|p| p.addr == Some(addr(2)))
            .unwrap();
        assert!(new.alive && new.pos[1] < 8.);
    }
    #[test]
    fn a_guns_owner_has_to_have_found_it() {
        let mut g = game(4);
        let id = me(&g);
        let foe = (id + 1) % MAX_PLAYERS;
        for (who, x) in [(id, 0.), (foe, 4.)] {
            let p = g.players[who].as_mut().unwrap();
            p.pos = [x, 0.87, 4.];
            p.history.clear();
        }
        let hit = |g: &mut Game, weapon| {
            g.handle(
                addr(1),
                ClientMsg::Hit {
                    victim: foe as u8,
                    weapon,
                    zone: 1,
                    tick: g.tick,
                },
            );
            g.players[foe].as_ref().unwrap().health
        };
        assert_eq!(hit(&mut g, 0), 100.);
        assert!(hit(&mut g, FIRST_GUN as u8) < 100.);
    }
    #[test]
    fn a_full_snapshot_fits_a_datagram() {
        let mut g = game(4);
        for p in g.players.iter_mut().flatten() {
            p.name = "ABCDEFGHIJKLMN".into();
            p.hook = Some([1.; 3]);
        }
        let bytes = ServerMsg::Snapshot(g.snapshot()).encode().len();
        assert!(bytes < 1200, "{bytes} bytes");
    }
}
