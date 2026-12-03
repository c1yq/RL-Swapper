//! Custom Antenna Flag & 16:9 Loading Screen builders + previews.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::decal_project::*;
#[allow(unused_imports)]
use super::hud::*;
#[allow(unused_imports)]
use super::sky::*;
#[allow(unused_imports)]
use super::ball_presets::*;

// ── 4. Custom Antenna Flag & 16:9 Loading Screen Builders ────────────────────

/// Exact horizontal aspect ratio (`1464 / 1024 ≈ 1.43`, ~`10:7`) measured directly from
/// Rocket League's vanilla `CountryFlag_*_D` (`1024x2048`) textures:
/// - Top pole sleeve: `y = 0..379` (`18.51%`)
/// - Visible rotated flag artwork: `y = 379..1843` (`1464px` high × `1024px` wide)
/// - Bottom hem band: `y = 1843..2048` (`10.00%`)
pub const RL_FLAG_ASPECT: f32 = 1464.0 / 1024.0;

/// Composes a `512x1024` texture matching Rocket League's exact vanilla `CountryFlag_*_D` UV layout:
/// - `y = 0..190`: dark pole sleeve (`rgb(41, 40, 41)`)
/// - `y = 190..922` (`512x732`): flag artwork rotated 90° CW so horizontal `10:7` flags fly right-side up
/// - `y = 922..1024`: bottom hem border (`rgb(41, 40, 41)`)
pub fn compose_rl_flag_uv_texture(flag_img: &RgbaImage) -> RgbaImage {
    let mut canvas = RgbaImage::from_pixel(512, 1024, Rgba([41, 40, 41, 255]));
    let rotated = imageops::rotate90(flag_img);
    let fitted = imageops::resize(&rotated, 512, 732, FilterType::Lanczos3);
    imageops::replace(&mut canvas, &fitted, 0, 190);
    canvas
}

