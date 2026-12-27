//! Weather and time of day: every map has its usual look, and other versions
//! with rain (a snowstorm on Glacier), fog, or night (day where it is usually
//! night). Which one a match has is `Session::sky`: the server picks it
//! online, the main menu's choice (`Session::weather`) offline. The numbers,
//! and how far bots see in them, are in `net/src/sky.rs`.
use crate::{
    game::*,
    graphics::Quality,
    supply::map_id,
    world::{ArenaCamera, LoadedMap, MapPiece, Sun},
};
use bevy::prelude::*;
use fiveplay_net::{self as proto, sky};

/// The sky for a new match: the one chosen in the menu, or a random one.
pub fn choose(choice: Option<u8>, map: Map, luck: f32) -> u8 {
    let map = map_id(map);
    match choice {
        Some(sky) => sky::fit(map, sky),
        None => sky::roll(
            map,
            (luck.to_bits().wrapping_mul(0x9e37_79b9) >> 8) as usize,
        ),
    }
}
/// The next (or previous) choice for `map` in the menu: random first, then
/// what it has.
pub fn step(choice: Option<u8>, map: Map, forward: bool) -> Option<u8> {
    let all: Vec<Option<u8>> = std::iter::once(None)
        .chain(sky::of(map_id(map)).iter().map(|&s| Some(s)))
        .collect();
    crate::ui::step(&all, choice.map(|s| sky::fit(map_id(map), s)), forward)
}
/// Its name on the menu.
pub fn name(choice: Option<u8>, map: Map) -> &'static str {
    let id = map_id(map);
    if sky::of(id).len() == 1 {
        return "INDOORS";
    }
    match choice.map(|s| sky::fit(id, s)) {
        None => "RANDOM",
        Some(sky::RAIN) if map == Map::Glacier => "SNOWSTORM",
        Some(sky::RAIN) => "RAIN",
        Some(sky::FOG) => "FOG",
        Some(sky::NIGHT) => "NIGHT",
        Some(sky::DAY) => "DAY",
        Some(_) => "USUAL",
    }
}
/// How far an enemy can be made out now (m): past it their name tag and
/// their dot on the minimap would give away what cannot be seen.
pub fn sight(session: &Session) -> f32 {
    sky::sight(map_id(session.map), session.sky)
}

/// Sky, sun and the light from all around.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    sky: Vec3,
    sun: f32,
    sun_colour: Vec3,
    fill: f32,
    fill_colour: Vec3,
    /// Where fog begins, and where it hides everything (m).
    fog: Option<(f32, f32)>,
}
fn rgb(c: Color) -> Vec3 {
    let c = c.to_srgba();
    Vec3::new(c.red, c.green, c.blue)
}
fn colour(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}
/// A map's `usual` look in other weather or at another time.
fn look(usual: Look, map: u8, sky: u8) -> Look {
    // A map that is dark already stays dark in the rain.
    let bright = (usual.sky.max_element() * 1.6).clamp(0.42, 1.);
    let wide = map == proto::MAP_HAVEN;
    match sky {
        // Snow lights up, also at night.
        sky::RAIN if map == proto::MAP_GLACIER => Look {
            sky: Vec3::new(0.5, 0.56, 0.64),
            sun: usual.sun * 0.5,
            sun_colour: Vec3::new(0.85, 0.92, 1.),
            fill: 330.,
            fill_colour: Vec3::new(0.72, 0.82, 1.),
            fog: Some((5., 72.)),
        },
        sky::RAIN => Look {
            sky: Vec3::new(0.4, 0.44, 0.5) * bright,
            sun: usual.sun * 0.35,
            sun_colour: usual.sun_colour.lerp(Vec3::new(0.8, 0.88, 1.), 0.8),
            fill: usual.fill.max(260.) * 0.95,
            fill_colour: usual.fill_colour.lerp(Vec3::new(0.7, 0.78, 0.9), 0.7),
            fog: Some(if wide { (15., 150.) } else { (10., 95.) }),
        },
        sky::FOG => Look {
            sky: Vec3::new(0.66, 0.69, 0.73) * bright,
            sun: usual.sun * 0.3,
            sun_colour: usual.sun_colour.lerp(Vec3::ONE, 0.7),
            fill: usual.fill.max(300.),
            fill_colour: usual.fill_colour.lerp(Vec3::splat(0.9), 0.7),
            fog: Some(if wide { (6., 62.) } else { (3., 40.) }),
        },
        sky::NIGHT => Look {
            sky: Vec3::new(0.025, 0.04, 0.1),
            sun: 2300.,
            sun_colour: Vec3::new(0.62, 0.74, 1.),
            fill: 270.,
            fill_colour: Vec3::new(0.45, 0.58, 1.),
            fog: Some(if wide { (20., 130.) } else { (15., 90.) }),
        },
        sky::DAY => Look {
            sky: Vec3::new(0.5, 0.72, 0.93),
            sun: 8500.,
            sun_colour: Vec3::new(1., 0.96, 0.88),
            fill: 440.,
            fill_colour: Vec3::new(0.84, 0.9, 1.),
            fog: None,
        },
        _ => usual,
    }
}

