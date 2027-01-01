//! Custom Arena Skybox Studio (Procedural Night/Space/Sunset skies & custom panoramas).

use crate::*;

impl RLSwapperGui {
    pub(crate) fn render_skyboxes_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.sky_custom_img.is_none() {
            let preset_nm = SKY_PRESETS.get(self.sky_preset_idx).copied().unwrap_or(SKY_PRESETS[0]);
            self.sky_custom_img = Some(generate_procedural_sky(preset_nm, 2048, 1024));
            self.sky_label = preset_nm.into();
            self.sky_mapping_mode = SkyMappingMode::Panorama360;
            self.sky_preview_dirty = true;
        }
        if self.sky_arenas.is_empty() && self.cooked_dir_exists {
            self.sky_arenas = list_sky_arenas(Path::new(&self.cooked_dir));
        }

        let q = self.sky_search.trim().to_lowercase();
        let filtered_idxs: Vec<usize> = self
            .sky_arenas
            .iter()
            .enumerate()
            .filter(|(_, (title, pkg))| {
                q.is_empty()
                    || contains_case_insensitive_low(title, &q)
                    || contains_case_insensitive_low(pkg, &q)
            })
            .map(|(i, _)| i)
            .collect();
        if self.sky_selected_idx >= filtered_idxs.len() {
            self.sky_selected_idx = 0;
        }
        let sel_arena = filtered_idxs
            .get(self.sky_selected_idx)
            .and_then(|&ri| self.sky_arenas.get(ri))
            .cloned();

        let mut trigger_single: Option<(String, String)> = None;
        let mut trigger_batch = false;

