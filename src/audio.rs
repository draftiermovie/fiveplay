use crate::game::Settings;
use bevy::prelude::*;
#[derive(Resource)]
pub struct AudioBank {
    pub shots: [Handle<AudioSource>; crate::weapons::WEAPONS.len()],
    pub reload_start: Handle<AudioSource>,
    pub reload_ready: Handle<AudioSource>,
    pub enemy_attack: Handle<AudioSource>,
    /// Hit tick and kill chime (see `feedback`).
    pub hit: Handle<AudioSource>,
    pub kill: Handle<AudioSource>,
    pub headshot: Handle<AudioSource>,
    /// Frag grenade blast, flashbang and the ringing it leaves.
    pub explosion: Handle<AudioSource>,
    pub flash: Handle<AudioSource>,
    /// Silenced shot, knife swing and killstreak reward.
    pub silenced: Handle<AudioSource>,
    pub knife: Handle<AudioSource>,
    /// A shot stopped by a riot shield, and the grappling hook going out.
    pub shield: Handle<AudioSource>,
    pub hook: Handle<AudioSource>,
    pub streak: Handle<AudioSource>,
    pub jumps: [Handle<AudioSource>; 3],
    pub land: Handle<AudioSource>,
    pub walking: Handle<AudioSource>,
    /// Someone else's single footsteps.
    pub steps: [Handle<AudioSource>; 4],
    /// Zombies: growls, a claw's blow, one dying, and the horn of a new wave.
    pub growls: [Handle<AudioSource>; 3],
    pub claw: Handle<AudioSource>,
    pub groan: Handle<AudioSource>,
    pub wave: Handle<AudioSource>,
    /// Rain and a snowstorm (see `weather`).
    pub rain: Handle<AudioSource>,
    pub storm: Handle<AudioSource>,
    pub music: Handle<AudioSource>,
}
impl AudioBank {
    /// Every clip the loading screen waits on.
    pub fn handles(&self) -> impl Iterator<Item = &Handle<AudioSource>> {
        [
            &self.reload_start,
            &self.reload_ready,
            &self.enemy_attack,
            &self.hit,
            &self.kill,
            &self.headshot,
            &self.explosion,
            &self.flash,
            &self.silenced,
            &self.knife,
            &self.shield,
            &self.hook,
            &self.streak,
            &self.land,
            &self.walking,
            &self.music,
            &self.rain,
            &self.storm,
            &self.claw,
            &self.groan,
            &self.wave,
        ]
        .into_iter()
        .chain(self.jumps.iter())
        .chain(self.steps.iter())
        .chain(self.growls.iter())
        .chain(self.shots.iter())
    }
}
#[derive(Component)]
pub struct MenuMusic;
#[derive(Component)]
pub struct Footsteps;
pub fn music(
    mut commands: Commands,
    bank: Res<AudioBank>,
    session: Res<crate::game::Session>,
    settings: Res<Settings>,
    mut tracks: Query<&mut AudioSink, With<MenuMusic>>,
    existing: Query<Entity, With<MenuMusic>>,
) {
    if existing.is_empty() {
        commands.spawn((
            MenuMusic,
            AudioPlayer::new(bank.music.clone()),
            PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(0.0)),
        ));
    }
    for mut sink in &mut tracks {
        sink.set_volume(bevy::audio::Volume::Linear(
            if matches!(
                session.screen,
                crate::game::Screen::Playing | crate::game::Screen::Dead
            ) {
                0.0
            } else {
                settings.volume * 0.35
            },
        ));
    }
}
/// Plays a one-shot clip picked from the bank at command-apply time.
/// `gain` scales the user's master volume (1.0 = full).
pub fn play(
    commands: &mut Commands,
    settings: &Settings,
    gain: f32,
    pick: impl FnOnce(&AudioBank) -> Handle<AudioSource> + Send + Sync + 'static,
) {
    let volume = settings.volume * gain;
    commands.queue(move |world: &mut World| {
        let source = world.get_resource::<AudioBank>().map(pick);
        if let Some(source) = source {
            world.spawn((
                AudioPlayer::new(source),
                PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(volume)),
            ));
        }
    });
}
// Sounds with a place in the world. The audio library pans by comparing how
// far a sound is from two ears; its own fall-off is far too steep for an
// arena, so the sound is put `REACH` metres from the camera in the right
// direction, and `place` sets how loud it is from the real distance.

