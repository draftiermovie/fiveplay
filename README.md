<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="packaging/banner.png">
    <img src="packaging/banner-light.png" alt="FivePlay" width="560">
  </picture>
</p>

<p align="center">A fast arena shooter against bots or online. <a href="https://github.com/draftiermovie/fiveplay/releases/latest">Download</a> for Windows, macOS and Linux (also Chromebooks), or <a href="https://draftiermovie.github.io/fiveplay/">play in the browser</a>.</p>

A Rust FPS project using Bevy 0.20.1 and Avian3D 0.8.0.

## Development stages

1. **Foundation / current delivery** — modular application, measured loading, main menu, procedural arena, collision controller, five configurable weapons, initial combat loop and bot targets. Compile and establish a runnable baseline.
2. **Competitive gameplay** — proper FFA standings per combatant; autonomous bot-versus-bot fights and team cooperation; reliable spawn selection; capsule-based damage volumes; fixed-tick simulation; regression coverage for movement, reloads and match reset.
3. **Presentation** — unique authored weapon meshes, rigged reload and firing animation, spatial audio, final music, centered loading branding and fades, scalable menu layouts, settings persistence and key rebinding.
4. **Performance and multiplayer** — profile 1080p/1440p/4K on named hardware, quality presets and frame-time instrumentation; authoritative server, prediction, reconciliation, lag compensation and anti-cheat boundaries.

This is a staged foundation, not a finished commercial shooter. Online play uses a small dedicated server (see Multiplayer); there are no accounts. The Sentinel is the animated character used for remote players and offline bots. The Loadout screen shows a live 3D view of yours. Crouching and sliding lower the collision capsule. Try the low passages in Sector 05. Release crouch to stand when there is enough overhead clearance. No 60 FPS claim is made before hardware profiling.

## Run

Install a current stable Rust toolchain and Visual Studio C++ build tools, then run from this directory:

```powershell
cargo run --release
```

The first compile builds Bevy and its graphics stack and can take several minutes. Assets are compiled into the executable, so it runs without the `assets` folder; set `FIVEPLAY_ASSETS=disk` to load them from `assets/` instead while editing them. Requires a graphics driver compatible with Bevy's current wgpu backend.

```powershell
cargo check --locked
cargo test --locked
cargo fmt --check
```

The build workflow runs the same checks (formatting and the game, server and protocol tests) on every push and pull request, plus an online smoke test (`bash tools/online-smoke.sh`, which also runs locally): a real server with a bot and two headless game clients that must join, see each other, chat and land a kill. A release is only published when all of it passes. A protocol test also guards released games: it fingerprints the wire layout of every message, so changing how a message is written without bumping the protocol version fails the build.

**Crash log:** if the game crashes, the error, where it happened and a backtrace are written to `crash.log` next to the save file (the Windows build has no console); the next start moves it to `crash-last.log` and the main menu says where it is, so it can be sent in.

**Settings for slower PCs:** Settings has **QUALITY** (Low: no shadows and no anti-aliasing; Medium: shadows and 2x anti-aliasing; High: sharper 4096 px shadows and 4x anti-aliasing) **RENDER SCALE** (50–100%: the 3D view is drawn at that fraction of the window's resolution and stretched to fill it, while menus and text stay sharp; 70% is about half the work, the biggest gain on slow graphics) and **FPS LIMIT** (Off, 30, 60, 120, 144), which saves power and heat and keeps frame times even. All are saved. On the first start the game sets them from the graphics it finds: software rendering gets Low, 50% and 60 FPS; OpenGL or a virtual GPU (a Chromebook's Linux, a virtual machine) Low, 70% and 60 FPS; integrated graphics Medium, 100% and 60 FPS; other graphics cards High, 100% and no limit.

**Accessibility and HUD:** **TEAM COLOURS** switches team colours for colour-blind players: Standard (blue and red), Red-green safe (blue and orange, for protanopia and deuteranopia), Blue-yellow safe (teal and crimson, for tritanopia) and Bright and dark (deep blue and pale yellow, for seeing no colours at all). All but Standard also put a mark before names: a dot for your team, a diamond for the others. On the minimap your team is always round and enemies are diamonds. **TEXT SIZE** makes the small text in menus and matches 20% or 40% bigger. The setting recolours soldiers, name tags, the scoreboard, the minimap, flags, dog tags and tracers. **MINIMAP** shows a north-up plan of the arena in the top-right corner: walls and cover, you as an arrow, your teammates, and enemies only while you can see them. **HEADSHOT DING** plays a bright bell on headshots (off: the normal hit sound). All are saved.

### Single-file exe for players

```powershell
./tools/build-exe.ps1 -Server play.example.com
```

This produces `dist/FivePlay.exe`: everything (models, audio, UI images) is inside, and the C runtime is linked statically, so players need nothing but that one file on a 64-bit Windows PC with a DirectX 12/Vulkan-capable GPU. `-Server` is optional and pre-fills the server address for **PLAY ONLINE**; without it players type the address once (it is saved). The release build has no console window. It uses its own `target/dist` folder, so the first run compiles Bevy again (roughly 25–30 minutes); later runs take seconds.

**Updates:** at start-up the game asks GitHub whether a newer release exists (in the background; nothing happens offline) and shows its own version under the title. When there is one, the main menu shows an update button. On Windows it downloads the new version, checks it against the SHA-256 GitHub publishes for the file and installs it: the single-file `FivePlay.exe` replaces itself and restarts; an MSI install downloads the new `FivePlay.msi` and opens it, which upgrades in place. A failed or corrupted download leaves the game as it was and offers the download page instead. On macOS and Linux the button opens the release page. Downloads use the system's `curl` (built into Windows 10 and later). Set `FIVEPLAY_NO_UPDATE_CHECK=1` to turn the check off.

