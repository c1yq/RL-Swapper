//! Multi-mode Custom Ball builder & UV-aligned Quick Style presets.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::decal_project::*;
#[allow(unused_imports)]
use super::hud::*;
#[allow(unused_imports)]
use super::sky::*;
#[allow(unused_imports)]
use super::flags_loading::*;

// ── 5. Multi-Mode Custom Ball (`GameInfo_Soccar_SF.upk` + `Mutators_SF.upk` + All Modes) ──

pub const BUILTIN_BALL_LOOKS: [&str; 7] = [
    "High-Contrast Pro",
    "OLED Stealth",
    "Cyber Mint",
    "Solar Gold",
    "Crimson Core",
    "Hyper Violet",
    "Glacier White",
];

pub(super) static VANILLA_BALL_CACHE: std::sync::Mutex<Option<(std::path::PathBuf, RgbaImage)>> =
    std::sync::Mutex::new(None);

/// Extracts the pristine vanilla `Ball_Default00_D` texture (from `.bak`/vault if modified, else live).
pub fn load_pristine_vanilla_ball_1024(cooked_dir: &Path) -> Option<RgbaImage> {
    if let Ok(guard) = VANILLA_BALL_CACHE.lock() {
        if let Some((ref p, ref im)) = *guard {
            if p == cooked_dir {
                return Some(im.clone());
            }
        }
    }
    let soc_path = cooked_dir.join("GameInfo_Soccar_SF.upk");
    let vpath = vault_backup_path(&soc_path);
    let bpath = bak_path_for(&soc_path);
    let src = if vpath.is_file() {
        vpath
    } else if bpath.is_file() {
        bpath
    } else if soc_path.is_file() {
        soc_path
    } else {
        return None;
    };
    let (upk, _) = unpack_upk_from_disk(&src).ok()?;
    let idx = upk.exports.iter().position(|e| {
        upk.export_class_name(e) == "Texture2D"
            && upk
                .full_export_path(e.index)
                .eq_ignore_ascii_case("Ball_Default_Textures.Textures.Ball_Default00_D")
    })?;
    let raw = decode_texture2d_export(&upk, idx, Some(cooked_dir))?;
    let im = if raw.width() == 1024 && raw.height() == 1024 {
        raw
    } else {
        imageops::resize(&raw, 1024, 1024, FilterType::Triangle)
    };
    if let Ok(mut guard) = VANILLA_BALL_CACHE.lock() {
        *guard = Some((cooked_dir.to_path_buf(), im.clone()));
    }
    Some(im)
}

pub(super) fn ball_preset_palette(name: &str) -> ([f32; 3], [f32; 3], [f32; 3]) {
    // Returns (main_hex_shell_rgb, outer_strap_panels_rgb, led_core_rgb)
    match name {
        "OLED Stealth" => ([16.0, 18.0, 22.0], [40.0, 44.0, 54.0], [244.0, 248.0, 255.0]),
        "Cyber Mint" => ([18.0, 24.0, 28.0], [42.0, 56.0, 58.0], [0.0, 238.0, 130.0]),
        "Solar Gold" => ([232.0, 182.0, 48.0], [26.0, 22.0, 18.0], [255.0, 226.0, 108.0]),
        "Crimson Core" => ([22.0, 14.0, 18.0], [54.0, 24.0, 32.0], [255.0, 46.0, 76.0]),
        "Hyper Violet" => ([22.0, 16.0, 34.0], [48.0, 32.0, 74.0], [188.0, 88.0, 255.0]),
        "Glacier White" => ([238.0, 246.0, 254.0], [148.0, 174.0, 204.0], [56.0, 212.0, 255.0]),
        // High-Contrast Pro (crisp bright panels + dark straps + vivid amber cores for maximum spin read)
        _ => ([242.0, 245.0, 250.0], [24.0, 28.0, 36.0], [255.0, 186.0, 24.0]),
    }
}

