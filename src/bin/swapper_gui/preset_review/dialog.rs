//! The same dialog handles installed presets, imports and the final write report.
use super::*;

enum Action {
    None,
    Close,
    Refresh,
    InspectReset,
    Save,
    Apply,
}

fn cell(ui: &mut egui::Ui, width: f32, text: &str, color: Color32) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).font(font_md()).color(color))
                    .truncate()
                    .selectable(false),
            )
            .on_hover_text(text);
        },
    );
}

fn note(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).font(font_sm()).color(color)).wrap());
}

fn choice_list(ui: &mut egui::Ui, pack: &mut Pack, h: f32) {
    let reset = if pack.clean {
        pack.reset.as_ref().and_then(|r| r.as_ref().ok())
    } else {
        None
    };
    list_frame().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("review_choices")
            .auto_shrink([false, false])
            .max_height(h)
            .show(ui, |ui| {
                if let Some(reset) = reset {
                    note(
                        ui,
                        "Before applying, restore these files and remove verified Workshop extras.",
                        LEMON,
                    );
                    if reset.restore.is_empty() && reset.extras.is_empty() {
                        note(ui, "No active files to reset.", TEXT_SECONDARY);
                    }
                    for name in &reset.restore {
                        note(ui, &format!("Restore   {name}"), TEXT_PRIMARY);
                    }
                    for path in &reset.extras {
                        note(ui, &format!("Remove    {}", path.display()), LEMON);
                    }
                    if reset.kept > 0 {
                        note(
                            ui,
                            &format!("Keep {} older Workshop files without checksums", reset.kept),
                            TEXT_SECONDARY,
                        );
                    }
                    ui.separator();
                }
                if pack.rows.is_empty() {
                    note(ui, "This preset contains no changes.", TEXT_SECONDARY);
                    return;
                }
                let w = ui.available_width();
                let cat = (w * 0.19).min(135.0);
                let col = ((w - cat - 158.0) / 2.0).max(85.0);
                ui.horizontal(|ui| {
                    ui.add_space(26.0);
                    cell(ui, cat, "Category", TEXT_SECONDARY);
                    cell(ui, col, "Current", TEXT_SECONDARY);
                    cell(ui, 15.0, "", TEXT_SECONDARY);
                    cell(ui, col, "In this preset", TEXT_SECONDARY);
                });
                for (index, row) in pack.rows.iter_mut().enumerate() {
                    let problem = row.blocker(reset);
                    let mut selected = pack.clean || row.checked;
                    let enabled = !pack.clean && (problem.is_none() || selected);
                    let expanded = pack.expanded == Some(index);
                    let mut toggle = false;
                    ui.push_id(index, |ui| {
                        egui::Frame::none()
                            .fill(if expanded { BG_SELECTED } else { BG_CARD })
                            .inner_margin(egui::Margin::symmetric(3.0, 3.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let name = format!("{} · {}", row.label, row.proposed);
                                    let check = ui.add_enabled(
                                        enabled,
                                        egui::Checkbox::without_text(&mut selected),
                                    );
                                    check.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::WidgetType::Checkbox,
                                            enabled,
                                            selected,
                                            &name,
                                        )
                                    });
                                    if !pack.clean {
                                        row.checked = selected;
                                    }
                                    let (status, color) = if problem.is_some() {
                                        (if selected { "Blocked" } else { "Skip" }, LEMON)
                                    } else if selected {
                                        ("Apply", MINT)
                                    } else {
                                        ("Keep mine", TEXT_SECONDARY)
                                    };
                                    cell(ui, cat, &row.label, TEXT_PRIMARY);
                                    cell(ui, col, &row.current, TEXT_SECONDARY);
                                    cell(ui, 15.0, "→", color);
                                    cell(ui, col, &row.proposed, TEXT_PRIMARY);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let label = format!(
                                            "{} {}",
                                            status,
                                            if expanded { "−" } else { "+" }
                                        );
                                        toggle = ui
                                            .add(pill_button(&label, color))
                                            .on_hover_text("Show files and setting changes")
                                            .clicked();
                                    });
                                });
                                if let Some(msg) = problem {
                                    note(ui, &msg, LEMON);
                                }
                                if expanded {
                                    for target in &row.targets {
                                        note(ui, &format!("Target · {target}"), TEXT_PRIMARY);
                                    }
                                    for detail in &row.details {
                                        note(ui, detail, TEXT_SECONDARY);
                                    }
                                }
                            });
                    });
                    if toggle {
                        pack.expanded = if expanded { None } else { Some(index) };
                    }
                }
            });
    });
}

