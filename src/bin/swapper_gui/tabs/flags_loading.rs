//! Custom Antenna Flags & 16:9 Loading Screens Studio.

use crate::*;

impl RLSwapperGui {
    // ── 5C. Custom Antenna Flags & Loading Screens ───────────────────────────
    pub(crate) fn render_flags_and_loading_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let fq_low = self.flag_search.to_lowercase();
        if self.flag_search_cache_key.as_deref() != Some(fq_low.as_str()) {
            self.cached_flag_antenna_idxs = self
                .items_by_slot
                .get("Antenna")
                .map(|list| {
                    list.iter()
                        .enumerate()
                        .filter(|(_, it)| {
                            fq_low.is_empty()
                                || it.product.to_lowercase().contains(&fq_low)
                                || it.asset_package.to_lowercase().contains(&fq_low)
                        })
                        .map(|(i, _)| i)
                        .collect()
                })
                .unwrap_or_default();
            self.flag_search_cache_key = Some(fq_low);
        }
        if self.flag_target_idx >= self.cached_flag_antenna_idxs.len() {
            self.flag_target_idx = 0;
        }
        if self.loading_target_idx >= self.loading_targets.len() {
            self.loading_target_idx = 0;
        }
        let sel_antenna = self
            .cached_flag_antenna_idxs
            .get(self.flag_target_idx)
            .and_then(|&ri| self.items_by_slot.get("Antenna").and_then(|v| v.get(ri)))
            .cloned();
        let sel_loading = self.loading_targets.get(self.loading_target_idx).cloned();
        if self.fl_mode > 1 {
            self.fl_mode = 0;
        }

        let any_loading_active = self.state.active_swaps.values().any(|r| r.kind == "LOADING")
            || self.is_pkg_swapped("GFx_LoadingScreen_SF.upk")
            || self
                .loading_targets
                .iter()
                .any(|(_, p)| p != "__ALL_MAP_IMAGES__" && self.is_pkg_swapped(p));

