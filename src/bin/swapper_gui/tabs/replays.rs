//! Rocket League Replay Browser, Renamer, Backup & Exporter (`TAGame\DemosEpic` / `Demos`).

use crate::*;

impl RLSwapperGui {
    pub(crate) fn ensure_replays_loaded(&mut self) {
        if self.snap_state.is_none() && self.replays_dirty && !self.replays_loading {
            self.replays_loading = true;
            self.spawn_background(BackgroundJob::ReplayScan, |tx| {
                let _ = tx.send(WorkerEvent::ReplayListReady(list_all_replays()));
            });
            self.replays_dirty = false;
        }
    }

    pub(crate) fn accept_replay_list(&mut self, replays: Vec<ReplaySummary>) {
        // Refresh can reorder matches. Keep the draft only for the same unchanged replay.
        if let Some(path) = self.replays_rename_path.as_ref() {
            if let Some(next) = replays.iter().find(|r| r.path == *path) {
                let unchanged = self.replays_cache.iter().any(|old| {
                    old.path == *path && old.header_digest == next.header_digest
                        && old.modified_epoch == next.modified_epoch && old.size_bytes == next.size_bytes
                });
                if !unchanged {
                    self.replays_rename_buf.clone_from(&next.replay_name);
                }
            } else {
                self.replays_rename_path = None;
                self.replays_rename_buf.clear();
            }
        }
        self.replays_cache = replays;
        self.replays_loading = false;
        self.replays_rev = self.replays_rev.wrapping_add(1);
    }

    pub(crate) fn sync_replay_selection(&mut self) -> &[usize] {
        let trimmed = self.replays_search.trim();
        let need_rebuild = self.replays_filter_key.0 != trimmed
            || self.replays_filter_key.1 != self.replays_cache.len()
            || self.replays_filter_key.2 != self.replays_rev;
        if need_rebuild {
            let q = trimmed.to_lowercase();
            self.replays_cached_idxs.clear();
            for (i, r) in self.replays_cache.iter().enumerate() {
                if q.is_empty()
                    || contains_case_insensitive_low(&r.replay_name, &q)
                    || contains_case_insensitive_low(&r.friendly_map, &q)
                    || contains_case_insensitive_low(&r.player_name, &q)
                    || contains_case_insensitive_low(&r.date_str, &q)
                    || contains_case_insensitive_low(&r.filename, &q)
                {
                    self.replays_cached_idxs.push(i);
                }
            }
            self.replays_filter_key = (trimmed.to_string(), self.replays_cache.len(), self.replays_rev);
        }

        // A row number may refer to a different match after a search or refresh.
        if let Some(path) = self.replays_rename_path.as_ref() {
            if self
                .replays_cached_idxs
                .get(self.replays_selected_idx)
                .is_none_or(|&idx| self.replays_cache[idx].path != *path)
            {
                self.replays_selected_idx = self
                    .replays_cached_idxs
                    .iter()
                    .position(|&idx| self.replays_cache[idx].path == *path)
                    .unwrap_or(0);
            }
        }
        if self.replays_selected_idx >= self.replays_cached_idxs.len() {
            self.replays_selected_idx = self.replays_cached_idxs.len().saturating_sub(1);
        }
        &self.replays_cached_idxs
    }

