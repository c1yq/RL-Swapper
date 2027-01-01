//! Rocket League `.replay` browser, CRC-32 verifier, metadata parser & in-place renamer.

use crate::upk_engine::{
    atomic_copy_file, get_swapper_hub_dir, make_temp_sibling, publish_new_file, read_i32_le,
    read_u32_le, sha256_file_meta,
};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplayGoal {
    pub player_name: String,
    pub team: i32,
    pub frame: i32,
}

#[derive(Debug, Clone)]
pub struct ReplaySummary {
    pub path: PathBuf,
    pub header_digest: String,
    pub filename: String,
    pub platform: String,
    pub size_bytes: u64,
    pub modified_epoch: u64,
    pub replay_name: String,
    pub map_name: String,
    pub friendly_map: String,
    pub date_str: String,
    pub match_type: String,
    pub team0_score: i32,
    pub team1_score: i32,
    pub team_size: i32,
    pub total_seconds: f32,
    pub record_fps: f32,
    pub player_name: String,
    pub goals: Vec<ReplayGoal>,
    pub crc_valid: bool,
}

/// Discovers Epic (`DemosEpic`) and Steam (`Demos`) Rocket League replay directories.
pub fn discover_replay_dirs() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Some(docs) = dirs::document_dir()
        .or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Documents")))
    else {
        return out;
    };
    let ta = docs.join("My Games").join("Rocket League").join("TAGame");
    for (plat, sub) in [("Epic", "DemosEpic"), ("Steam", "Demos")] {
        let p = ta.join(sub);
        if p.is_dir() {
            out.push((plat.to_string(), p));
        }
    }
    out
}

const MAX_REPLAY_HEADER: usize = 16 * 1024 * 1024;

const RL_CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut b = 0;
        while b < 8 {
            if (c & 0x8000_0000) != 0 {
                c = (c << 1) ^ 0x04C1_1DB7;
            } else {
                c <<= 1;
            }
            b += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// Computes Rocket League's UE3 `appMemCrc` CRC-32 (`poly=0x04C11DB7`, pre-inverted seed `!0xEFCBF201`, `xorout=0xFFFFFFFF`).
pub fn calc_rl_replay_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = !0xEFCB_F201;
    for &b in data {
        let idx = ((crc >> 24) as u8) ^ b;
        crc = (crc << 8) ^ RL_CRC32_TABLE[idx as usize];
    }
    crc ^ 0xFFFF_FFFF
}

