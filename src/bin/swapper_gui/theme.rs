//! Clean OLED pitch-black terminal design tokens, style configuration, and reusable egui widgets.

use crate::*;

// ── Clean OLED Pitch-Black Terminal Design Tokens ────────────────────────────
pub(crate) const BG_SIDEBAR: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_CANVAS: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_SURFACE: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_CARD: Color32 = Color32::from_rgb(9, 10, 12);
pub(crate) const BG_WELL: Color32 = Color32::from_rgb(4, 4, 5);
pub(crate) const BG_HOVER: Color32 = Color32::from_rgb(16, 18, 22);
pub(crate) const BG_SELECTED: Color32 = Color32::from_rgb(20, 24, 30);
pub(crate) const BORDER_SUBTLE: Color32 = Color32::from_rgb(34, 38, 46);
pub(crate) const BORDER_ACTIVE: Color32 = Color32::from_rgb(220, 228, 236);

pub(crate) const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 242, 246);
pub(crate) const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 164, 178);
pub(crate) const TEXT_MUTED: Color32 = Color32::from_rgb(92, 100, 114);

pub(crate) const WHITE_CTA_BG: Color32 = Color32::from_rgb(234, 238, 244);
pub(crate) const WHITE_CTA_HOVER: Color32 = Color32::WHITE;
pub(crate) const WHITE_CTA_ACTIVE: Color32 = Color32::from_rgb(196, 204, 214);
pub(crate) const WHITE_CTA_FG: Color32 = Color32::BLACK;

pub(crate) const MINT: Color32 = Color32::from_rgb(0, 230, 118);
pub(crate) const LEMON: Color32 = Color32::from_rgb(255, 196, 0);
pub(crate) const CORAL: Color32 = Color32::from_rgb(255, 82, 82);

pub(crate) const MAX_GPU_ICONS: usize = 160;
pub(crate) const MAX_WS_THUMBS: usize = 96;
pub(crate) const MAX_FAILED_THUMBS: usize = 256;
pub(crate) const MAX_INFLIGHT_ICONS: usize = 8;


pub(crate) fn configure_minimal_black_style(ctx: &egui::Context) {
    let mut style = egui::Style::default();
    style.wrap_mode = Some(egui::TextWrapMode::Truncate);
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.5);
    style.spacing.interact_size.y = 26.0;
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.combo_height = 290.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: false,
        bar_width: 4.0,
        handle_min_length: 24.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 2.0,
        floating_width: 4.0,
        floating_allocated_width: 4.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.12,
        interact_background_opacity: 0.22,
        dormant_handle_opacity: 0.30,
        active_handle_opacity: 0.65,
        interact_handle_opacity: 0.90,
    };

    style.text_styles.insert(egui::TextStyle::Heading, FontId::monospace(16.0));
    style.text_styles.insert(egui::TextStyle::Body, FontId::monospace(11.5));
    style.text_styles.insert(egui::TextStyle::Button, FontId::monospace(11.2));
    style.text_styles.insert(egui::TextStyle::Small, FontId::monospace(10.0));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(11.2));

    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.window_fill = BG_SURFACE;
    v.panel_fill = BG_CANVAS;
    v.faint_bg_color = BG_WELL;
    v.extreme_bg_color = BG_WELL;
    v.window_rounding = Rounding::ZERO;
    v.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.menu_rounding = Rounding::ZERO;
    v.popup_shadow = egui::Shadow::NONE;
    v.window_shadow = egui::Shadow::NONE;

    v.widgets.noninteractive.bg_fill = BG_SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    v.widgets.noninteractive.rounding = Rounding::ZERO;

    v.widgets.inactive.bg_fill = BG_CARD;
    v.widgets.inactive.weak_bg_fill = BG_CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    v.widgets.inactive.rounding = Rounding::ZERO;

    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.hovered.rounding = Rounding::ZERO;

    v.widgets.active.bg_fill = BG_SELECTED;
    v.widgets.active.weak_bg_fill = BG_SELECTED;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.active.rounding = Rounding::ZERO;

    v.widgets.open.bg_fill = BG_SELECTED;
    v.widgets.open.weak_bg_fill = BG_SELECTED;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.open.rounding = Rounding::ZERO;

    v.selection.bg_fill = BG_SELECTED;
    v.selection.stroke = Stroke::new(1.0_f32, BORDER_ACTIVE);

    style.visuals = v;
    // Lock theme preference to Dark AND install the OLED pitch-black style for BOTH
    // egui::Theme::Dark and egui::Theme::Light so Windows Light Mode (or live OS theme
    // switches) can never turn ComboBoxes, inputs, or popups white/light-gray.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style(style);
}

