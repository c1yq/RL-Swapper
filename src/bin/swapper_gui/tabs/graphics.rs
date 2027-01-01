//! Graphics Engine Tweaks (`TASystemSettings.ini`) manager tab.

use crate::*;

// A preset inferred from a few INI keys may differ from the actual editor settings.
fn matches_preset(cfg: &GraphicsIniSettings, preset: GraphicsPresetId) -> bool {
    cfg.preset_label == preset.name() && *cfg == preset.config()
}

impl RLSwapperGui {
    // ── 5F. Graphics Engine Tweaks (`TASystemSettings.ini`) Tab ──────────────
    pub(crate) fn render_graphics_ini_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Graphics")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            let applied_label = if let Some(ref ap) = self.state.active_graphics_preset {
                Some(ap.clone())
            } else if self.gfx_has_backup {
                Some(
                    self.gfx_inferred_preset
                        .clone()
                        .unwrap_or_else(|| "Custom".to_string()),
                )
            } else {
                None
            };
            if let Some(ref ap) = applied_label {
                ui.add_space(6.0);
                let badge_width = (ui.available_width() - 420.0).clamp(64.0, 180.0);
                ui.allocate_ui(Vec2::new(badge_width, CTRL_H), |ui| {
                    status_badge(ui, ap, MINT, true);
                }).response.on_hover_text(ap);
            }
            if self.gfx_ini_readonly_now {
                ui.add_space(4.0);
                status_badge(ui, "Read-Only", LEMON, false);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if primary_cta_btn(
                    rui,
                    !self.is_busy,
                    "Apply Graphics",
                    128.0,
                    Some("Waiting for the current task to finish"),
                ) {
                    match apply_graphics_ini_settings(&self.gfx_cfg, self.gfx_lock_readonly) {
                        Ok(msg) => {
                            let sel_name = self.gfx_selected_preset.name();
                            let lbl_trim = self.gfx_cfg.preset_label.trim();
                            let applied_tag = if matches_preset(&self.gfx_cfg, self.gfx_selected_preset) {
                                self.gfx_selected_preset.short_badge().to_string()
                            } else if lbl_trim == sel_name || (lbl_trim.starts_with(sel_name) && lbl_trim.contains("(Custom)")) {
                                format!("{}*", self.gfx_selected_preset.short_badge())
                            } else if !lbl_trim.is_empty() && lbl_trim != "Current TASystemSettings.ini" {
                                lbl_trim.chars().take(18).collect::<String>()
                            } else {
                                "Custom".to_string()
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
                    .add_enabled(!self.is_busy, header_button("Import Config", TEXT_PRIMARY))
                    .on_hover_text("Import a Rocket League graphics config (.ini)")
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
                                    .map(|s| s.chars().take(16).collect::<String>())
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or_else(|| "Imported".into());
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
                if self.gfx_has_backup
                    && rui
                        .add_enabled(!self.is_busy, header_button("Restore", CORAL))
                        .on_hover_text("Restore original graphics settings from backup")
                        .clicked()
                {
                    self.restore_target_pkg("TASystemSettings.ini", "Graphics");
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let body_h = ui.available_height().max(260.0);
            ui.columns(2, |cols| {
                // Left column: Presets & Summary
                cols[0].vertical(|ui| egui::ScrollArea::vertical()
                    .id_salt("gfx_left_scroll")
                    .max_height(body_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                    ui.horizontal(|hui| {
                        hui.label(
                            RichText::new("Presets")
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            let ini_tip = self
                                .gfx_ini_path_cache
                                .as_deref()
                                .map(|p| format!("Reload live values from {}", p))
                                .unwrap_or_else(|| "Reload current graphics config from disk".into());
                            if rui
                                .add(pill_button("Reload", TEXT_SECONDARY))
                                .on_hover_text(ini_tip)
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
                                    self.status_text = "Reloaded live graphics config from disk".into();
                                } else {
                                    self.refresh_config_status(false);
                                    self.status_is_error = true;
                                    self.status_text = if self.gfx_has_backup {
                                        "Cannot read TASystemSettings.ini. Use Restore to recover your backup."
                                    } else {
                                        "Cannot read TASystemSettings.ini. Check the game config folder."
                                    }.into();
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                    list_frame().show(ui, |lui| {
                        for preset in GraphicsPresetId::ALL {
                            let tag = match preset {
                                GraphicsPresetId::ProEsport => Some(("Pro", MINT)),
                                GraphicsPresetId::DarkTextures => Some(("Dark", TEXT_PRIMARY)),
                                GraphicsPresetId::DarkTexturesCompetitive => Some(("Comp", MINT)),
                                GraphicsPresetId::PotatoMaxFps => Some(("FPS", LEMON)),
                                GraphicsPresetId::UltraCrisp => Some(("4K", TEXT_SECONDARY)),
                            };
                            if minimal_row(
                                lui,
                                matches_preset(&self.gfx_cfg, preset),
                                ROW_H_ICON,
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
                        let preset = self.gfx_selected_preset;
                        let exact = matches_preset(&self.gfx_cfg, preset);
                        let title = if !exact && self.gfx_cfg.preset_label == preset.name() {
                            "Custom Graphics"
                        } else {
                            self.gfx_cfg.preset_label.as_str()
                        };
                        let summary = if exact {
                            preset.short_desc().to_string()
                        } else {
                            format!("3D scale {}%\nWorld textures {}px\nUI textures {}px\nAnisotropy {}x",
                                self.gfx_cfg.screen_percentage, self.gfx_cfg.max_lod_size,
                                self.gfx_cfg.ui_lod_size, self.gfx_cfg.max_anisotropy)
                        };
                        wui.label(
                            RichText::new(title)
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        ).on_hover_text(title);
                        wui.add_space(4.0);
                        wui.add(
                            egui::Label::new(
                                RichText::new(summary)
                                    .font(font_sm())
                                    .color(TEXT_SECONDARY),
                            )
                            .wrap(),
                        );
                        wui.add_space(6.0);
                        wui.add(
                            egui::Label::new(
                                RichText::new(
                                    "Set Resolution, FPS cap, VSync, Bloom & Shadows in Rocket League -> Video.",
                                )
                                .font(font_xs())
                                .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                    });
                }));

                // Right column: Engine Settings (scrollable so Preview Changes never clips on compact heights)
                cols[1].vertical(|ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("gfx_right_scroll")
                        .max_height(body_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Engine Settings")
                                    .font(font_md())
                                    .color(TEXT_PRIMARY)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            well_frame().show(ui, |fui| {
                                fui.set_min_width(fui.available_width());
                                let mut edited = false;
                                let compact = fui.available_width() < 344.0;
                                fui.columns(2, |tcols| {
                                    tcols[0].spacing_mut().item_spacing.y = 6.0;
                                    tcols[1].spacing_mut().item_spacing.y = 6.0;

                                    edited |= minimal_switch(
                                        &mut tcols[0],
                                        &mut self.gfx_cfg.zero_frame_lag,
                                        "Low Input Lag",
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[0],
                                        &mut self.gfx_cfg.disable_frame_sleep,
                                        if compact { "No CPU Sleep" } else { "No CPU Frame Sleep" },
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[0],
                                        &mut self.gfx_cfg.wait_for_gpu,
                                        "GPU Sync",
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[0],
                                        &mut self.gfx_cfg.dark_lighting,
                                        if compact { "Dark Lighting" } else { "Dark Arena Lighting" },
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
                                        "Boost Distortion",
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[1],
                                        &mut self.gfx_cfg.radial_blur,
                                        "Supersonic Blur",
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[1],
                                        &mut self.gfx_cfg.fog_volumes,
                                        "Arena Fog",
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[1],
                                        &mut self.gfx_cfg.apex_physics,
                                        if compact { "Cloth & Debris" } else { "Arena Cloth & Debris" },
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[1],
                                        &mut self.gfx_cfg.static_decals,
                                        if compact { "Static Decals" } else { "Static Field Decals" },
                                    );
                                    edited |= minimal_switch(
                                        &mut tcols[1],
                                        &mut self.gfx_cfg.dynamic_decals,
                                        if compact { "Skid Decals" } else { "Dynamic Skid Decals" },
                                    );
                                });

                                fui.add_space(10.0);
                                fui.horizontal(|hui| {
                                    hui.label(
                                        RichText::new("3D Scale")
                                            .font(font_sm())
                                            .color(TEXT_SECONDARY),
                                    )
                                    .on_hover_text(
                                        "Lowers internal 3D render resolution for higher FPS while keeping menus and HUD sharp",
                                    );
                                    hui.add_space(8.0);
                                    let sw = (hui.available_width() - 56.0).clamp(110.0, 220.0);
                                    hui.scope(|sui| {
                                        sui.spacing_mut().slider_width = sw;
                                        if sui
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
                                });

                                fui.add_space(8.0);
                                egui::Grid::new(("gfx_detail_grid", compact))
                                    .num_columns(4)
                                    .spacing([if compact { 6.0 } else { 10.0 }, 6.0])
                                    .show(fui, |gui| {
                                        gui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                        let label = |ui: &mut egui::Ui, full: &str, short: &str, tip: &str| {
                                            ui.label(RichText::new(if compact { short } else { full })
                                                .font(font_sm()).color(TEXT_MUTED)).on_hover_text(tip);
                                        };
                                        label(gui, "World Tex", "World", "World texture resolution");
                                        egui::ComboBox::from_id_salt("gfx_world_lod_dd")
                                            .selected_text(
                                                RichText::new(format!("{}px", self.gfx_cfg.max_lod_size))
                                                    .font(font_sm())
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .width(78.0)
                                            .show_ui(gui, |dui| {
                                                for &sz in &[128u32, 256, 512, 1024, 2048, 4096] {
                                                    if dui
                                                        .selectable_label(
                                                            self.gfx_cfg.max_lod_size == sz,
                                                            format!("{}px", sz),
                                                        )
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

                                        label(gui, "UI Tex", "UI", "Interface texture resolution");
                                        egui::ComboBox::from_id_salt("gfx_ui_lod_dd")
                                            .selected_text(
                                                RichText::new(format!("{}px", self.gfx_cfg.ui_lod_size))
                                                    .font(font_sm())
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .width(78.0)
                                            .show_ui(gui, |dui| {
                                                for &usz in &[1024u32, 2048, 4096] {
                                                    if dui
                                                        .selectable_label(
                                                            self.gfx_cfg.ui_lod_size == usz,
                                                            format!("{}px", usz),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.gfx_cfg.ui_lod_size = usz;
                                                        edited = true;
                                                    }
                                                }
                                            });
                                        gui.end_row();

                                        label(gui, "Anisotropy", "Aniso.", "Anisotropic filtering");
                                        egui::ComboBox::from_id_salt("gfx_aniso_dd")
                                            .selected_text(
                                                RichText::new(format!("{}x", self.gfx_cfg.max_anisotropy))
                                                    .font(font_sm())
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .width(78.0)
                                            .show_ui(gui, |dui| {
                                                for &an in &[1i32, 4, 8, 16] {
                                                    if dui
                                                        .selectable_label(
                                                            self.gfx_cfg.max_anisotropy == an,
                                                            format!("{}x", an),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.gfx_cfg.max_anisotropy = an;
                                                        edited = true;
                                                    }
                                                }
                                            });

                                        label(gui, "Particles", "FX LOD", "Particle detail level");
                                        let part_lbl = match self.gfx_cfg.particle_lod_bias {
                                            0 => "Full",
                                            1 => "Medium",
                                            _ => "Low",
                                        };
                                        egui::ComboBox::from_id_salt("gfx_part_dd")
                                            .selected_text(
                                                RichText::new(part_lbl).font(font_sm()).color(TEXT_PRIMARY),
                                            )
                                            .width(78.0)
                                            .show_ui(gui, |dui| {
                                                for &(pb, lbl) in &[(0i32, "Full"), (1, "Medium"), (2, "Low")] {
                                                    if dui
                                                        .selectable_label(self.gfx_cfg.particle_lod_bias == pb, lbl)
                                                        .clicked()
                                                    {
                                                        self.gfx_cfg.particle_lod_bias = pb;
                                                        edited = true;
                                                    }
                                                }
                                            });
                                        gui.end_row();
                                    });

                                if edited {
                                    let name = self.gfx_selected_preset.name();
                                    self.gfx_cfg.preset_label = if self.gfx_cfg.preset_label.starts_with(name) {
                                        format!("{name} (Custom)")
                                    } else {
                                        "Custom".into()
                                    };
                                }
                            });

                            ui.add_space(8.0);
                            well_frame().show(ui, |sui| {
                                sui.set_min_width(sui.available_width());
                                let compact = sui.available_width() < 340.0;
                                sui.horizontal_wrapped(|hui| {
                                    minimal_switch(hui, &mut self.gfx_lock_readonly, "Lock Read-Only");
                                    hui.add_space(8.0);
                                    minimal_switch(
                                        hui,
                                        &mut self.gfx_keep_res_on_import,
                                        if compact { "Keep Res/FPS" } else { "Keep Res/FPS on Import" },
                                    );
                                    hui.add_space(8.0);
                                    let dlbl = if self.gfx_show_diff {
                                        "Hide Changes"
                                    } else {
                                        "Preview Changes"
                                    };
                                    if hui
                                        .add(pill_button(
                                            dlbl,
                                            if self.gfx_show_diff { MINT } else { TEXT_SECONDARY },
                                        ))
                                        .on_hover_text("Preview exact config keys that will change before applying")
                                        .clicked()
                                    {
                                        self.gfx_show_diff = !self.gfx_show_diff;
                                        if self.gfx_show_diff {
                                            self.gfx_diff_cache_dirty = true;
                                        }
                                    }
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
                                            "Pending Changes ({})",
                                            changed_rows.len()
                                        ))
                                        .font(font_sm())
                                        .color(if changed_rows.is_empty() { TEXT_MUTED } else { MINT }),
                                    );
                                    dui.add_space(4.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt("gfx_ini_diff_scroll")
                                        .max_height(150.0)
                                        .auto_shrink([false, false])
                                        .show(dui, |sui| {
                                            if changed_rows.is_empty() {
                                                sui.label(
                                                    RichText::new("Already matches your current graphics file.")
                                                        .font(font_xs())
                                                        .color(TEXT_MUTED),
                                                );
                                            } else {
                                                let key_w = (sui.available_width() - 125.0).max(110.0);
                                                for row in &changed_rows {
                                                    sui.horizontal(|rui| {
                                                        rui.allocate_ui_with_layout(
                                                            Vec2::new(key_w, 18.0),
                                                            Layout::left_to_right(Align::Center),
                                                            |kui| {
                                                                kui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(&row.key)
                                                                            .font(font_xs())
                                                                            .color(TEXT_PRIMARY),
                                                                    )
                                                                    .truncate(),
                                                                )
                                                                .on_hover_text(&row.key);
                                                            },
                                                        );
                                                        rui.label(RichText::new(&row.current).font(font_xs()).color(CORAL));
                                                        rui.label(RichText::new("->").font(font_xs()).color(TEXT_MUTED));
                                                        rui.label(RichText::new(&row.next).font(font_xs()).color(MINT));
                                                    });
                                                }
                                            }
                                        });
                                });
                            }
                        });
                });
            });
        });
    }
}
