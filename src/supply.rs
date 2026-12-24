//! Supply boxes: medkits and ammo crates at fixed spots on every map (see
//! `fiveplay_net::supply_spot`). Walk into an available box to collect it;
//! it comes back after `SUPPLY_RESPAWN` seconds.
//!
//! Offline this module runs the boxes (bots grab medkits too). Online the
//! server owns them: the client asks for a box it is standing on, the
//! snapshot says which boxes are up, and a `Pickup` message for this player
//! hands out the ammo (the server applies the healing itself).
use crate::{
    combat::Bot,
    game::*,
    models::{Model, Models},
    player::Player,
    weapons::Arsenal,
    world::{ArenaCamera, LoadedMap},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use fiveplay_net::{
    self as proto, ClientMsg, SUPPLY_COUNT, SUPPLY_HEAL, SUPPLY_HEALTH, SUPPLY_RESPAWN,
    SUPPLY_TOUCH,
};

/// Feet sit this far below the player's capsule centre.
const CENTRE_TO_FEET: f32 = 0.87;
/// Seconds between repeated pickup requests for the same box online.
const ASK_AGAIN: f32 = 0.5;

#[derive(Resource, Default)]
pub struct Supplies {
    /// Seconds until each box is back; 0 means it is there.
    pub timers: [f32; SUPPLY_COUNT],
    /// Online: time until this client may ask for each box again.
    asked: [f32; SUPPLY_COUNT],
}
impl Supplies {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn available(&self, index: usize) -> bool {
        self.timers[index] <= 0.
    }
    /// Online: which boxes the server says are up (bit `i` = box `i`).
    pub fn set_available(&mut self, bits: u8) {
        for i in 0..SUPPLY_COUNT {
            self.timers[i] = if bits & (1 << i) != 0 { 0. } else { 1. };
        }
    }
}

/// The protocol's number for a map.
pub fn map_id(map: Map) -> u8 {
    match map {
        Map::Sector05 => proto::MAP_SECTOR05,
        Map::Skyreach => proto::MAP_SKYREACH,
        Map::Foundry => proto::MAP_FOUNDRY,
        Map::Timberline => proto::MAP_TIMBERLINE,
        Map::Glacier => proto::MAP_GLACIER,
        Map::Downtown => proto::MAP_DOWNTOWN,
        Map::Metro => proto::MAP_METRO,
        Map::Haven => proto::MAP_HAVEN,
        Map::Custom(id) => id,
        Map::Range => proto::MAP_RANGE,
    }
}

/// Where box `index` stands on `map`: the floor under its spot.
fn spot(spatial: &SpatialQuery, map: Map, index: usize) -> Vec3 {
    let [x, z] = proto::supply_spot(map_id(map), index);
    let y = spatial
        .cast_ray(
            Vec3::new(x, 20., z),
            Dir3::NEG_Y,
            40.,
            true,
            &SpatialQueryFilter::default(),
        )
        .map_or(0., |hit| 20. - hit.distance);
    Vec3::new(x, y, z)
}

/// Are there boxes in this mode? The practice range has endless ammunition,
/// battle royale its own loot (see `royale`).
fn boxed(mode: Mode) -> bool {
    !matches!(mode, Mode::Range | Mode::Royale)
}

/// Close enough to `box_pos` (feet on roughly the same floor) to collect it.
fn touching(feet: Vec3, box_pos: Vec3) -> bool {
    Vec2::new(feet.x - box_pos.x, feet.z - box_pos.z).length() < SUPPLY_TOUCH
        && (feet.y - box_pos.y).abs() < 1.6
}

/// Would box `index` help the player right now?
fn useful(index: usize, player: &Player, arsenal: &Arsenal) -> bool {
    match proto::supply_kind(index) {
        SUPPLY_HEALTH => player.health > 0. && player.health < 100.,
        _ => arsenal.needs_ammo(),
    }
}

/// Gives this player the contents of box `index` (the healing only
/// offline: online the server heals).
pub fn collect(
    index: usize,
    online: bool,
    player: &mut Player,
    arsenal: &mut Arsenal,
    session: &mut Session,
) {
    session.notice = match proto::supply_kind(index) {
        SUPPLY_HEALTH => {
            if !online {
                player.health = (player.health + SUPPLY_HEAL).min(100.);
            }
            format!("MEDKIT  /  +{SUPPLY_HEAL:.0} HEALTH")
        }
        _ => {
            arsenal.refill();
            "AMMO CRATE  /  RESUPPLIED".into()
        }
    };
    session.notice_time = 1.6;
}

/// Pickups by the player and (offline) the bots, and the respawn clock.
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<Session>,
    settings: Res<Settings>,
    mut supplies: ResMut<Supplies>,
    mut net: ResMut<crate::net::Net>,
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<(&mut Player, &Transform), Without<ArenaCamera>>,
    mut bots: Query<(&mut Bot, &Transform), (Without<Player>, Without<ArenaCamera>)>,
    loaded: Res<LoadedMap>,
    spatial: SpatialQuery,
) {
    let in_match = matches!(session.screen, Screen::Playing | Screen::Dead);
    if !in_match || loaded.0 != Some(session.map) || !boxed(session.mode) {
        return;
    }
    let dt = time.delta_secs();
    let online = net.active();
    for i in 0..SUPPLY_COUNT {
        supplies.asked[i] = (supplies.asked[i] - dt).max(0.);
        if !online {
            supplies.timers[i] = (supplies.timers[i] - dt).max(0.);
        }
    }
    let spots: Vec<Vec3> = (0..SUPPLY_COUNT)
        .map(|i| spot(&spatial, session.map, i))
        .collect();
    let (p, tr) = &mut *player;
    let feet = tr.translation - Vec3::Y * CENTRE_TO_FEET;
    for (i, pos) in spots.iter().enumerate() {
        if !supplies.available(i) {
            continue;
        }
        if session.screen == Screen::Playing && touching(feet, *pos) && useful(i, p, &arsenal) {
            if online {
                if supplies.asked[i] <= 0. {
                    supplies.asked[i] = ASK_AGAIN;
                    net.queue(ClientMsg::Pickup { index: i as u8 });
                }
            } else {
                supplies.timers[i] = SUPPLY_RESPAWN;
                collect(i, false, p, &mut arsenal, &mut session);
                crate::audio::play(&mut commands, &settings, 0.7, |b| b.land.clone());
            }
            continue;
        }
        // Offline, a hurt bot passing over a medkit takes it.
        if online || proto::supply_kind(i) != SUPPLY_HEALTH {
            continue;
        }
        for (mut bot, bot_tr) in &mut bots {
            if bot.health > 0. && bot.health < 100. && touching(bot_tr.translation, *pos) {
                bot.health = (bot.health + SUPPLY_HEAL).min(100.);
                supplies.timers[i] = SUPPLY_RESPAWN;
                break;
            }
        }
    }
}

