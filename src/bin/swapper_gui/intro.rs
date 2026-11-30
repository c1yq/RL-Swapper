//! Startup OLED ASCII animation of the RL Swapper code-dove logo:
//! slow graceful wingbeats in the center, then a smooth big-to-small glide into the top-left corner.

use crate::*;
use std::f32::consts::TAU;

const GRID_COLS: usize = 56;
const GRID_ROWS: usize = 32;

/// Timeline (seconds):
/// - `0.00 .. 1.45`: Slow graceful flapping centered at full scale (`1.0x`), title reveal
/// - `1.45 .. 2.55`: Smooth cubic ease-in-out glide straight to top-left corner while shrinking rapidly
///                   (`1.0x -> 0.06x`), fading the black backdrop out and dissolving cleanly into the
///                   top-left titlebar logo with zero clipping under the titlebar
const PHASE_CENTER_END: f32 = 1.45;
const PHASE_GLIDE_END: f32 = 2.55;
const INTRO_TOTAL_DURATION: f32 = 2.55;
/// Slower, majestic wingbeat period (~1.18s per full flap cycle)
const FLAP_PERIOD_SECS: f32 = 1.18;

const GLYPHS_BRIGHT: &[u8] = b"@#%WMHXK8B";
const GLYPHS_MID: &[u8] = b"974SPVY2ZUFT";
const GLYPHS_SOFT: &[u8] = b"?+=;:/\\^~-.";

/// Pre-segmented 3-layer representation of `assets/logo.png` (left wing, right wing, body/head/tail)
/// so articulated wing flapping produces a clean, gap-free silhouette at every angle.
pub(crate) struct AsciiBirdIntro {
    started_at: Option<Instant>,
    img_w: u32,
    img_h: u32,
    /// `[r, g, b, weight]` (0..=255) for each layer
    body_layer: Vec<[u8; 4]>,
    left_wing_layer: Vec<[u8; 4]>,
    right_wing_layer: Vec<[u8; 4]>,
}

