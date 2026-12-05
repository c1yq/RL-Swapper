//! Studio asset builders: Custom HUD (`Startup.upk` + `GFX_Hud*`), Antenna Flags, Loading Screens, `.rldecal` & Multi-Mode Balls.


use crate::custom_studio::{
    build_inline_texture2d_serial_cached, build_inline_texture2d_serial_with_names,
    build_single_mip_texture2d_serial_cached, build_single_mip_texture2d_serial_with_names,
    decode_texture2d_export, inject_alphaconsole_ball_with_options, inspect_texture2d_meta,
    patch_single_inline_mip_in_place, patch_single_inline_mip_in_place_cached,
    AlphaConsoleBallPack, EncodedTextureBatchCache,
};
use crate::mesh_3d::{
    bake_orthographic_sticker_onto_uv, CarMesh3D, DecalDesignFile, DecalPaintFinish,
    DecalStickerSpec,
};
use crate::templates::draw_text_5x7;
use crate::upk_engine::{
    atomic_write_bytes, bak_path_for, build_surgically_rewired_upk_with_guid,
    clear_rl_texture_cache, commit_swapped_bytes, decrypt_upk_header, ensure_rl_closed_for_write,
    extract_package_guid, extract_target_fnames_from_upk, find_export_properties,
    parse_property_stream_with_extra, parse_upk_prefix, pristine_source_path_for_swap,
    pristine_source_path_or_live, read_f32_le, read_i32_le, rebuild_upk_full_to_vec,
    rebuild_upk_selective_chunks_to_vec, rebuild_upk_with_mod_resized_added_and_names_to_vec,
    record_manifest_modded, restore_single_package, sha256_bytes, sha256_file_meta,
    unpack_upk_from_disk, vault_backup_path, verify_written_upk, write_f32_le, write_i32_le,
    AddedExportSpec, AddedImportSpec, CatalogItem, UnpackedUpk,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{imageops, imageops::FilterType, ImageFormat, Rgba, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};


mod decal_project;
mod hud;
mod sky;
mod flags_loading;
mod ball_presets;
mod audio;

pub use decal_project::*;
pub use hud::*;
pub use sky::*;
pub use flags_loading::*;
pub use ball_presets::*;
pub use audio::*;

#[cfg(test)]
mod splash_tests {
    use super::*;

    #[test]
    fn splash_bmp_inject_and_restore_roundtrip() {
        let root = std::env::temp_dir().join("rl_test_splash_bmp");
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("CookedPCConsole");
        let splash_dir = root.join("Splash").join("PCConsole");
        fs::create_dir_all(&cooked).unwrap();
        fs::create_dir_all(&splash_dir).unwrap();
        let vanilla = vec![0x42u8, 0x4D, 1, 2, 3, 4];
        fs::write(splash_dir.join("Splash.bmp"), &vanilla).unwrap();

        let img = RgbaImage::from_pixel(64, 64, Rgba([20, 200, 120, 255]));
        inject_custom_splash_bmp(&cooked, &img).unwrap();
        assert!(is_splash_swapped(&cooked));
        let written = fs::read(splash_dir.join("Splash.bmp")).unwrap();
        assert_eq!(&written[0..2], b"BM");
        let dec = image::load_from_memory(&written).unwrap();
        assert_eq!(dec.width(), 512);
        assert_eq!(dec.height(), 512);

        restore_custom_splash_bmp(&cooked).unwrap();
        assert!(!is_splash_swapped(&cooked));
        assert_eq!(fs::read(splash_dir.join("Splash.bmp")).unwrap(), vanilla);
        let _ = fs::remove_dir_all(&root);
    }
}

fn ensure_name(upk: &UnpackedUpk, added_names: &mut Vec<String>, nm: &str) -> i32 {
    if let Some(id) = upk.find_name_index(nm) {
        id
    } else if let Some(pos) = added_names.iter().position(|n| n.eq_ignore_ascii_case(nm)) {
        (upk.names.len() + pos) as i32
    } else {
        added_names.push(nm.to_string());
        (upk.names.len() + added_names.len() - 1) as i32
    }
}

fn push_fname(out: &mut Vec<u8>, idx: i32) {
    out.extend_from_slice(&idx.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
}

fn push_prop_tag(out: &mut Vec<u8>, prop_nm: i32, type_nm: i32, size: i32) {
    push_fname(out, prop_nm);
    push_fname(out, type_nm);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
}

fn find_props_bounds_extra(
    upk: &UnpackedUpk,
    added_names: &[String],
    serial: &[u8],
) -> Option<(usize, usize, Vec<crate::upk_engine::ParsedProperty>)> {
    let limit = serial.len().min(64);
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (end_off, parsed, ok) = parse_property_stream_with_extra(upk, added_names, serial, st);
        if ok && !parsed.is_empty() {
            return Some((st, end_off, parsed));
        }
    }
    None
}

fn resolve_name_extra<'a>(upk: &'a UnpackedUpk, added_names: &'a [String], idx: i32) -> &'a str {
    if idx < 0 {
        return "";
    }
    let u = idx as usize;
    if u < upk.names.len() {
        &upk.names[u].name
    } else if let Some(s) = added_names.get(u - upk.names.len()) {
        s.as_str()
    } else {
        ""
    }
}

/// Real Rocket League `ProductAsset_PaintFinish_TA` shader constants extracted directly from
/// `PaintFinish_*_SF.upk`: `(light_curve_type, control_a, control_b, detail_normal)`.
fn rl_paint_finish_constants(finish: DecalPaintFinish) -> (f32, [f32; 4], [f32; 4], Option<&'static str>) {
    match finish {
        DecalPaintFinish::Glossy => (0.0, [0.25, 0.25, 0.0, 0.0], [2.0, 0.25, 0.0, 0.0], None),
        DecalPaintFinish::Matte => (1.0, [0.25, 0.25, 0.5, 0.25], [0.25, 0.03125, 0.0, 0.0], Some("Matte_N")),
        DecalPaintFinish::SemiGloss => (0.0, [0.25, 0.25, 0.0, 0.0], [0.75, 0.125, 0.0, 0.0], None),
        DecalPaintFinish::Metallic => (2.0, [0.75, 0.5, 0.0625, 0.0625], [5.0, 0.5, 32.0, 0.0], Some("Sparkle_N")),
        DecalPaintFinish::MetallicPearl => (2.0, [0.75, 0.5, 0.0625, 0.0625], [5.0, 0.5, 32.0, 1.0], Some("Sparkle_N")),
        DecalPaintFinish::Pearlescent => (0.0, [0.75, 0.5, 0.0625, 0.0625], [5.0, 0.5, 32.0, 1.0], None),
        DecalPaintFinish::Anodized => (2.0, [0.9, 0.9, 0.0, 0.0], [3.0, 10.0, 4.0, 0.0], None),
        DecalPaintFinish::AnodizedPearl => (2.0, [0.9, 0.9, 0.0, 0.0], [3.0, 10.0, 4.0, 1.0], None),
        DecalPaintFinish::Toon => (1.0, [0.25, 0.25, 0.0, 0.0], [0.125, 0.0625, 0.0, 0.0], None),
        DecalPaintFinish::Furry => (1.0, [0.2, 0.2, 1.75, 0.5], [0.125, 0.03125, 0.0, 0.1875], Some("Fur_N")),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use super::decal_project::*;
    #[allow(unused_imports)]
    use super::hud::*;
    #[allow(unused_imports)]
    use super::sky::*;
    #[allow(unused_imports)]
    use super::flags_loading::*;
    #[allow(unused_imports)]
    use super::ball_presets::*;

    #[test]
    fn hud_sky_flag_loading_previews_and_decal_project_roundtrip() {
        let hud_cfg = HudStudioConfig::preset("Solar Gold");
        let hud_prev = render_hud_live_preview(&hud_cfg, 420, 220);
        assert_eq!(hud_prev.dimensions(), (420, 220));

        let sky = generate_procedural_sky("Aurora Borealis", 256, 128);
        assert_eq!(sky.dimensions(), (256, 128));

        let ball = generate_builtin_ball_look("High-Contrast Pro");
        assert_eq!(ball.dimensions(), (512, 512));

        let flag_prev = render_flag_preview(Some(&ball), 240, 180);
        assert_eq!(flag_prev.dimensions(), (240, 180));

        let load_prev = render_loading_screen_preview(Some(&sky), 320, 180);
        assert_eq!(load_prev.dimensions(), (320, 180));

        let tmp = std::env::temp_dir().join("test_design_v10.rldecal");
        let skin = RgbaImage::from_pixel(64, 64, Rgba([40, 120, 240, 255]));
        export_decal_project(
            &tmp,
            "Test Clean",
            "Octane",
            DecalPaintFinish::AnodizedPearl,
            true,
            [20, 40, 90],
            [240, 200, 30],
            Some(&skin),
            &[],
        )
        .unwrap();
        let (loaded, uv_opt) = import_decal_project(&tmp, None).unwrap();
        assert_eq!(loaded.name, "Test Clean");
        assert_eq!(DecalPaintFinish::from_id(&loaded.finish), DecalPaintFinish::AnodizedPearl);
        assert!(loaded.cover_glass);
        assert!(uv_opt.is_some());
        let _ = fs::remove_file(&tmp);
    }
}
