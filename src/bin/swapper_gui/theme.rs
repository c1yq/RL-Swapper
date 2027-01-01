//! Clean OLED pitch-black terminal design tokens, style configuration, and reusable egui widgets.

use crate::*;

// ── Clean OLED Pitch-Black Terminal Design Tokens ────────────────────────────
pub(crate) const BG_SIDEBAR: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_CANVAS: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_SURFACE: Color32 = Color32::from_rgb(0, 0, 0);
pub(crate) const BG_CARD: Color32 = Color32::from_rgb(10, 12, 15);
pub(crate) const BG_WELL: Color32 = Color32::from_rgb(5, 6, 8);
pub(crate) const BG_HOVER: Color32 = Color32::from_rgb(18, 21, 27);
pub(crate) const BG_SELECTED: Color32 = Color32::from_rgb(24, 29, 38);
pub(crate) const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 44, 54);
pub(crate) const BORDER_ACTIVE: Color32 = Color32::from_rgb(220, 228, 236);
pub(crate) const SCRIM_COLOR: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 185);

pub(crate) const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 242, 246);
pub(crate) const TEXT_SECONDARY: Color32 = Color32::from_rgb(164, 174, 188);
// WCAG AA >= 5.9:1 on #000000 and >= 5.5:1 on BG_CARD (previously #5C6472 at 3.48:1)
pub(crate) const TEXT_MUTED: Color32 = Color32::from_rgb(126, 136, 153);

pub(crate) const WHITE_CTA_BG: Color32 = Color32::from_rgb(234, 238, 244);
pub(crate) const WHITE_CTA_HOVER: Color32 = Color32::WHITE;
const WHITE_CTA_ACTIVE: Color32 = Color32::from_rgb(196, 204, 214);
const WHITE_CTA_FG: Color32 = Color32::BLACK;

pub(crate) const MINT: Color32 = Color32::from_rgb(0, 230, 118);
pub(crate) const LEMON: Color32 = Color32::from_rgb(255, 196, 0);
pub(crate) const CORAL: Color32 = Color32::from_rgb(255, 82, 82);

// Standardized 5-step type scale & uniform control heights
pub(crate) const FONT_XS: f32 = 10.2;
pub(crate) const FONT_SM: f32 = 10.8;
pub(crate) const FONT_MD: f32 = 11.4;
pub(crate) const FONT_LG: f32 = 13.0;
pub(crate) const FONT_XL: f32 = 15.5;

pub(crate) const CTRL_H: f32 = 26.0;
pub(crate) const CTA_H: f32 = 28.0;
pub(crate) const ROW_H_COMPACT: f32 = 28.0;
pub(crate) const ROW_H_ICON: f32 = 34.0;

#[inline]
pub(crate) fn font_xs() -> FontId {
    FontId::monospace(FONT_XS)
}
#[inline]
pub(crate) fn font_sm() -> FontId {
    FontId::monospace(FONT_SM)
}
#[inline]
pub(crate) fn font_md() -> FontId {
    FontId::monospace(FONT_MD)
}
#[inline]
pub(crate) fn font_lg() -> FontId {
    FontId::monospace(FONT_LG)
}
#[inline]
pub(crate) fn font_xl() -> FontId {
    FontId::monospace(FONT_XL)
}

#[inline]
pub(crate) fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub(crate) const MAX_GPU_ICONS: usize = 160;
pub(crate) const MAX_WS_THUMBS: usize = 96;
pub(crate) const MAX_FAILED_THUMBS: usize = 256;
pub(crate) const MAX_INFLIGHT_ICONS: usize = 8;


pub(crate) fn configure_minimal_black_style(ctx: &egui::Context) {
    let mut style = egui::Style::default();
    style.wrap_mode = Some(egui::TextWrapMode::Truncate);
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.interact_size.y = CTRL_H;
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.combo_height = 290.0;
    style.spacing.scroll = egui::style::ScrollStyle {
        floating: false,
        bar_width: 6.0,
        handle_min_length: 26.0,
        bar_inner_margin: 3.0,
        bar_outer_margin: 2.0,
        floating_width: 6.0,
        floating_allocated_width: 6.0,
        foreground_color: false,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.14,
        interact_background_opacity: 0.24,
        dormant_handle_opacity: 0.35,
        active_handle_opacity: 0.70,
        interact_handle_opacity: 0.92,
    };

    style.text_styles.insert(egui::TextStyle::Heading, font_xl());
    style.text_styles.insert(egui::TextStyle::Body, font_md());
    style.text_styles.insert(egui::TextStyle::Button, font_md());
    style.text_styles.insert(egui::TextStyle::Small, font_xs());
    style.text_styles.insert(egui::TextStyle::Monospace, font_md());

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
        .inner_margin(egui::Margin::same(6.0))
}

