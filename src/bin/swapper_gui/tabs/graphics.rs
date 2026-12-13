//! Graphics Engine Tweaks (`TASystemSettings.ini`) manager tab.

use crate::*;

impl RLSwapperGui {
    // ── 5F. Graphics Engine Tweaks (`TASystemSettings.ini`) Tab ──────────────
    pub(crate) fn render_graphics_ini_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("GRAPHICS")
                    .font(FontId::monospace(16.0))
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if ui.available_width() > 650.0 {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("TRUE ENGINE-ONLY INI TWEAKS  |  ZERO PLACEBO KEYS")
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
                                self.gfx_inferred_preset =
                                    infer_graphics_preset_badge(&c).map(|s| s.to_string());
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
                        match import_custom_graphics_ini(
                            &p,
                            self.gfx_keep_res_on_import,
                            self.gfx_lock_readonly,
                        ) {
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
                                    self.gfx_inferred_preset =
                                        infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                    if let Some(pid) = infer_graphics_preset_id(&cfg) {
                                        self.gfx_selected_preset = pid;
                                    }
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
                                self.gfx_inferred_preset =
                                    infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                if let Some(pid) = infer_graphics_preset_id(&cfg) {
                                    self.gfx_selected_preset = pid;
                                }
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
                // Left column: Presets + Truth Note
                cols[0].vertical(|ui| {
                    ui.horizontal(|hui| {
                        hui.label(
                            RichText::new("// ENGINE PRESETS")
                                .font(FontId::monospace(10.2))
                                .color(TEXT_MUTED),
                        );
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            if rui
                                .add(pill_button("READ LIVE INI", TEXT_SECONDARY))
                                .on_hover_text("Reload current values from TASystemSettings.ini on disk")
                                .clicked()
                            {
                                if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                                    self.gfx_ini_dark_now = cfg.dark_lighting;
                                    self.gfx_inferred_preset =
                                        infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                    if let Some(pid) = infer_graphics_preset_id(&cfg) {
                                        self.gfx_selected_preset = pid;
                                    }
                                    self.gfx_cfg = cfg;
                                    self.gfx_ini_readonly_now = ro;
                                    self.gfx_has_backup = bak;
                                    self.gfx_diff_cache_dirty = true;
                                    self.status_is_error = false;
                                    self.status_text =
                                        "Loaded current TASystemSettings.ini from disk".into();
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                    list_frame().show(ui, |lui| {
                        for preset in GraphicsPresetId::ALL {
                            let tag = match preset {
                                GraphicsPresetId::ProEsport => Some(("PRO", MINT)),
                                GraphicsPresetId::DarkTextures => Some(("DARK", TEXT_PRIMARY)),
                                GraphicsPresetId::DarkTexturesCompetitive => Some(("COMP", MINT)),
                                GraphicsPresetId::PotatoMaxFps => Some(("FPS", LEMON)),
                                GraphicsPresetId::UltraCrisp => Some(("4K", TEXT_SECONDARY)),
                            };
                            if minimal_row(
                                lui,
                                self.gfx_selected_preset == preset,
                                34.0,
                                None,
                                0.0,
                                preset.name(),
                                tag,
                            ) {
                                self.gfx_selected_preset = preset;
                                self.gfx_cfg = preset.config();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    well_frame().show(ui, |wui| {
                        wui.set_min_width(wui.available_width());
                        wui.label(
                            RichText::new(&self.gfx_cfg.preset_label)
                                .font(FontId::monospace(11.2))
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        wui.add_space(3.0);
                        wui.add(
                            egui::Label::new(
                                RichText::new(self.gfx_selected_preset.short_desc())
                                    .font(FontId::monospace(10.0))
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        wui.add_space(6.0);
                        wui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Only verified DX11 engine keys not overridden by your cloud .save profile are modified here. Set Resolution, Window Mode, FPS Cap, VSync, Bloom & Shadows inside Rocket League -> Video.",
                                )
                                .font(FontId::monospace(9.4))
                                .color(TEXT_MUTED),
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
                                    .font(FontId::monospace(9.2))
                                    .color(TEXT_MUTED),
                            )
                            .truncate(),
                        );
                    });
                });

                // Right column: Verified Engine-Only Toggles, 3D Scale & Texture LODs
                cols[1].vertical(|ui| {
                    ui.label(
                        RichText::new("// LATENCY & HIDDEN ARENA ENGINE TWEAKS")
                            .font(FontId::monospace(10.2))
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);
                    well_frame().show(ui, |fui| {
                        fui.set_min_width(fui.available_width());
                        let mut edited = false;
                        fui.columns(2, |tcols| {
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.zero_frame_lag,
                                "Zero Render Lag",
                            );
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.disable_frame_sleep,
                                "No Frame Sleep/Yield",
                            );
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.wait_for_gpu,
                                "Wait For GPU Sync",
                            );
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.dark_lighting,
                                "Dark Arena Lighting",
                            );
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.translucent_arena_shaders,
                                "Translucent Walls",
                            );
                            edited |= minimal_switch(
                                &mut tcols[0],
                                &mut self.gfx_cfg.reflections,
                                "Floor Reflections",
                            );

                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.distortion,
                                "Boost Heat Distortion",
                            );
                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.radial_blur,
                                "Supersonic Radial Blur",
                            );
                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.fog_volumes,
                                "Arena Fog Volumes",
                            );
                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.apex_physics,
                                "APEX Cloth & Fracture",
                            );
                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.static_decals,
                                "Static Field Decals",
                            );
                            edited |= minimal_switch(
                                &mut tcols[1],
                                &mut self.gfx_cfg.dynamic_decals,
                                "Dynamic Skid Decals",
                            );
                        });

                        fui.add_space(8.0);
                        // ScreenPercentage (3D Render Scale %)
                        fui.horizontal_wrapped(|hui| {
                            hui.label(
                                RichText::new("3D Scale")
                                    .font(FontId::monospace(10.4))
                                    .color(TEXT_MUTED),
                            )
                            .on_hover_text(
                                "ScreenPercentage: lowers internal 3D render resolution for huge FPS gains while keeping HUD/UI 100% sharp",
                            );
                            for &pct in &[60u32, 75, 85, 92, 100] {
                                let sel = self.gfx_cfg.screen_percentage == pct;
                                if hui
                                    .add(pill_button(
                                        &format!("{}%", pct),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.screen_percentage = pct;
                                    edited = true;
                                }
                            }
                            if hui
                                .add(
                                    egui::Slider::new(&mut self.gfx_cfg.screen_percentage, 50..=100)
                                        .suffix("%")
                                        .show_value(true),
                                )
                                .changed()
                            {
                                edited = true;
                            }
                        });

                        fui.add_space(4.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(
                                RichText::new("Car/World LOD")
                                    .font(FontId::monospace(10.4))
                                    .color(TEXT_MUTED),
                            );
                            for &sz in &[128u32, 256, 512, 1024, 2048, 4096] {
                                let sel = self.gfx_cfg.max_lod_size == sz;
                                if hui
                                    .add(pill_button(
                                        &format!("{}px", sz),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.max_lod_size = sz;
                                    self.gfx_cfg.lod_bias = if sz <= 256 {
                                        2
                                    } else if sz >= 4096 {
                                        -1
                                    } else {
                                        0
                                    };
                                    edited = true;
                                }
                            }
                        });

                        fui.add_space(4.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(
                                RichText::new("UI LOD")
                                    .font(FontId::monospace(10.4))
                                    .color(TEXT_MUTED),
                            );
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
                                    edited = true;
                                }
                            }
                        });

                        fui.add_space(4.0);
                        fui.horizontal_wrapped(|hui| {
                            hui.label(
                                RichText::new("Anisotropy")
                                    .font(FontId::monospace(10.4))
                                    .color(TEXT_MUTED),
                            );
                            for &an in &[1i32, 4, 8, 16] {
                                let sel = self.gfx_cfg.max_anisotropy == an;
                                if hui
                                    .add(pill_button(
                                        &format!("{}x", an),
                                        if sel { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .clicked()
                                {
                                    self.gfx_cfg.max_anisotropy = an;
                                    edited = true;
                                }
                            }
                            hui.add_space(8.0);
                            hui.label(
                                RichText::new("Particles")
                                    .font(FontId::monospace(10.4))
                                    .color(TEXT_MUTED),
                            );
                            for &(pb, lbl) in &[(0i32, "FULL"), (1, "MED"), (2, "LOW")] {
                                let sel = self.gfx_cfg.particle_lod_bias == pb;
                                if hui
                                    .add(pill_button(lbl, if sel { MINT } else { TEXT_SECONDARY }))
                                    .clicked()
                                {
                                    self.gfx_cfg.particle_lod_bias = pb;
                                    edited = true;
                                }
                            }
                        });

                        if edited {
                            self.gfx_cfg.preset_label =
                                format!("{} (Custom)", self.gfx_selected_preset.name());
                        }
                    });

                    ui.add_space(8.0);
                    well_frame().show(ui, |sui| {
                        sui.set_min_width(sui.available_width());
                        sui.horizontal(|hui| {
                            minimal_switch(hui, &mut self.gfx_lock_readonly, "Lock Read-Only")
                                .then(|| {});
                            hui.add_space(8.0);
                            minimal_switch(
                                hui,
                                &mut self.gfx_keep_res_on_import,
                                "Keep Res/FPS on Import",
                            );
                            hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                let dlbl = if self.gfx_show_diff { "HIDE DIFF" } else { "SHOW DIFF" };
                                if rui
                                    .add(pill_button(
                                        dlbl,
                                        if self.gfx_show_diff { MINT } else { TEXT_SECONDARY },
                                    ))
                                    .on_hover_text(
                                        "Preview exact [SystemSettings] keys that will change before applying",
                                    )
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
                            self.gfx_diff_cached_rows = compute_graphics_ini_diff_from_text(
                                &self.gfx_ini_raw_cache,
                                &self.gfx_cfg,
                            );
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
                                RichText::new(format!(
                                    "// LIVE .INI DIFF ({} KEYS CHANGING)",
                                    changed_rows.len()
                                ))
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
                                            RichText::new(
                                                "No changes — TASystemSettings.ini already matches this config.",
                                            )
                                            .font(FontId::monospace(9.8))
                                            .color(TEXT_MUTED),
                                        );
                                    } else {
                                        for row in &changed_rows {
                                            sui.horizontal(|rui| {
                                                rui.label(
                                                    RichText::new(format!("{:<32}", row.key))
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