/// Injects `flag_img` onto a `CountryFlag_*_SF.upk` 3D waving flag donor and surgically rewires it
/// onto `target_antenna` (`ProductAsset_Attachment_TA`).
pub fn inject_custom_antenna_flag(
    cooked_dir: &Path,
    target_antenna: &CatalogItem,
    flag_img: &RgbaImage,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(&target_antenna.asset_package);
    if !target_path.is_file() {
        return Err(format!("Target antenna package not found: {}", target_path.display()));
    }

    // Locate pristine flag donor package (`CountryFlag_Germany_SF.upk` -> `CountryFlag_France_SF.upk` -> `CountryFlag_USA_SF.upk`)
    let mut donor_pkg_opt: Option<(String, String)> = None;
    for (pkg, pa) in [
        ("CountryFlag_Germany_SF.upk", "CountryFlag_Germany.CountryFlag_Germany"),
        ("CountryFlag_France_SF.upk", "CountryFlag_France.CountryFlag_France"),
        ("CountryFlag_USA_SF.upk", "CountryFlag_USA.CountryFlag_USA"),
    ] {
        let p = cooked_dir.join(pkg);
        if p.is_file() {
            donor_pkg_opt = Some((pkg.to_string(), pa.to_string()));
            break;
        }
    }
    let (donor_pkg_name, donor_asset_path) =
        donor_pkg_opt.ok_or("No CountryFlag_*_SF.upk donor package found in CookedPCConsole")?;
    let donor_live = cooked_dir.join(&donor_pkg_name);
    let donor_bak = bak_path_for(&donor_live);
    let donor_vault = vault_backup_path(&donor_live);
    let donor_src = if donor_vault.is_file() {
        donor_vault
    } else if donor_bak.is_file() {
        donor_bak
    } else {
        donor_live
    };

    let target_bak = bak_path_for(&target_path);
    let target_pristine = if target_bak.is_file() { target_bak } else { target_path.clone() };
    let target_raw = fs::read(&target_pristine).map_err(|e| e.to_string())?;
    let target_pfx = parse_upk_prefix(&target_raw)?;
    let (_, target_key, _) = decrypt_upk_header(&target_pristine, &target_raw, &target_pfx)?;

    let (donor_upk, donor_orig_raw) = unpack_upk_from_disk(&donor_src)?;
    let composed_flag = compose_rl_flag_uv_texture(flag_img);
    let mut replacements = Vec::new();
    let mut added_names = Vec::new();

    // Target ONLY the exact CountryFlag_* diffuse Texture2D (e.g. CountryFlag_Germany.Germany_D)
    for (idx, exp) in donor_upk.exports.iter().enumerate() {
        if donor_upk.export_class_name(exp) != "Texture2D" {
            continue;
        }
        let full_low = donor_upk.full_export_path(idx + 1).to_lowercase();
        let obj_low = donor_upk.resolve_name(exp.object_name).to_lowercase();
        if full_low.starts_with("countryflag_") && !obj_low.ends_with("_n") {
            let orig_ser = &donor_upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
            let (new_ser, _, _) = build_inline_texture2d_serial_with_names(
                &donor_upk,
                orig_ser,
                &composed_flag,
                512,
                1024,
                false,
                &mut added_names,
            )?;
            replacements.push((idx, new_ser));
        }
    }
    if replacements.is_empty() {
        return Err(format!("Could not locate CountryFlag Texture2D in {}", donor_pkg_name));
    }

    let rebuilt_donor = rebuild_upk_with_mod_resized_added_and_names_to_vec(
        &donor_orig_raw,
        &donor_upk,
        &donor_upk.file_bytes,
        &replacements,
        &[],
        &added_names,
        &donor_upk.key,
    )?;

    let target_stem = target_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let donor_stem = donor_pkg_name.trim_end_matches(".upk").to_string();
    let (target_chain, target_sf_fname) = extract_target_fnames_from_upk(
        &target_pristine,
        &target_key,
        &target_antenna.asset_path,
        &target_stem,
    );
    let target_guid = extract_package_guid(&target_raw);

    let final_bytes = build_surgically_rewired_upk_with_guid(
        &rebuilt_donor,
        &donor_upk.key,
        &target_key,
        &donor_asset_path,
        &donor_stem,
        &target_chain,
        &target_sf_fname,
        target_guid,
    )?;
    verify_written_upk(&final_bytes, &target_path, Some(&target_antenna.asset_path))?;
    ensure_pristine_before_swap(&target_path)?;
    fs::write(&target_path, final_bytes).map_err(|e| e.to_string())?;
    clear_rl_texture_cache();

    Ok(format!(
        "Applied Custom Flag onto {} ({})",
        target_antenna.product, target_antenna.asset_package
    ))
}

