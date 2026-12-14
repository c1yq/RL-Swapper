//! Rocket League `TAInput.ini` Engine-Only Input Tweaks Manager.
//!
//! Verified against `RocketLeague.exe`, `Engine.upk`, `ProjectX.upk`, and `TAGame.upk`:
//! Rocket League's cloud/local `.save` profile (`ProfileGamepadSave_TA` & `ProfilePCSave_TA`)
//! overwrites `GamepadDeadzone`, `GamepadFreeLookDeadzone`, `MouseSensitivity`, and
//! `KeyboardAxisBlendTime` directly in RAM during `Profile_TA_0 OnLoaded`.
//!
//! This module therefore patches **only the true working `TAInput.ini` engine properties**
//! that are never stored in `.save`, never clobbered in RAM, and hidden from Rocket League's
//! in-game Controls UI:
//! 1. `GamepadDeadzones` (`IPT_360`, `IPT_PS4`, `IPT_XBOX_ONE` `LeftTriggerAxis` & `RightTriggerAxis`)
//! 2. `GamepadLookScale` (`[TAGame.PlayerInput_TA]` base camera-swivel speed multiplier)
//! 3. `TapTime` (`[TAGame.PlayerInput_TA]` `BPT_Tap` vs `BPT_Hold` action threshold)
//! 4. `DoubleTapTime` (`[TAGame.PlayerInput_TA]` double-tap registration window)
//! 5. `bEnableMouseSmoothing` (`[Engine.PlayerInput]` raw vs UE3 frame-smoothed mouse delta)

use crate::graphics_ini::ini_section;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub fn ta_input_ini_path() -> Option<PathBuf> {
    Some(crate::graphics_ini::rl_config_dir()?.join("TAInput.ini"))
}

pub fn ta_input_bak_path(ini_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.swapper-bak", ini_path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputPresetId {
    ProInstantTriggers,
    FastSwivelQuickTap,
    VanillaDefault,
}

