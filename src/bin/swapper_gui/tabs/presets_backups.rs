//! Loadout Presets & Backups/Health tabs.

use crate::*;

fn friendly_kind_label(kind: &str) -> &str {
    match kind {
        "COSMETIC" => "Cosmetic",
        "AUDIO" => "Audio",
        "CONTROLS" => "Controls",
        "GRAPHICS" => "Graphics",
        "WORKSHOP" => "Workshop",
        "SKYBOX" => "Skybox",
        "DECAL" => "Decal",
        "BALL" => "Ball",
        "HUD" => "HUD",
        "PFP" => "Avatar",
        "BANNER" => "Banner",
        "TEXT" => "Text",
        "FLAG" => "Flag",
        "LOADING" => "Loading",
        other => other,
    }
}

impl RLSwapperGui {
    fn save_current_preset(&mut self, replace: bool) {
        let name_trimmed = self.new_preset_name.trim().to_string();
        if self.is_busy || name_trimmed.is_empty() || !self.has_active_loadout() {
            return;
        }
        if !replace && preset_folder_for_name(&name_trimmed).exists() {
            self.status_is_error = true;
            self.status_text = "A folder with that name already exists. Choose another preset name.".into();
            return;
        }
        let preset = match self.build_preset_from_active(&name_trimmed) {
            Ok(pr) => pr,
            Err(e) => {
                self.status_is_error = true;
                self.status_text = e;
                return;
            }
        };
        if save_preset_to_folder(&preset).is_none() {
            self.status_is_error = true;
            self.status_text = format!("Could not save preset '{}'", preset.name);
            return;
        }
        self.state.invalidate_preset(&preset.name);
        self.state.active_preset_name = Some(preset.name.clone());
        self.presets.retain(|p| {
            !p.name.eq_ignore_ascii_case(&preset.name)
                && preset_folder_key(&p.name) != preset_folder_key(&preset.name)
        });
        self.presets.push(preset);
        self.save_presets();
        self.save_state();
        self.status_is_error = false;
        self.status_text = format!("Saved preset '{}'", name_trimmed);
    }

