//! Avatar Border (PFP) compositor/injector & 14:3 Player Banner injector.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::texture2d::*;
#[allow(unused_imports)]
use super::decal::*;
#[allow(unused_imports)]
use super::ball_and_tint::*;

/// Discovers all `AvatarBorder_*_SF.upk` (and obfuscated catalog border) packages in `cooked_dir`,
/// using the official catalog product names so names match the Avatar Border swapper section 1:1.
pub fn list_avatar_border_packages_with_catalog(cooked_dir: &Path, catalog: &[CatalogItem]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return out;
    };
    let mut disk_map: HashMap<String, String> = HashMap::new();
    for entry in entries.flatten() {
        let nm = entry.file_name().to_string_lossy().to_string();
        let low = nm.to_lowercase();
        if low.ends_with(".upk") {
            disk_map.insert(low, nm);
        }
    }

    let mut seen_pkgs: HashSet<String> = HashSet::new();
    for it in catalog {
        if !(it.slot.eq_ignore_ascii_case("Avatar Border") || it.slot.eq_ignore_ascii_case("PlayerAvatarBorder")) {
            continue;
        }
        let low_pkg = it.asset_package.to_lowercase();
        if low_pkg.is_empty() || low_pkg.ends_with("_t_sf.upk") {
            continue;
        }
        if let Some(real_nm) = disk_map.get(&low_pkg) {
            if seen_pkgs.insert(low_pkg) {
                let lbl = if it.product.trim().is_empty() {
                    real_nm.clone()
                } else {
                    it.product.trim().to_string()
                };
                out.push((lbl, real_nm.clone()));
            }
        }
    }

    for (low, nm) in &disk_map {
        if low.starts_with("avatarborder_") && low.ends_with("_sf.upk") && !low.ends_with("_t_sf.upk") {
            if seen_pkgs.insert(low.clone()) {
                let no_pfx = nm
                    .strip_prefix("AvatarBorder_")
                    .or_else(|| nm.strip_prefix("avatarborder_"))
                    .unwrap_or(nm);
                let label = no_pfx
                    .strip_suffix("_SF.upk")
                    .or_else(|| no_pfx.strip_suffix("_sf.upk"))
                    .unwrap_or(no_pfx)
                    .replace('_', " ");
                out.push((label, nm.clone()));
            }
        }
    }

    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    // Keep Default at the top for quick selection
    if let Some(pos) = out.iter().position(|(_, pkg)| pkg.to_lowercase() == "avatarborder_default_sf.upk") {
        let def = out.remove(pos);
        out.insert(0, def);
    }
    out
}

/// Discovers all 177+ Avatar Border packages in `cooked_dir` using catalog display names.
pub fn list_avatar_border_packages(cooked_dir: &Path) -> Vec<(String, String)> {
    let catalog = load_catalog_items(Some(cooked_dir));
    list_avatar_border_packages_with_catalog(cooked_dir, &catalog)
}

