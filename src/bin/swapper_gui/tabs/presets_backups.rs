//! Loadout Presets & Backups/Health tabs.

use crate::*;

impl RLSwapperGui {
    // ── 8. Presets ───────────────────────────────────────────────────────────
    pub(crate) fn render_presets_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("PRESETS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_save = !self.is_busy && !self.new_preset_name.trim().is_empty();
                if white_cta_button(rui, can_save, "Save Preset", 114.0) {
                    let preset = self.build_preset_from_active(&self.new_preset_name);
                    if save_preset_to_folder(&preset).is_none() {
                        self.status_is_error = true;
                        self.status_text = format!("Could not save preset '{}'", preset.name);
                        return;
                    }
                    self.state.active_preset_name = Some(preset.name.clone());
                    self.presets.retain(|p| {
                        !p.name.eq_ignore_ascii_case(&preset.name)
                            && preset_folder_key(&p.name) != preset_folder_key(&preset.name)
                    });
                    self.presets.push(preset);
                    self.save_presets();
                    self.save_state();
                    self.status_is_error = false;
                    self.status_text = format!("Saved preset '{}'", self.new_preset_name.trim());
                }
            });
        });
        ui.add_space(12.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut import_json_path: Option<PathBuf> = None;
            let mut enter_save_preset = false;
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 30.0), Layout::left_to_right(Align::Center), |ui| {
                ui.allocate_ui(Vec2::new(220.0, 30.0), |nui| {
                    egui::Frame::none()
                        .fill(BG_WELL)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .rounding(Rounding::ZERO)
                        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                        .show(nui, |ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.new_preset_name)
                                    .id(egui::Id::new("preset_name_te"))
                                    .hint_text(RichText::new("Preset name...").color(TEXT_MUTED))
                                    .frame(false)
                                    .desired_width(200.0),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                enter_save_preset = true;
                            }
                        });
                });
                if ui
                    .add_enabled(!self.is_busy, pill_button("Import .rlpack", MINT))
                    .on_hover_text("Import a shareable .rlpack bundle or preset .json file")
                    .clicked()
                {
                    import_json_path = rfd::FileDialog::new()
                        .add_filter("RL Swapper Loadout Pack", &["rlpack", "json"])
                        .pick_file();
                }
                if ui
                    .add(pill_button("Open Folder", TEXT_SECONDARY))
                    .on_hover_text("Open your saved presets folder")
                    .clicked()
                {
                    let _ = std::process::Command::new("explorer").arg(get_presets_dir()).spawn();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    minimal_switch(rui, &mut self.preset_clean_apply, "Clean Apply");
                });
            });
            if enter_save_preset && !self.is_busy && !self.new_preset_name.trim().is_empty() {
                let preset = self.build_preset_from_active(&self.new_preset_name);
                if save_preset_to_folder(&preset).is_none() {
                    self.status_is_error = true;
                    self.status_text = format!("Could not save preset '{}'", preset.name);
                    return;
                }
                self.state.active_preset_name = Some(preset.name.clone());
                self.presets.retain(|p| {
                    !p.name.eq_ignore_ascii_case(&preset.name)
                        && preset_folder_key(&p.name) != preset_folder_key(&preset.name)
                });
                self.presets.push(preset);
                self.save_presets();
                self.save_state();
                self.status_is_error = false;
                self.status_text = format!("Saved preset '{}'", self.new_preset_name.trim());
            }
            if let Some(p) = import_json_path {
                self.import_preset_file(&p);
            }
            ui.add_space(10.0);

            let mut delete_idx = None;
            let mut apply_pr: Option<LoadoutPreset> = None;
            let ah = ui.available_height().max(200.0);
            list_frame().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("min_presets_list")
                    .auto_shrink([false, false])
                    .max_height((ah - 18.0).max(140.0))
                    .show(ui, |ui| {
                        if self.presets.is_empty() {
                            paint_empty_preview(ui, Vec2::new(ui.available_width(), 160.0), "No Presets Saved", "Saves your swaps, decals, avatar, banner, ball, HUD & workshop map");
                        }
                        for (idx, pr) in self.presets.iter().enumerate() {
                            let sub = format_preset_summary(pr);
                            let is_active_pr = self
                                .state
                                .active_preset_name
                                .as_deref()
                                .map_or(false, |a| a.eq_ignore_ascii_case(&pr.name));
                            egui::Frame::none()
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, if is_active_pr { BORDER_ACTIVE } else { BORDER_SUBTLE }))
                                .rounding(Rounding::ZERO)
                                .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let iw = (ui.available_width() - 360.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(iw, 32.0), Layout::top_down(Align::LEFT), |iui| {
                                            let title_txt = if is_active_pr {
                                                format!("{} (Active)", pr.name)
                                            } else {
                                                pr.name.clone()
                                            };
                                            iui.add(
                                                egui::Label::new(
                                                    RichText::new(title_txt)
                                                        .font(FontId::monospace(12.7))
                                                        .color(if is_active_pr { MINT } else { TEXT_PRIMARY })
                                                        .strong(),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                            iui.add(
                                                egui::Label::new(RichText::new(sub).font(FontId::monospace(10.2)).color(TEXT_MUTED))
                                                    .truncate()
                                                    .selectable(false),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if rui.add_enabled(!self.is_busy, pill_button("Delete", CORAL)).clicked() {
                                                delete_idx = Some(idx);
                                            }
                                            if rui
                                                .add(pill_button(".rlpack", MINT))
                                                .on_hover_text("Export single-file shareable .rlpack (swaps + decals + ball + boost + graphics) for Discord")
                                                .clicked()
                                            {
                                                let fresh = load_preset_from_folder(&preset_folder_for_name(&pr.name))
                                                    .unwrap_or_else(|| pr.clone());
                                                let default_nm = format!("{}.rlpack", sanitize_folder_label(&fresh.name));
                                                if let Some(sp) = rfd::FileDialog::new()
                                                    .add_filter("RL Swapper Pack", &["rlpack"])
                                                    .set_file_name(&default_nm)
                                                    .save_file()
                                                {
                                                    match export_rlpack_file(&fresh, &sp) {
                                                        Ok(()) => {
                                                            self.status_is_error = false;
                                                            self.status_text = format!("Exported shareable pack {}", sp.display());
                                                        }
                                                        Err(e) => {
                                                            self.status_is_error = true;
                                                            self.status_text = e;
                                                        }
                                                    }
                                                }
                                            }
                                            if rui.add(pill_button("JSON", TEXT_SECONDARY)).clicked() {
                                                let fresh = load_preset_from_folder(&preset_folder_for_name(&pr.name))
                                                    .unwrap_or_else(|| pr.clone());
                                                let default_nm = format!("{}.json", sanitize_folder_label(&fresh.name));
                                                if let Some(sp) = rfd::FileDialog::new().set_file_name(&default_nm).save_file() {
                                                    match serde_json::to_string_pretty(&fresh)
                                                        .map_err(|e| format!("Serialize error: {e}"))
                                                        .and_then(|js| atomic_write_bytes(&sp, js.as_bytes()).map_err(|e| format!("Write failed: {e}")))
                                                    {
                                                        Ok(()) => {
                                                            self.status_is_error = false;
                                                            self.status_text = format!("Exported JSON {}", sp.display());
                                                        }
                                                        Err(e) => {
                                                            self.status_is_error = true;
                                                            self.status_text = e;
                                                        }
                                                    }
                                                }
                                            }
                                            if rui
                                                .add(pill_button("Folder", TEXT_SECONDARY))
                                                .on_hover_text("Open this preset's folder (PNG textures + preset.json)")
                                                .clicked()
                                            {
                                                let pdir = preset_folder_for_name(&pr.name);
                                                if !pdir.join("preset.json").is_file() {
                                                    let _ = save_preset_to_folder(pr);
                                                }
                                                let _ = std::process::Command::new("explorer").arg(pdir).spawn();
                                            }
                                            if white_cta_button(rui, !self.is_busy && !self.rl_running, "Apply", 78.0) {
                                                apply_pr = Some(pr.clone());
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
            });

            if let Some(i) = delete_idx {
                let name = &self.presets[i].name;
                let folder = preset_folder_for_name(name);
                if folder.exists() {
                    if !load_preset_from_folder(&folder).is_some_and(|p| p.name == *name) {
                        self.status_is_error = true;
                        self.status_text = "Preset folder changed or unreadable. Nothing deleted.".into();
                        return;
                    }
                    if let Err(e) = fs::remove_dir_all(&folder) {
                        self.status_is_error = true;
                        self.status_text = format!("Could not delete preset: {e}");
                        return;
                    }
                }
                let removed = self.presets.remove(i);
                if self
                    .state
                    .active_preset_name
                    .as_deref()
                    .map_or(false, |a| a.eq_ignore_ascii_case(&removed.name))
                {
                    self.state.active_preset_name = None;
                    self.save_state();
                }
                self.save_presets();
            }
            if let Some(pr_cl) = apply_pr {
                let clean = self.preset_clean_apply;
                self.apply_preset(pr_cl, clean);
            }
        });
    }

    // ── 9. Backups & Active Changes ──────────────────────────────────────────
    pub(crate) fn render_active_health_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("BACKUPS").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if white_cta_button(rui, !self.is_busy && !self.rl_running, "Restore All", 116.0) {
                    self.reset_all_swaps();
                }
                if rui
                    .add_enabled(
                        !self.is_busy && !self.rl_running && self.has_active_loadout(),
                        pill_button("Re-Apply All", MINT),
                    )
                    .on_hover_text("Re-apply all active swaps & studio mods onto current game files (ideal after a Rocket League update or Verify Files)")
                    .clicked()
                {
                    self.reapply_all_active_swaps();
                }
                if rui.add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, pill_button("Fix Issues", TEXT_PRIMARY)).clicked() {
                    let cdir = PathBuf::from(&self.cooked_dir);
                    if let Err(e) = ensure_rl_closed_for_write(&cdir) {
                        self.status_is_error = true;
                        self.status_text = e;
                    } else {
                        self.is_busy = true;
                        self.status_is_error = false;
                        self.status_text = "Verifying backups and scanning damaged borders...".into();
                        self.spawn_op_with_repaint(move |tx| match repair_cooked_health_detailed(&cdir) {
                            Ok(sum) => {
                                let mut parts = Vec::new();
                                if sum.healed_contaminated_baks > 0 {
                                    parts.push(format!("healed {} contaminated backup(s)", sum.healed_contaminated_baks));
                                }
                                if sum.synced_vault > 0 {
                                    parts.push(format!("synced {} to Vault", sum.synced_vault));
                                }
                                if sum.cleaned_stale_baks > 0 {
                                    parts.push(format!("cleaned {} stale .bak", sum.cleaned_stale_baks));
                                }
                                if sum.adopted_updated_files > 0 {
                                    parts.push(format!("adopted {} game-updated file(s)", sum.adopted_updated_files));
                                }
                                if sum.repaired_borders > 0 {
                                    parts.push(format!("fixed {} border(s)", sum.repaired_borders));
                                }
                                if sum.cleaned_temp_files > 0 {
                                    parts.push(format!("removed {} temp file(s)", sum.cleaned_temp_files));
                                }
                                let (ok, message) = if !sum.unrecoverable_contaminated.is_empty() {
                                    let base = if parts.is_empty() {
                                        String::new()
                                    } else {
                                        format!("{} · ", parts.join(" · "))
                                    };
                                    (
                                        false,
                                        format!(
                                            "{}{} backup(s) are already modified with no clean Vault copy (e.g. {}) — run Verify Game Files in Epic/Steam",
                                            base,
                                            sum.unrecoverable_contaminated.len(),
                                            sum.unrecoverable_contaminated[0]
                                        ),
                                    )
                                } else if parts.is_empty() {
                                    (true, "All backups & Pristine Vault verified clean".into())
                                } else {
                                    (true, format!("Health check: {}", parts.join(" · ")))
                                };
                                let mut cleared_pkgs = sum.cleaned_stale_pkgs;
                                cleared_pkgs.extend(sum.adopted_updated_pkgs);
                                cleared_pkgs.extend(sum.repaired_border_pkgs);
                                let sd = StudioStateDelta {
                                    pfp_preview_dirty: sum.repaired_borders > 0 || sum.healed_contaminated_baks > 0,
                                    force_refresh_swaps: !cleared_pkgs.is_empty(),
                                    ..Default::default()
                                };
                                let _ = tx.send(WorkerEvent::OperationDone {
                                    success: ok,
                                    message,
                                    swapped_pkgs: vec![],
                                    cleared_pkgs,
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
                }
                if rui.add_enabled(!self.is_busy, pill_button("Clear Cache", TEXT_SECONDARY)).clicked() {
                    clear_rl_texture_cache();
                    self.refresh_health_report();
                    self.status_is_error = false;
                    self.status_text = "Cleared game texture cache".into();
                }
            });
        });
        ui.add_space(12.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(ref rep) = self.health_report {
                ui.horizontal_wrapped(|ui| {
                    meta_col(ui, "Backups", &rep.total_bak_files.to_string(), TEXT_PRIMARY);
                    ui.add_space(20.0);
                    let cache = format!("{} files ({:.1} MiB)", rep.cache_file_count, rep.cache_bytes as f64 / 1_048_576.0);
                    meta_col(ui, "Texture Cache", &cache, TEXT_SECONDARY);
                    if !rep.missing_vault_backups.is_empty() {
                        ui.add_space(20.0);
                        meta_col(ui, "Missing Vault Copies", &rep.missing_vault_backups.len().to_string(), LEMON);
                    }
                    ui.add_space(20.0);
                    meta_col(
                        ui,
                        "Underpass",
                        if rep.underpass_swapped { "Workshop" } else { "Vanilla" },
                        if rep.underpass_swapped { MINT } else { TEXT_SECONDARY },
                    );
                    if !rep.damaged_avatar_borders.is_empty() {
                        ui.add_space(20.0);
                        meta_col(ui, "Damaged Borders", &rep.damaged_avatar_borders.len().to_string(), LEMON);
                    }
                    if !rep.contaminated_backups.is_empty() {
                        ui.add_space(20.0);
                        meta_col(ui, "Modified Backups", &rep.contaminated_backups.len().to_string(), CORAL);
                    }
                    if !rep.stale_vanilla_baks.is_empty() {
                        ui.add_space(20.0);
                        meta_col(ui, "Stale Backups", &rep.stale_vanilla_baks.len().to_string(), LEMON);
                    }
                    if !rep.externally_updated_files.is_empty() {
                        ui.add_space(20.0);
                        meta_col(ui, "Game-Updated", &rep.externally_updated_files.len().to_string(), LEMON);
                    }
                });
                if !rep.contaminated_backups.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, CORAL))
                        .rounding(Rounding::ZERO)
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            let sample: Vec<&str> = rep
                                .contaminated_backups
                                .iter()
                                .take(3)
                                .map(|(p, _)| p.as_str())
                                .collect();
                            let more = rep.contaminated_backups.len().saturating_sub(sample.len());
                            let list_str = if more > 0 {
                                format!("{} (+{} more)", sample.join(", "), more)
                            } else {
                                sample.join(", ")
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "WARNING: {} .bak file(s) contain already-modified data: {}. Click 'Fix Issues' to heal from Pristine Vault (or run Verify Game Files in Epic/Steam if no clean Vault copy exists).",
                                        rep.contaminated_backups.len(),
                                        list_str
                                    ))
                                    .font(FontId::monospace(10.2))
                                    .color(CORAL),
                                )
                                .wrap(),
                            );
                        });
                }
                if !rep.externally_updated_files.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, LEMON))
                        .rounding(Rounding::ZERO)
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            let sample: Vec<&str> = rep
                                .externally_updated_files
                                .iter()
                                .take(3)
                                .map(String::as_str)
                                .collect();
                            let more = rep.externally_updated_files.len().saturating_sub(sample.len());
                            let list_str = if more > 0 {
                                format!("{} (+{} more)", sample.join(", "), more)
                            } else {
                                sample.join(", ")
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "INFO: {} file(s) were updated by Rocket League while an older backup was active: {}. Click 'Fix Issues' to archive the old pre-patch backup and accept the new vanilla file.",
                                        rep.externally_updated_files.len(),
                                        list_str
                                    ))
                                    .font(FontId::monospace(10.2))
                                    .color(LEMON),
                                )
                                .wrap(),
                            );
                        });
                }
                ui.add_space(10.0);
            }

            let mut restore_key: Option<(String, String)> = None;
            let ah = ui.available_height().max(200.0);
            list_frame().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("min_health_list")
                    .auto_shrink([false, false])
                    .max_height((ah - 18.0).max(140.0))
                    .show(ui, |ui| {
                        let disk_baks = self.health_report.as_ref().map(|r| r.bak_filenames.as_slice()).unwrap_or(&[]);
                        let extra_ini_bak = (self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini"))
                            || (self.gfx_has_backup && !self.state.active_swaps.contains_key("tasystemsettings.ini"));
                        if self.state.active_swaps.is_empty() && disk_baks.is_empty() && !extra_ini_bak {
                            paint_empty_preview(ui, Vec2::new(ui.available_width(), 160.0), "All Files Vanilla", "No modified packages detected");
                        }
                        let mut sorted_swaps: Vec<&ActiveSwapRecord> = self.state.active_swaps.values().collect();
                        sorted_swaps.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.target_desc.cmp(&b.target_desc)));
                        for rec in &sorted_swaps {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                status_badge(ui, &rec.kind, TEXT_SECONDARY, false);
                                let w = (ui.available_width() - 92.0).max(80.0);
                                ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                    lui.add(
                                        egui::Label::new(RichText::new(format!("{} -> {}", rec.donor_desc, rec.target_desc)).color(TEXT_PRIMARY))
                                            .truncate()
                                            .selectable(false),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    let can_restore = !self.is_busy
                                        && (!self.rl_running || matches!(rec.kind.as_str(), "CONTROLS" | "GRAPHICS" | "WORKSHOP"));
                                    if rui.add_enabled(can_restore, pill_button("Restore", CORAL)).clicked() {
                                        restore_key = Some((rec.target_pkg.clone(), rec.target_desc.clone()));
                                    }
                                });
                            });
                        }
                        if self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini") {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                status_badge(ui, "CONTROLS", TEXT_MUTED, false);
                                let w = (ui.available_width() - 92.0).max(80.0);
                                ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                    lui.add(egui::Label::new(RichText::new("TAInput.ini backup").color(TEXT_SECONDARY)).truncate().selectable(false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if rui.add_enabled(!self.is_busy, pill_button("Restore", CORAL)).clicked() {
                                        restore_key = Some(("TAInput.ini".into(), "Controls (TAInput.ini)".into()));
                                    }
                                });
                            });
                        }
                        if self.gfx_has_backup && !self.state.active_swaps.contains_key("tasystemsettings.ini") {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                status_badge(ui, "GRAPHICS", TEXT_MUTED, false);
                                let w = (ui.available_width() - 92.0).max(80.0);
                                ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                    lui.add(egui::Label::new(RichText::new("TASystemSettings.ini backup").color(TEXT_SECONDARY)).truncate().selectable(false));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if rui.add_enabled(!self.is_busy, pill_button("Restore", CORAL)).clicked() {
                                        restore_key = Some(("TASystemSettings.ini".into(), "Graphics (TASystemSettings.ini)".into()));
                                    }
                                });
                            });
                        }
                        for pkg in disk_baks {
                            if !self.state.active_swaps.contains_key(&pkg.to_lowercase()) {
                                ui.horizontal(|ui| {
                                    ui.add_space(4.0);
                                    status_badge(ui, "BAK", TEXT_MUTED, false);
                                    let w = (ui.available_width() - 92.0).max(80.0);
                                    ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                        lui.add(
                                            egui::Label::new(RichText::new(pkg).color(TEXT_SECONDARY))
                                                .truncate()
                                                .selectable(false),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                        if rui.add_enabled(!self.is_busy && !self.rl_running, pill_button("Restore", CORAL)).clicked() {
                                            restore_key = Some((pkg.clone(), pkg.clone()));
                                        }
                                    });
                                });
                            }
                        }
                    });
            });

            if let Some((pkg, lbl)) = restore_key {
                self.restore_target_pkg(&pkg, &lbl);
            }
        });
    }

}
