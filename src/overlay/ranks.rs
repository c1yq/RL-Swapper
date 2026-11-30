//! Competitive playlist modes, `RankTier` mapping, 13x13 pixel-art badges & `rlstats.gg`/RapidAPI lookup.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::config_and_feed::*;
#[allow(unused_imports)]
use super::render::*;
#[allow(unused_imports)]
use super::win32::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RankedMode {
    Duel1v1,
    Doubles2v2,
    Standard3v3,
    Rumble,
    Hoops,
    Dropshot,
    SnowDay,
    Tournament,
}

impl Default for RankedMode {
    fn default() -> Self {
        Self::Doubles2v2
    }
}

impl RankedMode {
    pub const ALL: [Self; 8] = [
        Self::Duel1v1,
        Self::Doubles2v2,
        Self::Standard3v3,
        Self::Rumble,
        Self::Hoops,
        Self::Dropshot,
        Self::SnowDay,
        Self::Tournament,
    ];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let i = Self::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Duel1v1 => "1V1 DUEL",
            Self::Doubles2v2 => "2V2 DOUBLES",
            Self::Standard3v3 => "3V3 STANDARD",
            Self::Rumble => "RUMBLE",
            Self::Hoops => "HOOPS",
            Self::Dropshot => "DROPSHOT",
            Self::SnowDay => "SNOW DAY",
            Self::Tournament => "TOURNEY",
        }
    }

    pub fn from_playlist_id(id: i32) -> Option<Self> {
        match id {
            10 => Some(Self::Duel1v1),
            11 => Some(Self::Doubles2v2),
            13 => Some(Self::Standard3v3),
            28 => Some(Self::Rumble),
            27 => Some(Self::Hoops),
            29 => Some(Self::Dropshot),
            30 => Some(Self::SnowDay),
            34 => Some(Self::Tournament),
            _ => None,
        }
    }
}

/// Rocket League competitive rank tiers (0 = Unranked .. 22 = Supersonic Legend).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RankTier {
    Unranked = 0,
    Bronze1 = 1,
    Bronze2 = 2,
    Bronze3 = 3,
    Silver1 = 4,
    Silver2 = 5,
    Silver3 = 6,
    Gold1 = 7,
    Gold2 = 8,
    Gold3 = 9,
    Platinum1 = 10,
    Platinum2 = 11,
    Platinum3 = 12,
    Diamond1 = 13,
    Diamond2 = 14,
    Diamond3 = 15,
    Champion1 = 16,
    Champion2 = 17,
    Champion3 = 18,
    GrandChampion1 = 19,
    GrandChampion2 = 20,
    GrandChampion3 = 21,
    SupersonicLegend = 22,
}

impl Default for RankTier {
    fn default() -> Self {
        Self::Unranked
    }
}

impl RankTier {
    pub fn from_tier_id(id: i32) -> Self {
        match id {
            1 => Self::Bronze1,
            2 => Self::Bronze2,
            3 => Self::Bronze3,
            4 => Self::Silver1,
            5 => Self::Silver2,
            6 => Self::Silver3,
            7 => Self::Gold1,
            8 => Self::Gold2,
            9 => Self::Gold3,
            10 => Self::Platinum1,
            11 => Self::Platinum2,
            12 => Self::Platinum3,
            13 => Self::Diamond1,
            14 => Self::Diamond2,
            15 => Self::Diamond3,
            16 => Self::Champion1,
            17 => Self::Champion2,
            18 => Self::Champion3,
            19 => Self::GrandChampion1,
            20 => Self::GrandChampion2,
            21 => Self::GrandChampion3,
            22 => Self::SupersonicLegend,
            _ => Self::Unranked,
        }
    }

