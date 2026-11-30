//! Live Match Overlay, pixel-art rank badges, rlstats.gg & mode cycling.

use crate::*;

impl RLSwapperGui {
    // ── 5E. Live Match Overlay & Tracker Lookup Tab ──────────────────────────
    pub(crate) fn get_rank_badge_tex(&mut self, ctx: &egui::Context, tier: RankTier) -> TextureHandle {
        let id = tier as u8;
        if let Some(tex) = self.overlay_rank_badge_tex.get(&id) {
            return tex.clone();
        }
        let img = render_rank_badge_rgba(tier, 2);
        let tex = ctx.load_texture(
            format!("px_rank_badge_{}", id),
            rgba_to_egui_image(&img),
            TextureOptions::NEAREST,
        );
        self.overlay_rank_badge_tex.insert(id, tex.clone());
        tex
    }

    pub(crate) fn start_overlay_rank_lookup(&mut self, plat: String, query: String) {
        let q = query.trim().to_string();
        if q.is_empty() || self.overlay_lookup_busy {
            return;
        }
        self.overlay_lookup_busy = true;
        self.status_is_error = false;
        self.status_text = format!("Fetching {} on rlstats.gg...", q);
        let rapid_key = self.state.overlay_settings.rapidapi_key.trim().to_string();
        self.spawn_op_with_repaint(move |tx| {
            let prof = fetch_player_ranks_for_overlay(
                &plat,
                &q,
                (!rapid_key.is_empty()).then_some(rapid_key.as_str()),
            );
            let _ = tx.send(WorkerEvent::OverlayLookupDone(prof));
        });
    }

    pub(crate) fn render_live_overlay_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let (snap, now_playing) = self
            .overlay_ctrl
            .as_ref()
            .map(|c| c.snapshot())
            .unwrap_or_default();
        let live_ranks = self
            .overlay_ctrl
            .as_ref()
            .map(|c| c.ranks_snapshot())
            .unwrap_or_default();

        // Sync active mode if the user cycled it via [Hotkey] + F7 in-game
        if let Some(ref c) = self.overlay_ctrl {
            let live_m = c.current_mode();
            if live_m != self.state.overlay_settings.active_mode {
                self.state.overlay_settings.active_mode = live_m;
                self.last_overlay_ui_refresh = Instant::now() - Duration::from_secs(2);
            }
        }
        let active_mode = self.state.overlay_settings.active_mode;

