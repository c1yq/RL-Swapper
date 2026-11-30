//! Rocket League Live Match Overlay, Pixel-Art Rank Badges, `rlstats.gg` Lookup & Win32 Click-Through Window.


use crate::templates::draw_text_5x7;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};


mod config_and_feed;
mod ranks;
mod render;
mod win32;

pub use config_and_feed::*;
pub use ranks::*;
pub use render::*;
pub use win32::*;

pub const STATS_API_PORT: u16 = 49123;

// ── 5. Managed Background `OverlayController` ────────────────────────────────

pub struct OverlayController {
    pub settings: Arc<Mutex<OverlaySettings>>,
    pub match_state: Arc<Mutex<MatchStateSnapshot>>,
    pub now_playing: Arc<Mutex<Option<NowPlayingInfo>>>,
    pub player_ranks: Arc<Mutex<HashMap<String, PlayerRankProfile>>>,
    running: Arc<AtomicBool>,
}

impl OverlayController {
    pub fn start(initial: OverlaySettings) -> Self {
        let settings = Arc::new(Mutex::new(initial));
        let match_state = Arc::new(Mutex::new(MatchStateSnapshot::default()));
        let now_playing = Arc::new(Mutex::new(None));
        let player_ranks = Arc::new(Mutex::new(HashMap::new()));
        let running = Arc::new(AtomicBool::new(true));

        // 1. TCP client connecting to Rocket League's MatchStatsExporter_TA server (127.0.0.1:49123)
        spawn_stats_api_tcp_client(
            Arc::clone(&running),
            Arc::clone(&match_state),
            STATS_API_PORT,
        );

        // 2. Windows SMTC Now Playing poller (only polls when RL is foreground or Preview is active)
        {
            let run_m = Arc::clone(&running);
            let cfg_m = Arc::clone(&settings);
            let np_m = Arc::clone(&now_playing);
            thread::spawn(move || {
                while run_m.load(Ordering::Relaxed) {
                    let (active_np, preview) = cfg_m
                        .lock()
                        .map(|c| (c.enabled && c.show_now_playing, c.desktop_preview))
                        .unwrap_or((false, false));
                    if active_np && (preview || win32::is_rocket_league_foreground()) {
                        let info = win32::query_windows_smtc_once();
                        if let Ok(mut g) = np_m.lock() {
                            *g = info;
                        }
                    }
                    for _ in 0..35 {
                        if !run_m.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(200));
                    }
                }
            });
        }

