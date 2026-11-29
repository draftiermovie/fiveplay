use super::MapPiece;
use crate::{callouts, game::Map};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::HashMap;

const HEIGHT: usize = 13;
const HEIGHT_METRES: f32 = 0.60;
const BACKING_DEPTH: f32 = 0.06;
const GLYPH_WIDTH: usize = 5;
const LETTER_PITCH: usize = GLYPH_WIDTH + 1;

/// Builds the signs as non-colliding map scenery. The front of a sign faces +Z at yaw zero.
pub(super) fn spawn(
    commands: &mut Commands,
    map: Map,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    backing_material: &Handle<StandardMaterial>,
) {
    let mut panels = HashMap::new();
    for (name, sign) in callouts::signs(map) {
        let (face, backing, material) = panels.entry(name).or_insert_with(|| {
            let image = panel_image(name);
            let width = image.width() as f32 / HEIGHT as f32 * HEIGHT_METRES;
            (
                meshes.add(Rectangle::new(width, HEIGHT_METRES)),
                meshes.add(Cuboid::new(
                    width + 0.04,
                    HEIGHT_METRES + 0.04,
                    BACKING_DEPTH,
                )),
                materials.add(StandardMaterial {
                    base_color_texture: Some(images.add(image)),
                    unlit: true,
                    ..default()
                }),
            )
        });

        commands
            .spawn((
                MapPiece,
                Mesh3d(backing.clone()),
                MeshMaterial3d(backing_material.clone()),
                Transform::from_translation(sign.position)
                    .with_rotation(Quat::from_rotation_y(sign.yaw)),
                NotShadowCaster,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(face.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(0., 0., BACKING_DEPTH * 0.5 + 0.001),
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
            });
    }
}

fn panel_image(label: &str) -> Image {
    const PANEL: [u8; 4] = [18, 31, 43, 255];
    const BORDER: [u8; 4] = [73, 106, 126, 255];
    const ACCENT: [u8; 4] = [89, 218, 245, 255];
    const LETTER: [u8; 4] = [240, 248, 255, 255];
    let width = label.chars().count() * LETTER_PITCH + 6;
    let mut pixels = vec![PANEL; width * HEIGHT];
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        if y == 0 || y == HEIGHT - 1 {
            row.fill(BORDER);
        } else {
            row[0] = BORDER;
            row[width - 1] = BORDER;
            if (2..HEIGHT - 2).contains(&y) {
                row[2] = ACCENT;
            }
        }
    }
    for (letter, ch) in label.chars().enumerate() {
        let left = 5 + letter * LETTER_PITCH;
        for (row, bits) in glyph(ch.to_ascii_uppercase()).into_iter().enumerate() {
            for column in 0..GLYPH_WIDTH {
                if bits & (1 << (GLYPH_WIDTH - 1 - column)) != 0 {
                    pixels[(3 + row) * width + left + column] = LETTER;
                }
            }
        }
    }

    let mut image = Image::new(
        Extent3d {
            width: width as u32,
            height: HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Seven rows of a compact 5-pixel lettering face for the physical signs.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 14, 0, 0, 0],
        _ => [14, 17, 1, 2, 4, 0, 4],
    }
}
