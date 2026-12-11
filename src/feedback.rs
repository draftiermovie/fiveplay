//! Hit and kill feedback: a tick on every hit, a chime on a kill, and small
//! damage numbers that float up from where the shot landed and fade (gold for
//! headshots). Shotgun pellets on the same target add up into one number.
//! Online the number is the damage the server applies for that hit (same
//! weapon table and hit-zone multipliers).
use crate::{game::*, world::ArenaCamera};
use bevy::prelude::*;

/// Seconds a number stays up, and how far it rises (m).
const LIFE: f32 = 0.85;
const RISE: f32 = 0.7;
const GOLD: Color = Color::srgb(1., 0.8, 0.25);

#[derive(Component)]
pub struct DamageNumber {
    at: Vec3,
    age: f32,
    head: bool,
}

/// Damage dealt by one trigger pull, per target: (target, damage, headshot,
/// where the first pellet landed).
#[derive(Default)]
pub struct Dealt(Vec<(usize, f32, bool, Vec3)>);
impl Dealt {
    pub fn add(&mut self, target: usize, damage: f32, head: bool, at: Vec3) {
        match self.0.iter_mut().find(|d| d.0 == target) {
            Some(d) => {
                d.1 += damage;
                d.2 |= head;
            }
            None => self.0.push((target, damage, head, at)),
        }
    }
    /// Shows a number for each target hit.
    pub fn show(self, commands: &mut Commands) {
        for (_, damage, head, at) in self.0 {
            spawn_number(commands, at, damage, head);
        }
    }
}

fn spawn_number(commands: &mut Commands, at: Vec3, damage: f32, head: bool) {
    commands.spawn((
        DamageNumber { at, age: 0., head },
        Text::new(format!("{:.0}", damage.max(1.))),
        TextFont {
            font_size: if head { 24. } else { 19. }.into(),
            ..default()
        },
        TextColor(if head { GOLD } else { Color::WHITE }),
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::srgba(0., 0., 0., 0.8),
        },
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
        Visibility::Hidden,
        GlobalZIndex(5),
    ));
}

/// Hit marker sound, or the headshot ding (Settings > Headshot ding), and
/// the kill chime when the shot killed.
pub fn hit_sound(commands: &mut Commands, settings: &Settings, killed: bool, head: bool) {
    if head && settings.headshot_ding {
        crate::audio::play(commands, settings, 0.6, |bank| bank.headshot.clone());
    } else {
        crate::audio::play(commands, settings, 0.7, |bank| bank.hit.clone());
    }
    if killed {
        kill_sound(commands, settings);
    }
}
pub fn kill_sound(commands: &mut Commands, settings: &Settings) {
    crate::audio::play(commands, settings, 0.85, |bank| bank.kill.clone());
}

/// Floats the numbers up, fades them and removes them when done.
pub fn update(
    mut commands: Commands,
    time: Res<Time>,
    camera: Single<(&Camera, &Transform), With<ArenaCamera>>,
    upscale: Res<crate::graphics::Upscale>,
    mut numbers: Query<(
        Entity,
        &mut DamageNumber,
        &mut Node,
        &mut TextColor,
        &mut Visibility,
        &ComputedNode,
    )>,
) {
    let (cam, cam_tr) = *camera;
    // The camera's GlobalTransform lags a frame; use this frame's Transform.
    let cam_global = GlobalTransform::from(*cam_tr);
    for (entity, mut number, mut node, mut color, mut visibility, computed) in &mut numbers {
        number.age += time.delta_secs();
        if number.age >= LIFE {
            commands.entity(entity).despawn();
            continue;
        }
        let k = number.age / LIFE;
        let at = number.at + Vec3::Y * RISE * (1. - (1. - k) * (1. - k));
        let Ok(screen) = cam
            .world_to_viewport(&cam_global, at)
            .map(|p| p * upscale.to_screen)
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let size = computed.size() * computed.inverse_scale_factor();
        node.left = px(screen.x - size.x * 0.5);
        node.top = px(screen.y - size.y * 0.5);
        let base = if number.head { GOLD } else { Color::WHITE };
        color.0 = base.with_alpha((1. - k).powf(0.6));
        *visibility = Visibility::Inherited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pellets_on_one_target_add_up() {
        let mut dealt = Dealt::default();
        dealt.add(2, 16., false, Vec3::X);
        dealt.add(2, 40., true, Vec3::Y);
        dealt.add(4, 12., false, Vec3::Z);
        assert_eq!(dealt.0.len(), 2);
        assert_eq!(dealt.0[0], (2, 56., true, Vec3::X));
    }
}