impl InputPresetId {
    pub const ALL: [Self; 3] = [
        Self::ProInstantTriggers,
        Self::FastSwivelQuickTap,
        Self::VanillaDefault,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ProInstantTriggers => "Pro Instant Triggers",
            Self::FastSwivelQuickTap => "Fast Swivel & Quick Tap",
            Self::VanillaDefault => "Vanilla Default",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            Self::ProInstantTriggers => {
                "Instant L2/R2 engagement (0.02), crisp swivel scale (22.0), faster tap/hold threshold (0.30s), raw mouse."
            }
            Self::FastSwivelQuickTap => {
                "Hair-trigger L2/R2 (0.01), fast base camera swivel (28.0), snappy 0.22s tap/hold & 0.20s double-tap, raw mouse."
            }
            Self::VanillaDefault => {
                "Stock Rocket League TAInput.ini engine values (Trigger 0.10, LookScale 20.0, Tap 0.50s, DoubleTap 0.25s)."
            }
        }
    }

    pub fn config(self) -> InputIniSettings {
        match self {
            Self::ProInstantTriggers => InputIniSettings {
                preset_label: self.name().into(),
                trigger_deadzone: 0.02,
                look_scale: 22.0,
                tap_time: 0.30,
                double_tap_time: 0.22,
                raw_mouse_input: true,
            },
            Self::FastSwivelQuickTap => InputIniSettings {
                preset_label: self.name().into(),
                trigger_deadzone: 0.01,
                look_scale: 28.0,
                tap_time: 0.22,
                double_tap_time: 0.20,
                raw_mouse_input: true,
            },
            Self::VanillaDefault => InputIniSettings {
                preset_label: self.name().into(),
                ..InputIniSettings::default()
            },
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputIniSettings {
    pub preset_label: String,
    /// `GamepadDeadzones` `DeadZone` for `LeftTriggerAxis` & `RightTriggerAxis` (`0.00..=0.30`, default `0.10`).
    pub trigger_deadzone: f32,
    /// `GamepadLookScale` in `[TAGame.PlayerInput_TA]` (`5.0..=40.0`, default `20.0`).
    pub look_scale: f32,
    /// `TapTime` in `[TAGame.PlayerInput_TA]` (`0.10..=0.80`, default `0.50`).
    pub tap_time: f32,
    /// `DoubleTapTime` in `[TAGame.PlayerInput_TA]` (`0.10..=0.50`, default `0.25`).
    pub double_tap_time: f32,
    /// Inverse of `[Engine.PlayerInput] bEnableMouseSmoothing` (`true` => `bEnableMouseSmoothing=false`).
    #[serde(default = "default_true")]
    pub raw_mouse_input: bool,
}

impl Default for InputIniSettings {
    fn default() -> Self {
        Self {
            preset_label: "Current TAInput.ini".into(),
            trigger_deadzone: 0.10,
            look_scale: 20.0,
            tap_time: 0.50,
            double_tap_time: 0.25,
            raw_mouse_input: true,
        }
    }
}

fn fmt_f32_clean(v: f32) -> String {
    let s = format!("{:.3}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.contains('.') {
        trimmed.to_string()
    } else if s.contains('.') {
        format!("{}.0", trimmed)
    } else {
        trimmed.to_string()
    }
}

const STANDARD_TRIGGER_PAIRS: [(&str, &str); 6] = [
    ("IPT_360", "XboxTypeS_LeftTriggerAxis"),
    ("IPT_360", "XboxTypeS_RightTriggerAxis"),
    ("IPT_PS4", "XboxTypeS_LeftTriggerAxis"),
    ("IPT_PS4", "XboxTypeS_RightTriggerAxis"),
    ("IPT_XBOX_ONE", "XboxTypeS_LeftTriggerAxis"),
    ("IPT_XBOX_ONE", "XboxTypeS_RightTriggerAxis"),
];

struct TriggerEntry<'a> {
    controller: Option<&'a str>,
    axis: &'a str,
    value: std::ops::Range<usize>,
}

fn trigger_entry(line: &str) -> Option<TriggerEntry<'_>> {
    let (key, rhs) = line.split_once('=')?;
    if !key.trim().trim_start_matches(['+', '.']).eq_ignore_ascii_case("GamepadDeadzones") {
        return None;
    }
    let mut controller = None;
    let mut axis = None;
    let mut range = None;
    let mut offset = line.len() - rhs.len();
    let data = rhs.split([';', '#']).next()?;
    for part in data.split([',', '(', ')']) {
        if let Some((field, value)) = part.split_once('=') {
            let field = field.trim();
            let v = value.trim().trim_matches('"');
            if field.eq_ignore_ascii_case("Key") {
                axis = Some(v);
            } else if field.eq_ignore_ascii_case("Type") {
                controller = Some(v);
            } else if field.eq_ignore_ascii_case("DeadZone") {
                if !v.parse::<f32>().ok()?.is_finite() {
                    return None;
                }
                let index = offset + part.len() - value.len() + value.find(v)?;
                range = Some(index..index + v.len());
            }
        }
        offset += part.len() + 1;
    }
    let axis = axis?;
    if !STANDARD_TRIGGER_PAIRS.iter().any(|(_, key)| axis.eq_ignore_ascii_case(key)) {
        return None;
    }
    Some(TriggerEntry { controller, axis, value: range? })
}

fn parse_trigger_deadzone_line(line: &str) -> Option<f32> {
    line[trigger_entry(line)?.value].parse().ok()
}

fn patch_trigger_deadzone_line(line: &str, new_dz: f32) -> Option<String> {
    let mut out = line.to_owned();
    out.replace_range(trigger_entry(line)?.value, &fmt_f32_clean(new_dz.clamp(0.0, 0.45)));
    Some(out)
}

