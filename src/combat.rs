use bevy::prelude::*;
use fiveplay_net::{
    combat::*,
    skill::{Blunder, Skill},
};
/// What a bot is currently trying to do (see `ai::bots`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan {
    /// No enemy in sight: path towards the nearest one.
    Hunt,
    /// Enemy in sight: hold a preferred range and strafe while shooting.
    Fight,
    /// Badly hurt: hide somewhere the threat cannot see and heal.
    Cover,
}
#[derive(Component)]
pub struct Bot {
    pub health: f32,
    pub cooldown: f32,
    pub respawn: f32,
    /// `score::RED` (even index) or `score::BLUE` (odd index).
    pub team: usize,
    pub index: usize,
    pub plan: Plan,
    /// Combatant id being engaged (see `score`).
    pub target: Option<usize>,
    /// Who last damaged this bot; preferred as a target.
    pub attacker: Option<usize>,
    pub think: f32,
    pub path: Vec<Vec3>,
    pub repath: f32,
    /// Strafe direction (-1 or 1) and time until it may change.
    pub strafe: f32,
    pub strafe_time: f32,
    /// Preferred fighting distance; differs per bot.
    pub range: f32,
    pub hurt_time: f32,
    pub cover: Option<Vec3>,
    pub cover_time: f32,
    /// Raised spot (hill, perch) the bot is climbing to while fighting.
    pub vantage: Option<Vec3>,
    pub vantage_time: f32,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Up/down angle to the target, for the model's aim pose.
    pub aim_pitch: f32,
    /// Seconds of recoil left from the last shot.
    pub kick: f32,
    /// Seconds left blinded by a flashbang (offline bots).
    pub blind: f32,
    /// Its last shot was silenced (online players).
    pub silent: bool,
    /// What it wears online (see `suits`).
    pub suit: u8,
    /// The weapon in its hands (`weapons::WEAPONS`), where its grappling
    /// hook holds and what it is doing (`fiveplay_net::pose`).
    pub weapon: usize,
    pub hook: Option<Vec3>,
    pub pose: u8,
    /// Seconds its body still lies there after dying.
    pub fallen: f32,
    /// Metres walked since its last footstep was heard.
    pub stride: f32,
    /// How good it is this match, and the mistake it is making.
    pub skill: Skill,
    pub blunder: Blunder,
    /// Seconds since it noticed its target (it reacts after a moment).
    pub noticed: f32,
    /// Where it last saw an enemy.
    pub last_seen: Option<Vec3>,
    /// Somewhere to look around when it has lost everyone, and seconds
    /// until it thinks again about where to go.
    pub roam: Option<Vec3>,
    pub roam_time: f32,
    /// Going for the knife, and seconds until it can swing again.
    pub charge: bool,
    pub melee: f32,
    /// Pulling itself up a ledge: from, to and how long it has been at it.
    pub climb: Option<(Vec3, Vec3, f32)>,
    /// Kills this life, and seconds of killstreak armour and radar left.
    pub streak: u16,
    pub armour: f32,
    pub radar: f32,
}
impl Bot {
    pub fn new(index: usize) -> Self {
        let mut bot = Self {
            health: 100.,
            cooldown: 0.,
            respawn: 0.,
            team: index % 2,
            index,
            plan: Plan::Hunt,
            target: None,
            attacker: None,
            think: 0.,
            path: Vec::new(),
            repath: 0.,
            strafe: if index % 2 == 0 { 1. } else { -1. },
            strafe_time: 0.,
            range: 8. + (index as f32 * 3.7) % 10.,
            hurt_time: 99.,
            cover: None,
            cover_time: 0.,
            vantage: None,
            vantage_time: 0.,
            velocity: Vec3::ZERO,
            yaw: 0.,
            aim_pitch: 0.,
            kick: 0.,
            blind: 0.,
            silent: false,
            suit: 0,
            weapon: 0,
            hook: None,
            pose: 0,
            fallen: 0.,
            stride: 0.,
            skill: Skill::new(0.5),
            blunder: default(),
            noticed: 0.,
            last_seen: None,
            roam: None,
            roam_time: 0.,
            charge: false,
            melee: 0.,
            climb: None,
            streak: 0,
            armour: 0.,
            radar: 0.,
        };
        bot.revive();
        bot
    }
    /// Combatant id used by the scoreboard.
    pub fn id(&self) -> usize {
        self.index + 1
    }
    /// Full health and a fresh plan, for match start and respawn.
    pub fn revive(&mut self) {
        self.health = 100.;
        self.respawn = 0.;
        self.plan = Plan::Hunt;
        self.target = None;
        self.attacker = None;
        self.think = self.index as f32 * 0.05;
        self.path.clear();
        self.repath = 0.;
        self.hurt_time = 99.;
        self.cover = None;
        self.cover_time = 0.;
        self.vantage = None;
        self.velocity = Vec3::ZERO;
        // A bot killed mid-shot must not come back still in its recoil and
        // aim pose.
        self.kick = 0.;
        self.blind = 0.;
        self.silent = false;
        self.aim_pitch = 0.;
        self.cooldown = 1. + self.index as f32 * 0.15;
        self.blunder = default();
        self.noticed = 0.;
        self.last_seen = None;
        self.roam = None;
        self.roam_time = 0.;
        self.charge = false;
        self.melee = 0.;
        self.climb = None;
        self.fallen = 0.;
        self.pose = 0;
        self.streak = 0;
        self.armour = 0.;
        self.radar = 0.;
    }
    /// Takes no part in this match (battle royale has more places).
    pub fn bench(&mut self) {
        self.revive();
        self.health = 0.;
        self.respawn = f32::INFINITY;
    }
    /// Offline damage from combatant `attacker`, halved by killstreak
    /// armour. Returns true when it kills; the caller records it.
    pub fn hurt(&mut self, damage: f32, attacker: usize) -> bool {
        if self.health <= 0. {
            return false;
        }
        self.health -= if self.armour > 0. {
            damage * ARMOUR_FACTOR
        } else {
            damage
        };
        self.hurt_time = 0.;
        self.attacker = Some(attacker);
        self.blunder.wake();
        if self.health <= 0. {
            self.respawn = 3.;
            self.fallen = FALLEN_TIME;
            return true;
        }
        false
    }
    /// Counts an offline kill towards its streak, takes any reward it earns
    /// and returns which.
    pub fn earn(&mut self) -> Option<u8> {
        if self.health <= 0. {
            return None;
        }
        self.streak += 1;
        let reward = streak_reward(self.streak)?;
        match reward {
            STREAK_RADAR => self.radar = RADAR_TIME,
            STREAK_RESUPPLY => self.health = 100.,
            _ => self.armour = ARMOUR_TIME,
        }
        Some(reward)
    }
}
/// Seconds a body lies there before it disappears.
pub const FALLEN_TIME: f32 = 2.2;
#[derive(Component)]
pub struct Effect(pub f32);
/// Hit areas of the soldier model, measured from the feet:
/// (height, radius, damage multiplier). The first is the head.
pub const HITBOXES: [(f32, f32, f32); 4] = [
    (1.7, 0.17, 2.5),
    (1.3, 0.3, 1.),
    (0.92, 0.26, 1.),
    (0.45, 0.24, 0.75),
];
/// Nearest hit on a soldier standing at `feet`: (distance, multiplier, headshot).
pub fn hit_soldier(origin: Vec3, dir: Vec3, feet: Vec3) -> Option<(f32, f32, bool)> {
    HITBOXES
        .iter()
        .enumerate()
        .filter_map(|(k, &(y, r, mult))| {
            ray_sphere(origin, dir, feet + Vec3::Y * y, r).map(|d| (d, mult, k == 0))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}
pub fn effects(mut commands: Commands, time: Res<Time>, mut effects: Query<(Entity, &mut Effect)>) {
    for (entity, mut effect) in &mut effects {
        effect.0 -= time.delta_secs();
        if effect.0 <= 0. {
            commands.entity(entity).despawn();
        }
    }
}
pub fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    let d = b * b - c;
    if d < 0. {
        return None;
    }
    let t = -b - d.sqrt();
    if t >= 0. { Some(t) } else { None }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bots_earn_streaks_and_armour_halves_hits() {
        let mut bot = Bot::new(2);
        let given: Vec<Option<u8>> = (0..7).map(|_| bot.earn()).collect();
        assert_eq!(given[2], Some(STREAK_RADAR));
        assert_eq!(given[4], Some(STREAK_RESUPPLY));
        assert_eq!(given[6], Some(STREAK_ARMOUR));
        assert!(given[0].is_none() && bot.radar > 0.);
        assert!(!bot.hurt(150., 0));
        assert_eq!((bot.health, bot.attacker), (25., Some(0)));
        assert!(bot.hurt(50., 0));
        // Dead bots take no more hits and earn nothing; a new life starts
        // the streak over.
        assert!(!bot.hurt(50., 0) && bot.earn().is_none());
        bot.revive();
        assert_eq!((bot.streak, bot.armour), (0, 0.));
    }
    #[test]
    fn hit_and_miss() {
        assert_eq!(
            ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(0., 0., -10.), 1.),
            Some(9.)
        );
        assert!(ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(3., 0., -10.), 1.).is_none());
        assert!(ray_sphere(Vec3::ZERO, Vec3::Z, Vec3::new(0., 0., -10.), 1.).is_none());
    }
}