pub(crate) fn rgba_to_egui_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// Renders an anti-aliased rounded-square `#000000` app icon with centered bird silhouette
/// (transparent outside the rounded mask so Windows taskbar & titlebar icons stay clean).
pub(crate) fn make_rounded_icon_rgba(bytes: &[u8], size: u32) -> Option<RgbaImage> {
    let raw = image::load_from_memory(bytes).ok()?;
    let (rw, rh) = (raw.width(), raw.height());
    let mx = ((rw as f32) * 0.055).round() as u32;
    let my = ((rh as f32) * 0.055).round() as u32;
    let cw = rw.saturating_sub(mx * 2).max(1);
    let ch = rh.saturating_sub(my * 2).max(1);
    let cropped = raw.crop_imm(mx, my, cw, ch);
    let resized = cropped.resize_exact(size, size, FilterType::Lanczos3).to_rgba8();

    let mut out = RgbaImage::from_pixel(size, size, image::Rgba([0, 0, 0, 255]));
    let r = (size as f32) * 0.22;
    let half = (size as f32) * 0.5;
    let bx = half - r;
    let by = half - r;
    for y in 0..size {
        let py = (y as f32 + 0.5) - half;
        let qy = py.abs() - by;
        for x in 0..size {
            let px = (x as f32 + 0.5) - half;
            let qx = px.abs() - bx;
            let dx = qx.max(0.0);
            let dy = qy.max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - r;
            let mask_a = if dist >= 0.75 {
                0u8
            } else if dist > -0.75 {
                (((0.75 - dist) / 1.5).clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                255u8
            };
            if mask_a == 0 {
                out.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                continue;
            }
            let src = resized.get_pixel(x, y).0;
            let sa = src[3] as u32;
            let pr = ((src[0] as u32 * sa) / 255) as u8;
            let pg = ((src[1] as u32 * sa) / 255) as u8;
            let pb = ((src[2] as u32 * sa) / 255) as u8;
            out.put_pixel(x, y, image::Rgba([pr, pg, pb, mask_a]));
        }
    }
    Some(out)
}

/// Pure OLED pitch-black background fill (#000000).
pub(crate) fn paint_top_vignette(ctx: &egui::Context) {
    let sr = ctx.screen_rect();
    if !sr.is_positive() {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(sr, Rounding::ZERO, BG_CANVAS);
}

pub(crate) fn surface_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::same(10.0))
}

pub(crate) fn list_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::same(5.0))
}

pub(crate) fn well_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::same(7.0))
}

pub(crate) fn sidebar_section_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(7.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("// {}", text))
                .font(FontId::monospace(9.5))
                .color(TEXT_MUTED),
        );
    });
    ui.add_space(2.0);
}

