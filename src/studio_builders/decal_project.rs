//! Decal paint finish overrides & `.rldecal` project import/export.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::hud::*;
#[allow(unused_imports)]
use super::sky::*;
#[allow(unused_imports)]
use super::flags_loading::*;
#[allow(unused_imports)]
use super::ball_presets::*;

// ── 1. Decal Paint Finishes (`10 Finishes`) & `.rldecal` Import / Export ─────

pub(super) fn generate_detail_normal_map(kind: &str) -> RgbaImage {
    RgbaImage::from_fn(64, 64, |x, y| {
        let h = ((x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)) & 0xFF) as f32 / 255.0;
        match kind {
            "Matte_N" => {
                let nx = (128.0 + (h - 0.5) * 26.0) as u8;
                let ny = (128.0 + ((1.0 - h) - 0.5) * 26.0) as u8;
                Rgba([nx, ny, 252, 255])
            }
            "Sparkle_N" => {
                let flake = if h > 0.78 { (h - 0.78) * 180.0 } else { 0.0 };
                let nx = (128.0 + flake * ((x % 3) as f32 - 1.0)).clamp(64.0, 192.0) as u8;
                let ny = (128.0 + flake * ((y % 3) as f32 - 1.0)).clamp(64.0, 192.0) as u8;
                Rgba([nx, ny, 248, 255])
            }
            "Fur_N" => {
                let wave = ((y as f32 * 0.45 + x as f32 * 0.15).sin() * 24.0) as i32;
                let nx = (128 + wave).clamp(80, 176) as u8;
                let ny = (128.0 + (h - 0.5) * 34.0) as u8;
                Rgba([nx, ny, 244, 255])
            }
            _ => Rgba([128, 128, 255, 255]), // Blank_N
        }
    })
}

