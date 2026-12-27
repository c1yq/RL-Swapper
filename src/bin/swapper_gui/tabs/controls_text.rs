//! Controls (`TAInput.ini`) & In-Game Text / Callouts (`Coalesced_*.bin`) tabs.

use crate::*;

fn friendly_coalesced_lang(filename: &str) -> String {
    let upper = filename.to_ascii_uppercase();
    let code = upper
        .strip_prefix("COALESCED_")
        .unwrap_or(&upper)
        .strip_suffix(".BIN")
        .unwrap_or(&upper);
    match code {
        "INT" => "English".into(),
        "DEU" => "Deutsch".into(),
        "FRA" => "Français".into(),
        "ESN" => "Español (ES)".into(),
        "ESM" => "Español (LATAM)".into(),
        "ITA" => "Italiano".into(),
        "JPN" => "日本語".into(),
        "KOR" => "한국어".into(),
        "POL" => "Polski".into(),
        "PTB" => "Português".into(),
        "RUS" => "Русский".into(),
        "TUR" => "Türkçe".into(),
        "NLD" => "Nederlands".into(),
        other => other.to_string(),
    }
}

fn format_callout_name(raw: &str) -> String {
    let trimmed = raw
        .trim_start_matches("Events.")
        .trim_end_matches(" StatEvent_TA")
        .trim();
    let mut out = String::with_capacity(trimmed.len() + 6);
    let mut prev_lower = false;
    for ch in trimmed.chars() {
        if ch == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && prev_lower {
            out.push(' ');
        }
        out.push(ch);
        prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
    }
    out
}