**Release notes** are written by `tools/release-notes.sh` from the commit messages since the previous release (grouped by `feat:` / `fix:` / other), followed by a guide to which file to download.

**Downloads:** each [GitHub release](https://github.com/draftiermovie/fiveplay/releases) has `FivePlay.exe` (the single file above), `FivePlay.msi`, a macOS `.dmg` and Linux AppImage, `.deb`, `.rpm`, `.apk` and `.xbps` packages for Intel/AMD (x86_64, amd64) and ARM (aarch64, arm64; ARM Chromebooks). The MSI is a setup wizard: choose where to install and whether to add a desktop shortcut, and tick "Launch FivePlay" at the end; it adds a Start menu shortcut, shows the game's icon and links in Apps & Features (where Modify adds or removes the desktop shortcut), and a newer MSI upgrades an older install in place. The icon, the installer artwork and the exe's version details come from `packaging/icon.png`: after changing it run `python tools/make_icons.py` (needs Pillow) to rebuild `packaging/windows/fiveplay.ico`, `banner.bmp` and `dialog.bmp`.

All sounds are original and made by `python tools/generate_audio.py`: guns, reloads, footsteps, jumps, hits, grenades and the menu music. The crosshairs are drawn by `python tools/make_crosshairs.py` (needs Pillow).

### Linux

From this directory run:

```bash
bash tools/build-linux.sh
./dist/fiveplay/run.sh
```

The script installs the system libraries Bevy needs (apt, dnf, pacman or zypper; it asks for your sudo password), installs or updates Rust 1.97.1+ through rustup, compiles a release build and packages it with its assets in `dist/fiveplay`. That folder is self-contained and can be copied anywhere. The first compile takes roughly 20–40 minutes. Settings and stats are saved to `~/.local/share/fiveplay/save.cfg`.

### Browser version

**Play in the browser:** https://draftiermovie.github.io/fiveplay/ (Chrome, Edge, Firefox or Safari with WebGL 2; also on school Chromebooks where Linux apps are blocked). It is the same game against bots, on every map and mode; settings, loadout and stats are kept in the browser's storage. Online play needs the downloaded game for now (a browser cannot send the game's UDP packets). Click into the game to aim with the mouse; Esc releases the mouse and pauses. Crouch is on **C** here, not Ctrl, because Ctrl+W closes the browser tab and no page can stop that; keys are rebound in Settings > Controls as in the downloaded game. The first load downloads about 14 MB.

Each release publishes it to GitHub Pages (the repository's **Settings > Pages > Source** must be **GitHub Actions**). To build it yourself: `rustup target add wasm32-unknown-unknown`, `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock> --locked`, then `bash tools/build-web.sh` and serve `dist/web` with any web server, e.g. `python3 -m http.server -d dist/web 8000`.

### Linux packages

Every [release](https://github.com/draftiermovie/fiveplay/releases/latest) has a package for these distributions, for normal PCs and (except Arch) for ARM. FivePlay then appears in the application menu and runs as `fiveplay`. GitHub installs each one on a clean copy of its distribution and plays it before a release goes out (`packaging/test-install.sh`).

| Distribution | Install |
| --- | --- |
| Debian 12+, Ubuntu 22.04+, Mint | `sudo apt install ./fiveplay_*_amd64.deb` (ARM: `arm64`) |
| Fedora | `sudo dnf install ./fiveplay-*.x86_64.rpm` (ARM: `aarch64`) |
| openSUSE Tumbleweed, Leap 16 | `sudo zypper install --allow-unsigned-rpm ./fiveplay-*.x86_64.rpm` |
| Alpine 3.22+ | `sudo apk add --allow-untrusted ./fiveplay-*-alpine-x86_64.apk` |
| Void (glibc) | in the download folder: `xbps-rindex -a fiveplay-*.xbps`, then `sudo xbps-install --repository=$PWD fiveplay` |
| NixOS, or Nix anywhere | `nix run github:draftiermovie/fiveplay` (see below) |
| Any other with glibc 2.35+ | the AppImage: `chmod +x FivePlay-x86_64.AppImage`, then run it |

They need a Vulkan driver, which most desktops have; otherwise install Mesa's (`mesa-vulkan-drivers` on Debian and Fedora, `mesa-vulkan-ati` or `mesa-vulkan-intel` on Alpine, `mesa-vulkan-radeon` or `mesa-vulkan-intel` on Void).

**Nix:** `flake.nix` builds the game from source, so the first `nix run` takes a while (20 minutes or more); later starts are immediate. `nix profile install github:draftiermovie/fiveplay` keeps it installed, and `nix develop` opens a shell with everything to work on the game. If flakes are off, add `--extra-experimental-features 'nix-command flakes'`. On a distribution other than NixOS, Nix programs may not find your graphics driver; use that distribution's package instead.

### Arch Linux

Download `fiveplay-bin-<version>-1-x86_64.pkg.tar.zst` from the [latest release](https://github.com/draftiermovie/fiveplay/releases/latest) and install it with `sudo pacman -U fiveplay-bin-*.pkg.tar.zst`; FivePlay then appears in the application menu and runs as `fiveplay`. It needs a Vulkan driver (`vulkan-radeon`, `vulkan-intel`, `nvidia-utils`, or Mesa's `vulkan-swrast` without a GPU). On ARM (Arch Linux ARM), or to build the package yourself, run `makepkg -si` in `packaging/arch/` (it uses the release's `.deb` for x86_64 or aarch64); the same `PKGBUILD` can be published on the AUR as `fiveplay-bin`. The AppImage also runs on Arch.

### Chromebook

The easiest way is the [browser version](https://draftiermovie.github.io/fiveplay/) above, which works on any Chromebook. The full game, with online play, runs through ChromeOS's Linux development environment (school and work Chromebooks often have it turned off by the administrator; then use the browser version):

1. Turn on Linux: **Settings > About ChromeOS > Developers > Linux development environment > Set up** (older ChromeOS: **Settings > Advanced > Developers**).
2. Find out the processor type: open the **Terminal** app and run `dpkg --print-architecture`. `amd64` means Intel or AMD, `arm64` means ARM (MediaTek, Snapdragon, Kompanio).
3. Download the matching package from the [latest release](https://github.com/draftiermovie/fiveplay/releases/latest): `fiveplay_*_amd64.deb` or `fiveplay_*_arm64.deb`.
4. In the **Files** app, move it to **Linux files**, double-click it and choose **Install**. FivePlay then appears in the launcher under **Linux apps**.

On the first start the game sets graphics quality, render scale and FPS limit from the GPU it finds (Low, 70% and 60 FPS when ChromeOS gives Linux only a virtual GPU or OpenGL; 50% without graphics acceleration). They can be changed in **Settings**. If the game is slow, lower **Render scale**, check that GPU acceleration for Linux is on (newer Chromebooks have it on; on some older ones it is `chrome://flags#crostini-gpu-support`), set **FPS limit** to 30 and play in a window. Clicking into the window captures the mouse for looking around; Esc releases it. Online play works as on any other computer; updates are installed by downloading the new `.deb` the same way.

## 3D models

Every model is made for FivePlay in [Blender](https://www.blender.org) by the Python scripts in `tools/blender`: the Sentinel with its animations (walking, running, crouching, sliding, jumping, climbing, wall running, gliding and falling), the zombies, the ten weapons and their attachments, the glider, the first-person arms, knife, grenades, supply boxes, the drone and the pieces the maps are built from.

![Some of the models](docs/models.png)

- `kit.py`: the modelling helpers and every material's colour. Materials with the same name are shared by all models in the game; weapon skins repaint the one called `paint`, and `team` takes the player's colour.
- `guns.py`, `scenery.py`, `sentinel.py`, `zombie.py`, `glacier.py`, `downtown.py`, `metro.py`, `haven.py`: the models themselves, in metres.
- `build.py`: writes `assets/models/*.glb`, and `art/*.blend` for looking at and trying things in Blender.
- `render.py`: renders pictures of the models.

```sh
blender --background --python tools/blender/build.py
# or, without installing Blender:
pip install bpy && python tools/blender/build.py
```

The models are embedded when the game is built, so rebuild it afterwards, or run with `FIVEPLAY_ASSETS=disk`. A model changed by hand in Blender can also be exported straight over its `.glb` (glTF Binary, +Y up); running `build.py` again overwrites it. Pieces that stand for a collision box must keep the size in `src/models.rs`.

## Interface

The interface (v0.13) is flat and dark with the logo's purple as the accent: a main menu with Singleplayer (mode and map picked right there), a Multiplayer panel (name, server address, server browser, Play Online) and a large preview of the chosen map; settings as rows of sliders, ‹ › selectors and ON / OFF toggles; and a HUD with the match bar at the top centre, an HP bar that turns red below 30, weapon slots and ammo at the bottom. Text uses [JetBrains Mono](https://www.jetbrains.com/lp/mono/) and headings [Montserrat](https://github.com/JulietaUla/Montserrat), both under the SIL Open Font License (`assets/fonts/`, licences included).

## Controls

Defaults below. Everything except mouse, weapon keys and Escape can be rebound under **Settings → Controls**: click an action, then press a key (Escape cancels; a key already in use swaps with the other action).

| Action | Keyboard / mouse | Xbox | PlayStation |
| --- | --- | --- | --- |
| Move | WASD | Left stick | Left stick |
| Look | Mouse | Right stick | Right stick |
| Sprint | Left Shift | LS click (toggle) | L3 (toggle) |
| Jump | Space | A | Cross |
| Crouch / sprint slide | Left Ctrl | B | Circle |
| Fire / aim | Left / right mouse | RT / LT | R2 / L2 |
| Reload | R | X | Square |
| Select weapon | 1–9, 0 / wheel | LB / RB / Y | L1 / R1 / Triangle |
| Knife | V | RS click | R3 |
| Scoreboard (hold) | Tab | View | Share |
| Frag / smoke / flashbang | G / H / F | D-pad up / down / left | D-pad up / down / left |
| Climb a ledge | Hold forward + Space | Hold forward + A | Hold forward + Cross |
| Grappling hook | Q | D-pad right | D-pad right |
| Run along a wall | Jump beside it, hold forward | Jump beside it | Jump beside it |
| Pause / back | Escape | Menu / B | Options / Circle |

### Controllers

Xbox, PlayStation (DualShock 4, DualSense), Nintendo Switch Pro and most generic controllers work through Bevy's gilrs backend (Windows.Gaming.Input on Windows, evdev on Linux); just plug in or pair. The game detects the controller type and shows matching button names (Nintendo pads use their own A/B/X/Y lettering), announces connects and disconnects, and switches on-screen prompts to whichever input you used last. Menus are fully navigable: D-pad or left stick to move, A/Cross to select, B/Circle to go back, left/right to adjust sliders. Looking uses a dead zone and a quadratic response curve, halves while aiming, and has light aim assist (slower turning over an enemy). Firing and taking hits rumble the controller. Settings has a **Touch + controller** look speed slider and **Invert Y (controller)**; the Controls screen lists the full controller layout. If a controller is not detected on Windows, Steam's controller support or DS4Windows can present it as an Xbox controller.


**Weapons:** seven guns: assault rifle, SMG, sniper, shotgun, sidearm, the TITAN machine gun (80 rounds, slow to reload, slows you down) and the TRIDENT burst rifle (three rounds per click). Every gun kicks the same way every time, so its recoil pattern can be learned; the **Loadout** draws it. Each gun takes one attachment there: a **scope** (stronger zoom, tighter aimed shots, slower to raise), a **silencer** (quiet, less recoil, off enemy minimaps, 25% less range) or an **extended magazine** (half as many rounds again, slower reload). An enemy who fires without a silencer within 22 m shows on your minimap for a second.

**Crossbow, grenade launcher and riot shield** are weapons 8, 9 and 0. The crossbow's bolts fly and drop, and make no noise. The launcher's shells go off against whatever they hit. The shield stops everything from the front, slows you down, and can shove whoever stands close.

**Knife:** V swings it, even during a reload: two hits from the front, one from behind. In Gun Game knife kills count too.

**Climbing:** jump at a wall while moving forward and hold jump to pull yourself up onto anything up to 2.3 m above your feet that has room to stand.

**Wall running:** jump next to a wall with some speed and keep moving forward to run along it for up to 1.4 seconds; jump again to leap off. The same wall only works once until you touch the ground.

**Grappling hook:** Q shoots it at what the crosshair is on, up to 32 m away, and pulls you there. Jump or press Q again to let go early. It needs 6 seconds in between.

**Replays:** after a match, **WATCH** shows your best kill again, from outside or through your own eyes, and **SAVE REPLAY** keeps it under **Profile → Replays**.

**Map editor:** **MAP EDITOR** on the main menu lets you build your own arena from walls, crates and more, in one of several looks, and play it against bots in any mode but battle royale. A map can be copied as a code (`FPMAP-...`) to give to someone else, who pastes it in the same place. Online, **SUGGEST A MAP** in the pause menu puts one of your maps in the server's next vote.

**Weather and time of day:** every outdoor map also comes with rain (a snowstorm on Glacier), fog, and at night, or by day where it is usually dark. **WEATHER** on the main menu picks one, or a random one each match; online the server picks it for everyone. Bots see no further in it than people do, and name tags and the minimap do not show enemies the fog hides.

**Killstreaks:** kills in one life earn rewards that start by themselves: 3 for a **radar scan** (every enemy on the minimap for 10 s, shared with your team), 5 for a **resupply** (full health, grenades and reserve ammo) and 7 for **armour** (half damage for 15 s). Bots earn them too.

**Weapon skins:** kills in matches unlock colours for your guns: Forest (25), Desert (75), Arctic (150), Crimson (300), Cobalt (500), Neon (750) and Gold (1000). Pick one per gun in the **Loadout**. Only you see them.

**Armour and helmets:** your Sentinel has skins too. Kills unlock armour paint: Desert (50), Forest (100), Arctic (200), Midnight (400), Neon (600), Carbon (900) and Gold (1250). Wins unlock helmets: Recon (3), Heavy (10) and Commander (25). Pick them in the **Loadout**, which shows your soldier in 3D. Everyone sees them online; the glowing stripes keep the team's colour.

**Sound tells you where:** gunfire, knives, grenades and footsteps come from their own direction, left or right, and fade with distance. Enemies' footsteps carry up to 24 m, teammates' are softer, and someone who crouches makes none.

**Tutorial:** **TUTORIAL** on the main menu teaches the game in twelve short steps: walking, sprinting, jumping, climbing, sliding, wall running and wall jumping, the grappling hook, shooting, headshots, reloading and grenades. It names the keys, controller or touch buttons you use, and a step can be skipped from the pause menu.

**Practice range:** **PRACTICE RANGE** on the main menu puts you in front of targets at 8 to 45 m (the one at 20 m walks) with endless ammo. A panel draws your gun's recoil pattern and your own shots over it, so you can see how well you pull against it. Nothing there counts for your stats or skins.

**Languages:** English, Dutch, German, French, Spanish, Italian, Portuguese, Polish, Turkish, Russian and Ukrainian under **Settings → Language**. The texts are in `assets/lang/strings.txt`, one line each; a missing one shows in English.

**Grenades:** every life starts with 2 frags, 1 smoke and 1 flashbang (shown next to the ammo). Frags bounce off floors, cover and walls and go off after 2.2 s: full damage within 1.5 m, nothing beyond 6 m, only to those in sight of the blast; teammates are safe and your own frag hurts you at half strength. A smoke grenade becomes a cloud for 14 s that hides players from bots, name tags and the minimap. A flashbang goes off after 1.5 s and blinds everyone within 20 m who can see it, bots included, for up to 3.5 s; turning away saves most of your sight, and teammates are spared. Bots throw frags too. Online the server flies every grenade, so everyone sees the same throw.

**Touch:** on a tablet or touch screen (including the browser version), touch the screen during a match and touch controls appear: a stick wherever your left thumb lands (it follows your thumb; push it all the way to sprint), drag on the right or on FIRE or AIM to look (slowly to aim finely, quickly to turn around), and buttons for fire, aim, jump, slide, reload, weapon, frag, smoke, flashbang, knife and pause. Pressing any key hides them again. Menus work by tapping. Tap AIM to aim down the sights and again to stop. The view stays with an enemy near the crosshair while you move, and you walk slower while firing. TOUCH + CONTROLLER in Settings sets how fast you look. Menus scroll with a finger. On a phone, play with it held sideways. **Settings > Controls > TOUCH BUTTONS** lets you drag every button and the stick where you want them, make each one smaller or bigger (60% to 200%), and mirror everything to play left-handed; the stick then works on the right side.
## Match vote

PLAY (and PLAY AGAIN) opens a vote between three map + mode options, each shown as a card with a screenshot of the map and its name and mode on top. You have 5 seconds: click a card, press 1-3, or use a controller. The six bots vote at random moments. Votes stay hidden until everyone has voted (or time runs out); then each card shows who picked it with small icons in its bottom-left corner (YOU, and each bot's number in its colour), the winner is outlined in gold, and ties are settled at random. The screen fades to black showing the winning map and mode, loads it, and fades into the match. Each of the three maps is one option, each with a different mode. The card images live in `assets/ui/maps/`.

## Multiplayer

**Playing:** on the main menu click **SERVER /** and type the server's address (`host` or `host:port`; the default port is 7777), press Enter, then **PLAY ONLINE**. You can also paste it: Ctrl+V (Cmd+V on a Mac) anywhere on the main menu replaces the address with the clipboard's (a pasted `udp://host:port/...` link is cut down to `host:port`); paste works in the name and chat fields too. `FivePlay.exe --connect host[:port]` joins directly. **SERVER BROWSER** lists servers with their name, map, mode, players (and bots) and ping, refreshed every 10 seconds; click one to join. It shows the servers you joined before, the server built into this copy of the game, the address on the menu, and the public list in this repository's `servers.txt` (downloaded from GitHub when the browser opens: add a `host[:port]` line there to list a server for everyone, no release needed). Each server is asked over its game port, so it needs nothing else open; full servers and other versions show greyed out. Click **NAME /** to choose the name other players see (letters, digits, spaces, `-` and `_`, up to 14 characters; Enter to finish). It defaults to your computer's user name and is saved. During an online match press **T** (or Enter) to chat with everyone on the server: type, Enter sends, Escape cancels; messages appear bottom left for 12 seconds. The server cleans messages (printable text, up to 80 characters) and limits each player to a short burst, then one message every 1.5 seconds. Up to six players per server, in every mode (Free For All, Team Deathmatch, Gun Game, Capture the Flag, King of the Hill, Kill Confirmed and Zombies), with five-minute matches (Zombies goes by waves instead). While anyone is playing, server bots fill the match up to four combatants (`FIVEPLAY_BOTS`); each person who joins takes a bot's place, and the bots leave with the last person. They show as `BOT VIPER`, `BOT NOVA` and so on. After each match's results (10 seconds) everyone votes on the next one, on the same three-card screen as offline (each map once, each with a different mode; 12 seconds, closing early once everyone has voted). Each card shows the first letters of the names of the players who picked it once the winner is revealed; ties are settled at random. Your own team always shows as Blue. Leaving to the main menu disconnects.

**How it works:** a dedicated server (`server/`, plain Rust with no dependencies besides the shared protocol crate `net/`) talks to clients over UDP. Clients move their own player and report hits; the server owns health, kills, deaths, team scores, the clock, spawn points and respawns, and checks every reported hit (both alive, enemies, within weapon range, within the weapon's fire rate) before applying damage. Remote players appear as the soldier avatars the bots normally use, with name and health plates, and their shots show as tracers. Server bots run on the server itself: it has no physics world, so they walk a 1 m navigation grid built from the cover geometry the client and server share (`net/src/arena.rs`), see through the same boxes, and fight and play the objectives like the offline bots (fire at the nearest enemy they can see, hit by chance, go for flags, the hill and tags; hurt bots grab medkits). The objective modes are also run by the server: flags (taking, dropping, returning, capturing), the hill and Kill Confirmed tags, with each event announced to everyone in the kill feed. Supply boxes are run by the server: it checks you are standing at a box that is there before handing it over, so two players cannot both take one. A client of a different protocol version is told to update (0.10 introduced protocol 7 for the server browser and lag-compensated hits, so older games and servers cannot join 0.10 ones).

**Rejoining:** if your connection drops mid-match, the game reconnects by itself (the menu shows `CONNECTION LOST / REJOINING` with a countdown) and the server holds your place for 30 seconds: a bot plays it meanwhile, under your name. When you are back you have the same place, team, kills and deaths. Each copy of the game sends a random token when it joins, so this works even if you come back from a new address (a phone hotspot, a router restart). Leaving on purpose frees your place at once.

**Smooth movement and fair hits:** other players are shown 0.1 s in the past, moving smoothly between the server's snapshots (a late or lost packet is bridged, a respawn is a jump), instead of gliding after the newest one. Each reported hit says which moment the shooter was seeing; the server keeps the last half second of everyone's positions and checks the hit against where the victim was then (lag compensation): within the weapon's range plus 1.5 m, and with some part of the victim (legs, chest or head) in sight of the shooter's eye past the map's cover. So what you hit on your screen counts, and shots through walls do not.

**Limits of this stage:** movement is client-authoritative and hits are client-reported, and the server checks both: how fast and how high players move, hook and glide, walls and the edge of the map, and for every hit the distance, the walls in between, where the shooter looks, the weapon's pace and its magazine (`server/src/guard.rs`). It cannot tell when a modified client shows enemies through walls or helps with aiming. Server bots cannot crouch through Sector 05's low passages, and they do not vote. Server and game must be the same version: a game from before Foundry and Gun Game is told to update.

### Hosting on Dokploy

1. Push this repository to a Git provider Dokploy can read.
2. In Dokploy create a **Compose** service from the repository, compose path `./docker-compose.yml`, and deploy. Only `net/` and `server/` are built (a minute or so; no Bevy, no GPU).
3. Open **UDP port 7777** in the host's firewall / cloud security group. Game traffic is UDP and goes straight to the container, not through Dokploy's HTTP proxy, so players connect to the server's IP or a DNS name pointing at it.
4. Optional: add a Dokploy **domain** for the `fiveplay` service on container port **8080** to get an HTTPS status page (JSON with map, mode, phase and players). The container's health check uses the same port.
5. Build the client with `./tools/build-exe.ps1 -Server your.domain.or.ip` and send players `dist/FivePlay.exe`.
6. **Updates are automatic.** Each time the container starts it downloads the newest release's server (`fiveplay-server-x86_64` or `-aarch64`, checked against GitHub's published SHA-256) and runs it. Every 10 minutes the server checks for a newer release; when there is one it restarts as soon as nobody is playing (or at the end of a match, if people have kept playing for half an hour), and Docker brings it back on the new release. Nothing to redeploy. If GitHub can't be reached it keeps the release it has. `FIVEPLAY_AUTO_UPDATE=0` turns this off (the server built from the repository then runs). A server from before V0.13 has no auto-update: deploy it once more to get it.

**Players can't join?**
- *"This server runs an older FivePlay"*: it updates itself within about 10 minutes once nobody is playing (step 6); a server from before V0.13 needs one more deploy.
- *"No response from …"*: the server is not running, the address or port is wrong, or UDP 7777 is not open in the firewall or cloud security group (step 3). The status page answering only shows the TCP side works.
- *"Your game is older than this server"*: the player updates the game (the main menu's update button, or the latest release).

Server settings (Dokploy **Environment** tab or `.env`):

| Variable | Default | Meaning |
| --- | --- | --- |
| `FIVEPLAY_NAME` | `FIVEPLAY SERVER` | Name shown in players' server browsers (letters, digits, spaces and `-_.!'#`, up to 24 characters) |
| `FIVEPLAY_BOTS` | `4` | Bots fill each match up to this many combatants while anyone plays; `0` for none |
| `FIVEPLAY_VOTE` | `1` | `1`: players vote on the next map and mode after each match; `0`: play `FIVEPLAY_ROTATION` in order |
| `FIVEPLAY_ROTATION` | `sector05:ffa,skyreach:tdm,foundry:gun,foundry:ffa,sector05:tdm,skyreach:gun` | Maps (`sector05`, `skyreach`, `foundry`, `timberline`, `glacier`, `downtown`, `metro`, or `custom1`, `custom2`, ... from `FIVEPLAY_MAPS`) and modes (`ffa`, `tdm`, `gun`, `ctf`, `koth`, `kc`, `zombies`) played in turn, and `haven:royale` for battle royale; with voting on, only the first match after the server starts comes from it |
| `FIVEPLAY_ANTICHEAT` | `kick` | `kick`: moves and shots the game does not allow are undone, and whoever keeps at it is out for 10 minutes; `correct`: only undone; `off`: no checks |
| `FIVEPLAY_WEATHER` | `random` | `random`: each match its own weather and time of day; or always `usual`, `rain`, `fog`, `night` or `day` (where the map has it) |
| `FIVEPLAY_MAPS` | | Codes of maps made in the map editor (`FPMAP-...`), separated by commas |
| `FIVEPLAY_PLAYER_MAPS` | `1` | `1`: players may suggest their own maps for the next vote |
| `FIVEPLAY_MATCH_SECONDS` | `300` | Match length (battle royale lasts until one is left) |
| `FIVEPLAY_MAX_PLAYERS` | `6` | 1–16; battle royale always has 16 places |
| `FIVEPLAY_THREADS` | `2` | Worker threads for parallel work (Rayon); never more than the CPU cores present |
| `FIVEPLAY_PORT` | `7777` | Published UDP port on the host |
| `FIVEPLAY_AUTO_UPDATE` | `1` | `1`: run the newest release and restart onto each new one; `0`: always run the server built from the repository |
| `FIVEPLAY_UPDATE_MINUTES` | `10` | How often the server checks for a new release |

Without Dokploy: `docker compose up -d --build`, or run the binary directly with `cargo run --release --manifest-path server/Cargo.toml` (it also runs on Windows).

**Testing locally:** start the server as above, then `./tools/run.ps1` and connect to `127.0.0.1`. For an unattended check, run two clients with `--smoke-test --connect 127.0.0.1` (one with `FIVEPLAY_TEST_SHOOT=1`): each joins, logs the players it sees, the shooter reports a hit, the victim dies and redeploys, and both save `online-preview.png` and exit.

## Modes and bots

- **Free For All**: every combatant (you and six bots) fights everyone else. First to 20 kills wins; you win only with sole first place.
- **Team Deathmatch**: Blue (you and three bots) against Red (three bots). First team to 30 kills wins.
- **Capture the Flag**: Blue's base is on the east side, Red's on the west, each marked by a glowing pad with the team flag. Walk over the enemy flag to take it and carry it to your own pad while your own flag is home. A carrier who dies drops the flag; a teammate touching it returns it, otherwise it returns on its own after 15 s. First to 3 captures wins.
- **King of the Hill**: hold the glowing zone in the arena centre (the raised hill on Skyreach, the furnace deck on Foundry). A team scores a point per second while only its players are inside; the zone turns blue, red, or yellow when contested. First to 100 wins.
- **Gun Game**: everyone against everyone, but you can't choose your weapon. You start with the assault rifle and move to the next weapon every 2 kills: assault rifle, SMG, burst rifle, shotgun, machine gun, sniper, sidearm. The 14th kill (the second with the sidearm) wins. Each new weapon comes with a full magazine, and you never run out of reserve ammo. Also played online; the server only accepts hits from the weapon your kill count allows.
- **Kill Confirmed**: Blue against Red. A kill doesn't score by itself: the victim drops a glowing tag in their team's colour. Run over an enemy tag to confirm the kill (a point for your team), or over a teammate's tag to deny it. Tags vanish after 30 s. First to 25 wins. Bots go for any tag within about 18 m.
- **Zombies**: everyone together (or you alone, offline) against 15 waves of the undead. They climb out of the ground at the edges of the arena, clamber over anything to reach you, and tear at you with their claws. **Walkers** are slow, **runners** (from wave 3, in orange hoods) are quick and frail, and **brutes** (every fifth wave, and more often later) are big, slow and hard to bring down; aim for the head. Each wave is larger and tougher, and grows with the number of players. The minimap shows every zombie. When the last one falls you have 10 seconds: health, grenades and spare ammo are refilled and dead teammates come back. Everyone dead at once is the end. Your best wave is kept on the Profile screen; zombies do not count as career kills.
- **Battle Royale**: sixteen fighters, one life, and the last one alive wins. Always on Haven, a 200 m island. Everyone drops by glider (crouch dives) with only a sidearm; guns, armour plates, medkits, grenades and ammunition lie in the houses and around the island, and walking over something takes it if it helps. A zone closes in step by step, and being outside it hurts more each time; the white circle on the minimap is where it ends up next, the purple one where it is now. Armour takes damage before your health does. There is no healing by itself and there are no killstreaks. It is made for online play: the server fills the empty places with bots, and whoever joins later takes over a bot that is still alive. Offline you play against 15 bots.

The vote picks the mode and map for each match. In the team modes you deploy on Blue's side and bots respawn on their own side. Objective bots play the objective: one defender per team guards its base, the others go for the enemy flag, escort their carrier, chase whoever has their own flag and return it when dropped; flag carriers and hill holders don't retreat to cover. In King of the Hill every bot pushes into the zone.

**Supply boxes** stand at six spots on every map but Haven: two medkits (green with a white cross, +50 health) and four ammo crates (orange, refill every weapon's reserve). Walk into one to take it; you only pick it up when it helps (hurt, or short of ammunition). A taken box comes back after 20 seconds. Bots grab medkits they pass while hurt. Boxes are in every mode but battle royale, offline and online.

**Hit feedback:** every hit ticks, a kill adds a chime, and the damage dealt floats up from where the shot landed (gold for headshots; shotgun pellets on one target add up into one number). Online the chime plays when the server confirms the kill.

Hold **Tab** during a match for the standings (with a **PING** column online: each person's round trip, `BOT` for bots and `AWAY` for a dropped player's held place); the kill feed (kills and flag events) sits top right. Matches last five minutes at most.

When you die the match keeps running. A short kill-cam turns towards your killer and shows their remaining health; then a chase camera follows a living combatant (your killer first, then teammates first in team modes). Switch with your left/right movement keys or the PREV/NEXT buttons. After a 3 s countdown, press Jump (Space) or click REDEPLOY. Escape pauses; Resume returns to spectating.

Bots use a navigation grid sampled from each map's colliders and A* pathfinding, so they path around cover, climb 1 m ledges and pull themselves up onto anything up to 2.3 m. Each bot targets the nearest enemy it has noticed, preferring whoever last shot it, then holds its own preferred range while strafing; now and then it takes nearby high ground. Close by it may charge with the knife. Below 40 health it retreats to a spot its attacker cannot see and heals. Bot shots can miss, more often at range and against moving targets, and leave tracers.

Every match deals the bots a mix of skills, like real players (`net/src/skill.rs`, the same offline and online): from hopeless (slow to react, narrow view, poor aim, forgets to take cover) to sharp (fast, sees and hears more, remembers where you went). Every bot also has bad moments: it daydreams, freezes or panics and shoots wide; the weak ones often, the good ones rarely. Offline redeploys and dedicated-server spawns prefer points out of enemy sight, then favour the spawn farthest from the nearest enemy among equally exposed points.

For an unattended AI check, `FIVEPLAY_SOAK=60 cargo run -- --smoke-test` keeps the Foundry match running for 60 s; add `FIVEPLAY_SMOKE_MODE=kc` (or `ffa`, `tdm`, `ctf`, `koth`, `gun`, `zombies`) to choose the mode (the player is a spectator in smoke tests), logging each bot's plan every five seconds and the final standings.

## Characters

Every combatant is a procedurally built soldier: articulated legs, armour, backpack, helmet with a glowing visor, and arms holding a rifle. Soldiers run with a walk cycle scaled to their speed, aim their upper body and head at their target, kick back when they fire and breathe while idle. Armour and visor use team colours (Red/Blue) in team modes and a distinct colour per bot in Free For All. In first person you see your own gloved hands and Blue cuffs on the weapon.

Shots are tested against hit areas matching the model: head (2.5× damage, headshot), chest and hips (1×) and legs (0.75×).

## Maps

Each match's map is chosen in the pre-match vote.

- **Sector 05**: the original enclosed concrete arena with pillar rows and central cover, dressed with station panels, deck plates and cargo containers. A power plant stands beyond the walls.
- **Skyreach**: an open grass arena with stone walls, a floating cliff rim and trees. A two-step central hill, cover, sniper perches and patrol drones fill the arena.
- **Foundry**: a container yard at dusk. A raised furnace deck in the middle (the hill), a 2 m gantry along each end wall reached by a 1 m step at either end, shipping containers (one stacked two high) and concrete pillars that break up long sightlines, smokestacks beyond the walls and warm work lights. The layout is mirrored, so neither side has an advantage.
- **Timberline**: a woodland clearing at golden hour. A two-step rock outcrop in the middle (the hill), a 1 m stone ridge along each end, pines, boulders and fallen logs for cover, ringed by cliffs and forest. Its layout lives in the shared `net` crate (`arena::timberline_blocks`), so the client draws exactly what the server's bots walk on and see through; like Foundry it is point-symmetric and keeps every spawn, base, supply box and the hill clear (checked by a test).
- **Glacier**: a polar station at night, under northern lights and light snow. A landing pad in the middle (the hill), station modules with warm windows whose roofs can be climbed from a crate, fuel tanks and blocks of ice for cover, ringed by the walls of a glacier. Its layout is `arena::glacier_blocks`, shared and tested like Timberline's.
- **Downtown**: a city crossroads at nightfall. A square with fountains in the middle (the hill), corner shops whose roofs can be climbed from the dumpster beside them, apartment blocks, parked buses and taxis, roadworks and neon signs, closed in by street fronts with a skyline behind them. Point-symmetric, from `arena::downtown_blocks`.
- **Metro**: the subway station under Downtown. Trains stand at an island platform (the hill), tracks run into dark tunnels, and the ticket halls beside them have offices to climb. It has a ceiling, so grenades bounce back down and the grappling hook has something to hold on to anywhere. Point-symmetric, from `arena::metro_blocks`.
- **Haven**: the battle royale island. A town on a crossroads, a container port, a forest, a farm and a radar station on a hill, with houses and barns to go into and climb. Its layout, colliders and loot spots are `net/src/haven.rs`.

The vote card images in `assets/ui/maps/` are captured from the menu camera: `FIVEPLAY_THUMBNAIL=foundry cargo run` saves `foundry-thumbnail.png` with the UI hidden and exits; scale it to 640x360.

Settings has sliders for mouse sensitivity, field of view and audio volume (drag, click the rail, or use the arrow keys), and toggles for fullscreen (borderless), shadows and the FPS counter, plus crosshair and 1080p/1440p/4K window size. Everything is saved. Settings is also reachable from the pause menu without leaving the match; Back or Escape returns to the pause menu. The FPS counter (top right, on by default) shows the smoothed frame rate and frame time: green at 60+ FPS, amber at 30+, red below. The selected resolution is requested from the window manager; desktop limits may affect its actual size. PLAY starts a five-minute match. Health regenerates after five seconds without damage. Bots respawn after three seconds; the player redeploys from the spectator screen after three seconds.

## Source map

- `game.rs`: session state, settings, pause and cursor capture.
- `gamepad.rs`: controller input, button names per controller type, menu navigation, rumble and connection notices.
- `controls.rs`: rebindable key bindings and the key names used on screen and in the save file.
- `world.rs`: map construction and switching (Sector 05, Skyreach, Foundry), static physics, lighting and menu camera.
- `models.rs`: loads the glTF models, flattens them to meshes and shares their materials.
- `player.rs`: acceleration, gravity, capsule sweeps, sprint, slide and aiming camera.
- `weapons.rs`: weapon definitions, ammo, reload, recoil, spread, wall-occluded hitscan and effects.
- `ai.rs`: navigation grid, A* pathfinding and bot behaviour (targeting, strafing, cover, high ground, shooting).
- `attachments.rs`, `streaks.rs`, `lang.rs`: weapon attachments, killstreaks and translations.
- `tutorial.rs`: the course on the practice range.
- `weather.rs`: rain, snowstorms, fog, night and day on the maps. Which maps have what, and how far bots see in it, is in `net/src/sky.rs`.
- `horde.rs`: zombie waves on the player's side (models, sounds, HUD, and running them offline). The rules, shared with the server, are in `net/src/horde.rs`, and the walking grid in `net/src/nav.rs`; `server/src/horde.rs` runs them online. `FIVEPLAY_TEST_WAVE=7:10` starts a smoke test 10 s into wave 7.
- `royale.rs`: battle royale on the player's side (gliders, loot, the zone and its lines on the HUD). The rules are in `net/src/royale.rs` and `net/src/haven.rs`, and `server/src/royale.rs` runs them; offline the game runs that same server code itself (`Net::host` in `net.rs`).
- `bolts.rs`, `hook.rs`, `replay.rs`, `editor.rs`: the crossbow's bolts, the grappling hook's rope, replays and the map editor (its maps are in `net/src/plan.rs`).
- `practice.rs`, `skins.rs`, `suits.rs`: the practice range, weapon skins, and the Sentinel's armour and helmets.
- `score.rs`: per-combatant standings, team scores, win conditions and the kill feed.
- `objective.rs`: Capture the Flag, King of the Hill and Kill Confirmed rules, bot objective goals and the flag/hill/tag visuals.
- `combat.rs`: bot state, soldier hit areas and effect cleanup.
- `vote.rs`: the pre-match vote (options, bot votes, reveal) and the fade transition into the match.
- `spectate.rs`: kill-cam and spectator camera while dead, redeploy countdown.
- `soldier.rs`: the Sentinel avatar, movement animation, first-person arms and team colours.
- `ui.rs`: menus, HUD, FPS counter, loadout, settings and measured loading display.
- `audio.rs`: generated shots and menu audio.
- `net.rs`: online play: connecting, server snapshots driving the remote avatars, standings and the local player's health, death and respawn. The socket lives in a task on the background runtime and talks to the game through two small bounded channels.
- `background.rs`: one lazily started, single-threaded Tokio runtime for client I/O (server address lookup, the UDP socket, save-file writes), so the game thread never waits on the network or disk. It uses one thread with a small stack plus at most one helper for blocking work, which exits when idle.
- `embedded.rs` + `build.rs`: compiles `assets/` into the executable.
- `net/`: the UDP wire protocol and the rules shared with the server (weapon numbers, hit zones, spawn points).
- `server/`: the dedicated server (match simulation in `game.rs`, sockets and status page in `main.rs`) and its Dockerfile; `docker-compose.yml` deploys it.

For a bounded graphical startup check, run `./tools/run.ps1 -SmokeTest`. It attempts menu, Sector 05, Skyreach and Foundry captures in the project root and exits automatically. This checks startup/rendering, not full gameplay or frame-rate targets.

## Validation

The locked dependency source check and three combat/reload unit tests pass on the development machine. The first optimized development test build took approximately 32 minutes; subsequent builds reuse dependencies. Graphics startup and hardware performance are separate checks.
