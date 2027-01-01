//! Custom Boost Meter HUD Studio.

use crate::*;

impl RLSwapperGui {
    // ── 5B. Custom Boost Meter Studio ────────────────────────────────────────
    pub(crate) fn render_custom_hud_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let hud_active = HUD_PACKAGES.iter().any(|p| self.is_pkg_swapped(p));

        ui.horizontal(|ui| {
            ui.label(RichText::new("Boost Meter").font(font_xl()).color(TEXT_PRIMARY));
            if hud_active {
                ui.add_space(6.0);
                status_badge(ui, "Custom", MINT, true);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_apply = !self.is_busy && !self.rl_running && self.cooked_dir_exists;
                if primary_cta_btn(
                    rui,
                    can_apply,
                    if self.is_busy { "Applying..." } else { "Apply HUD" },
                    112.0,
                    if self.rl_running {
                        Some("Close Rocket League before applying HUD changes")
                    } else if !self.cooked_dir_exists {
                        Some("Select your Rocket League folder first")
                    } else {
                        None
                    },
                ) {
                    self.is_busy = true;
                    let cdir = PathBuf::from(&self.cooked_dir);
                    let cfg_cl = self.hud_cfg.clone();
                    self.spawn_op_with_repaint(move |tx| match build_custom_hud_with_legacy(&cdir, &cfg_cl) {
                        Ok((msg, pkgs, legacy_cleared)) => {
                            let recs: Vec<ActiveSwapRecord> = pkgs
                                .into_iter()
                                .map(|hp| {
                                    let friendly = match hp.to_lowercase().as_str() {
                                        "gfx_hud_sf.upk" => "Boost Meter HUD",
                                        "gfx_replayhud_sf.upk" => "Replay Boost HUD",
                                        "gfx_spectatorhud_sf.upk" => "Spectator Boost HUD",
                                        _ => "Boost Meter HUD",
                                    };
                                    ActiveSwapRecord {
                                        target_pkg: hp,
                                        donor_desc: format!("Boost Meter ({})", cfg_cl.preset_name),
                                        target_desc: friendly.into(),
                                        kind: "HUD".into(),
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
                            sd.hud = Some(cfg_cl);
                            let _ = tx.send(WorkerEvent::OperationDone {
                                success: true,
                                message: msg,
                                swapped_pkgs: recs,
                                cleared_pkgs: legacy_cleared,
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
                if hud_active {
                    let can_r = !self.is_busy && !self.rl_running;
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
                            self.is_busy = true;
                            self.status_is_error = false;
                            self.status_text = "Restoring default Boost Meter...".into();
                            self.spawn_op_with_repaint(move |tx| match reset_custom_hud_detailed(&cdir) {
                                Ok((cleared, failed)) => {
                                    let ok = failed.is_empty();
                                    let msg = if ok {
                                        "Restored default Boost Meter".into()
                                    } else {
                                        format!(
                                            "Restored partial HUD ({} locked file(s), e.g. {})",
                                            failed.len(),
                                            failed[0]
                                        )
                                    };
                                    let _ = tx.send(WorkerEvent::OperationDone {
                                        success: ok,
                                        message: msg,
                                        swapped_pkgs: vec![],
                                        cleared_pkgs: cleared,
                                        studio_delta: Some(Box::new(StudioStateDelta {
                                            force_refresh_swaps: true,
                                            ..Default::default()
                                        })),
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
                }
            });
        });
        ui.add_space(10.0);

        if self.hud_preview_dirty || self.hud_preview_tex.is_none() {
            let prev = render_hud_live_preview(&self.hud_cfg, 460, 250);
            self.hud_preview_tex = Some(ctx.load_texture("hud_studio_prev", rgba_to_egui_image(&prev), TextureOptions::LINEAR));
            self.hud_preview_dirty = false;
        }

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| {
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.hud_preview_tex {
                            let w = wui.available_width().min(440.0);
                            wui.image((tex.id(), Vec2::new(w, w * 250.0 / 460.0)));
                        }
                    });
                });

                cols[1].vertical(|ui| {
                    let mut changed = false;
                    well_frame().show(ui, |bui| {
                        bui.set_min_width(bui.available_width());
                        bui.horizontal(|hui| {
                            hui.label(RichText::new("Theme").font(font_sm()).color(TEXT_MUTED));
                            let mut picked_preset: Option<&'static str> = None;
                            egui::ComboBox::from_id_salt("hud_theme_preset_dd")
                                .selected_text(RichText::new(&self.hud_cfg.preset_name).color(TEXT_PRIMARY))
                                .width(164.0)
                                .show_ui(hui, |dui| {
                                    dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                    for &p in &HudStudioConfig::PRESETS {
                                        if dui.selectable_label(self.hud_cfg.preset_name == p, p).clicked() {
                                            picked_preset = Some(p);
                                        }
                                    }
                                });
                            if let Some(p) = picked_preset {
                                self.hud_cfg = HudStudioConfig::preset(p);
                                self.hud_preview_dirty = true;
                            }
                        });
                        bui.add_space(10.0);

                        // Crisp 2x2 color grid with Extend wrap mode so labels never truncate
                        egui::Grid::new("hud_color_grid")
                            .num_columns(4)
                            .spacing(Vec2::new(10.0, 8.0))
                            .show(bui, |gui| {
                                gui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                gui.label(RichText::new("Fill Start").font(font_sm()).color(TEXT_MUTED));
                                changed |= gui.color_edit_button_srgb(&mut self.hud_cfg.boost.start_rgb).changed();
                                gui.label(RichText::new("Fill End").font(font_sm()).color(TEXT_MUTED));
                                changed |= gui.color_edit_button_srgb(&mut self.hud_cfg.boost.end_rgb).changed();
                                gui.end_row();

                                gui.label(RichText::new("Outer Ring").font(font_sm()).color(TEXT_MUTED));
                                changed |= gui.color_edit_button_srgb(&mut self.hud_cfg.boost.ring_rgb).changed();
                                gui.label(RichText::new("Background").font(font_sm()).color(TEXT_MUTED));
                                egui::Frame::none()
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .show(gui, |cui| {
                                        changed |= cui.color_edit_button_srgb(&mut self.hud_cfg.boost.disc_rgb).changed();
                                    });
                                gui.end_row();
                            });

                        bui.add_space(10.0);
                        bui.horizontal(|hui| {
                            hui.label(RichText::new("Background Opacity").font(font_sm()).color(TEXT_MUTED));
                            changed |= hui
                                .add(
                                    egui::Slider::new(&mut self.hud_cfg.boost.disc_opacity, 0.15..=1.0)
                                        .custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32)),
                                )
                                .changed();
                        });
                        bui.add_space(8.0);
                        bui.horizontal_wrapped(|hui| {
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.stripes, "Stripes");
                            hui.add_space(8.0);
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.shadow, "Glow");
                            hui.add_space(8.0);
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.snow, "Sparkle");
                        });
                    });

                    if changed {
                        self.hud_cfg.preset_name = "Custom".into();
                        self.hud_preview_dirty = true;
                    }
                });
            });
        });
    }
}