/// Discovers all Player Banner packages in `cooked_dir`, matching `Player Banner` catalog names 1:1.
pub fn list_player_banner_packages_with_catalog(cooked_dir: &Path, catalog: &[CatalogItem]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return out;
    };
    let mut disk_map: HashMap<String, String> = HashMap::new();
    for entry in entries.flatten() {
        let nm = entry.file_name().to_string_lossy().to_string();
        let low = nm.to_lowercase();
        if low.ends_with(".upk") {
            disk_map.insert(low, nm);
        }
    }

    let mut seen_pkgs: HashSet<String> = HashSet::new();
    for it in catalog {
        if !it.slot.eq_ignore_ascii_case("Player Banner") {
            continue;
        }
        let low_pkg = it.asset_package.to_lowercase();
        if low_pkg.is_empty() || low_pkg.ends_with("_t_sf.upk") {
            continue;
        }
        if let Some(real_nm) = disk_map.get(&low_pkg) {
            if seen_pkgs.insert(low_pkg) {
                let lbl = if it.product.trim().is_empty() {
                    real_nm.clone()
                } else {
                    it.product.trim().to_string()
                };
                out.push((lbl, real_nm.clone()));
            }
        }
    }

    for (low, nm) in &disk_map {
        if (low.starts_with("playerbanner_") || low.starts_with("banner_"))
            && low.ends_with("_sf.upk")
            && !low.ends_with("_t_sf.upk")
        {
            if seen_pkgs.insert(low.clone()) {
                let ascii_low = nm.to_ascii_lowercase();
                let prefix_len = if ascii_low.starts_with("playerbanner_") { 13 } else { 7 };
                let end_len = nm.len().saturating_sub(7);
                let clean = if prefix_len <= end_len && nm.is_char_boundary(prefix_len) && nm.is_char_boundary(end_len) {
                    &nm[prefix_len..end_len]
                } else {
                    nm.as_str()
                };
                let label = clean.replace('_', " ");
                out.push((label, nm.clone()));
            }
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out
}

/// Discovers all 730+ `PlayerBanner_*_SF.upk` and `Banner_*_SF.upk` packages in `cooked_dir`.
pub fn list_player_banner_packages(cooked_dir: &Path) -> Vec<(String, String)> {
    let catalog = load_catalog_items(Some(cooked_dir));
    list_player_banner_packages_with_catalog(cooked_dir, &catalog)
}

// ── 1. Custom Profile Picture Injector & Composite Border Preview ──────────

pub(super) fn render_pfp_into_border_frame(border_img: &RgbaImage, user_img: Option<&RgbaImage>) -> RgbaImage {
    use std::collections::VecDeque;

    let w = border_img.width() as usize;
    let h = border_img.height() as usize;
    if w == 0 || h == 0 {
        return border_img.clone();
    }
    let mut canvas = RgbaImage::from_pixel(w as u32, h as u32, Rgba([0, 0, 0, 0]));

    // 1. Flood-fill from canvas perimeter across low-alpha pixels to find every pixel strictly outside the border frame.
    let mut outside = vec![false; w * h];
    let mut q = VecDeque::new();
    for x in 0..w {
        for y in [0usize, h - 1] {
            let idx = y * w + x;
            if !outside[idx] && border_img.get_pixel(x as u32, y as u32)[3] < 140 {
                outside[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    for y in 0..h {
        for x in [0usize, w - 1] {
            let idx = y * w + x;
            if !outside[idx] && border_img.get_pixel(x as u32, y as u32)[3] < 140 {
                outside[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = q.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < w && ny < h {
                let idx = ny * w + nx;
                if !outside[idx] && border_img.get_pixel(nx as u32, ny as u32)[3] < 140 {
                    outside[idx] = true;
                    q.push_back((nx, ny));
                }
            }
        }
    }

    // 2. Collect the enclosed interior cutout mask; if a border has an open top/bottom gap so outside reaches center,
    //    fall back to an inscribed ellipse strictly within the border's opaque frame bounds.
    let mut inside = vec![false; w * h];
    let mut inside_cnt = 0usize;
    let (mid_x, mid_y) = (w / 2, h / 2);
    let (core_x0, core_x1) = (w * 35 / 100, w * 65 / 100);
    let (core_y0, core_y1) = (h * 35 / 100, h * 65 / 100);
    if !outside[mid_y * w + mid_x] {
        // Flood from center through everything not marked outside (includes soft inner edge pixels under border AA)
        let mut iq = VecDeque::new();
        inside[mid_y * w + mid_x] = true;
        iq.push_back((mid_x, mid_y));
        while let Some((x, y)) = iq.pop_front() {
            inside_cnt += 1;
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < w && ny < h {
                    let idx = ny * w + nx;
                    if !inside[idx]
                        && !outside[idx]
                        && (border_img.get_pixel(nx as u32, ny as u32)[3] < 235
                            || (nx >= core_x0 && nx <= core_x1 && ny >= core_y0 && ny <= core_y1))
                    {
                        inside[idx] = true;
                        iq.push_back((nx, ny));
                    }
                }
            }
        }
    }
    let min_inside = (w * h / 36).max(200);
    if inside_cnt < min_inside {
        // Fallback for open-frame decorative borders: tight inscribed circle inside frame bounds
        inside.fill(false);
        let (mut bx0, mut by0, mut bx1, mut by1) = (w * 13 / 100, h * 13 / 100, w * 86 / 100, h * 86 / 100);
        let mut any_opaque = false;
        for y in 0..h {
            for x in 0..w {
                if border_img.get_pixel(x as u32, y as u32)[3] > 64 {
                    if !any_opaque {
                        bx0 = x; bx1 = x; by0 = y; by1 = y; any_opaque = true;
                    } else {
                        bx0 = bx0.min(x); bx1 = bx1.max(x); by0 = by0.min(y); by1 = by1.max(y);
                    }
                }
            }
        }
        let cx = (bx0 + bx1) as f32 * 0.5;
        let cy = (by0 + by1) as f32 * 0.5;
        let pad = (w.min(h) as f32 * 0.05).max(3.0);
        let rx = ((bx1 - bx0) as f32 * 0.5 - pad).max(w as f32 * 0.16);
        let ry = ((by1 - by0) as f32 * 0.5 - pad).max(h as f32 * 0.16);
        for y in 0..h {
            for x in 0..w {
                let norm = ((x as f32 - cx) / rx).powi(2) + ((y as f32 - cy) / ry).powi(2);
                if norm <= 1.0 {
                    inside[y * w + x] = true;
                }
            }
        }
    }

    // 3. Bounding box of interior cutout so user's PFP fills the exact visible hole cleanly.
    let (mut ix0, mut iy0, mut ix1, mut iy1) = (w - 1, h - 1, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            if inside[y * w + x] {
                ix0 = ix0.min(x); ix1 = ix1.max(x);
                iy0 = iy0.min(y); iy1 = iy1.max(y);
            }
        }
    }
    let hole_w = (ix1.saturating_sub(ix0) + 1).max(1) as u32;
    let hole_h = (iy1.saturating_sub(iy0) + 1).max(1) as u32;

    if let Some(u) = user_img {
        let pfp_resized = imageops::resize(u, hole_w, hole_h, FilterType::Lanczos3);
        for y in iy0..=iy1 {
            for x in ix0..=ix1 {
                if inside[y * w + x] {
                    let px = pfp_resized.get_pixel((x - ix0) as u32, (y - iy0) as u32);
                    canvas.put_pixel(x as u32, y as u32, *px);
                }
            }
        }
    } else {
        let sc = (w.min(h) as f32) / 120.0;
        let cx_f = w as f32 * 0.5;
        let head_cy = h as f32 * (52.0 / 120.0);
        let body_cy = h as f32 * (96.0 / 120.0);
        for y in iy0..=iy1 {
            for x in ix0..=ix1 {
                if inside[y * w + x] {
                    let dx = (x as f32 - cx_f) / sc;
                    let dy_h = (y as f32 - head_cy) / sc;
                    let dy_b = (y as f32 - body_cy) / sc;
                    let head = (dx * dx + dy_h * dy_h).sqrt() < 14.0;
                    let body = (dx / 24.0).powi(2) + (dy_b / 22.0).powi(2) < 1.0;
                    let col = if head || body {
                        Rgba([78, 92, 118, 255])
                    } else {
                        Rgba([28, 34, 48, 255])
                    };
                    canvas.put_pixel(x as u32, y as u32, col);
                }
            }
        }
    }

    // 4. Composite the border frame on top; pixels outside the border stay alpha == 0.
    image::imageops::overlay(&mut canvas, border_img, 0, 0);
    canvas
}

pub(super) fn is_ignored_border_aux_texture(full_lower: &str) -> bool {
    full_lower.contains("thumb_")
        || full_lower.contains(".thumb")
        || full_lower.ends_with("_dial")
        || full_lower.ends_with("_glass")
        || full_lower.contains(".pips_")
}

pub(super) fn border_layer_priority(full_lower: &str) -> u8 {
    if full_lower.contains("staticlayer") || full_lower.contains("staticbg") || full_lower.contains("staticframe") {
        0
    } else if full_lower.contains("paintedlayer") {
        2
    } else if full_lower.contains("tintedlayer") {
        3
    } else {
        1
    }
}

fn sanitize_border_frame_cutout_any_size(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    if w == 120 && h == 120 {
        crate::upk_engine::sanitize_avatar_border_cutout(img);
        return;
    }
    if w < 64 || h < 64 {
        return;
    }
    // Proportional inner avatar cutout matching vanilla 120x120 ([21..=98] => 17.5%..82.5%)
    let x0 = ((w as f32) * (21.0 / 120.0)).round() as u32;
    let x1 = ((w as f32) * (99.0 / 120.0)).round().min(w as f32) as u32;
    let y0 = ((h as f32) * (21.0 / 120.0)).round() as u32;
    let y1 = ((h as f32) * (99.0 / 120.0)).round().min(h as f32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
}

/// Selects decodable border frame `Texture2D` export indices (`(priority, exp_idx)`),
/// skipping inventory `Thumb_*` icons and tiny accessory sprites without a center cutout.
pub(super) fn select_avatar_border_frame_exports(upk: &UnpackedUpk, cooked_dir: Option<&Path>) -> Vec<(u8, usize, RgbaImage)> {
    let mut cands = Vec::new();
    let mut opaque_fallback = Vec::new();
    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" {
            continue;
        }
        let full_low = upk.full_export_path(idx + 1).to_lowercase();
        if is_ignored_border_aux_texture(&full_low) {
            continue;
        }
        if let Some(mut im) = decode_texture2d_export(upk, idx, cooked_dir) {
            let (w, h) = im.dimensions();
            if w < 64 || h < 64 {
                continue;
            }
            let center_a = im.get_pixel(w / 2, h / 2)[3];
            // Require center cutout transparency unless every frame was previously modified without a clean backup
            if center_a < 180 {
                cands.push((border_layer_priority(&full_low), idx, im));
            } else if (w as i32 - h as i32).abs() <= (w.max(h) as i32 / 4) {
                sanitize_border_frame_cutout_any_size(&mut im);
                opaque_fallback.push((border_layer_priority(&full_low), idx, im));
            }
        }
    }
    if cands.is_empty() {
        cands = opaque_fallback;
    }
    cands.sort_by_key(|(prio, idx, _)| (*prio, *idx));
    cands
}

/// Extracts the `AvatarBorder` frame texture (120x120..600x600, BGRA8 or DXT5, from pristine vault if modified)
/// and composites the user's PFP cleanly inside the frame cutout as a 120x120 RGBA preview.
pub fn compose_pfp_with_border_preview(
    cooked_dir: &Path,
    border_pkg: &str,
    user_img: Option<&RgbaImage>,
) -> Option<RgbaImage> {
    let raw_p = cooked_dir.join(border_pkg);
    let src_p = pristine_source_path_or_live(&raw_p);
    let (upk, _) = unpack_upk_from_disk(&src_p).ok()?;

    let layers = select_avatar_border_frame_exports(&upk, Some(cooked_dir));
    let composite_frame = if !layers.is_empty() {
        let (_, _, first) = &layers[0];
        let (bw, bh) = first.dimensions();
        let mut combined = first.clone();
        // Overlay PaintedLayer / TintedLayer cleanly if present alongside StaticLayer,
        // without stacking multiple animation frames (same priority != painted/tinted).
        for (prio, _, layer_im) in layers.iter().skip(1) {
            if *prio == 2 || *prio == 3 {
                let resized = if layer_im.dimensions() != (bw, bh) {
                    imageops::resize(layer_im, bw, bh, FilterType::Lanczos3)
                } else {
                    layer_im.clone()
                };
                image::imageops::overlay(&mut combined, &resized, 0, 0);
            }
        }
        combined
    } else {
        // Legacy byte-pattern fallback for any 120x120 BGRA8 border
        let marker = [0x00, 0xE1, 0x00, 0x00, 0x00, 0xE1, 0x00, 0x00];
        let rel = upk.file_bytes.windows(8).position(|w| w == marker)?;
        let end = rel.checked_add(8 + 57600)?;
        let pix = upk.file_bytes.get(rel + 8..end)?;
        decode_bgra8(120, 120, pix)?
    };

    let preview = render_pfp_into_border_frame(&composite_frame, user_img);
    if preview.dimensions() != (120, 120) {
        Some(imageops::resize(&preview, 120, 120, FilterType::Lanczos3))
    } else {
        Some(preview)
    }
}

pub(super) fn encode_border_mip_bytes(img: &RgbaImage, fmt: &str) -> Option<Vec<u8>> {
    if fmt == "PF_A8R8G8B8" {
        Some(encode_bgra8(img))
    } else if fmt == "PF_DXT1" {
        Some(encode_dxt1(img))
    } else if fmt == "PF_DXT5" {
        Some(encode_dxt5(img))
    } else {
        None
    }
}

/// Patches every inline mipmap level inside a border `Texture2D` export in-place (preserving exact UPK offsets).
pub(super) fn patch_border_tex2d_export_in_place(
    upk: &UnpackedUpk,
    exp_idx: usize,
    mod_bytes: &mut [u8],
    user_img: &RgbaImage,
) -> Option<usize> {
    let exp = upk.exports.get(exp_idx)?;
    if upk.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > mod_bytes.len() {
        return None;
    }
    let slice = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let (props_end, fmt, _, sx, sy) = parse_tex2d_header_props(upk, slice);
    if props_end == 0 {
        return None;
    }
    let (mip_off, mcnt) = find_tex2d_mip_array_start(slice, props_end)?;

    let mut inline_mips: Vec<(usize, u32, u32, usize)> = Vec::new();
    let mut cur = mip_off + 4;
    for _ in 0..mcnt {
        if cur + 12 > slice.len() {
            break;
        }
        let mf = read_u32_le(slice, cur);
        let md_i = read_i32_le(slice, cur + 8);
        if (mf & 0x11) == 0 && md_i > 0 {
            let pix_rel = cur + 12;
            let md = md_i as usize;
            if pix_rel + md + 8 > slice.len() {
                break;
            }
            let mw = read_u32_le(slice, pix_rel + md);
            let mh = read_u32_le(slice, pix_rel + md + 4);
            inline_mips.push((pix_rel, mw, mh, md));
            cur = pix_rel + md + 8;
        } else if cur + 28 <= slice.len() {
            cur += 28;
        } else {
            break;
        }
    }
    if inline_mips.is_empty() {
        return None;
    }
    let (m0_rel, w0, h0, md0) = inline_mips[0];
    // If Mip0 lives externally in .tfc (inline mip is smaller than full SizeX/SizeY),
    // return None so inject_custom_pfp upgrades the full-resolution texture inline.
    if sx >= 64 && sy >= 64 && (w0 < sx || h0 < sy) {
        return None;
    }
    let mut border0 = decode_pixel_bytes(w0, h0, &fmt, &slice[m0_rel..m0_rel + md0])?;
    if border0.get_pixel(w0 / 2, h0 / 2)[3] >= 180 {
        // Already-modified border without a clean backup: carve out the old PFP before overlaying the new one
        sanitize_border_frame_cutout_any_size(&mut border0);
    }
    let composited0 = render_pfp_into_border_frame(&border0, Some(user_img));

    let mut written = 0usize;
    for (pix_rel, mw, mh, md) in inline_mips {
        if mw == 0 || mh == 0 {
            continue;
        }
        let mip_im = if mw == w0 && mh == h0 {
            composited0.clone()
        } else {
            imageops::resize(&composited0, mw, mh, FilterType::Lanczos3)
        };
        if let Some(encoded) = encode_border_mip_bytes(&mip_im, &fmt) {
            if encoded.len() == md {
                let abs = exp.serial_offset + pix_rel;
                mod_bytes[abs..abs + md].copy_from_slice(&encoded);
                written += 1;
            }
        }
    }
    if written > 0 { Some(written) } else { None }
}

pub fn inject_custom_pfp(
    cooked_dir: &Path,
    target_border_pkg: &str,
    user_img: &RgbaImage,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(target_border_pkg);
    if !target_path.exists() {
        return Err(format!("Avatar border package not found: {}", target_path.display()));
    }

    let read_src = pristine_source_path_for_swap(&target_path)?;
    let (unpacked, orig_raw) = unpack_upk_from_disk(&read_src)?;
    let mut mod_bytes = unpacked.file_bytes.clone();
    let mut patched_count = 0usize;
    let mut resized_reps: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();

    // 1. Export-aware injection covering all 177+ BGRA8 & DXT5 borders (including .tfc-backed Mip0)
    let cands = select_avatar_border_frame_exports(&unpacked, Some(cooked_dir));
    if !cands.is_empty() {
        let has_static = cands.iter().any(|(prio, _, _)| *prio == 0);
        for (prio, exp_idx, frame_im) in &cands {
            // When StaticLayer/StaticBG exists alongside PaintedLayer/TintedLayer, patch only the static base layer
            // (and fallback to all frame layers when no Static* layer exists).
            if has_static && *prio > 0 {
                continue;
            }
            if let Some(cnt) = patch_border_tex2d_export_in_place(&unpacked, *exp_idx, &mut mod_bytes, user_img) {
                patched_count += cnt;
            } else {
                let exp = &unpacked.exports[*exp_idx];
                let orig_ser = &unpacked.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                let composited = render_pfp_into_border_frame(frame_im, Some(user_img));
                let (tw, th) = scale_pow2_capped(frame_im.width(), frame_im.height(), 512);
                if let Ok((new_ser, mcnt, _)) =
                    build_inline_texture2d_serial_with_names(&unpacked, orig_ser, &composited, tw, th, true, &mut added_names)
                {
                    resized_reps.push((*exp_idx, new_ser));
                    patched_count += mcnt;
                }
            }
        }
    }

    // 2. Fallback byte-pattern scanner for legacy 120x120 BGRA8 mips if export walk didn't match
    if patched_count == 0 {
        let marker = [0x00, 0xE1, 0x00, 0x00, 0x00, 0xE1, 0x00, 0x00]; // (57600, 57600)
        let mut search_from = 0usize;
        while search_from + 8 <= mod_bytes.len() {
            let Some(rel) = mod_bytes[search_from..].windows(8).position(|w| w == marker) else {
                break;
            };
            let pos = search_from + rel;
            let pix_start = pos + 8;
            if pix_start + 57600 <= mod_bytes.len() {
                if let Some(mut border_img) = decode_bgra8(120, 120, &mod_bytes[pix_start..pix_start + 57600]) {
                    if border_img.get_pixel(60, 60)[3] >= 180 {
                        crate::upk_engine::sanitize_avatar_border_cutout(&mut border_img);
                    }
                    let canvas = render_pfp_into_border_frame(&border_img, Some(user_img));
                    let bgra = encode_bgra8(&canvas);
                    mod_bytes[pix_start..pix_start + 57600].copy_from_slice(&bgra);
                    patched_count += 1;
                }
                search_from = pix_start + 57600;
            } else {
                break;
            }
        }
    }
    if patched_count == 0 {
        return Err(format!("Unsupported or empty avatar border texture in {}", target_border_pkg));
    }

    let built = if !resized_reps.is_empty() {
        rebuild_upk_with_mod_resized_added_and_names_to_vec(
            &orig_raw,
            &unpacked,
            &mod_bytes,
            &resized_reps,
            &[],
            &added_names,
            &unpacked.key,
        )?
    } else {
        rebuild_upk_selective_chunks_to_vec(&orig_raw, &unpacked, &mod_bytes, &unpacked.key)?
    };
    verify_written_upk(&built, &target_path, None)?;
    commit_swapped_bytes(&target_path, &built)?;
    clear_rl_texture_cache();
    Ok(format!("Injected custom Profile Picture into {} ({} mips)", target_border_pkg, patched_count))
}

// ── 2. Custom Player Banner Injector (420x100 BGRA8 / Texture2D Inline) ──────

pub fn inject_custom_banner(
    cooked_dir: &Path,
    target_banner_pkg: &str,
    user_img: &RgbaImage,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(target_banner_pkg);
    if !target_path.exists() {
        return Err(format!("Player banner package not found: {}", target_path.display()));
    }

    let read_src = pristine_source_path_for_swap(&target_path)?;
    let (unpacked, orig_raw) = unpack_upk_from_disk(&read_src)?;
    let mut mod_bytes = unpacked.file_bytes.clone();

    let banner_resized = imageops::resize(user_img, 420, 100, FilterType::Lanczos3);
    let bgra = encode_bgra8(&banner_resized);

    let marker = [0x40, 0x90, 0x02, 0x00, 0x40, 0x90, 0x02, 0x00]; // (168000, 168000)
    let mut patched_count = 0usize;
    let mut search_from = 0usize;
    while search_from + 8 <= mod_bytes.len() {
        let Some(rel) = mod_bytes[search_from..].windows(8).position(|w| w == marker) else {
            break;
        };
        let pos = search_from + rel;
        let pix_start = pos + 8;
        if pix_start + 168000 <= mod_bytes.len() {
            mod_bytes[pix_start..pix_start + 168000].copy_from_slice(&bgra);
            patched_count += 1;
            search_from = pix_start + 168000;
        } else {
            break;
        }
    }
    let mut resized_reps: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();
    if patched_count == 0 {
        let mut cands: Vec<(u8, usize, u32, u32)> = Vec::new();
        for (idx, exp) in unpacked.exports.iter().enumerate() {
            if unpacked.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > unpacked.file_bytes.len() {
                continue;
            }
            let obj_low = unpacked.resolve_name(exp.object_name).to_lowercase();
            let full_low = unpacked.full_export_path(idx + 1).to_lowercase();
            if obj_low.contains("thumb")
                || obj_low.contains("icon")
                || obj_low.contains("mask")
                || obj_low.ends_with("_n")
                || obj_low.contains("normal")
                || obj_low.contains("curvature")
                || obj_low.contains("blank")
                || obj_low.contains("_fx")
                || full_low.contains(".thumb")
            {
                continue;
            }
            let ser = &unpacked.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
            let (pe, _, _, sx, sy) = parse_tex2d_header_props(&unpacked, ser);
            if pe == 0 || find_tex2d_mip_array_start(ser, pe).is_none() {
                continue;
            }
            let prio = if obj_low.contains("banner") || obj_low.ends_with("_d") || obj_low.contains("diff") {
                0u8
            } else {
                1u8
            };
            cands.push((prio, idx, sx.max(512), sy.max(128)));
        }
        cands.sort_by_key(|&(prio, idx, sx, _)| (prio, std::cmp::Reverse(sx), idx));
        for (_prio, idx, sx, sy) in cands {
            if patch_single_inline_mip_in_place(&unpacked, idx, &mut mod_bytes, user_img).is_ok() {
                patched_count += 1;
            } else {
                let exp = &unpacked.exports[idx];
                let ser = &unpacked.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                let (tw, th) = if sx >= sy * 2 {
                    (sx.clamp(256, 1024).next_power_of_two(), sy.clamp(64, 256).next_power_of_two())
                } else {
                    (512, 128)
                };
                if let Ok((new_ser, mcnt, _)) =
                    build_inline_texture2d_serial_with_names(&unpacked, ser, user_img, tw, th, false, &mut added_names)
                {
                    resized_reps.push((idx, new_ser));
                    patched_count += mcnt;
                    break;
                }
            }
        }
    }
    if patched_count == 0 {
        patched_count = patch_any_inline_texture_mips(&unpacked, &mut mod_bytes, user_img);
    }
    if patched_count == 0 {
        return Err(format!("Banner texture mip not found in {}", target_banner_pkg));
    }

    let built = if !resized_reps.is_empty() {
        rebuild_upk_with_mod_resized_added_and_names_to_vec(
            &orig_raw,
            &unpacked,
            &mod_bytes,
            &resized_reps,
            &[],
            &added_names,
            &unpacked.key,
        )?
    } else {
        rebuild_upk_selective_chunks_to_vec(&orig_raw, &unpacked, &mod_bytes, &unpacked.key)?
    };
    verify_written_upk(&built, &target_path, None)?;
    commit_swapped_bytes(&target_path, &built)?;
    clear_rl_texture_cache();
    Ok(format!("Injected custom 14:3 Player Banner into {} ({} mips)", target_banner_pkg, patched_count))
}