fn friendly_replay_map(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    if low.is_empty() {
        return "Unknown Arena".into();
    }
    if low.starts_with("eurostadium_night") {
        "Mannfield (Night)"
    } else if low.starts_with("eurostadium_dusk") {
        "Mannfield (Dusk)"
    } else if low.starts_with("eurostadium") {
        "Mannfield"
    } else if low.starts_with("stadium_p") || low == "stadium" {
        "DFH Stadium"
    } else if low.starts_with("stadium_day") {
        "DFH Stadium (Day)"
    } else if low.starts_with("stadium_winter") {
        "DFH Stadium (Snowy)"
    } else if low.starts_with("park_night") {
        "Beckwith Park (Midnight)"
    } else if low.starts_with("park_rainy") {
        "Beckwith Park (Stormy)"
    } else if low.starts_with("park_p") || low == "park" {
        "Beckwith Park"
    } else if low.starts_with("utopiastadium_dusk") {
        "Utopia Coliseum (Dusk)"
    } else if low.starts_with("utopiastadium_snow") {
        "Utopia Coliseum (Snowy)"
    } else if low.starts_with("utopiastadium") {
        "Utopia Coliseum"
    } else if low.starts_with("trainstation_night") {
        "Urban Central (Night)"
    } else if low.starts_with("trainstation_dawn") {
        "Urban Central (Dawn)"
    } else if low.starts_with("trainstation") {
        "Urban Central"
    } else if low.starts_with("wasteland") {
        "Wasteland"
    } else if low.starts_with("neotokyo_standard") {
        "Neo Tokyo"
    } else if low.starts_with("neotokyo") {
        "Tokyo Underpass"
    } else if low.starts_with("cs_day") {
        "Champions Field (Day)"
    } else if low.starts_with("cs_") {
        "Champions Field"
    } else if low.starts_with("chn_stadium_day") {
        "Forbidden Temple (Day)"
    } else if low.starts_with("chn_stadium") {
        "Forbidden Temple"
    } else if low.starts_with("outlaw_oasis") {
        "Deadeye Canyon (Oasis)"
    } else if low.starts_with("outlaw") {
        "Deadeye Canyon"
    } else if low.starts_with("ff_dusk") {
        "Estadio Vida"
    } else if low.starts_with("uf_day") {
        "Futura Garden"
    } else if low.starts_with("mall_day") {
        "Boostfield Mall"
    } else if low.starts_with("street") {
        "Sovereign Heights"
    } else if low.starts_with("farm_night") {
        "Farmstead (Night)"
    } else if low.starts_with("farm") {
        "Farmstead"
    } else if low.starts_with("beach_night") {
        "Salty Shores (Night)"
    } else if low.starts_with("beach") {
        "Salty Shores"
    } else if low.starts_with("woods_night") {
        "Drift Woods (Night)"
    } else if low.starts_with("woods") {
        "Drift Woods"
    } else if low.starts_with("labs_underpass") {
        "Underpass"
    } else if low.starts_with("underwater") {
        "Aquadome"
    } else if low.starts_with("arc_") {
        "Starbase ARC"
    } else {
        return raw.trim_end_matches("_P").trim_end_matches("_p").replace('_', " ");
    }
    .to_string()
}

fn read_replay_fstring(buf: &[u8], off: &mut usize) -> Option<String> {
    if *off + 4 > buf.len() {
        return None;
    }
    let len = read_i32_le(buf, *off);
    *off += 4;
    if len == 0 {
        return Some(String::new());
    }
    if len > 0 {
        let sz = len as usize;
        if sz > 16 * 1024 * 1024 || *off + sz > buf.len() {
            return None;
        }
        let raw_s = &buf[*off..*off + sz];
        let trimmed = raw_s.strip_suffix(&[0]).unwrap_or(raw_s);
        let s = match std::str::from_utf8(trimmed) {
            Ok(utf8) => utf8.trim_end_matches('\0').to_string(),
            Err(_) => trimmed
                .iter()
                .map(|&b| b as char)
                .collect::<String>()
                .trim_end_matches('\0')
                .to_string(),
        };
        *off += sz;
        Some(s)
    } else {
        let chars = len.unsigned_abs() as usize;
        let sz = chars.checked_mul(2)?;
        if sz > 16 * 1024 * 1024 || *off + sz > buf.len() {
            return None;
        }
        let mut units = Vec::with_capacity(chars);
        for chunk in buf[*off..*off + sz].chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        *off += sz;
        Some(
            String::from_utf16_lossy(&units)
                .trim_end_matches('\0')
                .to_string(),
        )
    }
}

fn write_replay_fstring(out: &mut Vec<u8>, s: &str) {
    if s.is_empty() {
        out.extend_from_slice(&0i32.to_le_bytes());
        return;
    }
    if s.is_ascii() {
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0);
        out.extend_from_slice(&(bytes.len() as i32).to_le_bytes());
        out.extend_from_slice(&bytes);
    } else {
        let mut units: Vec<u16> = s.encode_utf16().collect();
        units.push(0);
        let neg_len = -(units.len() as i32);
        out.extend_from_slice(&neg_len.to_le_bytes());
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
    }
}

#[derive(Default)]
struct HeaderParseOut {
    replay_name: String,
    map_name: String,
    date_str: String,
    match_type: String,
    team0_score: i32,
    team1_score: i32,
    team_size: i32,
    total_seconds: f32,
    record_fps: f32,
    player_name: String,
    goals: Vec<ReplayGoal>,
    replay_name_span: Option<(usize, usize)>,
    none_tag_offset: Option<usize>,
}