pub(crate) fn sidebar_nav_item(
    ui: &mut egui::Ui,
    active: bool,
    label: &str,
    badge: Option<(String, Color32)>,
) -> bool {
    let w = ui.available_width().max(110.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        if active {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
            ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
            let bar = egui::Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            ui.painter().rect_filled(bar, Rounding::ZERO, WHITE_CTA_BG);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
        }

        let prefix = if active { ">" } else { " " };
        let prefix_col = if active { WHITE_CTA_BG } else { TEXT_MUTED };
        ui.painter().text(
            egui::pos2(rect.left() + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            prefix,
            FontId::monospace(11.5),
            prefix_col,
        );

        let text_col = if active || resp.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        ui.painter().text(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::monospace(11.2),
            text_col,
        );

        if let Some((btxt, bcol)) = badge {
            let tag = format!("[{}]", btxt);
            ui.painter().text(
                egui::pos2(rect.right() - 7.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                tag,
                FontId::monospace(9.8),
                bcol,
            );
        }
    }
    let clicked = resp.clicked();
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) fn segmented_btn(ui: &mut egui::Ui, active: bool, label: &str) -> bool {
    let font = FontId::monospace(11.0);
    let measured_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), TEXT_PRIMARY)
        .size()
        .x;
    let w = (measured_w + 20.0).max(48.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 25.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let (fill, stroke, tc) = if active {
            (WHITE_CTA_BG, WHITE_CTA_BG, WHITE_CTA_FG)
        } else if resp.hovered() {
            (BG_HOVER, BORDER_ACTIVE, TEXT_PRIMARY)
        } else {
            (BG_WELL, BORDER_SUBTLE, TEXT_SECONDARY)
        };
        ui.painter().rect_filled(rect, Rounding::ZERO, fill);
        ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, stroke));
        ui.painter()
            .with_clip_rect(rect)
            .text(rect.center(), egui::Align2::CENTER_CENTER, label, font, tc);
    }
    let clicked = resp.clicked();
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) fn white_cta_button(ui: &mut egui::Ui, enabled: bool, text: &str, min_w: f32) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let font = FontId::monospace(11.5);
    let measured_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), WHITE_CTA_FG)
        .size()
        .x;
    let est_w = (measured_w + 22.0).max(min_w).max(84.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(est_w, 28.0), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let (fill, stroke, tc) = if !enabled {
            (BG_CARD, Stroke::new(1.0_f32, BORDER_SUBTLE), TEXT_MUTED)
        } else if resp.is_pointer_button_down_on() {
            (WHITE_CTA_ACTIVE, Stroke::new(1.0_f32, WHITE_CTA_ACTIVE), WHITE_CTA_FG)
        } else if resp.hovered() {
            (WHITE_CTA_HOVER, Stroke::new(1.0_f32, WHITE_CTA_HOVER), WHITE_CTA_FG)
        } else {
            (WHITE_CTA_BG, Stroke::new(1.0_f32, WHITE_CTA_BG), WHITE_CTA_FG)
        };
        ui.painter().rect_filled(rect, Rounding::ZERO, fill);
        ui.painter().rect_stroke(rect, Rounding::ZERO, stroke);
        ui.painter()
            .with_clip_rect(rect)
            .text(rect.center(), egui::Align2::CENTER_CENTER, text, font, tc);
    }
    let clicked = enabled && resp.clicked();
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) struct TactileButton<'a> {
    inner: egui::Button<'a>,
}

impl<'a> egui::Widget for TactileButton<'a> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let resp = ui.add(self.inner);
        if resp.clicked() {
            crate::ui_sound::play_ui_click();
        }
        resp
    }
}

pub(crate) fn pill_button<'a>(text: &str, color: Color32) -> TactileButton<'a> {
    TactileButton {
        inner: egui::Button::new(RichText::new(text).font(FontId::monospace(10.8)).color(color))
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(Rounding::ZERO)
            .min_size(Vec2::new(0.0, 25.0)),
    }
}

pub(crate) fn status_badge(ui: &mut egui::Ui, text: &str, color: Color32, solid_tint: bool) {
    let fill = if solid_tint {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20)
    } else {
        BG_CARD
    };
    let stroke = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110);
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).font(FontId::monospace(10.0)).color(color))
                    .selectable(false),
            );
        });
}

pub(crate) fn paint_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let sz = (radius * 2.0).max(5.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(sz + 3.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let sq = egui::Rect::from_center_size(rect.center(), Vec2::splat(sz));
        ui.painter().rect_filled(sq, Rounding::ZERO, color);
    }
}

pub(crate) fn meta_col(ui: &mut egui::Ui, label: &str, value: &str, val_col: Color32) -> egui::Response {
    ui.vertical(|vui| {
        vui.spacing_mut().item_spacing.y = 1.0;
        vui.label(RichText::new(label).font(FontId::monospace(9.2)).color(TEXT_MUTED));
        vui.add(egui::Label::new(RichText::new(value).font(FontId::monospace(11.2)).color(val_col)).truncate());
    })
    .response
}