pub(crate) fn well_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::same(8.0))
}

pub(crate) fn sidebar_section_label(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(RichText::new(text).font(font_xs()).color(TEXT_MUTED));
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, CTRL_H), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        if active {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_SELECTED);
            let bar = egui::Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            ui.painter().rect_filled(bar, Rounding::ZERO, WHITE_CTA_BG);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, Rounding::ZERO, BG_HOVER);
        }

        let badge_w = if let Some((ref btxt, bcol)) = badge {
            let g = ui.painter().layout_no_wrap(btxt.clone(), font_xs(), bcol);
            let bw = g.size().x;
            ui.painter().galley(
                egui::pos2(rect.right() - 8.0 - bw, rect.center().y - g.size().y * 0.5),
                g,
                bcol,
            );
            bw + 14.0
        } else {
            8.0
        };

        let text_col = if active || resp.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        let label_clip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 10.0, rect.top()),
            egui::pos2((rect.right() - badge_w).max(rect.left() + 24.0), rect.bottom()),
        );
        ui.painter().with_clip_rect(label_clip).text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            font_md(),
            text_col,
        );
    }
    let clicked = resp.clicked();
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) fn segmented_btn(ui: &mut egui::Ui, active: bool, label: &str) -> bool {
    let font = font_sm();
    let measured_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), TEXT_PRIMARY)
        .size()
        .x;
    let w = (measured_w + 18.0).max(46.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, CTRL_H), Sense::click());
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
    primary_cta_btn(ui, enabled, text, min_w, None)
}

/// Primary high-contrast monochrome CTA button (`CTA_H = 28px`) with optional disabled explanation tooltip.
pub(crate) fn primary_cta_btn(
    ui: &mut egui::Ui,
    enabled: bool,
    text: &str,
    min_w: f32,
    disabled_tip: Option<&str>,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let font = font_md();
    let measured_w = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), WHITE_CTA_FG)
        .size()
        .x;
    let est_w = (measured_w + 22.0).max(min_w).max(84.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(est_w, CTA_H), sense);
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
    if !enabled {
        if let Some(tip) = disabled_tip {
            resp.on_hover_text(tip);
        }
    }
    if clicked {
        crate::ui_sound::play_ui_click();
    }
    clicked
}

pub(crate) struct TactileButton<'a> {
    pub(crate) inner: egui::Button<'a>,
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
        inner: egui::Button::new(RichText::new(text).font(font_sm()).color(color))
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(Rounding::ZERO)
            .min_size(Vec2::new(0.0, CTRL_H)),
    }
}

/// Header-aligned secondary button (`CTA_H = 28px`) matching `white_cta_button` baseline cleanly.
pub(crate) fn header_button<'a>(text: &str, color: Color32) -> TactileButton<'a> {
    TactileButton {
        inner: egui::Button::new(RichText::new(text).font(font_sm()).color(color))
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(Rounding::ZERO)
            .min_size(Vec2::new(0.0, CTA_H)),
    }
}

/// Destructive tinted button (`CORAL` text + subtle coral tint/stroke) for delete/restore actions.
pub(crate) fn danger_button<'a>(text: &str, height: f32) -> TactileButton<'a> {
    TactileButton {
        inner: egui::Button::new(RichText::new(text).font(font_sm()).color(CORAL))
            .fill(with_alpha(CORAL, 16))
            .stroke(Stroke::new(1.0_f32, with_alpha(CORAL, 110)))
            .rounding(Rounding::ZERO)
            .min_size(Vec2::new(0.0, height)),
    }
}

