//! Custom Match Ball injector (`GameInfo_Soccar_SF.upk`) & universal diffuse tint fallback.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::pfp_banner::*;
#[allow(unused_imports)]
use super::texture2d::*;
#[allow(unused_imports)]
use super::decal::*;

// ── 4. Custom Match Ball Texture & AlphaConsole Injector (`GameInfo_Soccar_SF.upk`) ──

/// Injects an AlphaConsole Match Ball pack (`Diffuse` -> `Ball_Default00_D`, optional `Normal` ->
/// `Ball_Default00_N`, optional `Masks` -> `Ball_Default00_RGB`) into `GameInfo_Soccar_SF.upk`.
pub fn inject_alphaconsole_ball(
    cooked_dir: &Path,
    pack: &AlphaConsoleBallPack,
) -> Result<String, String> {
    inject_alphaconsole_ball_with_options(cooked_dir, pack, false, false, None)
}

pub fn inject_alphaconsole_ball_with_options(
    cooked_dir: &Path,
    pack: &AlphaConsoleBallPack,
    skip_rl_check: bool,
    skip_cache_clear: bool,
    batch_cache: Option<&EncodedTextureBatchCache>,
) -> Result<String, String> {
    if !skip_rl_check {
        ensure_rl_closed_for_write(cooked_dir)?;
    }
    let target_path = cooked_dir.join("GameInfo_Soccar_SF.upk");
    if !target_path.exists() {
        return Err(format!("GameInfo_Soccar_SF.upk not found in {}", cooked_dir.display()));
    }

    let pristine = pristine_source_path_for_swap(&target_path)?;
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;

    let find_ball_tex = |suffix: &str| -> Option<usize> {
        upk.exports.iter().position(|e| {
            upk.export_class_name(e) == "Texture2D"
                && upk.full_export_path(e.index).eq_ignore_ascii_case(suffix)
        })
    };

    let diff_idx = find_ball_tex("Ball_Default_Textures.Textures.Ball_Default00_D")
        .ok_or("Could not locate Ball_Default00_D export in GameInfo_Soccar_SF.upk")?;

    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();
    let d_dim = cap_studio_tex_dim(&pack.diffuse_img, None);
    let diff_ser = &upk.file_bytes[upk.exports[diff_idx].serial_offset..upk.exports[diff_idx].serial_offset + upk.exports[diff_idx].serial_size];
    let (new_diff, d_mips, _) = if let Some(bc) = batch_cache {
        build_inline_texture2d_serial_cached(&upk, diff_ser, &pack.diffuse_img, d_dim, d_dim, false, &mut added_names, 0, bc)?
    } else {
        build_inline_texture2d_serial_with_names(&upk, diff_ser, &pack.diffuse_img, d_dim, d_dim, false, &mut added_names)?
    };
    replacements.push((diff_idx, new_diff));

    let mut injected_layers = vec!["Diffuse"];
    if let Some(ref norm_img) = pack.normal_img {
        if let Some(norm_idx) = find_ball_tex("Ball_Default_Textures.Textures.Ball_Default00_N") {
            let n_dim = cap_studio_tex_dim(norm_img, None);
            let n_ser = &upk.file_bytes[upk.exports[norm_idx].serial_offset..upk.exports[norm_idx].serial_offset + upk.exports[norm_idx].serial_size];
            let res = if let Some(bc) = batch_cache {
                build_inline_texture2d_serial_cached(&upk, n_ser, norm_img, n_dim, n_dim, false, &mut added_names, 1, bc)
            } else {
                build_inline_texture2d_serial_with_names(&upk, n_ser, norm_img, n_dim, n_dim, false, &mut added_names)
            };
            if let Ok((new_norm, _, _)) = res {
                replacements.push((norm_idx, new_norm));
                injected_layers.push("Normal");
            }
        }
    }
    if let Some(ref mask_img) = pack.mask_img {
        if let Some(mask_idx) = find_ball_tex("Ball_Default_Textures.Textures.Ball_Default00_RGB") {
            let m_dim = cap_studio_tex_dim(mask_img, None);
            let m_ser = &upk.file_bytes[upk.exports[mask_idx].serial_offset..upk.exports[mask_idx].serial_offset + upk.exports[mask_idx].serial_size];
            let res = if let Some(bc) = batch_cache {
                build_inline_texture2d_serial_cached(&upk, m_ser, mask_img, m_dim, m_dim, false, &mut added_names, 2, bc)
            } else {
                build_inline_texture2d_serial_with_names(&upk, m_ser, mask_img, m_dim, m_dim, false, &mut added_names)
            };
            if let Ok((new_mask, _, _)) = res {
                replacements.push((mask_idx, new_mask));
                injected_layers.push("Masks");
            }
        }
    }

    let built = rebuild_upk_with_mod_resized_added_and_names_to_vec(
        &orig_raw,
        &upk,
        &upk.file_bytes,
        &replacements,
        &[],
        &added_names,
        &upk.key,
    )?;
    verify_written_upk(&built, &target_path, None)?;
    commit_swapped_bytes(&target_path, &built)?;
    if !skip_cache_clear {
        clear_rl_texture_cache();
    }
    Ok(format!(
        "Injected '{}' Ball ({}, {} mips) into GameInfo_Soccar_SF.upk",
        pack.name,
        injected_layers.join(" + "),
        d_mips
    ))
}