fn ready(ui: &mut egui::Ui, pack: &mut Pack, h: f32, guard: Option<&str>) -> Action {
    let mut action = Action::None;
    let imported = pack.source.imported();
    if imported {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Save as").color(TEXT_SECONDARY));
            ui.add(
                egui::TextEdit::singleline(&mut pack.name)
                    .desired_width(238.0)
                    .hint_text("My Preset"),
            );
            if ui
                .add_enabled(
                    !pack.name.trim().is_empty(),
                    pill_button("Save to library", TEXT_PRIMARY),
                )
                .on_hover_text("Save the complete pack without applying it")
                .clicked()
            {
                action = Action::Save;
            }
            ui.label(
                RichText::new("Saves all choices")
                    .font(font_sm())
                    .color(TEXT_SECONDARY),
            );
        });
        if !pack.notice.is_empty() {
            note(ui, &pack.notice, CORAL);
        }
    }
    let old_mode = pack.clean;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut pack.clean, false, "Merge selected");
        ui.selectable_value(&mut pack.clean, true, "Clean Apply");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(pill_button("Refresh", TEXT_SECONDARY))
                .on_hover_text("Check files again and reset choices")
                .clicked()
            {
                action = Action::Refresh;
            }
        });
    });
    if pack.clean != old_mode {
        pack.confirmed = false;
        if pack.clean && pack.reset.is_none() {
            action = Action::InspectReset;
        }
    }
    let extra = if imported { 38.0 } else { 0.0 }
        + if pack.clean { 32.0 } else { 0.0 }
        + if pack.notice.is_empty() { 0.0 } else { 30.0 };
    choice_list(ui, pack, (h - extra - 215.0).max(124.0));
    if pack.clean {
        ui.add_enabled(
            matches!(pack.reset, Some(Ok(_))),
            egui::Checkbox::new(
                &mut pack.confirmed,
                RichText::new(
                    "Restore all listed changes first, including those outside this preset.",
                )
                .color(LEMON),
            ),
        );
    }
    let count = pack.rows.iter().filter(|r| pack.clean || r.checked).count();
    let reason = guard.map(str::to_owned).or_else(|| pack.reason());
    if let Some(err) = &reason {
        ui.add(egui::Label::new(RichText::new(err).color(LEMON).font(font_sm())).truncate())
            .on_hover_text(err);
    } else {
        let msg = if pack.clean {
            "All preset changes will be applied after the reset."
        } else if imported {
            "Apply once without saving. Unchecked settings stay as they are."
        } else {
            "Only the selected changes will be applied."
        };
        note(ui, msg, TEXT_SECONDARY);
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.add(pill_button("Cancel", TEXT_SECONDARY)).clicked() {
            action = Action::Close;
        }
        ui.label(
            RichText::new(format!("{count} of {} selected", pack.rows.len()))
                .font(font_sm())
                .color(MINT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if pack.clean {
                "Reset & Apply All".to_owned()
            } else if count == 1 {
                "Apply 1 change".to_owned()
            } else {
                format!("Apply {count} changes")
            };
            if primary_cta_btn(ui, reason.is_none(), &label, 130.0, reason.as_deref()) {
                action = Action::Apply;
            }
        });
    });
    action
}

fn results(ui: &mut egui::Ui, report: &Report, h: f32) -> Action {
    ui.label(RichText::new(report.summary()).font(font_lg()).strong());
    egui::ScrollArea::vertical().id_salt("preset_results").max_height(h-180.0).show(ui,|ui|{
        for (i,e) in report.entries.iter().enumerate(){
            let (label,color)=if !e.included {("Skipped",TEXT_SECONDARY)}
                else if e.writes==0 {("Failed",CORAL)}
                else if !e.errors.is_empty(){("Partial",LEMON)}
                else {("Applied",MINT)};
            ui.push_id(i,|ui|{
                egui::CollapsingHeader::new(RichText::new(format!("{label}  ·  {}",e.title)).color(color))
                    .id_salt("choice").default_open(!e.errors.is_empty()).show(ui,|ui|{
                        note(ui,&e.targets,TEXT_SECONDARY);
                        for error in &e.errors { note(ui,error,CORAL); }
                        if !e.errors.is_empty() {note(ui,"Check the listed files and review the preset again before retrying.",TEXT_SECONDARY);}
                    });
            });
        }
        if !report.restored.is_empty(){
            egui::CollapsingHeader::new("Reset details").show(ui,|ui|{
                for name in &report.restored {note(ui,name,TEXT_SECONDARY);}
            });
        }
        if !report.note.is_empty() {note(ui,&report.note,LEMON);}
    });
    if white_cta_button(ui, true, "Done", 96.0) {
        Action::Close
    } else {
        Action::None
    }
}

