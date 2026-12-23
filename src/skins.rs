//! Weapon skins: paints for the first-person guns, unlocked by career kills
//! and picked per gun on the Loadout screen. Only you see them.
use crate::{
    game::*,
    save::Career,
    weapons::{Arsenal, AttachmentPart, GunSkin},
};
use bevy::prelude::*;

pub struct Skin {
    pub name: &'static str,
    /// Name in the save file.
    pub key: &'static str,
    /// Career kills that unlock it.
    pub kills: u32,
    /// Tint over the gun's own colours; `None` leaves them alone.
    pub tint: Option<Color>,
    pub metal: f32,
    /// Glow, as a share of the tint.
    pub glow: f32,
}
const fn skin(
    name: &'static str,
    key: &'static str,
    kills: u32,
    (r, g, b): (f32, f32, f32),
    metal: f32,
    glow: f32,
) -> Skin {
    Skin {
        name,
        key,
        kills,
        tint: Some(Color::srgb(r, g, b)),
        metal,
        glow,
    }
}
pub const SKINS: [Skin; 8] = [
    Skin {
        name: "STANDARD",
        key: "standard",
        kills: 0,
        tint: None,
        metal: 0.,
        glow: 0.,
    },
    skin("FOREST", "forest", 25, (0.3, 0.75, 0.3), 0., 0.),
    skin("DESERT", "desert", 75, (1., 0.72, 0.38), 0., 0.),
    skin("ARCTIC", "arctic", 150, (0.75, 0.95, 1.), 0., 0.12),
    skin("CRIMSON", "crimson", 300, (1., 0.12, 0.14), 0.2, 0.03),
    skin("COBALT", "cobalt", 500, (0.15, 0.4, 1.), 0.2, 0.05),
    skin("NEON", "neon", 750, (0.7, 0.2, 1.), 0., 0.5),
    skin("GOLD", "gold", 1000, (1., 0.7, 0.15), 0.75, 0.12),
];
pub fn unlocked(skin: usize, kills: u32) -> bool {
    SKINS.get(skin).is_some_and(|s| kills >= s.kills)
}
pub fn from_key(key: &str) -> Option<usize> {
    SKINS.iter().position(|s| s.key == key)
}

/// The painted materials, made from the guns' own when first needed.
#[derive(Default)]
pub struct Paints(Vec<Handle<StandardMaterial>>);

/// Paints each first-person gun with its skin: the parts that have the
/// models' "paint" material. Grips, barrels and hands keep their own.
pub fn paint(
    arsenal: Res<Arsenal>,
    models: Res<crate::models::Models>,
    guns: Query<(&GunSkin, &Children)>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>, Without<AttachmentPart>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut paints: Local<Paints>,
) {
    if guns.is_empty() {
        return;
    }
    let plain = models.material("paint");
    if paints.0.is_empty() {
        let Some(base) = materials.get(&plain).cloned() else {
            return;
        };
        paints.0 = SKINS
            .iter()
            .map(|s| match s.tint {
                None => plain.clone(),
                Some(tint) => materials.add(StandardMaterial {
                    base_color: tint,
                    metallic: s.metal,
                    perceptual_roughness: if s.metal > 0. { 0.35 } else { 0.8 },
                    emissive: tint.to_linear() * s.glow,
                    ..base.clone()
                }),
            })
            .collect();
    }
    for (gun, children) in &guns {
        let want = &paints.0[arsenal.skins[gun.0].min(SKINS.len() - 1)];
        for child in children.iter() {
            if let Ok(mut material) = parts.get_mut(child)
                && material.0 != *want
                && paints.0.contains(&material.0)
            {
                material.0 = want.clone();
            }
        }
    }
}

/// Says so when a kill unlocks a skin.
pub fn announce(
    mut commands: Commands,
    career: Res<Career>,
    settings: Res<Settings>,
    mut session: ResMut<Session>,
    mut last: Local<Option<u32>>,
) {
    let before = last.replace(career.kills).unwrap_or(career.kills);
    let new = SKINS
        .iter()
        .find(|s| s.kills > before && s.kills <= career.kills);
    if let Some(skin) = new {
        session.notice = format!("SKIN UNLOCKED  /  {}", skin.name);
        session.notice_time = 3.5;
        crate::audio::play(&mut commands, &settings, 0.9, |b| b.streak.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skins_unlock_in_order_and_the_first_is_free() {
        assert!(unlocked(0, 0) && !unlocked(1, 24) && unlocked(1, 25));
        assert!(!unlocked(SKINS.len(), u32::MAX));
        assert!(SKINS.windows(2).all(|w| w[0].kills < w[1].kills));
        for (i, s) in SKINS.iter().enumerate() {
            assert_eq!(from_key(s.key), Some(i));
        }
    }
}
