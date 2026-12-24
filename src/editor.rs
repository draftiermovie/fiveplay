//! The map editor: fly through the arena, put pieces down on a half-metre
//! grid, and play the result against bots, share it as a line of text or
//! suggest it on a server. What a map is made of is in `fiveplay_net::plan`.
use crate::{
    controls::Bind,
    files,
    game::*,
    lang,
    models::Models,
    theme::{self, Kind},
    ui::{self, Action, UiState},
    world::{ArenaCamera, LoadedMap, Palette},
};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    },
    prelude::*,
};
use fiveplay_net::{
    ClientMsg,
    plan::{self, KINDS, MOST_PIECES, Piece, Plan, THEMES},
};

/// Where maps are kept (see `files`).
const FOLDER: &str = "maps";
/// How far away a piece can be put down.
const REACH: f32 = 45.;

#[derive(Resource)]
pub struct Editor {
    pub draft: Plan,
    kind: usize,
    turned: bool,
    /// Lifted this many half metres above what it is put on.
    raise: i32,
    /// Everything also goes down on the opposite side, for a fair map.
    mirror: bool,
    undo: Vec<Vec<Piece>>,
    /// The pieces shown are not the draft's any more.
    dirty: bool,
    /// Changed since it was saved.
    unsaved: bool,
    /// A test match is running: leaving it leads back here.
    testing: bool,
    /// The saved maps' names, while their list is open.
    saved: Vec<String>,
    typing: bool,
    note: String,
    note_time: f32,
    /// Waiting for the clipboard (the browser answers later).
    paste: Option<bevy::clipboard::ClipboardRead>,
    pub view: (f32, f32),
    /// Where a test wants the camera, and the piece in hand.
    pub go: Option<(Vec3, usize)>,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            draft: Plan::default(),
            kind: 0,
            turned: false,
            raise: 0,
            mirror: true,
            undo: Vec::new(),
            dirty: false,
            unsaved: false,
            testing: false,
            saved: Vec::new(),
            typing: false,
            note: String::new(),
            note_time: 0.,
            paste: None,
            view: (0., -0.6),
            go: None,
        }
    }
}

/// The ghost of the piece about to go down.
#[derive(Component)]
pub struct Ghost;
/// Floor that has to stay free, marked while editing.
#[derive(Component)]
pub struct OpenSpot;
/// A piece of the plan as built by `world`.
#[derive(Component)]
pub struct PlanPiece;
/// The editor's own lines of text.
#[derive(Component)]
pub struct Line(u8);

/// The box a ray from `from` along `dir` meets first: how far, which side of
/// it (as a normal), and the piece (`None` for the floor).
fn pick(pieces: &[Piece], from: Vec3, dir: Vec3) -> Option<(f32, Vec3, Option<usize>)> {
    let mut best = (dir.y < -1e-3)
        .then(|| (-from.y / dir.y, Vec3::Y, None))
        .filter(|h| h.0 > 0.);
    for (i, piece) in pieces.iter().enumerate() {
        let (centre, half) = (Vec3::from(piece.centre()), Vec3::from(piece.size()) * 0.5);
        let (mut near, mut far, mut side) = (0f32, f32::MAX, Vec3::ZERO);
        for axis in 0..3 {
            let (o, d) = (from[axis] - centre[axis], dir[axis]);
            if d.abs() < 1e-6 {
                if o.abs() > half[axis] {
                    far = -1.;
                }
                continue;
            }
            let (a, b) = ((-half[axis] - o) / d, (half[axis] - o) / d);
            if a.min(b) > near {
                near = a.min(b);
                side = Vec3::ZERO;
                side[axis] = -d.signum();
            }
            far = far.min(a.max(b));
        }
        if near > 0. && near <= far && best.is_none_or(|b| near < b.0) {
            best = Some((near, side, Some(i)));
        }
    }
    best.filter(|h| h.0 < REACH)
}

