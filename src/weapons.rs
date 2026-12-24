use crate::{
    attachments::Attachment,
    combat::{Bot, Effect},
    game::*,
    models::{Model, Models},
    player::Player,
    score::{self, PLAYER, Scoreboard},
    world::{ArenaCamera, Palette},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use fiveplay_net::royale::FIRST_GUN;
use fiveplay_net::{
    ClientMsg,
    combat::{MELEE_COOLDOWN, MELEE_RANGE, WEAPON_MELEE, melee_damage},
};
#[derive(Clone, Copy)]
pub struct Weapon {
    pub name: &'static str,
    pub damage: f32,
    pub interval: f32,
    pub range: f32,
    pub reload: f32,
    pub recoil: f32,
    pub spread: f32,
    pub magazine: u32,
    pub pellets: u32,
    /// Share of the spread left while aiming.
    pub aim_spread: f32,
    /// Keeps firing while the trigger is held.
    pub automatic: bool,
    /// Rounds fired per trigger pull (the burst rifle's three).
    pub burst: u32,
    /// Movement speed while holding it.
    pub speed: f32,
}
/// Weapons that work in their own way (indices into `WEAPONS`).
pub const CROSSBOW: usize = fiveplay_net::WEAPON_CROSSBOW as usize;
pub const LAUNCHER: usize = fiveplay_net::WEAPON_LAUNCHER as usize;
pub const SHIELD: usize = fiveplay_net::WEAPON_SHIELD as usize;
const RIFLE: Weapon = Weapon {
    name: "AR-05 / ASSAULT",
    damage: 28.,
    interval: 0.105,
    range: 100.,
    reload: 2.1,
    recoil: 0.014,
    spread: 0.012,
    magazine: 30,
    pellets: 1,
    aim_spread: 0.25,
    automatic: true,
    burst: 1,
    speed: 1.,
};
/// Seconds between the rounds of one burst.
pub const BURST_INTERVAL: f32 = 0.065;
pub const WEAPONS: [Weapon; fiveplay_net::GUNS] = [
    RIFLE,
    Weapon {
        name: "VECTOR / SMG",
        damage: 19.,
        interval: 0.067,
        range: 65.,
        reload: 1.7,
        recoil: 0.010,
        spread: 0.023,
        magazine: 35,
        pellets: 1,
        ..RIFLE
    },
    Weapon {
        name: "SPECTRE / SNIPER",
        damage: 90.,
        interval: 1.1,
        range: 200.,
        reload: 2.8,
        recoil: 0.07,
        spread: 0.002,
        magazine: 5,
        pellets: 1,
        automatic: false,
        ..RIFLE
    },
    Weapon {
        name: "BREACH / SHOTGUN",
        damage: 16.,
        interval: 0.8,
        range: 35.,
        reload: 2.5,
        recoil: 0.06,
        spread: 0.085,
        magazine: 8,
        pellets: 8,
        automatic: false,
        ..RIFLE
    },
    Weapon {
        name: "P-12 / SIDEARM",
        damage: 34.,
        interval: 0.26,
        range: 75.,
        reload: 1.3,
        recoil: 0.025,
        spread: 0.015,
        magazine: 12,
        pellets: 1,
        automatic: false,
        ..RIFLE
    },
    Weapon {
        name: "TITAN / MACHINE GUN",
        damage: 25.,
        interval: 0.09,
        range: 110.,
        reload: 4.2,
        recoil: 0.012,
        spread: 0.026,
        magazine: 80,
        speed: 0.85,
        ..RIFLE
    },
    Weapon {
        name: "TRIDENT / BURST",
        damage: 31.,
        // On average, over a burst and the pause after it.
        interval: 0.15,
        range: 120.,
        reload: 2.2,
        recoil: 0.013,
        spread: 0.007,
        magazine: 27,
        automatic: false,
        burst: 3,
        ..RIFLE
    },
    // Silent, and its bolt has to get there first (see `bolts`).
    Weapon {
        name: "VIPER / CROSSBOW",
        damage: 100.,
        interval: 1.5,
        range: 90.,
        reload: 1.6,
        recoil: 0.02,
        spread: 0.006,
        magazine: 1,
        aim_spread: 0.1,
        automatic: false,
        ..RIFLE
    },
    // Lobs shells that go off where they land (see `grenades`).
    Weapon {
        name: "HAVOC / LAUNCHER",
        damage: fiveplay_net::grenade::SHELL_DAMAGE,
        interval: 0.9,
        range: 80.,
        reload: 3.2,
        recoil: 0.045,
        spread: 0.012,
        magazine: 4,
        automatic: false,
        speed: 0.9,
        ..RIFLE
    },
    // Stops everything from the front; firing shoves.
    Weapon {
        name: "BULWARK / RIOT SHIELD",
        damage: 50.,
        interval: 0.8,
        range: 2.6,
        reload: 1.,
        recoil: 0.01,
        spread: 0.,
        magazine: 1,
        automatic: false,
        speed: 0.8,
        ..RIFLE
    },
];
/// Each gun's recoil pattern: how far every shot of a spray kicks the view
/// up and to the right, in multiples of the gun's `recoil`. It is the same
/// every time, so it can be learned and pulled against; a spray longer than
/// the pattern repeats its last `RECOIL_TAIL` steps.
const RECOIL: [&[(f32, f32)]; fiveplay_net::GUNS] = [
    // Assault rifle: straight up, then right, then a long sweep left.
    &[
        (0.8, 0.),
        (1.1, 0.1),
        (1.2, 0.),
        (1.2, 0.2),
        (1., 0.5),
        (0.8, 0.8),
        (0.6, 0.8),
        (0.5, 0.2),
        (0.5, -0.5),
        (0.4, -0.9),
        (0.4, -1.),
        (0.3, -0.9),
        (0.4, -0.3),
        (0.3, 0.6),
        (0.3, 0.9),
        (0.3, 0.7),
    ],
    // SMG: light, drifting left, then swinging.
    &[
        (0.8, 0.),
        (0.9, -0.2),
        (0.9, -0.4),
        (0.8, -0.6),
        (0.7, -0.6),
        (0.6, -0.2),
        (0.5, 0.5),
        (0.4, 0.8),
        (0.4, 0.8),
        (0.3, 0.2),
        (0.3, -0.7),
        (0.3, -0.7),
        (0.3, 0.3),
    ],
    &[(1., 0.)],
    &[(1., 0.)],
    &[(1., 0.), (1., 0.15), (1., -0.15)],
    // Machine gun: heavy start, then a wide slow figure.
    &[
        (1.4, 0.),
        (1.4, -0.3),
        (1.2, -0.5),
        (1., -0.7),
        (0.8, -0.8),
        (0.6, -0.4),
        (0.4, 0.4),
        (0.4, 1.),
        (0.3, 1.1),
        (0.3, 1.),
        (0.3, 0.3),
        (0.3, -0.6),
        (0.3, -1.1),
        (0.3, -0.7),
    ],
    // Burst rifle: every burst climbs and leans right.
    &[(0.6, 0.1), (1., 0.3), (1.2, 0.5)],
    &[(1., 0.)],
    &[(1., 0.)],
    &[(1., 0.)],
];
/// Steps at the end of a pattern that repeat in a longer spray.
const RECOIL_TAIL: usize = 6;
/// Seconds without firing after which the pattern starts over.
const RECOIL_RESET: f32 = 0.28;
/// The view kick (up, right) of the `shot`th round of a spray.
pub fn recoil_step(weapon: usize, shot: usize) -> (f32, f32) {
    let pattern = RECOIL[weapon];
    let n = pattern.len();
    let i = if shot < n {
        shot
    } else {
        let tail = RECOIL_TAIL.min(n);
        n - tail + (shot - n) % tail
    };
    pattern[i]
}
#[derive(Resource)]
pub struct Arsenal {
    pub selected: usize,
    pub ammo: [u32; WEAPONS.len()],
    pub reserve: [u32; WEAPONS.len()],
    /// The guns one has (bits): all of them, except in battle royale.
    pub owned: u16,
    /// What is fitted to each gun (Loadout).
    pub attachments: [Attachment; WEAPONS.len()],
    /// Each gun's paint (see `skins`).
    pub skins: [usize; WEAPONS.len()],
    /// What the soldier wears (see `suits`).
    pub suit: crate::suits::Suit,
    pub cooldown: f32,
    pub reload: f32,
    /// Rounds of the current burst still to fire.
    pub burst: u32,
    /// Shots so far in this spray, and seconds since the last one.
    pub spray: usize,
    pub since_shot: f32,
    /// Seconds until the knife can swing again.
    pub melee: f32,
    pub seed: u64,
    /// Animation (see `hold`): the kick of the last shot, taking the weapon
    /// in hand and a shove with the shield, each 1 to 0.
    pub kick: f32,
    pub draw: f32,
    pub shove: f32,
    /// A shell leaving the launcher, for `grenades` to fly: (yaw, pitch).
    pub shell: Option<(f32, f32)>,
}
/// Reserve rounds of a fresh deploy.
const RESERVE: [u32; WEAPONS.len()] = [180, 210, 30, 48, 72, 160, 135, 16, 8, 0];
impl Default for Arsenal {
    fn default() -> Self {
        Self {
            selected: 0,
            ammo: WEAPONS.map(|w| w.magazine),
            reserve: RESERVE,
            owned: u16::MAX,
            attachments: default(),
            skins: default(),
            suit: default(),
            cooldown: 0.,
            reload: 0.,
            burst: 0,
            spray: 0,
            since_shot: 9.,
            melee: 0.,
            seed: 42,
            kick: 0.,
            draw: 1.,
            shove: 0.,
            shell: None,
        }
    }
}
impl Arsenal {
    /// Gun `i` with its attachment.
    pub fn gun(&self, i: usize) -> Weapon {
        self.fitted(i).fit(WEAPONS[i])
    }
    /// What is on gun `i`: nothing, if what was picked does not fit it.
    pub fn fitted(&self, i: usize) -> Attachment {
        Some(self.attachments[i])
            .filter(|a| a.fits(i))
            .unwrap_or_default()
    }
    pub fn attachment(&self) -> Attachment {
        self.fitted(self.selected)
    }
    /// Full ammunition for a new life, keeping the weapon in hand and the
    /// attachments and skins.
    pub fn deploy(&mut self) {
        *self = Self {
            selected: self.selected,
            attachments: self.attachments,
            skins: self.skins,
            suit: self.suit,
            ..default()
        };
        self.ammo = std::array::from_fn(|i| self.gun(i).magazine);
    }
    pub fn has(&self, i: usize) -> bool {
        self.owned & (1 << i) != 0
    }
    /// Battle royale: only the gun everyone drops with.
    pub fn strip(&mut self) {
        self.owned = 1 << FIRST_GUN;
        self.select(FIRST_GUN);
    }
    /// The guns the server says one has; new ones come loaded.
    pub fn own(&mut self, guns: u16) {
        for i in (0..WEAPONS.len()).filter(|i| guns & (1 << i) != 0) {
            if !self.has(i) {
                self.ammo[i] = self.gun(i).magazine;
                self.reserve[i] = RESERVE[i] / 2;
            }
        }
        // Never fewer: a snapshot can be older than the last find.
        self.owned |= guns;
    }
    /// Found gun `i`: into the hands, if all one had was the first; its
    /// rounds, if one has it already.
    pub fn find(&mut self, i: usize) {
        if self.has(i) {
            self.reserve[i] = (self.reserve[i] + RESERVE[i] / 2).min(RESERVE[i]);
            return;
        }
        self.own(self.owned | 1 << i);
        if self.selected == FIRST_GUN && i != SHIELD {
            self.select(i);
        }
    }
    /// The next gun one has, forwards or back.
    fn step(&self, by: i32) -> usize {
        let count = WEAPONS.len() as i32;
        let mut i = self.selected as i32;
        loop {
            i = (i + by).rem_euclid(count);
            if self.has(i as usize) || i as usize == self.selected {
                return i as usize;
            }
        }
    }
    /// Takes gun `i` in hand (its reload and burst start afresh).
    fn select(&mut self, i: usize) {
        self.selected = i;
        self.reload = 0.;
        self.burst = 0;
        self.spray = 0;
        self.draw = 1.;
    }
    fn complete_reload(&mut self) {
        let i = self.selected;
        let amount = self
            .gun(i)
            .magazine
            .saturating_sub(self.ammo[i])
            .min(self.reserve[i]);
        self.ammo[i] += amount;
        self.reserve[i] -= amount;
    }
    /// Switches to `weapon` with a full magazine and reserve (Gun Game).
    pub fn promote(&mut self, weapon: usize) {
        if self.selected != weapon {
            self.select(weapon);
            self.ammo[weapon] = self.gun(weapon).magazine;
            self.reserve[weapon] = RESERVE[weapon];
            self.cooldown = self.cooldown.max(0.25);
        }
    }
    /// Any weapon's reserve below what a fresh deploy carries.
    pub fn needs_ammo(&self) -> bool {
        (0..WEAPONS.len()).any(|i| self.has(i) && self.needs_rounds(i))
    }
    pub fn needs_rounds(&self, i: usize) -> bool {
        self.reserve[i] < RESERVE[i]
    }
    /// Tops every weapon's reserve back up to a fresh deploy's (an ammo
    /// crate); never takes ammunition away.
    pub fn refill(&mut self) {
        for i in 0..WEAPONS.len() {
            self.reserve[i] = self.reserve[i].max(RESERVE[i]);
        }
    }
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.seed >> 32) as u32 as f32 / u32::MAX as f32) * 2. - 1.
    }
}
/// The weapon a Gun Game player uses after `kills` kills.
pub fn gun_game_weapon(kills: u32) -> usize {
    fiveplay_net::gun_weapon(kills.min(u16::MAX as u32) as u16) as usize
}
/// Hit zone reported to the server: 0 head, 1 body, 2 legs.
pub fn zone(head: bool, multiplier: f32) -> u8 {
    if head {
        0
    } else if multiplier >= 1. {
        1
    } else {
        2
    }
}
#[derive(Component)]
pub struct ViewGun;
/// The first-person model for one weapon slot.
#[derive(Component)]
pub struct GunSkin(pub usize);
/// Each weapon's first-person model, in metres. Its origin is the top of the
/// grip and it faces +Z; the other points are (height, distance ahead).
struct ViewModel {
    model: Model,
    /// Where the grip is, seen from the usual spot.
    at: Vec3,
    /// The underside of the handguard, where the left hand goes.
    guard: (f32, f32),
    /// Where a silencer, scope and magazine are fitted.
    muzzle: (f32, f32),
    rail: (f32, f32),
    well: (f32, f32),
}
const fn view(
    model: Model,
    at: Vec3,
    guard: (f32, f32),
    muzzle: (f32, f32),
    rail: (f32, f32),
    well: (f32, f32),
) -> ViewModel {
    ViewModel {
        model,
        at,
        guard,
        muzzle,
        rail,
        well,
    }
}
/// Where a gun's grip is, seen from `ViewGun`.
const GUN_AT: Vec3 = Vec3::new(-0.085, 0.03, 0.26);
const VIEW_MODELS: [ViewModel; WEAPONS.len()] = [
    view(
        Model::GunAssault,
        Vec3::ZERO,
        (0.044, 0.27),
        (0.078, 0.546),
        (0.117, 0.02),
        (-0.01, 0.112),
    ),
    view(
        Model::GunSmg,
        Vec3::new(-0.01, 0., -0.04),
        (0.043, 0.195),
        (0.07, 0.34),
        (0.109, 0.02),
        (0.01, 0.09),
    ),
    view(
        Model::GunSniper,
        Vec3::new(0., -0.01, 0.),
        (0.02, 0.22),
        (0.082, 0.637),
        (0.158, 0.035),
        (0., 0.125),
    ),
    view(
        Model::GunShotgun,
        Vec3::ZERO,
        (0.026, 0.265),
        (0.092, 0.49),
        (0.121, 0.03),
        (0.01, 0.12),
    ),
    view(
        Model::GunSidearm,
        Vec3::new(-0.02, 0., -0.12),
        (-0.06, 0.012),
        (0.052, 0.155),
        (0.072, 0.03),
        (-0.085, -0.03),
    ),
    view(
        Model::GunMachine,
        Vec3::new(0., -0.02, 0.02),
        (0.044, 0.29),
        (0.078, 0.605),
        (0.141, 0.02),
        (-0.02, 0.12),
    ),
    view(
        Model::GunBurst,
        Vec3::new(0., 0., -0.02),
        (-0.006, 0.17),
        (0.068, 0.46),
        (0.138, 0.01),
        (-0.04, -0.125),
    ),
    view(
        Model::GunCrossbow,
        Vec3::new(0., -0.01, 0.),
        (0.034, 0.2),
        (0.09, 0.44),
        (0.139, -0.01),
        (0., 0.1),
    ),
    view(
        Model::GunLauncher,
        Vec3::new(0., -0.01, 0.),
        (-0.056, 0.298),
        (0.088, 0.45),
        (0.143, 0.04),
        (0., 0.14),
    ),
    // Held low and to the middle, so there is something to see over it.
    view(
        Model::GunShield,
        Vec3::new(-0.05, -0.26, -0.06),
        (-0.1, 0.09),
        (0., 0.2),
        (0.4, 0.17),
        (0., 0.1),
    ),
];
/// The model of weapon `i`, for the soldiers holding it.
pub fn model(i: usize) -> Model {
    VIEW_MODELS[i.min(WEAPONS.len() - 1)].model
}
/// A scope, silencer or magazine on a first-person gun: (gun, attachment).
#[derive(Component)]
pub struct AttachmentPart(usize, Attachment);
/// The knife hand, shown while it swings.
#[derive(Component)]
pub struct Knife;
/// The left hand on a gun, and where it belongs.
#[derive(Component)]
pub struct LeftHand(Transform);
/// Adds the hands holding gun `i`, and the attachments it can have.
fn gun_parts(gun: &mut ChildSpawnerCommands, models: &Models, i: usize) {
    let view = &VIEW_MODELS[i];
    models.add(gun, view.model);
    models.add(gun, Model::RightArm);
    let on = |(y, z): (f32, f32)| Transform::from_xyz(0., y, z);
    gun.spawn((
        LeftHand(on(view.guard)),
        on(view.guard),
        Visibility::Inherited,
    ))
    .with_children(|p| models.add(p, Model::LeftArm));
    for (kind, model, at) in [
        (Attachment::Scope, Model::Scope, view.rail),
        (Attachment::Silencer, Model::Silencer, view.muzzle),
        (Attachment::Magazine, Model::Magazine, view.well),
    ] {
        gun.spawn((AttachmentPart(i, kind), on(at), Visibility::Hidden))
            .with_children(|p| models.add(p, model));
    }
}
/// Shows only the selected weapon's model, with what is fitted to it.
pub fn skins(
    arsenal: Res<Arsenal>,
    player: Single<&Player>,
    mut skins: Query<(&GunSkin, &mut Visibility), Without<AttachmentPart>>,
    mut parts: Query<(&AttachmentPart, &mut Visibility)>,
) {
    for (part, mut visibility) in &mut parts {
        let target = if arsenal.fitted(part.0) == part.1 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != target {
            *visibility = target;
        }
    }
    for (skin, mut visibility) in &mut skins {
        let target = if skin.0 == arsenal.selected && !player.gliding {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != target {
            *visibility = target;
        }
    }
}
/// Does bot `id` stop what comes from `from` with a riot shield?
pub fn blocked<F: bevy::ecs::query::QueryFilter>(
    bots: &Query<(&mut Bot, &Transform), F>,
    id: usize,
    from: Vec3,
) -> bool {
    bots.iter().any(|(b, tr)| {
        b.index == id
            && b.weapon == SHIELD
            && fiveplay_net::combat::shield_blocks(
                b.yaw,
                [tr.translation.x, tr.translation.z],
                [from.x, from.z],
            )
    })
}
/// Offline damage by the player to bot `id`. Returns true for a kill, which
/// it records with `weapon` (a kill-feed index).
pub fn strike<F: bevy::ecs::query::QueryFilter>(
    bots: &mut Query<(&mut Bot, &Transform), F>,
    (session, career, board): (&mut Session, &mut crate::save::Career, &mut Scoreboard),
    id: usize,
    damage: f32,
    head: bool,
    weapon: usize,
) -> bool {
    session.hit = 0.15;
    for (mut bot, _) in bots.iter_mut() {
        if bot.index != id || bot.health <= 0. {
            continue;
        }
        if !bot.hurt(damage, PLAYER) {
            return false;
        }
        board.record(session, career, PLAYER, bot.id(), head);
        board.set_last_weapon(weapon);
        session.notice = format!(
            "{}  /  {}",
            if head { "HEADSHOT" } else { "ELIMINATED" },
            score::name(id + 1)
        );
        session.notice_time = 2.5;
        return true;
    }
    false
}
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut session: ResMut<Session>,
    (mut career, mut board, mut waves): (
        ResMut<crate::save::Career>,
        ResMut<Scoreboard>,
        ResMut<crate::horde::Waves>,
    ),
    settings: Res<Settings>,
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<&mut Player>,
    camera: Single<(Entity, &Transform), With<ArenaCamera>>,
    mut bots: Query<(&mut Bot, &Transform), Without<ArenaCamera>>,
    spatial: SpatialQuery,
    // Grouped: Bevy systems accept at most 16 parameters.
    (palette, models, pad, mut rumble, mut net, mut range): (
        Res<Palette>,
        Res<Models>,
        Res<crate::gamepad::Pad>,
        MessageWriter<bevy::input::gamepad::GamepadRumbleRequest>,
        ResMut<crate::net::Net>,
        ResMut<crate::practice::Range>,
    ),
    mut meshes: ResMut<Assets<Mesh>>,
    (guns, mut knife): (
        Query<(), With<ViewGun>>,
        Query<(&mut Transform, &mut Visibility), (With<Knife>, Without<ArenaCamera>, Without<Bot>)>,
    ),
) {
    if session.screen != Screen::Playing {
        return;
    }
    if guns.is_empty() {
        commands.entity(camera.0).with_children(|c| {
            c.spawn((
                ViewGun,
                Transform::from_xyz(0.28, -0.25, -0.65),
                Visibility::Inherited,
            ))
            .with_children(|g| {
                // One gun per weapon; `skins` shows the selected one. The
                // models face +Z and are turned to face -Z.
                for (i, view) in VIEW_MODELS.iter().enumerate() {
                    g.spawn((
                        GunSkin(i),
                        // Angled slightly inward, so the barrel points at
                        // what the crosshair is on.
                        Transform::from_translation(GUN_AT + view.at).with_rotation(
                            Quat::from_euler(EulerRot::YXZ, std::f32::consts::PI + 0.1, -0.05, 0.),
                        ),
                        Visibility::Hidden,
                    ))
                    .with_children(|g| gun_parts(g, &models, i));
                }
            });
            // The knife, out of view until it swings.
            c.spawn((
                Knife,
                Transform::from_xyz(0.45, -0.35, -0.5),
                Visibility::Hidden,
            ))
            .with_children(|k| {
                k.spawn((
                    Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                    Visibility::Inherited,
                ))
                .with_children(|k| {
                    models.add(k, Model::Knife);
                    models.add(k, Model::RightArm);
                });
            });
        });
    }
    let dt = time.delta_secs();
    arsenal.cooldown = (arsenal.cooldown - dt).max(0.);
    arsenal.melee = (arsenal.melee - dt).max(0.);
    arsenal.since_shot += dt;
    if arsenal.since_shot > RECOIL_RESET {
        arsenal.spray = 0;
    }
    // Gun Game picks the weapon from the player's kills; no switching.
    let gun_game = session.mode == Mode::GunGame;
    if gun_game {
        arsenal.promote(gun_game_weapon(board.kills[PLAYER]));
        // Never stranded without ammunition.
        let w = arsenal.selected;
        let full = arsenal.gun(w).magazine;
        arsenal.reserve[w] = arsenal.reserve[w].max(full);
    }
    for (i, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ]
    .iter()
    .enumerate()
    {
        // Re-pressing the current weapon's key must not cancel its reload.
        if keys.just_pressed(*key) && arsenal.selected != i && !gun_game && arsenal.has(i) {
            arsenal.select(i);
        }
    }
    // Mouse wheel, or the controller's bumpers / Y / D-pad.
    let step = if wheel.delta.y > 0. || pad.prev_weapon {
        -1
    } else if wheel.delta.y < 0. || pad.next_weapon {
        1
    } else {
        0
    };
    if step != 0 && !gun_game {
        let next = arsenal.step(step);
        if next != arsenal.selected {
            arsenal.select(next);
        }
    }
    // Both hands on the glider.
    if player.gliding {
        return;
    }
    let index = arsenal.selected;
    let weapon = arsenal.gun(index);
    let attachment = arsenal.attachment();
    player.shield = index == SHIELD;

    // The knife: a quick swing that interrupts a reload.
    let swing = settings
        .bindings
        .just_pressed(&keys, crate::controls::Bind::Melee)
        || pad.melee;
    // The riot shield's shove is the same, with the shield.
    let shove = index == SHIELD
        && arsenal.cooldown == 0.
        && arsenal.melee == 0.
        && (mouse.just_pressed(MouseButton::Left) || pad.fire_just);
    if (swing && arsenal.melee == 0. || shove) && !net.chat_open {
        let (reach, with) = if shove {
            arsenal.shove = 1.;
            (weapon.range, SHIELD)
        } else {
            arsenal.melee = MELEE_COOLDOWN;
            (MELEE_RANGE, WEAPON_MELEE as usize)
        };
        arsenal.reload = 0.;
        arsenal.burst = 0;
        arsenal.cooldown = arsenal
            .cooldown
            .max(if shove { weapon.interval } else { 0.35 });
        crate::audio::play(&mut commands, &settings, 0.6, |b| b.knife.clone());
        let (eye, forward) = (camera.1.translation, *camera.1.forward());
        let reached = bots
            .iter()
            .filter(|(b, _)| b.health > 0. && score::enemies(session.mode, PLAYER, b.id()))
            .map(|(b, tr)| (b.index, tr.translation + Vec3::Y * 1.2, b.yaw))
            .chain(waves.targets())
            .filter_map(|(id, chest, yaw)| {
                let to = chest - eye;
                let d = to.length();
                let ahead = forward.dot(to / d.max(0.01)) > 0.65;
                (d < reach && ahead && crate::ai::visible(&spatial, eye, eye + to))
                    .then_some((d, id, chest, yaw))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let stopped = reached.is_some_and(|r| blocked(&bots, r.1, eye));
        if stopped || (shove && reached.is_some()) {
            crate::audio::play(&mut commands, &settings, 0.8, move |b| {
                if stopped {
                    b.shield.clone()
                } else {
                    b.shots[SHIELD].clone()
                }
            });
        }
        if let Some((_, id, at, facing)) = reached.filter(|_| !stopped) {
            let damage = if shove {
                weapon.damage
            } else {
                melee_damage(player.yaw, facing)
            };
            let mut dealt = crate::feedback::Dealt::default();
            dealt.add(id, damage, false, at);
            dealt.show(&mut commands);
            session.hit = 0.15;
            let mut killed = false;
            if net.active() {
                if let Some(victim) = crate::horde::zombie(id).or(net.server_id(id)) {
                    let tick = net.view_tick();
                    net.queue(ClientMsg::Hit {
                        victim,
                        weapon: with as u8,
                        zone: 1,
                        tick,
                    });
                }
            } else if crate::horde::zombie(id).is_some() {
                killed = waves.hurt(id, damage, &mut session, &mut board);
            } else {
                killed = strike(
                    &mut bots,
                    (&mut session, &mut career, &mut board),
                    id,
                    damage,
                    false,
                    with,
                );
            }
            crate::feedback::hit_sound(&mut commands, &settings, killed, false);
        }
    }
    // Swings in from the right over the first third of its cooldown.
    let t = 1. - arsenal.melee / MELEE_COOLDOWN;
    let swinging = arsenal.melee > 0. && t < 0.4;
    for (mut tr, mut visibility) in &mut knife {
        *visibility = if swinging {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let k = (t / 0.4).clamp(0., 1.);
        let reach = (k * std::f32::consts::PI).sin();
        tr.translation = Vec3::new(0.34 - 0.5 * k, -0.2, -0.38 - 0.22 * reach);
        tr.rotation = Quat::from_rotation_y(-0.7 + 1.7 * k) * Quat::from_rotation_z(-0.5);
    }
    if swinging || index == SHIELD {
        return;
    }
    if arsenal.reload > 0. {
        arsenal.reload = (arsenal.reload - dt).max(0.);
        if arsenal.reload == 0. {
            arsenal.complete_reload();
            crate::audio::reload_ready(&mut commands, &settings);
        }
        return;
    }
    if (settings
        .bindings
        .just_pressed(&keys, crate::controls::Bind::Reload)
        || pad.reload)
        && arsenal.ammo[index] < weapon.magazine
        && arsenal.reserve[index] > 0
    {
        arsenal.reload = weapon.reload;
        arsenal.burst = 0;
        crate::audio::reload_start(&mut commands, &settings);
        return;
    }
    // The crossbow is always drawn again after a shot.
    if weapon.magazine == 1
        && arsenal.ammo[index] == 0
        && arsenal.reserve[index] > 0
        && arsenal.since_shot > 0.3
    {
        arsenal.reload = weapon.reload;
        crate::audio::reload_start(&mut commands, &settings);
        return;
    }
    let shoot = arsenal.burst > 0
        || if weapon.automatic {
            mouse.pressed(MouseButton::Left) || pad.fire
        } else {
            mouse.just_pressed(MouseButton::Left) || pad.fire_just
        };
    if shoot && arsenal.ammo[index] == 0 && arsenal.reserve[index] > 0 {
        // Pulling the trigger on an empty magazine starts a reload.
        arsenal.reload = weapon.reload;
        arsenal.burst = 0;
        crate::audio::reload_start(&mut commands, &settings);
        return;
    }
    if arsenal.ammo[index] == 0 {
        arsenal.burst = 0;
        return;
    }
    if !shoot || arsenal.cooldown > 0. {
        return;
    }
    arsenal.ammo[index] -= 1;
    if weapon.burst > 1 {
        if arsenal.burst == 0 {
            arsenal.burst = weapon.burst;
        }
        arsenal.burst -= 1;
        // The pause after the last round makes up the average interval.
        arsenal.cooldown = if arsenal.burst > 0 {
            BURST_INTERVAL
        } else {
            weapon.interval * weapon.burst as f32 - BURST_INTERVAL * (weapon.burst - 1) as f32
        };
    } else {
        arsenal.cooldown = weapon.interval;
    }
    let silent = attachment == Attachment::Silencer;
    crate::audio::shot(&mut commands, &settings, index, silent);
    let origin = camera.1.translation;
    let base = camera.1.rotation;
    let ads = if mouse.pressed(MouseButton::Right) || pad.aim {
        weapon.aim_spread
    } else {
        1.
    };
    if index == CROSSBOW || index == LAUNCHER {
        let sway = Quat::from_euler(
            EulerRot::XYZ,
            arsenal.random() * weapon.spread * ads,
            arsenal.random() * weapon.spread * ads,
            0.,
        );
        let dir = base * sway * Vec3::NEG_Z;
        if index == LAUNCHER {
            arsenal.shell = Some(((-dir.x).atan2(-dir.z), dir.y.clamp(-1., 1.).asin()));
        } else {
            crate::bolts::spawn(&mut commands, &models, origin + dir * 0.4, dir, true);
            crate::replay::note(crate::replay::Event::Shot {
                id: 0,
                from: origin + dir * 0.6,
                to: origin + dir * weapon.range,
            });
            net.queue(ClientMsg::Shot {
                from: (origin + dir * 0.6).to_array(),
                to: (origin + dir * weapon.range).to_array(),
                silent: true,
            });
        }
        if session.mode == Mode::Range {
            range.shot(arsenal.spray, player.yaw, player.pitch, false, false);
        }
        arsenal.kick = 1.;
        arsenal.since_shot = 0.;
        player.pitch = (player.pitch + weapon.recoil).min(1.5);
        crate::gamepad::rumble(&pad, &mut rumble, weapon.recoil * 6., 0.25, 0.07);
        return;
    }
    let mut hurt = false;
    let mut killed = false;
    let mut headshot = false;
    let mut dealt = crate::feedback::Dealt::default();
    for _ in 0..weapon.pellets {
        let direction =
            base * Quat::from_euler(
                EulerRot::XYZ,
                arsenal.random() * weapon.spread * ads,
                arsenal.random() * weapon.spread * ads,
                0.,
            ) * Vec3::NEG_Z;
        let dir = Dir3::new(direction).unwrap();
        let wall = spatial
            .cast_ray(
                origin,
                dir,
                weapon.range,
                true,
                &SpatialQueryFilter::default(),
            )
            .map_or(weapon.range, |h| h.distance);
        let mut nearest = wall;
        let mut victim = None;
        for (bot, tr) in &bots {
            if bot.health <= 0. || !score::enemies(session.mode, PLAYER, bot.id()) {
                continue;
            }
            let hit = crate::combat::hit_soldier(origin, direction, tr.translation);
            if let Some((distance, mult, head)) = hit {
                if distance < nearest {
                    nearest = distance;
                    victim = Some((bot.index, mult, head));
                }
            }
        }
        if let Some((distance, mult, head, id)) = waves.hit(origin, direction)
            && distance < nearest
        {
            nearest = distance;
            victim = Some((id, mult, head));
        }
        if let Some((id, _, _)) = victim
            && blocked(&bots, id, origin)
        {
            victim = None;
            let at = origin + direction * nearest;
            crate::audio::play_at(&mut commands, &settings, at, (0.8, 30., 0.), |b| {
                b.shield.clone()
            });
        }
        if let Some((id, mult, head)) = victim {
            dealt.add(id, weapon.damage * mult, head, origin + direction * nearest);
            headshot |= head;
        }
        if let Some((id, mult, head)) = victim
            && net.active()
        {
            // Online the server decides: report the hit and show the marker.
            if let Some(server_id) = crate::horde::zombie(id).or(net.server_id(id)) {
                let tick = net.view_tick();
                net.queue(ClientMsg::Hit {
                    victim: server_id,
                    weapon: index as u8,
                    zone: zone(head, mult),
                    tick,
                });
                hurt = true;
                session.hit = 0.15;
            }
        } else if let Some((id, mult, head)) =
            victim.filter(|v| crate::horde::zombie(v.0).is_some())
        {
            hurt = true;
            session.hit = 0.15;
            if waves.hurt(id, weapon.damage * mult, &mut session, &mut board) {
                killed = true;
                if head {
                    session.notice = "HEADSHOT".into();
                    session.notice_time = 1.2;
                }
            }
        } else if let Some((id, mult, head)) = victim {
            hurt = true;
            killed |= strike(
                &mut bots,
                (&mut session, &mut career, &mut board),
                id,
                weapon.damage * mult,
                head,
                index,
            );
        }
        let end = origin + direction * nearest;
        let start = origin + base * Vec3::new(0.25, -0.2, -0.9);
        let length = (end - start).length();
        crate::replay::note(crate::replay::Event::Shot {
            id: 0,
            from: start,
            to: end,
        });
        net.queue(ClientMsg::Shot {
            from: start.to_array(),
            to: end.to_array(),
            silent,
        });
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.015, 0.015, length))),
            MeshMaterial3d(palette.blue.clone()),
            Transform::from_translation((start + end) * 0.5).looking_at(end, Vec3::Y),
            Effect(0.045),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.06))),
            MeshMaterial3d(palette.orange.clone()),
            Transform::from_translation(end),
            // On the practice range marks stay, to show the spray.
            Effect(if session.mode == Mode::Range && victim.is_none() {
                6.
            } else {
                0.12
            }),
        ));
    }
    if hurt {
        // Online the kill chime waits for the server's word (see `net`).
        crate::feedback::hit_sound(&mut commands, &settings, killed, headshot);
    }
    dealt.show(&mut commands);
    arsenal.kick = 1.;
    commands.spawn((
        PointLight {
            color: Color::srgb(1., 0.65, 0.2),
            // A silencer hides most of the flash.
            intensity: if silent { 2500. } else { 16000. },
            range: 4.,
            ..default()
        },
        Transform::from_translation(origin + base * Vec3::NEG_Z),
        Effect(0.045),
    ));
    if session.mode == Mode::Range {
        range.shot(arsenal.spray, player.yaw, player.pitch, hurt, headshot);
    }
    // The same kick for the same shot of a spray, every time.
    let (up, right) = recoil_step(index, arsenal.spray);
    arsenal.spray += 1;
    arsenal.since_shot = 0.;
    player.pitch = (player.pitch + up * weapon.recoil).min(1.5);
    player.yaw -= right * weapon.recoil;
    // A short kick on the controller, stronger for heavy weapons.
    crate::gamepad::rumble(&pad, &mut rumble, weapon.recoil * 6., 0.25, 0.07);
}
/// How the first-person weapon was held a moment ago.
#[derive(Default)]
pub struct Hold {
    aim: f32,
    run: f32,
    climb: f32,
    knife: f32,
    drop: f32,
    lean: f32,
    stride: f32,
    sway: Vec2,
    view: Vec2,
}
/// 0 to 1 with a soft start and end.
fn smooth(k: f32) -> f32 {
    let k = k.clamp(0., 1.);
    k * k * (3. - 2. * k)
}
/// How far into a reload the weapon is lowered and the left hand is away,
/// for a reload that is `t` (0 to 1) done.
fn reload_pose(t: f32) -> (f32, f32) {
    let lowered = smooth(t / 0.16) * smooth((1. - t) / 0.14);
    let away = smooth((t - 0.14) / 0.18) * smooth((0.74 - t) / 0.2);
    (lowered, away)
}
/// Moves the first-person weapon: drawing it, aiming, recoil, reloading,
/// walking, running, turning, sliding, climbing and shoving.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn hold(
    time: Res<Time>,
    session: Res<Session>,
    replays: Res<crate::replay::Replays>,
    mut arsenal: ResMut<Arsenal>,
    player: Single<&Player>,
    mouse: Res<ButtonInput<MouseButton>>,
    pad: Res<crate::gamepad::Pad>,
    mut guns: Query<&mut Transform, With<ViewGun>>,
    mut hands: Query<(&LeftHand, &mut Transform), Without<ViewGun>>,
    mut was: Local<Hold>,
) {
    let watching = session.screen == Screen::Replay && replays.through_eyes();
    if session.screen != Screen::Playing && !watching {
        for mut tr in &mut guns {
            tr.scale = Vec3::ZERO;
        }
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    arsenal.kick *= (-13. * dt).exp();
    arsenal.draw = (arsenal.draw - dt / 0.32).max(0.);
    arsenal.shove = (arsenal.shove - dt / 0.42).max(0.);
    let index = arsenal.selected;
    let reload = arsenal.reload / arsenal.gun(index).reload.max(0.1);
    let speed = Vec2::new(player.velocity.x, player.velocity.z).length();
    let aiming = (mouse.pressed(MouseButton::Right) || pad.aim) && index != SHIELD;
    let on_foot = player.grounded || player.wall.is_some();
    let running =
        on_foot && speed > 6.6 && !aiming && player.slide <= 0. && arsenal.since_shot > 0.4;
    let h = &mut *was;
    let toward = |now: &mut f32, want: f32, rate: f32| *now = now.lerp(want, ease(rate));
    toward(&mut h.aim, aiming as u8 as f32, 13.);
    toward(&mut h.run, running as u8 as f32, 9.);
    toward(&mut h.climb, player.climb.is_some() as u8 as f32, 16.);
    toward(
        &mut h.knife,
        (arsenal.melee > MELEE_COOLDOWN * 0.6) as u8 as f32,
        18.,
    );
    toward(&mut h.drop, player.velocity.y.clamp(-9., 7.), 9.);
    let lean = if player.slide > 0. { 0.28 } else { 0. } - player.tilt * 1.2;
    toward(&mut h.lean, lean, 10.);
    // Turning leaves the weapon a little behind.
    let view = Vec2::new(player.yaw, player.pitch);
    let turned = (view - h.view).clamp(Vec2::splat(-0.12), Vec2::splat(0.12));
    h.view = view;
    h.sway = (h.sway + turned * 0.5).clamp(Vec2::splat(-0.09), Vec2::splat(0.09));
    h.sway *= (-10. * dt).exp();
    if on_foot {
        h.stride += speed * dt * 1.45;
    }
    let pace = if on_foot { (speed / 9.).min(1.) } else { 0. };
    let steady = 1. - 0.88 * h.aim;
    let still = (time.elapsed_secs() * 1.6).sin() * 0.0025;
    let bob = Vec2::new(
        h.stride.sin() * 0.014 * (1. + h.run),
        -(h.stride * 2.).cos().abs() * 0.011 * (1. + h.run),
    ) * pace;

    let scoped = arsenal.attachment() == Attachment::Scope;
    let sight = Vec3::new(0., if scoped { -0.75 } else { -0.18 }, -0.65);
    let mut at = Vec3::new(0.28, -0.25, -0.65).lerp(sight, h.aim);
    let mut turn = Vec3::ZERO;
    at += Vec3::new(bob.x + h.sway.x * 0.5, bob.y + still - h.sway.y * 0.4, 0.) * steady;
    turn += Vec3::new(-h.sway.y, h.sway.x, h.sway.x * 1.5) * steady;
    at.y -= h.drop * 0.005 * steady;
    // Running: the barrel swings down and across.
    let run = smooth(h.run) * if index == SHIELD { 0.25 } else { 1. };
    at += Vec3::new(-0.05, -0.02, 0.03) * run;
    turn += Vec3::new(-0.22, 0.55, 0.12) * run;
    turn.z += h.lean;
    at.z += 0.13 * arsenal.kick;
    turn.x += 0.13 * arsenal.kick * steady.max(0.35);
    let (lowered, away) = if reload > 0. {
        reload_pose(1. - reload)
    } else {
        (0., 0.)
    };
    // A dip as the old magazine leaves and a knock as the new one goes in.
    let t = 1. - reload;
    let knock = if reload > 0. {
        (-((t - 0.3) / 0.05).powi(2)).exp() - 1.4 * (-((t - 0.72) / 0.045).powi(2)).exp()
    } else {
        0.
    };
    at += Vec3::new(-0.05, -0.05 - 0.02 * knock, 0.05) * lowered;
    turn += Vec3::new(0.3 - 0.05 * knock, 0.1, -0.5) * lowered;
    let away_now = away.max(h.climb);
    let draw = smooth(arsenal.draw);
    at.y -= 0.42 * draw + 0.45 * h.climb + 0.4 * h.knife;
    turn.x -= 0.8 * draw + 0.5 * h.climb;
    let push = (arsenal.shove * std::f32::consts::PI).sin();
    at += Vec3::new(-0.12, 0.07, -0.3) * push;
    turn.x += 0.15 * push;
    for mut tr in &mut guns {
        tr.scale = Vec3::ONE;
        tr.translation = at;
        tr.rotation = Quat::from_euler(EulerRot::YXZ, turn.y, turn.x, turn.z);
    }
    for (hand, mut tr) in &mut hands {
        *tr = hand.0;
        // Down to the belt for a fresh magazine, and back.
        tr.translation += Vec3::new(0.06, -0.26, -0.12) * away_now;
        tr.rotate_local_x(0.5 * away_now);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recoil_patterns_climb_then_settle_and_never_run_out() {
        for w in 0..WEAPONS.len() {
            assert_eq!(recoil_step(w, 3), recoil_step(w, 3));
            let mut x = 0.;
            for shot in 0..200 {
                let (up, right) = recoil_step(w, shot);
                assert!(up > 0. && up < 2., "always climbs");
                x += right;
            }
            // Long sprays sway around the middle instead of turning away.
            if WEAPONS[w].automatic {
                assert!(x.abs() < 25., "gun {w} drifts {x}");
            }
        }
    }
    #[test]
    fn a_reload_starts_and_ends_with_both_hands_on_the_gun() {
        for t in [0., 1.] {
            let (lowered, away) = reload_pose(t);
            assert!(lowered < 1e-4 && away < 1e-4);
        }
        assert!(reload_pose(0.45).0 > 0.95 && reload_pose(0.45).1 > 0.9);
    }
    #[test]
    fn attachments_that_do_not_fit_are_left_off() {
        let mut a = Arsenal::default();
        a.attachments = [Attachment::Magazine; WEAPONS.len()];
        assert_eq!(a.gun(SHIELD).magazine, WEAPONS[SHIELD].magazine);
        assert_eq!(a.fitted(CROSSBOW), Attachment::None);
        assert_eq!(a.fitted(0), Attachment::Magazine);
        a.attachments[CROSSBOW] = Attachment::Scope;
        assert_eq!(a.fitted(CROSSBOW), Attachment::Scope);
    }
    #[test]
    fn deploying_keeps_the_loadout_and_fills_the_magazines() {
        let mut a = Arsenal::default();
        a.selected = 1;
        a.attachments[1] = Attachment::Magazine;
        a.ammo = [0; WEAPONS.len()];
        a.deploy();
        assert_eq!(a.selected, 1);
        assert_eq!(a.attachments[1], Attachment::Magazine);
        assert_eq!(a.ammo[1], a.gun(1).magazine);
        assert!(a.ammo[1] > WEAPONS[1].magazine);
    }
    #[test]
    fn gun_game_promotion_refills_the_new_weapon() {
        let mut a = Arsenal::default();
        assert_eq!(gun_game_weapon(0), 0);
        assert_eq!(gun_game_weapon(6), 3);
        assert_eq!(gun_game_weapon(score::GUN_GAME_LIMIT), 4);
        a.ammo[3] = 0;
        a.reserve[3] = 0;
        a.reload = 1.;
        a.promote(3);
        assert_eq!(
            (a.selected, a.ammo[3], a.reload),
            (3, WEAPONS[3].magazine, 0.)
        );
        assert!(a.reserve[3] > 0);
    }
    #[test]
    fn reload_conserves_ammo_and_respects_capacity() {
        let mut a = Arsenal::default();
        a.ammo[0] = 7;
        let before = a.ammo[0] + a.reserve[0];
        a.complete_reload();
        assert_eq!(a.ammo[0], 30);
        assert_eq!(a.ammo[0] + a.reserve[0], before);
        let reserve = a.reserve[0];
        a.complete_reload();
        assert_eq!(a.reserve[0], reserve);
    }
    #[test]
    fn reload_with_insufficient_reserve_does_not_create_ammunition() {
        let mut a = Arsenal::default();
        a.selected = 2;
        a.ammo[2] = 0;
        a.reserve[2] = 2;
        a.complete_reload();
        assert_eq!((a.ammo[2], a.reserve[2]), (2, 0));
        assert_eq!(a.ammo[0], 30);
    }
}
