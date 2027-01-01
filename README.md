<p align="center">
  <img src="content/assets/capsule_logo.png" alt="Capsule" width="560">
</p>

# Capsule

**PlayStation Vita branch:** See [Vita setup and build instructions](vita/README.md)
for the experimental native battle port. It supports CPU duels and individual
mission battles. The desktop features described below apply to the PC version.

A PC port of **Gotcha Force** (GameCube, Capcom, 2003), with its engine rewritten in Rust and drawn with [wgpu](https://wgpu.rs).

**You need your own copy of the game.** Capsule reads the models, the pictures, the sounds and the texts from your disc image while it runs. No game files are included here, and none will be given.

## What it does

- The menus, the campaign, the versus battles, the challenge, the collection and the garage of the original
- Any window size, from wide to vertical, with a frame rate that is not tied to the speed of the game
- Keyboard, mouse and gamepads, including GameCube controllers
- Local multiplayer, and online play with accounts, friends, public parties, ranked battles and tournaments
- Co-op in the campaign, new game modes, and battles with up to 16 commanders
- Editors for menus, missions, borgs, models and scripts, inside the game
- Mods, without touching the code
- A launcher that brings the updates

## What you need

- Windows 10 or 11, 64 bits
- A graphics card that supports Vulkan or DirectX 12
- A disc image of the [US (`GG4E08`)](content/regions/README.md), Japanese (`GG4J08`) or European (`GG4P08`) edition, as ISO, GCM, CISO, GCZ or RVZ

## Playing

1. Start `capsule.exe`.
2. Choose your disc image.
3. Press **Play**.

Your saves and your settings are in `%APPDATA%\Capsule\config`.

### Keyboard and mouse

Keys are given for a QWERTY keyboard, and go by their place on it.

| Action | Key |
| --- | --- |
| Move | `W` `A` `S` `D` or the arrows |
| Jump | `Space` |
| Attack | `J` or left click |
| Special attack | `K` or right click |
| Burst | `U` |
| Next target | `E`, `L`, `Tab` or middle click |
| Previous target | `Q` |
| Target an ally | `I` or left `Shift` |
| Menu | `Escape` |
| Full screen | `F11` |

The controls can be changed in the options.

## Building

You need [Rust](https://rustup.rs) 1.96 or later, with the C++ build tools of Visual Studio on Windows.

```
cargo build --release -p capsule_game
cargo run --release -p capsule_game -- --disc "path/to/your/disc.iso"
```

`cargo run --release -p capsule_game -- --help` lists every option.

Many tests read a real disc. Give them yours:

```powershell
$env:CAPSULE_TEST_DISCS = "path\to\your\disc.iso"
cargo test
```

## Mods

A mod is a folder in `mods`, with a `mod.toml` and what it changes. Definitions are TOML files, and scripts are written in [Rhai](https://rhai.rs).

```toml
# mods/moon_jump/mod.toml
id = "moon_jump"
name = "Moon Jump"
version = "1.0.0"
description = "Adds a borg that falls slowly."
```

```toml
# mods/moon_jump/content/borgs/moon_ninja.toml
based_on = "pl0000"
name = { en = "Moon Ninja" }

[movement.air_jump]
maximum = 5
```

The whole example is in [`examples/mods/moon_jump`](examples/mods/moon_jump). To see every definition the game uses, write them as files with the `export` command.

Models can be glTF or FBX, or files taken from the disc.

Mods are for solo play and local co-op. Online, everybody plays with the same content.

## Server

The server keeps the accounts, the ranking and the tournaments, and gives the updates. Players never have to open a port.

```
cargo build --release -p capsule_server
capsule-server --data=data --port=25599
```

Keep the `data` folder private: it holds the secret key of the server and the accounts.

## How the project is laid out

| Folder | What is in it |
| --- | --- |
| `crates/capsule_disc` | Reads the disc image and its archives |
| `crates/capsule_model` | Decodes the models, the animations and the collision |
| `crates/capsule_content` | Every definition of the game as data, and the mods |
| `crates/capsule_simulation` | The rules of the battles |
| `crates/capsule_render` | Draws the models |
| `crates/capsule_screen` | The screens and their scripts |
| `crates/capsule_audio` | The sounds and the music |
| `crates/capsule_network` | Accounts, friends and online games |
| `crates/capsule_server` | The server |
| `crates/capsule_game` | The game itself, its launcher and its editors |
| `content` | The definitions, the scripts and the texts of the port |
| `mods` | The mods that come with the game |

## How this was made

- The code of the PC port was written with AI (Claude), under my direction.
- The original research on the game was done by hand, by me and by the people below.
- Some values of the original game were also read with AI while making the port.

## Credits

- **Cyber_mp4**: menus
- **CrystalPixel**, **GGLinnk** and **Algoflash**: reverse engineering
- **Capcom**: the original game

The menus use the [Boogaloo](content/assets/boogaloo_license.txt) font, under its own licence.

## Legal

Capsule is a fan project. It is not made, approved or supported by Capcom. Gotcha Force and its characters belong to Capcom.

The code is under the MIT licence, which does not cover anything that belongs to the original game.