/// Reusable 2-step inline destructive confirmation control (never wipes on a single accidental click).
/// Stores confirm state in egui temp memory keyed by `id_salt`. Returns `true` ONLY when confirmed.
pub(crate) fn confirm_danger_button(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    enabled: bool,
    label: &str,
    confirm_label: &str,
    height: f32,
    disabled_tip: Option<&str>,
) -> bool {
    let cid = ui.make_persistent_id(("rl_confirm_danger", id_salt));
    // A hidden row or closed dialog must never reopen with a live confirmation.
    let pass = ui.ctx().cumulative_pass_nr();
    let mut armed = enabled && ui.is_enabled()
        && !ui.input(|i| i.key_pressed(egui::Key::Escape))
        && ui.data(|d| d.get_temp::<u64>(cid)) == Some(pass);
    let mut confirmed = false;
    if armed {
        ui.horizontal(|hui| {
            hui.spacing_mut().item_spacing.x = 4.0;
            if hui.add(danger_button(confirm_label, height)).clicked() {
                confirmed = true;
                armed = false;
            }
            if hui.add(TactileButton {
                inner: egui::Button::new(RichText::new("Cancel").font(font_sm()).color(TEXT_SECONDARY))
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .rounding(Rounding::ZERO)
                    .min_size(Vec2::new(0.0, height)),
            }).clicked() {
                armed = false;
            }
        });
    } else {
        let mut resp = ui.add_enabled(enabled, danger_button(label, height));
        if !enabled {
            if let Some(tip) = disabled_tip {
                resp = resp.on_disabled_hover_text(tip);
            }
        }
        if resp.clicked() {
            armed = true;
        }
    }
    if armed {
        ui.data_mut(|d| d.insert_temp(cid, pass.wrapping_add(1)));
    } else {
        ui.data_mut(|d| d.remove::<u64>(cid));
    }
    confirmed
}

pub(crate) fn status_badge(ui: &mut egui::Ui, text: &str, color: Color32, solid_tint: bool) {
    let fill = if solid_tint {
        with_alpha(color, 20)
    } else {
        BG_CARD
    };
    let stroke = with_alpha(color, 110);
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).font(font_xs()).color(color))
                    .selectable(false),
            );
        });
}

/// Sharp 0px color swatch with guaranteed visible border (even for pure black swatches).
pub(crate) fn color_chip(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, Rounding::ZERO, color);
        ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
    }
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
        vui.label(RichText::new(label).font(font_xs()).color(TEXT_MUTED));
        vui.add(egui::Label::new(RichText::new(value).font(font_md()).color(val_col)).truncate());
    })
    .response
}

/// Full-screen dimmed backdrop scrim shared across all modals.
/// Returns `true` if the user clicked the scrim outside the modal window.
pub(crate) fn paint_modal_scrim(ctx: &egui::Context, id_salt: &str) -> bool {
    let screen = ctx.screen_rect();
    let mut clicked_outside = false;
    egui::Area::new(egui::Id::new(id_salt))
        .fixed_pos(screen.min)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, Rounding::ZERO, SCRIM_COLOR);
            if resp.clicked() {
                clicked_outside = true;
            }
        });
    clicked_outside
}

