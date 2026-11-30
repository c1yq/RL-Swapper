//! Independent Audio-Only Swapper for Rocket Boosts & Goal Explosions (`.upk` `AkBank` + `AkSoundCue` rewire).
//!
//! Swaps ONLY the Wwise soundbank reference (`AkBank` export name) and event names (`StartEvent`/`StopEvent`
//! inside `AkSoundCue`), leaving all particles, meshes, and visual materials 100% untouched.

use super::*;

#[derive(Debug, Clone)]
pub struct AudioCueSpec {
    pub bank_exp_idx: usize,
    pub bank_name: String,
    pub cue_exp_idx: usize,
    pub start_event: String,
    pub stop_event: Option<String>,
}

fn read_fstring_at(bytes: &[u8], off: usize) -> Option<String> {
    if off + 4 > bytes.len() {
        return None;
    }
    let len = read_i32_le(bytes, off);
    if len == 0 {
        return Some(String::new());
    }
    if len > 0 {
        let ulen = len as usize;
        if off + 4 + ulen > bytes.len() {
            return None;
        }
        let s = &bytes[off + 4..off + 4 + ulen];
        let trimmed = s.strip_suffix(&[0]).unwrap_or(s);
        Some(String::from_utf8_lossy(trimmed).to_string())
    } else {
        let chars = (-len) as usize;
        if off + 4 + chars * 2 > bytes.len() {
            return None;
        }
        let u16s: Vec<u16> = bytes[off + 4..off + 4 + chars * 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&w| w != 0)
            .collect();
        Some(String::from_utf16_lossy(&u16s))
    }
}

fn encode_fstring_ansi(s: &str) -> Vec<u8> {
    if s.is_empty() {
        return 0i32.to_le_bytes().to_vec();
    }
    let bytes = s.as_bytes();
    let len = (bytes.len() + 1) as i32;
    let mut out = Vec::with_capacity(4 + bytes.len() + 1);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(bytes);
    out.push(0);
    out
}

/// Inspects a Boost or Goal Explosion `.upk` and returns its primary `AkBank` + `AkSoundCue` audio spec.
pub fn inspect_primary_audio_cue(upk: &UnpackedUpk) -> Option<AudioCueSpec> {
    // Prefer item-specific AkBank (`SFX_Boost_*` or `SFX_GoalExplosion_*`), skipping generic `SFX_GoalEvent` / `SFX_UI_*`
    let mut bank_candidates: Vec<(usize, String)> = Vec::new();
    for (i, e) in upk.exports.iter().enumerate() {
        if upk.export_class_name(e) != "AkBank" {
            continue;
        }
        let nm = upk.resolve_name(e.object_name).to_string();
        let low = nm.to_ascii_lowercase();
        if low.starts_with("sfx_ui_") || low == "sfx_goalevent" {
            continue;
        }
        bank_candidates.push((i, nm));
    }
    if bank_candidates.is_empty() {
        return None;
    }

    for (bank_idx, bank_name) in bank_candidates {
        let bank_ref = (bank_idx as i32) + 1;
        for (ci, ce) in upk.exports.iter().enumerate() {
            if upk.export_class_name(ce) != "AkSoundCue" {
                continue;
            }
            let props = find_export_properties(upk, ce, &upk.file_bytes);
            let mut req_bank = 0i32;
            let mut start_ev: Option<String> = None;
            let mut stop_ev: Option<String> = None;
            for p in props {
                if p.name == "RequiredBank" && p.tag_type == "ObjectProperty" && p.size >= 4 {
                    req_bank = read_i32_le(&upk.file_bytes, ce.serial_offset + p.value_offset);
                } else if p.name == "StartEvent" && p.tag_type == "StrProperty" {
                    start_ev = read_fstring_at(&upk.file_bytes, ce.serial_offset + p.value_offset);
                } else if p.name == "StopEvent" && p.tag_type == "StrProperty" {
                    stop_ev = read_fstring_at(&upk.file_bytes, ce.serial_offset + p.value_offset);
                }
            }
            if req_bank == bank_ref {
                if let Some(se) = start_ev.filter(|s| !s.is_empty()) {
                    return Some(AudioCueSpec {
                        bank_exp_idx: bank_idx,
                        bank_name,
                        cue_exp_idx: ci,
                        start_event: se,
                        stop_event: stop_ev.filter(|s| !s.is_empty()),
                    });
                }
            }
        }
    }
    None
}