impl Editor {
    fn say(&mut self, what: &str) {
        self.note = what.into();
        self.note_time = 4.;
    }
    fn change(&mut self) {
        self.undo.push(self.draft.pieces.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.dirty = true;
        self.unsaved = true;
    }
    /// The piece that would go down where the ray points.
    fn aimed(&self, from: Vec3, dir: Vec3) -> Option<Piece> {
        let (distance, side, on) = pick(&self.draft.pieces, from, dir)?;
        let mut piece = Piece {
            kind: self.kind as u8,
            turned: self.turned,
            ..default()
        };
        let half = Vec3::from(piece.size()) * 0.5;
        let hit = from + dir * distance;
        let at = hit + side * half;
        let room = Vec2::splat(30.) - Vec2::new(half.x, half.z);
        // Rounded towards the middle, so it never sticks out of the arena.
        let snap = |v: f32, room: f32| {
            let most = (room * 2.).floor();
            (v * 2.).round().clamp(-most, most) as i8
        };
        piece.x = snap(at.x, room.x);
        piece.z = snap(at.z, room.y);
        let under = match on {
            Some(_) if side.y > 0.5 => hit.y * 2.,
            Some(i) => self.draft.pieces[i].up as f32,
            None => 0.,
        };
        let top = ((plan::HIGHEST - half.y * 2.) * 2.).floor() as i32;
        piece.up = (under.round() as i32 + self.raise).clamp(0, top) as u8;
        Some(piece)
    }
    fn why_not(&self, piece: &Piece) -> Option<&'static str> {
        if self.draft.pieces.len() + 1 + self.mirror as usize > MOST_PIECES {
            Some("TOO MANY PIECES")
        } else if self.draft.pieces.contains(piece) {
            Some("THERE IS ONE ALREADY")
        } else if piece.in_the_way() || (self.mirror && piece.opposite().in_the_way()) {
            Some("A PIECE IS IN THE WAY OF A SPAWN")
        } else {
            None
        }
    }
    fn place(&mut self, piece: Piece) {
        if let Some(why) = self.why_not(&piece) {
            self.say(why);
            return;
        }
        self.change();
        self.draft.pieces.push(piece);
        let other = piece.opposite();
        if self.mirror && !self.draft.pieces.contains(&other) {
            self.draft.pieces.push(other);
        }
    }
    fn remove(&mut self, i: usize) {
        self.change();
        let piece = self.draft.pieces.remove(i);
        if self.mirror {
            let other = piece.opposite();
            self.draft.pieces.retain(|p| *p != other);
        }
    }

