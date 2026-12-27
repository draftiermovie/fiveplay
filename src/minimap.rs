//! Minimap (Settings > Minimap): a small north-up plan of the arena in the
//! top-right corner while playing. It shows the walls and cover, you as an
//! arrow pointing where you look, your teammates always, and enemies only
//! while you can see them (so it never gives away a hidden enemy). Team
//! colours follow the colour-blind setting.
use crate::{
    combat::Bot,
    game::*,
    player::Player,
    score,
    world::{ArenaCamera, LoadedMap},
};
use avian3d::prelude::*;
use bevy::prelude::*;

/// Size on screen (px) and the half-width of the area it covers (m): every
/// arena but Haven is about 60 m square.
const SIZE: f32 = 168.;
const HALF: f32 = 31.;
const BLIP: f32 = 7.;
/// Enough blips for every other combatant.
const BLIPS: usize = score::COMBATANTS - 1;
/// In battle royale, how far away others show up when in sight (m).
const NEAR: f32 = 45.;

#[derive(Component)]
pub struct Minimap;
#[derive(Component)]
pub struct MapBlock;
#[derive(Component)]
pub struct Blip(usize);
#[derive(Component)]
pub struct Me;

/// Where world point (x, z) lands on the minimap (px from its top left), if
/// that covers `half` metres each way.
pub fn to_map(x: f32, z: f32, half: f32) -> Vec2 {
    Vec2::new(x + half, z + half) * (SIZE / (2. * half))
}
/// The half-width of the area shown of `map`.
fn half(map: Option<Map>) -> f32 {
    match map {
        Some(Map::Haven) => fiveplay_net::haven::HALF + 4.,
        _ => HALF,
    }
}
/// The edge of the zone now (false) and next (true).
#[derive(Component)]
pub struct Ring(bool);

pub fn setup(mut commands: Commands) {
    commands
        .spawn((
            Minimap,
            Node {
                position_type: PositionType::Absolute,
                top: px(24),
                left: px(24),
                width: px(SIZE),
                height: px(SIZE),
                border: UiRect::all(px(1)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(crate::theme::hud_plate().with_alpha(0.9)),
            BorderColor::all(crate::theme::BORDER),
            Visibility::Hidden,
            GlobalZIndex(3),
        ))
        .with_children(|p| {
            for i in 0..BLIPS + fiveplay_net::horde::MAX_ZOMBIES {
                p.spawn((
                    Blip(i),
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(BLIP),
                        height: px(BLIP),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                    Visibility::Hidden,
                    ZIndex(2),
                ));
            }
            for next in [false, true] {
                p.spawn((
                    Ring(next),
                    Node {
                        position_type: PositionType::Absolute,
                        border: UiRect::all(px(if next { 1.5 } else { 2.5 })),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BorderColor::all(if next {
                        Color::srgba(1., 1., 1., 0.9)
                    } else {
                        Color::srgb(0.72, 0.4, 1.)
                    }),
                    Visibility::Hidden,
                    ZIndex(1),
                ));
            }
            // You: a dot with a pointer, turned to where you look.
            p.spawn((
                Me,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(14),
                    height: px(14),
                    align_items: AlignItems::Center,
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                UiTransform::IDENTITY,
                ZIndex(3),
            ))
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: px(2),
                        height: px(6),
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                ));
                p.spawn((
                    Node {
                        width: px(8),
                        height: px(8),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::WHITE),
                ));
            });
        });
}

