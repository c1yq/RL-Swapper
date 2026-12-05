//! Custom Decal (AlphaConsole `.zip`/`.json`/`.png`), Match Ball, Avatar Border (PFP) & Player Banner injectors.


use crate::icon_system::{
    decode_bgra8, decode_dxt1, decode_dxt5, encode_bgra8, encode_dxt1, encode_dxt5,
};
use crate::upk_engine::{
    bak_path_for, build_surgically_rewired_upk_with_guid, clear_rl_texture_cache,
    commit_swapped_bytes, decompress_chunk_payload, decrypt_upk_header, ensure_rl_closed_for_write,
    extract_package_guid, extract_target_fnames_from_upk, find_export_properties,
    load_catalog_items, parse_property_stream, parse_upk_prefix, pristine_source_path_for_swap,
    read_i32_le, read_i64_le, read_u32_le, rebuild_upk_selective_chunks_to_vec,
    rebuild_upk_with_mod_resized_added_and_names_to_vec, unpack_upk_from_disk, unpack_upk_from_raw,
    vault_backup_path, verify_written_upk, write_i32_le, CatalogItem, PaintColorSpec, UnpackedUpk,
    PACKAGE_FILE_TAG,
};
use image::{imageops, imageops::FilterType, Rgba, RgbaImage};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};


mod pfp_banner;
mod texture2d;
mod decal;
mod ball_and_tint;

pub use pfp_banner::*;
pub use texture2d::*;
pub use decal::*;
pub use ball_and_tint::*;

fn cap_studio_tex_dim(img: &RgbaImage, orig_fmt: Option<&str>) -> u32 {
    let m = img.width().max(img.height());
    let d = if m >= 2048 {
        2048
    } else if m >= 1024 {
        1024
    } else {
        512
    };
    if orig_fmt == Some("PF_A8R8G8B8") { d.min(512) } else { d }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use super::pfp_banner::*;
    #[allow(unused_imports)]
    use super::texture2d::*;
    #[allow(unused_imports)]
    use super::decal::*;
    #[allow(unused_imports)]
    use super::ball_and_tint::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn flat_zip_without_json_parses_for_both_decal_and_ball() {
        let dir = std::env::temp_dir().join("rl_custom_studio_flat_zip");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let img = RgbaImage::from_pixel(32, 32, Rgba([20, 180, 240, 255]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png).unwrap();

        let zip_p = dir.join("flat_pack.zip");
        {
            let mut z = ZipWriter::new(File::create(&zip_p).unwrap());
            z.start_file("skin.png", SimpleFileOptions::default()).unwrap();
            z.write_all(&png_bytes).unwrap();
            z.finish().unwrap();
        }

        let decals = parse_alphaconsole_decal_source(&zip_p).expect("Flat ZIP without subdirs must parse as decal");
        assert_eq!(decals.len(), 1);
        assert!(decals[0].skin_img.is_some());

        let balls = parse_alphaconsole_ball_source(&zip_p).expect("Flat ZIP without manifest must parse as ball");
        assert_eq!(balls.len(), 1);
        assert_eq!(balls[0].diffuse_img.dimensions(), (32, 32));

        let _ = fs::remove_dir_all(&dir);
    }
}
