//! Zombie waves on the server: feeds the shared simulation
//! (`fiveplay_net::horde`) the players, and applies what comes out of it and
//! the players' hits on it.
use crate::{
    game::{Game, distance},
    objective::feet,
};
use fiveplay_net::{
    combat::*,
    horde::{Event, Prey, hitboxes, rule},
    *,
};

/// Extra reach allowed for hits: zombies are shown a moment in the past.
const SLACK: f32 = 2.5;

impl Game {
    pub(crate) fn horde_step(&mut self, dt: f32) {
        let Some(mut horde) = self.horde.take() else {
            return;
        };
        // Someone who lost connection does not hold the others up.
        let prey: Vec<Prey> = self
            .players
            .iter()
            .enumerate()
            .filter_map(|(id, p)| {
                let p = p.as_ref().filter(|p| p.addr.is_some())?;
                Some(Prey {
                    id: id as u8,
                    alive: p.alive,
                    feet: feet(p.pos),
                })
            })
            .collect();
        for event in horde.step(dt, &prey) {
            match event {
                Event::Wave(wave) => self.log.push(format!("wave {wave}")),
                Event::Cleared(_) => self.regroup(),
                Event::Claw {
                    zombie,
                    player,
                    damage,
                } => {
                    let from = horde.get(zombie).map_or([0.; 3], |z| z.feet);
                    let shield = self.shielded(player as usize, from);
                    let through = if shield { SHIELD_FACTOR } else { 1. };
                    self.clawed(player as usize, zombie, damage * through);
                }
                Event::Won => self.log.push("the zombies are beaten".into()),
                Event::Lost => self
                    .log
                    .push(format!("the zombies won in wave {}", horde.wave)),
            }
        }
        self.horde = Some(horde);
    }
    /// After a wave: the dead come back, the living heal, and everyone gets
    /// new grenades.
    fn regroup(&mut self) {
        for id in 0..MAX_PLAYERS {
            let Some(p) = self.players[id].as_mut() else {
                continue;
            };
            if p.alive {
                p.health = 100.;
                p.grenades = grenade::CARRY;
                p.streak = 0;
            } else {
                self.spawn(id);
            }
        }
        self.supplies = [0.; SUPPLY_COUNT];
    }
    fn clawed(&mut self, id: usize, zombie: u8, damage: f32) {
        let Some(p) = self.players[id].as_mut().filter(|p| p.alive) else {
            return;
        };
        p.health -= if p.armour > 0. {
            damage * ARMOUR_FACTOR
        } else {
            damage
        };
        p.attacker = zombie;
        p.hurt_time = 0.;
        if p.health > 0. {
            return;
        }
        p.alive = false;
        p.health = 0.;
        p.deaths += 1;
        p.died_at = self.now;
        let line = format!("the zombies got {}", p.name);
        self.log.push(line);
        self.broadcast(
            ServerMsg::Kill {
                killer: zombie,
                victim: id as u8,
                headshot: false,
                weapon: NONE,
            },
            None,
        );
    }