/// Generates a UV-aligned 1024x1024 Custom Match Ball preset by color-grading Rocket League's real
/// vanilla `Ball_Default00_D` atlas (preserving every hex-mesh panel, strap bevel, and glowing core).
/// Falls back cleanly to a procedural preview when `cooked_dir` is unavailable.
pub fn generate_builtin_ball_look_for_cooked(name: &str, cooked_dir: Option<&Path>) -> RgbaImage {
    let (shell_rgb, strap_rgb, led_rgb) = ball_preset_palette(name);

    if let Some(vanilla) = cooked_dir.and_then(load_pristine_vanilla_ball_1024) {
        let mut out = vanilla;
        for px in out.pixels_mut() {
            let [r, g, b, _] = px.0;
            let max_c = r.max(g).max(b);
            if max_c <= 6 {
                px.0 = [0, 0, 0, 255];
                continue;
            }
            let rf = r as f32;
            let gf = g as f32;
            let bf = b as f32;
            let lum = (0.299 * rf + 0.587 * gf + 0.114 * bf) / 255.0;

            // Detect Rocket League's glowing teal/cyan LED cores inside the tri-hub and quad-hub
            let chroma_teal = ((gf - rf).min(bf - rf) / 48.0).clamp(0.0, 1.0);
            if chroma_teal > 0.25 {
                let glow = (0.45 + lum * 0.85).clamp(0.35, 1.2);
                let nr = (led_rgb[0] * glow).clamp(0.0, 255.0) as u8;
                let ng = (led_rgb[1] * glow).clamp(0.0, 255.0) as u8;
                let nb = (led_rgb[2] * glow).clamp(0.0, 255.0) as u8;
                px.0 = [nr, ng, nb, 255];
                continue;
            }

            // Smooth separation between light outer panels/straps (lum ~0.55..0.78) and
            // dark hex-mesh shell + armor housings (lum ~0.12..0.46)
            let strap_w = ((lum - 0.47) / 0.11).clamp(0.0, 1.0);
            let target = [
                shell_rgb[0] * (1.0 - strap_w) + strap_rgb[0] * strap_w,
                shell_rgb[1] * (1.0 - strap_w) + strap_rgb[1] * strap_w,
                shell_rgb[2] * (1.0 - strap_w) + strap_rgb[2] * strap_w,
            ];
            // Preserve fine hex-mesh, rivet, and panel-bevel contrast around each region's midtone
            let ref_mid = 0.34 * (1.0 - strap_w) + 0.64 * strap_w;
            let detail = ((lum / ref_mid.max(0.1)).powf(0.85)).clamp(0.32, 1.38);
            px.0 = [
                (target[0] * detail).clamp(0.0, 255.0) as u8,
                (target[1] * detail).clamp(0.0, 255.0) as u8,
                (target[2] * detail).clamp(0.0, 255.0) as u8,
                255,
            ];
        }
        return out;
    }

    // Offline fallback (when CookedPCConsole is absent in unit tests)
    RgbaImage::from_fn(512, 512, |x, y| {
        let nx = x as f32 / 512.0;
        let ny = y as f32 / 512.0;
        let in_strap = nx < 0.40 && ny < 0.30;
        let d_hub = ((nx - 0.21).powi(2) + (ny - 0.52).powi(2)).sqrt();
        let d_quad = ((nx - 0.13).powi(2) + (ny - 0.87).powi(2)).sqrt();
        let hex = (((x / 10) + (y / 10)) % 2 == 0) as i32 as f32 * 0.08 + 0.92;
        let col = if d_hub < 0.045 || d_quad < 0.032 {
            led_rgb
        } else if in_strap || (d_hub < 0.18 && d_hub > 0.10) {
            strap_rgb
        } else {
            shell_rgb
        };
        Rgba([
            (col[0] * hex).clamp(0.0, 255.0) as u8,
            (col[1] * hex).clamp(0.0, 255.0) as u8,
            (col[2] * hex).clamp(0.0, 255.0) as u8,
            255,
        ])
    })
}

pub fn generate_builtin_ball_look(name: &str) -> RgbaImage {
    generate_builtin_ball_look_for_cooked(name, None)
}

