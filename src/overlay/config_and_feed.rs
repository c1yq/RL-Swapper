//! `TAStatsAPI.ini` config, match-state JSON parser, safe URL opener & TCP stats client.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::ranks::*;
#[allow(unused_imports)]
use super::render::*;
#[allow(unused_imports)]
use super::win32::*;

// ── 1. `TAStatsAPI.ini` & `UIScale` Configuration Helpers ────────────────────

pub fn rl_config_dir() -> Option<PathBuf> {
    let user = std::env::var("USERPROFILE").ok()?;
    let p = PathBuf::from(user)
        .join("Documents")
        .join("My Games")
        .join("Rocket League")
        .join("TAGame")
        .join("Config");
    Some(p)
}

pub fn stats_api_ini_path() -> Option<PathBuf> {
    Some(rl_config_dir()?.join("TAStatsAPI.ini"))
}

pub fn stats_api_bak_path(ini_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.swapper-bak", ini_path.display()))
}

/// Checks whether `[TAGame.MatchStatsExporter_TA]` has `PacketSendRate > 0` (and is not explicitly disabled).
pub fn is_stats_api_enabled_in_text(ini_text: &str) -> bool {
    let mut in_sec = false;
    let mut b_enabled = None;
    let mut send_rate = 0i32;
    for raw_line in ini_text.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_sec = line.eq_ignore_ascii_case("[TAGame.MatchStatsExporter_TA]");
            continue;
        }
        if !in_sec || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("bEnabled") {
                b_enabled = Some(val.eq_ignore_ascii_case("true") || val == "1");
            } else if key.eq_ignore_ascii_case("PacketSendRate") {
                send_rate = val.parse::<f32>().map(|f| f.round() as i32).unwrap_or(0);
            }
        }
    }
    match b_enabled {
        Some(flag) => flag && send_rate > 0,
        None => send_rate > 0,
    }
}

pub fn is_stats_api_enabled() -> bool {
    let Some(p) = stats_api_ini_path() else {
        return false;
    };
    fs::read_to_string(p)
        .map(|t| is_stats_api_enabled_in_text(&t))
        .unwrap_or(false)
}

/// Patches `[TAGame.MatchStatsExporter_TA]` inside `TAStatsAPI.ini` using Rocket League's official keys
/// (`Port=49123`, `WebPort=49124`, `PacketSendRate=5`) so Rocket League starts its localhost TCP stats server.
pub fn patch_stats_api_ini_text(existing: &str, port: u16) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut found_sec = false;
    let mut in_sec = false;
    let mut wrote_port = false;
    let mut wrote_web_port = false;
    let mut wrote_rate = false;

    for raw in existing.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_sec {
                if !wrote_port {
                    out_lines.push(format!("Port={}", port));
                }
                if !wrote_web_port {
                    out_lines.push("WebPort=49124".into());
                }
                if !wrote_rate {
                    out_lines.push("PacketSendRate=5".into());
                }
            }
            in_sec = trimmed.eq_ignore_ascii_case("[TAGame.MatchStatsExporter_TA]");
            if in_sec {
                found_sec = true;
            }
            out_lines.push(raw.to_string());
            continue;
        }

        if in_sec && !trimmed.starts_with(';') {
            if let Some((k, _)) = trimmed.split_once('=') {
                let key = k.trim();
                if key.eq_ignore_ascii_case("bEnabled") {
                    continue;
                } else if key.eq_ignore_ascii_case("Port") {
                    out_lines.push(format!("Port={}", port));
                    wrote_port = true;
                    continue;
                } else if key.eq_ignore_ascii_case("WebPort") {
                    out_lines.push("WebPort=49124".into());
                    wrote_web_port = true;
                    continue;
                } else if key.eq_ignore_ascii_case("PacketSendRate") {
                    out_lines.push("PacketSendRate=5".into());
                    wrote_rate = true;
                    continue;
                }
            }
        }
        out_lines.push(raw.to_string());
    }

    if in_sec {
        if !wrote_port {
            out_lines.push(format!("Port={}", port));
        }
        if !wrote_web_port {
            out_lines.push("WebPort=49124".into());
        }
        if !wrote_rate {
            out_lines.push("PacketSendRate=5".into());
        }
    } else if !found_sec {
        if !out_lines.is_empty() {
            out_lines.push(String::new());
        }
        out_lines.push("[TAGame.MatchStatsExporter_TA]".into());
        out_lines.push(format!("Port={}", port));
        out_lines.push("WebPort=49124".into());
        out_lines.push("PacketSendRate=5".into());
    }

    out_lines.join("\r\n") + "\r\n"
}