/// Injects a single custom Diffuse Ball image into `GameInfo_Soccar_SF.upk`.
pub fn inject_custom_ball_texture(
    cooked_dir: &Path,
    user_ball_img: &RgbaImage,
) -> Result<String, String> {
    let pack = AlphaConsoleBallPack {
        name: "Custom Ball".into(),
        group: String::new(),
        diffuse_img: user_ball_img.clone(),
        normal_img: None,
        mask_img: None,
        source_label: "Custom PNG".into(),
    };
    inject_alphaconsole_ball(cooked_dir, &pack)
}

// ── 5. Universal Diffuse Texture Tint Fallback (For Texture-Only Items) ──────

pub(super) fn scale_pow2_capped(sx: u32, sy: u32, max_dim: u32) -> (u32, u32) {
    let mut w = sx.max(1).next_power_of_two();
    let mut h = sy.max(1).next_power_of_two();
    while w > max_dim || h > max_dim {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
    }
    (w, h)
}

pub(super) fn is_non_diffuse_tex_name(full_low: &str) -> bool {
    full_low.ends_with("_n")
        || full_low.contains("_n.")
        || full_low.contains("normal")
        || full_low.contains("mask")
        || full_low.contains("blank")
        || full_low.contains("thumb")
        || full_low.contains("_orm")
        || full_low.contains("_spec")
        || full_low.contains("_rough")
        || full_low.contains("_metal")
        || full_low.contains("_ao")
}

/// Luminance-preserving tint toward target sRGB color `[r, g, b]` while preserving alpha and dark
/// shadows (like rubber tires) so texture-only wheels, toppers, antennas, and decals stay shaded cleanly.
pub fn tint_rgba_luminance(src: &RgbaImage, target_rgb: [u8; 3]) -> RgbaImage {
    let mut out = src.clone();
    let tr = (target_rgb[0] as f32).max(18.0) / 255.0;
    let tg = (target_rgb[1] as f32).max(18.0) / 255.0;
    let tb = (target_rgb[2] as f32).max(18.0) / 255.0;
    for px in out.pixels_mut() {
        let [r, g, b, a] = px.0;
        let lum = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
        let shade = lum.powf(0.82);
        let weight = ((lum - 0.08) / 0.16).clamp(0.35, 1.0);
        let nr = ((r as f32 * (1.0 - weight)) + (tr * shade * 255.0 * weight)).clamp(0.0, 255.0) as u8;
        let ng = ((g as f32 * (1.0 - weight)) + (tg * shade * 255.0 * weight)).clamp(0.0, 255.0) as u8;
        let nb = ((b as f32 * (1.0 - weight)) + (tb * shade * 255.0 * weight)).clamp(0.0, 255.0) as u8;
        px.0 = [nr, ng, nb, a];
    }
    out
}

