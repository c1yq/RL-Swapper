//! Custom Decal Studio with rotatable 3D car preview & sticker stamping.

use crate::*;

impl RLSwapperGui {
    // ── 2. Custom Decal Studio ───────────────────────────────────────────────
    pub(crate) fn render_custom_decal_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if !self.decal_initialized {
            self.decal_custom_img = Some(generate_decal_template_for_car(self.decal_car_label, Some(Path::new(&self.cooked_dir))));
            self.decal_preview_dirty = true;
            self.decal_initialized = true;
        }
        self.ensure_decal_target_cache();
        if self.decal_target_idx >= self.cached_decal_idxs.len() {
            self.decal_target_idx = 0;
        }
        let target_decal = self
            .cached_decal_idxs
            .get(self.decal_target_idx)
            .and_then(|&i| self.items_by_slot.get("Decal").and_then(|v| v.get(i)))
            .cloned();
        let has_img = self.decal_custom_img.is_some()
            || self.decal_diffuse_base_img.is_some()
            || self.decal_mask_img.is_some();

        ui.horizontal(|ui| {
            ui.label(RichText::new("DECALS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(16.0);
            meta_col(ui, "CAR", self.decal_car_label, TEXT_PRIMARY);
            ui.add_space(14.0);
            if let Some(ref td) = target_decal {
                meta_col(ui, "TARGET", &td.product, TEXT_SECONDARY);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let cta_lbl = if self.is_busy { "Applying..." } else { "Apply Decal" };
                if white_cta_button(rui, !self.is_busy && !self.rl_running && target_decal.is_some() && has_img, cta_lbl, 114.0) {
                    if let Some(dec) = target_decal.clone() {
                        let active_pack = self.ac_decal_packs.get(self.ac_decal_idx).cloned().unwrap_or_else(|| {
                            AlphaConsoleDecalPack {
                                name: self.decal_custom_path.clone(),
                                body_id: None,
                                skin_id: None,
                                diffuse_base_img: self.decal_diffuse_base_img.clone(),
                                skin_img: self.decal_custom_img.clone(),
                                mask_img: self.decal_mask_img.clone(),
                                chassis_diffuse_img: None,
                                source_label: self.decal_custom_path.clone(),
                            }
                        });
                        let pref_donor = active_pack
                            .skin_id
                            .and_then(|sid| find_item_by_id_in_slots(&self.items_by_slot, sid))
                            .map(|it| it.asset_package);
                        save_custom_decal_to_library(&active_pack, self.decal_car_label);
                        self.saved_decals_at = None;
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        let fin_opt = self.decal_finish_override;
                        let glass_flag = self.decal_cover_glass;
                        self.spawn_op_with_repaint(move |tx| {
                            match inject_alphaconsole_decal_with_options(
                                &cdir,
                                &dec.asset_package,
                                Some(&dec.asset_path),
                                &active_pack,
                                pref_donor.as_deref(),
                                fin_opt,
                                glass_flag,
                            ) {
                                Ok(msg) => {
                                    let rec = ActiveSwapRecord {
                                        target_pkg: dec.asset_package.clone(),
                                        donor_desc: active_pack.name.clone(),
                                        target_desc: dec.product.clone(),
                                        kind: "DECAL".into(),
                                        slot: "Decal".into(),
                                        donor_pkg: String::new(),
                                        donor_asset_path: String::new(),
                                        target_asset_path: dec.asset_path.clone(),
                                        paint_hex: None,
                                        paint_name: fin_opt.map(|f| f.label().to_string()),
                                        strip_paint: false,
                                        ..Default::default()
                                    };
                                    let studio_ref = ActiveCustomDecalRef {
                                        name: active_pack.name,
                                        target_pkg: dec.asset_package,
                                        target_desc: dec.product,
                                        target_asset_path: dec.asset_path,
                                        preferred_donor_pkg: pref_donor,
                                        skin_file: active_pack.skin_img.as_ref().and_then(|im| save_studio_png_file("decal_skin.png", im, 2048)),
                                        diffuse_base_file: active_pack.diffuse_base_img.as_ref().and_then(|im| save_studio_png_file("decal_base.png", im, 2048)),
                                        mask_file: active_pack.mask_img.as_ref().and_then(|im| save_studio_png_file("decal_mask.png", im, 2048)),
                                        finish_id: fin_opt.map(|f| f.id().to_string()),
                                        cover_glass: glass_flag,
                                    };
                                    let mut sd = StudioStateDelta::default();
                                    sd.decal = Some(studio_ref);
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
                let mut restore_decal: Option<(String, String)> = None;
                if let Some(ref td) = target_decal {
                    if self.is_pkg_swapped(&td.asset_package) && rui.add_enabled(!self.is_busy && !self.rl_running, pill_button("Reset", CORAL)).clicked() {
                        restore_decal = Some((td.asset_package.clone(), td.product.clone()));
                    }
                }
                if let Some((pkg, prod)) = restore_decal {
                    self.restore_target_pkg(&pkg, &prod);
                }
            });
        });
        ui.add_space(12.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // Clean 1-Row Essential Toolbar
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Car").font(FontId::monospace(10.7)).color(TEXT_MUTED));
                let mut next_car = None;
                egui::ComboBox::from_id_salt("decal_car_dd")
                    .selected_text(RichText::new(self.decal_car_label).color(TEXT_PRIMARY))
                    .width(96.0)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for label in ["Octane", "Fennec", "Dominus"] {
                            if ui.selectable_label(self.decal_car_label == label, label).clicked() {
                                next_car = Some(label);
                            }
                        }
                    });
                if let Some(car) = next_car {
                    self.decal_car_label = car;
                    self.decal_target_idx = 0;
                    self.cache_decal_key = None;
                    self.ensure_decal_target_cache();
                    if self.decal_custom_path.ends_with("UV") {
                        self.decal_custom_img = Some(generate_decal_template_for_car(car, Some(Path::new(&self.cooked_dir))));
                        self.decal_custom_path = format!("{} UV", car);
                    }
                    self.decal_preview_dirty = true;
                }

                if ui.add(pill_button("Choose Image / Pack", TEXT_PRIMARY)).clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter(
                            "Decal (.png, .zip, .json, .rldecal)",
                            &["png", "jpg", "jpeg", "webp", "zip", "json", "rldecal"],
                        )
                        .pick_file()
                    {
                        self.import_decal_file(&p);
                    }
                }

                if self.saved_decals_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                    self.saved_decals_cache = list_saved_custom_decals();
                    self.saved_decals_at = Some(std::time::Instant::now());
                }
                if !self.saved_decals_cache.is_empty() {
                    let mut picked_saved = None;
                    egui::ComboBox::from_id_salt("saved_dec_lib_dd")
                        .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                        .width(108.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (nm, dir) in &self.saved_decals_cache {
                                if ui.selectable_label(false, nm).clicked() {
                                    picked_saved = Some(dir.clone());
                                }
                            }
                        });
                    if let Some(dir) = picked_saved {
                        self.import_decal_file(&dir);
                    }
                }

                if self.ac_decal_packs.len() > 1 {
                    if self.ac_decal_idx >= self.ac_decal_packs.len() {
                        self.ac_decal_idx = 0;
                    }
                    let cur_nm = self.ac_decal_packs[self.ac_decal_idx].name.clone();
                    let mut picked = None;
                    egui::ComboBox::from_id_salt("ac_dec_preset")
                        .selected_text(cur_nm)
                        .width(136.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (i, p) in self.ac_decal_packs.iter().enumerate() {
                                if ui.selectable_label(self.ac_decal_idx == i, &p.name).clicked() {
                                    picked = Some(i);
                                }
                            }
                        });
                    if let Some(i) = picked {
                        self.ac_decal_idx = i;
                        self.apply_selected_ac_decal_pack();
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let more_lbl = if self.decal_show_advanced { "Hide Tools" } else { "More Tools +" };
                    if rui
                        .add(pill_button(more_lbl, if self.decal_show_advanced { WHITE_CTA_HOVER } else { TEXT_SECONDARY }))
                        .clicked()
                    {
                        self.decal_show_advanced = !self.decal_show_advanced;
                    }
                    if segmented_btn(rui, !self.decal_3d_mode, "2D") {
                        self.decal_3d_mode = false;
                        self.decal_preview_dirty = true;
                    }
                    if segmented_btn(rui, self.decal_3d_mode, "3D") {
                        self.decal_3d_mode = true;
                        self.decal_preview_dirty = true;
                    }
                });
            });

