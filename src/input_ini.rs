//! Rocket League `TAInput.ini` Controller Deadzones, Sensitivities & Bindings Manager.
//!
//! Safely patches targeted fields inside `[TAGame.PlayerInput_TA]` (and `[Scaleform.GamepadMouse]`)
//! inside `Documents\My Games\Rocket League\TAGame\Config\TAInput.ini` while backing up the
//! original `.ini` to `TAInput.ini.swapper-bak` and preserving all custom keybindings verbatim.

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
    CompetitiveTight,
    UltraResponsive,
    VanillaDefault,
}

impl InputPresetId {
    pub const ALL: [Self; 3] = [
        Self::CompetitiveTight,
        Self::UltraResponsive,
        Self::VanillaDefault,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::CompetitiveTight => "Competitive Pro (Tight)",
            Self::UltraResponsive => "Ultra Responsive (Low Deadzone)",
            Self::VanillaDefault => "Vanilla Default (0.30 / 0.10)",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            Self::CompetitiveTight => "Gamepad Deadzone 0.10, Trigger 0.03, FreeLook 0.08, MouseSens 10, Blend 0.0s.",
            Self::UltraResponsive => "Crisp micro-adjustments: Deadzone 0.06, Trigger 0.01, FreeLook 0.06, LookScale 24.",
            Self::VanillaDefault => "Standard Rocket League factory TAInput.ini values (Deadzone 0.30, Trigger 0.10).",
        }
    }

    pub fn config(self) -> InputIniSettings {
        match self {
            Self::CompetitiveTight => InputIniSettings {
                preset_label: self.name().into(),
                gamepad_deadzone: 0.10,
                freelook_deadzone: 0.08,
                trigger_deadzone: 0.03,
                look_scale: 20.0,
                kbm_axis_blend: 0.0,
                mouse_sensitivity: 10.0,
                tap_time: 0.35,
                double_tap_time: 0.25,
            },
            Self::UltraResponsive => InputIniSettings {
                preset_label: self.name().into(),
                gamepad_deadzone: 0.06,
                freelook_deadzone: 0.06,
                trigger_deadzone: 0.01,
                look_scale: 24.0,
                kbm_axis_blend: 0.0,
                mouse_sensitivity: 12.0,
                tap_time: 0.30,
                double_tap_time: 0.20,
            },
            Self::VanillaDefault => InputIniSettings {
                preset_label: self.name().into(),
                ..InputIniSettings::default()
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InputIniSettings {
    pub preset_label: String,
    pub gamepad_deadzone: f32,
    pub freelook_deadzone: f32,
    pub trigger_deadzone: f32,
    pub look_scale: f32,
    pub kbm_axis_blend: f32,
    pub mouse_sensitivity: f32,
    pub tap_time: f32,
    pub double_tap_time: f32,
}

impl Default for InputIniSettings {
    fn default() -> Self {
        Self {
            preset_label: "Current TAInput.ini".into(),
            gamepad_deadzone: 0.30,
            freelook_deadzone: 0.10,
            trigger_deadzone: 0.10,
            look_scale: 20.0,
            kbm_axis_blend: 0.0,
            mouse_sensitivity: 10.0,
            tap_time: 0.50,
            double_tap_time: 0.25,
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

fn parse_trigger_deadzone_line(line: &str) -> Option<f32> {
    let low = line.to_ascii_lowercase();
    if !low.starts_with("gamepaddeadzones=") || !low.contains("deadzone=") {
        return None;
    }
    let idx = low.rfind("deadzone=")? + "deadzone=".len();
    let tail: String = line[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    tail.parse::<f32>().ok()
}

fn patch_trigger_deadzone_line(line: &str, new_dz: f32) -> Option<String> {
    let low = line.to_ascii_lowercase();
    if !low.starts_with("gamepaddeadzones=") {
        return None;
    }
    let idx = low.rfind("deadzone=")? + "deadzone=".len();
    let val_len = line[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .count();
    let val_s = fmt_f32_clean(new_dz.clamp(0.0, 0.45));
    let mut out = String::with_capacity(line.len() + 8);
    out.push_str(&line[..idx]);
    out.push_str(&val_s);
    out.push_str(&line[idx + val_len..]);
    Some(out)
}

pub fn parse_input_ini_text(txt: &str) -> InputIniSettings {
    let clean = txt.strip_prefix('\u{feff}').unwrap_or(txt);
    let mut out = InputIniSettings::default();
    let mut in_player_input = false;
    let mut saw_trigger_dz = false;
    for raw_line in clean.lines() {
        let t = raw_line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            in_player_input = t.eq_ignore_ascii_case("[TAGame.PlayerInput_TA]");
            continue;
        }
        if !in_player_input || t.is_empty() || t.starts_with(';') {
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
                ("gamepaddeadzone", Some(x)) => out.gamepad_deadzone = x,
                ("gamepadfreelookdeadzone", Some(x)) => out.freelook_deadzone = x,
                ("gamepadlookscale", Some(x)) => out.look_scale = x,
                ("keyboardaxisblendtime", Some(x)) => out.kbm_axis_blend = x,
                ("mousesensitivity", Some(x)) => out.mouse_sensitivity = x,
                ("taptime", Some(x)) => out.tap_time = x,
                ("doubletaptime", Some(x)) => out.double_tap_time = x,
                _ => {}
            }
        }
    }
    out
}

/// Patches `[TAGame.PlayerInput_TA]` fields while preserving all bindings, aliases, and other INI sections verbatim.
pub fn patch_input_ini_text(txt: &str, cfg: &InputIniSettings) -> String {
    let clean = txt.strip_prefix('\u{feff}').unwrap_or(txt);
    let eol = if clean.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out_lines: Vec<String> = Vec::with_capacity(clean.lines().count() + 16);
    let mut in_player_input = false;
    let mut in_scaleform_gm = false;
    let mut saw_section = false;
    let mut wrote = [false; 7];

    let flush_missing = |lines: &mut Vec<String>, wrote: &mut [bool; 7]| {
        if !wrote[0] {
            lines.push(format!("GamepadDeadzone={}", fmt_f32_clean(cfg.gamepad_deadzone)));
            wrote[0] = true;
        }
        if !wrote[1] {
            lines.push(format!("GamepadFreeLookDeadzone={}", fmt_f32_clean(cfg.freelook_deadzone)));
            wrote[1] = true;
        }
        if !wrote[2] {
            lines.push(format!("GamepadLookScale={}", fmt_f32_clean(cfg.look_scale)));
            wrote[2] = true;
        }
        if !wrote[3] {
            lines.push(format!("KeyboardAxisBlendTime={}", fmt_f32_clean(cfg.kbm_axis_blend)));
            wrote[3] = true;
        }
        if !wrote[4] {
            lines.push(format!("MouseSensitivity={}", fmt_f32_clean(cfg.mouse_sensitivity)));
            wrote[4] = true;
        }
        if !wrote[5] {
            lines.push(format!("TapTime={}", fmt_f32_clean(cfg.tap_time)));
            wrote[5] = true;
        }
        if !wrote[6] {
            lines.push(format!("DoubleTapTime={}", fmt_f32_clean(cfg.double_tap_time)));
            wrote[6] = true;
        }
    };

    for raw_line in clean.lines() {
        let t = raw_line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if in_player_input {
                flush_missing(&mut out_lines, &mut wrote);
            }
            in_player_input = t.eq_ignore_ascii_case("[TAGame.PlayerInput_TA]");
            in_scaleform_gm = t.eq_ignore_ascii_case("[Scaleform.GamepadMouse]");
            if in_player_input {
                saw_section = true;
            }
            out_lines.push(raw_line.to_string());
            continue;
        }
        if in_scaleform_gm {
            if let Some((k, _)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case("GamepadDeadzone") {
                    out_lines.push(format!("GamepadDeadzone={}", fmt_f32_clean(cfg.gamepad_deadzone)));
                    continue;
                }
                if k.trim().eq_ignore_ascii_case("GamepadFreeLookDeadzone") {
                    out_lines.push(format!("GamepadFreeLookDeadzone={}", fmt_f32_clean(cfg.freelook_deadzone)));
                    continue;
                }
            }
        }
        if in_player_input {
            if let Some(patched_trig) = patch_trigger_deadzone_line(t, cfg.trigger_deadzone) {
                out_lines.push(patched_trig);
                continue;
            }
            if let Some((k, _)) = t.split_once('=') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "gamepaddeadzone" => {
                        out_lines.push(format!("GamepadDeadzone={}", fmt_f32_clean(cfg.gamepad_deadzone)));
                        wrote[0] = true;
                        continue;
                    }
                    "gamepadfreelookdeadzone" => {
                        out_lines.push(format!("GamepadFreeLookDeadzone={}", fmt_f32_clean(cfg.freelook_deadzone)));
                        wrote[1] = true;
                        continue;
                    }
                    "gamepadlookscale" => {
                        out_lines.push(format!("GamepadLookScale={}", fmt_f32_clean(cfg.look_scale)));
                        wrote[2] = true;
                        continue;
                    }
                    "keyboardaxisblendtime" => {
                        out_lines.push(format!("KeyboardAxisBlendTime={}", fmt_f32_clean(cfg.kbm_axis_blend)));
                        wrote[3] = true;
                        continue;
                    }
                    "mousesensitivity" => {
                        out_lines.push(format!("MouseSensitivity={}", fmt_f32_clean(cfg.mouse_sensitivity)));
                        wrote[4] = true;
                        continue;
                    }
                    "taptime" => {
                        out_lines.push(format!("TapTime={}", fmt_f32_clean(cfg.tap_time)));
                        wrote[5] = true;
                        continue;
                    }
                    "doubletaptime" => {
                        out_lines.push(format!("DoubleTapTime={}", fmt_f32_clean(cfg.double_tap_time)));
                        wrote[6] = true;
                        continue;
                    }
                    _ => {}
                }
            }
        }
        out_lines.push(raw_line.to_string());
    }
    if in_player_input {
        flush_missing(&mut out_lines, &mut wrote);
    } else if !saw_section {
        out_lines.push("[TAGame.PlayerInput_TA]".into());
        let mut fresh = [false; 7];
        flush_missing(&mut out_lines, &mut fresh);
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
    let orig = crate::graphics_ini::read_ini_text_lossy(&ini)?;
    let patched = patch_input_ini_text(&orig, cfg);
    let bak = ta_input_bak_path(&ini);
    let created_bak = !bak.is_file();
    backup_input_ini_if_needed(&ini, &bak)?;
    let write_res: Result<(), String> = (|| {
        set_readonly_flag(&ini, false)?;
        crate::upk_engine::atomic_write_bytes(&ini, patched.as_bytes())
            .map_err(|e| format!("Failed writing TAInput.ini: {e}"))?;
        Ok(())
    })();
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
        "Applied TAInput.ini controls (Deadzone {:.2}, Trigger {:.2}{})",
        cfg.gamepad_deadzone,
        cfg.trigger_deadzone,
        if lock_readonly { ", Read-Only locked" } else { "" }
    ))
}

pub fn restore_input_ini_backup() -> Result<String, String> {
    let ini = ta_input_ini_path().ok_or("Could not locate Rocket League Config folder.")?;
    let bak = ta_input_bak_path(&ini);
    if !bak.is_file() {
        return Err("No TAInput.ini.swapper-bak backup found.".into());
    }
    if ini.is_file() {
        set_readonly_flag(&ini, false)?;
    }
    let was_absent = fs::read(&bak).is_ok_and(|b| b == INPUT_INI_ABSENT_MARKER);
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
    let txt = crate::graphics_ini::read_ini_text_lossy(src)?;
    if !txt.contains('[') {
        return Err("Selected file does not look like a valid Rocket League .ini file.".into());
    }
    if let Some(parent) = ini.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bak = ta_input_bak_path(&ini);
    let created_bak = !bak.is_file();
    backup_input_ini_if_needed(&ini, &bak)?;
    let write_res: Result<(), String> = (|| {
        if ini.is_file() {
            set_readonly_flag(&ini, false)?;
        }
        crate::upk_engine::atomic_write_bytes(&ini, txt.as_bytes())
            .map_err(|e| format!("Failed writing TAInput.ini: {e}"))?;
        Ok(())
    })();
    if let Err(e) = write_res {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(e);
    }
    if lock_readonly {
        set_readonly_flag(&ini, true)?;
    }
    Ok(format!("Imported {} -> TAInput.ini", src.file_name().unwrap_or_default().to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_preserves_bindings_and_updates_deadzones() {
        let sample = "[Engine.PlayerInput]\r\nBindings=(Command=\"Undo\",Name=Z)\r\n\r\n[TAGame.PlayerInput_TA]\r\nMouseSensitivity=10\r\nGamepadDeadzone=0.3\r\nGamepadFreeLookDeadzone=0.1\r\nGamepadLookScale=20\r\nKeyboardAxisBlendTime=0\r\nGamepadDeadzones=( Type=IPT_PS4, Key=XboxTypeS_RightTriggerAxis, DeadZone=0.1 )\r\nPCBindings=( Action=\"ThrottleForward\", Key=\"W\" )\r\n";
        let cfg = InputPresetId::UltraResponsive.config();
        let patched = patch_input_ini_text(sample, &cfg);
        assert!(patched.contains("Bindings=(Command=\"Undo\",Name=Z)"));
        assert!(patched.contains("PCBindings=( Action=\"ThrottleForward\", Key=\"W\" )"));
        assert!(patched.contains("GamepadDeadzone=0.06"));
        assert!(patched.contains("Key=XboxTypeS_RightTriggerAxis, DeadZone=0.01 )"));
        let reparsed = parse_input_ini_text(&patched);
        assert!((reparsed.gamepad_deadzone - 0.06).abs() < 0.001);
        assert!((reparsed.trigger_deadzone - 0.01).abs() < 0.001);
        assert!((reparsed.look_scale - 24.0).abs() < 0.01);
    }

    #[test]
    fn input_ini_bom_handling_and_readonly_attr_clearing() {
        let dir = std::env::temp_dir().join("rl_test_input_ini_bom_ro");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. UTF-8 BOM before [TAGame.PlayerInput_TA] must NOT produce a duplicate section header
        let bom_txt = "\u{feff}[TAGame.PlayerInput_TA]\r\nGamepadDeadzone=0.3\r\n";
        let cfg = InputPresetId::UltraResponsive.config();
        let patched = patch_input_ini_text(bom_txt, &cfg);
        assert_eq!(
            patched.matches("[TAGame.PlayerInput_TA]").count(),
            1,
            "BOM must not cause duplicate [TAGame.PlayerInput_TA] section:\n{patched}"
        );
        assert!(patched.contains("GamepadDeadzone=0.06"));

        // 2. UTF-16 LE BOM file read via read_ini_text_lossy
        let utf16_path = dir.join("TAInput_utf16.ini");
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for cu in bom_txt.trim_start_matches('\u{feff}').encode_utf16() {
            utf16_bytes.extend_from_slice(&cu.to_le_bytes());
        }
        fs::write(&utf16_path, &utf16_bytes).unwrap();
        let decoded = crate::graphics_ini::read_ini_text_lossy(&utf16_path).unwrap();
        assert!(decoded.starts_with("[TAGame.PlayerInput_TA]"));
        let reparsed = parse_input_ini_text(&decoded);
        assert!((reparsed.gamepad_deadzone - 0.3).abs() < 0.001);

        // 3. Clearing Read-Only on backup path allows clean removal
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
