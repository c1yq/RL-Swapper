//! Workshop Maps browser, downloader & Underpass loader.

use crate::*;

impl RLSwapperGui {
    pub(crate) fn refresh_workshop_library(&mut self) {
        let selected = self.workshop_library.get(self.workshop_selected_idx).map(|m| &m.id);
        let library = list_library_maps();
        self.workshop_selected_idx = selected.and_then(|id| library.iter().position(|m| &m.id == id))
            .unwrap_or_else(|| self.workshop_selected_idx.min(library.len().saturating_sub(1)));
        self.workshop_library = library;
        self.workshop_local_thumb = (String::new(), None);
        self.workshop_cached_tex_count = count_cached_workshop_textures();
        self.workshop_missing_deps = self.workshop_library.get(self.workshop_selected_idx)
            .map(|entry| scan_upk_external_dependencies(
                &get_workshop_library_dir().join(&entry.id).join(&entry.map_file_rel),
                Path::new(&self.cooked_dir)))
            .unwrap_or_default();
    }

    // ── 6. Workshop Maps ─────────────────────────────────────────────────────
    pub(crate) fn render_workshop_maps_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let underpass_active = self.is_pkg_swapped(WORKSHOP_SAFE_SLOT);
        let mut load_sel: Option<WorkshopMapEntry> = None;
        let mut trigger_import = false;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Workshop")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            if underpass_active {
                ui.add_space(6.0);
                status_badge(ui, "Map Active", MINT, true);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let sel_opt = self.workshop_library.get(self.workshop_selected_idx).cloned();
                let can_load = !self.is_busy && !self.rl_restarting && !self.rl_running && sel_opt.is_some();
                let disabled_tip = if sel_opt.is_none() {
                    Some("Download or import a map first")
                } else if self.rl_restarting {
                    Some("Waiting for Rocket League to restart")
                } else if self.rl_running {
                    Some("Close Rocket League before loading a Workshop map")
                } else {
                    Some("Waiting for the current task to finish")
                };
                if primary_cta_btn(rui, can_load, "Load in Underpass", 136.0, disabled_tip) {
                    load_sel = sel_opt;
                }
                if underpass_active
                    && rui
                        .add_enabled(
                            !self.is_busy && !self.rl_restarting && !self.rl_running,
                            header_button("Restore Underpass", CORAL),
                        )
                        .on_disabled_hover_text(if self.rl_running { "Close Rocket League before restoring Underpass" } else { "Waiting for the current task to finish" })
                        .clicked()
                {
                    self.restore_target_pkg(WORKSHOP_SAFE_SLOT, "Underpass");
                }
            });
        });
        ui.add_space(10.0);

        if let Some(ref dl) = self.workshop_dl_progress {
            surface_frame().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let fmt_mb = |b: u64| -> String { format!("{:.1} MB", (b as f64) / 1_048_576.0) };
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{} · {}", dl.name, dl.phase))
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let stats = if let Some(tot) = dl.total.filter(|&t| t > 0) {
                            let pct = ((dl.downloaded as f64 / tot as f64) * 100.0).min(100.0);
                            format!("{} / {} ({:.0}%)", fmt_mb(dl.downloaded), fmt_mb(tot), pct)
                        } else if dl.downloaded > 0 {
                            fmt_mb(dl.downloaded)
                        } else {
                            dl.phase.clone()
                        };
                        rui.label(RichText::new(stats).font(font_sm()).color(TEXT_SECONDARY));
                    });
                });
                ui.add_space(6.0);
                let frac = match dl.total {
                    Some(tot) if tot > 0 => ((dl.downloaded as f32) / (tot as f32)).clamp(0.0, 1.0),
                    _ => {
                        let t = ctx.input(|i| i.time) as f32;
                        0.18 + 0.72 * ((t * 0.9).sin() * 0.5 + 0.5)
                    }
                };
                ui.add(
                    egui::ProgressBar::new(frac)
                        .fill(WHITE_CTA_BG)
                        .desired_height(5.0)
                        .rounding(Rounding::ZERO)
                        .animate(dl.total.is_none()),
                );
            });
            ui.add_space(8.0);
        }

        if self.snap_state.is_none() && self.workshop_online_items.is_empty()
            && !self.workshop_online_loading
            && !self.workshop_online_attempted
        {
            self.workshop_online_loading = true;
            self.workshop_online_attempted = true;
            self.spawn_background(BackgroundJob::WorkshopCatalog, |tx| {
                let _ = tx.send(WorkerEvent::WorkshopCatalogDone(fetch_all_online_workshop_maps(
                    false,
                )));
            });
        }

        let ws_key = (
            self.workshop_online_search.to_lowercase(),
            self.workshop_direct_only,
            self.workshop_source_filter,
            self.workshop_sort_mode,
            self.workshop_online_items.len(),
        );
        if self.cache_ws_key != ws_key {
            self.cached_ws_idxs = filter_sort_workshop_indices(
                &self.workshop_online_items,
                &ws_key.0,
                ws_key.1,
                ws_key.2,
                ws_key.3,
            );
            self.cache_ws_key = ws_key;
        }

        let mut trigger_dl_textures = false;
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!self.is_busy, pill_button("Import Map", TEXT_PRIMARY)).clicked() {
                    trigger_import = true;
                }
                let cached_tex_cnt = self.workshop_cached_tex_count;
                let needs_textures = cached_tex_cnt == 0 || !self.workshop_missing_deps.is_empty();
                let dl_tex_tip = format!(
                    "Download and install shared Workshop textures so custom maps render properly ({} cached)",
                    cached_tex_cnt
                );
                if ui
                    .add_enabled(
                        !self.is_busy && !self.rl_running && !self.rl_restarting,
                        pill_button(
                            "Shared Textures",
                            if needs_textures { MINT } else { TEXT_SECONDARY },
                        ),
                    )
                    .on_hover_text(dl_tex_tip)
                    .clicked()
                {
                    trigger_dl_textures = true;
                }
                if ui
                    .add_enabled(!self.is_busy && !self.workshop_online_loading, pill_button("Refresh", TEXT_SECONDARY))
                    .on_hover_text("Refresh your local library and the online catalog")
                    .clicked()
                {
                    self.refresh_workshop_library();
                    self.workshop_online_loading = true;
                    self.workshop_online_failed_thumbs.clear();
                    self.workshop_online_pending_thumbs.clear();
                    self.spawn_background(BackgroundJob::WorkshopCatalog, |tx| {
                        let _ = tx.send(WorkerEvent::WorkshopCatalogDone(
                            fetch_all_online_workshop_maps(true),
                        ));
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let manage_lbl = if self.ws_show_advanced { "Hide" } else { "Manage" };
                    if rui
                        .add(pill_button(
                            manage_lbl,
                            if self.ws_show_advanced {
                                WHITE_CTA_HOVER
                            } else {
                                TEXT_SECONDARY
                            },
                        ))
                        .clicked()
                    {
                        self.ws_show_advanced = !self.ws_show_advanced;
                    }
                });
            });

            if self.ws_show_advanced {
                ui.add_space(8.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                !self.is_busy && !self.rl_running && !self.rl_restarting,
                                pill_button("Install Textures from Folder", TEXT_SECONDARY),
                            )
                            .clicked()
                        {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                match install_workshop_textures_folder_tracked(
                                    &folder,
                                    Path::new(&self.cooked_dir),
                                ) {
                                    Ok((copied, _, newly_copied_files)) => {
                                        for f in newly_copied_files {
                                            self.state.track_extra(&self.cooked_dir, f);
                                        }
                                        self.save_state();
                                        self.workshop_cached_tex_count =
                                            count_cached_workshop_textures();
                                        self.status_is_error = false;
                                        self.status_text =
                                            format!("Installed {} texture files", copied);
                                        if let Some(sel) =
                                            self.workshop_library.get(self.workshop_selected_idx)
                                        {
                                            self.workshop_missing_deps = scan_upk_external_dependencies(
                                                &get_workshop_library_dir()
                                                    .join(&sel.id)
                                                    .join(&sel.map_file_rel),
                                                Path::new(&self.cooked_dir),
                                            );
                                        }
                                    }
                                    Err(e) => {
                                        self.status_is_error = true;
                                        self.status_text = e;
                                    }
                                }
                            }
                        }
                        if let Some(sel) = self.workshop_library.get(self.workshop_selected_idx).cloned() {
                            if ui.add(pill_button("Open Map Folder", TEXT_SECONDARY)).clicked() {
                                let dir = get_workshop_library_dir().join(&sel.id);
                                let _ = std::process::Command::new("explorer").arg(dir).spawn();
                            }
                            let in_use = self.state.uses_workshop_map(&sel.id);
                            if confirm_danger_button(
                                ui,
                                ("ws_del_map", &sel.id),
                                !self.is_busy && !in_use,
                                "Delete Map",
                                "Confirm Delete",
                                CTRL_H,
                                Some(if in_use { "Restore Underpass on the installation using this map first" }
                                    else { "Waiting for the current task to finish" }),
                            ) {
                                self.is_busy = true;
                                self.status_text = format!("Checking files for '{}'...", sel.name);
                                self.spawn_op_with_repaint(move |tx| {
                                    let result = delete_library_map(&sel).map(|()| sel.name);
                                    let _ = tx.send(WorkerEvent::WorkshopDeleteDone(result));
                                });
                            }
                        }
                    });
                });
            }

            if !self.workshop_missing_deps.is_empty() {
                ui.add_space(6.0);
                well_frame().show(ui, |wui| {
                    wui.set_min_width(wui.available_width());
                    wui.horizontal(|hui| {
                        let lw = (hui.available_width() - 120.0).max(120.0);
                        hui.allocate_ui(Vec2::new(lw, CTRL_H), |tui| {
                            tui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Missing textures for this map — install shared textures to prevent checkered floors",
                                    )
                                    .font(font_sm())
                                    .color(LEMON),
                                )
                                .truncate(),
                            );
                        });
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            if rui
                                .add_enabled(
                                    !self.is_busy && !self.rl_running && !self.rl_restarting,
                                    pill_button("Fix Textures", MINT),
                                )
                                .clicked()
                            {
                                trigger_dl_textures = true;
                            }
                        });
                    });
                });
            }
            ui.add_space(8.0);

            let mut pick_lib = None;
            let mut dbl_pick_lib = None;
            let mut pick_online = None;
            let mut start_dl: Option<OnlineWorkshopItem> = None;
            let mut clear_online_filters = false;
            let sel_lib = self.workshop_selected_idx;
            let sel_online = self.workshop_selected_online_idx;
            let lib = &self.workshop_library;
            let ws_idxs = &self.cached_ws_idxs;
            let online = &self.workshop_online_items;
            let ws_thumbs = &self.workshop_online_thumbs;
            let ws_pending = &mut self.workshop_online_pending_thumbs;
            let ws_failed = &self.workshop_online_failed_thumbs;
            let ws_thumb_tx = &self.ws_thumb_tx;
            let is_busy = self.is_busy;
            let active_ws_id = if underpass_active {
                self.state.active_studio.workshop_map_id.as_deref()
            } else {
                None
            };
            let mut lib_name_counts: HashMap<String, usize> = HashMap::new();
            for e in lib {
                *lib_name_counts.entry(e.name.to_lowercase()).or_insert(0) += 1;
            }

            let left_list_h = (ui.available_height() - 108.0).max(140.0);
            let right_list_h = (left_list_h - 32.0).max(116.0);
            let online_filtered = !self.workshop_online_search.trim().is_empty()
                || self.workshop_source_filter != 0
                || self.workshop_direct_only;

            ui.columns(2, |cols| {
                // LEFT COLUMN: Local Library
                cols[0].allocate_ui_with_layout(
                    Vec2::new(cols[0].available_width(), CTRL_H),
                    Layout::left_to_right(Align::Center),
                    |lui| {
                        lui.label(
                            RichText::new(format!("Your Maps ({})", lib.len()))
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        if !lib.is_empty() {
                            lui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                rui.label(
                                    RichText::new("Double-click to load")
                                        .font(font_xs())
                                        .color(TEXT_MUTED),
                                );
                            });
                        }
                    },
                );
                cols[0].add_space(6.0);
                list_frame().show(&mut cols[0], |ui| {
                    if lib.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), left_list_h));
                        if paint_empty_with_action(
                            ui,
                            Vec2::new(ui.available_width(), left_list_h),
                            "No Local Maps",
                            "Download from catalog or drop a map here",
                            Some("Import Map"),
                        ) {
                            trigger_import = true;
                        }
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_ws_lib")
                            .auto_shrink([false, false])
                            .max_height(left_list_h)
                            .show_rows(ui, ROW_H_COMPACT, lib.len(), |ui, range| {
                                for i in range {
                                    let is_active_ws = active_ws_id == Some(lib[i].id.as_str());
                                    let extra_tag = if is_active_ws {
                                        Some(("Active", MINT))
                                    } else if !lib[i].extra_files_rel.is_empty() {
                                        Some(("Textures", TEXT_MUTED))
                                    } else {
                                        None
                                    };
                                    let display_name = if lib_name_counts
                                        .get(&lib[i].name.to_lowercase())
                                        .copied()
                                        .unwrap_or(0)
                                        > 1
                                    {
                                        let tail = lib[i].id.rsplit('_').next().unwrap_or(&lib[i].id);
                                        format!("{} (#{})", lib[i].name, tail)
                                    } else {
                                        lib[i].name.clone()
                                    };
                                    let (clicked, dbl) = minimal_row_ex(
                                        ui,
                                        sel_lib == i,
                                        ROW_H_COMPACT,
                                        None,
                                        0.0,
                                        &display_name,
                                        extra_tag,
                                    );
                                    if clicked {
                                        pick_lib = Some(i);
                                    }
                                    if dbl {
                                        dbl_pick_lib = Some(i);
                                    }
                                }
                            });
                    }
                });

                // RIGHT COLUMN: Online Catalog (2-row header prevents 1024px/860px collision)
                let cnt_lbl = if ws_idxs.len() == online.len() {
                    format!("Online Catalog ({})", online.len())
                } else {
                    format!("Online Catalog ({}/{})", ws_idxs.len(), online.len())
                };
                cols[1].allocate_ui_with_layout(
                    Vec2::new(cols[1].available_width(), CTRL_H),
                    Layout::left_to_right(Align::Center),
                    |hui| {
                        hui.label(
                            RichText::new(&cnt_lbl)
                                .font(font_md())
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.scope(|sui| {
                                minimal_switch(sui, &mut self.workshop_direct_only, "Direct DL");
                            })
                            .response
                            .on_hover_text("Only show maps that download directly inside RL Swapper");
                        });
                    },
                );
                cols[1].add_space(4.0);
                cols[1].allocate_ui_with_layout(
                    Vec2::new(cols[1].available_width(), CTRL_H + 2.0),
                    Layout::left_to_right(Align::Center),
                    |hui| {
                        hui.spacing_mut().item_spacing.x = 6.0;
                        let sw = (hui.available_width() - 174.0).max(96.0);
                        hui.allocate_ui(Vec2::new(sw, CTRL_H + 2.0), |sui| {
                            search_line(sui, &mut self.workshop_online_search, "Search maps...");
                        });
                        let src_lbl = match self.workshop_source_filter {
                            1 => "Modify",
                            2 => "Lethamyr",
                            3 => "Steam",
                            _ => "All",
                        };
                        egui::ComboBox::from_id_salt("ws_src_dd")
                            .selected_text(RichText::new(src_lbl).font(font_sm()).color(TEXT_PRIMARY))
                            .width(68.0)
                            .show_ui(hui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (sid, lbl) in [
                                    (0usize, "All Sources"),
                                    (1, "Modify (BakkesPlugins)"),
                                    (2, "Lethamyr"),
                                    (3, "Steam"),
                                ] {
                                    if dui
                                        .selectable_label(self.workshop_source_filter == sid, lbl)
                                        .clicked()
                                    {
                                        self.workshop_source_filter = sid;
                                    }
                                }
                            });
                        let sort_lbl = match self.workshop_sort_mode {
                            1 => "Top DL",
                            2 => "A-Z",
                            _ => "Featured",
                        };
                        egui::ComboBox::from_id_salt("ws_sort_dd")
                            .selected_text(RichText::new(sort_lbl).font(font_sm()).color(TEXT_PRIMARY))
                            .width(88.0)
                            .show_ui(hui, |dui| {
                                dui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                for (mid, lbl) in [
                                    (0usize, "Featured"),
                                    (1, "Most Downloaded"),
                                    (2, "Name A-Z"),
                                ] {
                                    if dui
                                        .selectable_label(self.workshop_sort_mode == mid, lbl)
                                        .clicked()
                                    {
                                        self.workshop_sort_mode = mid;
                                    }
                                }
                            });
                    },
                );
                cols[1].add_space(6.0);
                list_frame().show(&mut cols[1], |ui| {
                    if self.workshop_online_loading || ws_idxs.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), right_list_h));
                        if self.workshop_online_loading {
                            paint_empty_preview(
                                ui,
                                Vec2::new(ui.available_width(), right_list_h),
                                "Loading Catalog...",
                                "Fetching online Workshop maps",
                            );
                        } else if online.is_empty() {
                            paint_empty_preview(
                                ui,
                                Vec2::new(ui.available_width(), right_list_h),
                                "No Online Maps Available",
                                "Use Refresh to retry or import a local map.",
                            );
                        } else if paint_empty_with_action(
                            ui,
                            Vec2::new(ui.available_width(), right_list_h),
                            "No Matching Maps",
                            "Try another search term or source filter",
                            if online_filtered { Some("Clear Filters") } else { None },
                        ) {
                            clear_online_filters = true;
                        }
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_ws_online")
                            .auto_shrink([false, false])
                            .max_height(right_list_h)
                            .show_rows(ui, 50.0, ws_idxs.len(), |ui, range| {
                                for r in range {
                                    let Some(&real_i) = ws_idxs.get(r) else { continue };
                                    let Some(item) = online.get(real_i) else { continue };
                                    if let Some(ref tu) = item.thumb_url {
                                        if !ws_thumbs.contains_key(tu)
                                            && !ws_pending.contains(tu)
                                            && !ws_failed.contains(tu)
                                            && ws_pending.len() < MAX_INFLIGHT_ICONS
                                        {
                                            ws_pending.insert(tu.clone());
                                            let _ = ws_thumb_tx.send(tu.clone());
                                        }
                                    }
                                    let is_sel = sel_online == Some(real_i);
                                    let avail_w = ui.available_width().max(120.0);
                                    let (rect, resp) =
                                        ui.allocate_exact_size(Vec2::new(avail_w, 50.0), Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        pick_online = Some(real_i);
                                    }
                                    if ui.is_rect_visible(rect) {
                                        if is_sel {
                                            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
                                            ui.painter().rect_stroke(
                                                rect,
                                                Rounding::ZERO,
                                                Stroke::new(1.0_f32, BORDER_ACTIVE),
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
                                        }
                                        let inner = rect.shrink2(Vec2::new(6.0, 5.0));
                                        let mut rui = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(inner)
                                                .layout(Layout::left_to_right(Align::Center)),
                                        );
                                        rui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                        let (tr, _) =
                                            rui.allocate_exact_size(Vec2::new(68.0, 40.0), Sense::hover());
                                        rui.painter().rect_filled(tr, Rounding::ZERO, BG_CARD);
                                        rui.painter().rect_stroke(
                                            tr,
                                            Rounding::ZERO,
                                            Stroke::new(1.0_f32, BORDER_SUBTLE),
                                        );
                                        if let Some(tex) =
                                            item.thumb_url.as_ref().and_then(|u| ws_thumbs.get(u))
                                        {
                                            let uv = egui::Rect::from_min_max(
                                                egui::pos2(0.0, 0.0),
                                                egui::pos2(1.0, 1.0),
                                            );
                                            rui.painter().image(tex.id(), tr.shrink(1.0), uv, Color32::WHITE);
                                        }
                                        rui.add_space(8.0);
                                        let tw = (rui.available_width() - 88.0).max(40.0);
                                        let sub = if item.downloads > 0 || item.likes > 0 {
                                            format!(
                                                "{} · {} DL · {} Likes",
                                                item.source,
                                                fmt_compact_count(item.downloads),
                                                fmt_compact_count(item.likes)
                                            )
                                        } else {
                                            item.source.clone()
                                        };
                                        rui.allocate_ui_with_layout(
                                            Vec2::new(tw, inner.height()),
                                            Layout::top_down(Align::LEFT),
                                            |tui| {
                                                tui.add_space(3.0);
                                                tui.add(
                                                    egui::Label::new(
                                                        RichText::new(&item.name)
                                                            .font(font_md())
                                                            .color(TEXT_PRIMARY)
                                                            .strong(),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                                tui.add(
                                                    egui::Label::new(
                                                        RichText::new(sub)
                                                            .font(font_xs())
                                                            .color(TEXT_MUTED),
                                                    )
                                                    .truncate()
                                                    .selectable(false),
                                                );
                                            },
                                        );
                                        rui.with_layout(Layout::right_to_left(Align::Center), |bui| {
                                            if item.direct_download {
                                                if bui
                                                    .add_enabled(!is_busy, pill_button("Download", TEXT_PRIMARY))
                                                    .clicked()
                                                {
                                                    start_dl = Some(item.clone());
                                                }
                                            } else if bui
                                                .add(pill_button("Steam", TEXT_SECONDARY))
                                                .clicked()
                                            {
                                                let _ = open_url_safely(&item.download_url);
                                            }
                                        });
                                    }
                                }
                            });
                    }
                });
            });

            if clear_online_filters {
                self.workshop_online_search.clear();
                self.workshop_source_filter = 0;
                self.workshop_direct_only = false;
            }

            // Compact Selected Map Details Bar
            ui.add_space(6.0);
            if let Some(oidx) = self
                .workshop_selected_online_idx
                .and_then(|i| self.workshop_online_items.get(i))
            {
                let desc = if oidx.short_desc.trim().is_empty() {
                    format!("{} · Download to add to your local maps", oidx.source)
                } else {
                    format!("{}: {}", oidx.name, oidx.short_desc.trim())
                };
                well_frame().show(ui, |dui| {
                    dui.set_min_width(dui.available_width());
                    dui.horizontal(|hui| {
                        let dw = (hui.available_width() - 94.0).max(100.0);
                        hui.allocate_ui(Vec2::new(dw, 20.0), |tui| {
                            tui.add(
                                egui::Label::new(
                                    RichText::new(desc).font(font_sm()).color(TEXT_SECONDARY),
                                )
                                .truncate(),
                            );
                        });
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            if rui.add(pill_button("Open Page", TEXT_MUTED)).clicked() {
                                let _ = open_url_safely(&oidx.download_url);
                            }
                        });
                    });
                });
            } else if let Some(sel) = self.workshop_library.get(self.workshop_selected_idx).cloned() {
                if self.workshop_local_thumb.0 != sel.id {
                    let loaded_tex = sel.thumb_file_rel.as_ref().and_then(|rel| {
                        let tp = get_workshop_library_dir().join(&sel.id).join(rel);
                        image::open(&tp).ok().map(|im| {
                            let rgba = im.resize_exact(84, 48, FilterType::Triangle).to_rgba8();
                            ctx.load_texture(
                                &format!("ws_loc_{}", sel.id),
                                rgba_to_egui_image(&rgba),
                                TextureOptions::LINEAR,
                            )
                        })
                    });
                    self.workshop_local_thumb = (sel.id.clone(), loaded_tex);
                }
                well_frame().show(ui, |dui| {
                    dui.set_min_width(dui.available_width());
                    dui.horizontal(|hui| {
                        if let Some(ref tex) = self.workshop_local_thumb.1 {
                            let (tr, _) =
                                hui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::hover());
                            let uv = egui::Rect::from_min_max(
                                egui::pos2(0.0, 0.0),
                                egui::pos2(1.0, 1.0),
                            );
                            hui.painter().image(tex.id(), tr, uv, Color32::WHITE);
                            hui.add_space(6.0);
                        }
                        let note = if sel.extra_files_rel.is_empty() {
                            format!("{} · Ready to load in Free Play > Underpass", sel.name)
                        } else {
                            format!(
                                "{} · Includes {} custom texture {}",
                                sel.name,
                                sel.extra_files_rel.len(),
                                if sel.extra_files_rel.len() == 1 { "file" } else { "files" }
                            )
                        };
                        hui.add(
                            egui::Label::new(
                                RichText::new(note).font(font_sm()).color(TEXT_SECONDARY),
                            )
                            .truncate(),
                        );
                    });
                });
            }

            if let Some(oi) = pick_online {
                self.workshop_selected_online_idx = Some(oi);
            }
            if let Some(i) = pick_lib.or(dbl_pick_lib) {
                self.workshop_selected_idx = i;
                self.workshop_selected_online_idx = None;
                self.workshop_missing_deps = scan_upk_external_dependencies(
                    &get_workshop_library_dir()
                        .join(&self.workshop_library[i].id)
                        .join(&self.workshop_library[i].map_file_rel),
                    Path::new(&self.cooked_dir),
                );
            }
            if let Some(di) = dbl_pick_lib {
                if !self.is_busy && !self.rl_restarting && !self.rl_running {
                    if let Some(entry) = self.workshop_library.get(di).cloned() {
                        load_sel = Some(entry);
                    }
                }
            }
            if let Some(it_cl) = start_dl {
                if is_workshop_textures_item(&it_cl) {
                    trigger_dl_textures = true;
                } else {
                    self.is_busy = true;
                    let tx_dl = self.tx.clone();
                    let ctx_cl = ctx.clone();
                    let cdir_dl = PathBuf::from(&self.cooked_dir);
                    self.workshop_dl_progress = Some(WorkshopDownloadProgress {
                        name: it_cl.name.clone(),
                        downloaded: 0,
                        total: None,
                        phase: "Connecting...".into(),
                    });
                    self.status_text = format!("Downloading '{}'...", it_cl.name);
                    thread::spawn(move || {
                        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let name_cl = it_cl.name.clone();
                            let mut last_sent = 0u64;
                            let mut last_phase = String::new();
                            download_online_workshop_map_with_progress(&it_cl, |dl, tot, phase| {
                                if dl == 0
                                    || phase != last_phase
                                    || dl.saturating_sub(last_sent) >= 65536
                                {
                                    last_sent = dl;
                                    last_phase = phase.to_string();
                                    let _ = tx_dl.send(WorkerEvent::WorkshopDownloadProgress(
                                        WorkshopDownloadProgress {
                                            name: name_cl.clone(),
                                            downloaded: dl,
                                            total: tot,
                                            phase: phase.to_string(),
                                        },
                                    ));
                                    ctx_cl.request_repaint();
                                }
                            })
                            .map(|entry| {
                                let deps = scan_upk_external_dependencies(
                                    &get_workshop_library_dir()
                                        .join(&entry.id)
                                        .join(&entry.map_file_rel),
                                    &cdir_dl,
                                );
                                (entry, deps)
                            })
                        }))
                        .unwrap_or_else(|_| {
                            Err("Workshop download encountered an unexpected error".into())
                        });
                        let _ = tx_dl.send(WorkerEvent::WorkshopDownloadDone(res));
                        ctx_cl.request_repaint();
                    });
                }
            }
        });

        if trigger_import {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Map", &["udk", "upk", "zip"])
                .pick_file()
            {
                match import_workshop_file_or_zip(&p, None, None) {
                    Ok(entry) => {
                        self.workshop_library = list_library_maps();
                        if let Some(pos) = self.workshop_library.iter().position(|e| e.id == entry.id) {
                            self.workshop_selected_idx = pos;
                        }
                        self.workshop_selected_online_idx = None;
                        self.workshop_local_thumb = (String::new(), None);
                        self.workshop_missing_deps = scan_upk_external_dependencies(
                            &get_workshop_library_dir()
                                .join(&entry.id)
                                .join(&entry.map_file_rel),
                            Path::new(&self.cooked_dir),
                        );
                        self.status_is_error = false;
                        self.status_text = format!("Imported '{}'", entry.name);
                    }
                    Err(e) => {
                        self.status_is_error = true;
                        self.status_text = e;
                    }
                }
            }
        }
        if trigger_dl_textures {
            self.trigger_workshop_textures_download(ctx, false);
        }
        if let Some(entry) = load_sel {
            self.trigger_workshop_load(entry);
        }
    }
}
