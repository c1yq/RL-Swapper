<div align="center">

<br />

<img src="assets/logo.png" alt="RL Swapper" width="96" />

# RL Swapper

**Rocket League File Swapper written in Rust**

[![Downloads](https://img.shields.io/github/downloads/c1yq/RL-Swapper/total?style=flat-square&label=downloads&labelColor=111111&color=2563eb)](https://github.com/c1yq/RL-Swapper/releases)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-262626?style=flat-square&labelColor=111111)
![Rust](https://img.shields.io/badge/rust-2021%20edition-262626?style=flat-square&labelColor=111111)
![Discord](https://img.shields.io/badge/discord-c1ya-262626?style=flat-square&labelColor=111111)
[![License](https://img.shields.io/badge/license-MIT-262626?style=flat-square&labelColor=111111)](LICENSE)

[Features](#what-rl-swapper-can-do) &nbsp;·&nbsp; [Quick Start](#quick-start) &nbsp;·&nbsp; [FAQ](#faq) &nbsp;·&nbsp; [Local Hub & Presets](#localappdata-hub--presets) &nbsp;·&nbsp; [Building](#building-from-source) &nbsp;·&nbsp; [Contributing](CONTRIBUTING.md) &nbsp;·&nbsp; [Credits](#acknowledgments--open-source-credits)

</div>

---

> **Note:** RL Swapper is built by a solo developer (with AI assistance), so even with testing there may still be occasional bugs or edge cases that are hard to catch alone. Every file is backed up automatically before editing (and can be restored in one click), and if you run into a bug please report it on [GitHub Issues](https://github.com/c1yq/RL-Swapper/issues) or reach out to **`c1ya`** on Discord.

## What RL Swapper Can Do

**RL Swapper** is a lightweight, single-executable (`~18 MB`) client-side tool written in pure Rust that lets you customize Rocket League visuals and audio cleanly without injecting DLLs or reading game memory:

- **Cosmetics (`9,600+` Items across 12 Slots)** — Swap any item you own with any item in the catalog across **Body**, **Decal**, **Wheels**, **Rocket Boost**, **Goal Explosion**, **Trail**, **Topper**, **Antenna**, **Paint Finish**, **Engine Audio**, **Player Banner**, and **Avatar Border**. Includes **automatic Live Game Name Sync** (reads your installed `Coalesced_INT.bin` → `Products.int` on startup and after patches so newly revealed collab/item names stay accurate automatically), diacritic-friendly search, installation-aware filtering (automatically hides missing packages and lists newly added installed packages in the searchable **Packages** window), hitbox match badges, item pinning (`★`), **18 authentic Psyonix paints + custom color picker**, dynamic **Two-Tone / Multi-Channel Painting + Glow Intensity** (auto-detected per item, e.g. Standard outer/inner flame, Dueling Dragons dual colors, wheel rim lips, car headlights), **Remove Paint**, and clean `Startup.upk` boost-cone preservation (e.g. Octane → Fennec).
- **Arena Skyboxes (`76+` Maps)** — Replace arena skies with built-in procedural skies or custom images (up to 4K high-quality DXT1/DXT5) across single maps or all arenas at once, with automatic spherical dome UV reprojection (no stretching or seams), cloud hiding, and matching arena lighting & fog.
- **Custom Decals (with 3D Car Preview)** — Preview custom images and AlphaConsole packs on a real rotatable 3D car (Octane, Fennec, Dominus) right inside the app, stamp stickers directly onto the car, and save or share `.rldecal` projects.
- **Avatar, Banner & Match Ball** — Crop any image with the built-in picture cutter for **Avatar Borders** (1:1) or **Player Banners** (14:3 with optional name text), or customize the **Match Ball** with UV-aligned built-in Quick Styles or custom packs across standard and mutator modes.
- **Custom Boost Meter, Flags, Loading Screens & Game Text** — Restyle the in-game radial **Boost Meter** (`GFX_Hud_SF.upk`, `GFx_ReplayHud_SF.upk`, `GFX_SpectatorHud_SF.upk`) with one-click themes, create waving **Custom Antenna Flags** (exact 10:7 flag UV proportions), crop **16:9 Loading Screens**, and edit localized **Game Text** (`Coalesced_*.bin`).
- **Audio & Gameplay SFX Swapper** — Swap **Boost Sound** (e.g. Alpha Boost / Gold Rush sound on any boost), **Goal Explosion Sound**, **Engine Audio**, **Player Anthems**, and **Gameplay SFX** (Flip Reset, Crossbar, Jump, Demo, Boost Pads) or inject custom `.wav`/`.mp3`/`.ogg`/`.flac` clips with the built-in waveform trimmer & gain/fade editor.
- **Graphics, Controls & Replays** — Verified DX11 engine-only **Graphics Tweaks** (`TASystemSettings.ini` — Pro Esport, Dark Textures, Dark Comp, Potato / Max FPS, Ultra 4K; `OneFrameThreadLag=False`, `AllowPerFrameSleep/Yield=False`, `DynamicLights=False`, `bUseTranslucentArenaShaders`, `ScreenPercentage` 3D render scale `50%–100%`, reflections/distortion/radial blur/fog/APEX cloth/decals, `128px–4096px` texture LODs, live `.ini` diff & Read-Only lock — zero dead UE3 keys or cloud-`.save` placebo controls, preserving original UTF-8/UTF-16/LF/CRLF encoding), verified engine-only **Controls Tweaks** (`TAInput.ini` — L2/R2 trigger deadzone, camera swivel base scale, tap/hold & double-tap windows, and raw mouse input `bEnableMouseSmoothing=false`), and a **Replays Manager** with CRC-verified renaming, version-preserving backups, and export.
- **Epic Games Account Switcher (`EGLv2`)** — Save, switch, add, and delete multiple **Epic Games Launcher v2** (`com.epicgames.eglv2`) accounts in one click from **SYSTEM → ACCOUNTS**, with Windows Credential Manager blobs stored DPAPI-encrypted (`CurrentUser`) in `%LOCALAPPDATA%\RL Swapper\Accounts\`.
- **1-Click `.rlpack` Loadout Packs & Re-Apply All Swaps** — Export your entire setup into a single compressed `.rlpack` file you can share and drag-and-drop, or click **Re-Apply All Swaps** after a Rocket League update to refresh backups and re-apply everything automatically.
- **Workshop Maps** — Browse and download **1,000+ community Workshop maps** and shared Workshop textures directly in the app, then play them in Free Play (*Underpass*).
- **Smooth OLED UI, Multi-Level Undo & Verified Backups** — Pure OLED pitch-black theme (immune to Windows Light Mode dropdown bugs), frame-budgeted GPU texture uploads, crash-safe atomic writes, separate **Epic & Steam swap profiles**, **8-revision SHA-256 verified Undo (`Ctrl+Z`)**, SHA-256 manifest-verified **Pristine Vault** backups, live **Progress Bar**, toggleable uniform terminal click SFX (**SFX/MUTE**), and [GitHub Releases](https://github.com/c1yq/RL-Swapper/releases) updates that only install when you explicitly accept.

---

## Quick Start

1. Download **`RL Swapper.exe`** from [Releases](https://github.com/c1yq/RL-Swapper/releases/latest) (or [build from source](#building-from-source)) and open it.
2. RL Swapper automatically finds your Epic Games or Steam Rocket League folder (or click **DIR** in the sidebar to choose it manually).
3. Close Rocket League before applying swaps, pick your changes from the sidebar, and click **RESTART RL** when ready.

> **Extra AES Keys:** Need to support newly released Rocket League packages? Drop an optional `keys.txt` (Base64 or 64-char Hex keys, one per line) next to `RL Swapper.exe` or inside `%LOCALAPPDATA%\RL Swapper\Config\` — RL Swapper loads it automatically on startup.

---

## FAQ

**Does RL Swapper work on both Epic Games and Steam?**  
Yes. RL Swapper automatically detects both **Epic Games** and **Steam** Rocket League installations on Windows 10/11 (or you can pick your `CookedPCConsole` folder manually).

**How is RL Swapper different from memory-injection mods?**  
RL Swapper is a **100% offline, client-side file swapper** — it never injects DLLs, hooks DirectX, or reads/writes game memory. Changes apply directly to local Unreal Engine 3 `.upk`, `.bnk`, `.bin`, and `.ini` files while Rocket League is closed, with automatic vanilla backups in the **Pristine Vault**.

**Can I swap cars, Alpha Boost (Gold Rush), painted items, or custom decals?**  
Yes. You can swap any owned cosmetic across 12 slots (including **Octane → Fennec** with clean boost VFX, **Alpha Boost / Gold Rush** visuals and audio, painted & two-tone styles, and custom decals with a built-in 3D car preview). All visual swaps are client-side only — car hitboxes and physics are never altered.

**How do I play Rocket League Workshop maps on Epic Games?**  
Open the **Workshop** tab in RL Swapper, browse and download any of the **1,000+ community Workshop maps** (plus shared Workshop Textures if needed), click **Load**, and launch **Free Play → Underpass** in Rocket League.

**Can I switch between multiple Epic Games accounts?**  
Yes. Open **SYSTEM → ACCOUNTS** to save your currently signed-in **Epic Games Launcher v2 (`EGLv2`)** account, add additional accounts, and switch between them in one click. Credentials are stored locally using Windows DPAPI (`CurrentUser`) encryption.

**How do I revert everything back to vanilla Rocket League?**  
Click **Active Changes → Restore Everything** inside RL Swapper at any time to restore every modified package and `.ini` file from its untouched backup.

---

## LocalAppData Hub & Presets

Click **HUB** in the sidebar at any time to view `%LOCALAPPDATA%\RL Swapper\` in Windows Explorer (existing `Downloads\RL Swapper\` and `EpicAccountSwitcher\` data is migrated automatically on first launch):

```text
%LOCALAPPDATA%\RL Swapper\
├── Accounts/                   # DPAPI-encrypted Epic Games Launcher v2 profiles
├── Active Studio/              # Currently applied Studio assets
├── Backups/
│   ├── Pristine Vault/         # Untouched vanilla game backups (per-install SHA-256 verified)
│   ├── Undo/                   # Content-addressed swap revision snapshots (up to 8 per package)
│   └── Replays/                # Version-preserving backed-up match replays
├── Cache/                      # Icons, meshes, map previews, templates & thumbnails
├── Config/                     # state.json, swap_history.log & optional keys.txt
├── Custom Items/               # Saved audio, decals, avatars, banners, balls, flags & skies
├── Presets/
│   └── <Preset Name>/          # Each preset saves its swaps + editable PNGs in its own folder
└── Workshop/
    ├── Maps/                   # Downloaded & imported custom Workshop maps
    └── Textures/               # Shared Workshop texture packages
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
├── build.rs                    # Pure-Rust Windows PE icon & version resource embedder
├── CONTRIBUTING.md             # Contributor guide, invariants & testing workflow
├── assets/                     # Application icon (icon.ico) & logo (logo.png)
├── src/
│   ├── lib.rs                  # Library module exports
│   ├── upk_engine/             # Modular UE3 .upk engine (crypto, package, backup, props_and_paint, swap)
│   ├── custom_studio/          # Studio injectors (pfp_banner, texture2d, decal, ball_and_tint)
│   ├── studio_builders/        # Asset builders (hud, audio, flags_loading, ball_presets, decal_project, sky)
│   ├── graphics_ini.rs         # Verified DX11 TASystemSettings.ini engine tweaks & presets
│   ├── input_ini.rs            # Verified engine-only TAInput.ini tweaks (triggers, swivel, tap, raw mouse)
│   ├── epic_accounts.rs        # Epic Games Launcher v2 (EGLv2) DPAPI-encrypted account switcher
│   ├── coalesced.rs            # Coalesced_*.bin localized game text parser & writer
│   ├── replays.rs              # Replay metadata parser, CRC-safe renamer & backup helper
│   ├── icon_system.rs          # Texture decoders, thumbnail extractor & icon cache
│   ├── templates.rs            # UV templates, aspect cropper & 2D previews
│   ├── mesh_3d.rs              # 3D car body mesh extractor, RL3D cache & 3D software renderer
│   ├── updater.rs              # Opt-in GitHub Releases checker & safe self-updater
│   ├── workshop.rs             # Underpass Workshop map loader, catalog & textures downloader
│   └── bin/swapper_gui/        # Modular eframe/egui desktop app (RL Swapper)
│       ├── main.rs             # Entry point, app shell, progress bar & GUI unit tests
│       ├── catalog.rs          # Install-aware cosmetic matcher & searchable Packages window
│       ├── intro.rs            # Startup OLED ASCII bird logo flapping & corner-glide intro
│       ├── theme.rs            # OLED pitch-black terminal tokens & reusable widgets
│       ├── ui_sound.rs         # Low-latency WinMM uniform terminal click SFX engine
│       ├── state.rs            # Persistent state, worker events & library storage helpers
│       ├── ops.rs              # Background worker polling, restores, presets & drag-drop
│       ├── modals.rs           # Quick Reset, GitHub Update, Audio Trimmer & Image Cropper modals
│       └── tabs/               # One focused file per tab (cosmetics, decals, avatar_banner,
│                               #   ball, hud, audio, flags_loading, skyboxes, graphics,
│                               #   controls_text, replays, workshop, presets_backups, accounts)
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
- **[`symphonia`](https://github.com/pdeljanov/Symphonia) & [`ww2ogg`](https://crates.io/crates/ww2ogg)** — Pure-Rust audio decoding and Wwise `.wem` Vorbis conversion.
- **[`rfd`](https://github.com/PolyMeilex/rfd), [`walkdir`](https://github.com/BurntSushi/walkdir), [`dirs`](https://github.com/dirs-dev/dirs-rs), [`base64`](https://github.com/marshallpierce/rust-base64), [`chrono`](https://github.com/chronotope/chrono) & [`winapi`](https://github.com/retep998/winapi-rs)** — Native Windows file dialogs, filesystem helpers, and Win32 integration.

---

## Disclaimer & License

- All modifications performed by RL Swapper are strictly local and client-side; car hitboxes, physics, game memory, and network packets are never modified.
- Not affiliated with or endorsed by Psyonix LLC or Epic Games, Inc.
- Released under the [MIT License](LICENSE). Contact: **`c1ya`** on Discord.