/// Applies Rocket League's real `DecalPaintFinish` shader parameters (`F1Type`/`F2Type`,
/// `F1ControlA`/`F2ControlA`, `F1ControlB`/`F2ControlB`, and `F1DetailNormal`/`F2DetailNormal`),
/// updating existing array entries in-place before appending missing ones, and sets
/// `bCustomFinishDisabled` / `bTeamFinishDisabled` on `ProductAsset_Skin_TA`.
#[allow(clippy::too_many_arguments)]
pub fn apply_decal_finish_overrides(
    upk: &UnpackedUpk,
    finish: DecalPaintFinish,
    skin_mics: &[usize],
    tmpl_tex_idx: Option<usize>,
    replacements: &mut Vec<(usize, Vec<u8>)>,
    replaced_exp_set: &mut HashSet<usize>,
    added_exports: &mut Vec<(String, usize, Vec<u8>)>,
    added_names: &mut Vec<String>,
) {
    let (ftype, ctrl_a, ctrl_b, detail_norm_opt) = rl_paint_finish_constants(finish);

    // 1. Set bCustomFinishDisabled = true & bTeamFinishDisabled = true on ProductAsset_Skin_TA
    let bool_t = ensure_name(upk, added_names, "BoolProperty");
    let cfd_n = ensure_name(upk, added_names, "bCustomFinishDisabled");
    let tfd_n = ensure_name(upk, added_names, "bTeamFinishDisabled");

    for (exp_idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "ProductAsset_Skin_TA" {
            continue;
        }
        let current_ser = replacements
            .iter()
            .find(|(i, _)| *i == exp_idx)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size].to_vec());
        let Some((_, props_end, props)) = find_props_bounds_extra(upk, added_names, &current_ser) else {
            continue;
        };
        if props_end < 8 {
            continue;
        }
        let mut mod_ser = current_ser;
        let mut has_cfd = false;
        let mut has_tfd = false;
        for p in &props {
            if p.name == "bCustomFinishDisabled" && p.tag_type == "BoolProperty" {
                mod_ser[p.value_offset] = 1;
                has_cfd = true;
            } else if p.name == "bTeamFinishDisabled" && p.tag_type == "BoolProperty" {
                mod_ser[p.value_offset] = 1;
                has_tfd = true;
            }
        }
        let mut extra = Vec::new();
        if !has_cfd {
            push_prop_tag(&mut extra, cfd_n, bool_t, 0);
            extra.push(1);
        }
        if !has_tfd {
            push_prop_tag(&mut extra, tfd_n, bool_t, 0);
            extra.push(1);
        }
        if !extra.is_empty() {
            let ins = props_end - 8;
            mod_ser.splice(ins..ins, extra);
        }
        if let Some(slot) = replacements.iter_mut().find(|(i, _)| *i == exp_idx) {
            slot.1 = mod_ser;
        } else {
            replaced_exp_set.insert(exp_idx);
            replacements.push((exp_idx, mod_ser));
        }
    }

    // 2. Optional Detail Normal texture export (`Matte_N`, `Sparkle_N`, `Fur_N`)
    let mut detail_norm_ref: Option<i32> = None;
    if let Some(norm_name) = detail_norm_opt {
        if let Some((existing_i, _)) = upk.exports.iter().enumerate().find(|(_, e)| {
            upk.export_class_name(e) == "Texture2D"
                && upk.resolve_name(e.object_name).eq_ignore_ascii_case(norm_name)
        }) {
            detail_norm_ref = Some((existing_i + 1) as i32);
        } else if let Some(imp) = upk.imports.iter().find(|im| {
            upk.resolve_name(im.class_name) == "Texture2D"
                && upk.resolve_name(im.object_name).eq_ignore_ascii_case(norm_name)
        }) {
            detail_norm_ref = Some(-imp.index);
        } else if let Some(tmpl_i) = tmpl_tex_idx {
            let norm_img = generate_detail_normal_map(norm_name);
            let orig_ser = &upk.file_bytes[upk.exports[tmpl_i].serial_offset..upk.exports[tmpl_i].serial_offset + upk.exports[tmpl_i].serial_size];
            if let Ok((ser, _, _)) = build_inline_texture2d_serial_with_names(upk, orig_ser, &norm_img, 64, 64, false, added_names) {
                let idx1 = (upk.exports.len() + added_exports.len() + 1) as i32;
                added_exports.push((norm_name.to_string(), tmpl_i, ser));
                detail_norm_ref = Some(idx1);
            }
        }
    }

    // 3. Upsert real RL shader parameters on skin MaterialInstanceConstants:
    //    - ScalarParameterValues: F1Type, F2Type
    //    - VectorParameterValues: F1ControlA, F2ControlA, F1ControlB, F2ControlB
    //    - TextureParameterValues: F1DetailNormal, F2DetailNormal (when finish uses a detail normal)
    let arr_t = ensure_name(upk, added_names, "ArrayProperty");
    let tpv_n = ensure_name(upk, added_names, "TextureParameterValues");
    let spv_n = ensure_name(upk, added_names, "ScalarParameterValues");
    let vpv_n = ensure_name(upk, added_names, "VectorParameterValues");
    let pname_n = ensure_name(upk, added_names, "ParameterName");
    let pval_n = ensure_name(upk, added_names, "ParameterValue");
    let name_t = ensure_name(upk, added_names, "NameProperty");
    let float_t = ensure_name(upk, added_names, "FloatProperty");
    let obj_t = ensure_name(upk, added_names, "ObjectProperty");
    let struct_t = ensure_name(upk, added_names, "StructProperty");
    let lin_s = ensure_name(upk, added_names, "LinearColor");
    let guid_p = ensure_name(upk, added_names, "ExpressionGUID");
    let guid_s = ensure_name(upk, added_names, "Guid");
    let none_i = ensure_name(upk, added_names, "None");

    let scalar_targets: Vec<(i32, &str, f32)> = [("F1Type", ftype), ("F2Type", ftype)]
        .iter()
        .map(|&(nm, val)| (ensure_name(upk, added_names, nm), nm, val))
        .collect();
    let vector_targets: Vec<(i32, &str, [f32; 4])> = [
        ("F1ControlA", ctrl_a),
        ("F2ControlA", ctrl_a),
        ("F1ControlB", ctrl_b),
        ("F2ControlB", ctrl_b),
    ]
    .iter()
    .map(|&(nm, val)| (ensure_name(upk, added_names, nm), nm, val))
    .collect();
    let tex_targets: Vec<(i32, &str, i32)> = if let Some(dref) = detail_norm_ref {
        ["F1DetailNormal", "F2DetailNormal"]
            .iter()
            .map(|&nm| (ensure_name(upk, added_names, nm), nm, dref))
            .collect()
    } else {
        Vec::new()
    };

    let build_scalar_elem = |param_idx: i32, val: f32| -> Vec<u8> {
        let mut v = Vec::with_capacity(124);
        push_prop_tag(&mut v, pname_n, name_t, 8);
        push_fname(&mut v, param_idx);
        push_prop_tag(&mut v, pval_n, float_t, 4);
        v.extend_from_slice(&val.to_le_bytes());
        push_prop_tag(&mut v, guid_p, struct_t, 16);
        push_fname(&mut v, guid_s);
        v.extend_from_slice(&[0u8; 16]);
        push_fname(&mut v, none_i);
        v
    };
    let build_vector_elem = |param_idx: i32, rgba: [f32; 4]| -> Vec<u8> {
        let mut v = Vec::with_capacity(144);
        push_prop_tag(&mut v, pname_n, name_t, 8);
        push_fname(&mut v, param_idx);
        push_prop_tag(&mut v, pval_n, struct_t, 16);
        push_fname(&mut v, lin_s);
        for c in rgba {
            v.extend_from_slice(&c.to_le_bytes());
        }
        push_prop_tag(&mut v, guid_p, struct_t, 16);
        push_fname(&mut v, guid_s);
        v.extend_from_slice(&[0u8; 16]);
        push_fname(&mut v, none_i);
        v
    };
    let build_tex_elem = |param_idx: i32, obj_ref: i32| -> Vec<u8> {
        let mut v = Vec::with_capacity(124);
        push_prop_tag(&mut v, pname_n, name_t, 8);
        push_fname(&mut v, param_idx);
        push_prop_tag(&mut v, pval_n, obj_t, 4);
        v.extend_from_slice(&obj_ref.to_le_bytes());
        push_prop_tag(&mut v, guid_p, struct_t, 16);
        push_fname(&mut v, guid_s);
        v.extend_from_slice(&[0u8; 16]);
        push_fname(&mut v, none_i);
        v
    };

    for &mic_i in skin_mics {
        let mut mic_ser = replacements
            .iter()
            .find(|(i, _)| *i == mic_i)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| {
                let e = &upk.exports[mic_i];
                upk.file_bytes[e.serial_offset..e.serial_offset + e.serial_size].to_vec()
            });

        // A. Upsert TextureParameterValues (`F1DetailNormal`, `F2DetailNormal`)
        if !tex_targets.is_empty() {
            if let Some((_, props_end, props)) = find_props_bounds_extra(upk, added_names, &mic_ser) {
                if let Some(tpv) = props.iter().find(|p| p.name == "TextureParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) {
                    let vrel = tpv.value_offset;
                    if vrel >= 8 && read_i32_le(&mic_ser, vrel - 8) == tpv.size as i32 {
                        let mut cnt = read_i32_le(&mic_ser, vrel).clamp(0, 64) as usize;
                        let mut seen = HashSet::new();
                        let mut rel = 4usize;
                        for _ in 0..cnt {
                            let slice = &mic_ser[vrel..vrel + tpv.size];
                            let (nr, eps, ok) = parse_property_stream_with_extra(upk, added_names, slice, rel);
                            if !ok && eps.is_empty() {
                                break;
                            }
                            let pnm = eps
                                .iter()
                                .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                                .map(|ep| resolve_name_extra(upk, added_names, read_i32_le(&mic_ser, vrel + ep.value_offset)).to_string())
                                .unwrap_or_default();
                            if let Some(&(_, _, obj_ref)) = tex_targets.iter().find(|(_, nm, _)| nm.eq_ignore_ascii_case(&pnm)) {
                                if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                                    write_i32_le(&mut mic_ser, vrel + pv.value_offset, obj_ref);
                                    seen.insert(pnm.to_ascii_lowercase());
                                }
                            }
                            rel = nr;
                        }
                        let mut extra = Vec::new();
                        for &(pidx, nm, obj_ref) in &tex_targets {
                            if !seen.contains(&nm.to_ascii_lowercase()) {
                                extra.extend_from_slice(&build_tex_elem(pidx, obj_ref));
                                cnt += 1;
                            }
                        }
                        if !extra.is_empty() {
                            let ins = vrel + tpv.size;
                            write_i32_le(&mut mic_ser, vrel, cnt as i32);
                            write_i32_le(&mut mic_ser, vrel - 8, (tpv.size + extra.len()) as i32);
                            mic_ser.splice(ins..ins, extra);
                        }
                    }
                } else if props_end >= 8 {
                    let mut elems = Vec::new();
                    for &(pidx, _, obj_ref) in &tex_targets {
                        elems.extend_from_slice(&build_tex_elem(pidx, obj_ref));
                    }
                    let mut arr_prop = Vec::with_capacity(28 + elems.len());
                    push_prop_tag(&mut arr_prop, tpv_n, arr_t, (4 + elems.len()) as i32);
                    arr_prop.extend_from_slice(&(tex_targets.len() as i32).to_le_bytes());
                    arr_prop.extend_from_slice(&elems);
                    let ins = props_end - 8;
                    mic_ser.splice(ins..ins, arr_prop);
                }
            }
        }

        // B. Upsert ScalarParameterValues (`F1Type`, `F2Type`)
        if let Some((_, props_end, props)) = find_props_bounds_extra(upk, added_names, &mic_ser) {
            if let Some(spv) = props.iter().find(|p| p.name == "ScalarParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) {
                let srel = spv.value_offset;
                if srel >= 8 && read_i32_le(&mic_ser, srel - 8) == spv.size as i32 {
                    let mut cnt = read_i32_le(&mic_ser, srel).clamp(0, 64) as usize;
                    let mut seen = HashSet::new();
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &mic_ser[srel..srel + spv.size];
                        let (nr, eps, ok) = parse_property_stream_with_extra(upk, added_names, slice, rel);
                        if !ok && eps.is_empty() {
                            break;
                        }
                        let pnm = eps
                            .iter()
                            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                            .map(|ep| resolve_name_extra(upk, added_names, read_i32_le(&mic_ser, srel + ep.value_offset)).to_string())
                            .unwrap_or_default();
                        if let Some(&(_, _, val)) = scalar_targets.iter().find(|(_, nm, _)| nm.eq_ignore_ascii_case(&pnm)) {
                            if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                                write_f32_le(&mut mic_ser, srel + pv.value_offset, val);
                                seen.insert(pnm.to_ascii_lowercase());
                            }
                        }
                        rel = nr;
                    }
                    let mut extra = Vec::new();
                    for &(pidx, nm, val) in &scalar_targets {
                        if !seen.contains(&nm.to_ascii_lowercase()) {
                            extra.extend_from_slice(&build_scalar_elem(pidx, val));
                            cnt += 1;
                        }
                    }
                    if !extra.is_empty() {
                        let ins = srel + spv.size;
                        write_i32_le(&mut mic_ser, srel, cnt as i32);
                        write_i32_le(&mut mic_ser, srel - 8, (spv.size + extra.len()) as i32);
                        mic_ser.splice(ins..ins, extra);
                    }
                }
            } else if props_end >= 8 {
                let mut elems = Vec::new();
                for &(pidx, _, val) in &scalar_targets {
                    elems.extend_from_slice(&build_scalar_elem(pidx, val));
                }
                let mut arr_prop = Vec::with_capacity(28 + elems.len());
                push_prop_tag(&mut arr_prop, spv_n, arr_t, (4 + elems.len()) as i32);
                arr_prop.extend_from_slice(&(scalar_targets.len() as i32).to_le_bytes());
                arr_prop.extend_from_slice(&elems);
                let ins = props_end - 8;
                mic_ser.splice(ins..ins, arr_prop);
            }
        }

        // C. Upsert VectorParameterValues (`F1ControlA`, `F2ControlA`, `F1ControlB`, `F2ControlB`)
        if let Some((_, props_end, props)) = find_props_bounds_extra(upk, added_names, &mic_ser) {
            if let Some(vpv) = props.iter().find(|p| p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) {
                let vrel = vpv.value_offset;
                if vrel >= 8 && read_i32_le(&mic_ser, vrel - 8) == vpv.size as i32 {
                    let mut cnt = read_i32_le(&mic_ser, vrel).clamp(0, 64) as usize;
                    let mut seen = HashSet::new();
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &mic_ser[vrel..vrel + vpv.size];
                        let (nr, eps, ok) = parse_property_stream_with_extra(upk, added_names, slice, rel);
                        if !ok && eps.is_empty() {
                            break;
                        }
                        let pnm = eps
                            .iter()
                            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                            .map(|ep| resolve_name_extra(upk, added_names, read_i32_le(&mic_ser, vrel + ep.value_offset)).to_string())
                            .unwrap_or_default();
                        if let Some(&(_, _, rgba)) = vector_targets.iter().find(|(_, nm, _)| nm.eq_ignore_ascii_case(&pnm)) {
                            if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 16) {
                                for (k, c) in rgba.iter().enumerate() {
                                    write_f32_le(&mut mic_ser, vrel + pv.value_offset + k * 4, *c);
                                }
                                seen.insert(pnm.to_ascii_lowercase());
                            }
                        }
                        rel = nr;
                    }
                    let mut extra = Vec::new();
                    for &(pidx, nm, rgba) in &vector_targets {
                        if !seen.contains(&nm.to_ascii_lowercase()) {
                            extra.extend_from_slice(&build_vector_elem(pidx, rgba));
                            cnt += 1;
                        }
                    }
                    if !extra.is_empty() {
                        let ins = vrel + vpv.size;
                        write_i32_le(&mut mic_ser, vrel, cnt as i32);
                        write_i32_le(&mut mic_ser, vrel - 8, (vpv.size + extra.len()) as i32);
                        mic_ser.splice(ins..ins, extra);
                    }
                }
            } else if props_end >= 8 {
                let mut elems = Vec::new();
                for &(pidx, _, rgba) in &vector_targets {
                    elems.extend_from_slice(&build_vector_elem(pidx, rgba));
                }
                let mut arr_prop = Vec::with_capacity(28 + elems.len());
                push_prop_tag(&mut arr_prop, vpv_n, arr_t, (4 + elems.len()) as i32);
                arr_prop.extend_from_slice(&(vector_targets.len() as i32).to_le_bytes());
                arr_prop.extend_from_slice(&elems);
                let ins = props_end - 8;
                mic_ser.splice(ins..ins, arr_prop);
            }
        }

        if let Some(slot) = replacements.iter_mut().find(|(i, _)| *i == mic_i) {
            slot.1 = mic_ser;
        } else {
            replaced_exp_set.insert(mic_i);
            replacements.push((mic_i, mic_ser));
        }
    }
}