/// Renders a shaded waving 3D-style antenna flag preview (`width x height`).
pub fn render_flag_preview(flag_img: Option<&RgbaImage>, width: u32, height: u32) -> RgbaImage {
    let w = width.max(200);
    let h = height.max(160);
    let mut out = RgbaImage::from_pixel(w, h, Rgba([11, 12, 16, 255]));
    let pole_x = (w as f32 * 0.22) as u32;
    let pole_top = (h as f32 * 0.14) as u32;
    let pole_bot = (h as f32 * 0.90) as u32;

    // Metallic antenna pole
    for y in pole_top..pole_bot {
        for dx in 0..5 {
            let shade = if dx == 1 { 210 } else if dx == 2 { 165 } else { 95 };
            out.put_pixel(pole_x + dx, y, Rgba([shade, shade + 4, shade + 10, 255]));
        }
    }

    let max_fw = w.saturating_sub(pole_x + 18);
    let fh_ideal = (h as f32 * 0.50).round() as u32;
    let fw_ideal = (fh_ideal as f32 * RL_FLAG_ASPECT).round() as u32;
    let (fw, fh) = if fw_ideal <= max_fw {
        (fw_ideal.max(40), fh_ideal.max(28))
    } else {
        let clamped_fw = max_fw.max(40);
        let clamped_fh = ((clamped_fw as f32) / RL_FLAG_ASPECT).round() as u32;
        (clamped_fw, clamped_fh.max(28))
    };
    let fx0 = pole_x + 5;
    let fy0 = pole_top + 6;

    for fy in 0..fh {
        for fx in 0..fw {
            let u = fx as f32 / fw.max(1) as f32;
            let v = fy as f32 / fh.max(1) as f32;
            let wave = (u * 7.5).sin() * 7.0 * u;
            let shade = (0.86 + 0.18 * (u * 7.5).cos()).clamp(0.65, 1.12);
            let py = (fy0 as f32 + fy as f32 + wave).round() as i32;
            if py < 0 || py >= h as i32 || fx0 + fx >= w {
                continue;
            }
            let base = if let Some(im) = flag_img.filter(|im| im.width() > 0 && im.height() > 0) {
                let mw = im.width().saturating_sub(1);
                let mh = im.height().saturating_sub(1);
                let sx = ((u * (mw as f32)).round() as u32).min(mw);
                let sy = ((v * (mh as f32)).round() as u32).min(mh);
                im.get_pixel(sx, sy).0
            } else {
                let checker = ((fx / 16) + (fy / 16)) % 2 == 0;
                if checker { [36, 40, 54, 255] } else { [24, 27, 38, 255] }
            };
            if base[3] > 20 {
                out.put_pixel(
                    fx0 + fx,
                    py as u32,
                    Rgba([
                        (base[0] as f32 * shade).clamp(0.0, 255.0) as u8,
                        (base[1] as f32 * shade).clamp(0.0, 255.0) as u8,
                        (base[2] as f32 * shade).clamp(0.0, 255.0) as u8,
                        255,
                    ]),
                );
            }
        }
    }
    out
}

/// Lists available Loading Screen targets: `("Between-Maps Screen (Main)", "GFx_LoadingScreen_SF.upk")`,
/// `("All Arena Map Screens (Batch)", "__ALL_MAP_IMAGES__")`, plus individual `*_MapImage_SF.upk` packages.
pub fn list_loading_screen_targets(cooked_dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if cooked_dir.join("GFx_LoadingScreen_SF.upk").is_file() {
        out.push(("Between-Maps Loading Screen (Main)".into(), "GFx_LoadingScreen_SF.upk".into()));
    }
    let mut map_imgs = Vec::new();
    if let Ok(entries) = fs::read_dir(cooked_dir) {
        for e in entries.flatten() {
            let nm = e.file_name().to_string_lossy().to_string();
            let low = nm.to_ascii_lowercase();
            if low.ends_with("_mapimage_sf.upk") && nm.len() >= 16 {
                let end = nm.len() - 16;
                let stem = if nm.is_char_boundary(end) { &nm[..end] } else { nm.as_str() };
                let label = KNOWN_SKY_ARENAS
                    .iter()
                    .find(|(apkg, _)| apkg.trim_end_matches(".upk").eq_ignore_ascii_case(stem))
                    .map(|(_, title)| format!("{} (Map Screen)", title))
                    .unwrap_or_else(|| format!("{} (Map Screen)", stem.replace('_', " ")));
                map_imgs.push((label, nm));
            }
        }
    }
    map_imgs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    if !map_imgs.is_empty() {
        out.push((
            format!("All Arena Map Screens ({} files)", map_imgs.len()),
            "__ALL_MAP_IMAGES__".into(),
        ));
        out.extend(map_imgs);
    }
    out
}

