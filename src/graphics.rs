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
//! Render scale (50-100%) draws the 3D view at a fraction of the window's
//! resolution and stretches it to fill the window; menus, text and the HUD
//! stay sharp. Drawing 70% of the pixels in each direction is about half the
//! work, the biggest saving on slow graphics.
//!
//! On the first start (no quality in the save yet) the settings are chosen
//! from the graphics adapter:
//! - software rendering (no graphics acceleration): Low, 50% scale, 60 FPS;
//! - OpenGL or a virtual GPU (a Chromebook's Linux, a virtual machine): Low,
//!   70% scale, 60 FPS;
//! - integrated graphics: Medium, full scale, 60 FPS (even frames, longer
//!   battery);
//! - otherwise High, full scale, no limit.
//!
//! The player can change all of them in Settings as usual.
use crate::{game::Settings, world::ArenaCamera};
use bevy::platform::time::Instant;
use bevy::{
    camera::{ImageRenderTarget, RenderTarget},
    light::DirectionalLightShadowMap,
    prelude::*,
    render::{
        render_resource::{TextureFormat, WgpuFeatures},
        renderer::{RenderAdapter, RenderDevice},
        view::Msaa,
    },
    window::PrimaryWindow,
};
use std::time::Duration;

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
    /// Edge smoothing. `twice`: whether the graphics chip can do 2x; many
    /// can only do 4x, and asking those for 2x would stop the game.
    fn msaa(self, twice: bool) -> Msaa {
        match self {
            Quality::Low => Msaa::Off,
            Quality::Medium if twice => Msaa::Sample2,
            Quality::Medium => Msaa::Sample4,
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

/// Bevy asks the graphics driver for everything it says it can do. Some
/// drivers offer experimental features and then refuse them, which stops the
/// game at start-up (Mesa 26's software renderer on ARM does), so leave out
/// the ones neither Bevy nor the game uses.
pub fn renderer() -> bevy::render::RenderPlugin {
    use bevy::render::{
        RenderPlugin,
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    };
    RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
            disabled_features: Some(
                WgpuFeatures::all_experimental_mask()
                    | WgpuFeatures::SHADER_F16
                    | WgpuFeatures::SHADER_I16,
            ),
            ..default()
        })),
        ..default()
    }
}

/// First-start settings for an adapter: preset, render scale (%) and frame
/// limit (0 = none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Suggested {
    pub quality: Quality,
    pub render_scale: u32,
    pub fps_cap: u32,
}
/// The settings that suit an adapter.
pub fn suggested_for(backend: wgpu_types::Backend, device: wgpu_types::DeviceType) -> Suggested {
    use wgpu_types::{Backend, DeviceType};
    let (quality, render_scale, fps_cap) = match (backend, device) {
        (_, DeviceType::Cpu) => (Quality::Low, 50, 60),
        (_, DeviceType::VirtualGpu) | (Backend::Gl, _) => (Quality::Low, 70, 60),
        (_, DeviceType::IntegratedGpu) => (Quality::Medium, 100, 60),
        _ => (Quality::High, 100, 0),
    };
    Suggested {
        quality,
        render_scale,
        fps_cap,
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
    let pick = suggested_for(info.backend, info.device_type);
    info!(
        "Graphics: {name}; first start: quality {}, render scale {}%, FPS limit {}",
        pick.quality.name(),
        pick.render_scale,
        fps_cap_name(pick.fps_cap)
    );
    settings.quality = pick.quality;
    settings.render_scale = pick.render_scale;
    settings.fps_cap = pick.fps_cap;
}

/// Render scales offered in Settings (percent of the window's resolution).
pub const RENDER_SCALES: [u32; 6] = [50, 60, 70, 80, 90, 100];
/// The 3D image's size for a window of `window` physical pixels.
pub fn scaled_size(window: UVec2, percent: u32) -> UVec2 {
    (window.as_vec2() * percent.min(100) as f32 / 100.)
        .round()
        .as_uvec2()
        .max(UVec2::ONE)
}

/// The window's own camera: draws the menus and HUD (and, below full render
/// scale, the stretched 3D image) on top of the 3D camera.
#[derive(Component)]
pub struct ScreenCamera;
/// The full-window picture of the scaled 3D view.
#[derive(Component)]
pub struct ScaledView;
/// The scaled 3D view's image, and how interface positions relate to the 3D
/// camera's screen positions (render scale and interface scale): multiply a
/// 3D-camera screen position by `to_screen` to place a UI node there.
#[derive(Resource)]
pub struct Upscale {
    image: Option<(Handle<Image>, UVec2)>,
    pub to_screen: f32,
}
impl Default for Upscale {
    fn default() -> Self {
        Self {
            image: None,
            to_screen: 1.,
        }
    }
}

pub fn setup_screen(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        IsDefaultUiCamera,
        ScreenCamera,
    ));
    commands.spawn((
        ScaledView,
        ImageNode::default(),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        bevy::picking::Pickable::IGNORE,
        GlobalZIndex(i32::MIN / 2),
        Visibility::Hidden,
    ));
}

/// Window height (logical pixels) the menus are laid out for; shorter
/// windows (a laptop screen, a browser tab) scale the interface down.
const UI_HEIGHT: f32 = 900.;
/// Fits the interface to the window's height,
/// and its text to the text size setting.
pub fn fit_ui(
    window: Single<&Window, With<PrimaryWindow>>,
    settings: Res<Settings>,
    mut scale: ResMut<UiScale>,
    mut rem: ResMut<bevy::text::RemSize>,
) {
    let want = bevy::text::DEFAULT_REM_SIZE_PX * settings.text_size as f32 / 100.;
    if rem.0 != want {
        rem.0 = want;
    }
    let fit = (window.height() / UI_HEIGHT).clamp(0.55, 1.);
    if (scale.0 - fit).abs() > 0.01 {
        scale.0 = fit;
    }
}