/// A file can contain only one trigger or split its entries across repeated sections.
fn missing_triggers(text: &str) -> [bool; STANDARD_TRIGGER_PAIRS.len()] {
    let mut missing = [true; STANDARD_TRIGGER_PAIRS.len()];
    let mut in_player_input = false;
    for line in text.lines().map(str::trim) {
        if let Some(line) = ini_section(line) {
            in_player_input = line.eq_ignore_ascii_case("[TAGame.PlayerInput_TA]");
        } else if in_player_input {
            if let Some(entry) = trigger_entry(line) {
                for (i, (controller, key)) in STANDARD_TRIGGER_PAIRS.iter().enumerate() {
                    if entry.axis.eq_ignore_ascii_case(key)
                        && entry.controller.is_none_or(|v| v.eq_ignore_ascii_case(controller))
                    {
                        missing[i] = false;
                    }
                }
            }
        }
    }
    missing
}

pub fn parse_input_ini_text(txt: &str) -> InputIniSettings {
    let clean = txt.strip_prefix('\u{feff}').unwrap_or(txt);
    let mut out = InputIniSettings::default();
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Sec {
        Other,
        EngineInput,
        TaPlayerInput,
    }
    let mut sec = Sec::Other;
    let mut saw_trigger_dz = false;

    for raw_line in clean.lines() {
        let t = raw_line.trim();
        if let Some(t) = ini_section(t) {
            sec = if t.eq_ignore_ascii_case("[TAGame.PlayerInput_TA]") {
                Sec::TaPlayerInput
            } else if t.eq_ignore_ascii_case("[Engine.PlayerInput]") {
                Sec::EngineInput
            } else {
                Sec::Other
            };
            continue;
        }
        if sec == Sec::Other || t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if sec == Sec::EngineInput {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case("bEnableMouseSmoothing") {
                    let smoothing_on = v.trim().eq_ignore_ascii_case("true") || v.trim() == "1";
                    out.raw_mouse_input = !smoothing_on;
                }
            }
            continue;
        }
        if !saw_trigger_dz {
            if let Some(tdz) = parse_trigger_deadzone_line(t) {
                out.trigger_deadzone = tdz;
                saw_trigger_dz = true;
                continue;
            }
        }
        if let Some((k, v)) = t.split_once('=') {
            let kl = k.trim().to_ascii_lowercase();
            let vf = v.trim().parse::<f32>().ok();
            match (kl.as_str(), vf) {
                ("gamepadlookscale", Some(x)) => out.look_scale = x,
                ("taptime", Some(x)) => out.tap_time = x,
                ("doubletaptime", Some(x)) => out.double_tap_time = x,
                _ => {}
            }
        }
    }
    out
}

