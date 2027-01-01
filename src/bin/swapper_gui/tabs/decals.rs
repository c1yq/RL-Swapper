//! Custom Decal Studio with rotatable 3D car preview & sticker stamping.

use crate::*;

impl RLSwapperGui {
    // ── 2. Custom Decal Studio ───────────────────────────────────────────────
    pub(crate) fn render_custom_decal_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if !self.decal_initialized {
            self.decal_custom_img = Some(generate_decal_template_for_car(self.decal_car_label, Some(Path::new(&self.cooked_dir))));
            if self.decal_custom_path.ends_with(" UV") {
                self.decal_custom_path = format!("{} Template", self.decal_car_label);
            }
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
            ui.label(RichText::new("Decals").font(font_xl()).color(TEXT_PRIMARY));
            if let Some(ref td) = target_decal {
                ui.add_space(12.0);
                let max_t = (ui.available_width() - 220.0).clamp(100.0, 260.0);
                ui.allocate_ui_with_layout(Vec2::new(max_t, 32.0), Layout::top_down(Align::LEFT), |tui| {
                    meta_col(tui, "Target Decal", &td.product, TEXT_SECONDARY);
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let cta_lbl = if self.is_busy { "Applying..." } else { "Apply Decal" };
                let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && target_decal.is_some() && has_img;
                let dis_tip = if self.rl_running {
                    Some("Close Rocket League before applying decals")
                } else if !self.cooked_dir_exists {
                    Some("Select your Rocket League folder first")
                } else if target_decal.is_none() {
                    Some("Select an owned decal to replace")
                } else {
                    None
                };
                if primary_cta_btn(rui, can_apply, cta_lbl, 114.0, dis_tip) {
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
                let mut restore_decal: Option<(String, String)> = None;
                if let Some(ref td) = target_decal {
                    if self.is_pkg_swapped(&td.asset_package) {
                        let can_r = !self.is_busy && !self.rl_running;
                        let resp = rui.add_enabled(can_r, header_button("Reset", CORAL));
                        if !can_r && self.rl_running {
                            resp.clone().on_disabled_hover_text("Close Rocket League first");
                        }
                        if resp.clicked() {
                            restore_decal = Some((td.asset_package.clone(), td.product.clone()));
                        }
                    }
                }
                if let Some((pkg, prod)) = restore_decal {
                    self.restore_target_pkg(&pkg, &prod);
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // Responsive toolbar (no overlap between left inputs & right view toggles)
            ui.horizontal(|ui| {
                ui.horizontal_wrapped(|lui| {
                    lui.label(RichText::new("Car").font(font_sm()).color(TEXT_MUTED));
                    let mut next_car = None;
                    egui::ComboBox::from_id_salt("decal_car_dd")
                        .selected_text(RichText::new(self.decal_car_label).color(TEXT_PRIMARY))
                        .width(96.0)
                        .show_ui(lui, |dui| {
                            dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for label in ["Octane", "Fennec", "Dominus"] {
                                if dui.selectable_label(self.decal_car_label == label, label).clicked() {
                                    next_car = Some(label);
                                }
                            }
                        });
                    if let Some(car) = next_car {
                        self.decal_car_label = car;
                        self.decal_target_idx = 0;
                        self.cache_decal_key = None;
                        self.ensure_decal_target_cache();
                        if self.decal_custom_path.ends_with("UV") || self.decal_custom_path.ends_with("Template") {
                            self.decal_custom_img = Some(generate_decal_template_for_car(car, Some(Path::new(&self.cooked_dir))));
                            self.decal_custom_path = format!("{} Template", car);
                        }
                        self.decal_preview_dirty = true;
                    }

                    if lui
                        .add(pill_button("Import Decal...", TEXT_PRIMARY))
                        .on_hover_text("Load an image (.png/.jpg/.webp), .rldecal project, or AlphaConsole .zip pack")
                        .clicked()
                    {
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
                            .width(104.0)
                            .show_ui(lui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (nm, dir) in &self.saved_decals_cache {
                                    if dui.selectable_label(false, nm).clicked() {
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
                            .width(132.0)
                            .show_ui(lui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (i, p) in self.ac_decal_packs.iter().enumerate() {
                                    if dui.selectable_label(self.ac_decal_idx == i, &p.name).clicked() {
                                        picked = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = picked {
                            self.ac_decal_idx = i;
                            self.apply_selected_ac_decal_pack();
                        }
                    }
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let more_lbl = if self.decal_show_advanced { "Hide Tools" } else { "Tools" };
                    if rui
                        .add(pill_button(more_lbl, if self.decal_show_advanced { TEXT_PRIMARY } else { TEXT_SECONDARY }))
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

            // Progressive-Disclosure Tools Drawer
            if self.decal_show_advanced {
                ui.add_space(8.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        if ui.add(pill_button("Add Sticker", TEXT_PRIMARY)).on_hover_text("Stamp an image onto the selected side of the car").clicked() {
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
                        minimal_switch(ui, &mut self.decal_sticker_mirror, "Mirror Sticker");
                        ui.scope(|wui| {
                            if minimal_switch(wui, &mut self.decal_cover_glass, "Wrap Windows") {
                                self.decal_preview_dirty = true;
                            }
                        })
                        .response
                        .on_hover_text("Extend custom decal artwork across windshield and side glass");
                        ui.add_space(6.0);
                        ui.label(RichText::new("Car Paint").font(font_xs()).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.decal_primary_rgb).on_hover_text("Preview primary paint").changed() {
                            self.decal_preview_dirty = true;
                        }
                        if ui.color_edit_button_srgb(&mut self.decal_accent_rgb).on_hover_text("Preview accent paint").changed() {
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
                        if ui.add(pill_button("Clear Design", TEXT_MUTED)).clicked() {
                            self.ac_decal_packs.clear();
                            self.decal_diffuse_base_img = None;
                            self.decal_mask_img = None;
                            self.decal_finish_override = None;
                            self.decal_cover_glass = false;
                            self.decal_custom_img = Some(generate_decal_template_for_car(self.decal_car_label, Some(Path::new(&self.cooked_dir))));
                            self.decal_custom_path = format!("{} Template", self.decal_car_label);
                            self.decal_preview_dirty = true;
                        }
                    });
                });
            }

            ui.add_space(10.0);
            if self.decal_3d_mode {
                let car = self.decal_car_label;
                self.ensure_car_mesh_loaded(car);
            }
            if self.decal_preview_dirty || self.decal_preview_tex.is_none() {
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
                            340,
                        )
                    } else {
                        render_2d_car_decal_with_mask_preview(
                            self.decal_car_label,
                            Some(Path::new(&self.cooked_dir)),
                            preview_skin_ref,
                            self.decal_mask_img.as_ref(),
                            self.decal_primary_rgb,
                            self.decal_accent_rgb,
                            340,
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
                        340,
                    )
                };
                self.decal_preview_tex = Some(ctx.load_texture("decal_2d_vp", rgba_to_egui_image(&rendered), TextureOptions::LINEAR));
                self.decal_preview_dirty = false;
            }

            let mut next_target = None;
            let mut clear_decal_filters = false;
            let sel_idx = self.decal_target_idx;

            ui.columns(2, |cols| {
                let prev_dim = (cols[0].available_width() - 28.0).min(cols[0].available_height() - 56.0).clamp(190.0, 340.0);
                cols[0].vertical_centered(|ui| {
                    well_frame().show(ui, |wui| {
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
                    ui.add_space(6.0);
                    let display_name = self.decal_custom_path.replace(" UV", " Template");
                    ui.add(egui::Label::new(RichText::new(display_name).font(font_md()).color(TEXT_PRIMARY)).truncate());
                    if self.decal_3d_mode && self.decal_meshes.contains_key(self.decal_car_label) {
                        ui.label(
                            RichText::new("Drag to rotate · Scroll to zoom · Double-click to reset")
                                .font(font_xs())
                                .color(TEXT_MUTED),
                        );
                    }
                });

                cols[1].horizontal(|hui| {
                    hui.label(RichText::new("Decal You Own").font(font_md()).color(TEXT_PRIMARY));
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if minimal_switch(rui, &mut self.decal_filter_car_only, "This Car Only") {
                            self.decal_target_idx = 0;
                            self.cache_decal_key = None;
                        }
                    });
                });
                cols[1].add_space(4.0);
                cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |sui| {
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
                let ah = cols[1].available_height().max(180.0);
                let list_h = (ah - 16.0).max(140.0);
                list_frame().show(&mut cols[1], |ui| {
                    if self.cached_decal_idxs.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), list_h));
                        let filtered = list_ref.is_some_and(|items| !items.is_empty())
                            && (self.decal_filter_car_only || !self.decal_target_search.is_empty());
                        if paint_empty_with_action(
                            ui,
                            Vec2::new(ui.available_width(), list_h),
                            if filtered { "No Matching Decals" } else { "No Decals Found" },
                            if filtered { "Try clearing your search or showing all cars." } else { "Check the selected game folder." },
                            filtered.then_some("Clear Filters"),
                        ) {
                            clear_decal_filters = true;
                        }
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_decal_list")
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .show_rows(ui, ROW_H_COMPACT, self.cached_decal_idxs.len(), |ui, range| {
                                let Some(list) = list_ref else { return };
                                for i in range {
                                    let Some(&raw_i) = self.cached_decal_idxs.get(i) else { continue };
                                    let Some(d) = list.get(raw_i) else { continue };
                                    let swapped = is_pkg_swapped_cached(&d.asset_package, active_swaps, health_bak_set);
                                    let tag = if swapped { Some(("Custom", MINT)) } else { None };
                                    if minimal_row(ui, sel_idx == i, ROW_H_COMPACT, None, 0.0, &d.product, tag) {
                                        next_target = Some((i, d.product.clone(), d.asset_package.clone()));
                                    }
                                }
                            });
                    }
                });
            });

            if clear_decal_filters {
                self.decal_target_search.clear();
                self.decal_filter_car_only = false;
                self.decal_target_idx = 0;
                self.cache_decal_key = None;
            }
            if let Some((idx, prod, pkg)) = next_target {
                self.decal_target_idx = idx;
                if let Some(car) = detect_car_uv_label(&format!("{} {}", prod, pkg)) {
                    if matches!(car, "Octane" | "Fennec" | "Dominus") && self.decal_car_label != car {
                        self.decal_car_label = car;
                        if self.decal_custom_path.ends_with("UV") || self.decal_custom_path.ends_with("Template") {
                            self.decal_custom_img = Some(generate_decal_template_for_car(car, Some(Path::new(&self.cooked_dir))));
                            self.decal_custom_path = format!("{} Template", car);
                        }
                        self.decal_preview_dirty = true;
                    }
                }
            }
        });
    }

}
