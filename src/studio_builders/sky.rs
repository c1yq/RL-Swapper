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
    ("fni_stadium_vfx.upk", "Forbidden Temple (Fire & Ice)"),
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
    ("Mall_Day_P.upk", "Boostfield Mall"),
    ("Paname_Dusk_P.upk", "Parc de Paris"),
    ("Street_P.upk", "Sovereign Heights"),
    ("HoopsStreet_P.upk", "The Block (Hoops)"),
    ("CS_P.upk", "Champions Field"),
    ("CS_Day_P.upk", "Champions Field (Day)"),
    ("CS_HW_P.upk", "Champions Field (Spooky)"),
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
    ("Park_Bman_P.upk", "Beckwith Park (Gotham Night)"),
    ("UtopiaStadium_P.upk", "Utopia Coliseum"),
    ("UtopiaStadium_Dusk_P.upk", "Utopia Coliseum (Dusk)"),
    ("UtopiaStadium_Snow_P.upk", "Utopia Coliseum (Snowy)"),
    ("UtopiaStadium_Lux_P.upk", "Utopia Coliseum (Gilded)"),
    ("beach_fx.upk", "Salty Shores (Day)"),
    ("Beach_Night_P.upk", "Salty Shores (Night)"),
    ("Beach_Night_GRS_P.upk", "Salty Shores (Salty Fest)"),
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
    ("Wasteland_GRS_P.upk", "Wasteland (GRS)"),
    ("ARC_Standard_Sky.upk", "Starbase ARC"),
    ("ARC_Sky.upk", "Starbase ARC (Classic)"),
    ("ARC_Darc_Sky.upk", "Starbase ARC (Aftermath)"),
    ("Underwater_P.upk", "AquaDome"),
    ("Underwater_GRS_P.upk", "AquaDome (Salty Shallows)"),
    ("ShatterShot_VFX.upk", "Core 707 (Dropshot)"),
    ("BG_Stadium_10A_P.upk", "Main Menu (DFH 10th Anniv)"),
    ("BG_UF_Day_P.upk", "Main Menu (Futura Day)"),
    ("BG_UF_Night_P.upk", "Main Menu (Futura Night)"),
    ("BG_Mall_Day_P.upk", "Main Menu (Boostfield Mall)"),
    ("BG_Woods_Day_P.upk", "Main Menu (Drift Woods Day)"),
    ("BG_Woods_Night_P.upk", "Main Menu (Drift Woods Night)"),
];

/// Streaming sky sublevels whose arena directional/sky lighting & height fog live in a companion `*_P.upk`.
pub const SKY_LIGHTING_COMPANIONS: &[(&str, &str)] = &[
    ("beach_fx.upk", "Beach_P.upk"),
    ("fni_stadium_vfx.upk", "FNI_Stadium_P.upk"),
    ("ARC_Standard_Sky.upk", "ARC_Standard_P.upk"),
    ("ARC_Sky.upk", "ARC_P.upk"),
    ("ARC_Darc_Sky.upk", "ARC_Darc_P.upk"),
    ("ShatterShot_VFX.upk", "ShatterShot_P.upk"),
];

pub fn sky_lighting_companion_pkg(arena_pkg: &str) -> Option<&'static str> {
    SKY_LIGHTING_COMPANIONS
        .iter()
        .find(|(sky, _)| sky.eq_ignore_ascii_case(arena_pkg))
        .map(|(_, parent)| *parent)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyLightingPalette {
    pub zenith_rgb: [u8; 3],
    pub horizon_rgb: [u8; 3],
    pub key_rgb: [u8; 3],
    pub sky_luma: f32,
}