pub(super) fn patch_single_loading_pkg(
    cooked_dir: &Path,
    pkg_name: &str,
    screen_img: &RgbaImage,
    batch_cache: &EncodedTextureBatchCache,
) -> Result<(), String> {
    let target_path = cooked_dir.join(pkg_name);
    if !target_path.is_file() {
        return Err(format!("{} not found", pkg_name));
    }
    let bak = bak_path_for(&target_path);
    let pristine = if bak.is_file() { bak } else { target_path.clone() };
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;

    let mut mod_bytes = upk.file_bytes.clone();
    let mut replacements = Vec::new();
    let mut added_names = Vec::new();
    let mut hits = 0usize;

    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" {
            continue;
        }
        let obj_low = upk.resolve_name(exp.object_name).to_lowercase();
        if matches!(obj_low.as_str(), "background_01" | "externalbackgroundtexture" | "mapimage") {
            if patch_single_inline_mip_in_place_cached(&upk, idx, &mut mod_bytes, screen_img, Some((0, batch_cache))).is_ok() {
                hits += 1;
            } else {
                let (tw, th) = read_tex2d_native_dims(&upk, idx);
                let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                let (new_ser, _, _) = build_single_mip_texture2d_serial_cached(
                    &upk,
                    orig_ser,
                    screen_img,
                    tw.max(1024),
                    th.max(512),
                    false,
                    &mut added_names,
                    0,
                    batch_cache,
                )?;
                replacements.push((idx, new_ser));
                hits += 1;
            }
        }
    }
    if hits == 0 {
        return Err(format!("No Background_01 / MapImage Texture2D in {}", pkg_name));
    }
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
    verify_written_upk(&built, &target_path, None)?;
    ensure_pristine_before_swap(&target_path)?;
    fs::write(&target_path, built).map_err(|e| e.to_string())
}

/// Injects a 16:9 `screen_img` into `GFx_LoadingScreen_SF.upk`, a single `*_MapImage_SF.upk`, or all map images.
pub fn inject_custom_loading_screen(
    cooked_dir: &Path,
    target_pkg_or_sentinel: &str,
    screen_img: &RgbaImage,
) -> Result<(String, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let batch_cache = EncodedTextureBatchCache::default();
    let mut modified = Vec::new();
    if target_pkg_or_sentinel == "__ALL_MAP_IMAGES__" {
        let mut pkgs: Vec<String> = Vec::new();
        if cooked_dir.join("GFx_LoadingScreen_SF.upk").is_file() {
            pkgs.push("GFx_LoadingScreen_SF.upk".into());
        }
        if let Ok(entries) = fs::read_dir(cooked_dir) {
            for e in entries.flatten() {
                let nm = e.file_name().to_string_lossy().to_string();
                if nm.to_lowercase().ends_with("_mapimage_sf.upk") {
                    pkgs.push(nm);
                }
            }
        }
        pkgs.sort();
        pkgs.dedup();
        modified = pkgs
            .par_iter()
            .filter_map(|nm| {
                patch_single_loading_pkg(cooked_dir, nm, screen_img, &batch_cache)
                    .ok()
                    .map(|_| nm.clone())
            })
            .collect();
    } else {
        patch_single_loading_pkg(cooked_dir, target_pkg_or_sentinel, screen_img, &batch_cache)?;
        modified.push(target_pkg_or_sentinel.to_string());
    }
    if modified.is_empty() {
        return Err("No loading screen packages could be patched in CookedPCConsole.".into());
    }
    clear_rl_texture_cache();
    Ok((
        format!("Applied Custom Loading Screen across {} package(s)", modified.len()),
        modified,
    ))
}

pub fn render_loading_screen_preview(img: Option<&RgbaImage>, width: u32, height: u32) -> RgbaImage {
    let w = width.max(240);
    let h = height.max(135);
    let mut canvas = if let Some(src) = img {
        imageops::resize(src, w, h, FilterType::Triangle)
    } else {
        generate_procedural_sky("Neon Synth Sunset", w, h)
    };
    // Bottom Rocket League loading bar vignette
    let bar_top = (h as f32 * 0.80) as u32;
    for y in bar_top..h {
        let a = ((y - bar_top) as f32 / (h - bar_top).max(1) as f32 * 0.82).clamp(0.0, 0.85);
        for x in 0..w {
            let p = canvas.get_pixel(x, y).0;
            canvas.put_pixel(
                x,
                y,
                Rgba([
                    (p[0] as f32 * (1.0 - a)) as u8,
                    (p[1] as f32 * (1.0 - a)) as u8,
                    (p[2] as f32 * (1.0 - a)) as u8,
                    255,
                ]),
            );
        }
    }
    draw_text_5x7(&mut canvas, "LOADING ARENA...", 16, h.saturating_sub(20), 2, Rgba([244, 245, 250, 255]));
    canvas
}

