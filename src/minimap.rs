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
/// arena is about 60 m square.
const SIZE: f32 = 168.;
const HALF: f32 = 31.;
const BLIP: f32 = 7.;
/// Enough blips for every other combatant.
const BLIPS: usize = 8;

#[derive(Component)]
pub struct Minimap;
#[derive(Component)]
pub struct MapBlock;
#[derive(Component)]
pub struct Blip(usize);
#[derive(Component)]
pub struct Me;

/// Where world point (x, z) lands on the minimap (px from its top left).
pub fn to_map(x: f32, z: f32) -> Vec2 {
    Vec2::new(x + HALF, z + HALF) * (SIZE / (2. * HALF))
}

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
    commands.entity(root).with_children(|p| {
        for (centre, size) in fiveplay_net::arena::spawn_cover(crate::supply::map_id(map)) {
            // Thin roofs and ledges duplicate what is under them, and
            // ground slabs are not obstacles.
            let top = centre[1] + size[1] * 0.5;
            if size[1] < 0.2 || top <= 0.35 || size[0] * size[2] > 900. {
                continue;
            }
            let corner = to_map(centre[0] - size[0] * 0.5, centre[2] - size[2] * 0.5);
            let span = to_map(centre[0] + size[0] * 0.5, centre[2] + size[2] * 0.5) - corner;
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
    (settings, session, loaded, streaks, waves): (
        Res<Settings>,
        Res<Session>,
        Res<LoadedMap>,
        Res<crate::streaks::Streaks>,
        Res<crate::horde::Waves>,
    ),
    mut built: Local<Option<Map>>,
    mut root: Single<(Entity, &mut Visibility), (With<Minimap>, Without<Blip>)>,
    blocks: Query<Entity, With<MapBlock>>,
    player: Single<(&Player, &Transform), (Without<Bot>, Without<ArenaCamera>)>,
    camera: Single<&Transform, With<ArenaCamera>>,
    bots: Query<(&Bot, &Transform, &Visibility), (Without<Blip>, Without<Minimap>)>,
    mut blips: Query<
        (&Blip, &mut Node, &mut BackgroundColor, &mut Visibility),
        (Without<Minimap>, Without<Me>, Without<Bot>),
    >,
    mut me: Single<(&mut Node, &mut UiTransform), (With<Me>, Without<Blip>)>,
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

    let (me_player, me_tr) = *player;
    let at = to_map(me_tr.translation.x, me_tr.translation.z);
    me.0.left = px(at.x - 7.);
    me.0.top = px(at.y - 7.);
    // Facing -Z (yaw 0) points up; turning left (yaw up) turns it anticlockwise.
    me.1.rotation = Rot2::radians(-me_player.yaw);

    let eye = camera.translation;
    for (blip, mut node, mut colour, mut visibility) in &mut blips {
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
        if !ally && !given_away && !in_sight(&spatial, eye, tr.translation + Vec3::Y * 1.2) {
            *visibility = Visibility::Hidden;
            continue;
        }
        let pos = to_map(tr.translation.x, tr.translation.z);
        node.left = px(pos.x - BLIP * 0.5);
        node.top = px(pos.y - BLIP * 0.5);
        colour.0 = settings.colour_mode.text(ally);
        *visibility = Visibility::Inherited;
    }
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
        assert_eq!(to_map(-HALF, -HALF), Vec2::ZERO);
        assert_eq!(to_map(HALF, HALF), Vec2::splat(SIZE));
        // North (-Z) is up.
        assert!(to_map(0., -10.).y < to_map(0., 10.).y);
    }
}
