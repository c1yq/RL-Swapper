//! Independent Audio Swapper tab (Boost/Goal/Engine/Anthem `.upk` + Announcer/Crowd/UI Wwise `.bnk`).

use crate::*;

impl RLSwapperGui {
    pub(crate) fn render_audio_swapper_tab(&mut self, ui: &mut egui::Ui) {
        let cat_slots: [(&str, &str, u8); 6] = [
            // mode: 0 = upk audio-only, 1 = upk full swap, 2 = bnk announcer, 3 = bnk crowd/ui
            ("BOOST SOUND", "Rocket Boost", 0),
            ("GOAL SOUND", "Goal Explosion", 0),
            ("ENGINE AUDIO", "Engine Audio", 1),
            ("ANTHEM", "Player Anthem", 1),
            ("ANNOUNCER (BNK)", "ANNOUNCER", 2),
            ("CROWD / UI (BNK)", "CROWD_UI", 3),
        ];
        let (cat_lbl, slot_name, mode) = cat_slots[self.audio_cat_idx.min(5)];
        let is_bnk = mode >= 2;

        if !is_bnk {
            let all_slice: &[CatalogItem] = self.items_by_slot.get(slot_name).map(|v| v.as_slice()).unwrap_or(&[]);
            let d_q = self.audio_donor_search.trim().to_ascii_lowercase();
            let t_q = self.audio_target_search.trim().to_ascii_lowercase();

            let donor_idxs: Vec<usize> = all_slice
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    !it.asset_package.is_empty()
                        && (d_q.is_empty() || it.product.to_ascii_lowercase().contains(&d_q))
                })
                .map(|(i, _)| i)
                .collect();
            let target_idxs: Vec<usize> = all_slice
                .iter()
                .enumerate()
                .filter(|(_, it)| {
                    !it.asset_package.is_empty()
                        && (t_q.is_empty() || it.product.to_ascii_lowercase().contains(&t_q))
                })
                .map(|(i, _)| i)
                .collect();

            if self.audio_donor_idx >= donor_idxs.len() && !donor_idxs.is_empty() {
                self.audio_donor_idx = 0;
            }
            if self.audio_target_idx >= target_idxs.len() && !target_idxs.is_empty() {
                self.audio_target_idx = 0;
            }

            let sel_donor = donor_idxs.get(self.audio_donor_idx).and_then(|&i| all_slice.get(i)).cloned();
            let sel_target = target_idxs.get(self.audio_target_idx).and_then(|&i| all_slice.get(i)).cloned();

