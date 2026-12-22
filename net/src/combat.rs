//! Rules of the knife and of killstreaks, shared by the game and the server.

/// The kill-feed weapon index of the knife (after the guns and the frag).
pub const WEAPON_MELEE: u8 = crate::GUNS as u8 + 1;
/// Reach (m) and seconds between swings.
pub const MELEE_RANGE: f32 = 2.4;
pub const MELEE_COOLDOWN: f32 = 0.7;
/// Two hits from the front; one from behind.
pub const MELEE_DAMAGE: f32 = 60.;
pub const BACKSTAB_DAMAGE: f32 = 150.;

/// Knife damage given both players' view yaws: looking the same way as the
/// victim means standing behind them.
pub fn melee_damage(attacker_yaw: f32, victim_yaw: f32) -> f32 {
    if (attacker_yaw - victim_yaw).cos() > 0.5 {
        BACKSTAB_DAMAGE
    } else {
        MELEE_DAMAGE
    }
}

/// Killstreak rewards, given for kills in one life.
pub const STREAK_RADAR: u8 = 0;
pub const STREAK_RESUPPLY: u8 = 1;
pub const STREAK_ARMOUR: u8 = 2;
/// Kills in one life for each reward (indexed by `STREAK_*`).
pub const STREAKS: [u16; 3] = [3, 5, 7];
/// Seconds every enemy shows on the minimap (the team's, in team modes).
pub const RADAR_TIME: f32 = 10.;
/// Seconds of armour, and how much of each hit still gets through.
pub const ARMOUR_TIME: f32 = 15.;
pub const ARMOUR_FACTOR: f32 = 0.5;

/// The reward for reaching `streak` kills in one life, if there is one.
pub fn streak_reward(streak: u16) -> Option<u8> {
    STREAKS.iter().position(|&k| k == streak).map(|i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_knife_kills_from_behind_and_takes_two_from_the_front() {
        assert!(melee_damage(1., 1.2) >= 100.);
        // Either side of the turn from pi to -pi.
        assert!(melee_damage(3.1, -3.1) >= 100.);
        let front = melee_damage(0., std::f32::consts::PI);
        assert!(front < 100. && front * 2. >= 100.);
    }
    #[test]
    fn rewards_come_once_each_in_order() {
        let given: Vec<u8> = (0..20).filter_map(streak_reward).collect();
        assert_eq!(given, [STREAK_RADAR, STREAK_RESUPPLY, STREAK_ARMOUR]);
    }
}