/// Backs up `TAStatsAPI.ini` and enables Rocket League's built-in localhost TCP match stats server (zero memory reading).
pub fn enable_stats_api() -> Result<String, String> {
    let ini_path = stats_api_ini_path().ok_or("Could not locate Documents\\My Games\\Rocket League config folder")?;
    if let Some(parent) = ini_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bak = stats_api_bak_path(&ini_path);
    if ini_path.is_file() && !bak.is_file() {
        let _ = fs::copy(&ini_path, &bak);
    }
    let existing = fs::read_to_string(&ini_path).unwrap_or_default();
    let updated = patch_stats_api_ini_text(&existing, STATS_API_PORT);
    fs::write(&ini_path, updated).map_err(|e| format!("Failed saving match feed config: {e}"))?;
    Ok("Match Feed enabled — restart Rocket League (Borderless mode) to connect.".into())
}

/// Restores `TAStatsAPI.ini` from backup (or sets `PacketSendRate=0`).
pub fn disable_stats_api() -> Result<String, String> {
    let ini_path = stats_api_ini_path().ok_or("Could not locate Rocket League config folder")?;
    let bak = stats_api_bak_path(&ini_path);
    if bak.is_file() {
        fs::copy(&bak, &ini_path).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&bak);
    } else if ini_path.is_file() {
        let txt = "[TAGame.MatchStatsExporter_TA]\r\nPort=49123\r\nWebPort=49124\r\nPacketSendRate=0\r\n";
        fs::write(&ini_path, txt).map_err(|e| e.to_string())?;
    }
    Ok("Match Feed disabled (original settings restored).".into())
}

/// Reads Rocket League's `UIScale` from `TASystemSettings.ini` / `GameUserSettings.ini` (`0.6 ..= 1.4`).
pub fn read_rl_ui_scale() -> f32 {
    let Some(cfg_dir) = rl_config_dir() else {
        return 1.0;
    };
    for fname in ["TASystemSettings.ini", "GameUserSettings.ini"] {
        if let Ok(txt) = fs::read_to_string(cfg_dir.join(fname)) {
            for line in txt.lines() {
                if let Some((k, v)) = line.trim().split_once('=') {
                    if k.trim().eq_ignore_ascii_case("UIScale") {
                        if let Ok(sc) = v.trim().parse::<f32>() {
                            return sc.clamp(0.65, 1.35);
                        }
                    }
                }
            }
        }
    }
    1.0
}

// ── 2. Match State JSON Parser & Tracker Profile URL Builder ─────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatchPlayer {
    pub name: String,
    pub primary_id: String,
    pub platform: String,
    pub team: u8, // 0 = Blue, 1 = Orange
    pub score: i32,
    pub goals: i32,
    pub assists: i32,
    pub saves: i32,
    pub shots: i32,
    pub is_bot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchGoalEvent {
    pub scorer: String,
    pub team: u8,
    pub clock_label: String,
}

