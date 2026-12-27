//! Killstreaks: kills in one life earn a radar scan, a resupply and armour
//! (`fiveplay_net::combat::STREAKS`). Offline this module counts the kills
//! and hands out the rewards; online the server does, and `net` passes its
//! messages on. Rewards start by themselves.
use crate::{
    game::*,
    player::Player,
    score::{self, PLAYER, Scoreboard},
    weapons::Arsenal,
};
use bevy::prelude::*;
use fiveplay_net::combat::*;

#[derive(Resource, Default)]
pub struct Streaks {
    /// Kills this life.
    pub count: u16,
    /// Seconds of radar scan left (yours, or a teammate's).
    pub radar: f32,
    /// Seconds until an enemy who fired drops off the minimap again, by
    /// combatant id.
    pub heard: [f32; score::COMBATANTS],
    /// The kills on the scoreboard last frame.
    kills: [u32; score::COMBATANTS],
    /// Rewards the server announced: (combatant, reward).
    pub earned: Vec<(usize, u8)>,
}
/// How long an unsilenced shot shows its shooter on enemy minimaps (s).
pub const HEARD: f32 = 1.;
/// How far away such a shot is noticed (m).
const HEARING: f32 = 22.;

pub fn reward_name(reward: u8) -> &'static str {
    match reward {
        STREAK_RADAR => "RADAR SCAN",
        STREAK_RESUPPLY => "RESUPPLY",
        _ => "ARMOUR",
    }
}

impl Streaks {
    /// Combatant `id`'s kills on the board: how many are new this frame.
    fn track(&mut self, id: usize, kills: u32) -> u32 {
        let new = kills.saturating_sub(self.kills[id]);
        self.kills[id] = kills;
        new
    }
    /// The HUD line: what is running, else how far the next reward is.
    pub fn status(&self, armour: f32) -> String {
        let mut parts = Vec::new();
        if self.radar > 0. {
            parts.push(format!("RADAR {:.0}", self.radar.ceil()));
        }
        if armour > 0. {
            parts.push(format!("ARMOUR {:.0}", armour.ceil()));
        }
        if parts.is_empty()
            && self.count > 0
            && let Some(i) = STREAKS.iter().position(|&k| k > self.count)
        {
            parts.push(format!(
                "STREAK {}  /  {} AT {}",
                self.count,
                reward_name(i as u8),
                STREAKS[i]
            ));
        }
        parts.join("  /  ")
    }
}

pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut session: ResMut<Session>,
    mut streaks: ResMut<Streaks>,
    mut board: ResMut<Scoreboard>,
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<&mut Player>,
    mut bots: Query<(&mut crate::combat::Bot, &Transform)>,
    camera: Single<&Transform, With<crate::world::ArenaCamera>>,
    net: Res<crate::net::Net>,
) {
    let dt = time.delta_secs();
    if matches!(session.mode, Mode::Range | Mode::Royale) {
        *streaks = Streaks::default();
        return;
    }
    let new = streaks.track(PLAYER, board.kills[PLAYER]);
    // Offline, the bots collect rewards too.
    for (mut bot, _) in &mut bots {
        let id = bot.id();
        for _ in 0..streaks.track(id, board.kills[id]) {
            if !net.active()
                && let Some(reward) = bot.earn()
            {
                streaks.earned.push((id, reward));
            }
        }
    }
    let alive = match session.screen {
        Screen::Playing => player.health > 0.,
        // The match goes on behind these online; offline it is paused.
        Screen::Paused | Screen::Settings | Screen::Controls | Screen::TouchEdit => net.active(),
        _ => false,
    };
    if !alive {
        if matches!(
            session.screen,
            Screen::Dead | Screen::Results | Screen::Menu
        ) {
            streaks.count = 0;
            streaks.radar = 0.;
        }
        for (who, reward) in std::mem::take(&mut streaks.earned) {
            if who != PLAYER && session.screen == Screen::Dead {
                board.announce(format!("{}  /  {}", score::name(who), reward_name(reward)));
            }
        }
        return;
    }
    streaks.radar = (streaks.radar - dt).max(0.);
    player.armour = (player.armour - dt).max(0.);
    for t in &mut streaks.heard {
        *t = (*t - dt).max(0.);
    }
    for (bot, tr) in &bots {
        let near = tr.translation.distance(camera.translation) < HEARING;
        if bot.kick > 0.1 && !bot.silent && near {
            streaks.heard[bot.id()] = HEARD;
        }
    }
    for _ in 0..new {
        streaks.count += 1;
        if !net.active()
            && let Some(reward) = streak_reward(streaks.count)
        {
            streaks.earned.push((PLAYER, reward));
        }
    }
    for (who, reward) in std::mem::take(&mut streaks.earned) {
        let ally = who != PLAYER && !score::enemies(session.mode, PLAYER, who);
        if who != PLAYER {
            board.announce(format!("{}  /  {}", score::name(who), reward_name(reward)));
        }
        // A scan is shared with the team.
        if reward == STREAK_RADAR && (who == PLAYER || ally) {
            streaks.radar = RADAR_TIME;
        }
        if who != PLAYER {
            continue;
        }
        match reward {
            STREAK_RESUPPLY => {
                player.health = 100.;
                player.grenades = fiveplay_net::grenade::CARRY;
                arsenal.refill();
            }
            STREAK_ARMOUR => player.armour = ARMOUR_TIME,
            _ => {}
        }
        session.notice = format!("KILLSTREAK  /  {}", reward_name(reward));
        session.notice_time = 2.5;
        crate::audio::play(&mut commands, &settings, 0.9, |b| b.streak.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_kills_are_counted_and_a_new_match_starts_over() {
        let mut s = Streaks::default();
        assert_eq!(s.track(1, 2), 2);
        assert_eq!(s.track(1, 2), 0);
        assert_eq!(s.track(1, 3), 1);
        assert_eq!(s.track(1, 0), 0);
        assert_eq!(s.track(1, 1), 1);
    }
    #[test]
    fn the_hud_line_names_the_next_reward_then_what_is_running() {
        let mut s = Streaks::default();
        assert_eq!(s.status(0.), "");
        s.count = 2;
        assert_eq!(s.status(0.), "STREAK 2  /  RADAR SCAN AT 3");
        s.radar = 4.2;
        assert_eq!(s.status(8.), "RADAR 5  /  ARMOUR 8");
    }
}
