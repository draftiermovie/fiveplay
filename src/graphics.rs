//! Graphics quality presets and the frame-rate limit, for weaker PCs.
//!
//! - Low: no shadows and no anti-aliasing.
//! - Medium: shadows at the default resolution, 2x anti-aliasing.
//! - High (default): sharper shadows (4096 px), 4x anti-aliasing.
//!
//! The Shadows setting still turns shadows off at Medium and High. The frame
//! limit (Off, 30, 60, 120, 144) sleeps at the end of each frame, which saves
//! power and heat and keeps frame times even on slow machines.
//!
//! On the first start (no quality in the save yet) the preset is chosen from
//! the graphics adapter: Low for software rendering, OpenGL and virtual GPUs
//! (a Chromebook's Linux, a virtual machine), Medium for integrated graphics,
//! High otherwise. The player can change it in Settings as usual.
use crate::{game::Settings, world::ArenaCamera};
use bevy::{light::DirectionalLightShadowMap, prelude::*, render::view::Msaa};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}
impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];
    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "LOW",
            Quality::Medium => "MEDIUM",
            Quality::High => "HIGH",
        }
    }
    /// Short name used in the save file.
    pub fn key(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == key)
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&q| q == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
    fn msaa(self) -> Msaa {
        match self {
            Quality::Low => Msaa::Off,
            Quality::Medium => Msaa::Sample2,
            Quality::High => Msaa::Sample4,
        }
    }
    fn shadow_size(self) -> usize {
        match self {
            Quality::High => 4096,
            _ => 2048,
        }
    }
    /// Whether shadows are drawn, given the Shadows setting.
    pub fn shadows(self, setting: bool) -> bool {
        setting && self != Quality::Low
    }
}

/// Set when the save has no quality yet: pick one from the adapter.
#[derive(Resource)]
pub struct AutoQuality(pub bool);

/// The preset that suits an adapter.
pub fn quality_for(backend: wgpu_types::Backend, device: wgpu_types::DeviceType) -> Quality {
    use wgpu_types::{Backend, DeviceType};
    match (backend, device) {
        (_, DeviceType::Cpu | DeviceType::VirtualGpu) | (Backend::Gl, _) => Quality::Low,
        (_, DeviceType::IntegratedGpu) => Quality::Medium,
        _ => Quality::High,
    }
}

/// Picks the first-start preset once the renderer is up.
pub fn pick_for_adapter(
    mut auto: ResMut<AutoQuality>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    mut settings: ResMut<Settings>,
) {
    let Some(adapter) = adapter.filter(|_| auto.0) else {
        return;
    };
    auto.0 = false;
    let info = (**adapter).clone();
    let name = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
    let quality = quality_for(info.backend, info.device_type);
    info!("Graphics: {name}; first start, quality {}", quality.name());
    if settings.quality != quality {
        settings.quality = quality;
    }
}

/// Frame-rate limits offered in Settings (0 = no limit).
pub const FPS_CAPS: [u32; 5] = [0, 30, 60, 120, 144];
pub fn next_fps_cap(cap: u32) -> u32 {
    let i = FPS_CAPS.iter().position(|&c| c == cap).unwrap_or(0);
    FPS_CAPS[(i + 1) % FPS_CAPS.len()]
}
pub fn fps_cap_name(cap: u32) -> String {
    if cap == 0 {
        "OFF".into()
    } else {
        cap.to_string()
    }
}

/// Applies the preset whenever the settings change.
pub fn apply(
    mut commands: Commands,
    settings: Res<Settings>,
    mut lights: Query<&mut DirectionalLight>,
    cameras: Query<Entity, With<ArenaCamera>>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
) {
    if !settings.is_changed() {
        return;
    }
    let quality = settings.quality;
    let shadows = quality.shadows(settings.shadows);
    for mut light in &mut lights {
        if light.shadow_maps_enabled != shadows {
            light.shadow_maps_enabled = shadows;
        }
    }
    if shadow_map.size != quality.shadow_size() {
        shadow_map.size = quality.shadow_size();
    }
    for camera in &cameras {
        commands.entity(camera).insert(quality.msaa());
    }
}

/// Sleeps at the end of a frame to hold the frame-rate limit.
pub fn frame_cap(settings: Res<Settings>, mut last: Local<Option<Instant>>) {
    let now = Instant::now();
    if settings.fps_cap > 0
        && let Some(previous) = *last
    {
        let frame = Duration::from_secs_f64(1. / settings.fps_cap as f64);
        let spent = now.duration_since(previous);
        if spent < frame {
            std::thread::sleep(frame - spent);
        }
    }
    *last = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_cycle_and_low_drops_shadows() {
        assert_eq!(Quality::High.next(), Quality::Low);
        use wgpu_types::{Backend, DeviceType};
        // Chromebook Linux without acceleration, or with virgl / Venus.
        assert_eq!(quality_for(Backend::Vulkan, DeviceType::Cpu), Quality::Low);
        assert_eq!(quality_for(Backend::Gl, DeviceType::Other), Quality::Low);
        assert_eq!(
            quality_for(Backend::Vulkan, DeviceType::VirtualGpu),
            Quality::Low
        );
        assert_eq!(
            quality_for(Backend::Vulkan, DeviceType::IntegratedGpu),
            Quality::Medium
        );
        assert_eq!(
            quality_for(Backend::Dx12, DeviceType::DiscreteGpu),
            Quality::High
        );
        assert!(!Quality::Low.shadows(true));
        assert!(Quality::Medium.shadows(true) && !Quality::High.shadows(false));
        assert_eq!(Quality::from_key("medium"), Some(Quality::Medium));
        assert_eq!(next_fps_cap(0), 30);
        assert_eq!(next_fps_cap(144), 0);
        assert_eq!(fps_cap_name(60), "60");
    }
}
