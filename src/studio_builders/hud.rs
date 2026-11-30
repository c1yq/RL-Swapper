//! Custom HUD builder (Boost Meter + Scoreboard across `GFX_Hud_SF.upk`, `GFX_HudMatchInfo_SF.upk`, `Startup.upk`) & live preview.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::decal_project::*;
#[allow(unused_imports)]
use super::sky::*;
#[allow(unused_imports)]
use super::flags_loading::*;
#[allow(unused_imports)]
use super::ball_presets::*;

// ── 2. Custom HUD Builder (Boost Meter + Scoreboard) ─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoostLook {
    pub start_rgb: [u8; 3],
    pub end_rgb: [u8; 3],
    pub ring_rgb: [u8; 3],
    pub disc_rgb: [u8; 3],
    pub disc_opacity: f32,
    pub stripes: bool,
    pub shadow: bool,
    pub snow: bool,
}

impl Default for BoostLook {
    fn default() -> Self {
        Self {
            start_rgb: [56, 189, 248],
            end_rgb: [112, 243, 152],
            ring_rgb: [240, 244, 250],
            disc_rgb: [9, 10, 14],
            disc_opacity: 0.88,
            stripes: true,
            shadow: true,
            snow: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreLook {
    pub panel_rgb: [u8; 3],
    pub panel_opacity: f32,
    pub accent_rgb: [u8; 3],
    pub stripes: bool,
    pub snow: bool,
}

impl Default for ScoreLook {
    fn default() -> Self {
        Self {
            panel_rgb: [10, 32, 30],
            panel_opacity: 0.92,
            accent_rgb: [112, 243, 152],
            stripes: true,
            snow: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudStudioConfig {
    pub preset_name: String,
    pub enable_boost: bool,
    pub enable_score: bool,
    pub boost: BoostLook,
    pub score: ScoreLook,
}

impl Default for HudStudioConfig {
    fn default() -> Self {
        Self::preset("Cyber Mint")
    }
}

impl HudStudioConfig {
    pub const PRESETS: [&'static str; 6] = [
        "Cyber Mint",
        "OLED Stealth",
        "Solar Gold",
        "Crimson Pulse",
        "Glacier Frost",
        "Violet Synth",
    ];

    pub fn preset(name: &str) -> Self {
        match name {
            "OLED Stealth" => Self {
                preset_name: name.into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook {
                    start_rgb: [190, 195, 210],
                    end_rgb: [245, 246, 250],
                    ring_rgb: [110, 115, 130],
                    disc_rgb: [5, 5, 7],
                    disc_opacity: 0.94,
                    stripes: false,
                    shadow: true,
                    snow: false,
                },
                score: ScoreLook {
                    panel_rgb: [10, 11, 15],
                    panel_opacity: 0.95,
                    accent_rgb: [242, 244, 250],
                    stripes: false,
                    snow: false,
                },
            },
            "Solar Gold" => Self {
                preset_name: name.into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook {
                    start_rgb: [245, 158, 11],
                    end_rgb: [253, 224, 71],
                    ring_rgb: [254, 240, 138],
                    disc_rgb: [14, 11, 8],
                    disc_opacity: 0.88,
                    stripes: true,
                    shadow: true,
                    snow: false,
                },
                score: ScoreLook {
                    panel_rgb: [36, 25, 8],
                    panel_opacity: 0.92,
                    accent_rgb: [253, 224, 71],
                    stripes: true,
                    snow: false,
                },
            },
            "Crimson Pulse" => Self {
                preset_name: name.into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook {
                    start_rgb: [225, 29, 72],
                    end_rgb: [251, 113, 133],
                    ring_rgb: [255, 228, 230],
                    disc_rgb: [15, 8, 11],
                    disc_opacity: 0.90,
                    stripes: true,
                    shadow: true,
                    snow: false,
                },
                score: ScoreLook {
                    panel_rgb: [40, 11, 18],
                    panel_opacity: 0.92,
                    accent_rgb: [251, 79, 108],
                    stripes: true,
                    snow: false,
                },
            },
            "Glacier Frost" => Self {
                preset_name: name.into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook {
                    start_rgb: [56, 189, 248],
                    end_rgb: [224, 242, 254],
                    ring_rgb: [240, 249, 255],
                    disc_rgb: [8, 15, 26],
                    disc_opacity: 0.85,
                    stripes: false,
                    shadow: true,
                    snow: true,
                },
                score: ScoreLook {
                    panel_rgb: [14, 36, 62],
                    panel_opacity: 0.90,
                    accent_rgb: [148, 224, 255],
                    stripes: false,
                    snow: true,
                },
            },
            "Violet Synth" => Self {
                preset_name: name.into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook {
                    start_rgb: [139, 92, 246],
                    end_rgb: [236, 72, 153],
                    ring_rgb: [245, 208, 254],
                    disc_rgb: [12, 8, 20],
                    disc_opacity: 0.88,
                    stripes: true,
                    shadow: true,
                    snow: false,
                },
                score: ScoreLook {
                    panel_rgb: [30, 14, 46],
                    panel_opacity: 0.92,
                    accent_rgb: [216, 148, 255],
                    stripes: true,
                    snow: false,
                },
            },
            _ => Self {
                preset_name: "Cyber Mint".into(),
                enable_boost: true,
                enable_score: true,
                boost: BoostLook::default(),
                score: ScoreLook::default(),
            },
        }
    }
}

pub const HUD_PACKAGES: [&str; 5] = [
    "GFX_Hud_SF.upk",
    "GFx_ReplayHud_SF.upk",
    "GFX_SpectatorHud_SF.upk",
    "GFX_HudMatchInfo_SF.upk",
    "Startup.upk",
];

pub(super) fn pixel_snow_sparkle(x: u32, y: u32) -> f32 {
    let h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)).wrapping_mul(1274126177);
    if (h & 0x1FF) == 0x155 {
        0.55
    } else {
        0.0
    }
}

pub(super) fn style_boost_sprite(orig: Option<&RgbaImage>, w: u32, h: u32, role: &str, look: &BoostLook) -> RgbaImage {
    let base = orig
        .map(|im| {
            if im.dimensions() == (w, h) {
                im.clone()
            } else {
                imageops::resize(im, w, h, FilterType::Lanczos3)
            }
        })
        .unwrap_or_else(|| {
            // Clean radial procedural fallback if `.tfc` is absent (e.g. unit test)
            let cx = w as f32 * 0.5;
            let cy = h as f32 * 0.5;
            let r_max = w.min(h) as f32 * 0.46;
            RgbaImage::from_fn(w, h, |x, y| {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r_max.max(1.0);
                if role.contains("background") {
                    if d <= 1.0 {
                        Rgba([30, 32, 40, 225])
                    } else {
                        Rgba([0, 0, 0, 0])
                    }
                } else if (0.72..=0.98).contains(&d) {
                    Rgba([255, 255, 255, 245])
                } else {
                    Rgba([0, 0, 0, 0])
                }
            })
        });

    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let r_norm_div = (w.min(h) as f32 * 0.48).max(1.0);

    RgbaImage::from_fn(w, h, |x, y| {
        let src = base.get_pixel(x, y).0;
        if src[3] == 0 {
            return Rgba([0, 0, 0, 0]);
        }
        let dx = x as f32 - cx;
        let dy = y as f32 - cy;
        let r = (dx * dx + dy * dy).sqrt() / r_norm_div;
        let t = ((dx / r_norm_div) * 0.5 + 0.5).clamp(0.0, 1.0);
        let stripe = if look.stripes && ((x + y) / 6) % 2 == 0 { 0.88 } else { 1.0 };
        let snow = if look.snow { pixel_snow_sparkle(x, y) } else { 0.0 };

        if role.contains("background") {
            let is_outer_ring = r > 0.84;
            let rgb = if is_outer_ring {
                [
                    (look.ring_rgb[0] as f32 * 0.75) as u8,
                    (look.ring_rgb[1] as f32 * 0.75) as u8,
                    (look.ring_rgb[2] as f32 * 0.75) as u8,
                ]
            } else {
                look.disc_rgb
            };
            let nr = (rgb[0] as f32 * stripe + snow * 200.0).clamp(0.0, 255.0) as u8;
            let ng = (rgb[1] as f32 * stripe + snow * 215.0).clamp(0.0, 255.0) as u8;
            let nb = (rgb[2] as f32 * stripe + snow * 255.0).clamp(0.0, 255.0) as u8;
            let na = if is_outer_ring {
                src[3]
            } else {
                ((src[3] as f32) * look.disc_opacity.clamp(0.05, 1.0)).clamp(0.0, 255.0) as u8
            };
            Rgba([nr, ng, nb, if look.shadow || r <= 0.96 { na } else { na / 2 }])
        } else {
            // BoostMeter_Fill / FillTintablePortion / Glow
            let lum = (0.299 * src[0] as f32 + 0.587 * src[1] as f32 + 0.114 * src[2] as f32) / 255.0;
            let gain = (0.55 + 0.45 * lum) * stripe;
            let gr = look.start_rgb[0] as f32 * (1.0 - t) + look.end_rgb[0] as f32 * t;
            let gg = look.start_rgb[1] as f32 * (1.0 - t) + look.end_rgb[1] as f32 * t;
            let gb = look.start_rgb[2] as f32 * (1.0 - t) + look.end_rgb[2] as f32 * t;
            Rgba([
                (gr * gain + snow * 220.0).clamp(0.0, 255.0) as u8,
                (gg * gain + snow * 230.0).clamp(0.0, 255.0) as u8,
                (gb * gain + snow * 255.0).clamp(0.0, 255.0) as u8,
                src[3],
            ])
        }
    })
}

pub(super) fn style_score_sprite(orig: Option<&RgbaImage>, w: u32, h: u32, role: &str, look: &ScoreLook) -> RgbaImage {
    let base = orig
        .map(|im| {
            if im.dimensions() == (w, h) {
                im.clone()
            } else {
                imageops::resize(im, w, h, FilterType::Lanczos3)
            }
        })
        .unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([200, 200, 200, 235])));

    let is_accent = role.contains("div")
        || role.contains("highlight")
        || role.contains("glow")
        || role.contains("border")
        || role.contains("overlay");

    // Precompute opaque-shape bounding box & per-pixel distance to the real sprite silhouette.
    // Rocket League's `MatchTimer_Background`, `TeamScoreView_Background`, `TeamName_Background`,
    // and `TrainingView_Background_v2` all have 16–32px of transparent padding on all sides, so
    // checking `y < 3` on texture bounds missed every visible pixel and drew zero accent borders!
    let mut min_y = h;
    let mut max_y = 0u32;
    let mut opaque_mask = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let a = base.get_pixel(x, y).0[3];
            if a >= 40 {
                opaque_mask[(y * w + x) as usize] = true;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    let span_y = max_y.saturating_sub(min_y).max(1) as f32;
    let edge_px: i32 = if h <= 64 { 3 } else { 4 };
    let glow_px: i32 = if h <= 64 { 7 } else { 10 };

    let dist_to_edge = |x: u32, y: u32| -> i32 {
        let mut best = glow_px + 1;
        // Check vertical & horizontal distance to any transparent pixel (or top/bottom texture edge)
        for d in 1..=glow_px {
            let mut hit = false;
            if y < d as u32 || y + (d as u32) >= h {
                hit = true;
            } else {
                let up = ((y - d as u32) * w + x) as usize;
                let dn = ((y + d as u32) * w + x) as usize;
                if !opaque_mask[up] || !opaque_mask[dn] {
                    hit = true;
                }
            }
            if !hit && x >= d as u32 && x + (d as u32) < w {
                let lf = (y * w + (x - d as u32)) as usize;
                let rt = (y * w + (x + d as u32)) as usize;
                if !opaque_mask[lf] || !opaque_mask[rt] {
                    hit = true;
                }
            }
            if hit {
                best = d;
                break;
            }
        }
        best
    };

    RgbaImage::from_fn(w, h, |x, y| {
        let src = base.get_pixel(x, y).0;
        if src[3] == 0 {
            return Rgba([0, 0, 0, 0]);
        }
        let stripe: f32 = if look.stripes && ((x + y) / 6) % 2 == 0 { 0.80 } else { 1.08 };
        let snow = if look.snow { pixel_snow_sparkle(x, y) } else { 0.0 };

        if is_accent {
            let lum = (0.299 * src[0] as f32 + 0.587 * src[1] as f32 + 0.114 * src[2] as f32) / 255.0;
            let boost = (0.72 + 0.35 * lum) * stripe.min(1.0);
            return Rgba([
                (look.accent_rgb[0] as f32 * boost + snow * 235.0).clamp(0.0, 255.0) as u8,
                (look.accent_rgb[1] as f32 * boost + snow * 242.0).clamp(0.0, 255.0) as u8,
                (look.accent_rgb[2] as f32 * boost + snow * 255.0).clamp(0.0, 255.0) as u8,
                src[3],
            ]);
        }

        // True silhouette border + inner neon glow + vibrant gradient body fill
        let d = if src[3] >= 40 { dist_to_edge(x, y) } else { 1 };
        let fy = ((y.saturating_sub(min_y)) as f32 / span_y).clamp(0.0, 1.0);
        let top_bot_sheen = (1.0 - (fy * 2.0 - 1.0).abs()).powf(0.75); // brighter accent gradient near edges
        let accent_mix = if d <= edge_px {
            0.94
        } else if d <= glow_px {
            let t = 1.0 - (d - edge_px) as f32 / (glow_px - edge_px).max(1) as f32;
            0.22 + 0.42 * t
        } else {
            0.16 + 0.16 * (1.0 - top_bot_sheen)
        };

        let r = look.panel_rgb[0] as f32 * (1.0 - accent_mix) + look.accent_rgb[0] as f32 * accent_mix;
        let g = look.panel_rgb[1] as f32 * (1.0 - accent_mix) + look.accent_rgb[1] as f32 * accent_mix;
        let b = look.panel_rgb[2] as f32 * (1.0 - accent_mix) + look.accent_rgb[2] as f32 * accent_mix;

        let alpha = if d <= edge_px && src[3] >= 40 {
            (src[3] as f32).max(230.0)
        } else {
            (src[3] as f32) * look.panel_opacity.clamp(0.15, 1.0)
        };

        Rgba([
            (r * stripe + snow * 235.0).clamp(0.0, 255.0) as u8,
            (g * stripe + snow * 242.0).clamp(0.0, 255.0) as u8,
            (b * stripe + snow * 255.0).clamp(0.0, 255.0) as u8,
            alpha.clamp(0.0, 255.0) as u8,
        ])
    })
}

/// Renders a crisp 2D preview of the Custom HUD (top Scoreboard + bottom-right Boost Meter).
pub fn render_hud_live_preview(cfg: &HudStudioConfig, width: u32, height: u32) -> RgbaImage {
    let w = width.max(320);
    let h = height.max(180);
    let mut canvas = RgbaImage::from_fn(w, h, |x, y| {
        let fx = x as f32 / w as f32;
        let fy = y as f32 / h as f32;
        let r = (12.0 + 14.0 * (1.0 - fy) + 8.0 * fx) as u8;
        let g = (15.0 + 18.0 * (1.0 - fy)) as u8;
        let b = (24.0 + 22.0 * (1.0 - fy)) as u8;
        Rgba([r, g, b, 255])
    });

    // Subtle pitch center circle lines
    let mid_x = w as i32 / 2;
    let pitch_y = (h as f32 * 0.72) as i32;
    for x in 16..(w - 16) {
        canvas.put_pixel(x, pitch_y as u32, Rgba([34, 42, 58, 255]));
    }

    // 1. Top Scoreboard Preview
    if cfg.enable_score {
        let sb_w = (w as f32 * 0.56) as u32;
        let sb_h = 38u32;
        let sb_x = (w - sb_w) / 2;
        let sb_y = 16u32;
        for y in sb_y..(sb_y + sb_h) {
            for x in sb_x..(sb_x + sb_w) {
                let rel_x = (x - sb_x) as f32 / sb_w as f32;
                let stripe = if cfg.score.stripes && ((x + y) / 5) % 2 == 0 { 0.88 } else { 1.0 };
                let is_border = y == sb_y || y + 1 == sb_y + sb_h || x == sb_x || x + 1 == sb_x + sb_w;
                let is_center = (0.38..=0.62).contains(&rel_x);
                let col = if is_border {
                    cfg.score.accent_rgb
                } else if is_center {
                    cfg.score.panel_rgb
                } else if rel_x < 0.38 {
                    [
                        ((cfg.score.panel_rgb[0] as u16 + 28) / 2) as u8,
                        ((cfg.score.panel_rgb[1] as u16 + 96) / 2) as u8,
                        ((cfg.score.panel_rgb[2] as u16 + 210) / 2) as u8,
                    ]
                } else {
                    [
                        ((cfg.score.panel_rgb[0] as u16 + 220) / 2) as u8,
                        ((cfg.score.panel_rgb[1] as u16 + 110) / 2) as u8,
                        ((cfg.score.panel_rgb[2] as u16 + 28) / 2) as u8,
                    ]
                };
                let a = if is_border { 0.95 } else { cfg.score.panel_opacity.clamp(0.15, 1.0) };
                let dst = canvas.get_pixel(x, y).0;
                canvas.put_pixel(
                    x,
                    y,
                    Rgba([
                        (col[0] as f32 * stripe * a + dst[0] as f32 * (1.0 - a)) as u8,
                        (col[1] as f32 * stripe * a + dst[1] as f32 * (1.0 - a)) as u8,
                        (col[2] as f32 * stripe * a + dst[2] as f32 * (1.0 - a)) as u8,
                        255,
                    ]),
                );
            }
        }
        draw_text_5x7(&mut canvas, "BLUE  2", sb_x + 14, sb_y + 12, 2, Rgba([244, 246, 252, 255]));
        draw_text_5x7(&mut canvas, "3:42", (mid_x - 22).max(0) as u32, sb_y + 12, 2, Rgba([cfg.score.accent_rgb[0], cfg.score.accent_rgb[1], cfg.score.accent_rgb[2], 255]));
        draw_text_5x7(&mut canvas, "1  ORNG", sb_x + sb_w - 96, sb_y + 12, 2, Rgba([244, 246, 252, 255]));
    }

    // 2. Bottom-Right Radial Boost Meter Preview
    if cfg.enable_boost {
        let rad = (h as f32 * 0.27).clamp(38.0, 68.0);
        let cx = w as f32 - rad - 28.0;
        let cy = h as f32 - rad - 22.0;
        let x0 = (cx - rad - 8.0).max(0.0) as u32;
        let x1 = (cx + rad + 8.0).min((w - 1) as f32) as u32;
        let y0 = (cy - rad - 8.0).max(0.0) as u32;
        let y1 = (cy + rad + 8.0).min((h - 1) as f32) as u32;

        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let d = (dx * dx + dy * dy).sqrt() / rad;
                if d > 1.08 {
                    continue;
                }
                let angle_deg = dy.atan2(dx).to_degrees(); // -180..180
                let dst = canvas.get_pixel(x, y).0;
                let stripe = if cfg.boost.stripes && ((x + y) / 5) % 2 == 0 { 0.88 } else { 1.0 };

                if d <= 0.74 {
                    let a = cfg.boost.disc_opacity.clamp(0.10, 1.0);
                    canvas.put_pixel(
                        x,
                        y,
                        Rgba([
                            (cfg.boost.disc_rgb[0] as f32 * stripe * a + dst[0] as f32 * (1.0 - a)) as u8,
                            (cfg.boost.disc_rgb[1] as f32 * stripe * a + dst[1] as f32 * (1.0 - a)) as u8,
                            (cfg.boost.disc_rgb[2] as f32 * stripe * a + dst[2] as f32 * (1.0 - a)) as u8,
                            255,
                        ]),
                    );
                } else if d <= 0.95 {
                    // 270-degree boost arc (gap at bottom-left 100..160 deg)
                    let in_arc = !(105.0..=165.0).contains(&angle_deg);
                    let col = if in_arc {
                        let t = ((dx / rad) * 0.5 + 0.5).clamp(0.0, 1.0);
                        [
                            (cfg.boost.start_rgb[0] as f32 * (1.0 - t) + cfg.boost.end_rgb[0] as f32 * t) as u8,
                            (cfg.boost.start_rgb[1] as f32 * (1.0 - t) + cfg.boost.end_rgb[1] as f32 * t) as u8,
                            (cfg.boost.start_rgb[2] as f32 * (1.0 - t) + cfg.boost.end_rgb[2] as f32 * t) as u8,
                        ]
                    } else {
                        [36, 40, 52]
                    };
                    canvas.put_pixel(
                        x,
                        y,
                        Rgba([
                            (col[0] as f32 * stripe) as u8,
                            (col[1] as f32 * stripe) as u8,
                            (col[2] as f32 * stripe) as u8,
                            255,
                        ]),
                    );
                } else if d <= 1.02 {
                    canvas.put_pixel(x, y, Rgba([cfg.boost.ring_rgb[0], cfg.boost.ring_rgb[1], cfg.boost.ring_rgb[2], 255]));
                }
            }
        }
        draw_text_5x7(
            &mut canvas,
            "100",
            (cx as i32 - 25).max(0) as u32,
            (cy as i32 - 10).max(0) as u32,
            3,
            Rgba([cfg.boost.end_rgb[0], cfg.boost.end_rgb[1], cfg.boost.end_rgb[2], 255]),
        );
        draw_text_5x7(
            &mut canvas,
            "BOOST",
            (cx as i32 - 15).max(0) as u32,
            (cy as i32 + 16).max(0) as u32,
            1,
            Rgba([180, 186, 204, 255]),
        );
    }

    canvas
}

pub(super) fn read_tex2d_native_dims(upk: &UnpackedUpk, exp_idx: usize) -> (u32, u32) {
    if let Some((sx, sy, _, _)) = inspect_texture2d_meta(upk, exp_idx) {
        if sx >= 4 && sy >= 4 {
            return (sx, sy);
        }
    }
    let exp = &upk.exports[exp_idx];
    let props = find_export_properties(upk, exp, &upk.file_bytes);
    let mut sx = 256u32;
    let mut sy = 256u32;
    for p in props {
        if p.name == "SizeX" && p.size == 4 {
            sx = read_i32_le(&upk.file_bytes, exp.serial_offset + p.value_offset).clamp(4, 4096) as u32;
        } else if p.name == "SizeY" && p.size == 4 {
            sy = read_i32_le(&upk.file_bytes, exp.serial_offset + p.value_offset).clamp(4, 4096) as u32;
        }
    }
    (sx, sy)
}

/// Applies `HudStudioConfig` across `GFX_Hud_SF.upk`, `GFx_ReplayHud_SF.upk`, `GFX_SpectatorHud_SF.upk`,
/// and `GFX_HudMatchInfo_SF.upk` by rewriting each Scaleform UI texture's single inline mip **in-place**
/// at its exact native dimensions (preserving non-power-of-two `236x176`, `124x120`, and `MipCount = 1`).
pub fn build_custom_hud(cooked_dir: &Path, cfg: &HudStudioConfig) -> Result<(String, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    if !cfg.enable_boost && !cfg.enable_score {
        return Err("Enable Boost Meter and/or Scoreboard before applying HUD.".into());
    }

    let mut modified_pkgs = Vec::new();
    let mut total_sprites = 0usize;

    if cfg.enable_boost || cfg.enable_score {
        let hud_pkgs: &[&str] = if cfg.enable_boost {
            &["GFX_Hud_SF.upk", "GFx_ReplayHud_SF.upk", "GFX_SpectatorHud_SF.upk"]
        } else {
            &["GFX_Hud_SF.upk"]
        };
        for &pkg_name in hud_pkgs {
            let pkg_path = cooked_dir.join(pkg_name);
            if !pkg_path.is_file() {
                continue;
            }
            let bak = bak_path_for(&pkg_path);
            let pristine = if bak.is_file() { bak.clone() } else { pkg_path.clone() };
            let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;
            let mut mod_bytes = upk.file_bytes.clone();
            let mut replacements = Vec::new();
            let mut added_names = Vec::new();
            let mut pkg_hits = 0usize;

            for (idx, exp) in upk.exports.iter().enumerate() {
                if upk.export_class_name(exp) != "Texture2D" {
                    continue;
                }
                let obj_low = upk.resolve_name(exp.object_name).to_lowercase();
                let is_boost_tex = cfg.enable_boost
                    && matches!(
                        obj_low.as_str(),
                        "boostmeter_background"
                            | "boostmeter_fill"
                            | "boostmeter_filltintableportion"
                            | "boostmeter_glow"
                    );
                let is_training_bar_tex = cfg.enable_score
                    && pkg_name == "GFX_Hud_SF.upk"
                    && matches!(
                        obj_low.as_str(),
                        "trainingview_background"
                            | "trainingview_background_v2"
                            | "trainingview_timebackground"
                            | "trainingview_timerbackground_v2"
                            | "trainingview_glow"
                            | "highlight_center"
                            | "bluegradientoverlay"
                    );
                if is_boost_tex || is_training_bar_tex {
                    let (tw, th) = read_tex2d_native_dims(&upk, idx);
                    let orig_im = decode_texture2d_export(&upk, idx, Some(cooked_dir));
                    let styled = if is_boost_tex {
                        style_boost_sprite(orig_im.as_ref(), tw, th, &obj_low, &cfg.boost)
                    } else {
                        style_score_sprite(orig_im.as_ref(), tw, th, &obj_low, &cfg.score)
                    };
                    if patch_single_inline_mip_in_place(&upk, idx, &mut mod_bytes, &styled).is_ok() {
                        pkg_hits += 1;
                    } else {
                        let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                        let (new_ser, _, _) = build_single_mip_texture2d_serial_with_names(
                            &upk,
                            orig_ser,
                            &styled,
                            tw,
                            th,
                            true,
                            &mut added_names,
                        )?;
                        replacements.push((idx, new_ser));
                        pkg_hits += 1;
                    }
                }
            }

            if pkg_hits > 0 {
                let built = if replacements.is_empty() {
                    rebuild_upk_selective_chunks_to_vec(&orig_raw, &upk, &mod_bytes, &upk.key)?
                } else {
                    rebuild_upk_with_mod_resized_added_and_names_to_vec(
                        &orig_raw,
                        &upk,
                        &mod_bytes,
                        &replacements,
                        &[],
                        &added_names,
                        &upk.key,
                    )?
                };
                verify_written_upk(&built, &pkg_path, None)?;
                ensure_pristine_before_swap(&pkg_path)?;
                fs::write(&pkg_path, built).map_err(|e| e.to_string())?;
                modified_pkgs.push(pkg_name.to_string());
                total_sprites += pkg_hits;
            }
        }
    }

    if cfg.enable_score {
        let pkg_name = "GFX_HudMatchInfo_SF.upk";
        let pkg_path = cooked_dir.join(pkg_name);
        if pkg_path.is_file() {
            let bak = bak_path_for(&pkg_path);
            let pristine = if bak.is_file() { bak.clone() } else { pkg_path.clone() };
            let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;
            let mut mod_bytes = upk.file_bytes.clone();
            let mut replacements = Vec::new();
            let mut added_names = Vec::new();
            let mut pkg_hits = 0usize;

            for (idx, exp) in upk.exports.iter().enumerate() {
                if upk.export_class_name(exp) != "Texture2D" {
                    continue;
                }
                let obj_low = upk.resolve_name(exp.object_name).to_lowercase();
                if matches!(
                    obj_low.as_str(),
                    "matchtimer_background"
                        | "matchtimer_captionbackground"
                        | "matchtimer_safezoneborder"
                        | "teamscoreview_background"
                        | "teamname_background"
                        | "teamscoreview_div"
                        | "teamscoreview_glow"
                        | "highlight_center_scoreboard"
                        | "highlight_side_scoreboard"
                        | "statticker_backgroundfull"
                        | "statticker_backgroundhalf"
                        | "scorereplayframe"
                        | "icon_scoreassist"
                        | "icon_scorespeed"
                        | "icon_scoretime"
                ) {
                    let (tw, th) = read_tex2d_native_dims(&upk, idx);
                    let orig_im = decode_texture2d_export(&upk, idx, Some(cooked_dir));
                    let role = if obj_low.starts_with("icon_") { "highlight" } else { obj_low.as_str() };
                    let styled = style_score_sprite(orig_im.as_ref(), tw, th, role, &cfg.score);
                    if patch_single_inline_mip_in_place(&upk, idx, &mut mod_bytes, &styled).is_ok() {
                        pkg_hits += 1;
                    } else {
                        let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                        let (new_ser, _, _) = build_single_mip_texture2d_serial_with_names(
                            &upk,
                            orig_ser,
                            &styled,
                            tw,
                            th,
                            true,
                            &mut added_names,
                        )?;
                        replacements.push((idx, new_ser));
                        pkg_hits += 1;
                    }
                }
            }

            if pkg_hits > 0 {
                let built = if replacements.is_empty() {
                    rebuild_upk_selective_chunks_to_vec(&orig_raw, &upk, &mod_bytes, &upk.key)?
                } else {
                    rebuild_upk_with_mod_resized_added_and_names_to_vec(
                        &orig_raw,
                        &upk,
                        &mod_bytes,
                        &replacements,
                        &[],
                        &added_names,
                        &upk.key,
                    )?
                };
                verify_written_upk(&built, &pkg_path, None)?;
                ensure_pristine_before_swap(&pkg_path)?;
                fs::write(&pkg_path, built).map_err(|e| e.to_string())?;
                modified_pkgs.push(pkg_name.to_string());
                total_sprites += pkg_hits;
            }
        }

        // Also patch Rocket League's real shared Scoreboard textures inside `Startup.upk`
        // (`gfx_shared.TeamPanel`, `ScoreBox_Tile*`, `Scoreboard_PlayerStrip`,
        // `Scoreboard_BackgroundShadow`, `Scoreboard_TeamBackgroundGlow`, `Scoreboard_ViralBorder`).
        // Strictly in-place single-mip patching + selective chunk rebuild so `Startup.upk` headers
        // and all untouched chunks remain 100% byte-identical and crash-free!
        let startup_path = cooked_dir.join("Startup.upk");
        if startup_path.is_file() {
            let bak = bak_path_for(&startup_path);
            let pristine = if bak.is_file() { bak.clone() } else { startup_path.clone() };
            if let Ok((upk, orig_raw)) = unpack_upk_from_disk(&pristine) {
                let mut mod_bytes = upk.file_bytes.clone();
                let mut pkg_hits = 0usize;
                for (idx, exp) in upk.exports.iter().enumerate() {
                    if upk.export_class_name(exp) != "Texture2D" {
                        continue;
                    }
                    let fp_low = upk.full_export_path(idx + 1).to_lowercase();
                    if !fp_low.starts_with("gfx_shared.") {
                        continue;
                    }
                    let obj_low = upk.resolve_name(exp.object_name).to_lowercase();
                    if matches!(
                        obj_low.as_str(),
                        "teampanel"
                            | "teampanel_glow"
                            | "scorebox_tile"
                            | "scorebox_tile_active"
                            | "scorebox_tile_active_end"
                            | "scorebox_tile_end"
                            | "scoreboard_playerstrip"
                            | "scoreboard_backgroundshadow"
                            | "scoreboard_teambackgroundglow"
                            | "scoreboard_viralborder"
                    ) {
                        let (tw, th) = read_tex2d_native_dims(&upk, idx);
                        let orig_im = decode_texture2d_export(&upk, idx, Some(cooked_dir));
                        let role = if obj_low.contains("active") || obj_low.contains("glow") || obj_low.contains("border") {
                            "highlight"
                        } else {
                            obj_low.as_str()
                        };
                        let styled = style_score_sprite(orig_im.as_ref(), tw, th, role, &cfg.score);
                        if patch_single_inline_mip_in_place(&upk, idx, &mut mod_bytes, &styled).is_ok() {
                            pkg_hits += 1;
                        }
                    }
                }
                if pkg_hits > 0 {
                    let built = rebuild_upk_selective_chunks_to_vec(&orig_raw, &upk, &mod_bytes, &upk.key)?;
                    verify_written_upk(&built, &startup_path, None)?;
                    ensure_pristine_before_swap(&startup_path)?;
                    fs::write(&startup_path, built).map_err(|e| e.to_string())?;
                    modified_pkgs.push("Startup.upk".to_string());
                    total_sprites += pkg_hits;
                }
            }
        }
    }

    if !cfg.enable_boost {
        let _ = restore_single_package(&cooked_dir.join("GFX_Hud_SF.upk"));
    }
    if !cfg.enable_score {
        for pkg in [
            "GFX_HudMatchInfo_SF.upk",
            "GFx_ReplayHud_SF.upk",
            "GFX_SpectatorHud_SF.upk",
            "Startup.upk",
        ] {
            let _ = restore_single_package(&cooked_dir.join(pkg));
        }
    }

    if modified_pkgs.is_empty() {
        return Err("HUD packages (GFX_Hud_SF.upk / GFX_HudMatchInfo_SF.upk) not found in CookedPCConsole.".into());
    }
    clear_rl_texture_cache();
    Ok((
        format!(
            "Applied '{}' HUD ({} sprites across {} packages)",
            cfg.preset_name,
            total_sprites,
            modified_pkgs.len()
        ),
        modified_pkgs,
    ))
}

pub fn reset_custom_hud(cooked_dir: &Path) -> Vec<String> {
    if ensure_rl_closed_for_write(cooked_dir).is_err() {
        return Vec::new();
    }
    let mut cleared = Vec::new();
    for pkg in HUD_PACKAGES {
        if restore_single_package(&cooked_dir.join(pkg)) {
            cleared.push(pkg.to_string());
        }
    }
    clear_rl_texture_cache();
    cleared
}

