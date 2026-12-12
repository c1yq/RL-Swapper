//! Epic Games Launcher v2 (`com.epicgames.eglv2`) Account Switcher tab.

use crate::*;

impl RLSwapperGui {
    pub(crate) fn refresh_epic_accounts(&mut self) {
        self.epic_eglv2_detected = is_eglv2_detected();
        self.epic_active_account = get_active_account();
        self.epic_profiles = load_profiles();
        self.epic_accounts_dirty = false;
        if let Some(ref pend) = self.epic_confirm_delete {
            if !self.epic_profiles.iter().any(|p| &p.folder_path == pend) {
                self.epic_confirm_delete = None;
            }
        }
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
        if self.epic_accounts_dirty {
            self.refresh_epic_accounts();
        }

        // Header bar
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("EPIC ACCOUNTS")
                    .font(FontId::monospace(16.0))
                    .color(TEXT_PRIMARY)
                    .strong(),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("{} SAVED · EGLv2", self.epic_profiles.len()))
                    .font(FontId::monospace(9.4))
                    .color(TEXT_MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                if rui
                    .add_enabled(!self.is_busy, pill_button("Refresh", TEXT_SECONDARY))
                    .clicked()
                {
                    self.refresh_epic_accounts();
                    self.status_is_error = false;
                    self.status_text = "Refreshed Epic Games Launcher accounts".into();
                }
                if rui.add(pill_button("Folder", TEXT_SECONDARY)).clicked() {
                    let dir = accounts_root_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
            });
        });
        ui.add_space(10.0);

        // Currently signed-in account card
        surface_frame().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (dot_col, status_tag) = if self.epic_active_account.is_some() {
                    (MINT, "SIGNED IN")
                } else if self.epic_eglv2_detected {
                    (LEMON, "SIGNED OUT")
                } else {
                    (CORAL, "NOT DETECTED")
                };
                paint_dot(ui, dot_col, 3.5);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(status_tag)
                        .font(FontId::monospace(9.5))
                        .color(dot_col)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("ACTIVE EPIC GAMES LAUNCHER SESSION")
                        .font(FontId::monospace(9.5))
                        .color(TEXT_MUTED),
                );
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.vertical(|vui| {
                    if let Some(ref active) = self.epic_active_account {
                        let name = if active.display_name.is_empty() {
                            active.email.as_str()
                        } else {
                            active.display_name.as_str()
                        };
                        vui.label(
                            RichText::new(name)
                                .font(FontId::monospace(15.0))
                                .color(TEXT_PRIMARY)
                                .strong(),
                        );
                        if !active.email.is_empty() && active.email != name {
                            vui.label(
                                RichText::new(&active.email)
                                    .font(FontId::monospace(10.5))
                                    .color(TEXT_SECONDARY),
                            );
                        }
                    } else if self.epic_eglv2_detected {
                        vui.label(
                            RichText::new("No active Epic account detected")
                                .font(FontId::monospace(13.0))
                                .color(TEXT_SECONDARY),
                        );
                        vui.label(
                            RichText::new("Sign into the new Epic Games Launcher, then click Save Current.")
                                .font(FontId::monospace(10.0))
                                .color(TEXT_MUTED),
                        );
                    } else {
                        vui.label(
                            RichText::new("New Epic Games Launcher (EGLv2) not found")
                                .font(FontId::monospace(13.0))
                                .color(CORAL),
                        );
                        vui.label(
                            RichText::new(format!("Expected: {}", epic_launcher_exe_path().display()))
                                .font(FontId::monospace(9.6))
                                .color(TEXT_MUTED),
                        );
                    }
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let can_save = !self.is_busy && self.epic_active_account.is_some();
                    if white_cta_button(rui, can_save, "Save Current", 118.0) {
                        match save_current_account() {
                            Ok(saved) => {
                                self.refresh_epic_accounts();
                                self.status_is_error = false;
                                self.status_text =
                                    format!("Saved Epic account '{}'", saved.display_name);
                            }
                            Err(e) => {
                                self.status_is_error = true;
                                self.status_text = e;
                            }
                        }
                    }
                    rui.add_space(6.0);
                    if rui
                        .add_enabled(
                            !self.is_busy && self.epic_eglv2_detected,
                            pill_button("+ Add New Account", MINT),
                        )
                        .on_hover_text(
                            "Closes Epic, clears the active session, and reopens Epic at the login screen",
                        )
                        .clicked()
                    {
                        self.spawn_epic_account_op(
                            "Signing out of Epic Games Launcher...",
                            sign_out_and_add_new,
                        );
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
                    RichText::new("SAVED ACCOUNTS")
                        .font(FontId::monospace(10.5))
                        .color(TEXT_SECONDARY)
                        .strong(),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Double-click or click Switch to restart Epic into that account")
                        .font(FontId::monospace(9.4))
                        .color(TEXT_MUTED),
                );
            });
            ui.add_space(6.0);

            let profiles = self.epic_profiles.clone();
            let active = self.epic_active_account.clone();
            let mut switch_target: Option<EpicAccountProfile> = None;
            let mut delete_target: Option<EpicAccountProfile> = None;

            let list_h = (ui.available_height() - 48.0).clamp(160.0, 460.0);
            list_frame().show(ui, |lui| {
                if profiles.is_empty() {
                    lui.allocate_ui_with_layout(
                        Vec2::new(lui.available_width(), list_h.min(180.0)),
                        Layout::centered_and_justified(egui::Direction::TopDown),
                        |cui| {
                            cui.vertical_centered(|vui| {
                                vui.label(
                                    RichText::new("No saved Epic accounts yet.")
                                        .font(FontId::monospace(12.0))
                                        .color(TEXT_SECONDARY),
                                );
                                vui.add_space(4.0);
                                vui.label(
                                    RichText::new(
                                        "1. Click Save Current to capture your signed-in account.\n\
                                         2. Click + Add New Account to sign into another Epic account, then Save Current again.",
                                    )
                                    .font(FontId::monospace(10.0))
                                    .color(TEXT_MUTED),
                                );
                            });
                        },
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("epic_accounts_scroll")
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .show(lui, |sui| {
                            sui.spacing_mut().item_spacing.y = 6.0;
                            for prof in &profiles {
                                let is_active = active.as_ref().is_some_and(|a| {
                                    (!a.email.is_empty()
                                        && !prof.email.is_empty()
                                        && a.email.eq_ignore_ascii_case(&prof.email))
                                        || (!a.display_name.is_empty()
                                            && a.display_name
                                                .eq_ignore_ascii_case(&prof.display_name))
                                });
                                let stroke_col = if is_active { MINT } else { BORDER_SUBTLE };
                                let fill_col = if is_active {
                                    Color32::from_rgb(10, 20, 16)
                                } else {
                                    BG_SURFACE
                                };

                                egui::Frame::none()
                                    .fill(fill_col)
                                    .stroke(Stroke::new(1.0_f32, stroke_col))
                                    .rounding(Rounding::same(3.0))
                                    .inner_margin(egui::Margin::symmetric(10.0, 8.0))
                                    .show(sui, |rui| {
                                        rui.set_min_width(rui.available_width());
                                        rui.horizontal(|hui| {
                                            // Initial badge + info (double-click to switch without stealing clicks from action buttons)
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
                                                Rounding::same(3.0),
                                                if is_active {
                                                    Color32::from_rgb(18, 42, 32)
                                                } else {
                                                    BG_SURFACE
                                                },
                                            );
                                            hui.painter().rect_stroke(
                                                badge_rect,
                                                Rounding::same(3.0),
                                                Stroke::new(1.0_f32, stroke_col),
                                            );
                                            hui.painter().text(
                                                badge_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                initial,
                                                FontId::monospace(13.0),
                                                if is_active { MINT } else { TEXT_PRIMARY },
                                            );

                                            hui.add_space(6.0);
                                            let info_resp = hui
                                                .vertical(|vui| {
                                                    vui.horizontal(|top| {
                                                        top.label(
                                                            RichText::new(&prof.display_name)
                                                                .font(FontId::monospace(13.0))
                                                                .color(TEXT_PRIMARY)
                                                                .strong(),
                                                        );
                                                        if is_active {
                                                            top.add_space(4.0);
                                                            top.label(
                                                                RichText::new("[ACTIVE]")
                                                                    .font(FontId::monospace(9.5))
                                                                    .color(MINT)
                                                                    .strong(),
                                                            );
                                                        }
                                                    });
                                                    let meta_line = if !prof.email.is_empty()
                                                        && !prof.saved_at_label.is_empty()
                                                    {
                                                        format!(
                                                            "{}  ·  Saved {}",
                                                            prof.email, prof.saved_at_label
                                                        )
                                                    } else if !prof.email.is_empty() {
                                                        prof.email.clone()
                                                    } else if !prof.saved_at_label.is_empty() {
                                                        format!("Saved {}", prof.saved_at_label)
                                                    } else {
                                                        prof.folder_name.clone()
                                                    };
                                                    vui.label(
                                                        RichText::new(meta_line)
                                                            .font(FontId::monospace(9.8))
                                                            .color(TEXT_MUTED),
                                                    );
                                                })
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
                                                    let confirming = self
                                                        .epic_confirm_delete
                                                        .as_ref()
                                                        == Some(&prof.folder_path);
                                                    if confirming {
                                                        if act
                                                            .add_enabled(
                                                                !self.is_busy,
                                                                pill_button("Confirm Delete", CORAL),
                                                            )
                                                            .clicked()
                                                        {
                                                            delete_target = Some(prof.clone());
                                                            self.epic_confirm_delete = None;
                                                        }
                                                        if act
                                                            .add(pill_button(
                                                                "Cancel",
                                                                TEXT_SECONDARY,
                                                            ))
                                                            .clicked()
                                                        {
                                                            self.epic_confirm_delete = None;
                                                        }
                                                    } else {
                                                        if act
                                                            .add_enabled(
                                                                !self.is_busy,
                                                                pill_button("Delete", CORAL),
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
                                    });
                            }
                        });
                }
            });

            if let Some(prof) = delete_target {
                match delete_profile(&prof) {
                    Ok(msg) => {
                        self.refresh_epic_accounts();
                        self.status_is_error = false;
                        self.status_text = msg;
                    }
                    Err(e) => {
                        self.status_is_error = true;
                        self.status_text = e;
                    }
                }
            } else if let Some(prof) = switch_target {
                let label = format!("Switching Epic Games Launcher to {}...", prof.display_name);
                self.spawn_epic_account_op(&label, move || switch_to_profile(&prof));
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Profiles stored DPAPI-encrypted (CurrentUser) in {}",
                    accounts_root_dir().display()
                ))
                .font(FontId::monospace(9.0))
                .color(TEXT_MUTED),
            );
        });
    }
}