/// A map's own look, kept to go back to.
#[derive(Default)]
pub struct Shown {
    usual: Option<Look>,
    sky: u8,
    quality: Quality,
}
/// Something the weather brought, gone when it changes.
#[derive(Component)]
pub struct Brought;
/// Part of a map that only shows in a clear sky at night.
#[derive(Component)]
pub struct AtNight;

/// How high the map reaches above each spot, so it does not rain indoors.
#[derive(Resource, Default)]
pub struct Roofs {
    half: f32,
    side: usize,
    tops: Vec<f32>,
}
const CELL: f32 = 0.5;
impl Roofs {
    fn over(map: u8) -> Self {
        let half = proto::arena_half(map) + 12.;
        let side = (half * 2. / CELL).ceil() as usize;
        let mut tops = vec![-0.6_f32; side * side];
        let cell = |v: f32| ((v + half) / CELL).clamp(0., side as f32 - 1.) as usize;
        for (centre, size) in proto::arena::solids(map) {
            let top = centre[1] + size[1] * 0.5;
            for z in cell(centre[2] - size[2] * 0.5)..=cell(centre[2] + size[2] * 0.5) {
                for x in cell(centre[0] - size[0] * 0.5)..=cell(centre[0] + size[0] * 0.5) {
                    let at = &mut tops[z * side + x];
                    *at = at.max(top);
                }
            }
        }
        Self { half, side, tops }
    }
    fn top(&self, x: f32, z: f32) -> f32 {
        let (x, z) = ((x + self.half) / CELL, (z + self.half) / CELL);
        if x < 0. || z < 0. {
            return -0.6;
        }
        let (x, z) = (x as usize, z as usize);
        if x >= self.side || z >= self.side {
            return -0.6;
        }
        self.tops[z * self.side + x]
    }
}

