//! Graphics Presets (`TASystemSettings.ini`) manager tab.

use crate::*;

impl RLSwapperGui {
    // ── 5F. Graphics Presets (`TASystemSettings.ini`) Tab ────────────────────
    pub(crate) fn render_graphics_ini_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("GRAPHICS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(8.0);
            ui.label(
                RichText::new("TASYSTEMSETTINGS.INI  |  PRESERVES YOUR RES & FPS")
                    .font(FontId::monospace(9.8))
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if white_cta_button(rui, true, "APPLY GRAPHICS", 136.0) {
                    match apply_graphics_ini_settings(&self.gfx_cfg, self.gfx_lock_readonly) {
                        Ok(msg) => {
                            if let Some((c, ro, bak)) = read_current_graphics_settings() {
                                self.gfx_ini_dark_now = c.dark_lighting;
                                self.gfx_ini_readonly_now = ro;
                                self.gfx_has_backup = bak;
                            }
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
                    .add(pill_button("IMPORT .INI", TEXT_PRIMARY))
                    .on_hover_text("Import any community TASystemSettings.ini file")
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Rocket League INI", &["ini"])
                        .pick_file()
                    {
                        match import_custom_graphics_ini(&p, self.gfx_keep_res_on_import, self.gfx_lock_readonly) {
                            Ok(msg) => {
                                if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                                    self.gfx_ini_dark_now = cfg.dark_lighting;
                                    self.gfx_cfg = cfg;
                                    self.gfx_ini_readonly_now = ro;
                                    self.gfx_has_backup = bak;
                                }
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
                if rui
                    .add_enabled(self.gfx_has_backup, pill_button("RESTORE", LEMON))
                    .on_hover_text("Restore original TASystemSettings.ini from backup")
                    .clicked()
                {
                    match restore_graphics_ini_backup() {
                        Ok(msg) => {
                            if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                                self.gfx_ini_dark_now = cfg.dark_lighting;
                                self.gfx_cfg = cfg;
                                self.gfx_ini_readonly_now = ro;
                                self.gfx_has_backup = bak;
                            }
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                let (st_lbl, st_col) = if self.gfx_ini_dark_now {
                    ("DARK ACTIVE", MINT)
                } else if self.gfx_ini_readonly_now {
                    ("READ-ONLY", MINT)
                } else if self.gfx_has_backup {
                    ("BACKUP OK", TEXT_PRIMARY)
                } else {
                    ("STOCK INI", TEXT_SECONDARY)
                };
                status_badge(rui, st_lbl, st_col, true);
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.columns(2, |cols| {
                // Left column: Presets
                cols[0].vertical(|ui| {
                    ui.label(RichText::new("// PRESETS").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                    ui.add_space(4.0);
                    list_frame().show(ui, |lui| {
                        for preset in GraphicsPresetId::ALL {
                            let tag = match preset {
                                GraphicsPresetId::DarkTextures => Some(("DARK", MINT)),
                                GraphicsPresetId::DarkTexturesCompetitive => Some(("COMP", TEXT_PRIMARY)),
                                GraphicsPresetId::PotatoMaxFps => Some(("FPS", LEMON)),
                                GraphicsPresetId::ProEsport => Some(("PRO", TEXT_PRIMARY)),
                                GraphicsPresetId::UltraCrisp => Some(("4K", TEXT_SECONDARY)),
                            };
                            if minimal_row(lui, self.gfx_selected_preset == preset, 34.0, None, 0.0, preset.name(), tag) {
                                self.gfx_selected_preset = preset;
                                self.gfx_cfg = preset.config();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        wui.label(
                            RichText::new(self.gfx_selected_preset.name())
                                .font(FontId::monospace(11.2))
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        wui.add_space(3.0);
                        wui.add(
                            egui::Label::new(
                                RichText::new(self.gfx_selected_preset.short_desc())
                                    .font(FontId::monospace(10.2))
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        wui.add_space(4.0);
                        let ini_lbl = ta_system_settings_path()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "TASystemSettings.ini not found".into());
                        wui.add(
                            egui::Label::new(
                                RichText::new(ini_lbl)
                                    .font(FontId::monospace(9.4))
                                    .color(TEXT_MUTED),
                            )
                            .truncate(),
                        );
                    });
                });

                // Right column: Fine Tune Toggles & Texture LOD
                cols[1].vertical(|ui| {
                    ui.label(RichText::new("// FINE TUNE [SYSTEMSETTINGS]").font(FontId::monospace(10.2)).color(TEXT_MUTED));
                    ui.add_space(4.0);
                    well_frame().show(ui, |fui| {
                        fui.set_min_width(fui.available_width());
                        let mut edited = false;
                        fui.columns(2, |tcols| {
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.dark_lighting, "Dark Textures Lighting");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.zero_frame_lag, "Zero Frame Lag");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.dynamic_shadows, "Dynamic Shadows");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.bloom, "Bloom");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.depth_of_field, "Depth of Field");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.motion_blur, "Motion Blur");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.ambient_occlusion, "Ambient Occlusion");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.high_quality_materials, "High-Qual Materials");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.static_decals, "Static Decals");
                            let mut fx = self.gfx_cfg.lens_flares || self.gfx_cfg.light_shafts;
                            if minimal_switch(&mut tcols[1], &mut fx, "Lens Flares / Shafts") {
                                self.gfx_cfg.lens_flares = fx;
                                self.gfx_cfg.light_shafts = fx;
                                edited = true;
                            }
                        });
                        if edited {
                            self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                        }

                        fui.add_space(8.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("Texture LOD").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &sz in &[256u32, 512, 1024, 2048, 4096] {
                                let sel = self.gfx_cfg.max_lod_size == sz;
                                if hui
                                    .add(pill_button(
                                        &format!("{}px", sz),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.max_lod_size = sz;
                                    self.gfx_cfg.lod_bias = if sz <= 256 { 2 } else if sz >= 4096 { -1 } else { 0 };
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                        });
                        fui.add_space(4.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("Anisotropy").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &an in &[0i32, 4, 8, 16] {
                                let sel = self.gfx_cfg.max_anisotropy == an;
                                if hui
                                    .add(pill_button(
                                        &format!("{}x", an),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.max_anisotropy = an;
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                            hui.add_space(8.0);
                            hui.label(RichText::new("Detail").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &dm in &[0i32, 1, 2] {
                                let sel = self.gfx_cfg.detail_mode == dm;
                                if hui
                                    .add(pill_button(
                                        &dm.to_string(),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.detail_mode = dm;
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                        });
                    });

                    ui.add_space(8.0);
                    well_frame().show(ui, |sui| {
                        sui.set_min_width(sui.available_width());
                        minimal_switch(
                            sui,
                            &mut self.gfx_lock_readonly,
                            "Lock Read-Only (prevents RL from resetting INI tweaks)",
                        );
                        minimal_switch(
                            sui,
                            &mut self.gfx_keep_res_on_import,
                            "Keep my Resolution & FPS when importing external .ini files",
                        );
                    });
                });
            });
        });
    }

}
