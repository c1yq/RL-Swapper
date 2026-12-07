//! Workshop Maps browser, downloader & Underpass loader.

use crate::*;

impl RLSwapperGui {
    // ── 6. Workshop Maps ─────────────────────────────────────────────────────
    pub(crate) fn render_workshop_maps_studio(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let underpass_active = self.is_pkg_swapped(WORKSHOP_SAFE_SLOT);
        let mut load_sel: Option<WorkshopMapEntry> = None;

        ui.horizontal(|ui| {
            ui.label(RichText::new("WORKSHOP").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if let Some(sel) = self.workshop_library.get(self.workshop_selected_idx).cloned() {
                    if white_cta_button(rui, !self.is_busy && !self.rl_restarting, "Load in Underpass", 136.0) {
                        load_sel = Some(sel);
                    }
                }
                if underpass_active && rui.add_enabled(!self.is_busy && !self.rl_restarting, pill_button("Restore Underpass", CORAL)).clicked() {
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
                    ui.add(egui::Label::new(RichText::new(format!("{} · {}", dl.name, dl.phase)).font(FontId::monospace(11.4)).color(TEXT_PRIMARY).strong()).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let stats = if let Some(tot) = dl.total.filter(|&t| t > 0) {
                            let pct = ((dl.downloaded as f64 / tot as f64) * 100.0).min(100.0);
                            format!("{} / {} ({:.0}%)", fmt_mb(dl.downloaded), fmt_mb(tot), pct)
                        } else if dl.downloaded > 0 {
                            fmt_mb(dl.downloaded)
                        } else {
                            dl.phase.clone()
                        };
                        rui.label(RichText::new(stats).font(FontId::monospace(11.0)).color(TEXT_SECONDARY));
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
                ui.add(egui::ProgressBar::new(frac).fill(WHITE_CTA_BG).desired_height(5.0).rounding(Rounding::ZERO).animate(dl.total.is_none()));
            });
            ui.add_space(8.0);
        }

        if self.workshop_online_items.is_empty() && !self.workshop_online_loading && !self.workshop_online_attempted {
            self.workshop_online_loading = true;
            self.workshop_online_attempted = true;
            self.spawn_op_with_repaint(|tx| {
                let _ = tx.send(WorkerEvent::WorkshopCatalogDone(fetch_all_online_workshop_maps(false)));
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
                if ui.add(pill_button("Import Map", TEXT_PRIMARY)).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Map", &["udk", "upk", "zip"]).pick_file() {
                        match import_workshop_file_or_zip(&p, None, None) {
                            Ok(entry) => {
                                self.workshop_library = list_library_maps();
                                if let Some(pos) = self.workshop_library.iter().position(|e| e.id == entry.id) {
                                    self.workshop_selected_idx = pos;
                                }
                                self.workshop_selected_online_idx = None;
                                self.workshop_local_thumb = (String::new(), None);
                                self.workshop_missing_deps = scan_upk_external_dependencies(
                                    &get_workshop_library_dir().join(&entry.id).join(&entry.map_file_rel),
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
                let cached_tex_cnt = self.workshop_cached_tex_count;
                let dl_tex_tip = format!(
                    "Download & install shared Workshop textures so custom maps never show checkerboard floors ({} cached)",
                    cached_tex_cnt
                );
                if ui
                    .add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, pill_button("Get Shared Textures", MINT))
                    .on_hover_text(dl_tex_tip)
                    .clicked()
                {
                    trigger_dl_textures = true;
                }
                if ui.add_enabled(!self.workshop_online_loading, pill_button("Refresh", TEXT_SECONDARY)).clicked() {
                    self.workshop_online_loading = true;
                    self.workshop_online_failed_thumbs.clear();
                    self.workshop_online_pending_thumbs.clear();
                    self.spawn_op_with_repaint(|tx| {
                        let _ = tx.send(WorkerEvent::WorkshopCatalogDone(fetch_all_online_workshop_maps(true)));
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let more_lbl = if self.ws_show_advanced { "Hide" } else { "More +" };
                    if rui
                        .add(pill_button(more_lbl, if self.ws_show_advanced { WHITE_CTA_HOVER } else { TEXT_SECONDARY }))
                        .clicked()
                    {
                        self.ws_show_advanced = !self.ws_show_advanced;
                    }
                    status_badge(
                        rui,
                        if underpass_active { "Map Active" } else { "No Map Loaded" },
                        if underpass_active { MINT } else { TEXT_MUTED },
                        underpass_active,
                    );
                });
            });
            if self.ws_show_advanced {
                ui.add_space(8.0);
                well_frame().show(ui, |aui| {
                    aui.set_min_width(aui.available_width());
                    aui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, pill_button("Install Textures from Folder", TEXT_SECONDARY)).clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                match install_workshop_textures_folder_tracked(&folder, Path::new(&self.cooked_dir)) {
                                    Ok((copied, _, newly_copied_files)) => {
                                        let mut tracked_any = false;
                                        for f in newly_copied_files {
                                            if !self.state.installed_workshop_extras.iter().any(|x| x.eq_ignore_ascii_case(&f)) {
                                                self.state.installed_workshop_extras.push(f);
                                                tracked_any = true;
                                            }
                                        }
                                        if tracked_any {
                                            self.save_state();
                                        }
                                        self.workshop_cached_tex_count = count_cached_workshop_textures();
                                        self.status_is_error = false;
                                        self.status_text = format!("Installed {} texture files", copied);
                                        if let Some(sel) = self.workshop_library.get(self.workshop_selected_idx) {
                                            self.workshop_missing_deps = scan_upk_external_dependencies(
                                                &get_workshop_library_dir().join(&sel.id).join(&sel.map_file_rel),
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
                            if ui.add_enabled(!self.is_busy, pill_button("Delete Selected Map", CORAL)).clicked() {
                                match delete_library_map(&sel) {
                                    Ok(()) => {
                                        if self.state.active_studio.workshop_map_id.as_deref() == Some(sel.id.as_str()) {
                                            self.state.active_studio.workshop_map_id = None;
                                            self.save_state();
                                        }
                                        self.workshop_library = list_library_maps();
                                        self.workshop_selected_idx = 0;
                                        self.workshop_local_thumb = (String::new(), None);
                                        self.workshop_missing_deps = self
                                            .workshop_library
                                            .first()
                                            .map(|first| {
                                                scan_upk_external_dependencies(
                                                    &get_workshop_library_dir().join(&first.id).join(&first.map_file_rel),
                                                    Path::new(&self.cooked_dir),
                                                )
                                            })
                                            .unwrap_or_default();
                                        self.status_is_error = false;
                                        self.status_text = format!("Deleted map '{}'", sel.name);
                                    }
                                    Err(e) => {
                                        self.status_is_error = true;
                                        self.status_text = e;
                                    }
                                }
                            }
                        }
                    });
                });
            }
            if !self.workshop_missing_deps.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|hui| {
                    let lw = (hui.available_width() - 124.0).max(120.0);
                    hui.allocate_ui(Vec2::new(lw, 24.0), |tui| {
                        tui.add(
                            egui::Label::new(
                                RichText::new("Missing textures for this map — click Fix Textures so floors render properly")
                                    .font(FontId::monospace(10.4))
                                    .color(LEMON),
                            )
                            .truncate(),
                        );
                    });
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if rui.add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, pill_button("Fix Textures", MINT)).clicked() {
                            trigger_dl_textures = true;
                        }
                    });
                });
            }
            ui.add_space(8.0);

            let mut pick_lib = None;
            let mut dbl_pick_lib = None;
            let mut pick_online = None;
            let mut start_dl: Option<OnlineWorkshopItem> = None;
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

            let ws_col_list_h = (ui.available_height() - 114.0).max(120.0);
            ui.columns(2, |cols| {
                cols[0].allocate_ui_with_layout(Vec2::new(cols[0].available_width(), 32.0), Layout::left_to_right(Align::Center), |lui| {
                    lui.set_min_height(32.0);
                    lui.label(RichText::new(format!("Your Maps ({})", lib.len())).font(FontId::monospace(11.7)).color(TEXT_PRIMARY).strong());
                    if !lib.is_empty() {
                        lui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(RichText::new("Double-click to load").font(FontId::monospace(9.7)).color(TEXT_MUTED));
                        });
                    }
                });
                cols[0].add_space(6.0);
                list_frame().show(&mut cols[0], |ui| {
                    if lib.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), ws_col_list_h));
                        paint_empty_preview(ui, Vec2::new(ui.available_width(), ws_col_list_h), "No Local Maps", "Import or drop a .udk / .zip map");
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_ws_lib")
                            .auto_shrink([false, false])
                            .max_height(ws_col_list_h)
                            .show_rows(ui, 30.0, lib.len(), |ui, range| {
                                for i in range {
                                    let is_active_ws = active_ws_id == Some(lib[i].id.as_str());
                                    let extra_tag = if is_active_ws {
                                        Some(("Active", MINT))
                                    } else if !lib[i].extra_files_rel.is_empty() {
                                        Some(("Tex", TEXT_MUTED))
                                    } else {
                                        None
                                    };
                                    let display_name = if lib_name_counts.get(&lib[i].name.to_lowercase()).copied().unwrap_or(0) > 1 {
                                        let tail = lib[i].id.rsplit('_').next().unwrap_or(&lib[i].id);
                                        format!("{} (#{})", lib[i].name, tail)
                                    } else {
                                        lib[i].name.clone()
                                    };
                                    let (clicked, dbl) = minimal_row_ex(ui, sel_lib == i, 28.0, None, 0.0, &display_name, extra_tag);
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

                cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), 32.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_height(32.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let cnt_lbl = if ws_idxs.len() == online.len() {
                        format!("{}", online.len())
                    } else {
                        format!("{}/{}", ws_idxs.len(), online.len())
                    };
                    let sw = (ui.available_width() - 308.0).max(80.0);
                    ui.allocate_ui(Vec2::new(sw, 30.0), |sui| {
                        search_line(sui, &mut self.workshop_online_search, "Search maps...");
                    });
                    let src_lbl = match self.workshop_source_filter {
                        1 => "Bakkes",
                        2 => "Lethamyr",
                        3 => "Steam",
                        _ => "All",
                    };
                    egui::ComboBox::from_id_salt("ws_src_dd")
                        .selected_text(RichText::new(src_lbl).font(FontId::monospace(10.2)).color(TEXT_PRIMARY))
                        .width(74.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (sid, lbl) in [(0usize, "All Sources"), (1, "BakkesPlugins"), (2, "Lethamyr"), (3, "Steam")] {
                                if ui.selectable_label(self.workshop_source_filter == sid, lbl).clicked() {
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
                        .selected_text(RichText::new(sort_lbl).font(FontId::monospace(10.2)).color(TEXT_PRIMARY))
                        .width(70.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            for (mid, lbl) in [(0usize, "Featured"), (1, "Most Downloaded"), (2, "Name A-Z")] {
                                if ui.selectable_label(self.workshop_sort_mode == mid, lbl).clicked() {
                                    self.workshop_sort_mode = mid;
                                }
                            }
                        });
                    ui.scope(|sui| {
                        minimal_switch(sui, &mut self.workshop_direct_only, "1-Click");
                    })
                    .response
                    .on_hover_text("Show only maps with 1-click in-app download (hides Steam-browser-only maps)");
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(
                            RichText::new(cnt_lbl)
                                .font(FontId::monospace(9.8))
                                .color(if self.workshop_direct_only { MINT } else { TEXT_MUTED }),
                        );
                    });
                });
                cols[1].add_space(6.0);
                list_frame().show(&mut cols[1], |ui| {
                    if self.workshop_online_loading || ws_idxs.is_empty() {
                        ui.set_min_size(Vec2::new(ui.available_width(), ws_col_list_h));
                        paint_empty_preview(
                            ui,
                            Vec2::new(ui.available_width(), ws_col_list_h),
                            if self.workshop_online_loading { "Loading Catalog..." } else { "No Matches" },
                            "",
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("min_ws_online")
                            .auto_shrink([false, false])
                            .max_height(ws_col_list_h)
                            .show_rows(ui, 54.0, ws_idxs.len(), |ui, range| {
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
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, 50.0), Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        pick_online = Some(real_i);
                                    }
                                    if ui.is_rect_visible(rect) {
                                        if is_sel {
                                            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
                                            ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_ACTIVE));
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
                                        }
                                        let inner = rect.shrink2(Vec2::new(6.0, 5.0));
                                        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
                                        rui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                        let (tr, _) = rui.allocate_exact_size(Vec2::new(68.0, 40.0), Sense::hover());
                                        rui.painter().rect_filled(tr, Rounding::ZERO, BG_CARD);
                                        rui.painter().rect_stroke(tr, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
                                        if let Some(tex) = item.thumb_url.as_ref().and_then(|u| ws_thumbs.get(u)) {
                                            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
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
                                        rui.allocate_ui_with_layout(Vec2::new(tw, inner.height()), Layout::top_down(Align::LEFT), |tui| {
                                            tui.add_space(3.0);
                                            tui.add(
                                                egui::Label::new(RichText::new(&item.name).font(FontId::monospace(11.4)).color(TEXT_PRIMARY).strong())
                                                    .truncate()
                                                    .selectable(false),
                                            );
                                            tui.add(
                                                egui::Label::new(RichText::new(sub).font(FontId::monospace(9.7)).color(TEXT_MUTED))
                                                    .truncate()
                                                    .selectable(false),
                                            );
                                        });
                                        rui.with_layout(Layout::right_to_left(Align::Center), |bui| {
                                            if item.direct_download {
                                                if bui.add_enabled(!is_busy, pill_button("Download", MINT)).clicked() {
                                                    start_dl = Some(item.clone());
                                                }
                                            } else if bui.add(pill_button("Steam", TEXT_SECONDARY)).clicked() {
                                                let _ = open_url_safely(&item.download_url);
                                            }
                                        });
                                    }
                                }
                            });
                    }
                });
            });

            // Compact Selected Map Details Bar
            ui.add_space(6.0);
            if let Some(oidx) = self.workshop_selected_online_idx.and_then(|i| self.workshop_online_items.get(i)) {
                let desc = if oidx.short_desc.trim().is_empty() {
                    format!("{} · Select Download or Steam to add to your local library", oidx.source)
                } else {
                    format!("{}: {}", oidx.name, oidx.short_desc.trim())
                };
                well_frame().show(ui, |dui| {
                    dui.set_min_width(dui.available_width());
                    dui.horizontal(|hui| {
                        let dw = (hui.available_width() - 90.0).max(100.0);
                        hui.allocate_ui(Vec2::new(dw, 20.0), |tui| {
                            tui.add(egui::Label::new(RichText::new(desc).font(FontId::monospace(10.2)).color(TEXT_SECONDARY)).truncate());
                        });
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            if rui.add(pill_button("Browser", TEXT_MUTED)).clicked() {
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
                            ctx.load_texture(&format!("ws_loc_{}", sel.id), rgba_to_egui_image(&rgba), TextureOptions::LINEAR)
                        })
                    });
                    self.workshop_local_thumb = (sel.id.clone(), loaded_tex);
                }
                well_frame().show(ui, |dui| {
                    dui.set_min_width(dui.available_width());
                    dui.horizontal(|hui| {
                        if let Some(ref tex) = self.workshop_local_thumb.1 {
                            let (tr, _) = hui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::hover());
                            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                            hui.painter().image(tex.id(), tr, uv, Color32::WHITE);
                            hui.add_space(6.0);
                        }
                        let note = if sel.extra_files_rel.is_empty() {
                            format!("{} · Ready to load in Free Play > Underpass", sel.name)
                        } else {
                            format!("{} · {} bundled texture packages", sel.name, sel.extra_files_rel.len())
                        };
                        hui.add(egui::Label::new(RichText::new(note).font(FontId::monospace(10.2)).color(TEXT_SECONDARY)).truncate());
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
                    &get_workshop_library_dir().join(&self.workshop_library[i].id).join(&self.workshop_library[i].map_file_rel),
                    Path::new(&self.cooked_dir),
                );
            }
            if let Some(di) = dbl_pick_lib {
                if !self.is_busy && !self.rl_restarting {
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
                                if dl == 0 || phase != last_phase || dl.saturating_sub(last_sent) >= 65536 {
                                    last_sent = dl;
                                    last_phase = phase.to_string();
                                    let _ = tx_dl.send(WorkerEvent::WorkshopDownloadProgress(WorkshopDownloadProgress {
                                        name: name_cl.clone(),
                                        downloaded: dl,
                                        total: tot,
                                        phase: phase.to_string(),
                                    }));
                                    ctx_cl.request_repaint();
                                }
                            })
                            .map(|entry| {
                                let deps = scan_upk_external_dependencies(
                                    &get_workshop_library_dir().join(&entry.id).join(&entry.map_file_rel),
                                    &cdir_dl,
                                );
                                (entry, deps)
                            })
                        }))
                        .unwrap_or_else(|_| Err("Workshop download encountered an unexpected error".into()));
                        let _ = tx_dl.send(WorkerEvent::WorkshopDownloadDone(res));
                        ctx_cl.request_repaint();
                    });
                }
            }
        });

        if trigger_dl_textures {
            self.trigger_workshop_textures_download(ctx, false);
        }
        if let Some(entry) = load_sel {
            self.trigger_workshop_load(entry);
        }
    }

}
