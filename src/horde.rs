//! Zombie waves on the player's side: offline this runs the simulation
//! (`fiveplay_net::horde`) itself, online it follows the server's; both ways
//! it shows the zombies, their sounds and what a wave means for the player.
//! The zombies are made in Blender by `tools/blender/zombie.py`.
use crate::{
    combat::Effect,
    game::*,
    player::{FEET_OFFSET, Player},
    save::Career,
    score::{self, PLAYER, Scoreboard},
    weapons::Arsenal,
};
use bevy::{
    asset::UntypedAssetId,
    gltf::{Gltf, GltfAssetLabel},
    prelude::*,
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use fiveplay_net::{
    horde::{Event, Horde, HordeState, LAST_WAVE, Prey, RISE, hitboxes, is_zombie, rule},
    nav::Nav,
};
use std::{f32::consts::PI, time::Duration};

const ZOMBIE: &str = "models/characters/zombie.glb";
/// The clips in the file, in its order (the constants below).
#[cfg(test)]
const CLIPS: [&str; 4] = ["shamble", "run", "crawl", "claw"];
const SHAMBLE: usize = 0;
const RUN: usize = 1;
const CRAWL: usize = 2;
const CLAW: usize = 3;
/// How fast (m/s) the feet of each walking clip go at normal size.
const PACE: [f32; 3] = [1.15, 4.3, 0.9];
/// The blow lands this far into the claw clip, and how long the clip is.
const BLOW: f32 = 0.45;
const CLAW_TIME: f32 = 0.8;
/// Seconds a dead zombie falls, lies and sinks away.
const FALL: f32 = 0.45;
const LIE: f32 = 1.6;
const SINK: f32 = 0.9;
/// Seconds between the end of an offline match and its results.
const ENDING: f32 = 3.;

#[derive(Resource)]
pub struct Kit {
    source: Handle<Gltf>,
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    clips: [AnimationNodeIndex; 4],
    dirt: (Handle<Mesh>, Handle<StandardMaterial>),
}
impl Kit {
    pub fn handles(&self) -> impl Iterator<Item = UntypedAssetId> {
        [self.source.id().untyped()].into_iter()
    }
}
pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (graph, clips) = AnimationGraph::from_clips(
        std::array::from_fn::<_, 4, _>(|i| i)
            .map(|i| assets.load(GltfAssetLabel::Animation(i).from_asset(ZOMBIE))),
    );
    commands.insert_resource(Kit {
        source: assets.load(ZOMBIE),
        scene: assets.load(GltfAssetLabel::Scene(0).from_asset(ZOMBIE)),
        graph: graphs.add(graph),
        clips: std::array::from_fn(|i| clips[i]),
        dirt: (
            meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.23, 0.19, 0.16),
                perceptual_roughness: 1.,
                ..default()
            }),
        ),
    });
}