#[derive(Debug, Clone, Default)]
pub struct MatchStateSnapshot {
    pub connected: bool,
    pub in_match: bool,
    pub arena: String,
    pub playlist_id: i32,
    pub time_seconds: i32,
    pub is_overtime: bool,
    pub has_winner: bool,
    pub blue_score: i32,
    pub orange_score: i32,
    pub players: Vec<MatchPlayer>,
    pub recent_goals: Vec<MatchGoalEvent>,
    pub packets_received: u64,
    pub last_packet_at: Option<Instant>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NowPlayingInfo {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlayTriggerMode {
    HoldTabOrSelect,
    ToggleF8OrCombo,
    AlwaysInMatch,
}

impl Default for OverlayTriggerMode {
    fn default() -> Self {
        Self::HoldTabOrSelect
    }
}

impl OverlayTriggerMode {
    pub const ALL: [Self; 3] = [
        Self::HoldTabOrSelect,
        Self::ToggleF8OrCombo,
        Self::AlwaysInMatch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HoldTabOrSelect => "Hold Tab / Controller Select",
            Self::ToggleF8OrCombo => "Toggle F8 / Select + RB",
            Self::AlwaysInMatch => "Always Shown In Match",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackerProvider {
    RlStatsGg,
    RlStatsNet,
    RlTrackerNetwork,
}

impl Default for TrackerProvider {
    fn default() -> Self {
        Self::RlStatsGg
    }
}

impl TrackerProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::RlStatsGg => "RLStats.gg",
            Self::RlStatsNet => "RLStats.net",
            Self::RlTrackerNetwork => "RL Tracker Network",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlaySettings {
    pub enabled: bool,
    pub trigger_mode: OverlayTriggerMode,
    pub tracker_provider: TrackerProvider,
    #[serde(default)]
    pub active_mode: RankedMode,
    pub show_now_playing: bool,
    #[serde(skip)]
    pub desktop_preview: bool,
    pub scale: f32,
    #[serde(default)]
    pub rapidapi_key: String,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            trigger_mode: OverlayTriggerMode::HoldTabOrSelect,
            tracker_provider: TrackerProvider::RlStatsGg,
            active_mode: RankedMode::Doubles2v2,
            show_now_playing: true,
            desktop_preview: false,
            scale: 1.0,
            rapidapi_key: String::new(),
        }
    }
}

pub(super) fn json_val_ci<'a>(map: &'a serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<&'a serde_json::Value> {
    for &k in keys {
        if let Some((_, v)) = map.iter().find(|(mk, _)| mk.eq_ignore_ascii_case(k)) {
            return Some(v);
        }
    }
    None
}

pub(super) fn json_str_ci(map: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> String {
    json_val_ci(map, keys)
        .and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.as_i64().map(|n| n.to_string()))
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default()
}

pub(super) fn json_i32_ci(map: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<i32> {
    let v = json_val_ci(map, keys)?;
    v.as_i64()
        .map(|n| n as i32)
        .or_else(|| v.as_f64().map(|f| f.round() as i32))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i32>().ok()))
}

pub(super) fn json_bool_ci(map: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<bool> {
    let v = json_val_ci(map, keys)?;
    v.as_bool()
        .or_else(|| v.as_i64().map(|n| n != 0))
        .or_else(|| v.as_str().map(|s| s.eq_ignore_ascii_case("true") || s == "1"))
}

pub fn format_match_clock(secs: i32, is_ot: bool) -> String {
    let s = secs.unsigned_abs();
    let m = s / 60;
    let rem = s % 60;
    if is_ot {
        format!("+{}:{:02}", m, rem)
    } else {
        format!("{}:{:02}", m, rem)
    }
}

/// Extracts complete balanced `{ ... }` JSON objects from a raw TCP byte stream buffer,
/// keeping any incomplete trailing fragment in `buf` for the next TCP read.
pub fn extract_json_objects_from_stream(buf: &mut String) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = buf.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escape = false;
    let mut start: Option<usize> = None;
    let mut consumed_end = 0usize;

    for (i, &b) in bytes.iter().enumerate() {
        if start.is_none() {
            if b == b'{' {
                start = Some(i);
                depth = 1;
                in_str = false;
                escape = false;
            }
            continue;
        }
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(buf[s..=i].to_string());
                        consumed_end = i + 1;
                    }
                }
            }
            _ => {}
        }
    }

    if consumed_end > 0 {
        buf.drain(..consumed_end);
    } else if start.is_none() && buf.len() > 4096 {
        buf.clear();
    } else if buf.len() > 512 * 1024 {
        buf.clear();
    }
    out
}