fn parse_property_map(buf: &[u8], off: &mut usize, top_level: bool, depth: usize, out: &mut HeaderParseOut) -> Option<GoalItem> {
    if depth > 16 {
        return None;
    }
    let mut goal_item = GoalItem::default();
    loop {
        let tag_start = *off;
        let prop_name = read_replay_fstring(buf, off)?;
        if prop_name.is_empty() {
            return None;
        }
        if prop_name == "None" {
            if top_level && out.none_tag_offset.is_none() {
                out.none_tag_offset = Some(tag_start);
            }
            return Some(goal_item);
        }
        let prop_type = read_replay_fstring(buf, off)?;
        if *off + 8 > buf.len() {
            return None;
        }
        // Replay property tag stores u64 value_size (lower 32 bits size, upper 32 bits array_index/0)
        let prop_size = read_u32_le(buf, *off) as usize;
        *off += 4;
        let _prop_idx = read_u32_le(buf, *off);
        *off += 4;

        match prop_type.as_str() {
            "IntProperty" => {
                if *off + 4 > buf.len() {
                    return None;
                }
                let val = read_i32_le(buf, *off);
                *off += 4;
                if top_level {
                    match prop_name.as_str() {
                        "Team0Score" => out.team0_score = val,
                        "Team1Score" => out.team1_score = val,
                        "TeamSize" => out.team_size = val,
                        _ => {}
                    }
                } else {
                    match prop_name.as_str() {
                        "PlayerTeam" => goal_item.team = val,
                        "frame" => goal_item.frame = val,
                        _ => {}
                    }
                }
            }
            "FloatProperty" => {
                if *off + 4 > buf.len() {
                    return None;
                }
                let bits = read_u32_le(buf, *off);
                *off += 4;
                let val = f32::from_bits(bits);
                if top_level {
                    match prop_name.as_str() {
                        "TotalSecondsPlayed" => out.total_seconds = val,
                        "RecordFPS" if val.is_finite() && val > 1.0 => out.record_fps = val,
                        _ => {}
                    }
                }
            }
            "QWordProperty" => {
                if *off + 8 > buf.len() {
                    return None;
                }
                *off += 8;
            }
            "BoolProperty" => {
                if *off + 1 > buf.len() {
                    return None;
                }
                *off += 1;
            }
            "StrProperty" | "NameProperty" => {
                let s = read_replay_fstring(buf, off)?;
                let tag_end = *off;
                if top_level {
                    match prop_name.as_str() {
                        "ReplayName" => {
                            out.replay_name = s;
                            out.replay_name_span = Some((tag_start, tag_end));
                        }
                        "MapName" => out.map_name = s,
                        "Date" => out.date_str = s,
                        "MatchType" => out.match_type = s,
                        "PlayerName" => out.player_name = s,
                        _ => {}
                    }
                } else if prop_name == "PlayerName" {
                    goal_item.player_name = s;
                }
            }
            "ByteProperty" => {
                let enum_ty = read_replay_fstring(buf, off)?;
                if enum_ty.starts_with("OnlinePlatform_") || prop_size == 0 {
                    // Single FString ByteProperty value
                } else if prop_size == 1 {
                    if *off + 1 > buf.len() {
                        return None;
                    }
                    *off += 1;
                } else {
                    let _enum_val = read_replay_fstring(buf, off)?;
                }
            }
            "ArrayProperty" => {
                if *off + 4 > buf.len() {
                    return None;
                }
                let arr_len = read_u32_le(buf, *off) as usize;
                *off += 4;
                if arr_len > 100_000 {
                    return None;
                }
                for _ in 0..arr_len {
                    let item = parse_property_map(buf, off, false, depth + 1, out)?;
                    if top_level && prop_name == "Goals" && !item.player_name.is_empty() {
                        out.goals.push(ReplayGoal {
                            player_name: item.player_name,
                            team: item.team,
                            frame: item.frame,
                        });
                    }
                }
            }
            "StructProperty" => {
                let _struct_nm = read_replay_fstring(buf, off)?;
                if *off + prop_size > buf.len() {
                    return None;
                }
                *off += prop_size;
            }
            _ => {
                if *off + prop_size > buf.len() {
                    return None;
                }
                *off += prop_size;
            }
        }
    }
}

