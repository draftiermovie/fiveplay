//! Scripted play for tests: `FIVEPLAY_TEST_SCRIPT=<file>` starts a match and
//! plays it by pressing keys at set times, taking pictures on the way.
//!
//! The first line is `start <mode> <map> [weather]` (or `online`, with `--connect`, or
//! `menu` to stay there);
//! the others are `<seconds into the match> <command>`:
//!
//! - `press W` / `release W` (a key's name in the save file), `fire`,
//!   `unfire`, `aim`, `unaim`
//! - `at x y z yaw pitch` (feet; degrees), `look yaw pitch`, `weapon <n>`
//! - `track`: looks at the nearest enemy
//! - `foe <bot> x y z yaw weapon pose speed`: keeps a bot there, posed
//! - `click <button>` (see `play`), `end` (the clock runs out), `results`,
//!   `vote`, `playing` (wait for that screen)
//! - `go x y z yaw pitch piece`: the map editor's camera
//! - `hurt <bot>`: kills a bot (offline), `shot <file>`, `log <text>`, `exit`
use crate::{
    combat::Bot,
    editor::Act,
    game::*,
    player::{FEET_OFFSET, Player},
    ui::{Action, Actions},
    weapons::Arsenal,
};
use bevy::prelude::*;

type Foe = (usize, Vec3, f32, usize, u8, f32);
#[derive(Default)]
pub struct Run {
    lines: Vec<(f32, String)>,
    start: Option<String>,
    read: bool,
    since: f32,
    begun: bool,
    foes: Vec<Foe>,
}

pub fn active() -> bool {
    std::env::var("FIVEPLAY_TEST_SCRIPT").is_ok()
}