        ui.horizontal(|ui| {
            ui.label(RichText::new("Arena Skyboxes").font(font_xl()).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_edit = !self.is_busy && !self.rl_running && self.cooked_dir_exists && self.sky_custom_img.is_some();
                let apply_lbl = if self.is_busy { "Applying..." } else { "Apply Arena" };
                let dis_tip = if self.rl_running {
                    Some("Close Rocket League before applying skyboxes")
                } else if !self.cooked_dir_exists {
                    Some("Select your Rocket League folder first")
                } else {
                    None
                };
                if primary_cta_btn(rui, can_edit && sel_arena.is_some(), apply_lbl, 116.0, dis_tip) {
                    trigger_single = sel_arena.clone();
                }
                let batch_lbl = format!("Apply All ({})", self.sky_arenas.len());
                if rui
                    .add_enabled(can_edit && !self.sky_arenas.is_empty(), header_button(&batch_lbl, TEXT_PRIMARY))
                    .on_hover_text("Apply this skybox to every Rocket League arena")
                    .clicked()
                {
                    trigger_batch = true;
                }
                if let Some((ref title, ref pkg)) = sel_arena {
                    let any_swapped = self.is_pkg_swapped(pkg)
                        || sky_lighting_companion_pkg(pkg).is_some_and(|c| self.is_pkg_swapped(c));
                    if any_swapped {
                        let can_r = !self.is_busy && !self.rl_running;
                        let resp = rui.add_enabled(can_r, header_button("Reset Arena", CORAL));
                        if !can_r && self.rl_running {
                            resp.clone().on_disabled_hover_text("Close Rocket League first");
                        }
                        if resp.clicked() {
                            if self.is_pkg_swapped(pkg) {
                                self.restore_target_pkg(pkg, title);
                            }
                            if let Some(comp) = sky_lighting_companion_pkg(pkg) {
                                if self.is_pkg_swapped(comp) {
                                    self.restore_target_pkg(comp, &format!("{} (Lighting)", title));
                                }
                            }
                        }
                    }
                }
            });
        });
        ui.add_space(10.0);

        if self.sky_preview_dirty || self.sky_preview_tex.is_none() || self.sky_palette_preview.is_none() {
            if let Some(ref im) = self.sky_custom_img {
                let mut prev = image::DynamicImage::ImageRgba8(im.clone())
                    .resize_exact(512, 256, FilterType::Triangle)
                    .to_rgba8();
                let b = self.sky_brightness.clamp(0.2, 2.5);
                if (b - 1.0).abs() > 0.01 {
                    for px in prev.pixels_mut() {
                        px.0[0] = ((px.0[0] as f32) * b).clamp(0.0, 255.0) as u8;
                        px.0[1] = ((px.0[1] as f32) * b).clamp(0.0, 255.0) as u8;
                        px.0[2] = ((px.0[2] as f32) * b).clamp(0.0, 255.0) as u8;
                    }
                }
                self.sky_palette_preview = Some(analyze_sky_lighting_palette(&prev));
                self.sky_preview_tex = Some(ctx.load_texture("sky_studio_prev", rgba_to_egui_image(&prev), TextureOptions::LINEAR));
            }
            self.sky_preview_dirty = false;
        }

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|hui| {
                hui.label(RichText::new("Preset").font(font_sm()).color(TEXT_MUTED));
                let mut picked_preset: Option<usize> = None;
                egui::ComboBox::from_id_salt("sky_preset_dd")
                    .selected_text(RichText::new(&self.sky_label).color(TEXT_PRIMARY))
                    .width(190.0)
                    .show_ui(hui, |dui| {
                        dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for (i, &p) in SKY_PRESETS.iter().enumerate() {
                            let sel = self.sky_preset_idx == i && self.sky_label == p;
                            if dui.selectable_label(sel, p).clicked() {
                                picked_preset = Some(i);
                            }
                        }
                    });
                if let Some(i) = picked_preset {
                    let p = SKY_PRESETS[i];
                    self.sky_preset_idx = i;
                    self.sky_custom_img = Some(generate_procedural_sky(p, 2048, 1024));
                    self.sky_label = p.into();
                    self.sky_mapping_mode = SkyMappingMode::Panorama360;
                    self.sky_preview_dirty = true;
                }
                if hui.add(pill_button("Choose Image", TEXT_PRIMARY)).clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Sky Image", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    {
                        match image::open(&p) {
                            Ok(im) => {
                                let rgba = im.to_rgba8();
                                let lbl = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Custom Sky").to_string();
                                let _ = save_custom_image_to_library("Skies", &lbl, &rgba);
                                self.saved_skies_at = None;
                                self.sky_custom_img = Some(rgba);
                                self.sky_label = lbl;
                                self.sky_mapping_mode = SkyMappingMode::DomeCap;
                                self.sky_preview_dirty = true;
                                self.status_is_error = false;
                            }
                            Err(e) => {
                                self.status_is_error = true;
                                self.status_text = format!("Could not load sky image: {e}");
                            }
                        }
                    }
                }
                if self.saved_skies_at.map_or(true, |t| t.elapsed() > Duration::from_secs(3)) {
                    self.saved_skies_cache = list_saved_custom_images("Skies");
                    self.saved_skies_at = Some(Instant::now());
                }
                if !self.saved_skies_cache.is_empty() {
                    let mut picked: Option<(String, PathBuf)> = None;
                    egui::ComboBox::from_id_salt("saved_skies_dd")
                        .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                        .width(110.0)
                        .show_ui(hui, |dui| {
                            dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (nm, p) in &self.saved_skies_cache {
                                if dui.selectable_label(false, nm).clicked() {
                                    picked = Some((nm.clone(), p.clone()));
                                }
                            }
                        });
                    if let Some((nm, p)) = picked {
                        if let Ok(im) = image::open(&p) {
                            self.sky_custom_img = Some(im.to_rgba8());
                            self.sky_label = nm;
                            self.sky_mapping_mode = SkyMappingMode::DomeCap;
                            self.sky_preview_dirty = true;
                        }
                    }
                }
            });
            ui.add_space(10.0);

            let mut pick_arena = None;
            let mut clear_sky_search = false;
            let active_swaps = &self.state.active_swaps;
            let health_bak_set = &self.health_bak_set;
            let sel_idx = self.sky_selected_idx;
            let has_arenas = !self.sky_arenas.is_empty();

            ui.columns(2, |cols| {
                cols[0].vertical(|ui| {
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        if let Some(ref tex) = self.sky_preview_tex {
                            let w = wui.available_width().clamp(180.0, 440.0);
                            wui.image((tex.id(), Vec2::new(w, w * 0.48)));
                        }
                    });
                    ui.add_space(8.0);
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        wui.horizontal(|hui| {
                            let br_resp = hui
                                .add(egui::Label::new(RichText::new("Brightness").font(font_sm()).color(TEXT_SECONDARY)).sense(Sense::click()))
                                .on_hover_text("Click to reset brightness to 1.00");
                            if br_resp.hovered() {
                                hui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if br_resp.clicked() {
                                self.sky_brightness = 1.0;
                                self.sky_preview_dirty = true;
                            }
                            if hui
                                .add(egui::Slider::new(&mut self.sky_brightness, 0.30..=2.00).fixed_decimals(2))
                                .changed()
                            {
                                self.sky_preview_dirty = true;
                            }
                        });
                        wui.add_space(6.0);
                        wui.horizontal_wrapped(|mh| {
                            mh.label(RichText::new("Sky Fit").font(font_sm()).color(TEXT_SECONDARY));
                            if segmented_btn(mh, self.sky_mapping_mode == SkyMappingMode::DomeCap, "Standard Image") {
                                self.sky_mapping_mode = SkyMappingMode::DomeCap;
                            }
                            if segmented_btn(mh, self.sky_mapping_mode == SkyMappingMode::Panorama360, "360° Panorama") {
                                self.sky_mapping_mode = SkyMappingMode::Panorama360;
                            }
                        });
                        wui.add_space(6.0);
                        minimal_switch(wui, &mut self.sky_hide_clouds, "Hide Arena Clouds & Haze");
                        wui.add_space(4.0);
                        minimal_switch(wui, &mut self.sky_match_lighting, "Match Arena Lighting & Fog");
                        if self.sky_match_lighting {
                            if let Some(pal) = self.sky_palette_preview {
                                wui.add_space(6.0);
                                wui.horizontal(|sh| {
                                    for (nm, rgb) in [
                                        ("Sky", pal.zenith_rgb),
                                        ("Sun", pal.key_rgb),
                                        ("Fog", pal.horizon_rgb),
                                    ] {
                                        color_chip(sh, Color32::from_rgb(rgb[0], rgb[1], rgb[2]), 12.0);
                                        sh.label(RichText::new(nm).font(font_xs()).color(TEXT_SECONDARY));
                                        sh.add_space(8.0);
                                    }
                                });
                            }
                        }
                    });
                });

                cols[1].vertical(|ui| {
                    ui.horizontal(|hui| {
                        hui.label(RichText::new("Target Arenas").font(font_md()).color(TEXT_PRIMARY));
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(
                                RichText::new(format!("{}", filtered_idxs.len()))
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    search_line(ui, &mut self.sky_search, "Search arena name...");
                    ui.add_space(6.0);
                    let list_h = (ui.available_height() - 16.0).max(140.0);
                    list_frame().show(ui, |lui| {
                        if filtered_idxs.is_empty() {
                            lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                            if paint_empty_with_action(
                                lui,
                                Vec2::new(lui.available_width(), list_h),
                                if has_arenas { "No Matching Arenas" } else { "No Arenas Found" },
                                if has_arenas { "Try a different search term" } else { "Select your Rocket League folder first" },
                                if has_arenas { Some("Clear Search") } else { None },
                            ) {
                                clear_sky_search = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("sky_arenas_scroll")
                                .max_height(list_h)
                                .show_rows(lui, ROW_H_COMPACT, filtered_idxs.len(), |sui, range| {
                                    for pos in range {
                                        let ri = filtered_idxs[pos];
                                        let (ref title, ref pkg) = self.sky_arenas[ri];
                                        let swapped = is_pkg_swapped_cached(pkg, active_swaps, health_bak_set)
                                            || sky_lighting_companion_pkg(pkg)
                                                .is_some_and(|c| is_pkg_swapped_cached(c, active_swaps, health_bak_set));
                                        let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                        if minimal_row(sui, sel_idx == pos, ROW_H_COMPACT, None, 0.0, title, tag) {
                                            pick_arena = Some(pos);
                                        }
                                    }
                                });
                        }
                    });
                });
            });

            if clear_sky_search {
                self.sky_search.clear();
            }
            if let Some(pos) = pick_arena {
                self.sky_selected_idx = pos;
            }
        });

        if let Some((title, pkg)) = trigger_single {
            if let Some(img) = self.sky_custom_img.clone() {
                self.is_busy = true;
                self.status_is_error = false;
                self.status_text = format!("Applying '{}' to {}...", self.sky_label, title);
                let cdir = PathBuf::from(&self.cooked_dir);
                let lbl = self.sky_label.clone();
                let bright = self.sky_brightness;
                let hide = self.sky_hide_clouds;
                let match_light = self.sky_match_lighting;
                let mapping = self.sky_mapping_mode;
                let sky_owned_comp = sky_lighting_companion_pkg(&pkg).and_then(|comp| {
                    self.state
                        .active_swaps
                        .get(&comp.to_ascii_lowercase())
                        .filter(|r| r.kind == "SKY")
                        .map(|r| r.target_pkg.clone())
                });
                self.spawn_op_with_repaint(move |tx| {
                    match inject_custom_sky_into_arena_with_mapping(&cdir, &pkg, &img, bright, hide, match_light, mapping) {
                        Ok((msg, mod_pkgs)) => {
                            // Push companion lighting UPKs BEFORE primary skybox UPK so primary sits on top
                            // of swap_history and Undo restores both skybox + companion lighting together.
                            let mut recs: Vec<ActiveSwapRecord> = Vec::with_capacity(mod_pkgs.len());
                            for mpkg in mod_pkgs.iter().skip(1) {
                                recs.push(ActiveSwapRecord {
                                    target_pkg: mpkg.clone(),
                                    donor_desc: lbl.clone(),
                                    target_desc: format!("{} (Lighting)", title),
                                    kind: "SKY".into(),
                                    slot: "Arena Lighting".into(),
                                    ..Default::default()
                                });
                            }
                            if let Some(primary_pkg) = mod_pkgs.first() {
                                recs.push(ActiveSwapRecord {
                                    target_pkg: primary_pkg.clone(),
                                    donor_desc: lbl.clone(),
                                    target_desc: title.clone(),
                                    kind: "SKY".into(),
                                    slot: "Arena Skybox".into(),
                                    ..Default::default()
                                });
                            }
                            let mut cleared_pkgs = Vec::new();
                            if !match_light {
                                if let Some(comp_pkg) = sky_owned_comp {
                                    let comp_p = cdir.join(&comp_pkg);
                                    if restore_single_package(&comp_p) {
                                        cleared_pkgs.push(comp_pkg);
                                    }
                                }
                            }
                            let mut sd = StudioStateDelta::default();
                            if let Some(f) = save_studio_png_file("sky.png", &img, 4096) {
                                sd.sky = Some(ActiveCustomSkyRef {
                                    label: lbl,
                                    target_pkgs: vec![(title, pkg)],
                                    image_file: f,
                                    brightness: bright,
                                    hide_clouds: hide,
                                    match_lighting: match_light,
                                    mapping_mode: mapping,
                                });
                            }
                            let _ = tx.send(WorkerEvent::OperationDone {
                                success: true,
                                message: msg,
                                swapped_pkgs: recs,
                                cleared_pkgs,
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
        } else if trigger_batch {
            if let Some(img) = self.sky_custom_img.clone() {
                let arenas = self.sky_arenas.clone();
                let total_arenas = arenas.len();
                self.is_busy = true;
                self.op_progress = Some((0, total_arenas, format!("Starting '{}' across {} arenas...", self.sky_label, total_arenas)));
                self.status_is_error = false;
                self.status_text = format!("Applying '{}' across {} arenas...", self.sky_label, total_arenas);
                let cdir = PathBuf::from(&self.cooked_dir);
                let lbl = self.sky_label.clone();
                let bright = self.sky_brightness;
                let hide = self.sky_hide_clouds;
                let match_light = self.sky_match_lighting;
                let mapping = self.sky_mapping_mode;
                let sky_owned_comps: HashMap<String, String> = self
                    .state
                    .active_swaps
                    .iter()
                    .filter(|(_, r)| r.kind == "SKY" && r.slot == "Arena Lighting")
                    .map(|(k, r)| (k.clone(), r.target_pkg.clone()))
                    .collect();
                self.spawn_op_with_progress(move |tx, ctx| {
                    match inject_custom_sky_batch_with_mapping(&cdir, &arenas, &img, bright, hide, match_light, mapping, |done, total, title| {
                        let _ = tx.send(WorkerEvent::OperationProgress {
                            done,
                            total,
                            label: format!("Skybox: {}", title),
                        });
                        if let Some(ref c) = ctx {
                            c.request_repaint();
                        }
                    }) {
                        Ok((succ, companions, skips)) => {
                            let mut recs: Vec<ActiveSwapRecord> = Vec::with_capacity(companions.len() + succ.len());
                            for (title, pkg) in &companions {
                                recs.push(ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: lbl.clone(),
                                    target_desc: title.clone(),
                                    kind: "SKY".into(),
                                    slot: "Arena Lighting".into(),
                                    ..Default::default()
                                });
                            }
                            for (title, pkg) in &succ {
                                recs.push(ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: lbl.clone(),
                                    target_desc: title.clone(),
                                    kind: "SKY".into(),
                                    slot: "Arena Skybox".into(),
                                    ..Default::default()
                                });
                            }
                            let mut sd = StudioStateDelta::default();
                            if !succ.is_empty() {
                                if let Some(f) = save_studio_png_file("sky.png", &img, 4096) {
                                    sd.sky = Some(ActiveCustomSkyRef {
                                        label: lbl,
                                        target_pkgs: succ.clone(),
                                        image_file: f,
                                        brightness: bright,
                                        hide_clouds: hide,
                                        match_lighting: match_light,
                                        mapping_mode: mapping,
                                    });
                                }
                            }
                            let mut cleared_pkgs = Vec::new();
                            if !match_light {
                                for (_, apkg) in &succ {
                                    if let Some(comp) = sky_lighting_companion_pkg(apkg) {
                                        if let Some(comp_orig) = sky_owned_comps.get(&comp.to_ascii_lowercase()) {
                                            if !cleared_pkgs.iter().any(|p: &String| p.eq_ignore_ascii_case(comp_orig)) {
                                                let comp_p = cdir.join(comp_orig);
                                                if restore_single_package(&comp_p) {
                                                    cleared_pkgs.push(comp_orig.clone());
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let msg = if skips.is_empty() {
                                format!("Applied custom sky to {} arena(s)", succ.len())
                            } else {
                                format!("Applied sky to {} arena(s) ({} skipped)", succ.len(), skips.len())
                            };
                            let sd_opt = (!succ.is_empty() || !cleared_pkgs.is_empty()).then_some(sd);
                            let _ = tx.send(WorkerEvent::OperationDone {
                                success: !succ.is_empty(),
                                message: msg,
                                swapped_pkgs: recs,
                                cleared_pkgs,
                                studio_delta: sd_opt.map(Box::new),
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
}