pub fn encode_rgba_png_b64(img: &RgbaImage) -> Option<String> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).ok()?;
    Some(BASE64.encode(buf.into_inner()))
}

pub fn decode_rgba_png_b64(b64: &str) -> Option<RgbaImage> {
    let raw = BASE64.decode(b64.trim()).ok()?;
    image::load_from_memory(&raw).ok().map(|im| im.to_rgba8())
}

/// Exports a Decal Studio design (base UV skin, finish, window wrap, colors, and 3D stickers) to `.rldecal` JSON.
pub fn export_decal_project(
    path: &Path,
    name: &str,
    body: &str,
    finish: DecalPaintFinish,
    cover_glass: bool,
    base_color: [u8; 3],
    accent_color: [u8; 3],
    skin_img: Option<&RgbaImage>,
    stickers: &[DecalStickerSpec],
) -> Result<(), String> {
    let design = DecalDesignFile {
        format: "rldecal".into(),
        version: 1,
        name: name.to_string(),
        body: body.to_string(),
        finish: finish.id().to_string(),
        cover_glass,
        base_color,
        accent_color,
        use_gradient: false,
        gradient_angle_deg: 0.0,
        skin_png_b64: skin_img.and_then(encode_rgba_png_b64),
        stickers: stickers.to_vec(),
    };
    let json = serde_json::to_string_pretty(&design).map_err(|e| e.to_string())?;
    crate::upk_engine::atomic_write_bytes(path, json.as_bytes())
}

