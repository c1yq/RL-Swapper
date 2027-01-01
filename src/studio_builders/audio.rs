//! Independent Audio-Only Swapper for Rocket Boosts & Goal Explosions (`.upk` `AkBank` + `AkSoundCue` rewire).
//!
//! Swaps ONLY the Wwise soundbank reference (`AkBank` export name) and event names (`StartEvent`/`StopEvent`
//! inside `AkSoundCue`), leaving all particles, meshes, and visual materials 100% untouched.

use super::*;
use std::collections::HashMap;


#[derive(Debug, Clone)]
pub struct AudioCueSpec {
    pub bank_exp_idx: usize,
    pub bank_name: String,
    pub bank_base_name: String,
    pub bank_name_num: i32,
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
        let chars = len.unsigned_abs() as usize;
        let byte_len = chars.checked_mul(2)?;
        let end = off.checked_add(4)?.checked_add(byte_len)?;
        if end > bytes.len() {
            return None;
        }
        let u16s: Vec<u16> = bytes[off + 4..end]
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
    let mut bank_candidates: Vec<(usize, String, String, i32)> = Vec::new();
    for (i, e) in upk.exports.iter().enumerate() {
        if upk.export_class_name(e) != "AkBank" {
            continue;
        }
        let base_nm = upk.resolve_name(e.object_name).to_string();
        let full_nm = upk.resolve_name_with_num(e.object_name, e.object_name_num);
        let low = full_nm.to_ascii_lowercase();
        if low.starts_with("sfx_ui_") || low == "sfx_goalevent" {
            continue;
        }
        bank_candidates.push((i, full_nm, base_nm, e.object_name_num));
    }
    if bank_candidates.is_empty() {
        return None;
    }

    for (bank_idx, bank_name, bank_base_name, bank_name_num) in bank_candidates {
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
                        bank_base_name,
                        bank_name_num,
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

    // Read donor audio cue from pristine `.bak`/vault when available so chained swaps always read original donor audio
    let donor_src = pristine_source_path_or_live(&donor_path);
    let (donor_upk, _) = unpack_upk_from_disk(&donor_src)?;
    let donor_audio = inspect_primary_audio_cue(&donor_upk)
        .ok_or_else(|| format!("No swappable Wwise AkBank/AkSoundCue found in {}", donor_pkg_name))?;

    // Unpack target LIVE file so any visual edits on the target are preserved
    let (target_upk, target_raw) = unpack_upk_from_disk(&target_path)?;
    let target_audio = inspect_primary_audio_cue(&target_upk)
        .ok_or_else(|| format!("No swappable Wwise AkBank/AkSoundCue found in {}", target_pkg_name))?;

    let mut mod_bytes = target_upk.file_bytes.clone();
    let mut added_names = Vec::new();

    // 1. Rename target `AkBank` export to donor's bank name (preserving UE3 numeric FName suffix, e.g. `SFX_Boost_Rainbow_23`)
    let new_bank_ni = ensure_name(&target_upk, &mut added_names, &donor_audio.bank_base_name);
    let bank_exp = &target_upk.exports[target_audio.bank_exp_idx];
    write_i32_le(&mut mod_bytes, bank_exp.raw_offset + 12, new_bank_ni);
    write_i32_le(&mut mod_bytes, bank_exp.raw_offset + 16, donor_audio.bank_name_num);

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
    commit_swapped_bytes(&target_path, &built)?;
    Ok(format!(
        "Swapped audio: {} ({}) -> {} (visuals untouched)",
        donor_audio.bank_name, donor_audio.start_event, target_pkg_name
    ))
}

// ── Direct Wwise `.bnk` Announcer, Crowd & UI Soundbank Swapper / Muter ──────

#[derive(Debug, Clone)]
pub struct BnkBankEntry {
    pub filename: String,
    pub label: String,
    pub category: &'static str,
    pub size_bytes: u64,
}

fn friendly_bnk_label(filename: &str, category: &str) -> String {
    let mut s = filename.strip_suffix(".bnk").unwrap_or(filename);
    if category == "ANNOUNCER" {
        s = s.strip_prefix("VO_").unwrap_or(s);
    } else {
        for pfx in ["SFX_Amb_", "SFX_AMB_", "SFX_UI_", "SFX_"] {
            if let Some(rest) = s.strip_prefix(pfx) {
                s = rest;
                break;
            }
        }
    }
    let clean = s.replace('_', " ").trim().to_string();
    if clean.is_empty() {
        filename.to_string()
    } else {
        clean
    }
}

/// Lists Wwise `.bnk` soundbanks in `CookedPCConsole` for `"ANNOUNCER"` (`VO_*.bnk`)
/// or `"CROWD_UI"` (`SFX_Amb_*.bnk`, `SFX_AMB_*.bnk`, `SFX_UI_*.bnk`).
pub fn list_bnk_banks(cooked_dir: &Path, category: &str) -> Vec<BnkBankEntry> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let nm = e.file_name().to_string_lossy().to_string();
        let low = nm.to_ascii_lowercase();
        if !low.ends_with(".bnk") {
            continue;
        }
        let matched = match category {
            "ANNOUNCER" => low.starts_with("vo_"),
            "CROWD_UI" => low.starts_with("sfx_amb_") || low.starts_with("sfx_ui_"),
            _ => false,
        };
        if !matched {
            continue;
        }
        let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        out.push(BnkBankEntry {
            label: friendly_bnk_label(&nm, category),
            filename: nm,
            category: if category == "ANNOUNCER" { "ANNOUNCER" } else { "CROWD_UI" },
            size_bytes,
        });
    }
    out.sort_by_cached_key(|a| a.label.to_ascii_lowercase());
    out
}

fn parse_bnk_chunks(raw: &[u8]) -> Result<Vec<([u8; 4], Vec<u8>)>, String> {
    if raw.len() < 8 {
        return Err("Soundbank too small".into());
    }
    let mut off = 0usize;
    let mut chunks = Vec::new();
    while off + 8 <= raw.len() {
        let tag: [u8; 4] = raw[off..off + 4].try_into().map_err(|_| "Bad chunk tag")?;
        let len = crate::upk_engine::read_u32_le(raw, off + 4) as usize;
        let payload_start = off + 8;
        let payload_end = payload_start
            .checked_add(len)
            .ok_or_else(|| "Soundbank chunk overflow".to_string())?;
        if payload_end > raw.len() {
            return Err("Truncated Wwise .bnk chunk".into());
        }
        chunks.push((tag, raw[payload_start..payload_end].to_vec()));
        off = payload_end;
    }
    if chunks.is_empty() || &chunks[0].0 != b"BKHD" {
        return Err("Invalid Wwise .bnk header (missing BKHD)".into());
    }
    Ok(chunks)
}

fn extract_bnk_wems(chunks: &[([u8; 4], Vec<u8>)]) -> Result<Vec<(u32, Vec<u8>)>, String> {
    let didx = chunks
        .iter()
        .find(|(t, _)| t == b"DIDX")
        .map(|(_, p)| p.as_slice())
        .ok_or_else(|| "Source soundbank contains no DIDX audio index (silent/empty bank)".to_string())?;
    let data = chunks
        .iter()
        .find(|(t, _)| t == b"DATA")
        .map(|(_, p)| p.as_slice())
        .ok_or_else(|| "Source soundbank contains no DATA audio payload".to_string())?;
    if didx.len() % 12 != 0 || didx.is_empty() {
        return Err("Source DIDX index is empty or malformed".into());
    }
    let mut wems = Vec::with_capacity(didx.len() / 12);
    for ent in didx.chunks_exact(12) {
        let id = crate::upk_engine::read_u32_le(ent, 0);
        let off = crate::upk_engine::read_u32_le(ent, 4) as usize;
        let sz = crate::upk_engine::read_u32_le(ent, 8) as usize;
        let end = off.checked_add(sz).ok_or_else(|| "WEM offset overflow".to_string())?;
        if end > data.len() {
            return Err("Truncated WEM payload inside DATA chunk".into());
        }
        wems.push((id, data[off..end].to_vec()));
    }
    Ok(wems)
}

fn read_pristine_bnk_or_live(cooked_dir: &Path, filename: &str) -> Result<Vec<u8>, String> {
    let live = cooked_dir.join(filename);
    let src = pristine_source_path_or_live(&live);
    if src.is_file() {
        return fs::read(&src).map_err(|e| format!("Failed reading {}: {e}", src.display()));
    }
    Err(format!("Soundbank not found: {}", filename))
}

fn extract_hirc_plugin_ids(hirc: &[u8]) -> HashMap<u32, u32> {
    let mut map = HashMap::new();
    if hirc.len() < 4 {
        return map;
    }
    let count = crate::upk_engine::read_u32_le(hirc, 0) as usize;
    let mut pos = 4usize;
    for _ in 0..count {
        if pos + 5 > hirc.len() {
            break;
        }
        let obj_type = hirc[pos];
        let obj_size = crate::upk_engine::read_u32_le(hirc, pos + 1) as usize;
        if pos + 5 + obj_size > hirc.len() {
            break;
        }
        if obj_type == 2 && obj_size >= 17 && pos + 22 <= hirc.len() {
            let plug = crate::upk_engine::read_u32_le(hirc, pos + 9);
            let stream_type = hirc[pos + 13];
            let source_id = crate::upk_engine::read_u32_le(hirc, pos + 14);
            if stream_type == 0 {
                map.insert(source_id, plug);
            }
        }
        pos += 5 + obj_size;
    }
    map
}

fn detect_wem_hirc_plugin_id(wem: &[u8]) -> Option<u32> {
    inspect_wem_header(wem).map(|(_, _, _, fmt_tag)| match fmt_tag {
        0xFFFF => 0x0004_0001,          // Wwise Vorbis
        0x0002 | 0x0069 => 0x0002_0001, // Wwise IMA ADPCM
        0x3041 => 0x0013_0001,          // Wwise Opus
        _ => 0x0001_0001,               // Wwise PCM
    })
}

/// Updates `CAkSound` (`type == 2`) `uInMemoryMediaSize` and optional `ulPluginID` inside a `HIRC` chunk
/// for each replaced `sourceID` (`stream_type == 0`, in-memory `DATA` bank).
pub fn patch_hirc_for_replaced_wems(
    hirc: &[u8],
    updates: &HashMap<u32, (u32, Option<u32>)>,
) -> Vec<u8> {
    if hirc.len() < 4 || updates.is_empty() {
        return hirc.to_vec();
    }
    let mut out = hirc.to_vec();
    let count = crate::upk_engine::read_u32_le(&out, 0) as usize;
    let mut pos = 4usize;
    for _ in 0..count {
        if pos + 5 > out.len() {
            break;
        }
        let obj_type = out[pos];
        let obj_size = crate::upk_engine::read_u32_le(&out, pos + 1) as usize;
        let body_end = pos.saturating_add(5).saturating_add(obj_size);
        if body_end > out.len() {
            break;
        }
        // CAkSound layout: [obj_id:4][ulPluginID:4][StreamType:1][sourceID:4][uInMemoryMediaSize:4]...
        if obj_type == 2 && obj_size >= 17 && pos + 22 <= out.len() {
            let stream_type = out[pos + 13];
            let source_id = crate::upk_engine::read_u32_le(&out, pos + 14);
            if stream_type == 0 {
                if let Some(&(new_size, new_plug)) = updates.get(&source_id) {
                    if let Some(plug) = new_plug {
                        out[pos + 9..pos + 13].copy_from_slice(&plug.to_le_bytes());
                    }
                    out[pos + 18..pos + 22].copy_from_slice(&new_size.to_le_bytes());
                }
            }
        }
        pos = body_end;
    }
    out
}