impl RLSwapperGui {
    // ── Controller Deadzones & Bindings (`TAInput.ini`) ─────────────────────
    pub(crate) fn render_controls_ini_tab(&mut self, ui: &mut egui::Ui) {
        let ini_exists = self.inp_ini_exists;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Controls")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if self.inp_ini_readonly_now {
                ui.add_space(6.0);
                status_badge(ui, "Read-Only", LEMON, false);
            }
            if self.inp_has_backup {
                ui.add_space(4.0);
                status_badge(ui, "Backup Saved", MINT, true);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let disabled_tip = if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if !ini_exists {
                    Some("Launch Rocket League once to create the controls config file")
                } else {
                    None
                };
                if primary_cta_btn(rui, !self.is_busy && ini_exists, "Apply Controls", 124.0, disabled_tip) {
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
                if self.inp_has_backup
                    && rui
                        .add_enabled(!self.is_busy, header_button("Restore", CORAL))
                        .on_hover_text("Restore original controls config from backup")
                        .clicked()
                {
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
                if rui
                    .add_enabled(!self.is_busy, header_button("Import Config", TEXT_SECONDARY))
                    .on_hover_text("Import a Rocket League controls config (.ini)")
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new().add_filter("INI", &["ini"]).pick_file() {
                        match import_custom_input_ini(&p, self.inp_lock_readonly) {
                            Ok(msg) => {
                                let imp_nm = p
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Imported Controls")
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
                    if rui.add(header_button("Open Folder", TEXT_MUTED)).clicked() {
                        let _ = std::process::Command::new("explorer").arg(p).spawn();
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !ini_exists {
                if paint_empty_with_action(
                    ui,
                    Vec2::new(ui.available_width(), 220.0),
                    "Controls Config Not Found",
                    "Launch Rocket League once so your controls config file is created",
                    Some("Retry Scan"),
                ) {
                    if let Some((cfg, ro, bak)) = read_current_input_settings() {
                        self.inp_cfg = cfg;
                        self.inp_ini_readonly_now = ro;
                        self.inp_has_backup = bak;
                        self.inp_ini_exists = true;
                        self.status_is_error = false;
                        self.status_text = "Loaded Rocket League controls config".into();
                    } else {
                        self.inp_ini_exists = false;
                        self.status_is_error = true;
                        self.status_text = "Controls config still not found".into();
                    }
                }
                return;
            }

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Presets").font(font_sm()).color(TEXT_MUTED));
                for pid in InputPresetId::ALL {
                    let selected = self.inp_cfg.preset_label == pid.name();
                    let short_lbl = match pid {
                        InputPresetId::ProInstantTriggers => "Instant Triggers",
                        InputPresetId::FastSwivelQuickTap => "Fast Swivel",
                        InputPresetId::VanillaDefault => "Default",
                    };
                    if segmented_btn(ui, selected, short_lbl) {
                        self.inp_cfg = pid.config();
                    }
                }
                ui.add_space(6.0);
                minimal_switch(ui, &mut self.inp_lock_readonly, "Lock Read-Only");
            });
            ui.add_space(10.0);

            well_frame().show(ui, |wui| {
                wui.set_min_width(wui.available_width());
                let mut any_changed = false;
                wui.vertical(|rows_ui| {
                    rows_ui.spacing_mut().item_spacing.y = 10.0;
                    let mut slider_row = |lbl: &str,
                                          desc: &str,
                                          val: &mut f32,
                                          range: std::ops::RangeInclusive<f32>,
                                          step: f64,
                                          fmt: &str| {
                        rows_ui.horizontal(|row| {
                            row.spacing_mut().item_spacing.x = 12.0;
                            let slider_w = (row.available_width() * 0.28).clamp(130.0, 210.0);
                            let val_w = 54.0;
                            let left_w = (row.available_width() - slider_w - val_w - 28.0).max(160.0);
                            row.allocate_ui_with_layout(
                                Vec2::new(left_w, 30.0),
                                Layout::top_down(Align::LEFT),
                                |lui| {
                                    lui.spacing_mut().item_spacing.y = 1.0;
                                    lui.add(
                                        egui::Label::new(
                                            RichText::new(lbl).font(font_md()).color(TEXT_PRIMARY),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    );
                                    lui.add(
                                        egui::Label::new(
                                            RichText::new(desc).font(font_xs()).color(TEXT_MUTED),
                                        )
                                        .truncate()
                                        .selectable(false),
                                    )
                                    .on_hover_text(desc);
                                },
                            );

                            row.scope(|sui| {
                                sui.spacing_mut().slider_width = slider_w;
                                if sui
                                    .add(
                                        egui::Slider::new(val, range)
                                            .step_by(step)
                                            .show_value(false),
                                    )
                                    .changed()
                                {
                                    any_changed = true;
                                }
                            });

                            row.allocate_ui_with_layout(
                                Vec2::new(val_w, 30.0),
                                Layout::right_to_left(Align::Center),
                                |vui| {
                                    vui.label(
                                        RichText::new(fmt.to_string())
                                            .font(font_md())
                                            .color(MINT),
                                    );
                                },
                            );
                        });
                    };

                    let tr_txt = format!("{:.2}", self.inp_cfg.trigger_deadzone);
                    slider_row(
                        "Trigger Deadzone (L2 / R2)",
                        "Lower values engage throttle and brake sooner (0.01-0.03 = instant)",
                        &mut self.inp_cfg.trigger_deadzone,
                        0.00..=0.30,
                        0.01,
                        &tr_txt,
                    );

                    let ls_txt = format!("{:.1}", self.inp_cfg.look_scale);
                    slider_row(
                        "Camera Swivel Base Scale",
                        "Base multiplier applied before in-game Swivel Speed (default 20.0)",
                        &mut self.inp_cfg.look_scale,
                        5.0..=40.0,
                        0.5,
                        &ls_txt,
                    );

                    let tap_txt = format!("{:.2}s", self.inp_cfg.tap_time);
                    slider_row(
                        "Tap vs. Hold Threshold",
                        "Hold duration before tap/hold bindings trigger their Hold action",
                        &mut self.inp_cfg.tap_time,
                        0.10..=0.80,
                        0.01,
                        &tap_txt,
                    );

                    let dt_txt = format!("{:.2}s", self.inp_cfg.double_tap_time);
                    slider_row(
                        "Double-Tap Window",
                        "Maximum time between presses for double-tap bindings (default 0.25s)",
                        &mut self.inp_cfg.double_tap_time,
                        0.10..=0.50,
                        0.01,
                        &dt_txt,
                    );

                    rows_ui.add_space(4.0);
                    rows_ui.horizontal(|row| {
                        if minimal_switch(
                            row,
                            &mut self.inp_cfg.raw_mouse_input,
                            "Raw Mouse Input (disable mouse smoothing)",
                        ) {
                            any_changed = true;
                        }
                    });
                });
                if any_changed {
                    self.inp_cfg.preset_label = "Custom Controls".into();
                }
            });

            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Set stick deadzone and steering sensitivity inside Rocket League -> Controls; custom keybindings are kept intact.",
                    )
                    .font(font_xs())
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
                || !self
                    .coalesced_langs
                    .iter()
                    .any(|l| l.eq_ignore_ascii_case(&self.coalesced_selected_file))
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
            ui.label(
                RichText::new("Game Text")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if self.coalesced_dirty {
                ui.add_space(6.0);
                status_badge(ui, "Unsaved Edits", LEMON, true);
            } else if file_swapped {
                ui.add_space(6.0);
                status_badge(ui, "Customized", MINT, true);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_save = !self.is_busy
                    && !self.rl_running
                    && self.coalesced_archive.is_some()
                    && !cur_file.is_empty()
                    && self.coalesced_dirty;
                let disabled_tip = if self.rl_running {
                    Some("Close Rocket League before applying text changes")
                } else if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if self.coalesced_archive.is_none() {
                    Some("Select your Rocket League folder first")
                } else if !self.coalesced_dirty {
                    Some("Edit a phrase or choose a callout pack first")
                } else {
                    None
                };
                if primary_cta_btn(rui, can_save, "Apply Text", 112.0, disabled_tip) {
                    if let Some(arc_cl) = self.coalesced_archive.clone() {
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        let fname = cur_file.clone();
                        self.spawn_op_with_repaint(move |tx| {
                            let target_p = cdir.join(&fname);
                            let had_bak = package_needs_restore(&target_p);
                            let base_arc = match load_pristine_coalesced_from_cooked(&cdir, &fname) {
                                Ok(arc) => arc,
                                Err(e) => {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: format!("Failed reading original {} for diff: {}", fname, e),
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
                                if let Some(bf) = base_arc
                                    .files
                                    .iter()
                                    .find(|bf| bf.filename.text.eq_ignore_ascii_case(&f.filename.text))
                                {
                                    for s in &f.sections {
                                        if let Some(bs) = bf
                                            .sections
                                            .iter()
                                            .find(|bs| bs.name.text.eq_ignore_ascii_case(&s.name.text))
                                        {
                                            for (ei, kv) in s.entries.iter().enumerate() {
                                                let base_entry = bs
                                                    .entries
                                                    .get(ei)
                                                    .filter(|bkv| bkv.key.text == kv.key.text)
                                                    .or_else(|| {
                                                        bs.entries
                                                            .iter()
                                                            .find(|bkv| bkv.key.text == kv.key.text)
                                                    });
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
                                    message: "No changes from default text".into(),
                                    swapped_pkgs: vec![],
                                    cleared_pkgs: vec![],
                                    studio_delta: Some(sd),
                                });
                                return;
                            }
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
                                        message: format!(
                                            "Restored {} to original game text (no edits remaining)",
                                            fname
                                        ),
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: vec![fname],
                                        studio_delta: Some(sd),
                                    });
                                } else {
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: false,
                                        message: format!(
                                            "Failed restoring {} — close Rocket League and retry",
                                            fname
                                        ),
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
                if self.coalesced_dirty
                    && rui
                        .add_enabled(!self.is_busy, header_button("Discard Edits", TEXT_SECONDARY))
                        .clicked()
                {
                    self.coalesced_archive = None;
                    self.coalesced_dirty = false;
                    self.coalesced_load_attempted = false;
                    self.ensure_coalesced_loaded();
                }
                if file_swapped
                    && rui
                        .add_enabled(!self.is_busy && !self.rl_running, header_button("Restore Default", CORAL))
                        .clicked()
                {
                    let lbl = friendly_coalesced_lang(&cur_file);
                    self.restore_target_pkg(&cur_file, &lbl);
                    self.ensure_coalesced_loaded();
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if self.coalesced_archive.is_none() {
                if paint_empty_with_action(
                    ui,
                    Vec2::new(ui.available_width(), 240.0),
                    "Game Text Unavailable",
                    "Select your Rocket League folder to edit in-game callouts and text",
                    Some("Choose Folder"),
                ) {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.apply_cooked_dir(folder);
                    }
                }
                return;
            }

            let mut next_lang: Option<String> = None;
            let mut apply_pack: Option<&'static str> = None;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Language").font(font_sm()).color(TEXT_MUTED));
                let cur_lang_lbl = friendly_coalesced_lang(&self.coalesced_selected_file);
                egui::ComboBox::from_id_salt("coal_lang_dd")
                    .selected_text(RichText::new(&cur_lang_lbl).font(font_sm()).color(TEXT_PRIMARY))
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for l in &langs {
                            let disp = friendly_coalesced_lang(l);
                            if ui
                                .selectable_label(l == &self.coalesced_selected_file, disp)
                                .clicked()
                            {
                                next_lang = Some(l.clone());
                            }
                        }
                    });
                ui.add_space(4.0);
                for (cid, clbl) in [
                    (0usize, "Callouts"),
                    (1, "Quick Chat"),
                    (2, "Titles"),
                    (3, "All"),
                ] {
                    if segmented_btn(ui, self.coalesced_cat_idx == cid, clbl) {
                        self.coalesced_cat_idx = cid;
                    }
                }
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("coal_pack_dd")
                    .selected_text(RichText::new("Callout Pack").font(font_sm()).color(TEXT_SECONDARY))
                    .width(114.0)
                    .show_ui(ui, |dui| {
                        dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if dui
                            .selectable_label(false, "Clean  (GOAL, EPIC, DEMO)")
                            .clicked()
                        {
                            apply_pack = Some("clean_minimal");
                        }
                        if dui
                            .selectable_label(false, "Hype  (CLIPPED!, DENIED!)")
                            .clicked()
                        {
                            apply_pack = Some("hype_clips");
                        }
                    });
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
                        self.status_text = format!(
                            "Loaded callout pack ({} phrases updated — click Apply Text to save)",
                            n
                        );
                    } else {
                        self.status_is_error = true;
                        self.status_text = "No callout entries found in the selected language".into();
                    }
                }
            }

            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 30.0),
                Layout::left_to_right(Align::Center),
                |sui| {
                    search_line(sui, &mut self.coalesced_search, "Search callouts or phrases...");
                },
            );
            ui.add_space(6.0);

            let Some(ref mut arc) = self.coalesced_archive else {
                return;
            };
            let q = self.coalesced_search.trim().to_lowercase();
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
                                let hit = contains_case_insensitive_low(&kv.value.text, &q)
                                    || contains_case_insensitive_low(&kv.key.text, &q)
                                    || contains_case_insensitive_low(&s.name.text, &q);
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
            let mut clear_search = false;
            let has_search = !self.coalesced_search.trim().is_empty();
            list_frame().show(ui, |lui| {
                if rows.is_empty() {
                    lui.set_min_size(Vec2::new(lui.available_width(), (ah - 18.0).max(150.0)));
                    if paint_empty_with_action(
                        lui,
                        Vec2::new(lui.available_width(), (ah - 18.0).max(150.0)),
                        "No Matching Text",
                        "Try another search term or switch categories",
                        if has_search { Some("Clear Search") } else { None },
                    ) {
                        clear_search = true;
                    }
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
                                        format_callout_name(&sec.name.text)
                                    } else if cat == 1 || cat == 2 {
                                        format_callout_name(&ent.key.text)
                                    } else {
                                        format!("{} · {}", sec.name.text, ent.key.text)
                                    }
                                };
                                let entry = &mut arc.files[fi].sections[si].entries[ei];
                                sui.horizontal(|rui| {
                                    let lbl_w = (rui.available_width() * 0.28).clamp(130.0, 210.0);
                                    rui.allocate_ui_with_layout(
                                        Vec2::new(lbl_w, CTRL_H),
                                        Layout::left_to_right(Align::Center),
                                        |kui| {
                                            kui.set_min_width(lbl_w);
                                            kui.add(
                                                egui::Label::new(
                                                    RichText::new(&label_txt)
                                                        .font(font_sm())
                                                        .color(TEXT_SECONDARY),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(&label_txt);
                                        },
                                    );
                                    let ew = (rui.available_width() - 12.0).max(120.0);
                                    let mut edit_buf = entry.value.text.clone();
                                    let te = egui::TextEdit::singleline(&mut edit_buf)
                                        .id(egui::Id::new(("coal_row_te", fi, si, ei)))
                                        .font(font_md())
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
            if clear_search {
                self.coalesced_search.clear();
            }
            if dirty_now {
                self.coalesced_dirty = true;
            }
        });
    }
}
