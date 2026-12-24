//! Skins for the Sentinel: armour paint and helmets. Kills unlock paints and
//! wins unlock helmets; both are picked on the Loadout screen, where a live
//! 3D view shows them. Online everyone sees what you wear: a `Suit` travels
//! as one byte (`fiveplay_net::suit`).
use crate::{
    combat::Bot,
    game::*,
    models::Models,
    save::Career,
    weapons::{Arsenal, GunSkin, Knife},
};
use bevy::{
    camera::{ImageRenderTarget, RenderTarget, visibility::RenderLayers},
    gltf::GltfMaterialName,
    prelude::*,
    render::render_resource::TextureFormat,
};

pub struct Paint {
    pub name: &'static str,
    /// Name in the save file.
    pub key: &'static str,
    /// Career kills that unlock it.
    pub kills: u32,
    /// Plates, trim and visor; `None` leaves the model's own.
    colours: Option<[(f32, f32, f32); 3]>,
    metal: f32,
    /// Glow of the plates, as a share of their colour.
    glow: f32,
}
type Rgb = (f32, f32, f32);
const fn paint(
    name: &'static str,
    key: &'static str,
    kills: u32,
    colours: [Rgb; 3],
    metal: f32,
    glow: f32,
) -> Paint {
    Paint {
        name,
        key,
        kills,
        colours: Some(colours),
        metal,
        glow,
    }
}
/// None is close to a team's colour: the stripes say who is on which side.
pub const PAINTS: [Paint; 8] = [
    Paint {
        name: "STANDARD",
        key: "standard",
        kills: 0,
        colours: None,
        metal: 0.,
        glow: 0.,
    },
    paint(
        "DESERT",
        "desert",
        50,
        [(0.78, 0.6, 0.36), (0.38, 0.28, 0.17), (1., 0.7, 0.2)],
        0.,
        0.,
    ),
    paint(
        "FOREST",
        "forest",
        100,
        [(0.24, 0.36, 0.17), (0.13, 0.17, 0.09), (0.7, 1., 0.3)],
        0.,
        0.,
    ),
    paint(
        "ARCTIC",
        "arctic",
        200,
        [(0.95, 0.98, 1.), (0.55, 0.68, 0.78), (0.6, 0.95, 1.)],
        0.,
        0.05,
    ),
    paint(
        "MIDNIGHT",
        "midnight",
        400,
        [(0.075, 0.08, 0.13), (0.03, 0.03, 0.05), (0.75, 0.3, 1.)],
        0.3,
        0.,
    ),
    paint(
        "NEON",
        "neon",
        600,
        [(0.62, 0.16, 0.95), (0.16, 0.05, 0.26), (0.3, 1., 0.75)],
        0.,
        0.35,
    ),
    paint(
        "CARBON",
        "carbon",
        900,
        [(0.2, 0.21, 0.23), (0.07, 0.07, 0.08), (1., 1., 1.)],
        0.85,
        0.,
    ),
    paint(
        "GOLD",
        "gold",
        1250,
        [(1., 0.7, 0.2), (0.3, 0.2, 0.08), (1., 0.85, 0.5)],
        0.85,
        0.06,
    ),
];
impl Paint {
    /// The colour of its button on the Loadout screen.
    pub fn swatch(&self) -> Color {
        let (r, g, b) = self.colours.map_or((0.8, 0.82, 0.86), |c| c[0]);
        Color::srgb(r, g, b)
    }
}

pub struct Helmet {
    pub name: &'static str,
    pub key: &'static str,
    /// Career wins that unlock it.
    pub wins: u32,
}
const fn helmet(name: &'static str, key: &'static str, wins: u32) -> Helmet {
    Helmet { name, key, wins }
}
/// In the order of the model's `helmet-N` parts.
pub const HELMETS: [Helmet; 4] = [
    helmet("TROOPER", "trooper", 0),
    helmet("RECON", "recon", 3),
    helmet("HEAVY", "heavy", 10),
    helmet("COMMANDER", "commander", 25),
];