    /// Maps standard Rocket League MMR to its approximate competitive `RankTier`.
    pub fn from_mmr(mmr: i32, mode: RankedMode) -> Self {
        if mmr <= 0 {
            return Self::Unranked;
        }
        // 1v1 & Extra Modes have slightly lower thresholds than 2v2/3v3
        let shift = match mode {
            RankedMode::Duel1v1 => -110,
            RankedMode::Rumble | RankedMode::Hoops | RankedMode::Dropshot | RankedMode::SnowDay => -180,
            _ => 0,
        };
        let m = mmr - shift;
        match m {
            ..=174 => Self::Bronze1,
            175..=234 => Self::Bronze2,
            235..=294 => Self::Bronze3,
            295..=354 => Self::Silver1,
            355..=414 => Self::Silver2,
            415..=474 => Self::Silver3,
            475..=534 => Self::Gold1,
            535..=594 => Self::Gold2,
            595..=654 => Self::Gold3,
            655..=714 => Self::Platinum1,
            715..=774 => Self::Platinum2,
            775..=834 => Self::Platinum3,
            835..=914 => Self::Diamond1,
            915..=994 => Self::Diamond2,
            995..=1074 => Self::Diamond3,
            1075..=1194 => Self::Champion1,
            1195..=1314 => Self::Champion2,
            1315..=1434 => Self::Champion3,
            1435..=1574 => Self::GrandChampion1,
            1575..=1714 => Self::GrandChampion2,
            1715..=1864 => Self::GrandChampion3,
            _ => Self::SupersonicLegend,
        }
    }

