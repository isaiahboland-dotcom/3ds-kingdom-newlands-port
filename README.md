<p align="center">
  <img src="banner/banner.webp"
       alt="Kingdom: New Lands pixel art landscape"
       width="100%">
</p>

*Actual gameplay captured from the Rust reimplementation of Kingdom: New Lands. Not footage from the original PC release.*

# Kingdom: New Lands for Nintendo 3DS

<p align="center">
  <a href="https://github.com/isaiahboland-dotcom/3ds-kingdom-newlands-port/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/isaiahboland-dotcom/3ds-kingdom-newlands-port?label=release"></a>
  <a href="https://github.com/isaiahboland-dotcom/3ds-kingdom-newlands-port/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/isaiahboland-dotcom/3ds-kingdom-newlands-port/total"></a>
  <a href="https://github.com/isaiahboland-dotcom/3ds-kingdom-newlands-port/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/isaiahboland-dotcom/3ds-kingdom-newlands-port/ci.yml?branch=main&label=CI"></a>
  <img alt="Runs on Nintendo 3DS" src="https://img.shields.io/badge/runs%20on-Nintendo%203DS-informational">
  <img alt="Installer for Windows and Linux" src="https://img.shields.io/badge/installer-Windows%20%7C%20Linux-informational">
  <img alt="Minimum Rust version" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fisaiahboland-dotcom%2F3ds-kingdom-newlands-port%2Fmain%2FCargo.toml&query=%24.workspace.package%5B%27rust-version%27%5D&prefix=v&label=rust&color=orange">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/github/license/isaiahboland-dotcom/3ds-kingdom-newlands-port"></a>
</p>

An unofficial Rust reimplementation of **Kingdom: New Lands**, with a desktop backend for development and a Nintendo 3DS backend. You must supply your own PC copy of the game and convert its assets locally.