/// What a soldier wears (indexes into `PAINTS` and `HELMETS`).
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Suit {
    pub paint: usize,
    pub helmet: usize,
}
impl Suit {
    pub fn to_byte(self) -> u8 {
        fiveplay_net::suit::pack(self.paint as u8, self.helmet as u8)
    }
    /// Anything a newer game might send that this one lacks is standard.
    pub fn from_byte(byte: u8) -> Self {
        let (paint, helmet) = fiveplay_net::suit::unpack(byte);
        let known = |i: u8, n: usize| if (i as usize) < n { i as usize } else { 0 };
        Self {
            paint: known(paint, PAINTS.len()),
            helmet: known(helmet, HELMETS.len()),
        }
    }
    /// An offline bot's outfit: they vary, but keep to the plainer paints.
    pub fn of_bot(index: usize) -> Self {
        Self {
            paint: [0, 2, 1, 3, 0, 6][index % 6],
            helmet: [0, 1, 2, 0, 3, 1][index % 6],
        }
    }
    pub fn unlocked(self, career: &Career) -> bool {
        paint_unlocked(self.paint, career) && helmet_unlocked(self.helmet, career)
    }
}
pub fn paint_unlocked(i: usize, career: &Career) -> bool {
    PAINTS.get(i).is_some_and(|p| career.kills >= p.kills)
}
pub fn helmet_unlocked(i: usize, career: &Career) -> bool {
    HELMETS.get(i).is_some_and(|h| career.wins >= h.wins)
}
pub fn paint_from_key(key: &str) -> Option<usize> {
    PAINTS.iter().position(|p| p.key == key)
}
pub fn helmet_from_key(key: &str) -> Option<usize> {
    HELMETS.iter().position(|h| h.key == key)
}

/// The materials a paint replaces, by their names in the models.
const PARTS: [&str; 3] = ["armour", "armour-dark", "visor"];
/// Per paint: plates, trim and visor.
#[derive(Default)]
pub struct Coats(Vec<[Handle<StandardMaterial>; 3]>);
impl Coats {
    fn ready(&mut self, models: &Models, materials: &mut Assets<StandardMaterial>) -> bool {
        if !self.0.is_empty() {
            return true;
        }
        if !models.ready() {
            return false;
        }
        let plain = PARTS.map(|name| models.material(name));
        for p in &PAINTS {
            let mut coat = plain.clone();
            if let Some(colours) = p.colours {
                for (i, (r, g, b)) in colours.into_iter().enumerate() {
                    let base = materials.get(&plain[i]).cloned().unwrap_or_default();
                    let colour = Color::srgb(r, g, b);
                    coat[i] = materials.add(if i == 2 {
                        StandardMaterial {
                            base_color: colour,
                            emissive: colour.to_linear() * 3.,
                            ..base
                        }
                    } else {
                        StandardMaterial {
                            base_color: colour,
                            metallic: p.metal,
                            perceptual_roughness: if p.metal > 0.5 { 0.35 } else { 0.6 },
                            emissive: colour.to_linear() * p.glow,
                            ..base
                        }
                    });
                }
            }
            self.0.push(coat);
        }
        true
    }
}

/// A soldier's part that takes its owner's paint: (owner, `PARTS` index).
#[derive(Component)]
pub struct Plate(Entity, usize);
/// A helmet, shown when its owner wears it: (owner, `HELMETS` index).
#[derive(Component)]
pub struct Headgear(Entity, usize);