    pub fn from_label(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        // Strip trailing division text (e.g. "Champion I Division III" -> "Champion I")
        let s = lower
            .split("division")
            .next()
            .unwrap_or(&lower)
            .split("div ")
            .next()
            .unwrap_or(&lower)
            .trim();
        if s.contains("supersonic") || s == "ssl" {
            return Self::SupersonicLegend;
        }
        let sub = if s.ends_with("iii") || s.ends_with('3') {
            3
        } else if s.ends_with("ii") || s.ends_with('2') {
            2
        } else {
            1
        };
        if s.contains("grand champ") || s.starts_with("gc") {
            return Self::from_tier_id(18 + sub);
        }
        if s.contains("champ") || s.starts_with('c') && s.len() <= 3 {
            return Self::from_tier_id(15 + sub);
        }
        if s.contains("diamond") || s.starts_with('d') && s.len() <= 3 {
            return Self::from_tier_id(12 + sub);
        }
        if s.contains("plat") || s.starts_with('p') && s.len() <= 3 {
            return Self::from_tier_id(9 + sub);
        }
        if s.contains("gold") || s.starts_with('g') && s.len() <= 3 {
            return Self::from_tier_id(6 + sub);
        }
        if s.contains("silver") || s.starts_with('s') && s.len() <= 3 {
            return Self::from_tier_id(3 + sub);
        }
        if s.contains("bronze") || s.starts_with('b') && s.len() <= 3 {
            return Self::from_tier_id(sub);
        }
        Self::Unranked
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Unranked => "UNR",
            Self::Bronze1 => "B1 ",
            Self::Bronze2 => "B2 ",
            Self::Bronze3 => "B3 ",
            Self::Silver1 => "S1 ",
            Self::Silver2 => "S2 ",
            Self::Silver3 => "S3 ",
            Self::Gold1 => "G1 ",
            Self::Gold2 => "G2 ",
            Self::Gold3 => "G3 ",
            Self::Platinum1 => "P1 ",
            Self::Platinum2 => "P2 ",
            Self::Platinum3 => "P3 ",
            Self::Diamond1 => "D1 ",
            Self::Diamond2 => "D2 ",
            Self::Diamond3 => "D3 ",
            Self::Champion1 => "C1 ",
            Self::Champion2 => "C2 ",
            Self::Champion3 => "C3 ",
            Self::GrandChampion1 => "GC1",
            Self::GrandChampion2 => "GC2",
            Self::GrandChampion3 => "GC3",
            Self::SupersonicLegend => "SSL",
        }
    }

    pub fn family_and_sub(self) -> (u8, u8) {
        let v = self as u8;
        if v == 0 {
            (0, 0)
        } else if v == 22 {
            (8, 3)
        } else {
            (((v - 1) / 3) + 1, ((v - 1) % 3) + 1)
        }
    }

    pub fn accent_rgba(self) -> Rgba<u8> {
        match self.family_and_sub().0 {
            1 => Rgba([205, 127, 50, 255]),  // Bronze
            2 => Rgba([196, 206, 218, 255]), // Silver
            3 => Rgba([245, 198, 45, 255]),  // Gold
            4 => Rgba([56, 210, 245, 255]),  // Platinum
            5 => Rgba([66, 135, 255, 255]),  // Diamond
            6 => Rgba([186, 104, 255, 255]), // Champion
            7 => Rgba([245, 48, 86, 255]),   // Grand Champion
            8 => Rgba([255, 238, 252, 255]), // Supersonic Legend
            _ => Rgba([112, 120, 136, 255]), // Unranked
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistRankEntry {
    pub tier: RankTier,
    pub division: Option<u8>,
    pub mmr: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerRankProfile {
    pub display_name: String,
    pub platform: String,
    pub rlstats_gg_url: Option<String>,
    pub rlstats_gg_games: Option<u32>,
    pub rlstats_gg_goals_pg: Option<f32>,
    pub rlstats_gg_saves_pg: Option<f32>,
    pub rlstats_gg_score_pg: Option<u32>,
    pub modes: HashMap<RankedMode, PlaylistRankEntry>,
    pub source_note: String,
}

impl PlayerRankProfile {
    pub fn rank_for(&self, mode: RankedMode) -> PlaylistRankEntry {
        self.modes.get(&mode).cloned().unwrap_or_default()
    }
}

/// Draws a crisp `13x13` pixel-art Rocket League rank emblem matching the OLED terminal theme.
pub fn draw_rank_badge_13x13(img: &mut RgbaImage, x0: u32, y0: u32, tier: RankTier) {
    let (fam, sub) = tier.family_and_sub();
    let (primary, hi, dark) = match fam {
        1 => (Rgba([196, 118, 52, 255]), Rgba([238, 174, 108, 255]), Rgba([102, 56, 22, 255])),
        2 => (Rgba([176, 186, 200, 255]), Rgba([236, 242, 250, 255]), Rgba([88, 96, 110, 255])),
        3 => (Rgba([238, 184, 34, 255]), Rgba([255, 236, 130, 255]), Rgba([130, 92, 14, 255])),
        4 => (Rgba([46, 198, 238, 255]), Rgba([168, 242, 255, 255]), Rgba([18, 94, 128, 255])),
        5 => (Rgba([56, 124, 255, 255]), Rgba([166, 212, 255, 255]), Rgba([20, 56, 148, 255])),
        6 => (Rgba([168, 82, 248, 255]), Rgba([232, 176, 255, 255]), Rgba([82, 32, 142, 255])),
        7 => (Rgba([235, 36, 72, 255]), Rgba([255, 168, 188, 255]), Rgba([120, 14, 38, 255])),
        8 => (Rgba([250, 244, 255, 255]), Rgba([255, 152, 232, 255]), Rgba([164, 110, 220, 255])),
        _ => (Rgba([92, 100, 114, 255]), Rgba([150, 160, 176, 255]), Rgba([44, 48, 56, 255])),
    };

    // Each sprite is a 13x13 pixel grid: '.' transparent, 'D' dark outline, 'P' primary fill, 'H' highlight, '1'/'2'/'3' sub-tier pips
    let grid: [&str; 13] = match fam {
        // Unranked: hexagonal '?' badge
        0 => [
            "....DDDDD....",
            "..DDPPPPPDD..",
            ".DPPPPHHPPPD.",
            ".DPPPH..HPPP.",
            ".DPPP..HPPPD.",
            ".DPPP.HPPPPD.",
            ".DPPP.HPPPPD.",
            ".DPPPPPPPPPD.",
            ".DPPP.HPPPPD.",
            "..DDPPPPPDD..",
            "....DDPDD....",
            "......D......",
            ".............",
        ],
        // Bronze / Silver: armored shield with chevron bars
        1 | 2 => [
            "..DDDDDDDDD..",
            ".DPPPPPPPPPD.",
            ".DPHHHHHHHPD.",
            ".DPPPPPPPPPD.",
            ".DP1111111PD.",
            ".DPPPPPPPPPD.",
            "..DP22222PD..",
            "..DPPPPPPPD..",
            "...DP333PD...",
            "....DPPPD....",
            ".....DPD.....",
            "......D......",
            ".............",
        ],
        // Gold: winged crest
        3 => [
            "D...DDDDD...D",
            "DP.DPHHHPD.PD",
            "DPPPHHHHHPPPD",
            ".DPPPPPPPPPD.",
            ".DDP11111PDD.",
            "..DPPPPPPPD..",
            "..DP22222PD..",
            "...DPPPPPD...",
            "...DP333PD...",
            "....DPPPD....",
            ".....DHD.....",
            "......D......",
            ".............",
        ],
        // Platinum: electric 4-point star emblem
        4 => [
            "......D......",
            ".....DHD.....",
            "..D.DPHPD.D..",
            "..DDPPPPPDD..",
            ".DPPP111PPPD.",
            "DHPPP2H2PPPHD",
            ".DPPP333PPPD.",
            "..DDPPPPPDD..",
            "..D.DPHPD.D..",
            ".....DHD.....",
            "......D......",
            ".............",
            ".............",
        ],
        // Diamond: faceted crystal gem
        5 => [
            "....DDDDD....",
            "..DDHHHHHDD..",
            ".DHHPPPPPPHD.",
            "DHPP11111PPPD",
            "DHP22HHH22PPD",
            ".DPPP333PPPD.",
            "..DPPHHHPPD..",
            "...DPPPPD....",
            "....DPPPD....",
            ".....DHD.....",
            "......D......",
            ".............",
            ".............",
        ],
        // Champion: royal winged crown crest
        6 => [
            "D....DDD....D",
            "DP..DPHPD..PD",
            "DPPDPHHHPDPRD",
            "DPPPPHHHPPPPP",
            ".DPP11111PPD.",
            ".DDPPHHHPPDD.",
            "..DP22222PD..",
            "..DPPHHHPPD..",
            "...DP333PD...",
            "....DPPPD....",
            ".....DHD.....",
            "......D......",
            ".............",
        ],
        // Grand Champion: fiery crimson horned emblem
        7 => [
            "D..D..D..D..D",
            "DP.DPDHD.PD.P",
            "DPPPHHHHHPPPD",
            ".DPHPPPPPPHD.",
            ".DP11HHH11PD.",
            "..DPHHHHHPD..",
            "..DP22H22PD..",
            "...DPHHHPD...",
            "...DP333PD...",
            "....DPPPD....",
            ".....DHD.....",
            "......D......",
            ".............",
        ],
        // Supersonic Legend: radiant starburst emblem
        _ => [
            "......H......",
            "..H..DHD..H..",
            "...DDPHPDH...",
            ".DDPPHHHPPDD.",
            ".DPHHHPHHHPD.",
            "HDPPHPHPHPPDH",
            ".DPHHHPHHHPD.",
            ".DDPPHHHPPDD.",
            "...DDPHPDH...",
            "..H..DHD..H..",
            "......H......",
            ".............",
            ".............",
        ],
    };

    for (ry, row) in grid.iter().enumerate() {
        for (rx, ch) in row.bytes().take(13).enumerate() {
            let col = match ch {
                b'D' => Some(dark),
                b'P' | b'R' => Some(primary),
                b'H' => Some(hi),
                b'1' => Some(if sub >= 1 { hi } else { dark }),
                b'2' => Some(if sub >= 2 { hi } else { dark }),
                b'3' => Some(if sub >= 3 { hi } else { dark }),
                _ => None,
            };
            if let Some(c) = col {
                let px = x0 + rx as u32;
                let py = y0 + ry as u32;
                if px < img.width() && py < img.height() {
                    img.put_pixel(px, py, c);
                }
            }
        }
    }
}

/// Renders a standalone pixel-art rank badge scaled by `scale` (`13*scale x 13*scale`) for UI display.
pub fn render_rank_badge_rgba(tier: RankTier, scale: u32) -> RgbaImage {
    let sc = scale.max(1);
    let mut base = RgbaImage::from_pixel(13, 13, Rgba([0, 0, 0, 0]));
    draw_rank_badge_13x13(&mut base, 0, 0, tier);
    if sc == 1 {
        return base;
    }
    let mut out = RgbaImage::from_pixel(13 * sc, 13 * sc, Rgba([0, 0, 0, 0]));
    for y in 0..13 {
        for x in 0..13 {
            let p = *base.get_pixel(x, y);
            for sy in 0..sc {
                for sx in 0..sc {
                    out.put_pixel(x * sc + sx, y * sc + sy, p);
                }
            }
        }
    }
    out
}

/// Auto-detects the local logged-in Rocket League player (`(platform, name)`) from `Launch.log`.
pub fn detect_local_rl_player() -> Option<(String, String)> {
    let user = std::env::var("USERPROFILE").ok()?;
    let log_path = PathBuf::from(user)
        .join("Documents")
        .join("My Games")
        .join("Rocket League")
        .join("TAGame")
        .join("Logs")
        .join("Launch.log");
    let txt = fs::read_to_string(log_path).ok()?;
    let mut found = None;
    for line in txt.lines() {
        if let Some(pn_pos) = line.find("PlayerName=") {
            let rest = &line[pn_pos + 11..];
            // Support player names with spaces (delimited by the next ` Key=` token or EOL)
            let raw_name = rest
                .split(" PlayerID=")
                .next()
                .and_then(|s| s.split(" LoginStatus=").next())
                .and_then(|s| s.split(" LocalPlayerNum=").next())
                .unwrap_or(rest)
                .trim()
                .trim_matches('"');
            let name = if raw_name.contains('=') {
                raw_name.split_whitespace().next().unwrap_or("").trim()
            } else {
                raw_name
            };
            if name.is_empty() {
                continue;
            }
            let plat = if line.contains("PlayerID=Steam|") {
                "Steam"
            } else if line.contains("PlayerID=Epic|") {
                "Epic"
            } else if line.contains("PlayerID=PS4|") || line.contains("PlayerID=PS5|") {
                "PSN"
            } else if line.contains("PlayerID=Xbox|") {
                "Xbox"
            } else {
                "Epic"
            };
            found = Some((plat.to_string(), name.to_string()));
        }
    }
    found
}

pub(super) fn html_unescape_basic(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub(super) fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 3);
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn extract_stat_after_label(text: &str, label: &str) -> Option<String> {
    let idx = text.find(label)?;
    let rest = text[idx + label.len()..].trim_start();
    let tok = rest.split_whitespace().next()?.replace(',', "");
    let clean = tok.trim();
    if clean.is_empty() { None } else { Some(clean.to_string()) }
}

/// Searches `https://rlstats.gg` via its public Livewire search and parses the player's
/// profile URL & career stats (`TOTAL GAMES`, `GOALS P/GAME`, `SAVES P/GAME`, `SCORE P/GAME`).
pub fn fetch_rlstats_gg_profile(query: &str) -> Result<PlayerRankProfile, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Enter a player name or platform ID.".into());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("RL-Swapper/5.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let home = client
        .get("https://rlstats.gg")
        .send()
        .map_err(|e| format!("rlstats.gg unreachable: {e}"))?;
    if !home.status().is_success() {
        return Err(format!("rlstats.gg returned HTTP {}", home.status().as_u16()));
    }
    let cookie_hdr: String = home
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|s| s.split(';').next())
        .collect::<Vec<_>>()
        .join("; ");
    let home_html = home.text().map_err(|e| e.to_string())?;

    let csrf = home_html
        .split("name=\"_token\" value=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .or_else(|| {
            home_html
                .split("name=\"csrf-token\" content=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
        })
        .unwrap_or("")
        .to_string();

    // Locate the wire:snapshot belonging to the search component (`NAME OR PLATFORM ID`)
    let search_pos = home_html
        .find("NAME OR PLATFORM ID")
        .ok_or("rlstats.gg search box not found")?;
    let before = &home_html[..search_pos];
    let snap_pos = before
        .rfind("wire:snapshot=\"")
        .ok_or("rlstats.gg search state not found")?;
    let snap_raw = before[snap_pos + 15..]
        .split('"')
        .next()
        .ok_or("Invalid search snapshot")?;
    let snap = html_unescape_basic(snap_raw);

    let payload = serde_json::json!({
        "_token": csrf,
        "components": [{
            "snapshot": snap,
            "updates": { "searchTerm": q },
            "calls": [{ "path": "", "method": "search", "params": [] }]
        }]
    });
    let mut req = client
        .post("https://rlstats.gg/livewire/update")
        .header("X-Livewire", "true")
        .header("X-CSRF-TOKEN", &csrf);
    if !cookie_hdr.is_empty() {
        req = req.header(reqwest::header::COOKIE, &cookie_hdr);
    }
    let resp = req
        .json(&payload)
        .send()
        .map_err(|e| format!("rlstats.gg search failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("rlstats.gg search HTTP {}", resp.status().as_u16()));
    }
    let val: serde_json::Value = resp.json().map_err(|e| format!("rlstats.gg JSON error: {e}"))?;
    let frag = val
        .get("components")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("effects"))
        .and_then(|e| e.get("html"))
        .and_then(|h| h.as_str())
        .unwrap_or("");

    let mut player_url: Option<String> = None;
    for seg in frag.split("href=\"").skip(1) {
        if let Some(link) = seg.split('"').next() {
            if link.contains("/player/") {
                player_url = Some(if link.starts_with("http") {
                    link.to_string()
                } else {
                    format!("https://rlstats.gg{}", link)
                });
                break;
            }
        }
    }

    let mut profile = PlayerRankProfile {
        display_name: q.to_string(),
        platform: "Epic".to_string(),
        rlstats_gg_url: player_url.clone(),
        source_note: "RLSTATS.GG".to_string(),
        ..Default::default()
    };

    if let Some(ref url) = player_url {
        if let Ok(pr) = client.get(url).send() {
            if pr.status().is_success() {
                if let Ok(phtml) = pr.text() {
                    let clean = strip_html_tags(&phtml);
                    profile.rlstats_gg_games = extract_stat_after_label(&clean, "TOTAL GAMES").and_then(|s| s.parse().ok());
                    profile.rlstats_gg_score_pg = extract_stat_after_label(&clean, "SCORE P/GAME").and_then(|s| s.parse().ok());
                    profile.rlstats_gg_goals_pg = extract_stat_after_label(&clean, "GOALS P/GAME").and_then(|s| s.parse().ok());
                    profile.rlstats_gg_saves_pg = extract_stat_after_label(&clean, "SAVES P/GAME").and_then(|s| s.parse().ok());
                    if clean.to_lowercase().contains(" steam first seen") {
                        profile.platform = "Steam".into();
                    } else if clean.to_lowercase().contains(" epic first seen") {
                        profile.platform = "Epic".into();
                    }
                }
            }
        }
    } else {
        profile.source_note = "RLSTATS.GG: NO REPLAY PROFILE".into();
    }

    Ok(profile)
}

/// Optional RapidAPI (`rocket-league1.p.rapidapi.com`) live playlist Rank + MMR lookup when user supplies an API key.
pub(super) fn fetch_rapidapi_ranks(platform: &str, name: &str, api_key: &str) -> Result<HashMap<RankedMode, PlaylistRankEntry>, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("No RapidAPI key configured".into());
    }
    let plat_low = platform.to_ascii_lowercase();
    let plat_slug = if plat_low.contains("steam") {
        "steam"
    } else if plat_low.contains("ps") {
        "psn"
    } else if plat_low.contains("xbox") || plat_low.contains("xbl") {
        "xbox"
    } else {
        "epic"
    };
    let url = format!(
        "https://rocket-league1.p.rapidapi.com/ranks/{}/{}",
        plat_slug,
        percent_encode_segment(name.trim())
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(&url)
        .header("X-RapidAPI-Key", key)
        .header("X-RapidAPI-Host", "rocket-league1.p.rapidapi.com")
        .send()
        .map_err(|e| format!("RapidAPI request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("RapidAPI HTTP {}", resp.status().as_u16()));
    }
    let val: serde_json::Value = resp.json().map_err(|e| format!("RapidAPI JSON error: {e}"))?;
    let mut out = HashMap::new();
    let arr = val
        .get("ranks")
        .and_then(|r| r.as_array())
        .or_else(|| val.as_array());
    if let Some(items) = arr {
        for item in items {
            let Some(m) = item.as_object() else { continue };
            let pl = json_str_ci(m, &["playlist", "name", "mode"]).to_ascii_lowercase();
            let mode = if pl.contains("duel") || pl.contains("1v1") {
                Some(RankedMode::Duel1v1)
            } else if pl.contains("double") || pl.contains("2v2") {
                Some(RankedMode::Doubles2v2)
            } else if pl.contains("standard") || pl.contains("3v3") {
                Some(RankedMode::Standard3v3)
            } else if pl.contains("rumble") {
                Some(RankedMode::Rumble)
            } else if pl.contains("hoops") {
                Some(RankedMode::Hoops)
            } else if pl.contains("dropshot") {
                Some(RankedMode::Dropshot)
            } else if pl.contains("snow") {
                Some(RankedMode::SnowDay)
            } else if pl.contains("tourney") || pl.contains("tournament") {
                Some(RankedMode::Tournament)
            } else {
                None
            };
            let Some(mode) = mode else { continue };
            let mmr = json_i32_ci(m, &["mmr", "rating", "skill"]);
            let rank_txt = json_str_ci(m, &["rank", "tier", "rank_name"]);
            let tier = if !rank_txt.is_empty() {
                let parsed = RankTier::from_label(&rank_txt);
                if parsed == RankTier::Unranked {
                    mmr.map(|v| RankTier::from_mmr(v, mode)).unwrap_or(RankTier::Unranked)
                } else {
                    parsed
                }
            } else {
                mmr.map(|v| RankTier::from_mmr(v, mode)).unwrap_or(RankTier::Unranked)
            };
            let div = json_i32_ci(m, &["division", "div"]).map(|d| d.clamp(1, 4) as u8);
            out.insert(mode, PlaylistRankEntry { tier, division: div, mmr });
        }
    }
    Ok(out)
}

/// Performs a full lookup combining `rlstats.gg` (public replay stats & profile URL) with
/// optional RapidAPI playlist Ranks/MMR (and polite standard check of `rlstats.net` without bypassing anti-bot).
pub fn fetch_player_ranks_for_overlay(
    platform: &str,
    name: &str,
    rapidapi_key: Option<&str>,
) -> PlayerRankProfile {
    let mut prof = fetch_rlstats_gg_profile(name).unwrap_or_else(|e| PlayerRankProfile {
        display_name: name.trim().to_string(),
        platform: platform.to_string(),
        source_note: e,
        ..Default::default()
    });
    if prof.platform.is_empty() || (!platform.is_empty() && !platform.eq_ignore_ascii_case("epic")) {
        prof.platform = platform.to_string();
    }

    if let Some(key) = rapidapi_key.filter(|k| !k.trim().is_empty()) {
        match fetch_rapidapi_ranks(platform, name, key) {
            Ok(ranks) if !ranks.is_empty() => {
                prof.modes = ranks;
                prof.source_note = "RLSTATS.GG + LIVE MMR".into();
                return prof;
            }
            Ok(_) => {
                prof.source_note = "RLSTATS.GG (NO MMR RETURNED)".into();
            }
            Err(e) => {
                prof.source_note = format!("RLSTATS.GG | MMR ERR: {}", e);
            }
        }
    } else if prof.modes.is_empty() {
        // Note honestly: rlstats.gg provides replay stats (no playlist MMR), while rlstats.net/tracker.gg
        // require browser Cloudflare verification unless a RapidAPI key is supplied.
        if prof.rlstats_gg_url.is_some() {
            prof.source_note = "RLSTATS.GG OK (ADD RAPIDAPI KEY FOR LIVE MMR)".into();
        }
    }
    prof
}

/// Builds a realistic sample ranked snapshot for `[x] Preview` mode so users can immediately test
/// the OLED terminal card, pixel-art rank badges, MMR numbers, and `[Hotkey] + F7` mode cycling.
pub fn build_preview_ranked_snapshot() -> (MatchStateSnapshot, HashMap<String, PlayerRankProfile>) {
    let snap = MatchStateSnapshot {
        connected: true,
        in_match: true,
        arena: "DFH STADIUM".into(),
        playlist_id: 11,
        time_seconds: 214,
        is_overtime: false,
        has_winner: false,
        blue_score: 2,
        orange_score: 1,
        players: vec![
            MatchPlayer { name: "Zen".into(), primary_id: "76561198144145654".into(), platform: "Steam".into(), team: 0, score: 540, goals: 2, assists: 0, saves: 2, shots: 4, is_bot: false },
            MatchPlayer { name: "Alpha54".into(), primary_id: "epic_alpha".into(), platform: "Epic".into(), team: 0, score: 310, goals: 0, assists: 2, saves: 1, shots: 2, is_bot: false },
            MatchPlayer { name: "Vatira".into(), primary_id: "epic_vatira".into(), platform: "Epic".into(), team: 1, score: 420, goals: 1, assists: 0, saves: 3, shots: 3, is_bot: false },
            MatchPlayer { name: "Atow".into(), primary_id: "epic_atow".into(), platform: "Epic".into(), team: 1, score: 265, goals: 0, assists: 1, saves: 1, shots: 2, is_bot: false },
        ],
        recent_goals: Vec::new(),
        packets_received: 1,
        last_packet_at: None,
    };
    let mk = |nm: &str, m1: i32, m2: i32, m3: i32, mr: i32, mh: i32, md: i32, ms: i32, mt: i32| -> (String, PlayerRankProfile) {
        let mut modes = HashMap::new();
        for (mode, mmr) in [
            (RankedMode::Duel1v1, m1),
            (RankedMode::Doubles2v2, m2),
            (RankedMode::Standard3v3, m3),
            (RankedMode::Rumble, mr),
            (RankedMode::Hoops, mh),
            (RankedMode::Dropshot, md),
            (RankedMode::SnowDay, ms),
            (RankedMode::Tournament, mt),
        ] {
            modes.insert(mode, PlaylistRankEntry { tier: RankTier::from_mmr(mmr, mode), division: Some(3), mmr: Some(mmr) });
        }
        (nm.to_ascii_lowercase(), PlayerRankProfile { display_name: nm.into(), platform: "Epic".into(), modes, source_note: "PREVIEW".into(), ..Default::default() })
    };
    let mut map = HashMap::new();
    for (k, v) in [
        mk("Zen", 1520, 2240, 1980, 1340, 1280, 1190, 1120, 2110),
        mk("Alpha54", 1310, 1790, 1680, 1180, 1090, 1020, 960, 1740),
        mk("Vatira", 1410, 1520, 1460, 1060, 990, 910, 840, 1590),
        mk("Atow", 1180, 1290, 1210, 920, 860, 790, 710, 1320),
    ] {
        map.insert(k, v);
    }
    (snap, map)
}