pub(crate) fn minimal_switch(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> bool {
    let mut toggled = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *checked = !*checked;
            toggled = true;
        }
        if ui.is_rect_visible(rect) {
            let br = if *checked {
                WHITE_CTA_BG
            } else if resp.hovered() {
                BORDER_ACTIVE
            } else {
                BORDER_SUBTLE
            };
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_WELL);
            ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, br));
            if *checked {
                ui.painter().rect_filled(rect.shrink(3.0), Rounding::ZERO, WHITE_CTA_BG);
            }
        }
        let lr = ui.add(
            egui::Label::new(
                RichText::new(label)
                    .font(FontId::monospace(10.8))
                    .color(if *checked { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            )
            .sense(Sense::click()),
        );
        if lr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if lr.clicked() {
            *checked = !*checked;
            toggled = true;
        }
    });
    if toggled {
        crate::ui_sound::play_ui_click();
    }
    toggled
}

/// Crisp 0px terminal prompt search bar (`>` prompt + clear `x`).
pub(crate) fn search_line(ui: &mut egui::Ui, buf: &mut String, hint: &str) -> bool {
    let mut changed = false;
    let avail = ui.available_width().max(110.0);
    // Pin TextEdit ID by caller buffer pointer so conditional UI above never steals keyboard focus
    let te_id = egui::Id::new(("rl_search_te", buf as *const String as usize));
    let fid = te_id.with("focus");
    let focused = ui.data(|d| d.get_temp::<bool>(fid).unwrap_or(false));
    let mut now_focus = false;

    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, if focused { BORDER_ACTIVE } else { BORDER_SUBTLE }))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(7.0, 4.0))
        .show(ui, |ui| {
            ui.set_width((avail - 14.0).max(70.0));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(">")
                        .font(FontId::monospace(11.5))
                        .color(if focused { TEXT_PRIMARY } else { TEXT_MUTED }),
                );
                let tw = (ui.available_width() - if buf.is_empty() { 0.0 } else { 16.0 }).max(40.0);
                let te = egui::TextEdit::singleline(buf)
                    .id(te_id)
                    .hint_text(RichText::new(hint).font(FontId::monospace(11.0)).color(TEXT_MUTED))
                    .font(FontId::monospace(11.2))
                    .frame(false)
                    .desired_width(tw);
                let tr = ui.add(te);
                now_focus = tr.has_focus();
                if tr.changed() {
                    changed = true;
                }
                if !buf.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if ui.is_rect_visible(cr) {
                        ui.painter().text(
                            cr.center(),
                            egui::Align2::CENTER_CENTER,
                            "x",
                            FontId::monospace(11.0),
                            if cresp.hovered() { TEXT_PRIMARY } else { TEXT_MUTED },
                        );
                    }
                    if cresp.clicked() {
                        buf.clear();
                        changed = true;
                    }
                }
            });
        });

    ui.data_mut(|d| d.insert_temp(fid, now_focus));
    changed
}

pub(crate) fn minimal_text_box(ui: &mut egui::Ui, buf: &mut String, hint: &str) -> bool {
    let mut changed = false;
    let avail = ui.available_width().max(90.0);
    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
        .show(ui, |ui| {
            let te_id = egui::Id::new(("rl_textbox_te", buf as *const String as usize));
            let te = egui::TextEdit::singleline(buf)
                .id(te_id)
                .hint_text(RichText::new(hint).font(FontId::monospace(11.0)).color(TEXT_MUTED))
                .font(FontId::monospace(11.2))
                .frame(false)
                .desired_width((avail - 16.0).max(50.0));
            if ui.add(te).changed() {
                changed = true;
            }
        });
    changed
}