        if self.overlay_preview_tex.is_none() || self.last_overlay_ui_refresh.elapsed() >= Duration::from_millis(650) {
            let (card_snap, card_ranks) = if !snap.players.is_empty() {
                (snap.clone(), live_ranks.clone())
            } else {
                // Show crisp pixel-art ranked preview when no live match is running
                let (mut psnap, mut pranks) = build_preview_ranked_snapshot();
                if let Some(ref lp) = self.overlay_last_profile {
                    if let Some(first_p) = psnap.players.first_mut() {
                        first_p.name = lp.display_name.clone();
                        first_p.platform = lp.platform.clone();
                    }
                    pranks.insert(lp.display_name.to_ascii_lowercase(), lp.clone());
                }
                (psnap, pranks)
            };
            let preview_rgba = render_overlay_card_rgba_with_ranks(
                &card_snap,
                if self.state.overlay_settings.show_now_playing {
                    now_playing.as_ref()
                } else {
                    None
                },
                active_mode,
                &card_ranks,
                1.0,
            );
            self.overlay_preview_tex = Some(ctx.load_texture(
                "live_overlay_card_prev",
                rgba_to_egui_image(&preview_rgba),
                TextureOptions::LINEAR,
            ));
            self.last_overlay_ui_refresh = Instant::now();
        }
        if self.state.overlay_settings.enabled || self.overlay_lookup_busy {
            ctx.request_repaint_after(Duration::from_millis(700));
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("OVERLAY").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(8.0);
            ui.label(
                RichText::new("RLSTATS.GG  |  [HOTKEY]+F7 MODE  |  FULLSCREEN (FSO) & BORDERLESS")
                    .font(FontId::monospace(9.6))
                    .color(TEXT_MUTED),
            );
            if self.overlay_fso_disabled {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("[! FSO OFF]")
                        .font(FontId::monospace(9.6))
                        .color(LEMON),
                )
                .on_hover_text("Windows Fullscreen Optimizations is disabled for RocketLeague.exe.\nRe-enable it in RocketLeague.exe -> Properties -> Compatibility (uncheck 'Disable fullscreen optimizations') for Fullscreen overlay support, or use Borderless.");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let api_btn_lbl = if self.overlay_ini_enabled {
                    "DISABLE FEED"
                } else {
                    "ENABLE FEED"
                };
                if white_cta_button(rui, true, api_btn_lbl, 124.0) {
                    let res = if self.overlay_ini_enabled {
                        disable_stats_api()
                    } else {
                        enable_stats_api()
                    };
                    match res {
                        Ok(msg) => {
                            self.overlay_ini_enabled = is_stats_api_enabled();
                            if self.overlay_ini_enabled {
                                self.state.overlay_settings.enabled = true;
                                if let Some(ref c) = self.overlay_ctrl {
                                    c.update_settings(self.state.overlay_settings.clone());
                                }
                                self.save_state();
                            }
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                let (b_lbl, b_col) = if snap.packets_received > 0 {
                    ("LIVE", MINT)
                } else if snap.connected {
                    ("CONNECTED", MINT)
                } else if self.overlay_ini_enabled {
                    ("FEED READY", TEXT_PRIMARY)
                } else {
                    ("SETUP NEEDED", LEMON)
                };
                status_badge(rui, b_lbl, b_col, true);
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut cfg_changed = false;
            ui.horizontal_wrapped(|ui| {
                if minimal_switch(ui, &mut self.state.overlay_settings.enabled, "Show Overlay") {
                    cfg_changed = true;
                    if self.state.overlay_settings.enabled && !self.overlay_ini_enabled {
                        if let Ok(msg) = enable_stats_api() {
                            self.overlay_ini_enabled = is_stats_api_enabled();
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Hotkey").font(FontId::monospace(10.5)).color(TEXT_MUTED));
                egui::ComboBox::from_id_salt("ov_trig_dd")
                    .selected_text(RichText::new(self.state.overlay_settings.trigger_mode.label()).color(TEXT_PRIMARY))
                    .width(178.0)
                    .show_ui(ui, |ui| {
                        for m in OverlayTriggerMode::ALL {
                            if ui.selectable_label(self.state.overlay_settings.trigger_mode == m, m.label()).clicked() {
                                self.state.overlay_settings.trigger_mode = m;
                                cfg_changed = true;
                            }
                        }
                    });
                ui.add_space(6.0);
                // Playlist Mode Cycler (synced with [Hotkey] + F7)
                if ui.add(pill_button("<", TEXT_SECONDARY)).on_hover_text("Previous playlist mode").clicked() {
                    self.state.overlay_settings.active_mode = self.state.overlay_settings.active_mode.prev();
                    cfg_changed = true;
                }
                ui.label(
                    RichText::new(self.state.overlay_settings.active_mode.label())
                        .font(FontId::monospace(10.6))
                        .color(MINT)
                        .strong(),
                );
                if ui.add(pill_button(">", TEXT_SECONDARY)).on_hover_text("Next playlist mode ([Hotkey] + F7)").clicked() {
                    self.state.overlay_settings.active_mode = self.state.overlay_settings.active_mode.next();
                    cfg_changed = true;
                }
                ui.add_space(6.0);
                cfg_changed |= minimal_switch(ui, &mut self.state.overlay_settings.show_now_playing, "Music");
                cfg_changed |= minimal_switch(ui, &mut self.state.overlay_settings.desktop_preview, "Preview");

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let more_lbl = if self.overlay_show_advanced { "Hide" } else { "More +" };
                    if rui
                        .add(pill_button(more_lbl, if self.overlay_show_advanced { WHITE_CTA_BG } else { TEXT_SECONDARY }))
                        .clicked()
                    {
                        self.overlay_show_advanced = !self.overlay_show_advanced;
                    }
                });
            });

            if self.overlay_show_advanced {
                ui.add_space(6.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Web Tracker").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                        egui::ComboBox::from_id_salt("ov_trk_dd")
                            .selected_text(RichText::new(self.state.overlay_settings.tracker_provider.label()).color(TEXT_SECONDARY))
                            .width(126.0)
                            .show_ui(ui, |ui| {
                                for p in [
                                    TrackerProvider::RlStatsGg,
                                    TrackerProvider::RlStatsNet,
                                    TrackerProvider::RlTrackerNetwork,
                                ] {
                                    if ui.selectable_label(self.state.overlay_settings.tracker_provider == p, p.label()).clicked() {
                                        self.state.overlay_settings.tracker_provider = p;
                                        cfg_changed = true;
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(RichText::new("Scale").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                        cfg_changed |= ui
                            .add(egui::Slider::new(&mut self.state.overlay_settings.scale, 0.80..=1.30).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)))
                            .changed();
                        ui.add_space(8.0);
                        ui.label(RichText::new("RapidAPI Key").font(FontId::monospace(10.2)).color(TEXT_MUTED))
                            .on_hover_text("Optional free RapidAPI key (rocket-league1.p.rapidapi.com) to fetch official playlist Ranks & MMR directly into the overlay alongside rlstats.gg.");
                        let r_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.state.overlay_settings.rapidapi_key)
                                .password(true)
                                .hint_text(RichText::new("Optional (live MMR)").color(TEXT_MUTED))
                                .desired_width(140.0),
                        );
                        if r_resp.changed() {
                            cfg_changed = true;
                        }
                    });
                });
            }

            if cfg_changed {
                if let Some(ref c) = self.overlay_ctrl {
                    c.update_settings(self.state.overlay_settings.clone());
                }
                self.last_overlay_ui_refresh = Instant::now() - Duration::from_secs(2);
                self.save_state();
            }

            ui.add_space(10.0);
            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| {
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.overlay_preview_tex {
                            let w = wui.available_width().min(460.0);
                            let sz = tex.size_vec2();
                            wui.image((tex.id(), Vec2::new(w, w * (sz.y / sz.x.max(1.0)))));
                        }
                    });
                    ui.add_space(6.0);
                    let pkt_txt = if snap.packets_received > 0 {
                        format!(
                            "LIVE | {} | {} - {} ({} PKTS)",
                            format_match_clock(snap.time_seconds, snap.is_overtime),
                            snap.blue_score,
                            snap.orange_score,
                            snap.packets_received
                        )
                    } else if snap.connected {
                        "CONNECTED TO 127.0.0.1:49123 — SHOWING RANK PREVIEW".into()
                    } else if self.overlay_ini_enabled {
                        "PREVIEW MODE — PRESS [HOTKEY] + F7 TO CYCLE MODES".into()
                    } else {
                        "CLICK ENABLE FEED, THEN RESTART ROCKET LEAGUE".into()
                    };
                    ui.label(RichText::new(pkt_txt).font(FontId::monospace(10.0)).color(TEXT_MUTED));
                    if let Some(ref np) = now_playing {
                        ui.label(
                            RichText::new(format!("NOW PLAYING: {} — {}", np.title, np.artist))
                                .font(FontId::monospace(10.2))
                                .color(MINT),
                        );
                    }
                });

