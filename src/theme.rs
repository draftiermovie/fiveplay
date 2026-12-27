//! The look of the interface (FivePlay UI v0.13): colour tokens, the two
//! typefaces and the flat button styles with their hover and focus states.
//!
//! Text: JetBrains Mono (medium, bold, extra bold) everywhere, including the
//! HUD, and Montserrat ExtraBold for headings. Both are variable fonts under
//! the SIL Open Font License (`assets/fonts/`). JetBrains Mono replaces
//! Bevy's default font, so every text in the game uses it unless it asks for
//! the heading face.
use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};

const fn hex(rgb: u32) -> Color {
    Color::srgb(
        ((rgb >> 16) & 0xff) as f32 / 255.,
        ((rgb >> 8) & 0xff) as f32 / 255.,
        (rgb & 0xff) as f32 / 255.,
    )
}

pub const BG: Color = hex(0x0A0B10);
pub const SURFACE: Color = hex(0x12141C);
pub const BORDER: Color = hex(0x2A2E3B);
pub const TEXT: Color = hex(0xE9EAF2);
pub const TEXT_MUTED: Color = hex(0xA3A7B5);
/// Primary buttons and selected states (from the logo).
pub const BRAND: Color = hex(0xA603FB);
/// Purple text on dark (the brand colour is too dark for small text).
pub const BRAND_TEXT: Color = hex(0xD9A8FF);
/// Multiplayer and the Blue team.
pub const ONLINE: Color = hex(0x0DA6FF);
pub const ONLINE_TEXT: Color = hex(0x6FC8FF);
pub const ONLINE_INK: Color = hex(0x04121C);
pub const DANGER: Color = hex(0xFF5A4D);
pub const DANGER_TEXT: Color = hex(0xFF7A6E);
pub const HEALTH: Color = hex(0x3DDC6A);
pub const GOLD: Color = hex(0xFFCC40);
pub const FPS_GOOD: Color = hex(0x5CE07A);
pub const HUD_DIM: Color = hex(0x8B90A0);
/// Selected rows and hovered secondary buttons.
pub const SELECTED: Color = hex(0x1A1426);
pub const DISABLED_TEXT: Color = hex(0x5B6070);
pub const TRACK: Color = hex(0x1E212B);

/// HUD backgrounds (82%).
pub fn hud_plate() -> Color {
    hex(0x08090D).with_alpha(0.82)
}

const MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono.ttf");

/// Makes JetBrains Mono the default font (the heading face is loaded with
/// the other interface assets, see `ui::setup`).
pub fn setup(mut fonts: ResMut<Assets<Font>>) {
    let _ = fonts.insert(AssetId::default(), Font::from_bytes(MONO.to_vec()));
}

/// Text sizes offered in Settings, in percent.
pub const TEXT_SIZES: [u32; 3] = [100, 120, 140];
/// Text up to this size grows with the text size setting; headings and the
/// big numbers are easy to read already.
const SMALL: f32 = 16.;
/// `size` (interface px), grown by the text size setting
/// (`graphics::fit_ui` sets how much one rem is).
pub fn text_size(size: f32) -> FontSize {
    if size <= SMALL {
        FontSize::Rem(size / bevy::text::DEFAULT_REM_SIZE_PX)
    } else {
        FontSize::Px(size)
    }
}
/// JetBrains Mono at `size` and `weight` (500 medium, 700 bold, 800 extra
/// bold).
pub fn mono(size: f32, weight: u16) -> TextFont {
    TextFont {
        font_size: text_size(size),
        weight: FontWeight(weight),
        ..default()
    }
}
/// Montserrat ExtraBold for headings.
pub fn display(font: &Handle<Font>, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(font.clone()),
        font_size: size.into(),
        weight: FontWeight::EXTRA_BOLD,
        ..default()
    }
}

/// A flat button's colours at rest and when hovered or focused (the
/// controller's focus looks the same as the mouse's hover).
#[derive(Component, Clone, Copy)]
pub struct Look {
    pub fill: Color,
    pub hover_fill: Color,
    pub edge: Color,
    pub hover_edge: Color,
    /// Border width at rest (px); hover and focus draw 2 px.
    pub width: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Primary,
    Multiplayer,
    Secondary,
    Danger,
    /// A selected item in a list (weapon, server, toggle).
    Selected,
}
impl Kind {
    pub fn look(self) -> Look {
        match self {
            Kind::Primary => Look {
                fill: BRAND,
                hover_fill: hex(0xB52BFF),
                edge: BRAND,
                hover_edge: BRAND_TEXT,
                width: 1.,
            },
            Kind::Multiplayer => Look {
                fill: ONLINE,
                hover_fill: hex(0x3BB8FF),
                edge: ONLINE,
                hover_edge: ONLINE_TEXT,
                width: 1.,
            },
            Kind::Secondary => Look {
                fill: SURFACE,
                hover_fill: SELECTED,
                edge: BORDER,
                hover_edge: BRAND,
                width: 1.,
            },
            Kind::Danger => Look {
                fill: Color::NONE,
                hover_fill: DANGER.with_alpha(0.14),
                edge: DANGER,
                hover_edge: DANGER_TEXT,
                width: 1.,
            },
            Kind::Selected => Look {
                fill: SELECTED,
                hover_fill: hex(0x24183A),
                edge: BRAND,
                hover_edge: BRAND_TEXT,
                width: 2.,
            },
        }
    }
    pub fn ink(self) -> Color {
        match self {
            Kind::Primary => Color::WHITE,
            Kind::Multiplayer => ONLINE_INK,
            Kind::Danger => DANGER_TEXT,
            Kind::Secondary | Kind::Selected => TEXT,
        }
    }
}

/// Eases each button towards its hover or rest colours.
pub fn hover(
    time: Res<Time>,
    focus: Res<crate::gamepad::PadFocus>,
    mut buttons: Query<
        (
            Entity,
            &Hovered,
            &Look,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Node,
        ),
        With<Button>,
    >,
) {
    let blend = 1.0 - (-18.0 * time.delta_secs()).exp();
    for (entity, hovered, look, mut fill, mut edge, mut node) in &mut buttons {
        let lit = hovered.get() || focus.0 == Some(entity);
        let (want_fill, want_edge) = if lit {
            (look.hover_fill, look.hover_edge)
        } else {
            (look.fill, look.edge)
        };
        fill.0 = fill.0.mix(&want_fill, blend);
        let e = edge.top.mix(&want_edge, blend);
        *edge = BorderColor::all(e);
        // Hover and focus draw a 2 px outline (Kit1: Button/Secondary).
        let width = px(if lit { 2. } else { look.width });
        if node.border.top != width {
            node.border = UiRect::all(width);
        }
    }
}
