//! Independent Audio Swapper tab: zero-lag cached lists, durations, stereo/48kHz WAV preview, and Custom Sound injector.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AudioRowAction {
    None,
    Select,
    TogglePlay,
}

fn friendly_audio_group(code: &str) -> &str {
    match code {
        "BOOST" => "Boost",
        "GOAL" => "Goal",
        "ANNOUNCER" => "Announcer",
        "CROWD_UI" => "Crowd & UI",
        "GAMEPLAY" => "Gameplay",
        "CAR" => "Car",
        "BALL" => "Ball",
        "DEMO" => "Demo",
        "MATCH" => "Match",
        "UI" => "UI",
        other => other,
    }
}

fn audio_clip_title(ui: &mut egui::Ui, title: &str, actions_width: f32) {
    let width = (ui.available_width() - actions_width).max(40.0);
    ui.allocate_ui_with_layout(Vec2::new(width, CTRL_H), Layout::left_to_right(Align::Center), |ui| {
        ui.add(egui::Label::new(RichText::new(title).font(font_md()).color(TEXT_PRIMARY).strong())
            .truncate()).on_hover_text(title);
    });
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
    let mut title_truncated = false;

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
                with_alpha(MINT, 36)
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
                font_xs(),
                if is_playing || hover_play {
                    MINT
                } else {
                    TEXT_PRIMARY
                },
            );
        }

        let left_x = if has_play {
            play_rect.right() + 7.0
        } else {
            rect.left() + 8.0
        };
        let mut right_x = rect.right() - 7.0;

        if is_mod {
            let g = ui
                .painter()
                .layout_no_wrap("Custom".to_string(), font_xs(), MINT);
            let gw = g.size().x;
            ui.painter().galley(
                egui::pos2(right_x - gw, rect.center().y - g.size().y * 0.5),
                g,
                MINT,
            );
            right_x -= gw + 8.0;
        }
        if let Some(d_txt) = duration_text {
            let d_col = if is_playing { MINT } else { TEXT_MUTED };
            let g = ui
                .painter()
                .layout_no_wrap(d_txt.to_string(), font_xs(), d_col);
            let gw = g.size().x;
            ui.painter().galley(
                egui::pos2(right_x - gw, rect.center().y - g.size().y * 0.5),
                g,
                d_col,
            );
            right_x -= gw + 8.0;
        }

        let title_w = (right_x - left_x).max(36.0);
        let title_nat_w = ui
            .painter()
            .layout_no_wrap(title.to_string(), font_md(), TEXT_PRIMARY)
            .size()
            .x;
        title_truncated = title_nat_w > title_w + 1.0;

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
                    .font(font_md())
                    .color(if selected { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            )
            .truncate()
            .selectable(false),
        );
    }

    if resp.hovered() && !hover_play && title_truncated {
        resp.clone().on_hover_text(title);
    }

    if resp.clicked() {
        crate::ui_sound::play_ui_click();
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
        return Some("Muted".into());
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
        if self.audio_bnk_cache_key == want_key || self.audio_bnk_scanning || !self.cooked_dir_exists {
            return;
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        self.audio_bnk_scanning = true;
        self.audio_bnk_scan_gen = self.audio_bnk_scan_gen.wrapping_add(1);
        let gen = self.audio_bnk_scan_gen;
        let rev = self.swaps_revision;
        let dir_str = self.cooked_dir.clone();
        self.spawn_background(BackgroundJob::AudioIndex(gen), move |tx| {
            let banks = scan_all_bnk_summaries(&cdir);
            let _ = tx.send(WorkerEvent::AudioBnkIndexReady {
                gen,
                cooked_dir: dir_str,
                revision: rev,
                banks,
            });
        });
    }

    fn ensure_gameplay_sfx_cached(&mut self) {
        let want_key = (self.cooked_dir.clone(), self.swaps_revision);
        if self.gameplay_sfx_cache_key == want_key
            || self.gameplay_sfx_scanning
            || !self.cooked_dir_exists
        {
            return;
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        self.gameplay_sfx_scanning = true;
        self.gameplay_sfx_scan_gen = self.gameplay_sfx_scan_gen.wrapping_add(1);
        let gen = self.gameplay_sfx_scan_gen;
        let rev = self.swaps_revision;
        let dir_str = self.cooked_dir.clone();
        self.spawn_background(BackgroundJob::GameSounds(gen), move |tx| {
            let entries = scan_gameplay_sfx_catalog(&cdir);
            let _ = tx.send(WorkerEvent::GameplaySfxCatalogReady {
                gen,
                cooked_dir: dir_str,
                revision: rev,
                entries,
            });
        });
    }

    fn ensure_saved_custom_audio_cached(&mut self) {
        if self
            .saved_custom_audio_at
            .map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3))
        {
            self.saved_custom_audio_cache = list_saved_custom_audio();
            self.saved_custom_audio_at = Some(std::time::Instant::now());
        }
    }

    pub(crate) fn rebuild_audio_item_bnk_map(&mut self) {
        self.audio_item_bnk_map.clear();
        if self.audio_bnk_cache.is_empty() {
            return;
        }
        let mut by_filename_low: HashMap<String, usize> =
            HashMap::with_capacity(self.audio_bnk_cache.len());
        for (i, b) in self.audio_bnk_cache.iter().enumerate() {
            by_filename_low.insert(b.filename.to_ascii_lowercase(), i);
        }
        for slot_name in ["Rocket Boost", "Goal Explosion"] {
            if let Some(items) = self.items_by_slot.get(slot_name) {
                for it in items {
                    if let Some(hit) = match_catalog_item_to_bnk(it, slot_name, &self.audio_bnk_cache) {
                        if let Some(&idx) = by_filename_low.get(&hit.filename.to_ascii_lowercase()) {
                            self.audio_item_bnk_map.insert(it.asset_package.clone(), idx);
                            continue;
                        }
                    }
                    let k = it.asset_package.to_ascii_lowercase();
                    if let Some(Some(bnk_nm)) = self.audio_pkg_bnk_cache.get(&k) {
                        if let Some(&idx) = by_filename_low.get(&bnk_nm.to_ascii_lowercase()) {
                            self.audio_item_bnk_map.insert(it.asset_package.clone(), idx);
                        }
                    }
                }
            }
        }
    }

    fn lookup_cached_bnk_for_item<'a>(&'a self, it: &CatalogItem) -> Option<&'a BnkBankSummary> {
        if let Some(&idx) = self.audio_item_bnk_map.get(&it.asset_package) {
            return self.audio_bnk_cache.get(idx);
        }
        let k = it.asset_package.to_ascii_lowercase();
        if let Some(Some(bnk_nm)) = self.audio_pkg_bnk_cache.get(&k) {
            return self
                .audio_bnk_cache
                .iter()
                .find(|b| b.filename.eq_ignore_ascii_case(bnk_nm));
        }
        None
    }

    fn queue_resolve_pkg_bnk(&mut self, pkg_name: &str) {
        if pkg_name.is_empty() || !self.cooked_dir_exists {
            return;
        }
        let key = pkg_name.to_ascii_lowercase();
        if self.audio_pkg_bnk_cache.contains_key(&key)
            || self.audio_pkg_resolving.contains(&key)
            || self.audio_pkg_resolving.len() >= 4
        {
            return;
        }
        self.audio_pkg_resolving.insert(key.clone());
        let cdir = PathBuf::from(&self.cooked_dir);
        let pkg = pkg_name.to_string();
        let gen = self.cooked_dir_gen;
        self.spawn_background(BackgroundJob::AudioBank(gen, key.clone()), move |tx| {
            let bnk_name = resolve_upk_primary_bnk_filename(&cdir, &pkg);
            let _ = tx.send(WorkerEvent::AudioPkgBnkResolved {
                gen,
                pkg_key: key,
                bnk_name,
            });
        });
    }

    fn toggle_play_preview(
        &mut self,
        bnk_filename: Option<&str>,
        upk_pkg: Option<&str>,
        stream_idx: usize,
    ) {
        let key = if let Some(b) = bnk_filename.filter(|s| !s.is_empty()) {
            format!("{}#{}", b.to_ascii_lowercase(), stream_idx)
        } else if let Some(u) = upk_pkg.filter(|s| !s.is_empty()) {
            format!("upk:{}#{}", u.to_ascii_lowercase(), stream_idx)
        } else {
            return;
        };
        let alt_bnk_key = if bnk_filename.filter(|s| !s.is_empty()).is_none() {
            upk_pkg
                .filter(|s| !s.is_empty())
                .and_then(|u| self.audio_pkg_bnk_cache.get(&u.to_ascii_lowercase()))
                .and_then(|opt| opt.as_deref())
                .map(|b| format!("{}#{}", b.to_ascii_lowercase(), stream_idx))
        } else {
            None
        };
        let is_playing_this = self.audio_player.playing_key.as_deref() == Some(key.as_str())
            || alt_bnk_key
                .as_deref()
                .is_some_and(|ak| self.audio_player.playing_key.as_deref() == Some(ak));
        if is_playing_this {
            self.stop_audio_preview();
            return;
        }
        let is_loading_this = self.audio_loading_preview_key.as_deref() == Some(key.as_str())
            || alt_bnk_key
                .as_deref()
                .is_some_and(|ak| self.audio_loading_preview_key.as_deref() == Some(ak));
        if is_loading_this {
            self.stop_audio_preview();
            return;
        }
        self.stop_audio_preview();
        let req_gen = self.audio_preview_gen;
        self.audio_loading_preview_key = Some(key.clone());
        let cdir = PathBuf::from(&self.cooked_dir);
        let bnk_owned = bnk_filename.map(|s| s.to_string());
        let upk_owned = upk_pkg.map(|s| s.to_string());
        self.spawn_background(BackgroundJob::AudioPreview(req_gen), move |tx| {
            let res = extract_and_decode_item_or_bnk_preview(
                &cdir,
                bnk_owned.as_deref(),
                upk_owned.as_deref(),
                stream_idx,
            )
            .map(|(wav, dur, resolved_bnk)| {
                let pair = upk_owned.map(|u| (u.to_ascii_lowercase(), resolved_bnk));
                (wav, dur, pair)
            });
            let _ = tx.send(WorkerEvent::AudioPreviewReady {
                gen: req_gen,
                key,
                stream_idx,
                res,
            });
        });
    }

    fn toggle_play_custom_sound(&mut self) {
        let key = "__custom_user_audio__";
        if self.audio_player.playing_key.as_deref() == Some(key) {
            self.stop_audio_preview();
            return;
        }
        self.stop_audio_preview();
        if let Some(wav) = self.audio_custom_wav.clone() {
            let dur = self.audio_custom_duration;
            if let Err(e) = self.audio_player.play_wav(key.to_string(), wav, dur) {
                self.status_is_error = true;
                self.status_text = e;
            }
        }
    }

    fn load_custom_audio_async(&mut self, src_path: PathBuf) {
        self.custom_audio_load_gen = self.custom_audio_load_gen.wrapping_add(1);
        let gen = self.custom_audio_load_gen;
        self.spawn_background(BackgroundJob::CustomSound(gen), move |tx| {
            let mut saved_path = src_path;
            let res = decode_user_audio_file(&saved_path).and_then(|(pcm, _)| {
                saved_path = save_custom_audio_to_library(&saved_path)?;
                let wav = build_playable_stereo_wav(&pcm);
                let dur = pcm.duration_secs;
                Ok((pcm, wav, dur))
            });
            let name = saved_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let _ = tx.send(WorkerEvent::CustomAudioLoaded {
                gen,
                path: saved_path,
                name,
                res,
            });
        });
    }

    fn render_audio_category_bar(
        &mut self,
        ui: &mut egui::Ui,
        cat_slots: &[(&str, &str, u8)],
        mode: u8,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (idx, &(lbl, _, _)) in cat_slots.iter().enumerate() {
                if segmented_btn(ui, self.audio_cat_idx == idx, lbl) {
                    self.audio_cat_idx = idx;
                    self.audio_donor_idx = 0;
                    self.audio_target_idx = 0;
                    self.audio_selected_stream_idx = None;
                    self.audio_donor_search.clear();
                    self.audio_target_search.clear();
                }
            }
            if self.audio_cat_idx == 0 {
                ui.add_space(4.0);
                if ui
                    .add(pill_button("Alpha Boost", LEMON))
                    .on_hover_text("Filter donor list to Alpha Boost (Gold Rush)")
                    .clicked()
                {
                    self.audio_donor_search = "Gold Rush".into();
                    self.audio_donor_idx = 0;
                }
            } else if mode == 2 {
                ui.add_space(4.0);
                if ui
                    .add(pill_button("Neo Tokyo", LEMON))
                    .on_hover_text("Filter donor list to the Japanese Neo Tokyo announcer")
                    .clicked()
                {
                    self.audio_donor_search = "NeoTokyo".into();
                    self.audio_donor_idx = 0;
                }
            }
            if self.audio_player.playing_key.is_some() {
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    if rui.add(pill_button("■ Stop", CORAL)).clicked() {
                        self.stop_audio_preview();
                    }
                });
            }
        });
    }

    fn render_custom_audio_mode(
        &mut self,
        ui: &mut egui::Ui,
        cat_slots: &[(&str, &str, u8)],
    ) {
        self.ensure_saved_custom_audio_cached();
        let t_q = self.audio_target_search.trim().to_lowercase();
        let f_cat = self.audio_custom_filter_cat;
        let bnk_len = self.audio_bnk_cache.len();
        let want_t_key = (100 + f_cat, t_q.clone(), self.swaps_revision, bnk_len);
        if self.audio_target_cache_key != want_t_key {
            self.audio_cached_targets = self
                .audio_bnk_cache
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    !b.streams.is_empty()
                        && match f_cat {
                            1 => b.category == "BOOST",
                            2 => b.category == "GOAL",
                            3 => b.category == "ANNOUNCER",
                            4 => b.category == "CROWD_UI",
                            5 => b.category == "GAMEPLAY",
                            _ => matches!(
                                b.category,
                                "BOOST" | "GOAL" | "ANNOUNCER" | "CROWD_UI" | "GAMEPLAY"
                            ),
                        }
                        && (t_q.is_empty()
                            || contains_case_insensitive_low(&b.label, &t_q)
                            || contains_case_insensitive_low(&b.filename, &t_q))
                })
                .map(|(i, _)| i)
                .collect();
            self.audio_target_cache_key = want_t_key;
            self.audio_selected_stream_idx = None;
        }
        if self.audio_target_idx >= self.audio_cached_targets.len() {
            self.audio_target_idx = 0;
        }
        let sel_bnk_target = self
            .audio_cached_targets
            .get(self.audio_target_idx)
            .and_then(|&ri| self.audio_bnk_cache.get(ri))
            .cloned();
        if let Some(ref b) = sel_bnk_target {
            if self
                .audio_selected_stream_idx
                .map_or(false, |idx| idx >= b.streams.len())
            {
                self.audio_selected_stream_idx = None;
            }
        }

        // Header
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Audio")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if self.audio_bnk_scanning {
                ui.add_space(6.0);
                ui.label(RichText::new("Scanning sounds...").font(font_xs()).color(TEXT_MUTED));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_inj = !self.is_busy
                    && !self.rl_running
                    && self.audio_custom_path.is_some()
                    && sel_bnk_target.as_ref().map_or(false, |b| !b.streams.is_empty());
                let disabled_tip = if self.rl_running {
                    Some("Close Rocket League before applying audio")
                } else if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if self.audio_custom_path.is_none() {
                    Some("Choose a custom audio file first")
                } else {
                    Some("Select a target game sound first")
                };
                let inj_lbl = match self.audio_selected_stream_idx {
                    Some(idx) => format!("Apply to Clip #{}", idx + 1),
                    None => "Apply Custom Sound".into(),
                };
                if primary_cta_btn(rui, can_inj, &inj_lbl, 148.0, disabled_tip) {
                    if let (Some(custom_p), Some(bnk)) =
                        (self.audio_custom_path.clone(), sel_bnk_target.clone())
                    {
                        self.stop_audio_preview();
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        let custom_lbl = self.audio_custom_label.clone();
                        let stream_idx = self.audio_selected_stream_idx;
                        let slot_lbl = bnk.category;
                        let edits_cl = self.audio_custom_edits;
                        self.spawn_op_with_repaint(move |tx| {
                            match inject_custom_sound_into_bnk_with_edits(
                                &cdir,
                                &bnk.filename,
                                &custom_p,
                                stream_idx,
                                Some(&edits_cl),
                            ) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: bnk.filename.clone(),
                                        donor_desc: format!("Custom: {}", custom_lbl),
                                        target_desc: bnk.label.clone(),
                                        kind: "AUDIO".into(),
                                        slot: slot_lbl.into(),
                                        ..Default::default()
                                    };
                                    let mut sd = StudioStateDelta::default();
                                    sd.custom_audio_add.push(ActiveCustomAudioEntry {
                                        target_bnk: bnk.filename,
                                        target_desc: bnk.label,
                                        category: slot_lbl.into(),
                                        source_file: custom_p.to_string_lossy().to_string(),
                                        display_name: custom_lbl,
                                        stream_index: stream_idx,
                                        target_wem_ids: Vec::new(),
                                        edits: edits_cl,
                                        muted: false,
                                    });
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: msg,
                                        swapped_pkgs: vec![rec],
                                        cleared_pkgs: vec![],
                                        studio_delta: Some(Box::new(sd)),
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
                    if self.is_pkg_swapped(&t.filename)
                        && rui
                            .add_enabled(!self.is_busy && !self.rl_running, header_button("Reset", CORAL))
                            .clicked()
                    {
                        self.stop_audio_preview();
                        let tf = t.filename.clone();
                        let tl = t.label.clone();
                        self.restore_target_pkg(&tf, &tl);
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.render_audio_category_bar(ui, cat_slots, 4);
            ui.add_space(8.0);

            let mut play_req: Option<(String, usize)> = None;
            let mut next_target: Option<usize> = None;
            let mut pick_custom = false;
            let mut pick_saved: Option<PathBuf> = None;
            let mut play_custom = false;
            let mut open_cutter = false;
            let mut clear_target_search = false;
            let targets_snap = self.audio_cached_targets.clone();
            let playing_key = self.audio_player.playing_key.clone();
            let loading_key = self.audio_loading_preview_key.clone();
            let has_target_search = !self.audio_target_search.trim().is_empty() || self.audio_custom_filter_cat != 0;
            ui.columns(2, |cols| {
                // LEFT: Target Game Sound Picker (natural left-to-right flow matching Gameplay SFX)
                cols[0].vertical(|ui| {
                    ui.label(
                        RichText::new("Target Sound")
                            .font(font_md())
                            .color(TEXT_PRIMARY)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|hui| {
                        for (fid, flbl) in [
                            (0usize, "All"),
                            (1, "Boost"),
                            (2, "Goal"),
                            (3, "Announcer"),
                            (4, "Crowd & UI"),
                            (5, "Gameplay"),
                        ] {
                            if segmented_btn(hui, self.audio_custom_filter_cat == fid, flbl) {
                                self.audio_custom_filter_cat = fid;
                                self.audio_target_idx = 0;
                                self.audio_selected_stream_idx = None;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    search_line(ui, &mut self.audio_target_search, "Search target sound...");
                    ui.add_space(6.0);
                    // The category buttons can wrap to two rows on compact windows.
                    let list_h = (ui.available_height() - list_frame().inner_margin.sum().y).max(90.0);
                    list_frame().show(ui, |lui| {
                        if targets_snap.is_empty() {
                            lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                            if self.audio_bnk_scanning {
                                paint_empty_preview(
                                    lui,
                                    Vec2::new(lui.available_width(), list_h),
                                    "Scanning Game Audio...",
                                    "Indexing sound banks",
                                );
                            } else if paint_empty_with_action(
                                lui,
                                Vec2::new(lui.available_width(), list_h),
                                if has_target_search { "No Matching Sounds" } else { "No Sounds Found" },
                                if has_target_search { "Try another filter or search term" } else { "Check the selected game folder" },
                                if has_target_search { Some("Clear Filters") } else { None },
                            ) {
                                clear_target_search = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("custom_bnk_target_scroll")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(lui, 30.0, targets_snap.len(), |sui, range| {
                                    for i in range {
                                        let ri = targets_snap[i];
                                        let Some(b) = self.audio_bnk_cache.get(ri) else {
                                            continue;
                                        };
                                        let dur_txt = format_bank_length_badge(b);
                                        let is_mod = self.is_pkg_swapped(&b.filename);
                                        let k = format!("{}#0", b.filename.to_ascii_lowercase());
                                        let title = format!(
                                            "{} · {}",
                                            friendly_audio_group(b.category),
                                            b.label
                                        );
                                        match audio_picker_row(
                                            sui,
                                            self.audio_target_idx == i,
                                            30.0,
                                            &title,
                                            dur_txt.as_deref(),
                                            is_mod,
                                            true,
                                            playing_key.as_deref() == Some(k.as_str()),
                                            loading_key.as_deref() == Some(k.as_str()),
                                        ) {
                                            AudioRowAction::Select => next_target = Some(i),
                                            AudioRowAction::TogglePlay => {
                                                play_req = Some((b.filename.clone(), 0));
                                            }
                                            AudioRowAction::None => {}
                                        }
                                    }
                                });
                        }
                    });
                });

                // RIGHT: Custom File Loader (top) + Target Clips (bottom)
                cols[1].vertical(|ui| {
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        wui.label(
                            RichText::new("Custom Audio File")
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        wui.add_space(6.0);
                        wui.horizontal_wrapped(|hui| {
                            if hui
                                .add_enabled(!self.is_busy, pill_button("Choose File", TEXT_PRIMARY))
                                .clicked()
                            {
                                pick_custom = true;
                            }
                            if !self.saved_custom_audio_cache.is_empty() {
                                egui::ComboBox::from_id_salt("saved_custom_audio_dd")
                                    .selected_text(RichText::new("Saved").font(font_sm()).color(TEXT_SECONDARY))
                                    .width(124.0)
                                    .show_ui(hui, |dui| {
                                        dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                        for (nm, p) in &self.saved_custom_audio_cache {
                                            if dui.selectable_label(false, nm).clicked() {
                                                pick_saved = Some(p.clone());
                                            }
                                        }
                                    });
                            }
                            let is_p = playing_key.as_deref() == Some("__custom_user_audio__");
                            if self.audio_custom_wav.is_some()
                                && hui
                                    .add(pill_button(
                                        if is_p { "■ Stop" } else { "▶ Play" },
                                        if is_p { CORAL } else { MINT },
                                    ))
                                    .clicked()
                            {
                                play_custom = true;
                            }
                            if self.audio_custom_pcm.is_some()
                                && hui
                                    .add(pill_button("Trim", TEXT_PRIMARY))
                                    .on_hover_text("Open waveform trimmer")
                                    .clicked()
                            {
                                open_cutter = true;
                            }
                        });
                        wui.add_space(6.0);
                        if !self.audio_custom_label.is_empty() {
                            wui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} ({})",
                                        self.audio_custom_label,
                                        format_duration_short(self.audio_custom_duration)
                                    ))
                                    .font(font_sm())
                                    .color(TEXT_PRIMARY),
                                )
                                .truncate(),
                            );
                            let mut reset_cut = false;
                            if let Some(raw_pcm) = self.audio_custom_pcm.as_ref() {
                                let raw_dur = raw_pcm.duration_secs.max(0.05);
                                let edited = !self.audio_custom_edits.is_identity(raw_dur);
                                if edited {
                                    wui.add_space(4.0);
                                    wui.horizontal_wrapped(|hui| {
                                        hui.label(
                                            RichText::new(format!(
                                                "Trim: {:.2}s–{:.2}s · {:+.1} dB · Fade {:.2}s",
                                                self.audio_custom_edits.trim_start_secs,
                                                self.audio_custom_edits.trim_end_secs,
                                                self.audio_custom_edits.gain_db,
                                                self.audio_custom_edits.fade_out_secs
                                            ))
                                            .font(font_xs())
                                            .color(MINT),
                                        );
                                        if hui.add(pill_button("Reset Trim", TEXT_MUTED)).clicked() {
                                            reset_cut = true;
                                        }
                                    });
                                }
                            }
                            if reset_cut {
                                if self.audio_player.playing_key.as_deref()
                                    == Some("__custom_user_audio__")
                                {
                                    self.stop_audio_preview();
                                }
                                if let Some(ref raw_pcm) = self.audio_custom_pcm {
                                    let raw_dur = raw_pcm.duration_secs.max(0.05);
                                    self.audio_custom_edits = CustomAudioEditParams {
                                        trim_start_secs: 0.0,
                                        trim_end_secs: raw_dur,
                                        gain_db: 0.0,
                                        fade_out_secs: 0.0,
                                    };
                                    let proc_pcm =
                                        process_pcm_with_edits(raw_pcm, &self.audio_custom_edits);
                                    self.audio_custom_duration = proc_pcm.duration_secs;
                                    self.audio_custom_wav =
                                        Some(build_playable_stereo_wav(&proc_pcm));
                                }
                            }
                        } else {
                            wui.label(
                                RichText::new("Drop or pick a WAV, MP3, OGG, or FLAC clip.")
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                            );
                        }
                    });

                    ui.add_space(8.0);
                    if let Some(ref bnk) = sel_bnk_target {
                        well_frame().show(ui, |wui| {
                            wui.set_min_width(wui.available_width());
                            wui.horizontal(|hui| {
                                audio_clip_title(hui, &format!("Clips in {}", bnk.label), 100.0);
                                hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if segmented_btn(
                                        rui,
                                        self.audio_selected_stream_idx.is_none(),
                                        &format!("All ({})", bnk.streams.len()),
                                    ) {
                                        self.audio_selected_stream_idx = None;
                                    }
                                });
                            });
                            wui.add_space(6.0);
                            let clips_h = wui.available_height().max(60.0);
                            egui::ScrollArea::vertical()
                                .id_salt("custom_target_clips_scroll")
                                .max_height(clips_h)
                                .auto_shrink([false, false])
                                .show(wui, |sui| {
                                    for (si, st) in bnk.streams.iter().enumerate() {
                                        let k =
                                            format!("{}#{}", bnk.filename.to_ascii_lowercase(), si);
                                        let is_p = playing_key.as_deref() == Some(k.as_str());
                                        let is_l = loading_key.as_deref() == Some(k.as_str());
                                        let lbl = format!("Clip #{}", si + 1);
                                        let dur_s = format_duration_short(st.duration_secs);
                                        match audio_picker_row(
                                            sui,
                                            self.audio_selected_stream_idx == Some(si),
                                            26.0,
                                            &lbl,
                                            Some(&dur_s),
                                            false,
                                            true,
                                            is_p,
                                            is_l,
                                        ) {
                                            AudioRowAction::Select => {
                                                self.audio_selected_stream_idx = Some(si);
                                            }
                                            AudioRowAction::TogglePlay => {
                                                play_req = Some((bnk.filename.clone(), si));
                                            }
                                            AudioRowAction::None => {}
                                        }
                                    }
                                });
                        });
                    }
                });
            });

            if clear_target_search {
                self.audio_target_search.clear();
                self.audio_custom_filter_cat = 0;
            }
            if let Some(i) = next_target {
                self.audio_target_idx = i;
                self.audio_selected_stream_idx = None;
            }
            if let Some((bn, si)) = play_req {
                self.toggle_play_preview(Some(&bn), None, si);
            }
            if pick_custom {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Audio Files", &["wav", "mp3", "ogg", "flac", "wem"])
                    .pick_file()
                {
                    self.load_custom_audio_async(p);
                }
            } else if let Some(p) = pick_saved {
                self.load_custom_audio_async(p);
            }
            if play_custom {
                self.toggle_play_custom_sound();
            }
            if open_cutter {
                self.open_audio_trim_modal_from_current();
            }
        });
    }

    fn render_gameplay_sfx_mode(
        &mut self,
        ui: &mut egui::Ui,
        cat_slots: &[(&str, &str, u8)],
    ) {
        self.ensure_gameplay_sfx_cached();
        self.ensure_saved_custom_audio_cached();

        let q = self.gameplay_sfx_search.trim().to_lowercase();
        let gf = self.gameplay_sfx_group_filter;
        let want_group = match gf {
            1 => Some("CAR"),
            2 => Some("BALL"),
            3 => Some("DEMO"),
            4 => Some("BOOST"),
            5 => Some("MATCH"),
            6 => Some("UI"),
            _ => None,
        };
        let filtered: Vec<usize> = self
            .gameplay_sfx_cache
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                want_group.map_or(true, |g| e.group == g)
                    && (q.is_empty()
                        || contains_case_insensitive_low(&e.label, &q)
                        || e.bnk_filename.to_ascii_lowercase().contains(&q)
                        || e.group.to_ascii_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();

        if self.gameplay_sfx_selected_idx >= filtered.len() {
            self.gameplay_sfx_selected_idx = 0;
            self.gameplay_sfx_selected_var_idx = None;
        }
        let sel_entry = filtered
            .get(self.gameplay_sfx_selected_idx)
            .and_then(|&ri| self.gameplay_sfx_cache.get(ri))
            .cloned();
        if let Some(ref entry) = sel_entry {
            if self
                .gameplay_sfx_selected_var_idx
                .map_or(false, |vi| vi >= entry.wem_ids.len())
            {
                self.gameplay_sfx_selected_var_idx = None;
            }
        } else {
            self.gameplay_sfx_selected_var_idx = None;
        }

        // Top Header Bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Audio")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if self.gameplay_sfx_scanning {
                ui.add_space(6.0);
                ui.label(RichText::new("Scanning gameplay sounds...").font(font_xs()).color(TEXT_MUTED));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_act = !self.is_busy && !self.rl_running && sel_entry.is_some();
                let can_inj = can_act && self.audio_custom_path.is_some();
                let disabled_tip = if self.rl_running {
                    Some("Close Rocket League before applying audio")
                } else if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if sel_entry.is_none() {
                    Some("Select a gameplay sound event first")
                } else {
                    Some("Choose a custom audio file first")
                };
                let inj_lbl = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                    format!("Apply to Clip #{}", vi + 1)
                } else {
                    "Apply Sound".into()
                };
                if primary_cta_btn(rui, can_inj, &inj_lbl, 124.0, disabled_tip) {
                    if let (Some(custom_p), Some(entry)) =
                        (self.audio_custom_path.clone(), sel_entry.clone())
                    {
                        let wems: Vec<u32> = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                            entry.wem_ids.get(vi).copied().into_iter().collect()
                        } else {
                            entry.wem_ids.clone()
                        };
                        if !wems.is_empty() {
                            self.stop_audio_preview();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let custom_lbl = self.audio_custom_label.clone();
                            let edits_cl = self.audio_custom_edits;
                            self.spawn_op_with_repaint(move |tx| {
                                match inject_custom_sound_into_bnk_wems(
                                    &cdir,
                                    &entry.bnk_filename,
                                    &custom_p,
                                    &wems,
                                    Some(&edits_cl),
                                ) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: entry.bnk_filename.clone(),
                                            donor_desc: format!("Custom: {}", custom_lbl),
                                            target_desc: format!("Gameplay: {}", entry.label),
                                            kind: "AUDIO".into(),
                                            slot: "GAMEPLAY".into(),
                                            ..Default::default()
                                        };
                                        let mut sd = StudioStateDelta::default();
                                        sd.custom_audio_add.push(ActiveCustomAudioEntry {
                                            target_bnk: entry.bnk_filename,
                                            target_desc: format!("Gameplay: {}", entry.label),
                                            category: "GAMEPLAY".into(),
                                            source_file: custom_p.to_string_lossy().to_string(),
                                            display_name: custom_lbl,
                                            stream_index: None,
                                            target_wem_ids: wems,
                                            edits: edits_cl,
                                            muted: false,
                                        });
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: Some(Box::new(sd)),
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
                }
                let mute_lbl = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                    format!("Mute Clip #{}", vi + 1)
                } else {
                    "Mute".into()
                };
                if rui
                    .add_enabled(can_act, header_button(&mute_lbl, LEMON))
                    .on_hover_text("Silence this gameplay sound without affecting other sounds")
                    .clicked()
                {
                    if let Some(entry) = sel_entry.clone() {
                        let wems: Vec<u32> = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                            entry.wem_ids.get(vi).copied().into_iter().collect()
                        } else {
                            entry.wem_ids.clone()
                        };
                        if !wems.is_empty() {
                            self.stop_audio_preview();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| {
                                match mute_bnk_wems(&cdir, &entry.bnk_filename, &wems) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: entry.bnk_filename.clone(),
                                            donor_desc: format!("Muted: {}", entry.label),
                                            target_desc: format!("Gameplay: {}", entry.label),
                                            kind: "AUDIO".into(),
                                            slot: "GAMEPLAY".into(),
                                            ..Default::default()
                                        };
                                        let mut sd = StudioStateDelta {
                                            force_refresh_swaps: true,
                                            ..Default::default()
                                        };
                                        sd.custom_audio_add.push(ActiveCustomAudioEntry {
                                            target_bnk: entry.bnk_filename,
                                            target_desc: format!("Gameplay: {}", entry.label),
                                            category: "GAMEPLAY".into(),
                                            source_file: String::new(),
                                            display_name: format!("Muted: {}", entry.label),
                                            stream_index: None,
                                            target_wem_ids: wems,
                                            edits: CustomAudioEditParams::default(),
                                            muted: true,
                                        });
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: Some(Box::new(sd)),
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
                }
                if let Some(ref entry) = sel_entry {
                    let reset_lbl = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                        format!("Reset Clip #{}", vi + 1)
                    } else {
                        "Reset".into()
                    };
                    if entry.is_modified
                        && rui
                            .add_enabled(!self.is_busy && !self.rl_running, header_button(&reset_lbl, CORAL))
                            .on_hover_text("Restore this gameplay sound while keeping other edited sounds")
                            .clicked()
                    {
                        let wems: Vec<u32> = if let Some(vi) = self.gameplay_sfx_selected_var_idx {
                            entry.wem_ids.get(vi).copied().into_iter().collect()
                        } else {
                            entry.wem_ids.clone()
                        };
                        if !wems.is_empty() {
                            self.stop_audio_preview();
                            let bnk_f = entry.bnk_filename.clone();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| {
                                match restore_bnk_wems_from_pristine(&cdir, &bnk_f, &wems) {
                                    Ok((msg, full_bank_restored)) => {
                                        let cleared = if full_bank_restored {
                                            vec![bnk_f.clone()]
                                        } else {
                                            vec![]
                                        };
                                        let sd = StudioStateDelta {
                                            custom_audio_remove: vec![(bnk_f, wems)],
                                            force_refresh_swaps: true,
                                            ..Default::default()
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![],
                                            cleared_pkgs: cleared,
                                            studio_delta: Some(Box::new(sd)),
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
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.render_audio_category_bar(ui, cat_slots, 5);
            ui.add_space(8.0);

            let mut next_event_idx: Option<usize> = None;
            let mut play_req: Option<(String, usize)> = None;
            let mut pick_custom = false;
            let mut pick_saved: Option<PathBuf> = None;
            let mut play_custom = false;
            let mut open_cutter = false;
            let mut restore_full_bank: Option<String> = None;
            let mut clear_gameplay_filters = false;
            let playing_key = self.audio_player.playing_key.clone();
            let loading_key = self.audio_loading_preview_key.clone();
            let has_gameplay_filter = !self.gameplay_sfx_search.trim().is_empty()
                || self.gameplay_sfx_group_filter != 0;

            ui.columns(2, |cols| {
                // LEFT COLUMN: Gameplay SFX Event List
                cols[0].vertical(|ui| {
                    ui.horizontal_wrapped(|hui| {
                        for (fid, flbl) in [
                            (0usize, "All"),
                            (1, "Car"),
                            (2, "Ball"),
                            (3, "Demo"),
                            (4, "Boost"),
                            (5, "Match"),
                            (6, "UI"),
                        ] {
                            if segmented_btn(hui, self.gameplay_sfx_group_filter == fid, flbl) {
                                self.gameplay_sfx_group_filter = fid;
                                self.gameplay_sfx_selected_idx = 0;
                                self.gameplay_sfx_selected_var_idx = None;
                            }
                        }
                    });
                    ui.add_space(4.0);
                    if search_line(
                        ui,
                        &mut self.gameplay_sfx_search,
                        "Search Flip Reset, Crossbar, Jump, Demo...",
                    ) {
                        self.gameplay_sfx_selected_idx = 0;
                        self.gameplay_sfx_selected_var_idx = None;
                    }
                    ui.add_space(6.0);
                    let list_h = (ui.available_height() - list_frame().inner_margin.sum().y).max(90.0);
                    list_frame().show(ui, |lui| {
                        if filtered.is_empty() {
                            lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                            if self.gameplay_sfx_scanning {
                                paint_empty_preview(
                                    lui,
                                    Vec2::new(lui.available_width(), list_h),
                                    "Scanning Gameplay Sounds...",
                                    "Indexing sound events",
                                );
                            } else if paint_empty_with_action(
                                lui,
                                Vec2::new(lui.available_width(), list_h),
                                if has_gameplay_filter { "No Matching Events" } else { "No Events Found" },
                                if has_gameplay_filter { "Try another filter or search term" } else { "Check the selected game folder" },
                                if has_gameplay_filter { Some("Clear Filters") } else { None },
                            ) {
                                clear_gameplay_filters = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("gameplay_sfx_list_scroll")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(lui, 30.0, filtered.len(), |sui, range| {
                                    for pos in range {
                                        let ri = filtered[pos];
                                        let Some(entry) = self.gameplay_sfx_cache.get(ri) else {
                                            continue;
                                        };
                                        let first_si_opt =
                                            entry.stream_indices.iter().copied().flatten().next();
                                        let k = first_si_opt
                                            .map(|si| {
                                                format!(
                                                    "{}#{}",
                                                    entry.bnk_filename.to_ascii_lowercase(),
                                                    si
                                                )
                                            })
                                            .unwrap_or_default();
                                        let dur_str =
                                            format_duration_short(entry.primary_duration_secs);
                                        let badge = if entry.wem_ids.len() > 1 {
                                            format!("{}x · {}", entry.wem_ids.len(), dur_str)
                                        } else {
                                            dur_str
                                        };
                                        let title = format!(
                                            "{} · {}",
                                            friendly_audio_group(entry.group),
                                            entry.label
                                        );
                                        match audio_picker_row(
                                            sui,
                                            self.gameplay_sfx_selected_idx == pos,
                                            30.0,
                                            &title,
                                            Some(&badge),
                                            entry.is_modified,
                                            first_si_opt.is_some(),
                                            first_si_opt.is_some()
                                                && playing_key.as_deref() == Some(k.as_str()),
                                            first_si_opt.is_some()
                                                && loading_key.as_deref() == Some(k.as_str()),
                                        ) {
                                            AudioRowAction::Select => next_event_idx = Some(pos),
                                            AudioRowAction::TogglePlay => {
                                                if let Some(si) = first_si_opt {
                                                    play_req =
                                                        Some((entry.bnk_filename.clone(), si));
                                                }
                                            }
                                            AudioRowAction::None => {}
                                        }
                                    }
                                });
                        }
                    });
                });

                // RIGHT COLUMN: Custom Sound Loader + Target Variations Inspector
                cols[1].vertical(|ui| {
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        wui.label(
                            RichText::new("Custom Audio File")
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        wui.add_space(6.0);
                        wui.horizontal_wrapped(|hui| {
                            if hui
                                .add_enabled(!self.is_busy, pill_button("Choose File", TEXT_PRIMARY))
                                .clicked()
                            {
                                pick_custom = true;
                            }
                            if !self.saved_custom_audio_cache.is_empty() {
                                egui::ComboBox::from_id_salt("gameplay_saved_audio_dd")
                                    .selected_text(RichText::new("Saved").font(font_sm()).color(TEXT_SECONDARY))
                                    .width(120.0)
                                    .show_ui(hui, |dui| {
                                        dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                        for (nm, p) in &self.saved_custom_audio_cache {
                                            if dui.selectable_label(false, nm).clicked() {
                                                pick_saved = Some(p.clone());
                                            }
                                        }
                                    });
                            }
                            let is_p = playing_key.as_deref() == Some("__custom_user_audio__");
                            if self.audio_custom_wav.is_some()
                                && hui
                                    .add(pill_button(
                                        if is_p { "■ Stop" } else { "▶ Play" },
                                        if is_p { CORAL } else { MINT },
                                    ))
                                    .clicked()
                            {
                                play_custom = true;
                            }
                            if self.audio_custom_pcm.is_some()
                                && hui
                                    .add(pill_button("Trim", TEXT_PRIMARY))
                                    .on_hover_text("Open waveform trimmer")
                                    .clicked()
                            {
                                open_cutter = true;
                            }
                        });
                        wui.add_space(5.0);
                        if !self.audio_custom_label.is_empty() {
                            let cut_tag = self
                                .audio_custom_pcm
                                .as_ref()
                                .filter(|p| {
                                    !self
                                        .audio_custom_edits
                                        .is_identity(p.duration_secs.max(0.05))
                                })
                                .map(|_| {
                                    format!(
                                        " · Trim {:.2}s–{:.2}s",
                                        self.audio_custom_edits.trim_start_secs,
                                        self.audio_custom_edits.trim_end_secs
                                    )
                                })
                                .unwrap_or_default();
                            wui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{} ({}{})",
                                        self.audio_custom_label,
                                        format_duration_short(self.audio_custom_duration),
                                        cut_tag
                                    ))
                                    .font(font_sm())
                                    .color(TEXT_SECONDARY),
                                )
                                .truncate(),
                            );
                        } else {
                            wui.label(
                                RichText::new("Pick a WAV, MP3, OGG, or FLAC clip, then click Apply Sound.")
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                            );
                        }
                    });

                    ui.add_space(8.0);
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        if let Some(ref entry) = sel_entry {
                            wui.horizontal(|hui| {
                                let modified = self.is_pkg_swapped(&entry.bnk_filename);
                                audio_clip_title(hui, &entry.label, if modified { 200.0 } else { 100.0 });
                                hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if modified
                                        && rui
                                            .add_enabled(
                                                !self.is_busy && !self.rl_running,
                                                pill_button("Reset Bank", CORAL),
                                            )
                                            .clicked()
                                    {
                                        restore_full_bank = Some(entry.bnk_filename.clone());
                                    }
                                    if segmented_btn(
                                        rui,
                                        self.gameplay_sfx_selected_var_idx.is_none(),
                                        &format!("All ({})", entry.wem_ids.len()),
                                    ) {
                                        self.gameplay_sfx_selected_var_idx = None;
                                    }
                                });
                            });
                            wui.add_space(6.0);
                            let bank_sum = self
                                .audio_bnk_cache
                                .iter()
                                .find(|b| b.filename.eq_ignore_ascii_case(&entry.bnk_filename));
                            let var_h = wui.available_height().max(60.0);
                            egui::ScrollArea::vertical()
                                .id_salt("gameplay_sfx_vars_scroll")
                                .auto_shrink([false, false])
                                .max_height(var_h)
                                .show(wui, |sui| {
                                    for (vi, &_wid) in entry.wem_ids.iter().enumerate() {
                                        let stream_opt =
                                            entry.stream_indices.get(vi).copied().flatten();
                                        let si = stream_opt.unwrap_or(0);
                                        let k = format!(
                                            "{}#{}",
                                            entry.bnk_filename.to_ascii_lowercase(),
                                            si
                                        );
                                        let is_p = stream_opt.is_some()
                                            && playing_key.as_deref() == Some(k.as_str());
                                        let is_l = stream_opt.is_some()
                                            && loading_key.as_deref() == Some(k.as_str());
                                        let dur_s = stream_opt
                                            .and_then(|s_idx| {
                                                bank_sum.and_then(|b| b.streams.get(s_idx))
                                            })
                                            .map(|st| format_duration_short(st.duration_secs))
                                            .unwrap_or_else(|| {
                                                format_duration_short(entry.primary_duration_secs)
                                            });
                                        let lbl = format!("Clip #{}", vi + 1);
                                        let right_badge = if stream_opt.is_some() {
                                            dur_s
                                        } else {
                                            "Muted".into()
                                        };
                                        match audio_picker_row(
                                            sui,
                                            self.gameplay_sfx_selected_var_idx == Some(vi),
                                            26.0,
                                            &lbl,
                                            Some(&right_badge),
                                            false,
                                            stream_opt.is_some(),
                                            is_p,
                                            is_l,
                                        ) {
                                            AudioRowAction::Select => {
                                                self.gameplay_sfx_selected_var_idx = Some(vi);
                                            }
                                            AudioRowAction::TogglePlay => {
                                                if let Some(s_idx) = stream_opt {
                                                    play_req =
                                                        Some((entry.bnk_filename.clone(), s_idx));
                                                }
                                            }
                                            AudioRowAction::None => {}
                                        }
                                    }
                                });
                        } else {
                            wui.label(
                                RichText::new("Select a gameplay sound on the left to inspect its clips.")
                                    .font(font_sm())
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });
            });

            if clear_gameplay_filters {
                self.gameplay_sfx_search.clear();
                self.gameplay_sfx_group_filter = 0;
            }
            if let Some(pos) = next_event_idx {
                self.gameplay_sfx_selected_idx = pos;
                self.gameplay_sfx_selected_var_idx = None;
            }
            if let Some((bn, si)) = play_req {
                self.toggle_play_preview(Some(&bn), None, si);
            }
            if pick_custom {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Audio Files", &["wav", "mp3", "ogg", "flac", "wem"])
                    .pick_file()
                {
                    self.load_custom_audio_async(p);
                }
            } else if let Some(p) = pick_saved {
                self.load_custom_audio_async(p);
            }
            if play_custom {
                self.toggle_play_custom_sound();
            }
            if open_cutter {
                self.open_audio_trim_modal_from_current();
            }
            if let Some(bnk_nm) = restore_full_bank {
                self.stop_audio_preview();
                self.restore_target_pkg(&bnk_nm, &bnk_nm);
            }
        });
    }

    pub(crate) fn render_audio_swapper_tab(&mut self, ui: &mut egui::Ui) {
        self.ensure_audio_bnk_index_cached();
        let cat_slots: [(&str, &str, u8); 7] = [
            // mode: 0 = upk audio-only + .bnk, 1 = upk anthem, 2 = bnk announcer, 3 = bnk crowd/ui, 4 = custom, 5 = gameplay
            ("Boost", "Rocket Boost", 0),
            ("Goal", "Goal Explosion", 0),
            ("Gameplay", "GAMEPLAY", 5),
            ("Anthem", "Player Anthem", 1),
            ("Announcer", "ANNOUNCER", 2),
            ("Crowd & UI", "CROWD_UI", 3),
            ("Custom", "CUSTOM", 4),
        ];
        if self.audio_cat_idx >= cat_slots.len() {
            self.audio_cat_idx = 0;
        }
        let cat_idx = self.audio_cat_idx;
        let (_cat_lbl, slot_name, mode) = cat_slots[cat_idx];
        if mode == 4 {
            self.render_custom_audio_mode(ui, &cat_slots);
            return;
        }
        if mode == 5 {
            self.render_gameplay_sfx_mode(ui, &cat_slots);
            return;
        }
        let is_bnk = mode == 2 || mode == 3;
        let bnk_len = self.audio_bnk_cache.len();

        let d_q = self.audio_donor_search.trim().to_lowercase();
        let t_q = self.audio_target_search.trim().to_lowercase();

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
                            && (d_q.is_empty() || contains_case_insensitive_low(&it.product, &d_q))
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
                            && (t_q.is_empty() || contains_case_insensitive_low(&it.product, &t_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_target_cache_key = want_t_key;
                self.audio_selected_stream_idx = None;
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
                                || contains_case_insensitive_low(&b.label, &d_q)
                                || contains_case_insensitive_low(&b.filename, &d_q))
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
                                || contains_case_insensitive_low(&b.label, &t_q)
                                || contains_case_insensitive_low(&b.filename, &t_q))
                    })
                    .map(|(i, _)| i)
                    .collect();
                self.audio_target_cache_key = want_t_key;
                self.audio_selected_stream_idx = None;
            }
        }

        if self.audio_donor_idx >= self.audio_cached_donors.len() {
            self.audio_donor_idx = 0;
        }
        if self.audio_target_idx >= self.audio_cached_targets.len() {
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

        if mode == 0 {
            if let Some(ref t) = sel_upk_target {
                if self.lookup_cached_bnk_for_item(t).is_none() {
                    self.queue_resolve_pkg_bnk(&t.asset_package);
                }
            }
            if let Some(ref d) = sel_upk_donor {
                if self.lookup_cached_bnk_for_item(d).is_none() {
                    self.queue_resolve_pkg_bnk(&d.asset_package);
                }
            }
        }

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
            sel_upk_target
                .as_ref()
                .and_then(|t| self.lookup_cached_bnk_for_item(t))
                .cloned()
        };
        if let Some(ref b) = sel_bnk_target {
            if self
                .audio_selected_stream_idx
                .map_or(false, |idx| idx >= b.streams.len())
            {
                self.audio_selected_stream_idx = None;
            }
        }

        // Top Header Bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Audio")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if self.audio_bnk_scanning {
                ui.add_space(6.0);
                ui.label(RichText::new("Scanning sounds...").font(font_xs()).color(TEXT_MUTED));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if !is_bnk {
                    let same_pkg = sel_upk_donor.as_ref().map(|d| &d.asset_package)
                        == sel_upk_target.as_ref().map(|t| &t.asset_package);
                    let can_apply = !self.is_busy
                        && !self.rl_running
                        && sel_upk_donor.is_some()
                        && sel_upk_target.is_some()
                        && !same_pkg;
                    let disabled_tip = if self.rl_running {
                        Some("Close Rocket League before swapping audio")
                    } else if self.is_busy {
                        Some("Waiting for the current task to finish")
                    } else if same_pkg && sel_upk_target.is_some() {
                        Some("Pick a different sound to replace")
                    } else {
                        Some("Select both a donor and target sound")
                    };
                    if primary_cta_btn(
                        rui,
                        can_apply,
                        if self.is_busy { "Swapping..." } else { "Apply Audio" },
                        116.0,
                        disabled_tip,
                    ) {
                        if let (Some(d), Some(t)) = (sel_upk_donor.clone(), sel_upk_target.clone()) {
                            self.stop_audio_preview();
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
                                .add_enabled(!self.is_busy && !self.rl_running, header_button("Reset", CORAL))
                                .clicked()
                        {
                            restore_pkg = Some((bnk.filename.clone(), bnk.label.clone()));
                        }
                    }
                    if restore_pkg.is_none() {
                        if let Some(ref t) = sel_upk_target {
                            if self.is_pkg_swapped(&t.asset_package)
                                && rui
                                    .add_enabled(!self.is_busy && !self.rl_running, header_button("Reset", CORAL))
                                    .clicked()
                            {
                                restore_pkg = Some((t.asset_package.clone(), t.product.clone()));
                            }
                        }
                    }
                    if let Some((pkg, prod)) = restore_pkg {
                        self.stop_audio_preview();
                        self.restore_target_pkg(&pkg, &prod);
                    }
                } else {
                    let same_bnk = sel_bnk_donor.as_ref().map(|d| &d.filename)
                        == sel_bnk_target.as_ref().map(|t| &t.filename);
                    let can_apply = !self.is_busy
                        && !self.rl_running
                        && sel_bnk_donor.is_some()
                        && sel_bnk_target.is_some()
                        && !same_bnk;
                    let disabled_tip = if self.rl_running {
                        Some("Close Rocket League before swapping audio")
                    } else if self.is_busy {
                        Some("Waiting for the current task to finish")
                    } else if same_bnk && sel_bnk_target.is_some() {
                        Some("Pick a different sound to replace")
                    } else {
                        Some("Select both a donor and target sound")
                    };
                    if primary_cta_btn(
                        rui,
                        can_apply,
                        if self.is_busy { "Swapping..." } else { "Swap Sound" },
                        112.0,
                        disabled_tip,
                    ) {
                        if let (Some(d), Some(t)) = (sel_bnk_donor.clone(), sel_bnk_target.clone()) {
                            self.stop_audio_preview();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| {
                                match swap_bnk_audio_streams(&cdir, &d.filename, &t.filename) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: t.filename.clone(),
                                            donor_desc: d.label.clone(),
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
                            .add_enabled(!self.is_busy && !self.rl_running, header_button("Mute", LEMON))
                            .on_hover_text("Silence this sound cleanly")
                            .clicked()
                        {
                            self.stop_audio_preview();
                            let tf = t.filename.clone();
                            let tl = t.label.clone();
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.is_busy = true;
                            self.spawn_op_with_repaint(move |tx| match mute_bnk_bank(&cdir, &tf) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: tf.clone(),
                                        donor_desc: "Muted".into(),
                                        target_desc: tl.clone(),
                                        kind: "AUDIO".into(),
                                        slot: slot_name.into(),
                                        ..Default::default()
                                    };
                                    let mut sd = StudioStateDelta {
                                        force_refresh_swaps: true,
                                        ..Default::default()
                                    };
                                    sd.custom_audio_add.push(ActiveCustomAudioEntry {
                                        target_bnk: tf,
                                        target_desc: tl,
                                        category: slot_name.into(),
                                        source_file: String::new(),
                                        display_name: "Muted".into(),
                                        stream_index: None,
                                        target_wem_ids: Vec::new(),
                                        edits: CustomAudioEditParams::default(),
                                        muted: true,
                                    });
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: msg,
                                        swapped_pkgs: vec![rec],
                                        cleared_pkgs: vec![],
                                        studio_delta: Some(Box::new(sd)),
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
                                .add_enabled(!self.is_busy && !self.rl_running, header_button("Reset", CORAL))
                                .clicked()
                        {
                            self.stop_audio_preview();
                            let tf = t.filename.clone();
                            let tl = t.label.clone();
                            self.restore_target_pkg(&tf, &tl);
                        }
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.render_audio_category_bar(ui, &cat_slots, mode);
            ui.add_space(8.0);

            let inspector_h = if sel_bnk_target.is_some() { 148.0 } else {
                CTRL_H + well_frame().inner_margin.sum().y
            };
            let reserved_h = inspector_h + 8.0 + ui.spacing().item_spacing.y + list_frame().inner_margin.sum().y;

            let mut next_donor: Option<usize> = None;
            let mut next_target: Option<usize> = None;
            let mut play_req: Option<(Option<String>, Option<String>, usize)> = None;
            let mut clear_donor_search = false;
            let mut clear_target_search = false;

            let donors_snap = self.audio_cached_donors.clone();
            let targets_snap = self.audio_cached_targets.clone();
            let playing_key = self.audio_player.playing_key.clone();
            let loading_key = self.audio_loading_preview_key.clone();
            let has_donor_q = !self.audio_donor_search.trim().is_empty();
            let has_target_q = !self.audio_target_search.trim().is_empty();

            ui.push_id(
                if is_bnk {
                    "audio_bnk_pickers"
                } else {
                    "audio_dual_pickers"
                },
                |ui| {
                    ui.columns(2, |cols| {
                        // LEFT COLUMN: Donor
                        cols[0].vertical(|ui| {
                            ui.label(
                                RichText::new("Sound You Want")
                                    .font(font_md())
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            search_line(ui, &mut self.audio_donor_search, "Search sound to use...");
                            ui.add_space(6.0);
                            let list_h = (ui.available_height() - reserved_h).max(90.0);
                            list_frame().show(ui, |lui| {
                                if donors_snap.is_empty() {
                                    lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                                    if is_bnk && self.audio_bnk_scanning {
                                        paint_empty_preview(
                                            lui,
                                            Vec2::new(lui.available_width(), list_h),
                                            "Scanning Game Audio...",
                                            "Indexing sound banks",
                                        );
                                    } else if paint_empty_with_action(
                                        lui,
                                        Vec2::new(lui.available_width(), list_h),
                                        if has_donor_q { "No Matching Sounds" } else { "No Sounds Found" },
                                        if has_donor_q { "Try another search term" } else { "Check the game folder or try another category." },
                                        if has_donor_q { Some("Clear Search") } else { None },
                                    ) {
                                        clear_donor_search = true;
                                    }
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt(if is_bnk {
                                            "audio_bnk_donor_scroll"
                                        } else {
                                            "audio_donor_scroll"
                                        })
                                        .auto_shrink([false, false])
                                        .max_height(list_h)
                                        .show_rows(lui, 30.0, donors_snap.len(), |sui, range| {
                                            for i in range {
                                                let ri = donors_snap[i];
                                                if !is_bnk {
                                                    let Some(it) = self
                                                        .items_by_slot
                                                        .get(slot_name)
                                                        .and_then(|v| v.get(ri))
                                                    else {
                                                        continue;
                                                    };
                                                    let bnk_match = self.lookup_cached_bnk_for_item(it);
                                                    let dur_txt =
                                                        bnk_match.and_then(format_bank_length_badge);
                                                    let bnk_name = bnk_match
                                                        .filter(|b| !b.streams.is_empty())
                                                        .map(|b| b.filename.as_str());
                                                    let key = if let Some(bn) = bnk_name {
                                                        format!("{}#0", bn.to_ascii_lowercase())
                                                    } else {
                                                        format!(
                                                            "upk:{}#0",
                                                            it.asset_package.to_ascii_lowercase()
                                                        )
                                                    };
                                                    let has_play = mode == 0 || bnk_name.is_some();
                                                    match audio_picker_row(
                                                        sui,
                                                        self.audio_donor_idx == i,
                                                        30.0,
                                                        &it.product,
                                                        dur_txt.as_deref(),
                                                        false,
                                                        has_play,
                                                        playing_key.as_deref()
                                                            == Some(key.as_str()),
                                                        loading_key.as_deref()
                                                            == Some(key.as_str()),
                                                    ) {
                                                        AudioRowAction::Select => {
                                                            next_donor = Some(i)
                                                        }
                                                        AudioRowAction::TogglePlay => {
                                                            play_req = Some((
                                                                bnk_name.map(|s| s.to_string()),
                                                                Some(it.asset_package.clone()),
                                                                0,
                                                            ));
                                                        }
                                                        AudioRowAction::None => {}
                                                    }
                                                } else {
                                                    let Some(b) = self.audio_bnk_cache.get(ri)
                                                    else {
                                                        continue;
                                                    };
                                                    let dur_txt = format_bank_length_badge(b);
                                                    let k = format!(
                                                        "{}#0",
                                                        b.filename.to_ascii_lowercase()
                                                    );
                                                    match audio_picker_row(
                                                        sui,
                                                        self.audio_donor_idx == i,
                                                        30.0,
                                                        &b.label,
                                                        dur_txt.as_deref(),
                                                        false,
                                                        !b.streams.is_empty(),
                                                        playing_key.as_deref() == Some(k.as_str()),
                                                        loading_key.as_deref() == Some(k.as_str()),
                                                    ) {
                                                        AudioRowAction::Select => {
                                                            next_donor = Some(i)
                                                        }
                                                        AudioRowAction::TogglePlay => {
                                                            play_req = Some((
                                                                Some(b.filename.clone()),
                                                                None,
                                                                0,
                                                            ));
                                                        }
                                                        AudioRowAction::None => {}
                                                    }
                                                }
                                            }
                                        });
                                }
                            });
                        });

                        // RIGHT COLUMN: Target
                        cols[1].vertical(|ui| {
                            ui.label(
                                RichText::new("Sound You Own")
                                    .font(font_md())
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            search_line(ui, &mut self.audio_target_search, "Search sound to replace...");
                            ui.add_space(6.0);
                            let list_h = (ui.available_height() - reserved_h).max(90.0);
                            list_frame().show(ui, |lui| {
                                if targets_snap.is_empty() {
                                    lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                                    if is_bnk && self.audio_bnk_scanning {
                                        paint_empty_preview(
                                            lui,
                                            Vec2::new(lui.available_width(), list_h),
                                            "Scanning Game Audio...",
                                            "Indexing sound banks",
                                        );
                                    } else if paint_empty_with_action(
                                        lui,
                                        Vec2::new(lui.available_width(), list_h),
                                        if has_target_q { "No Matching Sounds" } else { "No Sounds Found" },
                                        if has_target_q { "Try another search term" } else { "Check the game folder or try another category." },
                                        if has_target_q { Some("Clear Search") } else { None },
                                    ) {
                                        clear_target_search = true;
                                    }
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt(if is_bnk {
                                            "audio_bnk_target_scroll"
                                        } else {
                                            "audio_target_scroll"
                                        })
                                        .auto_shrink([false, false])
                                        .max_height(list_h)
                                        .show_rows(lui, 30.0, targets_snap.len(), |sui, range| {
                                            for i in range {
                                                let ri = targets_snap[i];
                                                if !is_bnk {
                                                    let Some(it) = self
                                                        .items_by_slot
                                                        .get(slot_name)
                                                        .and_then(|v| v.get(ri))
                                                    else {
                                                        continue;
                                                    };
                                                    let bnk_match = self.lookup_cached_bnk_for_item(it);
                                                    let dur_txt =
                                                        bnk_match.and_then(format_bank_length_badge);
                                                    let bnk_name = bnk_match
                                                        .filter(|b| !b.streams.is_empty())
                                                        .map(|b| b.filename.as_str());
                                                    let is_mod = self
                                                        .is_pkg_swapped(&it.asset_package)
                                                        || bnk_match.map_or(false, |b| {
                                                            self.is_pkg_swapped(&b.filename)
                                                        });
                                                    let key = if let Some(bn) = bnk_name {
                                                        format!("{}#0", bn.to_ascii_lowercase())
                                                    } else {
                                                        format!(
                                                            "upk:{}#0",
                                                            it.asset_package.to_ascii_lowercase()
                                                        )
                                                    };
                                                    let has_play = mode == 0 || bnk_name.is_some();
                                                    match audio_picker_row(
                                                        sui,
                                                        self.audio_target_idx == i,
                                                        30.0,
                                                        &it.product,
                                                        dur_txt.as_deref(),
                                                        is_mod,
                                                        has_play,
                                                        playing_key.as_deref()
                                                            == Some(key.as_str()),
                                                        loading_key.as_deref()
                                                            == Some(key.as_str()),
                                                    ) {
                                                        AudioRowAction::Select => {
                                                            next_target = Some(i)
                                                        }
                                                        AudioRowAction::TogglePlay => {
                                                            play_req = Some((
                                                                bnk_name.map(|s| s.to_string()),
                                                                Some(it.asset_package.clone()),
                                                                0,
                                                            ));
                                                        }
                                                        AudioRowAction::None => {}
                                                    }
                                                } else {
                                                    let Some(b) = self.audio_bnk_cache.get(ri)
                                                    else {
                                                        continue;
                                                    };
                                                    let dur_txt = format_bank_length_badge(b);
                                                    let is_mod = self.is_pkg_swapped(&b.filename);
                                                    let k = format!(
                                                        "{}#0",
                                                        b.filename.to_ascii_lowercase()
                                                    );
                                                    match audio_picker_row(
                                                        sui,
                                                        self.audio_target_idx == i,
                                                        30.0,
                                                        &b.label,
                                                        dur_txt.as_deref(),
                                                        is_mod,
                                                        !b.streams.is_empty(),
                                                        playing_key.as_deref() == Some(k.as_str()),
                                                        loading_key.as_deref() == Some(k.as_str()),
                                                    ) {
                                                        AudioRowAction::Select => {
                                                            next_target = Some(i)
                                                        }
                                                        AudioRowAction::TogglePlay => {
                                                            play_req = Some((
                                                                Some(b.filename.clone()),
                                                                None,
                                                                0,
                                                            ));
                                                        }
                                                        AudioRowAction::None => {}
                                                    }
                                                }
                                            }
                                        });
                                }
                            });
                        });
                    });
                },
            );

            if clear_donor_search {
                self.audio_donor_search.clear();
            }
            if clear_target_search {
                self.audio_target_search.clear();
            }
            if let Some(i) = next_donor {
                self.audio_donor_idx = i;
            }
            if let Some(i) = next_target {
                self.audio_target_idx = i;
                self.audio_selected_stream_idx = None;
            }
            if let Some((bn, upk, sidx)) = play_req {
                self.toggle_play_preview(bn.as_deref(), upk.as_deref(), sidx);
            }

            ui.add_space(8.0);

            // BOTTOM INSPECTOR: Target Clips & Custom Audio Override (secondary action — 1 white CTA per page)
            well_frame().show(ui, |wui| {
                wui.set_min_width(wui.available_width());
                if let Some(ref bnk) = sel_bnk_target {
                    let mut clip_play_req: Option<usize> = None;
                    let mut choose_custom = false;
                    let mut play_custom = false;
                    let mut do_inject = false;

                    wui.columns(2, |cols| {
                        cols[0].vertical(|ui| {
                            ui.horizontal(|hui| {
                                let controls = if bnk.streams.is_empty() { 0.0 } else { 100.0 };
                                audio_clip_title(hui, &format!("Target Clips ({})", bnk.label), controls);
                                if !bnk.streams.is_empty() {
                                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                        if segmented_btn(
                                            rui,
                                            self.audio_selected_stream_idx.is_none(),
                                            &format!("All ({})", bnk.streams.len()),
                                        ) {
                                            self.audio_selected_stream_idx = None;
                                        }
                                    });
                                }
                            });
                            ui.add_space(4.0);
                            if bnk.streams.is_empty() {
                                ui.label(
                                    RichText::new("Muted — click Reset above to restore.")
                                        .font(font_xs())
                                        .color(LEMON),
                                );
                            } else {
                                egui::ScrollArea::vertical()
                                    .id_salt("audio_clip_streams_scroll")
                                    .max_height(88.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |sui| {
                                        for (si, st) in bnk.streams.iter().enumerate() {
                                            let k = format!(
                                                "{}#{}",
                                                bnk.filename.to_ascii_lowercase(),
                                                si
                                            );
                                            let is_p = self.audio_player.playing_key.as_deref()
                                                == Some(k.as_str());
                                            let is_l =
                                                self.audio_loading_preview_key.as_deref()
                                                    == Some(k.as_str());
                                            let dur_s = format_duration_short(st.duration_secs);
                                            let lbl = format!("Clip #{}", si + 1);
                                            match audio_picker_row(
                                                sui,
                                                self.audio_selected_stream_idx == Some(si),
                                                25.0,
                                                &lbl,
                                                Some(&dur_s),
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

                        cols[1].vertical(|ui| {
                            ui.label(
                                RichText::new("Replace with Custom File")
                                    .font(font_sm())
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.add_space(5.0);
                            let mut open_cutter = false;
                            ui.horizontal_wrapped(|hui| {
                                if hui
                                    .add_enabled(!self.is_busy, pill_button("Choose File", TEXT_PRIMARY))
                                    .clicked()
                                {
                                    choose_custom = true;
                                }
                                let has_custom = self.audio_custom_wav.is_some();
                                let custom_playing = self.audio_player.playing_key.as_deref()
                                    == Some("__custom_user_audio__");
                                if has_custom
                                    && hui
                                        .add(pill_button(
                                            if custom_playing { "■ Stop" } else { "▶ Play" },
                                            if custom_playing { CORAL } else { MINT },
                                        ))
                                        .clicked()
                                {
                                    play_custom = true;
                                }
                                if self.audio_custom_pcm.is_some()
                                    && hui
                                        .add(pill_button("Trim", TEXT_PRIMARY))
                                        .on_hover_text("Open waveform trimmer")
                                        .clicked()
                                {
                                    open_cutter = true;
                                }
                                let can_inj = !self.is_busy
                                    && !self.rl_running
                                    && self.audio_custom_path.is_some()
                                    && !bnk.streams.is_empty();
                                let inject_lbl = match self.audio_selected_stream_idx {
                                    Some(idx) => format!("Apply Clip #{}", idx + 1),
                                    None => "Apply Custom".into(),
                                };
                                if hui
                                    .add_enabled(can_inj, pill_button(&inject_lbl, MINT))
                                    .on_disabled_hover_text(if self.rl_running {
                                        "Close Rocket League first"
                                    } else if self.audio_custom_path.is_none() {
                                        "Choose a custom audio file first"
                                    } else {
                                        "Waiting for the current task to finish"
                                    })
                                    .clicked()
                                {
                                    do_inject = true;
                                }
                            });
                            if open_cutter {
                                self.open_audio_trim_modal_from_current();
                            }
                            ui.add_space(5.0);
                            if !self.audio_custom_label.is_empty() {
                                let cut_tag = self
                                    .audio_custom_pcm
                                    .as_ref()
                                    .filter(|p| {
                                        !self
                                            .audio_custom_edits
                                            .is_identity(p.duration_secs.max(0.05))
                                    })
                                    .map(|_| {
                                        format!(
                                            " · Trim {:.2}s–{:.2}s",
                                            self.audio_custom_edits.trim_start_secs,
                                            self.audio_custom_edits.trim_end_secs
                                        )
                                    })
                                    .unwrap_or_default();
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{} ({}{}) -> {}",
                                            self.audio_custom_label,
                                            format_duration_short(self.audio_custom_duration),
                                            cut_tag,
                                            match self.audio_selected_stream_idx {
                                                Some(idx) => format!("Clip #{}", idx + 1),
                                                None => format!("all {} clips", bnk.streams.len()),
                                            }
                                        ))
                                        .font(font_xs())
                                        .color(TEXT_SECONDARY),
                                    )
                                    .truncate(),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Pick a WAV, MP3, OGG, or FLAC clip to override this sound.")
                                        .font(font_xs())
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    });

                    if let Some(si) = clip_play_req {
                        self.toggle_play_preview(Some(&bnk.filename), None, si);
                    }
                    if choose_custom {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Audio Files", &["wav", "mp3", "ogg", "flac", "wem"])
                            .pick_file()
                        {
                            self.load_custom_audio_async(p);
                        }
                    }
                    if play_custom {
                        self.toggle_play_custom_sound();
                    }
                    if do_inject {
                        if let Some(custom_p) = self.audio_custom_path.clone() {
                            self.stop_audio_preview();
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let bnk_file = bnk.filename.clone();
                            let bnk_lbl = bnk.label.clone();
                            let custom_lbl = self.audio_custom_label.clone();
                            let stream_idx = self.audio_selected_stream_idx;
                            let edits_cl = self.audio_custom_edits;
                            self.spawn_op_with_repaint(move |tx| {
                                match inject_custom_sound_into_bnk_with_edits(
                                    &cdir,
                                    &bnk_file,
                                    &custom_p,
                                    stream_idx,
                                    Some(&edits_cl),
                                ) {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: bnk_file.clone(),
                                            donor_desc: format!("Custom: {}", custom_lbl),
                                            target_desc: bnk_lbl.clone(),
                                            kind: "AUDIO".into(),
                                            slot: slot_name.into(),
                                            ..Default::default()
                                        };
                                        let mut sd = StudioStateDelta::default();
                                        sd.custom_audio_add.push(ActiveCustomAudioEntry {
                                            target_bnk: bnk_file,
                                            target_desc: bnk_lbl,
                                            category: slot_name.into(),
                                            source_file: custom_p.to_string_lossy().to_string(),
                                            display_name: custom_lbl,
                                            stream_index: stream_idx,
                                            target_wem_ids: Vec::new(),
                                            edits: edits_cl,
                                            muted: false,
                                        });
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: Some(Box::new(sd)),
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
                    wui.horizontal_wrapped(|hui| {
                        hui.label(
                            RichText::new(if self.audio_bnk_scanning {
                                "Looking up sound clips…"
                            } else {
                                "Use Custom to replace a sound with your own audio."
                            })
                                .font(font_xs())
                                .color(TEXT_MUTED),
                        );
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            if rui.add(pill_button("Open Custom", TEXT_PRIMARY)).clicked() {
                                self.audio_cat_idx = 6;
                                self.audio_target_idx = 0;
                                self.audio_selected_stream_idx = None;
                                self.audio_donor_search.clear();
                                self.audio_target_search.clear();
                            }
                        });
                    });
                }
            });
        });
    }
}
