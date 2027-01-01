//! Cosmetics dual-picker swapper view.

use crate::*;
use std::borrow::Cow;

// InstalledCatalog sorts each slot by product name. Use that order, even after
// filtering or pinning, so a variant retains its label in both pickers.
fn picker_label(list: &[CatalogItem], index: usize) -> Cow<'_, str> {
    let item = &list[index];
    let same_name = |other: &&CatalogItem| other.product.eq_ignore_ascii_case(&item.product);
    let peers = list[..index].iter().rev().take_while(same_name)
        .chain(list[index + 1..].iter().take_while(same_name));
    let mut duplicate = false;
    for peer in peers {
        duplicate = true;
        if item.quality.is_empty() || item.quality.eq_ignore_ascii_case(&peer.quality) {
            return Cow::Owned(format!("{} · #{}", item.product, item.id));
        }
    }
    if duplicate {
        Cow::Owned(format!("{} · {}", item.product, item.quality))
    } else {
        Cow::Borrowed(&item.product)
    }
}

impl RLSwapperGui {
    // ── 1. Cosmetics View (Clean Dual Pickers + Plain-English Labels) ────────
    pub(crate) fn render_cosmetics_view(&mut self, ui: &mut egui::Ui) {
        self.sync_cosmetic_caches();
        let slot = self.current_slot();
        let is_body_slot = slot == "Body";

        let want_item = self
            .cached_want_idxs
            .get(self.selected_want_idx)
            .and_then(|&i| self.items_by_slot.get(slot).and_then(|v| v.get(i)))
            .cloned();
        let have_item = self
            .cached_have_idxs
            .get(self.selected_have_idx)
            .and_then(|&i| self.items_by_slot.get(slot).and_then(|v| v.get(i)))
            .cloned();
        let cur_want_pkg = want_item
            .as_ref()
            .map(|w| w.asset_package.to_lowercase())
            .unwrap_or_default();
        if cur_want_pkg != self.last_want_pkg {
            self.last_want_pkg = cur_want_pkg;
            self.second_paint_enabled = false;
            self.second_channel_idx = 0;
            self.paint_glow_scale = 1.0;
        }
        if let Some(ref w) = want_item {
            self.queue_color_profile(&w.asset_package);
        }
        let color_profile = want_item
            .as_ref()
            .and_then(|w| self.color_profile_cache.get(&w.asset_package.to_lowercase()))
            .cloned();
        if let Some(ref prof) = color_profile {
            if self.second_channel_idx >= prof.secondary_channels.len() {
                self.second_channel_idx = 0;
            }
        }
        let paint_opts = self.active_multitone_paint_options(color_profile.as_ref());
        let paint_spec = paint_opts.primary.clone();

        // Clean Header Bar
        ui.horizontal(|ui| {
            let preview_key = want_item.as_ref().map(|w| {
                Self::queue_item_icon(
                    &self.icon_job_tx,
                    self.cooked_dir_gen,
                    &self.cooked_dir,
                    &self.gpu_icons,
                    &mut self.pending_icons,
                    w,
                    paint_spec.as_ref(),
                    64,
                )
            });
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().rect_filled(ir, Rounding::ZERO, BG_WELL);
            ui.painter().rect_stroke(ir, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
            if let Some(tid) = preview_key.as_ref().and_then(|k| self.gpu_icons.get(k)) {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(tid.id(), ir.shrink(3.0), uv, Color32::WHITE);
            }
            ui.add_space(8.0);

            let target_rec = have_item
                .as_ref()
                .and_then(|h| self.state.active_swaps.get(&h.asset_package.to_lowercase()));
            let target_swapped = have_item.as_ref().map_or(false, |h| self.is_pkg_swapped(&h.asset_package));
            let reserve = 255.0
                + if is_body_slot && want_item.is_some() && have_item.is_some() { 136.0 } else { 0.0 }
                + if target_swapped { 84.0 } else { 0.0 };
            let headline_w = (ui.available_width() - reserve).max(130.0);
            ui.allocate_ui_with_layout(Vec2::new(headline_w, 36.0), Layout::left_to_right(Align::Center), |hui| {
                let h_txt = match (&want_item, &have_item) {
                    (Some(w), Some(h)) if w.product == h.product => w.product.clone(),
                    (Some(w), Some(h)) => format!("{} -> {}", w.product, h.product),
                    (Some(_), None) => "Choose an owned item".to_string(),
                    (None, Some(_)) => "Choose an item to use".to_string(),
                    (None, None) => "Cosmetics".to_string(),
                };
                hui.add(
                    egui::Label::new(RichText::new(&h_txt).font(font_xl()).color(TEXT_PRIMARY))
                        .truncate(),
                )
                .on_hover_text(h_txt);
            });
            ui.add_space(12.0);
            if is_body_slot {
                if let (Some(w), Some(h)) = (&want_item, &have_item) {
                    let wh = body_hitbox_for_item(&w.product, &w.asset_package);
                    let hh = body_hitbox_for_item(&h.product, &h.asset_package);
                    let wx = body_hitbox_x_shift(&w.asset_package).unwrap_or(0.0);
                    let hx = body_hitbox_x_shift(&h.asset_package).unwrap_or(0.0);
                    let same_pkg = w.asset_package.eq_ignore_ascii_case(&h.asset_package);
                    let (hl, hc, htip): (String, Color32, String) = if wh == hh {
                        if wh == CarHitbox::Custom && !same_pkg {
                            (
                                "Custom Hitbox".into(),
                                LEMON,
                                format!(
                                    "{} uses a custom handling preset — visuals may differ from your owned body",
                                    w.product
                                ),
                            )
                        } else if (wx - hx).abs() >= 1.5 {
                            (
                                format!("{} · Shifted", hh.label()),
                                LEMON,
                                format!(
                                    "Same {} family with slight front/back offset (Want {:+.1} vs Own {:+.1})",
                                    hh.label(),
                                    wx,
                                    hx
                                ),
                            )
                        } else {
                            (
                                format!("{} Match", hh.label()),
                                MINT,
                                "Same hitbox as the car you want — visuals and feel match 1:1".into(),
                            )
                        }
                    } else {
                        (
                            format!("{} -> {}", wh.label(), hh.label()),
                            LEMON,
                            format!(
                                "Hitbox mismatch: {} uses {} hitbox, while online matches always use your owned car's {} hitbox",
                                w.product,
                                wh.label(),
                                hh.label()
                            ),
                        )
                    };
                    meta_col(ui, "Hitbox", &hl, hc).on_hover_text(htip);
                    ui.add_space(12.0);
                }
            }
            let status_inline = if let Some(rec) = target_rec {
                match &rec.paint_name {
                    Some(pn) => format!("Swapped ({})", pn),
                    None => format!("-> {}", rec.donor_desc),
                }
            } else if target_swapped {
                "Swapped".into()
            } else if have_item.is_none() {
                "No selection".into()
            } else {
                "Original".into()
            };
            let status_tip = if let Some(rec) = target_rec {
                match &rec.paint_name {
                    Some(pn) => format!("Swapped to {} ({})", rec.donor_desc, pn),
                    None => format!("Swapped to {}", rec.donor_desc),
                }
            } else {
                status_inline.clone()
            };
            ui.allocate_ui_with_layout(Vec2::new(124.0, 36.0), Layout::top_down(Align::LEFT), |sui| {
                meta_col(sui, "Status", &status_inline, if target_swapped { MINT } else { TEXT_SECONDARY })
                    .on_hover_text(status_tip);
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                let mut launch_pair: Option<(CatalogItem, CatalogItem)> = None;
                let same_pkg = match (&want_item, &have_item) {
                    (Some(w), Some(h)) => w.asset_package.eq_ignore_ascii_case(&h.asset_package) && w.asset_path == h.asset_path,
                    _ => false,
                };
                let can_swap = !self.is_busy
                    && self.catalog_report.ready
                    && self.cooked_dir_exists
                    && !self.rl_running
                    && want_item.is_some()
                    && have_item.is_some()
                    && (!same_pkg || paint_opts.is_active() || self.strip_owned_paint);
                let cta_lbl = if self.is_busy {
                    "Applying..."
                } else if same_pkg && self.strip_owned_paint {
                    "Remove Paint"
                } else if same_pkg && paint_opts.is_active() {
                    "Apply Color"
                } else {
                    "Swap"
                };
                let disabled_tip = if self.rl_running {
                    Some("Close Rocket League before applying swaps")
                } else if !self.cooked_dir_exists {
                    Some("Select your Rocket League folder first")
                } else if same_pkg && !paint_opts.is_active() && !self.strip_owned_paint {
                    Some("Pick a different item to swap, or select a Color to recolor this item")
                } else {
                    None
                };
                if primary_cta_btn(rui, can_swap, cta_lbl, 112.0, disabled_tip) {
                    if let (Some(w), Some(h)) = (want_item.clone(), have_item.clone()) {
                        launch_pair = Some((w, h));
                    }
                }
                if target_swapped {
                    if let Some(h) = have_item.clone() {
                        let can_r = !self.is_busy && !self.rl_running;
                        let resp = rui.add_enabled(can_r, header_button("Restore", CORAL));
                        if !can_r && self.rl_running {
                            resp.clone().on_disabled_hover_text("Close Rocket League first");
                        }
                        if resp.clicked() {
                            self.restore_target_pkg(&h.asset_package, &h.product);
                        }
                    }
                }
                if let Some((w_it, h_it)) = launch_pair {
                    self.is_busy = true;
                    let cdir = PathBuf::from(&self.cooked_dir);
                    let strip_flag = self.strip_owned_paint;
                    let opts_send = paint_opts.clone();
                    let slot_owned = slot.to_string();
                    self.spawn_op_with_repaint(move |tx| match swap_item_packages_with_paint_options(&cdir, &w_it, &h_it, &opts_send, strip_flag) {
                        Ok(msg) => {
                            // Do not record a ghost ActiveSwapRecord when Remove Paint left the file untouched
                            let untouched = msg.contains("left untouched");
                            let swapped_pkgs = if untouched {
                                vec![]
                            } else {
                                vec![ActiveSwapRecord {
                                    target_pkg: h_it.asset_package.clone(),
                                    donor_desc: w_it.product.clone(),
                                    target_desc: h_it.product.clone(),
                                    kind: if strip_flag || opts_send.is_active() { "PAINT".into() } else { "ITEM".into() },
                                    slot: slot_owned,
                                    donor_pkg: w_it.asset_package.clone(),
                                    donor_asset_path: w_it.asset_path.clone(),
                                    target_asset_path: h_it.asset_path.clone(),
                                    paint_hex: opts_send.primary.as_ref().map(|p| p.hex_srgb.clone()),
                                    paint_name: if strip_flag {
                                        Some("Unpainted".into())
                                    } else {
                                        opts_send
                                            .primary
                                            .as_ref()
                                            .map(|p| p.name.clone())
                                            .or_else(|| opts_send.summary_label())
                                    },
                                    strip_paint: strip_flag,
                                    second_param: opts_send.secondary.as_ref().map(|s| s.param_name.clone()),
                                    second_label: opts_send.secondary.as_ref().map(|s| s.label.clone()),
                                    second_paint_hex: opts_send.secondary.as_ref().map(|s| s.color.hex_srgb.clone()),
                                    second_paint_name: opts_send.secondary.as_ref().map(|s| s.color.name.clone()),
                                    glow_scale: if (opts_send.glow_scale - 1.0).abs() > 0.02 {
                                        Some(opts_send.glow_scale)
                                    } else {
                                        None
                                    },
                                }]
                            };
                            let _ = tx.send(WorkerEvent::OperationDone {
                                success: true,
                                message: msg,
                                swapped_pkgs,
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
            });
        });
        ui.add_space(12.0);

        // Main Card with Responsive Filter Row + Dual Pickers (zero horizontal collision at 1024px/860px)
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut filters_changed = false;
            let mut toggle_fav: Option<(String, String)> = None;
            let mut req_refresh_icons = false;
            let has_active_filters = !self.want_search.is_empty()
                || !self.have_search.is_empty()
                || self.body_hitbox_filter.is_some()
                || self.cosmetic_swapped_only;
            let compact_bar = ui.available_width() < 940.0;

            let render_primary_filters = |ui: &mut egui::Ui, this: &mut Self, filters_changed: &mut bool| {
                ui.label(RichText::new("Category").font(font_sm()).color(TEXT_MUTED));
                let cur_slot_idx = this.active_slot_idx;
                let mut next_slot_idx = None;
                egui::ComboBox::from_id_salt("cosmetic_slot_dd")
                    .selected_text(RichText::new(slot).color(TEXT_PRIMARY))
                    .width(136.0)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        for (idx, &s) in ORDERED_SLOTS.iter().enumerate() {
                            let cnt = this.items_by_slot.get(s).map(|v| v.len()).unwrap_or(0);
                            if ui.selectable_label(cur_slot_idx == idx, format!("{} ({})", s, cnt)).clicked() {
                                next_slot_idx = Some(idx);
                            }
                        }
                    });
                if let Some(ns) = next_slot_idx {
                    this.switch_cosmetic_slot(ns);
                }

                if this.current_slot() == "Body" {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Hitbox").font(font_sm()).color(TEXT_MUTED));
                    let hb_lbl = this.body_hitbox_filter.map(|h| h.label()).unwrap_or("All");
                    egui::ComboBox::from_id_salt("cosmetic_hb_dd")
                        .selected_text(RichText::new(hb_lbl).color(TEXT_PRIMARY))
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            if ui.selectable_label(this.body_hitbox_filter.is_none(), "All Hitboxes").clicked() {
                                this.body_hitbox_filter = None;
                                *filters_changed = true;
                            }
                            for hb in CarHitbox::ALL {
                                if ui.selectable_label(this.body_hitbox_filter == Some(hb), hb.label()).clicked() {
                                    this.body_hitbox_filter = Some(hb);
                                    *filters_changed = true;
                                }
                            }
                        });
                }

                ui.add_space(4.0);
                ui.label(RichText::new("Color").font(font_sm()).color(TEXT_MUTED));
                let paint_lbl = if this.strip_owned_paint {
                    "Remove Paint".into()
                } else if this.use_custom_hex {
                    let [r, g, b] = this.custom_hex_color;
                    format!("Custom #{:02X}{:02X}{:02X}", r, g, b)
                } else {
                    this.selected_paint_idx
                        .and_then(|i| this.paints.get(i))
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "Default".into())
                };
                egui::ComboBox::from_id_salt("cosmetic_paint_dd")
                    .selected_text(RichText::new(paint_lbl).color(TEXT_PRIMARY))
                    .width(148.0)
                    .show_ui(ui, |ui| {
                        let def_sel = this.selected_paint_idx.is_none() && !this.use_custom_hex && !this.strip_owned_paint;
                        if paint_swatch_row(ui, def_sel, "Default", None) {
                            this.selected_paint_idx = None;
                            this.use_custom_hex = false;
                            this.strip_owned_paint = false;
                        }
                        if paint_swatch_row(ui, this.strip_owned_paint, "Remove Paint (Unpainted)", Some([52, 211, 153])) {
                            this.selected_paint_idx = None;
                            this.use_custom_hex = false;
                            this.strip_owned_paint = true;
                            this.second_paint_enabled = false;
                            this.paint_glow_scale = 1.0;
                        }
                        for (idx, p) in this.paints.iter().enumerate() {
                            let is_sel = !this.use_custom_hex && !this.strip_owned_paint && this.selected_paint_idx == Some(idx);
                            if paint_swatch_row(ui, is_sel, &p.name, Some(p.rgb8())) {
                                this.selected_paint_idx = Some(idx);
                                this.use_custom_hex = false;
                                this.strip_owned_paint = false;
                            }
                        }
                        if paint_swatch_row(ui, this.use_custom_hex, "Custom Color...", Some(this.custom_hex_color)) {
                            this.use_custom_hex = true;
                            this.strip_owned_paint = false;
                        }
                    });
                if this.use_custom_hex {
                    ui.color_edit_button_srgb(&mut this.custom_hex_color);
                }
            };

            let render_secondary_actions = |ui: &mut egui::Ui,
                                            this: &mut Self,
                                            want_item: &Option<CatalogItem>,
                                            filters_changed: &mut bool,
                                            toggle_fav: &mut Option<(String, String)>,
                                            req_refresh_icons: &mut bool| {
                if minimal_switch(ui, &mut this.cosmetic_swapped_only, "Swapped Only") {
                    *filters_changed = true;
                }
                if let Some(ref w) = want_item {
                    let is_fav = this.state.favorite_pkgs.contains(&w.asset_package.to_lowercase());
                    let fav_lbl = if is_fav { "Pinned" } else { "Pin" };
                    let fav_col = if is_fav { LEMON } else { TEXT_SECONDARY };
                    if ui
                        .add(pill_button(fav_lbl, fav_col))
                        .on_hover_text("Pin selected item to the top of the list (or right-click any item)")
                        .clicked()
                    {
                        *toggle_fav = Some((w.asset_package.clone(), w.product.clone()));
                    }
                }
                if ui
                    .add(pill_button("Unlisted", TEXT_SECONDARY))
                    .on_hover_text("Inspect unlisted game files and missing catalog items")
                    .clicked()
                {
                    this.catalog_report.open = true;
                }
                if ui
                    .add_enabled(!this.is_busy, pill_button("Refresh Icons", TEXT_SECONDARY))
                    .on_hover_text("Load missing preview thumbnails for this category")
                    .clicked()
                {
                    *req_refresh_icons = true;
                }
                if has_active_filters && ui.add(pill_button("Clear", TEXT_MUTED)).clicked() {
                    this.want_search.clear();
                    this.have_search.clear();
                    this.body_hitbox_filter = None;
                    this.cosmetic_swapped_only = false;
                    *filters_changed = true;
                }
            };

            if compact_bar {
                ui.horizontal_wrapped(|ui| {
                    render_primary_filters(ui, self, &mut filters_changed);
                });
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    render_secondary_actions(
                        ui,
                        self,
                        &want_item,
                        &mut filters_changed,
                        &mut toggle_fav,
                        &mut req_refresh_icons,
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    render_primary_filters(ui, self, &mut filters_changed);
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if rui
                            .add_enabled(!self.is_busy, pill_button("Refresh Icons", TEXT_SECONDARY))
                            .on_hover_text("Load missing preview thumbnails for this category")
                            .clicked()
                        {
                            req_refresh_icons = true;
                        }
                        if rui
                            .add(pill_button("Unlisted", TEXT_SECONDARY))
                            .on_hover_text("Inspect unlisted game files and missing catalog items")
                            .clicked()
                        {
                            self.catalog_report.open = true;
                        }
                        if let Some(ref w) = want_item {
                            let is_fav = self.state.favorite_pkgs.contains(&w.asset_package.to_lowercase());
                            let fav_lbl = if is_fav { "Pinned" } else { "Pin" };
                            let fav_col = if is_fav { LEMON } else { TEXT_SECONDARY };
                            if rui
                                .add(pill_button(fav_lbl, fav_col))
                                .on_hover_text("Pin selected item to the top of the list (or right-click any item)")
                                .clicked()
                            {
                                toggle_fav = Some((w.asset_package.clone(), w.product.clone()));
                            }
                        }
                        rui.add_space(4.0);
                        if minimal_switch(rui, &mut self.cosmetic_swapped_only, "Swapped Only") {
                            filters_changed = true;
                        }
                        if has_active_filters && rui.add(pill_button("Clear", TEXT_MUTED)).clicked() {
                            self.want_search.clear();
                            self.have_search.clear();
                            self.body_hitbox_filter = None;
                            self.cosmetic_swapped_only = false;
                            filters_changed = true;
                        }
                    });
                });
            }

