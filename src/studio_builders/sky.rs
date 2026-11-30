//! Procedural sky generator & arena sky dome injector.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::decal_project::*;
#[allow(unused_imports)]
use super::hud::*;
#[allow(unused_imports)]
use super::flags_loading::*;
#[allow(unused_imports)]
use super::ball_presets::*;

// ── 3. Custom Arena Sky Domes Builder ────────────────────────────────────────

pub const KNOWN_SKY_ARENAS: &[(&str, &str)] = &[
    ("CHN_Stadium_P.upk", "Forbidden Temple"),
    ("CHN_Stadium_Day_P.upk", "Forbidden Temple (Day)"),
    ("Woods_P.upk", "Drift Woods"),
    ("Woods_Night_P.upk", "Drift Woods (Night)"),
    ("EuroStadium_Dusk_P.upk", "Mannfield (Dusk)"),
    ("EuroStadium_P.upk", "Mannfield"),
    ("EuroStadium_Night_P.upk", "Mannfield (Night)"),
    ("Farm_P.upk", "Farmstead"),
    ("Farm_Night_P.upk", "Farmstead (Night)"),
    ("Farm_GRS_P.upk", "Farmstead (Pitched)"),
    ("Farm_HW_P.upk", "Farmstead (Spooky)"),
    ("Outlaw_P.upk", "Deadeye Canyon"),
    ("Outlaw_Oasis_P.upk", "Deadeye Canyon (Oasis)"),
    ("FF_Dusk_P.upk", "Estadio Vida"),
    ("UF_Day_P.upk", "Futura Garden"),
    ("Mall_Day_P.upk", "Sovereign Heights"),
    ("CS_P.upk", "Champions Field"),
    ("CS_Day_P.upk", "Champions Field (Day)"),
    ("BB_P.upk", "Champions Field (NFL)"),
    ("Swoosh_P.upk", "Champions Field (Nike FC)"),
    ("Stadium_P.upk", "DFH Stadium"),
    ("Park_P.upk", "Beckwith Park"),
    ("Park_Night_P.upk", "Beckwith Park (Midnight)"),
    ("UtopiaStadium_P.upk", "Utopia Coliseum"),
    ("UtopiaStadium_Dusk_P.upk", "Utopia Coliseum (Dusk)"),
    ("UtopiaStadium_Snow_P.upk", "Utopia Coliseum (Snowy)"),
    ("Beach_Night_P.upk", "Salty Shores (Night)"),
    ("NeoTokyo_Standard_P.upk", "Neo Tokyo"),
    ("NeoTokyo_P.upk", "Tokyo Underpass"),
    ("TrainStation_P.upk", "Urban Central"),
    ("TrainStation_Night_P.upk", "Urban Central (Night)"),
    ("TrainStation_Dawn_P.upk", "Urban Central (Dawn)"),
];

pub const SKY_PRESETS: [&str; 5] = [
    "Deep Space Starfield",
    "Aurora Borealis",
    "Neon Synth Sunset",
    "Crimson Nebula",
    "OLED Pitch Black",
];

pub fn list_sky_arenas(cooked_dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return Vec::new();
    };
    let disk_map: std::collections::HashMap<String, String> = entries
        .flatten()
        .map(|e| {
            let nm = e.file_name().to_string_lossy().to_string();
            (nm.to_lowercase(), nm)
        })
        .collect();

    let mut out = Vec::new();
    for &(pkg, title) in KNOWN_SKY_ARENAS {
        if let Some(real) = disk_map.get(&pkg.to_lowercase()) {
            out.push((title.to_string(), real.clone()));
        }
    }
    out
}