pub(crate) fn minimal_row_full(
    ui: &mut egui::Ui,
    selected: bool,
    row_h: f32,
    icon: Option<egui::TextureId>,
    icon_sz: f32,
    title: &str,
    tag: Option<(&str, Color32)>,
) -> (bool, bool, bool) {
    let avail_w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
            ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_ACTIVE));
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
        }

        let inner = rect.shrink2(Vec2::new(7.0, 2.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

        if icon_sz > 0.0 {
            let (ir, _) = child.allocate_exact_size(Vec2::splat(icon_sz), Sense::hover());
            child.painter().rect_filled(ir, Rounding::ZERO, BG_CANVAS);
            child.painter().rect_stroke(ir, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
            if let Some(tid) = icon {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                child.painter().image(tid, ir.shrink(1.0), uv, Color32::WHITE);
            }
            child.add_space(7.0);
        }

        let tag_w = tag.as_ref().map(|(t, _)| t.len() as f32 * 6.8 + 14.0).unwrap_or(0.0);
        let title_w = (child.available_width() - tag_w).max(40.0);
        child.allocate_ui_with_layout(Vec2::new(title_w, inner.height()), Layout::left_to_right(Align::Center), |tui| {
            tui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(FontId::monospace(11.3))
                        .color(if selected { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                )
                .truncate()
                .selectable(false),
            );
        });

        if let Some((t_txt, t_col)) = tag {
            child.with_layout(Layout::right_to_left(Align::Center), |rui| {
                rui.add(
                    egui::Label::new(RichText::new(t_txt).font(FontId::monospace(9.8)).color(t_col))
                        .selectable(false),
                );
            });
        }
    }
    if resp.hovered() && title.len() > 30 {
        resp.clone().on_hover_text(title);
    }
    let clicked = resp.clicked();
    let dbl = resp.double_clicked();
    let sec = resp.secondary_clicked();
    if clicked || sec {
        crate::ui_sound::play_ui_click();
    }
    (clicked, dbl, sec)
}

pub(crate) fn minimal_row_ex(
    ui: &mut egui::Ui,
    selected: bool,
    row_h: f32,
    icon: Option<egui::TextureId>,
    icon_sz: f32,
    title: &str,
    tag: Option<(&str, Color32)>,
) -> (bool, bool) {
    let (c, d, _) = minimal_row_full(ui, selected, row_h, icon, icon_sz, title, tag);
    (c, d)
}

pub(crate) fn minimal_row(
    ui: &mut egui::Ui,
    selected: bool,
    row_h: f32,
    icon: Option<egui::TextureId>,
    icon_sz: f32,
    title: &str,
    tag: Option<(&str, Color32)>,
) -> bool {
    minimal_row_ex(ui, selected, row_h, icon, icon_sz, title, tag).0
}

/// Renders a dropdown menu row with a sharp 10x10 paint color swatch indicator.
/// Measures exact label width so ComboBox popups expand cleanly without text overflowing the border.
pub(crate) fn paint_swatch_row(ui: &mut egui::Ui, selected: bool, label: &str, rgb: Option<[u8; 3]>) -> bool {
    let text_col = if selected { TEXT_PRIMARY } else { TEXT_SECONDARY };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::monospace(11.0), text_col);
    let needed_w = (6.0 + 10.0 + 7.0 + galley.size().x + 12.0).max(110.0);
    let row_w = ui.available_width().max(needed_w);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
        }
        let inner = rect.shrink2(Vec2::new(6.0, 2.0));
        let sw = egui::Rect::from_min_size(egui::pos2(inner.left(), inner.center().y - 5.0), Vec2::splat(10.0));
        if let Some([r, g, b]) = rgb {
            ui.painter().rect_filled(sw, Rounding::ZERO, Color32::from_rgb(r, g, b));
            ui.painter().rect_stroke(sw, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_ACTIVE));
        } else {
            ui.painter().rect_filled(sw, Rounding::ZERO, BG_WELL);
            ui.painter().rect_stroke(sw, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
        }
        let text_pos = egui::pos2(sw.right() + 7.0, inner.center().y - galley.size().y * 0.5);
        ui.painter()
            .with_clip_rect(rect)
            .galley(text_pos, galley, text_col);
    }
    let clicked = resp.clicked();
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) fn paint_empty_preview(ui: &mut egui::Ui, size: Vec2, title: &str, subtitle: &str) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let c = rect.center();
        ui.painter().text(egui::pos2(c.x, c.y - 10.0), egui::Align2::CENTER_CENTER, format!("[ {} ]", title), FontId::monospace(11.5), TEXT_SECONDARY);
        if !subtitle.is_empty() {
            ui.painter().text(egui::pos2(c.x, c.y + 10.0), egui::Align2::CENTER_CENTER, subtitle, FontId::monospace(10.2), TEXT_MUTED);
        }
    }
}