**What you need to play:** a 3DS that runs homebrew (the Homebrew Launcher for `.3dsx`, or custom firmware for `.cia`), your own PC copy of Kingdom: New Lands, and an SD card. For the quickest route, jump to [the installer package](#the-easy-way-the-installer-package).

Game files, decompiled C# references, extracted art, music, fonts, and level data are excluded from Git. The MIT license in [LICENSE](LICENSE) applies to this project's code; it does not grant rights to the original game or extracted material. Builds containing converted assets are for your own use and should not be uploaded to this repository or its releases.

This project is not affiliated with or endorsed by Raw Fury or Noio. Kingdom and its assets belong to their respective owners.

## Status

The project implements the core simulation, island progression, saves, shared screen rendering, desktop audio, and a 3DS backend with controls, SD saves, DSP audio, and stereoscopic rendering. It is a work in progress. The main open work is lighting, especially at night and around torches and the campfire, plus minor bugs and glitches and optimizations for a smoother experience on the Old 3DS. See [deviations](docs/deviations.md), [systems](docs/systems.md), and [performance notes](docs/perf.md).

The 3DS backend enables the faster CPU mode where supported. There is currently no user-facing performance tier option. Mod support is not included.

Stereoscopic 3D is supported and experimental.

The Old 3DS is supported, although it can stutter when several farmers are handing you a lot of coins, or when many builders are at work. I am working on further optimizations with the help of AI.

The authored animation (`animation.bin`) is drawn only on New 3DS, and the New 3DS build has not been tested on hardware yet. An Old 3DS keeps the legacy renderer even when `animation.bin` is present.

### Performance on Old 3DS

Measured on 2026-11-08 on an Old 3DS XL, with the build from that week (before 1.5.0), during the first days of a new game:

| Situation | FPS |
|---|---|
| Idle | 57.9 |
| Typical gameplay | about 26–35, depending on what's happening |
| Lowest | 24.6 |
| Highest | 59.9 |

To see these numbers yourself, tap **SELECT** during gameplay to open the debug overlay. Its first line shows the current FPS (averaged over 30 frames), the lowest and highest readings, and the longest single frame since you opened it. Close and reopen the overlay to reset them. The overlay times each game system while it's open, so the numbers are slightly lower than normal play.

The pause menu has a **30 FPS** button (recommended on Old 3DS). 30 FPS is playable, but the frame rate can swing between the 50s and about 30 as the island gets busy, and those swings can feel worse than a steady 30. When the button glows gold the game is capped at 30 FPS, which keeps frame times even; when it's white the game runs uncapped. The setting is remembered between sessions. We are still working on performance, so the cap is a choice for players while we optimize for the hardware.

## Screenshots

> **Note:** In each comparison, the **left** image is this Rust engine running on PC and the **right** image is the original PC version of the game. We're still working to get as close to the base game as we can without sacrificing playability on the 3DS, so expect some visual differences.

**Clear**

![Clear season: Rust port (left) vs original PC game (right)](docs/images/compare-clear.png)

**Dusty**

![Dusty season: Rust port (left) vs original PC game (right)](docs/images/compare-dusty.png)

**Fresh**

![Fresh season: Rust port (left) vs original PC game (right)](docs/images/compare-fresh.png)

**Bottom screen (3DS)**

![3DS bottom screen showing the purse, time of day, stamina and camp compass](docs/images/bottomscreen.png)

The bottom screen shows your coin purse and the current day. The top (yellow) bar is the time of day, the green bar is your stamina, and the compass below them points toward your camp.

### How we check our work

The comparison shots above come from the regression runner's time-of-day check (`regress tod`), which renders the port and the original at the same moments of the day so lighting differences are easy to spot.

We check movement the same way. A small measurement harness (`tools/orig-harness/`) recorded the monarch's walk and gallop speeds and the citizens' walk and run speeds in the original PC game, using three seeds each. Only the numbers are saved, in `crates/regress/reference/`. The regression runner then plays the same movement in the port and fails if any speed drifts outside tolerance. These four references come from one local harness and have not been independently verified. The regression runner checks the port against them within tolerances of 0.01–0.03 units/s. Because the runner is run before and after every optimization, a performance change can't quietly alter how the game plays.

## Installation

### The easy way: the installer package

This is the recommended route. You don't need Rust, devkitPro, WSL or a terminal.

1. Download `Kingdom3DS-Installer-v<version>-windows.zip` or `Kingdom3DS-Installer-v<version>-linux.tar.gz` from the [releases page](https://github.com/isaiahboland-dotcom/3ds-kingdom-newlands-port/releases) and unpack it. Keep the `bin` and `data` folders next to the installer.
2. Put your 3DS's SD card in the computer and run `kingdom-installer` (`kingdom-installer.exe` on Windows).
3. Pick your Kingdom: New Lands folder (the one containing `Kingdom_Data`; Steam Windows and Linux builds are tested; GOG folders are detected but untested) and your SD card, tick `.3dsx` and/or `.cia`, and press **Install**.
4. Eject the card. Start Kingdom from the Homebrew Launcher (`.3dsx`), or install `cias/kingdom.cia` with FBI (`.cia`).

The installer converts your own game files on your computer, builds the 3DS files, and copies them to the card, keeping your saves. The first run downloads AssetRipper (about 31 MB on Linux, 44 MB on Windows) and takes a few minutes. Sound needs your console's DSP firmware at `sdmc:/3ds/dspfirm.cdc` (run DSP1 once); the installer tells you if it's missing.

Notes: the `.cia` option is experimental, especially on Windows. The packages are for 64-bit Windows and Linux; on macOS, use the manual way below. They contain this project's code and the third-party programs and libraries listed in `THIRD-PARTY.txt` (their licences are in `licenses/`), and nothing from the game, so you always need your own copy of the game.

### The manual way: build it yourself

If you'd rather build from source (to change the code, run the desktop version, or because there's no package for your system), you can do it by hand. There are two ways to build the game: the **automated install** (`build.sh`) installs every dependency and builds everything in one command, while the **manual install** lets you run each step yourself.

#### Automated install

Written for Debian/Ubuntu, Fedora, and Arch based distros (including Mint, Pop!_OS, Manjaro, EndeavourOS, and CachyOS). It has only been tested on Arch based distros so far; **Debian and Fedora remain untested**, in particular the automatic devkitPro install (Fedora has no official devkitPro packages, so that route is a best effort). If a step fails there, set `INSTALL_DEPS=no` in `.env`, install the dependencies by hand as described under [Manual install](#manual-install), and run `./build.sh` again; reports are welcome. You need your own PC copy of Kingdom: New Lands; the Steam **Linux** build is what the port is developed against.

```sh
git clone https://github.com/isaiahboland-dotcom/3ds-kingdom-newlands-port.git
cd 3ds-kingdom-newlands-port
cp .example.env .env    # optional: edit to change the defaults
./build.sh
```

`build.sh` will, as needed:

1. Install the system packages for your distro (asks for `sudo`).
2. Install Rust with rustup and `cargo-3ds`. rustup fetches the pinned nightly from `crates/n3ds/rust-toolchain.toml`, with `rust-src`, the first time the 3DS crate is built.
3. Install devkitPro's `3ds-dev` tools into `/opt/devkitpro`.
4. Find your game, convert its assets, and build the game (via `tools/setup.sh`).
5. Lay out the SD card files in `dist/sdcard/`, and copy them to your SD card if `SDCARD` is set.

Steps that are already done are skipped, so running it again just rebuilds. Settings in `.env` (all optional, see [`.example.env`](.example.env)):

| Setting | Default | Meaning |
|---|---|---|
| `KINGDOM_GAME` | searched | Game folder containing `Kingdom_Data`. Steam libraries, `~/GOG Games`, and `gamefiles/` are searched when empty. |
| `TARGET` | ask | `desktop`, `3ds` (`.3dsx`), or `cia` (`.3dsx` and `.cia`). Left empty, `build.sh` asks whether to build the `.3dsx` or the `.cia` (the `.3dsx` without a terminal). |
| `INSTALL_DEPS` | `yes` | Set to `no` to only check for dependencies, never install them. |
| `DEVKITPRO` / `DEVKITARM` | `/opt/devkitpro` | Existing devkitPro installation. |
| `ASSETRIPPER` | downloaded | Path to an AssetRipper 2.0.0 executable you already have. |
| `SDCARD` | empty | Mounted SD card (e.g. `/run/media/$USER/3DS`) to copy the result onto. |

Paths may contain spaces without quotes and may use `~` or `$HOME`. Variables already exported in your shell override `.env`. You can also pick the target for one run with `./build.sh desktop`, `./build.sh 3ds`, or `./build.sh cia`, and force a fresh asset rip with `./build.sh --rerip`.

When it finishes, copy everything inside `dist/sdcard/` onto the root of your SD card, merging folders (existing saves are kept). Launch `kingdom.3dsx` from the Homebrew Launcher, or install `cias/kingdom.cia` with FBI. Sound needs your console's DSP firmware at `sdmc:/3ds/dspfirm.cdc` (run DSP1 once). For the desktop target, play with `cargo run --release -p desktop`.

#### Manual install

The steps below are what `build.sh` automates.

##### Desktop setup

Run the commands below from the repository root. The asset pipeline was developed against the Steam **Linux Mono build** of Kingdom: New Lands. Other game builds and Windows/macOS hosts have not been fully validated; WSL with a Linux game installation is the recommended starting point on Windows.

Install stable [Rust](https://rustup.rs), Bash, curl, tar with xz support, and the desktop development libraries. On Debian/Ubuntu:

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev curl xz-utils
```

Convert your game and run the desktop backend:

```sh
tools/setup.sh --game "/path/to/Kingdom New Lands"
cargo run --release --locked -p desktop
```

The game directory must contain `Kingdom_Data/globalgamemanagers`. The setup script can also search common Steam libraries if `--game` is omitted, or use `KINGDOM_GAME`. It downloads AssetRipper **2.0.0**, verifies the release archive's SHA-256, exports to `reference/ripped/`, and converts the export into `assets/`. An existing export is reused; use `--rerip` to regenerate it. To use an existing AssetRipper executable, set `ASSETRIPPER` to its path.

```sh
tools/setup.sh --help
```

Extraction does not require decompiling the game scripts yourself. The optional `--decomp` flag requires `ilspycmd` and writes local development references into ignored `reference/decomp/`.

The desktop backend reads `assets/` by default; set `KINGDOM_ASSETS` to override it. Saves use `KINGDOM_SAVES`, then `$XDG_DATA_HOME/kingdom-3ds`, then `%APPDATA%\kingdom-3ds` on Windows, then `~/.local/share/kingdom-3ds` (or `saves/` if no home directory is available). Saves are tied to the converted `world.bin`; converting a different game build can make existing saves incompatible.

##### Building for 3DS

Install [devkitPro](https://devkitpro.org/wiki/Getting_Started) with the `3ds-dev` group, including `tex3ds`, then install the Rust build tools:

```sh
cargo install --locked cargo-3ds --version 0.1.5
```

The first build in `crates/n3ds` makes rustup fetch the pinned nightly from `crates/n3ds/rust-toolchain.toml`, with `rust-src`.

The scripts default to `/opt/devkitpro`. Set `DEVKITPRO` and, if needed, `DEVKITARM` for a different installation.

```sh
tools/setup.sh --game "/path/to/Kingdom New Lands" --3ds
```

Outputs:

- `crates/n3ds/target/armv6k-nintendo-3ds/release/kingdom.3dsx`
- `crates/n3ds/sdcard/3ds/kingdom-3ds/audio/`

Copy `crates/n3ds/sdcard/3ds/` into `/3ds/` on the SD card, merging directories, and put `kingdom.3dsx` in `/3ds/` for the Homebrew Launcher. Audio also requires your console's DSP firmware at `sdmc:/3ds/dspfirm.cdc` (the backend suggests running DSP1 if it is missing). Saves live in `sdmc:/3ds/kingdom-3ds/`.

For an installable HOME Menu title:

```sh
tools/setup.sh --game "/path/to/Kingdom New Lands" --cia
```

This also creates `kingdom.cia` beside the `.3dsx`. Install it with a title manager such as FBI and copy the same audio directory to the SD card. Packaging uses `makerom` and `bannertool` from `PATH`, or builds them under `tools/cia/`; this needs Git, make, and a C/C++ compiler. The banner, icon, and jingle are generated from your own game files.

##### Manual conversion and builds

If you already have an AssetRipper 2.0.0 Unity project export at `reference/ripped/ExportedProject`:

```sh
cargo run --release --locked -p extract -- --ripped reference/ripped/ExportedProject --out assets
cargo run --release --locked -p desktop
```

For 3DS, expose devkitPro's tools on `PATH` before packing and building:

```sh
export DEVKITPRO="${DEVKITPRO:-/opt/devkitpro}"
export DEVKITARM="${DEVKITARM:-$DEVKITPRO/devkitARM}"
export PATH="$DEVKITARM/bin:$DEVKITPRO/tools/bin:$PATH"
cargo run --release --locked -p extract --bin pack3ds -- assets crates/n3ds/romfs
(cd crates/n3ds && cargo 3ds build --release)
```

After packing, `tools/cia/build.sh` builds the `.3dsx` and packages the `.cia`. It reads the original export from `reference/ripped/ExportedProject`; set `RIPPED` to override that location.

The converter generates sprite atlases, animation metadata, font glyphs, audio, and serialized world data. `pack3ds` repacks textures into 3DS formats, puts assets in the ignored RomFS directory, and copies audio into the ignored SD-card staging directory.

## Controls

| Action | Desktop | 3DS |
|---|---|---|
| Walk | Left/Right or A/D | Circle Pad or D-Pad left/right |
| Gallop | Double-tap direction or hold Shift | Double-tap direction or hold B |
| Drop a coin / pay | Space or J | A, L, R, or D-Pad up |
| Drop a coin from the bag | Click the bag | Tap the bag |
| Pause | Escape or Enter | START or touch pause button |
| Choose an island after a run | Left/Right, Enter | Touch, or left/right and A |
| Save | F5 or pause menu | Pause menu |

At a payable, tap to drop a coin or hold to pay. The bottom screen shows the purse, day/night timer, stamina, compass, save menu, and island selection. The 3D slider controls depth on the top screen.

Desktop development shortcuts include F1 for diagnostics, 1–4 for simulation speed, and I for god mode. These are development features.

## Repository and checks

- `crates/game`: simulation, progression, and save data.
- `crates/platform`: platform traits.
- `crates/scene`: shared rendering, UI, audio mixing, and session state.
- `crates/desktop`: macroquad desktop backend.
- `crates/regress`: headless gameplay regression and parity runner ([architecture](docs/regression/ARCHITECTURE.md)).
- `crates/n3ds`: separately built 3DS backend.
- `tools/extract`: local asset conversion and 3DS packaging helpers.
- `build.sh`, `.example.env`: automated install.
- `tools/setup.sh`, `tools/cia/`: setup and CIA packaging.

Checks that do not require game files:

```sh
cargo build --workspace --all-targets --locked
cargo test --workspace --locked
cargo run --release -p regress -- run --seeds 24 --tpf 1,2,3
cargo clippy --workspace --all-targets --locked -- -D warnings
shellcheck build.sh tools/setup.sh tools/cia/build.sh
python3 tools/check_public_files.py
```

The regression runner plays scripted scenarios (coins, paying, movement, building, day/night) on synthetic islands. It checks they're deterministic, unchanged by frame batching, consistent with blessed snapshots in `crates/regress/golden/`, and within tolerance of original-game reference values in `crates/regress/reference/`. Run it before and after an optimization: gameplay outcomes must not change. With your own converted assets you can also soak-test real islands (`regress soak --assets assets`), and record a desktop session with `--record bug.replay.toml` and replay it (`regress replay bug.replay.toml --assets assets`). Replays contain inputs only, but they're tied to your `world.bin`.

Some reference values are measured from the original PC game with a local harness (`tools/orig-harness/`; numbers only, nothing from the game is committed). The port is checked against the measured monarch walk and gallop speeds and citizen walk and run speeds within tolerances of 0.01–0.03 units/s. The references come from one local harness and have not been independently verified. These numbers come from the headless runner on desktop; no Old 3DS hardware result for this check has been reported.

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to run the parity and regression tests before and after a change.

CI runs these checks and a separate 3DS build with an empty RomFS, which verifies compilation without distributing game data. An empty RomFS build cannot run the game.

Keep game installations in `gamefiles/`, references in `reference/`, and generated data in `assets/`, `dist/`, or the ignored 3DS staging directories. Do not force-add these files or attach asset-containing builds to public releases. Source comments identify original classes and observed behavior for reference; decompiled C# must stay local. See [the publication audit](docs/publication-audit.md) for the scope and limits of the repository checks.