    /// A reported hit on a zombie: in range, in sight (of where it is, or
    /// was a moment ago) and within the weapon's fire rate.
    pub(crate) fn hit_zombie(&mut self, attacker: usize, id: u8, weapon: u8, zone: u8) {
        let melee = weapon == WEAPON_MELEE;
        if self.phase != PHASE_PLAYING
            || (weapon as usize >= GUNS && !melee)
            || weapon == WEAPON_LAUNCHER
        {
            return;
        }
        let Some(z) = self.horde.as_ref().and_then(|h| h.get(id)).cloned() else {
            return;
        };
        let Some(a) = self.players[attacker].as_ref().filter(|a| a.alive) else {
            return;
        };
        let range = if melee {
            MELEE_RANGE
        } else {
            WEAPON_RULES[weapon as usize].range
        };
        let (at, yaw) = (a.pos, a.yaw);
        let eyes = [0.65, 0.22].map(|h| [at[0], at[1] + h, at[2]]);
        let boxes = [false, true].map(|low| hitboxes(z.kind, low));
        let mut seen = false;
        for spot in [z.feet, z.before] {
            if distance(at, spot) > range + SLACK {
                continue;
            }
            for (y, ..) in boxes.iter().flatten() {
                let part = [spot[0], spot[1] + y, spot[2]];
                seen = seen || eyes.iter().any(|&eye| self.clear_sight(eye, part));
            }
        }
        if !seen {
            return;
        }
        let parts: Vec<V3> = [z.feet, z.before]
            .iter()
            .flat_map(|f| boxes.iter().flatten().map(|(y, ..)| [f[0], f[1] + y, f[2]]))
            .collect();
        if !self.fair_shot(attacker, weapon, &eyes, &parts) {
            return;
        }
        let a = self.players[attacker].as_mut().unwrap();
        let damage = if melee {
            if a.melee_cooldown > 0. {
                return;
            }
            a.melee_cooldown = MELEE_COOLDOWN * 0.8;
            melee_damage(yaw, z.yaw)
        } else {
            let left = &mut a.ammo[weapon as usize];
            if *left < 1. {
                return;
            }
            *left -= 1.;
            WEAPON_RULES[weapon as usize].damage * zone_multiplier(zone)
        };
        self.hurt_zombie(attacker, id, damage, weapon, !melee && zone == ZONE_HEAD);
    }
    fn hurt_zombie(&mut self, attacker: usize, id: u8, damage: f32, weapon: u8, headshot: bool) {
        let killed = self.horde.as_mut().and_then(|h| h.hurt(id, damage));
        if killed != Some(true) {
            return;
        }
        if let Some(p) = self.players[attacker].as_mut() {
            p.kills += 1;
        }
        self.streak(attacker);
        self.broadcast(
            ServerMsg::Kill {
                killer: attacker as u8,
                victim: id,
                headshot,
                weapon,
            },
            None,
        );
    }
    /// A frag grenade or a shell among the zombies.
    pub(crate) fn blast_zombies(&mut self, owner: usize, centre: V3, kind: u8) {
        let Some(horde) = &self.horde else {
            return;
        };
        let hit: Vec<(u8, V3, f32)> = horde
            .zombies
            .iter()
            .filter_map(|z| {
                let chest = [z.feet[0], z.feet[1] + 1.1 * rule(z.kind).scale, z.feet[2]];
                let damage = grenade::blast_damage(kind, distance(centre, chest));
                (damage > 0.).then_some((z.id, chest, damage))
            })
            .collect();
        for (id, chest, damage) in hit {
            if self.clear_sight(centre, chest) {
                self.hurt_zombie(owner, id, damage, grenade::blast_weapon(kind), false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::game::{Config, Game};
    use fiveplay_net::{combat::*, horde::*, *};
    use std::net::SocketAddr;
    fn addr(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }
    fn game(ports: &[u16]) -> Game {
        let mut g = Game::new(Config {
            rotation: vec![(MAP_SECTOR05, MODE_HORDE)],
            bots: 4,
            ..Default::default()
        });
        for &port in ports {
            let hello = ClientMsg::Hello {
                name: format!("P{port}"),
                token: port as u64,
            };
            g.handle(addr(port), hello);
        }
        g
    }
    /// Steps while everyone keeps asking to respawn, until `stop`.
    fn run(g: &mut Game, ports: &[u16], seconds: f32, stop: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..(seconds * TICK_RATE) as usize {
            for &port in ports {
                g.handle(addr(port), ClientMsg::Respawn);
            }
            g.step(1. / TICK_RATE);
            if stop(g) {
                return true;
            }
        }
        false
    }
    fn wave(g: &Game) -> u8 {
        g.horde.as_ref().unwrap().wave
    }
    fn clear(g: &mut Game) {
        let h = g.horde.as_mut().unwrap();
        while h.left() > 0 {
            for id in h.zombies.iter().map(|z| z.id).collect::<Vec<_>>() {
                h.hurt(id, 1e6);
            }
            if h.left() == 0 {
                break;
            }
            // Whoever is left comes up one by one.
            let far = Prey {
                id: 0,
                alive: true,
                feet: [0., 0., 20.],
            };
            h.step(1., &[far]);
        }
    }
    #[test]
    fn people_fight_together_and_the_dead_wait_for_the_wave_to_end() {
        let ports = [1, 2];
        let mut g = game(&ports);
        assert!(run(&mut g, &ports, 10., |g| wave(g) == 1));
        // No bots, one team, no friendly fire.
        assert_eq!(g.count(), 2);
        assert!(g.players.iter().flatten().all(|p| p.team == 1));
        let shot = ClientMsg::Hit {
            victim: 1,
            weapon: 0,
            zone: 1,
            tick: g.tick,
        };
        g.handle(addr(1), shot);
        assert_eq!(g.players[1].as_ref().unwrap().health, 100.);
        // The second player stands around until the zombies get them.
        g.players[1].as_mut().unwrap().health = 5.;
        g.players[0].as_mut().unwrap().pos = [0., 0.87, 20.];
        g.players[1].as_mut().unwrap().pos = [-22., 0.87, 20.];
        for _ in 0..90 {
            g.players[0].as_mut().unwrap().health = 100.;
            if run(&mut g, &ports, 1., |g| {
                !g.players[1].as_ref().unwrap().alive
            }) {
                break;
            }
        }
        let p = g.players[1].as_ref().unwrap();
        assert!(!p.alive && is_zombie(p.attacker), "{:?}", g.log);
        assert_eq!(p.deaths, 1);
        for _ in 0..8 {
            g.players[0].as_mut().unwrap().health = 100.;
            run(&mut g, &ports, 1., |_| false);
        }
        assert!(!g.players[1].as_ref().unwrap().alive, "back too early");
        clear(&mut g);
        assert!(run(&mut g, &ports, 1., |g| g.players[1]
            .as_ref()
            .unwrap()
            .alive));
        assert!(run(&mut g, &ports, 12., |g| wave(g) == 2));
        assert_eq!(g.phase, PHASE_PLAYING);
    }
    #[test]
    fn hits_kill_zombies_and_count() {
        let mut g = game(&[1]);
        assert!(run(&mut g, &[1], 12., |g| {
            !g.horde.as_ref().unwrap().zombies.is_empty()
        }));
        let z = g.horde.as_ref().unwrap().zombies[0].clone();
        // Point blank with the sniper, in the head.
        let p = g.players[0].as_mut().unwrap();
        p.pos = [z.feet[0], z.feet[1] + 0.87, z.feet[2]];
        let hit = |weapon| ClientMsg::Hit {
            victim: z.id,
            weapon,
            zone: ZONE_HEAD,
            tick: 0,
        };
        g.outbox.clear();
        g.handle(addr(1), hit(2));
        assert!(g.horde.as_ref().unwrap().get(z.id).is_none());
        assert_eq!(g.players[0].as_ref().unwrap().kills, 1);
        assert!(g.outbox.iter().any(|(_, m)| matches!(
            m,
            ServerMsg::Kill { killer: 0, victim, headshot: true, .. } if *victim == z.id
        )));
        // It is gone; the knife finds nothing.
        g.handle(addr(1), hit(WEAPON_MELEE));
        assert_eq!(g.players[0].as_ref().unwrap().kills, 1);
        // Snapshots carry the zombies, and fit in one datagram.
        let snap = g.snapshot();
        assert_eq!(snap.horde.as_ref().unwrap().wave, 1);
        let mut full = snap.clone();
        let one = ZombieState {
            id: 40,
            kind: WALKER,
            swing: false,
            health: 100,
            feet: [0.; 3],
            yaw: 0.,
        };
        full.horde.as_mut().unwrap().zombies = vec![one; MAX_ZOMBIES];
        let mut player = snap.players[0].clone();
        player.name = "ABCDEFGHIJKLMNOP".into();
        full.players = vec![player; MAX_PLAYERS];
        let size = ServerMsg::Snapshot(full).encode().len();
        assert!(size < 1200, "{size} bytes");
    }
    #[test]
    fn everyone_down_ends_the_match() {
        let mut g = game(&[1]);
        assert!(run(&mut g, &[1], 10., |g| wave(g) == 1));
        g.players[0].as_mut().unwrap().alive = false;
        assert!(run(&mut g, &[1], 1., |g| g.phase == PHASE_RESULTS));
        assert_eq!(g.horde.as_ref().unwrap().over, Some(false));
        // On to a vote and another match.
        assert!(run(&mut g, &[1], 11., |g| g.phase == PHASE_VOTE));
        g.handle(addr(1), ClientMsg::Vote { option: 0 });
        assert!(run(&mut g, &[1], 11., |g| g.phase == PHASE_PLAYING));
        assert_eq!(g.horde.is_some(), g.current().1 == MODE_HORDE);
    }
}