/// Replaces the embedded `.wem` audio streams inside `target_bnk` with the `.wem` streams from `donor_bnk`
/// while preserving `target_bnk`'s exact `BKHD` header, `DIDX` media IDs, and patched `HIRC` media sizes.
pub fn swap_bnk_audio_streams(
    cooked_dir: &Path,
    donor_bnk: &str,
    target_bnk: &str,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if donor_bnk.eq_ignore_ascii_case(target_bnk) {
        return Err("Select a different donor and target soundbank.".into());
    }

    let donor_raw = read_pristine_bnk_or_live(cooked_dir, donor_bnk)?;
    let target_raw = read_pristine_bnk_or_live(cooked_dir, target_bnk)?;
    let donor_chunks = parse_bnk_chunks(&donor_raw)?;
    let donor_wems = extract_bnk_wems(&donor_chunks)?;
    if donor_wems.is_empty() {
        return Err(format!("{} contains no playable audio streams.", donor_bnk));
    }

    let target_chunks = parse_bnk_chunks(&target_raw)?;
    let target_entries: Vec<u32> = target_chunks
        .iter()
        .find(|(t, _)| t == b"DIDX")
        .map(|(_, d)| {
            d.chunks_exact(12)
                .map(|ent| crate::upk_engine::read_u32_le(ent, 0))
                .collect()
        })
        .unwrap_or_default();
    if target_entries.is_empty() {
        return Err(format!(
            "{} is already a header-only silent bank (restore it or pick an active bank).",
            target_bnk
        ));
    }

    let donor_hirc_plugins: HashMap<u32, u32> = donor_chunks
        .iter()
        .find(|(t, _)| t == b"HIRC")
        .map(|(_, h)| extract_hirc_plugin_ids(h))
        .unwrap_or_default();
    let mut new_didx = Vec::with_capacity(target_entries.len() * 12);
    let mut new_data = Vec::new();
    let mut hirc_updates: HashMap<u32, (u32, Option<u32>)> = HashMap::new();
    for (idx, orig_id) in target_entries.iter().enumerate() {
        while new_data.len() % 16 != 0 {
            new_data.push(0);
        }
        let off = new_data.len() as u32;
        let (donor_wem_id, ref payload) = donor_wems[idx % donor_wems.len()];
        new_data.extend_from_slice(payload);
        new_didx.extend_from_slice(&orig_id.to_le_bytes());
        new_didx.extend_from_slice(&off.to_le_bytes());
        new_didx.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        let plugin_id = donor_hirc_plugins
            .get(&donor_wem_id)
            .copied()
            .or_else(|| detect_wem_hirc_plugin_id(payload));
        hirc_updates.insert(*orig_id, (payload.len() as u32, plugin_id));
    }

    let mut out = Vec::with_capacity(new_data.len() + new_didx.len() + 8192);
    for (tag, payload) in &target_chunks {
        out.extend_from_slice(tag);
        if tag == b"DIDX" {
            out.extend_from_slice(&(new_didx.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_didx);
        } else if tag == b"DATA" {
            out.extend_from_slice(&(new_data.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_data);
        } else if tag == b"HIRC" {
            let patched = patch_hirc_for_replaced_wems(payload, &hirc_updates);
            out.extend_from_slice(&(patched.len() as u32).to_le_bytes());
            out.extend_from_slice(&patched);
        } else {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(payload);
        }
    }

    parse_bnk_chunks(&out)?;
    let target_live = cooked_dir.join(target_bnk);
    commit_swapped_bytes(&target_live, &out).map_err(|e| format!("Failed writing {}: {e}", target_bnk))?;
    Ok(format!(
        "Swapped {} Wwise sound stream(s): {} -> {}",
        target_entries.len(),
        donor_bnk,
        target_bnk
    ))
}

// ── WEM Duration Inspection, Playback Decoding & Custom Audio Injection ──────

#[derive(Debug, Clone)]
pub struct BnkStreamInfo {
    pub wem_id: u32,
    pub offset: u32,
    pub size: u32,
    pub duration_secs: f32,
    pub sample_rate: u32,
    pub channels: u16,
    pub format_tag: u16,
}

#[derive(Debug, Clone)]
pub struct BnkBankSummary {
    pub filename: String,
    pub label: String,
    pub category: &'static str,
    pub size_bytes: u64,
    pub streams: Vec<BnkStreamInfo>,
    pub primary_duration_secs: f32,
}

#[derive(Debug, Clone)]
pub struct DecodedPcmAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples_i16: Vec<i16>,
    pub duration_secs: f32,
}

pub fn format_duration_short(secs: f32) -> String {
    if !secs.is_finite() || secs <= 0.005 {
        return "--".into();
    }
    if secs < 60.0 {
        format!("{:.2}s", secs)
    } else {
        let total = secs.round() as u32;
        format!("{}:{:02}", total / 60, total % 60)
    }
}

/// Parses a RIFF `.wem` header and returns `(duration_secs, sample_rate, channels, format_tag, bits_per_sample)`.
fn inspect_wem_header_full(wem: &[u8]) -> Option<(f32, u32, u16, u16, u16)> {
    if wem.len() < 28 || &wem[0..4] != b"RIFF" || &wem[8..12] != b"WAVE" {
        return None;
    }
    let mut wp = 12usize;
    let mut fmt_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 16u16;
    let mut vorbis_total_samples = 0u32;
    let mut data_len = 0u32;
    let mut saw_fmt = false;

    while wp + 8 <= wem.len() {
        let tag = &wem[wp..wp + 4];
        let csz = crate::upk_engine::read_u32_le(wem, wp + 4) as usize;
        let ps = wp + 8;
        let pe = ps.saturating_add(csz).min(wem.len());
        if tag == b"fmt " && pe >= ps + 16 {
            fmt_tag = u16::from_le_bytes([wem[ps], wem[ps + 1]]);
            channels = u16::from_le_bytes([wem[ps + 2], wem[ps + 3]]);
            sample_rate = crate::upk_engine::read_u32_le(wem, ps + 4);
            bits_per_sample = u16::from_le_bytes([wem[ps + 14], wem[ps + 15]]);
            if fmt_tag == 0xFFFF && csz >= 0x1C && pe >= ps + 28 {
                // Wwise Vorbis stores `dwTotalSamples` at fmt payload + 24 (`0x18`)
                vorbis_total_samples = crate::upk_engine::read_u32_le(wem, ps + 24);
            }
            saw_fmt = true;
        } else if tag == b"vorb" && pe >= ps + 4 {
            vorbis_total_samples = crate::upk_engine::read_u32_le(wem, ps);
        } else if tag == b"data" {
            data_len = csz as u32;
        }
        let step = 8usize.saturating_add(csz).saturating_add(csz & 1);
        if step == 0 {
            break;
        }
        wp = wp.saturating_add(step);
    }

    if !saw_fmt || sample_rate == 0 || channels == 0 {
        return None;
    }
    let dur = if fmt_tag == 0xFFFF && vorbis_total_samples > 0 {
        vorbis_total_samples as f32 / sample_rate as f32
    } else if data_len > 0 {
        let bps = (bits_per_sample.max(8) / 8) as u64;
        let byte_rate = (sample_rate as u64) * (channels as u64) * bps;
        if byte_rate > 0 {
            (data_len as f64 / byte_rate as f64) as f32
        } else {
            0.0
        }
    } else {
        0.0
    };
    Some((dur, sample_rate, channels, fmt_tag, bits_per_sample))
}

/// Parses a RIFF `.wem` header and returns `(duration_secs, sample_rate, channels, format_tag)`.
pub fn inspect_wem_header(wem: &[u8]) -> Option<(f32, u32, u16, u16)> {
    let (dur, sr, ch, ft, _) = inspect_wem_header_full(wem)?;
    Some((dur, sr, ch, ft))
}

fn classify_bnk_category(filename: &str) -> &'static str {
    let low = filename.to_ascii_lowercase();
    if low.starts_with("vo_") {
        "ANNOUNCER"
    } else if low.starts_with("sfx_amb_") || low.starts_with("sfx_ui_") {
        "CROWD_UI"
    } else if low.starts_with("sfx_boost_") {
        "BOOST"
    } else if low.starts_with("sfx_goalexplosion_") {
        "GOAL"
    } else if matches!(
        low.as_str(),
        "sfx_car_movements.bnk"
            | "sfx_impacts.bnk"
            | "sfx_ball.bnk"
            | "sfx_vehicleelements.bnk"
            | "sfx_goalevent.bnk"
            | "sfx_car_tires.bnk"
            | "sfx_car_burnout.bnk"
    ) {
        "GAMEPLAY"
    } else {
        "OTHER"
    }
}

fn inspect_bnk_streams_fast(raw: &[u8]) -> Vec<BnkStreamInfo> {
    let Ok(chunks) = parse_bnk_chunks(raw) else {
        return Vec::new();
    };
    let Some(didx) = chunks.iter().find(|(t, _)| t == b"DIDX").map(|(_, d)| d.as_slice()) else {
        return Vec::new();
    };
    let Some(data_pos_rel) = chunks.iter().find(|(t, _)| t == b"DATA").map(|(_, d)| d.as_slice()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(didx.len() / 12);
    for ent in didx.chunks_exact(12) {
        let wem_id = crate::upk_engine::read_u32_le(ent, 0);
        let offset = crate::upk_engine::read_u32_le(ent, 4);
        let size = crate::upk_engine::read_u32_le(ent, 8);
        let s = offset as usize;
        let e = s.saturating_add(size as usize);
        if e <= data_pos_rel.len() {
            let (duration_secs, sample_rate, channels, format_tag) =
                inspect_wem_header(&data_pos_rel[s..e]).unwrap_or((0.0, 48000, 1, 0));
            out.push(BnkStreamInfo {
                wem_id,
                offset,
                size,
                duration_secs,
                sample_rate,
                channels,
                format_tag,
            });
        }
    }
    out
}

/// Scans all `.bnk` soundbanks in `cooked_dir` once in parallel and parses stream durations/codecs.
pub fn scan_all_bnk_summaries(cooked_dir: &Path) -> Vec<BnkBankSummary> {
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return Vec::new();
    };
    let paths: Vec<(PathBuf, String, &'static str)> = entries
        .flatten()
        .filter_map(|e| {
            let nm = e.file_name().to_string_lossy().to_string();
            if !nm.to_ascii_lowercase().ends_with(".bnk") {
                return None;
            }
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let cat = classify_bnk_category(&nm);
            Some((p, nm, cat))
        })
        .collect();

    let mut summaries: Vec<BnkBankSummary> = paths
        .into_par_iter()
        .filter_map(|(path, filename, category)| {
            let raw = fs::read(&path).ok()?;
            let size_bytes = raw.len() as u64;
            let streams = inspect_bnk_streams_fast(&raw);
            let primary_duration_secs = streams
                .first()
                .map(|s| s.duration_secs)
                .filter(|&d| d > 0.0)
                .unwrap_or_else(|| streams.iter().map(|s| s.duration_secs).fold(0.0f32, f32::max));
            let label = match category {
                "BOOST" => filename
                    .strip_suffix(".bnk")
                    .unwrap_or(&filename)
                    .strip_prefix("SFX_Boost_")
                    .unwrap_or(&filename)
                    .replace('_', " "),
                "GOAL" => filename
                    .strip_suffix(".bnk")
                    .unwrap_or(&filename)
                    .strip_prefix("SFX_GoalExplosion_")
                    .unwrap_or(&filename)
                    .replace('_', " "),
                "GAMEPLAY" => friendly_bnk_label(&filename, "GAMEPLAY"),
                _ => friendly_bnk_label(&filename, category),
            };
            Some(BnkBankSummary {
                filename,
                label,
                category,
                size_bytes,
                streams,
                primary_duration_secs,
            })
        })
        .collect();

    summaries.sort_by_cached_key(|a| a.label.to_ascii_lowercase());
    summaries
}

fn norm_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Maps a Rocket League cosmetic `.upk` catalog item (`Rocket Boost` or `Goal Explosion`)
/// to its corresponding unencrypted `SFX_Boost_*.bnk` or `SFX_GoalExplosion_*.bnk` summary.
pub fn match_catalog_item_to_bnk<'a>(
    item: &CatalogItem,
    slot_name: &str,
    banks: &'a [BnkBankSummary],
) -> Option<&'a BnkBankSummary> {
    let want_cat = match slot_name {
        "Rocket Boost" => "BOOST",
        "Goal Explosion" => "GOAL",
        _ => return None,
    };
    let mut stem = item
        .asset_package
        .strip_suffix(".upk")
        .or_else(|| item.asset_package.strip_suffix(".UPK"))
        .unwrap_or(&item.asset_package);
    if let Some(s) = stem.strip_suffix("_SF").or_else(|| stem.strip_suffix("_sf")) {
        stem = s;
    }
    let trimmed_pkg = stem
        .strip_prefix("Boost_")
        .or_else(|| stem.strip_prefix("boost_"))
        .or_else(|| stem.strip_prefix("Explosion_"))
        .or_else(|| stem.strip_prefix("explosion_"))
        .or_else(|| stem.strip_prefix("GoalExplosion_"))
        .unwrap_or(stem);
    let mut trimmed_base = trimmed_pkg;
    for col in [
        "_TitaniumWhite", "_SkyBlue", "_ForestGreen", "_BurntSienna", "_Crimson", "_Cobalt",
        "_Saffron", "_Purple", "_Orange", "_Yellow", "_Green", "_Black", "_White", "_Grey",
        "_Pink", "_Blue", "_Lime", "_Red",
    ] {
        if let Some(rest) = trimmed_base.strip_suffix(col) {
            trimmed_base = rest;
            break;
        }
    }
    let pkg_norm = norm_alnum(trimmed_pkg);
    let base_norm = norm_alnum(trimmed_base);
    let prod_norm = norm_alnum(&item.product);

    let bank_stem = |b: &BnkBankSummary| -> String {
        let s = b.filename.strip_suffix(".bnk").unwrap_or(&b.filename);
        let stripped = s
            .strip_prefix("SFX_Boost_")
            .or_else(|| s.strip_prefix("SFX_GoalExplosion_"))
            .unwrap_or(s);
        norm_alnum(stripped)
    };

    for candidate in [&pkg_norm, &base_norm, &prod_norm] {
        if !candidate.is_empty() {
            if let Some(exact) = banks
                .iter()
                .find(|b| b.category == want_cat && bank_stem(b) == *candidate)
            {
                return Some(exact);
            }
        }
    }
    for candidate in [&base_norm, &pkg_norm] {
        if candidate.len() >= 4 {
            if let Some(part) = banks.iter().find(|b| {
                b.category == want_cat && {
                    let bs = bank_stem(b);
                    bs.len() >= 4 && (bs.contains(candidate.as_str()) || candidate.contains(&bs))
                }
            }) {
                return Some(part);
            }
        }
    }
    None
}

