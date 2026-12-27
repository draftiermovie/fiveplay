//! Team colours, with modes for colour-blind players (Settings > Team
//! colours). Your team is always "ally" and the other is "enemy":
//! - Standard: blue and red;
//! - Red-green safe (protanopia, deuteranopia): blue and orange;
//! - Blue-yellow safe (tritanopia): teal and crimson;
//! - Bright and dark (seeing no colours): deep blue and pale yellow.
//!
//! The mode recolours soldiers' team stripes, name tags, the scoreboard, the
//! minimap, flags, dog tags and shot tracers. All but the standard one also
//! put a mark before names, so nothing depends on colour alone.
use crate::{game::Settings, score};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColourMode {
    #[default]
    Standard,
    RedGreen,
    BlueYellow,
    Contrast,
}
impl ColourMode {
    pub const ALL: [ColourMode; 4] = [
        ColourMode::Standard,
        ColourMode::RedGreen,
        ColourMode::BlueYellow,
        ColourMode::Contrast,
    ];
    pub fn name(self) -> &'static str {
        match self {
            ColourMode::Standard => "STANDARD",
            ColourMode::RedGreen => "RED-GREEN SAFE",
            ColourMode::BlueYellow => "BLUE-YELLOW SAFE",
            ColourMode::Contrast => "BRIGHT AND DARK",
        }
    }
    /// Short name used in the save file.
    pub fn key(self) -> &'static str {
        match self {
            ColourMode::Standard => "standard",
            ColourMode::RedGreen => "red-green",
            ColourMode::BlueYellow => "blue-yellow",
            ColourMode::Contrast => "contrast",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
    /// A team's colour on soldiers, flags and tracers (`score::BLUE` is the
    /// player's team, `score::RED` the other).
    pub fn team(self, team: usize) -> (f32, f32, f32) {
        let ally = team == score::BLUE;
        match (self, ally) {
            (ColourMode::Standard, true) => (0.12, 0.45, 0.9),
            (ColourMode::Standard, false) => (0.85, 0.25, 0.12),
            (ColourMode::RedGreen, true) => (0.05, 0.42, 0.95),
            (ColourMode::RedGreen, false) => (0.95, 0.58, 0.02),
            (ColourMode::BlueYellow, true) => (0.0, 0.68, 0.62),
            (ColourMode::BlueYellow, false) => (0.88, 0.12, 0.36),
            (ColourMode::Contrast, true) => (0.05, 0.16, 0.6),
            (ColourMode::Contrast, false) => (1., 0.95, 0.55),
        }
    }
    /// Team score block fills on the HUD (your team `ally`).
    pub fn hud_fill(self, ally: bool) -> Color {
        match (self, ally) {
            (ColourMode::Standard, true) => crate::theme::ONLINE,
            (ColourMode::Standard, false) => crate::theme::DANGER,
            (ColourMode::RedGreen, true) => Color::srgb(0.05, 0.55, 1.),
            (ColourMode::RedGreen, false) => Color::srgb(1., 0.62, 0.1),
            (ColourMode::BlueYellow, true) => Color::srgb(0., 0.74, 0.68),
            (ColourMode::BlueYellow, false) => Color::srgb(0.9, 0.16, 0.4),
            (ColourMode::Contrast, true) => Color::srgb(0.42, 0.5, 0.85),
            (ColourMode::Contrast, false) => Color::srgb(0.95, 0.9, 0.5),
        }
    }
    /// The lighter tint for text and the minimap.
    pub fn text(self, ally: bool) -> Color {
        match (self, ally) {
            (ColourMode::Standard, true) => Color::srgb(0.45, 0.82, 1.),
            (ColourMode::Standard, false) => Color::srgb(1., 0.42, 0.3),
            (ColourMode::RedGreen, true) => Color::srgb(0.42, 0.7, 1.),
            (ColourMode::RedGreen, false) => Color::srgb(1., 0.72, 0.18),
            (ColourMode::BlueYellow, true) => Color::srgb(0.3, 0.95, 0.85),
            (ColourMode::BlueYellow, false) => Color::srgb(1., 0.4, 0.58),
            (ColourMode::Contrast, true) => Color::srgb(0.5, 0.6, 0.9),
            (ColourMode::Contrast, false) => Color::srgb(1., 0.97, 0.7),
        }
    }
    /// What stands before a name: a dot for your team, a diamond for the
    /// others. The standard colours do without.
    pub fn mark(self, ally: bool) -> &'static str {
        match (self, ally) {
            (ColourMode::Standard, _) => "",
            (_, true) => "\u{25CF} ",
            (_, false) => "\u{25C6} ",
        }
    }
    /// The health bar, with plenty and with little `low` left.
    pub fn health(self, low: bool) -> Color {
        match (self, low) {
            (ColourMode::Standard | ColourMode::BlueYellow, false) => crate::theme::HEALTH,
            (ColourMode::Standard | ColourMode::BlueYellow, true) => crate::theme::DANGER,
            (ColourMode::RedGreen, false) => Color::srgb(0.3, 0.65, 1.),
            (ColourMode::RedGreen, true) => Color::srgb(1., 0.62, 0.1),
            (ColourMode::Contrast, false) => Color::srgb(0.5, 0.62, 0.78),
            (ColourMode::Contrast, true) => Color::srgb(1., 0.55, 0.1),
        }
    }
}