/// Decodes diffuse `Texture2D` exports (`.tfc` or inline) of an item package, applies `color` tinting,
/// and appends any new FName entries directly into `added_names` so NameTable indices stay aligned.
pub fn build_tinted_texture_replacements_into(
    upk: &UnpackedUpk,
    cooked_dir: &Path,
    color: &PaintColorSpec,
    added_names: &mut Vec<String>,
) -> Vec<(usize, Vec<u8>)> {
    let mut preferred = Vec::new();
    let mut secondary = Vec::new();

    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > upk.file_bytes.len() {
            continue;
        }
        let full = upk.full_export_path(idx + 1).to_ascii_lowercase();
        if is_non_diffuse_tex_name(&full) {
            continue;
        }
        let orig_serial = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
        let (_, _, _, sx, sy) = parse_tex2d_header_props(upk, orig_serial);
        if sx < 16 || sy < 16 {
            continue;
        }
        let explicit_diff = full.ends_with("_d")
            || full.contains("_d.")
            || full.contains("diff")
            || full.contains("_rgb")
            || full.contains("albedo")
            || full.contains("color");
        if explicit_diff {
            preferred.push(idx);
        } else {
            secondary.push(idx);
        }
    }

    let targets = if !preferred.is_empty() { preferred } else { secondary };
    let target_rgb = color.rgb8();
    let mut reps = Vec::new();
    for idx in targets {
        let Some(img) = decode_texture2d_export(upk, idx, Some(cooked_dir)) else {
            continue;
        };
        let exp = &upk.exports[idx];
        let orig_serial = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
        let tinted = tint_rgba_luminance(&img, target_rgb);
        let (tw, th) = scale_pow2_capped(img.width(), img.height(), 1024);
        if let Ok((new_ser, _, _)) =
            build_inline_texture2d_serial_with_names(upk, orig_serial, &tinted, tw, th, false, added_names)
        {
            reps.push((idx, new_ser));
        }
    }
    reps
}

/// Convenience wrapper allocating a fresh `added_names` vector.
pub fn build_tinted_texture_replacements_with_names(
    upk: &UnpackedUpk,
    cooked_dir: &Path,
    color: &PaintColorSpec,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>) {
    let mut added_names = Vec::new();
    let reps = build_tinted_texture_replacements_into(upk, cooked_dir, color, &mut added_names);
    (reps, added_names)
}

pub(crate) fn detect_modified_border_from_exports(upk: &UnpackedUpk, cooked_dir: Option<&Path>) -> bool {
    let mut best_static_opaque = false;
    let mut has_static_cutout = false;
    let mut any_frame_opaque = false;
    let mut has_frame_cutout = false;
    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" {
            continue;
        }
        let full_low = upk.full_export_path(idx + 1).to_lowercase();
        if is_ignored_border_aux_texture(&full_low) || full_low.ends_with("_n") || full_low.contains("normal") {
            continue;
        }
        if let Some(im) = decode_texture2d_export(upk, idx, cooked_dir) {
            let (w, h) = im.dimensions();
            if w < 64 || h < 64 {
                continue;
            }
            let center_a = im.get_pixel(w / 2, h / 2)[3];
            let prio = border_layer_priority(&full_low);
            if prio == 0 {
                if center_a >= 180 {
                    best_static_opaque = true;
                } else {
                    has_static_cutout = true;
                }
            } else if prio == 1 {
                if center_a >= 180 {
                    any_frame_opaque = true;
                } else {
                    has_frame_cutout = true;
                }
            }
        }
    }
    if has_static_cutout || best_static_opaque {
        best_static_opaque && !has_static_cutout
    } else {
        any_frame_opaque && !has_frame_cutout
    }
}

/// Convenience wrapper returning only replacement `(exp_idx, serial_bytes)` pairs.
pub fn build_tinted_texture_replacements(
    upk: &UnpackedUpk,
    cooked_dir: &Path,
    color: &PaintColorSpec,
) -> Vec<(usize, Vec<u8>)> {
    build_tinted_texture_replacements_with_names(upk, cooked_dir, color).0
}

