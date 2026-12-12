//! Deterministic UE3 `Texture2D` decoder, metadata inspector & inline mip patcher/rebuilder.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::pfp_banner::*;
#[allow(unused_imports)]
use super::decal::*;
#[allow(unused_imports)]
use super::ball_and_tint::*;

// ── Shared Deterministic UE3 Texture2D Decoder & Inline Mip Rebuilder ────────

pub(super) fn parse_tex2d_header_props(upk: &UnpackedUpk, slice: &[u8]) -> (usize, String, String, u32, u32) {
    let limit = slice.len().min(64);
    let mut props_end = 0usize;
    let mut props = Vec::new();
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (e, pr, ok) = parse_property_stream(upk, slice, st);
        if ok && !pr.is_empty() {
            props_end = e;
            props = pr;
            break;
        }
    }
    let mut fmt = String::from("PF_DXT5");
    let mut tfc = String::from("None");
    let mut sx = 0u32;
    let mut sy = 0u32;
    for pr in &props {
        let abs = pr.value_offset;
        if pr.name == "Format" && pr.size >= 8 && abs + 4 <= slice.len() {
            fmt = upk.resolve_name(read_i32_le(slice, abs)).to_string();
        } else if pr.name == "TextureFileCacheName" && pr.size >= 8 && abs + 4 <= slice.len() {
            tfc = upk.resolve_name(read_i32_le(slice, abs)).to_string();
        } else if pr.name == "SizeX" && pr.size == 4 && abs + 4 <= slice.len() {
            sx = read_u32_le(slice, abs);
        } else if pr.name == "SizeY" && pr.size == 4 && abs + 4 <= slice.len() {
            sy = read_u32_le(slice, abs);
        }
    }
    (props_end, fmt, tfc, sx, sy)
}

pub(super) fn find_tex2d_mip_array_start(slice: &[u8], props_end: usize) -> Option<(usize, usize)> {
    // SourceArt FByteBulkData sits immediately at props_end (12 bytes when unused/empty)
    for off in (props_end..props_end.saturating_add(40).min(slice.len().saturating_sub(31))).step_by(4) {
        if off + 32 > slice.len() {
            break;
        }
        let cnt = read_i32_le(slice, off);
        if (1..=16).contains(&cnt) {
            let mf = read_u32_le(slice, off + 4);
            let mu = read_i32_le(slice, off + 8);
            let sx = read_u32_le(slice, off + 24);
            let sy = read_u32_le(slice, off + 28);
            if mu > 0 && ((mf & 0x01) != 0 || mu <= 67_108_864) {
                return Some((off, cnt as usize));
            }
            if mu == 0 && (mf & 0x21) != 0 && sx >= 4 && sy >= 4 && sx <= 8192 && sy <= 8192 && sx.is_power_of_two() && sy.is_power_of_two() {
                return Some((off, cnt as usize));
            }
        }
    }
    None
}

pub(super) fn decode_pixel_bytes(w: u32, h: u32, fmt: &str, raw: &[u8]) -> Option<RgbaImage> {
    let px_cnt = (w as usize) * (h as usize);
    if fmt == "PF_A8R8G8B8" || raw.len() == px_cnt * 4 {
        decode_bgra8(w, h, raw)
    } else if fmt == "PF_DXT1" || raw.len() * 2 == px_cnt {
        decode_dxt1(w, h, raw)
    } else {
        decode_dxt5(w, h, raw)
    }
}