    // ── 8. Presets ───────────────────────────────────────────────────────────
    pub(crate) fn render_presets_tab(&mut self, ui: &mut egui::Ui) {
        let mut trigger_import = false;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Presets")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if rui
                    .add_enabled(!self.is_busy, header_button("Import Pack", TEXT_PRIMARY))
                    .on_hover_text("Import a shared loadout pack (.rlpack or .json)")
                    .clicked()
                {
                    trigger_import = true;
                }
                if rui
                    .add(header_button("Open Folder", TEXT_SECONDARY))
                    .on_hover_text("Open your saved presets folder")
                    .clicked()
                {
                    let _ = std::process::Command::new("explorer")
                        .arg(get_presets_dir())
                        .spawn();
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut save_request = None;
            ui.horizontal_wrapped(|ui| {
                let enter = submitted_text_box(ui, &self.new_preset_name);
                ui.allocate_ui(Vec2::new(220.0, CTA_H), |nui| {
                    minimal_text_box(nui, &mut self.new_preset_name, "Preset name...");
                });
                let name = self.new_preset_name.trim();
                let exists = self.presets.iter().any(|p| p.name.eq_ignore_ascii_case(name));
                let save_tip = if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if !self.has_active_loadout() {
                    Some("Apply a change before saving a preset")
                } else if name.is_empty() {
                    Some("Enter a preset name")
                } else {
                    None
                };
                let can_save = ui.is_enabled() && save_tip.is_none();
                if exists {
                    if confirm_danger_button(ui, ("overwrite_preset", name, self.swaps_revision),
                        can_save, "Replace Preset", "Confirm Replace", CTA_H, save_tip) {
                        save_request = Some(true);
                    }
                } else if primary_cta_btn(ui, can_save, "Save Preset", 108.0, save_tip) || (enter && can_save) {
                    save_request = Some(false);
                }
            });
            if let Some(replace) = save_request {
                self.save_current_preset(replace);
            }
            ui.add_space(10.0);

            let mut delete_idx = None;
            let mut review_name = None;
            let ah = ui.available_height().max(200.0);
            list_frame().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("min_presets_list")
                    .auto_shrink([false, false])
                    .max_height((ah - 18.0).max(140.0))
                    .show(ui, |ui| {
                        if self.presets.is_empty() {
                            if paint_empty_with_action(
                                ui,
                                Vec2::new(ui.available_width(), (ah - 24.0).max(160.0)),
                                "No Presets Saved",
                                "Type a name above to save your active swaps, decals, ball, HUD & map",
                                Some("Import Pack"),
                            ) {
                                trigger_import = true;
                            }
                            return;
                        }
                        for (idx, pr) in self.presets.iter().enumerate() {
                            let sub = format_preset_summary(pr);
                            let is_active_pr = self
                                .state
                                .active_preset_name
                                .as_deref()
                                .map_or(false, |a| a.eq_ignore_ascii_case(&pr.name));

                            let row_fill = if is_active_pr { BG_SELECTED } else { BG_CARD };
                            let row_resp = egui::Frame::none()
                                .fill(row_fill)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::ZERO)
                                .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let iw = (ui.available_width() - 395.0).max(90.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(iw, 32.0),
                                            Layout::top_down(Align::LEFT),
                                            |iui| {
                                                iui.spacing_mut().item_spacing.y = 2.0;
                                                iui.horizontal(|top| {
                                                    if is_active_pr {
                                                        status_badge(top, "Active", MINT, true);
                                                    }
                                                    top.add(
                                                        egui::Label::new(
                                                            RichText::new(&pr.name)
                                                                .font(font_md())
                                                                .color(TEXT_PRIMARY)
                                                                .strong(),
                                                        )
                                                        .truncate()
                                                        .selectable(false),
                                                    ).on_hover_text(&pr.name);
                                                });
                                                iui.add(
                                                    egui::Label::new(
                                                        RichText::new(&sub)
                                                            .font(font_xs())
                                                            .color(TEXT_MUTED),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                            },
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if confirm_danger_button(
                                                rui,
                                                ("preset_del", &pr.name),
                                                !self.is_busy,
                                                "Delete",
                                                "Confirm",
                                                CTRL_H,
                                                Some("Waiting for the current task to finish"),
                                            ) {
                                                delete_idx = Some(idx);
                                            }
                                            if rui
                                                .add(pill_button("Share", TEXT_PRIMARY))
                                                .on_hover_text(
                                                    "Export a single shareable .rlpack file with swaps, decals, ball, HUD & graphics",
                                                )
                                                .clicked()
                                            {
                                                let fresh = load_preset_from_folder(
                                                    &preset_folder_for_name(&pr.name),
                                                )
                                                .unwrap_or_else(|| pr.clone());
                                                let default_nm = format!(
                                                    "{}.rlpack",
                                                    sanitize_folder_label(&fresh.name)
                                                );
                                                if let Some(sp) = rfd::FileDialog::new()
                                                    .add_filter("RL Swapper Pack", &["rlpack"])
                                                    .set_file_name(&default_nm)
                                                    .save_file()
                                                {
                                                    match export_rlpack_file(&fresh, &sp) {
                                                        Ok(()) => {
                                                            self.status_is_error = false;
                                                            self.status_text = format!(
                                                                "Exported pack to {}",
                                                                sp.display()
                                                            );
                                                        }
                                                        Err(e) => {
                                                            self.status_is_error = true;
                                                            self.status_text = e;
                                                        }
                                                    }
                                                }
                                            }
                                            if rui
                                                .add(pill_button("JSON", TEXT_SECONDARY))
                                                .on_hover_text("Export preset metadata as JSON")
                                                .clicked()
                                            {
                                                let fresh = load_preset_from_folder(
                                                    &preset_folder_for_name(&pr.name),
                                                )
                                                .unwrap_or_else(|| pr.clone());
                                                let default_nm = format!(
                                                    "{}.json",
                                                    sanitize_folder_label(&fresh.name)
                                                );
                                                if let Some(sp) = rfd::FileDialog::new()
                                                    .set_file_name(&default_nm)
                                                    .save_file()
                                                {
                                                    match serde_json::to_string_pretty(&fresh)
                                                        .map_err(|e| format!("Serialize error: {e}"))
                                                        .and_then(|js| {
                                                            atomic_write_bytes(&sp, js.as_bytes())
                                                                .map_err(|e| format!("Write failed: {e}"))
                                                        }) {
                                                        Ok(()) => {
                                                            self.status_is_error = false;
                                                            self.status_text = format!(
                                                                "Exported JSON to {}",
                                                                sp.display()
                                                            );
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
                                                .on_hover_text("Open this preset's folder")
                                                .clicked()
                                            {
                                                let pdir = preset_folder_for_name(&pr.name);
                                                if !pdir.join("preset.json").is_file() {
                                                    let _ = save_preset_to_folder(pr);
                                                }
                                                let _ = std::process::Command::new("explorer")
                                                    .arg(pdir)
                                                    .spawn();
                                            }
                                            if rui
                                                .add_enabled(!self.is_busy, pill_button("Review", MINT))
                                                .on_hover_text("Compare with your current setup and choose what to apply")
                                                .on_disabled_hover_text("Waiting for the current task to finish")
                                                .clicked()
                                            {
                                                review_name = Some(pr.name.clone());
                                            }
                                        });
                                    });
                                })
                                .response;
                            if is_active_pr {
                                let bar = egui::Rect::from_min_size(
                                    row_resp.rect.min,
                                    Vec2::new(2.0, row_resp.rect.height()),
                                );
                                ui.painter().rect_filled(bar, Rounding::ZERO, MINT);
                            }
                            if idx + 1 < self.presets.len() {
                                let y = row_resp.rect.bottom();
                                ui.painter().line_segment(
                                    [egui::pos2(row_resp.rect.left(), y), egui::pos2(row_resp.rect.right(), y)],
                                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                                );
                            }
                            ui.add_space(2.0);
                        }
                    });
            });

