//! Modal dialogs: Quick Reset, User-Confirmed GitHub Updater, and Interactive Image Cropper.

use crate::*;

impl RLSwapperGui {
    // ── Quick Reset Modal ────────────────────────────────────────────────────
    pub(crate) fn render_reset_modal(&mut self, ctx: &egui::Context) {
        let scrim_clicked = paint_modal_scrim(ctx, "min_reset_scrim");
        let mut open = self.show_reset_modal && !scrim_clicked;
        let mut restore_k: Option<(String, String)> = None;
        let mut trigger_all = false;
        let mut trigger_reapply_all = false;
        let max_w = (ctx.screen_rect().width() - 32.0).min(500.0).max(360.0);
        let max_h = (ctx.screen_rect().height() - 48.0).min(340.0).max(240.0);
        egui::Window::new("Active Changes")
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fade_out(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_ACTIVE))
                    .rounding(Rounding::ZERO)
                    .shadow(egui::Shadow::NONE)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .fixed_size(Vec2::new(max_w, max_h))
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("Restore individual changes or reset everything back to default.")
                            .font(font_sm())
                            .color(TEXT_MUTED),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                let disk_baks = self.health_report.as_ref().map(|r| r.bak_filenames.as_slice()).unwrap_or(&[]);
                let extra_ini_bak = (self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini"))
                    || (self.gfx_has_backup && !self.state.active_swaps.contains_key("tasystemsettings.ini"));
                let list_h = (max_h - 122.0).max(110.0);
                if self.state.active_swaps.is_empty() && disk_baks.is_empty() && !extra_ini_bak {
                    paint_empty_preview(ui, Vec2::new(ui.available_width(), list_h), "No Active Changes", "All game files are original");
                } else {
                    let mut sorted_swaps: Vec<&ActiveSwapRecord> = self.state.active_swaps.values().collect();
                    sorted_swaps.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.target_desc.cmp(&b.target_desc)));
                    list_frame().show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("min_reset_modal_list")
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .show(ui, |ui| {
                                for rec in &sorted_swaps {
                                    let desc = format!("{} -> {}", rec.donor_desc, rec.target_desc);
                                    let kind_lbl = match rec.kind.as_str() {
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
                                    };
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, kind_lbl, TEXT_SECONDARY, false);
                                        let w = (ui.available_width() - 86.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, ROW_H_COMPACT), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(
                                                egui::Label::new(RichText::new(&desc).font(font_md()).color(TEXT_PRIMARY))
                                                    .truncate()
                                                    .selectable(false),
                                            )
                                            .on_hover_text(&desc);
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            let can_restore = !self.is_busy
                                                && !self.rl_restarting
                                                && (!self.rl_running || matches!(rec.kind.as_str(), "CONTROLS" | "GRAPHICS" | "WORKSHOP"));
                                            let resp = rui.add_enabled(can_restore, pill_button("Restore", CORAL));
                                            if !can_restore && self.rl_running {
                                                resp.clone().on_disabled_hover_text("Close Rocket League first");
                                            }
                                            if resp.clicked() {
                                                restore_k = Some((rec.target_pkg.clone(), rec.target_desc.clone()));
                                            }
                                        });
                                    });
                                }
                                if self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini") {
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, "Controls", TEXT_MUTED, false);
                                        let w = (ui.available_width() - 86.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, ROW_H_COMPACT), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(egui::Label::new(RichText::new("Controls Settings").font(font_md()).color(TEXT_SECONDARY)).truncate().selectable(false));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if rui.add_enabled(!self.is_busy && !self.rl_restarting, pill_button("Restore", CORAL)).clicked() {
                                                restore_k = Some(("TAInput.ini".into(), "Controls Settings".into()));
                                            }
                                        });
                                    });
                                }
                                if self.gfx_has_backup && !self.state.active_swaps.contains_key("tasystemsettings.ini") {
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, "Graphics", TEXT_MUTED, false);
                                        let w = (ui.available_width() - 86.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, ROW_H_COMPACT), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(egui::Label::new(RichText::new("Graphics Settings").font(font_md()).color(TEXT_SECONDARY)).truncate().selectable(false));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if rui.add_enabled(!self.is_busy && !self.rl_restarting, pill_button("Restore", CORAL)).clicked() {
                                                restore_k = Some(("TASystemSettings.ini".into(), "Graphics Settings".into()));
                                            }
                                        });
                                    });
                                }
                                for pkg in disk_baks {
                                    if with_ascii_lower(pkg, |low| !self.state.active_swaps.contains_key(low)) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(2.0);
                                            status_badge(ui, "File", TEXT_MUTED, false);
                                            let w = (ui.available_width() - 86.0).max(80.0);
                                            ui.allocate_ui_with_layout(Vec2::new(w, ROW_H_COMPACT), Layout::left_to_right(Align::Center), |lui| {
                                                lui.add(
                                                    egui::Label::new(RichText::new(pkg).font(font_md()).color(TEXT_SECONDARY))
                                                        .truncate()
                                                        .selectable(false),
                                                )
                                                .on_hover_text(pkg);
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                                let can = !self.is_busy && !self.rl_running && !self.rl_restarting;
                                                let resp = rui.add_enabled(can, pill_button("Restore", CORAL));
                                                if !can && self.rl_running {
                                                    resp.clone().on_disabled_hover_text("Close Rocket League first");
                                                }
                                                if resp.clicked() {
                                                    restore_k = Some((pkg.clone(), pkg.clone()));
                                                }
                                            });
                                        });
                                    }
                                }
                            });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|hui| {
                        let can_reapply = !self.is_busy && !self.rl_running && !self.rl_restarting && self.has_active_loadout();
                        if primary_cta_btn(
                            hui,
                            can_reapply,
                            "Re-Apply All",
                            132.0,
                            Some(if self.rl_running {
                                "Close Rocket League first"
                            } else {
                                "No active swaps to re-apply"
                            }),
                        ) {
                            trigger_reapply_all = true;
                        }
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            let can_wipe = !self.is_busy && !self.rl_running && !self.rl_restarting;
                            if confirm_danger_button(
                                rui,
                                "reset_modal_restore_all",
                                can_wipe,
                                "Restore Everything",
                                "Confirm Restore All",
                                CTA_H,
                                if self.rl_running {
                                    Some("Close Rocket League first")
                                } else {
                                    None
                                },
                            ) {
                                trigger_all = true;
                            }
                        });
                    });
                }
            });
        self.show_reset_modal = open;
        if let Some((pkg, lbl)) = restore_k {
            self.restore_target_pkg(&pkg, &lbl);
        }
        if trigger_reapply_all {
            self.show_reset_modal = false;
            self.reapply_all_active_swaps();
        }
        if trigger_all {
            self.show_reset_modal = false;
            self.reset_all_swaps();
        }
    }

    // ── User-Confirmed GitHub Update Modal ───────────────────────────────────
    pub(crate) fn render_update_modal(&mut self, ctx: &egui::Context) {
        let Some(info) = self.update_available.clone() else {
            self.show_update_modal = false;
            return;
        };

        let scrim_clicked = paint_modal_scrim(ctx, "min_update_scrim") && !self.update_downloading;
        let mut open = self.show_update_modal && !scrim_clicked;
        let mut do_install = false;
        let mut do_open_gh = false;
        let mut do_later = false;

        let win_w = (ctx.screen_rect().width() - 32.0).min(520.0).max(360.0);
        let max_win_h = (ctx.screen_rect().height() - 48.0).min(380.0).max(260.0);
        egui::Window::new("Update Available")
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fade_out(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_ACTIVE))
                    .rounding(Rounding::ZERO)
                    .shadow(egui::Shadow::NONE)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .min_width(win_w)
            .max_width(win_w)
            .show(ctx, |ui| {
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new(format!("v{} -> {}", CURRENT_APP_VERSION, info.tag_name))
                            .font(font_lg())
                            .color(MINT),
                    );
                    if let Some(sz) = info.asset_size {
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(
                                RichText::new(format!("{:.1} MB", sz as f64 / 1_048_576.0))
                                    .font(font_sm())
                                    .color(TEXT_MUTED),
                            );
                        });
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&info.release_name)
                        .font(font_md())
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(8.0);

                let notes_txt = if info.notes.is_empty() {
                    "View full release notes on GitHub.".to_string()
                } else {
                    info.notes.clone()
                };
                let extra_h = if self.update_downloading { 42.0 } else if self.update_error.is_some() { 36.0 } else { 0.0 };
                let notes_h = (max_win_h - 148.0 - extra_h).clamp(96.0, 200.0);
                list_frame().show(ui, |lui| {
                    egui::ScrollArea::vertical()
                        .id_salt("update_notes_scroll")
                        .auto_shrink([false, false])
                        .max_height(notes_h)
                        .show(lui, |sui| {
                            sui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                            sui.label(
                                RichText::new(notes_txt)
                                    .font(font_sm())
                                    .color(TEXT_SECONDARY),
                            );
                        });
                });

                ui.add_space(8.0);
                if self.update_downloading {
                    let (dl, tot) = self.update_dl_progress.unwrap_or((0, info.asset_size));
                    let (frac, lbl) = match tot {
                        Some(t) if t > 0 => {
                            let f = (dl as f32 / t as f32).clamp(0.0, 1.0);
                            (
                                Some(f),
                                format!(
                                    "Downloading {:.1} / {:.1} MB ({:.0}%)",
                                    dl as f64 / 1_048_576.0,
                                    t as f64 / 1_048_576.0,
                                    f * 100.0
                                ),
                            )
                        }
                        _ => (None, format!("Downloading {:.1} MB...", dl as f64 / 1_048_576.0)),
                    };
                    ui.label(RichText::new(lbl).font(font_sm()).color(MINT));
                    let (track, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
                    ui.painter().rect_filled(track, Rounding::ZERO, BG_CARD);
                    ui.painter().rect_stroke(track, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
                    if let Some(f) = frac {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(track.min, Vec2::new(track.width() * f, track.height())),
                            Rounding::ZERO,
                            WHITE_CTA_BG,
                        );
                    } else {
                        let t = (ctx.input(|i| i.time) * 0.85) as f32;
                        let cyc = t - t.floor();
                        let pos = if cyc < 0.5 { cyc * 2.0 } else { (1.0 - cyc) * 2.0 };
                        let seg_w = (track.width() * 0.25).clamp(28.0, 110.0);
                        let x0 = track.left() + pos * (track.width() - seg_w).max(0.0);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(egui::pos2(x0, track.top()), Vec2::new(seg_w, track.height())),
                            Rounding::ZERO,
                            WHITE_CTA_BG,
                        );
                        ctx.request_repaint_after(Duration::from_millis(33));
                    }
                } else if let Some(ref err) = self.update_error {
                    ui.add(
                        egui::Label::new(RichText::new(err).font(font_sm()).color(CORAL))
                            .wrap(),
                    );
                }

                ui.add_space(8.0);
                ui.horizontal(|hui| {
                    if hui.add(header_button("View on GitHub", TEXT_SECONDARY)).clicked() {
                        do_open_gh = true;
                    }
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let has_dl = info.download_url.is_some();
                        let cta = if self.update_downloading {
                            "Downloading..."
                        } else if has_dl {
                            "Install & Restart"
                        } else {
                            "Open Release"
                        };
                        if white_cta_button(rui, !self.update_downloading && !self.is_busy, cta, 142.0) {
                            if has_dl {
                                do_install = true;
                            } else {
                                do_open_gh = true;
                            }
                        }
                        if rui.add_enabled(!self.update_downloading, header_button("Later", TEXT_SECONDARY)).clicked() {
                            do_later = true;
                        }
                    });
                });
            });

        self.show_update_modal = (open && !do_later) || self.update_downloading;
        if do_open_gh {
            let _ = open_url_safely(&info.html_url);
        }
        if do_install {
            self.trigger_update_download(ctx);
        }
    }

    pub(crate) fn render_image_crop_modal(&mut self, ctx: &egui::Context) {
        let _ = paint_modal_scrim(ctx, "min_crop_scrim");

        let Some(ref mut modal) = self.crop_modal else { return };
        let mut open = true;
        let mut cancelled = false;
        let mut apply_cut: Option<(CropTarget, RgbaImage, String, Option<PathBuf>)> = None;

        let title = match modal.target {
            CropTarget::Pfp => "Crop Profile Picture (1:1)",
            CropTarget::Banner => "Crop Player Banner (21:5)",
            CropTarget::Flag => "Crop Antenna Flag (10:7)",
            CropTarget::LoadingScreen => "Crop Loading Screen (16:9)",
        };
        let aspect = modal.target.aspect();
        let win_w = (ctx.screen_rect().width() - 32.0).min(580.0).max(460.0);
        let stage_h = (ctx.screen_rect().height() - 210.0).clamp(210.0, 300.0);

        egui::Window::new(title)
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fade_out(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_ACTIVE))
                    .rounding(Rounding::ZERO)
                    .shadow(egui::Shadow::NONE)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .min_width(win_w)
            .max_width(win_w)
            .show(ctx, |ui| {
                let kb_busy_before = ctx.wants_keyboard_input();
                let (sw, sh) = modal.source_img.dimensions();
                let (rx, ry, rw, rh) = compute_crop_rect(sw, sh, aspect, modal.zoom, modal.pan_x, modal.pan_y);
                let (out_w, out_h) = modal.target.output_dims(rw);

                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new("Drag to move · Scroll to zoom")
                            .font(font_sm())
                            .color(TEXT_MUTED),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(
                            RichText::new(format!("{}x{} -> {}x{}", rw, rh, out_w, out_h))
                                .font(font_sm())
                                .color(TEXT_SECONDARY),
                        );
                    });
                });
                ui.add_space(6.0);

                // Interactive crop canvas stage aligned flush with header & footer edges
                let stage_sz = Vec2::new(ui.available_width(), stage_h);
                let (stage_rect, stage_resp) = ui.allocate_exact_size(stage_sz, Sense::click_and_drag());
                let painter = ui.painter_at(stage_rect);
                painter.rect_filled(stage_rect, Rounding::ZERO, BG_WELL);
                painter.rect_stroke(stage_rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));

                let inner = stage_rect.shrink(8.0);
                let scale = (inner.width() / sw.max(1) as f32).min(inner.height() / sh.max(1) as f32);
                let dw = (sw as f32 * scale).max(1.0);
                let dh = (sh as f32 * scale).max(1.0);
                let disp_rect = egui::Rect::from_center_size(inner.center(), Vec2::new(dw, dh));

                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(modal.preview_tex.id(), disp_rect, uv, Color32::WHITE);

                let cw_d = (rw as f32 / sw.max(1) as f32) * dw;
                let ch_d = (rh as f32 / sh.max(1) as f32) * dh;
                let cl = disp_rect.left() + (rx as f32 / sw.max(1) as f32) * dw;
                let ct = disp_rect.top() + (ry as f32 / sh.max(1) as f32) * dh;
                let crop_rect = egui::Rect::from_min_size(egui::pos2(cl, ct), Vec2::new(cw_d, ch_d));

                // Interactive drag & wheel zoom
                let slack_x_disp = (dw - cw_d).max(0.0);
                let slack_y_disp = (dh - ch_d).max(0.0);
                if stage_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    let delta = stage_resp.drag_delta();
                    if slack_x_disp > 1.0 {
                        modal.pan_x = (modal.pan_x + 2.0 * delta.x / slack_x_disp).clamp(-1.0, 1.0);
                    }
                    if slack_y_disp > 1.0 {
                        modal.pan_y = (modal.pan_y + 2.0 * delta.y / slack_y_disp).clamp(-1.0, 1.0);
                    }
                } else if stage_resp.hovered() {
                    if slack_x_disp > 1.0 || slack_y_disp > 1.0 {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll.abs() > 0.1 {
                        modal.zoom = (modal.zoom + scroll * 0.004).clamp(1.0, 6.0);
                    }
                }

                // Dim outside crop area with 4 scrim rects around crop_rect
                let mask_col = Color32::from_rgba_unmultiplied(0, 0, 0, 175);
                if crop_rect.top() > disp_rect.top() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(disp_rect.min, egui::pos2(disp_rect.right(), crop_rect.top())),
                        Rounding::ZERO,
                        mask_col,
                    );
                }
                if crop_rect.bottom() < disp_rect.bottom() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(disp_rect.left(), crop_rect.bottom()), disp_rect.max),
                        Rounding::ZERO,
                        mask_col,
                    );
                }
                if crop_rect.left() > disp_rect.left() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(disp_rect.left(), crop_rect.top()), egui::pos2(crop_rect.left(), crop_rect.bottom())),
                        Rounding::ZERO,
                        mask_col,
                    );
                }
                if crop_rect.right() < disp_rect.right() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(crop_rect.right(), crop_rect.top()), egui::pos2(disp_rect.right(), crop_rect.bottom())),
                        Rounding::ZERO,
                        mask_col,
                    );
                }

                // Rule-of-thirds & target-specific Rocket League safe-zone overlay
                let grid_st = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42));
                for f in [1.0 / 3.0, 2.0 / 3.0] {
                    let gx = crop_rect.left() + crop_rect.width() * f;
                    let gy = crop_rect.top() + crop_rect.height() * f;
                    painter.line_segment([egui::pos2(gx, crop_rect.top()), egui::pos2(gx, crop_rect.bottom())], grid_st);
                    painter.line_segment([egui::pos2(crop_rect.left(), gy), egui::pos2(crop_rect.right(), gy)], grid_st);
                }
                let guide_legend: Option<(&str, Color32)> = match modal.target {
                    CropTarget::Pfp => {
                        let safe_sz = Vec2::splat(crop_rect.width().min(crop_rect.height()) * 0.65);
                        let safe_r = egui::Rect::from_center_size(crop_rect.center(), safe_sz);
                        painter.rect_stroke(safe_r, Rounding::ZERO, Stroke::new(1.0_f32, with_alpha(MINT, 145)));
                        Some(("Green box: visible area inside avatar border", MINT))
                    }
                    CropTarget::Banner => {
                        let av_w = crop_rect.width() * (92.0 / 420.0);
                        let av_r = egui::Rect::from_min_max(
                            crop_rect.min,
                            egui::pos2(crop_rect.left() + av_w, crop_rect.bottom()),
                        );
                        painter.rect_filled(av_r, Rounding::ZERO, with_alpha(CORAL, 42));
                        painter.line_segment(
                            [egui::pos2(av_r.right(), crop_rect.top()), egui::pos2(av_r.right(), crop_rect.bottom())],
                            Stroke::new(1.0_f32, with_alpha(CORAL, 165)),
                        );
                        Some(("Red zone: covered by your avatar in-game", CORAL))
                    }
                    CropTarget::Flag => {
                        painter.line_segment(
                            [egui::pos2(crop_rect.left() + 2.0, crop_rect.top()), egui::pos2(crop_rect.left() + 2.0, crop_rect.bottom())],
                            Stroke::new(3.0_f32, with_alpha(MINT, 190)),
                        );
                        Some(("Green edge: attaches to the antenna pole", MINT))
                    }
                    CropTarget::LoadingScreen => None,
                };
                painter.rect_stroke(crop_rect, Rounding::ZERO, Stroke::new(1.5_f32, WHITE_CTA_BG));

                if let Some((leg, lcol)) = guide_legend {
                    ui.add_space(4.0);
                    ui.horizontal(|lui| {
                        paint_dot(lui, lcol, 2.5);
                        lui.label(RichText::new(leg).font(font_xs()).color(TEXT_MUTED));
                    });
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Zoom").font(font_sm()).color(TEXT_MUTED));
                    ui.add(egui::Slider::new(&mut modal.zoom, 1.0..=6.0).show_value(false).custom_formatter(|v, _| format!("{:.1}x", v)));
                    ui.label(RichText::new(format!("{:.1}x", modal.zoom)).font(font_sm()).color(TEXT_SECONDARY));
                    ui.add_space(6.0);
                    if ui.add(header_button("Reset", TEXT_SECONDARY)).clicked() {
                        modal.zoom = 1.0;
                        modal.pan_x = 0.0;
                        modal.pan_y = 0.0;
                    }
                    if ui.add(header_button("Stretch", TEXT_MUTED)).on_hover_text("Use entire uncropped image (stretches to fit target ratio)").clicked() {
                        let (fw, fh) = modal.target.output_dims(sw.min(sh));
                        let stretched = imageops::resize(&modal.source_img, fw, fh, FilterType::Lanczos3);
                        apply_cut = Some((modal.target, stretched, modal.filename.clone(), modal.source_path.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let enter_apply = !kb_busy_before
                            && ctx.memory(|m| m.focused().is_none())
                            && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                        if white_cta_button(rui, true, "Apply Crop", 104.0) || enter_apply {
                            let cut = crop_and_resize_rgba(
                                &modal.source_img,
                                aspect,
                                modal.zoom,
                                modal.pan_x,
                                modal.pan_y,
                                out_w,
                                out_h,
                            );
                            apply_cut = Some((modal.target, cut, modal.filename.clone(), modal.source_path.clone()));
                        }
                        if rui.add(header_button("Cancel", CORAL)).clicked() {
                            apply_cut = None;
                            cancelled = true;
                        }
                    });
                });
            });

        open &= !cancelled;
        if let Some((tgt, img, fname, sp)) = apply_cut {
            self.apply_crop_result(tgt, img, fname, sp);
            self.crop_modal = None;
        } else if !open {
            self.crop_modal = None;
        }
    }

    pub(crate) fn render_audio_trim_modal(&mut self, ctx: &egui::Context) {
        let _ = paint_modal_scrim(ctx, "min_audio_trim_scrim");

        let preview_key = "__audio_trim_preview__";
        let is_preview_playing = self.audio_player.playing_key.as_deref() == Some(preview_key);
        let preview_elapsed_secs = if is_preview_playing {
            self.audio_player
                .started_at
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0)
        } else {
            0.0
        };
        if is_preview_playing {
            ctx.request_repaint();
        }

        let Some(ref mut modal) = self.audio_trim_modal else {
            return;
        };
        let mut open = true;
        let mut cancelled = false;
        let mut toggle_preview = false;
        let mut stop_preview_now = false;
        let mut apply_payload: Option<(DecodedPcmAudio, CustomAudioEditParams, String, PathBuf)> = None;

        let raw_dur = modal.raw_pcm.duration_secs.max(0.005);
        let min_cut_len = (raw_dur * 0.01).clamp(0.005, 0.05).min(raw_dur * 0.5);
        modal.edits.trim_start_secs = modal.edits.trim_start_secs.clamp(0.0, (raw_dur - min_cut_len).max(0.0));
        if modal.edits.trim_end_secs <= modal.edits.trim_start_secs || modal.edits.trim_end_secs > raw_dur {
            modal.edits.trim_end_secs = raw_dur;
        } else {
            modal.edits.trim_end_secs = modal
                .edits
                .trim_end_secs
                .clamp((modal.edits.trim_start_secs + min_cut_len).min(raw_dur), raw_dur);
        }

        let win_w = (ctx.screen_rect().width() - 32.0).min(620.0).max(480.0);
        egui::Window::new("Trim Audio")
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fade_out(false)
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_ACTIVE))
                    .rounding(Rounding::ZERO)
                    .shadow(egui::Shadow::NONE)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .min_width(win_w)
            .max_width(win_w)
            .show(ctx, |ui| {
                let kb_busy_before = ctx.wants_keyboard_input();
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new("Drag handles to trim · Drag selection to move")
                            .font(font_xs())
                            .color(TEXT_MUTED),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.add(
                            egui::Label::new(
                                RichText::new(format!("{} ({})", modal.label, format_duration_short(raw_dur)))
                                    .font(font_xs())
                                    .color(TEXT_SECONDARY),
                            )
                            .truncate(),
                        );
                    });
                });
                ui.add_space(6.0);

                // Interactive dual-handle audio timeline aligned flush with modal edges
                let stage_sz = Vec2::new(ui.available_width(), 144.0);
                let (stage_rect, stage_resp) = ui.allocate_exact_size(stage_sz, Sense::click_and_drag());
                let painter = ui.painter_at(stage_rect);
                painter.rect_filled(stage_rect, Rounding::ZERO, BG_WELL);
                painter.rect_stroke(stage_rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));

                let track = egui::Rect::from_min_max(
                    egui::pos2(stage_rect.left() + 14.0, stage_rect.top() + 14.0),
                    egui::pos2(stage_rect.right() - 14.0, stage_rect.bottom() - 24.0),
                );
                let sec_to_x = |s: f32| -> f32 { track.left() + (s / raw_dur).clamp(0.0, 1.0) * track.width() };
                let x_to_sec = |x: f32| -> f32 { ((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0) * raw_dur };

                let x_in_cur = sec_to_x(modal.edits.trim_start_secs);
                let x_out_cur = sec_to_x(modal.edits.trim_end_secs);

                let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
                let handle_hit_r = 13.0_f32;
                let pick_hit = |px: f32| -> AudioTrimDrag {
                    let dl = (px - x_in_cur).abs();
                    let dr = (px - x_out_cur).abs();
                    if dl <= handle_hit_r && dr <= handle_hit_r {
                        if dl <= dr {
                            AudioTrimDrag::LeftHandle
                        } else {
                            AudioTrimDrag::RightHandle
                        }
                    } else if dl <= handle_hit_r {
                        AudioTrimDrag::LeftHandle
                    } else if dr <= handle_hit_r {
                        AudioTrimDrag::RightHandle
                    } else if px > x_in_cur && px < x_out_cur {
                        AudioTrimDrag::RangeWindow
                    } else if px < x_in_cur {
                        AudioTrimDrag::LeftHandle
                    } else {
                        AudioTrimDrag::RightHandle
                    }
                };

                if stage_resp.hovered() && modal.drag == AudioTrimDrag::None {
                    if let Some(pos) = pointer_pos {
                        if stage_rect.contains(pos) {
                            let dl = (pos.x - x_in_cur).abs();
                            let dr = (pos.x - x_out_cur).abs();
                            if dl <= handle_hit_r || dr <= handle_hit_r {
                                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            } else if pos.x > x_in_cur && pos.x < x_out_cur {
                                ctx.set_cursor_icon(egui::CursorIcon::Grab);
                            }
                        }
                    }
                }

                if stage_resp.drag_started() || (stage_resp.clicked() && modal.drag == AudioTrimDrag::None) {
                    if let Some(pos) = pointer_pos {
                        let mode = pick_hit(pos.x);
                        modal.drag = mode;
                        let s = x_to_sec(pos.x);
                        match mode {
                            AudioTrimDrag::RangeWindow => {
                                modal.drag_grab_offset_secs = s - modal.edits.trim_start_secs;
                            }
                            AudioTrimDrag::LeftHandle => {
                                let new_s = s.clamp(0.0, (modal.edits.trim_end_secs - min_cut_len).max(0.0));
                                if (new_s - modal.edits.trim_start_secs).abs() > 0.002 {
                                    modal.edits.trim_start_secs = new_s;
                                    stop_preview_now = true;
                                }
                            }
                            AudioTrimDrag::RightHandle => {
                                let new_e = s.clamp((modal.edits.trim_start_secs + min_cut_len).min(raw_dur), raw_dur);
                                if (new_e - modal.edits.trim_end_secs).abs() > 0.002 {
                                    modal.edits.trim_end_secs = new_e;
                                    stop_preview_now = true;
                                }
                            }
                            AudioTrimDrag::None => {}
                        }
                    }
                }

                if stage_resp.dragged() {
                    if let Some(pos) = pointer_pos {
                        let s = x_to_sec(pos.x);
                        match modal.drag {
                            AudioTrimDrag::LeftHandle => {
                                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                modal.edits.trim_start_secs = s.clamp(0.0, (modal.edits.trim_end_secs - min_cut_len).max(0.0));
                                stop_preview_now = true;
                            }
                            AudioTrimDrag::RightHandle => {
                                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                modal.edits.trim_end_secs = s.clamp((modal.edits.trim_start_secs + min_cut_len).min(raw_dur), raw_dur);
                                stop_preview_now = true;
                            }
                            AudioTrimDrag::RangeWindow => {
                                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                let span = (modal.edits.trim_end_secs - modal.edits.trim_start_secs).max(min_cut_len);
                                let new_s = (s - modal.drag_grab_offset_secs).clamp(0.0, (raw_dur - span).max(0.0));
                                modal.edits.trim_start_secs = new_s;
                                modal.edits.trim_end_secs = (new_s + span).min(raw_dur);
                                stop_preview_now = true;
                            }
                            AudioTrimDrag::None => {}
                        }
                    }
                }
                if stage_resp.drag_stopped() || !stage_resp.dragged() {
                    modal.drag = AudioTrimDrag::None;
                }

                let max_fade = ((modal.edits.trim_end_secs - modal.edits.trim_start_secs).max(0.0)).min(2.0);
                modal.edits.fade_out_secs = modal.edits.fade_out_secs.clamp(0.0, max_fade);

                let x_in = sec_to_x(modal.edits.trim_start_secs);
                let x_out = sec_to_x(modal.edits.trim_end_secs);

                // Waveform center axis + peaks
                let mid_y = track.center().y;
                painter.line_segment(
                    [egui::pos2(track.left(), mid_y), egui::pos2(track.right(), mid_y)],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
                );
                let n_bins = modal.peaks.len().max(1);
                let step = track.width() / n_bins as f32;
                let bar_w = (step * 0.66).clamp(1.5, 4.0);
                let gain_mul = 10.0_f32.powf(modal.edits.gain_db.clamp(-18.0, 12.0) / 20.0);
                let half_max_h = track.height() * 0.44;
                for (bi, &pk) in modal.peaks.iter().enumerate() {
                    let bx = track.left() + (bi as f32 + 0.5) * step;
                    let inside = bx >= x_in && bx <= x_out;
                    let scaled = if inside { (pk * gain_mul).clamp(0.04, 1.0) } else { pk };
                    let hh = (scaled * half_max_h).max(2.0);
                    let bar_r = egui::Rect::from_center_size(egui::pos2(bx, mid_y), Vec2::new(bar_w, hh * 2.0));
                    let col = if inside {
                        MINT
                    } else {
                        with_alpha(TEXT_MUTED, 95)
                    };
                    painter.rect_filled(bar_r, Rounding::ZERO, col);
                }

                // Dim scrim over trimmed-out left & right tails
                let scrim_col = Color32::from_rgba_unmultiplied(0, 0, 0, 148);
                if x_in > track.left() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(track.min, egui::pos2(x_in, track.bottom())),
                        Rounding::ZERO,
                        scrim_col,
                    );
                }
                if x_out < track.right() {
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(x_out, track.top()), track.max),
                        Rounding::ZERO,
                        scrim_col,
                    );
                }

                // Selected region highlight rails (video-editor trim bracket)
                let sel_rect = egui::Rect::from_min_max(egui::pos2(x_in, track.top()), egui::pos2(x_out, track.bottom()));
                painter.rect_filled(sel_rect, Rounding::ZERO, with_alpha(MINT, 16));
                painter.line_segment(
                    [egui::pos2(x_in, track.top()), egui::pos2(x_out, track.top())],
                    Stroke::new(2.5_f32, MINT),
                );
                painter.line_segment(
                    [egui::pos2(x_in, track.bottom()), egui::pos2(x_out, track.bottom())],
                    Stroke::new(2.5_f32, MINT),
                );

                // Left (Start) and Right (End) draggable vertical slide handles
                for (hx, is_left) in [(x_in, true), (x_out, false)] {
                    let active = (is_left && modal.drag == AudioTrimDrag::LeftHandle)
                        || (!is_left && modal.drag == AudioTrimDrag::RightHandle);
                    let hov = pointer_pos.map_or(false, |p| stage_rect.contains(p) && (p.x - hx).abs() <= handle_hit_r);
                    let h_rect = egui::Rect::from_min_max(
                        egui::pos2(hx - 6.0, track.top() - 4.0),
                        egui::pos2(hx + 6.0, track.bottom() + 4.0),
                    );
                    let h_fill = if active || hov { WHITE_CTA_BG } else { MINT };
                    painter.rect_filled(h_rect, Rounding::ZERO, h_fill);
                    painter.rect_stroke(h_rect, Rounding::ZERO, Stroke::new(1.0_f32, Color32::BLACK));
                    for gx in [-2.0_f32, 0.0, 2.0] {
                        painter.line_segment(
                            [egui::pos2(hx + gx, h_rect.center().y - 11.0), egui::pos2(hx + gx, h_rect.center().y + 11.0)],
                            Stroke::new(1.0_f32, BG_CARD),
                        );
                    }
                }

                // Live animated playhead
                if is_preview_playing {
                    let play_s = (modal.edits.trim_start_secs + preview_elapsed_secs).min(modal.edits.trim_end_secs);
                    let px = sec_to_x(play_s);
                    painter.line_segment(
                        [egui::pos2(px, track.top() - 3.0), egui::pos2(px, track.bottom() + 3.0)],
                        Stroke::new(2.0_f32, WHITE_CTA_BG),
                    );
                }

                // Bottom time ruler ticks (5 marks)
                let ruler_y = stage_rect.bottom() - 12.0;
                for i in 0..=4 {
                    let f = i as f32 / 4.0;
                    let tx = track.left() + f * track.width();
                    let ts = f * raw_dur;
                    let align = if i == 0 {
                        egui::Align2::LEFT_CENTER
                    } else if i == 4 {
                        egui::Align2::RIGHT_CENTER
                    } else {
                        egui::Align2::CENTER_CENTER
                    };
                    painter.text(
                        egui::pos2(tx, ruler_y),
                        align,
                        format!("{:.2}s", ts),
                        font_xs(),
                        TEXT_MUTED,
                    );
                }

                ui.add_space(8.0);

                // Timecode summary + Preview button
                let sel_dur = (modal.edits.trim_end_secs - modal.edits.trim_start_secs).max(0.0);
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new(format!("Start {:.2}s", modal.edits.trim_start_secs))
                            .font(font_sm())
                            .color(TEXT_SECONDARY),
                    );
                    hui.add_space(10.0);
                    hui.label(
                        RichText::new(format!("End {:.2}s", modal.edits.trim_end_secs))
                            .font(font_sm())
                            .color(TEXT_SECONDARY),
                    );
                    hui.add_space(10.0);
                    hui.label(
                        RichText::new(format!("Length {:.2}s", sel_dur))
                            .font(font_md())
                            .color(MINT),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let space_play = !kb_busy_before && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space));
                        if rui
                            .add(pill_button(
                                if is_preview_playing { "Stop (Space)" } else { "Preview (Space)" },
                                if is_preview_playing { CORAL } else { MINT },
                            ))
                            .clicked()
                            || space_play
                        {
                            toggle_preview = true;
                        }
                    });
                });

                ui.add_space(8.0);

                // Compact Volume + Fade Out controls
                ui.horizontal(|hui| {
                    hui.label(RichText::new("Volume").font(font_sm()).color(TEXT_MUTED));
                    if hui
                        .add(
                            egui::Slider::new(&mut modal.edits.gain_db, -18.0..=12.0)
                                .suffix(" dB")
                                .fixed_decimals(1),
                        )
                        .changed()
                    {
                        stop_preview_now = true;
                    }
                    hui.add_space(14.0);
                    hui.label(RichText::new("Fade Out").font(font_sm()).color(TEXT_MUTED));
                    if hui
                        .add(
                            egui::Slider::new(&mut modal.edits.fade_out_secs, 0.0..=max_fade)
                                .suffix("s")
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        stop_preview_now = true;
                    }
                });

                ui.add_space(10.0);

                // Footer CTA bar
                ui.horizontal(|ui| {
                    if ui.add(header_button("Reset", TEXT_SECONDARY)).clicked() {
                        modal.edits = CustomAudioEditParams {
                            trim_start_secs: 0.0,
                            trim_end_secs: raw_dur,
                            gain_db: 0.0,
                            fade_out_secs: 0.0,
                        };
                        stop_preview_now = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let enter_apply = !kb_busy_before
                            && ctx.memory(|m| m.focused().is_none())
                            && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                        if white_cta_button(rui, true, "Apply Trim", 104.0) || enter_apply {
                            apply_payload = Some((
                                modal.raw_pcm.clone(),
                                modal.edits,
                                modal.label.clone(),
                                modal.source_path.clone(),
                            ));
                        }
                        if rui.add(header_button("Cancel", CORAL)).clicked() {
                            apply_payload = None;
                            cancelled = true;
                        }
                    });
                });
            });

        open &= !cancelled;
        if stop_preview_now && !toggle_preview && is_preview_playing {
            self.stop_audio_preview();
        }
        if toggle_preview && open && apply_payload.is_none() {
            if is_preview_playing {
                self.stop_audio_preview();
            } else if let Some((dur, wav)) = self.audio_trim_modal.as_ref().map(|m| {
                let proc_pcm = process_pcm_with_edits(&m.raw_pcm, &m.edits);
                (proc_pcm.duration_secs, build_playable_stereo_wav(&proc_pcm))
            }) {
                self.stop_audio_preview();
                if let Err(e) = self.audio_player.play_wav(preview_key.to_string(), wav, dur) {
                    self.status_is_error = true;
                    self.status_text = e;
                }
            }
        }

        if let Some((raw_pcm, edits, lbl, sp)) = apply_payload {
            self.stop_audio_preview();
            let proc_pcm = process_pcm_with_edits(&raw_pcm, &edits);
            let dur = proc_pcm.duration_secs;
            self.audio_custom_path = Some(sp);
            self.audio_custom_label = lbl.clone();
            self.audio_custom_pcm = Some(raw_pcm);
            self.audio_custom_edits = edits;
            self.audio_custom_duration = dur;
            self.audio_custom_wav = Some(build_playable_stereo_wav(&proc_pcm));
            self.audio_trim_modal = None;
            self.status_is_error = false;
            self.status_text = format!(
                "Cut applied to '{}' ({} -> {})",
                lbl,
                format_duration_short(edits.trim_start_secs),
                format_duration_short(edits.trim_end_secs)
            );
        } else if !open {
            self.stop_audio_preview();
            self.audio_trim_modal = None;
        }
    }
}