/// Updates `state` in-place from a Rocket League `MatchStatsExporter_TA` JSON payload
/// (supporting both direct objects and `{"Event": "...", "Data": "<json-string-or-object>"}` envelopes).
pub fn parse_match_stats_packet(state: &mut MatchStateSnapshot, raw_json: &str) -> bool {
    let trimmed = raw_json.trim().trim_matches('\0');
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return false;
    };
    let Some(outer_root) = val.as_object() else {
        return false;
    };

    // Unwrap `{"Event": "...", "Data": "{...}"}` double-encoded envelope if present
    let unwrapped_holder: Option<serde_json::Value> = json_val_ci(outer_root, &["Data", "Payload"])
        .and_then(|d| {
            if let Some(s) = d.as_str() {
                serde_json::from_str::<serde_json::Value>(s.trim()).ok()
            } else if d.is_object() {
                Some(d.clone())
            } else {
                None
            }
        });
    let root = unwrapped_holder
        .as_ref()
        .and_then(|v| v.as_object())
        .unwrap_or(outer_root);

    state.connected = true;
    state.packets_received = state.packets_received.saturating_add(1);
    state.last_packet_at = Some(Instant::now());

    let game_obj = json_val_ci(root, &["Game", "Match", "State", "game"])
        .and_then(|v| v.as_object())
        .unwrap_or(root);

    if let Some(t) = json_i32_ci(game_obj, &["TimeSeconds", "TimeRemaining", "secondsRemaining", "Time"]) {
        state.time_seconds = t;
    }
    if let Some(ot) = json_bool_ci(game_obj, &["bOvertime", "isOT", "Overtime", "IsOvertime"]) {
        state.is_overtime = ot;
    }
    if let Some(hw) = json_bool_ci(game_obj, &["bHasWinner", "hasWinner", "HasWinner", "MatchEnded"]) {
        state.has_winner = hw;
    }
    let arena = json_str_ci(game_obj, &["Arena", "arena", "gameMap", "MapName", "Map"]);
    if !arena.is_empty() {
        if !state.arena.is_empty() && !state.arena.eq_ignore_ascii_case(&arena) {
            // New arena loaded: reset prior match scores, winner flag, and goal feed
            state.blue_score = 0;
            state.orange_score = 0;
            state.has_winner = false;
            state.is_overtime = false;
            state.recent_goals.clear();
        }
        state.arena = arena;
    }
    if let Some(pl) = json_i32_ci(game_obj, &["PlaylistId", "Playlist"]) {
        state.playlist_id = pl;
    }

    if let Some(teams) = json_val_ci(root, &["Teams", "teams"])
        .or_else(|| json_val_ci(game_obj, &["Teams", "teams"]))
        .and_then(|v| v.as_array())
    {
        for (idx, t_val) in teams.iter().enumerate() {
            if let Some(tobj) = t_val.as_object() {
                let tnum = json_i32_ci(tobj, &["TeamNum", "TeamIndex", "Team", "id"]).unwrap_or(idx as i32);
                let sc = json_i32_ci(tobj, &["Score", "Goals", "score"]).unwrap_or(0);
                if tnum == 0 {
                    state.blue_score = sc;
                } else if tnum == 1 {
                    state.orange_score = sc;
                }
            }
        }
    }

    let players_val = json_val_ci(root, &["Players", "players"])
        .or_else(|| json_val_ci(game_obj, &["Players", "players"]));
    if let Some(pv) = players_val {
        let player_objs: Vec<&serde_json::Map<String, serde_json::Value>> = if let Some(arr) = pv.as_array() {
            arr.iter().filter_map(|x| x.as_object()).collect()
        } else if let Some(map) = pv.as_object() {
            map.values().filter_map(|x| x.as_object()).collect()
        } else {
            Vec::new()
        };
        let mut parsed_players = Vec::with_capacity(player_objs.len());
        for pobj in player_objs {
            let name = json_str_ci(pobj, &["Name", "PlayerName", "name"]);
            if name.is_empty() {
                continue;
            }
            let mut primary_id = json_str_ci(
                pobj,
                &["PrimaryId", "PlatformId", "OnlineID", "UniqueId", "SteamID", "EpicAccountId", "id"],
            );
            let mut platform = json_str_ci(pobj, &["Platform", "System"]);
            if platform.is_empty() && primary_id.contains('|') {
                let mut sp = primary_id.split('|');
                platform = sp.next().unwrap_or("").to_string();
                primary_id = sp.next().unwrap_or("").to_string();
            }
            let team = json_i32_ci(pobj, &["TeamNum", "Team", "team"]).unwrap_or(0).clamp(0, 1) as u8;
            let score = json_i32_ci(pobj, &["Score", "MatchScore", "score"]).unwrap_or(0);
            let goals = json_i32_ci(pobj, &["Goals", "MatchGoals", "goals"]).unwrap_or(0);
            let assists = json_i32_ci(pobj, &["Assists", "MatchAssists", "assists"]).unwrap_or(0);
            let saves = json_i32_ci(pobj, &["Saves", "MatchSaves", "saves"]).unwrap_or(0);
            let shots = json_i32_ci(pobj, &["Shots", "MatchShots", "shots"]).unwrap_or(0);
            let is_bot = json_bool_ci(pobj, &["bBot", "IsBot", "isBot"]).unwrap_or(false);
            parsed_players.push(MatchPlayer {
                name,
                primary_id,
                platform,
                team,
                score,
                goals,
                assists,
                saves,
                shots,
                is_bot,
            });
        }
        parsed_players.sort_by(|a, b| a.team.cmp(&b.team).then_with(|| b.score.cmp(&a.score)));
        state.in_match = !parsed_players.is_empty() && !state.has_winner;
        state.players = parsed_players;
    }

    let ev_name = {
        let e1 = json_str_ci(outer_root, &["Event", "EventName", "event"]);
        if e1.is_empty() {
            json_str_ci(root, &["Event", "EventName", "event"])
        } else {
            e1
        }
    };
    let ev_low = ev_name.to_ascii_lowercase();
    if ev_low.contains("goal") {
        if let Some(sc_obj) = json_val_ci(root, &["Scorer", "scorer"]).and_then(|v| v.as_object()) {
            let scorer = json_str_ci(sc_obj, &["Name", "PlayerName", "name"]);
            let team = json_i32_ci(sc_obj, &["TeamNum", "Team", "teamnum", "team"]).unwrap_or(0).clamp(0, 1) as u8;
            if !scorer.is_empty() {
                state.recent_goals.push(MatchGoalEvent {
                    scorer,
                    team,
                    clock_label: format_match_clock(state.time_seconds, state.is_overtime),
                });
                if state.recent_goals.len() > 5 {
                    state.recent_goals.remove(0);
                }
            }
        }
    } else if ev_low.contains("matchend") || ev_low.contains("exit") || ev_low.contains("destroyed") {
        state.in_match = false;
        state.has_winner = false;
        state.is_overtime = false;
        state.time_seconds = 0;
        state.blue_score = 0;
        state.orange_score = 0;
        state.players.clear();
        state.recent_goals.clear();
    }

    true
}