#[derive(Default)]
struct GoalItem {
    player_name: String,
    team: i32,
    frame: i32,
}

fn locate_header_properties_start(header: &[u8]) -> Option<usize> {
    if header.len() < 12 {
        return None;
    }
    let major = read_u32_le(header, 0);
    let minor = read_u32_le(header, 4);
    let mut off = 8usize;
    if major > 868 || (major == 868 && minor >= 18) {
        if off + 4 > header.len() {
            return None;
        }
        let _net_ver = read_u32_le(header, off);
        off += 4;
    }
    let _game_type = read_replay_fstring(header, &mut off)?;
    Some(off)
}

/// Parses a Rocket League `.replay` header (verifying its CRC-32) into structured metadata.
pub fn parse_replay_header_bytes(
    bytes: &[u8],
    path: PathBuf,
    platform: &str,
    size_bytes: u64,
    modified_epoch: u64,
) -> Result<ReplaySummary, String> {
    if bytes.len() < 20 {
        return Err("Replay file too small".into());
    }
    let header_size = read_u32_le(bytes, 0) as usize;
    let header_crc = read_u32_le(bytes, 4);
    if !(12..=MAX_REPLAY_HEADER).contains(&header_size) || 8 + header_size > bytes.len() {
        return Err(format!("Invalid replay header size ({header_size})"));
    }
    let header = &bytes[8..8 + header_size];
    let crc_valid = calc_rl_replay_crc32(header) == header_crc;

    let mut off = locate_header_properties_start(header)
        .ok_or_else(|| "Failed reading replay version/game type header".to_string())?;
    let mut parsed = HeaderParseOut::default();
    parse_property_map(header, &mut off, true, 0, &mut parsed)
        .ok_or_else(|| "Failed parsing replay header property stream".to_string())?;

    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("replay.replay")
        .to_string();
    let friendly_map = friendly_replay_map(&parsed.map_name);

    Ok(ReplaySummary {
        path,
        header_digest: crate::upk_engine::sha256_bytes(&bytes[..8 + header_size]),
        filename,
        platform: platform.to_string(),
        size_bytes,
        modified_epoch,
        replay_name: parsed.replay_name,
        map_name: parsed.map_name,
        friendly_map,
        date_str: parsed.date_str,
        match_type: parsed.match_type,
        team0_score: parsed.team0_score,
        team1_score: parsed.team1_score,
        team_size: parsed.team_size,
        total_seconds: parsed.total_seconds,
        record_fps: if parsed.record_fps > 1.0 { parsed.record_fps } else { 30.0 },
        player_name: parsed.player_name,
        goals: parsed.goals,
        crc_valid,
    })
}

fn read_replay_header_slice(path: &Path) -> Result<(Vec<u8>, u64, u64), String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let size_bytes = meta.len();
    let modified_epoch = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut prefix = [0u8; 8];
    f.read_exact(&mut prefix).map_err(|e| e.to_string())?;
    let header_size = read_u32_le(&prefix, 0) as usize;
    if !(12..=MAX_REPLAY_HEADER).contains(&header_size) {
        return Err("Invalid replay header size".into());
    }
    let mut buf = vec![0u8; 8 + header_size];
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    f.read_exact(&mut buf).map_err(|e| e.to_string())?;
    Ok((buf, size_bytes, modified_epoch))
}

