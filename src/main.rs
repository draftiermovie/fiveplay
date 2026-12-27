// Distribution builds (tools/build-exe.ps1) run without a console window.
#![cfg_attr(fiveplay_dist, windows_subsystem = "windows")]
mod ai;
mod attachments;
mod audio;
mod background;
mod bolts;
mod browser;
mod colours;
mod combat;
mod controls;
mod crash;
mod editor;
mod embedded;
mod feedback;
mod files;
mod game;
mod gamepad;
mod graphics;
mod grenades;
mod hook;
mod horde;
mod lang;
mod minimap;
mod models;
mod nameplates;
mod net;
mod objective;
mod platform;
mod player;
mod practice;
mod replay;
mod royale;
mod save;
mod score;
mod script;
mod skins;
mod soldier;
mod spectate;
mod streaks;
mod suits;
mod supply;
mod theme;
mod touch;
mod tutorial;
mod ui;
mod update;
mod vote;
mod weapons;
mod weather;
mod world;

use avian3d::prelude::*;
use bevy::prelude::*;
use game::*;
fn main() {
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");

    // Bevy resolves assets relative to the executable's directory by default. When
    // launched via `cargo run` the binary lives in `target/<profile>/`, so the
    // default `assets/` lookup (`target/<profile>/assets`) misses the project's
    // assets folder, audio never loads, and the loading screen never completes.
    // Pin the asset root to the first ancestor of the executable that contains an
    // `assets/` folder so loading works both under `cargo run` and when the
    // executable ships next to `assets/`.
    if embedded::from_disk() && std::env::var("BEVY_ASSET_ROOT").is_err() {
        if let Some(exe_dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        {
            if let Some(root) = exe_dir.ancestors().find(|d| d.join("assets").is_dir()) {
                unsafe {
                    std::env::set_var("BEVY_ASSET_ROOT", root);
                }
            }
        }
    }

    update::on_start();
    let crashed = crash::install();
    let saved = save::load();
    let mut settings = Settings::default();
    saved.settings.apply(&mut settings);
    let mut session = Session::default();
    session.mode = saved.mode;
    session.weather = saved.weather;
    session.map = map_for(saved.mode, saved.map);
    let mut arsenal = weapons::Arsenal {
        selected: saved.weapon,
        attachments: saved.attachments,
        skins: saved.skins,
        suit: saved.suit,
        ..Default::default()
    };
    arsenal.deploy();
    // Server: `--connect host[:port]`, else the saved one, else the one baked
    // in at build time (FIVEPLAY_DEFAULT_SERVER), else FIVEPLAY_SERVER.
    let args: Vec<String> = std::env::args().collect();
    let connect = args
        .iter()
        .position(|a| a == "--connect")
        .and_then(|i| args.get(i + 1).cloned());
    let address = connect
        .clone()
        .or_else(|| Some(saved.server.clone()).filter(|s| !s.is_empty()))
        // CI sets this to "" when no default server is configured.
        .or_else(|| {
            option_env!("FIVEPLAY_DEFAULT_SERVER")
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
        })
        .or_else(|| std::env::var("FIVEPLAY_SERVER").ok())
        .unwrap_or_default();
    let name = Some(saved.name.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| std::env::var("USERNAME").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_default();
    let mut net = net::Net::new(address, name);
    net.recent = saved.recent.clone();
    if let Some(message) = crashed {
        // Shown on the main menu's status line until something replaces it.
        net.status = message;
    }
    // FIVEPLAY_TEST_CRASH: crash on purpose (to check the crash log).
    if std::env::var_os("FIVEPLAY_TEST_CRASH").is_some() {
        panic!("test crash (FIVEPLAY_TEST_CRASH)");
    }
    net.auto_connect = connect.is_some();

    let mut app = App::new();
    // Assets are compiled into the executable (see `embedded`).
    embedded::install(&mut app);
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "FIVEPLAY".into(),
                    resolution: (1920, 1080).into(),
                    // The browser version draws into the page's canvas and fills it.
                    canvas: cfg!(target_arch = "wasm32").then(|| "#fiveplay".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: true,
                    mode: ui::window_mode(settings.fullscreen),
                    ..default()
                }),
                ..default()
            })
            .set(graphics::renderer()),
    )
    .add_plugins(PhysicsPlugins::default())
    .add_plugins(bevy::diagnostic::FrameTimeDiagnosticsPlugin::default())
    .insert_resource(ClearColor(Color::srgb(0.008, 0.015, 0.025)))
    .insert_resource(session)
    .insert_resource(RunOptions { smoke_test: smoke })
    .insert_resource(settings)
    .insert_resource(graphics::AutoQuality(!save::quality_saved()))
    .init_resource::<graphics::Upscale>()
    .init_resource::<grenades::Grenades>()
    .init_resource::<streaks::Streaks>()
    .init_resource::<touch::Touch>()
    .init_resource::<practice::Range>()
    .init_resource::<horde::Waves>()
    .init_resource::<replay::Replays>()
    .init_resource::<editor::Editor>()
    .insert_resource(saved.career)
    .init_resource::<ui::Actions>()
    .add_observer(ui::activate)
    .add_observer(ui::slider_changed)
    .init_resource::<ui::Rebind>()
    .insert_resource(arsenal)
    .init_resource::<world::BuildProgress>()
    .init_resource::<world::LoadedMap>()
    .init_resource::<ai::NavGrid>()
    .init_resource::<score::Scoreboard>()
    .init_resource::<objective::Objective>()
    .init_resource::<spectate::Spectate>()
    .init_resource::<supply::Supplies>()
    .init_resource::<update::Updater>()
    .init_resource::<browser::Browser>()
    .init_resource::<gamepad::Pad>()
    .init_resource::<gamepad::PadFocus>()
    .init_resource::<vote::Vote>()
    .insert_resource(net)
    .add_systems(
        Startup,
        (
            world::setup,
            colours::setup,
            graphics::setup_screen,
            theme::setup,
            ui::setup,
            minimap::setup,
            touch::setup,
            objective::setup,
            (supply::setup, royale::setup),
            soldier::setup,
            horde::setup,
            gamepad::setup,
            vote::setup,
            grenades::setup,
            (practice::setup, tutorial::setup),
        )
            .chain(),
    )
    .add_systems(
        Update,
        // Two chained groups (a single tuple is capped at 20 systems), run in order.
        (
            (
                (lang::follow, gamepad::read, touch::read, touch::edit).chain(),
                models::resolve,
                (world::switch_map, weather::change).chain(),
                ai::build_nav,
                world::build,
                ui::capture_key,
                net::edit_address,
                game::input,
                gamepad::menu,
                ui::interact,
                vote::update,
                (ui::hover, theme::hover),
                player::look,
                player::movement,
                (weapons::update, bolts::fly, grenades::update),
                ai::bots,
                (
                    net::update,
                    streaks::update,
                    (practice::update, tutorial::update).chain(),
                    horde::update,
                ),
                objective::update,
                (supply::update, royale::pick_up),
                spectate::camera,
            )
                .chain(),
            (
                (
                    (replay::record, replay::show, replay::progress),
                    (editor::typing, editor::update, editor::lines),
                )
                    .chain(),
                combat::effects,
                (soldier::animate, horde::animate),
                (soldier::paint, soldier::hold, hook::ropes),
                (
                    weapons::hold,
                    weapons::skins,
                    skins::paint,
                    skins::announce,
                    suits::dress_bots,
                    suits::view,
                    suits::wear,
                    suits::announce,
                )
                    .chain(),
                nameplates::spawn,
                nameplates::update,
                (
                    ui::refresh,
                    ui::scroll,
                    ui::hud_widgets,
                    practice::panel,
                    tutorial::panel,
                )
                    .chain(),
                ui::fps,
                gamepad::toast,
                vote::fade,
                ui::standings,
                ui::chat,
                (
                    feedback::update,
                    minimap::update,
                    touch::draw,
                    grenades::white_out,
                ),
                ui::sliders,
                objective::visuals,
                (
                    supply::dress,
                    supply::visuals,
                    royale::lay,
                    royale::zone,
                    royale::wings,
                ),
                (
                    world::animate,
                    world::snowfall,
                    weather::fall,
                    weather::thin,
                ),
                (audio::music, weather::sound),
                (audio::footsteps, audio::steps, audio::place).chain(),
            )
                .chain(),
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            window_icon,
            update::update,
            (
                graphics::pick_for_adapter,
                graphics::apply,
                colours::apply,
                graphics::fit_ui,
                graphics::upscale,
            )
                .chain(),
            ui::browser,
        ),
    )
    .add_systems(Last, (save::autosave, graphics::frame_cap).chain());
    if std::env::var("FIVEPLAY_THUMBNAIL").is_ok() {
        app.add_systems(Update, thumbnail.after(ui::fps));
    } else if smoke && script::active() {
        app.add_systems(Update, script::play.before(models::resolve))
            .add_systems(
                Update,
                script::pose.after(supply::update).before(combat::effects),
            );
    } else if smoke && connect.is_some() {
        app.add_systems(Update, online_smoke_test);
    } else if smoke {
        app.add_systems(Update, smoke_test);
    }
    app.run();
}