/// Presses the script's keys, before anything reads the keyboard.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn play(
    mut commands: Commands,
    time: Res<Time>,
    mut run: Local<Run>,
    mut session: ResMut<Session>,
    mut actions: ResMut<Actions>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    (mut arsenal, mut editor): (ResMut<Arsenal>, ResMut<crate::editor::Editor>),
    mut player: Single<(&mut Player, &mut Transform), Without<Bot>>,
    mut bots: Query<(&mut Bot, &Transform)>,
    mut net: ResMut<crate::net::Net>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if !run.read {
        run.read = true;
        let file = std::env::var("FIVEPLAY_TEST_SCRIPT").unwrap_or_default();
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        run.start = lines.next().map(str::to_string);
        run.lines = lines
            .filter_map(|l| {
                let (t, what) = l.split_once(' ')?;
                Some((t.parse().ok()?, what.to_string()))
            })
            .collect();
    }
    let t = time.elapsed_secs();
    if t > 170. {
        error!("script: took too long");
        exit.write(AppExit::error());
    }
    if session.screen == Screen::Menu
        && t > 2.
        && let Some(start) = run.start.take()
    {
        run.begun |= start == "menu";
        let mut words = start.split_whitespace().skip(1);
        if start.starts_with("start") {
            let mode = match words.next() {
                Some("range" | "tutorial") => Mode::Range,
                key => key.and_then(Mode::from_key).unwrap_or_default(),
            };
            session.mode = mode;
            if let Some(map) = words.next().and_then(Map::from_key) {
                session.map = map;
            }
            session.weather = words
                .next()
                .and_then(fiveplay_net::sky::from_key)
                .or(Some(fiveplay_net::sky::USUAL));
            session.map = map_for(session.mode, session.map);
            actions.0.push(if start.contains("tutorial") {
                Action::Tutorial
            } else if mode == Mode::Range {
                Action::Practice
            } else {
                Action::Launch
            });
        }
    }
    run.begun |= session.screen == Screen::Playing;
    if !run.begun || session.screen == Screen::Loading {
        return;
    }
    // As slowly as the game itself runs on a machine without a graphics card.
    run.since += time.delta_secs().min(0.05);
    while run.lines.first().is_some_and(|l| l.0 <= run.since) {
        let (at, line) = run.lines.remove(0);
        let waiting = match line.as_str() {
            "results" => session.screen != Screen::Results,
            "vote" => session.screen != Screen::Vote,
            "playing" => session.screen != Screen::Playing,
            _ => false,
        };
        if waiting {
            run.lines.insert(0, (at, line));
            run.since = at;
            break;
        }
        let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
        let numbers: Vec<f32> = rest
            .split_whitespace()
            .filter_map(|w| w.parse().ok())
            .collect();
        let n = |i: usize| numbers.get(i).copied().unwrap_or(0.);
        let key = crate::controls::key_from_id(rest).or(match rest {
            "Digit8" => Some(KeyCode::Digit8),
            "Digit1" => Some(KeyCode::Digit1),
            "Escape" => Some(KeyCode::Escape),
            _ => None,
        });
        match what {
            "press" => keys.press(key.expect("a key")),
            "release" => keys.release(key.expect("a key")),
            "fire" => mouse.press(MouseButton::Left),
            "unfire" => mouse.release(MouseButton::Left),
            "aim" => mouse.press(MouseButton::Right),
            "unaim" => mouse.release(MouseButton::Right),
            "at" => {
                player.1.translation = Vec3::new(n(0), n(1) + FEET_OFFSET + 0.03, n(2));
                player.0.velocity = Vec3::ZERO;
                player.0.yaw = n(3).to_radians();
                player.0.pitch = n(4).to_radians();
            }
            "look" => {
                player.0.yaw = n(0).to_radians();
                player.0.pitch = n(1).to_radians();
            }
            "track" => {
                let me = player.1.translation;
                let near = bots
                    .iter()
                    .filter(|(b, _)| b.health > 0.)
                    .map(|(_, t)| t.translation + Vec3::Y * 1.2 - (me + Vec3::Y * 0.7))
                    .min_by(|a, b| a.length().total_cmp(&b.length()));
                if let Some(d) = near {
                    player.0.yaw = (-d.x).atan2(-d.z);
                    player.0.pitch = d.y.atan2(d.xz().length());
                }
            }
            "weapon" => {
                arsenal.promote(n(0) as usize);
            }
            "foe" => {
                let at = Vec3::new(n(1), n(2), n(3));
                run.foes.retain(|f| f.0 != n(0) as usize);
                run.foes.push((
                    n(0) as usize,
                    at,
                    n(4).to_radians(),
                    n(5) as usize,
                    n(6) as u8,
                    n(7),
                ));
            }
            "hurt" => {
                for (mut bot, _) in &mut bots {
                    if bot.index == n(0) as usize {
                        bot.hurt(500., 0);
                    }
                }
            }
            "shot" => {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(rest.to_string()));
            }
            "log" => {
                let health: Vec<i32> = bots.iter().map(|(b, _)| b.health as i32).collect();
                info!(
                    "script {rest}: at {:.1} vel {:.1} wall {} hook {} hold {} hp {:.0} ammo {}/{} kills {} bots {health:?}",
                    player.1.translation,
                    player.0.velocity,
                    player.0.wall.is_some(),
                    player.0.hook.is_some(),
                    player.0.hook_hold,
                    player.0.health,
                    arsenal.ammo[arsenal.selected],
                    arsenal.reserve[arsenal.selected],
                    session.kills,
                );
            }
            "results" | "vote" | "playing" => {}
            "go" => {
                editor.go = Some((Vec3::new(n(0), n(1), n(2)), n(5) as usize));
                editor.view = (n(3).to_radians(), n(4).to_radians());
            }
            "end" => session.remaining = 0.,
            "fall" => net.queue(fiveplay_net::ClientMsg::Fall),
            "click" => match rest {
                "play" => actions.0.push(Action::Play),
                "best" => actions.0.push(Action::WatchBest),
                "save" => actions.0.push(Action::SaveReplay),
                "eyes" => actions.0.push(Action::ReplayEyes),
                "back" => actions.0.push(Action::Back),
                "profile" => actions.0.push(Action::Profile),
                "replays" => actions.0.push(Action::Replays),
                "replay" => actions.0.push(Action::WatchReplay(0)),
                "maps" => actions.0.push(Action::Editor(Act::List)),
                "new" => actions.0.push(Action::Editor(Act::New)),
                "copy" => actions.0.push(Action::Editor(Act::CopyDraft)),
                "paste" => actions.0.push(Action::Editor(Act::Paste)),
                "build" => actions.0.push(Action::Editor(Act::Build)),
                "look" => actions.0.push(Action::Editor(Act::Theme(true))),
                "try" => actions.0.push(Action::Editor(Act::Test)),
                "leave" => actions.0.push(Action::Editor(Act::Leave)),
                "third" => actions.0.push(Action::Vote(2)),
                "suggest" => actions.0.push(Action::Editor(Act::Offer(0))),
                other => error!("script: cannot click {other:?}"),
            },
            "exit" => {
                exit.write(AppExit::Success);
            }
            other => error!("script: what is {other:?}?"),
        }
    }
    // Shown posed: written again after the bots have moved (`pose`).
    commands.insert_resource(Posed(run.foes.clone()));
}

#[derive(Resource, Default)]
pub struct Posed(Vec<Foe>);
pub fn pose(
    posed: Option<Res<Posed>>,
    session: Res<Session>,
    mut bots: Query<(&mut Bot, &mut Transform)>,
) {
    let Some(posed) = posed.filter(|_| session.screen == Screen::Playing) else {
        return;
    };
    for (mut bot, mut tr) in &mut bots {
        let Some(&(_, at, yaw, weapon, doing, speed)) = posed.0.iter().find(|f| f.0 == bot.index)
        else {
            continue;
        };
        if bot.health <= 0. {
            continue;
        }
        tr.translation = at;
        tr.rotation = Quat::from_rotation_y(yaw);
        bot.yaw = yaw;
        bot.weapon = weapon;
        bot.pose = doing;
        bot.cooldown = 9.;
        bot.velocity = Vec3::new(speed, 0., 0.);
    }
}