        ui.horizontal(|ui| {
            if segmented_btn(ui, self.fl_mode == 0, "Antenna Flag") {
                self.fl_mode = 0;
            }
            if segmented_btn(ui, self.fl_mode == 1, "Loading Screen") {
                self.fl_mode = 1;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if self.fl_mode == 0 {
                    let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && sel_antenna.is_some() && self.flag_custom_img.is_some();
                    let dis_tip = if self.rl_running {
                        Some("Close Rocket League before applying flag changes")
                    } else if !self.cooked_dir_exists {
                        Some("Select your Rocket League folder first")
                    } else if self.flag_custom_img.is_none() {
                        Some("Choose an image first")
                    } else {
                        None
                    };
                    if primary_cta_btn(
                        rui,
                        can_apply,
                        if self.is_busy { "Applying..." } else { "Apply Flag" },
                        108.0,
                        dis_tip,
                    ) {
                        if let (Some(ant), Some(img)) = (sel_antenna.clone(), self.flag_custom_img.clone()) {
                            let _ = save_custom_image_to_library("Flags", &ant.product, &img);
                            self.saved_flags_at = None;
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| match inject_custom_antenna_flag(&cdir, &ant, &img) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: ant.asset_package.clone(),
                                        donor_desc: "Custom Flag".into(),
                                        target_desc: ant.product.clone(),
                                        kind: "FLAG".into(),
                                        slot: "Antenna".into(),
                                        donor_pkg: String::new(),
                                        donor_asset_path: String::new(),
                                        target_asset_path: ant.asset_path.clone(),
                                        paint_hex: None,
                                        paint_name: None,
                                        strip_paint: false,
                                        ..Default::default()
                                    };
                                    let mut sd = StudioStateDelta::default();
                                    if let Some(f) = save_studio_png_file("flag.png", &img, 2048) {
                                        sd.flag = Some(ActiveCustomFlagRef {
                                            antenna_pkg: ant.asset_package.clone(),
                                            antenna_desc: ant.product.clone(),
                                            antenna_asset_path: ant.asset_path,
                                            image_file: f,
                                        });
                                    }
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
                    }
                    if let Some(ref ant) = sel_antenna {
                        if self.is_pkg_swapped(&ant.asset_package) {
                            let can_r = !self.is_busy && !self.rl_running;
                            let resp = rui.add_enabled(can_r, header_button("Reset", CORAL));
                            if !can_r && self.rl_running {
                                resp.clone().on_disabled_hover_text("Close Rocket League first");
                            }
                            if resp.clicked() {
                                self.restore_target_pkg(&ant.asset_package, &ant.product);
                            }
                        }
                    }
                } else if self.fl_mode == 1 {
                    let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && sel_loading.is_some();
                    let dis_tip = if self.rl_running {
                        Some("Close Rocket League before applying loading screen changes")
                    } else if !self.cooked_dir_exists {
                        Some("Select your Rocket League folder first")
                    } else {
                        None
                    };
                    if primary_cta_btn(
                        rui,
                        can_apply,
                        if self.is_busy { "Applying..." } else { "Apply Screen" },
                        116.0,
                        dis_tip,
                    ) {
                        if let Some((lbl, pkg_or_all)) = sel_loading.clone() {
                            let img_ready = self
                                .loading_custom_img
                                .clone()
                                .unwrap_or_else(|| generate_procedural_sky("Neon Synth Sunset", 2048, 1152));
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            self.spawn_op_with_repaint(move |tx| match inject_custom_loading_screen(&cdir, &pkg_or_all, &img_ready) {
                                Ok((msg, mod_pkgs)) => {
                                    let recs: Vec<ActiveSwapRecord> = mod_pkgs
                                        .into_iter()
                                        .map(|mp| {
                                            let friendly = if pkg_or_all == "__ALL_MAP_IMAGES__" {
                                                if mp.eq_ignore_ascii_case("GFx_LoadingScreen_SF.upk") {
                                                    "Main Loading Screen".into()
                                                } else {
                                                    "Arena Loading Screen".into()
                                                }
                                            } else {
                                                lbl.clone()
                                            };
                                            ActiveSwapRecord {
                                                target_pkg: mp,
                                                donor_desc: "Custom Loading Screen".into(),
                                                target_desc: friendly,
                                                kind: "LOADING".into(),
                                                slot: String::new(),
                                                donor_pkg: String::new(),
                                                donor_asset_path: String::new(),
                                                target_asset_path: String::new(),
                                                paint_hex: None,
                                                paint_name: None,
                                                strip_paint: false,
                                                ..Default::default()
                                            }
                                        })
                                        .collect();
                                    let mut sd = StudioStateDelta::default();
                                    if let Some(f) = save_studio_png_file("loading.png", &img_ready, 2048) {
                                        sd.loading = Some(ActiveCustomLoadingRef {
                                            target_pkg: pkg_or_all.clone(),
                                            target_desc: lbl,
                                            image_file: f,
                                        });
                                    }
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: true,
                                        message: msg,
                                        swapped_pkgs: recs,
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
                    }
                    if let Some((ref lbl, ref pkg)) = sel_loading {
                        if pkg == "__ALL_MAP_IMAGES__" {
                            if any_loading_active && rui.add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, header_button("Reset All", CORAL)).clicked() {
                                let mut to_reset: Vec<String> = self
                                    .loading_targets
                                    .iter()
                                    .filter(|(_, p)| p != "__ALL_MAP_IMAGES__" && self.is_pkg_swapped(p))
                                    .map(|(_, p)| p.clone())
                                    .collect();
                                for r in self.state.active_swaps.values().filter(|r| r.kind == "LOADING") {
                                    if !to_reset.iter().any(|p| p.eq_ignore_ascii_case(&r.target_pkg)) {
                                        to_reset.push(r.target_pkg.clone());
                                    }
                                }
                                if !to_reset.is_empty() {
                                    let cdir = PathBuf::from(&self.cooked_dir);
                                    self.is_busy = true;
                                    self.status_is_error = false;
                                    self.status_text = format!("Restoring {} loading screen(s)...", to_reset.len());
                                    self.spawn_op_with_repaint(move |tx| {
                                        if let Err(e) = ensure_rl_closed_for_write(&cdir) {
                                            let _ = tx.send(WorkerEvent::OperationDone {
                                                success: false,
                                                message: e,
                                                swapped_pkgs: vec![],
                                                cleared_pkgs: vec![],
                                                studio_delta: None,
                                            });
                                            return;
                                        }
                                        let mut cleared = Vec::new();
                                        let mut failed = 0usize;
                                        for p in &to_reset {
                                            let tp = cdir.join(p);
                                            let bak_ex = package_needs_restore(&tp);
                                            if restore_single_package(&tp) || !bak_ex {
                                                cleared.push(p.clone());
                                            } else {
                                                failed += 1;
                                            }
                                        }
                                        clear_rl_texture_cache();
                                        let msg = if failed == 0 {
                                            format!("Restored {} loading screen(s) to default", cleared.len())
                                        } else {
                                            format!("Restored {}, failed {} locked loading screen(s)", cleared.len(), failed)
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: failed == 0,
                                            message: msg,
                                            swapped_pkgs: vec![],
                                            cleared_pkgs: cleared,
                                            studio_delta: None,
                                        });
                                    });
                                }
                            }
                        } else if self.is_pkg_swapped(pkg) && rui.add_enabled(!self.is_busy && !self.rl_running, header_button("Reset", CORAL)).clicked() {
                            self.restore_target_pkg(pkg, lbl);
                        }
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if self.fl_mode == 0 {
                    if ui.add(pill_button("Choose Image", TEXT_PRIMARY)).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                        {
                            match image::open(&p) {
                                Ok(im) => {
                                    let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                    self.open_image_cropper(ctx, CropTarget::Flag, Some(p), im.to_rgba8(), fname);
                                }
                                Err(e) => {
                                    self.status_is_error = true;
                                    self.status_text = format!("Could not load flag image: {e}");
                                }
                            }
                        }
                    }
                    let can_recut = self.flag_custom_img.is_some() || self.flag_source_path.is_some();
                    if ui.add_enabled(can_recut, pill_button("Crop Again", TEXT_SECONDARY)).clicked() {
                        let reloaded = self.flag_source_path.as_ref().and_then(|p| image::open(p).ok().map(|i| i.to_rgba8()));
                        if let Some(src) = reloaded.or_else(|| self.flag_custom_img.clone()) {
                            let nm = if self.flag_custom_label.is_empty() { "Custom Flag".into() } else { self.flag_custom_label.clone() };
                            self.open_image_cropper(ctx, CropTarget::Flag, self.flag_source_path.clone(), src, nm);
                        }
                    }
                    if self.saved_flags_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                        self.saved_flags_cache = list_saved_custom_images("Flags");
                        self.saved_flags_at = Some(std::time::Instant::now());
                    }
                    if !self.saved_flags_cache.is_empty() {
                        let mut picked = None;
                        egui::ComboBox::from_id_salt("saved_flags_dd")
                            .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                            .width(108.0)
                            .show_ui(ui, |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (nm, p) in &self.saved_flags_cache {
                                    if ui.selectable_label(false, nm).clicked() {
                                        picked = Some((nm.clone(), p.clone()));
                                    }
                                }
                            });
                        if let Some((nm, p)) = picked {
                            if let Ok(im) = image::open(&p) {
                                self.flag_custom_img = Some(im.to_rgba8());
                                self.flag_custom_label = nm;
                                self.flag_source_path = Some(p);
                                self.flag_preview_dirty = true;
                            }
                        }
                    }
                } else if self.fl_mode == 1 {
                    if ui.add(pill_button("Choose Image", TEXT_PRIMARY)).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                        {
                            match image::open(&p) {
                                Ok(im) => {
                                    let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                    self.open_image_cropper(ctx, CropTarget::LoadingScreen, Some(p), im.to_rgba8(), fname);
                                }
                                Err(e) => {
                                    self.status_is_error = true;
                                    self.status_text = format!("Could not load loading screen image: {e}");
                                }
                            }
                        }
                    }
                    let can_recut = self.loading_custom_img.is_some() || self.loading_source_path.is_some();
                    if ui.add_enabled(can_recut, pill_button("Crop Again", TEXT_SECONDARY)).clicked() {
                        let reloaded = self.loading_source_path.as_ref().and_then(|p| image::open(p).ok().map(|i| i.to_rgba8()));
                        if let Some(src) = reloaded.or_else(|| self.loading_custom_img.clone()) {
                            self.open_image_cropper(ctx, CropTarget::LoadingScreen, self.loading_source_path.clone(), src, self.loading_custom_label.clone());
                        }
                    }
                    if self.saved_loads_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                        self.saved_loads_cache = list_saved_custom_images("Loading Screens");
                        self.saved_loads_at = Some(std::time::Instant::now());
                    }
                    if !self.saved_loads_cache.is_empty() {
                        let mut picked = None;
                        egui::ComboBox::from_id_salt("saved_loads_dd")
                            .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                            .width(108.0)
                            .show_ui(ui, |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (nm, p) in &self.saved_loads_cache {
                                    if ui.selectable_label(false, nm).clicked() {
                                        picked = Some((nm.clone(), p.clone()));
                                    }
                                }
                            });
                        if let Some((nm, p)) = picked {
                            if let Ok(im) = image::open(&p) {
                                self.loading_custom_img = Some(im.to_rgba8());
                                self.loading_custom_label = nm;
                                self.loading_source_path = Some(p);
                                self.loading_preview_dirty = true;
                            }
                        }
                    }
                }
            });
            ui.add_space(10.0);

            if self.fl_mode == 0 {
                if self.flag_preview_dirty || self.flag_preview_tex.is_none() {
                    let fp = render_flag_preview(self.flag_custom_img.as_ref(), 320, 220);
                    self.flag_preview_tex = Some(ctx.load_texture("flag_studio_prev", rgba_to_egui_image(&fp), TextureOptions::LINEAR));
                    self.flag_preview_dirty = false;
                }
                let mut picked_ant = None;
                let mut clear_flag_search = false;
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.add_space(12.0);
                        well_frame().show(ui, |wui| {
                            if let Some(ref tex) = self.flag_preview_tex {
                                let w = wui.available_width().min(300.0);
                                wui.image((tex.id(), Vec2::new(w, w * 206.0 / 300.0)));
                            }
                        });
                        ui.add_space(8.0);
                        let lbl = if self.flag_custom_label.is_empty() {
                            "Choose an image to preview your custom flag"
                        } else {
                            self.flag_custom_label.as_str()
                        };
                        ui.add(egui::Label::new(RichText::new(lbl).font(font_sm()).color(TEXT_SECONDARY)).truncate());
                    });

                    cols[1].horizontal(|hui| {
                        hui.label(RichText::new("Antenna You Own").font(font_md()).color(TEXT_PRIMARY));
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(RichText::new(format!("{}", self.cached_flag_antenna_idxs.len())).font(font_xs()).color(TEXT_MUTED));
                        });
                    });
                    cols[1].add_space(4.0);
                    cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |ui| {
                        search_line(ui, &mut self.flag_search, "Search owned antennas...");
                    });
                    cols[1].add_space(6.0);
                    let ah = cols[1].available_height().max(180.0);
                    let list_h = (ah - 16.0).max(140.0);
                    let ant_idxs = self.cached_flag_antenna_idxs.clone();
                    let cur_flag_idx = self.flag_target_idx;
                    let ant_list = self.items_by_slot.get("Antenna");
                    list_frame().show(&mut cols[1], |ui| {
                        if ant_idxs.is_empty() {
                            ui.set_min_size(Vec2::new(ui.available_width(), list_h));
                            let filtered = ant_list.is_some_and(|items| !items.is_empty()) && !self.flag_search.is_empty();
                            if paint_empty_with_action(
                                ui,
                                Vec2::new(ui.available_width(), list_h),
                                if filtered { "No Matching Antennas" } else { "No Antennas Found" },
                                if filtered { "Try a different search term." } else { "Check the selected game folder." },
                                filtered.then_some("Clear Search"),
                            ) {
                                clear_flag_search = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("min_flag_ant_list")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(ui, ROW_H_COMPACT, ant_idxs.len(), |ui, range| {
                                    let Some(list) = ant_list else { return };
                                    for row in range {
                                        let Some(&ri) = ant_idxs.get(row) else { continue };
                                        let Some(ant) = list.get(ri) else { continue };
                                        let swapped = is_pkg_swapped_cached(&ant.asset_package, &self.state.active_swaps, &self.health_bak_set);
                                        let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                        if minimal_row(ui, cur_flag_idx == row, ROW_H_COMPACT, None, 0.0, &ant.product, tag) {
                                            picked_ant = Some(row);
                                        }
                                    }
                                });
                        }
                    });
                });
                if clear_flag_search {
                    self.flag_search.clear();
                }
                if let Some(r) = picked_ant {
                    self.flag_target_idx = r;
                }
            } else {
                if self.loading_preview_dirty || self.loading_preview_tex.is_none() {
                    let lp = render_loading_screen_preview(self.loading_custom_img.as_ref(), 400, 225);
                    self.loading_preview_tex = Some(ctx.load_texture("load_studio_prev", rgba_to_egui_image(&lp), TextureOptions::LINEAR));
                    self.loading_preview_dirty = false;
                }
                let mut picked_ld = None;
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.add_space(12.0);
                        well_frame().show(ui, |wui| {
                            if let Some(ref tex) = self.loading_preview_tex {
                                let w = wui.available_width().min(390.0);
                                wui.image((tex.id(), Vec2::new(w, w * 9.0 / 16.0)));
                            }
                        });
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(RichText::new(&self.loading_custom_label).font(font_sm()).color(TEXT_PRIMARY)).truncate());
                    });

                    cols[1].label(RichText::new("Where to Apply").font(font_md()).color(TEXT_PRIMARY));
                    cols[1].add_space(6.0);
                    let ah = cols[1].available_height().max(180.0);
                    let list_h = (ah - 16.0).max(140.0);
                    list_frame().show(&mut cols[1], |ui| {
                        if self.loading_targets.is_empty() {
                            ui.set_min_size(Vec2::new(ui.available_width(), list_h));
                            paint_empty_preview(ui, Vec2::new(ui.available_width(), list_h), "No Loading Screens Found", "Select your Rocket League folder first");
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("min_loading_pkg_list")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(ui, ROW_H_COMPACT, self.loading_targets.len(), |ui, range| {
                                    for row in range {
                                        let Some((lbl, pkg)) = self.loading_targets.get(row) else { continue };
                                        let swapped = if pkg == "__ALL_MAP_IMAGES__" {
                                            any_loading_active
                                        } else {
                                            self.is_pkg_swapped(pkg)
                                        };
                                        let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                        if minimal_row(ui, self.loading_target_idx == row, ROW_H_COMPACT, None, 0.0, lbl, tag) {
                                            picked_ld = Some(row);
                                        }
                                    }
                                });
                        }
                    });
                });
                if let Some(r) = picked_ld {
                    self.loading_target_idx = r;
                }
            }
        });
    }
}
