//! Custom Match Ball Studio (Quick Styles + AlphaConsole packs).

use crate::*;

impl RLSwapperGui {
    // ── 5. Custom Match Ball Studio ──────────────────────────────────────────
    pub(crate) fn render_custom_ball_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if !self.ball_initialized {
            let cooked = Path::new(&self.cooked_dir);
            self.ball_custom_img = Some(extract_ball_texture_preview(cooked).unwrap_or_else(|| generate_ball_template(None)));
            if self.ball_custom_path.eq_ignore_ascii_case("Vanilla Match Ball") {
                self.ball_custom_path = "Default Match Ball".into();
            }
            self.ball_orb_dirty = true;
            self.ball_initialized = true;
        }

        let ball_swapped = self.is_pkg_swapped("GameInfo_Soccar_SF.upk")
            || self.is_pkg_swapped("Mutators_SF.upk")
            || self.is_pkg_swapped("Mutators_Balls_SF.upk")
            || self.state.active_swaps.values().any(|r| r.kind == "BALL");
        let active_ball_name = self.state.active_studio.ball.as_ref().map(|b| b.name.clone());

        ui.horizontal(|ui| {
            ui.label(RichText::new("Match Ball").font(font_xl()).color(TEXT_PRIMARY));
            if ball_swapped {
                ui.add_space(6.0);
                status_badge(ui, "Custom", MINT, true);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let cta_lbl = if self.is_busy { "Applying..." } else { "Apply Ball" };
                let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists && self.ball_custom_img.is_some();
                if primary_cta_btn(
                    rui,
                    can_apply,
                    cta_lbl,
                    112.0,
                    if self.rl_running {
                        Some("Close Rocket League before applying ball changes")
                    } else if !self.cooked_dir_exists {
                        Some("Select your Rocket League folder first")
                    } else {
                        None
                    },
                ) {
                    let pack = self.ac_ball_packs.get(self.ac_ball_idx).cloned().unwrap_or_else(|| {
                        AlphaConsoleBallPack {
                            name: self.ball_custom_path.clone(),
                            group: String::new(),
                            diffuse_img: self.ball_custom_img.clone().unwrap(),
                            normal_img: self.ball_normal_img.clone(),
                            mask_img: self.ball_mask_img.clone(),
                            source_label: self.ball_custom_path.clone(),
                        }
                    });
                    save_custom_ball_to_library(&pack);
                    self.saved_balls_at = None;
                    self.is_busy = true;
                    let cdir = PathBuf::from(&self.cooked_dir);
                    let inc_mut = self.ball_include_mutators;
                    self.spawn_op_with_repaint(move |tx| match inject_custom_ball_all_modes(&cdir, &pack, inc_mut) {
                        Ok((msg, mod_pkgs)) => {
                            let recs: Vec<ActiveSwapRecord> = mod_pkgs
                                .into_iter()
                                .map(|mpkg| ActiveSwapRecord {
                                    target_pkg: mpkg.clone(),
                                    donor_desc: pack.name.clone(),
                                    target_desc: if mpkg.contains("Mutator") {
                                        "Mutator Balls".into()
                                    } else {
                                        "Match Ball".into()
                                    },
                                    kind: "BALL".into(),
                                    slot: String::new(),
                                    donor_pkg: String::new(),
                                    donor_asset_path: String::new(),
                                    target_asset_path: String::new(),
                                    paint_hex: None,
                                    paint_name: None,
                                    strip_paint: false,
                                    ..Default::default()
                                })
                                .collect();
                            let ball_ref = save_studio_png_file("ball_diffuse.png", &pack.diffuse_img, 2048).map(|diff_file| ActiveCustomBallRef {
                                name: if pack.name.trim().is_empty() { "Custom Ball".into() } else { pack.name.clone() },
                                diffuse_file: diff_file,
                                normal_file: pack.normal_img.as_ref().and_then(|im| save_studio_png_file("ball_normal.png", im, 2048)),
                                mask_file: pack.mask_img.as_ref().and_then(|im| save_studio_png_file("ball_mask.png", im, 2048)),
                                include_mutators: inc_mut,
                            });
                            let mut sd = StudioStateDelta::default();
                            sd.ball = ball_ref;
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
                if ball_swapped {
                    let can_r = !self.is_busy && !self.rl_running && !self.rl_restarting;
                    let resp = rui.add_enabled(can_r, header_button("Reset", CORAL));
                    if !can_r && self.rl_running {
                        resp.clone().on_disabled_hover_text("Close Rocket League first");
                    }
                    if resp.clicked() {
                        let cdir = PathBuf::from(&self.cooked_dir);
                        if let Err(e) = ensure_rl_closed_for_write(&cdir) {
                            self.status_is_error = true;
                            self.status_text = e;
                        } else {
                            let mut to_restore: Vec<(String, String)> = self
                                .state
                                .active_swaps
                                .values()
                                .filter(|r| r.kind == "BALL")
                                .map(|r| (r.target_pkg.clone(), r.target_desc.clone()))
                                .collect();
                            for (pkg, lbl) in [
                                ("GameInfo_Soccar_SF.upk", "Match Ball"),
                                ("Mutators_SF.upk", "Mutators Ball"),
                                ("Mutators_Balls_SF.upk", "Mutator Balls"),
                            ] {
                                if self.is_pkg_swapped(pkg)
                                    && !to_restore.iter().any(|(p, _)| p.eq_ignore_ascii_case(pkg))
                                {
                                    to_restore.push((pkg.into(), lbl.into()));
                                }
                            }
                            self.is_busy = true;
                            self.status_is_error = false;
                            self.status_text = "Restoring default Match Ball...".into();
                            self.spawn_op_with_repaint(move |tx| {
                                if let Ok(entries) = fs::read_dir(&cdir) {
                                    for e in entries.flatten() {
                                        let nm = e.file_name().to_string_lossy().to_string();
                                        let low = nm.to_ascii_lowercase();
                                        if low.starts_with("gameinfo_") && low.ends_with("_sf.upk.bak") {
                                            let base = nm[..nm.len() - 4].to_string();
                                            if !to_restore.iter().any(|(p, _)| p.eq_ignore_ascii_case(&base)) {
                                                to_restore.push((base.clone(), base));
                                            }
                                        }
                                    }
                                }
                                let mut cleared_pkgs = Vec::new();
                                let mut failed = Vec::new();
                                for (pkg, lbl) in to_restore {
                                    let p = cdir.join(&pkg);
                                    let bak_ex = package_needs_restore(&p);
                                    if restore_single_package(&p) || !bak_ex {
                                        append_swap_history_log(&format!("RESTORE {} ({})", lbl, pkg));
                                        cleared_pkgs.push(pkg);
                                    } else {
                                        failed.push(lbl);
                                    }
                                }
                                clear_rl_texture_cache();
                                let ok = failed.is_empty();
                                let msg = if ok {
                                    "Restored default Match Ball".into()
                                } else {
                                    format!("Failed restoring {} — make sure Rocket League is closed", failed[0])
                                };
                                let _ = tx.send(WorkerEvent::OperationDone {
                                    success: ok,
                                    message: msg,
                                    swapped_pkgs: vec![],
                                    cleared_pkgs,
                                    studio_delta: None,
                                });
                            });
                        }
                    }
                }
            });
        });
        ui.add_space(12.0);

        if self.ball_orb_dirty {
            if let Some(ref b_im) = self.ball_custom_img {
                let orb = render_2d_ball_orb_preview(b_im, 256, None);
                self.ball_orb_tex = Some(ctx.load_texture("ball_2d_orb", rgba_to_egui_image(&orb), TextureOptions::LINEAR));
            }
            self.ball_norm_tex = self.ball_normal_img.as_ref().map(|n_im| {
                let nf = imageops::resize(n_im, 140, 140, FilterType::Triangle);
                ctx.load_texture("ball_norm", rgba_to_egui_image(&nf), TextureOptions::LINEAR)
            });
            self.ball_mask_tex = self.ball_mask_img.as_ref().map(|m_im| {
                let mf = imageops::resize(m_im, 140, 140, FilterType::Triangle);
                ctx.load_texture("ball_mask", rgba_to_egui_image(&mf), TextureOptions::LINEAR)
            });
            self.ball_orb_dirty = false;
        }

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.horizontal_wrapped(|lui| {
                    if lui
                        .add(pill_button("Import Ball...", TEXT_PRIMARY))
                        .on_hover_text("Load a PNG/JPG/WEBP texture or AlphaConsole ball pack (.zip / .json)")
                        .clicked()
                    {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Ball Texture or Pack", &["png", "jpg", "jpeg", "webp", "zip", "json"])
                            .pick_file()
                        {
                            self.import_ball_file(&p);
                        }
                    }

                    lui.scope(|sui| {
                        minimal_switch(sui, &mut self.ball_include_mutators, "All Modes");
                    })
                    .response
                    .on_hover_text("Also replace Hoops, Snow Day, Dropshot, and Mutator balls");

                    if self.saved_balls_at.map_or(true, |t| t.elapsed() > std::time::Duration::from_secs(3)) {
                        self.saved_balls_cache = list_saved_custom_balls();
                        self.saved_balls_at = Some(std::time::Instant::now());
                    }
                    if !self.saved_balls_cache.is_empty() {
                        let mut picked_saved_ball = None;
                        egui::ComboBox::from_id_salt("saved_ball_lib_dd")
                            .selected_text(RichText::new("Saved").color(TEXT_SECONDARY))
                            .width(104.0)
                            .show_ui(lui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (nm, dir) in &self.saved_balls_cache {
                                    if dui.selectable_label(false, nm).clicked() {
                                        picked_saved_ball = Some(dir.clone());
                                    }
                                }
                            });
                        if let Some(dir) = picked_saved_ball {
                            self.import_ball_file(&dir);
                        }
                    }

                    if self.ac_ball_packs.len() > 1 {
                        if self.ac_ball_idx >= self.ac_ball_packs.len() {
                            self.ac_ball_idx = 0;
                        }
                        let cur_nm = self.ac_ball_packs[self.ac_ball_idx].name.clone();
                        let mut picked = None;
                        egui::ComboBox::from_id_salt("ac_ball_preset")
                            .selected_text(cur_nm)
                            .width(150.0)
                            .show_ui(lui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (i, p) in self.ac_ball_packs.iter().enumerate() {
                                    if dui.selectable_label(self.ac_ball_idx == i, &p.name).clicked() {
                                        picked = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = picked {
                            self.ac_ball_idx = i;
                            self.apply_selected_ac_ball_pack();
                        }
                    }
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let more_lbl = if self.ball_show_advanced { "Hide Tools" } else { "Tools" };
                    if rui
                        .add(pill_button(more_lbl, if self.ball_show_advanced { TEXT_PRIMARY } else { TEXT_SECONDARY }))
                        .clicked()
                    {
                        self.ball_show_advanced = !self.ball_show_advanced;
                    }
                });
            });

            if self.ball_show_advanced {
                ui.add_space(8.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        if ui.add(pill_button("Import Folder", TEXT_SECONDARY)).clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                self.import_ball_file(&dir);
                            }
                        }
                        if ui.add(pill_button("Export Template", TEXT_SECONDARY)).clicked() {
                            let tpl = generate_ball_template(Some(Path::new(&self.cooked_dir)));
                            if let Some(sp) = rfd::FileDialog::new().set_file_name("Ball_Template.png").save_file() {
                                match tpl.save(&sp) {
                                    Ok(()) => {
                                        self.status_is_error = false;
                                        self.status_text = format!("Exported template to {}", sp.display());
                                    }
                                    Err(e) => {
                                        self.status_is_error = true;
                                        self.status_text = format!("Could not save template: {}", e);
                                    }
                                }
                            }
                        }
                    });
                });
            }
            ui.add_space(10.0);

            let stage_h = ui.available_height().max(220.0);
            let mut pick_ball_style: Option<&'static str> = None;
            let mut pick_default_ball = false;
            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| {
                    let orb_sz = (ui.available_width() - 32.0).min(stage_h - 68.0).clamp(160.0, 250.0);
                    ui.add_space(((stage_h - orb_sz - 56.0) * 0.35).max(8.0));
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.ball_orb_tex {
                            wui.image((tex.id(), Vec2::splat(orb_sz)));
                        }
                    });
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(&self.ball_custom_path).font(font_lg()).color(TEXT_PRIMARY)).truncate());
                });

                cols[1].vertical(|ui| {
                    ui.label(RichText::new("Quick Styles").font(font_md()).color(TEXT_PRIMARY));
                    ui.add_space(6.0);
                    let list_h = (ui.available_height() - if self.ball_norm_tex.is_some() || self.ball_mask_tex.is_some() { 38.0 } else { 14.0 }).max(140.0);
                    list_frame().show(ui, |lui| {
                        egui::ScrollArea::vertical()
                            .id_salt("ball_quick_styles_scroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(lui, |sui| {
                                let is_def = self.ball_custom_path.contains("Vanilla") || self.ball_custom_path.contains("Default");
                                if minimal_row(sui, is_def, ROW_H_COMPACT, None, 0.0, "Default Match Ball", Some(("Original", TEXT_MUTED))) {
                                    pick_default_ball = true;
                                }
                                for &nm in &BUILTIN_BALL_LOOKS {
                                    let is_sel = self.ball_custom_path == nm;
                                    let is_active = ball_swapped && active_ball_name.as_deref() == Some(nm);
                                    let tag = if is_active { Some(("Active", MINT)) } else { None };
                                    if minimal_row(sui, is_sel, ROW_H_COMPACT, None, 0.0, nm, tag) {
                                        pick_ball_style = Some(nm);
                                    }
                                }
                            });
                    });

                    if self.ball_norm_tex.is_some() || self.ball_mask_tex.is_some() {
                        ui.add_space(8.0);
                        let mut parts = Vec::new();
                        if self.ball_norm_tex.is_some() {
                            parts.push("Surface Detail");
                        }
                        if self.ball_mask_tex.is_some() {
                            parts.push("Color Mask");
                        }
                        ui.label(
                            RichText::new(format!("Includes {}", parts.join(" & ")))
                                .font(font_xs())
                                .color(TEXT_MUTED),
                        );
                    }
                });
            });

            if pick_default_ball {
                self.ac_ball_packs.clear();
                self.ball_normal_img = None;
                self.ball_mask_img = None;
                self.ball_custom_img = Some(
                    load_pristine_vanilla_ball_1024(Path::new(&self.cooked_dir))
                        .or_else(|| extract_ball_texture_preview(Path::new(&self.cooked_dir)))
                        .unwrap_or_else(|| generate_ball_template(None)),
                );
                self.ball_custom_path = "Default Match Ball".into();
                self.ball_orb_dirty = true;
            } else if let Some(nm) = pick_ball_style {
                self.ac_ball_packs.clear();
                self.ball_normal_img = None;
                self.ball_mask_img = None;
                self.ball_custom_img = Some(generate_builtin_ball_look_for_cooked(nm, Some(Path::new(&self.cooked_dir))));
                self.ball_custom_path = nm.to_string();
                self.ball_orb_dirty = true;
            }
        });
    }

}