/// Inspects a Boost or Goal Explosion `.upk` (`AkBank` export) to resolve its exact `.bnk` filename on disk.
pub fn resolve_upk_primary_bnk_filename(cooked_dir: &Path, upk_pkg_name: &str) -> Option<String> {
    if upk_pkg_name.is_empty() {
        return None;
    }
    let live = cooked_dir.join(upk_pkg_name);
    let src = pristine_source_path_or_live(&live);
    if !src.is_file() {
        return None;
    }
    let (upk, _) = unpack_upk_from_disk(&src).ok()?;
    let cue = inspect_primary_audio_cue(&upk)?;
    let bnk = if cue.bank_name.to_ascii_lowercase().ends_with(".bnk") {
        cue.bank_name
    } else {
        format!("{}.bnk", cue.bank_name)
    };
    if cooked_dir.join(&bnk).is_file() {
        return Some(bnk);
    }
    if let Ok(entries) = fs::read_dir(cooked_dir) {
        for e in entries.flatten() {
            let nm = e.file_name().to_string_lossy().to_string();
            if nm.eq_ignore_ascii_case(&bnk) && e.path().is_file() {
                return Some(nm);
            }
        }
    }
    None
}

/// Builds a standard 16-bit signed PCM `.wav` buffer playable by Win32 `PlaySoundW`.
pub fn build_standard_pcm_wav(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let ch = channels.max(1);
    let sr = sample_rate.max(8000);
    let byte_rate = sr * ch as u32 * 2;
    let block_align = ch * 2;
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // WAVE_FORMAT_PCM
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Downmixes multi-channel surround audio (`3ch`..`8ch`) to stereo and resamples uncommon rates
/// (e.g. `6000`..`36000` Hz) to `48000 Hz` so Win32 `PlaySoundW` plays every decoded sound reliably.
pub fn build_playable_stereo_wav(pcm: &DecodedPcmAudio) -> Vec<u8> {
    let ch = pcm.channels.max(1) as usize;
    let (out_ch, stereo_or_mono): (u16, Vec<f32>) = if ch <= 2 {
        (ch as u16, pcm.samples_i16.iter().map(|&s| s as f32).collect())
    } else {
        let frames = pcm.samples_i16.len() / ch;
        let mut st = Vec::with_capacity(frames * 2);
        for fr in pcm.samples_i16.chunks_exact(ch) {
            let (l, r) = match ch {
                4 => (
                    0.5 * (fr[0] as f32 + fr[2] as f32),
                    0.5 * (fr[1] as f32 + fr[3] as f32),
                ),
                5 => (
                    (fr[0] as f32 + 0.707 * fr[1] as f32 + 0.707 * fr[3] as f32) / 2.2,
                    (fr[2] as f32 + 0.707 * fr[1] as f32 + 0.707 * fr[4] as f32) / 2.2,
                ),
                6 => (
                    (fr[0] as f32 + 0.707 * fr[1] as f32 + 0.707 * fr[3] as f32 + 0.5 * fr[5] as f32) / 2.5,
                    (fr[2] as f32 + 0.707 * fr[1] as f32 + 0.707 * fr[4] as f32 + 0.5 * fr[5] as f32) / 2.5,
                ),
                _ => {
                    let mut sl = 0.0f32;
                    let mut sr = 0.0f32;
                    let mut cl = 0.0f32;
                    let mut cr = 0.0f32;
                    for (idx, &v) in fr.iter().enumerate() {
                        if idx % 2 == 0 {
                            sl += v as f32;
                            cl += 1.0;
                        } else {
                            sr += v as f32;
                            cr += 1.0;
                        }
                    }
                    (sl / cl.max(1.0), sr / cr.max(1.0))
                }
            };
            st.push(l);
            st.push(r);
        }
        (2u16, st)
    };

    let target_sr = if pcm.sample_rate == 44100 || pcm.sample_rate == 48000 {
        pcm.sample_rate
    } else {
        48000
    };
    let c = out_ch as usize;
    let frames = stereo_or_mono.len() / c;
    let out_samples: Vec<i16> = if target_sr == pcm.sample_rate || frames < 2 {
        stereo_or_mono
            .into_iter()
            .map(|v| v.clamp(-32768.0, 32767.0).round() as i16)
            .collect()
    } else {
        let out_frames = ((frames as u64 * target_sr as u64) / pcm.sample_rate.max(1) as u64).max(2) as usize;
        let ratio = (frames - 1) as f64 / (out_frames - 1) as f64;
        let mut resampled = Vec::with_capacity(out_frames * c);
        for of in 0..out_frames {
            let pos = of as f64 * ratio;
            let i0 = (pos.floor() as usize).min(frames - 1);
            let i1 = (i0 + 1).min(frames - 1);
            let frac = (pos - i0 as f64) as f32;
            for k in 0..c {
                let s0 = stereo_or_mono[i0 * c + k];
                let s1 = stereo_or_mono[i1 * c + k];
                let v = s0 * (1.0 - frac) + s1 * frac;
                resampled.push(v.clamp(-32768.0, 32767.0).round() as i16);
            }
        }
        resampled
    };

    build_standard_pcm_wav(target_sr, out_ch, &out_samples)
}

fn decode_symphonia_bytes(bytes: Vec<u8>, ext_hint: &str) -> Result<DecodedPcmAudio, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::errors::Error as SymphoniaError;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    if !ext_hint.is_empty() {
        hint.with_extension(ext_hint);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported or invalid audio stream: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No playable audio track found".to_string())?;
    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(48000);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Audio codec init failed: {e}"))?;

    let mut samples_i16: Vec<i16> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<i16>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else {
            continue;
        };
        if decoded.spec().rate > 0 {
            sample_rate = decoded.spec().rate;
        }
        channels = decoded.spec().channels.count().max(1) as u16;
        let capacity = decoded.capacity() as u64;
        if sample_buf
            .as_ref()
            .map_or(true, |b| (b.capacity() as u64) < capacity * channels as u64)
        {
            sample_buf = Some(SampleBuffer::<i16>::new(capacity, *decoded.spec()));
        }
        if let Some(ref mut buf) = sample_buf {
            buf.copy_interleaved_ref(decoded);
            samples_i16.extend_from_slice(buf.samples());
        }
    }

    if samples_i16.is_empty() {
        return Err("Decoded audio produced 0 samples".into());
    }
    let duration_secs =
        samples_i16.len() as f32 / (sample_rate.max(1) as f32 * channels.max(1) as f32);
    Ok(DecodedPcmAudio {
        sample_rate,
        channels,
        samples_i16,
        duration_secs,
    })
}

fn convert_wwise_vorbis_to_ogg(wem: &[u8]) -> Result<Vec<u8>, String> {
    use ww2ogg::{CodebookLibrary, ForcePacketFormat, WwiseRiffVorbis};

    let try_variant = |use_aotuv: bool,
                       force_fmt: ForcePacketFormat,
                       require_validate: bool|
     -> Result<Vec<u8>, String> {
        let codebooks = if use_aotuv {
            CodebookLibrary::aotuv_codebooks()
        } else {
            CodebookLibrary::default_codebooks()
        }
        .map_err(|e| format!("Codebook load failed: {e}"))?;
        let mut conv = WwiseRiffVorbis::builder(std::io::Cursor::new(wem), codebooks)
            .inline_codebooks(false)
            .full_setup(false)
            .force_packet_format(force_fmt)
            .build()
            .map_err(|e| format!("Wwise Vorbis parse failed: {e}"))?;
        let mut ogg_buf = Vec::with_capacity(wem.len() + 4096);
        conv.generate_ogg(&mut ogg_buf)
            .map_err(|e| format!("Ogg Vorbis rebuild failed: {e}"))?;
        if require_validate {
            ww2ogg::validate(&ogg_buf).map_err(|e| format!("Vorbis validation failed: {e}"))?;
        }
        Ok(ogg_buf)
    };

    try_variant(true, ForcePacketFormat::NoForce, true)
        .or_else(|_| try_variant(false, ForcePacketFormat::NoForce, true))
        .or_else(|_| try_variant(true, ForcePacketFormat::NoForce, false))
        .or_else(|_| try_variant(false, ForcePacketFormat::NoForce, false))
        .or_else(|_| try_variant(true, ForcePacketFormat::ForceNoModPackets, false))
        .or_else(|_| try_variant(false, ForcePacketFormat::ForceNoModPackets, false))
}

/// Decodes a Wwise `.wem` byte buffer (`0xFFFF` Vorbis or `0xFFFE`/`0x0001` PCM) into PCM samples.
pub fn decode_wem_bytes_to_pcm(wem: &[u8]) -> Result<DecodedPcmAudio, String> {
    let (_, sample_rate, channels, fmt_tag, bits_per_sample) =
        inspect_wem_header_full(wem).ok_or_else(|| "Unrecognized RIFF .wem audio header".to_string())?;
    if fmt_tag == 0xFFFF {
        let ogg_bytes = convert_wwise_vorbis_to_ogg(wem)?;
        return decode_symphonia_bytes(ogg_bytes, "ogg");
    }
    if fmt_tag == 0x0001 || fmt_tag == 0xFFFE {
        let mut wp = 12usize;
        while wp + 8 <= wem.len() {
            let tag = &wem[wp..wp + 4];
            let csz = crate::upk_engine::read_u32_le(wem, wp + 4) as usize;
            let ps = wp + 8;
            let pe = ps.saturating_add(csz).min(wem.len());
            if tag == b"data" {
                let raw = &wem[ps..pe];
                let samples: Vec<i16> = match bits_per_sample {
                    8 => raw.iter().map(|&b| ((b as i16) - 128) << 8).collect(),
                    16 => raw
                        .chunks_exact(2)
                        .map(|ch| i16::from_le_bytes([ch[0], ch[1]]))
                        .collect(),
                    24 => raw
                        .chunks_exact(3)
                        .map(|ch| (i32::from_le_bytes([0, ch[0], ch[1], ch[2]]) >> 16) as i16)
                        .collect(),
                    32 => raw
                        .chunks_exact(4)
                        .map(|ch| (i32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]) >> 16) as i16)
                        .collect(),
                    other => {
                        return Err(format!("Unsupported PCM bit depth {other}-bit in .wem"));
                    }
                };
                if samples.is_empty() {
                    return Err("PCM .wem contains 0 audio samples".into());
                }
                let duration_secs =
                    samples.len() as f32 / (sample_rate.max(1) as f32 * channels.max(1) as f32);
                return Ok(DecodedPcmAudio {
                    sample_rate,
                    channels,
                    samples_i16: samples,
                    duration_secs,
                });
            }
            wp = wp.saturating_add(8usize.saturating_add(csz).saturating_add(csz & 1));
        }
        return Err("PCM .wem is missing DATA samples".into());
    }
    Err(format!("Unsupported Wwise .wem codec tag 0x{:04X}", fmt_tag))
}

/// Decodes a user audio file (`.wav`, `.mp3`, `.ogg`, `.flac`, or `.wem`) for preview & custom injection.
/// Returns `(decoded_pcm, optional_raw_wem_bytes)`.
pub fn decode_user_audio_file(path: &Path) -> Result<(DecodedPcmAudio, Option<Vec<u8>>), String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    decode_user_audio_bytes(bytes, &ext)
}

/// Validate or decode embedded preset audio without creating a library file.
pub fn decode_user_audio_bytes(bytes: Vec<u8>, ext: &str) -> Result<(DecodedPcmAudio, Option<Vec<u8>>), String> {
    if ext == "wem" {
        let pcm = decode_wem_bytes_to_pcm(&bytes)?;
        let is_native_wwise_wem = inspect_wem_header_full(&bytes)
            .is_some_and(|(_, _, _, fmt_tag, bps)| fmt_tag == 0xFFFF || (fmt_tag == 0xFFFE && bps == 16));
        return Ok((pcm, is_native_wwise_wem.then_some(bytes)));
    }
    let pcm = decode_symphonia_bytes(bytes, ext)?;
    Ok((pcm, None))
}

/// Extracts stream `stream_idx` from a live `.bnk` file and decodes it to playable stereo 44.1/48 kHz PCM WAV + duration.
pub fn extract_and_decode_bnk_stream_to_wav(
    cooked_dir: &Path,
    bnk_filename: &str,
    stream_idx: usize,
) -> Result<(Vec<u8>, f32), String> {
    let raw = fs::read(cooked_dir.join(bnk_filename))
        .map_err(|e| format!("Failed reading {}: {e}", bnk_filename))?;
    let chunks = parse_bnk_chunks(&raw)?;
    let wems = extract_bnk_wems(&chunks)?;
    let (_, wem) = wems
        .get(stream_idx)
        .ok_or_else(|| format!("Stream #{} not found in {}", stream_idx + 1, bnk_filename))?;
    let pcm = decode_wem_bytes_to_pcm(wem)?;
    let wav = build_playable_stereo_wav(&pcm);
    Ok((wav, pcm.duration_secs))
}

/// Resolves either a direct `.bnk` or a `.upk`'s `AkBank` reference and decodes stream `stream_idx` to playable WAV.
pub fn extract_and_decode_item_or_bnk_preview(
    cooked_dir: &Path,
    bnk_filename_opt: Option<&str>,
    upk_pkg_opt: Option<&str>,
    stream_idx: usize,
) -> Result<(Vec<u8>, f32, String), String> {
    let bnk_name = if let Some(b) = bnk_filename_opt.filter(|s| !s.is_empty()) {
        b.to_string()
    } else if let Some(upk) = upk_pkg_opt.filter(|s| !s.is_empty()) {
        resolve_upk_primary_bnk_filename(cooked_dir, upk)
            .ok_or_else(|| format!("No playable .bnk soundbank linked in {}", upk))?
    } else {
        return Err("No soundbank available to preview".into());
    };
    let (wav, dur) = extract_and_decode_bnk_stream_to_wav(cooked_dir, &bnk_name, stream_idx)?;
    Ok((wav, dur, bnk_name))
}

