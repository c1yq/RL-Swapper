//! Graphics Presets (`TASystemSettings.ini`) manager tab.

use crate::*;

impl RLSwapperGui {
    // ── 5F. Graphics Presets (`TASystemSettings.ini`) Tab ────────────────────
    pub(crate) fn render_graphics_ini_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("GRAPHICS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            if ui.available_width() > 650.0 {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("TASYSTEMSETTINGS.INI  |  PRESERVES RES & FPS")
                        .font(FontId::monospace(9.4))
                        .color(TEXT_MUTED),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if white_cta_button(rui, !self.is_busy, "APPLY GRAPHICS", 136.0) {
                    match apply_graphics_ini_settings(&self.gfx_cfg, self.gfx_lock_readonly) {
                        Ok(msg) => {
                            let sel_name = self.gfx_selected_preset.name();
                            let lbl_trim = self.gfx_cfg.preset_label.trim();
                            let applied_tag = if lbl_trim == sel_name {
                                self.gfx_selected_preset.short_badge().to_string()
                            } else if lbl_trim.starts_with(sel_name) && lbl_trim.contains("(Custom)") {
                                format!("{}*", self.gfx_selected_preset.short_badge())
                            } else if !lbl_trim.is_empty() && lbl_trim != "Current TASystemSettings.ini" {
                                lbl_trim.chars().take(18).collect::<String>()
                            } else {
                                format!("{}*", self.gfx_selected_preset.short_badge())
                            };
                            self.state.active_graphics_preset = Some(applied_tag.clone());
                            if let Some((c, ro, bak)) = read_current_graphics_settings() {
                                self.gfx_ini_dark_now = c.dark_lighting;
                                self.gfx_inferred_preset = infer_graphics_preset_badge(&c).map(|s| s.to_string());
                                self.gfx_ini_readonly_now = ro;
                                self.gfx_has_backup = bak;
                            }
                            self.gfx_diff_cache_dirty = true;
                            self.record_swap(ActiveSwapRecord {
                                target_pkg: "TASystemSettings.ini".into(),
                                donor_desc: applied_tag,
                                target_desc: "Graphics (TASystemSettings.ini)".into(),
                                kind: "GRAPHICS".into(),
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
                if rui
                    .add_enabled(!self.is_busy, pill_button("IMPORT .INI", TEXT_PRIMARY))
                    .on_hover_text("Import any community TASystemSettings.ini file")
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Rocket League INI", &["ini"])
                        .pick_file()
                    {
                        match import_custom_graphics_ini(&p, self.gfx_keep_res_on_import, self.gfx_lock_readonly) {
                            Ok(msg) => {
                                let imp_name = p
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .map(|s| s.chars().take(16).collect::<String>().to_ascii_uppercase())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or_else(|| "IMPORTED INI".into());
                                self.state.active_graphics_preset = Some(imp_name.clone());
                                if let Some((mut cfg, ro, bak)) = read_current_graphics_settings() {
                                    self.gfx_ini_dark_now = cfg.dark_lighting;
                                    self.gfx_inferred_preset = infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                    cfg.preset_label = imp_name.clone();
                                    self.gfx_cfg = cfg;
                                    self.gfx_ini_readonly_now = ro;
                                    self.gfx_has_backup = bak;
                                }
                                self.gfx_diff_cache_dirty = true;
                                self.record_swap(ActiveSwapRecord {
                                    target_pkg: "TASystemSettings.ini".into(),
                                    donor_desc: imp_name,
                                    target_desc: "Graphics (TASystemSettings.ini)".into(),
                                    kind: "GRAPHICS".into(),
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
                if rui
                    .add_enabled(!self.is_busy && self.gfx_has_backup, pill_button("RESTORE", LEMON))
                    .on_hover_text("Restore original TASystemSettings.ini from backup")
                    .clicked()
                {
                    match restore_graphics_ini_backup() {
                        Ok(msg) => {
                            self.state.active_graphics_preset = None;
                            if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                                self.gfx_ini_dark_now = cfg.dark_lighting;
                                self.gfx_inferred_preset = infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                self.gfx_cfg = cfg;
                                self.gfx_ini_readonly_now = ro;
                                self.gfx_has_backup = bak;
                            } else {
                                self.gfx_inferred_preset = None;
                                self.gfx_has_backup = false;
                                self.gfx_ini_readonly_now = false;
                            }
                            self.gfx_diff_cache_dirty = true;
                            self.health_bak_set.remove("tasystemsettings.ini");
                            self.state.active_swaps.remove("tasystemsettings.ini");
                            self.state.swap_history.retain(|x| x != "tasystemsettings.ini");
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
                // Crisp non-button terminal readout showing the currently applied preset (gated on active backup)
                let (applied_txt, applied_col) = if let Some(ref ap) = self.state.active_graphics_preset {
                    let ro_sfx = if self.gfx_ini_readonly_now { " [RO]" } else { "" };
                    (format!("APPLIED: {}{}", ap, ro_sfx), MINT)
                } else if self.gfx_has_backup {
                    let ro_sfx = if self.gfx_ini_readonly_now { " [RO]" } else { "" };
                    if let Some(ref inferred) = self.gfx_inferred_preset {
                        (format!("APPLIED: {}{}", inferred, ro_sfx), MINT)
                    } else {
                        (format!("APPLIED: CUSTOM{}", ro_sfx), TEXT_PRIMARY)
                    }
                } else {
                    ("STOCK INI".into(), TEXT_MUTED)
                };
                rui.add_space(6.0);
                rui.label(
                    RichText::new(applied_txt)
                        .font(FontId::monospace(10.2))
                        .color(applied_col)
                        .strong(),
                );
                paint_dot(rui, applied_col, 2.5);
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
                        let ini_lbl = self
                            .gfx_ini_path_cache
                            .as_deref()
                            .unwrap_or("TASystemSettings.ini not found");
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
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.vsync, "VSync (UseVsync)");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.zero_frame_lag, "Zero Frame Lag");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.wait_for_gpu, "Wait For GPU");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.dark_lighting, "Dark Textures Lighting");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.dynamic_shadows, "Dynamic Shadows");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.reflections, "Reflections");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.distortion, "Distortion");
                            edited |= minimal_switch(&mut tcols[0], &mut self.gfx_cfg.fog_volumes, "Fog Volumes");

                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.bloom, "Bloom");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.depth_of_field, "Depth of Field");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.motion_blur, "Motion Blur");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.ambient_occlusion, "Ambient Occlusion");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.high_quality_materials, "High-Qual Materials");
                            let mut fx = self.gfx_cfg.lens_flares || self.gfx_cfg.light_shafts;
                            if minimal_switch(&mut tcols[1], &mut fx, "Lens Flares / Shafts") {
                                self.gfx_cfg.lens_flares = fx;
                                self.gfx_cfg.light_shafts = fx;
                                edited = true;
                            }
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.static_decals, "Static Decals");
                            edited |= minimal_switch(&mut tcols[1], &mut self.gfx_cfg.dynamic_decals, "Dynamic Decals");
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
                            hui.label(RichText::new("UI LOD").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &usz in &[1024u32, 2048, 4096] {
                                let sel = self.gfx_cfg.ui_lod_size == usz;
                                if hui
                                    .add(pill_button(
                                        &format!("{}px", usz),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.ui_lod_size = usz;
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                            hui.add_space(8.0);
                            hui.label(RichText::new("Shadow").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &sr in &[256u32, 512, 1120, 2048] {
                                let sel = self.gfx_cfg.shadow_res == sr;
                                if hui
                                    .add(pill_button(
                                        &sr.to_string(),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.shadow_res = sr;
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
                        fui.add_space(6.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("Display").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for dm in DisplayModeOverride::ALL {
                                let sel = self.gfx_cfg.display_mode == dm;
                                if hui
                                    .add(pill_button(dm.label(), if sel { MINT } else { TEXT_SECONDARY }))
                                    .clicked()
                                {
                                    self.gfx_cfg.display_mode = dm;
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                        });
                        fui.add_space(4.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(RichText::new("FPS Cap").font(FontId::monospace(10.4)).color(TEXT_MUTED));
                            for &(opt, lbl) in &[
                                (None, "KEEP"),
                                (Some(120u32), "120"),
                                (Some(144), "144"),
                                (Some(240), "240"),
                                (Some(360), "360"),
                                (Some(480), "480"),
                                (Some(0), "UNCAP"),
                            ] {
                                let sel = self.gfx_cfg.custom_fps == opt;
                                if hui
                                    .add(pill_button(lbl, if sel { MINT } else { TEXT_SECONDARY }))
                                    .clicked()
                                {
                                    self.gfx_cfg.custom_fps = opt;
                                    self.gfx_cfg.preset_label = format!("{} (Custom)", self.gfx_selected_preset.name());
                                }
                            }
                        });
                        if let Some(ref mut fps_val) = self.gfx_cfg.custom_fps {
                            if *fps_val > 0 {
                                hui_fps_slider(fui, fps_val, &mut self.gfx_cfg.preset_label, self.gfx_selected_preset.name());
                            }
                        }
                    });

                    ui.add_space(8.0);
                    well_frame().show(ui, |sui| {
                        sui.set_min_width(sui.available_width());
                        sui.horizontal(|hui| {
                            minimal_switch(
                                hui,
                                &mut self.gfx_lock_readonly,
                                "Lock Read-Only",
                            );
                            hui.add_space(8.0);
                            minimal_switch(
                                hui,
                                &mut self.gfx_keep_res_on_import,
                                "Keep Res/FPS on Import",
                            );
                            hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                let dlbl = if self.gfx_show_diff { "HIDE DIFF" } else { "SHOW DIFF" };
                                if rui
                                    .add(pill_button(dlbl, if self.gfx_show_diff { MINT } else { TEXT_SECONDARY }))
                                    .on_hover_text("Preview exact [SystemSettings] keys that will change before applying")
                                    .clicked()
                                {
                                    self.gfx_show_diff = !self.gfx_show_diff;
                                    if self.gfx_show_diff {
                                        self.gfx_diff_cache_dirty = true;
                                    }
                                }
                            });
                        });
                    });

                    if self.gfx_show_diff {
                        if self.gfx_diff_cache_dirty {
                            self.gfx_ini_raw_cache = ta_system_settings_path()
                                .and_then(|p| read_ini_text_lossy(&p).ok())
                                .unwrap_or_default();
                            self.gfx_diff_cache_dirty = false;
                            self.gfx_diff_cache_sig.clear();
                        }
                        let cur_sig = format!("{:?}", self.gfx_cfg);
                        if self.gfx_diff_cache_sig != cur_sig {
                            self.gfx_diff_cached_rows =
                                compute_graphics_ini_diff_from_text(&self.gfx_ini_raw_cache, &self.gfx_cfg);
                            self.gfx_diff_cache_sig = cur_sig;
                        }
                        ui.add_space(6.0);
                        let changed_rows: Vec<&IniDiffRow> = self
                            .gfx_diff_cached_rows
                            .iter()
                            .filter(|r| r.changed)
                            .collect();
                        well_frame().show(ui, |dui| {
                            dui.set_min_width(dui.available_width());
                            dui.label(
                                RichText::new(format!("// LIVE .INI DIFF ({} KEYS CHANGING)", changed_rows.len()))
                                    .font(FontId::monospace(10.0))
                                    .color(if changed_rows.is_empty() { TEXT_MUTED } else { MINT }),
                            );
                            dui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("gfx_ini_diff_scroll")
                                .max_height(130.0)
                                .auto_shrink([false, false])
                                .show(dui, |sui| {
                                    if changed_rows.is_empty() {
                                        sui.label(
                                            RichText::new("No changes — TASystemSettings.ini already matches this config.")
                                                .font(FontId::monospace(9.8))
                                                .color(TEXT_MUTED),
                                        );
                                    } else {
                                        for row in &changed_rows {
                                            sui.horizontal(|rui| {
                                                rui.label(
                                                    RichText::new(format!("{:<26}", row.key))
                                                        .font(FontId::monospace(9.4))
                                                        .color(TEXT_PRIMARY),
                                                );
                                                rui.label(
                                                    RichText::new(&row.current)
                                                        .font(FontId::monospace(9.4))
                                                        .color(CORAL),
                                                );
                                                rui.label(
                                                    RichText::new("->")
                                                        .font(FontId::monospace(9.4))
                                                        .color(TEXT_MUTED),
                                                );
                                                rui.label(
                                                    RichText::new(&row.next)
                                                        .font(FontId::monospace(9.4))
                                                        .color(MINT),
                                                );
                                            });
                                        }
                                    }
                                });
                        });
                    }
                });
            });
        });
    }
}

fn hui_fps_slider(ui: &mut egui::Ui, fps_val: &mut u32, label: &mut String, preset_name: &str) {
    ui.add_space(2.0);
    ui.horizontal(|hui| {
        hui.label(RichText::new("Exact FPS").font(FontId::monospace(10.0)).color(TEXT_MUTED));
        if hui.add(egui::Slider::new(fps_val, 30..=1000).suffix(" fps")).changed() {
            *label = format!("{} (Custom)", preset_name);
        }
    });
}
