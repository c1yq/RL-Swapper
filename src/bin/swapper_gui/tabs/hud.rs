//! Custom HUD Studio (Boost Meter & Scoreboard).

use crate::*;

impl RLSwapperGui {
    // ── 5B. Custom HUD Studio (Boost Meter & Scoreboard) ────────────────────
    pub(crate) fn render_custom_hud_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let hud_active = HUD_PACKAGES.iter().any(|p| self.is_pkg_swapped(p));

        ui.horizontal(|ui| {
            ui.label(RichText::new("HUD").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_apply = !self.is_busy && (self.hud_cfg.enable_boost || self.hud_cfg.enable_score);
                if white_cta_button(rui, can_apply, if self.is_busy { "Applying..." } else { "Apply HUD" }, 108.0) {
                    self.is_busy = true;
                    let cdir = PathBuf::from(&self.cooked_dir);
                    let cfg_cl = self.hud_cfg.clone();
                    self.spawn_op_with_repaint(move |tx| match build_custom_hud(&cdir, &cfg_cl) {
                        Ok((msg, pkgs)) => {
                            let recs: Vec<ActiveSwapRecord> = pkgs
                                .into_iter()
                                .map(|hp| {
                                    let friendly = match hp.to_lowercase().as_str() {
                                        "gfx_hud_sf.upk" => "Boost Meter HUD",
                                        "gfx_replayhud_sf.upk" => "Replay HUD",
                                        "gfx_spectatorhud_sf.upk" => "Spectator HUD",
                                        "gfx_hudmatchinfo_sf.upk" => "Scoreboard HUD",
                                        _ => "Custom HUD",
                                    };
                                    ActiveSwapRecord {
                                        target_pkg: hp,
                                        donor_desc: format!("HUD ({})", cfg_cl.preset_name),
                                        target_desc: friendly.into(),
                                        kind: "HUD".into(),
                                        slot: String::new(),
                                        donor_pkg: String::new(),
                                        donor_asset_path: String::new(),
                                        target_asset_path: String::new(),
                                        paint_hex: None,
                                        paint_name: None,
                                        strip_paint: false,
                                    }
                                })
                                .collect();
                            let mut sd = StudioStateDelta::default();
                            sd.hud = Some(cfg_cl);
                            let _ = tx.send(WorkerEvent::OperationDone {
                                success: true,
                                message: msg,
                                swapped_pkgs: recs,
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
                    });
                }
                if hud_active && rui.add_enabled(!self.is_busy, pill_button("Reset", CORAL)).clicked() {
                    let cdir = Path::new(&self.cooked_dir);
                    if let Err(e) = ensure_rl_closed_for_write(cdir) {
                        self.status_is_error = true;
                        self.status_text = e;
                    } else {
                        let cleared = reset_custom_hud(cdir);
                        for p in &cleared {
                            let k = p.to_lowercase();
                            self.state.active_swaps.remove(&k);
                            self.state.swap_history.retain(|x| x != &k);
                        }
                        self.state.active_studio.hud = None;
                        self.bump_swaps_revision();
                        self.save_state();
                        self.refresh_health_report();
                        self.status_is_error = false;
                        self.status_text = format!("Restored {} vanilla HUD package(s)", cleared.len());
                    }
                }
            });
        });
        ui.add_space(12.0);

        if self.hud_preview_dirty || self.hud_preview_tex.is_none() {
            let prev = render_hud_live_preview(&self.hud_cfg, 460, 250);
            self.hud_preview_tex = Some(ctx.load_texture("hud_studio_prev", rgba_to_egui_image(&prev), TextureOptions::LINEAR));
            self.hud_preview_dirty = false;
        }

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Theme").font(FontId::monospace(10.7)).color(TEXT_MUTED));
                let mut picked_preset: Option<&'static str> = None;
                egui::ComboBox::from_id_salt("hud_theme_preset_dd")
                    .selected_text(RichText::new(&self.hud_cfg.preset_name).color(TEXT_PRIMARY))
                    .width(142.0)
                    .show_ui(ui, |ui| {
                        for &p in &HudStudioConfig::PRESETS {
                            if ui.selectable_label(self.hud_cfg.preset_name == p, p).clicked() {
                                picked_preset = Some(p);
                            }
                        }
                    });
                if let Some(p) = picked_preset {
                    self.hud_cfg = HudStudioConfig::preset(p);
                    self.hud_preview_dirty = true;
                }
                ui.add_space(8.0);
                if minimal_switch(ui, &mut self.hud_cfg.enable_boost, "Boost Meter") {
                    self.hud_preview_dirty = true;
                }
                ui.add_space(6.0);
                if minimal_switch(ui, &mut self.hud_cfg.enable_score, "Scoreboard") {
                    self.hud_preview_dirty = true;
                }
            });
            ui.add_space(12.0);

            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| {
                    well_frame().show(ui, |wui| {
                        if let Some(ref tex) = self.hud_preview_tex {
                            let w = wui.available_width().min(440.0);
                            wui.image((tex.id(), Vec2::new(w, w * 250.0 / 460.0)));
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Live HUD Preview")
                            .font(FontId::monospace(10.4))
                            .color(TEXT_MUTED),
                    );
                });

                cols[1].vertical(|ui| {
                    let mut changed = false;
                    well_frame().show(ui, |bui| {
                        bui.set_min_width(bui.available_width());
                        bui.label(RichText::new("Boost Meter").font(FontId::monospace(11.7)).color(TEXT_PRIMARY).strong());
                        bui.add_space(6.0);
                        bui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("Start").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.boost.start_rgb).changed();
                            hui.label(RichText::new("End").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.boost.end_rgb).changed();
                            hui.label(RichText::new("Ring").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.boost.ring_rgb).changed();
                            hui.label(RichText::new("Back").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.boost.disc_rgb).changed();
                        });
                        bui.add_space(6.0);
                        bui.horizontal(|hui| {
                            hui.label(RichText::new("Opacity").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.add(egui::Slider::new(&mut self.hud_cfg.boost.disc_opacity, 0.15..=1.0).show_value(true)).changed();
                        });
                        bui.horizontal_wrapped(|hui| {
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.stripes, "Stripes");
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.shadow, "Glow");
                            changed |= minimal_switch(hui, &mut self.hud_cfg.boost.snow, "Sparkle");
                        });
                    });

                    ui.add_space(8.0);
                    well_frame().show(ui, |sui| {
                        sui.set_min_width(sui.available_width());
                        sui.label(RichText::new("Scoreboard").font(FontId::monospace(11.7)).color(TEXT_PRIMARY).strong());
                        sui.add_space(6.0);
                        sui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("Panel").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.score.panel_rgb).changed();
                            hui.label(RichText::new("Accent").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.color_edit_button_srgb(&mut self.hud_cfg.score.accent_rgb).changed();
                            hui.label(RichText::new("Opacity").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                            changed |= hui.add(egui::Slider::new(&mut self.hud_cfg.score.panel_opacity, 0.20..=1.0).show_value(true)).changed();
                        });
                        sui.add_space(4.0);
                        sui.horizontal_wrapped(|hui| {
                            changed |= minimal_switch(hui, &mut self.hud_cfg.score.stripes, "Stripes");
                            changed |= minimal_switch(hui, &mut self.hud_cfg.score.snow, "Sparkle");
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