/// A zombie on screen.
pub struct Shown {
    pub id: u8,
    kind: u8,
    entity: Entity,
    pub feet: Vec3,
    pub yaw: f32,
    speed: f32,
    age: f32,
    /// Under a low roof.
    low: bool,
    swing: bool,
    /// Seconds left of the claw clip.
    claw: f32,
    growl: f32,
}
/// The waves as the player sees them.
#[derive(Resource, Default)]
pub struct Waves {
    /// Offline only: the simulation.
    local: Option<Horde>,
    nav: Option<(Map, Nav)>,
    state: HordeState,
    pub shown: Vec<Shown>,
    /// Set by a match's start; seen by the next `update`.
    launched: bool,
    /// How an offline match ended, and seconds until its results.
    pub over: Option<bool>,
    ending: f32,
    /// The scoreboard's names are ours.
    names: bool,
    seed: u32,
}
/// Waves survived so far: the current one only counts once it is over.
pub fn survived(state: &HordeState) -> u8 {
    if state.left == 0 {
        state.wave
    } else {
        state.wave.saturating_sub(1)
    }
}
impl Waves {
    pub fn launch(&mut self) {
        self.launched = true;
    }
    pub fn wave(&self) -> u8 {
        self.state.wave
    }
    pub fn left(&self) -> u16 {
        self.state.left
    }
    /// The three parts of the line at the top of the HUD.
    pub fn status(&self, part: u8, pause: f32, kills: u32, best: u32) -> String {
        match part {
            0 if self.left() > 0 => format!("{} LEFT", self.left()),
            0 if self.over.is_some() || self.wave() >= LAST_WAVE => "0 LEFT".into(),
            0 => format!("NEXT WAVE IN {:.0}", pause.max(0.).ceil()),
            1 => format!("YOU {kills:02}"),
            _ => format!("BEST WAVE {}", best.max(self.wave() as u32)),
        }
    }
    /// The nearest zombie a shot hits: (distance, multiplier, headshot, id).
    pub fn hit(&self, origin: Vec3, dir: Vec3) -> Option<(f32, f32, bool, usize)> {
        let mut best: Option<(f32, f32, bool, usize)> = None;
        for z in &self.shown {
            for (k, (y, r, mult)) in hitboxes(z.kind, z.low).into_iter().enumerate() {
                let at = z.feet + Vec3::Y * y;
                if let Some(d) = crate::combat::ray_sphere(origin, dir, at, r)
                    && best.is_none_or(|b| d < b.0)
                {
                    best = Some((d, mult, k == 0, z.id as usize));
                }
            }
        }
        best
    }
    /// Zombies as targets for the knife and grenades: (id, chest, yaw).
    pub fn targets(&self) -> impl Iterator<Item = (usize, Vec3, f32)> {
        self.shown.iter().map(|z| {
            let height = rule(z.kind).scale * if z.low { 0.55 } else { 1.1 };
            (z.id as usize, z.feet + Vec3::Y * height, z.yaw)
        })
    }
    /// Offline: the player hurts zombie `id`. True when that finished it.
    pub fn hurt(
        &mut self,
        id: usize,
        damage: f32,
        session: &mut Session,
        board: &mut Scoreboard,
    ) -> bool {
        let dead = self
            .local
            .as_mut()
            .and_then(|h| h.hurt(id as u8, damage))
            .unwrap_or(false);
        if dead {
            // Not a career kill: those are of soldiers.
            session.kills += 1;
            board.kills[PLAYER] += 1;
        }
        dead
    }
    fn random(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
    fn low_at(&self, at: Vec3) -> bool {
        self.nav
            .as_ref()
            .is_some_and(|(_, nav)| nav.low_at(at.x, at.z))
    }
}
/// The id of a combatant in a hit, when it is a zombie's.
pub fn zombie(id: usize) -> Option<u8> {
    u8::try_from(id).ok().filter(|&id| is_zombie(id))
}

/// A dead zombie: seconds since, and the pose it died in.
#[derive(Component)]
pub struct Dying(f32, Quat, Vec3);
#[derive(Component)]
pub struct Body {
    kind: u8,
}
#[derive(Component)]
pub struct Puppet {
    owner: Entity,
    clip: usize,
}

fn spawn(commands: &mut Commands, kit: &Kit, kind: u8, feet: Vec3, yaw: f32) -> Entity {
    commands
        .spawn((
            Body { kind },
            Transform::from_translation(feet - Vec3::Y * 3.)
                .with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::Inherited,
        ))
        .with_children(|p| {
            p.spawn((
                WorldAssetRoot(kit.scene.clone()),
                Transform::from_rotation(Quat::from_rotation_y(PI))
                    .with_scale(Vec3::splat(rule(kind).scale)),
                Visibility::Inherited,
            ))
            .observe(prepare);
        })
        .id()
}
/// Sets a new zombie's model up: its kind's parts and its animations.
fn prepare(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    parents: Query<&ChildOf>,
    bodies: Query<&Body>,
    children: Query<&Children>,
    names: Query<&Name>,
    kit: Res<Kit>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(owner) = parents.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    let Ok(body) = bodies.get(owner) else {
        return;
    };
    let mine = format!("kind-{}-", body.kind);
    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, kit.clips[SHAMBLE], Duration::ZERO)
                .repeat();
            commands.entity(child).insert((
                AnimationGraphHandle(kit.graph.clone()),
                transitions,
                Puppet { owner, clip: 0 },
            ));
        }
        if names
            .get(child)
            .is_ok_and(|n| n.starts_with("kind-") && !n.starts_with(&mine))
        {
            commands.entity(child).insert(Visibility::Hidden);
        }
    }
}

pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    (kit, settings, options, loaded): (
        Res<Kit>,
        Res<Settings>,
        Res<RunOptions>,
        Res<crate::world::LoadedMap>,
    ),
    mut waves: ResMut<Waves>,
    mut session: ResMut<Session>,
    (mut career, mut board, mut spectate, mut streaks): (
        ResMut<Career>,
        ResMut<Scoreboard>,
        ResMut<crate::spectate::Spectate>,
        ResMut<crate::streaks::Streaks>,
    ),
    mut arsenal: ResMut<Arsenal>,
    mut player: Single<(&mut Player, &Transform), Without<Body>>,
    mut bodies: Query<&mut Transform, With<Body>>,
    net: Res<crate::net::Net>,
) {
    let waves = &mut *waves;
    let in_match = session.mode == Mode::Zombies
        && !matches!(
            session.screen,
            Screen::Menu | Screen::Loading | Screen::Vote
        );
    if !in_match || waves.launched {
        // Over, or a new match: clear the arena.
        for z in waves.shown.drain(..) {
            commands.entity(z.entity).despawn();
        }
        waves.state = HordeState::default();
        waves.local = None;
        waves.over = None;
        if std::mem::take(&mut waves.names) && !net.active() {
            score::set_roster(None);
        }
    }
    if !in_match {
        waves.launched = false;
        return;
    }
    let online = net.active();
    let map = crate::supply::map_id(session.map);
    if waves.nav.as_ref().is_none_or(|(m, _)| *m != session.map) {
        waves.nav = Some((session.map, Nav::crawling(map)));
    }
    if std::mem::take(&mut waves.launched) {
        waves.seed = session.elapsed.to_bits() | 1;
        waves.ending = ENDING;
        if !online {
            let mut horde = Horde::new(map, waves.seed as u64);
            // FIVEPLAY_TEST_WAVE=N[:S]: start at wave N, S seconds into it
            // (screenshot tests).
            if let Ok(test) = std::env::var("FIVEPLAY_TEST_WAVE") {
                let (wave, skip) = test.split_once(':').unwrap_or((&test, "0"));
                horde.wave = wave.parse().unwrap_or(1u8).clamp(1, LAST_WAVE) - 1;
                horde.pause = 0.1;
                let prey = [Prey {
                    id: 0,
                    alive: true,
                    feet: (player.1.translation - Vec3::Y * FEET_OFFSET).to_array(),
                }];
                for _ in 0..skip.parse::<u32>().unwrap_or(0) * 20 {
                    horde.step(0.05, &prey);
                }
            }
            waves.local = Some(horde);
            // Alone against them: the other places stay empty.
            let mut names = std::array::from_fn(|_| "-".to_string());
            names[PLAYER] = score::name(PLAYER);
            score::set_roster(Some(score::Roster {
                names,
                teams: std::array::from_fn(score::team),
                tags: default(),
            }));
            waves.names = true;
        }
    }

    // Offline the match runs here, and stops behind the pause menu.
    let running = matches!(session.screen, Screen::Playing | Screen::Dead);
    let dt = if online || running {
        time.delta_secs().min(0.05)
    } else {
        0.
    };
    let state = if let Some(mut horde) = waves.local.take() {
        if running {
            let (p, tr) = &mut *player;
            let prey = [Prey {
                id: 0,
                alive: p.health > 0.,
                feet: (tr.translation - Vec3::Y * FEET_OFFSET).to_array(),
            }];
            for event in horde.step(dt, &prey) {
                // In the smoke test the player is only looking.
                if let Event::Claw { zombie, damage, .. } = event
                    && !options.smoke_test
                    && p.health > 0.
                {
                    let from = horde.get(zombie).map(|z| Vec3::from(z.feet));
                    let through = if from.is_some_and(|f| p.shielded(tr.translation, f)) {
                        fiveplay_net::combat::SHIELD_FACTOR
                    } else {
                        1.
                    };
                    p.health -= damage * p.hit_factor() * through;
                    p.hurt_time = 0.;
                    session.damage = 0.45;
                    if let Some(z) = horde.get(zombie) {
                        let from = Vec3::from(z.feet) - tr.translation;
                        session.damage_angle = from.x.atan2(from.z) - p.yaw;
                    }
                    if p.health <= 0. {
                        p.health = 0.;
                        session.deaths += 1;
                        board.deaths[PLAYER] += 1;
                        board.killed_by = None;
                        *spectate = default();
                        session.screen = Screen::Dead;
                    }
                }
            }
            session.remaining = horde.pause;
            waves.over = horde.over;
        }
        let state = horde.state();
        waves.local = Some(horde);
        state
    } else {
        net.horde().cloned().unwrap_or_default()
    };

    if options.smoke_test && !online {
        // Look at the nearest one.
        let (p, tr) = &mut *player;
        let to = |z: &fiveplay_net::horde::ZombieState| Vec3::from(z.feet) - tr.translation;
        let near = state
            .zombies
            .iter()
            .map(to)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(d) = near {
            p.yaw = (-d.x).atan2(-d.z);
        }
    }

    // A wave starts, or is over.
    if state.wave > waves.state.wave {
        session.notice = format!("WAVE {}", state.wave);
        session.notice_time = 3.;
        career.best_wave = career.best_wave.max(state.wave as u32);
        crate::audio::play(&mut commands, &settings, 0.7, |b| b.wave.clone());
    } else if state.left == 0 && waves.state.left > 0 {
        session.notice = format!("WAVE {} CLEARED", state.wave);
        session.notice_time = 3.;
        let p = &mut player.0;
        if p.health > 0. {
            p.health = 100.;
            p.grenades = fiveplay_net::grenade::CARRY;
            arsenal.refill();
        }
        streaks.count = 0;
        crate::audio::play(&mut commands, &settings, 0.7, |b| b.streak.clone());
    }
    session.blue = survived(&state) as u32;
    session.red = 0;
    waves.state = state;

    // The dead fall over.
    let alive: Vec<u8> = waves.state.zombies.iter().map(|z| z.id).collect();
    let mut k = 0;
    while k < waves.shown.len() {
        if alive.contains(&waves.shown[k].id) {
            k += 1;
            continue;
        }
        let z = waves.shown.swap_remove(k);
        if let Ok(tr) = bodies.get(z.entity) {
            commands
                .entity(z.entity)
                .insert(Dying(0., tr.rotation, tr.translation));
        }
        if waves.state.wave > 0 {
            crate::audio::play_at(&mut commands, &settings, z.feet, (0.8, 34., 0.), |b| {
                b.groan.clone()
            });
        }
    }
    let states = waves.state.zombies.clone();
    for s in &states {
        let (feet, yaw) = match net.zombie_pose(s.id).filter(|_| online) {
            Some(pose) => pose,
            None => (Vec3::from(s.feet), s.yaw),
        };
        if !waves.shown.iter().any(|z| z.id == s.id) {
            let entity = spawn(&mut commands, &kit, s.kind, feet, yaw);
            // It breaks out of the ground.
            for i in 0..5 {
                let a = i as f32 * 1.26 + waves.random();
                let r = 0.25 + waves.random() * 0.3;
                let size = 0.35 + waves.random() * 0.4;
                commands.spawn((
                    Mesh3d(kit.dirt.0.clone()),
                    MeshMaterial3d(kit.dirt.1.clone()),
                    Transform::from_translation(feet + Vec3::new(a.cos() * r, 0., a.sin() * r))
                        .with_scale(Vec3::new(size, size * 0.45, size)),
                    Effect(RISE + 1.5),
                ));
            }
            let growl = 0.2 + waves.random() * 3.;
            waves.shown.push(Shown {
                id: s.id,
                kind: s.kind,
                entity,
                feet,
                yaw,
                speed: 0.,
                age: 0.,
                low: false,
                swing: false,
                claw: 0.,
                growl,
            });
        }
        let low = waves.low_at(feet);
        let (r, which) = (waves.random(), (waves.random() * 3.) as usize % 3);
        let z = waves.shown.iter_mut().find(|z| z.id == s.id).unwrap();
        if dt > 0. {
            let moved = Vec2::new(feet.x - z.feet.x, feet.z - z.feet.z).length() / dt;
            z.speed = z.speed.lerp(moved.min(12.), 1. - (-10. * dt).exp());
        }
        z.feet = feet;
        z.yaw = yaw;
        z.low = low;
        z.age += dt;
        z.claw = (z.claw - dt).max(0.);
        if s.swing && !z.swing {
            z.claw = CLAW_TIME * rule(z.kind).swing / BLOW;
        } else if !s.swing && z.swing {
            crate::audio::play_at(&mut commands, &settings, feet, (0.8, 20., 0.), |b| {
                b.claw.clone()
            });
        }
        z.swing = s.swing;
        z.growl -= dt;
        if z.growl <= 0. {
            z.growl = 3.5 + r * 6.;
            // The big ones are heard from further off.
            let reach = 26. * rule(z.kind).scale;
            crate::audio::play_at(
                &mut commands,
                &settings,
                feet,
                (0.75, reach, 0.),
                move |b| b.growls[which].clone(),
            );
        }
        if let Ok(mut tr) = bodies.get_mut(z.entity) {
            let k = (z.age / RISE).min(1.);
            let depth = (1. - k * (2. - k)) * 1.95 * rule(z.kind).scale;
            tr.translation = feet - Vec3::Y * depth;
            tr.rotation = Quat::from_rotation_y(yaw);
        }
    }

    // Offline, the end of the match.
    if let Some(won) = waves.over
        && running
        && loaded.0.is_some()
    {
        waves.ending -= dt;
        if won && session.notice_time <= 0. {
            session.notice = "THE ZOMBIES ARE BEATEN".into();
            session.notice_time = ENDING;
        }
        if waves.ending <= 0. {
            session.screen = Screen::Results;
            career.matches += 1;
            career.wins += won as u32;
        }
    }
}