/// `FIVEPLAY_THUMBNAIL=<map>` (e.g. `foundry`): shows that map from the menu
/// camera with every UI element hidden, saves `<map>-thumbnail.png` and
/// exits. Scaled to 640x360 it is the vote card art in `assets/ui/maps`.
/// Gives the game window the FivePlay icon (title bar and taskbar on Windows
/// and Linux; macOS takes the app bundle's). Tries each frame until the
/// window exists, then stops.
fn window_icon(
    window: Option<Single<Entity, With<bevy::window::PrimaryWindow>>>,
    _main_thread: bevy::ecs::system::NonSendMarker,
    mut done: Local<bool>,
) {
    use bevy::{
        asset::RenderAssetUsages,
        image::{CompressedImageFormats, Image, ImageSampler, ImageType},
    };
    if *done {
        return;
    }
    let Some(window) = window else {
        return;
    };
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        let Some(winit_window) = windows.get_window(*window) else {
            return;
        };
        *done = true;
        let image = Image::from_buffer(
            include_bytes!("../packaging/icon.png"),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        );
        let icon = image.ok().and_then(|image| {
            let rgba =
                image.convert(bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb)?;
            let (w, h) = (rgba.width(), rgba.height());
            winit::window::Icon::from_rgba(rgba.data?, w, h).ok()
        });
        match icon {
            Some(icon) => winit_window.set_window_icon(Some(icon)),
            None => warn!("Could not load the window icon"),
        }
    });
}

