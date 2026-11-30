//! Crisp 5x7 terminal bitmap font and OLED overlay card RGBA renderer.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::config_and_feed::*;
#[allow(unused_imports)]
use super::ranks::*;
#[allow(unused_imports)]
use super::win32::*;

// ── 4. Overlay Card Pixel Renderer & Native Win32 Click-Through Window ───────

/// Renders the sharp terminal OLED pitch-black Live Match Overlay card with pixel-art rank badges,
/// per-mode MMR, and `[Hotkey] + F7` mode indicator into an RGBA image.
pub fn render_overlay_card_rgba_with_ranks(
    snap: &MatchStateSnapshot,
    now_playing: Option<&NowPlayingInfo>,
    active_mode: RankedMode,
    ranks: &HashMap<String, PlayerRankProfile>,
    scale: f32,
) -> RgbaImage {
    let sc = scale.clamp(0.75, 1.35);
    let w = 480u32;
    let has_np = now_playing.filter(|n| !n.title.is_empty()).is_some();
    let np_h = if has_np { 22u32 } else { 0u32 };

    // If no live match players are connected, show any looked-up `rlstats.gg` profiles cleanly!
    let standalone_profiles: Vec<&PlayerRankProfile> = if snap.players.is_empty() && !ranks.is_empty() {
        let mut v: Vec<_> = ranks.values().collect();
        v.sort_by(|a, b| a.display_name.cmp(&b.display_name));
        v.into_iter().take(6).collect()
    } else {
        Vec::new()
    };

    let row_cnt = if !snap.players.is_empty() {
        snap.players.len().min(8) as u32
    } else {
        standalone_profiles.len() as u32
    };
    let body_h = if row_cnt == 0 {
        38u32
    } else {
        22u32 + row_cnt * 20u32 + 6u32
    };
    let h = (30 + body_h + np_h).max(68);

    let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 236]));

    // Crisp 0px OLED pitch-black terminal frame + 1px rules
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                img.put_pixel(x, y, Rgba([44, 50, 60, 248]));
            } else if y == 28 {
                img.put_pixel(x, y, Rgba([32, 36, 44, 240]));
            } else if row_cnt > 0 && y == 46 {
                img.put_pixel(x, y, Rgba([22, 26, 32, 235]));
            } else if has_np && y == h.saturating_sub(22) {
                img.put_pixel(x, y, Rgba([32, 36, 44, 240]));
            }
        }
    }

    // Header row: `> 2V2 DOUBLES` (left) | `BLU X : Y ORG` (center) | `CLOCK` (right)
    let hdr_left = format!("> {}", active_mode.label());
    draw_text_5x7(&mut img, &hdr_left, 10, 11, 1, Rgba([0, 230, 118, 255]));

    let blu_txt = format!("BLU {}", snap.blue_score);
    let org_txt = format!("{} ORG", snap.orange_score);
    draw_text_5x7(&mut img, &blu_txt, 176, 8, 2, Rgba([56, 189, 248, 255]));
    draw_text_5x7(&mut img, ":", 244, 8, 2, Rgba([110, 118, 132, 255]));
    draw_text_5x7(&mut img, &org_txt, 258, 8, 2, Rgba([251, 146, 60, 255]));

    let clock = format_match_clock(snap.time_seconds, snap.is_overtime);
    let clock_col = if snap.is_overtime {
        Rgba([255, 196, 0, 255])
    } else {
        Rgba([0, 230, 118, 255])
    };
    let clock_x = w.saturating_sub((clock.len() as u32) * 12 + 10);
    draw_text_5x7(&mut img, &clock, clock_x, 8, 2, clock_col);

    if !snap.players.is_empty() {
        draw_text_5x7(
            &mut img,
            "PLAYER           RANK   MMR   PTS  G  A SV",
            32,
            35,
            1,
            Rgba([92, 100, 114, 255]),
        );
        draw_text_5x7(&mut img, "[+F7 MODE]", w.saturating_sub(68), 35, 1, Rgba([72, 82, 98, 255]));

        for (idx, p) in snap.players.iter().take(8).enumerate() {
            let ry = 51 + (idx as u32) * 20;
            let team_col = if p.team == 0 {
                Rgba([56, 189, 248, 255])
            } else {
                Rgba([251, 146, 60, 255])
            };
            // Crisp 2px vertical terminal team accent
            for by in ry..(ry + 13) {
                for bx in 8..10 {
                    if bx < w && by < h {
                        img.put_pixel(bx, by, team_col);
                    }
                }
            }

            let rank_entry = ranks
                .get(&p.name.to_ascii_lowercase())
                .map(|prof| prof.rank_for(active_mode))
                .unwrap_or_default();
            // Crisp 13x13 pixel-art rank badge matching the OLED terminal theme
            draw_rank_badge_13x13(&mut img, 14, ry, rank_entry.tier);

            let clean_nm: String = p
                .name
                .chars()
                .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' })
                .take(14)
                .collect();
            let mmr_str = rank_entry
                .mmr
                .map(|m| format!("{:>4}", m))
                .unwrap_or_else(|| " ---".into());
            draw_text_5x7(&mut img, &format!("{:<15}", clean_nm.to_uppercase()), 32, ry + 3, 1, Rgba([234, 238, 244, 255]));
            draw_text_5x7(&mut img, rank_entry.tier.short_code(), 134, ry + 3, 1, rank_entry.tier.accent_rgba());
            draw_text_5x7(
                &mut img,
                &format!("{}  {:>4} {:>2} {:>2} {:>2}", mmr_str, p.score, p.goals, p.assists, p.saves),
                170,
                ry + 3,
                1,
                Rgba([210, 216, 226, 255]),
            );
        }
    } else if !standalone_profiles.is_empty() {
        draw_text_5x7(
            &mut img,
            "RLSTATS.GG       RANK   MMR   GMS  G/G  S/G",
            32,
            35,
            1,
            Rgba([92, 100, 114, 255]),
        );
        draw_text_5x7(&mut img, "[+F7 MODE]", w.saturating_sub(68), 35, 1, Rgba([72, 82, 98, 255]));

        for (idx, prof) in standalone_profiles.iter().enumerate() {
            let ry = 51 + (idx as u32) * 20;
            for by in ry..(ry + 13) {
                for bx in 8..10 {
                    if bx < w && by < h {
                        img.put_pixel(bx, by, Rgba([0, 230, 118, 255]));
                    }
                }
            }
            let re = prof.rank_for(active_mode);
            draw_rank_badge_13x13(&mut img, 14, ry, re.tier);
            let clean_nm: String = prof
                .display_name
                .chars()
                .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' })
                .take(14)
                .collect();
            let mmr_str = re.mmr.map(|m| format!("{:>4}", m)).unwrap_or_else(|| " ---".into());
            let gms = prof.rlstats_gg_games.map(|g| format!("{:>4}", g)).unwrap_or_else(|| " ---".into());
            let gpg = prof.rlstats_gg_goals_pg.map(|v| format!("{:>4.1}", v)).unwrap_or_else(|| " ---".into());
            let spg = prof.rlstats_gg_saves_pg.map(|v| format!("{:>4.1}", v)).unwrap_or_else(|| " ---".into());
            draw_text_5x7(&mut img, &format!("{:<15}", clean_nm.to_uppercase()), 32, ry + 3, 1, Rgba([234, 238, 244, 255]));
            draw_text_5x7(&mut img, re.tier.short_code(), 134, ry + 3, 1, re.tier.accent_rgba());
            draw_text_5x7(
                &mut img,
                &format!("{}  {} {} {}", mmr_str, gms, gpg, spg),
                170,
                ry + 3,
                1,
                Rgba([210, 216, 226, 255]),
            );
        }
    } else {
        let (wait_msg, wait_col) = if snap.connected {
            ("> CONNECTED // WAITING FOR MATCH   [+F7 MODE]", Rgba([0, 230, 118, 240]))
        } else {
            ("> WAITING FOR RL (127.0.0.1:49123) [+F7 MODE]", Rgba([128, 138, 152, 255]))
        };
        draw_text_5x7(&mut img, wait_msg, 12, 43, 1, wait_col);
    }

    if let Some(np) = now_playing.filter(|n| !n.title.is_empty()) {
        let ny = h.saturating_sub(15);
        let state_lbl = if np.is_playing { "> NP:" } else { "> PAUSED:" };
        let song_line = if np.artist.is_empty() {
            format!("{} {}", state_lbl, np.title)
        } else {
            format!("{} {} - {}", state_lbl, np.title, np.artist)
        };
        let trunc: String = song_line
            .chars()
            .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { ' ' })
            .take(74)
            .collect();
        draw_text_5x7(&mut img, &trunc.to_uppercase(), 10, ny, 1, Rgba([0, 230, 118, 245]));
    }

    if (sc - 1.0).abs() > 0.02 {
        let sw = ((w as f32 * sc).round() as u32).max(280);
        let sh = ((h as f32 * sc).round() as u32).max(52);
        image::imageops::resize(&img, sw, sh, image::imageops::FilterType::Triangle)
    } else {
        img
    }
}

/// Backward-compatible renderer wrapper defaulting to `2v2 Doubles` with empty rank cache.
pub fn render_overlay_card_rgba(
    snap: &MatchStateSnapshot,
    now_playing: Option<&NowPlayingInfo>,
    scale: f32,
) -> RgbaImage {
    render_overlay_card_rgba_with_ranks(snap, now_playing, RankedMode::Doubles2v2, &HashMap::new(), scale)
}