/// Points the 3D camera at the window (full scale) or at an image of the
/// scaled size, and keeps that image matched to the window's size.
pub fn upscale(
    settings: Res<Settings>,
    window: Single<&Window, With<PrimaryWindow>>,
    ui_scale: Res<UiScale>,
    mut state: ResMut<Upscale>,
    mut images: ResMut<Assets<Image>>,
    mut camera: Single<&mut RenderTarget, With<ArenaCamera>>,
    mut view: Single<(&mut ImageNode, &mut Visibility), With<ScaledView>>,
) {
    let physical = window.physical_size();
    let full = settings.render_scale >= 100 || physical.x == 0 || physical.y == 0;
    if full {
        if state.image.take().is_some() || !matches!(**camera, RenderTarget::Window(_)) {
            **camera = RenderTarget::default();
            *view.1 = Visibility::Hidden;
            view.0.image = Handle::default();
        }
        state.to_screen = 1. / ui_scale.0;
        return;
    }
    let size = scaled_size(physical, settings.render_scale);
    if state.image.as_ref().map(|i| i.1) != Some(size) {
        // No separate view format: WebGL 2 (the browser version) has none.
        let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(image);
        **camera = RenderTarget::Image(ImageRenderTarget::from(handle.clone()));
        view.0.image = handle.clone();
        *view.1 = Visibility::Inherited;
        // The old image is dropped with its last handle.
        state.image = Some((handle, size));
    }
    state.to_screen = window.width() / size.x as f32 / ui_scale.0;
}

/// Frame-rate limits offered in Settings (0 = no limit).
pub const FPS_CAPS: [u32; 5] = [0, 30, 60, 120, 144];
pub fn fps_cap_name(cap: u32) -> String {
    if cap == 0 {
        "OFF".into()
    } else {
        cap.to_string()
    }
}

/// Applies the preset whenever the settings change.
/// Can this graphics chip do 2x edge smoothing? Only 4x is guaranteed.
fn smooths_twice(adapter: &RenderAdapter, device: &RenderDevice) -> bool {
    device
        .features()
        .contains(WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
        && [
            TextureFormat::Rgba8UnormSrgb,
            TextureFormat::Bgra8UnormSrgb,
            TextureFormat::Rgba16Float,
            TextureFormat::Depth32Float,
        ]
        .into_iter()
        .all(|format| {
            adapter
                .get_texture_format_features(format)
                .flags
                .sample_count_supported(2)
        })
}
pub fn apply(
    mut commands: Commands,
    chip: (Option<Res<RenderAdapter>>, Option<Res<RenderDevice>>),
    settings: Res<Settings>,
    mut lights: Query<&mut DirectionalLight>,
    cameras: Query<Entity, Or<(With<ArenaCamera>, With<ScreenCamera>)>>,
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
    let twice = match chip {
        (Some(adapter), Some(device)) => smooths_twice(&adapter, &device),
        _ => false,
    };
    for camera in &cameras {
        commands.entity(camera).insert(quality.msaa(twice));
    }
}

/// Sleeps at the end of a frame to hold the frame-rate limit.
/// (The browser version leaves pacing to the browser, which cannot sleep.)
pub fn frame_cap(settings: Res<Settings>, mut last: Local<Option<Instant>>) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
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
    fn medium_only_asks_for_what_the_chip_can_do() {
        assert_eq!(Quality::Medium.msaa(true), Msaa::Sample2);
        assert_eq!(Quality::Medium.msaa(false), Msaa::Sample4);
        assert_eq!(Quality::Low.msaa(false), Msaa::Off);
    }
    #[test]
    fn presets_cycle_and_low_drops_shadows() {
        assert_eq!(
            crate::ui::step(&Quality::ALL, Quality::High, true),
            Quality::Low
        );
        use wgpu_types::{Backend, DeviceType};
        let pick = |b, d| {
            let s = suggested_for(b, d);
            (s.quality, s.render_scale, s.fps_cap)
        };
        assert_eq!(
            pick(Backend::Vulkan, DeviceType::Cpu),
            (Quality::Low, 50, 60)
        );
        assert_eq!(pick(Backend::Gl, DeviceType::Other), (Quality::Low, 70, 60));
        assert_eq!(
            pick(Backend::Vulkan, DeviceType::VirtualGpu),
            (Quality::Low, 70, 60)
        );
        assert_eq!(
            pick(Backend::Vulkan, DeviceType::IntegratedGpu),
            (Quality::Medium, 100, 60)
        );
        assert_eq!(
            pick(Backend::Dx12, DeviceType::DiscreteGpu),
            (Quality::High, 100, 0)
        );
        assert_eq!(crate::ui::step(&RENDER_SCALES, 100, true), 50);
        assert_eq!(crate::ui::step(&RENDER_SCALES, 70, false), 60);
        assert_eq!(
            scaled_size(UVec2::new(1920, 1080), 50),
            UVec2::new(960, 540)
        );
        assert_eq!(scaled_size(UVec2::new(1366, 768), 70), UVec2::new(956, 538));
        assert!(!Quality::Low.shadows(true));
        assert!(Quality::Medium.shadows(true) && !Quality::High.shadows(false));
        assert_eq!(Quality::from_key("medium"), Some(Quality::Medium));
        assert_eq!(crate::ui::step(&FPS_CAPS, 0, true), 30);
        assert_eq!(crate::ui::step(&FPS_CAPS, 144, true), 0);
        assert_eq!(fps_cap_name(60), "60");
    }
}
