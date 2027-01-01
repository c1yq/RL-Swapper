//! Custom Boost Meter HUD builder (`GFX_Hud_SF.upk`, `GFx_ReplayHud_SF.upk`, `GFX_SpectatorHud_SF.upk`) & live preview.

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

// ── Custom Boost Meter Builder ───────────────────────────────────────────────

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
pub struct HudStudioConfig {
    pub preset_name: String,
    pub boost: BoostLook,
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
            },
            "Solar Gold" => Self {
                preset_name: name.into(),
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
            },
            "Crimson Pulse" => Self {
                preset_name: name.into(),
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
            },
            "Glacier Frost" => Self {
                preset_name: name.into(),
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
            },
            "Violet Synth" => Self {
                preset_name: name.into(),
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
            },
            _ => Self {
                preset_name: "Cyber Mint".into(),
                boost: BoostLook::default(),
            },
        }
    }
}

pub const HUD_PACKAGES: [&str; 3] = [
    "GFX_Hud_SF.upk",
    "GFx_ReplayHud_SF.upk",
    "GFX_SpectatorHud_SF.upk",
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

/// Renders a crisp 2D preview of the custom radial Boost Meter on a dark OLED canvas.
pub fn render_hud_live_preview(cfg: &HudStudioConfig, width: u32, height: u32) -> RgbaImage {
    let w = width.max(320);
    let h = height.max(180);
    let mut canvas = RgbaImage::from_fn(w, h, |x, y| {
        let fx = x as f32 / w as f32;
        let fy = y as f32 / h as f32;
        let r = (6.0 + 10.0 * (1.0 - fy) + 4.0 * fx) as u8;
        let g = (8.0 + 12.0 * (1.0 - fy)) as u8;
        let b = (14.0 + 16.0 * (1.0 - fy)) as u8;
        Rgba([r, g, b, 255])
    });

    // Centered radial Boost Meter preview
    let rad = (h as f32 * 0.37).clamp(52.0, 96.0);
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let x0 = (cx - rad - 10.0).max(0.0) as u32;
    let x1 = (cx + rad + 10.0).min((w - 1) as f32) as u32;
    let y0 = (cy - rad - 10.0).max(0.0) as u32;
    let y1 = (cy + rad + 10.0).min((h - 1) as f32) as u32;

    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt() / rad;
            if d > 1.08 {
                continue;
            }
            let angle_deg = dy.atan2(dx).to_degrees();
            let dst = canvas.get_pixel(x, y).0;
            let stripe = if cfg.boost.stripes && ((x + y) / 5) % 2 == 0 { 0.88 } else { 1.0 };
            let snow = if cfg.boost.snow { pixel_snow_sparkle(x, y) } else { 0.0 };

            if d <= 0.74 {
                let a = cfg.boost.disc_opacity.clamp(0.10, 1.0);
                canvas.put_pixel(
                    x,
                    y,
                    Rgba([
                        (cfg.boost.disc_rgb[0] as f32 * stripe * a + dst[0] as f32 * (1.0 - a) + snow * 180.0)
                            .clamp(0.0, 255.0) as u8,
                        (cfg.boost.disc_rgb[1] as f32 * stripe * a + dst[1] as f32 * (1.0 - a) + snow * 200.0)
                            .clamp(0.0, 255.0) as u8,
                        (cfg.boost.disc_rgb[2] as f32 * stripe * a + dst[2] as f32 * (1.0 - a) + snow * 230.0)
                            .clamp(0.0, 255.0) as u8,
                        255,
                    ]),
                );
            } else if d <= 0.95 {
                let in_arc = !(105.0..=165.0).contains(&angle_deg);
                let col = if in_arc {
                    let t = ((dx / rad) * 0.5 + 0.5).clamp(0.0, 1.0);
                    [
                        (cfg.boost.start_rgb[0] as f32 * (1.0 - t) + cfg.boost.end_rgb[0] as f32 * t) as u8,
                        (cfg.boost.start_rgb[1] as f32 * (1.0 - t) + cfg.boost.end_rgb[1] as f32 * t) as u8,
                        (cfg.boost.start_rgb[2] as f32 * (1.0 - t) + cfg.boost.end_rgb[2] as f32 * t) as u8,
                    ]
                } else {
                    [30, 34, 44]
                };
                canvas.put_pixel(
                    x,
                    y,
                    Rgba([
                        (col[0] as f32 * stripe + snow * 180.0).clamp(0.0, 255.0) as u8,
                        (col[1] as f32 * stripe + snow * 200.0).clamp(0.0, 255.0) as u8,
                        (col[2] as f32 * stripe + snow * 230.0).clamp(0.0, 255.0) as u8,
                        255,
                    ]),
                );
            } else if d <= 1.02 {
                canvas.put_pixel(
                    x,
                    y,
                    Rgba([cfg.boost.ring_rgb[0], cfg.boost.ring_rgb[1], cfg.boost.ring_rgb[2], 255]),
                );
            }
        }
    }

    draw_text_5x7(
        &mut canvas,
        "100",
        (cx as i32 - 26).max(0) as u32,
        (cy as i32 - 14).max(0) as u32,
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

/// Applies the custom Boost Meter across `GFX_Hud_SF.upk`, `GFx_ReplayHud_SF.upk`, and
/// `GFX_SpectatorHud_SF.upk` by rewriting each `BoostMeter_*` Scaleform UI texture's single
/// inline mip **in-place** at its exact native dimensions. Also restores any legacy scoreboard
/// edits (`GFX_HudMatchInfo_SF.upk`, `Startup.upk`, or `GameInfo_*_SF.upk` scorebug exports)
/// back to clean vanilla, returning `(status_message, modified_pkgs, legacy_cleared_pkgs)`.
pub fn build_custom_hud_with_legacy(
    cooked_dir: &Path,
    cfg: &HudStudioConfig,
) -> Result<(String, Vec<String>, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;

    // Clean up any leftover scoreboard modifications from earlier versions so the scoreboard stays vanilla.
    let legacy_cleared = restore_legacy_scoreboard_packages(cooked_dir);
    let (message, modified_pkgs) = build_hud_only(cooked_dir, cfg)?;
    Ok((message, modified_pkgs, legacy_cleared))
}

/// A selective preset merge must not reset unrelated scoreboard files.
pub fn build_hud_only(cooked_dir: &Path, cfg: &HudStudioConfig) -> Result<(String, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;

    let mut modified_pkgs = Vec::new();
    let mut total_sprites = 0usize;

    for &pkg_name in &HUD_PACKAGES {
        let pkg_path = cooked_dir.join(pkg_name);
        if !pkg_path.is_file() {
            continue;
        }
        let pristine = pristine_source_path_for_swap(&pkg_path)?;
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
                "boostmeter_background"
                    | "boostmeter_fill"
                    | "boostmeter_filltintableportion"
                    | "boostmeter_glow"
            ) {
                let (tw, th) = read_tex2d_native_dims(&upk, idx);
                let orig_im = decode_texture2d_export(&upk, idx, Some(cooked_dir));
                let styled = style_boost_sprite(orig_im.as_ref(), tw, th, &obj_low, &cfg.boost);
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
            commit_swapped_bytes(&pkg_path, &built)?;
            modified_pkgs.push(pkg_name.to_string());
            total_sprites += pkg_hits;
        }
    }

    if modified_pkgs.is_empty() {
        return Err("Boost Meter packages (GFX_Hud_SF.upk) not found in CookedPCConsole.".into());
    }
    clear_rl_texture_cache();
    Ok((
        format!(
            "Applied '{}' Boost Meter ({} sprites across {} packages)",
            cfg.preset_name,
            total_sprites,
            modified_pkgs.len()
        ),
        modified_pkgs,
    ))
}