/// Scans all discovered Rocket League replay directories (`DemosEpic`, `Demos`) sorted newest first.
pub fn list_all_replays() -> Vec<ReplaySummary> {
    let mut out = Vec::new();
    for (plat, dir) in discover_replay_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let is_replay = p
                .extension()
                .and_then(|s| s.to_str())
                .map_or(false, |e| e.eq_ignore_ascii_case("replay"));
            if !is_replay || !p.is_file() {
                continue;
            }
            if let Ok((hdr, sz, ts)) = read_replay_header_slice(&p) {
                if let Ok(sum) = parse_replay_header_bytes(&hdr, p, &plat, sz, ts) {
                    out.push(sum);
                }
            }
        }
    }
    out.sort_by(|a, b| b.modified_epoch.cmp(&a.modified_epoch).then_with(|| a.filename.cmp(&b.filename)));
    out
}

mod recovery;
pub use recovery::{archive_replay, export_selected_replay, rename_selected_replay, ArchivedReplay};

/// Renames a `.replay`'s in-game `ReplayName` property in place, updating header size and CRC-32 atomically.
pub fn rename_replay_in_place(path: &Path, new_name: &str) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed reading replay: {e}"))?;
    if bytes.len() < 20 {
        return Err("Replay file too small".into());
    }
    let header_size = read_u32_le(&bytes, 0) as usize;
    if !(12..=MAX_REPLAY_HEADER).contains(&header_size) || 8 + header_size > bytes.len() {
        return Err("Invalid replay header size".into());
    }
    let header = &bytes[8..8 + header_size];
    if calc_rl_replay_crc32(header) != read_u32_le(&bytes, 4) {
        return Err("Replay header CRC mismatch. The original file was left unchanged.".into());
    }
    if new_name.contains('\0') || new_name.len() > MAX_REPLAY_HEADER {
        return Err("Invalid replay name. Use a shorter name without null characters.".into());
    }
    let body = &bytes[8 + header_size..];

    let mut off = locate_header_properties_start(header)
        .ok_or_else(|| "Failed reading replay version header".to_string())?;
    let mut parsed = HeaderParseOut::default();
    parse_property_map(header, &mut off, true, 0, &mut parsed)
        .ok_or_else(|| "Failed parsing replay properties".to_string())?;

    let cleaned = new_name.trim();
    let mut replacement = Vec::new();
    if !cleaned.is_empty() {
        write_replay_fstring(&mut replacement, "ReplayName");
        write_replay_fstring(&mut replacement, "StrProperty");
        let mut str_payload = Vec::new();
        write_replay_fstring(&mut str_payload, cleaned);
        replacement.extend_from_slice(&(str_payload.len() as u32).to_le_bytes());
        replacement.extend_from_slice(&0u32.to_le_bytes());
        replacement.extend_from_slice(&str_payload);
    }

    let (splice_start, splice_end) = if let Some((s, e)) = parsed.replay_name_span {
        (s, e)
    } else if let Some(none_off) = parsed.none_tag_offset {
        (none_off, none_off)
    } else {
        return Err("Could not locate ReplayName slot in header".into());
    };

    let new_len = header.len() - (splice_end - splice_start) + replacement.len();
    if new_len > MAX_REPLAY_HEADER {
        return Err("Replay name would exceed the supported header size.".into());
    }
    let mut new_header = Vec::with_capacity(new_len);
    new_header.extend_from_slice(&header[..splice_start]);
    new_header.extend_from_slice(&replacement);
    new_header.extend_from_slice(&header[splice_end..]);

    let new_size = new_header.len() as u32;
    let new_crc = calc_rl_replay_crc32(&new_header);

    let mut out = Vec::with_capacity(8 + new_header.len() + body.len());
    out.extend_from_slice(&new_size.to_le_bytes());
    out.extend_from_slice(&new_crc.to_le_bytes());
    out.extend_from_slice(&new_header);
    out.extend_from_slice(body);

    // Verify self-parse before writing to disk
    let check = parse_replay_header_bytes(&out, path.to_path_buf(), "Check", out.len() as u64, 0)?;
    if !check.crc_valid || check.replay_name != cleaned {
        return Err("Replay name or CRC verification failed before writing replay".into());
    }
    if out == bytes {
        return Ok(());
    }

    if sha256_file_meta(path)?.0 != crate::upk_engine::sha256_bytes(&bytes) {
        return Err("Replay changed while renaming. Refresh and retry.".into());
    }
    crate::upk_engine::atomic_write_bytes(path, &out)
}

