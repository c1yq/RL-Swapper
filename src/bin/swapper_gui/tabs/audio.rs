//! Independent Audio Swapper tab: zero-lag cached lists, durations, WEM preview player, and custom sound injector.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AudioRowAction {
    None,
    Select,
    TogglePlay,
}

fn audio_picker_row(
    ui: &mut egui::Ui,
    selected: bool,
    row_h: f32,
    title: &str,
    duration_text: Option<&str>,
    is_mod: bool,
    has_play: bool,
    is_playing: bool,
    is_loading: bool,
) -> AudioRowAction {
    let avail_w = ui.available_width().max(110.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let play_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.center().y - 10.0),
        Vec2::new(22.0, 20.0),
    );
    let ptr_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let hover_play = has_play && ptr_pos.map_or(false, |p| play_rect.contains(p));

    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
            ui.painter()
                .rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_ACTIVE));
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
        }

        if has_play {
            let p_fill = if is_playing {
                Color32::from_rgba_unmultiplied(MINT.r(), MINT.g(), MINT.b(), 36)
            } else if hover_play {
                BG_CARD
            } else {
                BG_WELL
            };
            let p_stroke = if is_playing || hover_play {
                MINT
            } else {
                BORDER_SUBTLE
            };
            let p_sym = if is_loading {
                ".."
            } else if is_playing {
                "■"
            } else {
                "▶"
            };
            ui.painter().rect_filled(play_rect, Rounding::ZERO, p_fill);
            ui.painter()
                .rect_stroke(play_rect, Rounding::ZERO, Stroke::new(1.0_f32, p_stroke));
            ui.painter().text(
                play_rect.center(),
                egui::Align2::CENTER_CENTER,
                p_sym,
                FontId::monospace(9.5),
                if is_playing || hover_play { MINT } else { TEXT_PRIMARY },
            );
        }

        let left_x = if has_play {
            play_rect.right() + 7.0
        } else {
            rect.left() + 8.0
        };
        let mut right_x = rect.right() - 7.0;

        if is_mod {
            ui.painter().text(
                egui::pos2(right_x, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                "MOD",
                FontId::monospace(9.5),
                MINT,
            );
            right_x -= 30.0;
        }
        if let Some(d_txt) = duration_text {
            ui.painter().text(
                egui::pos2(right_x, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                d_txt,
                FontId::monospace(9.6),
                if is_playing { MINT } else { TEXT_MUTED },
            );
            right_x -= (d_txt.len() as f32 * 6.0) + 10.0;
        }

        let title_w = (right_x - left_x).max(36.0);
        let title_rect = egui::Rect::from_min_max(
            egui::pos2(left_x, rect.top() + 2.0),
            egui::pos2(left_x + title_w, rect.bottom() - 2.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(title_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.add(
            egui::Label::new(
                RichText::new(title)
                    .font(FontId::monospace(11.1))
                    .color(if selected { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            )
            .truncate()
            .selectable(false),
        );
    }

    if resp.hovered() && !hover_play && title.len() > 26 {
        resp.clone().on_hover_text(title);
    }

    if resp.clicked() {
        if hover_play {
            AudioRowAction::TogglePlay
        } else {
            AudioRowAction::Select
        }
    } else {
        AudioRowAction::None
    }
}

fn format_bank_length_badge(b: &BnkBankSummary) -> Option<String> {
    if b.streams.is_empty() {
        return Some("MUTE".into());
    }
    let dur = format_duration_short(b.primary_duration_secs);
    if b.streams.len() > 1 {
        Some(format!("{}x · {}", b.streams.len(), dur))
    } else {
        Some(dur)
    }
}

impl RLSwapperGui {
    fn ensure_audio_bnk_index_cached(&mut self) {
        let want_key = (self.cooked_dir.clone(), self.swaps_revision);
        if self.audio_bnk_cache_key == want_key || self.audio_bnk_scanning {
            return;
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        if !cdir.is_dir() {
            return;
        }
        self.audio_bnk_scanning = true;
        let rev = self.swaps_revision;
        let dir_str = self.cooked_dir.clone();
        self.spawn_op_with_repaint(move |tx| {
            let banks = scan_all_bnk_summaries(&cdir);
            let _ = tx.send(WorkerEvent::AudioBnkIndexReady {
                cooked_dir: dir_str,
                revision: rev,
                banks,
            });
        });
    }

    fn toggle_play_bnk_stream(&mut self, bnk_filename: &str, stream_idx: usize) {
        let key = format!("{}#{}", bnk_filename.to_ascii_lowercase(), stream_idx);
        if self.audio_player.playing_key.as_deref() == Some(key.as_str()) {
            self.audio_player.stop();
            return;
        }
        if self.audio_loading_preview_key.as_deref() == Some(key.as_str()) {
            return;
        }
        self.audio_player.stop();
        self.audio_loading_preview_key = Some(key.clone());
        let cdir = PathBuf::from(&self.cooked_dir);
        let bnk_owned = bnk_filename.to_string();
        self.spawn_op_with_repaint(move |tx| {
            let res = extract_and_decode_bnk_stream_to_wav(&cdir, &bnk_owned, stream_idx);
            let _ = tx.send(WorkerEvent::AudioPreviewReady { key, res });
        });
    }

    fn toggle_play_custom_sound(&mut self) {
        let key = "__custom_user_audio__";
        if self.audio_player.playing_key.as_deref() == Some(key) {
            self.audio_player.stop();
            return;
        }
        if let Some(wav) = self.audio_custom_wav.clone() {
            let dur = self.audio_custom_duration;
            self.audio_player.play_wav(key.to_string(), wav, dur);
        }
    }

    pub(crate) fn render_audio_swapper_tab(&mut self, ui: &mut egui::Ui) {
        self.ensure_audio_bnk_index_cached();
        if self.audio_player.poll_is_playing()
            || self.audio_loading_preview_key.is_some()
            || self.audio_bnk_scanning
        {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
        }

        // Engine Audio was removed cleanly (already in Cosmetics).
        let cat_slots: [(&str, &str, u8); 5] = [
            // mode: 0 = upk audio-only + matched .bnk, 1 = upk anthem, 2 = bnk announcer, 3 = bnk crowd/ui
            ("BOOST SOUND", "Rocket Boost", 0),
            ("GOAL SOUND", "Goal Explosion", 0),
            ("ANTHEM", "Player Anthem", 1),
            ("ANNOUNCER (BNK)", "ANNOUNCER", 2),
            ("CROWD / UI (BNK)", "CROWD_UI", 3),
        ];
        if self.audio_cat_idx >= cat_slots.len() {
            self.audio_cat_idx = 0;
        }
        let cat_idx = self.audio_cat_idx;
        let (cat_lbl, slot_name, mode) = cat_slots[cat_idx];
        let is_bnk = mode >= 2;
        let bnk_len = self.audio_bnk_cache.len();

        let d_q = self.audio_donor_search.trim().to_ascii_lowercase();
        let t_q = self.audio_target_search.trim().to_ascii_lowercase();

        // Update cached filtered index vectors ONLY when query, category, revision, or bank cache changes
        let want_d_key = (cat_idx, d_q.clone(), self.swaps_revision, bnk_len);
        let want_t_key = (cat_idx, t_q.clone(), self.swaps_revision, bnk_len);

        if !is_bnk {
            let all_slice: &[CatalogItem] = self
                .items_by_slot
                .get(slot_name)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            if self.audio_donor_cache_key != want_d_key {
                self.audio_cached_donors = all_slice
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| {
                        !it.asset_package.is_empty()
                            && (d_q.is_empty() || it.product.to_ascii_lowercase().contains(&d_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_donor_cache_key = want_d_key;
            }
            if self.audio_target_cache_key != want_t_key {
                self.audio_cached_targets = all_slice
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| {
                        !it.asset_package.is_empty()
                            && (t_q.is_empty() || it.product.to_ascii_lowercase().contains(&t_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_target_cache_key = want_t_key;
            }
        } else {
            if self.audio_donor_cache_key != want_d_key {
                self.audio_cached_donors = self
                    .audio_bnk_cache
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| {
                        b.category == slot_name
                            && (d_q.is_empty()
                                || b.label.to_ascii_lowercase().contains(&d_q)
                                || b.filename.to_ascii_lowercase().contains(&d_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_donor_cache_key = want_d_key;
            }
            if self.audio_target_cache_key != want_t_key {
                self.audio_cached_targets = self
                    .audio_bnk_cache
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| {
                        b.category == slot_name
                            && (t_q.is_empty()
                                || b.label.to_ascii_lowercase().contains(&t_q)
                                || b.filename.to_ascii_lowercase().contains(&t_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_target_cache_key = want_t_key;
            }
        }

        if self.audio_donor_idx >= self.audio_cached_donors.len()
            && !self.audio_cached_donors.is_empty()
        {
            self.audio_donor_idx = 0;
        }
        if self.audio_target_idx >= self.audio_cached_targets.len()
            && !self.audio_cached_targets.is_empty()
        {
            self.audio_target_idx = 0;
        }

        let sel_upk_donor = if !is_bnk {
            self.items_by_slot
                .get(slot_name)
                .and_then(|v| {
                    self.audio_cached_donors
                        .get(self.audio_donor_idx)
                        .and_then(|&ri| v.get(ri))
                })
                .cloned()
        } else {
            None
        };
        let sel_upk_target = if !is_bnk {
            self.items_by_slot
                .get(slot_name)
                .and_then(|v| {
                    self.audio_cached_targets
                        .get(self.audio_target_idx)
                        .and_then(|&ri| v.get(ri))
                })
                .cloned()
        } else {
            None
        };

        let sel_bnk_donor = if is_bnk {
            self.audio_cached_donors
                .get(self.audio_donor_idx)
                .and_then(|&ri| self.audio_bnk_cache.get(ri))
                .cloned()
        } else {
            None
        };
        let sel_bnk_target = if is_bnk {
            self.audio_cached_targets
                .get(self.audio_target_idx)
                .and_then(|&ri| self.audio_bnk_cache.get(ri))
                .cloned()
        } else {
            sel_upk_target.as_ref().and_then(|t| {
                match_catalog_item_to_bnk(t, slot_name, &self.audio_bnk_cache).cloned()
            })
        };

        // Top Header Bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("AUDIO SWAPPER")
                    .font(FontId::monospace(16.0))
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.add_space(6.0);
            let sub = if self.audio_bnk_scanning {
                "INDEXING WWISE SOUNDBANKS & DURATIONS..."
            } else if mode == 0 {
                "AUDIO-ONLY REWIRE + LIVE PREVIEW + CUSTOM SOUND INJECTION"
            } else if mode == 1 {
                "FULL ANTHEM AUDIO SWAP"
            } else {
                "DIRECT WWISE .BNK STREAM SWAP, PREVIEW & CUSTOM SOUND INJECTION"
            };
            ui.label(RichText::new(sub).font(FontId::monospace(9.4)).color(TEXT_MUTED));

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if !is_bnk {
                    let can_apply = !self.is_busy
                        && sel_upk_donor.is_some()
                        && sel_upk_target.is_some()
                        && sel_upk_donor.as_ref().map(|d| &d.asset_package)
                            != sel_upk_target.as_ref().map(|t| &t.asset_package);
                    if white_cta_button(
                        rui,
                        can_apply,
                        if self.is_busy { "Swapping..." } else { "Apply Audio" },
                        116.0,
                    ) {
                        if let (Some(d), Some(t)) = (sel_upk_donor.clone(), sel_upk_target.clone()) {
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let audio_only = mode == 0;
                            self.spawn_op_with_repaint(move |tx| {
                                let res = if audio_only {
                                    swap_item_audio_only(&cdir, &d.asset_package, &t.asset_package)
                                } else {
                                    swap_item_packages_with_options(&cdir, &d, &t, None, false)
                                };
                                match res {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: t.asset_package.clone(),
                                            donor_desc: format!("{} (Audio)", d.product),
                                            target_desc: t.product.clone(),
                                            kind: "AUDIO".into(),
                                            slot: slot_name.into(),
                                            donor_pkg: d.asset_package.clone(),
                                            donor_asset_path: d.asset_path.clone(),
                                            target_asset_path: t.asset_path.clone(),
                                            ..Default::default()
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: false,
                                            message: e,
                                            swapped_pkgs: vec![],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                }
                            });
                        }
                    }

                    let mut restore_pkg: Option<(String, String)> = None;
                    if let Some(ref bnk) = sel_bnk_target {
                        if self.is_pkg_swapped(&bnk.filename)
                            && rui
                                .add_enabled(!self.is_busy, pill_button("Reset Custom .bnk", CORAL))
                                .clicked()
                        {
                            restore_pkg = Some((bnk.filename.clone(), bnk.label.clone()));
                        }
                    }
                    if restore_pkg.is_none() {
                        if let Some(ref t) = sel_upk_target {
                            if self.is_pkg_swapped(&t.asset_package)
                                && rui
                                    .add_enabled(!self.is_busy, pill_button("Reset Target", CORAL))
                                    .clicked()
                            {
                                restore_pkg = Some((t.asset_package.clone(), t.product.clone()));
                            }
                        }
                    }
                    if let Some((pkg, prod)) = restore_pkg {
                        self.restore_target_pkg(&pkg, &prod);
                    }
                } else {
                    let can_apply = !self.is_busy
                        && sel_bnk_donor.is_some()
                        && sel_bnk_target.is_some()
                        && sel_bnk_donor.as_ref().map(|d| &d.filename)
                            != sel_bnk_target.as_ref().map(|t| &t.filename);
                    if white_cta_button(
                        rui,
                        can_apply,
                        if self.is_busy { "Working..." } else { "Swap Bank" },
                        112.0,
                    ) {
                        if let (Some(d), Some(t)) = (sel_bnk_donor.clone(), sel_bnk_target.clone()) {
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| {
                                match swap_bnk_audio_streams(&cdir, &d.filename, &t.filename) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: t.filename.clone(),
                                            donor_desc: format!("{} (.bnk)", d.label),
                                            target_desc: t.label.clone(),
                                            kind: "AUDIO".into(),
                                            slot: slot_name.into(),
                                            donor_pkg: d.filename,
                                            ..Default::default()
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: false,
                                            message: e,
                                            swapped_pkgs: vec![],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                }
                            });
                        }
                    }
                    if let Some(ref t) = sel_bnk_target {
                        if rui
                            .add_enabled(!self.is_busy, pill_button("Mute Target", LEMON))
                            .on_hover_text("Silence this announcer, crowd, or UI bank cleanly")
                            .clicked()
                        {
                            let tf = t.filename.clone();
                            let tl = t.label.clone();
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.is_busy = true;
                            self.spawn_op_with_repaint(move |tx| match mute_bnk_bank(&cdir, &tf) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: tf,
                                        donor_desc: "Muted (.bnk)".into(),
                                        target_desc: tl,
                                        kind: "AUDIO".into(),
                                        slot: slot_name.into(),
                                        ..Default::default()
                                    };
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: msg,
                                        swapped_pkgs: vec![rec],
                                        cleared_pkgs: vec![],
                                        studio_delta: None,
                                    });
                                }
                                Err(e) => {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: e,
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![],
                                        studio_delta: None,
                                    });
                                }
                            });
                        }
                        if self.is_pkg_swapped(&t.filename)
                            && rui
                                .add_enabled(!self.is_busy, pill_button("Reset Target", CORAL))
                                .clicked()
                        {
                            let tf = t.filename.clone();
                            let tl = t.label.clone();
                            self.restore_target_pkg(&tf, &tl);
                        }
                    }
                }
            });
        });
        ui.add_space(8.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // Category Strip
            ui.horizontal_wrapped(|ui| {
                for (idx, &(lbl, _, _)) in cat_slots.iter().enumerate() {
                    let sel = self.audio_cat_idx == idx;
                    if ui
                        .add(pill_button(lbl, if sel { MINT } else { TEXT_SECONDARY }))
                        .clicked()
                    {
                        self.audio_cat_idx = idx;
                        self.audio_donor_idx = 0;
                        self.audio_target_idx = 0;
                        self.audio_selected_stream_idx = None;
                        self.audio_donor_search.clear();
                        self.audio_target_search.clear();
                    }
                }
                if self.audio_cat_idx == 0 {
                    ui.add_space(6.0);
                    if ui
                        .add(pill_button("QUICK: GOLD RUSH", LEMON))
                        .on_hover_text("Select Alpha Boost (Gold Rush) as the sound donor")
                        .clicked()
                    {
                        self.audio_donor_search = "Gold Rush".into();
                        self.audio_donor_idx = 0;
                    }
                } else if mode == 2 {
                    ui.add_space(6.0);
                    if ui
                        .add(pill_button("QUICK: NEO TOKYO", LEMON))
                        .on_hover_text("Use Japanese Neo Tokyo announcer on other arenas")
                        .clicked()
                    {
                        self.audio_donor_search = "NeoTokyo".into();
                        self.audio_donor_idx = 0;
                    }
                }
                if self.audio_player.playing_key.is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if rui.add(pill_button("■ Stop Audio", CORAL)).clicked() {
                            self.audio_player.stop();
                        }
                    });
                }
            });
            ui.add_space(8.0);

            // Reserve space below dual lists for Clips & Add-Your-Own-Sound Inspector
            let inspector_h = if sel_bnk_target.is_some() { 166.0 } else { 78.0 };
            let list_h = (ui.available_height() - inspector_h - 46.0).max(165.0);

            let mut next_donor: Option<usize> = None;
            let mut next_target: Option<usize> = None;
            let mut play_req: Option<(String, usize)> = None;

            let donors_snap = self.audio_cached_donors.clone();
            let targets_snap = self.audio_cached_targets.clone();
            let playing_key = self.audio_player.playing_key.clone();
            let loading_key = self.audio_loading_preview_key.clone();

            ui.push_id(if is_bnk { "audio_bnk_pickers" } else { "audio_dual_pickers" }, |ui| {
                ui.columns(2, |cols| {
                    // LEFT COLUMN: Donor
                    cols[0].vertical(|ui| {
                        ui.label(
                            RichText::new(format!("// {} DONOR (HEAR & PICK)", cat_lbl))
                                .font(FontId::monospace(10.0))
                                .color(MINT),
                        );
                        ui.add_space(4.0);
                        search_line(ui, &mut self.audio_donor_search, "Search donor sound...");
                        ui.add_space(6.0);
                        list_frame().show(ui, |lui| {
                            egui::ScrollArea::vertical()
                                .id_salt(if is_bnk { "audio_bnk_donor_scroll" } else { "audio_donor_scroll" })
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(lui, 32.0, donors_snap.len(), |sui, range| {
                                    for i in range {
                                        let ri = donors_snap[i];
                                        if !is_bnk {
                                            let Some(it) = self.items_by_slot.get(slot_name).and_then(|v| v.get(ri)) else {
                                                continue;
                                            };
                                            let bnk_match = match_catalog_item_to_bnk(it, slot_name, &self.audio_bnk_cache);
                                            let dur_txt = bnk_match.and_then(format_bank_length_badge);
                                            let bnk_name = bnk_match.filter(|b| !b.streams.is_empty()).map(|b| b.filename.as_str());
                                            let k = bnk_name.map(|n| format!("{}#0", n.to_ascii_lowercase()));
                                            let act = audio_picker_row(
                                                sui,
                                                self.audio_donor_idx == i,
                                                30.0,
                                                &it.product,
                                                dur_txt.as_deref(),
                                                false,
                                                bnk_name.is_some(),
                                                k.as_ref().map_or(false, |kk| playing_key.as_deref() == Some(kk.as_str())),
                                                k.as_ref().map_or(false, |kk| loading_key.as_deref() == Some(kk.as_str())),
                                            );
                                            match act {
                                                AudioRowAction::Select => next_donor = Some(i),
                                                AudioRowAction::TogglePlay => {
                                                    if let Some(bn) = bnk_name {
                                                        play_req = Some((bn.to_string(), 0));
                                                    }
                                                }
                                                AudioRowAction::None => {}
                                            }
                                        } else {
                                            let Some(b) = self.audio_bnk_cache.get(ri) else {
                                                continue;
                                            };
                                            let dur_txt = format_bank_length_badge(b);
                                            let k = format!("{}#0", b.filename.to_ascii_lowercase());
                                            let act = audio_picker_row(
                                                sui,
                                                self.audio_donor_idx == i,
                                                30.0,
                                                &b.label,
                                                dur_txt.as_deref(),
                                                false,
                                                !b.streams.is_empty(),
                                                playing_key.as_deref() == Some(k.as_str()),
                                                loading_key.as_deref() == Some(k.as_str()),
                                            );
                                            match act {
                                                AudioRowAction::Select => next_donor = Some(i),
                                                AudioRowAction::TogglePlay => {
                                                    play_req = Some((b.filename.clone(), 0));
                                                }
                                                AudioRowAction::None => {}
                                            }
                                        }
                                    }
                                });
                        });
                    });

                    // RIGHT COLUMN: Target
                    cols[1].vertical(|ui| {
                        ui.label(
                            RichText::new(format!("// YOUR {} (TARGET TO REPLACE)", cat_lbl))
                                .font(FontId::monospace(10.0))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(4.0);
                        search_line(ui, &mut self.audio_target_search, "Search target sound...");
                        ui.add_space(6.0);
                        list_frame().show(ui, |lui| {
                            egui::ScrollArea::vertical()
                                .id_salt(if is_bnk { "audio_bnk_target_scroll" } else { "audio_target_scroll" })
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(lui, 32.0, targets_snap.len(), |sui, range| {
                                    for i in range {
                                        let ri = targets_snap[i];
                                        if !is_bnk {
                                            let Some(it) = self.items_by_slot.get(slot_name).and_then(|v| v.get(ri)) else {
                                                continue;
                                            };
                                            let bnk_match = match_catalog_item_to_bnk(it, slot_name, &self.audio_bnk_cache);
                                            let dur_txt = bnk_match.and_then(format_bank_length_badge);
                                            let bnk_name = bnk_match.filter(|b| !b.streams.is_empty()).map(|b| b.filename.as_str());
                                            let is_mod = self
                                                .state
                                                .active_swaps
                                                .contains_key(&it.asset_package.to_ascii_lowercase())
                                                || bnk_match.map_or(false, |b| {
                                                    self.state
                                                        .active_swaps
                                                        .contains_key(&b.filename.to_ascii_lowercase())
                                                });
                                            let k = bnk_name.map(|n| format!("{}#0", n.to_ascii_lowercase()));
                                            let act = audio_picker_row(
                                                sui,
                                                self.audio_target_idx == i,
                                                30.0,
                                                &it.product,
                                                dur_txt.as_deref(),
                                                is_mod,
                                                bnk_name.is_some(),
                                                k.as_ref().map_or(false, |kk| playing_key.as_deref() == Some(kk.as_str())),
                                                k.as_ref().map_or(false, |kk| loading_key.as_deref() == Some(kk.as_str())),
                                            );
                                            match act {
                                                AudioRowAction::Select => next_target = Some(i),
                                                AudioRowAction::TogglePlay => {
                                                    if let Some(bn) = bnk_name {
                                                        play_req = Some((bn.to_string(), 0));
                                                    }
                                                }
                                                AudioRowAction::None => {}
                                            }
                                        } else {
                                            let Some(b) = self.audio_bnk_cache.get(ri) else {
                                                continue;
                                            };
                                            let dur_txt = format_bank_length_badge(b);
                                            let is_mod = self
                                                .state
                                                .active_swaps
                                                .contains_key(&b.filename.to_ascii_lowercase());
                                            let k = format!("{}#0", b.filename.to_ascii_lowercase());
                                            let act = audio_picker_row(
                                                sui,
                                                self.audio_target_idx == i,
                                                30.0,
                                                &b.label,
                                                dur_txt.as_deref(),
                                                is_mod,
                                                !b.streams.is_empty(),
                                                playing_key.as_deref() == Some(k.as_str()),
                                                loading_key.as_deref() == Some(k.as_str()),
                                            );
                                            match act {
                                                AudioRowAction::Select => next_target = Some(i),
                                                AudioRowAction::TogglePlay => {
                                                    play_req = Some((b.filename.clone(), 0));
                                                }
                                                AudioRowAction::None => {}
                                            }
                                        }
                                    }
                                });
                        });
                    });
                });
            });

            if let Some(i) = next_donor {
                self.audio_donor_idx = i;
            }
            if let Some(i) = next_target {
                self.audio_target_idx = i;
                self.audio_selected_stream_idx = None;
            }
            if let Some((bn, sidx)) = play_req {
                self.toggle_play_bnk_stream(&bn, sidx);
            }

            ui.add_space(8.0);

            // BOTTOM INSPECTOR: Stream Clips Player & Custom User Audio Injector
            well_frame().show(ui, |wui| {
                wui.set_min_width(wui.available_width());
                if let Some(ref bnk) = sel_bnk_target {
                    let mut clip_play_req: Option<usize> = None;
                    let mut choose_custom = false;
                    let mut play_custom = false;
                    let mut do_inject = false;

                    wui.columns(2, |cols| {
                        // Left: Clips inside the selected target soundbank
                        cols[0].vertical(|ui| {
                            ui.horizontal(|hui| {
                                hui.label(
                                    RichText::new(format!(
                                        "TARGET CLIPS  //  {} ({} stream{})",
                                        bnk.filename,
                                        bnk.streams.len(),
                                        if bnk.streams.len() == 1 { "" } else { "s" }
                                    ))
                                    .font(FontId::monospace(10.0))
                                    .color(TEXT_SECONDARY),
                                );
                            });
                            ui.add_space(5.0);
                            if bnk.streams.is_empty() {
                                ui.label(
                                    RichText::new("Bank is currently muted/empty. Click Reset Target above to restore clips.")
                                        .font(FontId::monospace(10.0))
                                        .color(LEMON),
                                );
                            } else {
                                ui.horizontal_wrapped(|h| {
                                    if h.add(pill_button(
                                        &format!("All Clips ({})", bnk.streams.len()),
                                        if self.audio_selected_stream_idx.is_none() { MINT } else { TEXT_PRIMARY },
                                    ))
                                    .clicked()
                                    {
                                        self.audio_selected_stream_idx = None;
                                    }
                                });
                                ui.add_space(4.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("audio_clip_streams_scroll")
                                    .max_height(88.0)
                                    .show(ui, |sui| {
                                        for (si, st) in bnk.streams.iter().enumerate() {
                                            let k = format!("{}#{}", bnk.filename.to_ascii_lowercase(), si);
                                            let is_p = self.audio_player.playing_key.as_deref() == Some(k.as_str());
                                            let is_l = self.audio_loading_preview_key.as_deref() == Some(k.as_str());
                                            let dur_s = format_duration_short(st.duration_secs);
                                            let lbl = format!("Clip #{}  ({})", si + 1, dur_s);
                                            let codec_s = if st.format_tag == 0xFFFF {
                                                "VORBIS"
                                            } else {
                                                "PCM"
                                            };
                                            match audio_picker_row(
                                                sui,
                                                self.audio_selected_stream_idx == Some(si),
                                                25.0,
                                                &lbl,
                                                Some(codec_s),
                                                false,
                                                true,
                                                is_p,
                                                is_l,
                                            ) {
                                                AudioRowAction::Select => {
                                                    self.audio_selected_stream_idx = Some(si);
                                                }
                                                AudioRowAction::TogglePlay => {
                                                    clip_play_req = Some(si);
                                                }
                                                AudioRowAction::None => {}
                                            }
                                        }
                                    });
                            }
                        });

                        // Right: Custom Sound Injector
                        cols[1].vertical(|ui| {
                            ui.label(
                                RichText::new("ADD YOUR OWN SOUND  //  .WAV · .MP3 · .OGG · .FLAC · .WEM")
                                    .font(FontId::monospace(10.0))
                                    .color(MINT),
                            );
                            ui.add_space(5.0);
                            ui.horizontal(|hui| {
                                if hui
                                    .add_enabled(!self.is_busy, pill_button("Choose Audio File...", TEXT_PRIMARY))
                                    .clicked()
                                {
                                    choose_custom = true;
                                }
                                let has_custom = self.audio_custom_wav.is_some();
                                let custom_playing =
                                    self.audio_player.playing_key.as_deref() == Some("__custom_user_audio__");
                                if has_custom
                                    && hui
                                        .add(pill_button(
                                            if custom_playing { "■ Stop" } else { "▶ Hear Mine" },
                                            if custom_playing { CORAL } else { MINT },
                                        ))
                                        .clicked()
                                {
                                    play_custom = true;
                                }
                                hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    let can_inj = !self.is_busy
                                        && !self.rl_running
                                        && self.audio_custom_path.is_some()
                                        && !bnk.streams.is_empty();
                                    let inject_lbl = match self.audio_selected_stream_idx {
                                        Some(idx) => format!("Inject Clip #{}", idx + 1),
                                        None => "Inject All Clips".into(),
                                    };
                                    if white_cta_button(rui, can_inj, &inject_lbl, 132.0) {
                                        do_inject = true;
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            if !self.audio_custom_label.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "Loaded: {}  ({})  ->  replaces {} in {}",
                                        self.audio_custom_label,
                                        format_duration_short(self.audio_custom_duration),
                                        match self.audio_selected_stream_idx {
                                            Some(idx) => format!("Clip #{}", idx + 1),
                                            None => format!("all {} stream(s)", bnk.streams.len()),
                                        },
                                        bnk.filename
                                    ))
                                    .font(FontId::monospace(10.0))
                                    .color(TEXT_SECONDARY),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Pick any custom audio file to preview its length, listen to it, and inject it into Rocket League with automatic vanilla backup.")
                                        .font(FontId::monospace(9.8))
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    });

                    if let Some(si) = clip_play_req {
                        self.toggle_play_bnk_stream(&bnk.filename, si);
                    }
                    if choose_custom {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Audio Files", &["wav", "mp3", "ogg", "flac", "wem"])
                            .pick_file()
                        {
                            let name = p
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("custom")
                                .to_string();
                            self.spawn_op_with_repaint(move |tx| {
                                let res = decode_user_audio_file(&p).map(|(pcm, _)| {
                                    let wav = build_standard_pcm_wav(
                                        pcm.sample_rate,
                                        pcm.channels,
                                        &pcm.samples_i16,
                                    );
                                    (wav, pcm.duration_secs)
                                });
                                let _ = tx.send(WorkerEvent::CustomAudioLoaded {
                                    path: p,
                                    name,
                                    res,
                                });
                            });
                        }
                    }
                    if play_custom {
                        self.toggle_play_custom_sound();
                    }
                    if do_inject {
                        if let Some(custom_p) = self.audio_custom_path.clone() {
                            self.audio_player.stop();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let bnk_file = bnk.filename.clone();
                            let bnk_lbl = bnk.label.clone();
                            let custom_lbl = self.audio_custom_label.clone();
                            let stream_idx = self.audio_selected_stream_idx;
                            self.spawn_op_with_repaint(move |tx| {
                                match inject_custom_sound_into_bnk(
                                    &cdir,
                                    &bnk_file,
                                    &custom_p,
                                    stream_idx,
                                ) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: bnk_file,
                                            donor_desc: format!("Custom: {}", custom_lbl),
                                            target_desc: bnk_lbl,
                                            kind: "AUDIO".into(),
                                            slot: slot_name.into(),
                                            ..Default::default()
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: false,
                                            message: e,
                                            swapped_pkgs: vec![],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
                                        });
                                    }
                                }
                            });
                        }
                    }
                } else {
                    wui.label(
                        RichText::new("No direct .bnk soundbank matched for this item (Player Anthems stream via external packages; Boosts, Goal Explosions, Announcers, Crowd & UI support live preview and custom sound injection).")
                            .font(FontId::monospace(9.8))
                            .color(TEXT_MUTED),
                    );
                }
            });
        });
    }
}