/// Patches only the true non-profile-clobbered `[TAGame.PlayerInput_TA]` and `[Engine.PlayerInput]`
/// settings while preserving all custom keybindings, controller presets, and other sections verbatim.
pub fn patch_input_ini_text(txt: &str, cfg: &InputIniSettings) -> String {
    let clean = txt.strip_prefix('\u{feff}').unwrap_or(txt);
    let eol = if clean.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out_lines: Vec<String> = Vec::with_capacity(clean.lines().count() + 16);

    let mut in_player_input = false;
    let mut in_engine_input = false;
    let mut in_scaleform_gm = false;

    let mut saw_player_input_sec = false;
    let mut saw_engine_input_sec = false;
    let mut wrote_mouse_smoothing = false;
    let missing = missing_triggers(clean);
    // [look_scale, tap_time, double_tap_time, missing_triggers_added]
    let mut wrote_ta = [false; 4];

    let mouse_smooth_str = if cfg.raw_mouse_input { "false" } else { "true" };
    let trig_str = fmt_f32_clean(cfg.trigger_deadzone.clamp(0.0, 0.45));

    let flush_ta_missing = |lines: &mut Vec<String>, wrote: &mut [bool; 4]| {
        if !wrote[0] {
            lines.push(format!("GamepadLookScale={}", fmt_f32_clean(cfg.look_scale)));
            wrote[0] = true;
        }
        if !wrote[1] {
            lines.push(format!("TapTime={}", fmt_f32_clean(cfg.tap_time)));
            wrote[1] = true;
        }
        if !wrote[2] {
            lines.push(format!("DoubleTapTime={}", fmt_f32_clean(cfg.double_tap_time)));
            wrote[2] = true;
        }
        if !wrote[3] {
            for ((ipt, key), absent) in STANDARD_TRIGGER_PAIRS.into_iter().zip(missing) {
                if !absent {
                    continue;
                }
                lines.push(format!(
                    "GamepadDeadzones=( Type={}, Key={}, DeadZone={} )",
                    ipt, key, trig_str
                ));
            }
            wrote[3] = true;
        }
    };

    for raw_line in clean.lines() {
        let t = raw_line.trim();
        if let Some(t) = ini_section(t) {
            if in_engine_input && !wrote_mouse_smoothing {
                out_lines.push(format!("bEnableMouseSmoothing={}", mouse_smooth_str));
                wrote_mouse_smoothing = true;
            }
            if in_player_input {
                flush_ta_missing(&mut out_lines, &mut wrote_ta);
            }
            in_player_input = t.eq_ignore_ascii_case("[TAGame.PlayerInput_TA]");
            in_engine_input = t.eq_ignore_ascii_case("[Engine.PlayerInput]");
            in_scaleform_gm = t.eq_ignore_ascii_case("[Scaleform.GamepadMouse]");
            if in_player_input {
                saw_player_input_sec = true;
            }
            if in_engine_input {
                saw_engine_input_sec = true;
            }
            out_lines.push(raw_line.to_string());
            continue;
        }

        // Clean up any bogus keys injected into [Scaleform.GamepadMouse] by older versions
        if in_scaleform_gm {
            if let Some((k, _)) = t.split_once('=') {
                let kt = k.trim();
                if kt.eq_ignore_ascii_case("GamepadDeadzone")
                    || kt.eq_ignore_ascii_case("GamepadFreeLookDeadzone")
                {
                    continue;
                }
            }
        }

        if in_engine_input && !t.starts_with(';') && !t.starts_with('#') {
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case("bEnableMouseSmoothing") {
                    if !wrote_mouse_smoothing {
                        out_lines.push(format!("bEnableMouseSmoothing={}", mouse_smooth_str));
                        wrote_mouse_smoothing = true;
                    }
                    continue;
                }
            }
        }

        if in_player_input && !t.starts_with(';') && !t.starts_with('#') {
            if let Some(patched_trig) = patch_trigger_deadzone_line(raw_line, cfg.trigger_deadzone) {
                out_lines.push(patched_trig);
                continue;
            }
            if let Some((k, _)) = t.split_once('=') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "gamepadlookscale" => {
                        if !wrote_ta[0] {
                            out_lines.push(format!("GamepadLookScale={}", fmt_f32_clean(cfg.look_scale)));
                            wrote_ta[0] = true;
                        }
                        continue;
                    }
                    "taptime" => {
                        if !wrote_ta[1] {
                            out_lines.push(format!("TapTime={}", fmt_f32_clean(cfg.tap_time)));
                            wrote_ta[1] = true;
                        }
                        continue;
                    }
                    "doubletaptime" => {
                        if !wrote_ta[2] {
                            out_lines.push(format!(
                                "DoubleTapTime={}",
                                fmt_f32_clean(cfg.double_tap_time)
                            ));
                            wrote_ta[2] = true;
                        }
                        continue;
                    }
                    _ => {}
                }
            }
        }

        out_lines.push(raw_line.to_string());
    }

    if in_engine_input && !wrote_mouse_smoothing {
        out_lines.push(format!("bEnableMouseSmoothing={}", mouse_smooth_str));
    }
    if in_player_input {
        flush_ta_missing(&mut out_lines, &mut wrote_ta);
    }

    if !saw_engine_input_sec {
        if !out_lines.is_empty() {
            out_lines.push(String::new());
        }
        out_lines.push("[Engine.PlayerInput]".into());
        out_lines.push(format!("bEnableMouseSmoothing={}", mouse_smooth_str));
    }
    if !saw_player_input_sec {
        if !out_lines.is_empty() {
            out_lines.push(String::new());
        }
        out_lines.push("[TAGame.PlayerInput_TA]".into());
        let mut fresh = [false; 4];
        flush_ta_missing(&mut out_lines, &mut fresh);
    }

    let mut joined = out_lines.join(eol);
    joined.push_str(eol);
    joined
}