// ── 5. Custom Startup Splash Screen (`TAGame\Splash\PCConsole\Splash.bmp`) ──

/// Resolves `<TAGame>\Splash\PCConsole\Splash.bmp` from `CookedPCConsole`.
pub fn splash_bmp_path(cooked_dir: &Path) -> Option<PathBuf> {
    Some(
        cooked_dir
            .parent()?
            .join("Splash")
            .join("PCConsole")
            .join("Splash.bmp"),
    )
}

pub fn splash_bak_path(splash_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.bak", splash_path.display()))
}

pub fn is_splash_swapped(cooked_dir: &Path) -> bool {
    splash_bmp_path(cooked_dir).map_or(false, |p| splash_bak_path(&p).is_file())
}

fn clear_file_readonly(p: &Path) {
    if let Ok(meta) = fs::metadata(p) {
        let mut perm = meta.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(p, perm);
        }
    }
}

/// Backs up vanilla `Splash.bmp` to `Splash.bmp.bak` (plus Pristine Vault) and writes a `512x512` 24-bit RGB BMP.
pub fn inject_custom_splash_bmp(cooked_dir: &Path, img: &RgbaImage) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let splash = splash_bmp_path(cooked_dir)
        .ok_or("Could not resolve TAGame\\Splash\\PCConsole\\Splash.bmp from CookedPCConsole path.")?;
    let parent = splash.parent().ok_or("Invalid Splash.bmp parent folder")?;
    if !parent.is_dir() && !splash.is_file() {
        return Err(format!("Splash directory not found: {}", parent.display()));
    }
    let bak = splash_bak_path(&splash);
    if splash.is_file() && !bak.is_file() {
        fs::copy(&splash, &bak).map_err(|e| format!("Failed backing up Splash.bmp: {e}"))?;
        clear_file_readonly(&bak);
    }

    let resized = imageops::resize(img, 512, 512, FilterType::Lanczos3);
    let mut rgb = image::RgbImage::new(512, 512);
    for (x, y, px) in resized.enumerate_pixels() {
        let a = px[3] as f32 / 255.0;
        let r = (px[0] as f32 * a).round().clamp(0.0, 255.0) as u8;
        let g = (px[1] as f32 * a).round().clamp(0.0, 255.0) as u8;
        let b = (px[2] as f32 * a).round().clamp(0.0, 255.0) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    let mut bmp_bytes = Vec::with_capacity(786_500);
    image::DynamicImage::ImageRgb8(rgb)
        .write_to(&mut Cursor::new(&mut bmp_bytes), ImageFormat::Bmp)
        .map_err(|e| format!("Failed encoding Splash BMP: {e}"))?;
    if splash.is_file() {
        clear_file_readonly(&splash);
    }
    fs::write(&splash, bmp_bytes).map_err(|e| format!("Failed writing {}: {e}", splash.display()))?;
    Ok(format!("Applied Custom 512x512 Startup Splash ({})", splash.display()))
}

/// Restores `Splash.bmp` from `Splash.bmp.bak`.
pub fn restore_custom_splash_bmp(cooked_dir: &Path) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let splash = splash_bmp_path(cooked_dir)
        .ok_or("Could not resolve Splash.bmp path.")?;
    let bak = splash_bak_path(&splash);
    if !bak.is_file() {
        return Err("No vanilla Splash.bmp.bak backup found.".into());
    }
    if splash.is_file() {
        clear_file_readonly(&splash);
    }
    fs::copy(&bak, &splash).map_err(|e| format!("Failed restoring Splash.bmp: {e}"))?;
    clear_file_readonly(&bak);
    let _ = fs::remove_file(&bak);
    Ok("Restored vanilla Startup Splash (Splash.bmp)".into())
}

