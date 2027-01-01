use image::{Rgba, RgbaImage};
use rl_swapper::custom_studio::{
    decode_texture2d_export, inject_alphaconsole_decal_with_options, inspect_texture2d_meta,
    parse_alphaconsole_ball_source, parse_alphaconsole_decal_source, AlphaConsoleBallPack,
    AlphaConsoleDecalPack,
};
use rl_swapper::mesh_3d::{
    bake_orthographic_sticker_onto_uv, load_car_body_mesh, render_car_mesh_3d_preview, CarMesh3D,
    DecalPaintFinish, StickerProjectionView,
};
use rl_swapper::studio_builders::{
    build_custom_hud, compose_rl_flag_uv_texture, generate_builtin_ball_look_for_cooked,
    generate_procedural_sky, inject_custom_antenna_flag, inject_custom_ball_all_modes,
    inject_custom_loading_screen, inject_custom_sky_into_arena, inspect_primary_audio_cue,
    reset_custom_hud, swap_item_audio_only, HudStudioConfig,
};
use rl_swapper::upk_engine::{
    detect_car_uv_label, discover_rl_installations, find_export_properties,
    inspect_item_color_profile, load_catalog_items, official_paints,
    parse_epic_launcher_installed_dat, parse_property_stream, parse_steam_library_folders_vdf,
    read_f32_le, read_i32_le, swap_item_packages_with_options,
    swap_item_packages_with_paint_options, unpack_upk_from_disk, verify_written_upk,
    MultiTonePaintOptions, PaintChannelOverride,
};
use std::fs;
use std::path::Path;

#[test]
fn discovery_parsers_and_paints_work() {
    let paints = official_paints();
    assert_eq!(paints.len(), 18);
    for expected in ["Gold", "Rose Gold", "White Gold", "Onyx", "Platinum", "Titanium White"] {
        assert!(paints.iter().any(|p| p.name == expected), "Missing paint {}", expected);
    }

    let sample_vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "path"      "D:\\SteamLibrary"
    }
}
"#;
    let libs = parse_steam_library_folders_vdf(sample_vdf);
    assert_eq!(libs.len(), 2);

    let sample_epic = r#"{
        "InstallationList": [
            { "InstallLocation": "C:\\Program Files\\Epic Games\\rocketleague", "AppName": "Sugar" }
        ]
    }"#;
    let epic_roots = parse_epic_launcher_installed_dat(sample_epic);
    assert_eq!(epic_roots.len(), 1);
}