#[inline]
fn smoothstep_cubic(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl AsciiBirdIntro {
    pub(crate) fn new(logo_png_bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(logo_png_bytes).ok()?.to_rgba8();
        let sz = 160u32;
        let scaled = imageops::resize(&img, sz, sz, FilterType::Lanczos3);
        let n = (sz * sz) as usize;
        let mut body_layer = vec![[0u8; 4]; n];
        let mut left_wing_layer = vec![[0u8; 4]; n];
        let mut right_wing_layer = vec![[0u8; 4]; n];

        let left_piv = (0.540f32, 0.455f32);
        let right_piv = (0.595f32, 0.405f32);

        for y in 0..sz {
            let v = (y as f32 + 0.5) / sz as f32;
            for x in 0..sz {
                let u = (x as f32 + 0.5) / sz as f32;
                let p = scaled.get_pixel(x, y).0;
                let luma = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
                    * (p[3] as f32 / 255.0);
                if luma < 14.0 {
                    continue;
                }
                let w = luma.clamp(0.0, 255.0) as u8;
                let px = [p[0], p[1], p[2], w];
                let idx = (y * sz + x) as usize;

                let left_cut_y = 0.485 + (0.55 - u).max(0.0) * 0.40;
                let is_left_wing = u < 0.555 && v < left_cut_y;

                let right_cut_y = 0.408 + (0.63 - u).max(0.0) * 0.16;
                let is_right_wing = u >= 0.562 && v < right_cut_y;

                // Soft shoulder cap in body_layer so rotating wings never open a gap at the joint
                let dl = ((u - left_piv.0).powi(2) + (v - left_piv.1).powi(2)).sqrt();
                let dr = ((u - right_piv.0).powi(2) + (v - right_piv.1).powi(2)).sqrt();

                if is_left_wing {
                    left_wing_layer[idx] = px;
                    if dl < 0.052 {
                        body_layer[idx] = px;
                    }
                } else if is_right_wing {
                    right_wing_layer[idx] = px;
                    if dr < 0.042 {
                        body_layer[idx] = px;
                    }
                } else {
                    body_layer[idx] = px;
                }
            }
        }

        Some(Self {
            // Lazily started on the very first rendered frame so startup disk I/O never eats the animation
            started_at: None,
            img_w: sz,
            img_h: sz,
            body_layer,
            left_wing_layer,
            right_wing_layer,
        })
    }

    #[inline]
    fn sample_layer(&self, layer: &[[u8; 4]], u: f32, v: f32) -> [u8; 4] {
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return [0, 0, 0, 0];
        }
        let cx = ((u * self.img_w as f32) as i32).clamp(0, self.img_w as i32 - 1);
        let cy = ((v * self.img_h as f32) as i32).clamp(0, self.img_h as i32 - 1);
        // 3x3 max-luminance neighborhood filter bridges the tiny dark gaps between glyphs in assets/logo.png
        let mut best = [0u8; 4];
        for dy in -1..=1 {
            let ny = (cy + dy).clamp(0, self.img_h as i32 - 1) as u32;
            for dx in -1..=1 {
                let nx = (cx + dx).clamp(0, self.img_w as i32 - 1) as u32;
                let px = layer[(ny * self.img_w + nx) as usize];
                if px[3] > best[3] {
                    best = px;
                }
            }
        }
        best
    }

    #[inline]
    fn inv_rotate(u: f32, v: f32, piv: (f32, f32), angle: f32, y_scale: f32) -> (f32, f32) {
        let dx = u - piv.0;
        let dy = (v - piv.1) / y_scale.max(0.5);
        let (s, c) = angle.sin_cos();
        let rx = dx * c - dy * s;
        let ry = dx * s + dy * c;
        (piv.0 + rx, piv.1 + ry)
    }

    /// Computes `(scale, glide_progress)` for elapsed time `t`:
    /// - `scale`: `1.0` in center -> shrinks smoothly ahead of arrival (`1.00 -> 0.06`) so the bird
    ///   is already icon-sized before reaching the top-left corner and never clips under the titlebar.
    /// - `glide_progress`: `0.0` at center -> `1.0` at the top-left corner.
    pub(crate) fn motion_params(t: f32) -> (f32, f32) {
        let raw_glide = ((t - PHASE_CENTER_END) / (PHASE_GLIDE_END - PHASE_CENTER_END)).clamp(0.0, 1.0);
        let glide = smoothstep_cubic(raw_glide);
        let scale = 0.06 + (1.0 - glide).powf(1.55) * 0.94; // 1.00 -> 0.06
        (scale, glide)
    }

    /// Evaluates one ASCII grid cell `(col, row)` at elapsed time `t` seconds.
    pub(crate) fn sample_ascii_cell(&self, col: usize, row: usize, t: f32) -> Option<(char, u8, u8, u8)> {
        // Slow, smooth wingbeat (~1.18s per beat) that eases gracefully into the raised-wing logo pose on arrival
        let settle = smoothstep_cubic(((t - (PHASE_GLIDE_END - 0.35)) / 0.45).clamp(0.0, 1.0));
        let flap = 0.5 * (1.0 - (t * TAU / FLAP_PERIOD_SECS).cos()) * (1.0 - settle);

        let u = 0.14 + (col as f32 + 0.5) / GRID_COLS as f32 * 0.72;
        let v_raw = 0.04 + (row as f32 + 0.5) / GRID_ROWS as f32 * 0.78;
        let body_bob = (flap - 0.5) * 0.030;
        let v = v_raw - body_bob;

        let body_px = self.sample_layer(&self.body_layer, u, v);
        let (lu, lv) = Self::inv_rotate(u, v, (0.540, 0.455), flap * 1.12, 1.0 - 0.08 * flap);
        let lw_px = self.sample_layer(&self.left_wing_layer, lu, lv);
        let (ru, rv) = Self::inv_rotate(u, v, (0.595, 0.405), -flap * 0.90, 1.0 - 0.06 * flap);
        let rw_px = self.sample_layer(&self.right_wing_layer, ru, rv);

        let mut best = rw_px;
        if body_px[3] >= best[3] {
            best = body_px;
        }
        if lw_px[3] >= best[3] {
            best = lw_px;
        }

        let luma = best[3] as f32 / 255.0;
        if luma < 0.08 {
            return None;
        }

        // Gentle ~10 Hz ASCII code shimmer matching the slower wingbeat tempo
        let tick = (t * 10.0) as u32;
        let mut h = (col as u32).wrapping_mul(374_761_393)
            ^ (row as u32).wrapping_mul(668_265_263)
            ^ (tick.wrapping_mul(265_443_576));
        h ^= h >> 13;
        h = h.wrapping_mul(1_274_126_177);
        h ^= h >> 16;

        let glyph = if luma > 0.68 {
            GLYPHS_BRIGHT[(h as usize) % GLYPHS_BRIGHT.len()] as char
        } else if luma > 0.34 {
            GLYPHS_MID[(h as usize) % GLYPHS_MID.len()] as char
        } else {
            GLYPHS_SOFT[(h as usize) % GLYPHS_SOFT.len()] as char
        };

        let boost = (0.78 + 0.45 * luma).min(1.25);
        let r = (best[0] as f32 * boost).clamp(0.0, 255.0) as u8;
        let g = (best[1] as f32 * boost).clamp(0.0, 255.0) as u8;
        let b = (best[2] as f32 * boost).clamp(0.0, 255.0) as u8;
        Some((glyph, r, g, b))
    }

    /// Renders the fullscreen OLED startup overlay. Returns `true` while still playing, `false` when done/skipped.
    pub(crate) fn render(&mut self, ctx: &egui::Context) -> bool {
        let start = *self.started_at.get_or_insert_with(Instant::now);
        let t = start.elapsed().as_secs_f32();
        if t >= INTRO_TOTAL_DURATION {
            ctx.request_repaint();
            return false;
        }

        let skip_key = ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || i.key_pressed(egui::Key::Space)
                || i.key_pressed(egui::Key::Enter)
        });
        if skip_key {
            ctx.request_repaint();
            return false;
        }

        let fade_in = smoothstep_cubic((t / 0.22).clamp(0.0, 1.0));
        let (scale, glide) = Self::motion_params(t);
        // Dissolve cleanly during the final 18% of the glide right as the tiny bird meets the titlebar logo
        let bird_fade_out = 1.0 - smoothstep_cubic(((glide - 0.82) / 0.18).clamp(0.0, 1.0));
        let bird_alpha = fade_in * bird_fade_out;
        // Black backdrop fades out smoothly as the bird glides to the top-left corner, revealing the app underneath
        let bg_alpha = (1.0 - smoothstep_cubic(((glide - 0.08) / 0.82).clamp(0.0, 1.0))).clamp(0.0, 1.0);
        let bg_a = (bg_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        // Title fades out gently as the bird takes flight toward the corner
        let title_alpha = fade_in * (1.0 - smoothstep_cubic((glide / 0.45).clamp(0.0, 1.0)));

        let mut clicked_skip = false;
        egui::Area::new(egui::Id::new("rl_ascii_bird_intro"))
            .fixed_pos(egui::pos2(0.0, 0.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                if ui.allocate_rect(screen, Sense::click()).clicked() {
                    clicked_skip = true;
                }
                let painter = ui.painter();
                if bg_a > 0 {
                    painter.rect_filled(screen, Rounding::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, bg_a));
                }

                // Compute smooth big -> small font size and exact center -> top-left titlebar logo position
                let base_font_px = ((screen.height() * 0.62) / (GRID_ROWS as f32 * 1.18)).clamp(9.0, 15.0);
                let font_px = (base_font_px * scale).max(1.2);
                let font_id = FontId::monospace(font_px);
                let line_h = font_px * 1.16;

                // Measure real monospace advance width in egui so centering is pixel-exact
                let real_char_w = ctx.fonts(|f| f.glyph_width(&font_id, 'M')).max(font_px * 0.55);
                let block_w = GRID_COLS as f32 * real_char_w;
                let block_h = GRID_ROWS as f32 * line_h;

                // Start dead-center, glide cleanly straight into the top-left corner without ever clipping under the titlebar
                let start_cx = screen.center().x;
                let start_cy = screen.center().y - 22.0;
                let target_cx = screen.left() + 16.0;
                let target_cy = screen.top() + (block_h * 0.5).max(8.0);
                let cur_cx = start_cx + (target_cx - start_cx) * glide;
                let cur_cy = (start_cy + (target_cy - start_cy) * glide).max(screen.top() + block_h * 0.5);

                let origin_x = (cur_cx - block_w * 0.5).max(screen.left() + 4.0);
                let origin_y = cur_cy - block_h * 0.5;

                // Downsample rows/cols progressively when small so tiny corner bird stays crisp & fast
                let step = if font_px < 2.4 {
                    3usize
                } else if font_px < 4.5 {
                    2usize
                } else {
                    1usize
                };
                let render_font = FontId::monospace(font_px * step as f32);
                let render_line_h = line_h * step as f32;

                for row in (0..GRID_ROWS).step_by(step) {
                    let mut job = egui::text::LayoutJob::default();
                    let mut run_col: Option<Color32> = None;
                    let mut run_buf = String::with_capacity(GRID_COLS);

                    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, col: Color32, fid: &FontId| {
                        if !buf.is_empty() {
                            job.append(
                                buf,
                                0.0,
                                egui::TextFormat {
                                    font_id: fid.clone(),
                                    color: col,
                                    ..Default::default()
                                },
                            );
                            buf.clear();
                        }
                    };

                    for col in (0..GRID_COLS).step_by(step) {
                        let (ch, c32) = match self.sample_ascii_cell(col, row, t) {
                            Some((g, r, gr, b)) => (
                                g,
                                Color32::from_rgba_unmultiplied(r, gr, b, (bird_alpha * 255.0).round() as u8),
                            ),
                            None => (' ', Color32::TRANSPARENT),
                        };
                        if run_col != Some(c32) {
                            if let Some(prev) = run_col {
                                flush(&mut job, &mut run_buf, prev, &render_font);
                            }
                            run_col = Some(c32);
                        }
                        run_buf.push(ch);
                    }
                    if let Some(prev) = run_col {
                        flush(&mut job, &mut run_buf, prev, &render_font);
                    }

                    let galley = ctx.fonts(|f| f.layout_job(job));
                    painter.galley(
                        egui::pos2(origin_x, origin_y + (row / step) as f32 * render_line_h),
                        galley,
                        Color32::WHITE,
                    );
                }

                // Typewriter title reveal underneath the centered dove (fades cleanly before the glide)
                if title_alpha > 0.02 {
                    let full_title = "R L   S W A P P E R";
                    let shown_chars = ((t / 0.65).clamp(0.0, 1.0) * full_title.len() as f32).round() as usize;
                    let title_slice = &full_title[..shown_chars.min(full_title.len())];
                    let title_a = (title_alpha * 245.0).round() as u8;
                    let sub_a = (title_alpha * 130.0).round() as u8;
                    let base_block_h = GRID_ROWS as f32 * (base_font_px * 1.16);
                    let title_y = start_cy + base_block_h * 0.5 + 18.0;

                    painter.text(
                        egui::pos2(start_cx, title_y),
                        egui::Align2::CENTER_CENTER,
                        title_slice,
                        FontId::monospace(15.0),
                        Color32::from_rgba_unmultiplied(245, 245, 247, title_a),
                    );
                    painter.text(
                        egui::pos2(start_cx, title_y + 20.0),
                        egui::Align2::CENTER_CENTER,
                        format!("v{}  //  CLICK OR ESC TO SKIP", CURRENT_APP_VERSION),
                        FontId::monospace(9.5),
                        Color32::from_rgba_unmultiplied(128, 132, 146, sub_a),
                    );
                }
            });

        if clicked_skip {
            ctx.request_repaint();
            return false;
        }
        ctx.request_repaint_after(Duration::from_millis(16));
        true
    }
}