    pub fn refresh(&mut self) {
        self.saved = files::list(FOLDER);
    }
    fn load(&mut self, i: usize) -> Option<Plan> {
        let plan = self
            .saved
            .get(i)
            .and_then(|name| files::read(FOLDER, name))
            .and_then(|code| Plan::from_code(&code));
        if plan.is_none() {
            self.say("THAT MAP CANNOT BE READ");
        }
        plan
    }
    fn open(&mut self, plan: Plan, session: &mut Session) {
        session.map = Map::Custom(plan::install(&plan));
        session.mode = mode_for(session.map, session.mode);
        *self = Self {
            draft: plan,
            saved: std::mem::take(&mut self.saved),
            ..default()
        };
        session.screen = Screen::Editor;
    }
    fn save(&mut self) -> bool {
        self.typing = false;
        if self.draft.name.is_empty() {
            self.say("GIVE THE MAP A NAME");
            return false;
        }
        let done = files::write(FOLDER, &self.draft.name, &self.draft.code());
        self.unsaved &= !done;
        self.say(if done { "SAVED" } else { "COULD NOT SAVE" });
        done
    }
    fn theme(&mut self, forward: bool, session: &mut Session) {
        let all: Vec<u8> = (0..THEMES.len() as u8).collect();
        self.draft.theme = ui::step(&all, self.draft.theme, forward);
        self.unsaved = true;
        session.map = Map::Custom(plan::install(&self.draft));
        session.mode = mode_for(session.map, session.mode);
    }
    /// The editor's buttons (see `ui::interact`).
    pub fn act(
        &mut self,
        act: Act,
        session: &mut Session,
        vote: &mut crate::vote::Vote,
        net: &mut crate::net::Net,
        mut clipboard: Option<Mut<bevy::clipboard::Clipboard>>,
    ) {
        let mut copy = None;
        match act {
            Act::List => {
                self.refresh();
                self.note_time = 0.;
                if session.screen != Screen::EditorMenu {
                    session.maps_from = session.screen;
                }
                session.screen = Screen::Maps;
            }
            Act::New => {
                let name = files::free_name(FOLDER, "MY MAP");
                let plan = Plan { name, ..default() };
                self.open(plan, session);
            }
            Act::Edit(i) => {
                if let Some(plan) = self.load(i) {
                    self.open(plan, session);
                }
            }
            Act::Play(i) => {
                if let Some(plan) = self.load(i) {
                    if let Some(problem) = plan.problem() {
                        self.say(problem);
                    } else {
                        session.map = Map::Custom(plan::install(&plan));
                        session.mode = mode_for(session.map, session.mode);
                        vote.start_direct(session.map, session.mode);
                    }
                }
            }
            Act::Copy(i) => copy = self.load(i),
            Act::Delete(i) => {
                if let Some(name) = self.saved.get(i) {
                    files::delete(FOLDER, name);
                }
                self.refresh();
            }
            Act::Offer(i) => {
                if let Some(plan) = self.load(i) {
                    match plan.problem() {
                        Some(problem) => self.say(problem),
                        None => {
                            net.queue(ClientMsg::OfferPlan {
                                plan: plan.to_bytes(),
                            });
                            self.say("SUGGESTED FOR THE NEXT VOTE");
                        }
                    }
                }
            }
            Act::Paste => self.paste = clipboard.as_mut().map(|c| c.fetch_text()),
            Act::Build => {
                self.typing = false;
                session.screen = Screen::Editor;
            }
            Act::Theme(forward) => self.theme(forward, session),
            Act::Name => self.typing = !self.typing,
            Act::Save => {
                self.save();
            }
            Act::CopyDraft => copy = Some(self.draft.clone()),
            Act::Test => {
                self.typing = false;
                match self.draft.problem() {
                    Some(problem) => self.say(problem),
                    None => {
                        self.testing = true;
                        session.map = Map::Custom(plan::install(&self.draft));
                        session.mode = mode_for(session.map, session.mode);
                        vote.start_direct(session.map, session.mode);
                    }
                }
            }
            Act::Leave => {
                // Nothing is lost by leaving.
                if self.unsaved && !self.draft.pieces.is_empty() && !self.save() {
                    return;
                }
                self.refresh();
                session.maps_from = Screen::Menu;
                session.screen = Screen::Maps;
            }
        }
        if let Some(plan) = copy {
            let done = clipboard.is_some_and(|mut c| c.set_text(plan.code()).is_ok());
            self.say(if done {
                "COPIED: PASTE IT TO SHARE THE MAP"
            } else {
                "COULD NOT COPY"
            });
        }
    }
}
/// What the editor's buttons do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// The list of saved maps, and its buttons.
    List,
    New,
    Edit(usize),
    Play(usize),
    Copy(usize),
    Delete(usize),
    /// Suggest it for the server's next vote.
    Offer(usize),
    Paste,
    /// The editor's menu.
    Build,
    Theme(bool),
    Name,
    Save,
    CopyDraft,
    Test,
    Leave,
}