/// Decodes the highest-resolution mip of a `Texture2D` export (`exp_idx`) from either external
/// `.tfc` cache (using `cooked_dir`) or inline mips (`12`-byte inline mip headers).
pub fn decode_texture2d_export(
    upk: &UnpackedUpk,
    exp_idx: usize,
    cooked_dir: Option<&Path>,
) -> Option<RgbaImage> {
    let exp = upk.exports.get(exp_idx)?;
    if upk.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > upk.file_bytes.len() {
        return None;
    }
    let slice = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let (props_end, fmt, tfc, _, _) = parse_tex2d_header_props(upk, slice);
    if props_end == 0 {
        return None;
    }
    let (mip_off, mcnt) = find_tex2d_mip_array_start(slice, props_end)?;
    let mut cur = mip_off + 4;
    let mut best_tfc: Option<(u32, u32, u64, usize)> = None;
    let mut best_inline: Option<(u32, u32, &[u8])> = None;

    for _ in 0..mcnt {
        if cur + 12 > slice.len() {
            break;
        }
        let mf = read_u32_le(slice, cur);
        let md_i = read_i32_le(slice, cur + 8);
        if (mf & 0x11) == 0 && md_i > 0 {
            cur += 12; // Inline mip header = flags(4) + elem(4) + disk(4)
            let md = md_i as usize;
            if cur + md + 8 > slice.len() {
                break;
            }
            let pix = &slice[cur..cur + md];
            cur += md;
            let mw = read_u32_le(slice, cur);
            let mh = read_u32_le(slice, cur + 4);
            cur += 8;
            if best_inline.map_or(true, |b| mw > b.0) {
                best_inline = Some((mw, mh, pix));
            }
        } else if cur + 28 <= slice.len() {
            let moff = read_i64_le(slice, cur + 12) as u64;
            let mw = read_u32_le(slice, cur + 20);
            let mh = read_u32_le(slice, cur + 24);
            cur += 28;
            if (mf & 0x01) != 0 && md_i > 16 && tfc != "None" && best_tfc.is_none() {
                best_tfc = Some((mw, mh, moff, md_i as usize));
            }
        } else {
            break;
        }
    }

    if let (Some((w, h, off, dsz)), Some(cdir)) = (best_tfc, cooked_dir) {
        if dsz > 0 && dsz <= 64 * 1024 * 1024 {
            let tfcp = cdir.join(format!("{}.tfc", tfc));
            if let Ok(mut f) = File::open(&tfcp) {
                if f.seek(SeekFrom::Start(off)).is_ok() {
                    let mut buf = vec![0u8; dsz];
                    if f.read_exact(&mut buf).is_ok() {
                        let raw = if buf.len() >= 4 && read_u32_le(&buf, 0) == PACKAGE_FILE_TAG {
                            let Ok(dec) = decompress_chunk_payload(&buf) else {
                                return best_inline.and_then(|(iw, ih, pix)| decode_pixel_bytes(iw, ih, &fmt, pix));
                            };
                            dec
                        } else {
                            buf
                        };
                        if let Some(im) = decode_pixel_bytes(w, h, &fmt, &raw) {
                            return Some(im);
                        }
                    }
                }
            }
        }
    }

    if let Some((w, h, pix)) = best_inline {
        return decode_pixel_bytes(w, h, &fmt, pix);
    }
    None
}

pub(super) fn resolve_or_add_name(upk: &UnpackedUpk, added_names: &mut Vec<String>, name: &str) -> i32 {
    if let Some(existing) = upk.find_name_index(name) {
        existing
    } else if let Some(pos) = added_names.iter().position(|n| n.eq_ignore_ascii_case(name)) {
        (upk.names.len() + pos) as i32
    } else {
        let idx = (upk.names.len() + added_names.len()) as i32;
        added_names.push(name.to_string());
        idx
    }
}

/// Rewrites the single inline mip of an existing inline `Texture2D` export **in-place** inside
/// `mod_bytes` at its exact native `SizeX x SizeY` and original pixel format (`PF_DXT5`, `PF_DXT1`,
/// or `PF_A8R8G8B8`), preserving Scaleform UI non-power-of-two dimensions (`236x176`, `124x120`)
/// and exact single-mip layout without modifying any UPK headers or NameTable entries.
/// Thread-safe batch cache sharing resized `has_alpha` probes and encoded mip/level payloads
/// across parallel multi-package operations (Skyboxes, Loading Screens, All-Modes Ball).
#[derive(Default)]
pub struct EncodedTextureBatchCache {
    resized: std::sync::Mutex<HashMap<(u64, u32, u32), (bool, std::sync::Arc<RgbaImage>)>>,
    levels: std::sync::Mutex<HashMap<(u64, u32, u32, String), std::sync::Arc<Vec<u8>>>>,
    chains: std::sync::Mutex<HashMap<(u64, u32, u32, bool, String), std::sync::Arc<Vec<(u32, u32, Vec<u8>)>>>>,
}