        // 2B. Separate live lobby player rank auto-fetch thread (never blocks SMTC!)
        {
            let run_r = Arc::clone(&running);
            let cfg_r = Arc::clone(&settings);
            let ms_r = Arc::clone(&match_state);
            let rk_r = Arc::clone(&player_ranks);
            thread::spawn(move || {
                let mut queried: std::collections::HashSet<String> = std::collections::HashSet::new();
                let mut last_api_key = String::new();
                while run_r.load(Ordering::Relaxed) {
                    let (ov_on, rapid_key) = cfg_r
                        .lock()
                        .map(|c| (c.enabled, c.rapidapi_key.trim().to_string()))
                        .unwrap_or((false, String::new()));
                    if rapid_key != last_api_key {
                        queried.clear();
                        last_api_key = rapid_key.clone();
                    }
                    if queried.len() > 256 {
                        queried.clear();
                    }
                    if ov_on {
                        let players: Vec<(String, String, String)> = ms_r
                            .lock()
                            .map(|s| {
                                s.players
                                    .iter()
                                    .filter(|p| !p.is_bot && !p.name.trim().is_empty())
                                    .map(|p| (p.platform.clone(), p.name.clone(), p.primary_id.clone()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        for (plat, nm, pid) in players {
                            if !run_r.load(Ordering::Relaxed) {
                                break;
                            }
                            let key = nm.to_ascii_lowercase();
                            if queried.insert(key.clone()) {
                                let eff_plat = if plat.is_empty() { "Epic" } else { plat.as_str() };
                                // For Steam RapidAPI lookups, prefer SteamID64 (`primary_id`) when numeric
                                let lookup_q = if eff_plat.eq_ignore_ascii_case("steam")
                                    && pid.len() >= 15
                                    && pid.chars().all(|c| c.is_ascii_digit())
                                {
                                    pid.as_str()
                                } else {
                                    nm.as_str()
                                };
                                let mut prof = fetch_player_ranks_for_overlay(
                                    eff_plat,
                                    lookup_q,
                                    (!rapid_key.is_empty()).then_some(rapid_key.as_str()),
                                );
                                prof.display_name = nm.clone();
                                if let Ok(mut g) = rk_r.lock() {
                                    g.insert(key, prof);
                                }
                            }
                        }
                    }
                    for _ in 0..15 {
                        if !run_r.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(200));
                    }
                }
            });
        }

        // 3. Native Win32 transparent click-through topmost window
        win32::spawn_win32_layered_overlay_thread(
            Arc::clone(&running),
            Arc::clone(&settings),
            Arc::clone(&match_state),
            Arc::clone(&now_playing),
            Arc::clone(&player_ranks),
        );

        Self {
            settings,
            match_state,
            now_playing,
            player_ranks,
            running,
        }
    }

    pub fn update_settings(&self, next: OverlaySettings) {
        if let Ok(mut g) = self.settings.lock() {
            *g = next;
        }
    }

    pub fn current_mode(&self) -> RankedMode {
        self.settings.lock().map(|g| g.active_mode).unwrap_or_default()
    }

    pub fn set_mode(&self, mode: RankedMode) {
        if let Ok(mut g) = self.settings.lock() {
            g.active_mode = mode;
        }
    }

    pub fn upsert_player_rank(&self, profile: PlayerRankProfile) {
        let key = profile.display_name.to_ascii_lowercase();
        if let Ok(mut g) = self.player_ranks.lock() {
            g.insert(key, profile);
        }
    }

    pub fn snapshot(&self) -> (MatchStateSnapshot, Option<NowPlayingInfo>) {
        let m = self.match_state.lock().map(|g| g.clone()).unwrap_or_default();
        let n = self.now_playing.lock().ok().and_then(|g| g.clone());
        (m, n)
    }

    pub fn ranks_snapshot(&self) -> HashMap<String, PlayerRankProfile> {
        self.player_ranks.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl Drop for OverlayController {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use super::config_and_feed::*;
    #[allow(unused_imports)]
    use super::ranks::*;
    #[allow(unused_imports)]
    use super::render::*;
    #[allow(unused_imports)]
    use super::win32::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn stats_api_ini_patching_and_detection() {
        let orig = "[TAGame.MatchStatsExporter_TA]\r\nPort=49123\r\nWebPort=49124\r\nPacketSendRate=0\r\n";
        assert!(!is_stats_api_enabled_in_text(orig));

        let patched = patch_stats_api_ini_text(orig, 49123);
        assert!(is_stats_api_enabled_in_text(&patched));
        assert!(patched.contains("Port=49123"));
        assert!(patched.contains("PacketSendRate=5"));
        assert!(!patched.contains("bEnabled="));
    }

    #[test]
    fn match_stats_json_parsing_tracker_urls_and_overlay_render() {
        let payload = r#"{
            "Event": "GoalScored",
            "TimeSeconds": 184,
            "bOvertime": false,
            "Arena": "CHN_Stadium_P",
            "PlaylistId": 11,
            "Scorer": { "Name": "Zen", "TeamNum": 0 },
            "Teams": [
                { "TeamNum": 0, "Score": 3 },
                { "TeamNum": 1, "Score": 1 }
            ],
            "Players": [
                { "Name": "Zen", "PrimaryId": "76561198012345678", "Platform": "Steam", "TeamNum": 0, "Score": 642, "Goals": 2, "Assists": 1, "Saves": 2, "Shots": 5, "bBot": false },
                { "Name": "Vatira", "PrimaryId": "epic_abc", "Platform": "Epic", "TeamNum": 1, "Score": 410, "Goals": 1, "Assists": 0, "Saves": 3, "Shots": 4, "bBot": false }
            ]
        }"#;

        let mut st = MatchStateSnapshot::default();
        assert!(parse_match_stats_packet(&mut st, payload));
        assert!(st.connected);
        assert!(st.in_match);
        assert_eq!(st.blue_score, 3);
        assert_eq!(st.orange_score, 1);
        assert_eq!(st.players.len(), 2);
        assert_eq!(st.recent_goals.len(), 1);
        assert_eq!(st.recent_goals[0].scorer, "Zen");

        let steam_url = build_player_tracker_url(&st.players[0], TrackerProvider::RlTrackerNetwork).unwrap();
        assert_eq!(
            steam_url,
            "https://rocketleague.tracker.network/rocket-league/profile/steam/76561198012345678/overview"
        );
        let epic_url = build_player_tracker_url(&st.players[1], TrackerProvider::RlStatsNet).unwrap();
        assert_eq!(epic_url, "https://rlstats.net/profile/Epic/Vatira");
        let gg_url = build_player_tracker_url(&st.players[1], TrackerProvider::RlStatsGg).unwrap();
        assert_eq!(gg_url, "https://rlstats.gg/?q=Vatira");

        // Verify RankedMode cycling, MMR->RankTier mapping, and 13x13 pixel-art badges for all 23 tiers
        assert_eq!(RankedMode::Duel1v1.next(), RankedMode::Doubles2v2);
        assert_eq!(RankedMode::Tournament.next(), RankedMode::Duel1v1);
        assert_eq!(RankTier::from_mmr(1520, RankedMode::Doubles2v2), RankTier::GrandChampion1);
        assert_eq!(RankTier::from_mmr(2050, RankedMode::Doubles2v2), RankTier::SupersonicLegend);
        // Division suffix must NOT override the rank sub-tier!
        assert_eq!(RankTier::from_label("Champion I Division III"), RankTier::Champion1);
        assert_eq!(RankTier::from_label("Grand Champion II Div IV"), RankTier::GrandChampion2);
        assert_eq!(extract_stat_after_label("TOTAL GAMES 1,420 GOALS P/GAME 2.15", "TOTAL GAMES"), Some("1420".into()));
        for tid in 0..=22 {
            let tier = RankTier::from_tier_id(tid);
            let badge = render_rank_badge_rgba(tier, 2);
            assert_eq!(badge.dimensions(), (26, 26));
            assert!(badge.pixels().any(|p| p.0[3] > 200), "Rank badge {:?} must draw visible pixels", tier);
        }
        let (prev_snap, prev_ranks) = build_preview_ranked_snapshot();
        let ranked_card = render_overlay_card_rgba_with_ranks(&prev_snap, None, RankedMode::Doubles2v2, &prev_ranks, 1.0);
        assert!(ranked_card.width() == 480 && ranked_card.height() >= 120);

        let np = NowPlayingInfo {
            title: "Solar Eclipses".into(),
            artist: "Hollywood Principle".into(),
            is_playing: true,
        };
        let card = render_overlay_card_rgba(&st, Some(&np), 1.0);
        assert!(card.width() >= 400 && card.height() >= 100);

        // Verify MatchEnd cleanly resets scores, players, goals, and has_winner so next match starts fresh
        assert!(parse_match_stats_packet(&mut st, r#"{"Event":"MatchEnded","bHasWinner":true}"#));
        assert!(!st.in_match);
        assert!(!st.has_winner);
        assert!(st.players.is_empty());
        assert_eq!(st.blue_score, 0);
        assert_eq!(st.orange_score, 0);
    }

    #[test]
    fn tcp_client_streams_concatenated_and_double_encoded_envelopes() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind ephemeral mock RL server");
        let port = listener.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let st = Arc::new(Mutex::new(MatchStateSnapshot::default()));
        spawn_stats_api_tcp_client(Arc::clone(&running), Arc::clone(&st), port);

        let (mut server_conn, _) = listener.accept().expect("TCP client must connect to RL server");
        let inner = r#"{"Arena":"Park_Night_P","TimeSeconds":240,"Teams":[{"TeamNum":0,"Score":2},{"TeamNum":1,"Score":1}],"Players":[{"Name":"Alpha","PrimaryId":"76561198000000001","Platform":"Steam","TeamNum":0,"Score":320,"Goals":2,"Assists":0,"Saves":1,"Shots":3,"bBot":false}]}"#;
        let env1 = serde_json::json!({ "Event": "UpdateState", "Data": inner }).to_string();
        let env2 = r#"{"Event":"GoalScored","Scorer":{"Name":"Alpha","TeamNum":0}}"#;
        // Send concatenated without newline to verify streaming brace framer
        let wire = format!("{}{}", env1, env2);
        server_conn.write_all(wire.as_bytes()).unwrap();
        server_conn.flush().unwrap();

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let snap = st.lock().unwrap().clone();
            if snap.connected && snap.in_match && snap.blue_score == 2 && snap.recent_goals.len() == 1 {
                assert_eq!(snap.arena, "Park_Night_P");
                assert_eq!(snap.players.len(), 1);
                assert_eq!(snap.players[0].name, "Alpha");
                break;
            }
            assert!(Instant::now() < deadline, "Timed out waiting for TCP client to parse mock RL packets: {:?}", snap);
            thread::sleep(Duration::from_millis(25));
        }
        running.store(false, Ordering::Relaxed);
    }
}