/// Flying, choosing and placing.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut commands: Commands,
    (time, keys, mouse, motion, scroll): (
        Res<Time>,
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Res<AccumulatedMouseMotion>,
        Res<AccumulatedMouseScroll>,
    ),
    settings: Res<Settings>,
    mut session: ResMut<Session>,
    mut editor: ResMut<Editor>,
    mut state: ResMut<UiState>,
    loaded: Res<LoadedMap>,
    (models, palette): (Res<Models>, Res<Palette>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut camera: Single<
        (&mut Transform, &mut Projection),
        (With<ArenaCamera>, Without<Ghost>, Without<OpenSpot>),
    >,
    mut ghosts: Query<
        (&mut Transform, &mut MeshMaterial3d<StandardMaterial>),
        (With<Ghost>, Without<OpenSpot>),
    >,
    mut bots: Query<&mut Visibility, With<crate::combat::Bot>>,
    old: Query<Entity, With<PlanPiece>>,
    extras: Query<Entity, Or<(With<Ghost>, With<OpenSpot>)>>,
    mut looks: Local<Option<[Handle<StandardMaterial>; 2]>>,
    mut entered: Local<bool>,
) {
    let e = &mut *editor;
    e.note_time -= time.delta_secs();
    // Back from trying it out.
    if e.testing && session.screen == Screen::Menu {
        e.testing = false;
        session.screen = Screen::EditorMenu;
    }
    let here = matches!(session.screen, Screen::Editor | Screen::EditorMenu);
    if !here {
        if *entered {
            for entity in &extras {
                commands.entity(entity).despawn();
            }
        }
        *entered = false;
        return;
    }
    if loaded.0 != Some(session.map) {
        return;
    }
    let [good, bad] = looks
        .get_or_insert_with(|| {
            [
                Color::srgba(0.35, 1., 0.5, 0.4),
                Color::srgba(1., 0.3, 0.25, 0.45),
            ]
            .map(|color| {
                materials.add(StandardMaterial {
                    base_color: color,
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    ..default()
                })
            })
        })
        .clone();
    if !*entered {
        *entered = true;
        for mut bot in &mut bots {
            *bot = Visibility::Hidden;
        }
        let cube = meshes.add(Cuboid::new(1., 1., 1.));
        for _ in 0..2 {
            commands.spawn((
                Ghost,
                Mesh3d(cube.clone()),
                MeshMaterial3d(good.clone()),
                Transform::from_scale(Vec3::ZERO),
                bevy::light::NotShadowCaster,
            ));
        }
        let disc = meshes.add(Cylinder::new(0.8, 0.04));
        let mark = materials.add(StandardMaterial {
            base_color: Color::srgba(0.3, 0.7, 1., 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        for [x, z] in plan::open_spots() {
            commands.spawn((
                OpenSpot,
                Mesh3d(disc.clone()),
                MeshMaterial3d(mark.clone()),
                Transform::from_xyz(x, 0.06, z),
                bevy::light::NotShadowCaster,
            ));
        }
        let (cam, _) = &mut *camera;
        cam.translation = Vec3::new(0., 14., 25.);
        e.view = (0., -0.6);
    }
    let (cam, projection) = &mut *camera;
    let mut ghost: Option<(Piece, bool)> = None;
    if session.screen == Screen::Editor {
        let dt = time.delta_secs().min(0.05);
        e.view.0 -= motion.delta.x * settings.sensitivity;
        e.view.1 = (e.view.1 - motion.delta.y * settings.sensitivity).clamp(-1.5, 1.5);
        let held = |bind| settings.bindings.pressed(&keys, bind) as i32 as f32;
        let walk = Vec3::new(
            held(Bind::Right) - held(Bind::Left),
            0.,
            held(Bind::Back) - held(Bind::Forward),
        );
        let speed = if held(Bind::Sprint) > 0. { 22. } else { 10. };
        let step = Quat::from_rotation_y(e.view.0) * walk.normalize_or_zero()
            + Vec3::Y * (held(Bind::Jump) - held(Bind::Crouch));
        cam.translation = (cam.translation + step * speed * dt)
            .clamp(Vec3::new(-29.5, 0.4, -29.5), Vec3::new(29.5, 28., 29.5));
        cam.rotation = Quat::from_euler(EulerRot::YXZ, e.view.0, e.view.1, 0.);

        if let Some((at, kind)) = e.go.take() {
            cam.translation = at;
            e.kind = kind % KINDS.len();
        }
        let count = KINDS.len();
        if scroll.delta.y != 0. {
            let step = if scroll.delta.y < 0. { 1 } else { count - 1 };
            e.kind = (e.kind + step) % count;
            e.raise = 0;
        }
        if keys.just_pressed(KeyCode::KeyR) {
            e.turned = !e.turned;
        }
        if keys.just_pressed(KeyCode::KeyX) {
            e.raise = (e.raise + 1).min(20);
        }
        if keys.just_pressed(KeyCode::KeyZ) {
            e.raise = (e.raise - 1).max(-20);
        }
        if keys.just_pressed(KeyCode::KeyM) {
            e.mirror = !e.mirror;
        }
        if keys.just_pressed(KeyCode::KeyU)
            && let Some(before) = e.undo.pop()
        {
            e.draft.pieces = before;
            e.dirty = true;
        }
        let (from, dir) = (cam.translation, *cam.forward());
        let aimed = e.aimed(from, dir);
        if let Some(piece) = aimed {
            ghost = Some((piece, e.why_not(&piece).is_none()));
            if mouse.just_pressed(MouseButton::Left) {
                e.place(piece);
            }
        }
        if mouse.just_pressed(MouseButton::Right)
            && let Some((_, _, Some(i))) = pick(&e.draft.pieces, from, dir)
        {
            e.remove(i);
        }
    } else if keys.just_pressed(KeyCode::Tab) {
        session.screen = Screen::Editor;
        state.0 = Screen::Loading;
    }
    if let Projection::Perspective(p) = &mut **projection {
        p.fov = settings.fov.to_radians();
    }
    for (i, (mut tr, mut look)) in ghosts.iter_mut().enumerate() {
        let shown = ghost.filter(|_| i == 0 || e.mirror);
        let Some((piece, fine)) = shown else {
            tr.scale = Vec3::ZERO;
            continue;
        };
        let piece = if i == 0 { piece } else { piece.opposite() };
        *tr = Transform::from_translation(piece.centre().into())
            .with_scale(Vec3::from(piece.size()) + Vec3::splat(0.04));
        let want = if fine { &good } else { &bad };
        if look.0 != *want {
            look.0 = want.clone();
        }
    }
    if e.dirty {
        e.dirty = false;
        for entity in &old {
            commands.entity(entity).despawn();
        }
        crate::world::plan_pieces(&mut commands, &mut meshes, &palette, &models, &e.draft);
    }
}

/// Typing the map's name, and codes from the clipboard.
pub fn typing(
    mut typed: MessageReader<KeyboardInput>,
    mut editor: ResMut<Editor>,
    mut session: ResMut<Session>,
    mut state: ResMut<UiState>,
) {
    let e = &mut *editor;
    if let Some(read) = &mut e.paste
        && let Some(text) = read.poll_result()
    {
        e.paste = None;
        match text.ok().and_then(|t| Plan::from_code(&t)) {
            Some(mut plan) => {
                // Never over one of the player's own.
                if files::read(FOLDER, &plan.name).is_some_and(|c| c != plan.code()) {
                    let base: String = plan.name.chars().take(plan::NAME_LEN - 4).collect();
                    plan.name = Plan::clean_name(&files::free_name(FOLDER, base.trim()));
                }
                e.open(plan, &mut session);
                e.unsaved = true;
                session.screen = Screen::EditorMenu;
            }
            None => e.say("COPY A MAP CODE (FPMAP-...) FIRST"),
        }
        state.0 = Screen::Loading;
    }
    if session.screen != Screen::EditorMenu {
        e.typing = false;
        typed.clear();
        return;
    }
    if !e.typing {
        typed.clear();
        return;
    }
    for key in typed.read().filter(|k| k.state == ButtonState::Pressed) {
        match &key.logical_key {
            Key::Enter => e.typing = false,
            Key::Backspace => {
                e.draft.name.pop();
            }
            Key::Space => e.draft.name.push(' '),
            Key::Character(c) => e.draft.name.push_str(c),
            _ => continue,
        }
        // A space at the end is allowed while typing on.
        let more = e.draft.name.ends_with(' ') && e.typing;
        e.draft.name = Plan::clean_name(&e.draft.name);
        if more && !e.draft.name.is_empty() && e.draft.name.len() < plan::NAME_LEN {
            e.draft.name.push(' ');
        }
        e.unsaved = true;
        state.0 = Screen::Loading;
    }
}
/// Keeps the editor's lines of text current.
pub fn lines(editor: Res<Editor>, settings: Res<Settings>, mut lines: Query<(&Line, &mut Text)>) {
    for (line, mut text) in &mut lines {
        let value = match line.0 {
            0 => {
                let kind = &KINDS[editor.kind];
                format!(
                    "{}  /  {:.1} x {:.1} x {:.1} M",
                    kind.name, kind.size[0], kind.size[2], kind.size[1]
                )
            }
            1 => format!(
                "PIECES {} OF {MOST_PIECES}  /  MIRROR {}",
                editor.draft.pieces.len(),
                if editor.mirror { "ON" } else { "OFF" }
            ),
            2 => {
                let key = |bind| settings.bindings.name(bind);
                format!(
                    "LMB PLACE   RMB REMOVE   WHEEL PIECE   R TURN   X RAISE   Z LOWER   M MIRROR   U UNDO   {} FLY UP   {} FLY DOWN   ESC MENU",
                    key(Bind::Jump),
                    key(Bind::Crouch)
                )
            }
            _ if editor.note_time > 0. => editor.note.clone(),
            _ => String::new(),
        };
        let value = lang::tr(&value);
        if text.0 != value {
            text.0 = value;
        }
    }
}
fn line(p: &mut ChildSpawnerCommands, tag: u8, size: f32, color: Color) {
    p.spawn((
        Line(tag),
        Text::new(""),
        theme::mono(size, 700),
        TextColor(color),
    ));
}

/// What is on screen while building.
pub fn building(root: &mut ChildSpawnerCommands) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(6),
            height: px(6),
            margin: UiRect::new(px(-3), px(0), px(-3), px(0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::WHITE),
    ));
    root.spawn(Node {
        flex_grow: 1.,
        ..default()
    });
    root.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            align_self: AlignSelf::Center,
            row_gap: px(6),
            padding: UiRect::axes(px(22), px(14)),
            ..default()
        },
        BackgroundColor(theme::BG.with_alpha(0.82)),
    ))
    .with_children(|p| {
        line(p, 3, 15., theme::GOLD);
        line(p, 0, 22., theme::TEXT);
        line(p, 1, 14., theme::ONLINE_TEXT);
        line(p, 2, 12., theme::TEXT_MUTED);
    });
}
/// The editor's menu.
pub fn menu(
    root: &mut ChildSpawnerCommands,
    ui: &ui::UiAssets,
    editor: &Editor,
    session: &Session,
) {
    root.spawn(Node {
        flex_grow: 1.,
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        row_gap: px(12),
        width: px(520),
        ..default()
    })
    .with_children(|p| {
        ui::kicker(p, "MAP EDITOR", theme::ONLINE_TEXT);
        ui::text_field(
            p,
            "MAP NAME",
            &editor.draft.name,
            "MY MAP",
            editor.typing,
            Action::Editor(Act::Name),
            percent(100),
        );
        ui::setting_row(p, "LOOK", |c| {
            ui::selector(
                c,
                THEMES[editor.draft.theme as usize],
                Action::Editor(Act::Theme(false)),
                Action::Editor(Act::Theme(true)),
            )
        });
        ui::setting_row(p, "MODE", |c| {
            ui::selector(
                c,
                session.mode.name(),
                Action::Cycle(ui::Pick::Mode, false),
                Action::Cycle(ui::Pick::Mode, true),
            )
        });
        ui::primary_button(p, ui, "KEEP BUILDING", Action::Editor(Act::Build));
        ui::button(p, ui, "PLAY IT", Action::Editor(Act::Test));
        ui::button(p, ui, "SAVE", Action::Editor(Act::Save));
        ui::button(p, ui, "COPY MAP CODE", Action::Editor(Act::CopyDraft));
        ui::danger_button(p, ui, "SAVE AND LEAVE", Action::Editor(Act::Leave));
        line(p, 3, 15., theme::GOLD);
    });
}
/// The list of saved maps; online, to suggest one to the server.
pub fn list(root: &mut ChildSpawnerCommands, editor: &Editor, session: &Session, online: bool) {
    root.spawn(Node {
        flex_grow: 1.,
        flex_direction: FlexDirection::Column,
        row_gap: px(10),
        padding: UiRect::top(px(20)),
        max_width: px(1180),
        ..default()
    })
    .with_children(|p| {
        if online {
            ui::body(
                p,
                "Suggest one of your maps: it is an option in the next map vote.",
                16.,
                theme::TEXT_MUTED,
            );
        } else {
            p.spawn(Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                ui::cell(row, px(240), |p| {
                    let act = Action::Editor(Act::New);
                    ui::flat_button(p, "+  NEW MAP", act, Kind::Primary, 50., 15.);
                });
                ui::cell(row, px(240), |p| {
                    let act = Action::Editor(Act::Paste);
                    ui::flat_button(p, "PASTE MAP CODE", act, Kind::Secondary, 50., 14.);
                });
                ui::cell(row, Val::Auto, |_| {});
                ui::kicker(row, "MODE", theme::TEXT_MUTED);
                ui::selector(
                    row,
                    session.mode.name(),
                    Action::Cycle(ui::Pick::Mode, false),
                    Action::Cycle(ui::Pick::Mode, true),
                );
            });
        }
        line(p, 3, 15., theme::GOLD);
        if editor.saved.is_empty() {
            ui::body(p, "No maps yet.", 17., theme::TEXT_MUTED);
        }
        for (i, name) in editor.saved.iter().enumerate() {
            p.spawn(Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                ui::cell(row, Val::Auto, |p| ui::text(p, name, 18., theme::TEXT));
                let buttons: &[(&str, Act, Kind)] = if online {
                    &[("SUGGEST", Act::Offer(i), Kind::Primary)]
                } else {
                    &[
                        ("PLAY", Act::Play(i), Kind::Primary),
                        ("EDIT", Act::Edit(i), Kind::Secondary),
                        ("COPY CODE", Act::Copy(i), Kind::Secondary),
                        ("DELETE", Act::Delete(i), Kind::Danger),
                    ]
                };
                for &(title, act, kind) in buttons {
                    ui::cell(row, px(150), |p| {
                        ui::flat_button(p, title, Action::Editor(act), kind, 46., 13.);
                    });
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pieces_go_where_the_crosshair_points() {
        let mut e = Editor::default();
        // Straight down onto the floor at (5, -8), twice: the second stands
        // on the first, and both are mirrored.
        let down = |x: f32, z: f32| (Vec3::new(x, 10., z), Vec3::NEG_Y);
        for up in [0, 3] {
            let (from, dir) = down(5.1, -8.2);
            let piece = e.aimed(from, dir).unwrap();
            assert_eq!((piece.x, piece.z, piece.up), (10, -16, up));
            e.place(piece);
        }
        assert_eq!(e.draft.pieces.len(), 4);
        assert!(e.draft.pieces.iter().any(|p| (p.x, p.z) == (-10, 16)));
        // Against its side: next to it, standing on the same floor.
        let from = Vec3::new(5., 0.7, -20.);
        let (d, side, on) = pick(&e.draft.pieces, from, Vec3::Z).unwrap();
        assert_eq!((side, on), (Vec3::NEG_Z, Some(0)));
        assert!((d - 11.).abs() < 1e-3);
        let beside = e.aimed(from, Vec3::Z).unwrap();
        assert_eq!((beside.z, beside.up), (-20, 0));
        // On a spawn: refused, and it says why.
        let (from, dir) = down(22., 0.);
        let piece = e.aimed(from, dir).unwrap();
        e.place(piece);
        assert_eq!(e.draft.pieces.len(), 4);
        assert!(!e.note.is_empty());
        // Never outside the arena.
        let edge = e.aimed(Vec3::new(29.4, 10., 12.), Vec3::NEG_Y).unwrap();
        assert!(edge.centre()[0] + edge.size()[0] * 0.5 <= 30.);
        // Taking one away takes its mirror image too.
        e.remove(0);
        assert_eq!(e.draft.pieces.len(), 2);
        assert_eq!(e.undo.len(), 3);
    }
}
