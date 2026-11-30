# Contributing to RL Swapper

Thanks for your interest in contributing to **RL Swapper**! The codebase is organized so you can jump straight into a single tab or backend engine without digging through unrelated files.

---

## Core Design Principles

1. **Zero DLL Injection & Zero Memory Hooking:** RL Swapper works strictly offline on cooked `.upk` files and local `.ini` configs. Do not introduce DLL injection, process memory writes, or anti-bot/Cloudflare bypasses.
2. **Backup & Verify Before Writing:** Every function that modifies a Rocket League `.upk` file must:
   - Check `ensure_rl_closed_for_write(cooked_dir)?` before writing.
   - Read from the untouched backup (`.bak` or Pristine Vault) when available.
   - Validate the rebuilt binary with `verify_written_upk(...)` **before** touching the file on disk.
   - Create the `.bak` backup (`ensure_pristine_before_swap`) only after validation succeeds, right before `fs::write`.
   - Never delete `.bak` if a restore (`fs::copy`) fails.
3. **Clean OLED Terminal UI:** Keep the GUI sharp (`Rounding::ZERO`), pitch-black, fast, and minimal—avoid heavy disk/registry/image work inside per-frame `egui` render loops.

---

## Project Layout

### Backend Library (`src/`, zero `egui` dependencies)
| Path | Responsibility |
| --- | --- |
| `src/upk_engine/` | `mod.rs` (AES-256 crypto, keys, byte helpers), `package.rs` (UE3 header/zlib/rebuilder), `backup.rs` (3-tier `.bak` + Pristine Vault), `props_and_paint.rs` (property codec & paint overrides), `swap.rs` (ExportTable rewiring, hitboxes, RL discovery) |
| `src/custom_studio/` | `pfp_banner.rs` (Avatar Borders & Banners), `texture2d.rs` (Texture2D decoder & inline mip codec), `decal.rs` (Custom Decal & AlphaConsole `.zip`/`.json`), `ball_and_tint.rs` (Match Ball & diffuse tinting) |
| `src/studio_builders/` | `hud.rs` (`GFX_Hud_SF.upk` Boost Meter), `audio.rs` (Boost/GE/Engine/Anthem audio swapper), `flags_loading.rs` (Antenna Flags & Loading Screens), `ball_presets.rs` (Multi-mode UV ball presets), `decal_project.rs` (`.rldecal`), `sky.rs` (procedural skies) |
| `src/graphics_ini.rs` | `TASystemSettings.ini` presets (Dark Textures, Potato/Max FPS, Pro Esport, Ultra Crisp), Read-Only lock, backup/restore |
| `src/mesh_3d.rs` | 3D car body mesh extractor (`Octane`, `Fennec`, `Dominus`), compact binary cache, software 3D preview & sticker projection |
| `src/workshop.rs` | Workshop catalog browser, downloader, shared textures installer, and Underpass loader |
| `src/icon_system.rs` | DXT1/DXT5/BGRA8 codecs, item thumbnail extraction, and LRU disk/memory icon cache |
| `src/templates.rs` | Aspect-ratio image cropper, UV templates, and 2D previews |
| `src/updater.rs` | Opt-in GitHub Releases checker, PE validator, and safe Windows post-exit swapper |

### Desktop GUI (`src/bin/swapper_gui/`)
| Path | Responsibility |
| --- | --- |
| `main.rs` | Entry point, `RLSwapperGui` struct, sidebar shell, screenshot harness, and GUI unit tests |
| `intro.rs` | Startup OLED ASCII bird logo flapping & top-left corner glide intro |
| `theme.rs` | Pitch-black OLED terminal tokens & reusable `egui` widgets |
| `state.rs` | Serializable app state, `WorkerEvent`, preset/custom-library storage, and item filter helpers |
| `ops.rs` | Non-rendering operations: worker polling, cache sync, restore/undo/reset, drag-and-drop, updater triggers |
| `modals.rs` | Quick Reset, GitHub Update, and Interactive Image Cropper modals |
| `tabs/` | One file per tab: `cosmetics.rs`, `decals.rs`, `avatar_banner.rs`, `ball.rs`, `hud.rs`, `audio.rs`, `flags_loading.rs`, `graphics.rs`, `workshop.rs`, `presets_backups.rs` |

---

## Development & Testing

Requirements: **Windows 10/11** and the stable **Rust toolchain** (`rustup` / `cargo`).

```bash
# Fast compilation check across lib, GUI binary, and tests
cargo check --all-targets

# Static analysis (keep correctness/suspicious/perf warnings at 0)
cargo clippy --lib -- -A clippy::all -W clippy::correctness -W clippy::suspicious -W clippy::perf

# Run pure unit tests (works WITHOUT Rocket League installed)
cargo test --lib

# Run GUI unit tests
cargo test --bin RL_Swapper

# Run live-UPK sandbox integration tests (uses an isolated temp copy if RL is installed, skips otherwise)
cargo test --test studio_and_overlay_test

# Build optimized standalone executable (target/release/RL_Swapper.exe)
cargo build --release --bin RL_Swapper
```

---

## Submitting a Pull Request

1. Keep changes focused on a single bugfix or feature.
2. Add or update unit tests for parser, state, or UPK-rebuilding changes.
3. Ensure `cargo check --all-targets`, `cargo test --lib`, and `cargo test --bin RL_Swapper` pass with **0 warnings**.
4. Do not commit compiled `.exe` binaries, `.bak` files, or personal game files.
