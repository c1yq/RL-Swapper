//! Modal dialogs: Quick Reset, User-Confirmed GitHub Updater, and Interactive Image Cropper.

use crate::*;

impl RLSwapperGui {
    // ── Quick Reset Modal ────────────────────────────────────────────────────
    pub(crate) fn render_reset_modal(&mut self, ctx: &egui::Context) {
        let mut scrim_clicked = false;
        egui::Area::new(egui::Id::new("min_reset_scrim"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    scrim_clicked = true;
                }
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 185));
            });

        let mut open = self.show_reset_modal && !scrim_clicked;
        let mut restore_k: Option<(String, String)> = None;
        let mut trigger_all = false;
        let mut trigger_reapply_all = false;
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
            .fixed_size(Vec2::new(480.0, 320.0))
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("Restore individual items or reset everything back to original (Esc closes).")
                            .font(FontId::monospace(10.7))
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
                if self.state.active_swaps.is_empty() && disk_baks.is_empty() && !extra_ini_bak {
                    paint_empty_preview(ui, Vec2::new(ui.available_width(), 190.0), "No Active Changes", "Everything is original");
                } else {
                    let mut sorted_swaps: Vec<&ActiveSwapRecord> = self.state.active_swaps.values().collect();
                    sorted_swaps.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.target_desc.cmp(&b.target_desc)));
                    list_frame().show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("min_reset_modal_list")
                            .auto_shrink([false, false])
                            .max_height(176.0)
                            .show(ui, |ui| {
                                for rec in &sorted_swaps {
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, &rec.kind, TEXT_SECONDARY, false);
                                        let w = (ui.available_width() - 94.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(
                                                egui::Label::new(RichText::new(format!("{} -> {}", rec.donor_desc, rec.target_desc)).color(TEXT_PRIMARY))
                                                    .truncate()
                                                    .selectable(false),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            let can_restore = !self.is_busy
                                                && !self.rl_restarting
                                                && (!self.rl_running || matches!(rec.kind.as_str(), "CONTROLS" | "GRAPHICS" | "WORKSHOP"));
                                            if rui.add_enabled(can_restore, pill_button("Restore", CORAL)).clicked() {
                                                restore_k = Some((rec.target_pkg.clone(), rec.target_desc.clone()));
                                            }
                                        });
                                    });
                                }
                                if self.inp_has_backup && !self.state.active_swaps.contains_key("tainput.ini") {
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, "CONTROLS", TEXT_MUTED, false);
                                        let w = (ui.available_width() - 94.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(egui::Label::new(RichText::new("TAInput.ini backup").color(TEXT_SECONDARY)).truncate().selectable(false));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if rui.add_enabled(!self.is_busy && !self.rl_restarting, pill_button("Restore", CORAL)).clicked() {
                                                restore_k = Some(("TAInput.ini".into(), "Controls (TAInput.ini)".into()));
                                            }
                                        });
                                    });
                                }
                                if self.gfx_has_backup && !self.state.active_swaps.contains_key("tasystemsettings.ini") {
                                    ui.horizontal(|ui| {
                                        ui.add_space(2.0);
                                        status_badge(ui, "GRAPHICS", TEXT_MUTED, false);
                                        let w = (ui.available_width() - 94.0).max(80.0);
                                        ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                            lui.add(egui::Label::new(RichText::new("TASystemSettings.ini backup").color(TEXT_SECONDARY)).truncate().selectable(false));
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                            if rui.add_enabled(!self.is_busy && !self.rl_restarting, pill_button("Restore", CORAL)).clicked() {
                                                restore_k = Some(("TASystemSettings.ini".into(), "Graphics (TASystemSettings.ini)".into()));
                                            }
                                        });
                                    });
                                }
                                for pkg in disk_baks {
                                    if !self.state.active_swaps.contains_key(&pkg.to_lowercase()) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(2.0);
                                            status_badge(ui, "BAK", TEXT_MUTED, false);
                                            let w = (ui.available_width() - 94.0).max(80.0);
                                            ui.allocate_ui_with_layout(Vec2::new(w, 28.0), Layout::left_to_right(Align::Center), |lui| {
                                                lui.add(
                                                    egui::Label::new(RichText::new(pkg).color(TEXT_SECONDARY))
                                                        .truncate()
                                                        .selectable(false),
                                                );
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                                if rui.add_enabled(!self.is_busy && !self.rl_running && !self.rl_restarting, pill_button("Restore", CORAL)).clicked() {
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
                        let gap = 8.0;
                        let half = ((hui.available_width() - gap) * 0.5).max(110.0);
                        if hui
                            .add_enabled(
                                !self.is_busy && !self.rl_running && !self.rl_restarting && self.has_active_loadout(),
                                egui::Button::new(
                                    RichText::new("Re-Apply All Swaps")
                                        .font(FontId::monospace(11.0))
                                        .color(MINT)
                                        .strong(),
                                )
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0_f32, MINT))
                                .rounding(Rounding::ZERO)
                                .min_size(Vec2::new(half, 30.0)),
                            )
                            .on_hover_text("Re-apply all active swaps & studio mods onto current game files (e.g. after a Rocket League update)")
                            .clicked()
                        {
                            trigger_reapply_all = true;
                        }
                        if white_cta_button(hui, !self.is_busy && !self.rl_running && !self.rl_restarting, "Restore Everything", half) {
                            trigger_all = true;
                        }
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
            self.reset_all_swaps();
        }
    }

    // ── User-Confirmed GitHub Update Modal ───────────────────────────────────
    pub(crate) fn render_update_modal(&mut self, ctx: &egui::Context) {
        let Some(info) = self.update_available.clone() else {
            self.show_update_modal = false;
            return;
        };

        let mut scrim_clicked = false;
        egui::Area::new(egui::Id::new("min_update_scrim"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                if ui.allocate_rect(r, Sense::click()).clicked() && !self.update_downloading {
                    scrim_clicked = true;
                }
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 195));
            });

        let mut open = self.show_update_modal && !scrim_clicked;
        let mut do_install = false;
        let mut do_skip = false;
        let mut do_open_gh = false;
        let mut do_later = false;

        egui::Window::new("UPDATE AVAILABLE")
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
            .fixed_size(Vec2::new(500.0, 310.0))
            .show(ctx, |ui| {
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new(format!("v{} -> {}", CURRENT_APP_VERSION, info.tag_name))
                            .font(FontId::monospace(13.0))
                            .color(MINT)
                            .strong(),
                    );
                    if let Some(sz) = info.asset_size {
                        hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                            rui.label(
                                RichText::new(format!("{:.1} MB", sz as f64 / 1_048_576.0))
                                    .font(FontId::monospace(10.5))
                                    .color(TEXT_MUTED),
                            );
                        });
                    }
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&info.release_name)
                        .font(FontId::monospace(11.0))
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(8.0);

                let notes_txt = if info.notes.is_empty() {
                    format!("New release available at {}", GITHUB_RELEASES_URL)
                } else {
                    info.notes.clone()
                };
                list_frame().show(ui, |lui| {
                    egui::ScrollArea::vertical()
                        .id_salt("update_notes_scroll")
                        .auto_shrink([false, false])
                        .max_height(156.0)
                        .show(lui, |sui| {
                            sui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                            sui.label(
                                RichText::new(notes_txt)
                                    .font(FontId::monospace(10.5))
                                    .color(TEXT_SECONDARY),
                            );
                        });
                });

                ui.add_space(8.0);
                if self.update_downloading {
                    let (dl, tot) = self.update_dl_progress.unwrap_or((0, info.asset_size));
                    let frac = match tot {
                        Some(t) if t > 0 => (dl as f32 / t as f32).clamp(0.0, 1.0),
                        _ => 0.35,
                    };
                    let lbl = match tot {
                        Some(t) if t > 0 => format!(
                            "DOWNLOADING: {:.1} / {:.1} MB ({:.0}%)",
                            dl as f64 / 1_048_576.0,
                            t as f64 / 1_048_576.0,
                            frac * 100.0
                        ),
                        _ => format!("DOWNLOADING: {:.1} MB", dl as f64 / 1_048_576.0),
                    };
                    ui.label(RichText::new(lbl).font(FontId::monospace(10.5)).color(MINT));
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .fill(WHITE_CTA_BG)
                            .desired_height(5.0)
                            .rounding(Rounding::ZERO),
                    );
                } else if let Some(ref err) = self.update_error {
                    ui.add(
                        egui::Label::new(RichText::new(err).font(FontId::monospace(10.2)).color(CORAL))
                            .wrap(),
                    );
                }

                ui.add_space(8.0);
                ui.horizontal(|hui| {
                    if hui.add_enabled(!self.update_downloading, pill_button("SKIP", TEXT_MUTED)).clicked() {
                        do_skip = true;
                    }
                    if hui.add(pill_button("GITHUB", TEXT_SECONDARY)).clicked() {
                        do_open_gh = true;
                    }
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let has_dl = info.download_url.is_some();
                        let cta = if self.update_downloading {
                            "DOWNLOADING..."
                        } else if has_dl {
                            "INSTALL & RESTART"
                        } else {
                            "OPEN RELEASE"
                        };
                        if white_cta_button(rui, !self.update_downloading && !self.is_busy, cta, 152.0) {
                            if has_dl {
                                do_install = true;
                            } else {
                                do_open_gh = true;
                            }
                        }
                        if rui.add_enabled(!self.update_downloading, pill_button("LATER", TEXT_SECONDARY)).clicked() {
                            do_later = true;
                        }
                    });
                });
            });

        self.show_update_modal = (open && !do_later) || self.update_downloading;
        if do_open_gh {
            let _ = open_url_safely(&info.html_url);
        }
        if do_skip {
            self.state.skipped_update_tag = Some(info.tag_name);
            self.save_state();
            self.show_update_modal = false;
        }
        if do_install {
            self.trigger_update_download(ctx);
        }
    }

    pub(crate) fn render_image_crop_modal(&mut self, ctx: &egui::Context) {
        let mut scrim_clicked = false;
        egui::Area::new(egui::Id::new("min_crop_scrim"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    scrim_clicked = true;
                }
                ui.painter().rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 195));
            });

        let Some(ref mut modal) = self.crop_modal else { return };
        let mut open = !scrim_clicked;
        let mut cancelled = false;
        let mut apply_cut: Option<(CropTarget, RgbaImage, String, Option<PathBuf>)> = None;

        let title = match modal.target {
            CropTarget::Pfp => "Cut Profile Picture (1:1)",
            CropTarget::Banner => "Cut Player Banner (21:5)",
            CropTarget::Flag => "Cut Antenna Flag (10:7)",
            CropTarget::LoadingScreen => "Cut Loading Screen (16:9)",
            CropTarget::Splash => "Cut Startup Splash (512x512)",
        };
        let aspect = modal.target.aspect();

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
            .fixed_size(Vec2::new(580.0, 448.0))
            .show(ctx, |ui| {
                let kb_busy_before = ctx.wants_keyboard_input();
                let (sw, sh) = modal.source_img.dimensions();
                let (rx, ry, rw, rh) = compute_crop_rect(sw, sh, aspect, modal.zoom, modal.pan_x, modal.pan_y);
                let (out_w, out_h) = modal.target.output_dims(rw);

                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new("DRAG TO MOVE | SCROLL TO ZOOM")
                            .font(FontId::monospace(10.5))
                            .color(TEXT_MUTED),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(
                            RichText::new(format!("{}x{} -> {}x{}", rw, rh, out_w, out_h))
                                .font(FontId::monospace(10.5))
                                .color(TEXT_SECONDARY),
                        );
                    });
                });
                ui.add_space(6.0);

                // Interactive crop canvas stage
                let stage_sz = Vec2::new(548.0, 300.0);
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
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.1 {
                        modal.zoom = (modal.zoom + scroll * 0.0025).clamp(1.0, 6.0);
                    }
                }

                // Dim outside cut area with 4 scrim rects around crop_rect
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
                match modal.target {
                    CropTarget::Pfp => {
                        let safe_sz = Vec2::splat(crop_rect.width().min(crop_rect.height()) * 0.65);
                        let safe_r = egui::Rect::from_center_size(crop_rect.center(), safe_sz);
                        painter.rect_stroke(safe_r, Rounding::ZERO, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(112, 243, 152, 130)));
                    }
                    CropTarget::Banner => {
                        let av_w = crop_rect.width() * (92.0 / 420.0);
                        let av_r = egui::Rect::from_min_max(
                            crop_rect.min,
                            egui::pos2(crop_rect.left() + av_w, crop_rect.bottom()),
                        );
                        painter.rect_filled(av_r, Rounding::ZERO, Color32::from_rgba_unmultiplied(242, 104, 104, 42));
                        painter.line_segment(
                            [egui::pos2(av_r.right(), crop_rect.top()), egui::pos2(av_r.right(), crop_rect.bottom())],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(242, 104, 104, 155)),
                        );
                    }
                    CropTarget::Flag => {
                        // Left edge attaches to the antenna pole
                        painter.line_segment(
                            [egui::pos2(crop_rect.left() + 2.0, crop_rect.top()), egui::pos2(crop_rect.left() + 2.0, crop_rect.bottom())],
                            Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(112, 243, 152, 185)),
                        );
                    }
                    CropTarget::LoadingScreen | CropTarget::Splash => {}
                }
                painter.rect_stroke(crop_rect, Rounding::ZERO, Stroke::new(1.5_f32, WHITE_CTA_BG));

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Zoom").font(FontId::monospace(10.7)).color(TEXT_MUTED));
                    ui.add(egui::Slider::new(&mut modal.zoom, 1.0..=6.0).show_value(false).custom_formatter(|v, _| format!("{:.1}×", v)));
                    ui.label(RichText::new(format!("{:.1}×", modal.zoom)).font(FontId::monospace(11.0)).color(TEXT_SECONDARY));
                    ui.add_space(6.0);
                    if ui.add(pill_button("Reset", TEXT_SECONDARY)).clicked() {
                        modal.zoom = 1.0;
                        modal.pan_x = 0.0;
                        modal.pan_y = 0.0;
                    }
                    if ui.add(pill_button("Fit Full", TEXT_MUTED)).on_hover_text("Use entire uncropped image (stretches to target ratio)").clicked() {
                        let (fw, fh) = modal.target.output_dims(sw.min(sh));
                        let stretched = imageops::resize(&modal.source_img, fw, fh, FilterType::Lanczos3);
                        apply_cut = Some((modal.target, stretched, modal.filename.clone(), modal.source_path.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let enter_apply = !kb_busy_before && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                        if white_cta_button(rui, true, "Apply Cut", 104.0) || enter_apply {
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
                        if rui.add(pill_button("Cancel", CORAL)).clicked() {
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
        let mut scrim_clicked = false;
        egui::Area::new(egui::Id::new("min_audio_trim_scrim"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let r = ctx.screen_rect();
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    scrim_clicked = true;
                }
                ui.painter()
                    .rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 195));
            });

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
        let mut open = !scrim_clicked;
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

        egui::Window::new("Cut Audio")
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
            .fixed_size(Vec2::new(620.0, 344.0))
            .show(ctx, |ui| {
                let kb_busy_before = ctx.wants_keyboard_input();
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new("SLIDE LEFT / RIGHT HANDLES TO CUT  ·  DRAG CENTER TO MOVE")
                            .font(FontId::monospace(10.0))
                            .color(TEXT_MUTED),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.add(
                            egui::Label::new(
                                RichText::new(format!("{}  ({})", modal.label, format_duration_short(raw_dur)))
                                    .font(FontId::monospace(10.2))
                                    .color(TEXT_SECONDARY),
                            )
                            .truncate(),
                        );
                    });
                });
                ui.add_space(6.0);

                // Interactive dual-handle video-style audio timeline
                let stage_sz = Vec2::new(592.0, 144.0);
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
                        Color32::from_rgba_unmultiplied(120, 130, 145, 85)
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
                painter.rect_filled(sel_rect, Rounding::ZERO, Color32::from_rgba_unmultiplied(112, 243, 152, 16));
                painter.line_segment(
                    [egui::pos2(x_in, track.top()), egui::pos2(x_out, track.top())],
                    Stroke::new(2.5_f32, MINT),
                );
                painter.line_segment(
                    [egui::pos2(x_in, track.bottom()), egui::pos2(x_out, track.bottom())],
                    Stroke::new(2.5_f32, MINT),
                );

                // Left (IN) and Right (OUT) draggable vertical slide handles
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
                            Stroke::new(1.0_f32, Color32::from_rgb(12, 16, 14)),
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
                        FontId::monospace(9.2),
                        TEXT_MUTED,
                    );
                }

                ui.add_space(8.0);

                // Timecode summary + Preview Cut button
                let sel_dur = (modal.edits.trim_end_secs - modal.edits.trim_start_secs).max(0.0);
                ui.horizontal(|hui| {
                    hui.label(
                        RichText::new(format!("IN {:.2}s", modal.edits.trim_start_secs))
                            .font(FontId::monospace(10.8))
                            .color(TEXT_SECONDARY),
                    );
                    hui.add_space(10.0);
                    hui.label(
                        RichText::new(format!("OUT {:.2}s", modal.edits.trim_end_secs))
                            .font(FontId::monospace(10.8))
                            .color(TEXT_SECONDARY),
                    );
                    hui.add_space(10.0);
                    hui.label(
                        RichText::new(format!("CUT {:.2}s", sel_dur))
                            .font(FontId::monospace(11.0))
                            .color(MINT)
                            .strong(),
                    );
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let space_play = !kb_busy_before && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space));
                        if rui
                            .add(pill_button(
                                if is_preview_playing { "■ Stop" } else { "▶ Preview Cut" },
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
                    hui.label(RichText::new("Volume").font(FontId::monospace(10.2)).color(TEXT_MUTED));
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
                    hui.label(RichText::new("Fade Out").font(FontId::monospace(10.2)).color(TEXT_MUTED));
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
                    if ui.add(pill_button("Reset", TEXT_SECONDARY)).clicked() {
                        modal.edits = CustomAudioEditParams {
                            trim_start_secs: 0.0,
                            trim_end_secs: raw_dur,
                            gain_db: 0.0,
                            fade_out_secs: 0.0,
                        };
                        stop_preview_now = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        let enter_apply = !kb_busy_before && !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                        if white_cta_button(rui, true, "Apply Cut", 104.0) || enter_apply {
                            apply_payload = Some((
                                modal.raw_pcm.clone(),
                                modal.edits,
                                modal.label.clone(),
                                modal.source_path.clone(),
                            ));
                        }
                        if rui.add(pill_button("Cancel", CORAL)).clicked() {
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