pub(super) fn patch_single_ball_mode_pkg(
    pkg_path: &Path,
    pack: &AlphaConsoleBallPack,
    dim: u32,
    batch_cache: &EncodedTextureBatchCache,
) -> Result<bool, String> {
    if !pkg_path.is_file() {
        return Ok(false);
    }
    let bak = bak_path_for(pkg_path);
    let pristine = if bak.is_file() { bak } else { pkg_path.to_path_buf() };
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;
    let mut replacements = Vec::new();
    let mut added_names = Vec::new();

    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" {
            continue;
        }
        let full_low = upk.full_export_path(idx + 1).to_lowercase();
        let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
        if full_low == "ball_default_textures.textures.ball_default00_d"
            || full_low == "ball_cubeball.ball_cubeball00_d"
        {
            if let Ok((ser, _, _)) =
                build_inline_texture2d_serial_cached(&upk, orig_ser, &pack.diffuse_img, dim, dim, false, &mut added_names, 0, batch_cache)
            {
                replacements.push((idx, ser));
            }
        } else if full_low == "ball_default_textures.textures.ball_default00_n"
            || full_low == "ball_cubeball.ball_cubeball00_n"
        {
            if let Some(ref n_im) = pack.normal_img {
                if let Ok((ser, _, _)) =
                    build_inline_texture2d_serial_cached(&upk, orig_ser, n_im, dim, dim, false, &mut added_names, 1, batch_cache)
                {
                    replacements.push((idx, ser));
                }
            }
        } else if full_low == "ball_default_textures.textures.ball_default00_rgb"
            || full_low == "ball_cubeball.ball_cubeball00_rgb"
        {
            if let Some(ref m_im) = pack.mask_img {
                if let Ok((ser, _, _)) =
                    build_inline_texture2d_serial_cached(&upk, orig_ser, m_im, dim, dim, false, &mut added_names, 2, batch_cache)
                {
                    replacements.push((idx, ser));
                }
            }
        }
    }

    if replacements.is_empty() {
        return Ok(false);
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
    verify_written_upk(&built, pkg_path, None)?;
    ensure_pristine_before_swap(pkg_path)?;
    fs::write(pkg_path, built).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Injects `pack` into `GameInfo_Soccar_SF.upk` + `Mutators_SF.upk` (both loaded in Freeplay & Standard),
/// and (when `include_mutator_balls == true`) across all other `GameInfo_*_SF.upk` & `Mutators_Balls_SF.upk`
/// mode packages in parallel so custom balls work in every mode.
pub fn inject_custom_ball_all_modes(
    cooked_dir: &Path,
    pack: &AlphaConsoleBallPack,
    include_mutator_balls: bool,
) -> Result<(String, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let batch_cache = EncodedTextureBatchCache::default();
    let msg1 = inject_alphaconsole_ball_with_options(cooked_dir, pack, true, true, Some(&batch_cache))?;
    let mut modified = vec!["GameInfo_Soccar_SF.upk".to_string()];

    let dim = pack
        .diffuse_img
        .width()
        .max(pack.diffuse_img.height())
        .clamp(512, 1024)
        .next_power_of_two()
        .min(1024);

    let mut extra_pkgs: Vec<String> = Vec::new();
    // Always include Mutators_SF.upk because Rocket League loads it right after GameInfo_Soccar_SF.upk
    if cooked_dir.join("Mutators_SF.upk").is_file() {
        extra_pkgs.push("Mutators_SF.upk".into());
    }
    if include_mutator_balls {
        if cooked_dir.join("Mutators_Balls_SF.upk").is_file() {
            extra_pkgs.push("Mutators_Balls_SF.upk".into());
        }
        if let Ok(entries) = fs::read_dir(cooked_dir) {
            for e in entries.flatten() {
                let nm = e.file_name().to_string_lossy().to_string();
                let low = nm.to_ascii_lowercase();
                if low.starts_with("gameinfo_")
                    && low.ends_with("_sf.upk")
                    && low != "gameinfo_soccar_sf.upk"
                    && low != "gameinfo_gfxmenu_sf.upk"
                    && low != "gameinfo_default_sf.upk"
                    && low != "gameinfo_transition_sf.upk"
                {
                    extra_pkgs.push(nm);
                }
            }
        }
    }
    extra_pkgs.sort();
    extra_pkgs.dedup();

    let patched_extra: Vec<String> = extra_pkgs
        .par_iter()
        .filter_map(|nm| {
            match patch_single_ball_mode_pkg(&cooked_dir.join(nm), pack, dim, &batch_cache) {
                Ok(true) => Some(nm.clone()),
                _ => None,
            }
        })
        .collect();
    modified.extend(patched_extra);
    clear_rl_texture_cache();

    let summary = if modified.len() > 1 {
        format!("Injected '{}' Ball across {} mode packages", pack.name, modified.len())
    } else {
        msg1
    };
    Ok((summary, modified))
}