/// Distance between the camera's ears: wide, so left and right are clear.
pub const EAR_GAP: f32 = 3.2;
const REACH: f32 = 1.6;

/// A sound somewhere in the arena.
#[derive(Component)]
pub struct Placed {
    at: Vec3,
    /// Volume close by, how far it carries, and the least it fades to.
    gain: f32,
    range: f32,
    floor: f32,
}
/// How loud a sound is in the left and right ear, as the audio library works
/// it out, for a sound `REACH` away in direction `local` (camera space).
fn ears(local: Vec3) -> (f32, f32) {
    let from = |x: f32| (local * REACH - Vec3::X * x).length().max(1e-3);
    let (l, r) = (from(-EAR_GAP * 0.5), from(EAR_GAP * 0.5));
    let fade = |d: f32| (1. / (d * d)).min(1.);
    let lean = |a: f32, b: f32| ((a - b) / EAR_GAP + 1.) / 4. + 0.5;
    (lean(l, r) * fade(l), lean(r, l) * fade(r))
}
/// Where to put a sound's emitter, and its volume, for a camera.
fn hear(camera: &Transform, sound: &Placed) -> (Vec3, f32) {
    let to = sound.at - camera.translation;
    let distance = to.length();
    let near = (1. - distance / sound.range).max(sound.floor);
    // Right on top of the camera there is no direction to speak of.
    let local = if distance > 0.3 {
        camera.rotation.inverse() * (to / distance)
    } else {
        Vec3::NEG_Z
    };
    let (l, r) = ears(local);
    // As loud from every side, except a little duller from behind.
    let level = ((l * l + r * r) * 0.5).sqrt();
    let behind = 1. - 0.25 * local.z.max(0.);
    (
        camera.translation + camera.rotation * local * REACH,
        sound.gain * near * behind / level,
    )
}
/// Plays a clip from a place in the arena: `gain` close by, fading to `floor`
/// of that at `range` metres. With no floor, too far away is silent.
pub fn play_at(
    commands: &mut Commands,
    settings: &Settings,
    at: Vec3,
    (gain, range, floor): (f32, f32, f32),
    pick: impl FnOnce(&AudioBank) -> Handle<AudioSource> + Send + Sync + 'static,
) {
    let master = settings.volume;
    commands.queue(move |world: &mut World| {
        let mut cameras = world.query_filtered::<&Transform, With<crate::world::ArenaCamera>>();
        let Ok(camera) = cameras.single(world).copied() else {
            return;
        };
        if floor <= 0. && at.distance(camera.translation) >= range {
            return;
        }
        let sound = Placed {
            at,
            gain,
            range,
            floor,
        };
        let (emitter, volume) = hear(&camera, &sound);
        if let Some(source) = world.get_resource::<AudioBank>().map(pick) {
            world.spawn((
                sound,
                AudioPlayer::new(source),
                PlaybackSettings::DESPAWN
                    .with_spatial(true)
                    .with_volume(bevy::audio::Volume::Linear(master * volume)),
                Transform::from_translation(emitter),
            ));
        }
    });
}
/// Keeps playing sounds in place while the camera moves and turns.
pub fn place(
    settings: Res<Settings>,
    camera: Single<&Transform, (With<crate::world::ArenaCamera>, Without<Placed>)>,
    mut sounds: Query<(&Placed, &mut Transform, Option<&mut SpatialAudioSink>)>,
) {
    for (sound, mut tr, sink) in &mut sounds {
        let (emitter, volume) = hear(&camera, sound);
        tr.translation = emitter;
        if let Some(mut sink) = sink {
            sink.set_volume(bevy::audio::Volume::Linear(settings.volume * volume));
        }
    }
}
/// Metres between two footsteps, and the speed up to which feet are silent
/// (crouching goes 3 m/s).
const STRIDE: f32 = 2.1;
const QUIET: f32 = 3.2;
/// Everyone else's footsteps; enemies' carry further than teammates'.
pub fn steps(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    session: Res<crate::game::Session>,
    mut bots: Query<(&mut crate::combat::Bot, &Transform)>,
) {
    use crate::{game::Screen, score};
    if !matches!(session.screen, Screen::Playing | Screen::Dead) {
        return;
    }
    for (mut bot, tr) in &mut bots {
        let speed = Vec2::new(bot.velocity.x, bot.velocity.z).length();
        if bot.health <= 0. || speed < QUIET || bot.climb.is_some() {
            bot.stride = 0.;
            continue;
        }
        bot.stride += speed * time.delta_secs();
        if bot.stride < STRIDE {
            continue;
        }
        bot.stride -= STRIDE;
        let enemy = score::enemies(session.mode, score::PLAYER, bot.id());
        let reach = if enemy {
            (0.85, 24., 0.)
        } else {
            (0.4, 14., 0.)
        };
        // No two in a row sound the same.
        let k = ((time.elapsed_secs() * 60.) as usize + bot.index) % 4;
        play_at(&mut commands, &settings, tr.translation, reach, move |b| {
            b.steps[k].clone()
        });
    }
}
/// Plays the selected weapon's single-shot report.
pub fn shot(commands: &mut Commands, settings: &Settings, index: usize, silent: bool) {
    let gain = if silent { 0.6 } else { 1. };
    play(commands, settings, gain, move |bank| {
        if silent {
            bank.silenced.clone()
        } else {
            bank.shots[index].clone()
        }
    });
}