            ui.horizontal(|ui| {
                ui.label(RichText::new("AUDIO SWAPPER").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
                ui.add_space(8.0);
                let sub = if mode == 0 {
                    "AUDIO-ONLY REWIRE  |  VISUALS STAY 100% UNTOUCHED"
                } else {
                    "FULL AUDIO PACKAGE SWAP"
                };
                ui.label(RichText::new(sub).font(FontId::monospace(9.6)).color(TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let can_apply = !self.is_busy
                        && sel_donor.is_some()
                        && sel_target.is_some()
                        && sel_donor.as_ref().map(|d| &d.asset_package) != sel_target.as_ref().map(|t| &t.asset_package);
                    if white_cta_button(
                        rui,
                        can_apply,
                        if self.is_busy { "Swapping..." } else { "Apply Audio" },
                        118.0,
                    ) {
                        if let (Some(d), Some(t)) = (sel_donor.clone(), sel_target.clone()) {
                            self.is_busy = true;
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let audio_only = mode == 0;
                            self.spawn_op_with_repaint(move |tx| {
                                let res = if audio_only {
                                    swap_item_audio_only(&cdir, &d.asset_package, &t.asset_package)
                                } else {
                                    swap_item_packages_with_options(&cdir, &d, &t, None, false)
                                };
                                match res {
                                    Ok(msg) => {
                                        let rec = ActiveSwapRecord {
                                            target_pkg: t.asset_package.clone(),
                                            donor_desc: format!("{} (Audio)", d.product),
                                            target_desc: t.product.clone(),
                                            kind: "AUDIO".into(),
                                            slot: slot_name.into(),
                                            donor_pkg: d.asset_package.clone(),
                                            donor_asset_path: d.asset_path.clone(),
                                            target_asset_path: t.asset_path.clone(),
                                            ..Default::default()
                                        };
                                        let _ = tx.send(WorkerEvent::OperationDone {
                                            success: true,
                                            message: msg,
                                            swapped_pkgs: vec![rec],
                                            cleared_pkgs: vec![],
                                            studio_delta: None,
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
                                }
                            });
                        }
                    }
                    let mut restore_audio: Option<(String, String)> = None;
                    if let Some(ref t) = sel_target {
                        if self.is_pkg_swapped(&t.asset_package)
                            && rui.add_enabled(!self.is_busy, pill_button("Reset Target", CORAL)).clicked()
                        {
                            restore_audio = Some((t.asset_package.clone(), t.product.clone()));
                        }
                    }
                    if let Some((pkg, prod)) = restore_audio {
                        self.restore_target_pkg(&pkg, &prod);
                    }
                });
            });
            ui.add_space(10.0);

            surface_frame().show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    for (idx, &(lbl, _, _)) in cat_slots.iter().enumerate() {
                        let sel = self.audio_cat_idx == idx;
                        if ui.add(pill_button(lbl, if sel { MINT } else { TEXT_SECONDARY })).clicked() {
                            self.audio_cat_idx = idx;
                            self.audio_donor_idx = 0;
                            self.audio_target_idx = 0;
                            self.audio_donor_search.clear();
                            self.audio_target_search.clear();
                        }
                    }
                    if self.audio_cat_idx == 0 {
                        ui.add_space(6.0);
                        if ui
                            .add(pill_button("QUICK: GOLD RUSH SOUND", LEMON))
                            .on_hover_text("Select Alpha Boost (Gold Rush) as the sound donor")
                            .clicked()
                        {
                            self.audio_donor_search = "Gold Rush".into();
                            self.audio_donor_idx = 0;
                        }
                    }
                });
                ui.add_space(10.0);

                let ah = ui.available_height().max(260.0);
                let mut next_donor: Option<usize> = None;
                let mut next_target: Option<usize> = None;
                let cur_donor_idx = self.audio_donor_idx;
                let cur_target_idx = self.audio_target_idx;
                let all_slice_ref = self.items_by_slot.get(slot_name).map(|v| v.as_slice()).unwrap_or(&[]);
                let active_swaps = &self.state.active_swaps;
                let cooked_p = Path::new(&self.cooked_dir);
                ui.push_id("audio_dual_pickers", |ui| {
                    ui.columns(2, |cols| {
                        cols[0].vertical(|ui| {
                            ui.label(
                                RichText::new(format!("// {} DONOR (SOUND YOU WANT)", cat_lbl))
                                    .font(FontId::monospace(10.2))
                                    .color(MINT),
                            );
                            ui.add_space(4.0);
                            search_line(ui, &mut self.audio_donor_search, "Search donor sound...");
                            ui.add_space(6.0);
                            list_frame().show(ui, |lui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("audio_donor_scroll")
                                    .auto_shrink([false, false])
                                    .max_height((ah - 86.0).max(180.0))
                                    .show_rows(lui, 32.0, donor_idxs.len(), |sui, range| {
                                        for i in range {
                                            let Some(&raw_i) = donor_idxs.get(i) else { continue };
                                            let it = &all_slice_ref[raw_i];
                                            if minimal_row(sui, cur_donor_idx == i, 30.0, None, 0.0, &it.product, None) {
                                                next_donor = Some(i);
                                            }
                                        }
                                    });
                            });
                        });

                        cols[1].vertical(|ui| {
                            ui.label(
                                RichText::new(format!("// YOUR {} (TARGET TO MODIFY)", cat_lbl))
                                    .font(FontId::monospace(10.2))
                                    .color(TEXT_MUTED),
                            );
                            ui.add_space(4.0);
                            search_line(ui, &mut self.audio_target_search, "Search item you own...");
                            ui.add_space(6.0);
                            list_frame().show(ui, |lui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("audio_target_scroll")
                                    .auto_shrink([false, false])
                                    .max_height((ah - 86.0).max(180.0))
                                    .show_rows(lui, 32.0, target_idxs.len(), |sui, range| {
                                        for i in range {
                                            let Some(&raw_i) = target_idxs.get(i) else { continue };
                                            let it = &all_slice_ref[raw_i];
                                            let tag = if is_pkg_swapped_in_state(&it.asset_package, active_swaps, cooked_p) {
                                                Some(("MOD", MINT))
                                            } else {
                                                None
                                            };
                                            if minimal_row(sui, cur_target_idx == i, 30.0, None, 0.0, &it.product, tag) {
                                                next_target = Some(i);
                                            }
                                        }
                                    });
                            });
                        });
                    });
                });
                if let Some(i) = next_donor {
                    self.audio_donor_idx = i;
                }
                if let Some(i) = next_target {
                    self.audio_target_idx = i;
                }
            });
            return;
        }

        // Wwise `.bnk` Announcer / Crowd / UI mode
        let all_banks = list_bnk_banks(Path::new(&self.cooked_dir), slot_name);
        let d_q = self.audio_donor_search.trim().to_ascii_lowercase();
        let t_q = self.audio_target_search.trim().to_ascii_lowercase();
        let donors: Vec<usize> = all_banks
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                d_q.is_empty()
                    || b.label.to_ascii_lowercase().contains(&d_q)
                    || b.filename.to_ascii_lowercase().contains(&d_q)
            })
            .map(|(i, _)| i)
            .collect();
        let targets: Vec<usize> = all_banks
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                t_q.is_empty()
                    || b.label.to_ascii_lowercase().contains(&t_q)
                    || b.filename.to_ascii_lowercase().contains(&t_q)
            })
            .map(|(i, _)| i)
            .collect();

        if self.audio_donor_idx >= donors.len() && !donors.is_empty() {
            self.audio_donor_idx = 0;
        }
        if self.audio_target_idx >= targets.len() && !targets.is_empty() {
            self.audio_target_idx = 0;
        }
        let sel_donor = donors.get(self.audio_donor_idx).and_then(|&i| all_banks.get(i)).cloned();
        let sel_target = targets.get(self.audio_target_idx).and_then(|&i| all_banks.get(i)).cloned();

        ui.horizontal(|ui| {
            ui.label(RichText::new("AUDIO SWAPPER").font(FontId::monospace(16.0)).color(TEXT_PRIMARY).strong());
            ui.add_space(8.0);
            ui.label(
                RichText::new("DIRECT WWISE .BNK STREAM SWAP / MUTE  |  UNENCRYPTED ARENA & UI BANKS")
                    .font(FontId::monospace(9.6))
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let can_apply = !self.is_busy
                    && sel_donor.is_some()
                    && sel_target.is_some()
                    && sel_donor.as_ref().map(|d| &d.filename) != sel_target.as_ref().map(|t| &t.filename);
                if white_cta_button(
                    rui,
                    can_apply,
                    if self.is_busy { "Working..." } else { "Swap Bank" },
                    112.0,
                ) {
                    if let (Some(d), Some(t)) = (sel_donor.clone(), sel_target.clone()) {
                        self.is_busy = true;
                        let cdir = PathBuf::from(&self.cooked_dir);
                        self.spawn_op_with_repaint(move |tx| match swap_bnk_audio_streams(&cdir, &d.filename, &t.filename) {
                            Ok(msg) => {
                                let rec = ActiveSwapRecord {
                                    target_pkg: t.filename.clone(),
                                    donor_desc: format!("{} (.bnk)", d.label),
                                    target_desc: t.label.clone(),
                                    kind: "AUDIO".into(),
                                    slot: slot_name.into(),
                                    donor_pkg: d.filename,
                                    ..Default::default()
                                };
                                let _ = tx.send(WorkerEvent::OperationDone {
                                    success: true,
                                    message: msg,
                                    swapped_pkgs: vec![rec],
                                    cleared_pkgs: vec![],
                                    studio_delta: None,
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
                if let Some(ref t) = sel_target {
                    if rui
                        .add_enabled(!self.is_busy, pill_button("Mute Target", LEMON))
                        .on_hover_text("Silence this announcer, crowd, or UI soundbank cleanly (restorable anytime)")
                        .clicked()
                    {
                        let tf = t.filename.clone();
                        let tl = t.label.clone();
                        let cdir = PathBuf::from(&self.cooked_dir);
                        self.is_busy = true;
                        self.spawn_op_with_repaint(move |tx| match mute_bnk_bank(&cdir, &tf) {
                            Ok(msg) => {
                                let rec = ActiveSwapRecord {
                                    target_pkg: tf,
                                    donor_desc: "Muted (.bnk)".into(),
                                    target_desc: tl,
                                    kind: "AUDIO".into(),
                                    slot: slot_name.into(),
                                    ..Default::default()
                                };
                                let _ = tx.send(WorkerEvent::OperationDone {
                                    success: true,
                                    message: msg,
                                    swapped_pkgs: vec![rec],
                                    cleared_pkgs: vec![],
                                    studio_delta: None,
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
                    if self.is_pkg_swapped(&t.filename)
                        && rui.add_enabled(!self.is_busy, pill_button("Reset Target", CORAL)).clicked()
                    {
                        let tf = t.filename.clone();
                        let tl = t.label.clone();
                        self.restore_target_pkg(&tf, &tl);
                    }
                }
            });
        });
        ui.add_space(10.0);

        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for (idx, &(lbl, _, _)) in cat_slots.iter().enumerate() {
                    let sel = self.audio_cat_idx == idx;
                    if ui.add(pill_button(lbl, if sel { MINT } else { TEXT_SECONDARY })).clicked() {
                        self.audio_cat_idx = idx;
                        self.audio_donor_idx = 0;
                        self.audio_target_idx = 0;
                        self.audio_donor_search.clear();
                        self.audio_target_search.clear();
                    }
                }
                if mode == 2 {
                    ui.add_space(6.0);
                    if ui
                        .add(pill_button("QUICK: NEO TOKYO ANNOUNCER", LEMON))
                        .on_hover_text("Use Japanese Neo Tokyo announcer on other arenas")
                        .clicked()
                    {
                        self.audio_donor_search = "NeoTokyo".into();
                        self.audio_donor_idx = 0;
                    }
                }
            });
            ui.add_space(10.0);

            if all_banks.is_empty() {
                paint_empty_preview(
                    ui,
                    Vec2::new(ui.available_width(), 240.0),
                    "No .bnk Soundbanks Found",
                    "Point Game Folder to CookedPCConsole",
                );
                return;
            }

            let ah = ui.available_height().max(260.0);
            let mut next_d = None;
            let mut next_t = None;
            ui.push_id("audio_bnk_pickers", |ui| {
                ui.columns(2, |cols| {
                    cols[0].vertical(|ui| {
                        ui.label(
                            RichText::new(format!("// {} DONOR BANK", cat_lbl))
                                .font(FontId::monospace(10.2))
                                .color(MINT),
                        );
                        ui.add_space(4.0);
                        search_line(ui, &mut self.audio_donor_search, "Search donor bank...");
                        ui.add_space(6.0);
                        list_frame().show(ui, |lui| {
                            egui::ScrollArea::vertical()
                                .id_salt("audio_bnk_donor_scroll")
                                .auto_shrink([false, false])
                                .max_height((ah - 86.0).max(180.0))
                                .show_rows(lui, 32.0, donors.len(), |sui, range| {
                                    for i in range {
                                        let b = &all_banks[donors[i]];
                                        if minimal_row(sui, self.audio_donor_idx == i, 30.0, None, 0.0, &b.label, None) {
                                            next_d = Some(i);
                                        }
                                    }
                                });
                        });
                    });

                    cols[1].vertical(|ui| {
                        ui.label(
                            RichText::new(format!("// TARGET {} BANK TO REPLACE / MUTE", cat_lbl))
                                .font(FontId::monospace(10.2))
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(4.0);
                        search_line(ui, &mut self.audio_target_search, "Search target bank...");
                        ui.add_space(6.0);
                        list_frame().show(ui, |lui| {
                            egui::ScrollArea::vertical()
                                .id_salt("audio_bnk_target_scroll")
                                .auto_shrink([false, false])
                                .max_height((ah - 86.0).max(180.0))
                                .show_rows(lui, 32.0, targets.len(), |sui, range| {
                                    for i in range {
                                        let b = &all_banks[targets[i]];
                                        let tag = if is_pkg_swapped_in_state(&b.filename, &self.state.active_swaps, Path::new(&self.cooked_dir)) {
                                            Some(("MOD", MINT))
                                        } else {
                                            None
                                        };
                                        if minimal_row(sui, self.audio_target_idx == i, 30.0, None, 0.0, &b.label, tag) {
                                            next_t = Some(i);
                                        }
                                    }
                                });
                        });
                    });
                });
            });
            if let Some(i) = next_d {
                self.audio_donor_idx = i;
            }
            if let Some(i) = next_t {
                self.audio_target_idx = i;
            }
        });
    }
}