impl EncodedTextureBatchCache {
    pub fn get_or_resize(&self, layer_id: u64, img: &RgbaImage, w: u32, h: u32) -> (bool, std::sync::Arc<RgbaImage>) {
        if let Ok(guard) = self.resized.lock() {
            if let Some(hit) = guard.get(&(layer_id, w, h)) {
                return (hit.0, hit.1.clone());
            }
        }
        let im = if img.width() == w && img.height() == h {
            img.clone()
        } else {
            imageops::resize(img, w, h, FilterType::Lanczos3)
        };
        let has_alpha = im.pixels().any(|p| p[3] < 250);
        let arc = std::sync::Arc::new(im);
        if let Ok(mut guard) = self.resized.lock() {
            return guard
                .entry((layer_id, w, h))
                .or_insert_with(|| (has_alpha, arc))
                .clone();
        }
        (has_alpha, arc)
    }

    pub fn get_or_encode_level(&self, layer_id: u64, img: &RgbaImage, w: u32, h: u32, fmt: &str) -> Result<std::sync::Arc<Vec<u8>>, String> {
        let key = (layer_id, w, h, fmt.to_string());
        if let Ok(guard) = self.levels.lock() {
            if let Some(hit) = guard.get(&key) {
                return Ok(hit.clone());
            }
        }
        let (_, resized) = self.get_or_resize(layer_id, img, w, h);
        let encoded = encode_single_level_for_fmt(&resized, fmt)?;
        let arc = std::sync::Arc::new(encoded);
        if let Ok(mut guard) = self.levels.lock() {
            return Ok(guard.entry(key).or_insert_with(|| arc).clone());
        }
        Ok(arc)
    }