                cols[1].vertical(|ui| {
                    let plats = ["Epic", "Steam", "PSN", "Xbox", "Switch"];
                    let cur_p = plats[self.overlay_lookup_plat.min(plats.len() - 1)];
                    let mut trigger_fetch: Option<(String, String)> = None;
                    let mut trigger_web: Option<(String, String, TrackerProvider)> = None;

                    ui.horizontal(|hui| {
                        egui::ComboBox::from_id_salt("manual_trk_plat")
                            .selected_text(RichText::new(cur_p).color(TEXT_PRIMARY))
                            .width(68.0)
                            .show_ui(hui, |ui| {
                                for (i, &pl) in plats.iter().enumerate() {
                                    if ui.selectable_label(self.overlay_lookup_plat == i, pl).clicked() {
                                        self.overlay_lookup_plat = i;
                                    }
                                }
                            });
                        let qw = (hui.available_width() - 148.0).max(80.0);
                        let mut lookup_enter = false;
                        hui.allocate_ui(Vec2::new(qw, 28.0), |tui| {
                            egui::Frame::none()
                                .fill(BG_WELL)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .rounding(Rounding::ZERO)
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(tui, |ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.overlay_lookup_query)
                                            .hint_text(RichText::new("Player name (rlstats.gg)...").color(TEXT_MUTED))
                                            .frame(false)
                                            .desired_width((qw - 18.0).max(50.0)),
                                    );
                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        lookup_enter = true;
                                    }
                                });
                        });
                        let has_q = !self.overlay_lookup_query.trim().is_empty();
                        let fetch_lbl = if self.overlay_lookup_busy { "..." } else { "RLSTATS.GG" };
                        if (has_q && lookup_enter)
                            || hui.add_enabled(has_q && !self.overlay_lookup_busy, pill_button(fetch_lbl, MINT)).clicked()
                        {
                            trigger_fetch = Some((cur_p.to_string(), self.overlay_lookup_query.trim().to_string()));
                        }
                        if hui
                            .add_enabled(has_q, pill_button("WEB", TEXT_SECONDARY))
                            .on_hover_text("Open player profile in browser")
                            .clicked()
                        {
                            trigger_web = Some((
                                cur_p.to_string(),
                                self.overlay_lookup_query.trim().to_string(),
                                self.state.overlay_settings.tracker_provider,
                            ));
                        }
                    });

                    // Show last fetched rlstats.gg / rank profile card with pixel-art badges
                    if let Some(prof) = self.overlay_last_profile.clone() {
                        ui.add_space(6.0);
                        well_frame().show(ui, |pui| {
                            pui.set_min_width(pui.available_width());
                            let active_entry = prof.rank_for(active_mode);
                            let badge_tex = self.get_rank_badge_tex(ctx, active_entry.tier);
                            pui.horizontal(|hui| {
                                hui.image((badge_tex.id(), Vec2::new(26.0, 26.0)));
                                hui.vertical(|vui| {
                                    vui.horizontal(|top| {
                                        top.label(
                                            RichText::new(&prof.display_name)
                                                .font(FontId::monospace(11.5))
                                                .color(TEXT_PRIMARY)
                                                .strong(),
                                        );
                                        if let Some(mmr) = active_entry.mmr {
                                            let [r, g, b, _] = active_entry.tier.accent_rgba().0;
                                            top.label(
                                                RichText::new(format!("{} ({} MMR)", active_entry.tier.short_code(), mmr))
                                                    .font(FontId::monospace(10.5))
                                                    .color(Color32::from_rgb(r, g, b))
                                                    .strong(),
                                            );
                                        }
                                    });
                                    let stats_line = if let Some(games) = prof.rlstats_gg_games {
                                        format!(
                                            "RLSTATS.GG: {}G | {:.2} GOALS/G | {:.2} SAVES/G | {} SCORE/G",
                                            games,
                                            prof.rlstats_gg_goals_pg.unwrap_or(0.0),
                                            prof.rlstats_gg_saves_pg.unwrap_or(0.0),
                                            prof.rlstats_gg_score_pg.unwrap_or(0)
                                        )
                                    } else {
                                        prof.source_note.clone()
                                    };
                                    vui.label(RichText::new(stats_line).font(FontId::monospace(9.6)).color(TEXT_SECONDARY));
                                });
                                hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if let Some(ref url) = prof.rlstats_gg_url {
                                        if rui.add(pill_button("OPEN", MINT)).clicked() {
                                            let _ = open_url_safely(url);
                                        }
                                    }
                                });
                            });
                            if !prof.modes.is_empty() {
                                pui.add_space(4.0);
                                pui.horizontal_wrapped(|mui| {
                                    for m in [RankedMode::Duel1v1, RankedMode::Doubles2v2, RankedMode::Standard3v3, RankedMode::Tournament] {
                                        if let Some(ent) = prof.modes.get(&m) {
                                            let bt = self.get_rank_badge_tex(ctx, ent.tier);
                                            mui.image((bt.id(), Vec2::new(16.0, 16.0)));
                                            let txt = match ent.mmr {
                                                Some(mmr) => format!("{}:{}({})", m.label().split(' ').next().unwrap_or(""), ent.tier.short_code(), mmr),
                                                None => format!("{}:{}", m.label().split(' ').next().unwrap_or(""), ent.tier.short_code()),
                                            };
                                            mui.label(RichText::new(txt).font(FontId::monospace(9.5)).color(TEXT_PRIMARY));
                                            mui.add_space(4.0);
                                        }
                                    }
                                });
                            }
                        });
                    }

                    ui.add_space(8.0);
                    let ah = ui.available_height().max(150.0);
                    list_frame().show(ui, |lui| {
                        egui::ScrollArea::vertical()
                            .id_salt("ov_live_players_scroll")
                            .auto_shrink([false, false])
                            .max_height((ah - 18.0).max(115.0))
                            .show(lui, |lui| {
                                if snap.players.is_empty() {
                                    paint_empty_preview(
                                        lui,
                                        Vec2::new(lui.available_width(), 126.0),
                                        "NO LIVE MATCH PLAYERS",
                                        "Auto-lookup on rlstats.gg · [Hotkey]+F7 mode",
                                    );
                                } else {
                                    for p in &snap.players {
                                        let rank_entry = live_ranks
                                            .get(&p.name.to_ascii_lowercase())
                                            .map(|pr| pr.rank_for(active_mode))
                                            .unwrap_or_default();
                                        let badge_tex = self.get_rank_badge_tex(ctx, rank_entry.tier);
                                        lui.horizontal(|rui| {
                                            let tcol = if p.team == 0 { Color32::from_rgb(56, 189, 248) } else { Color32::from_rgb(251, 146, 60) };
                                            paint_dot(rui, tcol, 3.0);
                                            rui.image((badge_tex.id(), Vec2::new(18.0, 18.0)));
                                            let rtxt = match rank_entry.mmr {
                                                Some(m) => format!("{} {}", rank_entry.tier.short_code(), m),
                                                None => rank_entry.tier.short_code().to_string(),
                                            };
                                            let [rr, rg, rb, _] = rank_entry.tier.accent_rgba().0;
                                            rui.label(
                                                RichText::new(rtxt)
                                                    .font(FontId::monospace(10.0))
                                                    .color(Color32::from_rgb(rr, rg, rb)),
                                            );
                                            let w = (rui.available_width() - 84.0).max(60.0);
                                            rui.allocate_ui(Vec2::new(w, 24.0), |nui| {
                                                nui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "{} · {}pts ({}G {}SV)",
                                                            p.name, p.score, p.goals, p.saves
                                                        ))
                                                        .font(FontId::monospace(10.3))
                                                        .color(TEXT_PRIMARY),
                                                    )
                                                    .truncate(),
                                                );
                                            });
                                            rui.with_layout(Layout::right_to_left(Align::Center), |bui| {
                                                if !p.is_bot && bui.add(pill_button("WEB", MINT)).clicked() {
                                                    let _ = open_player_tracker(p, self.state.overlay_settings.tracker_provider);
                                                }
                                            });
                                        });
                                    }
                                }
                            });
                    });

                    if let Some((pl, q)) = trigger_fetch {
                        self.start_overlay_rank_lookup(pl, q);
                    }
                    if let Some((pl, q, prov)) = trigger_web {
                        let dummy = MatchPlayer {
                            name: q.clone(),
                            primary_id: q,
                            platform: pl,
                            team: 0,
                            score: 0,
                            goals: 0,
                            assists: 0,
                            saves: 0,
                            shots: 0,
                            is_bot: false,
                        };
                        match open_player_tracker(&dummy, prov) {
                            Ok(url) => {
                                self.status_is_error = false;
                                self.status_text = format!("Opened {}", url);
                            }
                            Err(e) => {
                                self.status_is_error = true;
                                self.status_text = e;
                            }
                        }
                    }
                });
            });
        });
    }

}