/// The model of one box.
#[derive(Component)]
pub struct SupplyModel(usize);

pub fn setup(mut commands: Commands) {
    for i in 0..SUPPLY_COUNT {
        commands.spawn((SupplyModel(i), Transform::default(), Visibility::Hidden));
    }
}

/// Gives the boxes their models once those have loaded.
pub fn dress(
    mut commands: Commands,
    models: Res<Models>,
    boxes: Query<(Entity, &SupplyModel), Without<Children>>,
) {
    if !models.ready() {
        return;
    }
    for (entity, supply) in &boxes {
        let model = if proto::supply_kind(supply.0) == SUPPLY_HEALTH {
            Model::SupplyHealth
        } else {
            Model::SupplyAmmo
        };
        if models.available(model) {
            commands
                .entity(entity)
                .with_children(|b| models.add(b, model));
        }
    }
}

/// Places, spins and shows or hides the boxes.
pub fn visuals(
    time: Res<Time>,
    session: Res<Session>,
    supplies: Res<Supplies>,
    loaded: Res<LoadedMap>,
    spatial: SpatialQuery,
    mut models: Query<(&SupplyModel, &mut Transform, &mut Visibility)>,
) {
    let in_match =
        matches!(session.screen, Screen::Playing | Screen::Dead) || match_paused(&session);
    let t = time.elapsed_secs();
    for (model, mut tr, mut visibility) in &mut models {
        let show = in_match
            && boxed(session.mode)
            && loaded.0 == Some(session.map)
            && supplies.available(model.0);
        let want = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if !show {
            continue;
        }
        let floor = spot(&spatial, session.map, model.0);
        let phase = model.0 as f32 * 1.3;
        tr.translation = floor + Vec3::Y * (0.55 + (t * 2.2 + phase).sin() * 0.08);
        tr.rotation = Quat::from_rotation_y(t * 1.2 + phase);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touching_needs_the_same_floor() {
        let box_pos = Vec3::new(0., 0., 0.);
        assert!(touching(Vec3::new(1., 0.1, 0.), box_pos));
        assert!(!touching(Vec3::new(2., 0., 0.), box_pos));
        assert!(!touching(Vec3::new(0., 2.5, 0.), box_pos), "a deck above");
    }
    #[test]
    fn boxes_are_only_taken_when_they_help() {
        let mut player = Player::default();
        let mut arsenal = Arsenal::default();
        assert!(!useful(0, &player, &arsenal), "full health");
        assert!(!useful(2, &player, &arsenal), "full ammo");
        player.health = 40.;
        arsenal.reserve[1] = 3;
        assert!(useful(0, &player, &arsenal) && useful(2, &player, &arsenal));
        let mut session = Session::default();
        collect(0, false, &mut player, &mut arsenal, &mut session);
        assert_eq!(player.health, 90.);
        collect(1, true, &mut player, &mut arsenal, &mut session);
        assert_eq!(player.health, 90., "online the server heals");
        collect(3, false, &mut player, &mut arsenal, &mut session);
        assert!(!arsenal.needs_ammo());
        assert_eq!(proto::supply_kind(3), proto::SUPPLY_AMMO);
    }
    #[test]
    fn online_availability_follows_the_snapshot() {
        let mut s = Supplies::default();
        s.set_available(0b000101);
        assert!(s.available(0) && !s.available(1) && s.available(2));
        assert!((3..SUPPLY_COUNT).all(|i| !s.available(i)));
    }
}
