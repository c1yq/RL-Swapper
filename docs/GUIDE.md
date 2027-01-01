# Using RL Swapper

[Back to the README](../README.md) · [Presets](#presets) · [Local files](#local-files) · [Recovery](#recovery)

## Common questions

### Where is my game folder?

Use **Folder** in the sidebar. Choose your Rocket League installation, its `TAGame` folder or `CookedPCConsole`. Check the selection before editing if you have both Epic Games and Steam installations. Swaps are tracked separately for each installation.

### What changes in a match?

Cosmetic swaps change what your copy of the game displays. Other players still see the item you equipped. The original car's hitbox and physics stay the same. A matching hitbox badge helps you choose a body that fits the way your car plays.

RL Swapper edits local game files while the game is closed. Workshop browsing, downloads and update checks use the internet. The app does not hook into the running game.

### What can I customize?

- **Cosmetics** covers bodies, decals, wheels, boosts, goal explosions, trails, toppers, antennas, paint finishes, engine audio, player banners and avatar borders. Pin favorites or try a secondary color where supported.
- **Garage** lets you rotate an Octane, Fennec or Dominus, position stickers and save a `.rldecal` project. You can also import a match ball or pick a built-in style.
- **Profile** and **HUD & Text** let you crop banners and borders, make flags and loading screens, style your boost meter and edit game text.
- **Audio** lets you preview sounds, trim a replacement clip and adjust its gain and fades. You can use WAV, MP3, OGG or FLAC.
- **Config** covers graphics and controls. Use **Preview Changes** to inspect your graphics edits before writing them. Keep each `.swapper-bak.json` verification record with its matching `.swapper-bak` file.

[![Graphics presets and engine settings with the Preview Changes button](../assets/showcase/graphics.png)](../assets/showcase/graphics.png)

### How do I play a Workshop map on Epic Games?

1. Open **Maps & Sky → Workshop Maps**. Download a map or import a local copy. Install shared textures if the map needs them.
2. With the game closed, load the map into **Underpass**.
3. Launch Rocket League and choose **Free Play → Underpass**. Close the game again before restoring Underpass or loading another map.

### Can I switch accounts?

**Accounts** manages Epic Games Launcher v2 profiles for your Windows user. Keep the `Accounts` folder private. Share exported presets separately.

## Presets

### Choose what to apply

1. In **Presets**, click **Review** on a saved preset, choose **Import Pack**, or drop one or more `.rlpack` or preset `.json` files onto the app. Each pack opens separately.
2. **Merge selected** starts with available cosmetic swaps and paints checked. Select any other changes you want, including audio, Studio assets, controls, graphics, game text or Workshop maps. Expand a row with **+** to see its files and settings. Changes sharing an audio bank stay together.
3. Close Rocket League, then click **Apply**. The report lists applied, skipped, failed and partially applied changes. If a map is missing, leave it unchecked or install it in Workshop and refresh the review.

For imports, **Save to library** saves the entire pack separately without applying it. If the name is taken, the app suggests a numbered copy. Applying a selection directly leaves the library unchanged.

**Clean Apply** restores the listed files first, including existing changes outside the preset. Review the reset list and confirm before proceeding. This mode requires the complete preset. If a write fails after the reset, check the results and **Backups**. Undo still works per package.

## Local files

Use **Files** in the sidebar to open `%LOCALAPPDATA%\RL Swapper\`. Keep backups and your original custom images and audio if you plan to reapply a setup.

```text
%LOCALAPPDATA%\RL Swapper\
├── Accounts/                   # DPAPI-encrypted Epic Games Launcher v2 profiles
├── Active Studio/              # Currently applied Studio assets
├── Backups/
│   ├── Pristine Vault/         # Untouched vanilla game backups (per-install SHA-256 verified)
│   ├── Undo/                   # Content-addressed swap revision snapshots (up to 8 per package)
│   └── Replays/                # Version-preserving backed-up match replays
├── Cache/                      # Icons, meshes, map previews, templates & thumbnails
├── Config/                     # App settings and swap history
├── Custom Items/               # Saved audio, decals, avatars, banners, balls, flags & skies
├── Presets/
│   └── <Preset Name>/          # Each preset saves its swaps + editable PNGs in its own folder
└── Workshop/
    ├── Maps/                   # Downloaded & imported custom Workshop maps
    └── Textures/               # Shared Workshop texture packages
```

## Recovery

- For the last package change, close Rocket League and press **Ctrl+Z**. For several changes, click **Reset** in the sidebar to open **Active Changes**. Review the list before choosing **Restore Everything**.
- If the game updates, check **Library → Backups** before using **Re-Apply All**. Replace missing assets or remove the affected changes first. If a scan is incomplete, check the selected folder and any errors before trying again.
- To recover a removed replay during the same session, use **Undo removal**. Earlier copies are in `Backups\Replays\Removed`.
- If a problem persists, [open an issue](https://github.com/c1yq/RL-Swapper/issues) with your app version, platform, steps and the exact message. Remove personal paths and account details from screenshots.