/// Converts any decoded PCM audio into a Rocket League Wwise-compatible 48 kHz mono 16-bit PCM `.wem`
/// (`wFormatTag = 0xFFFE`, `dwChannelConfig = 0x00004101`, verified against Rocket League's native `.bnk` PCM).
pub fn encode_pcm_to_wwise_wem(pcm: &DecodedPcmAudio) -> Vec<u8> {
    let ch = pcm.channels.max(1) as usize;
    let src_frames = pcm.samples_i16.len() / ch;
    let mut mono: Vec<f32> = Vec::with_capacity(src_frames);
    for frame in pcm.samples_i16.chunks_exact(ch) {
        let sum: i32 = frame.iter().map(|&s| s as i32).sum();
        mono.push((sum as f32) / (ch as f32));
    }

    let resampled_len = if pcm.sample_rate == 48000 || mono.len() < 2 {
        mono.len()
    } else {
        ((mono.len() as u64 * 48000) / pcm.sample_rate.max(1) as u64).max(1) as usize
    };
    let mut pcm48: Vec<i16> = Vec::with_capacity(resampled_len);
    if pcm.sample_rate == 48000 || mono.len() < 2 {
        for s in &mono {
            pcm48.push(s.clamp(-32768.0, 32767.0).round() as i16);
        }
    } else {
        let ratio = (mono.len() - 1) as f64 / (resampled_len.saturating_sub(1).max(1)) as f64;
        for i in 0..resampled_len {
            let pos = (i as f64) * ratio;
            let i0 = (pos.floor() as usize).min(mono.len() - 1);
            let i1 = (i0 + 1).min(mono.len() - 1);
            let frac = (pos - i0 as f64) as f32;
            let v = mono[i0] * (1.0 - frac) + mono[i1] * frac;
            pcm48.push(v.clamp(-32768.0, 32767.0).round() as i16);
        }
    }

    let data_len = (pcm48.len() * 2) as u32;
    // Header layout: RIFF(12) + fmt(8+24) + junk(8+4) + data_hdr(8) = 64 bytes (16-byte aligned!)
    let riff_size = 56u32 + data_len;
    let mut out = Vec::with_capacity(64 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&24u32.to_le_bytes());
    out.extend_from_slice(&0xFFFEu16.to_le_bytes()); // Wwise WAVE_FORMAT_EXTENSIBLE PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&48000u32.to_le_bytes());
    out.extend_from_slice(&96000u32.to_le_bytes()); // 48000 * 1 * 2
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes()); // cbSize
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&0x0000_4101u32.to_le_bytes()); // Wwise mono AkChannelConfig
    out.extend_from_slice(b"junk");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm48 {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CustomAudioEditParams {
    pub trim_start_secs: f32,
    pub trim_end_secs: f32,
    pub gain_db: f32,
    pub fade_out_secs: f32,
}

impl Default for CustomAudioEditParams {
    fn default() -> Self {
        Self {
            trim_start_secs: 0.0,
            trim_end_secs: 0.0,
            gain_db: 0.0,
            fade_out_secs: 0.0,
        }
    }
}

impl CustomAudioEditParams {
    pub fn is_identity(&self, raw_duration: f32) -> bool {
        let trim_start_zero = self.trim_start_secs <= 0.01;
        let trim_end_full = self.trim_end_secs <= 0.0 || (self.trim_end_secs + 0.02 >= raw_duration);
        let gain_unity = self.gain_db.abs() < 0.05;
        let no_fade = self.fade_out_secs <= 0.01;
        trim_start_zero && trim_end_full && gain_unity && no_fade
    }
}

/// Applies start/end trim, gain (dB), and linear trailing fade-out to decoded PCM audio.
pub fn process_pcm_with_edits(pcm: &DecodedPcmAudio, params: &CustomAudioEditParams) -> DecodedPcmAudio {
    let ch = pcm.channels.max(1) as usize;
    let total_frames = pcm.samples_i16.len() / ch;
    if total_frames == 0 {
        return pcm.clone();
    }
    let sr = pcm.sample_rate.max(1) as f32;
    let start_f = ((params.trim_start_secs.max(0.0) * sr).round() as usize).min(total_frames.saturating_sub(1));
    let raw_end_f = if params.trim_end_secs > 0.0 {
        (params.trim_end_secs * sr).round() as usize
    } else {
        total_frames
    };
    let end_f = raw_end_f.clamp(start_f + 1, total_frames);
    let out_frames = end_f - start_f;

    let gain_lin = 10.0f32.powf(params.gain_db.clamp(-24.0, 18.0) / 20.0);
    let fade_frames = ((params.fade_out_secs.max(0.0) * sr).round() as usize).min(out_frames);
    let fade_start = out_frames.saturating_sub(fade_frames);

    let mut out_samples = Vec::with_capacity(out_frames * ch);
    for f in 0..out_frames {
        let fade_mul = if fade_frames > 0 && f >= fade_start {
            let rem = out_frames - f;
            (rem as f32) / (fade_frames as f32)
        } else {
            1.0
        };
        let scale = gain_lin * fade_mul;
        let base = (start_f + f) * ch;
        for c in 0..ch {
            let s = (pcm.samples_i16[base + c] as f32) * scale;
            out_samples.push(s.clamp(-32768.0, 32767.0).round() as i16);
        }
    }
    let duration_secs = out_frames as f32 / sr;
    DecodedPcmAudio {
        sample_rate: pcm.sample_rate,
        channels: pcm.channels,
        samples_i16: out_samples,
        duration_secs,
    }
}

/// Injects a user's custom audio file (`.wav`, `.mp3`, `.ogg`, `.flac`, or `.wem`) into `target_bnk`,
/// replacing either all streams (`stream_index == None`) or a specific stream (`stream_index == Some(i)`).
pub fn inject_custom_sound_into_bnk(
    cooked_dir: &Path,
    target_bnk: &str,
    custom_audio_path: &Path,
    stream_index: Option<usize>,
) -> Result<String, String> {
    inject_custom_sound_into_bnk_with_edits(cooked_dir, target_bnk, custom_audio_path, stream_index, None)
}

/// Injects a user's custom audio file with optional trim/gain/fade edits into `target_bnk`.
pub fn inject_custom_sound_into_bnk_with_edits(
    cooked_dir: &Path,
    target_bnk: &str,
    custom_audio_path: &Path,
    stream_index: Option<usize>,
    edits: Option<&CustomAudioEditParams>,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let (mut pcm, mut raw_wem_opt) = decode_user_audio_file(custom_audio_path)?;
    if let Some(e) = edits {
        if !e.is_identity(pcm.duration_secs) {
            pcm = process_pcm_with_edits(&pcm, e);
            raw_wem_opt = None;
        }
    }
    let dur = pcm.duration_secs;
    let custom_wem = raw_wem_opt.unwrap_or_else(|| encode_pcm_to_wwise_wem(&pcm));
    let plug_id = detect_wem_hirc_plugin_id(&custom_wem).or(Some(0x0001_0001));

    // When targeting one clip inside a bank, read the live bank (if unmuted) so other edited clips stay intact.
    let target_live = cooked_dir.join(target_bnk);
    let target_raw = if stream_index.is_some() && target_live.is_file() {
        let live_bytes = fs::read(&target_live).map_err(|e| e.to_string())?;
        if parse_bnk_chunks(&live_bytes)
            .ok()
            .and_then(|c| extract_bnk_wems(&c).ok())
            .is_some()
        {
            live_bytes
        } else {
            read_pristine_bnk_or_live(cooked_dir, target_bnk)?
        }
    } else {
        read_pristine_bnk_or_live(cooked_dir, target_bnk)?
    };

    let target_chunks = parse_bnk_chunks(&target_raw)?;
    let mut wems = extract_bnk_wems(&target_chunks)?;
    if wems.is_empty() {
        return Err(format!("{} has no audio streams to replace.", target_bnk));
    }

    let mut replaced_count = 0usize;
    let mut hirc_updates: HashMap<u32, (u32, Option<u32>)> = HashMap::new();
    match stream_index {
        Some(idx) => {
            let (id, slot) = wems
                .get_mut(idx)
                .ok_or_else(|| format!("Stream #{} out of range for {}", idx + 1, target_bnk))?;
            *slot = custom_wem;
            hirc_updates.insert(*id, (slot.len() as u32, plug_id));
            replaced_count = 1;
        }
        None => {
            for (id, slot) in &mut wems {
                *slot = custom_wem.clone();
                hirc_updates.insert(*id, (slot.len() as u32, plug_id));
                replaced_count += 1;
            }
        }
    }

    let mut new_didx = Vec::with_capacity(wems.len() * 12);
    let mut new_data = Vec::new();
    for (id, payload) in &wems {
        while new_data.len() % 16 != 0 {
            new_data.push(0);
        }
        let off = new_data.len() as u32;
        new_data.extend_from_slice(payload);
        new_didx.extend_from_slice(&id.to_le_bytes());
        new_didx.extend_from_slice(&off.to_le_bytes());
        new_didx.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    }

    let mut out = Vec::with_capacity(new_data.len() + new_didx.len() + 8192);
    for (tag, payload) in &target_chunks {
        out.extend_from_slice(tag);
        if tag == b"DIDX" {
            out.extend_from_slice(&(new_didx.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_didx);
        } else if tag == b"DATA" {
            out.extend_from_slice(&(new_data.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_data);
        } else if tag == b"HIRC" {
            let patched = patch_hirc_for_replaced_wems(payload, &hirc_updates);
            out.extend_from_slice(&(patched.len() as u32).to_le_bytes());
            out.extend_from_slice(&patched);
        } else {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(payload);
        }
    }

    parse_bnk_chunks(&out)?;
    commit_swapped_bytes(&target_live, &out).map_err(|e| format!("Failed writing {}: {e}", target_bnk))?;
    let fname = custom_audio_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("custom sound");
    Ok(format!(
        "Injected '{}' ({}) into {} ({} stream{})",
        fname,
        format_duration_short(dur),
        target_bnk,
        replaced_count,
        if replaced_count == 1 { "" } else { "s" }
    ))
}

/// Mutes a Wwise `.bnk` soundbank by keeping only its valid `BKHD` bank header (same format as silent RL banks).
pub fn mute_bnk_bank(cooked_dir: &Path, target_bnk: &str) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_raw = read_pristine_bnk_or_live(cooked_dir, target_bnk)?;
    let chunks = parse_bnk_chunks(&target_raw)?;
    let (tag, bkhd) = &chunks[0];
    let mut out = Vec::with_capacity(8 + bkhd.len());
    out.extend_from_slice(tag);
    out.extend_from_slice(&(bkhd.len() as u32).to_le_bytes());
    out.extend_from_slice(bkhd);
    parse_bnk_chunks(&out)?;
    let target_live = cooked_dir.join(target_bnk);
    commit_swapped_bytes(&target_live, &out).map_err(|e| format!("Failed muting {}: {e}", target_bnk))?;
    Ok(format!("Muted {} (restorable anytime)", target_bnk))
}

// ── Wwise v150 HIRC Gameplay Event Resolver & Multi-WEM Cumulative Patcher ──

#[derive(Debug, Clone)]
pub struct GameplaySfxEntry {
    pub id: String,
    pub group: &'static str,
    pub label: String,
    pub bnk_filename: String,
    pub wem_ids: Vec<u32>,
    pub stream_indices: Vec<Option<usize>>,
    pub primary_duration_secs: f32,
    pub is_modified: bool,
}

#[inline]
fn fnv1_32_wwise(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.as_bytes() {
        h = h.wrapping_mul(16777619) ^ (b.to_ascii_lowercase() as u32);
    }
    h
}

struct ParsedBnkGraph {
    didx_order: Vec<u32>,
    didx_map: HashMap<u32, (usize, f32, Vec<u8>)>,
    sound_to_wem: HashMap<u32, u32>,
    actions: HashMap<u32, (u16, u32)>,
    events: HashMap<u32, Vec<u32>>,
    children_map: HashMap<u32, Vec<u32>>,
    switch_cases: HashMap<u32, Vec<(u32, Vec<u32>)>>,
}

impl ParsedBnkGraph {
    fn from_raw(raw: &[u8]) -> Result<Self, String> {
        let chunks = parse_bnk_chunks(raw)?;
        let mut didx_order = Vec::new();
        let mut didx_map = HashMap::new();
        if let (Some((_, didx)), Some((_, data))) = (
            chunks.iter().find(|(t, _)| t == b"DIDX"),
            chunks.iter().find(|(t, _)| t == b"DATA"),
        ) {
            for (si, ent) in didx.chunks_exact(12).enumerate() {
                let id = crate::upk_engine::read_u32_le(ent, 0);
                let off = crate::upk_engine::read_u32_le(ent, 4) as usize;
                let sz = crate::upk_engine::read_u32_le(ent, 8) as usize;
                if let Some(end) = off.checked_add(sz) {
                    if end <= data.len() {
                        let bytes = data[off..end].to_vec();
                        let dur = inspect_wem_header(&bytes).map(|x| x.0).unwrap_or(0.0);
                        didx_order.push(id);
                        didx_map.insert(id, (si, dur, bytes));
                    }
                }
            }
        }

        let mut sound_to_wem = HashMap::new();
        let mut actions = HashMap::new();
        let mut events = HashMap::new();
        let mut children_map = HashMap::new();
        let mut switch_cases = HashMap::new();

        if let Some((_, hirc)) = chunks.iter().find(|(t, _)| t == b"HIRC") {
            if hirc.len() >= 4 {
                let cnt = crate::upk_engine::read_u32_le(hirc, 0) as usize;
                let mut ho = 4usize;
                let mut objects: Vec<(u8, u32, &[u8])> = Vec::with_capacity(cnt.min(4096));
                let mut node_ids: HashSet<u32> = HashSet::new();

                for _ in 0..cnt {
                    if ho + 5 > hirc.len() {
                        break;
                    }
                    let typ = hirc[ho];
                    let sz = crate::upk_engine::read_u32_le(hirc, ho + 1) as usize;
                    let start = ho + 5;
                    let Some(end) = start.checked_add(sz) else { break };
                    if end > hirc.len() {
                        break;
                    }
                    let body = &hirc[start..end];
                    if body.len() >= 4 {
                        let id = crate::upk_engine::read_u32_le(body, 0);
                        objects.push((typ, id, body));
                        if matches!(typ, 2 | 5 | 6 | 7 | 9) {
                            node_ids.insert(id);
                        }
                        if typ == 2 && body.len() >= 17 && body[8] == 0 {
                            let sid = crate::upk_engine::read_u32_le(body, 9);
                            if didx_map.contains_key(&sid) {
                                sound_to_wem.insert(id, sid);
                            }
                        } else if typ == 3 && body.len() >= 10 {
                            let atype = u16::from_le_bytes([body[4], body[5]]);
                            let id_ext = crate::upk_engine::read_u32_le(body, 6);
                            actions.insert(id, (atype, id_ext));
                        } else if typ == 4 && body.len() >= 5 {
                            let n = body[4] as usize;
                            let mut acts = Vec::with_capacity(n);
                            for k in 0..n {
                                let ao = 5 + k * 4;
                                if ao + 4 <= body.len() {
                                    acts.push(crate::upk_engine::read_u32_le(body, ao));
                                }
                            }
                            events.insert(id, acts);
                        }
                    }
                    ho = end;
                }

                for &(typ, id, body) in &objects {
                    if !matches!(typ, 5 | 6 | 7 | 9) {
                        continue;
                    }
                    let mut best: Vec<u32> = Vec::new();
                    let mut best_end = 0usize;
                    for pos in 4..body.len().saturating_sub(8) {
                        let n = crate::upk_engine::read_u32_le(body, pos) as usize;
                        if n >= 1 && n <= 1024 && pos + 4 + n * 4 <= body.len() {
                            let all_valid = (0..n).all(|k| {
                                let cid = crate::upk_engine::read_u32_le(body, pos + 4 + k * 4);
                                cid != id && node_ids.contains(&cid)
                            });
                            if all_valid && n > best.len() {
                                best = (0..n)
                                    .map(|k| crate::upk_engine::read_u32_le(body, pos + 4 + k * 4))
                                    .collect();
                                best_end = pos + 4 + n * 4;
                            }
                        }
                    }
                    if !best.is_empty() {
                        let child_set: HashSet<u32> = best.iter().copied().collect();
                        children_map.insert(id, best);

                        if typ == 6 && best_end + 4 <= body.len() {
                            let mut cur = best_end;
                            let n_groups = crate::upk_engine::read_u32_le(body, cur) as usize;
                            cur += 4;
                            if n_groups >= 1 && n_groups <= 256 {
                                let mut parsed = Vec::with_capacity(n_groups);
                                let mut ok = true;
                                for _ in 0..n_groups {
                                    if cur + 8 > body.len() {
                                        ok = false;
                                        break;
                                    }
                                    let sw_id = crate::upk_engine::read_u32_le(body, cur);
                                    let n_it = crate::upk_engine::read_u32_le(body, cur + 4) as usize;
                                    cur += 8;
                                    if n_it > 128 || cur + n_it * 4 > body.len() {
                                        ok = false;
                                        break;
                                    }
                                    let items: Vec<u32> = (0..n_it)
                                        .map(|k| crate::upk_engine::read_u32_le(body, cur + k * 4))
                                        .collect();
                                    if !items.iter().all(|c| child_set.contains(c)) {
                                        ok = false;
                                        break;
                                    }
                                    cur += n_it * 4;
                                    parsed.push((sw_id, items));
                                }
                                if ok && !parsed.is_empty() {
                                    switch_cases.insert(id, parsed);
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(Self {
            didx_order,
            didx_map,
            sound_to_wem,
            actions,
            events,
            children_map,
            switch_cases,
        })
    }

    fn event_play_roots(&self, event_name: &str) -> Vec<u32> {
        let ev_id = fnv1_32_wwise(event_name);
        let Some(acts) = self.events.get(&ev_id) else {
            return Vec::new();
        };
        acts.iter()
            .filter_map(|aid| self.actions.get(aid))
            .filter(|(atype, _)| (*atype & 0xFF00) == 0x0400)
            .map(|(_, target)| *target)
            .collect()
    }

    fn collect_wems_under(&self, roots: &[u32]) -> Vec<u32> {
        let mut stack: Vec<u32> = roots.to_vec();
        let mut vis: HashSet<u32> = HashSet::new();
        let mut wset: HashSet<u32> = HashSet::new();
        while let Some(node) = stack.pop() {
            if !vis.insert(node) {
                continue;
            }
            if let Some(&wem) = self.sound_to_wem.get(&node) {
                wset.insert(wem);
            }
            if let Some(ch) = self.children_map.get(&node) {
                for &c in ch {
                    stack.push(c);
                }
            }
        }
        self.didx_order
            .iter()
            .copied()
            .filter(|w| wset.contains(w))
            .collect()
    }

    fn collect_wems_for_event(&self, event_name: &str) -> Vec<u32> {
        let roots = self.event_play_roots(event_name);
        self.collect_wems_under(&roots)
    }

    fn collect_wems_for_event_switch(
        &self,
        event_name: &str,
        switch_name: &str,
        exclude_switches: &[&str],
    ) -> Vec<u32> {
        let roots = self.event_play_roots(event_name);
        if roots.is_empty() {
            return Vec::new();
        }
        let target_sw = fnv1_32_wwise(switch_name);
        let excl_sws: HashSet<u32> = exclude_switches.iter().map(|s| fnv1_32_wwise(s)).collect();
        let mut target_wems: HashSet<u32> = HashSet::new();
        let mut excl_wems: HashSet<u32> = HashSet::new();

        let mut stack = roots;
        let mut vis = HashSet::new();
        while let Some(node) = stack.pop() {
            if !vis.insert(node) {
                continue;
            }
            if let Some(cases) = self.switch_cases.get(&node) {
                for (sid, items) in cases {
                    if *sid == target_sw {
                        for w in self.collect_wems_under(items) {
                            target_wems.insert(w);
                        }
                    } else if excl_sws.contains(sid) {
                        for w in self.collect_wems_under(items) {
                            excl_wems.insert(w);
                        }
                    }
                }
            }
            if let Some(ch) = self.children_map.get(&node) {
                for &c in ch {
                    stack.push(c);
                }
            }
        }

        self.didx_order
            .iter()
            .copied()
            .filter(|w| target_wems.contains(w) && !excl_wems.contains(w))
            .collect()
    }
}

struct GameplaySfxSpec {
    id: &'static str,
    group: &'static str,
    label: &'static str,
    bnk_filename: &'static str,
    event_name: &'static str,
    switch_filter: Option<(&'static str, &'static [&'static str])>,
}

const GAMEPLAY_SFX_SPECS: &[GameplaySfxSpec] = &[
    // CAR
    GameplaySfxSpec { id: "car_flip_reset", group: "CAR", label: "Flip Reset", bnk_filename: "SFX_Car_Movements.bnk", event_name: "Play_Car_Movement_FlipReset", switch_filter: None },
    GameplaySfxSpec { id: "car_jump", group: "CAR", label: "Jump", bnk_filename: "SFX_Car_Movements.bnk", event_name: "Play_Car_Movement_Jump", switch_filter: None },
    GameplaySfxSpec { id: "car_double_jump", group: "CAR", label: "Double Jump", bnk_filename: "SFX_Car_Movements.bnk", event_name: "Play_Car_Movement_DoubleJump", switch_filter: None },
    GameplaySfxSpec { id: "car_dodge", group: "CAR", label: "Dodge / Flip", bnk_filename: "SFX_Car_Movements.bnk", event_name: "Play_Car_Movement_Dodge", switch_filter: None },
    GameplaySfxSpec { id: "car_supersonic_boom", group: "CAR", label: "Supersonic Boom", bnk_filename: "SFX_VehicleElements.bnk", event_name: "Play_Vehicle_SuperSonic", switch_filter: None },
    GameplaySfxSpec { id: "car_supersonic_loop", group: "CAR", label: "Supersonic Loop", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Vehicle_SuperSonic_Loop", switch_filter: None },
    GameplaySfxSpec { id: "car_inair_whoosh", group: "CAR", label: "In-Air Whoosh", bnk_filename: "SFX_VehicleElements.bnk", event_name: "Play_Car_Movement_InAirWhoosh_Loop", switch_filter: None },
    GameplaySfxSpec { id: "car_jump_fail", group: "CAR", label: "Jump Fail (No Flip)", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_JumpFail", switch_filter: None },
    // BALL
    GameplaySfxSpec { id: "ball_crossbar", group: "BALL", label: "Crossbar / Post Clang", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Impact_Ball", switch_filter: Some(("Goalpost_Crossbar", &["Grass"])) },
    GameplaySfxSpec { id: "ball_hit_car", group: "BALL", label: "Ball Hit (Car Touch)", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Impact_Ball", switch_filter: Some(("Car", &["Grass", "Goalpost_Crossbar"])) },
    GameplaySfxSpec { id: "ball_bounce_grass", group: "BALL", label: "Ball Bounce (Grass / Wall)", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Impact_Ball", switch_filter: Some(("Grass", &[])) },
    GameplaySfxSpec { id: "ball_flying", group: "BALL", label: "Ball Flying Loop", bnk_filename: "SFX_Ball.bnk", event_name: "Play_Ball_Flying_Loop", switch_filter: None },
    GameplaySfxSpec { id: "ball_rolling", group: "BALL", label: "Ball Rolling Loop", bnk_filename: "SFX_Ball.bnk", event_name: "Play_Ball_Rolling_Loop", switch_filter: None },
    // DEMO
    GameplaySfxSpec { id: "demo_opponent", group: "DEMO", label: "Demolition (Opponent)", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Demolition_Opponent", switch_filter: None },
    GameplaySfxSpec { id: "demo_teammate", group: "DEMO", label: "Demolition (Teammate)", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Demolition_Teammate", switch_filter: None },
    GameplaySfxSpec { id: "demo_car_explode", group: "DEMO", label: "Car Explosion", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Impact_Car_Explode", switch_filter: None },
    GameplaySfxSpec { id: "demo_body_impact", group: "DEMO", label: "Car Body Impact", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Impact_Body", switch_filter: None },
    GameplaySfxSpec { id: "demo_body_slide", group: "DEMO", label: "Car Body Slide", bnk_filename: "SFX_Impacts.bnk", event_name: "Play_Body_Slide", switch_filter: None },
    // BOOST
    GameplaySfxSpec { id: "boost_big_pad", group: "BOOST", label: "Big Boost Pad (100)", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Boost_Pickup_Pill_Local", switch_filter: None },
    GameplaySfxSpec { id: "boost_small_pad", group: "BOOST", label: "Small Boost Pad (12)", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Boost_Pickup_Pad_Local", switch_filter: None },
    GameplaySfxSpec { id: "boost_nonlocal", group: "BOOST", label: "Boost Pickup (Other Player)", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Boost_Pickup_NonLocal", switch_filter: None },
    GameplaySfxSpec { id: "boost_tickup", group: "BOOST", label: "Boost Tick Up", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Boost_Pickup_TickUp", switch_filter: None },
    GameplaySfxSpec { id: "boost_respawn", group: "BOOST", label: "Boost Pad Respawn", bnk_filename: "SFX_UI_Boost.bnk", event_name: "Play_Boost_Pickup_Respawn_End", switch_filter: None },
    // MATCH
    GameplaySfxSpec { id: "match_slomo_start", group: "MATCH", label: "Goal Slow-Mo Start", bnk_filename: "SFX_GoalEvent.bnk", event_name: "Play_GoalEvent_CameraSloMo_Start", switch_filter: None },
    GameplaySfxSpec { id: "match_slomo_end", group: "MATCH", label: "Goal Slow-Mo End", bnk_filename: "SFX_GoalEvent.bnk", event_name: "Play_GoalEvent_CameraSloMo_End", switch_filter: None },
    GameplaySfxSpec { id: "match_slomo_swoop", group: "MATCH", label: "Goal Slow-Mo Swoop", bnk_filename: "SFX_GoalEvent.bnk", event_name: "Play_GoalEvent_CameraSloMo_SwoopOut", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_goal", group: "MATCH", label: "Goal Stat Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_Goal", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_save", group: "MATCH", label: "Save Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_Save", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_epicsave", group: "MATCH", label: "Epic Save Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_EpicSave", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_demolish", group: "MATCH", label: "Demolish Stat Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_Demolish", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_aerial", group: "MATCH", label: "Aerial Hit Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_ArielHit", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_assist", group: "MATCH", label: "Assist Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_Assist", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_win", group: "MATCH", label: "Match Win Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_GameWin", switch_filter: None },
    GameplaySfxSpec { id: "match_stat_lose", group: "MATCH", label: "Match Lose Chime", bnk_filename: "SFX_UI_StatEvents.bnk", event_name: "Play_UI_StatEvent_GameLose", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_3", group: "MATCH", label: "Countdown 3", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_03", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_2", group: "MATCH", label: "Countdown 2", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_02", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_1", group: "MATCH", label: "Countdown 1", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_01", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_go", group: "MATCH", label: "Countdown GO!", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_Go", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_overtime", group: "MATCH", label: "Overtime Horn", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_Overtime", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_60s", group: "MATCH", label: "60 Seconds Left", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_Remaining_60sec", switch_filter: None },
    GameplaySfxSpec { id: "match_cd_30s", group: "MATCH", label: "30 Seconds Left", bnk_filename: "SFX_UI_Countdown.bnk", event_name: "Play_SFX_UI_Countdown_Remaining_30sec", switch_filter: None },
    // UI
    GameplaySfxSpec { id: "ui_ballcam_on", group: "UI", label: "Ball Cam On", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_InGame_BallCam_Start", switch_filter: None },
    GameplaySfxSpec { id: "ui_ballcam_off", group: "UI", label: "Ball Cam Off", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_InGame_BallCam_Stop", switch_filter: None },
    GameplaySfxSpec { id: "ui_chat_msg", group: "UI", label: "Chat Message", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_Notification_ChatMessage", switch_filter: None },
    GameplaySfxSpec { id: "ui_pause_open", group: "UI", label: "Pause Menu Open", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_InGame_PauseMenu_Open", switch_filter: None },
    GameplaySfxSpec { id: "ui_pause_close", group: "UI", label: "Pause Menu Close", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_InGame_PauseMenu_Close", switch_filter: None },
    GameplaySfxSpec { id: "ui_xp_levelup", group: "UI", label: "XP Level Up", bnk_filename: "SFX_UI_InGame.bnk", event_name: "Play_UI_XP_LevelUp", switch_filter: None },
];

/// Resolves Rocket League's curated gameplay SFX catalog (`Flip Reset`, `Crossbar`, `Jump`,
/// `Double Jump`, `Dodge`, `Demo`, `Boost Pads`, `Countdown`, etc.) directly from live Wwise
/// `.bnk` `HIRC` event & switch graphs, detecting per-sound modifications against pristine backups.
pub fn scan_gameplay_sfx_catalog(cooked_dir: &Path) -> Vec<GameplaySfxEntry> {
    let mut unique_bnks: Vec<&'static str> = Vec::new();
    for spec in GAMEPLAY_SFX_SPECS {
        if !unique_bnks.contains(&spec.bnk_filename) {
            unique_bnks.push(spec.bnk_filename);
        }
    }

    let parsed_banks: HashMap<&'static str, (ParsedBnkGraph, Option<ParsedBnkGraph>)> = unique_bnks
        .into_par_iter()
        .filter_map(|bnk_nm| {
            let live_path = cooked_dir.join(bnk_nm);
            let live_raw = fs::read(&live_path).ok()?;
            let live_graph = ParsedBnkGraph::from_raw(&live_raw).ok()?;

            let bak = bak_path_for(&live_path);
            let vault = vault_backup_path(&live_path);
            let pristine_path = if bak.is_file() {
                Some(bak)
            } else if vault.is_file()
                && crate::upk_engine::get_manifest_record(&live_path)
                    .and_then(|r| r.modded_sha256)
                    .is_some()
            {
                Some(vault)
            } else {
                None
            };
            let pristine_graph = pristine_path
                .and_then(|p| fs::read(p).ok())
                .and_then(|r| ParsedBnkGraph::from_raw(&r).ok());

            Some((bnk_nm, (live_graph, pristine_graph)))
        })
        .collect();

    let mut out = Vec::with_capacity(GAMEPLAY_SFX_SPECS.len());
    for spec in GAMEPLAY_SFX_SPECS {
        let Some((live_g, pris_opt)) = parsed_banks.get(spec.bnk_filename) else {
            continue;
        };
        // Resolve WEM IDs from pristine graph if available (so even muted live banks still know their structure!)
        let ref_g = pris_opt.as_ref().unwrap_or(live_g);
        let wem_ids = match spec.switch_filter {
            Some((sw, excl)) => ref_g.collect_wems_for_event_switch(spec.event_name, sw, excl),
            None => ref_g.collect_wems_for_event(spec.event_name),
        };
        if wem_ids.is_empty() {
            continue;
        }
        let mut stream_indices = Vec::with_capacity(wem_ids.len());
        let mut first_dur = 0.0f32;
        let mut is_modified = false;
        for &wid in &wem_ids {
            if let Some(&(si, dur, ref live_bytes)) = live_g.didx_map.get(&wid) {
                stream_indices.push(Some(si));
                if first_dur <= 0.0 && dur > 0.0 {
                    first_dur = dur;
                }
                if let Some(pg) = pris_opt {
                    if let Some((_, _, ref pris_bytes)) = pg.didx_map.get(&wid) {
                        if live_bytes != pris_bytes {
                            is_modified = true;
                        }
                    } else {
                        is_modified = true;
                    }
                }
            } else {
                stream_indices.push(None);
                if pris_opt.is_some() {
                    is_modified = true;
                }
            }
        }
        if first_dur <= 0.0 {
            first_dur = wem_ids
                .iter()
                .filter_map(|wid| ref_g.didx_map.get(wid).map(|x| x.1))
                .find(|&d| d > 0.0)
                .unwrap_or(0.0);
        }
        out.push(GameplaySfxEntry {
            id: spec.id.to_string(),
            group: spec.group,
            label: spec.label.to_string(),
            bnk_filename: spec.bnk_filename.to_string(),
            wem_ids,
            stream_indices,
            primary_duration_secs: first_dur,
            is_modified,
        });
    }
    out
}

fn rebuild_bnk_replacing_wems(
    target_raw: &[u8],
    replacements: &HashMap<u32, (Vec<u8>, Option<u32>)>,
) -> Result<(Vec<u8>, usize), String> {
    let target_chunks = parse_bnk_chunks(target_raw)?;
    let mut wems = extract_bnk_wems(&target_chunks)?;
    if wems.is_empty() {
        return Err("Soundbank contains no audio streams to patch.".into());
    }

    let mut replaced_count = 0usize;
    let mut hirc_updates: HashMap<u32, (u32, Option<u32>)> = HashMap::new();
    for (id, slot) in &mut wems {
        if let Some((new_bytes, plug_id)) = replacements.get(id) {
            *slot = new_bytes.clone();
            hirc_updates.insert(*id, (slot.len() as u32, *plug_id));
            replaced_count += 1;
        }
    }
    if replaced_count == 0 {
        return Err("None of the target WEM IDs were found inside this soundbank.".into());
    }

    let mut new_didx = Vec::with_capacity(wems.len() * 12);
    let mut new_data = Vec::new();
    for (id, payload) in &wems {
        while new_data.len() % 16 != 0 {
            new_data.push(0);
        }
        let off = new_data.len() as u32;
        new_data.extend_from_slice(payload);
        new_didx.extend_from_slice(&id.to_le_bytes());
        new_didx.extend_from_slice(&off.to_le_bytes());
        new_didx.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    }

    let mut out = Vec::with_capacity(new_data.len() + new_didx.len() + 8192);
    for (tag, payload) in &target_chunks {
        out.extend_from_slice(tag);
        if tag == b"DIDX" {
            out.extend_from_slice(&(new_didx.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_didx);
        } else if tag == b"DATA" {
            out.extend_from_slice(&(new_data.len() as u32).to_le_bytes());
            out.extend_from_slice(&new_data);
        } else if tag == b"HIRC" {
            let patched = patch_hirc_for_replaced_wems(payload, &hirc_updates);
            out.extend_from_slice(&(patched.len() as u32).to_le_bytes());
            out.extend_from_slice(&patched);
        } else {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(payload);
        }
    }

    parse_bnk_chunks(&out)?;
    Ok((out, replaced_count))
}

fn read_live_or_pristine_playable_bnk(cooked_dir: &Path, target_bnk: &str) -> Result<Vec<u8>, String> {
    let target_live = cooked_dir.join(target_bnk);
    if target_live.is_file() {
        let live_bytes = fs::read(&target_live).map_err(|e| e.to_string())?;
        if parse_bnk_chunks(&live_bytes)
            .ok()
            .and_then(|c| extract_bnk_wems(&c).ok())
            .is_some()
        {
            return Ok(live_bytes);
        }
    }
    read_pristine_bnk_or_live(cooked_dir, target_bnk)
}

/// Cumulatively injects a user's custom audio file (with optional trim/gain/fade edits) into a specific
/// set of Wwise `target_wem_ids` inside `target_bnk`, preserving all other custom-edited sounds in the same bank.
pub fn inject_custom_sound_into_bnk_wems(
    cooked_dir: &Path,
    target_bnk: &str,
    custom_audio_path: &Path,
    target_wem_ids: &[u32],
    edits: Option<&CustomAudioEditParams>,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if target_wem_ids.is_empty() {
        return Err("No target audio clips selected.".into());
    }
    let (mut pcm, mut raw_wem_opt) = decode_user_audio_file(custom_audio_path)?;
    if let Some(e) = edits {
        if !e.is_identity(pcm.duration_secs) {
            pcm = process_pcm_with_edits(&pcm, e);
            raw_wem_opt = None;
        }
    }
    let dur = pcm.duration_secs;
    let custom_wem = raw_wem_opt.unwrap_or_else(|| encode_pcm_to_wwise_wem(&pcm));
    let plug_id = detect_wem_hirc_plugin_id(&custom_wem).or(Some(0x0001_0001));

    let target_raw = read_live_or_pristine_playable_bnk(cooked_dir, target_bnk)?;
    let mut repl = HashMap::with_capacity(target_wem_ids.len());
    for &wid in target_wem_ids {
        repl.insert(wid, (custom_wem.clone(), plug_id));
    }
    let (out, replaced_count) = rebuild_bnk_replacing_wems(&target_raw, &repl)?;

    let target_live = cooked_dir.join(target_bnk);
    commit_swapped_bytes(&target_live, &out).map_err(|e| format!("Failed writing {}: {e}", target_bnk))?;
    let fname = custom_audio_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("custom sound");
    Ok(format!(
        "Injected '{}' ({}) into {} ({} variation{})",
        fname,
        format_duration_short(dur),
        target_bnk,
        replaced_count,
        if replaced_count == 1 { "" } else { "s" }
    ))
}

/// Silences only `target_wem_ids` inside `target_bnk` by replacing them with a tiny 0.05s silent PCM WEM,
/// keeping all other sounds in the same bank working normally.
pub fn mute_bnk_wems(
    cooked_dir: &Path,
    target_bnk: &str,
    target_wem_ids: &[u32],
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if target_wem_ids.is_empty() {
        return Err("No target clips specified to mute.".into());
    }
    let silent_pcm = DecodedPcmAudio {
        sample_rate: 48_000,
        channels: 1,
        samples_i16: vec![0i16; 2400], // 0.05s silence
        duration_secs: 0.05,
    };
    let silent_wem = encode_pcm_to_wwise_wem(&silent_pcm);
    let target_raw = read_live_or_pristine_playable_bnk(cooked_dir, target_bnk)?;
    let mut repl = HashMap::with_capacity(target_wem_ids.len());
    for &wid in target_wem_ids {
        repl.insert(wid, (silent_wem.clone(), Some(0x0001_0001)));
    }
    let (out, replaced_count) = rebuild_bnk_replacing_wems(&target_raw, &repl)?;

    let target_live = cooked_dir.join(target_bnk);
    commit_swapped_bytes(&target_live, &out).map_err(|e| format!("Failed muting clips in {}: {e}", target_bnk))?;
    Ok(format!(
        "Muted {} clip{} in {} (other sounds untouched)",
        replaced_count,
        if replaced_count == 1 { "" } else { "s" },
        target_bnk
    ))
}

/// Restores only `target_wem_ids` in `target_bnk` back to their pristine `.bak`/vault audio while leaving
/// other custom-replaced sounds in the same bank intact. Returns `(status_message, bank_fully_restored)`.
pub fn restore_bnk_wems_from_pristine(
    cooked_dir: &Path,
    target_bnk: &str,
    target_wem_ids: &[u32],
) -> Result<(String, bool), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if target_wem_ids.is_empty() {
        return Err("No target clips specified to restore.".into());
    }
    let target_live = cooked_dir.join(target_bnk);
    let pris_raw = read_pristine_bnk_or_live(cooked_dir, target_bnk)?;
    let pris_chunks = parse_bnk_chunks(&pris_raw)?;
    let pris_wems = extract_bnk_wems(&pris_chunks)?;
    let pris_map: HashMap<u32, Vec<u8>> = pris_wems.iter().cloned().collect();
    let pris_plugs: HashMap<u32, u32> = pris_chunks
        .iter()
        .find(|(t, _)| t == b"HIRC")
        .map(|(_, h)| extract_hirc_plugin_ids(h))
        .unwrap_or_default();

    let live_raw = read_live_or_pristine_playable_bnk(cooked_dir, target_bnk)?;
    let want_set: HashSet<u32> = target_wem_ids.iter().copied().collect();
    let mut repl = HashMap::with_capacity(want_set.len());
    for wid in want_set {
        let orig = pris_map
            .get(&wid)
            .ok_or_else(|| format!("WEM 0x{:08X} missing in pristine {}", wid, target_bnk))?;
        let plug = pris_plugs.get(&wid).copied().or_else(|| detect_wem_hirc_plugin_id(orig));
        repl.insert(wid, (orig.clone(), plug));
    }

    let (rebuilt, restored_cnt) = rebuild_bnk_replacing_wems(&live_raw, &repl)?;
    let rebuilt_wems = extract_bnk_wems(&parse_bnk_chunks(&rebuilt)?)?;
    let all_vanilla = rebuilt_wems.len() == pris_wems.len()
        && rebuilt_wems
            .iter()
            .zip(pris_wems.iter())
            .all(|((id_a, ba), (id_b, bb))| id_a == id_b && ba == bb);

    if all_vanilla {
        let needs_restore = crate::upk_engine::package_needs_restore(&target_live);
        if !needs_restore {
            return Ok((
                format!("{} is already original vanilla audio", target_bnk),
                true,
            ));
        }
        if !crate::upk_engine::restore_single_package(&target_live) {
            return Err(format!(
                "Failed restoring {} from pristine backup (backup may be missing or locked)",
                target_bnk
            ));
        }
        Ok((
            format!("Restored {} completely to original vanilla audio", target_bnk),
            true,
        ))
    } else {
        commit_swapped_bytes(&target_live, &rebuilt)
            .map_err(|e| format!("Failed writing {}: {e}", target_bnk))?;
        Ok((
            format!(
                "Restored {} variation{} in {} (other edits preserved)",
                restored_cnt,
                if restored_cnt == 1 { "" } else { "s" },
                target_bnk
            ),
            false,
        ))
    }
}

#[cfg(test)]
mod bnk_tests {
    use super::*;

    fn make_synthetic_bnk(bank_id: u32, wems: &[(u32, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"BKHD");
        out.extend_from_slice(&12u32.to_le_bytes());
        out.extend_from_slice(&150u32.to_le_bytes());
        out.extend_from_slice(&bank_id.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());

        let mut didx = Vec::new();
        let mut data = Vec::new();
        for (id, payload) in wems {
            while data.len() % 16 != 0 {
                data.push(0);
            }
            let off = data.len() as u32;
            data.extend_from_slice(payload);
            didx.extend_from_slice(&id.to_le_bytes());
            didx.extend_from_slice(&off.to_le_bytes());
            didx.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(b"DIDX");
        out.extend_from_slice(&(didx.len() as u32).to_le_bytes());
        out.extend_from_slice(&didx);
        out.extend_from_slice(b"DATA");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);

        // Include CAkSound HIRC entries so HIRC patching is exercised
        let mut hirc = Vec::new();
        hirc.extend_from_slice(&(wems.len() as u32).to_le_bytes());
        for (idx, (id, payload)) in wems.iter().enumerate() {
            hirc.push(2u8); // CAkSound
            hirc.extend_from_slice(&17u32.to_le_bytes());
            hirc.extend_from_slice(&(5000u32 + idx as u32).to_le_bytes());
            hirc.extend_from_slice(&0x0004_0001u32.to_le_bytes()); // Wwise Vorbis
            hirc.push(0u8); // In-memory DATA
            hirc.extend_from_slice(&id.to_le_bytes());
            hirc.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        }
        out.extend_from_slice(b"HIRC");
        out.extend_from_slice(&(hirc.len() as u32).to_le_bytes());
        out.extend_from_slice(&hirc);
        out
    }

    #[test]
    fn bnk_swap_and_mute_preserve_header_ids_and_backup() {
        let dir = std::env::temp_dir().join("rl_test_bnk_swap_mute");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let donor = make_synthetic_bnk(0x1111, &[(901, b"RIFF_NEO_A"), (902, b"RIFF_NEO_B")]);
        let target = make_synthetic_bnk(0x2222, &[(101, b"RIFF_OLD_1"), (102, b"RIFF_OLD_2"), (103, b"RIFF_OLD_3")]);
        fs::write(dir.join("VO_NeoTokyo.bnk"), &donor).unwrap();
        let target_bnk = "VO_UnitTest_Target.bnk";
        let target_path = dir.join(target_bnk);
        let _ = fs::remove_file(vault_backup_path(&target_path));
        fs::write(&target_path, &target).unwrap();

        let msg = swap_bnk_audio_streams(&dir, "VO_NeoTokyo.bnk", target_bnk).unwrap();
        assert!(msg.contains("3 Wwise sound stream(s)"));
        assert!(dir.join(format!("{}.bak", target_bnk)).is_file());

        let modified = fs::read(&target_path).unwrap();
        let chunks = parse_bnk_chunks(&modified).unwrap();
        assert_eq!(&chunks[0].1[4..8], &0x2222u32.to_le_bytes(), "Target BKHD bank ID must stay intact");
        let wems = extract_bnk_wems(&chunks).unwrap();
        assert_eq!(wems.len(), 3);
        assert_eq!(wems[0], (101, b"RIFF_NEO_A".to_vec()));
        assert_eq!(wems[1], (102, b"RIFF_NEO_B".to_vec()));
        assert_eq!(wems[2], (103, b"RIFF_NEO_A".to_vec()));

        mute_bnk_bank(&dir, target_bnk).unwrap();
        let muted = fs::read(&target_path).unwrap();
        let mchunks = parse_bnk_chunks(&muted).unwrap();
        assert_eq!(mchunks.len(), 1);
        assert_eq!(&mchunks[0].0, b"BKHD");

        assert!(restore_single_package(&target_path));
        assert_eq!(fs::read(&target_path).unwrap(), target);
        let _ = fs::remove_file(vault_backup_path(&target_path));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wem_pcm_encode_header_and_duration() {
        // 1.5s @ 44.1 kHz stereo sine wave
        let sr = 44100u32;
        let frames = (sr as f32 * 1.5) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = ((i as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin() * 12000.0) as i16;
            samples.push(v);
            samples.push(v);
        }
        let pcm = DecodedPcmAudio {
            sample_rate: sr,
            channels: 2,
            samples_i16: samples,
            duration_secs: 1.5,
        };
        let wem = encode_pcm_to_wwise_wem(&pcm);
        let (dur, out_sr, out_ch, fmt_tag) = inspect_wem_header(&wem).unwrap();
        assert_eq!(out_sr, 48000);
        assert_eq!(out_ch, 1);
        assert_eq!(fmt_tag, 0xFFFE);
        assert!((dur - 1.5).abs() < 0.02, "expected ~1.5s got {dur}");

        let dec = decode_wem_bytes_to_pcm(&wem).unwrap();
        assert_eq!(dec.sample_rate, 48000);
        assert_eq!(dec.channels, 1);
        assert!((dec.duration_secs - 1.5).abs() < 0.02);
    }

    #[test]
    fn hirc_caksound_and_custom_injection_roundtrip() {
        let dir = std::env::temp_dir().join("rl_test_custom_wav_inject");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target = make_synthetic_bnk(0x3333, &[(101, b"RIFF_OLD_1"), (102, b"RIFF_OLD_2")]);
        let test_bnk = "SFX_UnitTest_CustomHirc.bnk";
        let test_bnk_path = dir.join(test_bnk);
        let _ = fs::remove_file(vault_backup_path(&test_bnk_path));
        fs::write(&test_bnk_path, &target).unwrap();

        // Create 0.25s 48kHz mono WAV
        let wav_samples = vec![1000i16; 12000];
        let wav = build_standard_pcm_wav(48000, 1, &wav_samples);
        let custom_wav_path = dir.join("my_custom.wav");
        fs::write(&custom_wav_path, &wav).unwrap();

        let msg = inject_custom_sound_into_bnk(
            &dir,
            test_bnk,
            &custom_wav_path,
            Some(0),
        )
        .unwrap();
        assert!(msg.contains("1 stream"), "{msg}");
        assert!(dir.join(format!("{}.bak", test_bnk)).is_file());

        let modified = fs::read(&test_bnk_path).unwrap();
        let chunks = parse_bnk_chunks(&modified).unwrap();
        let wems = extract_bnk_wems(&chunks).unwrap();
        assert_eq!(wems[0].0, 101);
        assert_eq!(wems[1], (102, b"RIFF_OLD_2".to_vec()));
        let expected_len = wems[0].1.len() as u32;
        assert!(expected_len > 24000);

        let hirc = chunks.iter().find(|(t, _)| t == b"HIRC").unwrap().1.as_slice();
        // Object 0 CAkSound: plug @ 4+9=13..17, sourceID @ 18..22, size @ 22..26
        let plug0 = crate::upk_engine::read_u32_le(hirc, 13);
        let sid0 = crate::upk_engine::read_u32_le(hirc, 18);
        let msz0 = crate::upk_engine::read_u32_le(hirc, 22);
        assert_eq!(sid0, 101);
        assert_eq!(plug0, 0x0001_0001, "Stream 0 plugin ID should switch to Wwise PCM");
        assert_eq!(msz0, expected_len, "Stream 0 uInMemoryMediaSize must match WEM bytes");

        // Stream 1 untouched (still Vorbis plugin ID and old size 10)
        let off1 = 4 + 5 + 17;
        let plug1 = crate::upk_engine::read_u32_le(hirc, off1 + 9);
        let msz1 = crate::upk_engine::read_u32_le(hirc, off1 + 18);
        assert_eq!(plug1, 0x0004_0001);
        assert_eq!(msz1, 10);

        assert!(restore_single_package(&test_bnk_path));
        assert_eq!(fs::read(&test_bnk_path).unwrap(), target);
        let _ = fs::remove_file(vault_backup_path(&test_bnk_path));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_playable_stereo_wav_downmixes_surround_and_resamples_odd_rates() {
        let frames = 2400usize; // 0.10s at 24 kHz
        let mut samples = Vec::with_capacity(frames * 6);
        for i in 0..frames {
            let v = ((i as f32 * 440.0 * std::f32::consts::TAU / 24000.0).sin() * 8000.0) as i16;
            samples.extend_from_slice(&[v, v / 2, v / 3, v / 4, v / 5, v / 6]);
        }
        let pcm = DecodedPcmAudio {
            sample_rate: 24000,
            channels: 6,
            samples_i16: samples,
            duration_secs: 0.1,
        };
        let wav = build_playable_stereo_wav(&pcm);
        assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");
        let wfmt = u16::from_le_bytes([wav[20], wav[21]]);
        let ch = u16::from_le_bytes([wav[22], wav[23]]);
        let sr = crate::upk_engine::read_u32_le(&wav, 24);
        assert_eq!(wfmt, 1);
        assert_eq!(ch, 2);
        assert_eq!(sr, 48000);
        // 0.1s * 48000 * 2ch * 2bytes = 19200 bytes data + 44 header
        assert!((wav.len() as isize - 19244).abs() <= 16, "len={}", wav.len());
    }

    #[test]
    fn match_catalog_item_strips_sf_and_colors() {
        let mk = |fname: &str, cat: &'static str| BnkBankSummary {
            filename: fname.into(),
            label: fname.into(),
            category: cat,
            size_bytes: 1000,
            streams: vec![BnkStreamInfo {
                wem_id: 1,
                offset: 0,
                size: 100,
                duration_secs: 1.0,
                sample_rate: 48000,
                channels: 2,
                format_tag: 0xFFFF,
            }],
            primary_duration_secs: 1.0,
        };
        let banks = vec![
            mk("SFX_Boost_Alpha.bnk", "BOOST"),
            mk("SFX_Boost_Plasma.bnk", "BOOST"),
            mk("SFX_GoalExplosion_DuelingDragons.bnk", "GOAL"),
        ];
        let it1 = CatalogItem {
            id: 1,
            product: "Gold Rush".into(),
            slot: "Rocket Boost".into(),
            asset_package: "Boost_Alpha_SF.upk".into(),
            asset_path: "".into(),
            quality: "".into(),
        };
        assert_eq!(
            match_catalog_item_to_bnk(&it1, "Rocket Boost", &banks).map(|b| b.filename.as_str()),
            Some("SFX_Boost_Alpha.bnk")
        );
        let it2 = CatalogItem {
            id: 2,
            product: "Plasma Sky Blue".into(),
            slot: "Rocket Boost".into(),
            asset_package: "Boost_Plasma_SkyBlue_SF.upk".into(),
            asset_path: "".into(),
            quality: "".into(),
        };
        assert_eq!(
            match_catalog_item_to_bnk(&it2, "Rocket Boost", &banks).map(|b| b.filename.as_str()),
            Some("SFX_Boost_Plasma.bnk")
        );
        let it3 = CatalogItem {
            id: 3,
            product: "Dueling Dragons".into(),
            slot: "Goal Explosion".into(),
            asset_package: "Explosion_DuelingDragons_SF.upk".into(),
            asset_path: "".into(),
            quality: "".into(),
        };
        assert_eq!(
            match_catalog_item_to_bnk(&it3, "Goal Explosion", &banks).map(|b| b.filename.as_str()),
            Some("SFX_GoalExplosion_DuelingDragons.bnk")
        );
    }

    #[test]
    fn live_rl_bnk_decode_if_installed() {
        let cooked = Path::new(r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole");
        if !cooked.join("VO_ScoreGoal.bnk").is_file() {
            return;
        }
        let (wav, dur) = extract_and_decode_bnk_stream_to_wav(cooked, "VO_ScoreGoal.bnk", 0)
            .expect("VO_ScoreGoal.bnk WEM should decode to WAV");
        assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");
        assert!(wav.len() > 100_000);
        assert!((dur - 2.67).abs() < 0.25, "expected ~2.67s got {dur}");
    }

    #[test]
    fn live_rl_multichannel_and_diverse_bnks_decode_to_playable_wav() {
        let cooked = Path::new(r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole");
        if !cooked.is_dir() {
            return;
        }
        let summaries = scan_all_bnk_summaries(cooked);
        assert!(!summaries.is_empty());

        let mut picked: Vec<String> = Vec::new();
        for cat in ["BOOST", "GOAL", "ANNOUNCER", "CROWD_UI"] {
            for b in summaries.iter().filter(|b| b.category == cat && !b.streams.is_empty()).take(8) {
                picked.push(b.filename.clone());
            }
        }
        // Explicitly include a multi-channel or low-rate stream if present
        for b in &summaries {
            if b.streams.iter().any(|s| s.channels >= 5 || s.sample_rate < 44100)
                && !picked.contains(&b.filename)
            {
                picked.push(b.filename.clone());
                if picked.len() >= 40 {
                    break;
                }
            }
        }
        assert!(picked.len() >= 25);
        for bn in &picked {
            let (wav, dur) = extract_and_decode_bnk_stream_to_wav(cooked, bn, 0)
                .unwrap_or_else(|e| panic!("failed decoding {bn}: {e}"));
            assert!(dur >= 0.0, "{bn} invalid dur");
            let wfmt = u16::from_le_bytes([wav[20], wav[21]]);
            let ch = u16::from_le_bytes([wav[22], wav[23]]);
            let sr = crate::upk_engine::read_u32_le(&wav, 24);
            assert_eq!(wfmt, 1, "{bn} must be PCM");
            assert!(ch <= 2 && ch >= 1, "{bn} expected <=2 channels got {ch}");
            assert!(sr == 44100 || sr == 48000, "{bn} expected 44.1/48k got {sr}");
        }
    }

    #[test]
    fn inspect_wem_header_vorbis_reads_ps_plus_24_accurately() {
        // Synthetic Wwise Vorbis WEM (0xFFFF, fmt size 0x42 = 66) where ps+16 holds
        // uBlockSize/dwChannelMask noise and ps+24 holds dwTotalSamples = 319_200 (~6.65s @ 48kHz).
        let mut fmt = vec![0u8; 0x42];
        fmt[0..2].copy_from_slice(&0xFFFFu16.to_le_bytes());
        fmt[2..4].copy_from_slice(&2u16.to_le_bytes()); // stereo
        fmt[4..8].copy_from_slice(&48_000u32.to_le_bytes());
        fmt[8..12].copy_from_slice(&(48_000u32 * 4).to_le_bytes());
        fmt[16..20].copy_from_slice(&1_048_800u32.to_le_bytes()); // noise at ps+16
        fmt[24..28].copy_from_slice(&319_200u32.to_le_bytes()); // dwTotalSamples at ps+24

        let mut wem = Vec::new();
        wem.extend_from_slice(b"RIFF");
        wem.extend_from_slice(&0u32.to_le_bytes());
        wem.extend_from_slice(b"WAVE");
        wem.extend_from_slice(b"fmt ");
        wem.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        wem.extend_from_slice(&fmt);
        wem.extend_from_slice(b"data");
        wem.extend_from_slice(&128u32.to_le_bytes());
        wem.resize(wem.len() + 128, 0u8);
        let riff_sz = (wem.len() - 8) as u32;
        wem[4..8].copy_from_slice(&riff_sz.to_le_bytes());

        let (dur, sr, ch, fmt_tag) = inspect_wem_header(&wem).expect("vorbis wem header");
        assert_eq!(sr, 48_000);
        assert_eq!(ch, 2);
        assert_eq!(fmt_tag, 0xFFFF);
        assert!((dur - 6.65).abs() < 0.02, "expected 6.65s from ps+24, got {dur}");

        // Live RL check if installed
        let cooked = Path::new(r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole");
        if cooked.join("VO_Basketball.bnk").is_file() {
            let bnk = fs::read(cooked.join("VO_Basketball.bnk")).unwrap();
            let chunks = parse_bnk_chunks(&bnk).unwrap();
            let wems = extract_bnk_wems(&chunks).unwrap();
            let (live_dur, _, _, _) = inspect_wem_header(&wems[0].1).unwrap();
            assert!((live_dur - 6.65).abs() < 0.25, "expected ~6.65s for VO_Basketball.bnk, got {live_dur}");
        }
    }

    #[test]
    fn decode_wem_24bit_pcm_no_corruption() {
        // Construct a 24-bit mono PCM WAV/WEM (48000 Hz, block_align=3, bits=24)
        let samples_i24: [i32; 4] = [0, 0x20_00_00, -0x20_00_00, 0x7F_FF_00];
        let mut data = Vec::with_capacity(samples_i24.len() * 3);
        for &s in &samples_i24 {
            let b = s.to_le_bytes();
            data.extend_from_slice(&b[0..3]);
        }
        let mut wem = Vec::new();
        wem.extend_from_slice(b"RIFF");
        wem.extend_from_slice(&0u32.to_le_bytes());
        wem.extend_from_slice(b"WAVE");
        wem.extend_from_slice(b"fmt ");
        wem.extend_from_slice(&16u32.to_le_bytes());
        wem.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wem.extend_from_slice(&1u16.to_le_bytes()); // 1 ch
        wem.extend_from_slice(&48_000u32.to_le_bytes());
        wem.extend_from_slice(&(48_000u32 * 3).to_le_bytes());
        wem.extend_from_slice(&3u16.to_le_bytes()); // block_align = 3
        wem.extend_from_slice(&24u16.to_le_bytes()); // bits_per_sample = 24
        wem.extend_from_slice(b"data");
        wem.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wem.extend_from_slice(&data);
        let riff_sz = (wem.len() - 8) as u32;
        wem[4..8].copy_from_slice(&riff_sz.to_le_bytes());

        let dec = decode_wem_bytes_to_pcm(&wem).expect("24-bit PCM WEM should decode");
        assert_eq!(dec.channels, 1);
        assert_eq!(dec.sample_rate, 48_000);
        // Expected top 16 bits of each 24-bit signed sample
        assert_eq!(dec.samples_i16, vec![0, 0x2000, -0x2000, 0x7FFF]);
    }

    #[test]
    fn process_pcm_with_edits_trims_gains_and_fades_accurately() {
        let pcm = DecodedPcmAudio {
            sample_rate: 1000,
            channels: 1,
            samples_i16: vec![1000i16; 2000], // 2.0s @ 1000 Hz
            duration_secs: 2.0,
        };
        let params = CustomAudioEditParams {
            trim_start_secs: 0.25,
            trim_end_secs: 1.25,
            gain_db: 6.0206, // ~2x amplitude
            fade_out_secs: 0.20,
        };
        assert!(!params.is_identity(pcm.duration_secs));
        let edited = process_pcm_with_edits(&pcm, &params);
        assert_eq!(edited.samples_i16.len(), 1000);
        assert!((edited.duration_secs - 1.0).abs() < 0.01);
        // Unfaded start sample should be doubled (~2000)
        assert!((edited.samples_i16[0] - 2000).abs() <= 5, "got {}", edited.samples_i16[0]);
        // Trailing fade sample must attenuate smoothly toward 0
        assert!(edited.samples_i16[999] < 50 && edited.samples_i16[999] >= 0);
        assert!(CustomAudioEditParams::default().is_identity(2.0));

        // Short trim_end_secs (0.015s) must honor the cut instead of falling back to full length
        let short_cut = CustomAudioEditParams {
            trim_start_secs: 0.0,
            trim_end_secs: 0.015,
            gain_db: 0.0,
            fade_out_secs: 0.0,
        };
        assert!(!short_cut.is_identity(pcm.duration_secs));
        let edited_short = process_pcm_with_edits(&pcm, &short_cut);
        assert_eq!(edited_short.samples_i16.len(), 15);
    }

    #[test]
    fn cumulative_multi_wem_inject_mute_and_partial_restore() {
        let tmp = std::env::temp_dir().join("rl_test_cumulative_multi_wem");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let make_pcm_wav_and_wem = |val: i16, n: usize| -> (Vec<u8>, Vec<u8>) {
            let pcm = DecodedPcmAudio {
                sample_rate: 48_000,
                channels: 1,
                samples_i16: vec![val; n],
                duration_secs: n as f32 / 48_000.0,
            };
            (build_playable_stereo_wav(&pcm), encode_pcm_to_wwise_wem(&pcm))
        };

        let (_, w1) = make_pcm_wav_and_wem(1000, 480);
        let (_, w2) = make_pcm_wav_and_wem(2000, 480);
        let (_, w3) = make_pcm_wav_and_wem(3000, 480);
        let raw_bnk = make_synthetic_bnk(0x9988_7766, &[(101, &w1), (102, &w2), (103, &w3)]);
        let test_bnk = "SFX_UnitTest_MultiWem.bnk";
        let bnk_path = tmp.join(test_bnk);
        let _ = fs::remove_file(vault_backup_path(&bnk_path));
        fs::write(&bnk_path, &raw_bnk).unwrap();

        let (wav_a, _) = make_pcm_wav_and_wem(11_111, 240);
        let (wav_b, _) = make_pcm_wav_and_wem(22_222, 360);
        let p_a = tmp.join("a.wav");
        let p_b = tmp.join("b.wav");
        fs::write(&p_a, &wav_a).unwrap();
        fs::write(&p_b, &wav_b).unwrap();

        // 1. Inject a.wav into WEM 101, then b.wav into WEM 102 cumulatively
        inject_custom_sound_into_bnk_wems(&tmp, test_bnk, &p_a, &[101], None).unwrap();
        inject_custom_sound_into_bnk_wems(&tmp, test_bnk, &p_b, &[102], None).unwrap();

        let after_inj = fs::read(&bnk_path).unwrap();
        let wems_after = extract_bnk_wems(&parse_bnk_chunks(&after_inj).unwrap()).unwrap();
        assert_ne!(wems_after[0].1, w1);
        assert_ne!(wems_after[1].1, w2);
        assert_eq!(wems_after[2].1, w3, "Untouched WEM 103 must remain vanilla");

        // Verify distinct samples decoded from WEM 101 & WEM 102
        assert_eq!(decode_wem_bytes_to_pcm(&wems_after[0].1).unwrap().samples_i16[0], 11_111);
        assert_eq!(decode_wem_bytes_to_pcm(&wems_after[1].1).unwrap().samples_i16[0], 22_222);

        // 2. Mute WEM 103
        mute_bnk_wems(&tmp, test_bnk, &[103]).unwrap();
        let wems_muted = extract_bnk_wems(&parse_bnk_chunks(&fs::read(&bnk_path).unwrap()).unwrap()).unwrap();
        assert!(decode_wem_bytes_to_pcm(&wems_muted[2].1).unwrap().samples_i16.iter().all(|&s| s == 0));

        // 3. Partial restore of WEM 101 preserves WEM 102 custom sound & WEM 103 mute
        let (_, fully_restored) = restore_bnk_wems_from_pristine(&tmp, test_bnk, &[101]).unwrap();
        assert!(!fully_restored);
        let wems_part = extract_bnk_wems(&parse_bnk_chunks(&fs::read(&bnk_path).unwrap()).unwrap()).unwrap();
        assert_eq!(wems_part[0].1, w1, "WEM 101 must restore to vanilla");
        assert_eq!(decode_wem_bytes_to_pcm(&wems_part[1].1).unwrap().samples_i16[0], 22_222, "WEM 102 must remain custom");

        // 4. Restore remaining modified WEMs (102, 103) -> full bank restore & removes .bak
        let (_, fully_restored_2) = restore_bnk_wems_from_pristine(&tmp, test_bnk, &[102, 103]).unwrap();
        assert!(fully_restored_2);
        assert_eq!(fs::read(&bnk_path).unwrap(), raw_bnk);
        assert!(!bak_path_for(&bnk_path).exists());
        let _ = fs::remove_file(vault_backup_path(&bnk_path));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn live_rl_gameplay_sfx_resolves_flip_reset_jump_and_crossbar_if_installed() {
        let Some(inst) = crate::upk_engine::discover_rl_installations().into_iter().next() else {
            return;
        };
        let cooked = inst.cooked_dir;
        let entries = scan_gameplay_sfx_catalog(&cooked);
        assert!(!entries.is_empty(), "Expected gameplay SFX entries when RL is installed");

        let flip_reset = entries.iter().find(|e| e.id == "car_flip_reset").expect("Flip Reset must resolve");
        assert_eq!(flip_reset.wem_ids.len(), 2, "Flip Reset must resolve to 2 WEMs");

        let jump = entries.iter().find(|e| e.id == "car_jump").expect("Jump must resolve");
        assert_eq!(jump.wem_ids.len(), 8);

        let double_jump = entries.iter().find(|e| e.id == "car_double_jump").expect("Double Jump must resolve");
        assert_eq!(double_jump.wem_ids.len(), 8);

        let dodge = entries.iter().find(|e| e.id == "car_dodge").expect("Dodge must resolve");
        assert_eq!(dodge.wem_ids.len(), 8);

        let crossbar = entries.iter().find(|e| e.id == "ball_crossbar").expect("Crossbar must resolve");
        assert_eq!(crossbar.wem_ids.len(), 18, "Pure Crossbar / Post clang must isolate 18 WEMs");

        let grass = entries.iter().find(|e| e.id == "ball_bounce_grass").expect("Ball bounce grass must resolve");
        assert!(
            crossbar.wem_ids.iter().all(|w| !grass.wem_ids.contains(w)),
            "Crossbar WEMs must not overlap generic Grass ball bounces"
        );

        let ball_car = entries.iter().find(|e| e.id == "ball_hit_car").expect("Ball hit car must resolve");
        assert_eq!(ball_car.wem_ids.len(), 44);

        let demo = entries.iter().find(|e| e.id == "demo_opponent").expect("Demo opponent must resolve");
        assert_eq!(demo.wem_ids.len(), 1);

        let boost_big = entries.iter().find(|e| e.id == "boost_big_pad").expect("Big Boost Pad must resolve");
        assert_eq!(boost_big.wem_ids.len(), 1);
    }
}