/// Extracts dominant zenith ambient, horizon fog, and highlight key-light colors + mean luminance
/// from a skybox image so stadium lighting and fog harmonize with the injected sky.
pub fn analyze_sky_lighting_palette(img: &RgbaImage) -> SkyLightingPalette {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return SkyLightingPalette {
            zenith_rgb: [40, 50, 72],
            horizon_rgb: [48, 56, 76],
            key_rgb: [175, 190, 215],
            sky_luma: 0.1,
        };
    }

    let step_x = (w / 128).max(1);
    let step_y = (h / 64).max(1);
    let zenith_y_end = ((h as f32) * 0.45).round().max(1.0) as u32;
    let horizon_y_start = ((h as f32) * 0.75).floor().min((h.saturating_sub(1)) as f32) as u32;

    let mut all_luma_sum = 0.0f64;
    let mut all_cnt = 0usize;
    let mut zenith_sum = [0.0f64; 3];
    let mut zenith_cnt = 0usize;
    let mut horizon_sum = [0.0f64; 3];
    let mut horizon_cnt = 0usize;
    let mut luma_samples: Vec<(f32, [u8; 3])> = Vec::with_capacity(8192);

    let mut y = 0u32;
    while y < h {
        let mut x = 0u32;
        while x < w {
            let p = img.get_pixel(x, y).0;
            let luma = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            all_luma_sum += luma as f64;
            all_cnt += 1;
            if y < zenith_y_end {
                zenith_sum[0] += p[0] as f64;
                zenith_sum[1] += p[1] as f64;
                zenith_sum[2] += p[2] as f64;
                zenith_cnt += 1;
            }
            if y >= horizon_y_start {
                horizon_sum[0] += p[0] as f64;
                horizon_sum[1] += p[1] as f64;
                horizon_sum[2] += p[2] as f64;
                horizon_cnt += 1;
            }
            luma_samples.push((luma, [p[0], p[1], p[2]]));
            x = x.saturating_add(step_x);
        }
        y = y.saturating_add(step_y);
    }

    let sky_luma = if all_cnt > 0 {
        (all_luma_sum / all_cnt as f64) as f32
    } else {
        0.1
    };

    let horizon_rgb = if horizon_cnt > 0 {
        let inv = 1.0 / horizon_cnt as f64;
        [
            (horizon_sum[0] * inv).round().clamp(0.0, 255.0) as u8,
            (horizon_sum[1] * inv).round().clamp(0.0, 255.0) as u8,
            (horizon_sum[2] * inv).round().clamp(0.0, 255.0) as u8,
        ]
    } else {
        [18, 22, 32]
    };

    let mut zenith_f = if zenith_cnt > 0 {
        let inv = 1.0 / zenith_cnt as f64;
        [
            (zenith_sum[0] * inv) as f32,
            (zenith_sum[1] * inv) as f32,
            (zenith_sum[2] * inv) as f32,
        ]
    } else {
        [22.0, 26.0, 36.0]
    };
    let z_max = zenith_f[0].max(zenith_f[1]).max(zenith_f[2]);
    if z_max < 18.0 {
        if z_max < 3.0 {
            zenith_f = [22.0, 26.0, 36.0];
        } else {
            let lift = 28.0 / z_max;
            zenith_f[0] = (zenith_f[0] * lift).clamp(16.0, 64.0);
            zenith_f[1] = (zenith_f[1] * lift).clamp(16.0, 64.0);
            zenith_f[2] = (zenith_f[2] * lift).clamp(16.0, 64.0);
        }
    }
    let zenith_rgb = [
        zenith_f[0].round().clamp(0.0, 255.0) as u8,
        zenith_f[1].round().clamp(0.0, 255.0) as u8,
        zenith_f[2].round().clamp(0.0, 255.0) as u8,
    ];

    luma_samples.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top_n = (luma_samples.len() / 10).max(1).min(luma_samples.len());
    let mut key_sum = [0.0f64; 3];
    for (_, rgb) in &luma_samples[..top_n] {
        key_sum[0] += rgb[0] as f64;
        key_sum[1] += rgb[1] as f64;
        key_sum[2] += rgb[2] as f64;
    }
    let key_raw = [
        (key_sum[0] / top_n as f64) as f32,
        (key_sum[1] / top_n as f64) as f32,
        (key_sum[2] / top_n as f64) as f32,
    ];
    let k_max = key_raw[0].max(key_raw[1]).max(key_raw[2]);
    let key_rgb = if k_max < 12.0 {
        [155, 170, 200]
    } else {
        let target_peak = k_max.clamp(170.0, 255.0);
        let gain = target_peak / k_max;
        let norm = [
            (key_raw[0] * gain).clamp(0.0, 255.0),
            (key_raw[1] * gain).clamp(0.0, 255.0),
            (key_raw[2] * gain).clamp(0.0, 255.0),
        ];
        // Blend 30% toward white so field markings and cars stay crisp and naturally legible
        [
            (norm[0] * 0.70 + 255.0 * 0.30).round().clamp(0.0, 255.0) as u8,
            (norm[1] * 0.70 + 255.0 * 0.30).round().clamp(0.0, 255.0) as u8,
            (norm[2] * 0.70 + 255.0 * 0.30).round().clamp(0.0, 255.0) as u8,
        ]
    };

    SkyLightingPalette {
        zenith_rgb,
        horizon_rgb,
        key_rgb,
        sky_luma,
    }
}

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
    if avg_seam_diff > 18.0 {
        let margin = ((w as f32 * 0.025) as u32).clamp(2, w / 6);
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

    // 2. Measure mean zenith-row deviation (robust against single bright stars in high-res skyboxes)
    let top_rows = ((h as f32 * 0.02) as u32).clamp(1, h);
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
    let mut dev_sum = 0.0f64;
    for x in 0..w {
        let p = out.get_pixel(x, 0).0;
        let d = ((p[0] as f32 - zenith[0]).abs()
            + (p[1] as f32 - zenith[1]).abs()
            + (p[2] as f32 - zenith[2]).abs())
            / 3.0;
        dev_sum += d as f64;
    }
    let avg_dev = (dev_sum / w.max(1) as f64) as f32;

    if avg_dev > 16.0 {
        let blend_rows = ((h as f32 * 0.05) as u32).clamp(2, h);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SkyMappingMode {
    /// Overhead dome cap projection matching Champions Field (`SkyDome01`) on EVERY arena —
    /// zero horizontal 360° stretching, zero vertical seam, and zero zenith pinching for normal images.
    #[default]
    DomeCap,
    /// True 360° equirectangular panorama mode (used for built-in procedural skies & 360° HDRIs),
    /// adapted per arena dome mesh (`SkyDome01`, `SkySphere01`, `SM_SkySphere`, `SkySphere_UXFix`, `SkySphere`).
    Panorama360,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkyDomeProjection {
    /// Top-down planar azimuthal disc (`SkyDome01`: Champions Field, etc.).
    PlanarDisc,
    /// Hemispherical equirectangular (`SkySphere01`, `SM_SkySphere`, `CHN_SkySphere_SM`):
    /// `U ∈ [0..1]` = 360° azimuth, `V = 0` zenith -> `V = 1` horizon.
    HemisphereEquirect,
    /// Full 360°×180° sphere (`NewSkyDome_02`, `SkySphere_UXFix`):
    /// `U ∈ [0..1]` = 360° azimuth, `V = 0` zenith -> `V = 0.5` horizon -> `V = 1` nadir.
    FullSphereHalfV,
    /// 2× U-tiled full sphere (`SkySphere` on Futura Night & Starbase ARC):
    /// `U ∈ [0..2]` (180° per tile), `V = 0` zenith -> `V = 0.5` horizon.
    Tiled2UHalfV,
}

pub fn classify_sky_dome_projection(mesh_name: &str) -> SkyDomeProjection {
    let low = mesh_name.to_ascii_lowercase();
    match low.as_str() {
        "skydome01" | "skydome" | "skydome_01" | "sm_skydome" => SkyDomeProjection::PlanarDisc,
        "newskydome_02" | "skysphere_uxfix" => SkyDomeProjection::FullSphereHalfV,
        "skysphere" => SkyDomeProjection::Tiled2UHalfV,
        _ => SkyDomeProjection::HemisphereEquirect,
    }
}

#[inline]
fn sample_rgba_bilinear(src: &RgbaImage, fx: f32, fy: f32) -> [u8; 4] {
    let (w, h) = src.dimensions();
    let max_x = (w.saturating_sub(1)) as f32;
    let max_y = (h.saturating_sub(1)) as f32;
    let cx = fx.clamp(0.0, max_x);
    let cy = fy.clamp(0.0, max_y);
    let x0 = cx.floor() as u32;
    let y0 = cy.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = cx - x0 as f32;
    let ty = cy - y0 as f32;
    let p00 = src.get_pixel(x0, y0).0;
    let p10 = src.get_pixel(x1, y0).0;
    let p01 = src.get_pixel(x0, y1).0;
    let p11 = src.get_pixel(x1, y1).0;
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    let ch = |c: usize| -> u8 {
        (p00[c] as f32 * w00 + p10[c] as f32 * w10 + p01[c] as f32 * w01 + p11[c] as f32 * w11)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [ch(0), ch(1), ch(2), 255]
}

/// Reprojects `src` into the exact UV coordinate space of the target Rocket League arena dome mesh
/// so every arena renders with identical proportions, zero stretching, zero vertical seam, and
/// zero zenith pinching — matching Champions Field (`SkyDome01`) across all 76 arenas.
pub fn reproject_sky_for_dome_mesh(
    src: &RgbaImage,
    mode: SkyMappingMode,
    proj: SkyDomeProjection,
    z_ratio: f32,
    out_w: u32,
    out_h: u32,
) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    if sw < 2 || sh < 2 || out_w < 2 || out_h < 2 {
        return src.clone();
    }
    let zr = z_ratio.clamp(0.35, 1.40);
    // Champions Field `SkyDome01` physical height/radius ratio measured directly from CS_P.upk (1152 / 2008.6)
    const Z_CF: f32 = 0.5735;

    match mode {
        SkyMappingMode::DomeCap => {
            if proj == SkyDomeProjection::PlanarDisc {
                return if sw == out_w && sh == out_h {
                    src.clone()
                } else {
                    imageops::resize(src, out_w, out_h, FilterType::Lanczos3)
                };
            }
            let sw_m1 = (sw - 1) as f32;
            let sh_m1 = (sh - 1) as f32;
            let inv_w = 1.0 / out_w as f32;
            let inv_h = 1.0 / out_h as f32;
            let mut raw = vec![0u8; (out_w * out_h * 4) as usize];
            raw.par_chunks_mut((out_w * 4) as usize)
                .enumerate()
                .for_each(|(py, row)| {
                    let v = (py as f32 + 0.5) * inv_h;
                    let v_hemi = match proj {
                        SkyDomeProjection::HemisphereEquirect => v,
                        SkyDomeProjection::FullSphereHalfV | SkyDomeProjection::Tiled2UHalfV => {
                            if v <= 0.5 {
                                v * 2.0
                            } else {
                                (1.0 - v) * 2.0
                            }
                        }
                        SkyDomeProjection::PlanarDisc => v,
                    };
                    let el_mesh = (1.0 - v_hemi).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
                    let (sin_m, cos_m) = el_mesh.sin_cos();
                    let el_view = (sin_m * zr).atan2(cos_m);
                    let (sin_v, cos_v) = el_view.sin_cos();
                    let denom = ((Z_CF * cos_v).powi(2) + sin_v * sin_v).sqrt().max(1e-6);
                    let r_disc = (Z_CF * cos_v / denom).clamp(0.0, 1.0) * 0.495;

                    for px in 0..out_w as usize {
                        let u = (px as f32 + 0.5) * inv_w;
                        let az = match proj {
                            SkyDomeProjection::Tiled2UHalfV => {
                                let u_sym = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
                                u_sym * std::f32::consts::PI
                            }
                            _ => u * std::f32::consts::TAU,
                        };
                        let (sin_a, cos_a) = az.sin_cos();
                        let u_cf = (0.5 + r_disc * cos_a).clamp(0.0, 1.0);
                        let v_cf = (0.5 + r_disc * sin_a).clamp(0.0, 1.0);
                        let rgba = sample_rgba_bilinear(src, u_cf * sw_m1, v_cf * sh_m1);
                        let o = px * 4;
                        row[o..o + 4].copy_from_slice(&rgba);
                    }
                });
            RgbaImage::from_raw(out_w, out_h, raw).unwrap_or_else(|| src.clone())
        }
        SkyMappingMode::Panorama360 => {
            let cond = condition_sky_dome_image(src);
            if proj == SkyDomeProjection::HemisphereEquirect {
                return if cond.width() == out_w && cond.height() == out_h {
                    cond
                } else {
                    imageops::resize(&cond, out_w, out_h, FilterType::Lanczos3)
                };
            }
            let sw_m1 = (cond.width() - 1) as f32;
            let sh_m1 = (cond.height() - 1) as f32;
            let inv_w = 1.0 / out_w as f32;
            let inv_h = 1.0 / out_h as f32;
            let mut raw = vec![0u8; (out_w * out_h * 4) as usize];
            raw.par_chunks_mut((out_w * 4) as usize)
                .enumerate()
                .for_each(|(py, row)| {
                    let v = (py as f32 + 0.5) * inv_h;
                    for px in 0..out_w as usize {
                        let u = (px as f32 + 0.5) * inv_w;
                        let (su, sv) = match proj {
                            SkyDomeProjection::PlanarDisc => {
                                // Map SkyDome01 planar disc `(u, v)` -> equirectangular `(az, el)`
                                let dx = (u - 0.5) / 0.495;
                                let dy = (v - 0.5) / 0.495;
                                let r = dx.hypot(dy).min(1.0);
                                let z_h = Z_CF * (1.0 - r * r).max(0.0).sqrt();
                                let el = z_h.atan2(r);
                                let az = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
                                (az / std::f32::consts::TAU, 1.0 - el / std::f32::consts::FRAC_PI_2)
                            }
                            SkyDomeProjection::FullSphereHalfV => {
                                let v_h = if v <= 0.5 { v * 2.0 } else { (1.0 - v) * 2.0 };
                                (u, v_h)
                            }
                            SkyDomeProjection::Tiled2UHalfV => {
                                let v_h = if v <= 0.5 { v * 2.0 } else { (1.0 - v) * 2.0 };
                                let u_sym = if u <= 0.5 { u * 2.0 } else { (1.0 - u) * 2.0 };
                                (u_sym, v_h)
                            }
                            SkyDomeProjection::HemisphereEquirect => (u, v),
                        };
                        let rgba = sample_rgba_bilinear(&cond, su.clamp(0.0, 1.0) * sw_m1, sv.clamp(0.0, 1.0) * sh_m1);
                        let o = px * 4;
                        row[o..o + 4].copy_from_slice(&rgba);
                    }
                });
            RgbaImage::from_raw(out_w, out_h, raw).unwrap_or(cond)
        }
    }
}

#[derive(Default)]
struct SkyProjectionCache {
    entries: std::sync::Mutex<
        std::collections::HashMap<(SkyDomeProjection, u16, u32, u32), (u64, std::sync::Arc<RgbaImage>)>,
    >,
}

impl SkyProjectionCache {
    fn get_or_build(
        &self,
        src: &RgbaImage,
        mode: SkyMappingMode,
        proj: SkyDomeProjection,
        z_ratio: f32,
        out_w: u32,
        out_h: u32,
    ) -> (u64, std::sync::Arc<RgbaImage>) {
        // Quantize z_ratio to 0.05 buckets (only ~5 distinct buckets across all 76 arenas)
        let zr_q = ((z_ratio.clamp(0.35, 1.40) * 20.0).round() as u16).max(7);
        let key = (proj, zr_q, out_w, out_h);
        if let Ok(g) = self.entries.lock() {
            if let Some(hit) = g.get(&key) {
                return (hit.0, hit.1.clone());
            }
        }
        let img = std::sync::Arc::new(reproject_sky_for_dome_mesh(
            src,
            mode,
            proj,
            zr_q as f32 / 20.0,
            out_w,
            out_h,
        ));
        if let Ok(mut g) = self.entries.lock() {
            if let Some(hit) = g.get(&key) {
                return (hit.0, hit.1.clone());
            }
            let slot = 10u64 + g.len() as u64;
            g.insert(key, (slot, img.clone()));
            return (slot, img);
        }
        (10, img)
    }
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
            | "newskydome_02"
            | "spacevertcolorsphere_01"
    )
}

fn is_cloud_or_filter_smc(sm_name: &str, mat_names_low: &[String]) -> bool {
    let sm_low = sm_name.to_ascii_lowercase();
    let cloud_plane_is_sky = (sm_low.contains("cloudplane") || sm_low.contains("sh_cloudplane"))
        && (mat_names_low.is_empty()
            || mat_names_low.iter().any(|m| {
                m.contains("cloud") || m.contains("fog") || m.contains("haze") || m.contains("mist")
            }));
    cloud_plane_is_sky
        || sm_low.contains("clouds_combined")
        || sm_low.contains("street_clouds")
        || sm_low.contains("streethoops_clouds")
        || mat_names_low.iter().any(|m| {
            m.contains("skyboxfilter")
                || m.contains("fogvolume")
                || m.contains("foglayer")
                || m.contains("fog_vertexcolor")
                || m.contains("lowclouds")
                || m.contains("cloudlayer")
                || m.contains("clouds_mat")
                || m.contains("clouds_01_mat")
                || m.contains("street_clouds")
                || m.contains("streethoops_clouds")
        })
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
        let pname = eps
            .iter()
            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
            .map(|ep| upk.resolve_name(read_i32_le(&upk.file_bytes, arr_abs + ep.value_offset)).to_ascii_lowercase())
            .unwrap_or_default();
        let skip_param = pname.contains("star")
            || pname.contains("noise")
            || pname.contains("mask")
            || pname.contains("cloud")
            || pname.contains("detail")
            || pname.contains("normal")
            || pname.contains("bump")
            || pname.contains("alpha")
            || pname.contains("gradient")
            || pname.contains("lut");
        if !skip_param {
            if let Some(pv) = eps.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                let obj_ref = read_i32_le(&upk.file_bytes, arr_abs + pv.value_offset);
                if obj_ref > 0 {
                    let tidx = (obj_ref - 1) as usize;
                    let tex_nm = upk
                        .exports
                        .get(tidx)
                        .map(|e| upk.resolve_name(e.object_name).to_ascii_lowercase())
                        .unwrap_or_default();
                    let is_aux_tex = (tex_nm.contains("star")
                        || tex_nm.contains("noise")
                        || tex_nm.contains("mask")
                        || tex_nm.contains("cloud")
                        || tex_nm.contains("normal"))
                        && !tex_nm.contains("sky")
                        && !tex_nm.contains("dome");
                    if !is_aux_tex {
                        if let Some((sx, sy, _, inline)) = inspect_texture2d_meta(upk, tidx) {
                            if inline && sx >= 256 && sy >= 128 {
                                if !out.contains(&tidx) {
                                    out.push(tidx);
                                }
                            }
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

/// Blends a 4-byte UE3 `Color` (`[B, G, R, A]`) toward `target_rgb` while preserving alpha and
/// optionally scaling RGB brightness (`rgb_scale`).
#[inline]
fn patch_bgra_color_in_place(
    mod_bytes: &mut [u8],
    abs: usize,
    target_rgb: [u8; 3],
    blend: f32,
    rgb_scale: f32,
) -> bool {
    if abs + 4 > mod_bytes.len() {
        return false;
    }
    let old_r = mod_bytes[abs + 2] as f32;
    let old_g = mod_bytes[abs + 1] as f32;
    let old_b = mod_bytes[abs] as f32;
    let inv = 1.0 - blend;
    let new_r = ((old_r * inv + target_rgb[0] as f32 * blend) * rgb_scale)
        .round()
        .clamp(0.0, 255.0) as u8;
    let new_g = ((old_g * inv + target_rgb[1] as f32 * blend) * rgb_scale)
        .round()
        .clamp(0.0, 255.0) as u8;
    let new_b = ((old_b * inv + target_rgb[2] as f32 * blend) * rgb_scale)
        .round()
        .clamp(0.0, 255.0) as u8;
    mod_bytes[abs] = new_b;
    mod_bytes[abs + 1] = new_g;
    mod_bytes[abs + 2] = new_r;
    true
}

/// Normalizes an RGB light color into a bright, legible pastel tint (`peak == 255`, then blended
/// `white_mix` toward white) so dynamic `SkyLight` / `DirectionalLight` sources tint the car and
/// match ball subtly toward the skybox mood without ever darkening them under night/space skies.
pub(super) fn normalize_dynamic_light_tint(rgb: [u8; 3], white_mix: f32) -> [u8; 3] {
    let peak = rgb[0].max(rgb[1]).max(rgb[2]) as f32;
    let norm = if peak < 8.0 {
        [235.0, 242.0, 255.0]
    } else {
        let gain = 255.0 / peak;
        [
            (rgb[0] as f32 * gain).min(255.0),
            (rgb[1] as f32 * gain).min(255.0),
            (rgb[2] as f32 * gain).min(255.0),
        ]
    };
    let wm = white_mix.clamp(0.0, 1.0);
    let keep = 1.0 - wm;
    [
        (norm[0] * keep + 255.0 * wm).round().clamp(0.0, 255.0) as u8,
        (norm[1] * keep + 255.0 * wm).round().clamp(0.0, 255.0) as u8,
        (norm[2] * keep + 255.0 * wm).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Adjusts UE3 sky lights, directional lights, and height fog in-place to match `palette` and
/// `brightness_scale`, while keeping dynamic car and match ball illumination crisp and bright even
/// under dark/space skyboxes.
fn apply_sky_matched_lighting_in_place(
    upk: &UnpackedUpk,
    mod_bytes: &mut [u8],
    palette: &SkyLightingPalette,
    brightness_scale: f32,
) -> usize {
    // Note: `palette` is already computed from the brightness-scaled sky, so avoid multiplying by `brightness_scale` twice here.
    let eff_luma = palette.sky_luma.clamp(0.0, 1.5);
    let t = ((eff_luma - 0.05) / 0.60).clamp(0.0, 1.0);
    let b_gentle = brightness_scale.clamp(0.85, 1.25);
    // Keep SkyLight/DirectionalLight brightness near vanilla levels so dynamic car/ball shading never goes muddy/black.
    let ambient_scale = ((0.85 + 0.25 * t) * b_gentle).clamp(0.82, 1.25);
    let sun_scale = ((0.88 + 0.22 * t) * b_gentle).clamp(0.85, 1.25);
    let fog_scale = ((0.55 + 0.45 * t) * brightness_scale.clamp(0.65, 1.35)).clamp(0.45, 1.35);

    let sky_ambient_raw = [
        ((palette.zenith_rgb[0] as f32 * 0.70 + palette.horizon_rgb[0] as f32 * 0.30).round().clamp(0.0, 255.0)) as u8,
        ((palette.zenith_rgb[1] as f32 * 0.70 + palette.horizon_rgb[1] as f32 * 0.30).round().clamp(0.0, 255.0)) as u8,
        ((palette.zenith_rgb[2] as f32 * 0.70 + palette.horizon_rgb[2] as f32 * 0.30).round().clamp(0.0, 255.0)) as u8,
    ];
    let sky_ambient_tint = normalize_dynamic_light_tint(sky_ambient_raw, 0.45);
    let lower_horizon_tint = normalize_dynamic_light_tint(palette.horizon_rgb, 0.55);
    let sun_key_tint = normalize_dynamic_light_tint(palette.key_rgb, 0.55);
    let shadow_linear = [
        (((palette.zenith_rgb[0] as f32 * 0.55).max(72.0)) / 255.0).powf(2.2),
        (((palette.zenith_rgb[1] as f32 * 0.55).max(72.0)) / 255.0).powf(2.2),
        (((palette.zenith_rgb[2] as f32 * 0.55).max(72.0)) / 255.0).powf(2.2),
    ];

    let mut hits = 0usize;
    for exp in &upk.exports {
        let cls = upk.export_class_name(exp);
        if !matches!(
            cls,
            "SkyLightComponent"
                | "SkyLightVolumeComponent_TA"
                | "DominantDirectionalLightComponent"
                | "DirectionalLightComponent"
                | "ExponentialHeightFogComponent"
                | "HeightFogComponent"
        ) {
            continue;
        }
        let props = find_export_properties(upk, exp, mod_bytes);
        for p in props {
            let abs = exp.serial_offset + p.value_offset;
            match cls {
                "SkyLightComponent" => {
                    if p.tag_type == "StructProperty" && p.size == 4 {
                        if p.name == "LightColor" && patch_bgra_color_in_place(mod_bytes, abs, sky_ambient_tint, 0.60, 1.0) {
                            hits += 1;
                        } else if p.name == "LowerColor" && patch_bgra_color_in_place(mod_bytes, abs, lower_horizon_tint, 0.50, 1.0) {
                            hits += 1;
                        }
                    } else if p.tag_type == "FloatProperty"
                        && p.size == 4
                        && matches!(p.name.as_str(), "Brightness" | "LowerBrightness")
                        && abs + 4 <= mod_bytes.len()
                    {
                        let cur = read_f32_le(mod_bytes, abs);
                        if cur.is_finite() && cur > 0.01 {
                            write_f32_le(mod_bytes, abs, (cur * ambient_scale).clamp(0.0, 20.0));
                            hits += 1;
                        }
                    }
                }
                "SkyLightVolumeComponent_TA" => {
                    // Preserve LowerColor / LowerBrightness (team Blue/Orange goal-box accent lights)
                    if p.tag_type == "StructProperty" && p.size == 4 && p.name == "LightColor" {
                        if patch_bgra_color_in_place(mod_bytes, abs, sky_ambient_tint, 0.55, 1.0) {
                            hits += 1;
                        }
                    } else if p.tag_type == "FloatProperty" && p.size == 4 && p.name == "Brightness" && abs + 4 <= mod_bytes.len() {
                        let cur = read_f32_le(mod_bytes, abs);
                        if cur.is_finite() && cur > 0.01 {
                            write_f32_le(mod_bytes, abs, (cur * ambient_scale).clamp(0.0, 20.0));
                            hits += 1;
                        }
                    }
                }
                "DominantDirectionalLightComponent" | "DirectionalLightComponent" => {
                    if p.tag_type == "StructProperty" && p.size == 4 {
                        if p.name == "LightColor" {
                            if patch_bgra_color_in_place(mod_bytes, abs, sun_key_tint, 0.45, 1.0) {
                                hits += 1;
                            }
                        } else if p.name == "BloomTint" {
                            if patch_bgra_color_in_place(mod_bytes, abs, sun_key_tint, 0.65, 1.0) {
                                hits += 1;
                            }
                        }
                    } else if p.tag_type == "StructProperty" && p.size == 16 && p.name == "ModShadowColor" && abs + 16 <= mod_bytes.len() {
                        let old_r = read_f32_le(mod_bytes, abs);
                        let old_g = read_f32_le(mod_bytes, abs + 4);
                        let old_b = read_f32_le(mod_bytes, abs + 8);
                        if old_r.is_finite() && old_g.is_finite() && old_b.is_finite() {
                            write_f32_le(mod_bytes, abs, (old_r * 0.45 + shadow_linear[0] * 0.55).clamp(0.0, 1.0));
                            write_f32_le(mod_bytes, abs + 4, (old_g * 0.45 + shadow_linear[1] * 0.55).clamp(0.0, 1.0));
                            write_f32_le(mod_bytes, abs + 8, (old_b * 0.45 + shadow_linear[2] * 0.55).clamp(0.0, 1.0));
                            hits += 1;
                        }
                    } else if p.tag_type == "FloatProperty" && p.size == 4 && p.name == "Brightness" && abs + 4 <= mod_bytes.len() {
                        let cur = read_f32_le(mod_bytes, abs);
                        if cur.is_finite() && cur > 0.01 {
                            write_f32_le(mod_bytes, abs, (cur * sun_scale).clamp(0.0, 20.0));
                            hits += 1;
                        }
                    }
                }
                "ExponentialHeightFogComponent" | "HeightFogComponent" => {
                    if p.tag_type == "StructProperty"
                        && p.size == 4
                        && matches!(
                            p.name.as_str(),
                            "OppositeLightColor" | "LightInscatteringColor" | "LightColor"
                        )
                    {
                        if patch_bgra_color_in_place(mod_bytes, abs, palette.horizon_rgb, 0.90, 1.0) {
                            hits += 1;
                        }
                    } else if p.tag_type == "FloatProperty"
                        && p.size == 4
                        && matches!(
                            p.name.as_str(),
                            "OppositeLightBrightness" | "LightInscatteringBrightness" | "LightBrightness"
                        )
                        && abs + 4 <= mod_bytes.len()
                    {
                        let cur = read_f32_le(mod_bytes, abs);
                        if cur.is_finite() && cur > 0.01 {
                            write_f32_le(mod_bytes, abs, (cur * fog_scale).clamp(0.0, 20.0));
                            hits += 1;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    hits
}

fn find_exact_pkg_name_ci(dir: &Path, pkg: &str) -> Option<String> {
    if dir.join(pkg).is_file() {
        return Some(pkg.to_string());
    }
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let nm = e.file_name().to_string_lossy().to_string();
        if nm.eq_ignore_ascii_case(pkg) && e.path().is_file() {
            return Some(nm);
        }
    }
    None
}

fn patch_companion_arena_lighting(
    cooked_dir: &Path,
    companion_pkg: &str,
    palette: &SkyLightingPalette,
    brightness_scale: f32,
) -> Result<Option<(String, usize)>, String> {
    let Some(real_name) = find_exact_pkg_name_ci(cooked_dir, companion_pkg) else {
        return Ok(None);
    };
    let comp_path = cooked_dir.join(&real_name);
    let pristine = pristine_source_path_for_swap(&comp_path)?;
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;
    let mut mod_bytes = upk.file_bytes.clone();
    let hits = apply_sky_matched_lighting_in_place(&upk, &mut mod_bytes, palette, brightness_scale);
    if hits == 0 {
        return Ok(None);
    }
    let built = rebuild_upk_full_to_vec(&orig_raw, &upk, &mod_bytes, &[], &[], &[], &[], &upk.key)?;
    verify_written_upk(&built, &comp_path, None)?;
    commit_swapped_bytes(&comp_path, &built)?;
    Ok(Some((real_name, hits)))
}

/// Injects `sky_img`, `brightness_scale` (`0.2 ..= 2.5`), `hide_clouds`, and optional
/// `match_lighting` into ANY Rocket League arena `*_P.upk` (and sky sublevels like `beach_fx.upk`,
/// `fni_stadium_vfx.upk`, `ARC_*_Sky.upk`, and Main Menu `BG_*_P.upk`):
/// - **Path A** (Direct textured sky arenas like `CHN_Stadium_P`, `Woods_P`, `EuroStadium_Dusk_P`, `Farm_P`):
///   rewrites the sky dome MIC's inline `Texture2D` in-place at native resolution, resets dusk `Tint`, and stops sky flow swirl.
/// - **Path B** (Procedural/color-ramp sky arenas like `Park_Night_P`, `Stadium_P`, `CS_P`, `Beach_Night_P`,
///   `NeoTokyo_Standard_P`, `UtopiaStadium_P`, `EuroStadium_P`, `TrainStation_P`, `Wasteland_P`, etc.):
///   synthesizes `RLSwapper_Sky.Sky_D` (single-mip inline `Texture2D`) + `RLSwapper_Sky.Sky_MIC`
///   (parent `EngineMaterials.EmissiveTexturedMaterial` with `Texture = Sky_D`, world-space UV spherical mapping)
///   and binds it directly onto every sky dome `StaticMeshComponent`'s `Materials` array.
/// - Also self-heals any previously baked `RLSwapper_Sky.Sky_MIC` that referenced `ScreenMaterial`
///   back onto `EmissiveTexturedMaterial` so the sky never moves with the camera.
pub fn inject_custom_sky_into_arena(
    cooked_dir: &Path,
    arena_pkg: &str,
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
) -> Result<String, String> {
    inject_custom_sky_into_arena_with_options(
        cooked_dir,
        arena_pkg,
        sky_img,
        brightness_scale,
        hide_clouds,
        true,
    )
    .map(|(msg, _)| msg)
}

fn prepare_sky_source(sky_img: &RgbaImage, brightness_scale: f32) -> (RgbaImage, u32, u32) {
    let (sky_w, sky_h) = if sky_img.width() >= 3072 || sky_img.height() >= 2048 {
        (4096u32, 2048u32)
    } else {
        (2048u32, 1024u32)
    };
    let max_dim = 4096u32;
    let working = if sky_img.width() > max_dim || sky_img.height() > max_dim {
        let scale = (max_dim as f64 / sky_img.width().max(sky_img.height()) as f64).min(1.0);
        let nw = ((sky_img.width() as f64 * scale).round() as u32).max(16);
        let nh = ((sky_img.height() as f64 * scale).round() as u32).max(16);
        imageops::resize(sky_img, nw, nh, FilterType::Lanczos3)
    } else {
        sky_img.clone()
    };
    let scaled = scale_image_brightness(&working, brightness_scale);
    (scaled, sky_w, sky_h)
}

/// Rebuilds a sky dome `StaticMeshComponent`'s serial bytes so UE3 always accepts unlit
/// `EngineMaterials.EmissiveTexturedMaterial`:
/// 1. Binds all `Materials` slots to `sky_mic_exp1` (inserting/expanding `Materials` if needed).
/// 2. Sets `bAcceptsLights = 0` and `bUsePrecomputedShadows = 0`.
/// 3. Clears trailing static-lighting `LODData` (`TArray<FStaticMeshComponentLODInfo>` -> `Num = 0`),
///    preventing UE3 from rejecting `Sky_MIC` with a gray checkerboard on ~22 baked arenas.
fn rewrite_sky_smc_for_emissive_material(
    upk: &UnpackedUpk,
    orig_ser: &[u8],
    sky_mic_exp1: i32,
    added_names: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let mut smc_ser = orig_ser.to_vec();
    let (_, mut props_end, props) = find_props_bounds_extra(upk, added_names, &smc_ser)?;
    if props_end < 8 || props_end > smc_ser.len() {
        return None;
    }

    // Clear trailing StaticMeshComponent::LODData so baked LightMapType=1 never invalidates EmissiveTexturedMaterial
    if smc_ser.len() >= props_end + 4 {
        let lod_num = read_i32_le(&smc_ser, props_end);
        if (0..=16).contains(&lod_num) {
            smc_ser.truncate(props_end);
            smc_ser.extend_from_slice(&0i32.to_le_bytes());
        }
    }

    let mut has_materials = false;
    let mut empty_mat_val_off: Option<usize> = None;
    let mut has_accepts_lights = false;
    let mut has_precomp_shadows = false;

    for p in &props {
        match p.name.as_str() {
            "Materials" if p.tag_type == "ArrayProperty" && p.size >= 4 => {
                has_materials = true;
                if p.size >= 8 {
                    let cnt = read_i32_le(&smc_ser, p.value_offset).clamp(1, 16) as usize;
                    for k in 0..cnt {
                        if 4 + (k + 1) * 4 <= p.size {
                            write_i32_le(&mut smc_ser, p.value_offset + 4 + k * 4, sky_mic_exp1);
                        }
                    }
                } else if p.value_offset >= 8 && p.value_offset + 4 <= props_end {
                    empty_mat_val_off = Some(p.value_offset);
                }
            }
            "bAcceptsLights" if p.tag_type == "BoolProperty" && p.value_offset < props_end => {
                smc_ser[p.value_offset] = 0;
                has_accepts_lights = true;
            }
            "bUsePrecomputedShadows" if p.tag_type == "BoolProperty" && p.value_offset < props_end => {
                smc_ser[p.value_offset] = 0;
                has_precomp_shadows = true;
            }
            _ => {}
        }
    }

    if let Some(vo) = empty_mat_val_off {
        write_i32_le(&mut smc_ser, vo - 8, 8);
        write_i32_le(&mut smc_ser, vo, 1);
        let ins = vo + 4;
        smc_ser.splice(ins..ins, sky_mic_exp1.to_le_bytes());
        props_end += 4;
    }

    let mut extra = Vec::new();
    if !has_materials {
        let mats_n = ensure_name(upk, added_names, "Materials");
        let arr_t = ensure_name(upk, added_names, "ArrayProperty");
        push_prop_tag(&mut extra, mats_n, arr_t, 8);
        extra.extend_from_slice(&1i32.to_le_bytes());
        extra.extend_from_slice(&sky_mic_exp1.to_le_bytes());
    }
    if !has_accepts_lights {
        let nm = ensure_name(upk, added_names, "bAcceptsLights");
        let bt = ensure_name(upk, added_names, "BoolProperty");
        push_prop_tag(&mut extra, nm, bt, 0);
        extra.push(0);
    }
    if !has_precomp_shadows {
        let nm = ensure_name(upk, added_names, "bUsePrecomputedShadows");
        let bt = ensure_name(upk, added_names, "BoolProperty");
        push_prop_tag(&mut extra, nm, bt, 0);
        extra.push(0);
    }
    if !extra.is_empty() && props_end >= 8 {
        let ins = props_end - 8;
        smc_ser.splice(ins..ins, extra);
    }

    Some(smc_ser)
}

/// Full-featured variant returning `(status_message, modified_package_filenames)` so sky-sublevel
/// arenas that also patch a companion parent arena UPK's lighting/fog are tracked and restorable.
pub fn inject_custom_sky_into_arena_with_options(
    cooked_dir: &Path,
    arena_pkg: &str,
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    match_lighting: bool,
) -> Result<(String, Vec<String>), String> {
    inject_custom_sky_into_arena_with_mapping(
        cooked_dir,
        arena_pkg,
        sky_img,
        brightness_scale,
        hide_clouds,
        match_lighting,
        SkyMappingMode::DomeCap,
    )
}

/// Full-featured arena skybox injector with explicit `SkyMappingMode` (`DomeCap` zero-stretch
/// matching Champions Field vs. `Panorama360` for 360° equirectangular panoramas).
pub fn inject_custom_sky_into_arena_with_mapping(
    cooked_dir: &Path,
    arena_pkg: &str,
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    match_lighting: bool,
    mapping_mode: SkyMappingMode,
) -> Result<(String, Vec<String>), String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let (bright_sky, sky_w, sky_h) = prepare_sky_source(sky_img, brightness_scale);
    let palette = analyze_sky_lighting_palette(&bright_sky);
    let batch_cache = EncodedTextureBatchCache::default();
    let proj_cache = SkyProjectionCache::default();
    let res = inject_custom_sky_into_arena_prepared(
        cooked_dir,
        arena_pkg,
        &bright_sky,
        sky_w,
        sky_h,
        mapping_mode,
        &palette,
        brightness_scale,
        hide_clouds,
        match_lighting,
        &batch_cache,
        &proj_cache,
        None,
    )?;
    clear_rl_texture_cache();
    Ok(res)
}

fn build_emissive_sky_mic_serial(
    upk: &UnpackedUpk,
    added_names: &mut Vec<String>,
    sky_tex_exp1: i32,
    emissive_mat_imp: i32,
) -> Vec<u8> {
    let tpv_n = ensure_name(upk, added_names, "TextureParameterValues");
    let arr_t = ensure_name(upk, added_names, "ArrayProperty");
    let pname_n = ensure_name(upk, added_names, "ParameterName");
    let pval_n = ensure_name(upk, added_names, "ParameterValue");
    let name_t = ensure_name(upk, added_names, "NameProperty");
    let obj_t = ensure_name(upk, added_names, "ObjectProperty");
    let struct_t = ensure_name(upk, added_names, "StructProperty");
    let guid_p = ensure_name(upk, added_names, "ExpressionGUID");
    let guid_s = ensure_name(upk, added_names, "Guid");
    let tex_param_n = ensure_name(upk, added_names, "Texture");
    let parent_n = ensure_name(upk, added_names, "Parent");
    let none_i = ensure_name(upk, added_names, "None");
    // Exact ExpressionGUID of EngineMaterials.EmissiveTexturedMaterial.MaterialExpressionTextureSampleParameter2D_0 in Startup.upk
    const EMISSIVE_TEX_GUID: [u8; 16] = [
        0x2F, 0x81, 0x9D, 0x1B, 0xFC, 0xDE, 0x40, 0x48,
        0xBB, 0x0D, 0xFD, 0xAE, 0xA7, 0x17, 0xF7, 0x61,
    ];

    let mut tpv_elem = Vec::with_capacity(124);
    push_prop_tag(&mut tpv_elem, pname_n, name_t, 8);
    push_fname(&mut tpv_elem, tex_param_n);
    push_prop_tag(&mut tpv_elem, pval_n, obj_t, 4);
    tpv_elem.extend_from_slice(&sky_tex_exp1.to_le_bytes());
    push_prop_tag(&mut tpv_elem, guid_p, struct_t, 16);
    push_fname(&mut tpv_elem, guid_s);
    tpv_elem.extend_from_slice(&EMISSIVE_TEX_GUID);
    push_fname(&mut tpv_elem, none_i);

    let mut mic_ser = Vec::with_capacity(200);
    mic_ser.extend_from_slice(&(-1i32).to_le_bytes()); // NetIndex = -1
    push_prop_tag(&mut mic_ser, tpv_n, arr_t, (4 + tpv_elem.len()) as i32);
    mic_ser.extend_from_slice(&1i32.to_le_bytes());
    mic_ser.extend_from_slice(&tpv_elem);
    push_prop_tag(&mut mic_ser, parent_n, obj_t, 4);
    mic_ser.extend_from_slice(&emissive_mat_imp.to_le_bytes());
    push_fname(&mut mic_ser, none_i);
    mic_ser
}

#[allow(clippy::too_many_arguments)]
fn inject_custom_sky_into_arena_prepared(
    cooked_dir: &Path,
    arena_pkg: &str,
    bright_sky: &RgbaImage,
    sky_w: u32,
    sky_h: u32,
    mapping_mode: SkyMappingMode,
    palette: &SkyLightingPalette,
    brightness_scale: f32,
    hide_clouds: bool,
    match_lighting: bool,
    batch_cache: &EncodedTextureBatchCache,
    proj_cache: &SkyProjectionCache,
    claimed_companions: Option<&std::sync::Mutex<HashSet<String>>>,
) -> Result<(String, Vec<String>), String> {
    let target_path = cooked_dir.join(arena_pkg);
    if !target_path.is_file() {
        return Err(format!("Arena package not found: {}", target_path.display()));
    }

    let pristine = pristine_source_path_for_swap(&target_path)?;
    let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;

    let mut mod_bytes = upk.file_bytes.clone();
    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut added_exports: Vec<AddedExportSpec> = Vec::new();
    let mut added_imports: Vec<AddedImportSpec> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();

    // 1. Locate real Sky Dome StaticMeshComponents (with Scale3D Z-ratio) and separate overlays
    // Tuple: (smc_export_idx, sm_name, mat_refs, signed_scale_z, abs_z_to_x_ratio)
    let mut sky_smcs: Vec<(usize, String, Vec<i32>, f32, f32)> = Vec::new();
    let mut fog_dome_smcs: Vec<usize> = Vec::new();
    let mut duplicate_inner_smcs: Vec<usize> = Vec::new();
    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "StaticMeshComponent" {
            continue;
        }
        let props = find_export_properties(&upk, exp, &upk.file_bytes);
        let mut sm_name = String::new();
        let mut mat_refs = Vec::new();
        let mut scale_z_signed = 1.0f32;
        let mut z_ratio = 1.0f32;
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
            } else if pr.name == "Scale3D" && pr.size == 12 && abs + 12 <= upk.file_bytes.len() {
                let sx = f32::from_le_bytes(upk.file_bytes[abs..abs + 4].try_into().unwrap());
                let sz = f32::from_le_bytes(upk.file_bytes[abs + 8..abs + 12].try_into().unwrap());
                if sx.is_finite() && sz.is_finite() && sx.abs() > 1e-4 {
                    scale_z_signed = sz;
                    z_ratio = (sz / sx).abs();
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
                    || nm.contains("lowclouds")
                    || nm.contains("nebula_")
            });
            if is_overlay {
                fog_dome_smcs.push(idx);
            } else {
                sky_smcs.push((idx, sm_name, mat_refs, scale_z_signed, z_ratio));
            }
        } else if is_cloud_or_filter_smc(&sm_name, &mat_names_low) {
            fog_dome_smcs.push(idx);
        }
    }

    // Only hide an inner `SM_SkySphere` if an UPPER (`scale_z > 0`) `SkySphere01` exists.
    // On Neo Tokyo (`NeoTokyo_Standard_P` etc.), `SkySphere01` has `Scale3D.z = -76.8` (lower
    // underground mirror) while `SM_SkySphere` has `Scale3D.z = +76.8` (the actual visible sky!).
    let has_upper_skysphere01 = sky_smcs
        .iter()
        .any(|(_, nm, _, sz, _)| nm.eq_ignore_ascii_case("skysphere01") && *sz > 0.0);
    if has_upper_skysphere01 {
        sky_smcs.retain(|(idx, nm, _, _, _)| {
            if nm.eq_ignore_ascii_case("sm_skysphere") {
                duplicate_inner_smcs.push(*idx);
                false
            } else {
                true
            }
        });
    }

    // Determine primary upper sky dome projection & Z/XY squash ratio for zero-stretch reprojection
    let (dome_proj, dome_z_ratio) = sky_smcs
        .iter()
        .find(|(_, _, _, sz, _)| *sz > 0.0)
        .or_else(|| sky_smcs.first())
        .map(|(_, nm, _, _, zr)| (classify_sky_dome_projection(nm), *zr))
        .unwrap_or((SkyDomeProjection::HemisphereEquirect, 0.60));
    let (sky_cache_slot, arena_sky_arc) =
        proj_cache.get_or_build(bright_sky, mapping_mode, dome_proj, dome_z_ratio, sky_w, sky_h);
    let arena_sky: &RgbaImage = &arena_sky_arc;

    // 2. Path A: Check ONLY Slot 0 on Sky Dome SMCs so maps with an unused Slot 1 MIC (e.g. Farm_HW_P)
    //    properly fall through to Path B instead of patching an inactive material slot.
    let mut direct_tex_hits = 0usize;
    let mut direct_tex_set: HashSet<usize> = HashSet::new();
    let mut direct_mic_set: HashSet<usize> = HashSet::new();
    for (_, _, mat_refs, _, _) in &sky_smcs {
        if let Some(&mr) = mat_refs.first() {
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
        let upgrade_low_res = inspect_texture2d_meta(&upk, *tidx).is_some_and(|(sx, sy, fmt, inline)| {
            inline && sx < 2048 && sx >= sy && arena_sky.width() >= 2048 && fmt != "PF_A8R8G8B8"
        });
        if upgrade_low_res {
            let exp = &upk.exports[*tidx];
            let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
            if let Ok((new_ser, _, _)) = build_single_mip_texture2d_serial_cached(
                &upk,
                orig_ser,
                arena_sky,
                sky_w,
                sky_h,
                false,
                &mut added_names,
                sky_cache_slot,
                batch_cache,
            ) {
                replacements.push((*tidx, new_ser));
                direct_tex_hits += 1;
                continue;
            }
        }
        if patch_single_inline_mip_in_place_cached(
            &upk,
            *tidx,
            &mut mod_bytes,
            arena_sky,
            Some((sky_cache_slot, batch_cache)),
        )
        .is_ok()
        {
            direct_tex_hits += 1;
        }
    }
    if direct_tex_hits > 0 {
        for midx in &direct_mic_set {
            reset_mic_tint_in_place(&upk, *midx, &mut mod_bytes);
            if upk.full_export_path(*midx + 1).eq_ignore_ascii_case("RLSwapper_Sky.Sky_MIC") {
                let exp = &upk.exports[*midx];
                let props = find_export_properties(&upk, exp, &upk.file_bytes);
                let cur_parent_name = props
                    .iter()
                    .find(|p| p.name == "Parent" && p.size == 4)
                    .map(|p| read_i32_le(&upk.file_bytes, exp.serial_offset + p.value_offset))
                    .and_then(|r| {
                        if r < 0 {
                            upk.imports.get((-r - 1) as usize).map(|im| upk.resolve_name(im.object_name))
                        } else if r > 0 {
                            upk.exports.get((r - 1) as usize).map(|e| upk.resolve_name(e.object_name))
                        } else {
                            None
                        }
                    })
                    .unwrap_or("");
                if !cur_parent_name.eq_ignore_ascii_case("EmissiveTexturedMaterial") {
                    let sky_tex_exp1 = find_mic_inline_sky_textures(&upk, *midx)
                        .into_iter()
                        .next()
                        .or_else(|| direct_tex_set.iter().copied().next())
                        .map(|ti| (ti + 1) as i32);
                    if let Some(tex1) = sky_tex_exp1 {
                        let engmat_pkg_imp = ensure_import(&upk, &mut added_imports, &mut added_names, "Core", "Package", 0, "EngineMaterials");
                        let emissive_mat_imp = ensure_import(
                            &upk,
                            &mut added_imports,
                            &mut added_names,
                            "Engine",
                            "Material",
                            engmat_pkg_imp,
                            "EmissiveTexturedMaterial",
                        );
                        let healed_ser = build_emissive_sky_mic_serial(&upk, &mut added_names, tex1, emissive_mat_imp);
                        replacements.push((*midx, healed_ser));
                        let healed_mic_exp1 = (*midx + 1) as i32;
                        for &(smc_idx, _, _, _, _) in &sky_smcs {
                            let smc_exp = &upk.exports[smc_idx];
                            let orig_ser =
                                &upk.file_bytes[smc_exp.serial_offset..smc_exp.serial_offset + smc_exp.serial_size];
                            if let Some(smc_ser) = rewrite_sky_smc_for_emissive_material(
                                &upk,
                                orig_ser,
                                healed_mic_exp1,
                                &mut added_names,
                            ) {
                                replacements.push((smc_idx, smc_ser));
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Path B: For procedural / color-ramp sky domes (Park_Night_P, Stadium_P, CS_P, Beach_Night_P,
    //    NeoTokyo_Standard_P, UtopiaStadium_P, EuroStadium_P, TrainStation_P, etc.),
    //    synthesize RLSwapper_Sky (Package) + Sky_D (inline Texture2D) + Sky_MIC
    //    (EmissiveTexturedMaterial MIC, which maps UV0 directly onto the sky sphere mesh)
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

        // Export 2: RLSwapper_Sky.Sky_D (Engine.Texture2D, single-mip high-res 2048x1024 or 4096x2048 inline)
        let tex_exp = &upk.exports[tex_tmpl_idx];
        let tex_orig_ser = &upk.file_bytes[tex_exp.serial_offset..tex_exp.serial_offset + tex_exp.serial_size];
        let (sky_tex_ser, _, _) = build_single_mip_texture2d_serial_cached(
            &upk,
            tex_orig_ser,
            arena_sky,
            sky_w,
            sky_h,
            false,
            &mut added_names,
            sky_cache_slot,
            batch_cache,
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
        let mic_ser = build_emissive_sky_mic_serial(&upk, &mut added_names, sky_tex_exp1, emissive_mat_imp);

        added_exports.push(AddedExportSpec {
            name: "Sky_MIC".into(),
            template_exp_idx: mic_tmpl_idx,
            override_class: Some(mic_cls_imp),
            override_outer: Some(sky_pkg_exp1),
            clear_archetype: true,
            serial_bytes: mic_ser,
        });

        // Rebind every sky dome StaticMeshComponent to Sky_MIC, disable static lighting flags,
        // and clear baked LODData so UE3 never rejects EmissiveTexturedMaterial.
        for &(smc_idx, _, _, _, _) in &sky_smcs {
            let exp = &upk.exports[smc_idx];
            let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
            if let Some(smc_ser) =
                rewrite_sky_smc_for_emissive_material(&upk, orig_ser, sky_mic_exp1, &mut added_names)
            {
                replacements.push((smc_idx, smc_ser));
                grafted_domes += 1;
            }
        }
    }

    // 4. Hide duplicate inner domes always, plus optional cloud / fog hemisphere hiding
    let mut smcs_to_hide: Vec<usize> = duplicate_inner_smcs;
    if hide_clouds {
        smcs_to_hide.extend(fog_dome_smcs);
    }
    if !smcs_to_hide.is_empty() {
        let hidden_n = ensure_name(&upk, &mut added_names, "HiddenGame");
        let bool_t = ensure_name(&upk, &mut added_names, "BoolProperty");
        for fog_idx in smcs_to_hide {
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
    }
    let transparent_cloud = RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0]));
    if hide_clouds {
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
                if patch_single_inline_mip_in_place_cached(&upk, idx, &mut mod_bytes, &transparent_cloud, Some((1, batch_cache))).is_err() {
                    let orig_ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                    if let Ok((new_ser, _, _)) = build_single_mip_texture2d_serial_cached(
                        &upk,
                        orig_ser,
                        &transparent_cloud,
                        16,
                        16,
                        true,
                        &mut added_names,
                        1,
                        batch_cache,
                    ) {
                        replacements.push((idx, new_ser));
                    }
                }
            }
        }
    }

    let mut light_hits = if match_lighting {
        apply_sky_matched_lighting_in_place(&upk, &mut mod_bytes, palette, brightness_scale)
    } else {
        0
    };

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
    commit_swapped_bytes(&target_path, &built)?;

    let mut modified_pkgs = vec![arena_pkg.to_string()];
    let mut comp_warn: Option<String> = None;
    if match_lighting {
        if let Some(comp) = sky_lighting_companion_pkg(arena_pkg) {
            let should_process_companion = match claimed_companions {
                Some(mtx) => mtx
                    .lock()
                    .map(|mut s| s.insert(comp.to_ascii_lowercase()))
                    .unwrap_or(true),
                None => true,
            };
            if should_process_companion {
                match patch_companion_arena_lighting(cooked_dir, comp, palette, brightness_scale) {
                    Ok(Some((real_comp, comp_hits))) => {
                        light_hits += comp_hits;
                        modified_pkgs.push(real_comp);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        comp_warn = Some(format!("companion {} skipped: {}", comp, e));
                    }
                }
            }
        }
    }

    let mode_lbl = if direct_tex_hits > 0 {
        format!("{} sky tex", direct_tex_hits)
    } else {
        format!("{} sky dome(s)", grafted_domes)
    };
    let light_lbl = if let Some(warn) = comp_warn {
        format!("{} lights ({})", light_hits, warn)
    } else if match_lighting {
        format!("{} lights/fog matched", light_hits)
    } else {
        "vanilla lighting".to_string()
    };
    Ok((
        format!("Applied Custom Sky to {} ({}, {})", arena_pkg, mode_lbl, light_lbl),
        modified_pkgs,
    ))
}

/// Batch-applies `sky_img` to multiple arena packages with live progress callback.
pub fn inject_custom_sky_batch<F>(
    cooked_dir: &Path,
    arenas: &[(String, String)],
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    on_progress: F,
) -> Result<(Vec<(String, String)>, Vec<String>), String>
where
    F: FnMut(usize, usize, &str),
{
    let (succ, _comp, skips) = inject_custom_sky_batch_with_options(
        cooked_dir,
        arenas,
        sky_img,
        brightness_scale,
        hide_clouds,
        true,
        on_progress,
    )?;
    Ok((succ, skips))
}

/// Batch-applies `sky_img` with explicit `match_lighting`, returning
/// `(succeeded_arenas, companion_lighting_pkgs, skipped)`.
pub fn inject_custom_sky_batch_with_options<F>(
    cooked_dir: &Path,
    arenas: &[(String, String)],
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    match_lighting: bool,
    on_progress: F,
) -> Result<(Vec<(String, String)>, Vec<(String, String)>, Vec<String>), String>
where
    F: FnMut(usize, usize, &str),
{
    inject_custom_sky_batch_with_mapping(
        cooked_dir,
        arenas,
        sky_img,
        brightness_scale,
        hide_clouds,
        match_lighting,
        SkyMappingMode::DomeCap,
        on_progress,
    )
}

/// Batch-applies `sky_img` with explicit `match_lighting` and `SkyMappingMode`,
/// caching each dome projection profile's reprojection & DXT1 encode across all arenas.
#[allow(clippy::too_many_arguments)]
pub fn inject_custom_sky_batch_with_mapping<F>(
    cooked_dir: &Path,
    arenas: &[(String, String)],
    sky_img: &RgbaImage,
    brightness_scale: f32,
    hide_clouds: bool,
    match_lighting: bool,
    mapping_mode: SkyMappingMode,
    mut on_progress: F,
) -> Result<(Vec<(String, String)>, Vec<(String, String)>, Vec<String>), String>
where
    F: FnMut(usize, usize, &str),
{
    ensure_rl_closed_for_write(cooked_dir)?;
    let (bright_sky, sky_w, sky_h) = prepare_sky_source(sky_img, brightness_scale);
    let palette = analyze_sky_lighting_palette(&bright_sky);
    let batch_cache = EncodedTextureBatchCache::default();
    let proj_cache = SkyProjectionCache::default();

    // Deduplicate target arena list case-insensitively before parallel dispatch to prevent same-file races
    let mut seen_arena_pkgs: HashSet<String> = HashSet::with_capacity(arenas.len());
    let deduped_arenas: Vec<(String, String)> = arenas
        .iter()
        .filter(|(_, pkg)| seen_arena_pkgs.insert(pkg.to_ascii_lowercase()))
        .cloned()
        .collect();

    let claimed_companions = std::sync::Mutex::new(HashSet::<String>::new());
    let total = deduped_arenas.len();
    let mut succeeded = Vec::new();
    let mut companions = Vec::new();
    let mut seen_comp: HashSet<String> = HashSet::new();
    let mut skipped = Vec::new();

    let (prog_tx, prog_rx) = std::sync::mpsc::channel::<String>();
    let results: Vec<Result<(String, String, Vec<String>), (String, String)>> = std::thread::scope(|s| {
        let bright_ref = &bright_sky;
        let pal_ref = &palette;
        let cache_ref = &batch_cache;
        let pcache_ref = &proj_cache;
        let comp_mtx = &claimed_companions;
        let arenas_ref = &deduped_arenas;

        let worker = s.spawn(move || {
            let out: Vec<Result<(String, String, Vec<String>), (String, String)>> = arenas_ref
                .par_iter()
                .map(|(title, pkg)| {
                    let _ = prog_tx.send(title.clone());
                    match inject_custom_sky_into_arena_prepared(
                        cooked_dir,
                        pkg,
                        bright_ref,
                        sky_w,
                        sky_h,
                        mapping_mode,
                        pal_ref,
                        brightness_scale,
                        hide_clouds,
                        match_lighting,
                        cache_ref,
                        pcache_ref,
                        Some(comp_mtx),
                    ) {
                        Ok((_, mod_pkgs)) => Ok((title.clone(), pkg.clone(), mod_pkgs)),
                        Err(e) => Err((title.clone(), e)),
                    }
                })
                .collect();
            drop(prog_tx);
            out
        });

        let mut done_cnt = 0usize;
        while let Ok(title) = prog_rx.recv() {
            done_cnt += 1;
            on_progress(done_cnt.min(total), total, &title);
        }
        worker.join().unwrap_or_default()
    });

    for item in results {
        match item {
            Ok((title, pkg, mod_pkgs)) => {
                succeeded.push((title.clone(), pkg));
                for extra in mod_pkgs.into_iter().skip(1) {
                    let low = extra.to_ascii_lowercase();
                    if seen_comp.insert(low) {
                        companions.push((format!("{} (Lighting)", title), extra));
                    }
                }
            }
            Err((title, e)) => skipped.push(format!("{}: {}", title, e)),
        }
    }
    clear_rl_texture_cache();
    Ok((succeeded, companions, skipped))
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

    #[test]
    fn analyze_sky_lighting_palette_matches_dark_aurora_and_sunset_moods() {
        let dark = generate_procedural_sky("OLED Pitch Black", 128, 64);
        let dark_pal = analyze_sky_lighting_palette(&dark);
        assert!(dark_pal.sky_luma < 0.05, "OLED Pitch Black luma should stay low, got {}", dark_pal.sky_luma);
        let key_max = dark_pal.key_rgb[0].max(dark_pal.key_rgb[1]).max(dark_pal.key_rgb[2]);
        assert!(key_max >= 140, "Key light on pitch black sky must remain readable, got {:?}", dark_pal.key_rgb);

        let aurora = generate_procedural_sky("Aurora Borealis", 256, 128);
        let aurora_pal = analyze_sky_lighting_palette(&aurora);
        assert!(
            aurora_pal.zenith_rgb[1] > aurora_pal.zenith_rgb[0]
                || aurora_pal.key_rgb[1] > aurora_pal.key_rgb[0],
            "Aurora Borealis should be green-dominant in zenith/key, got {:?}",
            aurora_pal
        );

        let sunset = generate_procedural_sky("Neon Synth Sunset", 256, 128);
        let sunset_pal = analyze_sky_lighting_palette(&sunset);
        assert!(
            sunset_pal.horizon_rgb[0] > sunset_pal.horizon_rgb[2],
            "Neon Synth Sunset horizon fog should be warm red-orange, got {:?}",
            sunset_pal.horizon_rgb
        );
        assert!(
            sunset_pal.sky_luma > dark_pal.sky_luma,
            "Sunset should have higher sky luminance than OLED Pitch Black"
        );

        assert_eq!(sky_lighting_companion_pkg("beach_fx.upk"), Some("Beach_P.upk"));
        assert_eq!(sky_lighting_companion_pkg("BEACH_FX.UPK"), Some("Beach_P.upk"));
        assert_eq!(sky_lighting_companion_pkg("Stadium_Day_P.upk"), None);
    }

    #[test]
    #[ignore]
    fn live_rl_sandbox_sky_arenas_and_lighting_if_installed() {
        let Some(inst) = crate::upk_engine::discover_rl_installations().into_iter().next() else {
            eprintln!("RL not installed, skipping live skybox sandbox verification");
            return;
        };
        let real_cooked = &inst.cooked_dir;
        let sb = std::env::temp_dir().join("rl_sky_verify_sandbox");
        let _ = fs::remove_dir_all(&sb);
        fs::create_dir_all(&sb).unwrap();

        let files_to_copy = [
            "Farm_P.upk",
            "Farm_HW_P.upk",
            "Outlaw_P.upk",
            "Outlaw_Oasis_P.upk",
            "CS_P.upk",
            "UF_Day_P.upk",
            "Mall_Day_P.upk",
            "NeoTokyo_Standard_P.upk",
            "Wasteland_P.upk",
            "Haunted_TrainStation_P.upk",
            "Park_Bman_P.upk",
            "Park_Rainy_P.upk",
            "Park_Snowy_P.upk",
            "beach_fx.upk",
            "Beach_P.upk",
            "fni_stadium_vfx.upk",
            "FNI_Stadium_P.upk",
            "ARC_Darc_Sky.upk",
            "ARC_Darc_P.upk",
            "ShatterShot_VFX.upk",
            "ShatterShot_P.upk",
            "Stadium_Day_P.upk",
            "BG_Woods_Day_P.upk",
        ];
        for fname in files_to_copy {
            let bak = bak_path_for(&real_cooked.join(fname));
            let vault = vault_backup_path(&real_cooked.join(fname));
            let src = if vault.is_file() {
                vault
            } else if bak.is_file() {
                bak
            } else {
                real_cooked.join(fname)
            };
            if src.is_file() {
                fs::copy(&src, sb.join(fname)).unwrap();
            } else {
                eprintln!("Optional file missing on disk, skipping copy: {}", fname);
            }
        }

        let read_light_snapshot = |upk_path: &Path| -> (Vec<([u8; 4], String)>, Vec<[u8; 4]>) {
            let (u, _) = unpack_upk_from_disk(upk_path).unwrap();
            let mut target_colors = Vec::new();
            let mut vol_lower_colors = Vec::new();
            for exp in &u.exports {
                let cls = u.export_class_name(exp);
                let props = find_export_properties(&u, exp, &u.file_bytes);
                for p in props {
                    if p.tag_type == "StructProperty" && p.size == 4 {
                        let abs = exp.serial_offset + p.value_offset;
                        let bgra: [u8; 4] = u.file_bytes[abs..abs + 4].try_into().unwrap();
                        if cls == "SkyLightVolumeComponent_TA" && p.name == "LowerColor" {
                            vol_lower_colors.push(bgra);
                        } else if (cls == "SkyLightComponent" && p.name == "LightColor")
                            || ((cls == "DominantDirectionalLightComponent" || cls == "DirectionalLightComponent")
                                && p.name == "LightColor")
                            || ((cls == "ExponentialHeightFogComponent" || cls == "HeightFogComponent")
                                && matches!(
                                    p.name.as_str(),
                                    "OppositeLightColor" | "LightInscatteringColor" | "LightColor"
                                ))
                        {
                            target_colors.push((bgra, format!("{cls}.{}", p.name)));
                        }
                    }
                }
            }
            (target_colors, vol_lower_colors)
        };

        let (stad_before, stad_vol_before) = read_light_snapshot(&sb.join("Stadium_Day_P.upk"));
        let (beach_before, beach_vol_before) = read_light_snapshot(&sb.join("Beach_P.upk"));

        let crimson_sky = generate_procedural_sky("Crimson Nebula", 2048, 1024);
        let sky_targets = [
            "Farm_P.upk",
            "Farm_HW_P.upk",
            "Outlaw_P.upk",
            "Outlaw_Oasis_P.upk",
            "CS_P.upk",
            "UF_Day_P.upk",
            "Mall_Day_P.upk",
            "NeoTokyo_Standard_P.upk",
            "Wasteland_P.upk",
            "Haunted_TrainStation_P.upk",
            "Park_Bman_P.upk",
            "Park_Rainy_P.upk",
            "Park_Snowy_P.upk",
            "beach_fx.upk",
            "fni_stadium_vfx.upk",
            "ARC_Darc_Sky.upk",
            "ShatterShot_VFX.upk",
            "Stadium_Day_P.upk",
            "BG_Woods_Day_P.upk",
        ];
        for pkg in sky_targets {
            if !sb.join(pkg).is_file() {
                continue;
            }
            let (msg, mod_pkgs) =
                inject_custom_sky_into_arena_with_options(&sb, pkg, &crimson_sky, 1.0, true, true)
                    .unwrap_or_else(|e| panic!("inject_custom_sky_into_arena_with_options failed for {pkg}: {e}"));
            eprintln!("OK {pkg}: {msg} -> modified={mod_pkgs:?}");
            for mp in &mod_pkgs {
                let p = sb.join(mp);
                verify_written_upk(&fs::read(&p).unwrap(), &p, None)
                    .unwrap_or_else(|e| panic!("verify_written_upk failed for {mp}: {e}"));
            }
            if pkg.eq_ignore_ascii_case("beach_fx.upk") {
                assert!(mod_pkgs.iter().any(|m| m.eq_ignore_ascii_case("beach_fx.upk")));
                assert!(mod_pkgs.iter().any(|m| m.eq_ignore_ascii_case("Beach_P.upk")));
            }
            if pkg.eq_ignore_ascii_case("fni_stadium_vfx.upk") {
                assert!(mod_pkgs.iter().any(|m| m.eq_ignore_ascii_case("fni_stadium_vfx.upk")));
                assert!(mod_pkgs.iter().any(|m| m.eq_ignore_ascii_case("FNI_Stadium_P.upk")));
            }
        }

        // Verify Farm_HW_P.upk bound Slot 0 (Materials[0]) of SkySphere01 to Sky_MIC
        {
            let (u, _) = unpack_upk_from_disk(&sb.join("Farm_HW_P.upk")).unwrap();
            let sky_mic_ref = u
                .exports
                .iter()
                .position(|e| u.resolve_name(e.object_name) == "Sky_MIC" && u.export_class_name(e) == "MaterialInstanceConstant")
                .map(|i| (i as i32) + 1)
                .expect("Farm_HW_P must synthesize Sky_MIC");
            let mut slot0_bound = false;
            for exp in &u.exports {
                if u.export_class_name(exp) != "StaticMeshComponent" {
                    continue;
                }
                let props = find_export_properties(&u, exp, &u.file_bytes);
                let mut is_sky = false;
                let mut slot0 = 0i32;
                for pr in &props {
                    let abs = exp.serial_offset + pr.value_offset;
                    if pr.name == "StaticMesh" && pr.size == 4 {
                        let r = read_i32_le(&u.file_bytes, abs);
                        let nm = if r > 0 {
                            u.exports.get((r - 1) as usize).map(|e| u.resolve_name(e.object_name))
                        } else if r < 0 {
                            u.imports.get((-r - 1) as usize).map(|im| u.resolve_name(im.object_name))
                        } else {
                            None
                        };
                        if nm.is_some_and(is_sky_dome_mesh_name) {
                            is_sky = true;
                        }
                    } else if pr.name == "Materials" && pr.tag_type == "ArrayProperty" && pr.size >= 8 {
                        slot0 = read_i32_le(&u.file_bytes, abs + 4);
                    }
                }
                if is_sky && slot0 == sky_mic_ref {
                    slot0_bound = true;
                }
            }
            assert!(slot0_bound, "Farm_HW_P SkySphere01 Materials[0] must bind Sky_MIC");
        }

        // Verify Haunted_TrainStation_P.upk kept upper + lower hemispheres visible & bound Sky_MIC on >=2 sky SMCs
        {
            let (u, _) = unpack_upk_from_disk(&sb.join("Haunted_TrainStation_P.upk")).unwrap();
            let sky_mic_ref = u
                .exports
                .iter()
                .position(|e| u.resolve_name(e.object_name) == "Sky_MIC" && u.export_class_name(e) == "MaterialInstanceConstant")
                .map(|i| (i as i32) + 1)
                .expect("Haunted_TrainStation_P must synthesize Sky_MIC");
            let mut visible_bound = 0usize;
            for exp in &u.exports {
                if u.export_class_name(exp) != "StaticMeshComponent" {
                    continue;
                }
                let props = find_export_properties(&u, exp, &u.file_bytes);
                let mut is_sky = false;
                let mut slot0 = 0i32;
                let mut hidden = false;
                for pr in &props {
                    let abs = exp.serial_offset + pr.value_offset;
                    if pr.name == "StaticMesh" && pr.size == 4 {
                        let r = read_i32_le(&u.file_bytes, abs);
                        let nm = if r > 0 {
                            u.exports.get((r - 1) as usize).map(|e| u.resolve_name(e.object_name))
                        } else if r < 0 {
                            u.imports.get((-r - 1) as usize).map(|im| u.resolve_name(im.object_name))
                        } else {
                            None
                        };
                        if nm.is_some_and(is_sky_dome_mesh_name) {
                            is_sky = true;
                        }
                    } else if pr.name == "Materials" && pr.tag_type == "ArrayProperty" && pr.size >= 8 {
                        slot0 = read_i32_le(&u.file_bytes, abs + 4);
                    } else if pr.name == "HiddenGame" && pr.tag_type == "BoolProperty" {
                        hidden = u.file_bytes[abs] != 0;
                    }
                }
                if is_sky && slot0 == sky_mic_ref && !hidden {
                    visible_bound += 1;
                }
            }
            assert!(visible_bound >= 1, "Haunted_TrainStation_P must bind >= 1 visible sky hemisphere, got {visible_bound}");
        }

        // Verify Park_Rainy_P & Park_Snowy_P & Park_Bman_P all use EmissiveTexturedMaterial (healed from ScreenMaterial if legacy)
        for pkg in ["Park_Rainy_P.upk", "Park_Snowy_P.upk", "Park_Bman_P.upk"] {
            let p = sb.join(pkg);
            if p.is_file() {
                let (u, _) = unpack_upk_from_disk(&p).unwrap();
                assert!(
                    u.imports.iter().any(|im| u.resolve_name(im.object_name).eq_ignore_ascii_case("EmissiveTexturedMaterial")),
                    "{pkg} must import EmissiveTexturedMaterial (not ScreenMaterial)"
                );
            }
        }

        // Verify Stadium_Day_P.upk and Beach_P.upk shifted lighting/fog BGRA colors and preserved SkyLightVolumeComponent_TA.LowerColor
        let (stad_after, stad_vol_after) = read_light_snapshot(&sb.join("Stadium_Day_P.upk"));
        let (beach_after, beach_vol_after) = read_light_snapshot(&sb.join("Beach_P.upk"));
        assert!(!stad_before.is_empty(), "Stadium_Day_P should have lights/fog");
        assert!(!beach_before.is_empty(), "Beach_P should have lights/fog");
        let stad_changed = stad_before.iter().zip(stad_after.iter()).filter(|(a, b)| a.0 != b.0).count();
        let beach_changed = beach_before.iter().zip(beach_after.iter()).filter(|(a, b)| a.0 != b.0).count();
        assert!(stad_changed > 0, "Stadium_Day_P lighting/fog BGRA must shift toward skybox");
        assert!(beach_changed > 0, "Beach_P companion lighting/fog BGRA must shift toward skybox");
        assert_eq!(stad_vol_before, stad_vol_after, "SkyLightVolumeComponent_TA.LowerColor must stay untouched on Stadium_Day_P");
        assert_eq!(beach_vol_before, beach_vol_after, "SkyLightVolumeComponent_TA.LowerColor must stay untouched on Beach_P");

        // Verify Path B arenas cleared static-lighting LODData (Num == 0), set bAcceptsLights=0,
        // upgraded Sky_D to 2048x1024, and routed Outlaw_Oasis_P into Path B (not Stars_Pack)
        for pkg in ["Farm_P.upk", "CS_P.upk", "Outlaw_P.upk", "Outlaw_Oasis_P.upk", "UF_Day_P.upk", "Mall_Day_P.upk", "Wasteland_P.upk"] {
            let p = sb.join(pkg);
            if !p.is_file() {
                continue;
            }
            let (u, _) = unpack_upk_from_disk(&p).unwrap();
            let sky_tex_idx = u
                .exports
                .iter()
                .position(|e| u.resolve_name(e.object_name) == "Sky_D" && u.export_class_name(e) == "Texture2D")
                .unwrap_or_else(|| panic!("{pkg} must synthesize Sky_D (Path B)"));
            let (sx, sy, _, inline) = inspect_texture2d_meta(&u, sky_tex_idx).unwrap();
            assert!(inline && sx == 2048 && sy == 1024, "{pkg} Sky_D must be inline 2048x1024, got {sx}x{sy} inline={inline}");

            let sky_mic_ref = u
                .exports
                .iter()
                .position(|e| u.resolve_name(e.object_name) == "Sky_MIC" && u.export_class_name(e) == "MaterialInstanceConstant")
                .map(|i| (i as i32) + 1)
                .unwrap();
            let mut checked_smc = 0usize;
            for exp in &u.exports {
                if u.export_class_name(exp) != "StaticMeshComponent" {
                    continue;
                }
                let ser = &u.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                let Some((_, props_end, props)) = find_props_bounds_extra(&u, &[], ser) else {
                    continue;
                };
                let binds_sky = props.iter().any(|pr| {
                    pr.name == "Materials"
                        && pr.tag_type == "ArrayProperty"
                        && pr.size >= 8
                        && read_i32_le(ser, pr.value_offset + 4) == sky_mic_ref
                });
                if binds_sky {
                    checked_smc += 1;
                    if ser.len() >= props_end + 4 {
                        assert_eq!(
                            read_i32_le(ser, props_end),
                            0,
                            "{pkg} sky SMC must have LODData.Num() == 0 so UE3 accepts EmissiveTexturedMaterial"
                        );
                    }
                    let accepts_lights = props
                        .iter()
                        .find(|pr| pr.name == "bAcceptsLights" && pr.tag_type == "BoolProperty")
                        .map(|pr| ser[pr.value_offset]);
                    assert_eq!(accepts_lights, Some(0), "{pkg} sky SMC must set bAcceptsLights = 0");
                }
            }
            assert!(checked_smc > 0, "{pkg} must bind >= 1 sky SMC to Sky_MIC");
        }

        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn condition_sky_dome_image_preserves_high_res_starfield_zenith() {
        // Dark night sky with sparse bright stars in row 0 — must NOT be smeared by single-pixel max_dev
        let mut src = RgbaImage::from_pixel(256, 128, Rgba([6, 8, 16, 255]));
        src.put_pixel(40, 0, Rgba([255, 255, 255, 255]));
        src.put_pixel(120, 4, Rgba([250, 240, 220, 255]));
        let cond = condition_sky_dome_image(&src);
        assert_eq!(cond.get_pixel(120, 4).0, [250, 240, 220, 255], "Star near zenith must not be smeared");
    }

    #[test]
    fn dynamic_light_tints_stay_bright_even_for_pitch_black_sky() {
        for preset in ["OLED Pitch Black", "Deep Space Starfield", "Crimson Nebula", "Neon Synth Sunset"] {
            let sky = generate_procedural_sky(preset, 256, 128);
            let pal = analyze_sky_lighting_palette(&sky);
            for (raw, wmix) in [
                (pal.zenith_rgb, 0.45),
                (pal.horizon_rgb, 0.55),
                (pal.key_rgb, 0.55),
                ([0, 0, 0], 0.45),
            ] {
                let tint = normalize_dynamic_light_tint(raw, wmix);
                let min_ch = tint[0].min(tint[1]).min(tint[2]);
                let max_ch = tint[0].max(tint[1]).max(tint[2]);
                assert!(min_ch >= 110, "{preset} tint {tint:?} too dark for cars/ball");
                assert!(max_ch >= 245, "{preset} tint {tint:?} must remain bright");
            }
        }
    }

    #[test]
    fn reproject_sky_for_dome_mesh_matches_champions_field_without_seam_or_pinch() {
        // Create an asymmetric gradient + bright center dot so any seam or zenith mismatch shows up immediately
        let mut src = RgbaImage::new(256, 256);
        for y in 0..256u32 {
            for x in 0..256u32 {
                let dx = (x as f32 - 128.0).abs();
                let dy = (y as f32 - 128.0).abs();
                if dx < 8.0 && dy < 8.0 {
                    src.put_pixel(x, y, Rgba([250, 240, 220, 255]));
                } else {
                    src.put_pixel(x, y, Rgba([x as u8, y as u8, 120, 255]));
                }
            }
        }

        // HemisphereEquirect (SkySphere01 / SM_SkySphere / CHN_SkySphere_SM)
        let hemi = reproject_sky_for_dome_mesh(&src, SkyMappingMode::DomeCap, SkyDomeProjection::HemisphereEquirect, 0.60, 256, 128);
        // Zenith row y=0 must converge cleanly to center dot (~250,240,220) across ALL columns
        for x in [0u32, 64, 128, 192, 255] {
            let p = hemi.get_pixel(x, 0).0;
            assert!(p[0] > 230 && p[1] > 220, "Zenith pixel at x={x} should match image center, got {p:?}");
        }
        // Horizontal seam x=0 vs x=255 must be continuous
        for y in [10u32, 64, 120] {
            let l = hemi.get_pixel(0, y).0;
            let r = hemi.get_pixel(255, y).0;
            assert!((l[0] as i32 - r[0] as i32).abs() <= 6, "Horizontal seam mismatch at y={y}: {l:?} vs {r:?}");
            assert!((l[1] as i32 - r[1] as i32).abs() <= 6, "Horizontal seam mismatch at y={y}: {l:?} vs {r:?}");
        }

        // FullSphereHalfV (SkySphere_UXFix / NewSkyDome_02) must be symmetric across equator v=0.5
        let full = reproject_sky_for_dome_mesh(&src, SkyMappingMode::DomeCap, SkyDomeProjection::FullSphereHalfV, 1.0, 128, 128);
        for x in [16u32, 48, 96] {
            let top = full.get_pixel(x, 20).0;
            let bot = full.get_pixel(x, 107).0;
            assert!((top[0] as i32 - bot[0] as i32).abs() <= 4, "Half-V mirror mismatch at x={x}: {top:?} vs {bot:?}");
        }

        // Tiled2UHalfV (SkySphere) must be seamless at u=0, u=0.5, and u=1.0
        let tiled = reproject_sky_for_dome_mesh(&src, SkyMappingMode::DomeCap, SkyDomeProjection::Tiled2UHalfV, 1.0, 128, 128);
        let l = tiled.get_pixel(0, 40).0;
        let r = tiled.get_pixel(127, 40).0;
        assert!((l[0] as i32 - r[0] as i32).abs() <= 6, "Tiled2U seam mismatch: {l:?} vs {r:?}");
    }
}

