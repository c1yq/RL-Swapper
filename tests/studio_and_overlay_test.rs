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
use rl_swapper::overlay::{
    build_player_tracker_url, is_stats_api_enabled_in_text, parse_match_stats_packet,
    patch_stats_api_ini_text, MatchStateSnapshot, TrackerProvider,
};
use rl_swapper::studio_builders::{
    build_custom_hud, generate_builtin_ball_look_for_cooked, generate_procedural_sky,
    inject_custom_antenna_flag, inject_custom_ball_all_modes, inject_custom_loading_screen,
    inject_custom_sky_into_arena, HudStudioConfig,
};
use rl_swapper::upk_engine::{
    detect_car_uv_label, discover_rl_installations, find_export_properties, load_catalog_items,
    official_paints, parse_epic_launcher_installed_dat, parse_steam_library_folders_vdf,
    read_i32_le, swap_item_packages_with_options, unpack_upk_from_disk, verify_written_upk,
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

    let ini = "[TAGame.MatchStatsExporter_TA]\r\nPort=49123\r\nPacketSendRate=0\r\n";
    let patched = patch_stats_api_ini_text(ini, 49123);
    assert!(is_stats_api_enabled_in_text(&patched));

    let mut snap = MatchStateSnapshot::default();
    assert!(parse_match_stats_packet(
        &mut snap,
        r#"{"TimeSeconds":215,"Teams":[{"TeamNum":0,"Score":2},{"TeamNum":1,"Score":1}],"Players":[{"Name":" GarrettG ","PrimaryId":"76561198040631598","Platform":"Steam","TeamNum":0,"Score":480,"Goals":2,"Assists":0,"Saves":1,"Shots":4,"bBot":false}]}"#
    ));
    assert!(snap.in_match);
    let url = build_player_tracker_url(&snap.players[0], TrackerProvider::RlTrackerNetwork).unwrap();
    assert!(url.contains("/steam/76561198040631598/overview"));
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

    // 1. Custom HUD: capture BEFORE dims of all BoostMeter_* exports, run build_custom_hud, verify EXACT dims preserved!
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
    let (_, hud_pkgs) = build_custom_hud(&cooked_sb, &hud_cfg).expect("Build Custom HUD");
    assert!(hud_pkgs.len() >= 2);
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
    // Verify Scoreboard MatchTimer_Background & TeamScoreView_Background actually drew vivid accent borders
    // along their opaque sprite silhouette (not hidden in transparent padding)!
    let (score_u, _) = unpack_upk_from_disk(&cooked_sb.join("GFX_HudMatchInfo_SF.upk")).unwrap();
    for sb_nm in ["MatchTimer_Background", "TeamScoreView_Background"] {
        let sb_i = score_u
            .exports
            .iter()
            .position(|e| {
                score_u.export_class_name(e) == "Texture2D"
                    && score_u.resolve_name(e.object_name).eq_ignore_ascii_case(sb_nm)
            })
            .expect("Scoreboard Texture2D");
        let sb_im = decode_texture2d_export(&score_u, sb_i, None).expect("Decode patched scoreboard sprite");
        let bright_mint = sb_im
            .pixels()
            .filter(|p| p.0[3] > 180 && p.0[1] > 180 && p.0[1] > p.0[0].saturating_add(40))
            .count();
        assert!(
            bright_mint >= 200,
            "{} must draw crisp visible Cyber Mint accent border pixels on opaque silhouette (got {})",
            sb_nm,
            bright_mint
        );
    }
    // Verify `Startup.upk` (`gfx_shared.*` Scoreboard & TeamPanel sprites) patched cleanly in-place!
    assert!(
        hud_pkgs.iter().any(|p| p.eq_ignore_ascii_case("Startup.upk")),
        "build_custom_hud with enable_score=true must also patch Startup.upk gfx_shared scoreboard sprites"
    );
    let (startup_u, _) = unpack_upk_from_disk(&cooked_sb.join("Startup.upk")).unwrap();
    for st_nm in ["TeamPanel", "Scoreboard_PlayerStrip"] {
        let st_i = startup_u
            .exports
            .iter()
            .position(|e| {
                startup_u.export_class_name(e) == "Texture2D"
                    && startup_u.resolve_name(e.object_name).eq_ignore_ascii_case(st_nm)
            })
            .expect("Startup.upk gfx_shared scoreboard Texture2D");
        let st_im = decode_texture2d_export(&startup_u, st_i, None).expect("Decode patched Startup.upk scoreboard sprite");
        let bright_mint = st_im
            .pixels()
            .filter(|p| p.0[3] > 180 && p.0[1] > 180 && p.0[1] > p.0[0].saturating_add(40))
            .count();
        assert!(
            bright_mint >= 200,
            "Startup.upk {} must draw crisp visible Cyber Mint border pixels (got {})",
            st_nm,
            bright_mint
        );
    }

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

    // 3. Custom Antenna Flag: verify 512x1024 rotated flag + pole sleeve
    let flag_img = RgbaImage::from_pixel(256, 256, Rgba([112, 243, 152, 255]));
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
    assert_eq!((fsx, fsy), (512, 1024));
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
        assert_eq!((ssx, ssy), (1024, 512));
        assert!(s_inline);
        assert!(decode_texture2d_export(&pk_u, sky_tex_i, None).is_some(), "Sky_D must decode cleanly");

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

    let _ = fs::remove_dir_all(&sandbox);
}
