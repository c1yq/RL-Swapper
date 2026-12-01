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
    out.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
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
    let bak = bak_path_for(&live);
    let vault = vault_backup_path(&live);
    let src = if vault.is_file() {
        vault
    } else if bak.is_file() {
        bak
    } else if live.is_file() {
        live
    } else {
        return Err(format!("Soundbank not found: {}", filename));
    };
    fs::read(&src).map_err(|e| format!("Failed reading {}: {e}", src.display()))
}

/// Replaces the embedded `.wem` audio streams inside `target_bnk` with the `.wem` streams from `donor_bnk`
/// while preserving `target_bnk`'s exact `BKHD` header, `DIDX` media IDs, and `HIRC` event graph.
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

    let mut new_didx = Vec::with_capacity(target_entries.len() * 12);
    let mut new_data = Vec::new();
    for (idx, orig_id) in target_entries.iter().enumerate() {
        while new_data.len() % 16 != 0 {
            new_data.push(0);
        }
        let off = new_data.len() as u32;
        let payload = &donor_wems[idx % donor_wems.len()].1;
        new_data.extend_from_slice(payload);
        new_didx.extend_from_slice(&orig_id.to_le_bytes());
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
        } else {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(payload);
        }
    }

    parse_bnk_chunks(&out)?;
    let target_live = cooked_dir.join(target_bnk);
    ensure_pristine_before_swap(&target_live)?;
    fs::write(&target_live, &out).map_err(|e| format!("Failed writing {}: {e}", target_bnk))?;
    Ok(format!(
        "Swapped {} Wwise sound stream(s): {} -> {}",
        target_entries.len(),
        donor_bnk,
        target_bnk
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
    ensure_pristine_before_swap(&target_live)?;
    fs::write(&target_live, &out).map_err(|e| format!("Failed muting {}: {e}", target_bnk))?;
    Ok(format!("Muted {} (restorable anytime)", target_bnk))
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
        out.extend_from_slice(b"HIRC");
        out.extend_from_slice(&4u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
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
        fs::write(dir.join("VO_Champions.bnk"), &target).unwrap();

        let msg = swap_bnk_audio_streams(&dir, "VO_NeoTokyo.bnk", "VO_Champions.bnk").unwrap();
        assert!(msg.contains("3 Wwise sound stream(s)"));
        assert!(dir.join("VO_Champions.bnk.bak").is_file());

        let modified = fs::read(dir.join("VO_Champions.bnk")).unwrap();
        let chunks = parse_bnk_chunks(&modified).unwrap();
        assert_eq!(&chunks[0].1[4..8], &0x2222u32.to_le_bytes(), "Target BKHD bank ID must stay intact");
        let wems = extract_bnk_wems(&chunks).unwrap();
        assert_eq!(wems.len(), 3);
        assert_eq!(wems[0], (101, b"RIFF_NEO_A".to_vec()));
        assert_eq!(wems[1], (102, b"RIFF_NEO_B".to_vec()));
        assert_eq!(wems[2], (103, b"RIFF_NEO_A".to_vec()));

        mute_bnk_bank(&dir, "VO_Champions.bnk").unwrap();
        let muted = fs::read(dir.join("VO_Champions.bnk")).unwrap();
        let mchunks = parse_bnk_chunks(&muted).unwrap();
        assert_eq!(mchunks.len(), 1);
        assert_eq!(&mchunks[0].0, b"BKHD");

        assert!(restore_single_package(&dir.join("VO_Champions.bnk")));
        assert_eq!(fs::read(dir.join("VO_Champions.bnk")).unwrap(), target);
        let _ = fs::remove_dir_all(&dir);
    }
}
