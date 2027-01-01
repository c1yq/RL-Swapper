//! Custom Avatar Border (PFP) & 14:3 Player Banner Studio tabs.

use crate::*;

impl RLSwapperGui {
    // ── 3. Custom PFP Studio ─────────────────────────────────────────────────
    pub(crate) fn render_custom_pfp_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let q_low = self.pfp_search.to_lowercase();
        if self.cache_pfp_q.as_deref() != Some(&q_low) {
            self.cached_pfp_idxs = self
                .avatar_borders
                .iter()
                .enumerate()
                .filter(|(_, (lbl, pkg))| q_low.is_empty() || lbl.to_lowercase().contains(&q_low) || pkg.to_lowercase().contains(&q_low))
                .map(|(i, _)| i)
                .collect();
            self.cache_pfp_q = Some(q_low);
        }
        if self.pfp_border_idx >= self.cached_pfp_idxs.len() {
            self.pfp_border_idx = 0;
        }
        let selected_border = self
            .cached_pfp_idxs
            .get(self.pfp_border_idx)
            .and_then(|&i| self.avatar_borders.get(i))
            .cloned();

        ui.horizontal(|ui| {
            ui.label(RichText::new("Avatar").font(font_xl()).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && selected_border.is_some() && self.pfp_custom_img.is_some();
                let dis_tip = if self.rl_running {
                    Some("Close Rocket League before applying avatar changes")
                } else if !self.cooked_dir_exists {
                    Some("Select your Rocket League folder first")
                } else if self.pfp_custom_img.is_none() {
                    Some("Choose an image first")
                } else {
                    None
                };
                if primary_cta_btn(
                    rui,
                    can_apply,
                    if self.is_busy { "Applying..." } else { "Apply Avatar" },
                    114.0,
                    dis_tip,
                ) {
                    if let (Some((lbl, pkg)), Some(img)) = (selected_border.clone(), self.pfp_custom_img.clone()) {
                        let _ = save_custom_image_to_library("PFP", &lbl, &img);
                        self.saved_pfps_at = None;
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        self.spawn_op_with_repaint(move |tx| match inject_custom_pfp(&cdir, &pkg, &img) {
                            Ok(msg) => {
                                let rec = ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: "Custom PFP".into(),
                                    target_desc: lbl.clone(),
                                    kind: "PFP".into(),
                                    slot: "Avatar Border".into(),
                                    donor_pkg: String::new(),
                                    donor_asset_path: String::new(),
                                    target_asset_path: String::new(),
                                    paint_hex: None,
                                    paint_name: None,
                                    strip_paint: false,
                                    ..Default::default()
                                };
                                let mut sd = StudioStateDelta::default();
                                if let Some(f) = save_studio_png_file("pfp.png", &img, 1024) {
                                    sd.pfp = Some(ActiveCustomPfpRef {
                                        border_pkg: pkg,
                                        border_desc: lbl,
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
                let mut restore_pfp: Option<(String, String)> = None;
                if let Some((ref lbl, ref pkg)) = selected_border {
                    if self.is_pkg_swapped(pkg) {
                        let can_r = !self.is_busy && !self.rl_running;
                        let resp = rui.add_enabled(can_r, header_button("Reset", CORAL));
                        if !can_r && self.rl_running {
                            resp.clone().on_disabled_hover_text("Close Rocket League first");
                        }
                        if resp.clicked() {
                            restore_pfp = Some((pkg.clone(), lbl.clone()));
                        }
                    }
                }
                if let Some((pkg, lbl)) = restore_pfp {
                    self.restore_target_pkg(&pkg, &lbl);
                }
            });
        });
        ui.add_space(10.0);

        let cur_border_pkg = selected_border.as_ref().map(|(_, p)| p.as_str());
        if self.pfp_preview_dirty || self.pfp_preview_pkg.as_deref() != cur_border_pkg {
            let composited = selected_border
                .as_ref()
                .and_then(|(_, pkg)| compose_pfp_with_border_preview(Path::new(&self.cooked_dir), pkg, self.pfp_custom_img.as_ref()))
                .or_else(|| self.pfp_custom_img.clone());
            if let Some(ref c_im) = composited {
                let scaled = image::DynamicImage::ImageRgba8(c_im.clone()).resize_exact(216, 216, FilterType::Triangle).to_rgba8();
                self.pfp_preview_tex = Some(ctx.load_texture("pfp_prev", rgba_to_egui_image(&scaled), TextureOptions::LINEAR));
            } else {
                self.pfp_preview_tex = None;
            }
            self.pfp_composited_img = composited;
            self.pfp_preview_pkg = cur_border_pkg.map(|s| s.to_string());
            self.pfp_preview_dirty = false;
            self.banner_preview_dirty = true;
        }

        let mut trigger_pick_pfp = false;
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if ui.add(pill_button("Choose Image", TEXT_PRIMARY)).clicked() {
                    trigger_pick_pfp = true;
                }
                let can_crop_pfp = self.pfp_custom_img.is_some() || self.pfp_source_path.is_some();
                if ui.add_enabled(can_crop_pfp, pill_button("Crop Again", TEXT_SECONDARY)).clicked() {
                    let reloaded = self
                        .pfp_source_path
                        .as_ref()
                        .and_then(|p| image::open(p).ok().map(|im| im.to_rgba8()));
                    if let Some(src) = reloaded.or_else(|| self.pfp_custom_img.clone()) {
                        let nm = self
                            .pfp_source_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| {
                                if self.pfp_custom_path.is_empty() { "Custom Avatar".into() } else { self.pfp_custom_path.clone() }
                            });
                        self.open_image_cropper(ctx, CropTarget::Pfp, self.pfp_source_path.clone(), src, nm);
                    }
                }
                if self.pfp_custom_img.is_some() && ui.add(pill_button("Clear", TEXT_MUTED)).clicked() {
                    self.pfp_custom_img = None;
                    self.pfp_composited_img = None;
                    self.pfp_custom_path.clear();
                    self.pfp_source_path = None;
                    self.pfp_preview_dirty = true;
                    self.banner_preview_dirty = true;
                }
                if self.saved_pfps_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                    self.saved_pfps_cache = list_saved_custom_images("PFP");
                    self.saved_pfps_at = Some(std::time::Instant::now());
                }
                if !self.saved_pfps_cache.is_empty() {
                    let mut picked_pfp: Option<(String, PathBuf)> = None;
                    egui::ComboBox::from_id_salt("saved_pfp_lib_dd")
                        .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                        .width(108.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (nm, p) in &self.saved_pfps_cache {
                                if ui.selectable_label(false, nm).clicked() {
                                    picked_pfp = Some((nm.clone(), p.clone()));
                                }
                            }
                        });
                    if let Some((nm, p)) = picked_pfp {
                        if let Ok(im) = image::open(&p) {
                            self.pfp_custom_img = Some(im.to_rgba8());
                            self.pfp_custom_path = nm;
                            self.pfp_source_path = Some(p);
                            self.pfp_preview_dirty = true;
                            self.banner_preview_dirty = true;
                        }
                    }
                }
            });
            ui.add_space(10.0);

            let mut picked_border = None;
            let mut clear_pfp_search = false;
            let sel_b = self.pfp_border_idx;
            let borders = &self.avatar_borders;
            let cached = &self.cached_pfp_idxs;
            let active_swaps = &self.state.active_swaps;
            let health_bak_set = &self.health_bak_set;

            ui.columns(2, |cols| {
                let lh = cols[0].available_height().max(240.0);
                cols[0].vertical_centered(|ui| {
                    let pfp_sz = (ui.available_width() - 32.0).min(lh - 76.0).clamp(160.0, 216.0);
                    ui.add_space(((lh - pfp_sz - 68.0) * 0.35).max(8.0));
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.pfp_preview_tex {
                            wui.image((tex.id(), Vec2::splat(pfp_sz)));
                        } else if paint_empty_with_action(
                            wui,
                            Vec2::splat(pfp_sz),
                            "No Avatar Selected",
                            "PNG, JPG, or WEBP (1:1)",
                            Some("Choose Image"),
                        ) {
                            trigger_pick_pfp = true;
                        }
                    });
                    ui.add_space(8.0);
                    let img_lbl = if self.pfp_custom_path.is_empty() {
                        "No image loaded"
                    } else {
                        self.pfp_custom_path.as_str()
                    };
                    ui.add(egui::Label::new(RichText::new(img_lbl).font(font_md()).color(TEXT_PRIMARY)).truncate());
                    if let Some((ref lbl, _)) = selected_border {
                        ui.label(RichText::new(format!("Border: {}", lbl)).font(font_xs()).color(TEXT_MUTED));
                    }
                });

                cols[1].horizontal(|hui| {
                    hui.label(RichText::new("Avatar Border You Own").font(font_md()).color(TEXT_PRIMARY));
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(RichText::new(format!("{}", cached.len())).font(font_xs()).color(TEXT_MUTED));
                    });
                });
                cols[1].add_space(4.0);
                cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |ui| {
                    search_line(ui, &mut self.pfp_search, "Search owned borders...");
                });
                cols[1].add_space(6.0);
                let ah = cols[1].available_height().max(180.0);
                let list_h = (ah - 16.0).max(140.0);
                list_frame().show(&mut cols[1], |ui| {
                    if cached.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), list_h));
                        if paint_empty_with_action(
                            ui,
                            Vec2::new(ui.available_width(), list_h),
                            if self.avatar_borders.is_empty() { "No Borders Found" } else { "No Matching Borders" },
                            if self.avatar_borders.is_empty() { "Check the selected game folder." } else { "Try a different search term." },
                            (!self.avatar_borders.is_empty() && !self.pfp_search.is_empty()).then_some("Clear Search"),
                        ) {
                            clear_pfp_search = true;
                        }
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_pfp_list")
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .show_rows(ui, ROW_H_COMPACT, cached.len(), |ui, range| {
                                for i in range {
                                    let Some(&raw_i) = cached.get(i) else { continue };
                                    let Some((lbl, pkg)) = borders.get(raw_i) else { continue };
                                    let swapped = is_pkg_swapped_cached(pkg, active_swaps, health_bak_set);
                                    let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                    if minimal_row(ui, sel_b == i, ROW_H_COMPACT, None, 0.0, lbl, tag) {
                                        picked_border = Some(i);
                                    }
                                }
                            });
                    }
                });
            });

            if clear_pfp_search {
                self.pfp_search.clear();
            }
            if let Some(i) = picked_border {
                self.pfp_border_idx = i;
                self.pfp_preview_dirty = true;
            }
        });
        if trigger_pick_pfp {
            if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                match image::open(&p) {
                    Ok(im) => {
                        let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        self.open_image_cropper(ctx, CropTarget::Pfp, Some(p), im.to_rgba8(), fname);
                    }
                    Err(e) => {
                        self.status_is_error = true;
                        self.status_text = format!("Could not load avatar image: {e}");
                    }
                }
            }
        }
    }

    // ── 4. Custom Banner Studio ──────────────────────────────────────────────
    pub(crate) fn render_custom_banner_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if !self.banner_initialized {
            self.banner_custom_img = Some(generate_banner_template());
            self.banner_preview_dirty = true;
            self.banner_initialized = true;
        }
        let q_low = self.banner_search.to_lowercase();
        if self.cache_banner_q.as_deref() != Some(&q_low) {
            self.cached_banner_idxs = self
                .player_banners
                .iter()
                .enumerate()
                .filter(|(_, (lbl, pkg))| q_low.is_empty() || lbl.to_lowercase().contains(&q_low) || pkg.to_lowercase().contains(&q_low))
                .map(|(i, _)| i)
                .collect();
            self.cache_banner_q = Some(q_low);
        }
        if self.banner_target_idx >= self.cached_banner_idxs.len() {
            self.banner_target_idx = 0;
        }
        let selected_banner = self
            .cached_banner_idxs
            .get(self.banner_target_idx)
            .and_then(|&i| self.player_banners.get(i))
            .cloned();

        ui.horizontal(|ui| {
            ui.label(RichText::new("Banner").font(font_xl()).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && selected_banner.is_some() && self.banner_custom_img.is_some();
                let dis_tip = if self.rl_running {
                    Some("Close Rocket League before applying banner changes")
                } else if !self.cooked_dir_exists {
                    Some("Select your Rocket League folder first")
                } else {
                    None
                };
                if primary_cta_btn(
                    rui,
                    can_apply,
                    if self.is_busy { "Applying..." } else { "Apply Banner" },
                    118.0,
                    dis_tip,
                ) {
                    if let (Some((lbl, pkg)), Some(img)) = (selected_banner.clone(), self.banner_custom_img.clone()) {
                        let _ = save_custom_image_to_library("Banners", &lbl, &img);
                        self.saved_banners_at = None;
                        let bake_flag = self.banner_bake_name;
                        let player_nm = self.banner_player_name.clone();
                        let final_img = if bake_flag {
                            bake_name_onto_banner(&img, &player_nm)
                        } else {
                            img.clone()
                        };
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        self.spawn_op_with_repaint(move |tx| match inject_custom_banner(&cdir, &pkg, &final_img) {
                            Ok(msg) => {
                                let rec = ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: "Custom Banner".into(),
                                    target_desc: lbl.clone(),
                                    kind: "BANNER".into(),
                                    slot: "Player Banner".into(),
                                    donor_pkg: String::new(),
                                    donor_asset_path: String::new(),
                                    target_asset_path: String::new(),
                                    paint_hex: None,
                                    paint_name: None,
                                    strip_paint: false,
                                    ..Default::default()
                                };
                                let mut sd = StudioStateDelta::default();
                                if let Some(f) = save_studio_png_file("banner.png", &img, 840) {
                                    sd.banner = Some(ActiveCustomBannerRef {
                                        banner_pkg: pkg,
                                        banner_desc: lbl,
                                        image_file: f,
                                        player_name: player_nm,
                                        bake_name: bake_flag,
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
                let mut restore_ban: Option<(String, String)> = None;
                if let Some((ref lbl, ref pkg)) = selected_banner {
                    if self.is_pkg_swapped(pkg) {
                        let can_r = !self.is_busy && !self.rl_running;
                        let resp = rui.add_enabled(can_r, header_button("Reset", CORAL));
                        if !can_r && self.rl_running {
                            resp.clone().on_disabled_hover_text("Close Rocket League first");
                        }
                        if resp.clicked() {
                            restore_ban = Some((pkg.clone(), lbl.clone()));
                        }
                    }
                }
                if let Some((pkg, lbl)) = restore_ban {
                    self.restore_target_pkg(&pkg, &lbl);
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if ui.add(pill_button("Choose Image", TEXT_PRIMARY)).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                        match image::open(&p) {
                            Ok(im) => {
                                let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                self.open_image_cropper(ctx, CropTarget::Banner, Some(p), im.to_rgba8(), fname);
                            }
                            Err(e) => {
                                self.status_is_error = true;
                                self.status_text = format!("Could not load banner image: {e}");
                            }
                        }
                    }
                }
                let can_crop_ban = self.banner_custom_img.is_some() || self.banner_source_path.is_some();
                if ui.add_enabled(can_crop_ban, pill_button("Crop Again", TEXT_SECONDARY)).clicked() {
                    let reloaded = self
                        .banner_source_path
                        .as_ref()
                        .and_then(|p| image::open(p).ok().map(|im| im.to_rgba8()));
                    if let Some(src) = reloaded.or_else(|| self.banner_custom_img.clone()) {
                        let nm = self
                            .banner_source_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| self.banner_custom_path.clone());
                        self.open_image_cropper(ctx, CropTarget::Banner, self.banner_source_path.clone(), src, nm);
                    }
                }
                if self.banner_source_path.is_some() && ui.add(pill_button("Clear", TEXT_MUTED)).clicked() {
                    self.banner_custom_img = Some(generate_banner_template());
                    self.banner_custom_path = "Banner Template".into();
                    self.banner_source_path = None;
                    self.banner_preview_dirty = true;
                }
                if self.saved_banners_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                    self.saved_banners_cache = list_saved_custom_images("Banners");
                    self.saved_banners_at = Some(std::time::Instant::now());
                }
                if !self.saved_banners_cache.is_empty() {
                    let mut picked_ban_img: Option<(String, PathBuf)> = None;
                    egui::ComboBox::from_id_salt("saved_ban_lib_dd")
                        .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                        .width(108.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (nm, p) in &self.saved_banners_cache {
                                if ui.selectable_label(false, nm).clicked() {
                                    picked_ban_img = Some((nm.clone(), p.clone()));
                                }
                            }
                        });
                    if let Some((nm, p)) = picked_ban_img {
                        if let Ok(im) = image::open(&p) {
                            self.banner_custom_img = Some(im.to_rgba8());
                            self.banner_custom_path = nm;
                            self.banner_source_path = Some(p);
                            self.banner_preview_dirty = true;
                        }
                    }
                }
                ui.add_space(6.0);
                ui.scope(|sui| {
                    if minimal_switch(sui, &mut self.banner_bake_name, "Bake Name") {
                        self.banner_preview_dirty = true;
                    }
                })
                .response
                .on_hover_text("Draws your name directly onto the exported banner image");
                ui.add_enabled_ui(self.banner_bake_name, |eui| {
                    eui.allocate_ui_with_layout(Vec2::new(164.0, CTRL_H), Layout::left_to_right(Align::Center), |nui| {
                        if minimal_text_box(nui, &mut self.banner_player_name, "Name on banner...") {
                            self.banner_preview_dirty = true;
                        }
                    });
                });
            });
            ui.add_space(10.0);

            if self.banner_preview_dirty || self.banner_preview_tex.is_none() {
                let pfp_or_comp = self.pfp_composited_img.as_ref().or(self.pfp_custom_img.as_ref());
                let preview_name = if self.banner_bake_name {
                    self.banner_player_name.as_str()
                } else {
                    ""
                };
                let rendered = render_2d_banner_scoreboard_preview(
                    self.banner_custom_img.as_ref(),
                    pfp_or_comp,
                    preview_name,
                    540,
                    168,
                );
                self.banner_preview_tex = Some(ctx.load_texture("banner_2d_vp", rgba_to_egui_image(&rendered), TextureOptions::LINEAR));
                self.banner_preview_dirty = false;
            }

            let mut picked_ban = None;
            let mut clear_ban_search = false;
            let sel_ban = self.banner_target_idx;
            let banners = &self.player_banners;
            let cached = &self.cached_banner_idxs;
            let active_swaps = &self.state.active_swaps;
            let health_bak_set = &self.health_bak_set;

            ui.columns(2, |cols| {
                let lh = cols[0].available_height().max(240.0);
                cols[0].vertical_centered(|ui| {
                    ui.add_space(((lh - 220.0) * 0.35).max(10.0));
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.banner_preview_tex {
                            let w = wui.available_width().min(440.0);
                            wui.image((tex.id(), Vec2::new(w, w * 168.0 / 540.0)));
                        }
                    });
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(&self.banner_custom_path).font(font_md()).color(TEXT_PRIMARY)).truncate());
                    let t_lbl = selected_banner.as_ref().map(|(l, _)| l.as_str()).unwrap_or("No slot selected");
                    ui.label(RichText::new(format!("Target: {}", t_lbl)).font(font_xs()).color(TEXT_MUTED));
                });

                cols[1].horizontal(|hui| {
                    hui.label(RichText::new("Player Banner You Own").font(font_md()).color(TEXT_PRIMARY));
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(RichText::new(format!("{}", cached.len())).font(font_xs()).color(TEXT_MUTED));
                    });
                });
                cols[1].add_space(4.0);
                cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |ui| {
                    search_line(ui, &mut self.banner_search, "Search owned banners...");
                });
                cols[1].add_space(6.0);
                let ah = cols[1].available_height().max(180.0);
                let list_h = (ah - 16.0).max(140.0);
                list_frame().show(&mut cols[1], |ui| {
                    if cached.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), list_h));
                        if paint_empty_with_action(
                            ui,
                            Vec2::new(ui.available_width(), list_h),
                            if self.player_banners.is_empty() { "No Banners Found" } else { "No Matching Banners" },
                            if self.player_banners.is_empty() { "Check the selected game folder." } else { "Try a different search term." },
                            (!self.player_banners.is_empty() && !self.banner_search.is_empty()).then_some("Clear Search"),
                        ) {
                            clear_ban_search = true;
                        }
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_banner_list")
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .show_rows(ui, ROW_H_COMPACT, cached.len(), |ui, range| {
                                for i in range {
                                    let Some(&raw_i) = cached.get(i) else { continue };
                                    let Some((lbl, pkg)) = banners.get(raw_i) else { continue };
                                    let swapped = is_pkg_swapped_cached(pkg, active_swaps, health_bak_set);
                                    let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                    if minimal_row(ui, sel_ban == i, ROW_H_COMPACT, None, 0.0, lbl, tag) {
                                        picked_ban = Some(i);
                                    }
                                }
                            });
                    }
                });
            });

            if clear_ban_search {
                self.banner_search.clear();
            }
            if let Some(i) = picked_ban {
                self.banner_target_idx = i;
            }
        });
    }

}