impl RLSwapperGui {
    pub(crate) fn render_preset_review(&mut self, ctx: &egui::Context) {
        let w = (ctx.screen_rect().width() - 60.0).min(744.0);
        let h = (ctx.screen_rect().height() - 48.0).min(650.0);
        let guard = if self.rl_running || self.rl_restarting {
            Some("Close Rocket League before applying.")
        } else if self.is_busy {
            Some("Waiting for the current task to finish.")
        } else if !self.cooked_dir_exists {
            Some("Select your Rocket League folder before applying.")
        } else {
            None
        };
        let pending = self.review.queue.len();
        let outside = paint_modal_scrim(ctx, "preset_review_scrim");
        let mut action = Action::None;
        let mut open = true;
        let mut window = egui::Window::new("Review preset")
            .id(egui::Id::new(("preset_review", self.review.request)))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fade_out(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_ACTIVE))
                    .rounding(Rounding::ZERO)
                    .shadow(egui::Shadow::NONE)
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .fixed_size(Vec2::new(w, h));
        if !matches!(self.review.stage, Some(Stage::Applying | Stage::Saving)) {
            window = window.open(&mut open);
        }
        window.show(ctx, |ui| {
            ui.set_width(w);
            if pending > 1 {
                note(
                    ui,
                    &format!("{} more packs queued", pending - 1),
                    TEXT_SECONDARY,
                );
            }
            match &mut self.review.stage {
                Some(Stage::Loading) => {
                    ui.spinner();
                    note(
                        ui,
                        "Reading preset and checking dependencies…",
                        TEXT_PRIMARY,
                    );
                }
                Some(Stage::Saving) => {
                    ui.spinner();
                    note(ui, "Saving the complete preset…", TEXT_PRIMARY);
                }
                Some(Stage::Applying) => {
                    let msg = self
                        .op_progress
                        .as_ref()
                        .map(|(_, _, s)| s.as_str())
                        .unwrap_or("Checking files…");
                    note(ui, msg, TEXT_PRIMARY);
                    if let Some((done, total, _)) = &self.op_progress {
                        if *total > 0 {
                            ui.add(egui::ProgressBar::new(*done as f32 / *total as f32).fill(MINT));
                        }
                    }
                }
                Some(Stage::Ready(pack)) => {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(w - 190.0, 24.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let title = if pack.preset.name.trim().is_empty() {
                                    "My Preset"
                                } else {
                                    &pack.preset.name
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(title).font(font_xl()).strong())
                                        .truncate(),
                                )
                                .on_hover_text(title);
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(pack.platform).color(TEXT_SECONDARY))
                                .on_hover_text(&self.cooked_dir);
                        });
                    });
                    action = ready(ui, pack, h, guard);
                }
                Some(Stage::Failure(msg)) => {
                    note(ui, msg, CORAL);
                    ui.horizontal(|ui| {
                        if ui.add(pill_button("Close", TEXT_SECONDARY)).clicked() {
                            action = Action::Close;
                        }
                        if white_cta_button(ui, true, "Review again", 126.0) {
                            action = Action::Refresh;
                        }
                    });
                }
                Some(Stage::Results(report)) => {
                    action = results(ui, report, h);
                }
                None => {}
            }
        });
        if !open || outside {
            action = Action::Close;
        }
        match action {
            Action::None => {}
            Action::Close => {
                self.review.close();
                self.poll_review();
            }
            Action::Refresh => self.start_review(),
            Action::InspectReset => self.check_reset(),
            Action::Save => {
                if let Some(Stage::Ready(mut pack)) = self.review.stage.take() {
                    self.review.stage = Some(Stage::Saving);
                    let names: Vec<_> = self.presets.iter().map(|p| p.name.clone()).collect();
                    self.review_worker(move || {
                        let result = save_import(&mut pack, &names);
                        ReviewEvent::Saved(pack, result)
                    });
                }
            }
            Action::Apply => {
                if guard.is_some() {
                    return;
                }
                if self.review.stale(self) {
                    self.start_review();
                    return;
                }
                if let Some(Stage::Ready(pack)) = self.review.stage.take() {
                    match pack.prepare() {
                        Ok((pr, run)) => {
                            self.review.stage = Some(Stage::Applying);
                            self.apply_reviewed(pr, run);
                        }
                        Err(e) => self.review.stage = Some(Stage::Failure(e)),
                    }
                }
            }
        }
        if self.review.open() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}