fn thumbnail(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<Session>,
    mut nodes: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>,
    mut taken: Local<Option<f32>>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let key = std::env::var("FIVEPLAY_THUMBNAIL").unwrap_or_default();
    let Some(map) = Map::from_key(&key) else {
        error!("FIVEPLAY_THUMBNAIL: unknown map {key:?}");
        exit.write(AppExit::error());
        return;
    };
    session.map = map;
    for mut visibility in &mut nodes {
        *visibility = Visibility::Hidden;
    }
    let t = time.elapsed_secs();
    match *taken {
        None if session.screen == Screen::Menu && t > 6. => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{key}-thumbnail.png")));
            *taken = Some(t);
        }
        Some(at) if t > at + 1.5 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

/// Launches both the menu and match paths, captures frames and exits without user input.
fn smoke_test(
    mut commands: Commands,
    time: Res<Time>,
    mut session: ResMut<Session>,
    mut actions: ResMut<ui::Actions>,
    mut stage: Local<u8>,
    mut exit: MessageWriter<AppExit>,
    board: Res<score::Scoreboard>,
    bots: Query<(&combat::Bot, &Transform)>,
    mut report: Local<f32>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let t = time.elapsed_secs();
    // FIVEPLAY_SOAK=<seconds> keeps the last match (Foundry) running that
    // long before the final capture, logging what the bots do (AI check).
    // FIVEPLAY_SMOKE_MODE=<ffa|tdm|ctf|koth|gun|kc|zombies> picks the mode played.
    let soak: f32 = std::env::var("FIVEPLAY_SOAK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.);
    if soak > 0. && *stage == 6 && t - *report > 5. {
        *report = t;
        for (bot, tr) in &bots {
            info!(
                "bot {} {:?} hp {:.0} target {:?} at ({:.1}, {:.1}, {:.1})",
                bot.id(),
                bot.plan,
                bot.health,
                bot.target,
                tr.translation.x,
                tr.translation.y,
                tr.translation.z
            );
        }
    }
    // FIVEPLAY_TEST_BROWSER / FIVEPLAY_TEST_SETTINGS: open the server
    // browser or the settings, screenshot it, exit.
    // FIVEPLAY_TEST_SCREEN=loadout|profile|controls|servers: the same for
    // other menu screens (screen-preview.png).
    let page = if std::env::var_os("FIVEPLAY_TEST_BROWSER").is_some() {
        Some((ui::Action::Browser, "browser-preview.png"))
    } else if std::env::var_os("FIVEPLAY_TEST_SETTINGS").is_some() {
        Some((ui::Action::Settings, "settings-preview.png"))
    } else {
        std::env::var("FIVEPLAY_TEST_SCREEN")
            .ok()
            .and_then(|name| match name.as_str() {
                "loadout" => Some(ui::Action::Loadout),
                "profile" => Some(ui::Action::Profile),
                "controls" => Some(ui::Action::Controls),
                "servers" => Some(ui::Action::Browser),
                "range" => Some(ui::Action::Practice),
                _ => None,
            })
            .map(|action| (action, "screen-preview.png"))
    };
    if let Some((open, file)) = page {
        if *stage == 0 && t > 3.0 && session.screen == Screen::Menu {
            actions.0.push(open);
            *stage = 1;
        } else if *stage == 1 && t > 8.0 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(file));
            *stage = 2;
        } else if *stage == 2 && t > 9.5 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if t > 30.0 && *stage == 0 {
        error!("Smoke test timed out before reaching the main menu");
        exit.write(AppExit::error());
        return;
    }
    if *stage == 0 && t > 3.0 && session.screen == Screen::Menu {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("menu-preview.png"));
        *stage = 1;
    } else if *stage == 1 && t > 4.0 {
        // Start through the real PLAY action so the match resets and the
        // player deploys at the map's spawn point.
        session.map = Map::Sector05;
        if let Some(mode) = std::env::var("FIVEPLAY_SMOKE_MODE")
            .ok()
            .and_then(|m| Mode::from_key(&m))
        {
            session.mode = mode;
        }
        actions.0.push(ui::Action::Launch);
        *stage = 2;
    } else if *stage == 2 && t > 6.0 && t < 6.5 {
        // FIVEPLAY_TEST_MATCH_SCREEN=pause|results|dead: show that screen
        // in the first match's screenshot.
        let want = match std::env::var("FIVEPLAY_TEST_MATCH_SCREEN").as_deref() {
            Ok("pause") => Some(Screen::Paused),
            Ok("results") => Some(Screen::Results),
            Ok("dead") => Some(Screen::Dead),
            _ => None,
        };
        if let Some(screen) = want {
            session.paused_from = Screen::Playing;
            session.screen = screen;
        }
    } else if *stage == 2 && t > 7.0 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("arena-preview.png"));
        *stage = 3;
    } else if *stage == 3 && t > 8.0 {
        session.map = Map::Skyreach;
        actions.0.push(ui::Action::Launch);
        *stage = 4;
    } else if *stage == 4 && t > 11.0 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("skyreach-preview.png"));
        *stage = 5;
    } else if *stage == 5 && t > 12.0 {
        session.map = Map::Foundry;
        actions.0.push(ui::Action::Launch);
        *stage = 6;
    } else if *stage == 6 && t > 15.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("foundry-preview.png"));
        *stage = 7;
    } else if *stage == 7 && t > 16.0 + soak {
        session.map = Map::Timberline;
        actions.0.push(ui::Action::Launch);
        *stage = 8;
    } else if *stage == 8 && t > 19.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("timberline-preview.png"));
        *stage = 9;
    } else if *stage == 9 && t > 20.0 + soak {
        session.map = Map::Glacier;
        actions.0.push(ui::Action::Launch);
        *stage = 10;
    } else if *stage == 10 && t > 23.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("glacier-preview.png"));
        *stage = 11;
    } else if *stage == 11 && t > 24.0 + soak {
        session.map = Map::Downtown;
        actions.0.push(ui::Action::Launch);
        *stage = 12;
    } else if *stage == 12 && t > 27.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("downtown-preview.png"));
        *stage = 13;
    } else if *stage == 13 && t > 28.0 + soak {
        session.map = Map::Metro;
        actions.0.push(ui::Action::Launch);
        *stage = 14;
    } else if *stage == 14 && t > 31.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("metro-preview.png"));
        *stage = 15;
    } else if *stage == 15 && t > 32.0 + soak {
        for id in board.standings() {
            info!(
                "standings: {} kills {} deaths {}",
                score::name(id),
                board.kills[id],
                board.deaths[id]
            );
        }
        session.map = Map::Haven;
        session.mode = Mode::Royale;
        actions.0.push(ui::Action::Launch);
        *stage = 16;
    } else if *stage == 16 && t > 36.0 + soak {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("haven-preview.png"));
        *stage = 17;
    } else if *stage == 17 && t > 38.0 + soak {
        info!("objective: blue {} red {}", session.blue, session.red);
        exit.write(AppExit::Success);
    }
}