    pub fn get_or_encode_chain(
        &self,
        layer_id: u64,
        base_img: &RgbaImage,
        target_w: u32,
        target_h: u32,
        fmt: &str,
        single_mip: bool,
    ) -> std::sync::Arc<Vec<(u32, u32, Vec<u8>)>> {
        let key = (layer_id, target_w, target_h, single_mip, fmt.to_string());
        if let Ok(guard) = self.chains.lock() {
            if let Some(hit) = guard.get(&key) {
                return hit.clone();
            }
        }
        let mut mips_data: Vec<(u32, u32, Vec<u8>)> = Vec::new();
        let mut w = target_w;
        let mut h = target_h;
        loop {
            let encoded = if w == target_w && h == target_h {
                encode_single_level_for_fmt(base_img, fmt).unwrap_or_else(|_| encode_dxt5(base_img))
            } else {
                let lvl = imageops::resize(base_img, w, h, FilterType::Lanczos3);
                encode_single_level_for_fmt(&lvl, fmt).unwrap_or_else(|_| encode_dxt5(&lvl))
            };
            mips_data.push((w, h, encoded));
            if single_mip || (w == 1 && h == 1) {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        let arc = std::sync::Arc::new(mips_data);
        if let Ok(mut guard) = self.chains.lock() {
            return guard.entry(key).or_insert_with(|| arc).clone();
        }
        arc
    }
}

fn encode_single_level_for_fmt(img: &RgbaImage, fmt: &str) -> Result<Vec<u8>, String> {
    if fmt == "PF_A8R8G8B8" {
        Ok(encode_bgra8(img))
    } else if fmt == "PF_DXT1" {
        Ok(encode_dxt1(img))
    } else if fmt == "PF_DXT5" {
        Ok(encode_dxt5(img))
    } else {
        Err(format!("Unsupported inline pixel format {}", fmt))
    }
}

pub fn patch_single_inline_mip_in_place(
    upk: &UnpackedUpk,
    exp_idx: usize,
    mod_bytes: &mut [u8],
    new_img: &RgbaImage,
) -> Result<(u32, u32, String), String> {
    patch_single_inline_mip_in_place_cached(upk, exp_idx, mod_bytes, new_img, None)
}

pub fn patch_single_inline_mip_in_place_cached(
    upk: &UnpackedUpk,
    exp_idx: usize,
    mod_bytes: &mut [u8],
    new_img: &RgbaImage,
    batch_cache: Option<(u64, &EncodedTextureBatchCache)>,
) -> Result<(u32, u32, String), String> {
    let exp = upk.exports.get(exp_idx).ok_or("Export index out of range")?;
    if upk.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > mod_bytes.len() {
        return Err("Target export is not a valid Texture2D".into());
    }
    let slice = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let (props_end, fmt, _, sx, sy) = parse_tex2d_header_props(upk, slice);
    if props_end == 0 {
        return Err("Texture2D properties not found".into());
    }
    let (mip_off, mcnt) = find_tex2d_mip_array_start(slice, props_end).ok_or("Texture2D mip array not found")?;
    if mcnt == 0 {
        return Err("Texture2D has no mips".into());
    }

    let mut cur = mip_off + 4;
    let mut patched = 0usize;
    let mut mip0_patched = false;
    let mut top_dims = (sx, sy);
    let mut scratch_writes: Vec<(usize, std::sync::Arc<Vec<u8>>)> = Vec::new();
    for mip_i in 0..mcnt {
        if cur + 12 > slice.len() {
            break;
        }
        let mf = read_u32_le(slice, cur);
        let md_i = read_i32_le(slice, cur + 8);
        // Require uncompressed inline bulk data (`0x01` external .tfc, `0x02` ZLIB, `0x10` LZO, `0x20` unused)
        if (mf & 0x33) == 0 && md_i > 0 {
            let pix_rel = cur + 12;
            let md = md_i as usize;
            if pix_rel + md + 8 > slice.len() {
                break;
            }
            let mw = read_u32_le(slice, pix_rel + md);
            let mh = read_u32_le(slice, pix_rel + md + 4);
            if mw > 0 && mh > 0 {
                let encoded: std::sync::Arc<Vec<u8>> = if let Some((lid, bc)) = batch_cache {
                    bc.get_or_encode_level(lid, new_img, mw, mh, &fmt)?
                } else if new_img.width() == mw && new_img.height() == mh {
                    std::sync::Arc::new(encode_single_level_for_fmt(new_img, &fmt)?)
                } else {
                    let resized = imageops::resize(new_img, mw, mh, FilterType::Lanczos3);
                    std::sync::Arc::new(encode_single_level_for_fmt(&resized, &fmt)?)
                };
                if encoded.len() == md {
                    scratch_writes.push((exp.serial_offset + pix_rel, encoded));
                    if patched == 0 {
                        top_dims = (mw, mh);
                    }
                    if mip_i == 0 {
                        mip0_patched = true;
                    }
                    patched += 1;
                }
            }
            cur = pix_rel + md + 8;
        } else if cur + 28 <= slice.len() {
            // If Mip 0 is stored externally in a .tfc, do NOT silently patch only tiny fallback mips
            if mip_i == 0 && (mf & 0x01) != 0 && sx >= 64 && sy >= 64 {
                return Err("Texture2D Mip 0 streams from external .tfc".into());
            }
            cur += 28;
        } else {
            break;
        }
    }
    if patched == 0 || (!mip0_patched && sx >= 64 && sy >= 64 && top_dims != (sx, sy)) {
        return Err("Texture2D has no matching full-res inline mip payload (streams from .tfc)".into());
    }
    for (abs, encoded) in scratch_writes {
        mod_bytes[abs..abs + encoded.len()].copy_from_slice(&encoded);
    }
    Ok((top_dims.0, top_dims.1, fmt))
}

/// Returns `(SizeX, SizeY, Format, is_mip0_inline)` for a `Texture2D` export.
pub fn inspect_texture2d_meta(upk: &UnpackedUpk, exp_idx: usize) -> Option<(u32, u32, String, bool)> {
    let exp = upk.exports.get(exp_idx)?;
    if upk.export_class_name(exp) != "Texture2D" || exp.serial_offset + exp.serial_size > upk.file_bytes.len() {
        return None;
    }
    let slice = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let (props_end, fmt, _, sx, sy) = parse_tex2d_header_props(upk, slice);
    if props_end == 0 {
        return None;
    }
    let (mip_off, mcnt) = find_tex2d_mip_array_start(slice, props_end)?;
    if mcnt == 0 || mip_off + 16 > slice.len() {
        return None;
    }
    let mf = read_u32_le(slice, mip_off + 4);
    let md_i = read_i32_le(slice, mip_off + 12);
    let mip0_inline = (mf & 0x21) == 0 && md_i > 0;
    Some((sx, sy, fmt, mip0_inline))
}

/// Converts any `Texture2D` export into a single-mip (`MipCount = 1`, `NeverStream = 1`, `PF_DXT1` or `PF_DXT5`)
/// inline texture — ideal for Sky Domes and UI surfaces that do not need a mip chain.
pub fn build_single_mip_texture2d_serial_with_names(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
    force_dxt5: bool,
    added_names: &mut Vec<String>,
) -> Result<(Vec<u8>, usize, String), String> {
    build_inline_texture2d_inner(upk, orig_serial, user_img, target_w, target_h, force_dxt5, true, Some(added_names), None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_single_mip_texture2d_serial_cached(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
    force_dxt5: bool,
    added_names: &mut Vec<String>,
    layer_id: u64,
    cache: &EncodedTextureBatchCache,
) -> Result<(Vec<u8>, usize, String), String> {
    build_inline_texture2d_inner(upk, orig_serial, user_img, target_w, target_h, force_dxt5, true, Some(added_names), Some((layer_id, cache)))
}

/// Converts any `Texture2D` export (inline OR `.tfc`-backed) into a self-contained inline mip
/// chain (`target_dim -> 1x1`) preserving alpha via `PF_DXT5` when needed, setting `NeverStream=1`,
/// and stripping `.tfc` streaming properties (`TextureFileCacheName`, `FirstResourceMemMip`).
pub fn build_inline_texture2d_serial_with_names(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
    force_dxt5: bool,
    added_names: &mut Vec<String>,
) -> Result<(Vec<u8>, usize, String), String> {
    build_inline_texture2d_inner(upk, orig_serial, user_img, target_w, target_h, force_dxt5, false, Some(added_names), None)
}

#[allow(clippy::too_many_arguments)]
pub fn build_inline_texture2d_serial_cached(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
    force_dxt5: bool,
    added_names: &mut Vec<String>,
    layer_id: u64,
    cache: &EncodedTextureBatchCache,
) -> Result<(Vec<u8>, usize, String), String> {
    build_inline_texture2d_inner(upk, orig_serial, user_img, target_w, target_h, force_dxt5, false, Some(added_names), Some((layer_id, cache)))
}

/// Converts any `Texture2D` export into a self-contained inline mip chain (without growing NameTable).
pub fn build_inline_texture2d_serial(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
) -> Result<(Vec<u8>, usize), String> {
    let (ser, mips, _) = build_inline_texture2d_inner(upk, orig_serial, user_img, target_w, target_h, false, false, None, None)?;
    Ok((ser, mips))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_inline_texture2d_inner(
    upk: &UnpackedUpk,
    orig_serial: &[u8],
    user_img: &RgbaImage,
    target_w: u32,
    target_h: u32,
    force_dxt5: bool,
    force_single_mip: bool,
    mut added_names: Option<&mut Vec<String>>,
    batch_cache: Option<(u64, &EncodedTextureBatchCache)>,
) -> Result<(Vec<u8>, usize, String), String> {
    let none_idx = upk.find_name_index("None").unwrap_or(0);
    let mut props_end = 0usize;
    let mut props_start = 0usize;
    let mut parsed_props = Vec::new();

    let limit = orig_serial.len().min(64);
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (end_off, parsed, ok) = parse_property_stream(upk, orig_serial, st);
        if ok && !parsed.is_empty() {
            props_start = st;
            props_end = end_off;
            parsed_props = parsed;
            break;
        }
    }
    if props_end == 0 {
        return Err("Texture2D properties not found".into());
    }

    let (mip_off, mip_count) =
        find_tex2d_mip_array_start(orig_serial, props_end).ok_or("Texture2D mip array not found")?;

    let mut walk = mip_off + 4;
    for _ in 0..mip_count {
        if walk + 12 > orig_serial.len() {
            break;
        }
        let flags = read_u32_le(orig_serial, walk);
        let disk_i = read_i32_le(orig_serial, walk + 8);
        if (flags & 0x21) != 0 || disk_i <= 0 {
            walk = walk.saturating_add(28).min(orig_serial.len());
        } else {
            walk = walk.saturating_add(12 + disk_i as usize + 8).min(orig_serial.len());
        }
    }
    let tail_slice = if walk < orig_serial.len() {
        &orig_serial[walk..]
    } else {
        &[]
    };

    let (has_alpha, base_img_arc): (bool, std::sync::Arc<RgbaImage>) = if let Some((lid, bc)) = batch_cache {
        bc.get_or_resize(lid, user_img, target_w, target_h)
    } else {
        let im = if user_img.width() == target_w && user_img.height() == target_h {
            user_img.clone()
        } else {
            imageops::resize(user_img, target_w, target_h, FilterType::Lanczos3)
        };
        let a = im.pixels().any(|p| p[3] < 250);
        (a, std::sync::Arc::new(im))
    };

    // Determine target UE3 PixelFormat before serializing properties.
    // Tangent normal maps (`TC_Normalmap` / `TEXTUREGROUP_*NormalMap`) MUST remain `PF_DXT1` when
    // authored as RGB normals (`orig_fmt == "PF_DXT1"`), because UE3 treats `PF_DXT5`+`TC_Normalmap`
    // as DXT5n (`X=Alpha, Y=Green`) and dummy PNG alpha (`A=113`) destroys shading.
    let is_normal_map = parsed_props.iter().any(|p| {
        (p.name == "CompressionSettings" || p.name == "LODGroup")
            && p.size >= 8
            && upk.resolve_name(read_i32_le(orig_serial, p.value_offset)).contains("Normal")
    });
    let orig_fmt = parsed_props
        .iter()
        .find(|p| p.name == "Format" && p.size >= 8)
        .map(|p| upk.resolve_name(read_i32_le(orig_serial, p.value_offset)).to_string())
        .unwrap_or_else(|| "PF_DXT5".to_string());
    let fmt = if orig_fmt == "PF_A8R8G8B8" {
        "PF_A8R8G8B8".to_string()
    } else if (force_dxt5 || has_alpha) && !(is_normal_map && !force_dxt5 && orig_fmt == "PF_DXT1") {
        if upk.find_name_index("PF_DXT5").is_some() || added_names.is_some() {
            "PF_DXT5".to_string()
        } else {
            orig_fmt
        }
    } else if force_single_mip && !force_dxt5 && !has_alpha {
        if upk.find_name_index("PF_DXT1").is_some() || added_names.is_some() {
            "PF_DXT1".to_string()
        } else {
            orig_fmt
        }
    } else if orig_fmt == "PF_DXT1" || orig_fmt == "PF_DXT5" {
        orig_fmt
    } else if upk.find_name_index("PF_DXT5").is_some() || added_names.is_some() {
        "PF_DXT5".to_string()
    } else {
        orig_fmt
    };

    let resolve_nm = |added_opt: &mut Option<&mut Vec<String>>, nm: &str| -> Option<i32> {
        if let Some(existing) = upk.find_name_index(nm) {
            Some(existing)
        } else if let Some(ref mut v) = added_opt {
            Some(resolve_or_add_name(upk, v, nm))
        } else {
            None
        }
    };

    let mut no_mipmaps = force_single_mip;
    let mut has_never_stream = false;
    let mut has_mip_gen = false;
    let mut mip_tail_pos: Option<usize> = None;
    let mut rebuilt_hdr = Vec::with_capacity(props_end + 64);
    rebuilt_hdr.extend_from_slice(&orig_serial[..props_start]);

    for (i, p) in parsed_props.iter().enumerate() {
        let tag_start = if i == 0 {
            props_start
        } else {
            parsed_props[i - 1].value_offset + parsed_props[i - 1].size
        };
        let tag_end = p.value_offset + p.size;
        if tag_start >= tag_end || tag_end > props_end {
            continue;
        }
        // Native inline NeverStream textures omit TFC streaming properties completely.
        // Single-mip synthesized textures (e.g. Path B Sky_D) must also strip template sampler/color
        // properties (`AddressX`/`AddressY`/`LODGroup`/`Adjust*`) so clamping/effects groups never leak.
        if p.name == "TextureFileCacheName"
            || p.name == "FirstResourceMemMip"
            || (force_single_mip
                && matches!(
                    p.name.as_str(),
                    "LODBias"
                        | "CompressionSettings"
                        | "InternalFormatLODBias"
                        | "UnpackMin"
                        | "UnpackMax"
                        | "AddressX"
                        | "AddressY"
                        | "Filter"
                        | "LODGroup"
                        | "AdjustBrightness"
                        | "AdjustBrightnessCurve"
                        | "AdjustVibrance"
                        | "AdjustSaturation"
                        | "AdjustHue"
                        | "AdjustRGBCurve"
                ))
            || (force_single_mip && !force_dxt5 && p.name == "SRGB")
        {
            continue;
        }
        let mut chunk = orig_serial[tag_start..tag_end].to_vec();
        let rel_val = p.value_offset - tag_start;
        match p.name.as_str() {
            "Format" if p.size >= 8 => {
                if let Some(fmt_idx) = resolve_nm(&mut added_names, &fmt) {
                    write_i32_le(&mut chunk, rel_val, fmt_idx);
                    write_i32_le(&mut chunk, rel_val + 4, 0);
                }
            }
            "SizeX" | "OriginalSizeX" if p.size == 4 => {
                write_i32_le(&mut chunk, rel_val, target_w as i32);
            }
            "SizeY" | "OriginalSizeY" if p.size == 4 => {
                write_i32_le(&mut chunk, rel_val, target_h as i32);
            }
            "LODBias" if p.size == 4 => {
                write_i32_le(&mut chunk, rel_val, 0);
            }
            "MipTailBaseIdx" if p.size == 4 => {
                mip_tail_pos = Some(rebuilt_hdr.len() + rel_val);
                let tail_idx = if force_single_mip {
                    0
                } else {
                    target_w.max(target_h).trailing_zeros() as i32
                };
                write_i32_le(&mut chunk, rel_val, tail_idx);
            }
            "MipGenSettings" if p.size >= 8 => {
                has_mip_gen = true;
                if force_single_mip {
                    if let Some(tmgs_idx) = resolve_nm(&mut added_names, "TMGS_NoMipmaps") {
                        write_i32_le(&mut chunk, rel_val, tmgs_idx);
                        write_i32_le(&mut chunk, rel_val + 4, 0);
                    }
                } else if upk.resolve_name(read_i32_le(&chunk, rel_val)) == "TMGS_NoMipmaps" {
                    no_mipmaps = true;
                }
            }
            "NeverStream" if p.tag_type == "BoolProperty" => {
                chunk[rel_val] = 1;
                has_never_stream = true;
            }
            _ => {}
        }
        rebuilt_hdr.extend_from_slice(&chunk);
    }

    if no_mipmaps {
        if let Some(pos) = mip_tail_pos {
            write_i32_le(&mut rebuilt_hdr, pos, 0);
        }
    }
    if force_single_mip && !has_mip_gen {
        if let (Some(mg_idx), Some(byte_idx), Some(enum_idx), Some(tmgs_idx)) = (
            resolve_nm(&mut added_names, "MipGenSettings"),
            resolve_nm(&mut added_names, "ByteProperty"),
            resolve_nm(&mut added_names, "TextureMipGenSettings"),
            resolve_nm(&mut added_names, "TMGS_NoMipmaps"),
        ) {
            rebuilt_hdr.extend_from_slice(&mg_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&byte_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&8i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&enum_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&tmgs_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
        }
    }
    if !has_never_stream {
        if let (Some(ns_idx), Some(bool_idx)) = (
            resolve_nm(&mut added_names, "NeverStream"),
            resolve_nm(&mut added_names, "BoolProperty"),
        ) {
            rebuilt_hdr.extend_from_slice(&ns_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&bool_idx.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
            rebuilt_hdr.push(1);
        }
    }
    rebuilt_hdr.extend_from_slice(&none_idx.to_le_bytes());
    rebuilt_hdr.extend_from_slice(&0i32.to_le_bytes());
    // Copy SourceArt trailer verbatim between None and MipCount.
    rebuilt_hdr.extend_from_slice(&orig_serial[props_end..mip_off]);

    let mips_data: std::sync::Arc<Vec<(u32, u32, Vec<u8>)>> = if let Some((lid, bc)) = batch_cache {
        bc.get_or_encode_chain(lid, &base_img_arc, target_w, target_h, &fmt, no_mipmaps)
    } else {
        let mut v: Vec<(u32, u32, Vec<u8>)> = Vec::new();
        let mut w = target_w;
        let mut h = target_h;
        loop {
            let encoded = if w == target_w && h == target_h {
                encode_single_level_for_fmt(&base_img_arc, &fmt).unwrap_or_else(|_| encode_dxt5(&base_img_arc))
            } else {
                let lvl = imageops::resize(&*base_img_arc, w, h, FilterType::Lanczos3);
                encode_single_level_for_fmt(&lvl, &fmt).unwrap_or_else(|_| encode_dxt5(&lvl))
            };
            v.push((w, h, encoded));
            if no_mipmaps || (w == 1 && h == 1) {
                break;
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        std::sync::Arc::new(v)
    };

    let total_pix: usize = mips_data.iter().map(|(_, _, b)| 20 + b.len()).sum();
    let mut new_serial = Vec::with_capacity(rebuilt_hdr.len() + 4 + total_pix + tail_slice.len());
    new_serial.extend_from_slice(&rebuilt_hdr);
    new_serial.extend_from_slice(&(mips_data.len() as i32).to_le_bytes());
    for (mw, mh, pix) in mips_data.iter() {
        let (out_mw, out_mh) = if fmt == "PF_A8R8G8B8" {
            (*mw, *mh)
        } else {
            ((*mw).max(4), (*mh).max(4))
        };
        new_serial.extend_from_slice(&(0x0001_0000u32).to_le_bytes());
        new_serial.extend_from_slice(&(pix.len() as i32).to_le_bytes());
        new_serial.extend_from_slice(&(pix.len() as i32).to_le_bytes());
        new_serial.extend_from_slice(pix);
        new_serial.extend_from_slice(&(out_mw as i32).to_le_bytes());
        new_serial.extend_from_slice(&(out_mh as i32).to_le_bytes());
    }
    new_serial.extend_from_slice(tail_slice);
    Ok((new_serial, mips_data.len(), fmt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_tex2d_mip_array_start_does_not_oob_on_29_30_31_byte_tail() {
        for len in 0..=40 {
            let buf = vec![0u8; len];
            assert_eq!(find_tex2d_mip_array_start(&buf, 0), None);
        }
    }
}