fn rewrite_aksoundcue_events(
    upk: &UnpackedUpk,
    cue_exp_idx: usize,
    new_start: &str,
    new_stop: Option<&str>,
    added_names: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
    let exp = &upk.exports[cue_exp_idx];
    let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let mut best: Option<(usize, usize, Vec<crate::upk_engine::ParsedProperty>)> = None;
    for sp in 0..=16.min(orig_ser.len()) {
        let (tail_start, props, ended) = crate::upk_engine::parse_property_stream(upk, orig_ser, sp);
        if ended && !props.is_empty() {
            best = Some((sp, tail_start, props));
            break;
        }
    }
    let (start_pos, tail_start, props) =
        best.ok_or("Could not parse AkSoundCue property stream")?;
    let none_off = tail_start.saturating_sub(8);

    // Replace `StartEvent` and `StopEvent` StrProperties cleanly while keeping all other properties byte-identical
    let mut out = Vec::with_capacity(orig_ser.len() + 64);
    let mut cursor = 0usize;
    let mut wrote_start = false;
    let mut wrote_stop = false;
    let str_prop_ni = ensure_name(upk, added_names, "StrProperty");

    // Walk StrProperty edits in ascending offset order
    for p in &props {
        if p.tag_type == "StrProperty" && (p.name == "StartEvent" || p.name == "StopEvent") {
            let tag_off = p.value_offset.saturating_sub(24);
            let end_off = p.value_offset + p.size;
            if tag_off < cursor || end_off > none_off {
                continue;
            }
            out.extend_from_slice(&orig_ser[cursor..tag_off]);
            if p.name == "StartEvent" {
                let enc = encode_fstring_ansi(new_start);
                out.extend_from_slice(&orig_ser[tag_off..tag_off + 16]);
                out.extend_from_slice(&(enc.len() as i32).to_le_bytes());
                out.extend_from_slice(&0i32.to_le_bytes());
                out.extend_from_slice(&enc);
                wrote_start = true;
            } else if let Some(st) = new_stop {
                let enc = encode_fstring_ansi(st);
                out.extend_from_slice(&orig_ser[tag_off..tag_off + 16]);
                out.extend_from_slice(&(enc.len() as i32).to_le_bytes());
                out.extend_from_slice(&0i32.to_le_bytes());
                out.extend_from_slice(&enc);
                wrote_stop = true;
            }
            cursor = end_off;
        }
    }
    let _ = start_pos;
    out.extend_from_slice(&orig_ser[cursor..none_off]);

    if !wrote_start {
        let nm_ni = ensure_name(upk, added_names, "StartEvent");
        let enc = encode_fstring_ansi(new_start);
        push_fname(&mut out, nm_ni);
        push_fname(&mut out, str_prop_ni);
        out.extend_from_slice(&(enc.len() as i32).to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&enc);
    }
    if let Some(st) = new_stop {
        if !wrote_stop {
            let nm_ni = ensure_name(upk, added_names, "StopEvent");
            let enc = encode_fstring_ansi(st);
            push_fname(&mut out, nm_ni);
            push_fname(&mut out, str_prop_ni);
            out.extend_from_slice(&(enc.len() as i32).to_le_bytes());
            out.extend_from_slice(&0i32.to_le_bytes());
            out.extend_from_slice(&enc);
        }
    }

    // Append original `None` terminator + trailing bytes
    out.extend_from_slice(&orig_ser[none_off..]);
    Ok(out)
}

/// Swaps ONLY the Wwise audio (`AkBank` + `AkSoundCue` event names) from `donor_pkg_name` into
/// `target_pkg_name`, leaving all visual particles, meshes, and materials 100% unchanged!
pub fn swap_item_audio_only(
    cooked_dir: &Path,
    donor_pkg_name: &str,
    target_pkg_name: &str,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if donor_pkg_name.eq_ignore_ascii_case(target_pkg_name) {
        return Err("Select a different sound donor and target item.".into());
    }

    let donor_path = cooked_dir.join(donor_pkg_name);
    let target_path = cooked_dir.join(target_pkg_name);
    if !donor_path.is_file() {
        return Err(format!("Donor package not found: {}", donor_pkg_name));
    }
    if !target_path.is_file() {
        return Err(format!("Target package not found: {}", target_pkg_name));
    }

    // Read donor audio cue from pristine `.bak` when available so chained swaps always read original donor audio
    let donor_bak = bak_path_for(&donor_path);
    let donor_src = if donor_bak.is_file() { donor_bak } else { donor_path };
    let (donor_upk, _) = unpack_upk_from_disk(&donor_src)?;
    let donor_audio = inspect_primary_audio_cue(&donor_upk)
        .ok_or_else(|| format!("No swappable Wwise AkBank/AkSoundCue found in {}", donor_pkg_name))?;

    // Unpack target LIVE file so any visual edits on the target are preserved
    let (target_upk, target_raw) = unpack_upk_from_disk(&target_path)?;
    let target_audio = inspect_primary_audio_cue(&target_upk)
        .ok_or_else(|| format!("No swappable Wwise AkBank/AkSoundCue found in {}", target_pkg_name))?;

    let mut mod_bytes = target_upk.file_bytes.clone();
    let mut added_names = Vec::new();

    // 1. Rename target `AkBank` export to donor's bank name (e.g. `SFX_Boost_Alpha`)
    let new_bank_ni = ensure_name(&target_upk, &mut added_names, &donor_audio.bank_name);
    let bank_exp = &target_upk.exports[target_audio.bank_exp_idx];
    write_i32_le(&mut mod_bytes, bank_exp.raw_offset + 12, new_bank_ni);
    write_i32_le(&mut mod_bytes, bank_exp.raw_offset + 16, 0);

    // 2. Rewrite target `AkSoundCue` StartEvent / StopEvent to donor's Wwise event names
    let new_cue_serial = rewrite_aksoundcue_events(
        &target_upk,
        target_audio.cue_exp_idx,
        &donor_audio.start_event,
        donor_audio.stop_event.as_deref(),
        &mut added_names,
    )?;

    let built = rebuild_upk_with_mod_resized_added_and_names_to_vec(
        &target_raw,
        &target_upk,
        &mod_bytes,
        &[(target_audio.cue_exp_idx, new_cue_serial)],
        &[],
        &added_names,
        &target_upk.key,
    )?;
    verify_written_upk(&built, &target_path, None)?;
    ensure_pristine_before_swap(&target_path)?;
    fs::write(&target_path, built).map_err(|e| e.to_string())?;
    Ok(format!(
        "Swapped audio: {} ({}) -> {} (visuals untouched)",
        donor_audio.bank_name, donor_audio.start_event, target_pkg_name
    ))
}