pub fn generate_procedural_sky(preset: &str, width: u32, height: u32) -> RgbaImage {
    let w = width.max(64);
    let h = height.max(32);
    RgbaImage::from_fn(w, h, |x, y| {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32; // 0 = zenith, 1 = horizon/nadir
        let star_hash = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519)).wrapping_mul(3266489917);
        let star = if (star_hash & 0x3FF) == 1 {
            ((star_hash >> 12) & 0xFF) as f32 / 255.0
        } else {
            0.0
        };

        match preset {
            "Aurora Borealis" => {
                let wave = ((u * 18.8 + (v * 6.0).sin() * 1.4).sin() * 0.5 + 0.5)
                    * (1.0 - (v - 0.36).abs() * 3.1).clamp(0.0, 1.0);
                let r = (6.0 + 24.0 * wave + star * 190.0).clamp(0.0, 255.0) as u8;
                let g = (12.0 + 195.0 * wave + star * 210.0).clamp(0.0, 255.0) as u8;
                let b = (24.0 + 150.0 * wave + star * 240.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            "Neon Synth Sunset" => {
                let hz = (1.0 - (v - 0.62).abs() * 2.4).clamp(0.0, 1.0);
                let r = (18.0 + 225.0 * hz.powf(0.8) + star * 140.0 * (1.0 - hz)).clamp(0.0, 255.0) as u8;
                let g = (10.0 + 95.0 * hz.powf(1.6) + star * 140.0 * (1.0 - hz)).clamp(0.0, 255.0) as u8;
                let b = (42.0 + 145.0 * (1.0 - v) + 60.0 * hz).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            "Crimson Nebula" => {
                let neb = ((u * 12.56).sin() * (v * 9.42).cos() * 0.5 + 0.5) * (1.0 - v * 0.55);
                let r = (12.0 + 165.0 * neb + star * 210.0).clamp(0.0, 255.0) as u8;
                let g = (6.0 + 22.0 * neb + star * 190.0).clamp(0.0, 255.0) as u8;
                let b = (18.0 + 68.0 * neb + star * 220.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            "OLED Pitch Black" => Rgba([4, 4, 6, 255]),
            _ => {
                // Deep Space Starfield
                let band = (1.0 - ((v - 0.42 + (u * std::f32::consts::TAU).sin() * 0.12).abs() * 5.2)).clamp(0.0, 1.0);
                let r = (5.0 + 18.0 * band + star * 235.0).clamp(0.0, 255.0) as u8;
                let g = (7.0 + 26.0 * band + star * 240.0).clamp(0.0, 255.0) as u8;
                let b = (14.0 + 48.0 * band + star * 255.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
        }
    })
}

pub(super) fn is_sky_dome_mesh_name(mesh_name: &str) -> bool {
    let low = mesh_name.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "skysphere01" | "skydome01" | "sm_skysphere" | "chn_skysphere_sm" | "skysphere" | "skysphere_uxfix" | "skydome"
    )
}

pub(super) fn scale_image_brightness(src: &RgbaImage, brightness_scale: f32) -> RgbaImage {
    let sc = brightness_scale.clamp(0.2, 2.5);
    if (sc - 1.0).abs() < 0.01 {
        return src.clone();
    }
    RgbaImage::from_fn(src.width(), src.height(), |x, y| {
        let p = src.get_pixel(x, y).0;
        Rgba([
            (p[0] as f32 * sc).clamp(0.0, 255.0) as u8,
            (p[1] as f32 * sc).clamp(0.0, 255.0) as u8,
            (p[2] as f32 * sc).clamp(0.0, 255.0) as u8,
            p[3],
        ])
    })
}

pub(super) fn ensure_import(
    upk: &UnpackedUpk,
    added_imports: &mut Vec<AddedImportSpec>,
    added_names: &mut Vec<String>,
    class_pkg: &str,
    class_nm: &str,
    outer_index: i32,
    obj_nm: &str,
) -> i32 {
    for imp in &upk.imports {
        if imp.outer_index == outer_index
            && upk.resolve_name(imp.class_package).eq_ignore_ascii_case(class_pkg)
            && upk.resolve_name(imp.class_name).eq_ignore_ascii_case(class_nm)
            && upk.resolve_name(imp.object_name).eq_ignore_ascii_case(obj_nm)
        {
            return -imp.index;
        }
    }
    let cp_idx = ensure_name(upk, added_names, class_pkg);
    let cn_idx = ensure_name(upk, added_names, class_nm);
    let on_idx = ensure_name(upk, added_names, obj_nm);
    for (i, ai) in added_imports.iter().enumerate() {
        if ai.class_package == cp_idx
            && ai.class_name == cn_idx
            && ai.outer_index == outer_index
            && ai.object_name == on_idx
        {
            return -((upk.imports.len() + i + 1) as i32);
        }
    }
    added_imports.push(AddedImportSpec {
        class_package: cp_idx,
        class_name: cn_idx,
        outer_index,
        object_name: on_idx,
    });
    -((upk.imports.len() + added_imports.len()) as i32)
}

pub(super) fn find_mic_inline_sky_textures(upk: &UnpackedUpk, mic_exp_idx: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(exp) = upk.exports.get(mic_exp_idx) else {
        return out;
    };
    if upk.export_class_name(exp) != "MaterialInstanceConstant" {
        return out;
    }
    let props = find_export_properties(upk, exp, &upk.file_bytes);
    let Some(tpv) = props.iter().find(|p| p.name == "TextureParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) else {
        return out;
    };
    let arr_abs = exp.serial_offset + tpv.value_offset;
    let cnt = read_i32_le(&upk.file_bytes, arr_abs).clamp(0, 32) as usize;
    let mut rel = 4usize;
    for _ in 0..cnt {
        let slice = &upk.file_bytes[arr_abs..arr_abs + tpv.size];
        let (nr, eps, ok) = parse_property_stream_with_extra(upk, &[], slice, rel);
        if !ok && eps.is_empty() {
            break;
        }
        if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
            let obj_ref = read_i32_le(&upk.file_bytes, arr_abs + pv.value_offset);
            if obj_ref > 0 {
                let tidx = (obj_ref - 1) as usize;
                if let Some((sx, sy, _, inline)) = inspect_texture2d_meta(upk, tidx) {
                    if inline && sx >= 256 && sy >= 128 {
                        if !out.contains(&tidx) {
                            out.push(tidx);
                        }
                    }
                }
            }
        }
        rel = nr;
    }
    out
}

pub(super) fn reset_mic_tint_in_place(upk: &UnpackedUpk, mic_exp_idx: usize, mod_bytes: &mut [u8]) {
    let Some(exp) = upk.exports.get(mic_exp_idx) else {
        return;
    };
    let props = find_export_properties(upk, exp, mod_bytes);
    let Some(vpv) = props.iter().find(|p| p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) else {
        return;
    };
    let arr_abs = exp.serial_offset + vpv.value_offset;
    let cnt = read_i32_le(mod_bytes, arr_abs).clamp(0, 32) as usize;
    let mut rel = 4usize;
    for _ in 0..cnt {
        let slice = &mod_bytes[arr_abs..arr_abs + vpv.size];
        let (nr, eps, ok) = parse_property_stream_with_extra(upk, &[], slice, rel);
        if !ok && eps.is_empty() {
            break;
        }
        let pname = eps
            .iter()
            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
            .map(|ep| upk.resolve_name(read_i32_le(mod_bytes, arr_abs + ep.value_offset)).to_ascii_lowercase())
            .unwrap_or_default();
        if pname.contains("tint") || pname.contains("skycolor") {
            if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 16) {
                let va = arr_abs + pv.value_offset;
                write_f32_le(mod_bytes, va, 1.0);
                write_f32_le(mod_bytes, va + 4, 1.0);
                write_f32_le(mod_bytes, va + 8, 1.0);
                write_f32_le(mod_bytes, va + 12, 1.0);
            }
        }
        rel = nr;
    }
}

/// Injects `sky_img`, `brightness_scale` (`0.2 ..= 2.5`), and optional `hide_clouds` into ANY Rocket League
/// arena `*_P.upk`:
/// - **Path A** (Direct textured sky arenas like `CHN_Stadium_P`, `Woods_P`, `EuroStadium_Dusk_P`, `Farm_P`):
///   rewrites the sky dome MIC's inline `Texture2D` in-place at native resolution and resets dusk `Tint`.
/// - **Path B** (Procedural/color-ramp sky arenas like `Park_Night_P`, `Stadium_P`, `CS_P`, `Beach_Night_P`,
///   `NeoTokyo_Standard_P`, `UtopiaStadium_P`, `EuroStadium_P`, `TrainStation_P`, etc.):
///   synthesizes `RLSwapper_Sky.Sky_D` (single-mip inline `Texture2D`) + `RLSwapper_Sky.Sky_MIC`
///   (parent `EngineMaterials.EmissiveTexturedMaterial`, `Texture = Sky_D`) and binds it directly onto
///   every sky dome `StaticMeshComponent`'s `Materials` array.
pub fn inject_custom_sky_into_arena(
    cooked_dir: &Path,
    arena_pkg: &str,
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(arena_pkg);
    if !target_path.is_file() {
        return Err(format!("Arena package not found: {}", target_path.display()));
    }

    let bak = bak_path_for(&target_path);
    let pristine = if bak.is_file() { bak.clone() } else { target_path.clone() };
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;

    let bright_sky = scale_image_brightness(sky_img, brightness_scale);
    let mut mod_bytes = upk.file_bytes.clone();
    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_exports: Vec<AddedExportSpec> = Vec::new();
    let mut added_imports: Vec<AddedImportSpec> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();

    // 1. Locate real Sky Dome StaticMeshComponents (SkySphere01, SkyDome01, SM_SkySphere, CHN_SkySphere_SM, etc.)
    let mut sky_smcs: Vec<(usize, Vec<i32>)> = Vec::new();
    let mut fog_dome_smcs: Vec<usize> = Vec::new();
    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "StaticMeshComponent" {
            continue;
        }
        let props = find_export_properties(&upk, exp, &upk.file_bytes);
        let mut sm_name = String::new();
        let mut mat_refs = Vec::new();
        for pr in &props {
            let abs = exp.serial_offset + pr.value_offset;
            if pr.name == "StaticMesh" && pr.size == 4 {
                let r = read_i32_le(&upk.file_bytes, abs);
                sm_name = if r > 0 {
                    upk.exports
                        .get((r - 1) as usize)
                        .map(|e| upk.resolve_name(e.object_name).to_string())
                        .unwrap_or_default()
                } else if r < 0 {
                    upk.imports
                        .get((-r - 1) as usize)
                        .map(|im| upk.resolve_name(im.object_name).to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
            } else if pr.name == "Materials" && pr.tag_type == "ArrayProperty" && pr.size >= 4 {
                let cnt = read_i32_le(&upk.file_bytes, abs).clamp(0, 16) as usize;
                for k in 0..cnt {
                    if 4 + (k + 1) * 4 <= pr.size {
                        mat_refs.push(read_i32_le(&upk.file_bytes, abs + 4 + k * 4));
                    }
                }
            }
        }
        if is_sky_dome_mesh_name(&sm_name) {
            let is_fog = mat_refs.iter().any(|&r| {
                r > 0
                    && upk
                        .exports
                        .get((r - 1) as usize)
                        .map(|e| upk.resolve_name(e.object_name).to_ascii_lowercase().contains("fog"))
                        .unwrap_or(false)
            });
            if is_fog {
                fog_dome_smcs.push(idx);
            } else {
                sky_smcs.push((idx, mat_refs));
            }
        }
    }

    // 2. Path A: Check whether any Sky Dome SMC already points to a MIC with an inline sky Texture2D
    let mut direct_tex_hits = 0usize;
    let mut direct_tex_set: HashSet<usize> = HashSet::new();
    let mut direct_mic_set: HashSet<usize> = HashSet::new();
    for (_, mat_refs) in &sky_smcs {
        for &mr in mat_refs {
            if mr > 0 {
                let midx = (mr - 1) as usize;
                let tex_idxs = find_mic_inline_sky_textures(&upk, midx);
                if !tex_idxs.is_empty() {
                    direct_mic_set.insert(midx);
                    for ti in tex_idxs {
                        direct_tex_set.insert(ti);
                    }
                }
            }
        }
    }

    for tidx in &direct_tex_set {
        if patch_single_inline_mip_in_place(&upk, *tidx, &mut mod_bytes, &bright_sky).is_ok() {
            direct_tex_hits += 1;
        }
    }
    if direct_tex_hits > 0 {
        for midx in &direct_mic_set {
            reset_mic_tint_in_place(&upk, *midx, &mut mod_bytes);
        }
    }

    // 3. Path B: For procedural / color-ramp sky domes (Park_Night_P, Stadium_P, CS_P, Beach_Night_P, NeoTokyo, etc.),
    //    synthesize RLSwapper_Sky (Package) + Sky_D (inline Texture2D) + Sky_MIC (EmissiveTexturedMaterial MIC)
    //    and assign Sky_MIC to every sky dome StaticMeshComponent's Materials array!
    let mut grafted_domes = 0usize;
    if direct_tex_hits == 0 && !sky_smcs.is_empty() {
        let pkg_tmpl_idx = upk
            .exports
            .iter()
            .position(|e| upk.export_class_name(e) == "Package" && e.outer_index == 0 && e.serial_size >= 8)
            .ok_or_else(|| format!("No Core.Package template found in {}", arena_pkg))?;
        let mic_tmpl_idx = upk
            .exports
            .iter()
            .position(|e| upk.export_class_name(e) == "MaterialInstanceConstant")
            .ok_or_else(|| format!("No MaterialInstanceConstant template found in {}", arena_pkg))?;
        let tex_tmpl_idx = upk
            .exports
            .iter()
            .enumerate()
            .filter(|(_, e)| upk.export_class_name(e) == "Texture2D" && e.serial_size >= 128)
            .find_map(|(i, e)| {
                let nm = upk.resolve_name(e.object_name).to_ascii_lowercase();
                if nm.ends_with("_n") || nm.contains("normal") || nm.starts_with("curve_") {
                    return None;
                }
                let (sx, sy, fmt, _) = inspect_texture2d_meta(&upk, i)?;
                if sx >= 32 && sy >= 32 && (fmt == "PF_DXT1" || fmt == "PF_DXT5") {
                    Some(i)
                } else {
                    None
                }
            })
            .or_else(|| {
                upk.exports
                    .iter()
                    .enumerate()
                    .find_map(|(i, e)| {
                        (upk.export_class_name(e) == "Texture2D" && inspect_texture2d_meta(&upk, i).is_some())
                            .then_some(i)
                    })
            })
            .ok_or_else(|| format!("No Texture2D template found in {}", arena_pkg))?;

        let core_pkg_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Package", 0, "Core");
        let engine_pkg_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Package", 0, "Engine");
        let engmat_pkg_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Package", 0, "EngineMaterials");
        let pkg_cls_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Class", core_pkg_imp, "Package");
        let tex_cls_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Class", engine_pkg_imp, "Texture2D");
        let mic_cls_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Class", engine_pkg_imp, "MaterialInstanceConstant");
        let emissive_mat_imp = ensure_import(
            &upk,
            &mut added_imports,
            &mut added_names,
            "Engine",
            "Material",
            engmat_pkg_imp,
            "EmissiveTexturedMaterial",
        );

        let base_exp_count = upk.exports.len();
        let sky_pkg_exp1 = (base_exp_count + 1) as i32;
        let sky_tex_exp1 = (base_exp_count + 2) as i32;
        let sky_mic_exp1 = (base_exp_count + 3) as i32;

        // Export 1: RLSwapper_Sky (Core.Package)
        let pkg_exp = &upk.exports[pkg_tmpl_idx];
        let pkg_serial = upk.file_bytes[pkg_exp.serial_offset..pkg_exp.serial_offset + pkg_exp.serial_size].to_vec();
        added_exports.push(AddedExportSpec {
            name: "RLSwapper_Sky".into(),
            template_exp_idx: pkg_tmpl_idx,
            override_class: Some(pkg_cls_imp),
            override_outer: Some(0),
            clear_archetype: true,
            serial_bytes: pkg_serial,
        });

        // Export 2: RLSwapper_Sky.Sky_D (Engine.Texture2D, single-mip 1024x512 inline)
        let tex_exp = &upk.exports[tex_tmpl_idx];
        let tex_orig_ser = &upk.file_bytes[tex_exp.serial_offset..tex_exp.serial_offset + tex_exp.serial_size];
        let (sky_tex_ser, _, _) = build_single_mip_texture2d_serial_with_names(
            &upk,
            tex_orig_ser,
            &bright_sky,
            1024,
            512,
            false,
            &mut added_names,
        )?;
        added_exports.push(AddedExportSpec {
            name: "Sky_D".into(),
            template_exp_idx: tex_tmpl_idx,
            override_class: Some(tex_cls_imp),
            override_outer: Some(sky_pkg_exp1),
            clear_archetype: true,
            serial_bytes: sky_tex_ser,
        });

        // Export 3: RLSwapper_Sky.Sky_MIC (Engine.MaterialInstanceConstant -> EngineMaterials.EmissiveTexturedMaterial)
        let tpv_n = ensure_name(&upk, &mut added_names, "TextureParameterValues");
        let arr_t = ensure_name(&upk, &mut added_names, "ArrayProperty");
        let pname_n = ensure_name(&upk, &mut added_names, "ParameterName");
        let pval_n = ensure_name(&upk, &mut added_names, "ParameterValue");
        let name_t = ensure_name(&upk, &mut added_names, "NameProperty");
        let obj_t = ensure_name(&upk, &mut added_names, "ObjectProperty");
        let struct_t = ensure_name(&upk, &mut added_names, "StructProperty");
        let guid_p = ensure_name(&upk, &mut added_names, "ExpressionGUID");
        let guid_s = ensure_name(&upk, &mut added_names, "Guid");
        let tex_param_n = ensure_name(&upk, &mut added_names, "Texture");
        let parent_n = ensure_name(&upk, &mut added_names, "Parent");
        let none_i = ensure_name(&upk, &mut added_names, "None");

        let mut tpv_elem = Vec::with_capacity(124);
        push_prop_tag(&mut tpv_elem, pname_n, name_t, 8);
        push_fname(&mut tpv_elem, tex_param_n);
        push_prop_tag(&mut tpv_elem, pval_n, obj_t, 4);
        tpv_elem.extend_from_slice(&sky_tex_exp1.to_le_bytes());
        push_prop_tag(&mut tpv_elem, guid_p, struct_t, 16);
        push_fname(&mut tpv_elem, guid_s);
        tpv_elem.extend_from_slice(&[0u8; 16]);
        push_fname(&mut tpv_elem, none_i);

        let mut mic_ser = Vec::with_capacity(200);
        mic_ser.extend_from_slice(&(-1i32).to_le_bytes()); // NetIndex = -1 (matches CHN_Sky_MAT_INST)
        push_prop_tag(&mut mic_ser, tpv_n, arr_t, (4 + tpv_elem.len()) as i32);
        mic_ser.extend_from_slice(&1i32.to_le_bytes());
        mic_ser.extend_from_slice(&tpv_elem);
        push_prop_tag(&mut mic_ser, parent_n, obj_t, 4);
        mic_ser.extend_from_slice(&emissive_mat_imp.to_le_bytes());
        push_fname(&mut mic_ser, none_i);

        added_exports.push(AddedExportSpec {
            name: "Sky_MIC".into(),
            template_exp_idx: mic_tmpl_idx,
            override_class: Some(mic_cls_imp),
            override_outer: Some(sky_pkg_exp1),
            clear_archetype: true,
            serial_bytes: mic_ser,
        });

        // Rebind every sky dome StaticMeshComponent's Materials slots to Sky_MIC
        let mats_n = ensure_name(&upk, &mut added_names, "Materials");
        for &(smc_idx, _) in &sky_smcs {
            let exp = &upk.exports[smc_idx];
            let props = find_export_properties(&upk, exp, &mod_bytes);
            if let Some(mp) = props.iter().find(|p| p.name == "Materials" && p.tag_type == "ArrayProperty" && p.size >= 8) {
                let abs = exp.serial_offset + mp.value_offset;
                let cnt = read_i32_le(&mod_bytes, abs).clamp(1, 16) as usize;
                for k in 0..cnt {
                    if 4 + (k + 1) * 4 <= mp.size {
                        write_i32_le(&mut mod_bytes, abs + 4 + k * 4, sky_mic_exp1);
                    }
                }
                grafted_domes += 1;
            } else {
                let mut smc_ser = upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size].to_vec();
                if let Some((_, props_end, _)) = find_props_bounds_extra(&upk, &added_names, &smc_ser) {
                    if props_end >= 8 {
                        let mut mat_prop = Vec::with_capacity(32);
                        push_prop_tag(&mut mat_prop, mats_n, arr_t, 8);
                        mat_prop.extend_from_slice(&1i32.to_le_bytes());
                        mat_prop.extend_from_slice(&sky_mic_exp1.to_le_bytes());
                        let ins = props_end - 8;
                        smc_ser.splice(ins..ins, mat_prop);
                        replacements.push((smc_idx, smc_ser));
                        grafted_domes += 1;
                    }
                }
            }
        }
    }

    // 4. Optional cloud / fog hemisphere hiding & sky light brightness adjustment
    let mut light_hits = 0usize;
    let transparent_cloud = RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0]));
    if hide_clouds {
        let hidden_n = ensure_name(&upk, &mut added_names, "HiddenGame");
        let bool_t = ensure_name(&upk, &mut added_names, "BoolProperty");
        for &fog_idx in &fog_dome_smcs {
            let exp = &upk.exports[fog_idx];
            let mut ser = upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size].to_vec();
            if let Some((_, props_end, props)) = find_props_bounds_extra(&upk, &added_names, &ser) {
                if let Some(hp) = props.iter().find(|p| p.name == "HiddenGame" && p.tag_type == "BoolProperty") {
                    ser[hp.value_offset] = 1;
                    replacements.push((fog_idx, ser));
                } else if props_end >= 8 {
                    let mut extra = Vec::with_capacity(28);
                    push_prop_tag(&mut extra, hidden_n, bool_t, 0);
                    extra.push(1);
                    let ins = props_end - 8;
                    ser.splice(ins..ins, extra);
                    replacements.push((fog_idx, ser));
                }
            }
        }
        for (idx, exp) in upk.exports.iter().enumerate() {
            if upk.export_class_name(exp) != "Texture2D" || direct_tex_set.contains(&idx) {
                continue;
            }
            let full_low = upk.full_export_path(idx + 1).to_ascii_lowercase();
            let obj_low = upk.resolve_name(exp.object_name).to_ascii_lowercase();
            if full_low.contains("fx_clouds")
                || obj_low.starts_with("clouds_")
                || obj_low.contains("cloudnoise")
                || obj_low.contains("partlycloudy")
            {
                if patch_single_inline_mip_in_place(&upk, idx, &mut mod_bytes, &transparent_cloud).is_err() {
                    let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                    if let Ok((new_ser, _, _)) = build_single_mip_texture2d_serial_with_names(
                        &upk,
                        orig_ser,
                        &transparent_cloud,
                        16,
                        16,
                        true,
                        &mut added_names,
                    ) {
                        replacements.push((idx, new_ser));
                    }
                }
            }
        }
    }

    if (brightness_scale - 1.0).abs() > 0.02 {
        for exp in &upk.exports {
            let cls = upk.export_class_name(exp);
            if cls == "SkyLightComponent" || cls == "SkyLightVolumeComponent_TA" || cls == "DominantDirectionalLightComponent" {
                let props = find_export_properties(&upk, exp, &mod_bytes);
                for p in props {
                    if matches!(p.name.as_str(), "Brightness" | "LowerBrightness")
                        && p.tag_type == "FloatProperty"
                        && p.size == 4
                    {
                        let abs = exp.serial_offset + p.value_offset;
                        if abs + 4 <= mod_bytes.len() {
                            let cur = read_f32_le(&mod_bytes, abs);
                            if cur.is_finite() {
                                write_f32_le(&mut mod_bytes, abs, (cur * brightness_scale).clamp(0.0, 20.0));
                                light_hits += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    if direct_tex_hits == 0 && grafted_domes == 0 {
        return Err(format!("No sky dome mesh or sky texture found in {}", arena_pkg));
    }

    let built = rebuild_upk_full_to_vec(
        &orig_raw,
        &upk,
        &mod_bytes,
        &replacements,
        &added_exports,
        &added_imports,
        &added_names,
        &upk.key,
    )?;
    verify_written_upk(&built, &target_path, None)?;
    ensure_pristine_before_swap(&target_path)?;
    fs::write(&target_path, built).map_err(|e| e.to_string())?;
    clear_rl_texture_cache();

    let mode_lbl = if direct_tex_hits > 0 {
        format!("{} sky tex", direct_tex_hits)
    } else {
        format!("{} sky dome(s)", grafted_domes)
    };
    Ok(format!(
        "Applied Custom Sky to {} ({}, {} lights)",
        arena_pkg, mode_lbl, light_hits
    ))
}

/// Batch-applies `sky_img` to multiple arena packages with live progress callback.
pub fn inject_custom_sky_batch<F>(
    cooked_dir: &Path,
    arenas: &[(String, String)],
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    mut on_progress: F,
) -> Result<(Vec<(String, String)>, Vec<String>), String>
where
    F: FnMut(usize, usize, &str),
{
    ensure_rl_closed_for_write(cooked_dir)?;
    let mut succeeded = Vec::new();
    let mut skipped = Vec::new();
    let total = arenas.len();
    for (idx, (title, pkg)) in arenas.iter().enumerate() {
        on_progress(idx + 1, total, title);
        match inject_custom_sky_into_arena(cooked_dir, pkg, sky_img, brightness_scale, hide_clouds) {
            Ok(_) => succeeded.push((title.clone(), pkg.clone())),
            Err(e) => skipped.push(format!("{}: {}", title, e)),
        }
    }
    Ok((succeeded, skipped))
}