/// Returns `(settings, is_readonly, has_backup)` for the live `TAInput.ini`.
pub fn read_current_input_settings() -> Option<(InputIniSettings, bool, bool)> {
    let p = ta_input_ini_path()?;
    if !p.is_file() {
        return None;
    }
    let ro = fs::metadata(&p).map(|m| m.permissions().readonly()).unwrap_or(false);
    let has_bak = ta_input_bak_path(&p).is_file();
    let txt = crate::graphics_ini::read_ini_text_lossy(&p).ok()?;
    Some((parse_input_ini_text(&txt), ro, has_bak))
}

fn set_readonly_flag(p: &Path, readonly: bool) -> Result<(), String> {
    let mut perm = fs::metadata(p).map_err(|e| e.to_string())?.permissions();
    if perm.readonly() != readonly {
        perm.set_readonly(readonly);
        fs::set_permissions(p, perm).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const INPUT_INI_ABSENT_MARKER: &[u8] = b"; RLSWAPPER_ABSENT_ORIGINAL\r\n";

fn backup_input_ini_if_needed(ini: &Path, bak: &Path) -> Result<(), String> {
    if bak.is_file() {
        return Ok(());
    }
    if ini.is_file() {
        crate::upk_engine::atomic_copy_file(ini, bak)
            .map_err(|e| format!("Failed creating TAInput backup: {e}"))?;
    } else {
        crate::upk_engine::atomic_write_bytes(bak, INPUT_INI_ABSENT_MARKER)
            .map_err(|e| format!("Failed creating TAInput backup marker: {e}"))?;
    }
    Ok(())
}

pub fn apply_input_ini_settings(cfg: &InputIniSettings, lock_readonly: bool) -> Result<String, String> {
    let ini = ta_input_ini_path().ok_or("Could not locate Rocket League Config folder.")?;
    if !ini.is_file() {
        return Err(format!("TAInput.ini not found at {}", ini.display()));
    }
    let (orig, encoding) = crate::graphics_ini::read_ini_for_edit(&ini)?;
    let patched = patch_input_ini_text(&orig, cfg);
    let bak = ta_input_bak_path(&ini);
    let created_bak = !bak.is_file();
    backup_input_ini_if_needed(&ini, &bak)?;
    let write_res = encoding.write(&ini, &patched)
        .map_err(|e| format!("Failed writing TAInput.ini: {e}"));
    if let Err(e) = write_res {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(e);
    }
    if lock_readonly {
        set_readonly_flag(&ini, true)?;
    }
    Ok(format!(
        "Applied TAInput.ini engine controls (Trigger {:.2}, Swivel {:.1}, Tap {:.2}s{}{})",
        cfg.trigger_deadzone,
        cfg.look_scale,
        cfg.tap_time,
        if cfg.raw_mouse_input { ", Raw Mouse" } else { "" },
        if lock_readonly { " [READ-ONLY]" } else { "" }
    ))
}

pub fn restore_input_ini_backup() -> Result<String, String> {
    let ini = ta_input_ini_path().ok_or("Could not locate Rocket League Config folder.")?;
    let bak = ta_input_bak_path(&ini);
    if !bak.is_file() {
        return Err("No TAInput.ini.swapper-bak backup found.".into());
    }
    let was_absent = fs::read(&bak)
        .map_err(|e| format!("Failed reading TAInput.ini backup: {e}"))? == INPUT_INI_ABSENT_MARKER;
    if was_absent {
        if ini.is_file() {
            crate::upk_engine::remove_file_checked(&ini)
                .map_err(|e| format!("Failed removing created TAInput.ini: {e}"))?;
        }
    } else {
        crate::upk_engine::atomic_copy_file(&bak, &ini)
            .map_err(|e| format!("Failed restoring TAInput.ini: {e}"))?;
        set_readonly_flag(&ini, false)?;
    }
    crate::upk_engine::remove_file_checked(&bak)
        .map_err(|e| format!("Restored TAInput.ini, but failed removing backup file: {e}"))?;
    Ok("Restored original TAInput.ini from backup".into())
}

pub fn import_custom_input_ini(src: &Path, lock_readonly: bool) -> Result<String, String> {
    let ini = ta_input_ini_path().ok_or("Could not locate Rocket League Config folder.")?;
    let (txt, encoding) = crate::graphics_ini::read_ini_for_edit(src)?;
    if !crate::graphics_ini::has_ini_settings(&txt, &["[TAGame.PlayerInput_TA]", "[Engine.PlayerInput]"]) {
        return Err("Select an input INI with settings under [TAGame.PlayerInput_TA] or [Engine.PlayerInput].".into());
    }
    if let Some(parent) = ini.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bak = ta_input_bak_path(&ini);
    let created_bak = !bak.is_file();
    backup_input_ini_if_needed(&ini, &bak)?;
    let write_res = encoding.write(&ini, &txt)
        .map_err(|e| format!("Failed writing TAInput.ini: {e}"));
    if let Err(e) = write_res {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(e);
    }
    if lock_readonly {
        set_readonly_flag(&ini, true)?;
    }
    Ok(format!(
        "Imported {} -> TAInput.ini",
        src.file_name().unwrap_or_default().to_string_lossy()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_partial_trigger_config_keeps_sticks_and_updates_both_axes() {
        let sample = "[TAGame.PlayerInput_TA]\nGamepadDeadzones=(Type=IPT_PS4,Key=XboxTypeS_LeftX,DeadZone=0.31) ; TriggerAxis settings below\nGamepadDeadzones=(Key=\"XboxTypeS_RightTriggerAxis\", Type=IPT_PS4, DeadZone=0.05)\n";
        assert_eq!(parse_input_ini_text(sample).trigger_deadzone, 0.05);
        let cfg = InputIniSettings { trigger_deadzone: 0.2, ..Default::default() };
        let patched = patch_input_ini_text(sample, &cfg);
        assert!(patched.contains("LeftX,DeadZone=0.31)"));
        assert_eq!(patched.matches("DeadZone=0.2").count(), 6);
        assert_eq!(patched.matches("RightTriggerAxis").count(), 3);
        assert_eq!(patched.matches("LeftTriggerAxis").count(), 3);
        assert_eq!(patch_input_ini_text(&patched, &cfg), patched);
    }

    #[test]
    fn controller_sections_with_comments_do_not_leak_or_duplicate_triggers() {
        let input = "[TAGame.PlayerInput_TA] ; first\nGamepadDeadzones=(Type=IPT_PS4,Key=XboxTypeS_LeftTriggerAxis,DeadZone=0.1)\n[Other] ; preserve\nTapTime=42\n[TAGame.PlayerInput_TA]\n+GamepadDeadzones=(Type=IPT_PS4,Key=XboxTypeS_RightTriggerAxis,DeadZone=0.1)\n";
        let cfg = InputIniSettings { trigger_deadzone: 0.25, ..Default::default() };
        let patched = patch_input_ini_text(input, &cfg);
        assert_eq!(patched.matches("DeadZone=0.25").count(), 6);
        assert!(patched.contains("[Other] ; preserve\nTapTime=42\n"));
        assert_eq!(patch_input_ini_text(&patched, &cfg), patched);
    }

    #[test]
    fn spaced_trigger_value_is_replaced_once() {
        let cfg = InputIniSettings { trigger_deadzone: 0.2, ..Default::default() };
        for space in ["", " ", "  ", "\t"] {
            let txt = format!("[TAGame.PlayerInput_TA]\n  GamepadDeadzones=(Key=XboxTypeS_LeftTriggerAxis, DeadZone{space}={space}0.1 )\n");
            let out = patch_input_ini_text(&txt, &cfg);
            assert!(out.contains(&format!("DeadZone{space}={space}0.2 )")));
            assert_eq!(parse_input_ini_text(&out).trigger_deadzone, 0.2);
            assert_eq!(patch_input_ini_text(&out, &cfg), out);
        }
    }

    #[test]
    fn patch_preserves_bindings_and_updates_true_engine_options() {
        let sample = "[Engine.PlayerInput]\r\nbEnableMouseSmoothing=true\r\nBindings=(Command=\"Undo\",Name=Z)\r\n\r\n[Scaleform.GamepadMouse]\r\nX=None\r\nY=None\r\nGamepadDeadzone=0.06\r\n\r\n[TAGame.PlayerInput_TA]\r\nMouseSensitivity=10\r\nGamepadDeadzone=0.3\r\nGamepadLookScale=20\r\nTapTime=0.5\r\nDoubleTapTime=0.25\r\nGamepadDeadzones=( Type=IPT_PS4, Key=XboxTypeS_RightTriggerAxis, DeadZone=0.1 )\r\nPCBindings=( Action=\"ThrottleForward\", Key=\"W\" )\r\n";
        let mut cfg = InputPresetId::FastSwivelQuickTap.config();
        cfg.raw_mouse_input = true;
        let patched = patch_input_ini_text(sample, &cfg);

        assert!(patched.contains("Bindings=(Command=\"Undo\",Name=Z)"));
        assert!(patched.contains("PCBindings=( Action=\"ThrottleForward\", Key=\"W\" )"));
        assert!(patched.contains("bEnableMouseSmoothing=false"));
        assert!(patched.contains("Key=XboxTypeS_RightTriggerAxis, DeadZone=0.01 )"));
        assert!(patched.contains("GamepadLookScale=28.0"));
        assert!(patched.contains("TapTime=0.22"));
        assert!(patched.contains("DoubleTapTime=0.2"));
        // Preserves profile-managed fields untouched and strips bogus Scaleform.GamepadMouse deadzone
        assert!(patched.contains("GamepadDeadzone=0.3"));
        assert_eq!(patched.matches("GamepadDeadzone=").count(), 1);

        let reparsed = parse_input_ini_text(&patched);
        assert!((reparsed.trigger_deadzone - 0.01).abs() < 0.001);
        assert!((reparsed.look_scale - 28.0).abs() < 0.01);
        assert!((reparsed.tap_time - 0.22).abs() < 0.001);
        assert!((reparsed.double_tap_time - 0.20).abs() < 0.001);
        assert!(reparsed.raw_mouse_input);
    }

    #[test]
    fn input_ini_bom_handling_missing_triggers_and_readonly_clearing() {
        let dir = std::env::temp_dir().join("rl_test_input_ini_bom_ro");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let bom_txt = "\u{feff}[TAGame.PlayerInput_TA]\r\nGamepadLookScale=20\r\n";
        let cfg = InputPresetId::ProInstantTriggers.config();
        let patched = patch_input_ini_text(bom_txt, &cfg);
        assert_eq!(
            patched.matches("[TAGame.PlayerInput_TA]").count(),
            1,
            "BOM must not cause duplicate [TAGame.PlayerInput_TA] section:\n{patched}"
        );
        assert_eq!(patched.matches("[Engine.PlayerInput]").count(), 1);
        assert_eq!(patched.matches("GamepadDeadzones=").count(), 6);
        assert!(patched.contains("DeadZone=0.02"));

        let utf16_path = dir.join("TAInput_utf16.ini");
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for cu in patched.encode_utf16() {
            utf16_bytes.extend_from_slice(&cu.to_le_bytes());
        }
        fs::write(&utf16_path, &utf16_bytes).unwrap();
        let decoded = crate::graphics_ini::read_ini_text_lossy(&utf16_path).unwrap();
        let reparsed = parse_input_ini_text(&decoded);
        assert!((reparsed.trigger_deadzone - 0.02).abs() < 0.001);
        assert!((reparsed.look_scale - 22.0).abs() < 0.01);

        let ini = dir.join("TAInput.ini");
        let bak = dir.join("TAInput.ini.swapper-bak");
        fs::write(&ini, bom_txt.as_bytes()).unwrap();
        set_readonly_flag(&ini, true).unwrap();
        fs::copy(&ini, &bak).unwrap();
        set_readonly_flag(&bak, false).unwrap();
        fs::remove_file(&bak).expect("clearing readonly on bak must let remove_file succeed");
        let _ = set_readonly_flag(&ini, false);
        let _ = fs::remove_dir_all(&dir);
    }
}