/// `--smoke-test --connect <server>`: joins the server, logs what it sees,
/// redeploys after dying and exits after `FIVEPLAY_TEST_SECONDS` (default 14)
/// in the match, saving `online-preview.png` just before. With
/// `FIVEPLAY_TEST_SHOOT` set it reports a sniper headshot on the first enemy
/// three seconds in (exercises the server's hit, kill and respawn path).
fn online_smoke_test(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    mut net: ResMut<net::Net>,
    mut actions: ResMut<ui::Actions>,
    spectate: Res<spectate::Spectate>,
    bots: Query<(&combat::Bot, &Transform, &Visibility)>,
    mut me: Single<
        (&mut player::Player, &mut Transform),
        (Without<combat::Bot>, Without<world::ArenaCamera>),
    >,
    (mut arsenal, vote): (ResMut<weapons::Arsenal>, Res<vote::Vote>),
    (mut voted, mut seen, mut retry): (Local<bool>, Local<Vec<String>>, Local<(u8, f32)>),
    mut shot_at: Local<Option<f32>>,
    mut vote_shot: Local<bool>,
    mut joined: Local<Option<f32>>,
    mut stage: Local<u8>,
    mut last_screen: Local<Option<Screen>>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let t = time.elapsed_secs();
    if *last_screen != Some(session.screen) {
        *last_screen = Some(session.screen);
        info!(
            "online test: screen {:?}, link {:?}, health {:.0}",
            screen_name(session.screen),
            net.link,
            me.0.health
        );
    }
    // FIVEPLAY_TEST_VOTE=n: vote for option n when the server's vote opens.
    if session.screen == Screen::Vote && !*voted {
        if let Some(option) = std::env::var("FIVEPLAY_TEST_VOTE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        {
            *voted = true;
            info!("online test: voting for {:?}", vote.options.get(option));
            actions.0.push(ui::Action::Vote(option));
        }
    }
    if let Some(at) = *shot_at
        && t > at + 0.3
    {
        *shot_at = None;
        if let Ok(file) = std::env::var("FIVEPLAY_TEST_HIT_SHOT") {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(file));
        }
    }
    if session.screen == Screen::Vote && vote.revealed() && !*vote_shot {
        *vote_shot = true;
        info!("online test: vote won by {:?}", vote.winning());
        if let Ok(file) = std::env::var("FIVEPLAY_TEST_VOTE_SHOT") {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(file));
        }
    }
    if joined.is_none() {
        if net.link == net::Link::Online && session.screen == Screen::Playing {
            *joined = Some(t);
        } else if t > 45. {
            error!("online test: never joined ({})", net.status);
            exit.write(AppExit::error());
        }
        return;
    }
    let since = t - joined.unwrap();
    let total: f32 = std::env::var("FIVEPLAY_TEST_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(14.);
    if session.screen == Screen::Dead && spectate.ready() {
        actions.0.push(ui::Action::Respawn);
    }
    let report = |label: &str| {
        for (bot, tr, vis) in &bots {
            if bot.health > 0. && *vis != Visibility::Hidden {
                info!(
                    "online test {label}: sees {} hp {:.0} at ({:.1}, {:.1}, {:.1}) yaw {:.2} enemy {}",
                    score::name(bot.id()),
                    bot.health,
                    tr.translation.x,
                    tr.translation.y,
                    tr.translation.z,
                    bot.yaw,
                    score::enemies(session.mode, score::PLAYER, bot.id())
                );
            }
        }
    };
    // Every player the first time they show up, whenever they join.
    for (bot, _, vis) in &bots {
        let name = score::name(bot.id());
        if bot.health > 0. && *vis != Visibility::Hidden && !seen.contains(&name) {
            info!("online test seen: sees {name}");
            seen.push(name);
        }
    }
    if *stage == 0 && since > 2. {
        *stage = 1;
        report("start");
        if let Ok(text) = std::env::var("FIVEPLAY_TEST_CHAT") {
            net.queue(fiveplay_net::ClientMsg::Chat { text });
        }
        // FIVEPLAY_TEST_PICKUP: empty the rifle's reserve and stand on the
        // first ammo crate; the server should hand it over.
        if std::env::var("FIVEPLAY_TEST_PICKUP").is_ok() {
            arsenal.reserve[0] = 0;
            let [x, z] = fiveplay_net::supply_spot(supply::map_id(session.map), 2);
            me.1.translation = Vec3::new(x, 1.5, z);
            info!("online test: walking onto the ammo crate at ({x}, {z})");
        }
    } else if *stage == 1 && since > 3. {
        *stage = 2;
        // FIVEPLAY_TEST_SHOOT: walk up beside the first enemy (so nothing is
        // in the way: the server checks line of sight), then fire.
        if std::env::var("FIVEPLAY_TEST_SHOOT").is_ok() {
            let target = bots.iter().find(|(b, _, _)| {
                b.health > 0. && score::enemies(session.mode, score::PLAYER, b.id())
            });
            if let Some((_, tr, _)) = target {
                me.1.translation = tr.translation + Vec3::new(3., 1.5, 0.);
                // Face the target (the camera follows the player's yaw).
                me.0.yaw = std::f32::consts::FRAC_PI_2;
                me.0.pitch = -0.1;
                info!(
                    "online test: walking up to the target at {}",
                    tr.translation
                );
                *stage = 5;
            }
        }
    } else if *stage == 5 && since > 4.5 {
        *stage = 2;
        let target = bots
            .iter()
            .find(|(b, _, _)| b.health > 0. && score::enemies(session.mode, score::PLAYER, b.id()))
            .and_then(|(b, _, _)| net.server_id(b.index));
        info!("online test: shooting server player {target:?}");
        // Gun Game only accepts the ladder weapon (the assault rifle at
        // first): three headshots kill.
        let (weapon, shots) = if session.mode == Mode::GunGame {
            (fiveplay_net::gun_weapon(0), 3)
        } else {
            (2, 1)
        };
        // Show the damage the shot does, as the real weapon code would.
        if let Some((_, tr, _)) = bots
            .iter()
            .find(|(b, _, _)| b.health > 0. && score::enemies(session.mode, score::PLAYER, b.id()))
        {
            let mut dealt = feedback::Dealt::default();
            let rule = fiveplay_net::WEAPON_RULES[weapon as usize];
            dealt.add(0, rule.damage * 2.5, true, tr.translation + Vec3::Y * 1.7);
            dealt.show(&mut commands);
            *shot_at = Some(t);
        }
        if let Some(victim) = target {
            let tick = net.view_tick();
            for _ in 0..shots {
                net.queue(fiveplay_net::ClientMsg::Hit {
                    victim,
                    weapon,
                    zone: 0,
                    tick,
                });
            }
        }
    } else if *stage == 2
        && std::env::var("FIVEPLAY_TEST_SHOOT").is_ok()
        && session.kills == 0
        && retry.0 < 3
        && shot_at.is_some_and(|at| t - at > 6.)
        && since < total - 9.
    {
        // No kill yet (a slow machine can stall the client long enough for
        // the server to drop it, and the shot is lost): walk up again and
        // fire once more.
        retry.0 += 1;
        retry.1 = t;
        *shot_at = None;
        if let Some((_, tr, _)) = bots
            .iter()
            .find(|(b, _, _)| b.health > 0. && score::enemies(session.mode, score::PLAYER, b.id()))
        {
            me.1.translation = tr.translation + Vec3::new(3., 1.5, 0.);
            me.0.yaw = std::f32::consts::FRAC_PI_2;
            me.0.pitch = -0.1;
            info!("online test: no kill yet, trying again ({})", retry.0);
            *stage = 6;
        }
    } else if *stage == 6 && t - retry.1 > 1.5 {
        // The server has the new position: fire again (as in stage 5).
        *stage = 5;
    } else if *stage == 2 && since > total - 2. {
        *stage = 3;
        report("end");
        for (line, _) in &net.chat_log {
            info!("online test chat: {line}");
        }
        info!(
            "online test: kills {} deaths {} mode {:?} map {:?} rifle reserve {}",
            session.kills, session.deaths, session.mode, session.map, arsenal.reserve[0]
        );
        let file = std::env::var("FIVEPLAY_TEST_SHOT").unwrap_or("online-preview.png".into());
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(file));
    } else if *stage == 3 && since > total {
        exit.write(AppExit::Success);
    }
}
fn screen_name(screen: Screen) -> &'static str {
    match screen {
        Screen::Loading => "loading",
        Screen::Menu => "menu",
        Screen::Playing => "playing",
        Screen::Dead => "dead",
        Screen::Results => "results",
        Screen::Paused => "paused",
        _ => "other",
    }
}