            if let Some(i) = delete_idx {
                let name = &self.presets[i].name;
                match delete_preset_files(name) {
                    Ok(kept_folder) => {
                        self.status_is_error = false;
                        self.status_text = if kept_folder {
                            format!("Deleted '{name}'. Kept the folder and other files.")
                        } else {
                            format!("Deleted '{name}'.")
                        };
                    }
                    Err(e) => {
                        self.status_is_error = true;
                        self.status_text = e;
                        return;
                    }
                }
                let removed = self.presets.remove(i);
                self.state.invalidate_preset(&removed.name);
                self.save_state();
                self.save_presets();
            }
            if let Some(name) = review_name {
                self.review_saved(name);
            }
        });

        if trigger_import {
            if let Some(paths) = rfd::FileDialog::new()
                .add_filter("RL Swapper Loadout Pack", &["rlpack", "json"])
                .pick_files()
            {
                for path in paths { self.import_preset_file(&path); }
            }
        }
    }

    fn run_backup_repair(&mut self) {
        let cdir = PathBuf::from(&self.cooked_dir);
        if let Err(e) = ensure_rl_closed_for_write(&cdir) {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        self.is_busy = true;
        self.status_is_error = false;
        self.status_text = "Verifying backups and scanning modified files...".into();
        self.spawn_op_with_repaint(move |tx| match repair_cooked_health_detailed(&cdir) {
            Ok(sum) => {
                let mut parts = Vec::new();
                if sum.healed_contaminated_baks > 0 {
                    parts.push(format!("healed {} backup(s)", sum.healed_contaminated_baks));
                }
                if sum.synced_vault > 0 {
                    parts.push(format!("saved {} clean copy(s)", sum.synced_vault));
                }
                if sum.cleaned_stale_baks > 0 {
                    parts.push(format!("cleaned {} outdated backup(s)", sum.cleaned_stale_baks));
                }
                if sum.adopted_updated_files > 0 {
                    parts.push(format!(
                        "accepted {} game-updated file(s)",
                        sum.adopted_updated_files
                    ));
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
                            "{}{} backup(s) contain modified data with no clean copy (e.g. {}) — run Verify Game Files in Epic or Steam",
                            base,
                            sum.unrecoverable_contaminated.len(),
                            sum.unrecoverable_contaminated[0]
                        ),
                    )
                } else if !sum.unresolved.is_empty() {
                    (false, format!("{} file(s) still need attention, including {}. Check permissions and retry.",
                        sum.unresolved.len(), sum.unresolved[0]))
                } else if parts.is_empty() {
                    (true, "All backups verified clean".into())
                } else {
                    (true, format!("Backup check: {}", parts.join(" · ")))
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

    // ── 9. Backups & Active Changes ──────────────────────────────────────────
    pub(crate) fn active_change_count(&self) -> usize {
        let swaps = &self.state.active_swaps;
        let mut count = swaps.len() + self.state.installed_workshop_extras.len();
        count += self.health_bak_set.iter().filter(|pkg| !swaps.contains_key(*pkg)).count();
        for (name, backed_up) in [("tainput.ini", self.inp_has_backup), ("tasystemsettings.ini", self.gfx_has_backup)] {
            if backed_up && !swaps.contains_key(name) && !self.health_bak_set.contains(name) {
                count += 1;
            }
        }
        count
    }

    fn backup_issues(&self) -> bool {
        self.health_report.as_ref().is_some_and(|r| {
            !r.contaminated_backups.is_empty()
                || !r.externally_updated_files.is_empty()
                || !r.damaged_avatar_borders.is_empty()
                || !r.stale_vanilla_baks.is_empty()
                || !r.missing_vault_backups.is_empty()
        })
    }

    pub(crate) fn empty_changes_message(&self) -> (&'static str, &'static str) {
        match &self.health_report {
            None => ("Checking backups", "Scanning this installation…"),
            Some(rep) if rep.scan_error.is_some() => ("Scan incomplete", "See Library > Backups for details"),
            Some(rep) if !rep.cooked_exists => ("Game folder unavailable", "Choose your Rocket League folder to check backups"),
            Some(_) if self.backup_issues() => ("Issues detected", "See Library > Backups for details"),
            Some(_) => ("No active changes", "No tracked swaps or settings backups found"),
        }
    }

    pub(crate) fn workshop_backup_row(&self, ui: &mut egui::Ui) {
        let files = &self.state.installed_workshop_extras;
        if !files.is_empty() {
            ui.horizontal(|ui| {
                status_badge(ui, "Workshop", TEXT_SECONDARY, false);
                ui.add(egui::Label::new(RichText::new(format!(
                    "{} shared {}. Reset removes verified copies only.", files.len(), if files.len() == 1 { "file" } else { "files" }
                )).font(font_sm()).color(TEXT_SECONDARY)).wrap())
                    .on_hover_ui(|ui| { ui.label(files.join("\n")); });
            });
        }
    }

    pub(crate) fn render_active_health_tab(&mut self, ui: &mut egui::Ui) {
        let has_issues = self.backup_issues();
        let has_modified = self.active_change_count() > 0;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Backups")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_fix = !self.is_busy && !self.rl_running && !self.rl_restarting;
                let can_reapply = can_fix && self.has_active_loadout();
                let rl_or_busy_tip = if self.rl_running {
                    "Close Rocket League first"
                } else {
                    "Waiting for the current task to finish"
                };

                if has_issues {
                    if primary_cta_btn(rui, can_fix, "Fix Issues", 104.0, Some(rl_or_busy_tip)) {
                        self.run_backup_repair();
                    }
                    if rui
                        .add_enabled(can_reapply, header_button("Re-Apply All", TEXT_PRIMARY))
                        .on_hover_text(
                            "Re-apply all active swaps onto current game files (useful after a Rocket League update)",
                        )
                        .on_disabled_hover_text(if !self.has_active_loadout() {
                            "No active swaps to re-apply"
                        } else {
                            rl_or_busy_tip
                        })
                        .clicked()
                    {
                        self.reapply_all_active_swaps();
                    }
                } else {
                    let reapply_tip = if !self.has_active_loadout() {
                        Some("No active swaps to re-apply")
                    } else {
                        Some(rl_or_busy_tip)
                    };
                    if primary_cta_btn(rui, can_reapply, "Re-Apply All", 112.0, reapply_tip) {
                        self.reapply_all_active_swaps();
                    }
                    if rui
                        .add_enabled(can_fix, header_button("Check & Fix", TEXT_SECONDARY))
                        .on_disabled_hover_text(rl_or_busy_tip)
                        .clicked()
                    {
                        self.run_backup_repair();
                    }
                }

                let restore_tip = if !has_modified {
                    Some("No changes available to restore")
                } else {
                    Some(rl_or_busy_tip)
                };
                if confirm_danger_button(
                    rui,
                    "backups_restore_all",
                    can_fix && has_modified,
                    "Restore All",
                    "Confirm Restore",
                    CTA_H,
                    restore_tip,
                ) {
                    self.reset_all_swaps();
                }

                if rui
                    .add_enabled(can_fix, header_button("Clear Cache", TEXT_SECONDARY))
                    .on_disabled_hover_text(rl_or_busy_tip)
                    .clicked()
                {
                    let result = rl_swapper::upk_engine::clear_rl_texture_cache_checked();
                    self.status_is_error = result.is_err();
                    self.status_text = match result {
                        Ok(0) => "Game texture cache is already empty".into(),
                        Ok(count) => format!("Cleared {count} game texture cache file(s)"),
                        Err(error) => error,
                    };
                    self.refresh_health_report();
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(ref rep) = self.health_report {
                if let Some(error) = &rep.scan_error {
                    ui.add(egui::Label::new(RichText::new(format!("Backup scan incomplete · {error}"))
                        .font(font_sm()).color(CORAL)).wrap());
                    ui.add_space(6.0);
                }
                ui.horizontal_wrapped(|ui| {
                    meta_col(ui, "Game File Backups", &rep.total_bak_files.to_string(), TEXT_PRIMARY);
                    ui.add_space(20.0);
                    let cache = format!(
                        "{} {} ({:.1} MB)",
                        rep.cache_file_count,
                        if rep.cache_file_count == 1 { "file" } else { "files" },
                        rep.cache_bytes as f64 / 1_048_576.0
                    );
                    meta_col(ui, "Texture Cache", &cache, TEXT_SECONDARY);
                    if rep.underpass_swapped {
                        ui.add_space(20.0);
                        meta_col(ui, "Underpass", "Workshop Active", MINT);
                    }
                    if !rep.missing_vault_backups.is_empty() {
                        ui.add_space(20.0);
                        meta_col(
                            ui,
                            "Missing or Damaged",
                            &rep.missing_vault_backups.len().to_string(),
                            LEMON,
                        );
                    }
                    if !rep.damaged_avatar_borders.is_empty() {
                        ui.add_space(20.0);
                        meta_col(
                            ui,
                            "Damaged Borders",
                            &rep.damaged_avatar_borders.len().to_string(),
                            LEMON,
                        );
                    }
                    if !rep.contaminated_backups.is_empty() {
                        ui.add_space(20.0);
                        meta_col(
                            ui,
                            "Modified Backups",
                            &rep.contaminated_backups.len().to_string(),
                            CORAL,
                        );
                    }
                    if !rep.stale_vanilla_baks.is_empty() {
                        ui.add_space(20.0);
                        meta_col(
                            ui,
                            "Outdated Backups",
                            &rep.stale_vanilla_baks.len().to_string(),
                            LEMON,
                        );
                    }
                    if !rep.externally_updated_files.is_empty() {
                        ui.add_space(20.0);
                        meta_col(
                            ui,
                            "Game-Updated",
                            &rep.externally_updated_files.len().to_string(),
                            LEMON,
                        );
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
                                        "{} backup(s) contain modified data: {}. Click Fix Issues to repair from clean copies, or verify game files in Epic/Steam.",
                                        rep.contaminated_backups.len(),
                                        list_str
                                    ))
                                    .font(font_sm())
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
                                        "{} file(s) were updated by Rocket League while an older backup was active: {}. Click Fix Issues to accept the updated originals.",
                                        rep.externally_updated_files.len(),
                                        list_str
                                    ))
                                    .font(font_sm())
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
            let is_busy = self.is_busy || self.rl_restarting;
            let rl_running = self.rl_running;
            let render_backup_row = |ui: &mut egui::Ui,
                                     badge: &str,
                                     badge_col: Color32,
                                     desc: &str,
                                     desc_col: Color32,
                                     can_restore: bool,
                                     disabled_tip: &str|
             -> bool {
                let mut clicked = false;
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    status_badge(ui, badge, badge_col, false);
                    let w = (ui.available_width() - 92.0).max(80.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, ROW_H_COMPACT),
                        Layout::left_to_right(Align::Center),
                        |lui| {
                            lui.add(
                                egui::Label::new(RichText::new(desc).font(font_md()).color(desc_col))
                                    .truncate()
                                    .selectable(false),
                            )
                            .on_hover_text(desc);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if rui
                            .add_enabled(can_restore, pill_button("Restore", CORAL))
                            .on_disabled_hover_text(disabled_tip)
                            .clicked()
                        {
                            clicked = true;
                        }
                    });
                });
                clicked
            };

            list_frame().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("min_health_list")
                    .auto_shrink([false, false])
                    .max_height((ah - 18.0).max(140.0))
                    .show(ui, |ui| {
                        let disk_baks = self
                            .health_report
                            .as_ref()
                            .map(|r| r.bak_filenames.as_slice())
                            .unwrap_or(&[]);
                        if !has_modified {
                            let (title, message) = self.empty_changes_message();
                            paint_empty_preview(ui, Vec2::new(ui.available_width(), (ah - 24.0).max(160.0)), title, message);
                        }
                        self.workshop_backup_row(ui);
                        let mut sorted_swaps: Vec<&ActiveSwapRecord> =
                            self.state.active_swaps.values().collect();
                        sorted_swaps.sort_by(|a, b| {
                            a.kind
                                .cmp(&b.kind)
                                .then_with(|| a.target_desc.cmp(&b.target_desc))
                        });
                        for rec in &sorted_swaps {
                            let desc = format!("{} -> {}", rec.donor_desc, rec.target_desc);
                            let can_restore = !is_busy
                                && (!rl_running
                                    || matches!(
                                        rec.kind.as_str(),
                                        "CONTROLS" | "GRAPHICS"
                                    ));
                            let tip = if rl_running {
                                "Close Rocket League to restore this file"
                            } else {
                                "Waiting for the current task to finish"
                            };
                            if render_backup_row(
                                ui,
                                friendly_kind_label(&rec.kind),
                                TEXT_SECONDARY,
                                &desc,
                                TEXT_PRIMARY,
                                can_restore,
                                tip,
                            ) {
                                restore_key = Some((rec.target_pkg.clone(), rec.target_desc.clone()));
                            }
                        }
                        if self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini")
                        {
                            if render_backup_row(
                                ui,
                                "Controls",
                                TEXT_MUTED,
                                "Controls settings backup",
                                TEXT_SECONDARY,
                                !is_busy,
                                "Waiting for the current task to finish",
                            ) {
                                restore_key =
                                    Some(("TAInput.ini".into(), "Controls Settings".into()));
                            }
                        }
                        if self.gfx_has_backup
                            && !self.state.active_swaps.contains_key("tasystemsettings.ini")
                        {
                            if render_backup_row(
                                ui,
                                "Graphics",
                                TEXT_MUTED,
                                "Graphics settings backup",
                                TEXT_SECONDARY,
                                !is_busy,
                                "Waiting for the current task to finish",
                            ) {
                                restore_key = Some((
                                    "TASystemSettings.ini".into(),
                                    "Graphics Settings".into(),
                                ));
                            }
                        }
                        for pkg in disk_baks {
                            if !self.state.active_swaps.contains_key(&pkg.to_lowercase()) {
                                let tip = if rl_running {
                                    "Close Rocket League to restore this file"
                                } else {
                                    "Waiting for the current task to finish"
                                };
                                if render_backup_row(
                                    ui,
                                    "File",
                                    TEXT_MUTED,
                                    pkg,
                                    TEXT_SECONDARY,
                                    !is_busy && !rl_running,
                                    tip,
                                ) {
                                    restore_key = Some((pkg.clone(), pkg.clone()));
                                }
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