/// Dresses the map in the match's weather (after `world::switch_map`).
pub fn change(
    mut commands: Commands,
    (session, settings, loaded): (Res<Session>, Res<Settings>, Res<LoadedMap>),
    mut shown: Local<Shown>,
    mut clear: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sun: Single<&mut DirectionalLight, With<Sun>>,
    camera: Single<Entity, With<ArenaCamera>>,
    brought: Query<Entity, With<Brought>>,
    mut nightly: Query<&mut Visibility, (With<AtNight>, With<MapPiece>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(map) = loaded.0.map(map_id) else {
        return;
    };
    let fresh = loaded.is_changed() || shown.usual.is_none();
    if fresh {
        shown.usual = Some(Look {
            sky: rgb(clear.0),
            sun: sun.illuminance,
            sun_colour: rgb(sun.color),
            fill: ambient.brightness,
            fill_colour: rgb(ambient.color),
            fog: None,
        });
    }
    // Building a map is done in its own light.
    let sky = if session.screen == Screen::Editor {
        sky::USUAL
    } else {
        sky::fit(map, session.sky)
    };
    if !fresh && shown.sky == sky && shown.quality == settings.quality {
        return;
    }
    shown.sky = sky;
    shown.quality = settings.quality;
    let look = look(shown.usual.expect("set above"), map, sky);
    clear.0 = colour(look.sky);
    sun.illuminance = look.sun;
    sun.color = colour(look.sun_colour);
    ambient.brightness = look.fill;
    ambient.color = colour(look.fill_colour);
    let mut camera = commands.entity(*camera);
    match look.fog {
        Some((start, end)) => camera.insert((
            FromGround(start, end),
            DistanceFog {
                color: colour(look.sky),
                falloff: FogFalloff::Linear { start, end },
                ..default()
            },
        )),
        None => camera.remove::<(FromGround, DistanceFog)>(),
    };
    for mut visibility in &mut nightly {
        visibility.set_if_neq(if sky == sky::USUAL {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for entity in &brought {
        commands.entity(entity).despawn();
    }
    if sky != sky::RAIN {
        commands.remove_resource::<Roofs>();
        return;
    }
    commands.insert_resource(Roofs::over(map));
    let snow = map == proto::MAP_GLACIER;
    let (size, tint) = if snow {
        (Vec3::splat(0.06), Color::srgba(0.93, 0.96, 1., 0.9))
    } else {
        // A streak along the way it falls.
        (
            Vec3::new(0.012, 0.55, 0.012),
            Color::srgba(0.72, 0.8, 0.92, 0.38),
        )
    };
    let mesh = meshes.add(Cuboid::from_size(size));
    let material = materials.add(StandardMaterial {
        base_color: tint,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let tilt = if snow {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_arc(Vec3::NEG_Y, RAIN.normalize())
    };
    let drops = match settings.quality {
        Quality::Low => 160,
        Quality::Medium => 320,
        Quality::High => 520,
    };
    let drops = if snow { drops * 2 } else { drops };
    for k in 0..drops {
        commands.spawn((
            Brought,
            Drop { k: k as f32, snow },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_rotation(tilt),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
    }
}

/// Where the fog begins and ends, seen from the ground.
#[derive(Component)]
pub struct FromGround(f32, f32);
/// Thinner from high above (battle royale's flight), or there would be no
/// ground to choose a landing on.
pub fn thin(mut camera: Query<(&Transform, &FromGround, &mut DistanceFog), With<ArenaCamera>>) {
    for (at, near, mut fog) in &mut camera {
        let up = (at.translation.y - 9.).max(0.) * 2.2;
        let want = near.1 + up;
        if let FogFalloff::Linear { end, .. } = fog.falloff
            && (end - want).abs() > 0.01
        {
            fog.falloff = FogFalloff::Linear {
                start: near.0 + up * 0.7,
                end: want,
            };
        }
    }
}

/// How rain and a snowstorm move (m/s).
const RAIN: Vec3 = Vec3::new(1.6, -17., 0.8);
const STORM: Vec3 = Vec3::new(8., -3.2, 3.);
#[derive(Component)]
pub struct Drop {
    k: f32,
    snow: bool,
}
/// Where drop `k` is around `eye` after `t` seconds: in a box that repeats,
/// so drops stay put in the world as the camera moves.
fn drop_at(k: f32, snow: bool, t: f32, eye: Vec3) -> Vec3 {
    const BOX: Vec3 = Vec3::new(24., 14., 24.);
    let start = Vec3::new(k * 7.31, k * 3.77, k * 11.93);
    let pace = if snow { STORM } else { RAIN } * (0.85 + (k * 0.37).fract() * 0.3);
    let gust = if snow {
        Vec3::new((t * 0.7 + k).sin(), 0., (t * 0.9 + k * 1.7).cos())
    } else {
        Vec3::ZERO
    };
    // Wrapped per axis before subtracting, to stay exact in long sessions.
    let fallen = (pace.as_dvec3() * f64::from(t))
        .rem_euclid(BOX.as_dvec3())
        .as_vec3();
    let local = (start + fallen + gust - eye + BOX * 0.5).rem_euclid(BOX);
    eye - BOX * 0.5 + local
}
/// Keeps rain or snow falling around the camera, and out of buildings.
pub fn fall(
    time: Res<Time>,
    roofs: Option<Res<Roofs>>,
    camera: Single<&Transform, (With<ArenaCamera>, Without<Drop>)>,
    mut drops: Query<(&Drop, &mut Transform, &mut Visibility)>,
) {
    let Some(roofs) = roofs else {
        return;
    };
    let t = time.elapsed_secs();
    for (drop, mut tr, mut visibility) in &mut drops {
        let at = drop_at(drop.k, drop.snow, t, camera.translation);
        tr.translation = at;
        // Right in front of the eye a drop would fill the screen.
        let near = at.distance_squared(camera.translation) < 1.;
        visibility.set_if_neq(if near || at.y < roofs.top(at.x, at.z) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// The sound of the weather, which plays round and round.
#[derive(Component)]
pub struct Hiss;
pub fn sound(
    mut commands: Commands,
    (session, settings, roofs): (Res<Session>, Res<Settings>, Option<Res<Roofs>>),
    bank: Res<crate::audio::AudioBank>,
    camera: Single<&Transform, With<ArenaCamera>>,
    time: Res<Time>,
    mut playing: Query<(Entity, &mut AudioSink), With<Hiss>>,
    started: Query<Entity, With<Hiss>>,
    mut loud: Local<f32>,
) {
    let Some(roofs) = roofs else {
        for entity in &started {
            commands.entity(entity).despawn();
        }
        return;
    };
    if started.is_empty() {
        *loud = 0.;
        let clip = if session.map == Map::Glacier {
            bank.storm.clone()
        } else {
            bank.rain.clone()
        };
        commands.spawn((
            Hiss,
            AudioPlayer::new(clip),
            PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(0.)),
        ));
    }
    let eye = camera.translation;
    let outside = matches!(session.screen, Screen::Playing | Screen::Dead);
    // Softer under a roof.
    let want = if !outside {
        0.
    } else if roofs.top(eye.x, eye.z) > eye.y {
        0.12
    } else {
        0.3
    };
    *loud += (want - *loud) * (1. - (-time.delta_secs() * 4.).exp());
    for (_, mut sink) in &mut playing {
        sink.set_volume(bevy::audio::Volume::Linear(*loud * settings.volume));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn usual() -> Look {
        Look {
            sky: Vec3::new(0.47, 0.71, 0.94),
            sun: 9000.,
            sun_colour: Vec3::ONE,
            fill: 450.,
            fill_colour: Vec3::ONE,
            fog: None,
        }
    }
    #[test]
    fn bots_see_about_as_far_as_people() {
        for map in proto::MAPS.into_iter().chain([proto::MAP_HAVEN]) {
            for &sky in sky::of(map) {
                let Some((start, end)) = look(usual(), map, sky).fog else {
                    continue;
                };
                // Where bots lose sight of someone, people still see a
                // little of them, but not much more than that in fog.
                let left = 1. - (sky::sight(map, sky) - start) / (end - start);
                assert!(left > 0.3, "{map} {sky}: {left}");
                assert!(sky != sky::FOG || left < 0.6, "{map} {sky}: {left}");
            }
        }
        assert_eq!(look(usual(), 0, sky::USUAL), usual());
    }
    #[test]
    fn the_menu_offers_what_the_map_has() {
        let mut choice = None;
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(name(choice, Map::Glacier));
            choice = step(choice, Map::Glacier, true);
        }
        assert_eq!(seen, ["RANDOM", "USUAL", "SNOWSTORM", "FOG", "DAY"]);
        assert_eq!(choice, None);
        assert_eq!(name(Some(sky::FOG), Map::Metro), "INDOORS");
        assert_eq!(choose(Some(sky::NIGHT), Map::Glacier, 1.), sky::USUAL);
        let rolled: std::collections::HashSet<u8> = (0..60)
            .map(|i| choose(None, Map::Skyreach, 3. + i as f32 * 0.37))
            .collect();
        assert_eq!(rolled.len(), 4);
    }
    #[test]
    fn it_does_not_rain_indoors() {
        // Foundry's hill has a roof over part of the map: under every box
        // the drops stop at its top.
        let roofs = Roofs::over(proto::MAP_FOUNDRY);
        for (centre, size) in proto::arena::solids(proto::MAP_FOUNDRY) {
            let top = centre[1] + size[1] * 0.5;
            assert!(roofs.top(centre[0], centre[2]) >= top);
        }
        assert_eq!(roofs.top(500., 0.), -0.6);
        // Drops stay around the camera, also after hours.
        for k in 0..50 {
            let eye = Vec3::new(20., 3., -11.);
            let at = drop_at(k as f32, k % 2 == 0, 9000., eye);
            assert!((at - eye).abs().cmple(Vec3::splat(12.01)).all());
        }
    }
}