#[test]
fn live_upk_mesh_hud_loading_flag_sky_and_nopaint_in_isolated_sandbox() {
    let real_cooked = Path::new(r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole");
    if !real_cooked.is_dir() {
        return;
    }

    let sandbox = std::env::temp_dir().join("rl_swapper_studio_sandbox_v10");
    let hub_ovr = sandbox.join("hub");
    let cooked_sb = sandbox.join("CookedPCConsole");
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&cooked_sb).unwrap();
    std::env::set_var("RL_SWAPPER_HUB_OVERRIDE", &hub_ovr);

    let installs = discover_rl_installations();
    assert!(!installs.is_empty(), "Expected to discover installed Rocket League");

    // Extract real 3D Octane mesh & verify compact RL3D binary roundtrip
    let octane_mesh = load_car_body_mesh(real_cooked, "Octane").expect("Extract 3D Octane SkeletalMesh");
    assert!(octane_mesh.positions.len() > 5000, "Octane verts={}", octane_mesh.positions.len());
    assert!(octane_mesh.indices.len() > 15000, "Octane indices={}", octane_mesh.indices.len());
    assert!(!octane_mesh.sections.is_empty());
    let encoded = octane_mesh.encode_binary();
    let decoded_mesh = CarMesh3D::decode_binary(&encoded).expect("Decode RL3D mesh cache");
    assert_eq!(decoded_mesh.positions.len(), octane_mesh.positions.len());

    let mut uv_canvas = RgbaImage::from_pixel(512, 512, Rgba([20, 30, 50, 255]));
    let sticker = RgbaImage::from_pixel(64, 64, Rgba([255, 80, 40, 255]));
    bake_orthographic_sticker_onto_uv(
        &decoded_mesh,
        &mut uv_canvas,
        &sticker,
        StickerProjectionView::Top,
        0.0,
        0.0,
        0.5,
        0.0,
        true,
    );
    let rendered_3d = render_car_mesh_3d_preview(
        &decoded_mesh,
        Some(&uv_canvas),
        None,
        [25, 80, 210],
        [240, 200, 45],
        DecalPaintFinish::AnodizedPearl,
        false,
        36.0,
        18.0,
        1.0,
        160,
    );
    assert_eq!(rendered_3d.dimensions(), (160, 160));

    let catalog = load_catalog_items(Some(real_cooked));
    let sample_ant = catalog
        .iter()
        .find(|it| {
            it.slot == "Antenna"
                && !it.asset_package.to_lowercase().starts_with("countryflag_")
                && real_cooked.join(&it.asset_package).is_file()
        })
        .expect("Find sample owned Antenna");

    let sample_wheel = catalog
        .iter()
        .find(|it| it.slot == "Wheels" && real_cooked.join(&it.asset_package).is_file())
        .expect("Find sample Wheel");

    let copy_pristine = |fname: &str| {
        let bak = real_cooked.join(format!("{}.bak", fname));
        let src = if bak.is_file() { bak } else { real_cooked.join(fname) };
        if src.is_file() {
            fs::copy(&src, cooked_sb.join(fname)).unwrap();
        }
    };

    for fname in [
        "GFX_Hud_SF.upk",
        "GFX_HudMatchInfo_SF.upk",
        "Startup.upk",
        "GFx_LoadingScreen_SF.upk",
        "woods_p_MapImage_SF.upk",
        "CountryFlag_Germany_SF.upk",
        "CHN_Stadium_P.upk",
        "Park_Night_P.upk",
        "skin_grain_flames_SF.upk",
        "skin_grain_bugbite_SF.upk",
        "skin_grain_complexity_away_SF.upk",
        "GameInfo_Soccar_SF.upk",
        "Mutators_SF.upk",
        sample_ant.asset_package.as_str(),
        sample_wheel.asset_package.as_str(),
    ] {
        copy_pristine(fname);
    }

    // 1. Custom Boost Meter HUD: capture BEFORE dims of all BoostMeter_* exports, run build_custom_hud,
    //    verify EXACT dims preserved and that Startup.upk / GFX_HudMatchInfo_SF.upk / GameInfo_Soccar_SF.upk are NOT modified!
    let (hud_before, _) = unpack_upk_from_disk(&cooked_sb.join("GFX_Hud_SF.upk")).unwrap();
    let boost_before: Vec<(String, u32, u32, String)> = hud_before
        .exports
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            hud_before.export_class_name(e) == "Texture2D"
                && hud_before.resolve_name(e.object_name).to_lowercase().starts_with("boostmeter_")
        })
        .filter_map(|(i, e)| {
            let (sx, sy, fmt, _) = inspect_texture2d_meta(&hud_before, i)?;
            Some((hud_before.resolve_name(e.object_name).to_string(), sx, sy, fmt))
        })
        .collect();
    assert!(!boost_before.is_empty(), "Expected BoostMeter_* textures in GFX_Hud_SF.upk");
    eprintln!("HUD BoostMeter BEFORE: {:?}", boost_before);

    let hud_cfg = HudStudioConfig::preset("Cyber Mint");
    let (_, hud_pkgs) = build_custom_hud(&cooked_sb, &hud_cfg).expect("Build Custom Boost Meter HUD");
    assert!(
        hud_pkgs.iter().any(|p| p.eq_ignore_ascii_case("GFX_Hud_SF.upk")),
        "build_custom_hud must patch GFX_Hud_SF.upk"
    );
    assert!(
        !hud_pkgs.iter().any(|p| {
            p.eq_ignore_ascii_case("Startup.upk")
                || p.eq_ignore_ascii_case("GFX_HudMatchInfo_SF.upk")
                || p.eq_ignore_ascii_case("GameInfo_Soccar_SF.upk")
        }),
        "Boost-Meter-only build_custom_hud must NOT modify scoreboard packages: {:?}",
        hud_pkgs
    );
    for hp in &hud_pkgs {
        let p = cooked_sb.join(hp);
        verify_written_upk(&fs::read(&p).unwrap(), &p, None).expect("HUD UPK self-check");
    }
    let (hud_u, _) = unpack_upk_from_disk(&cooked_sb.join("GFX_Hud_SF.upk")).unwrap();
    for (nm, exp_x, exp_y, exp_fmt) in &boost_before {
        let hud_tex_i = hud_u
            .exports
            .iter()
            .position(|e| {
                hud_u.export_class_name(e) == "Texture2D"
                    && hud_u.resolve_name(e.object_name).eq_ignore_ascii_case(nm)
            })
            .expect("BoostMeter export after patch");
        let (hsx, hsy, hfmt, h_inline) = inspect_texture2d_meta(&hud_u, hud_tex_i).expect("BoostMeter meta");
        assert_eq!((hsx, hsy), (*exp_x, *exp_y), "{} must preserve exact native dims", nm);
        assert_eq!(hfmt, *exp_fmt, "{} must preserve exact pixel format", nm);
        assert!(h_inline, "{} must be inline", nm);
        assert!(decode_texture2d_export(&hud_u, hud_tex_i, None).is_some(), "{} must decode cleanly", nm);
    }
    let cleared_hud = reset_custom_hud(&cooked_sb);
    assert!(
        cleared_hud.iter().any(|p| p.eq_ignore_ascii_case("GFX_Hud_SF.upk")),
        "reset_custom_hud must restore GFX_Hud_SF.upk"
    );

    // 2. Custom Loading Screen: verify 2048x1024 inline decode
    let screen_img = generate_procedural_sky("Neon Synth Sunset", 1280, 720);
    let (_, load_pkgs) =
        inject_custom_loading_screen(&cooked_sb, "__ALL_MAP_IMAGES__", &screen_img).expect("Build Loading Screens");
    assert!(load_pkgs.len() >= 2);
    let (ls_u, _) = unpack_upk_from_disk(&cooked_sb.join("GFx_LoadingScreen_SF.upk")).unwrap();
    let ls_tex_i = ls_u
        .exports
        .iter()
        .position(|e| ls_u.export_class_name(e) == "Texture2D")
        .expect("LoadingScreen Texture2D");
    let (lsx, lsy, _, ls_inline) = inspect_texture2d_meta(&ls_u, ls_tex_i).expect("LoadingScreen meta");
    assert_eq!((lsx, lsy), (2048, 1024));
    assert!(ls_inline);
    assert!(decode_texture2d_export(&ls_u, ls_tex_i, None).is_some());

    // Verify native-resolution artwork against the actual, unmodified flag donor.
    let (donor, _) = unpack_upk_from_disk(&cooked_sb.join("CountryFlag_Germany_SF.upk")).unwrap();
    let diffuse = donor.exports.iter().position(|e|
        donor.export_class_name(e) == "Texture2D" && donor.resolve_name(e.object_name).eq_ignore_ascii_case("Germany_D")
    ).expect("Original German flag diffuse");
    let (native_w, native_h, _, _) = inspect_texture2d_meta(&donor, diffuse).unwrap();
    assert_eq!((native_w, native_h), (1024, 2048));
    let flag_img = RgbaImage::from_pixel(732, 512, Rgba([112, 243, 152, 255]));
    let composed_uv = compose_rl_flag_uv_texture(&flag_img);
    assert_eq!(composed_uv.dimensions(), (1024, 2048));
    for x in [0, 512, 1023] {
        for y in 0..2048 {
            let expected = if (379..1843).contains(&y) { [112, 243, 152, 255] } else { [41, 40, 41, 255] };
            assert_eq!(composed_uv.get_pixel(x, y).0, expected, "Flag UV ({x}, {y})");
        }
    }
    inject_custom_antenna_flag(&cooked_sb, sample_ant, &flag_img).expect("Build Custom Antenna Flag");
    let ant_p = cooked_sb.join(&sample_ant.asset_package);
    verify_written_upk(&fs::read(&ant_p).unwrap(), &ant_p, Some(&sample_ant.asset_path))
        .expect("Flag Antenna self-check");
    let (ant_u, _) = unpack_upk_from_disk(&ant_p).unwrap();
    let flag_tex_i = ant_u
        .exports
        .iter()
        .position(|e| {
            ant_u.export_class_name(e) == "Texture2D"
                && ant_u.resolve_name(e.object_name).to_lowercase().contains("germany_d")
        })
        .expect("Flag diffuse Texture2D");
    let (fsx, fsy, _, f_inline) = inspect_texture2d_meta(&ant_u, flag_tex_i).expect("Flag meta");
    assert_eq!((fsx, fsy), (native_w, native_h));
    assert!(f_inline);

    // 4A. Custom Sky Path A (Direct Textured Sky: CHN_Stadium_P.upk)
    let sky_img = generate_procedural_sky("Deep Space Starfield", 1024, 512);
    if cooked_sb.join("CHN_Stadium_P.upk").is_file() {
        inject_custom_sky_into_arena(&cooked_sb, "CHN_Stadium_P.upk", &sky_img, 0.85, true)
            .expect("Inject Custom Sky Path A into CHN_Stadium_P.upk");
        let chn_p = cooked_sb.join("CHN_Stadium_P.upk");
        verify_written_upk(&fs::read(&chn_p).unwrap(), &chn_p, None).expect("CHN sky self-check");
    }

    // 4B. Custom Sky Path B (Procedural Sky -> EmissiveTexturedMaterial MIC: Park_Night_P.upk)
    if cooked_sb.join("Park_Night_P.upk").is_file() {
        inject_custom_sky_into_arena(&cooked_sb, "Park_Night_P.upk", &sky_img, 1.0, false)
            .expect("Inject Custom Sky Path B into Park_Night_P.upk");
        let pk_p = cooked_sb.join("Park_Night_P.upk");
        verify_written_upk(&fs::read(&pk_p).unwrap(), &pk_p, None).expect("Park_Night sky self-check");
        let (pk_u, _) = unpack_upk_from_disk(&pk_p).unwrap();
        assert!(
            pk_u.imports
                .iter()
                .any(|im| pk_u.resolve_name(im.object_name).eq_ignore_ascii_case("EmissiveTexturedMaterial")),
            "Park_Night_P must import EngineMaterials.EmissiveTexturedMaterial"
        );
        let sky_mic_i = pk_u
            .exports
            .iter()
            .position(|e| {
                pk_u.resolve_name(e.object_name) == "Sky_MIC"
                    && pk_u.export_class_name(e) == "MaterialInstanceConstant"
            })
            .expect("Park_Night_P must contain added Sky_MIC export");
        let sky_tex_i = pk_u
            .exports
            .iter()
            .position(|e| {
                pk_u.resolve_name(e.object_name) == "Sky_D" && pk_u.export_class_name(e) == "Texture2D"
            })
            .expect("Park_Night_P must contain added Sky_D Texture2D export");
        let (ssx, ssy, _, s_inline) = inspect_texture2d_meta(&pk_u, sky_tex_i).expect("Sky_D meta");
        assert_eq!((ssx, ssy), (2048, 1024));
        assert!(s_inline);
        let sky_decoded = decode_texture2d_export(&pk_u, sky_tex_i, None).expect("Sky_D must decode cleanly");
        assert_eq!(sky_decoded.dimensions(), (ssx, ssy));

        // Verify SkySphere01 SMC Materials[0] now points to Sky_MIC!
        let mut rebound = false;
        let expected_mic_ref = (sky_mic_i as i32) + 1;
        for ex in &pk_u.exports {
            if pk_u.export_class_name(ex) != "StaticMeshComponent" {
                continue;
            }
            let serial = &pk_u.file_bytes[ex.serial_offset..ex.serial_offset + ex.serial_size];
            let props = find_export_properties(&pk_u, ex, &pk_u.file_bytes);
            let is_sky_smc = props.iter().any(|p| {
                if p.name != "StaticMesh" || p.size < 4 {
                    return false;
                }
                let r = read_i32_le(serial, p.value_offset);
                let nm = if r > 0 {
                    pk_u.exports.get((r - 1) as usize).map(|e| pk_u.resolve_name(e.object_name)).unwrap_or("")
                } else if r < 0 {
                    pk_u.imports.get((-r - 1) as usize).map(|im| pk_u.resolve_name(im.object_name)).unwrap_or("")
                } else {
                    ""
                };
                nm.eq_ignore_ascii_case("SkySphere01")
            });
            if is_sky_smc {
                if let Some(mats) = props.iter().find(|p| p.name == "Materials" && p.size >= 8) {
                    let mat_ref = read_i32_le(serial, mats.value_offset + 4);
                    assert_eq!(mat_ref, expected_mic_ref, "SkySphere01 Materials[0] must point to Sky_MIC");
                    rebound = true;
                }
            }
        }
        assert!(rebound, "Expected SkySphere01 StaticMeshComponent in Park_Night_P to be rebound to Sky_MIC");
    }

    // 5. Custom Decal Full-Color Upgrade + Real Psyonix Paint Finishes on Fennec Flames (2-color mask -> diffuse!)
    if cooked_sb.join("skin_grain_flames_SF.upk").is_file() && cooked_sb.join("skin_grain_bugbite_SF.upk").is_file() {
        let dec_img = RgbaImage::from_pixel(256, 256, Rgba([220, 40, 240, 255]));
        let pack = AlphaConsoleDecalPack {
            name: "Neon Fennec Test".into(),
            body_id: None,
            skin_id: None,
            diffuse_base_img: None,
            skin_img: Some(dec_img),
            mask_img: None,
            chassis_diffuse_img: None,
            source_label: "Test".into(),
        };
        inject_alphaconsole_decal_with_options(
            &cooked_sb,
            "skin_grain_flames_SF.upk",
            None,
            &pack,
            None,
            Some(DecalPaintFinish::Anodized),
            false,
        )
        .expect("Inject full-color decal + Anodized finish onto Fennec Flames");
        let dec_p = cooked_sb.join("skin_grain_flames_SF.upk");
        verify_written_upk(&fs::read(&dec_p).unwrap(), &dec_p, None).expect("Fennec decal self-check");
        let (dec_u, _) = unpack_upk_from_disk(&dec_p).unwrap();
        // Verify upgraded to full-color Body_Paintable_Diffuse_Mat AND real F1Type / F1ControlA / bCustomFinishDisabled written!
        assert!(
            dec_u.names.iter().any(|n| n.name == "F1Type")
                && dec_u.names.iter().any(|n| n.name == "F1ControlA")
                && dec_u.names.iter().any(|n| n.name == "bCustomFinishDisabled"),
            "Decal MIC must receive real Psyonix paint finish parameters (F1Type/F1ControlA/bCustomFinishDisabled)"
        );
        // 5B. Legacy Diffuse+Skin Fennec pack (like `isagi fen`) on `skin_grain_flames_SF.upk`:
        // MUST upgrade to `Body_Paintable_Diffuse_Mat` (`UseColors=0` donor like `skin_grain_complexity_away`),
        // put the real blue artwork (`diffuse_base_img`) into `1_Diffuse_Skin` (NOT the red `skin_img`!),
        // and synthesize a clean `R=0, G=0` mask in `2_Diffuse_Skin_Mask` (ZERO white secondary washout!).
        copy_pristine("skin_grain_flames_SF.upk");
        let _ = fs::remove_file(cooked_sb.join("skin_grain_flames_SF.upk.bak"));
        let mut fen_skin_mask = RgbaImage::from_pixel(256, 256, Rgba([60, 0, 0, 255]));
        for y in 0..32 {
            for x in 0..32 {
                fen_skin_mask.put_pixel(x, y, Rgba([0, 0, 255, 255])); // windshield glass
            }
        }
        let fen_legacy_pack = AlphaConsoleDecalPack {
            name: "Fennec Diffuse+Skin".into(),
            body_id: Some(4284),
            skin_id: Some(0),
            diffuse_base_img: Some(RgbaImage::from_pixel(256, 256, Rgba([10, 40, 220, 255]))),
            skin_img: Some(fen_skin_mask),
            mask_img: None,
            chassis_diffuse_img: None,
            source_label: "Test".into(),
        };
        inject_alphaconsole_decal_with_options(
            &cooked_sb,
            "skin_grain_flames_SF.upk",
            None,
            &fen_legacy_pack,
            None,
            None,
            false,
        )
        .expect("Inject Fennec Diffuse+Skin decal onto Fennec Flames");
        let fen_p = cooked_sb.join("skin_grain_flames_SF.upk");
        verify_written_upk(&fs::read(&fen_p).unwrap(), &fen_p, Some("skin_grain_flames.skin_grain_flames"))
            .expect("Fennec legacy self-check");
        let (fen_u, _) = unpack_upk_from_disk(&fen_p).unwrap();
        assert!(
            fen_u.find_name_index("Body_Paintable_Diffuse_Mat").is_some()
                && fen_u.find_name_index("1_Diffuse_Skin").is_some(),
            "Fennec Diffuse+Skin must upgrade onto Body_Paintable_Diffuse_Mat so Skin.A=255 never turns the car white!"
        );
        // Decode `skin_grain_flames` Texture2D exports and confirm blue artwork + R=0,G=0 mask
        let mut found_blue_art = false;
        let mut found_clean_mask = false;
        for (ti, te) in fen_u.exports.iter().enumerate() {
            if fen_u.export_class_name(te) != "Texture2D" {
                continue;
            }
            let fp = fen_u.full_export_path(ti + 1).to_lowercase();
            if !fp.starts_with("skin_grain_flames.") {
                continue;
            }
            if let Some(im) = decode_texture2d_export(&fen_u, ti, None) {
                let mid = im.get_pixel(im.width() / 2, im.height() / 2).0;
                let glass = im.get_pixel(4, 4).0;
                if mid[2] > 180 && mid[0] < 40 {
                    found_blue_art = true;
                }
                if mid[0] < 16 && mid[1] < 16 && mid[2] < 16 && mid[3] > 240 && glass[2] > 180 {
                    found_clean_mask = true;
                }
            }
        }
        assert!(found_blue_art, "1_Diffuse_Skin must contain the real blue diffuse_base artwork (not red skin_img!)");
        assert!(found_clean_mask, "2_Diffuse_Skin_Mask must have R=0,G=0 on body and preserve B>180 on windshield!");
    }

    // 5C. Verify detect_car_uv_label excludes Fennec ZR-F, Migraine, and Imperator DT5 (`multigrain`)
    assert_eq!(detect_car_uv_label("Fennec: Flames skin_grain_flames_SF.upk"), Some("Fennec"));
    assert_eq!(detect_car_uv_label("Fennec ZR-F: Flames skin_fenneczrf_flames_SF.upk"), None);
    assert_eq!(detect_car_uv_label("Dominus: Migraine"), Some("Dominus"));
    assert_eq!(detect_car_uv_label("Imperator DT5 skin_multigrain_arcsquad_SF.upk"), None);

    // 5D. Verify Saved folder loading for both Decals (`diffuse_base.png` + `skin.png`) and Balls (`diffuse.png`)
    let saved_dec_dir = sandbox.join("saved_decal_test");
    fs::create_dir_all(&saved_dec_dir).unwrap();
    RgbaImage::from_pixel(32, 32, Rgba([10, 20, 200, 255])).save(saved_dec_dir.join("diffuse_base.png")).unwrap();
    RgbaImage::from_pixel(32, 32, Rgba([60, 0, 0, 255])).save(saved_dec_dir.join("skin.png")).unwrap();
    fs::write(saved_dec_dir.join("decal_meta.json"), r#"{"name":"Isagi Fen","car_label":"Fennec"}"#).unwrap();
    let parsed_saved_dec = parse_alphaconsole_decal_source(&saved_dec_dir).expect("Reload saved decal folder");
    assert_eq!(parsed_saved_dec[0].name, "Isagi Fen");
    assert!(parsed_saved_dec[0].diffuse_base_img.is_some());
    assert!(parsed_saved_dec[0].skin_img.is_some());

    let saved_ball_dir = sandbox.join("saved_ball_test");
    fs::create_dir_all(&saved_ball_dir).unwrap();
    RgbaImage::from_pixel(32, 32, Rgba([200, 40, 220, 255])).save(saved_ball_dir.join("diffuse.png")).unwrap();
    let parsed_saved_ball = parse_alphaconsole_ball_source(&saved_ball_dir).expect("Reload saved ball folder");
    assert_eq!(parsed_saved_ball[0].diffuse_img.dimensions(), (32, 32));

    // 6. Multi-Mode Custom Ball with UV-Aligned Quick Style Preset (GameInfo_Soccar_SF.upk + Mutators_SF.upk)
    if cooked_sb.join("GameInfo_Soccar_SF.upk").is_file() && cooked_sb.join("Mutators_SF.upk").is_file() {
        let preset_ball_img = generate_builtin_ball_look_for_cooked("High-Contrast Pro", Some(real_cooked));
        assert_eq!(preset_ball_img.dimensions(), (1024, 1024), "UV-aligned ball preset must be 1024x1024");
        // Top-right corner outside Rocket League's 4 UV islands must remain black
        let bg_px = preset_ball_img.get_pixel(880, 120).0;
        assert!(bg_px[0] <= 8 && bg_px[1] <= 8 && bg_px[2] <= 8, "Real UV atlas background must stay black");

        let ball_pack = AlphaConsoleBallPack {
            name: "High-Contrast Pro".into(),
            group: String::new(),
            diffuse_img: preset_ball_img,
            normal_img: None,
            mask_img: None,
            source_label: "Preset".into(),
        };
        let (_, mod_balls) = inject_custom_ball_all_modes(&cooked_sb, &ball_pack, true)
            .expect("Inject multi-mode custom ball");
        assert!(mod_balls.iter().any(|m| m.eq_ignore_ascii_case("GameInfo_Soccar_SF.upk")));
        assert!(mod_balls.iter().any(|m| m.eq_ignore_ascii_case("Mutators_SF.upk")));
        for bp in &mod_balls {
            let p = cooked_sb.join(bp);
            verify_written_upk(&fs::read(&p).unwrap(), &p, None).expect("Ball UPK self-check");
        }
    }

    swap_item_packages_with_options(&cooked_sb, sample_wheel, sample_wheel, None, true)
        .expect("Strip owned paint in-place");

    // 7. Independent Audio-Only Swapper (Gold Rush sound -> Sparkles boost, visuals untouched)
    for fname in [
        "Boost_AlphaReward_SF.upk",
        "Boost_Sparkles_SF.upk",
    ] {
        copy_pristine(fname);
    }
    if cooked_sb.join("Boost_AlphaReward_SF.upk").is_file() && cooked_sb.join("Boost_Sparkles_SF.upk").is_file() {
        swap_item_audio_only(&cooked_sb, "Boost_AlphaReward_SF.upk", "Boost_Sparkles_SF.upk")
            .expect("Audio-only Boost swap");
        let sp_path = cooked_sb.join("Boost_Sparkles_SF.upk");
        verify_written_upk(&fs::read(&sp_path).unwrap(), &sp_path, None).expect("Audio-swapped UPK self-check");
        let (sp_u, _) = unpack_upk_from_disk(&sp_path).unwrap();
        let cue = inspect_primary_audio_cue(&sp_u).expect("Inspect audio cue after swap");
        assert_eq!(cue.bank_name, "SFX_Boost_Alpha");
        assert_eq!(cue.start_event, "Play_Boost_Alpha_Loop");
        assert_eq!(cue.stop_event.as_deref(), Some("Stop_Boost_Alpha_Loop"));
    }

    // 8. Reworked Item Painting Engine: Wheels (Dieci Black, Tunica Crimson preserving RimColor),
    //    Decal (RLCS TW activating UsePaintedSkin MIC & preserving TeamColor), Boost (Standard Crimson preserving MaxOutput=16),
    //    Topper (Halo Sky Blue binding Hat_Halo_MAT_INST + inserting CustomColor), and Body (Dominus Gold inserting TrimColor into Chassis MIC).
    for fname in [
        "WHEEL_Caliber_SF.upk",
        "WHEEL_Atlantis_SF.upk",
        "skin_carcar_esports_SF.upk",
        "Boost_Standard_SF.upk",
        "Hat_Halo_SF.upk",
        "Body_MuscleCar_SF.upk",
        "body_grain_SF.upk",
        "explosion_Dragon_SF.upk",
    ] {
        copy_pristine(fname);
    }

    let paints = official_paints();
    let p_tw = paints.iter().find(|p| p.name == "Titanium White").unwrap();
    let p_blk = paints.iter().find(|p| p.name == "Black").unwrap();
    let p_crim = paints.iter().find(|p| p.name == "Crimson").unwrap();
    let p_sb = paints.iter().find(|p| p.name == "Sky Blue").unwrap();
    let p_gold = paints.iter().find(|p| p.name == "Gold").unwrap();

    let read_mic_vpv = |upk: &rl_swapper::upk_engine::UnpackedUpk, mic_sub: &str, param_nm: &str| -> Option<(f32, f32, f32)> {
        for e in &upk.exports {
            if upk.export_class_name(e) != "MaterialInstanceConstant" {
                continue;
            }
            if !upk.full_export_path(e.index).to_ascii_lowercase().contains(&mic_sub.to_ascii_lowercase()) {
                continue;
            }
            for p in find_export_properties(upk, e, &upk.file_bytes) {
                if p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                    let a = e.serial_offset + p.value_offset;
                    let cnt = read_i32_le(&upk.file_bytes, a).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let (nr, ep, ok) = parse_property_stream(upk, &upk.file_bytes[a..a + p.size], rel);
                        if !ok && ep.is_empty() { break; }
                        let nm = ep.iter().find(|x| x.name == "ParameterName" && x.size >= 8)
                            .map(|x| upk.resolve_name(read_i32_le(&upk.file_bytes, a + x.value_offset)))
                            .unwrap_or("");
                        if nm.eq_ignore_ascii_case(param_nm) {
                            if let Some(v) = ep.iter().find(|x| x.name == "ParameterValue" && x.size == 16) {
                                let o = a + v.value_offset;
                                return Some((
                                    read_f32_le(&upk.file_bytes, o),
                                    read_f32_le(&upk.file_bytes, o + 4),
                                    read_f32_le(&upk.file_bytes, o + 8),
                                ));
                            }
                        }
                        rel = nr;
                    }
                }
            }
        }
        None
    };

    // 8A. Tunica Crimson: CustomColor painted Crimson AND chrome RimColor untouched!
    if let Some(tunica) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("WHEEL_Atlantis_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, tunica, tunica, Some(p_crim), false)
            .expect("Paint Tunica Crimson");
        let tp = cooked_sb.join(&tunica.asset_package);
        verify_written_upk(&fs::read(&tp).unwrap(), &tp, Some(&tunica.asset_path)).expect("Tunica self-check");
        let (tu, _) = unpack_upk_from_disk(&tp).unwrap();
        let cc = read_mic_vpv(&tu, "mic_wheel_tunica_standard", "CustomColor").expect("Tunica CustomColor");
        let rc = read_mic_vpv(&tu, "mic_wheel_tunica_standard", "RimColor").expect("Tunica RimColor");
        assert!(cc.0 > 0.55 && cc.1 < 0.02 && cc.2 < 0.02, "Tunica CustomColor must be Crimson, got {:?}", cc);
        assert!((rc.0 - 0.75).abs() < 0.02 && (rc.1 - 0.75).abs() < 0.02, "Tunica chrome RimColor must stay untouched, got {:?}", rc);
    }

    // 8B. Dieci Black: both MIC_PAINTED and Wheel_Dieci_MIC deep black
    if let Some(dieci) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("WHEEL_Caliber_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, dieci, dieci, Some(p_blk), false)
            .expect("Paint Dieci Black");
        let dp = cooked_sb.join(&dieci.asset_package);
        verify_written_upk(&fs::read(&dp).unwrap(), &dp, Some(&dieci.asset_path)).expect("Dieci self-check");
        let (du, _) = unpack_upk_from_disk(&dp).unwrap();
        let cc = read_mic_vpv(&du, "wheel_dieci_mic", "CustomColor").expect("Dieci CustomColor");
        assert!(cc.0 < 0.03 && cc.1 < 0.03 && cc.2 < 0.03, "Dieci Black must be deep black, got {:?}", cc);
    }

    // 8C. RLCS Decal Titanium White: Skin switches to MIC_CarCar_Esports_Paintable, PaintColor=TW, TeamColor & HeadlightColor untouched!
    if let Some(rlcs) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("skin_carcar_esports_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, rlcs, rlcs, Some(p_tw), false)
            .expect("Paint RLCS Decal TW");
        let rp = cooked_sb.join(&rlcs.asset_package);
        verify_written_upk(&fs::read(&rp).unwrap(), &rp, Some(&rlcs.asset_path)).expect("RLCS self-check");
        let (ru, _) = unpack_upk_from_disk(&rp).unwrap();
        let pa = ru.exports.iter().find(|e| ru.export_class_name(e) == "ProductAsset_Skin_TA").unwrap();
        let skin_ref = find_export_properties(&ru, pa, &ru.file_bytes)
            .into_iter()
            .find(|p| p.name == "Skin" && p.size == 4)
            .map(|p| read_i32_le(&ru.file_bytes, pa.serial_offset + p.value_offset))
            .unwrap();
        assert!(
            ru.full_export_path(skin_ref as usize).to_ascii_lowercase().contains("paintable"),
            "Decal Skin must switch to MIC_CarCar_Esports_Paintable, got {}",
            ru.full_export_path(skin_ref as usize)
        );
        let pc = read_mic_vpv(&ru, "mic_carcar_esports_paintable", "PaintColor").expect("Decal PaintColor");
        assert!(pc.0 > 0.80 && pc.1 > 0.80 && pc.2 > 0.80, "Decal PaintColor must be TW, got {:?}", pc);
        let hl = read_mic_vpv(&ru, "chassis_carcar_mic", "HeadlightColor").expect("Chassis HeadlightColor");
        assert!(hl.2 > 5.0, "Chassis HeadlightColor must remain untouched, got {:?}", hl);
    }

    // 8D. Standard Boost Crimson: Constant gets HDR Crimson AND MaxOutput stays (16, 16, 16)!
    if let Some(std_boost) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("Boost_Standard_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, std_boost, std_boost, Some(p_crim), false)
            .expect("Paint Standard Boost Crimson");
        let bp = cooked_sb.join(&std_boost.asset_package);
        verify_written_upk(&fs::read(&bp).unwrap(), &bp, Some(&std_boost.asset_path)).expect("Standard Boost self-check");
        let (bu, _) = unpack_upk_from_disk(&bp).unwrap();
        let mut checked_dist = 0usize;
        for e in &bu.exports {
            if bu.export_class_name(e) == "DistributionVectorParticleParameter" {
                let ps = find_export_properties(&bu, e, &bu.file_bytes);
                let pnm = ps.iter().find(|p| p.name == "ParameterName").map(|p| bu.resolve_name(read_i32_le(&bu.file_bytes, e.serial_offset + p.value_offset))).unwrap_or("");
                if pnm == "CustomColor" || pnm == "InnerColor" {
                    let c = ps.iter().find(|p| p.name == "Constant" && p.size == 12).unwrap();
                    let mo = ps.iter().find(|p| p.name == "MaxOutput" && p.size == 12).unwrap();
                    let co = e.serial_offset + c.value_offset;
                    let moo = e.serial_offset + mo.value_offset;
                    let cr = read_f32_le(&bu.file_bytes, co);
                    let cg = read_f32_le(&bu.file_bytes, co + 4);
                    let mr = read_f32_le(&bu.file_bytes, moo);
                    let mg = read_f32_le(&bu.file_bytes, moo + 4);
                    let mb = read_f32_le(&bu.file_bytes, moo + 8);
                    assert!(cr > 2.5 && cg < 0.05, "Standard Boost {} Constant must be HDR Crimson, got ({},{})", pnm, cr, cg);
                    assert!((mr - 16.0).abs() < 0.01 && (mg - 16.0).abs() < 0.01 && (mb - 16.0).abs() < 0.01, "MaxOutput must stay (16,16,16), got ({},{},{})", mr, mg, mb);
                    checked_dist += 1;
                }
            }
        }
        assert!(checked_dist >= 2, "Expected Standard Boost particle color distributions checked");
    }

    // 8E. Halo Sky Blue: Attachment Material bound to Hat_Halo_MAT_INST AND CustomColor inserted!
    if let Some(halo) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("Hat_Halo_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, halo, halo, Some(p_sb), false)
            .expect("Paint Halo Sky Blue");
        let hp = cooked_sb.join(&halo.asset_package);
        verify_written_upk(&fs::read(&hp).unwrap(), &hp, Some(&halo.asset_path)).expect("Halo self-check");
        let (hu, _) = unpack_upk_from_disk(&hp).unwrap();
        let cc = read_mic_vpv(&hu, "hat_halo_mat_inst", "CustomColor").expect("Halo CustomColor inserted into Hat_Halo_MAT_INST");
        assert!(cc.2 > cc.0 && cc.1 > cc.0, "Halo CustomColor must be Sky Blue, got {:?}", cc);
    }

    // 8F. Dominus Gold: TrimColor inserted into MuscleCar_Chassis_MIC AND HeadlightColor untouched!
    if let Some(dom) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("Body_MuscleCar_SF.upk")) {
        swap_item_packages_with_options(&cooked_sb, dom, dom, Some(p_gold), false)
            .expect("Paint Dominus Gold");
        let dp = cooked_sb.join(&dom.asset_package);
        verify_written_upk(&fs::read(&dp).unwrap(), &dp, Some(&dom.asset_path)).expect("Dominus self-check");
        let (du, _) = unpack_upk_from_disk(&dp).unwrap();
        let tc = read_mic_vpv(&du, "musclecar_chassis_mic", "TrimColor").expect("Dominus MuscleCar_Chassis_MIC TrimColor");
        let hl = read_mic_vpv(&du, "musclecar_chassis_mic", "HeadlightColor").expect("Dominus HeadlightColor");
        assert!(tc.0 > 0.75 && tc.1 > 0.50 && tc.2 < 0.25, "Dominus TrimColor must be Gold, got {:?}", tc);
        assert!(hl.2 > 0.90, "Dominus HeadlightColor must stay untouched, got {:?}", hl);
    }

    // 9. Dynamic Per-Item Multi-Channel / Two-Tone Profile Discovery & Two-Tone Injection
    let prof_std = inspect_item_color_profile(&cooked_sb, "Boost_Standard_SF.upk");
    assert_eq!(prof_std.primary_param, "CustomColor");
    assert!(prof_std.supports_glow);
    assert!(
        prof_std.secondary_channels.iter().any(|c| c.param_name.eq_ignore_ascii_case("InnerColor")),
        "Standard Boost must expose InnerColor as secondary channel: {:?}",
        prof_std.secondary_channels
    );
    let prof_dieci = inspect_item_color_profile(&cooked_sb, "WHEEL_Caliber_SF.upk");
    assert!(prof_dieci.secondary_channels.is_empty(), "Dieci is single-channel");
    let prof_tunica = inspect_item_color_profile(&cooked_sb, "WHEEL_Atlantis_SF.upk");
    assert!(
        prof_tunica.secondary_channels.iter().any(|c| c.param_name.eq_ignore_ascii_case("RimColor")),
        "Tunica must expose RimColor (Rim Lip) as optional secondary channel"
    );
    let prof_dragons = inspect_item_color_profile(&cooked_sb, "explosion_Dragon_SF.upk");
    assert!(
        prof_dragons.primary_param.eq_ignore_ascii_case("DragonColor")
            && prof_dragons.secondary_channels.iter().any(|c| c.param_name.eq_ignore_ascii_case("DragonColorSecond")),
        "Dueling Dragons must expose DragonColor + DragonColorSecond: {:?}",
        prof_dragons
    );
    let prof_fennec = inspect_item_color_profile(&cooked_sb, "body_grain_SF.upk");
    assert!(
        prof_fennec.secondary_channels.iter().any(|c| c.param_name.eq_ignore_ascii_case("HeadlightColor")),
        "Fennec must expose HeadlightColor as optional secondary channel"
    );

    // 9A. Standard Boost Two-Tone (Black outer CustomColor + Sky Blue InnerColor @ 1.5x glow)
    if let Some(std_boost) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("Boost_Standard_SF.upk")) {
        let two_tone_std = MultiTonePaintOptions {
            primary: Some(p_blk.clone()),
            secondary: Some(PaintChannelOverride {
                param_name: "InnerColor".into(),
                label: "Inner Core".into(),
                color: p_sb.clone(),
            }),
            glow_scale: 1.5,
        };
        swap_item_packages_with_paint_options(&cooked_sb, std_boost, std_boost, &two_tone_std, false)
            .expect("Two-Tone Standard Boost");
        let bp = cooked_sb.join(&std_boost.asset_package);
        verify_written_upk(&fs::read(&bp).unwrap(), &bp, Some(&std_boost.asset_path)).expect("Two-Tone Standard self-check");
        let (bu, _) = unpack_upk_from_disk(&bp).unwrap();
        let mut saw_outer = false;
        let mut saw_inner = false;
        for e in &bu.exports {
            if bu.export_class_name(e) == "DistributionVectorParticleParameter" {
                let ps = find_export_properties(&bu, e, &bu.file_bytes);
                let pnm = ps.iter().find(|p| p.name == "ParameterName").map(|p| bu.resolve_name(read_i32_le(&bu.file_bytes, e.serial_offset + p.value_offset))).unwrap_or("");
                if let Some(c) = ps.iter().find(|p| p.name == "Constant" && p.size == 12) {
                    let o = e.serial_offset + c.value_offset;
                    let (cr, cg, cb) = (read_f32_le(&bu.file_bytes, o), read_f32_le(&bu.file_bytes, o + 4), read_f32_le(&bu.file_bytes, o + 8));
                    if pnm == "CustomColor" {
                        assert!(cr < 0.03 && cg < 0.03 && cb < 0.03, "Outer flame must be Black, got ({},{},{})", cr, cg, cb);
                        saw_outer = true;
                    } else if pnm == "InnerColor" {
                        assert!(cb > 3.0 && cg > 1.8 && cr < 0.3, "Inner core must be HDR 1.5x Sky Blue, got ({},{},{})", cr, cg, cb);
                        saw_inner = true;
                    }
                }
            }
        }
        assert!(saw_outer && saw_inner, "Both CustomColor and InnerColor must be independently painted");
    }

    // 9B. Tunica Two-Tone (Black spokes + Gold Rim Lip)
    if let Some(tunica) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("WHEEL_Atlantis_SF.upk")) {
        let two_tone_tun = MultiTonePaintOptions {
            primary: Some(p_blk.clone()),
            secondary: Some(PaintChannelOverride {
                param_name: "RimColor".into(),
                label: "Rim Lip".into(),
                color: p_gold.clone(),
            }),
            glow_scale: 1.0,
        };
        swap_item_packages_with_paint_options(&cooked_sb, tunica, tunica, &two_tone_tun, false)
            .expect("Two-Tone Tunica");
        let tp = cooked_sb.join(&tunica.asset_package);
        verify_written_upk(&fs::read(&tp).unwrap(), &tp, Some(&tunica.asset_path)).expect("Two-Tone Tunica self-check");
        let (tu, _) = unpack_upk_from_disk(&tp).unwrap();
        let cc = read_mic_vpv(&tu, "mic_wheel_tunica_standard", "CustomColor").expect("Two-Tone Tunica CustomColor");
        let rc = read_mic_vpv(&tu, "mic_wheel_tunica_standard", "RimColor").expect("Two-Tone Tunica RimColor");
        assert!(cc.0 < 0.03 && cc.1 < 0.03 && cc.2 < 0.03, "Tunica spokes must be Black, got {:?}", cc);
        assert!(rc.0 > 0.75 && rc.1 > 0.50 && rc.2 < 0.25, "Tunica Rim Lip must be Gold, got {:?}", rc);
    }

    // 9C. Dueling Dragons Two-Tone (Crimson Dragon 1 + Titanium White Dragon 2)
    if let Some(dd) = catalog.iter().find(|i| i.asset_package.eq_ignore_ascii_case("explosion_Dragon_SF.upk")) {
        let two_tone_dd = MultiTonePaintOptions {
            primary: Some(p_crim.clone()),
            secondary: Some(PaintChannelOverride {
                param_name: "DragonColorSecond".into(),
                label: "Dragon 2".into(),
                color: p_tw.clone(),
            }),
            glow_scale: 1.0,
        };
        swap_item_packages_with_paint_options(&cooked_sb, dd, dd, &two_tone_dd, false)
            .expect("Two-Tone Dueling Dragons");
        let dp = cooked_sb.join(&dd.asset_package);
        verify_written_upk(&fs::read(&dp).unwrap(), &dp, Some(&dd.asset_path)).expect("Two-Tone Dueling Dragons self-check");
        let (du, _) = unpack_upk_from_disk(&dp).unwrap();
        let d1 = read_mic_vpv(&du, "dragon_mat_inst", "DragonColor").expect("Dragon 1");
        let d2 = read_mic_vpv(&du, "dragon_mat_03_inst", "DragonColorSecond").expect("Dragon 2");
        assert!(d1.0 > 0.55 && d1.1 < 0.02 && d1.2 < 0.02, "Dragon 1 must be Crimson, got {:?}", d1);
        assert!(d2.0 > 0.80 && d2.1 > 0.80 && d2.2 > 0.80, "Dragon 2 must be Titanium White, got {:?}", d2);
    }

    let _ = fs::remove_dir_all(&sandbox);
}