/// Marks a freshly loaded soldier's plates and helmets.
pub fn mark(
    commands: &mut Commands,
    part: Entity,
    owner: Entity,
    name: Option<&Name>,
    material: Option<&GltfMaterialName>,
) {
    if let Some(i) = material.and_then(|m| PARTS.iter().position(|p| *p == m.0)) {
        commands.entity(part).insert(Plate(owner, i));
    }
    if let Some(i) = name
        .and_then(|n| n.strip_prefix("helmet-"))
        .and_then(|n| n.parse().ok())
        // The mesh inside is called `helmet-N.material`, which fails to parse.
        .filter(|i: &usize| *i < HELMETS.len())
    {
        commands.entity(part).insert((
            Headgear(owner, i),
            if i == 0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
    }
}

/// Dresses every soldier, and the player's own sleeves.
pub fn wear(
    models: Res<Models>,
    arsenal: Res<Arsenal>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut coats: Local<Coats>,
    suits: Query<&Suit>,
    mut plates: Query<(&Plate, &mut MeshMaterial3d<StandardMaterial>)>,
    mut headgear: Query<(&Headgear, &mut Visibility)>,
    hands: Query<Entity, Or<(With<GunSkin>, With<Knife>)>>,
    children: Query<&Children>,
    mut sleeves: Query<&mut MeshMaterial3d<StandardMaterial>, Without<Plate>>,
    mut worn: Local<(usize, usize)>,
) {
    if !coats.ready(&models, &mut materials) {
        return;
    }
    for (&Plate(owner, part), mut material) in &mut plates {
        let suit = suits.get(owner).copied().unwrap_or_default();
        let want = &coats.0[suit.paint][part];
        if material.0 != *want {
            material.0 = want.clone();
        }
    }
    for (&Headgear(owner, i), mut visibility) in &mut headgear {
        let suit = suits.get(owner).copied().unwrap_or_default();
        let want = if suit.helmet == i {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    // The first-person hands share the soldier's materials; repaint them when
    // the paint changes or they have just been made.
    let now = (arsenal.suit.paint, hands.iter().count());
    if *worn == now {
        return;
    }
    let mut found = false;
    for hand in &hands {
        for part in children.iter_descendants(hand) {
            let Ok(mut material) = sleeves.get_mut(part) else {
                continue;
            };
            found = true;
            for i in 0..2 {
                if coats.0.iter().any(|c| c[i] == material.0) {
                    material.0 = coats.0[now.0][i].clone();
                    break;
                }
            }
        }
    }
    if found {
        *worn = now;
    }
}

/// Offline bots pick their outfits; online `net` sets what players wear.
pub fn dress_bots(
    mut commands: Commands,
    net: Res<crate::net::Net>,
    session: Res<Session>,
    mut bots: Query<(Entity, &Bot, Option<&mut Suit>)>,
) {
    let told = net.active() || session.screen == Screen::Replay;
    for (entity, bot, suit) in &mut bots {
        let want = if told {
            Suit::from_byte(bot.suit)
        } else {
            Suit::of_bot(bot.index)
        };
        match suit {
            Some(mut suit) => {
                suit.set_if_neq(want);
            }
            None => {
                commands.entity(entity).insert(want);
            }
        }
    }
}

/// Says so when a kill or win unlocks a paint or helmet.
pub fn announce(
    mut commands: Commands,
    career: Res<Career>,
    settings: Res<Settings>,
    mut session: ResMut<Session>,
    mut last: Local<Option<(u32, u32)>>,
) {
    let now = (career.kills, career.wins);
    let (kills, wins) = last.replace(now).unwrap_or(now);
    let paint = PAINTS
        .iter()
        .find(|p| p.kills > kills && p.kills <= now.0)
        .map(|p| format!("ARMOUR UNLOCKED  /  {}", p.name));
    let helmet = HELMETS
        .iter()
        .find(|h| h.wins > wins && h.wins <= now.1)
        .map(|h| format!("HELMET UNLOCKED  /  {}", h.name));
    if let Some(notice) = helmet.or(paint) {
        session.notice = notice;
        session.notice_time = 3.5;
        crate::audio::play(&mut commands, &settings, 0.9, |b| b.streak.clone());
    }
}

// The live view on the Loadout and Profile screens.

/// The view's own render layer, so the arena never shows in it.
const LAYER: usize = 2;
const VIEW: UVec2 = UVec2::new(640, 732);
/// Far below any arena.
const STAND: Vec3 = Vec3::new(0., -300., 0.);
#[derive(Component)]
pub struct Mannequin;
#[derive(Component)]
pub struct MannequinCamera;

/// Makes the view's picture, its camera and lights; `stand` adds the soldier.
pub fn setup_view(commands: &mut Commands, images: &mut Assets<Image>) -> Handle<Image> {
    let picture = images.add(Image::new_target_texture(
        VIEW.x,
        VIEW.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let layer = RenderLayers::layer(LAYER);
    commands.spawn((
        MannequinCamera,
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            clear_color: ClearColorConfig::Custom(crate::theme::SURFACE),
            ..default()
        },
        RenderTarget::Image(ImageRenderTarget::from(picture.clone())),
        Projection::Perspective(PerspectiveProjection {
            fov: 0.5,
            ..default()
        }),
        Transform::from_translation(STAND + Vec3::new(0., 1.12, 4.25))
            .looking_at(STAND + Vec3::Y * 0.97, Vec3::Y),
        layer.clone(),
    ));
    for (from, lux, colour) in [
        (Vec3::new(-2.5, 3., 4.), 7500., Color::srgb(1., 0.96, 0.9)),
        (Vec3::new(3., 1.5, -3.), 9000., Color::srgb(0.6, 0.75, 1.)),
    ] {
        commands.spawn((
            DirectionalLight {
                illuminance: lux,
                color: colour,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            layer.clone(),
        ));
    }
    picture
}

/// Keeps the view in step: a soldier in the chosen suit, slowly turning, and
/// drawn only while a screen shows it.
pub fn view(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    arsenal: Res<Arsenal>,
    models: Res<Models>,
    kit: Res<crate::soldier::SoldierKit>,
    mut camera: Single<&mut Camera, With<MannequinCamera>>,
    mut stand: Query<(Entity, &mut Transform, &mut Suit), With<Mannequin>>,
    children: Query<&Children>,
    bare: Query<(), (With<Mesh3d>, Without<RenderLayers>)>,
) {
    let shown = matches!(session.screen, Screen::Loadout | Screen::Profile);
    if camera.is_active != shown {
        camera.is_active = shown;
    }
    if !shown || !models.ready() {
        return;
    }
    let Ok((entity, mut tr, mut suit)) = stand.single_mut() else {
        commands
            .spawn((
                Mannequin,
                arsenal.suit,
                Transform::from_translation(STAND),
                Visibility::Inherited,
            ))
            .with_children(|c| crate::soldier::spawn(c, &kit));
        return;
    };
    suit.set_if_neq(arsenal.suit);
    // The soldier faces -Z; turn it to the camera, a little to one side.
    let sway = (time.elapsed_secs() * 0.6).sin() * 0.45;
    tr.rotation = Quat::from_rotation_y(std::f32::consts::PI - 0.55 + sway);
    for part in children.iter_descendants(entity) {
        if bare.contains(part) {
            commands.entity(part).insert(RenderLayers::layer(LAYER));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suits_survive_the_wire_and_unlock_in_order() {
        for paint in 0..PAINTS.len() {
            for helmet in 0..HELMETS.len() {
                let suit = Suit { paint, helmet };
                assert_eq!(Suit::from_byte(suit.to_byte()), suit);
            }
        }
        // What only a newer game knows becomes standard.
        assert_eq!(Suit::from_byte(0xff), Suit::default());
        assert!(PAINTS.windows(2).all(|w| w[0].kills < w[1].kills));
        assert!(HELMETS.windows(2).all(|w| w[0].wins < w[1].wins));
        for (i, p) in PAINTS.iter().enumerate() {
            assert_eq!(paint_from_key(p.key), Some(i));
        }
        for (i, h) in HELMETS.iter().enumerate() {
            assert_eq!(helmet_from_key(h.key), Some(i));
        }
        let career = Career {
            kills: 100,
            wins: 3,
            ..default()
        };
        let suit = |paint, helmet| Suit { paint, helmet };
        assert!(suit(2, 1).unlocked(&career));
        assert!(!suit(3, 1).unlocked(&career) && !suit(2, 2).unlocked(&career));
        for i in 0..6 {
            let bot = Suit::of_bot(i);
            assert!(bot.paint < PAINTS.len() && bot.helmet < HELMETS.len());
        }
    }
}
