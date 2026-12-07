//! Controls (`TAInput.ini`) & In-Game Text / Callouts (`Coalesced_*.bin`) tabs.

use crate::*;

impl RLSwapperGui {
    // ── Controller Deadzones & Bindings (`TAInput.ini`) ─────────────────────
    pub(crate) fn render_controls_ini_tab(&mut self, ui: &mut egui::Ui) {
        let ini_exists = self.inp_ini_exists;

        ui.horizontal(|ui| {
            ui.label(RichText::new("CONTROLS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(6.0);
            status_badge(
                ui,
                if self.inp_ini_readonly_now { "READ-ONLY" } else { "WRITABLE" },
                if self.inp_ini_readonly_now { LEMON } else { TEXT_SECONDARY },
                false,
            );
            if self.inp_has_backup {
                status_badge(ui, "BACKUP SAVED", MINT, true);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if white_cta_button(rui, !self.is_busy && ini_exists, "Apply Controls", 124.0) {
                    match apply_input_ini_settings(&self.inp_cfg, self.inp_lock_readonly) {
                        Ok(msg) => {
                            let label = self.inp_cfg.preset_label.clone();
                            if let Some((mut cfg, ro, bak)) = read_current_input_settings() {
                                cfg.preset_label = label.clone();
                                self.inp_cfg = cfg;
                                self.inp_ini_readonly_now = ro;
                                self.inp_has_backup = bak;
                                self.inp_ini_exists = true;
                            }
                            self.record_swap(ActiveSwapRecord {
                                target_pkg: "TAInput.ini".into(),
                                donor_desc: label,
                                target_desc: "Controls (TAInput.ini)".into(),
                                kind: "CONTROLS".into(),
                                slot: "Config".into(),
                                ..Default::default()
                            });
                            self.refresh_health_report();
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                if self.inp_has_backup && rui.add_enabled(!self.is_busy, pill_button("Restore", CORAL)).clicked() {
                    match restore_input_ini_backup() {
                        Ok(msg) => {
                            if let Some((cfg, ro, bak)) = read_current_input_settings() {
                                self.inp_cfg = cfg;
                                self.inp_ini_readonly_now = ro;
                                self.inp_has_backup = bak;
                                self.inp_ini_exists = true;
                            } else {
                                self.inp_has_backup = false;
                                self.inp_ini_readonly_now = false;
                                self.inp_ini_exists = ta_input_ini_path().is_some_and(|p| p.is_file());
                            }
                            self.state.active_swaps.remove("tainput.ini");
                            self.state.swap_history.retain(|x| x != "tainput.ini");
                            self.bump_swaps_revision();
                            self.save_state();
                            self.refresh_health_report();
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                if rui.add_enabled(!self.is_busy, pill_button("Import .ini", TEXT_SECONDARY)).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("INI", &["ini"]).pick_file() {
                        match import_custom_input_ini(&p, self.inp_lock_readonly) {
                            Ok(msg) => {
                                let imp_nm = p
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Imported TAInput.ini")
                                    .to_string();
                                if let Some((cfg, ro, bak)) = read_current_input_settings() {
                                    self.inp_cfg = cfg;
                                    self.inp_ini_readonly_now = ro;
                                    self.inp_has_backup = bak;
                                    self.inp_ini_exists = true;
                                }
                                self.record_swap(ActiveSwapRecord {
                                    target_pkg: "TAInput.ini".into(),
                                    donor_desc: imp_nm,
                                    target_desc: "Controls (TAInput.ini)".into(),
                                    kind: "CONTROLS".into(),
                                    slot: "Config".into(),
                                    ..Default::default()
                                });
                                self.refresh_health_report();
                                self.status_is_error = false;
                                self.status_text = msg;
                            }
                            Err(e) => {
                                self.status_is_error = true;
                                self.status_text = e;
                            }
                        }
                    }
                }
                if let Some(ref p) = self.inp_config_dir_cache {
                    if rui.add(pill_button("Config Dir", TEXT_MUTED)).clicked() {
                        let _ = std::process::Command::new("explorer").arg(p).spawn();
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !ini_exists {
                paint_empty_preview(
                    ui,
                    Vec2::new(ui.available_width(), 220.0),
                    "TAInput.ini Not Found",
                    "Launch Rocket League once so Documents\\My Games\\Rocket League\\TAGame\\Config\\TAInput.ini exists",
                );
                return;
            }

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Presets").font(FontId::monospace(10.7)).color(TEXT_MUTED));
                for pid in InputPresetId::ALL {
                    let selected = self.inp_cfg.preset_label == pid.name();
                    if ui
                        .add(pill_button(pid.name(), if selected { MINT } else { TEXT_PRIMARY }))
                        .on_hover_text(pid.short_desc())
                        .clicked()
                    {
                        self.inp_cfg = pid.config();
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    minimal_switch(rui, &mut self.inp_lock_readonly, "Lock Read-Only");
                });
            });
            ui.add_space(10.0);

            well_frame().show(ui, |wui| {
                wui.set_min_width(wui.available_width());
                wui.label(
                    RichText::new("DIRECT INPUT TUNING (TAInput.ini -> [TAGame.PlayerInput_TA])")
                        .font(FontId::monospace(10.2))
                        .color(TEXT_MUTED),
                );
                wui.add_space(8.0);

                let mut any_slider_changed = false;
                wui.vertical(|rows_ui| {
                    rows_ui.spacing_mut().item_spacing.y = 8.0;
                    let mut slider_row = |lbl: &str, val: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64, fmt: &str, tip: &str| {
                        rows_ui.horizontal(|row| {
                            row.spacing_mut().item_spacing.x = 12.0;
                            let lbl_resp = row
                                .allocate_ui_with_layout(Vec2::new(230.0, 24.0), Layout::left_to_right(Align::Center), |lui| {
                                    lui.add(
                                        egui::Label::new(
                                            RichText::new(lbl).font(FontId::monospace(11.0)).color(TEXT_PRIMARY),
                                        )
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .selectable(false),
                                    )
                                })
                                .response;
                            lbl_resp.on_hover_text(tip);

                            row.scope(|sui| {
                                sui.spacing_mut().slider_width = 200.0;
                                if sui
                                    .add(
                                        egui::Slider::new(val, range)
                                            .step_by(step)
                                            .show_value(false),
                                    )
                                    .changed()
                                {
                                    any_slider_changed = true;
                                }
                            });

                            row.allocate_ui_with_layout(Vec2::new(64.0, 24.0), Layout::left_to_right(Align::Center), |vui| {
                                vui.label(
                                    RichText::new(fmt.to_string())
                                        .font(FontId::monospace(11.0))
                                        .color(MINT),
                                );
                            });

                            if row.available_width() > 90.0 {
                                row.add(
                                    egui::Label::new(
                                        RichText::new(tip)
                                            .font(FontId::monospace(9.8))
                                            .color(TEXT_MUTED),
                                    )
                                    .truncate(),
                                );
                            }
                        });
                    };

                    let dz_txt = format!("{:.2}", self.inp_cfg.gamepad_deadzone);
                    slider_row(
                        "Gamepad Deadzone",
                        &mut self.inp_cfg.gamepad_deadzone,
                        0.03..=0.50,
                        0.01,
                        &dz_txt,
                        "Left/right stick inner deadzone (lower = faster micro-corrections, higher = prevents stick drift)",
                    );

                    let fl_txt = format!("{:.2}", self.inp_cfg.freelook_deadzone);
                    slider_row(
                        "FreeLook Deadzone",
                        &mut self.inp_cfg.freelook_deadzone,
                        0.03..=0.40,
                        0.01,
                        &fl_txt,
                        "Right-stick camera swivel deadzone",
                    );

                    let tr_txt = format!("{:.2}", self.inp_cfg.trigger_deadzone);
                    slider_row(
                        "Trigger Deadzone (L2/R2)",
                        &mut self.inp_cfg.trigger_deadzone,
                        0.00..=0.30,
                        0.01,
                        &tr_txt,
                        "Controller trigger threshold (lower = earlier gas/brake engagement)",
                    );

                    let ls_txt = format!("{:.1}", self.inp_cfg.look_scale);
                    slider_row(
                        "Gamepad Look Scale",
                        &mut self.inp_cfg.look_scale,
                        5.0..=40.0,
                        0.5,
                        &ls_txt,
                        "Camera swivel speed multiplier",
                    );

                    let ms_txt = format!("{:.1}", self.inp_cfg.mouse_sensitivity);
                    slider_row(
                        "KBM Mouse Sensitivity",
                        &mut self.inp_cfg.mouse_sensitivity,
                        1.0..=40.0,
                        0.5,
                        &ms_txt,
                        "PC mouse input sensitivity inside TAInput.ini",
                    );

                    let kb_txt = format!("{:.2}s", self.inp_cfg.kbm_axis_blend);
                    slider_row(
                        "KBM Axis Blend Time",
                        &mut self.inp_cfg.kbm_axis_blend,
                        0.00..=0.25,
                        0.01,
                        &kb_txt,
                        "0.00s = instant digital WASD response",
                    );

                    let tap_txt = format!("{:.2}s", self.inp_cfg.tap_time);
                    slider_row(
                        "Tap Time",
                        &mut self.inp_cfg.tap_time,
                        0.15..=0.80,
                        0.01,
                        &tap_txt,
                        "Tap window threshold",
                    );

                    let dt_txt = format!("{:.2}s", self.inp_cfg.double_tap_time);
                    slider_row(
                        "Double-Tap Time",
                        &mut self.inp_cfg.double_tap_time,
                        0.10..=0.50,
                        0.01,
                        &dt_txt,
                        "Double-tap dodge timing window",
                    );
                });
                if any_slider_changed {
                    self.inp_cfg.preset_label = "Custom Controls".into();
                }
            });

            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new("Tip: All keybindings, controller presets, and chat binds in TAInput.ini are preserved untouched. Vanilla backup is saved automatically before first edit.")
                        .font(FontId::monospace(10.0))
                        .color(TEXT_MUTED),
                )
                .wrap(),
            );
        });
    }

    // ── In-Game Text & Callouts (`Coalesced_*.bin`) ─────────────────────────
    pub(crate) fn ensure_coalesced_loaded(&mut self) {
        if self.coalesced_load_attempted || !self.cooked_dir_exists {
            return;
        }
        let cdir = Path::new(&self.cooked_dir);
        if self.coalesced_langs.is_empty() {
            self.coalesced_langs = list_coalesced_languages(cdir);
            if self.coalesced_selected_file.is_empty()
                || !self.coalesced_langs.iter().any(|l| l.eq_ignore_ascii_case(&self.coalesced_selected_file))
            {
                self.coalesced_selected_file = self
                    .coalesced_langs
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Coalesced_INT.bin".into());
            }
        }
        if self.coalesced_archive.is_none() && !self.coalesced_selected_file.is_empty() {
            self.coalesced_load_attempted = true;
            if let Ok(arc) = load_coalesced_from_cooked(cdir, &self.coalesced_selected_file) {
                self.coalesced_archive = Some(arc);
                self.coalesced_dirty = false;
                self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
            }
        }
    }

    pub(crate) fn render_coalesced_text_tab(&mut self, ui: &mut egui::Ui) {
        self.ensure_coalesced_loaded();

        let langs = self.coalesced_langs.clone();
        let cur_file = self.coalesced_selected_file.clone();
        let file_swapped = !cur_file.is_empty() && self.is_pkg_swapped(&cur_file);

        ui.horizontal(|ui| {
            ui.label(RichText::new("GAME TEXT").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(6.0);
            status_badge(
                ui,
                if self.coalesced_dirty {
                    "UNSAVED EDITS"
                } else if file_swapped {
                    "CUSTOM TEXT"
                } else {
                    "VANILLA"
                },
                if self.coalesced_dirty {
                    LEMON
                } else if file_swapped {
                    MINT
                } else {
                    TEXT_MUTED
                },
                self.coalesced_dirty || file_swapped,
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_save = !self.is_busy
                    && !self.rl_running
                    && self.coalesced_archive.is_some()
                    && !cur_file.is_empty()
                    && self.coalesced_dirty;
                if white_cta_button(rui, can_save, "Apply Text", 112.0) {
                    if let Some(arc_cl) = self.coalesced_archive.clone() {
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        let fname = cur_file.clone();
                        self.spawn_op_with_repaint(move |tx| {
                            // Compare against pristine backup (`.bak` -> Pristine Vault -> live) so we record exact overrides
                            let target_p = cdir.join(&fname);
                            let had_bak = package_needs_restore(&target_p);
                            let base_arc = match load_pristine_coalesced_from_cooked(&cdir, &fname) {
                                Ok(arc) => arc,
                                Err(e) => {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: format!("Failed reading pristine {} for diff: {}", fname, e),
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![],
                                        studio_delta: None,
                                    });
                                    return;
                                }
                            };
                            let mut overrides = Vec::new();
                            for f in &arc_cl.files {
                                let stem = coalesced_file_stem(&f.filename.text);
                                if let Some(bf) = base_arc.files.iter().find(|bf| bf.filename.text.eq_ignore_ascii_case(&f.filename.text)) {
                                    for s in &f.sections {
                                        if let Some(bs) = bf.sections.iter().find(|bs| bs.name.text.eq_ignore_ascii_case(&s.name.text)) {
                                            for (ei, kv) in s.entries.iter().enumerate() {
                                                let base_entry = bs
                                                    .entries
                                                    .get(ei)
                                                    .filter(|bkv| bkv.key.text == kv.key.text)
                                                    .or_else(|| bs.entries.iter().find(|bkv| bkv.key.text == kv.key.text));
                                                let changed = base_entry
                                                    .map_or(false, |bkv| bkv.value.text != kv.value.text);
                                                if changed {
                                                    overrides.push(TextOverrideEntry {
                                                        file_stem: stem.to_string(),
                                                        section: s.name.text.clone(),
                                                        key: kv.key.text.clone(),
                                                        value: kv.value.text.clone(),
                                                        entry_index: Some(ei),
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if overrides.is_empty() && !had_bak {
                                let sd = StudioStateDelta {
                                    clear_text_edits: true,
                                    ..Default::default()
                                };
                                let _ = tx.send(WorkerEvent::OperationDone {
                                    success: true,
                                    message: "No changes from vanilla text".into(),
                                    swapped_pkgs: vec![],
                                    cleared_pkgs: vec![],
                                    studio_delta: Some(sd),
                                });
                                return;
                            }
                            // If all text overrides were reverted back to vanilla, restore original Coalesced cleanly
                            if overrides.is_empty() && had_bak {
                                if let Err(e) = ensure_rl_closed_for_write(&cdir) {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: e,
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![],
                                        studio_delta: None,
                                    });
                                } else if restore_single_package(&target_p) {
                                    let sd = StudioStateDelta {
                                        clear_text_edits: true,
                                        ..Default::default()
                                    };
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: format!("Restored {} to original vanilla text (no edits remaining)", fname),
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![fname],
                                        studio_delta: Some(sd),
                                    });
                                } else {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: format!("Failed restoring {} — close Rocket League and retry", fname),
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![],
                                        studio_delta: None,
                                    });
                                }
                                return;
                            }
                            match save_coalesced_to_cooked(&cdir, &fname, &arc_cl) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: fname.clone(),
                                        donor_desc: "Custom Game Text".into(),
                                        target_desc: fname.clone(),
                                        kind: "TEXT".into(),
                                        slot: "Localization".into(),
                                        ..Default::default()
                                    };
                                    let mut sd = StudioStateDelta::default();
                                    if !overrides.is_empty() {
                                        sd.text_edits = Some(ActiveTextEditsRef {
                                            target_bin: fname,
                                            overrides,
                                        });
                                    } else {
                                        sd.clear_text_edits = true;
                                    }
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: msg,
                                        swapped_pkgs: vec![rec],
                                        cleared_pkgs: vec![],
                                        studio_delta: Some(sd),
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
                if file_swapped
                    && rui
                        .add_enabled(!self.is_busy && !self.rl_running, pill_button("Restore Vanilla", CORAL))
                        .clicked()
                {
                    let lbl = cur_file.clone();
                    self.restore_target_pkg(&cur_file, &lbl);
                    self.ensure_coalesced_loaded();
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if self.coalesced_archive.is_none() {
                paint_empty_preview(
                    ui,
                    Vec2::new(ui.available_width(), 240.0),
                    "Coalesced_*.bin Unavailable",
                    "Point Game Folder to Rocket League CookedPCConsole containing Coalesced_INT.bin",
                );
                return;
            }

            let mut next_lang: Option<String> = None;
            let mut apply_pack: Option<&'static str> = None;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Lang").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                egui::ComboBox::from_id_salt("coal_lang_dd")
                    .selected_text(RichText::new(&self.coalesced_selected_file).color(TEXT_PRIMARY))
                    .width(152.0)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for l in &langs {
                            if ui.selectable_label(l == &self.coalesced_selected_file, l).clicked() {
                                next_lang = Some(l.clone());
                            }
                        }
                    });
                ui.add_space(4.0);
                for (cid, clbl) in [
                    (0usize, "Stat Callouts"),
                    (1, "Quick Chat"),
                    (2, "XP Titles"),
                    (3, "All Strings"),
                ] {
                    if segmented_btn(ui, self.coalesced_cat_idx == cid, clbl) {
                        self.coalesced_cat_idx = cid;
                    }
                }
                ui.add_space(6.0);
                if ui
                    .add(pill_button("Pack: Clean", TEXT_PRIMARY))
                    .on_hover_text("Apply crisp minimal callouts (GOAL, EPIC, DEMO, RESET)")
                    .clicked()
                {
                    apply_pack = Some("clean_minimal");
                }
                if ui
                    .add(pill_button("Pack: Hype", MINT))
                    .on_hover_text("Apply fun callouts (CLIPPED!, DENIED!, DELETED!, PEAKED!)")
                    .clicked()
                {
                    apply_pack = Some("hype_clips");
                }
            });
            ui.add_space(6.0);

            if let Some(nl) = next_lang {
                self.coalesced_selected_file = nl;
                self.coalesced_archive = None;
                self.coalesced_dirty = false;
                self.coalesced_load_attempted = false;
                self.ensure_coalesced_loaded();
            }
            if let Some(pack_id) = apply_pack {
                if let Some(ref mut arc) = self.coalesced_archive {
                    let n = apply_text_preset_pack(arc, pack_id);
                    if n > 0 {
                        self.coalesced_cat_idx = 0;
                        self.coalesced_dirty = true;
                        self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
                        self.status_is_error = false;
                        self.status_text = format!("Applied text pack ({} callouts updated — click Apply Text to write)", n);
                    } else {
                        self.status_is_error = true;
                        self.status_text = "No StatEvents entries found in selected language archive".into();
                    }
                }
            }

            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 30.0), Layout::left_to_right(Align::Center), |sui| {
                search_line(sui, &mut self.coalesced_search, "Search text, section, or key...");
            });
            ui.add_space(6.0);

            let Some(ref mut arc) = self.coalesced_archive else {
                return;
            };
            let q = self.coalesced_search.trim().to_ascii_lowercase();
            let cat = self.coalesced_cat_idx;
            let want_key = (self.coalesced_selected_file.clone(), cat, q.clone(), self.coalesced_rev);
            if self.coalesced_rows_cache_key != want_key {
                let mut rows: Vec<(usize, usize, usize)> = Vec::new();
                for (fi, f) in arc.files.iter().enumerate() {
                    let stem = coalesced_file_stem(&f.filename.text);
                    if cat == 0 && !stem.eq_ignore_ascii_case("statevents") {
                        continue;
                    }
                    if (cat == 1 || cat == 2) && !stem.eq_ignore_ascii_case("tagame") {
                        continue;
                    }
                    for (si, s) in f.sections.iter().enumerate() {
                        if cat == 1 && !s.name.text.eq_ignore_ascii_case("ChatPresets") {
                            continue;
                        }
                        if cat == 2 && !s.name.text.eq_ignore_ascii_case("XPTitles") {
                            continue;
                        }
                        for (ei, kv) in s.entries.iter().enumerate() {
                            if cat == 0 && kv.key.text != "Label" {
                                continue;
                            }
                            if !q.is_empty() {
                                let hit = kv.value.text.to_ascii_lowercase().contains(&q)
                                    || kv.key.text.to_ascii_lowercase().contains(&q)
                                    || s.name.text.to_ascii_lowercase().contains(&q);
                                if !hit {
                                    continue;
                                }
                            }
                            rows.push((fi, si, ei));
                        }
                    }
                }
                self.coalesced_cached_rows = rows;
                self.coalesced_rows_cache_key = want_key;
            }
            let rows = &self.coalesced_cached_rows;

            let ah = ui.available_height().max(200.0);
            let mut dirty_now = false;
            list_frame().show(ui, |lui| {
                if rows.is_empty() {
                    lui.set_min_size(Vec2::new(lui.available_width(), (ah - 18.0).max(150.0)));
                    paint_empty_preview(
                        lui,
                        Vec2::new(lui.available_width(), (ah - 18.0).max(150.0)),
                        "No Matching Strings",
                        "Try another search filter or category",
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("coal_rows_scroll")
                        .auto_shrink([false, false])
                        .max_height((ah - 18.0).max(150.0))
                        .show_rows(lui, 32.0, rows.len(), |sui, range| {
                            for r_idx in range {
                                let (fi, si, ei) = rows[r_idx];
                                let label_txt = {
                                    let sec = &arc.files[fi].sections[si];
                                    let ent = &sec.entries[ei];
                                    if cat == 0 {
                                        sec.name
                                            .text
                                            .trim_start_matches("Events.")
                                            .trim_end_matches(" StatEvent_TA")
                                            .to_string()
                                    } else if cat == 1 || cat == 2 {
                                        ent.key.text.clone()
                                    } else {
                                        format!("{} :: {}", sec.name.text, ent.key.text)
                                    }
                                };
                                let entry = &mut arc.files[fi].sections[si].entries[ei];
                                sui.horizontal(|rui| {
                                    rui.allocate_ui_with_layout(Vec2::new(230.0, 26.0), Layout::left_to_right(Align::Center), |kui| {
                                        kui.add(
                                            egui::Label::new(
                                                RichText::new(label_txt)
                                                    .font(FontId::monospace(10.5))
                                                    .color(TEXT_SECONDARY),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    let ew = (rui.available_width() - 12.0).max(120.0);
                                    let mut edit_buf = entry.value.text.clone();
                                    let te = egui::TextEdit::singleline(&mut edit_buf)
                                        .id(egui::Id::new(("coal_row_te", fi, si, ei)))
                                        .font(FontId::monospace(11.0))
                                        .desired_width(ew);
                                    if rui.add(te).changed() {
                                        entry.value = entry.value.with_text(edit_buf);
                                        dirty_now = true;
                                    }
                                });
                            }
                        });
                }
            });
            if dirty_now {
                self.coalesced_dirty = true;
            }
        });
    }
}