/// Moves the dead, and picks everyone's animation.
#[allow(clippy::type_complexity)]
pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    net: Res<crate::net::Net>,
    waves: Res<Waves>,
    kit: Res<Kit>,
    mut dying: Query<(Entity, &mut Dying, &mut Transform)>,
    mut puppets: Query<(&mut Puppet, &mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let running = net.active() || matches!(session.screen, Screen::Playing | Screen::Dead);
    let dt = if running { time.delta_secs() } else { 0. };
    for (entity, mut dead, mut tr) in &mut dying {
        dead.0 += dt;
        if dead.0 > FALL + LIE + SINK {
            commands.entity(entity).despawn();
            continue;
        }
        // Onto its back, faster and faster, then down into the ground.
        let k = (dead.0 / FALL).min(1.).powi(2);
        tr.rotation = dead.1 * Quat::from_rotation_x(k * PI * 0.5);
        let sunk = ((dead.0 - FALL - LIE) / SINK).max(0.);
        tr.translation = dead.2 + Vec3::Y * (0.16 * k - sunk * 0.6);
    }
    for (mut puppet, mut player, mut transitions) in &mut puppets {
        let Some(z) = waves.shown.iter().find(|z| z.entity == puppet.owner) else {
            player.pause_all();
            continue;
        };
        let scale = rule(z.kind).scale;
        let pace = z.speed / scale;
        let (clip, speed) = if z.low {
            (CRAWL, pace / PACE[CRAWL])
        } else if z.claw > 0. {
            (CLAW, BLOW / rule(z.kind).swing)
        } else if pace > 3.2 {
            (RUN, pace / PACE[RUN])
        } else {
            (SHAMBLE, pace / PACE[SHAMBLE])
        };
        if puppet.clip != clip {
            puppet.clip = clip;
            let active = transitions.play(&mut player, kit.clips[clip], Duration::from_millis(140));
            if clip != CLAW {
                active.repeat();
            }
        }
        if let Some(active) = player.animation_mut(kit.clips[clip]) {
            // Standing still it sways a little.
            active.set_speed(if running { speed.clamp(0.25, 2.6) } else { 0. });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_model_has_the_clips_and_parts_the_game_uses() {
        let glb = include_bytes!("../assets/models/characters/zombie.glb");
        let size = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&glb[20..20 + size]).unwrap();
        // The animations' names, in the file's order.
        let from = json.find("\"animations\"").unwrap();
        let mut last = from;
        for clip in CLIPS {
            let at = json[from..]
                .find(&format!("\"name\":\"{clip}\""))
                .unwrap_or_else(|| panic!("no clip {clip}"));
            assert!(from + at > last, "{clip} is out of order");
            last = from + at;
        }
        for kind in 0..3 {
            assert!(json.contains(&format!("\"kind-{kind}-head\"")));
        }
    }
    fn shown(kind: u8, feet: Vec3, low: bool) -> Shown {
        Shown {
            id: 40 + kind,
            kind,
            entity: Entity::PLACEHOLDER,
            feet,
            yaw: 0.,
            speed: 0.,
            age: 9.,
            low,
            swing: false,
            claw: 0.,
            growl: 1.,
        }
    }
    #[test]
    fn shots_find_the_nearest_zombie_and_its_head() {
        let mut waves = Waves::default();
        let eye = Vec3::new(0., 1.62, 0.);
        assert!(waves.hit(eye, Vec3::NEG_Z).is_none());
        waves.shown = vec![
            shown(0, Vec3::new(0., 0., -20.), false),
            shown(1, Vec3::new(0., 0., -10.), false),
        ];
        let (d, mult, head, id) = waves.hit(eye, Vec3::NEG_Z).unwrap();
        assert!(head && mult > 2. && id == 41 && (9. ..10.).contains(&d));
        // On its belly it is under the shot; the one behind is not.
        waves.shown[1].low = true;
        assert_eq!(waves.hit(eye, Vec3::NEG_Z).unwrap().3, 40);
        assert_eq!(zombie(40), Some(40));
        assert_eq!(zombie(3), None);
    }
    #[test]
    fn a_wave_counts_once_it_is_over() {
        let mut state = HordeState::default();
        assert_eq!(survived(&state), 0);
        state.wave = 4;
        state.left = 3;
        assert_eq!(survived(&state), 3);
        state.left = 0;
        assert_eq!(survived(&state), 4);
    }
    #[test]
    fn killing_a_zombie_counts_for_the_match_only() {
        let mut waves = Waves::default();
        let mut horde = Horde::new(0, 5);
        let prey = [Prey {
            id: 0,
            alive: true,
            feet: [0.; 3],
        }];
        while horde.zombies.is_empty() {
            horde.step(0.05, &prey);
        }
        let id = horde.zombies[0].id as usize;
        waves.local = Some(horde);
        let (mut session, mut board) = (Session::default(), Scoreboard::default());
        assert!(!waves.hurt(id, 1., &mut session, &mut board));
        assert!(waves.hurt(id, 999., &mut session, &mut board));
        assert!(!waves.hurt(id, 999., &mut session, &mut board));
        assert_eq!((session.kills, board.kills[PLAYER]), (1, 1));
    }
}