    pub(crate) fn render_replays_tab(&mut self, ui: &mut egui::Ui) {
        self.ensure_replays_loaded();

        if !self.replays_loading {
            self.sync_replay_selection();
        }
        let selected = if self.replays_loading {
            None
        } else {
            self.replays_cached_idxs
                .get(self.replays_selected_idx)
                .and_then(|&ri| self.replays_cache.get(ri))
                .cloned()
        };

        if let Some(ref sel) = selected {
            if self.replays_rename_path.as_ref() != Some(&sel.path) {
                self.replays_rename_path = Some(sel.path.clone());
                self.replays_rename_buf = sel.replay_name.clone();
            }
        } else if !self.replays_loading {
            self.replays_rename_path = None;
        }

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Replays")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.add_space(6.0);
            let count_txt = if self.replays_loading {
                "Scanning...".to_string()
            } else {
                let n = self.replays_cache.len();
                format!("{} {}", n, if n == 1 { "replay" } else { "replays" })
            };
            ui.label(RichText::new(count_txt).font(font_sm()).color(TEXT_MUTED));

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_backup = !self.is_busy && !self.replays_loading && !self.replays_cache.is_empty();
                let backup_tip = if self.is_busy {
                    Some("Waiting for the current task to finish")
                } else if self.replays_cache.is_empty() {
                    Some("No saved replays to back up")
                } else {
                    None
                };
                if primary_cta_btn(rui, can_backup, "Back Up All", 108.0, backup_tip) {
                    self.is_busy = true;
                    self.status_is_error = false;
                    self.status_text = "Backing up replays...".into();
                    self.spawn_op_with_repaint(|tx| {
                        let _ = tx.send(WorkerEvent::ReplayBackupDone(backup_all_replays_to_hub()));
                    });
                }
                if rui
                    .add_enabled(!self.is_busy && !self.replays_loading, header_button("Refresh", TEXT_SECONDARY))
                    .clicked()
                {
                    self.replays_dirty = true;
                    rui.ctx().request_repaint();
                }
                if rui.add(header_button("Backups", TEXT_SECONDARY)).on_hover_text("Open saved and removed replays").clicked() {
                    let folder = get_swapper_hub_dir().join("Backups/Replays");
                    if let Err(e) = fs::create_dir_all(&folder).and_then(|_| std::process::Command::new("explorer").arg(folder).spawn()) {
                        self.status_text = format!("Could not open replay backups · {e}");
                        self.status_is_error = true;
                    }
                }
                if rui.add(header_button("Open Folder", TEXT_SECONDARY)).clicked() {
                    let target_dir = selected
                        .as_ref()
                        .and_then(|s| s.path.parent().map(|p| p.to_path_buf()))
                        .or_else(|| discover_replay_dirs().into_iter().next().map(|(_, d)| d));
                    if let Some(dir) = target_dir {
                        let _ = std::process::Command::new("explorer").arg(dir).spawn();
                    } else {
                        self.status_is_error = true;
                        self.status_text = "No Rocket League replay folder found".into();
                    }
                }
            });
        });
        if let Some(saved) = self.last_archived_replay.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Replay removed · recovery copy saved").font(font_sm()).color(LEMON))
                    .on_hover_text(saved.copy.display().to_string());
                if ui.add_enabled(!self.is_busy && !self.replays_loading, pill_button("Undo removal", MINT)).clicked() {
                    self.is_busy = true;
                    self.status_text = "Restoring replay...".into();
                    self.spawn_op_with_repaint(move |tx| {
                        let result = saved.restore().map(|_| ReplayChange::Restored(saved.original));
                        let _ = tx.send(WorkerEvent::ReplayChangeDone(result));
                    });
                }
            });
        }
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut pick_pos = None;
            let mut clear_search = false;
            let sel_pos = self.replays_selected_idx;
            let has_search = !self.replays_search.trim().is_empty();

            ui.columns(2, |cols| {
                cols[0].vertical(|ui| {
                    search_line(ui, &mut self.replays_search, "Search name, arena, player, date...");
                    ui.add_space(6.0);
                    let list_h = (ui.available_height() - list_frame().inner_margin.sum().y).max(130.0);
                    list_frame().show(ui, |lui| {
                        if self.replays_loading {
                            lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                            paint_empty_preview(
                                lui,
                                Vec2::new(lui.available_width(), list_h),
                                "Loading Replays...",
                                "Scanning Rocket League replay folders",
                            );
                        } else if self.replays_cached_idxs.is_empty() {
                            lui.set_min_size(Vec2::new(lui.available_width(), list_h));
                            if paint_empty_with_action(
                                lui,
                                Vec2::new(lui.available_width(), list_h),
                                if has_search { "No Matching Replays" } else { "No Replays Found" },
                                if has_search {
                                    "Try another search term"
                                } else {
                                    "Save a replay in Rocket League to see it here."
                                },
                                if has_search { Some("Clear Search") } else { None },
                            ) {
                                clear_search = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("replays_list_scroll")
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show_rows(lui, 48.0, self.replays_cached_idxs.len(), |sui, range| {
                                    for pos in range {
                                        let Some(&ri) = self.replays_cached_idxs.get(pos) else {
                                            continue;
                                        };
                                        let Some(r) = self.replays_cache.get(ri) else {
                                            continue;
                                        };
                                        let is_sel = sel_pos == pos;
                                        let avail_w = sui.available_width().max(120.0);
                                        let (rect, resp) = sui.allocate_exact_size(
                                            Vec2::new(avail_w, 48.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            sui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            pick_pos = Some(pos);
                                        }
                                        if sui.is_rect_visible(rect) {
                                            if is_sel {
                                                sui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
                                                sui.painter().rect_stroke(
                                                    rect,
                                                    Rounding::ZERO,
                                                    Stroke::new(1.0_f32, BORDER_ACTIVE),
                                                );
                                            } else if resp.hovered() {
                                                sui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
                                            }
                                            let inner = rect.shrink2(Vec2::new(10.0, 6.0));
                                            let mut rui = sui.new_child(
                                                egui::UiBuilder::new()
                                                    .max_rect(inner)
                                                    .layout(Layout::top_down(Align::LEFT)),
                                            );
                                            rui.spacing_mut().item_spacing.y = 3.0;
                                            let title = if r.replay_name.is_empty() {
                                                format!(
                                                    "{} ({}-{})",
                                                    r.friendly_map, r.team0_score, r.team1_score
                                                )
                                            } else {
                                                format!(
                                                    "{} ({}-{})",
                                                    r.replay_name, r.team0_score, r.team1_score
                                                )
                                            };
                                            rui.add(
                                                egui::Label::new(
                                                    RichText::new(title)
                                                        .font(font_md())
                                                        .color(if is_sel { TEXT_PRIMARY } else { TEXT_SECONDARY })
                                                        .strong(),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                            let sub = format!(
                                                "{} · {} · {} · {:.1} MB",
                                                r.friendly_map,
                                                r.date_str,
                                                r.platform,
                                                (r.size_bytes as f64) / 1_048_576.0
                                            );
                                            rui.add(
                                                egui::Label::new(
                                                    RichText::new(sub)
                                                        .font(font_xs())
                                                        .color(TEXT_MUTED),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                        }
                                    }
                                });
                        }
                    });
                });

                egui::ScrollArea::vertical()
                    .id_salt(("replay_details", self.replays_rename_path.as_ref()))
                    .auto_shrink([false, false])
                    .max_height(cols[1].available_height())
                    .show(&mut cols[1], |ui| {
                    if let Some(ref r) = selected {
                        well_frame().show(ui, |wui| {
                            wui.set_min_width(wui.available_width());
                            let disp_title = if r.replay_name.is_empty() {
                                r.friendly_map.as_str()
                            } else {
                                r.replay_name.as_str()
                            };
                            wui.horizontal(|hui| {
                                if !r.crc_valid {
                                    status_badge(hui, "Damaged", CORAL, false);
                                }
                                hui.add(
                                    egui::Label::new(
                                        RichText::new(disp_title)
                                            .font(font_lg())
                                            .color(TEXT_PRIMARY)
                                            .strong(),
                                    )
                                    .truncate(),
                                ).on_hover_text(disp_title);
                            });
                            wui.add_space(6.0);
                            let mode_lbl = match (r.team_size, r.match_type.as_str()) {
                                (ts, mt) if ts > 0 && !mt.is_empty() => {
                                    format!("{}v{} {}", ts, ts, mt)
                                }
                                (_, mt) if !mt.is_empty() => mt.to_string(),
                                _ => "Match".into(),
                            };
                            let col_w = ((wui.available_width() - 16.0) * 0.5).max(110.0);
                            egui::Grid::new("replay_meta_grid")
                                .num_columns(2)
                                .spacing([16.0, 4.0])
                                .show(wui, |gui| {
                                    gui.set_max_width(gui.available_width());
                                    let cell = |cui: &mut egui::Ui, lbl: &str, val: &str, col: Color32| {
                                        cui.allocate_ui_with_layout(
                                            Vec2::new(col_w, 18.0),
                                            Layout::left_to_right(Align::Center),
                                            |hui| {
                                                hui.label(
                                                    RichText::new(lbl).font(font_xs()).color(TEXT_MUTED),
                                                );
                                                hui.add(
                                                    egui::Label::new(
                                                        RichText::new(val).font(font_sm()).color(col),
                                                    )
                                                    .truncate(),
                                                ).on_hover_text(val);
                                            },
                                        );
                                    };
                                    cell(gui, "Arena:", &r.friendly_map, TEXT_SECONDARY);
                                    cell(
                                        gui,
                                        "Score:",
                                        &format!("{} - {} ({})", r.team0_score, r.team1_score, mode_lbl),
                                        TEXT_SECONDARY,
                                    );
                                    gui.end_row();
                                    cell(
                                        gui,
                                        "Length:",
                                        &format_duration_short(r.total_seconds),
                                        TEXT_SECONDARY,
                                    );
                                    cell(gui, "Recorded:", &r.date_str, TEXT_SECONDARY);
                                    gui.end_row();
                                    cell(gui, "Player:", &r.player_name, TEXT_SECONDARY);
                                    cell(
                                        gui,
                                        "Size:",
                                        &format!("{:.1} MB", (r.size_bytes as f64) / 1_048_576.0),
                                        TEXT_SECONDARY,
                                    );
                                    gui.end_row();
                                });
                            wui.add_space(4.0);
                            wui.horizontal(|hui| {
                                hui.label(RichText::new("File:").font(font_xs()).color(TEXT_MUTED));
                                hui.add(
                                    egui::Label::new(
                                        RichText::new(&r.filename).font(font_xs()).color(TEXT_MUTED),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&r.filename);
                            });
                        });
                        ui.add_space(8.0);

                        well_frame().show(ui, |wui| {
                            wui.set_min_width(wui.available_width());
                            wui.label(
                                RichText::new("Replay Name")
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                            );
                            wui.add_space(4.0);
                            let enter = submitted_text_box(wui, &self.replays_rename_buf);
                            let mut trigger_rename = false;
                            wui.horizontal(|hui| {
                                let rw = (hui.available_width() - 96.0).max(110.0);
                                hui.allocate_ui(Vec2::new(rw, CTRL_H), |nui| {
                                    minimal_text_box(
                                        nui,
                                        &mut self.replays_rename_buf,
                                        "Enter replay name...",
                                    );
                                });
                                let name_changed = self.replays_rename_buf.trim() != r.replay_name.trim();
                                let can_rename = !self.is_busy && r.crc_valid && name_changed;
                                trigger_rename = can_rename && enter;
                                let rename_tip = if !r.crc_valid {
                                    "Header checksum failed — you can still export a copy"
                                } else if self.is_busy {
                                    "Waiting for the current task to finish"
                                } else {
                                    "Edit the name above first"
                                };
                                if hui
                                    .add_enabled(can_rename, pill_button("Save Name", MINT))
                                    .on_disabled_hover_text(rename_tip)
                                    .clicked()
                                {
                                    trigger_rename = true;
                                }
                            });
                            if trigger_rename {
                                self.is_busy = true;
                                self.status_text = "Saving replay name...".into();
                                let selected = r.clone();
                                let name = self.replays_rename_buf.clone();
                                self.spawn_op_with_repaint(move |tx| {
                                    let result = rename_selected_replay(&selected, &name).map(|_| ReplayChange::Renamed);
                                    let _ = tx.send(WorkerEvent::ReplayChangeDone(result));
                                });
                            }
                            wui.add_space(8.0);
                            wui.horizontal_wrapped(|hui| {
                                if hui.add_enabled(!self.is_busy, pill_button("Export Replay...", TEXT_PRIMARY)).clicked() {
                                    let default_nm = if r.replay_name.is_empty() {
                                        r.filename.clone()
                                    } else {
                                        format!("{}.replay", sanitize_folder_label(&r.replay_name))
                                    };
                                    if let Some(dest) = rfd::FileDialog::new()
                                        .set_file_name(&default_nm)
                                        .add_filter("Rocket League Replay", &["replay"])
                                        .save_file()
                                    {
                                        self.is_busy = true;
                                        self.status_is_error = false;
                                        self.status_text = "Verifying replay export...".into();
                                        let selected = r.clone();
                                        self.spawn_op_with_repaint(move |tx| {
                                            let result = export_selected_replay(&selected, &dest)
                                                .map(|_| ReplayChange::Exported(dest));
                                            let _ = tx.send(WorkerEvent::ReplayChangeDone(result));
                                        });
                                    }
                                }
                                if confirm_danger_button(
                                    hui,
                                    ("replay_del", &r.path, &r.header_digest, self.replays_rev),
                                    !self.is_busy,
                                    "Delete Replay",
                                    "Confirm Delete",
                                    CTRL_H,
                                    Some("Waiting for the current task to finish"),
                                ) {
                                    self.is_busy = true;
                                    self.status_text = "Verifying replay recovery copy...".into();
                                    let selected = r.clone();
                                    self.spawn_op_with_repaint(move |tx| {
                                        let result = archive_replay(&selected).map(ReplayChange::Archived);
                                        let _ = tx.send(WorkerEvent::ReplayChangeDone(result));
                                    });
                                }
                            });
                        });
                        ui.add_space(8.0);

                        well_frame().show(ui, |wui| {
                            wui.set_min_width(wui.available_width());
                            wui.label(
                                RichText::new(format!("Goals ({})", r.goals.len()))
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                            );
                            wui.add_space(4.0);
                            if r.goals.is_empty() {
                                wui.label(
                                    RichText::new("No goals in this match")
                                        .font(font_sm())
                                        .color(TEXT_MUTED),
                                );
                            } else {
                                let gh = wui.available_height().clamp(80.0, 240.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("replay_goals_scroll")
                                    .auto_shrink([false, false])
                                    .max_height(gh)
                                    .show(wui, |sui| {
                                        sui.set_min_width(sui.available_width());
                                        let fps = if r.record_fps > 1.0 { r.record_fps } else { 30.0 };
                                        for (gi, g) in r.goals.iter().enumerate() {
                                            let sec = (g.frame as f32 / fps).max(0.0);
                                            let (t_lbl, t_col) = if g.team == 0 {
                                                ("Blue", Color32::from_rgb(90, 175, 255))
                                            } else {
                                                ("Orange", LEMON)
                                            };
                                            sui.horizontal(|hui| {
                                                paint_dot(hui, t_col, 3.0);
                                                hui.label(
                                                    RichText::new(format!("{:<6}", t_lbl))
                                                        .font(font_xs())
                                                        .color(t_col),
                                                );
                                                let name_width = (hui.available_width() - 60.0).max(40.0);
                                                hui.add_sized([name_width, 18.0],
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "#{} {}",
                                                            gi + 1,
                                                            g.player_name
                                                        ))
                                                        .font(font_sm())
                                                        .color(TEXT_PRIMARY),
                                                    )
                                                    .truncate(),
                                                ).on_hover_text(&g.player_name);
                                                hui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |rui| {
                                                        rui.label(
                                                            RichText::new(format_duration_short(sec))
                                                                .font(font_xs())
                                                                .color(TEXT_SECONDARY),
                                                        );
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }
                        });
                    } else {
                        paint_empty_preview(
                            ui,
                            Vec2::new(ui.available_width(), ui.available_height().max(100.0)),
                            if self.replays_loading {
                                "Loading..."
                            } else {
                                "Select a Replay"
                            },
                            if self.replays_loading {
                                ""
                            } else {
                                "Select a match to view details, rename it, or export a copy."
                            },
                        );
                    }
                });
            });

            if clear_search {
                self.replays_search.clear();
            }
            if let Some(pos) = pick_pos {
                if self.replays_selected_idx != pos {
                    self.replays_selected_idx = pos;
                    self.replays_rename_path = None;
                }
            }
        });
    }
}
