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
    ("EuroStadium_Rainy_P.upk", "Mannfield (Stormy)"),
    ("EuroStadium_SnowNight_P.upk", "Mannfield (Snowy)"),
    ("Farm_P.upk", "Farmstead"),
    ("Farm_Night_P.upk", "Farmstead (Night)"),
    ("Farm_GRS_P.upk", "Farmstead (Pitched)"),
    ("Farm_HW_P.upk", "Farmstead (Spooky)"),
    ("Outlaw_P.upk", "Deadeye Canyon"),
    ("Outlaw_Oasis_P.upk", "Deadeye Canyon (Oasis)"),
    ("FF_Dusk_P.upk", "Estadio Vida"),
    ("UF_Day_P.upk", "Futura Garden"),
    ("UF_Night_P.upk", "Futura Garden (Night)"),
    ("Mall_Day_P.upk", "Sovereign Heights"),
    ("Paname_Dusk_P.upk", "Parc de Paris"),
    ("Street_P.upk", "Sovereign Heights (Street)"),
    ("HoopsStreet_P.upk", "The Block (Hoops)"),
    ("CS_P.upk", "Champions Field"),
    ("CS_Day_P.upk", "Champions Field (Day)"),
    ("BB_P.upk", "Champions Field (NFL)"),
    ("Swoosh_P.upk", "Champions Field (Nike FC)"),
    ("Stadium_P.upk", "DFH Stadium"),
    ("Stadium_Day_P.upk", "DFH Stadium (Day)"),
    ("Stadium_Winter_P.upk", "DFH Stadium (Snowy)"),
    ("Stadium_Foggy_P.upk", "DFH Stadium (Stormy)"),
    ("Stadium_10A_P.upk", "DFH Stadium (10th Anniv)"),
    ("Stadium_Race_Day_P.upk", "DFH Stadium (Circuit)"),
    ("Park_P.upk", "Beckwith Park"),
    ("Park_Night_P.upk", "Beckwith Park (Midnight)"),
    ("Park_Rainy_P.upk", "Beckwith Park (Stormy)"),
    ("Park_Snowy_P.upk", "Beckwith Park (Snowy)"),
    ("UtopiaStadium_P.upk", "Utopia Coliseum"),
    ("UtopiaStadium_Dusk_P.upk", "Utopia Coliseum (Dusk)"),
    ("UtopiaStadium_Snow_P.upk", "Utopia Coliseum (Snowy)"),
    ("UtopiaStadium_Lux_P.upk", "Utopia Coliseum (Gilded)"),
    ("Beach_Night_P.upk", "Salty Shores (Night)"),
    ("NeoTokyo_Standard_P.upk", "Neo Tokyo"),
    ("NeoTokyo_P.upk", "Tokyo Underpass"),
    ("NeoTokyo_Arcade_P.upk", "Neo Tokyo (Arcade)"),
    ("NeoTokyo_Toon_P.upk", "Neo Tokyo (Comic)"),
    ("NeoTokyo_Hax_P.upk", "Neo Tokyo (Hacked)"),
    ("TrainStation_P.upk", "Urban Central"),
    ("TrainStation_Night_P.upk", "Urban Central (Night)"),
    ("TrainStation_Dawn_P.upk", "Urban Central (Dawn)"),
    ("Haunted_TrainStation_P.upk", "Urban Central (Haunted)"),
    ("Wasteland_P.upk", "Wasteland"),
    ("Wasteland_Night_P.upk", "Wasteland (Night)"),
    ("Wasteland_S_P.upk", "Wasteland (Pitched)"),
    ("Wasteland_Night_S_P.upk", "Wasteland (Night Pitched)"),
    ("ARC_Standard_Sky.upk", "Starbase ARC"),
    ("Underwater_P.upk", "AquaDome"),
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

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash3(ix: i32, iy: i32, iz: i32) -> u32 {
    let mut h = (ix as u32).wrapping_mul(374761393)
        ^ (iy as u32).wrapping_mul(668265263)
        ^ (iz as u32).wrapping_mul(2147483647);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

#[inline]
fn hash3_f(ix: i32, iy: i32, iz: i32, salt: u32) -> f32 {
    let h = hash3(ix, iy, iz) ^ salt.wrapping_mul(2654435761);
    let h = h.wrapping_mul(2246822519);
    ((h >> 8) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn value_noise3(x: f32, y: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let fz = z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);

    let mut acc = 0.0f32;
    for dz in 0..=1 {
        let wz = if dz == 0 { 1.0 - uz } else { uz };
        for dy in 0..=1 {
            let wy = if dy == 0 { 1.0 - uy } else { uy };
            for dx in 0..=1 {
                let wx = if dx == 0 { 1.0 - ux } else { ux };
                acc += wx * wy * wz * hash3_f(ix + dx, iy + dy, iz + dz, 11);
            }
        }
    }
    acc
}

fn fbm3(mut x: f32, mut y: f32, mut z: f32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.55f32;
    for _ in 0..4 {
        sum += amp * value_noise3(x, y, z);
        x *= 2.07;
        y *= 2.07;
        z *= 2.07;
        amp *= 0.5;
    }
    sum.clamp(0.0, 1.0)
}

/// Evaluates an isotropic 3D spherical starfield on direction `(dx, dy, dz)` so stars are
/// crisp round dots everywhere including directly overhead at the zenith pole.
fn sample_3d_stars(dx: f32, dy: f32, dz: f32) -> f32 {
    // Attenuate right inside the <1.5 deg zenith texel ring so row 0 stays strictly uniform
    let pole_guard = smoothstep(0.008, 0.032, (1.0 - dz.abs()).max(0.0));
    if pole_guard <= 0.001 {
        return 0.0;
    }
    let scale = 28.0f32;
    let sx = dx * scale;
    let sy = dy * scale;
    let sz = dz * scale;
    let ix = sx.floor() as i32;
    let iy = sy.floor() as i32;
    let iz = sz.floor() as i32;
    let mut best = 0.0f32;
    for oz in -1..=1 {
        for oy in -1..=1 {
            for ox in -1..=1 {
                let cx = ix + ox;
                let cy = iy + oy;
                let cz = iz + oz;
                if (hash3(cx, cy, cz) & 0x7) != 1 {
                    continue;
                }
                let px = cx as f32 + 0.15 + 0.70 * hash3_f(cx, cy, cz, 1);
                let py = cy as f32 + 0.15 + 0.70 * hash3_f(cx, cy, cz, 2);
                let pz = cz as f32 + 0.15 + 0.70 * hash3_f(cx, cy, cz, 3);
                let d2 = (sx - px) * (sx - px) + (sy - py) * (sy - py) + (sz - pz) * (sz - pz);
                let r = 0.08 + 0.12 * hash3_f(cx, cy, cz, 4);
                if d2 < r * r {
                    let bright = (1.0 - d2.sqrt() / r).powf(2.2) * (0.45 + 0.55 * hash3_f(cx, cy, cz, 5));
                    if bright > best {
                        best = bright;
                    }
                }
            }
        }
    }
    best * pole_guard
}

pub fn generate_procedural_sky(preset: &str, width: u32, height: u32) -> RgbaImage {
    let w = width.max(64);
    let h = height.max(32);
    if preset == "OLED Pitch Black" {
        return RgbaImage::from_pixel(w, h, Rgba([4, 4, 6, 255]));
    }
    RgbaImage::from_fn(w, h, |x, y| {
        let u = (x as f32 + 0.5) / w as f32;
        let v = y as f32 / (h.saturating_sub(1).max(1)) as f32; // 0.0 = exact zenith, 1.0 = horizon
        let phi = u * std::f32::consts::TAU;
        let theta = v * std::f32::consts::FRAC_PI_2;
        let st = theta.sin();
        let dx = st * phi.cos();
        let dy = st * phi.sin();
        let dz = theta.cos(); // 1.0 at zenith, 0.0 at horizon

        let star = sample_3d_stars(dx, dy, dz);

        match preset {
            "Aurora Borealis" => {
                let flow = fbm3(dx * 2.6 + 1.3, dy * 2.6 - 0.7, dz * 2.2);
                let curtain = ((dx * 4.2 + dy * 2.1 + flow * 3.4).sin() * 0.5 + 0.5).powf(1.5);
                let arch = smoothstep(0.04, 0.28, dz) * (0.35 + 0.65 * (1.0 - dz * 0.65));
                let wave = (curtain * arch * (0.55 + 0.45 * flow)).clamp(0.0, 1.0);
                let r = (7.0 + 28.0 * wave + star * 210.0).clamp(0.0, 255.0) as u8;
                let g = (14.0 + 198.0 * wave + star * 225.0).clamp(0.0, 255.0) as u8;
                let b = (26.0 + 148.0 * wave + star * 245.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            "Neon Synth Sunset" => {
                let horizon = (1.0 - dz).clamp(0.0, 1.0);
                let sun_dir = (dx * 0.85 + dy * 0.52).max(0.0);
                let sun_glow = sun_dir.powf(5.0) * (1.0 - dz * 0.85).max(0.0);
                let glow = horizon.powf(2.1);
                let wisps = fbm3(dx * 3.0, dy * 3.0, dz * 3.0);
                let r = (20.0 + 215.0 * glow + 50.0 * sun_glow + 18.0 * wisps + star * 140.0 * dz).clamp(0.0, 255.0) as u8;
                let g = (12.0 + 82.0 * glow.powf(1.5) + 45.0 * sun_glow + star * 130.0 * dz).clamp(0.0, 255.0) as u8;
                let b = (46.0 + 125.0 * dz + 55.0 * horizon * (1.0 - horizon) + star * 160.0 * dz).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            "Crimson Nebula" => {
                let neb = (fbm3(dx * 2.8 + 0.5, dy * 2.8 + 1.1, dz * 2.8 - 0.4) * 1.25 - 0.15).clamp(0.0, 1.0);
                let dust = fbm3(dx * 5.2 - 1.2, dy * 5.2 + 0.8, dz * 5.2);
                let r = (12.0 + 165.0 * neb + 25.0 * dust + star * 220.0).clamp(0.0, 255.0) as u8;
                let g = (6.0 + 22.0 * neb.powf(1.4) + 10.0 * dust + star * 195.0).clamp(0.0, 255.0) as u8;
                let b = (20.0 + 68.0 * neb + 22.0 * (1.0 - dust) + star * 235.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
            _ => {
                // Deep Space Starfield
                let gal_plane = (0.48 * dx - 0.28 * dy + 0.83 * dz - 0.42).abs();
                let band = (1.0 - gal_plane * 2.6).clamp(0.0, 1.0).powf(1.5);
                let cloud = fbm3(dx * 3.1, dy * 3.1, dz * 3.1);
                let glow = band * (0.45 + 0.55 * cloud);
                let r = (5.0 + 22.0 * glow + star * 235.0).clamp(0.0, 255.0) as u8;
                let g = (7.0 + 30.0 * glow + star * 240.0).clamp(0.0, 255.0) as u8;
                let b = (14.0 + 56.0 * glow + star * 255.0).clamp(0.0, 255.0) as u8;
                Rgba([r, g, b, 255])
            }
        }
    })
}

/// Eliminates zenith pole pinching and vertical edge seams when projecting any sky image onto a
/// Rocket League hemispherical sky dome (`v = 0` zenith pole, `u = 0..1` azimuth wrap).
/// If the image already has a uniform zenith cap and matched edges (e.g. a real equirectangular
/// sky or procedural sky), it is preserved without blurring.
pub fn condition_sky_dome_image(src: &RgbaImage) -> RgbaImage {
    let (w, h) = src.dimensions();
    if w < 8 || h < 8 {
        return src.clone();
    }

    // 1. First measure horizontal seam mismatch between x=0 and x=w-1
    let mut seam_diff_sum = 0.0f32;
    for y in 0..h {
        let l = src.get_pixel(0, y).0;
        let r = src.get_pixel(w - 1, y).0;
        seam_diff_sum += ((l[0] as f32 - r[0] as f32).abs()
            + (l[1] as f32 - r[1] as f32).abs()
            + (l[2] as f32 - r[2] as f32).abs())
            / 3.0;
    }
    let avg_seam_diff = seam_diff_sum / h as f32;

    let mut out = src.clone();
    if avg_seam_diff > 14.0 {
        let margin = ((w as f32 * 0.04) as u32).clamp(2, w / 4);
        for y in 0..h {
            let l0 = src.get_pixel(0, y).0;
            let r0 = src.get_pixel(w - 1, y).0;
            let edge_mid = [
                (l0[0] as f32 + r0[0] as f32) * 0.5,
                (l0[1] as f32 + r0[1] as f32) * 0.5,
                (l0[2] as f32 + r0[2] as f32) * 0.5,
            ];
            for dx in 0..margin {
                let t = dx as f32 / margin as f32;
                let a = 1.0 - smoothstep(0.0, 1.0, t);
                let lp = src.get_pixel(dx, y).0;
                out.put_pixel(
                    dx,
                    y,
                    Rgba([
                        (lp[0] as f32 * (1.0 - a) + edge_mid[0] * a).clamp(0.0, 255.0) as u8,
                        (lp[1] as f32 * (1.0 - a) + edge_mid[1] * a).clamp(0.0, 255.0) as u8,
                        (lp[2] as f32 * (1.0 - a) + edge_mid[2] * a).clamp(0.0, 255.0) as u8,
                        lp[3],
                    ]),
                );
                let rx = w - 1 - dx;
                let rp = src.get_pixel(rx, y).0;
                out.put_pixel(
                    rx,
                    y,
                    Rgba([
                        (rp[0] as f32 * (1.0 - a) + edge_mid[0] * a).clamp(0.0, 255.0) as u8,
                        (rp[1] as f32 * (1.0 - a) + edge_mid[1] * a).clamp(0.0, 255.0) as u8,
                        (rp[2] as f32 * (1.0 - a) + edge_mid[2] * a).clamp(0.0, 255.0) as u8,
                        rp[3],
                    ]),
                );
            }
        }
    }

    // 2. Measure zenith row band variance across the top 4% of rows
    let top_rows = ((h as f32 * 0.04) as u32).clamp(1, h);
    let mut sum_rgb = [0.0f64; 3];
    let mut cnt = 0usize;
    for y in 0..top_rows {
        for x in 0..w {
            let p = out.get_pixel(x, y).0;
            sum_rgb[0] += p[0] as f64;
            sum_rgb[1] += p[1] as f64;
            sum_rgb[2] += p[2] as f64;
            cnt += 1;
        }
    }
    let inv = 1.0 / cnt.max(1) as f64;
    let zenith = [
        (sum_rgb[0] * inv) as f32,
        (sum_rgb[1] * inv) as f32,
        (sum_rgb[2] * inv) as f32,
    ];
    let mut max_dev = 0.0f32;
    for x in 0..w {
        let p = out.get_pixel(x, 0).0;
        let d = ((p[0] as f32 - zenith[0]).abs())
            .max((p[1] as f32 - zenith[1]).abs())
            .max((p[2] as f32 - zenith[2]).abs());
        if d > max_dev {
            max_dev = d;
        }
    }

    if max_dev > 12.0 {
        let blend_rows = ((h as f32 * 0.16) as u32).clamp(2, h);
        for y in 0..blend_rows {
            let t = smoothstep(0.0, blend_rows as f32, y as f32);
            for x in 0..w {
                let p = out.get_pixel(x, y).0;
                out.put_pixel(
                    x,
                    y,
                    Rgba([
                        (zenith[0] * (1.0 - t) + p[0] as f32 * t).clamp(0.0, 255.0) as u8,
                        (zenith[1] * (1.0 - t) + p[1] as f32 * t).clamp(0.0, 255.0) as u8,
                        (zenith[2] * (1.0 - t) + p[2] as f32 * t).clamp(0.0, 255.0) as u8,
                        p[3],
                    ]),
                );
            }
        }
    }

    out
}

pub(super) fn is_sky_dome_mesh_name(mesh_name: &str) -> bool {
    let low = mesh_name.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "skysphere01"
            | "skydome01"
            | "sm_skysphere"
            | "chn_skysphere_sm"
            | "skysphere"
            | "skysphere_uxfix"
            | "skydome"
            | "skydome_01"
            | "sm_skydome"
    )
}

fn is_cloud_or_filter_smc(sm_name: &str, mat_names_low: &[String]) -> bool {
    let sm_low = sm_name.to_ascii_lowercase();
    sm_low.contains("cloudplane")
        || sm_low.contains("clouds_combined")
        || sm_low.contains("sh_cloudplane")
        || mat_names_low.iter().any(|m| m.contains("skyboxfilter"))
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
    if let Some(vpv) = props
        .iter()
        .find(|p| p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4)
    {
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
    if let Some(spv) = props
        .iter()
        .find(|p| p.name == "ScalarParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4)
    {
        let arr_abs = exp.serial_offset + spv.value_offset;
        let cnt = read_i32_le(mod_bytes, arr_abs).clamp(0, 32) as usize;
        let mut rel = 4usize;
        for _ in 0..cnt {
            let slice = &mod_bytes[arr_abs..arr_abs + spv.size];
            let (nr, eps, ok) = parse_property_stream_with_extra(upk, &[], slice, rel);
            if !ok && eps.is_empty() {
                break;
            }
            let pname = eps
                .iter()
                .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                .map(|ep| upk.resolve_name(read_i32_le(mod_bytes, arr_abs + ep.value_offset)).to_ascii_lowercase())
                .unwrap_or_default();
            if pname.contains("flowamount") || pname == "speed" {
                if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                    write_f32_le(mod_bytes, arr_abs + pv.value_offset, 0.0);
                }
            }
            rel = nr;
        }
    }
}

/// Injects `sky_img`, `brightness_scale` (`0.2 ..= 2.5`), and optional `hide_clouds` into ANY Rocket League
/// arena `*_P.upk` (and `ARC_Standard_Sky.upk`):
/// - **Path A** (Direct textured sky arenas like `CHN_Stadium_P`, `Woods_P`, `EuroStadium_Dusk_P`, `Farm_P`):
///   rewrites the sky dome MIC's inline `Texture2D` in-place at native resolution, resets dusk `Tint`, and stops sky flow swirl.
/// - **Path B** (Procedural/color-ramp sky arenas like `Park_Night_P`, `Stadium_P`, `CS_P`, `Beach_Night_P`,
///   `NeoTokyo_Standard_P`, `UtopiaStadium_P`, `EuroStadium_P`, `TrainStation_P`, `Wasteland_P`, etc.):
///   synthesizes `RLSwapper_Sky.Sky_D` (single-mip inline `Texture2D`) + `RLSwapper_Sky.Sky_MIC`
///   (parent `EngineMaterials.ScreenMaterial` with `bUsedWithStaticLighting = 1`, `ScreenTex = Sky_D`) and binds it directly onto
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

    let bright_sky = condition_sky_dome_image(&scale_image_brightness(sky_img, brightness_scale));
    let mut mod_bytes = upk.file_bytes.clone();
    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_exports: Vec<AddedExportSpec> = Vec::new();
    let mut added_imports: Vec<AddedImportSpec> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();

    // 1. Locate real Sky Dome StaticMeshComponents and separate fog/cloud/skybox-filter overlays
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
        let mat_names_low: Vec<String> = mat_refs
            .iter()
            .filter_map(|&r| {
                if r > 0 {
                    upk.exports.get((r - 1) as usize).map(|e| upk.resolve_name(e.object_name).to_ascii_lowercase())
                } else if r < 0 {
                    upk.imports.get((-r - 1) as usize).map(|im| upk.resolve_name(im.object_name).to_ascii_lowercase())
                } else {
                    None
                }
            })
            .collect();
        if is_sky_dome_mesh_name(&sm_name) {
            let is_overlay = mat_names_low.iter().any(|nm| {
                nm.contains("foghemisphere")
                    || nm.contains("midclouds")
                    || nm.contains("cloudlayer")
                    || nm.contains("atmosphere")
            });
            if is_overlay {
                fog_dome_smcs.push(idx);
            } else {
                sky_smcs.push((idx, mat_refs));
            }
        } else if is_cloud_or_filter_smc(&sm_name, &mat_names_low) {
            fog_dome_smcs.push(idx);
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

    // 3. Path B: For procedural / color-ramp sky domes (Park_Night_P, Stadium_P, CS_P, Beach_Night_P,
    //    NeoTokyo_Standard_P, UtopiaStadium_P, EuroStadium_P, TrainStation_P, etc.),
    //    synthesize RLSwapper_Sky (Package) + Sky_D (inline Texture2D) + Sky_MIC (ScreenMaterial MIC,
    //    which has bUsedWithStaticLighting = 1 for static sky domes!) and assign Sky_MIC to every
    //    sky dome StaticMeshComponent's Materials array!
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
        let screen_mat_imp = ensure_import(
            &upk,
            &mut added_imports,
            &mut added_names,
            "Engine",
            "Material",
            engmat_pkg_imp,
            "ScreenMaterial",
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

        // Export 3: RLSwapper_Sky.Sky_MIC (Engine.MaterialInstanceConstant -> EngineMaterials.ScreenMaterial)
        let tpv_n = ensure_name(&upk, &mut added_names, "TextureParameterValues");
        let arr_t = ensure_name(&upk, &mut added_names, "ArrayProperty");
        let pname_n = ensure_name(&upk, &mut added_names, "ParameterName");
        let pval_n = ensure_name(&upk, &mut added_names, "ParameterValue");
        let name_t = ensure_name(&upk, &mut added_names, "NameProperty");
        let obj_t = ensure_name(&upk, &mut added_names, "ObjectProperty");
        let struct_t = ensure_name(&upk, &mut added_names, "StructProperty");
        let guid_p = ensure_name(&upk, &mut added_names, "ExpressionGUID");
        let guid_s = ensure_name(&upk, &mut added_names, "Guid");
        let tex_param_n = ensure_name(&upk, &mut added_names, "ScreenTex");
        let parent_n = ensure_name(&upk, &mut added_names, "Parent");
        let none_i = ensure_name(&upk, &mut added_names, "None");
        // Exact ExpressionGUID of EngineMaterials.ScreenMaterial.MaterialExpressionTextureSampleParameter2D_0 in Startup.upk
        const SCREEN_TEX_GUID: [u8; 16] = [
            0x92, 0x8A, 0x06, 0x3C, 0x0B, 0xEA, 0x75, 0x41,
            0xA5, 0xC9, 0x37, 0xBF, 0x98, 0xFD, 0x9F, 0x0E,
        ];

        let mut tpv_elem = Vec::with_capacity(124);
        push_prop_tag(&mut tpv_elem, pname_n, name_t, 8);
        push_fname(&mut tpv_elem, tex_param_n);
        push_prop_tag(&mut tpv_elem, pval_n, obj_t, 4);
        tpv_elem.extend_from_slice(&sky_tex_exp1.to_le_bytes());
        push_prop_tag(&mut tpv_elem, guid_p, struct_t, 16);
        push_fname(&mut tpv_elem, guid_s);
        tpv_elem.extend_from_slice(&SCREEN_TEX_GUID);
        push_fname(&mut tpv_elem, none_i);

        let mut mic_ser = Vec::with_capacity(200);
        mic_ser.extend_from_slice(&(-1i32).to_le_bytes()); // NetIndex = -1
        push_prop_tag(&mut mic_ser, tpv_n, arr_t, (4 + tpv_elem.len()) as i32);
        mic_ser.extend_from_slice(&1i32.to_le_bytes());
        mic_ser.extend_from_slice(&tpv_elem);
        push_prop_tag(&mut mic_ser, parent_n, obj_t, 4);
        mic_ser.extend_from_slice(&screen_mat_imp.to_le_bytes());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_skies_are_zenith_uniform_and_horizontally_seamless() {
        for &preset in &SKY_PRESETS {
            let im = generate_procedural_sky(preset, 256, 128);
            let (w, h) = im.dimensions();
            assert_eq!((w, h), (256, 128));

            // Row 0 (zenith pole): every pixel must stay within a tight color tolerance
            let mut min_c = [255u8; 3];
            let mut max_c = [0u8; 3];
            for x in 0..w {
                let p = im.get_pixel(x, 0).0;
                for c in 0..3 {
                    min_c[c] = min_c[c].min(p[c]);
                    max_c[c] = max_c[c].max(p[c]);
                }
            }
            let spread = (max_c[0] - min_c[0]).max(max_c[1] - min_c[1]).max(max_c[2] - min_c[2]);
            assert!(
                spread <= 4,
                "Preset '{}' zenith row (y=0) must be uniform to avoid pole pinching, spread={}",
                preset,
                spread
            );

            // Left/right wrap seam (x=0 vs x=w-1)
            let mut seam_acc = 0.0f32;
            for y in 0..h {
                let l = im.get_pixel(0, y).0;
                let r = im.get_pixel(w - 1, y).0;
                seam_acc += ((l[0] as f32 - r[0] as f32).abs()
                    + (l[1] as f32 - r[1] as f32).abs()
                    + (l[2] as f32 - r[2] as f32).abs())
                    / 3.0;
            }
            let avg_seam = seam_acc / h as f32;
            assert!(
                avg_seam <= 6.0,
                "Preset '{}' horizontal wrap seam avg diff must be <= 6.0, got {}",
                preset,
                avg_seam
            );
        }
    }

    #[test]
    fn condition_sky_dome_image_smooths_non_uniform_zenith_and_seam() {
        // High-contrast striped rectangle that would pinch badly at zenith and seam on a dome
        let src = RgbaImage::from_fn(256, 128, |x, _y| {
            let r = if x < 128 { 240 } else { 20 };
            let b = ((x * 255) / 255) as u8;
            Rgba([r, 80, b, 255])
        });
        let cond = condition_sky_dome_image(&src);

        // Zenith row (y=0) must be completely uniform
        let mut min_c = [255u8; 3];
        let mut max_c = [0u8; 3];
        for x in 0..256 {
            let p = cond.get_pixel(x, 0).0;
            for c in 0..3 {
                min_c[c] = min_c[c].min(p[c]);
                max_c[c] = max_c[c].max(p[c]);
            }
        }
        let spread = (max_c[0] - min_c[0]).max(max_c[1] - min_c[1]).max(max_c[2] - min_c[2]);
        assert!(spread <= 2, "Conditioned zenith row must be uniform, got spread={}", spread);

        // Left and right edges must match cleanly at x=0 and x=w-1
        for y in 0..128 {
            let l = cond.get_pixel(0, y).0;
            let r = cond.get_pixel(255, y).0;
            let d = (l[0] as i32 - r[0] as i32)
                .abs()
                .max((l[1] as i32 - r[1] as i32).abs())
                .max((l[2] as i32 - r[2] as i32).abs());
            assert!(d <= 2, "Horizontal edges must match after conditioning at y={}, d={}", y, d);
        }
    }
}