/// Imports a `.rldecal` design file and optionally composites any embedded orthographic stickers onto the UV canvas.
pub fn import_decal_project(
    path: &Path,
    mesh_opt: Option<&CarMesh3D>,
) -> Result<(DecalDesignFile, Option<RgbaImage>), String> {
    let txt = fs::read_to_string(path).map_err(|e| format!("Failed reading decal project: {e}"))?;
    let design: DecalDesignFile = serde_json::from_str(txt.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Invalid decal project file: {e}"))?;
    if !design.format.eq_ignore_ascii_case("rldecal") && design.skin_png_b64.is_none() && design.stickers.is_empty() {
        return Err("This file is not a valid decal project.".into());
    }

    let mut uv = design
        .skin_png_b64
        .as_deref()
        .and_then(decode_rgba_png_b64)
        .unwrap_or_else(|| RgbaImage::from_pixel(1024, 1024, Rgba([0, 0, 0, 0])));
    if let Some(mesh) = mesh_opt {
        for st in &design.stickers {
            if let Some(st_img) = decode_rgba_png_b64(&st.image_png_b64) {
                bake_orthographic_sticker_onto_uv(
                    mesh,
                    &mut uv,
                    &st_img,
                    st.view,
                    st.offset_x,
                    st.offset_y,
                    st.scale,
                    st.rotation_deg,
                    st.mirror_other_side,
                );
            }
        }
    }
    Ok((design, Some(uv)))
}

