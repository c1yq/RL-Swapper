<div align="center">

<br />

<img src="assets/logo.png" alt="RL Swapper" width="96" />

# RL Swapper

**Simple, Fast, Native Rust Cosmetic Swapper, Visual Studio, Workshop Loader & Match Overlay for Rocket League**

[![Downloads](https://img.shields.io/github/downloads/c1yq/RL-Swapper/total?style=flat-square&label=downloads&labelColor=111111&color=2563eb)](https://github.com/c1yq/RL-Swapper/releases)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-262626?style=flat-square&labelColor=111111)
![Rust](https://img.shields.io/badge/rust-2021%20edition-262626?style=flat-square&labelColor=111111)
![Discord](https://img.shields.io/badge/discord-c1ya-262626?style=flat-square&labelColor=111111)
[![License](https://img.shields.io/badge/license-MIT-262626?style=flat-square&labelColor=111111)](LICENSE)

[Features](#what-rl-swapper-can-do) &nbsp;·&nbsp; [Quick Start](#quick-start) &nbsp;·&nbsp; [Downloads Hub & Presets](#downloadsrl-swapper-hub--presets) &nbsp;·&nbsp; [Building](#building-from-source) &nbsp;·&nbsp; [Contributing](CONTRIBUTING.md) &nbsp;·&nbsp; [Credits](#acknowledgments--open-source-credits)

</div>

---

## What RL Swapper Can Do

**RL Swapper** is a lightweight, single-executable (`~14 MB`) client-side tool written in pure Rust that lets you customize Rocket League visuals cleanly without injecting DLLs or reading game memory:

- **Cosmetics (`9,500+` Items across 12 Slots)** — Swap any item you own with any item in the catalog across **Body**, **Decal**, **Wheels**, **Rocket Boost**, **Goal Explosion**, **Trail**, **Topper**, **Antenna**, **Paint Finish**, **Engine Audio**, **Player Banner**, and **Avatar Border**. Includes hitbox match badges, item pinning (`★`), **18 paints (`Gold`, `Rose Gold`, `White Gold`, `Onyx`, `Platinum`, etc.) + custom color picker**, and **Remove Paint** to make painted items cleanly unpainted.
- **Custom Decals (with 3D Car Preview)** — Preview custom images and AlphaConsole packs on a real rotatable 3D car (Octane, Fennec, Dominus) right inside the app, stamp stickers directly onto the car, and save or share `.rldecal` projects.
- **Avatar, Banner & Match Ball** — Crop any image with the built-in picture cutter for **Avatar Borders** (1:1) or **Player Banners** (14:3 with optional name text), or customize the **Match Ball** with UV-aligned built-in Quick Styles or custom packs across standard and mutator modes.
- **Custom HUD, Flags & Loading Screens** — Restyle the in-game **Boost Meter & Scoreboard** (`GFX_Hud_SF.upk`, `GFX_HudMatchInfo_SF.upk`, and `Startup.upk`) with one-click themes, create waving **Custom Antenna Flags**, and crop **16:9 Loading Screens**.
- **Graphics Presets (`TASystemSettings.ini`)** — One-click community graphics presets beyond Rocket League's video menu — including **Dark Textures (Community)**, **Dark Textures (Comp)**, **Potato / Max FPS**, **Pro Esport**, and **Ultra Crisp** — plus custom lighting/LOD toggles, automatic `.ini` backup/restore, external `.ini` import, and optional Read-Only lock while preserving your screen resolution and FPS cap.
- **Workshop Maps** — Browse and download **1,000+ community Workshop maps** and shared Workshop textures directly in the app, then play them in Free Play (*Underpass*).
- **Terminal Live Match Overlay** — Optional OLED pitch-black click-through overlay (works in **Fullscreen (FSO)**, **Borderless**, and **Windowed** with zero DLL injection) featuring pixel-art Rocket League rank emblems, **`[Hotkey] + F7`** playlist mode cycling, **`rlstats.gg`** player lookups, live match scores, and **Now Playing** media info using Rocket League's built-in local stats feed.
- **Opt-In GitHub Updates & 1-Click Reset** — Checks [GitHub Releases](https://github.com/c1yq/RL-Swapper/releases) for new versions and only installs & restarts when you explicitly accept; auto-detects Epic Games and Steam installations, backs up every vanilla file before changing it, and restores everything cleanly in one click.

---

## Quick Start

1. Download **`RL_Swapper.exe`** from [Releases](https://github.com/c1yq/RL-Swapper/releases/latest) (or [build from source](#building-from-source)) and open it.
2. RL Swapper automatically finds your Epic Games or Steam Rocket League folder (or click **Game Folder** in the sidebar to choose it manually).
3. Close Rocket League before applying swaps, pick your changes from the sidebar, and click **Launch RL** when ready.

---

## `Downloads\RL Swapper\` Hub & Presets

Click **Open Hub** in the sidebar at any time to view `C:\Users\<you>\Downloads\RL Swapper\` in Windows Explorer:

```text
Downloads/RL Swapper/
├── Presets/
│   └── <Preset Name>/          # Each preset saves its swaps + editable PNGs in its own folder
├── Custom Items/               # Saved decals, avatars, banners, balls, flags & screens
├── Workshop Maps/              # Downloaded & imported custom Workshop maps
├── Workshop Textures/          # Shared Workshop texture packages
├── Backups/Pristine Vault/     # Untouched vanilla game backups
└── swap_history.log            # Timestamped history log
```

---

## Building from Source

Requires Windows 10/11 and a Rust toolchain (`cargo` / `rustc`):

```bash
git clone https://github.com/c1yq/RL-Swapper.git
cd RL-Swapper
cargo build --release --bin RL_Swapper
```

The standalone executable is written to `target/release/RL_Swapper.exe`.

### Running Tests

```bash
cargo test
```

---

## Project Structure

RL Swapper is split cleanly into a zero-UI backend library (`src/`) and a modular per-tab desktop GUI (`src/bin/swapper_gui/`). See **[CONTRIBUTING.md](CONTRIBUTING.md)** for architecture guidelines and testing tips.

```text
RL-Swapper/
├── Cargo.toml                  # Crate manifest & dependencies
├── build.rs                    # Windows icon & version resource compiler
├── CONTRIBUTING.md             # Contributor guide, invariants & testing workflow
├── assets/                     # Application icon (icon.ico) & logo (logo.png)
├── src/
│   ├── lib.rs                  # Library module exports
│   ├── upk_engine/             # Modular UE3 .upk engine (crypto, package, backup, props_and_paint, swap)
│   ├── custom_studio/          # Studio injectors (pfp_banner, texture2d, decal, ball_and_tint)
│   ├── studio_builders/        # Asset builders (hud, flags_loading, ball_presets, decal_project, sky)
│   ├── overlay/                # Live match overlay (config_and_feed, ranks, render, win32)
│   ├── graphics_ini.rs         # TASystemSettings.ini presets (Dark Textures, FPS, Pro, Ultra)
│   ├── icon_system.rs          # Texture decoders, thumbnail extractor & icon cache
│   ├── templates.rs            # UV templates, aspect cropper & 2D previews
│   ├── mesh_3d.rs              # 3D car body mesh extractor, RL3D cache & 3D software renderer
│   ├── updater.rs              # Opt-in GitHub Releases checker & safe self-updater
│   ├── workshop.rs             # Underpass Workshop map loader, catalog & textures downloader
│   └── bin/swapper_gui/        # Modular eframe/egui desktop app (RL_Swapper)
│       ├── main.rs             # Entry point, app shell & GUI unit tests
│       ├── theme.rs            # OLED pitch-black terminal tokens & reusable widgets
│       ├── state.rs            # Persistent state, worker events & library storage helpers
│       ├── ops.rs              # Background worker polling, restores, presets & drag-drop
│       ├── modals.rs           # Quick Reset, GitHub Update & Image Cropper modals
│       └── tabs/               # One focused file per tab (cosmetics, decals, avatar_banner,
│                               #   ball, hud, flags_loading, overlay, graphics, workshop, presets_backups)
├── tests/
│   ├── studio_and_overlay_test.rs
│   ├── verify_v4_all_features.rs
│   └── verify_v5_exhaustive_options.rs
├── items.json                  # Embedded item catalog
├── keys_map.json               # Package key index mapping
└── keys.txt                    # Indexed package keys
```

---

## Acknowledgments & Open-Source Credits

RL Swapper is built on top of awesome open-source libraries and community projects:

### Rocket League Modding & Community Projects
- **[AlphaConsole](https://github.com/AlphaConsole)** & **[BakkesMod](https://bakkesmod.com/)** — For pioneering Rocket League custom decal/ball pack formats and inspiring the community modding ecosystem.
- **[Lethamyr](https://lethamyr.com/)** & **[BakkesPlugins](https://bakkesplugins.com/)** — For hosting community Workshop maps and the shared *Workshop Textures* pack.
- **[RLUPKTool](https://github.com/LongerWarrior/RLUPKTool)**, **[UEShader](https://github.com/ueshader)** & **[UE Explorer / EliotVU](https://eliotvu.com/portfolio/view/21/ue-explorer)** — For Unreal Engine 3 package format research and cooked asset documentation.
- **[Rocket League Wiki (Fandom)](https://rocketleague.fandom.com/)** — For community item imagery used as the online thumbnail fallback.

### Rust Open-Source Crates
- **[`egui`](https://github.com/emilk/egui) & [`eframe`](https://github.com/emilk/egui/tree/master/crates/eframe)** — Immediate-mode GPU GUI framework.
- **[`image`](https://github.com/image-rs/image)** — Pure-Rust PNG, JPEG, and WebP decoding, resampling, and compositing.
- **[`aes`](https://github.com/RustCrypto/block-ciphers), [`cipher`](https://github.com/RustCrypto/traits) & [`ctr`](https://github.com/RustCrypto/stream-ciphers)** — Pure-Rust AES-256 cryptography.
- **[`flate2`](https://github.com/rust-lang/flate2-rs)** & **[`zip`](https://github.com/zip-rs/zip2)** — Zlib compression and `.zip` archive extraction.
- **[`rayon`](https://github.com/rayon-rs/rayon)** — Parallel compression and icon syncing.
- **[`reqwest`](https://github.com/seanmonstar/reqwest)** — HTTP client for Workshop catalog browsing and downloads.
- **[`serde`](https://github.com/serde-rs/serde) & [`serde_json`](https://github.com/serde-rs/json)** — JSON serialization for catalogs, state, and presets.
- **[`rfd`](https://github.com/PolyMeilex/rfd), [`walkdir`](https://github.com/BurntSushi/walkdir), [`dirs`](https://github.com/dirs-dev/dirs-rs), [`base64`](https://github.com/marshallpierce/rust-base64), [`chrono`](https://github.com/chronotope/chrono) & [`winapi`](https://github.com/retep998/winapi-rs)** — Native Windows file dialogs, filesystem helpers, and Win32 integration.

---

## Disclaimer & License

- All modifications performed by RL Swapper are strictly local and client-side; car hitboxes, physics, game memory, and network packets are never modified.
- Not affiliated with or endorsed by Psyonix LLC or Epic Games, Inc.
- Released under the [MIT License](LICENSE). Contact: **`c1ya`** on Discord.