pub(super) fn percent_encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Builds a Rocket League Tracker Network or RLStats profile URL for `player`.
pub fn build_player_tracker_url(player: &MatchPlayer, provider: TrackerProvider) -> Option<String> {
    if player.is_bot {
        return None;
    }
    let plat_low = player.platform.to_lowercase();
    let is_steam = plat_low.contains("steam")
        || (player.primary_id.len() == 17 && player.primary_id.starts_with("7656119"));
    let is_psn = plat_low.contains("ps4") || plat_low.contains("ps5") || plat_low.contains("psn") || plat_low.contains("playstation");
    let is_xbl = plat_low.contains("xbox") || plat_low.contains("xbl") || plat_low.contains("gdk");
    let is_switch = plat_low.contains("switch") || plat_low.contains("nintendo") || plat_low.contains("nnx");

    let lookup_id = if is_steam && !player.primary_id.is_empty() && player.primary_id != "0" {
        player.primary_id.as_str()
    } else if !player.name.trim().is_empty() {
        player.name.trim()
    } else if !player.primary_id.is_empty() {
        player.primary_id.as_str()
    } else {
        return None;
    };
    let enc = percent_encode_segment(lookup_id);

    match provider {
        TrackerProvider::RlStatsGg => {
            Some(format!("https://rlstats.gg/?q={}", enc))
        }
        TrackerProvider::RlTrackerNetwork => {
            let slug = if is_steam {
                "steam"
            } else if is_psn {
                "psn"
            } else if is_xbl {
                "xbl"
            } else if is_switch {
                "switch"
            } else {
                "epic"
            };
            Some(format!(
                "https://rocketleague.tracker.network/rocket-league/profile/{}/{}/overview",
                slug, enc
            ))
        }
        TrackerProvider::RlStatsNet => {
            let slug = if is_steam {
                "Steam"
            } else if is_psn {
                "PS4"
            } else if is_xbl {
                "Xbox"
            } else {
                "Epic"
            };
            Some(format!("https://rlstats.net/profile/{}/{}", slug, enc))
        }
    }
}

