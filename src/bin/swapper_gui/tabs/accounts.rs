//! Epic Games Launcher (`com.epicgames.eglv2`) Account Switcher tab.

use crate::*;

impl RLSwapperGui {
    pub(crate) fn refresh_epic_accounts(&mut self) {
        self.epic_accounts_dirty = false;
        let tx = self.tx.clone();
        let ctx_opt = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let detected = is_eglv2_detected();
            let active = get_active_account();
            let profiles = load_profiles();
            let _ = tx.send(WorkerEvent::EpicAccountsLoaded {
                detected,
                active,
                profiles,
            });
            if let Some(c) = ctx_opt {
                c.request_repaint();
            }
        });
    }

    fn spawn_epic_account_op<F>(&mut self, busy_label: &str, f: F)
    where
        F: FnOnce() -> Result<String, String> + Send + 'static,
    {
        if self.is_busy {
            return;
        }
        self.is_busy = true;
        self.op_progress = None;
        self.status_is_error = false;
        self.status_text = busy_label.to_string();
        let tx = self.tx.clone();
        let ctx_opt = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
                Err("Epic account operation panicked unexpectedly".to_string())
            });
            let _ = tx.send(WorkerEvent::EpicAccountOpDone(res));
            if let Some(c) = ctx_opt {
                c.request_repaint();
            }
        });
    }

    pub(crate) fn render_epic_accounts_tab(&mut self, ui: &mut egui::Ui) {
        if self.snap_state.is_none() && self.epic_accounts_dirty {
            self.refresh_epic_accounts();
        }

        // Header bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Epic Accounts")
                    .font(font_xl())
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.add_space(6.0);
            let n = self.epic_profiles.len();
            ui.label(
                RichText::new(format!("{} saved", n))
                    .font(font_sm())
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if rui
                    .add_enabled(!self.is_busy, header_button("Refresh", TEXT_SECONDARY))
                    .clicked()
                {
                    self.refresh_epic_accounts();
                    self.status_is_error = false;
                    self.status_text = "Refreshed Epic Games Launcher accounts".into();
                }
                if rui.add(header_button("Open Folder", TEXT_SECONDARY)).clicked() {
                    let dir = accounts_root_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
            });
        });
        ui.add_space(10.0);

        let active_already_saved = self.epic_active_account.as_ref().is_some_and(|a| {
            self.epic_profiles.iter().any(|prof| {
                (!a.email.is_empty()
                    && !prof.email.is_empty()
                    && a.email.eq_ignore_ascii_case(&prof.email))
                    || (!a.display_name.is_empty()
                        && a.display_name.eq_ignore_ascii_case(&prof.display_name))
            })
        });

        // Currently signed-in account card
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (dot_col, status_tag) = if self.epic_active_account.is_some() {
                    (MINT, "Signed In")
                } else if self.epic_eglv2_detected {
                    (LEMON, "Signed Out")
                } else {
                    (CORAL, "Launcher Not Found")
                };
                paint_dot(ui, dot_col, 3.0);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(status_tag)
                        .font(font_xs())
                        .color(dot_col)
                        .strong(),
                );
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let left_w = (ui.available_width() - 255.0).max(140.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 40.0),
                    Layout::top_down(Align::LEFT),
                    |vui| {
                        vui.spacing_mut().item_spacing.y = 2.0;
                        if let Some(ref active) = self.epic_active_account {
                            let name = if active.display_name.is_empty() {
                                active.email.as_str()
                            } else {
                                active.display_name.as_str()
                            };
                            vui.add(
                                egui::Label::new(
                                    RichText::new(name)
                                        .font(font_xl())
                                        .color(TEXT_PRIMARY)
                                        .strong(),
                                )
                                .truncate(),
                            );
                            if !active.email.is_empty() && active.email != name {
                                vui.add(
                                    egui::Label::new(
                                        RichText::new(&active.email)
                                            .font(font_sm())
                                            .color(TEXT_SECONDARY),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&active.email);
                            }
                        } else if self.epic_eglv2_detected {
                            vui.add(
                                egui::Label::new(
                                    RichText::new("No active Epic account")
                                        .font(font_lg())
                                        .color(TEXT_SECONDARY),
                                )
                                .truncate(),
                            );
                            vui.add(
                                egui::Label::new(
                                    RichText::new("Sign into Epic Games Launcher, then save it here.")
                                        .font(font_xs())
                                        .color(TEXT_MUTED),
                                )
                                .truncate(),
                            );
                        } else {
                            vui.add(
                                egui::Label::new(
                                    RichText::new("Epic Games Launcher not found")
                                        .font(font_lg())
                                        .color(CORAL),
                                )
                                .truncate(),
                            );
                            let path_str = epic_launcher_exe_path().display().to_string();
                            vui.add(
                                egui::Label::new(
                                    RichText::new(&path_str).font(font_xs()).color(TEXT_MUTED),
                                )
                                .truncate(),
                            )
                            .on_hover_text(path_str);
                        }
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let can_save = !self.is_busy && self.epic_active_account.is_some();
                    let can_add = !self.is_busy && self.epic_eglv2_detected;
                    let save_tip = if self.is_busy {
                        Some("Waiting for the current task to finish")
                    } else {
                        Some("Sign into Epic Games Launcher first")
                    };
                    let add_tip = "Closes Epic, clears the current session, and opens the login screen";

                    if active_already_saved {
                        if primary_cta_btn(
                            rui,
                            can_add,
                            "Add Account",
                            112.0,
                            Some("Epic Games Launcher was not detected"),
                        ) {
                            self.spawn_epic_account_op(
                                "Signing out of Epic Games Launcher...",
                                sign_out_and_add_new,
                            );
                        }
                        if rui
                            .add_enabled(can_save, header_button("Update Saved", TEXT_SECONDARY))
                            .on_hover_text("Refresh the saved login token for this account")
                            .clicked()
                        {
                            self.spawn_epic_account_op(
                                "Updating active Epic Games Launcher account...",
                                || {
                                    save_current_account().map(|saved| {
                                        format!("Updated Epic account '{}'", saved.display_name)
                                    })
                                },
                            );
                        }
                    } else {
                        if primary_cta_btn(rui, can_save, "Save Current", 118.0, save_tip) {
                            self.spawn_epic_account_op(
                                "Saving active Epic Games Launcher account...",
                                || {
                                    save_current_account().map(|saved| {
                                        format!("Saved Epic account '{}'", saved.display_name)
                                    })
                                },
                            );
                        }
                        if rui
                            .add_enabled(can_add, header_button("Add Account", TEXT_PRIMARY))
                            .on_hover_text(add_tip)
                            .on_disabled_hover_text("Epic Games Launcher was not detected")
                            .clicked()
                        {
                            self.spawn_epic_account_op(
                                "Signing out of Epic Games Launcher...",
                                sign_out_and_add_new,
                            );
                        }
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Saved accounts list
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Saved Accounts")
                        .font(font_md())
                        .color(TEXT_PRIMARY)
                        .strong(),
                );
                if !self.epic_profiles.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.label(
                            RichText::new("Double-click a row or click Switch")
                                .font(font_xs())
                                .color(TEXT_MUTED),
                        );
                    });
                }
            });
            ui.add_space(6.0);

            let profiles = self.epic_profiles.clone();
            let active = self.epic_active_account.clone();
            let mut switch_target: Option<EpicAccountProfile> = None;
            let mut delete_target: Option<EpicAccountProfile> = None;

            let list_h = (ui.available_height() - 46.0).max(160.0);
            list_frame().show(ui, |lui| {
                if profiles.is_empty() {
                    lui.allocate_ui_with_layout(
                        Vec2::new(lui.available_width(), list_h.min(180.0)),
                        Layout::top_down(Align::Center),
                        |cui| {
                            cui.add_space(46.0);
                            cui.label(
                                RichText::new("No Saved Accounts")
                                    .font(font_md())
                                    .color(TEXT_SECONDARY),
                            );
                            cui.add_space(4.0);
                            cui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Click Save Current to store your active account, then use Add Account to sign into another.",
                                    )
                                    .font(font_xs())
                                    .color(TEXT_MUTED),
                                )
                                .wrap(),
                            );
                        },
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("epic_accounts_scroll")
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .show(lui, |sui| {
                            sui.spacing_mut().item_spacing.y = 4.0;
                            for (idx, prof) in profiles.iter().enumerate() {
                                let is_active = active.as_ref().is_some_and(|a| {
                                    (!a.email.is_empty()
                                        && !prof.email.is_empty()
                                        && a.email.eq_ignore_ascii_case(&prof.email))
                                        || (!a.display_name.is_empty()
                                            && a.display_name
                                                .eq_ignore_ascii_case(&prof.display_name))
                                });
                                let stroke_col = if is_active { MINT } else { BORDER_SUBTLE };
                                let fill_col = if is_active { BG_SELECTED } else { BG_CARD };

                                let row_resp = egui::Frame::none()
                                    .fill(fill_col)
                                    .stroke(Stroke::NONE)
                                    .rounding(Rounding::ZERO)
                                    .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                                    .show(sui, |rui| {
                                        rui.set_min_width(rui.available_width());
                                        rui.horizontal(|hui| {
                                            // Keep badge_resp and bounded info_resp strictly separate from right-aligned
                                            // action buttons so Switch / Relaunch / Delete / Confirm never lose input.
                                            let initial = prof
                                                .display_name
                                                .chars()
                                                .next()
                                                .unwrap_or('E')
                                                .to_ascii_uppercase()
                                                .to_string();
                                            let (badge_rect, badge_resp) = hui.allocate_exact_size(
                                                Vec2::splat(30.0),
                                                Sense::click(),
                                            );
                                            if !self.is_busy && badge_resp.double_clicked() {
                                                switch_target = Some(prof.clone());
                                            }
                                            hui.painter().rect_filled(
                                                badge_rect,
                                                Rounding::ZERO,
                                                if is_active {
                                                    with_alpha(MINT, 24)
                                                } else {
                                                    BG_WELL
                                                },
                                            );
                                            hui.painter().rect_stroke(
                                                badge_rect,
                                                Rounding::ZERO,
                                                Stroke::new(1.0_f32, stroke_col),
                                            );
                                            hui.painter().text(
                                                badge_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                initial,
                                                font_lg(),
                                                if is_active { MINT } else { TEXT_PRIMARY },
                                            );

                                            hui.add_space(6.0);
                                            let confirming = self.epic_confirm_delete.as_ref()
                                                == Some(&prof.folder_path);
                                            let act_reserve = if confirming { 205.0 } else { 175.0 };
                                            let info_w = (hui.available_width() - act_reserve).max(90.0);
                                            let info_resp = hui
                                                .allocate_ui_with_layout(
                                                    Vec2::new(info_w, 34.0),
                                                    Layout::top_down(Align::LEFT),
                                                    |vui| {
                                                        vui.spacing_mut().item_spacing.y = 2.0;
                                                        vui.horizontal(|top| {
                                                            top.add(
                                                                egui::Label::new(
                                                                    RichText::new(&prof.display_name)
                                                                        .font(font_md())
                                                                        .color(TEXT_PRIMARY)
                                                                        .strong(),
                                                                )
                                                                .truncate()
                                                                .selectable(false),
                                                            );
                                                            if is_active {
                                                                status_badge(top, "Active", MINT, true);
                                                            }
                                                        });
                                                        let meta_line = if !prof.email.is_empty()
                                                            && !prof.saved_at_label.is_empty()
                                                        {
                                                            format!(
                                                                "{} · Saved {}",
                                                                prof.email, prof.saved_at_label
                                                            )
                                                        } else if !prof.email.is_empty() {
                                                            prof.email.clone()
                                                        } else if !prof.saved_at_label.is_empty() {
                                                            format!("Saved {}", prof.saved_at_label)
                                                        } else {
                                                            prof.folder_name.clone()
                                                        };
                                                        vui.add(
                                                            egui::Label::new(
                                                                RichText::new(&meta_line)
                                                                    .font(font_xs())
                                                                    .color(TEXT_MUTED),
                                                            )
                                                            .truncate()
                                                            .selectable(false),
                                                        )
                                                        .on_hover_text(meta_line);
                                                    },
                                                )
                                                .response;
                                            if !self.is_busy
                                                && info_resp
                                                    .interact(Sense::click())
                                                    .double_clicked()
                                            {
                                                switch_target = Some(prof.clone());
                                            }

                                            hui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |act| {
                                                    if confirming {
                                                        if act
                                                            .add_enabled(
                                                                !self.is_busy,
                                                                danger_button("Confirm Delete", CTRL_H),
                                                            )
                                                            .clicked()
                                                        {
                                                            delete_target = Some(prof.clone());
                                                            self.epic_confirm_delete = None;
                                                        }
                                                        if act
                                                            .add(pill_button("Cancel", TEXT_SECONDARY))
                                                            .clicked()
                                                        {
                                                            self.epic_confirm_delete = None;
                                                        }
                                                    } else {
                                                        if act
                                                            .add_enabled(
                                                                !self.is_busy,
                                                                danger_button("Delete", CTRL_H),
                                                            )
                                                            .clicked()
                                                        {
                                                            self.epic_confirm_delete =
                                                                Some(prof.folder_path.clone());
                                                        }
                                                        act.add_space(4.0);
                                                        let btn_lbl = if is_active {
                                                            "Relaunch"
                                                        } else {
                                                            "Switch"
                                                        };
                                                        let btn_col = if is_active {
                                                            TEXT_SECONDARY
                                                        } else {
                                                            MINT
                                                        };
                                                        if act
                                                            .add_enabled(
                                                                !self.is_busy,
                                                                pill_button(btn_lbl, btn_col),
                                                            )
                                                            .clicked()
                                                        {
                                                            switch_target = Some(prof.clone());
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    })
                                    .response;

                                if is_active {
                                    let bar = egui::Rect::from_min_size(
                                        row_resp.rect.min,
                                        Vec2::new(2.0, row_resp.rect.height()),
                                    );
                                    sui.painter().rect_filled(bar, Rounding::ZERO, MINT);
                                }
                                if idx + 1 < profiles.len() {
                                    let y = row_resp.rect.bottom();
                                    sui.painter().line_segment(
                                        [
                                            egui::pos2(row_resp.rect.left(), y),
                                            egui::pos2(row_resp.rect.right(), y),
                                        ],
                                        Stroke::new(1.0_f32, BORDER_SUBTLE),
                                    );
                                }
                            }
                        });
                }
            });

            if let Some(prof) = delete_target {
                let label = format!("Deleting saved Epic profile '{}'...", prof.display_name);
                self.spawn_epic_account_op(&label, move || delete_profile(&prof));
            } else if let Some(prof) = switch_target {
                let label = format!("Switching Epic Games Launcher to {}...", prof.display_name);
                self.spawn_epic_account_op(&label, move || switch_to_profile(&prof));
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new("Saved accounts are encrypted locally for your Windows user.")
                    .font(font_xs())
                    .color(TEXT_MUTED),
            );
        });
    }
}