            if req_refresh_icons {
                self.is_busy = true;
                self.status_is_error = false;
                self.status_text = format!("Refreshing {} icons...", slot);
                let mgr = Arc::clone(&self.icon_mgr);
                let cdir = PathBuf::from(&self.cooked_dir);
                let slot_str = self.current_slot().to_string();
                let list_cl = self.items_by_slot.get(slot_str.as_str()).cloned().unwrap_or_default();
                self.spawn_op_with_repaint(move |tx| {
                    let (l, w, _) = mgr.bulk_sync_category(&cdir, &list_cl, true);
                    let _ = tx.send(WorkerEvent::CategorySyncDone { slot: slot_str, local: l, web: w });
                });
            }
            if let Some((pkg, prod)) = toggle_fav {
                self.toggle_favorite_pkg(&pkg, &prod);
            } else if filters_changed {
                self.sync_cosmetic_caches();
            }

            // Row 2: Dynamic Two-Tone & Emissive Glow controls — ONLY shown when the selected donor supports them
            if !self.strip_owned_paint {
                if let Some(ref prof) = color_profile {
                    let show_sec = !prof.secondary_channels.is_empty();
                    let show_glow = prof.supports_glow && paint_opts.is_active();
                    if show_sec || show_glow {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if show_sec {
                                let sec_ch = &prof.secondary_channels[self.second_channel_idx.min(prof.secondary_channels.len() - 1)];
                                let toggle_lbl = if self.second_paint_enabled {
                                    format!("Secondary: {}", sec_ch.label)
                                } else {
                                    format!("Secondary ({})", sec_ch.label)
                                };
                                if ui
                                    .add(pill_button(&toggle_lbl, if self.second_paint_enabled { MINT } else { TEXT_SECONDARY }))
                                    .on_hover_text(format!(
                                        "Customize second color channel on this item ({} + {})",
                                        prof.primary_label, sec_ch.label
                                    ))
                                    .clicked()
                                {
                                    self.second_paint_enabled = !self.second_paint_enabled;
                                    if self.second_paint_enabled && self.second_paint_idx.is_none() && !self.second_use_custom_hex {
                                        self.second_paint_idx = Some(8);
                                    }
                                }
                                if self.second_paint_enabled {
                                    if prof.secondary_channels.len() > 1 {
                                        egui::ComboBox::from_id_salt("cosmetic_sec_ch_dd")
                                            .selected_text(RichText::new(&sec_ch.label).color(MINT))
                                            .width(104.0)
                                            .show_ui(ui, |ui| {
                                                for (ci, ch) in prof.secondary_channels.iter().enumerate() {
                                                    if paint_swatch_row(ui, self.second_channel_idx == ci, &ch.label, Some(ch.default_rgb)) {
                                                        self.second_channel_idx = ci;
                                                    }
                                                }
                                            });
                                    }
                                    let sec_lbl = if self.second_use_custom_hex {
                                        let [r, g, b] = self.second_custom_hex_color;
                                        format!("Custom #{:02X}{:02X}{:02X}", r, g, b)
                                    } else {
                                        self.second_paint_idx
                                            .and_then(|i| self.paints.get(i))
                                            .map(|p| p.name.clone())
                                            .unwrap_or_else(|| "Choose color...".into())
                                    };
                                    egui::ComboBox::from_id_salt("cosmetic_sec_paint_dd")
                                        .selected_text(RichText::new(sec_lbl).color(TEXT_PRIMARY))
                                        .width(134.0)
                                        .show_ui(ui, |ui| {
                                            for (idx, p) in self.paints.iter().enumerate() {
                                                let is_sel = !self.second_use_custom_hex && self.second_paint_idx == Some(idx);
                                                if paint_swatch_row(ui, is_sel, &p.name, Some(p.rgb8())) {
                                                    self.second_paint_idx = Some(idx);
                                                    self.second_use_custom_hex = false;
                                                }
                                            }
                                            if paint_swatch_row(ui, self.second_use_custom_hex, "Custom Color...", Some(self.second_custom_hex_color)) {
                                                self.second_use_custom_hex = true;
                                            }
                                        });
                                    if self.second_use_custom_hex {
                                        ui.color_edit_button_srgb(&mut self.second_custom_hex_color);
                                    }
                                }
                            }
                            if show_glow {
                                if show_sec {
                                    ui.add_space(6.0);
                                }
                                let gl_lbl = format!("Glow {:.1}x", self.paint_glow_scale);
                                let gl_resp = ui
                                    .add(egui::Label::new(RichText::new(gl_lbl).font(font_xs()).color(TEXT_MUTED)).sense(Sense::click()))
                                    .on_hover_text("Glow intensity (click to reset to 1.0x)");
                                if gl_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if gl_resp.clicked() {
                                    self.paint_glow_scale = 1.0;
                                }
                                ui.add(
                                    egui::Slider::new(&mut self.paint_glow_scale, 0.3..=2.5)
                                        .show_value(false)
                                        .step_by(0.1)
                                        .fixed_decimals(1),
                                );
                            }
                        });
                    }
                }
            }

            ui.add_space(10.0);

            // Split Pickers Without Any Per-Frame Catalog Cloning
            let cur_slot = self.current_slot();
            let is_body_now = cur_slot == "Body";
            let list_ref = self.items_by_slot.get(cur_slot);
            let mut new_want = None;
            let mut new_have = None;
            let mut rclick_pin: Option<(String, String)> = None;
            let mut clear_all_filters = false;
            let cooked_dir_str = self.cooked_dir.as_str();
            let cooked_gen = self.cooked_dir_gen;
            let icon_job_tx = &self.icon_job_tx;
            let gpu_icons = &self.gpu_icons;
            let pending_icons = &mut self.pending_icons;
            let active_swaps = &self.state.active_swaps;
            let bak_set = &self.health_bak_set;
            let fav_pkgs = &self.state.favorite_pkgs;
            let sel_w = self.selected_want_idx;
            let sel_h = self.selected_have_idx;
            let cooked_ok = self.cooked_dir_exists;
            let empty_picker = |ui: &mut egui::Ui, height: f32, filtered: bool| {
                let (title, tip, action) = if !cooked_ok {
                    ("Game Folder Not Set", "Choose your Rocket League folder first.", None)
                } else if !self.catalog_report.ready {
                    ("Catalog Unavailable", "Check access to the game folder.", None)
                } else if list_ref.is_none_or(Vec::is_empty) || !filtered {
                    ("No Items Found", "Check the game folder or try another category.", None)
                } else {
                    ("No Matching Items", "Try clearing your search or filters.", Some("Clear Filters"))
                };
                paint_empty_with_action(ui, Vec2::new(ui.available_width(), height), title, tip, action)
            };
            let hitbox_active = is_body_now && self.body_hitbox_filter.is_some();

            ui.push_id("cosmetics_dual_pickers", |ui| {
                ui.columns(2, |cols| {
                    cols[0].horizontal(|hui| {
                        hui.label(RichText::new("Item You Want").font(font_md()).color(TEXT_PRIMARY));
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(RichText::new(format!("{}", self.cached_want_idxs.len())).font(font_xs()).color(TEXT_MUTED));
                        });
                    });
                    cols[0].add_space(4.0);
                    cols[0].allocate_ui_with_layout(Vec2::new(cols[0].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |sui| {
                        search_line(sui, &mut self.want_search, "Search item you want...");
                    });
                    cols[0].add_space(6.0);
                    let ah0 = cols[0].available_height().max(180.0);
                    let want_h = (ah0 - 16.0).max(140.0);
                    list_frame().show(&mut cols[0], |ui| {
                        if self.cached_want_idxs.is_empty() {
                            ui.set_min_size(Vec2::new(ui.available_width(), want_h));
                            if empty_picker(ui, want_h, hitbox_active || !self.want_search.is_empty()) {
                                clear_all_filters = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("min_want_scroll")
                                .auto_shrink([false, false])
                                .max_height(want_h)
                                .show_rows(ui, ROW_H_ICON, self.cached_want_idxs.len(), |ui, range| {
                                    let Some(list) = list_ref else { return };
                                    for row_i in range {
                                        let Some(&raw_idx) = self.cached_want_idxs.get(row_i) else { continue };
                                        let Some(it) = list.get(raw_idx) else { continue };
                                        let is_fav = is_pkg_fav_cached(&it.asset_package, fav_pkgs);
                                        let fk = Self::queue_item_icon(icon_job_tx, cooked_gen, cooked_dir_str, gpu_icons, pending_icons, it, None, 40);
                                        let tid = gpu_icons.get(&fk).map(|t| t.id());
                                        let hb = if is_body_now {
                                            Some((body_hitbox_for_item(&it.product, &it.asset_package).label(), if is_fav { LEMON } else { TEXT_MUTED }))
                                        } else if is_fav {
                                            Some(("Pinned", LEMON))
                                        } else {
                                            None
                                        };
                                        let label = picker_label(list, raw_idx);
                                        let (clicked, _, rclicked) = minimal_row_full(ui, sel_w == row_i, ROW_H_ICON, tid, 26.0, &label, hb);
                                        if clicked {
                                            new_want = Some(row_i);
                                        }
                                        if rclicked {
                                            rclick_pin = Some((it.asset_package.clone(), it.product.clone()));
                                        }
                                    }
                                });
                        }
                    });

                    cols[1].horizontal(|hui| {
                        hui.label(RichText::new("Item You Own").font(font_md()).color(TEXT_PRIMARY));
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(RichText::new(format!("{}", self.cached_have_idxs.len())).font(font_xs()).color(TEXT_MUTED));
                        });
                    });
                    cols[1].add_space(4.0);
                    cols[1].allocate_ui_with_layout(Vec2::new(cols[1].available_width(), CTRL_H + 2.0), Layout::left_to_right(Align::Center), |sui| {
                        search_line(sui, &mut self.have_search, "Search item you own...");
                    });
                    cols[1].add_space(6.0);
                    let ah1 = cols[1].available_height().max(180.0);
                    let have_h = (ah1 - 16.0).max(140.0);
                    list_frame().show(&mut cols[1], |ui| {
                        if self.cached_have_idxs.is_empty() {
                            ui.set_min_size(Vec2::new(ui.available_width(), have_h));
                            if empty_picker(ui, have_h, hitbox_active || self.cosmetic_swapped_only || !self.have_search.is_empty()) {
                                clear_all_filters = true;
                            }
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("min_have_scroll")
                                .auto_shrink([false, false])
                                .max_height(have_h)
                                .show_rows(ui, ROW_H_ICON, self.cached_have_idxs.len(), |ui, range| {
                                    let Some(list) = list_ref else { return };
                                    for row_i in range {
                                        let Some(&raw_idx) = self.cached_have_idxs.get(row_i) else { continue };
                                        let Some(it) = list.get(raw_idx) else { continue };
                                        let is_fav = is_pkg_fav_cached(&it.asset_package, fav_pkgs);
                                        let swapped = is_pkg_swapped_cached(&it.asset_package, active_swaps, bak_set);
                                        let fk = Self::queue_item_icon(icon_job_tx, cooked_gen, cooked_dir_str, gpu_icons, pending_icons, it, None, 40);
                                        let tid = gpu_icons.get(&fk).map(|t| t.id());
                                        let tag = if swapped {
                                            Some(("Swapped", MINT))
                                        } else if is_body_now {
                                            Some((body_hitbox_for_item(&it.product, &it.asset_package).label(), if is_fav { LEMON } else { TEXT_MUTED }))
                                        } else if is_fav {
                                            Some(("Pinned", LEMON))
                                        } else {
                                            None
                                        };
                                        let label = picker_label(list, raw_idx);
                                        let (clicked, _, rclicked) = minimal_row_full(ui, sel_h == row_i, ROW_H_ICON, tid, 26.0, &label, tag);
                                        if clicked {
                                            new_have = Some(row_i);
                                        }
                                        if rclicked {
                                            rclick_pin = Some((it.asset_package.clone(), it.product.clone()));
                                        }
                                    }
                                });
                        }
                    });
                });
            });

            if clear_all_filters {
                self.want_search.clear();
                self.have_search.clear();
                self.body_hitbox_filter = None;
                self.cosmetic_swapped_only = false;
                self.sync_cosmetic_caches();
            }
            if let Some(w) = new_want {
                if self.selected_want_idx != w {
                    self.selected_want_idx = w;
                    self.second_channel_idx = 0;
                }
            }
            if let Some(h) = new_have {
                self.selected_have_idx = h;
            }
            if let Some((pkg, prod)) = rclick_pin {
                self.toggle_favorite_pkg(&pkg, &prod);
            }
        });
    }

}