pub fn export_replay_copy(src: &Path, dest: &Path) -> Result<(), String> {
    export_checked(src, dest, || Ok(()))
}

fn export_checked(src: &Path, dest: &Path, verify: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let same = match (fs::canonicalize(src), fs::canonicalize(dest)) {
        (Ok(a), Ok(b)) => a == b,
        _ => src == dest,
    };
    if same {
        return Err("Choose a different filename or folder to export a copy.".into());
    }
    let digest = sha256_file_meta(src)?.0;
    crate::upk_engine::atomic_copy_checked(src, dest, |staged| {
        if sha256_file_meta(staged)?.0 != digest || sha256_file_meta(src)?.0 != digest {
            return Err("Replay changed during export. Refresh and retry.".into());
        }
        verify()
    }).map_err(|e| format!("Failed exporting replay: {e}"))
}

/// Preserve the original filename on the first backup. Different bytes under the
/// same name get a content-based suffix. Repeated backups reuse identical copies.
fn backup_replay(src: &Path, folder: &Path) -> Result<bool, String> {
    let (digest, _, _) = sha256_file_meta(src)?;
    let name = src.file_name().ok_or("Missing replay filename")?;
    let stem = src.file_stem().ok_or("Missing replay filename")?;
    let mut version = stem.to_os_string();
    version.push(format!("-{}.replay", &digest[..16]));
    for dst in [folder.join(name), folder.join(version)] {
        if dst.try_exists().map_err(|e| e.to_string())? {
            if sha256_file_meta(&dst)?.0 == digest {
                return Ok(false);
            }
            continue;
        }
        // Copy to a short staging filename to avoid doubling long replay names.
        let temp = make_temp_sibling(&folder.join("replay"));
        let result = (|| {
            atomic_copy_file(src, &temp)?;
            if sha256_file_meta(&temp)?.0 != digest {
                return Err("Replay changed during the backup. Try again when it has finished saving.".to_string());
            }
            match publish_new_file(&temp, &dst) {
                Ok(()) => Ok(true),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
                Err(e) => Err(format!("Cannot save {}: {e}", dst.display())),
            }
        })();
        let _ = fs::remove_file(&temp);
        if result? {
            return Ok(true);
        }
        if sha256_file_meta(&dst)?.0 == digest {
            return Ok(false);
        }
    }
    Err(format!("Both backup names are occupied for {}", src.display()))
}

/// Returns the number of new copies saved in the platform-specific replay folders.
pub fn backup_all_replays_to_hub() -> Result<(usize, PathBuf), String> {
    let dest_dir = get_swapper_hub_dir().join("Backups").join("Replays");
    backup_replay_dirs(discover_replay_dirs(), dest_dir)
}