/// Draws the arena's walls and cover when a map loads.
fn build(commands: &mut Commands, root: Entity, map: Map) {
    let half = half(Some(map));
    let boxes = match map {
        // Whole houses, not each of their walls.
        Map::Haven => {
            let props = &fiveplay_net::haven::haven().props;
            props.iter().map(|p| p.outline()).collect()
        }
        _ => fiveplay_net::arena::spawn_cover(crate::supply::map_id(map)),
    };
    commands.entity(root).with_children(|p| {
        for (centre, size) in boxes {
            // Thin roofs and ledges duplicate what is under them, and
            // ground slabs are not obstacles.
            let top = centre[1] + size[1] * 0.5;
            if size[1] < 0.2 || top <= 0.35 || size[0] * size[2] > 900. {
                continue;
            }
            let corner = to_map(centre[0] - size[0] * 0.5, centre[2] - size[2] * 0.5, half);
            let span = to_map(centre[0] + size[0] * 0.5, centre[2] + size[2] * 0.5, half) - corner;
            // Walls stand out; low cover and platforms are fainter.
            let alpha = if size[1] >= 1.4 { 0.55 } else { 0.3 };
            p.spawn((
                MapBlock,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(corner.x),
                    top: px(corner.y),
                    width: px(span.x.max(1.)),
                    height: px(span.y.max(1.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.7, 0.8, 0.9, alpha)),
            ));
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    (settings, session, loaded, streaks, waves, net): (
        Res<Settings>,
        Res<Session>,
        Res<LoadedMap>,
        Res<crate::streaks::Streaks>,
        Res<crate::horde::Waves>,
        Res<crate::net::Net>,
    ),
    mut built: Local<Option<Map>>,
    mut root: Single<(Entity, &mut Visibility), (With<Minimap>, Without<Blip>)>,
    blocks: Query<Entity, With<MapBlock>>,
    player: Single<(&Player, &Transform), (Without<Bot>, Without<ArenaCamera>)>,
    camera: Single<&Transform, With<ArenaCamera>>,
    bots: Query<(&Bot, &Transform, &Visibility), (Without<Blip>, Without<Minimap>)>,
    mut blips: Query<
        (
            &Blip,
            &mut Node,
            &mut BackgroundColor,
            &mut Visibility,
            &mut UiTransform,
        ),
        (Without<Minimap>, Without<Me>, Without<Bot>, Without<Ring>),
    >,
    mut me: Single<(&mut Node, &mut UiTransform), (With<Me>, Without<Blip>)>,
    mut rings: Query<
        (&Ring, &mut Node, &mut Visibility),
        (Without<Blip>, Without<Me>, Without<Minimap>, Without<Bot>),
    >,
    spatial: SpatialQuery,
) {
    let playing = matches!(session.screen, Screen::Playing | Screen::Dead);
    let shown = settings.minimap && playing && loaded.0.is_some();
    let want = if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if *root.1 != want {
        *root.1 = want;
    }
    if !shown {
        return;
    }
    if *built != loaded.0 {
        for block in &blocks {
            commands.entity(block).despawn();
        }
        if let Some(map) = loaded.0 {
            build(&mut commands, root.0, map);
        }
        *built = loaded.0;
    }

    let half = half(loaded.0);
    let to_map = |x, z| to_map(x, z, half);
    let zone = net.royale().map(|r| r.zone);
    for (ring, mut node, mut visibility) in &mut rings {
        let circle = zone.map(|z| match ring.0 {
            true => (z.next, z.next_radius),
            false => (z.centre, z.radius),
        });
        // A circle around the whole map is left out.
        let Some((centre, radius)) = circle.filter(|c| c.1 > 0.1 && c.1 < half * 1.4) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let corner = to_map(centre[0] - radius, centre[1] - radius);
        let across = radius * SIZE / half;
        node.left = px(corner.x);
        node.top = px(corner.y);
        node.width = px(across);
        node.height = px(across);
        *visibility = Visibility::Inherited;
    }

    let (me_player, me_tr) = *player;
    let at = to_map(me_tr.translation.x, me_tr.translation.z);
    me.0.left = px(at.x - 7.);
    me.0.top = px(at.y - 7.);
    // Facing -Z (yaw 0) points up; turning left (yaw up) turns it anticlockwise.
    me.1.rotation = Rot2::radians(-me_player.yaw);

    let eye = camera.translation;
    for (blip, mut node, mut colour, mut visibility, mut turn) in &mut blips {
        // After the combatants come the zombies, always shown.
        if let Some(k) = blip.0.checked_sub(BLIPS) {
            let Some(z) = waves.shown.get(k) else {
                *visibility = Visibility::Hidden;
                continue;
            };
            let pos = to_map(z.feet.x, z.feet.z);
            node.left = px(pos.x - BLIP * 0.5);
            node.top = px(pos.y - BLIP * 0.5);
            colour.0 = settings.colour_mode.text(false);
            shape(&mut node, &mut turn, false);
            *visibility = Visibility::Inherited;
            continue;
        }
        let Some((bot, tr, _)) = bots
            .iter()
            .find(|(b, _, v)| b.index == blip.0 && **v != Visibility::Hidden && b.health > 0.)
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let ally = !score::enemies(session.mode, score::PLAYER, bot.id());
        // Enemies only while in sight, just after an unsilenced shot, or
        // during a radar scan.
        let given_away = streaks.radar > 0. || streaks.heard[bot.id()] > 0.;
        let away = eye.distance(tr.translation);
        let far = session.mode == Mode::Royale && away > NEAR;
        if !ally && far {
            *visibility = Visibility::Hidden;
            continue;
        }
        let seen = || {
            away < crate::weather::sight(&session)
                && in_sight(&spatial, eye, tr.translation + Vec3::Y * 1.2)
        };
        if !ally && !given_away && !seen() {
            *visibility = Visibility::Hidden;
            continue;
        }
        let pos = to_map(tr.translation.x, tr.translation.z);
        node.left = px(pos.x - BLIP * 0.5);
        node.top = px(pos.y - BLIP * 0.5);
        colour.0 = settings.colour_mode.text(ally);
        shape(&mut node, &mut turn, ally);
        *visibility = Visibility::Inherited;
    }
}

/// Your team is round and everyone else is a diamond, so the two can be told
/// apart without their colours.
fn shape(node: &mut Node, turn: &mut UiTransform, ally: bool) {
    (node.border_radius, turn.rotation) = if ally {
        (BorderRadius::MAX, Rot2::IDENTITY)
    } else {
        (BorderRadius::ZERO, Rot2::FRAC_PI_4)
    };
}

/// Nothing solid between the eye and the target (the target's own body
/// may stop the ray just short of it).
fn in_sight(spatial: &SpatialQuery, from: Vec3, to: Vec3) -> bool {
    if crate::grenades::smoke_hides(from, to) {
        return false;
    }
    let offset = to - from;
    let distance = offset.length();
    let Ok(dir) = Dir3::new(offset) else {
        return true;
    };
    spatial
        .cast_ray(from, dir, distance, true, &SpatialQueryFilter::default())
        .is_none_or(|hit| hit.distance >= distance - 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_arena_fits_the_minimap() {
        assert_eq!(to_map(-HALF, -HALF, HALF), Vec2::ZERO);
        assert_eq!(to_map(HALF, HALF, HALF), Vec2::splat(SIZE));
        // North (-Z) is up.
        assert!(to_map(0., -10., HALF).y < to_map(0., 10., HALF).y);
    }
}