pub fn build_custom_hud(cooked_dir: &Path, cfg: &HudStudioConfig) -> Result<(String, Vec<String>), String> {
    let (msg, modified, _) = build_custom_hud_with_legacy(cooked_dir, cfg)?;
    Ok((msg, modified))
}

fn is_legacy_scorebug_tex(obj_low: &str) -> bool {
    matches!(
        obj_low,
        "matchtimer_background"
            | "matchtimer_captionbackground"
            | "matchtimer_safezoneborder"
            | "teamscoreview_background"
            | "teamscoreview_glow"
            | "teamscoreview_div"
            | "teamname_background"
            | "highlight_center_scoreboard"
            | "highlight_side_scoreboard"
    )
}

/// Restores any legacy scoreboard edits (`GFX_HudMatchInfo_SF.upk`, `Startup.upk`, and embedded
/// scorebug exports inside `GameInfo_*_SF.upk`) back to vanilla while preserving Custom Balls.
fn restore_legacy_scoreboard_packages(cooked_dir: &Path) -> Vec<String> {
    let mut cleared = Vec::new();
    for pkg in ["GFX_HudMatchInfo_SF.upk", "Startup.upk"] {
        if restore_single_package(&cooked_dir.join(pkg)) {
            cleared.push(pkg.to_string());
        }
    }
    let gi_paths: Vec<std::path::PathBuf> = fs::read_dir(cooked_dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|de| de.path()))
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            let Some(nm) = p.file_name().and_then(|s| s.to_str()) else {
                return false;
            };
            let low = nm.to_ascii_lowercase();
            low.starts_with("gameinfo_")
                && low.ends_with("_sf.upk")
                && (bak_path_for(p).is_file() || crate::upk_engine::vault_backup_path(p).is_file())
        })
        .collect();

    let gi_cleared: Vec<String> = gi_paths
        .par_iter()
        .filter_map(|pkg_path| {
            let pristine_src = pristine_source_path_or_live(pkg_path);
            if pristine_src == *pkg_path {
                return None;
            }
            let fname = pkg_path.file_name()?.to_str()?.to_string();
            let (upk, orig_raw) = unpack_upk_from_disk(pkg_path).ok()?;
            let targets: Vec<(usize, String)> = upk
                .exports
                .iter()
                .enumerate()
                .filter_map(|(idx, exp)| {
                    if upk.export_class_name(exp) != "Texture2D" {
                        return None;
                    }
                    let fp_low = upk.full_export_path(idx + 1).to_ascii_lowercase();
                    if !fp_low.starts_with("gfx_hudmatchinfo.") {
                        return None;
                    }
                    let obj_low = upk.resolve_name(exp.object_name).to_ascii_lowercase();
                    is_legacy_scorebug_tex(&obj_low).then_some((idx, fp_low))
                })
                .collect();
            if targets.is_empty() {
                return None;
            }
            let (bak_upk, _) = unpack_upk_from_disk(&pristine_src).ok()?;
            let mut mod_bytes = upk.file_bytes.clone();
            let mut restored_any = false;
            for (idx, fp_low) in targets {
                let Some(bak_idx) = bak_upk.exports.iter().enumerate().position(|(bi, be)| {
                    bak_upk.export_class_name(be) == "Texture2D"
                        && bak_upk.full_export_path(bi + 1).eq_ignore_ascii_case(&fp_low)
                }) else {
                    continue;
                };
                let exp = &upk.exports[idx];
                let bak_exp = &bak_upk.exports[bak_idx];
                if exp.serial_size == bak_exp.serial_size
                    && exp.serial_offset + exp.serial_size <= mod_bytes.len()
                    && bak_exp.serial_offset + bak_exp.serial_size <= bak_upk.file_bytes.len()
                {
                    let dst = &mut mod_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                    let src = &bak_upk.file_bytes[bak_exp.serial_offset..bak_exp.serial_offset + bak_exp.serial_size];
                    if dst != src {
                        dst.copy_from_slice(src);
                        restored_any = true;
                    }
                }
            }
            if !restored_any {
                return None;
            }
            let built = rebuild_upk_selective_chunks_to_vec(&orig_raw, &upk, &mod_bytes, &upk.key).ok()?;
            verify_written_upk(&built, pkg_path, None).ok()?;
            // If restoring scorebug exports made the package byte-identical to vanilla `.bak`, restore fully & remove `.bak`
            let built_sha = sha256_bytes(&built);
            if sha256_file_meta(&pristine_src).is_ok_and(|(bak_sha, _, _)| bak_sha == built_sha) {
                if restore_single_package(pkg_path) {
                    return Some(fname);
                }
            }
            commit_swapped_bytes(pkg_path, &built).ok()?;
            Some(fname)
        })
        .collect();
    cleared.extend(gi_cleared);
    cleared
}

/// Restores all custom HUD & legacy scoreboard packages, returning `(cleared_pkgs, failed_pkgs)`.
pub fn reset_custom_hud_detailed(cooked_dir: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let mut cleared = Vec::new();
    let mut failed = Vec::new();
    for pkg in HUD_PACKAGES {
        let p = cooked_dir.join(pkg);
        let needs_restore = crate::upk_engine::package_needs_restore(&p);
        if restore_single_package(&p) {
            cleared.push(pkg.to_string());
        } else if needs_restore {
            failed.push(pkg.to_string());
        }
    }
    cleared.extend(restore_legacy_scoreboard_packages(cooked_dir));
    clear_rl_texture_cache();
    Ok((cleared, failed))
}

pub fn reset_custom_hud(cooked_dir: &Path) -> Vec<String> {
    reset_custom_hud_detailed(cooked_dir)
        .map(|(cleared, _)| cleared)
        .unwrap_or_default()
}