            // Optional Progressive-Disclosure Advanced Drawer (Hidden by Default for Simplicity!)
            if self.decal_show_advanced {
                ui.add_space(8.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        if ui.add(pill_button("Add Sticker", TEXT_PRIMARY)).on_hover_text("Stamp any image onto the car").clicked() {
                            if let Some(sp) = rfd::FileDialog::new()
                                .add_filter("Sticker Image", &["png", "jpg", "jpeg", "webp"])
                                .pick_file()
                            {
                                if let Ok(st_im) = image::open(&sp) {
                                    let car = self.decal_car_label;
                                    self.ensure_car_mesh_loaded(car);
                                    if let Some(mesh) = self.decal_meshes.get(car).cloned() {
                                        let base_src = if self.decal_diffuse_base_img.is_some() && self.decal_mask_img.is_none() {
                                            self.decal_diffuse_base_img.clone()
                                        } else {
                                            self.decal_custom_img.clone().or_else(|| self.decal_diffuse_base_img.clone())
                                        };
                                        let mut uv = base_src
                                            .unwrap_or_else(|| RgbaImage::from_pixel(1024, 1024, image::Rgba([0, 0, 0, 0])));
                                        bake_orthographic_sticker_onto_uv(
                                            &mesh,
                                            &mut uv,
                                            &st_im.to_rgba8(),
                                            self.decal_sticker_view,
                                            0.0,
                                            0.0,
                                            0.48,
                                            0.0,
                                            self.decal_sticker_mirror,
                                        );
                                        self.ac_decal_packs.clear();
                                        self.decal_diffuse_base_img = None;
                                        self.decal_custom_img = Some(uv);
                                        self.decal_custom_path = format!("{} + Sticker", car);
                                        self.decal_preview_dirty = true;
                                    }
                                }
                            }
                        }
                        egui::ComboBox::from_id_salt("decal_sticker_view_dd")
                            .selected_text(RichText::new(self.decal_sticker_view.label()).color(TEXT_SECONDARY))
                            .width(106.0)
                            .show_ui(ui, |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for v in StickerProjectionView::ALL {
                                    if ui.selectable_label(self.decal_sticker_view == v, v.label()).clicked() {
                                        self.decal_sticker_view = v;
                                    }
                                }
                            });
                        minimal_switch(ui, &mut self.decal_sticker_mirror, "Mirror Sides");
                        if minimal_switch(ui, &mut self.decal_cover_glass, "Wrap Windows") {
                            self.decal_preview_dirty = true;
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Preview").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.decal_primary_rgb).on_hover_text("Primary color").changed() {
                            self.decal_preview_dirty = true;
                        }
                        if ui.color_edit_button_srgb(&mut self.decal_accent_rgb).on_hover_text("Accent color").changed() {
                            self.decal_preview_dirty = true;
                        }
                    });
                    aui.add_space(6.0);
                    aui.horizontal_wrapped(|ui| {
                        if ui.add(pill_button("Import Folder", TEXT_SECONDARY)).clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.import_decal_file(&dir);
                            }
                        }
                        if ui.add(pill_button("Save Project", TEXT_SECONDARY)).clicked() {
                            if let Some(sp) = rfd::FileDialog::new()
                                .set_file_name(&format!("{}_design.rldecal", self.decal_car_label.to_lowercase()))
                                .save_file()
                            {
                                let save_art = if self.decal_diffuse_base_img.is_some() && self.decal_mask_img.is_none() {
                                    self.decal_diffuse_base_img.as_ref().or(self.decal_custom_img.as_ref())
                                } else {
                                    self.decal_custom_img.as_ref().or(self.decal_diffuse_base_img.as_ref())
                                };
                                match export_decal_project(
                                    &sp,
                                    &self.decal_custom_path,
                                    self.decal_car_label,
                                    self.decal_finish_override.unwrap_or(DecalPaintFinish::Glossy),
                                    self.decal_cover_glass,
                                    self.decal_primary_rgb,
                                    self.decal_accent_rgb,
                                    save_art,
                                    &[],
                                ) {
                                    Ok(()) => {
                                        self.status_is_error = false;
                                        self.status_text = format!("Saved decal project to {}", sp.display());
                                    }
                                    Err(e) => {
                                        self.status_is_error = true;
                                        self.status_text = e;
                                    }
                                }
                            }
                        }
                        if ui.add(pill_button("Export Template", TEXT_SECONDARY)).clicked() {
                            let tpl = generate_decal_template_for_car(self.decal_car_label, Some(Path::new(&self.cooked_dir)));
                            if let Some(sp) = rfd::FileDialog::new().set_file_name(&format!("{}_Template.png", self.decal_car_label)).save_file() {
                                match tpl.save(&sp) {
                                    Ok(()) => {
                                        self.status_is_error = false;
                                        self.status_text = format!("Saved {} template", self.decal_car_label);
                                    }
                                    Err(e) => {
                                        self.status_is_error = true;
                                        self.status_text = format!("Failed saving template: {e}");
                                    }
                                }
                            }
                        }
                        if ui.add(pill_button("Reset Preview", TEXT_MUTED)).clicked() {
                            self.ac_decal_packs.clear();
                            self.decal_diffuse_base_img = None;
                            self.decal_mask_img = None;
                            self.decal_finish_override = None;
                            self.decal_cover_glass = false;
                            self.decal_custom_img = Some(generate_decal_template_for_car(self.decal_car_label, Some(Path::new(&self.cooked_dir))));
                            self.decal_custom_path = format!("{} UV", self.decal_car_label);
                            self.decal_preview_dirty = true;
                        }
                    });
                });
            }

            ui.add_space(12.0);
            if self.decal_3d_mode {
                let car = self.decal_car_label;
                self.ensure_car_mesh_loaded(car);
            }
            if self.decal_preview_dirty || self.decal_preview_tex.is_none() {
                // Legacy AlphaConsole Diffuse+Skin packs (e.g. Fennec decals with `diffuse_base.png` +
                // RGB mask `skin.png`) hold the full-color car artwork in `decal_diffuse_base_img`, so
                // preview that instead of the solid-color mask layer!
                let preview_skin_ref = if self.decal_diffuse_base_img.is_some() && self.decal_mask_img.is_none() {
                    self.decal_diffuse_base_img.as_ref()
                } else {
                    self.decal_custom_img.as_ref().or(self.decal_diffuse_base_img.as_ref())
                };
                let rendered = if self.decal_3d_mode {
                    if let Some(mesh) = self.decal_meshes.get(self.decal_car_label) {
                        render_car_mesh_3d_preview(
                            mesh,
                            preview_skin_ref,
                            self.decal_mask_img.as_ref(),
                            self.decal_primary_rgb,
                            self.decal_accent_rgb,
                            self.decal_finish_override.unwrap_or(DecalPaintFinish::Glossy),
                            self.decal_cover_glass,
                            self.decal_yaw,
                            self.decal_pitch,
                            self.decal_zoom,
                            280,
                        )
                    } else {
                        render_2d_car_decal_with_mask_preview(
                            self.decal_car_label,
                            Some(Path::new(&self.cooked_dir)),
                            preview_skin_ref,
                            self.decal_mask_img.as_ref(),
                            self.decal_primary_rgb,
                            self.decal_accent_rgb,
                            280,
                        )
                    }
                } else {
                    render_2d_car_decal_with_mask_preview(
                        self.decal_car_label,
                        Some(Path::new(&self.cooked_dir)),
                        preview_skin_ref,
                        self.decal_mask_img.as_ref(),
                        self.decal_primary_rgb,
                        self.decal_accent_rgb,
                        280,
                    )
                };
                self.decal_preview_tex = Some(ctx.load_texture("decal_2d_vp", rgba_to_egui_image(&rendered), TextureOptions::LINEAR));
                self.decal_preview_dirty = false;
            }

            let mut next_target = None;
            let sel_idx = self.decal_target_idx;

            ui.columns(2, |cols| {
                let prev_dim = (cols[0].available_width() - 32.0).min(cols[0].available_height() - 48.0).clamp(210.0, 340.0);
                cols[0].vertical_centered(|ui| {
                    ui.allocate_ui(Vec2::splat(prev_dim + 20.0), |fui| {
                        well_frame().show(fui, |wui| {
                            let (r_vp, vp_resp) = wui.allocate_exact_size(Vec2::splat(prev_dim), Sense::click_and_drag());
                            if let Some(ref tex) = self.decal_preview_tex {
                                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                                wui.painter().image(tex.id(), r_vp, uv, Color32::WHITE);
                            }
                            if self.decal_3d_mode && self.decal_meshes.contains_key(self.decal_car_label) {
                                if vp_resp.dragged() {
                                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                    let d = vp_resp.drag_delta();
                                    self.decal_yaw = (self.decal_yaw - d.x * 0.75).rem_euclid(360.0);
                                    self.decal_pitch = (self.decal_pitch + d.y * 0.55).clamp(-65.0, 65.0);
                                    self.decal_preview_dirty = true;
                                } else if vp_resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                                    let sc = wui.input(|i| i.raw_scroll_delta.y);
                                    if sc.abs() > 0.1 {
                                        self.decal_zoom = (self.decal_zoom + sc * 0.002).clamp(0.55, 2.4);
                                        self.decal_preview_dirty = true;
                                    }
                                }
                                if vp_resp.double_clicked() {
                                    self.decal_yaw = 36.0;
                                    self.decal_pitch = 18.0;
                                    self.decal_zoom = 1.05;
                                    self.decal_preview_dirty = true;
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let sub_caption = if self.decal_3d_mode && self.decal_meshes.contains_key(self.decal_car_label) {
                        "Drag to rotate · Scroll to zoom · Double-click to reset"
                    } else {
                        self.decal_custom_path.as_str()
                    };
                    ui.add(egui::Label::new(RichText::new(sub_caption).font(FontId::monospace(10.4)).color(TEXT_MUTED)).truncate());
                });

                cols[1].horizontal(|hui| {
                    hui.label(RichText::new("Decal You Own").font(FontId::monospace(11.4)).color(TEXT_PRIMARY).strong());
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if minimal_switch(rui, &mut self.decal_filter_car_only, "This Car Only") {
                            self.decal_target_idx = 0;
                            self.cache_decal_key = None;
                        }
                    });
                });
                cols[1].add_space(4.0);
                cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), 32.0), Layout::left_to_right(Align::Center), |sui| {
                    search_line(sui, &mut self.decal_target_search, "Search owned decals...");
                });
                self.ensure_decal_target_cache();
                if self.decal_target_idx >= self.cached_decal_idxs.len() {
                    self.decal_target_idx = 0;
                }
                let list_ref = self.items_by_slot.get("Decal");
                let active_swaps = &self.state.active_swaps;
                let health_bak_set = &self.health_bak_set;
                cols[1].add_space(6.0);
                let ah = cols[1].available_height().max(200.0);
                list_frame().show(&mut cols[1], |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("min_decal_list")
                        .auto_shrink([false, false])
                        .max_height((ah - 18.0).max(140.0))
                        .show_rows(ui, 30.0, self.cached_decal_idxs.len(), |ui, range| {
                            let Some(list) = list_ref else { return };
                            for i in range {
                                let Some(&raw_i) = self.cached_decal_idxs.get(i) else { continue };
                                let Some(d) = list.get(raw_i) else { continue };
                                let swapped = is_pkg_swapped_cached(&d.asset_package, active_swaps, health_bak_set);
                                let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                if minimal_row(ui, sel_idx == i, 28.0, None, 0.0, &d.product, tag) {
                                    next_target = Some((i, d.product.clone(), d.asset_package.clone()));
                                }
                            }
                        });
                });
            });

            if let Some((idx, prod, pkg)) = next_target {
                self.decal_target_idx = idx;
                if let Some(car) = detect_car_uv_label(&format!("{} {}", prod, pkg)) {
                    if matches!(car, "Octane" | "Fennec" | "Dominus") && self.decal_car_label != car {
                        self.decal_car_label = car;
                        if self.decal_custom_path.ends_with("UV") {
                            self.decal_custom_img = Some(generate_decal_template_for_car(car, Some(Path::new(&self.cooked_dir))));
                            self.decal_custom_path = format!("{} UV", car);
                        }
                        self.decal_preview_dirty = true;
                    }
                }
            }
        });
    }

}