fn backup_replay_dirs(sources: Vec<(String, PathBuf)>, dest_dir: PathBuf) -> Result<(usize, PathBuf), String> {
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Failed creating backup folder: {e}"))?;
    let mut copied = 0usize;
    for (plat, src_dir) in sources {
        let plat_dir = dest_dir.join(plat.to_ascii_lowercase());
        let entries = fs::read_dir(&src_dir).map_err(|e| format!("Cannot read {}: {e}", src_dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("Cannot list {}: {e}", src_dir.display()))?;
            let p = entry.path();
            if p.extension().is_some_and(|ex| ex.eq_ignore_ascii_case("replay"))
                && entry.file_type().map_err(|e| e.to_string())?.is_file()
            {
                let saved = backup_replay(&p, &plat_dir)
                    .map_err(|e| format!("Replay backup stopped after {copied} file(s): {e}"))?;
                copied += usize::from(saved);
            }
        }
    }
    Ok((copied, dest_dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn build_synthetic_replay(replay_name: Option<&str>) -> Vec<u8> {
        let mut hdr = Vec::new();
        hdr.extend_from_slice(&868u32.to_le_bytes());
        hdr.extend_from_slice(&34u32.to_le_bytes());
        hdr.extend_from_slice(&12u32.to_le_bytes()); // net_version
        write_replay_fstring(&mut hdr, "TAGame.Replay_Soccar_TA");

        if let Some(rn) = replay_name {
            write_replay_fstring(&mut hdr, "ReplayName");
            write_replay_fstring(&mut hdr, "StrProperty");
            let mut sp = Vec::new();
            write_replay_fstring(&mut sp, rn);
            hdr.extend_from_slice(&(sp.len() as u32).to_le_bytes());
            hdr.extend_from_slice(&0u32.to_le_bytes());
            hdr.extend_from_slice(&sp);
        }

        write_replay_fstring(&mut hdr, "MapName");
        write_replay_fstring(&mut hdr, "NameProperty");
        let mut mp = Vec::new();
        write_replay_fstring(&mut mp, "EuroStadium_Night_P");
        hdr.extend_from_slice(&(mp.len() as u32).to_le_bytes());
        hdr.extend_from_slice(&0u32.to_le_bytes());
        hdr.extend_from_slice(&mp);

        write_replay_fstring(&mut hdr, "Team0Score");
        write_replay_fstring(&mut hdr, "IntProperty");
        hdr.extend_from_slice(&4u32.to_le_bytes());
        hdr.extend_from_slice(&0u32.to_le_bytes());
        hdr.extend_from_slice(&3i32.to_le_bytes());

        write_replay_fstring(&mut hdr, "None");

        let crc = calc_rl_replay_crc32(&hdr);
        let mut full = Vec::new();
        full.extend_from_slice(&(hdr.len() as u32).to_le_bytes());
        full.extend_from_slice(&crc.to_le_bytes());
        full.extend_from_slice(&hdr);
        full.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // body tail
        full
    }

    fn replay_fixture_dir() -> PathBuf {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rl-replays-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn regression_replay_rename_checks_crc_and_name_before_writing() {
        let root = replay_fixture_dir();
        let path = root.join("bad-crc.replay");
        let valid = build_synthetic_replay(Some("Game"));
        let mut damaged = valid.clone();
        damaged[4] ^= 1;
        fs::write(&path, &damaged).unwrap();
        assert!(rename_replay_in_place(&path, "Next").is_err());
        assert_eq!(fs::read(&path).unwrap(), damaged);
        fs::write(&path, &valid).unwrap();
        assert!(rename_replay_in_place(&path, "two\0names").is_err());
        assert_eq!(fs::read(&path).unwrap(), valid);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn regression_replay_backups_keep_each_version_once() {
        let root = replay_fixture_dir();
        let src = root.join("DemosEpic");
        fs::create_dir_all(&src).unwrap();
        let dest = root.join("Backups");
        let path = src.join("match.replay");
        let backup = || backup_replay_dirs(vec![("Epic".into(), src.clone())], dest.clone()).unwrap().0;
        let original = build_synthetic_replay(Some("Game"));
        fs::write(&path, &original).unwrap();
        assert_eq!(backup(), 1);
        let renamed = build_synthetic_replay(Some("Renamed"));
        fs::write(&path, &renamed).unwrap();
        assert_eq!(backup(), 1);
        let copies = dest.join("epic");
        assert_eq!(fs::read(copies.join("match.replay")).unwrap(), original);
        fs::create_dir(src.join("folder.replay")).unwrap();
        assert_eq!(backup(), 0);
        let bytes: Vec<_> = fs::read_dir(&copies).unwrap()
            .map(|entry| fs::read(entry.unwrap().path()).unwrap()).collect();
        assert_eq!(bytes.len(), 2);
        assert!(bytes.contains(&renamed));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rename_replay_roundtrip_updates_name_and_preserves_valid_crc() {
        let dir = replay_fixture_dir();
        let p = dir.join("sample.replay");

        // Case 1: Add ReplayName where none existed
        let raw = build_synthetic_replay(None);
        fs::write(&p, &raw).unwrap();
        rename_replay_in_place(&p, "Flip Reset Peaker").unwrap();
        let after1 = fs::read(&p).unwrap();
        let sum1 = parse_replay_header_bytes(&after1, p.clone(), "Epic", after1.len() as u64, 1).unwrap();
        assert!(sum1.crc_valid);
        assert_eq!(sum1.replay_name, "Flip Reset Peaker");
        assert_eq!(sum1.friendly_map, "Mannfield (Night)");
        assert_eq!(sum1.team0_score, 3);
        assert!(after1.ends_with(&[1, 2, 3, 4, 5, 6, 7, 8]));

        // Case 2: Overwrite existing ReplayName with shorter & UTF-16 name
        rename_replay_in_place(&p, "Champ ★").unwrap();
        let after2 = fs::read(&p).unwrap();
        let sum2 = parse_replay_header_bytes(&after2, p.clone(), "Epic", after2.len() as u64, 1).unwrap();
        assert!(sum2.crc_valid);
        assert_eq!(sum2.replay_name, "Champ ★");
        assert_eq!(sum2.team0_score, 3);
        assert!(after2.ends_with(&[1, 2, 3, 4, 5, 6, 7, 8]));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_live_rl_replays_crc_and_metadata_if_present() {
        let dirs = discover_replay_dirs();
        if dirs.is_empty() {
            return;
        }
        let mut parsed_count = 0usize;
        for (plat, dir) in dirs {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("replay")) {
                    let (hdr, sz, ts) = read_replay_header_slice(&p).expect("read replay header");
                    let sum = parse_replay_header_bytes(&hdr, p.clone(), &plat, sz, ts)
                        .unwrap_or_else(|e| panic!("failed parsing live replay {}: {e}", p.display()));
                    assert!(sum.crc_valid, "CRC mismatch in {}", p.display());
                    assert!(!sum.friendly_map.is_empty());
                    parsed_count += 1;
                }
            }
        }
        assert!(parsed_count >= 1 || discover_replay_dirs().is_empty());
    }

    #[test]
    fn replay_crc32_table_matches_bitwise_reference() {
        fn ref_bitwise(data: &[u8]) -> u32 {
            let mut crc: u32 = !0xEFCB_F201;
            for &b in data {
                crc ^= (b as u32) << 24;
                for _ in 0..8 {
                    if (crc & 0x8000_0000) != 0 {
                        crc = (crc << 1) ^ 0x04C1_1DB7;
                    } else {
                        crc <<= 1;
                    }
                }
            }
            crc ^ 0xFFFF_FFFF
        }
        assert_eq!(calc_rl_replay_crc32(&[]), ref_bitwise(&[]));
        assert_eq!(calc_rl_replay_crc32(b"TAGame.Replay_Soccar_TA"), ref_bitwise(b"TAGame.Replay_Soccar_TA"));
        let big: Vec<u8> = (0..4096).map(|i| ((i * 73 + 19) & 0xFF) as u8).collect();
        assert_eq!(calc_rl_replay_crc32(&big), ref_bitwise(&big));
    }

    #[test]
    fn friendly_replay_map_maps_mall_and_street_accurately() {
        assert_eq!(friendly_replay_map("Mall_Day_P"), "Boostfield Mall");
        assert_eq!(friendly_replay_map("Street_P"), "Sovereign Heights");
    }
}