pub(crate) fn minimal_switch(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> bool {
    let mut toggled = false;
    let mut label_font = font_sm();
    let label_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), label_font.clone(), TEXT_PRIMARY)
        .size()
        .x;
    if label_w + 20.0 > ui.available_width() {
        label_font = font_xs();
    }
    let w = (14.0 + 6.0 + label_w + 4.0).min(ui.available_width().max(48.0));
    // Explicit bounded size + Left-to-Right layout ensures checkboxes ALWAYS stay left of
    // their label inside RTL toolbars AND never stretch vertically inside top-down columns.
    ui.allocate_ui_with_layout(Vec2::new(w, 22.0), Layout::left_to_right(Align::Center), |ui| {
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
                    .font(label_font)
                    .color(if *checked { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            )
            .truncate()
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

/// Crisp 0px OLED search input (`CTRL_H` height, clear `×` button, focus highlight).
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
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
        .show(ui, |ui| {
            ui.set_width((avail - 18.0).max(70.0));
            ui.horizontal(|ui| {
                // Reserve the clear button even on the first frame of typing.
                // TextEdit's desired width excludes its internal margins.
                let margin = egui::Margin::symmetric(4.0, 2.0);
                let clear_w = 18.0 + ui.spacing().item_spacing.x;
                let tw = (ui.available_width() - clear_w - margin.sum().x).max(40.0);
                let te = egui::TextEdit::singleline(buf)
                    .id(te_id)
                    .margin(margin)
                    .hint_text(RichText::new(hint).font(font_sm()).color(TEXT_MUTED))
                    .font(font_md())
                    .frame(false)
                    .desired_width(tw);
                let tr = ui.add(te);
                now_focus = tr.has_focus();
                if tr.changed() {
                    changed = true;
                }
                if !buf.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    if cresp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if ui.is_rect_visible(cr) {
                        ui.painter().text(
                            cr.center(),
                            egui::Align2::CENTER_CENTER,
                            "x",
                            font_sm(),
                            if cresp.hovered() { TEXT_PRIMARY } else { TEXT_MUTED },
                        );
                    }
                    if cresp.clicked() {
                        buf.clear();
                        tr.request_focus();
                        now_focus = true;
                        changed = true;
                    }
                }
            });
        });

    ui.data_mut(|d| d.insert_temp(fid, now_focus));
    changed
}

fn minimal_text_id(buf: &String) -> egui::Id {
    egui::Id::new(("rl_textbox_te", buf as *const String as usize))
}

/// Check before showing the single-line editor, since Enter releases focus.
pub(crate) fn submitted_text_box(ui: &egui::Ui, buf: &String) -> bool {
    ui.is_enabled() && ui.memory(|m| m.has_focus(minimal_text_id(buf)))
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub(crate) fn minimal_text_box(ui: &mut egui::Ui, buf: &mut String, hint: &str) -> bool {
    let mut changed = false;
    let avail = ui.available_width().max(90.0);
    let te_id = minimal_text_id(buf);
    let fid = te_id.with("focus");
    let focused = ui.data(|d| d.get_temp::<bool>(fid).unwrap_or(false));
    let mut now_focus = false;

    egui::Frame::none()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0_f32, if focused { BORDER_ACTIVE } else { BORDER_SUBTLE }))
        .rounding(Rounding::ZERO)
        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
        .show(ui, |ui| {
            let te = egui::TextEdit::singleline(buf)
                .id(te_id)
                .hint_text(RichText::new(hint).font(font_sm()).color(TEXT_MUTED))
                .font(font_md())
                .frame(false)
                .desired_width((avail - 18.0).max(50.0));
            let tr = ui.add(te);
            now_focus = tr.has_focus();
            if tr.changed() {
                changed = true;
            }
        });
    ui.data_mut(|d| d.insert_temp(fid, now_focus));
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
    let mut title_truncated = false;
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

        let tag_w = tag
            .as_ref()
            .map(|(t, col)| child.painter().layout_no_wrap((*t).to_string(), font_xs(), *col).size().x + 12.0)
            .unwrap_or(0.0);
        let title_w = (child.available_width() - tag_w).max(40.0);
        let title_nat_w = child
            .painter()
            .layout_no_wrap(title.to_string(), font_md(), TEXT_PRIMARY)
            .size()
            .x;
        title_truncated = title_nat_w > title_w + 1.0;

        child.allocate_ui_with_layout(Vec2::new(title_w, inner.height()), Layout::left_to_right(Align::Center), |tui| {
            tui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(font_md())
                        .color(if selected { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                )
                .truncate()
                .selectable(false),
            );
        });

        if let Some((t_txt, t_col)) = tag {
            child.with_layout(Layout::right_to_left(Align::Center), |rui| {
                rui.add(
                    egui::Label::new(RichText::new(t_txt).font(font_xs()).color(t_col))
                        .selectable(false),
                );
            });
        }
    }
    if resp.hovered() && title_truncated {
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
        .layout_no_wrap(label.to_string(), font_sm(), text_col);
    let needed_w = (6.0 + 10.0 + 7.0 + galley.size().x + 12.0).max(110.0);
    let row_w = ui.available_width().max(needed_w);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 24.0), Sense::click());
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
    paint_empty_with_action(ui, size, title, subtitle, None);
}

/// Interactive empty state centered inside `size` with an optional primary recovery button.
pub(crate) fn paint_empty_with_action(
    ui: &mut egui::Ui,
    size: Vec2,
    title: &str,
    subtitle: &str,
    action_label: Option<&str>,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let painter = ui.painter().with_clip_rect(rect);
    let centered = |text: &str, font, color| {
        let mut job = egui::text::LayoutJob::simple(
            text.to_owned(), font, color, (rect.width() - 12.0).max(1.0),
        );
        job.halign = Align::Center;
        painter.layout_job(job)
    };
    let heading = centered(title, font_md(), TEXT_SECONDARY);
    let detail = (!subtitle.is_empty()).then(|| centered(subtitle, font_xs(), TEXT_MUTED));
    let button_h = if action_label.is_some() { CTRL_H + 10.0 } else { 0.0 };
    let text_h = heading.size().y + detail.as_ref().map_or(0.0, |g| g.size().y + 6.0);
    let mut pos = rect.center_top() + egui::vec2(0.0, ((size.y - text_h - button_h) * 0.5).max(0.0));
    let next_y = pos.y + heading.size().y + 6.0;
    painter.galley(pos, heading, TEXT_SECONDARY);
    if let Some(detail) = detail {
        pos.y = next_y;
        painter.galley(pos, detail, TEXT_MUTED);
    }
    let Some(label) = action_label else { return false };
    let mut area = rect;
    area.min.y = (rect.center().y + (text_h - button_h) * 0.5 + 10.0)
        .min(rect.bottom() - CTRL_H).max(rect.top());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(Layout::top_down(Align::Center)));
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child.add(pill_button(label, TEXT_PRIMARY)).clicked()
}

