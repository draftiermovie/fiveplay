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
    /// What is fitted to each gun (Loadout).
    pub attachments: [Attachment; WEAPONS.len()],
    /// Each gun's paint (see `skins`).
    pub skins: [usize; WEAPONS.len()],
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
}
/// Reserve rounds of a fresh deploy.
const RESERVE: [u32; WEAPONS.len()] = [180, 210, 30, 48, 72, 160, 135];
impl Default for Arsenal {
    fn default() -> Self {
        Self {
            selected: 0,
            ammo: WEAPONS.map(|w| w.magazine),
            reserve: RESERVE,
            attachments: default(),
            skins: default(),
            cooldown: 0.,
            reload: 0.,
            burst: 0,
            spray: 0,
            since_shot: 9.,
            melee: 0.,
            seed: 42,
        }
    }
}
impl Arsenal {
    /// Gun `i` with its attachment.
    pub fn gun(&self, i: usize) -> Weapon {
        self.attachments[i].fit(WEAPONS[i])
    }
    pub fn attachment(&self) -> Attachment {
        self.attachments[self.selected]
    }
    /// Full ammunition for a new life, keeping the weapon in hand and the
    /// attachments and skins.
    pub fn deploy(&mut self) {
        *self = Self {
            selected: self.selected,
            attachments: self.attachments,
            skins: self.skins,
            ..default()
        };
        self.ammo = std::array::from_fn(|i| self.gun(i).magazine);
    }
    /// Takes gun `i` in hand (its reload and burst start afresh).
    fn select(&mut self, i: usize) {
        self.selected = i;
        self.reload = 0.;
        self.burst = 0;
        self.spray = 0;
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
        (0..WEAPONS.len()).any(|i| self.reserve[i] < RESERVE[i])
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
/// Kit model and scale for each weapon, so every slot reads differently:
/// repeaters for the automatics, a stretched blaster for the sniper, a bulky
/// one for the shotgun and a compact one for the sidearm.
const VIEW_MODELS: [(Model, Vec3); WEAPONS.len()] = [
    (Model::BlasterRepeater, Vec3::new(0.3, 0.3, 0.3)),
    (Model::BlasterRepeater, Vec3::new(0.26, 0.26, 0.22)),
    (Model::Blaster, Vec3::new(0.27, 0.27, 0.46)),
    (Model::Blaster, Vec3::new(0.36, 0.32, 0.34)),
    (Model::Blaster, Vec3::new(0.23, 0.23, 0.23)),
    (Model::BlasterRepeater, Vec3::new(0.37, 0.34, 0.4)),
    (Model::BlasterRepeater, Vec3::new(0.24, 0.29, 0.36)),
];
/// A scope, silencer or magazine on a first-person gun: (gun, attachment).
#[derive(Component)]
pub struct AttachmentPart(usize, Attachment);
/// The knife hand, shown while it swings.
#[derive(Component)]
pub struct Knife;
/// Adds the attachment models to gun `i`, in the kit model's own space
/// (it faces +Z, about 1.6 long and 0.9 high).
fn attachment_parts(
    gun: &mut ChildSpawnerCommands,
    i: usize,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
) {
    let muzzle = if VIEW_MODELS[i].0 == Model::BlasterRepeater {
        1.18
    } else {
        0.9
    };
    let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut part = |kind, mesh: Mesh, glow: bool, tr: Transform| {
        gun.spawn((
            AttachmentPart(i, kind),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(if glow {
                palette.blue.clone()
            } else {
                palette.wall.clone()
            }),
            tr,
            Visibility::Hidden,
        ));
    };
    part(
        Attachment::Scope,
        Cylinder::new(0.13, 0.75).into(),
        false,
        Transform::from_xyz(0., 0.94, 0.05).with_rotation(along),
    );
    // The eyepiece, towards the player.
    part(
        Attachment::Scope,
        Cylinder::new(0.1, 0.02).into(),
        true,
        Transform::from_xyz(0., 0.94, -0.34).with_rotation(along),
    );
    part(
        Attachment::Silencer,
        Cylinder::new(0.13, 0.6).into(),
        false,
        Transform::from_xyz(0., 0.55, muzzle + 0.28).with_rotation(along),
    );
    part(
        Attachment::Magazine,
        Cuboid::new(0.24, 0.62, 0.34).into(),
        false,
        // Out on the side the player sees.
        Transform::from_xyz(0.42, 0.2, 0.55).with_rotation(Quat::from_rotation_x(0.15)),
    );
}
/// Shows only the selected weapon's model, with what is fitted to it.
pub fn skins(
    arsenal: Res<Arsenal>,
    mut skins: Query<(&GunSkin, &mut Visibility), Without<AttachmentPart>>,
    mut parts: Query<(&AttachmentPart, &mut Visibility)>,
) {
    for (part, mut visibility) in &mut parts {
        let target = if arsenal.attachments[part.0] == part.1 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != target {
            *visibility = target;
        }
    }
    for (skin, mut visibility) in &mut skins {
        let target = if skin.0 == arsenal.selected {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != target {
            *visibility = target;
        }
    }
}
/// Offline damage by the player to bot `id`. Returns true for a kill, which
/// it records with `weapon` (a kill-feed index).
fn strike(
    bots: &mut Query<(&mut Bot, &Transform), Without<ArenaCamera>>,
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
    (mut career, mut board): (ResMut<crate::save::Career>, ResMut<Scoreboard>),
    settings: Res<Settings>,
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<&mut Player>,
    camera: Single<(Entity, &Transform), With<ArenaCamera>>,
    mut bots: Query<(&mut Bot, &Transform), Without<ArenaCamera>>,
    spatial: SpatialQuery,
    // Grouped: Bevy systems accept at most 16 parameters.
    (palette, models, soldiers, pad, mut rumble, mut net, mut range): (
        Res<Palette>,
        Res<Models>,
        Res<crate::soldier::SoldierKit>,
        Res<crate::gamepad::Pad>,
        MessageWriter<bevy::input::gamepad::GamepadRumbleRequest>,
        ResMut<crate::net::Net>,
        ResMut<crate::practice::Range>,
    ),
    mut meshes: ResMut<Assets<Mesh>>,
    (mut guns, mut knife): (
        Query<
            &mut Transform,
            (
                With<ViewGun>,
                Without<ArenaCamera>,
                Without<Bot>,
                Without<Knife>,
            ),
        >,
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
                crate::soldier::view_arms(g, &soldiers);
                // One blaster per weapon; `skins` shows the selected one. The glTF
                // models are authored facing +Z; they are turned to face -Z.
                for (i, (model, scale)) in VIEW_MODELS.iter().enumerate() {
                    g.spawn((
                        GunSkin(i),
                        // Pushed forward and angled slightly inward so the
                        // barrel, not the back of the gun, fills the view.
                        Transform::from_xyz(0.06, -0.08, -0.2)
                            .with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                std::f32::consts::PI + 0.32,
                                0.03,
                                0.,
                            ))
                            .with_scale(*scale),
                        Visibility::Hidden,
                    ))
                    .with_children(|g| {
                        models.add(g, *model);
                        attachment_parts(g, i, &mut meshes, &palette);
                    });
                }
            });
            // The knife, out of view until it swings.
            c.spawn((
                Knife,
                Transform::from_xyz(0.45, -0.35, -0.5),
                Visibility::Hidden,
            ))
            .with_children(|k| {
                for (size, at, blade) in [
                    (
                        Vec3::new(0.014, 0.055, 0.32),
                        Vec3::new(0., 0., -0.24),
                        true,
                    ),
                    (Vec3::new(0.03, 0.04, 0.13), Vec3::ZERO, false),
                    (
                        Vec3::new(0.05, 0.075, 0.018),
                        Vec3::new(0., 0., -0.07),
                        false,
                    ),
                ] {
                    k.spawn((
                        Mesh3d(meshes.add(Cuboid::from_size(size))),
                        MeshMaterial3d(if blade {
                            palette.concrete.clone()
                        } else {
                            palette.wall.clone()
                        }),
                        Transform::from_translation(at),
                    ));
                }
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
    ]
    .iter()
    .enumerate()
    {
        // Re-pressing the current weapon's key must not cancel its reload.
        if keys.just_pressed(*key) && arsenal.selected != i && !gun_game {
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
        let next = (arsenal.selected as i32 + step).rem_euclid(WEAPONS.len() as i32);
        arsenal.select(next as usize);
    }
    let index = arsenal.selected;
    let weapon = arsenal.gun(index);
    let attachment = arsenal.attachments[index];

    // The knife: a quick swing that interrupts a reload.
    let swing = settings
        .bindings
        .just_pressed(&keys, crate::controls::Bind::Melee)
        || pad.melee;
    if swing && arsenal.melee == 0. && !net.chat_open {
        arsenal.melee = MELEE_COOLDOWN;
        arsenal.reload = 0.;
        arsenal.burst = 0;
        arsenal.cooldown = arsenal.cooldown.max(0.35);
        crate::audio::play(&mut commands, &settings, 0.6, |b| b.knife.clone());
        let (eye, forward) = (camera.1.translation, *camera.1.forward());
        let reached = bots
            .iter()
            .filter(|(b, _)| b.health > 0. && score::enemies(session.mode, PLAYER, b.id()))
            .filter_map(|(b, tr)| {
                let to = tr.translation + Vec3::Y * 1.2 - eye;
                let d = to.length();
                let ahead = forward.dot(to / d.max(0.01)) > 0.65;
                (d < MELEE_RANGE && ahead && crate::ai::visible(&spatial, eye, eye + to))
                    .then_some((d, b.index, eye + to, b.yaw))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id, at, facing)) = reached {
            let damage = melee_damage(player.yaw, facing);
            let mut dealt = crate::feedback::Dealt::default();
            dealt.add(id, damage, false, at);
            dealt.show(&mut commands);
            session.hit = 0.15;
            let mut killed = false;
            if net.active() {
                if let Some(victim) = net.server_id(id) {
                    let tick = net.view_tick();
                    net.queue(ClientMsg::Hit {
                        victim,
                        weapon: WEAPON_MELEE,
                        zone: 1,
                        tick,
                    });
                }
            } else {
                killed = strike(
                    &mut bots,
                    (&mut session, &mut career, &mut board),
                    id,
                    damage,
                    false,
                    WEAPON_MELEE as usize,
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
    if swinging {
        for mut gun in &mut guns {
            gun.translation.y = gun.translation.y.lerp(-0.6, 0.3);
        }
        return;
    }
    if arsenal.reload > 0. {
        arsenal.reload = (arsenal.reload - dt).max(0.);
        for mut gun in &mut guns {
            gun.rotation = Quat::from_rotation_z(-0.6);
            gun.translation.y = -0.4;
        }
        if arsenal.reload == 0. {
            arsenal.complete_reload();
            crate::audio::reload_ready(&mut commands, &settings);
        }
        return;
    }
    let aiming = mouse.pressed(MouseButton::Right) || pad.aim;
    let (x, y) = match (aiming, attachment) {
        // Through the scope: the gun is out of the way.
        (true, Attachment::Scope) => (0., -0.75),
        (true, _) => (0., -0.18),
        _ => (0.28, -0.25),
    };
    for mut gun in &mut guns {
        gun.translation.y = gun.translation.y.lerp(y, 0.2);
        gun.translation.x = gun.translation.x.lerp(x, 0.2);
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
        if let Some((id, mult, head)) = victim {
            dealt.add(id, weapon.damage * mult, head, origin + direction * nearest);
            headshot |= head;
        }
        if let Some((id, mult, head)) = victim
            && net.active()
        {
            // Online the server decides: report the hit and show the marker.
            if let Some(server_id) = net.server_id(id) {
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
    for mut gun in &mut guns {
        gun.translation.z = -0.5;
        gun.rotation = Quat::from_rotation_x(0.15);
    }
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
