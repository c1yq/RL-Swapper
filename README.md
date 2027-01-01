<div align="center">
  <a href="assets/logo.png"><img src="assets/showcase/header.png" width="100%" alt="RL Swapper"></a>
  <p><strong>RL Swapper is a free, open-source Rocket League customization app for Windows.</strong><br>
  Customize your car, arena and match audio on Epic Games or Steam.</p>

[![Latest release](https://img.shields.io/github/v/release/c1yq/RL-Swapper?style=flat-square&label=release&labelColor=000000&color=003a1e)](https://github.com/c1yq/RL-Swapper/releases/latest)
[![Total downloads](https://img.shields.io/github/downloads/c1yq/RL-Swapper/total?style=flat-square&label=downloads&labelColor=000000&color=181d26)](https://github.com/c1yq/RL-Swapper/releases)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%2F%2011-181d26?style=flat-square&labelColor=000000)

<a href="https://github.com/c1yq/RL-Swapper/releases/latest/download/RL.Swapper.exe"><img src="assets/showcase/download.svg" width="230" alt="Download RL Swapper for Windows"></a>

[First swap](#your-first-swap) &nbsp;·&nbsp; [FAQ](#faq) &nbsp;·&nbsp; [User guide](docs/GUIDE.md) &nbsp;·&nbsp; [What's new](CHANGELOG.md)

</div>

## Showcase

Select any screenshot to see it full size.

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/showcase/garage.png"><img src="assets/showcase/garage.png" width="100%" alt="Octane template in the 3D decal editor with a list of owned decals"></a>
      <br><strong>3D decals</strong><br>Rotate the Octane to see how a decal wraps around it.
    </td>
    <td width="50%" valign="top">
      <a href="assets/showcase/skyboxes.png"><img src="assets/showcase/skyboxes.png" width="100%" alt="Neon Synth Sunset skybox preview with lighting and fog controls"></a>
      <br><strong>Arena skies</strong><br>Try Neon Synth Sunset on Forbidden Temple or import a panorama.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/showcase/body.png"><img src="assets/showcase/body.png" width="100%" alt="Octane and Backfire selected side by side with a matching hitbox badge"></a>
      <br><strong>Cosmetic swaps</strong><br>Compare hitboxes and pin the cars you use most.
    </td>
    <td width="50%" valign="top">
      <a href="assets/showcase/hud.png"><img src="assets/showcase/hud.png" width="100%" alt="Cyber Mint boost meter with a blue to green fill"></a>
      <br><strong>Boost meter</strong><br>Set the gradient, opacity and glow for your HUD.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/showcase/ball.png"><img src="assets/showcase/ball.png" width="100%" alt="Cyber Mint match ball preview and a list of quick styles"></a>
      <br><strong>Match ball</strong><br>Pick a quick style or bring in a custom ball texture.
    </td>
    <td width="50%" valign="top">
      <a href="assets/showcase/audio.png"><img src="assets/showcase/audio.png" width="100%" alt="Gameplay sound browser showing two flip reset clips"></a>
      <br><strong>Gameplay audio</strong><br>Listen to both flip reset clips before choosing a replacement.
    </td>
  </tr>
</table>

## Your first swap

1. **Close Rocket League.** Download [RL.Swapper.exe](https://github.com/c1yq/RL-Swapper/releases/latest/download/RL.Swapper.exe) and open it. If the game isn't detected, choose **Folder** in the sidebar and select your Rocket League installation.
2. **Open Cosmetics → Body.** Pick the appearance you want on the left and a car you own on the right. Check the hitbox badge and click **Swap**.
3. **Choose Launch RL.** Equip the car you selected on the right to see the new look.

> **Quick undo** — Close Rocket League and press **Ctrl+Z** in RL Swapper to undo the last swap.

## FAQ

### What is RL Swapper and how does it work?

RL Swapper is a [free, open-source](LICENSE) tool for changing how Rocket League looks and sounds on your PC. It edits local game files while Rocket League is closed and keeps backups for restoring them. It runs without injecting code into the game.

### Where can I download RL Swapper for Windows?

Download **RL.Swapper.exe** from the [latest GitHub release](https://github.com/c1yq/RL-Swapper/releases/latest). The app is portable. Open the executable and follow the [first swap guide](#your-first-swap). You only need Rust if you want to build from source.

### Does RL Swapper work with Epic Games and Steam?

Yes. RL Swapper detects Rocket League installations from both launchers on Windows 10 and 11. If you have both versions installed, use **Folder** to select the one you play. Each installation keeps its own swaps.

### Can other players see my cosmetic swaps?

No. If you make an Octane look like a Fennec, other players still see the Octane. The swap keeps the Octane’s hitbox and physics and adds nothing to your inventory.

### How do I use Alpha Boost in RL Swapper?

For the appearance, search for **Gold Rush** in **Cosmetics → Rocket Boost** and select a boost you own to replace locally. For the sound, choose **Audio → Boost → Alpha Boost**.

### Can I preview a custom Rocket League decal in 3D?

Yes. Open **Garage → Decals → Import Decal**, select your image and rotate the Octane, Fennec or Dominus to check the fit. Save the design as a `.rldecal` project to edit it later.

### How do I play Rocket League Workshop maps on Epic Games?

In **Maps & Sky → Workshop Maps**, download a map or import a local copy. With Rocket League closed, select **Load in Underpass**. Launch the game and choose **Free Play → Underpass**. If the map needs shared textures, [follow the map setup guide](docs/GUIDE.md#how-do-i-play-a-workshop-map-on-epic-games).

### Can I use a friend’s preset without changing my controls or graphics?

Yes. Drop the `.rlpack` file into RL Swapper and choose **Merge selected**. Leave controls and graphics unchecked, review the remaining changes, then click **Apply**. Save your own loadouts in **Library → Presets**. [How preset imports work](docs/GUIDE.md#presets)

### How can I preview changes to my Rocket League graphics settings?

Open **Config → Graphics**, pick a preset and click **Preview Changes**. You can review which settings will change in `TASystemSettings.ini` before applying them. [View the graphics screen](assets/showcase/graphics.png)

### Can I switch between Epic Games accounts?

Yes. Open **Accounts** to save and switch Epic Games Launcher v2 profiles for your Windows user. Keep the `Accounts` folder private. To share a loadout, export a preset instead.

### How do I restore the original Rocket League files?

Close Rocket League and click **Reset** in the sidebar. Review **Active Changes**, then choose **Restore Everything**. To inspect your backups first, open **Library → Backups**. [Backup locations](docs/GUIDE.md#local-files)

### What if my swaps disappear after a Rocket League update?

A game update can replace modified files. Close the game, check **Library → Backups** for warnings and resolve any missing files before using **Re-Apply All**. [Recovery steps](docs/GUIDE.md#recovery)

For help with replay recovery, saved files and other features, see the [user guide](docs/GUIDE.md).

## Build from source

You’ll need Windows, Git and Rust.

```powershell
git clone https://github.com/c1yq/RL-Swapper.git
cd RL-Swapper
cargo build --locked --release --bin RL_Swapper
```

The executable is `target\release\RL_Swapper.exe`. See the [contributing guide](CONTRIBUTING.md) for the project layout.

**Maintainers** can run `.\publish.cmd` to push main, tag the version and publish the Windows executable on GitHub. It reuses a verified build when the app is unchanged. [Release instructions →](docs/RELEASING.md)

---

Built by **c1ya** with AI assistance. [Report a bug](https://github.com/c1yq/RL-Swapper/issues) or reach **c1ya** on Discord. [Credits](docs/CREDITS.md) · [MIT License](LICENSE)

RL Swapper is an independent community project. Psyonix and Epic Games do not sponsor or endorse it.