/// Opens an `http://` or `https://` URL safely via Win32 `ShellExecuteW` (never `cmd.exe`),
/// preventing shell metacharacter (`&`, `|`) injection and avoiding console window flashes.
#[cfg(target_os = "windows")]
pub fn open_url_safely(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Refused to open non-HTTP(S) URL.".into());
    }
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::shellapi::ShellExecuteW;
    use winapi::um::winuser::SW_SHOWNORMAL;
    let op: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = std::ffi::OsStr::new(trimmed).encode_wide().chain(Some(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if res <= 32 {
        return Err(format!("Failed opening URL (ShellExecuteW code {})", res));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_url_safely(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Refused to open non-HTTP(S) URL.".into());
    }
    std::process::Command::new("xdg-open")
        .arg(trimmed)
        .spawn()
        .map_err(|e| format!("Failed opening browser: {e}"))?;
    Ok(())
}

pub fn open_player_tracker(player: &MatchPlayer, provider: TrackerProvider) -> Result<String, String> {
    let url = build_player_tracker_url(player, provider)
        .ok_or_else(|| format!("{} is a bot or has no online profile ID", player.name))?;
    open_url_safely(&url)?;
    Ok(url)
}

pub fn spawn_stats_api_tcp_client(
    running: Arc<AtomicBool>,
    match_state: Arc<Mutex<MatchStateSnapshot>>,
    port: u16,
) {
    thread::spawn(move || {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let mut read_buf = [0u8; 8192];
        while running.load(Ordering::Relaxed) {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(700)) {
                Ok(mut stream) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    if let Ok(mut g) = match_state.lock() {
                        g.connected = true;
                    }
                    let mut acc = String::new();
                    while running.load(Ordering::Relaxed) {
                        match stream.read(&mut read_buf) {
                            Ok(0) => break, // Rocket League closed the socket
                            Ok(n) => {
                                let chunk = String::from_utf8_lossy(&read_buf[..n]);
                                acc.push_str(&chunk);
                                let objs = extract_json_objects_from_stream(&mut acc);
                                if !objs.is_empty() {
                                    if let Ok(mut g) = match_state.lock() {
                                        for obj in objs {
                                            parse_match_stats_packet(&mut g, &obj);
                                        }
                                    }
                                }
                            }
                            Err(ref e)
                                if e.kind() == std::io::ErrorKind::WouldBlock
                                    || e.kind() == std::io::ErrorKind::TimedOut =>
                            {
                                continue;
                            }
                            Err(_) => break,
                        }
                    }
                    if let Ok(mut g) = match_state.lock() {
                        *g = MatchStateSnapshot::default();
                    }
                }
                Err(_) => {
                    if let Ok(mut g) = match_state.lock() {
                        g.connected = false;
                    }
                }
            }
            for _ in 0..6 {
                if !running.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
    });
}