pub fn reload_start(commands: &mut Commands, settings: &Settings) {
    play(commands, settings, 0.7, |bank| bank.reload_start.clone());
}

pub fn reload_ready(commands: &mut Commands, settings: &Settings) {
    play(commands, settings, 0.8, |bank| bank.reload_ready.clone());
}
/// Loops footsteps while the player runs on the ground.
pub fn footsteps(
    mut commands: Commands,
    settings: Res<Settings>,
    session: Res<crate::game::Session>,
    bank: Res<AudioBank>,
    player: Single<&crate::player::Player>,
    mut sinks: Query<&mut AudioSink, With<Footsteps>>,
    existing: Query<Entity, With<Footsteps>>,
) {
    let speed = Vec2::new(player.velocity.x, player.velocity.z).length();
    let moving = session.screen == crate::game::Screen::Playing
        && (player.grounded || player.wall.is_some())
        && speed > 1.;
    let volume = if moving { settings.volume * 0.45 } else { 0. };
    if existing.is_empty() {
        if moving {
            commands.spawn((
                Footsteps,
                AudioPlayer::new(bank.walking.clone()),
                PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(volume)),
            ));
        }
        return;
    }
    for mut sink in &mut sinks {
        sink.set_volume(bevy::audio::Volume::Linear(volume));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: f32, z: f32) -> Placed {
        Placed {
            at: Vec3::new(x, 0., z),
            gain: 1.,
            range: 40.,
            floor: 0.1,
        }
    }
    /// Loudness in each ear of a sound at (x, z), looking down -z.
    fn heard(x: f32, z: f32) -> (f32, f32) {
        let (emitter, volume) = hear(&Transform::IDENTITY, &at(x, z));
        let (l, r) = ears(emitter / REACH);
        (l * volume, r * volume)
    }
    #[test]
    fn sounds_come_from_their_side_and_fade_with_distance() {
        let (l, r) = heard(10., 0.);
        assert!(r > l * 3., "right: {l} {r}");
        let (l, r) = heard(-10., 0.);
        assert!(l > r * 3., "left: {l} {r}");
        let (l, r) = heard(0., -10.);
        assert!((l - r).abs() < 1e-3);
        // As loud ahead as at the side; softer behind and further away.
        let power = |(l, r): (f32, f32)| (l * l + r * r).sqrt();
        assert!((power(heard(0., -10.)) - power(heard(10., 0.))).abs() < 1e-3);
        assert!(power(heard(0., 10.)) < power(heard(0., -10.)));
        assert!(power(heard(0., -30.)) < power(heard(0., -10.)) * 0.5);
        // Beyond its range a sound keeps its floor.
        let far = power(heard(0., -400.));
        assert!((far - 0.1 * 2f32.sqrt()).abs() < 1e-3, "{far}");
        assert!(power(heard(0., 0.)).is_finite());
    }
}