/// Glowing team materials (index `score::RED` / `score::BLUE`) for flags,
/// dog tags and tracers; recoloured with the mode.
#[derive(Resource)]
pub struct TeamMaterials {
    pub team: [Handle<StandardMaterial>; 2],
}

fn glow(rgb: (f32, f32, f32)) -> (Color, LinearRgba) {
    let (r, g, b) = rgb;
    (
        Color::srgb(r, g, b),
        LinearRgba::rgb(r * 3., g * 3., b * 3.),
    )
}

pub fn setup(
    mut commands: Commands,
    settings: Res<Settings>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Indexed by team id (`score::RED` is 0, `score::BLUE` 1).
    let team = std::array::from_fn(|t| {
        let (base_color, emissive) = glow(settings.colour_mode.team(t));
        materials.add(StandardMaterial {
            base_color,
            emissive,
            ..default()
        })
    });
    commands.insert_resource(TeamMaterials { team });
}

/// Recolours team materials (and the soldiers' team stripes) when the mode
/// changes.
pub fn apply(
    settings: Res<Settings>,
    teams: Res<TeamMaterials>,
    kit: Option<Res<crate::soldier::SoldierKit>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<Option<ColourMode>>,
) {
    let mode = settings.colour_mode;
    if *shown == Some(mode) {
        return;
    }
    let Some(kit) = kit else {
        return;
    };
    *shown = Some(mode);
    for t in [score::RED, score::BLUE] {
        let (base_color, emissive) = glow(mode.team(t));
        for handle in [&teams.team[t], &kit.team_colour(t)] {
            if let Some(mut m) = materials.get_mut(handle) {
                m.base_color = base_color;
                m.emissive = emissive * if handle == &teams.team[t] { 1. } else { 0.57 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_cycle_save_and_keep_the_teams_apart() {
        for mode in ColourMode::ALL {
            assert_eq!(ColourMode::from_key(mode.key()), Some(mode));
            let (a, e) = (mode.team(score::BLUE), mode.team(score::RED));
            let gap = (a.0 - e.0).abs() + (a.1 - e.1).abs() + (a.2 - e.2).abs();
            assert!(gap > 0.8, "{mode:?} teams too alike");
            // Marks tell them apart too, but for the standard colours.
            assert_eq!(
                mode.mark(true) == mode.mark(false),
                mode == ColourMode::Standard
            );
        }
        assert_eq!(
            crate::ui::step(&ColourMode::ALL, ColourMode::Contrast, true),
            ColourMode::Standard
        );
        // Without any colour, one is much brighter than the other.
        let bright = |ally| ColourMode::Contrast.text(ally).to_linear().luminance();
        assert!(bright(false) > bright(true) * 2.);
    }
}
