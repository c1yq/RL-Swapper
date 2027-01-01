//! End-to-end regressions use an isolated hub and tiny stand-in game files.
use super::*;
use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};

fn cooked(tag: &str) -> PathBuf {
    let dir = test_hub()
        .join("Epic Games")
        .join(tag)
        .join("TAGame/CookedPCConsole");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample(name: &str, value: u8) -> LoadoutPreset {
    let image = RgbaImage::from_pixel(4, 4, image::Rgba([value, 0, 0, 255]));
    LoadoutPreset {
        name: name.into(),
        custom_pfp: Some(PresetCustomPfp {
            border_pkg: "Avatar.upk".into(),
            border_desc: "Avatar".into(),
            image_png_b64: encode_rgba_to_b64_png(&image).unwrap(),
        }),
        ..Default::default()
    }
}

fn broken_banner(preset: &mut LoadoutPreset) {
    preset.custom_banner = Some(PresetCustomBanner {
        banner_pkg: "Banner.upk".into(),
        banner_desc: "Banner".into(),
        image_png_b64: "broken base64!".into(),
        player_name: String::new(),
        bake_name: false,
    });
}

#[test]
fn failed_save_preserves_the_previous_image_and_user_files() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_hub();
    let original = sample("Safe overwrite", 10);
    let path = save_preset_to_folder(&original).unwrap();
    fs::write(path.join("notes.txt"), b"mine").unwrap();
    let before = fs::read(path.join("pfp.png")).unwrap();
    let json = fs::read(path.join("preset.json")).unwrap();
    let mut next = sample("Safe overwrite", 20);
    broken_banner(&mut next);
    assert!(save_preset_to_folder(&next).is_none());
    assert_eq!(fs::read(path.join("preset.json")).unwrap(), json);
    assert_eq!(fs::read(path.join("pfp.png")).unwrap(), before);
    assert_eq!(fs::read(path.join("notes.txt")).unwrap(), b"mine");
}

#[test]
fn mid_commit_failure_rolls_back_images_then_allows_a_retry() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_hub();
    let original = sample("Rollback", 10);
    let dir = save_preset_to_folder(&original).unwrap();
    let before = fs::read(dir.join("pfp.png")).unwrap();
    let json = fs::read(dir.join("preset.json")).unwrap();
    // The avatar has already been replaced when the banner hits an obstruction.
    let mut next = sample("Rollback", 20);
    broken_banner(&mut next);
    next.custom_banner.as_mut().unwrap().image_png_b64 =
        next.custom_pfp.as_ref().unwrap().image_png_b64.clone();
    fs::create_dir(dir.join("banner.png")).unwrap();
    assert!(save_preset_to_folder(&next).is_none());
    assert_eq!(fs::read(dir.join("pfp.png")).unwrap(), before);
    assert_eq!(fs::read(dir.join("preset.json")).unwrap(), json);
    fs::remove_dir(dir.join("banner.png")).unwrap();
    assert_eq!(save_preset_to_folder(&next).unwrap(), dir);
    assert_ne!(fs::read(dir.join("pfp.png")).unwrap(), before);
    assert!(load_preset_from_folder(&dir)
        .unwrap()
        .custom_banner
        .is_some());
}

#[test]
fn preset_overwrite_and_delete_preserve_unmanaged_files_and_folders() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_hub();
    let name = "Keep my drafts";
    let dir = save_preset_to_folder(&sample(name, 10)).unwrap();
    fs::create_dir(dir.join("drafts")).unwrap();
    fs::write(dir.join("drafts/notes.txt"), b"mine").unwrap();
    fs::write(dir.join("banner.png"), b"my untracked banner").unwrap();
    save_preset_to_folder(&sample(name, 11)).unwrap();
    assert!(delete_preset_files(name).unwrap());
    assert!(!dir.join("preset.json").exists());
    assert!(!dir.join("pfp.png").exists());
    assert_eq!(
        fs::read(dir.join("banner.png")).unwrap(),
        b"my untracked banner"
    );
    assert_eq!(fs::read(dir.join("drafts/notes.txt")).unwrap(), b"mine");
    assert!(save_preset_to_folder(&sample(name, 12)).is_none());
    assert!(delete_preset_files(name).is_err());
}

#[test]
fn missing_studio_media_stops_save_and_reapply_but_muted_audio_needs_no_source() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("missing-studio");
    let mut app = make_test_gui(&dir);
    app.state.active_studio.pfp = Some(ActiveCustomPfpRef {
        image_file: "missing.png".into(),
        ..Default::default()
    });
    assert!(app
        .build_preset_from_active("p")
        .unwrap_err()
        .contains("missing.png"));
    app.reapply_all_active_swaps();
    assert!(!app.is_busy && app.status_is_error);
    app.state.active_studio.pfp = None;
    app.state
        .active_studio
        .custom_audio
        .push(ActiveCustomAudioEntry {
            source_file: dir.join("missing.wav").to_string_lossy().into_owned(),
            ..Default::default()
        });
    assert!(app
        .build_preset_from_active("p")
        .unwrap_err()
        .contains("missing.wav"));
    app.reapply_all_active_swaps();
    assert!(!app.is_busy && app.status_is_error && app.status_text.contains("missing.wav"));
    app.state.active_studio.custom_audio[0].muted = true;
    assert!(app.build_preset_from_active("p").unwrap().custom_audio[0].muted);
}

#[test]
fn saving_the_same_image_repairs_truncated_studio_cache() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_hub();
    let img = RgbaImage::from_pixel(5, 5, image::Rgba([1, 2, 3, 255]));
    let name = save_studio_png_file("cache-test.png", &img, 32).unwrap();
    fs::write(active_studio_dir().join(&name), b"bad").unwrap();
    assert!(load_studio_png_b64(&name).is_err());
    assert_eq!(
        save_studio_png_file("cache-test.png", &img, 32).unwrap(),
        name
    );
    assert_eq!(load_studio_png_rgba(&name).unwrap(), img);
}

#[test]
fn shared_ini_and_deleted_presets_do_not_resurface_when_switching_installs() {
    let mut state = AppPersistentState::default();
    state.select_install("epic".into());
    state.active_preset_name = Some("Main".into());
    for key in ["a.upk", "tainput.ini"] {
        state
            .active_swaps
            .insert(key.into(), ActiveSwapRecord::default());
        state.swap_history.push(key.into());
        state.current_hashes.insert(key.into(), "test".into());
    }
    state.select_install("steam".into());
    state.invalidate_shared_config("tainput.ini");
    state.select_install("epic".into());
    assert!(state.active_preset_name.is_none());
    assert_eq!(state.swap_history, vec!["a.upk"]);
    assert!(state.active_swaps.contains_key("a.upk"));
    assert!(!state.active_swaps.contains_key("tainput.ini"));
    assert!(!state.current_hashes.contains_key("tainput.ini"));
    state.active_preset_name = Some("Main".into());
    state.select_install("steam".into());
    state.active_preset_name = Some("Other".into());
    state.invalidate_preset("MAIN");
    assert_eq!(state.active_preset_name.as_deref(), Some("Other"));
    state.select_install("epic".into());
    assert!(state.active_preset_name.is_none());
}

#[test]
fn choosing_an_install_root_finds_packages_and_rejects_an_unrelated_folder() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("install-picker-a");
    let second = cooked("install-picker-b");
    let unrelated = test_hub().join("unrelated");
    fs::create_dir_all(&unrelated).unwrap();
    let mut app = make_test_gui(&dir);
    app.apply_cooked_dir(second.parent().unwrap().parent().unwrap().to_path_buf());
    assert_eq!(Path::new(&app.cooked_dir), second);
    app.apply_cooked_dir(unrelated);
    assert!(app.status_is_error);
    assert_eq!(Path::new(&app.cooked_dir), second);
    app.apply_cooked_dir(dir.parent().unwrap().to_path_buf());
    assert_eq!(Path::new(&app.cooked_dir), dir);
}

#[test]
fn config_refresh_keeps_drafts_and_exposes_a_backup_without_the_live_ini() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("missing-config");
    let mut app = make_test_gui(&dir);
    let input = ta_input_ini_path().unwrap();
    assert!(input.starts_with(test_hub()));
    fs::create_dir_all(input.parent().unwrap()).unwrap();
    fs::write(&input, b"[TAGame.PlayerInput_TA]\r\nTapTime=0.25\r\n").unwrap();
    app.inp_cfg.tap_time = 0.41;
    app.refresh_config_status(false);
    assert_eq!(app.inp_cfg.tap_time, 0.41);
    let backup = ta_input_bak_path(&input);
    fs::rename(&input, &backup).unwrap();
    app.refresh_config_status(true);
    assert!(!app.inp_ini_exists && app.inp_has_backup);
    app.restore_target_pkg("TAInput.ini", "Controls");
    assert!(app.inp_ini_exists && !app.inp_has_backup);
    assert_eq!(app.inp_cfg.tap_time, 0.25);
}

#[test]
fn corrupt_settings_are_never_saved_as_default_preset_values() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = make_test_gui(&cooked("corrupt-preset-settings"));
    let input = ta_input_ini_path().unwrap();
    let graphics = ta_system_settings_path().unwrap();
    assert!(input.starts_with(test_hub()) && graphics.starts_with(test_hub()));
    fs::create_dir_all(input.parent().unwrap()).unwrap();
    let original = [&input, &graphics].map(|p| fs::read(p).ok());
    app.inp_has_backup = true;
    fs::write(&input, b"[TAGame.PlayerInput_TA]\nTapTime=0.25\xff").unwrap();
    let bad_input = app.build_preset_from_active("Broken controls").is_err();
    fs::write(&input, b"[TAGame.PlayerInput_TA]\nTapTime=NaN").unwrap();
    let nan_input = app.build_preset_from_active("Invalid number").is_err();
    app.inp_has_backup = false;
    app.gfx_has_backup = true;
    fs::write(&graphics, b"; [SystemSettings]\n[Other]\nBad=True").unwrap();
    let bad_graphics = app.build_preset_from_active("Broken graphics").is_err();
    app.inp_has_backup = true;
    fs::write(&input, b"[TAGame.PlayerInput_TA]\nTapTime=0.41 ; timing\n[Engine.PlayerInput]\nbEnableMouseSmoothing=True // enabled").unwrap();
    fs::write(
        &graphics,
        b"[SystemSettings]\nScreenPercentage=83 # scale\nDynamicLights=True ; day",
    )
    .unwrap();
    let valid = app.build_preset_from_active("Annotated settings");
    for (p, bytes) in [&input, &graphics].into_iter().zip(original) {
        if let Some(data) = bytes {
            fs::write(p, data).unwrap();
        } else {
            fs::remove_file(p).unwrap();
        }
    }
    assert!(bad_input && nan_input && bad_graphics);
    let valid = valid.unwrap();
    let input = valid.input_cfg.unwrap();
    let graphics = valid.graphics_cfg.unwrap();
    assert_eq!(input.tap_time, 0.41);
    assert!(!input.raw_mouse_input && !graphics.dark_lighting);
    assert_eq!(graphics.screen_percentage, 83);
}

#[test]
fn parked_workshop_map_stays_protected_until_its_installation_restores_it() {
    let mut state = AppPersistentState::default();
    state.select_install("epic".into());
    state.active_studio.workshop_map_id = Some("Rings".into());
    state.select_install("steam".into());
    assert!(state.uses_workshop_map("rings"));
    assert!(!state.uses_workshop_map("other"));
    state.select_install("epic".into());
    state.active_studio.workshop_map_id = None;
    assert!(!state.uses_workshop_map("rings"));
}

#[test]
fn failed_import_can_be_retried_under_the_original_name() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("import-retry");
    let mut pr = sample("Import retry", 10);
    broken_banner(&mut pr);
    let file = dir.join("retry.rlpack");
    export_rlpack_file(&pr, &file).unwrap();
    let mut pack = Pack::scan(Source::Import(file), &dir, &HashMap::new(), &[]).unwrap();
    assert!(save_import(&mut pack, &[]).is_err());
    assert!(!preset_folder_for_name(&pr.name).exists());
}

#[test]
fn modified_pack_cannot_be_saved_using_the_previous_review() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("stale-import");
    let path = dir.join("review.rlpack");
    let name = "Replaced externally";
    export_rlpack_file(&sample(name, 8), &path).unwrap();
    let mut pack = Pack::scan(Source::Import(path.clone()), &dir, &HashMap::new(), &[]).unwrap();
    export_rlpack_file(&sample(name, 9), &path).unwrap();
    assert!(save_import(&mut pack, &[]).is_err());
    assert!(!preset_folder_for_name(name).exists());
}

#[test]
fn equal_size_ini_change_with_preserved_timestamp_invalidates_review() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("ini-watch");
    let path = dir.join("TAInput.ini");
    fs::write(&path, b"TapTime=0.1").unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    let mut w = Watch::default();
    w.add(&path);
    fs::write(&path, b"TapTime=0.2").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert!(w.check().is_err());
}

#[test]
fn reset_checks_all_sources_before_it_restores_any_files() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("reset-preflight");
    let mut app = make_test_gui(&dir);
    for name in ["Coalesced_DEU.bin", "Coalesced_FRA.bin"] {
        let path = dir.join(name);
        fs::write(&path, b"original language fixture").unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&path, b"modified language").unwrap();
        app.record_swap(ActiveSwapRecord {
            target_pkg: name.into(),
            kind: "TEXT".into(),
            ..Default::default()
        });
    }
    let changed = dir.join("Coalesced_FRA.bin");
    fs::write(&changed, b"external game update").unwrap();
    app.reset_all_swaps();
    loop {
        match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
            WorkerEvent::OperationDone {
                success,
                cleared_pkgs,
                message,
                ..
            } => {
                assert!(!success && cleared_pkgs.is_empty(), "{message}");
                assert!(message.contains("Coalesced_FRA.bin"));
                break;
            }
            WorkerEvent::WorkerPanicked(e) => panic!("{e}"),
            _ => {}
        }
    }
    assert_eq!(
        fs::read(dir.join("Coalesced_DEU.bin")).unwrap(),
        b"modified language"
    );
    assert_eq!(fs::read(changed).unwrap(), b"external game update");
}

#[test]
fn failed_map_reset_retains_its_verified_textures() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("map-restore");
    let mut app = make_test_gui(&dir);
    fs::write(dir.join(WORKSHOP_SAFE_SLOT), b"map with no verified backup").unwrap();
    app.record_swap(ActiveSwapRecord {
        target_pkg: WORKSHOP_SAFE_SLOT.into(),
        kind: "WORKSHOP".into(),
        ..Default::default()
    });
    let extra = dir.join("Map_extra.tfc");
    fs::write(&extra, b"map texture").unwrap();
    app.state
        .track_extra(&app.cooked_dir, "Map_extra.tfc".into());
    app.reset_all_swaps();
    loop {
        match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
            WorkerEvent::OperationDone {
                success,
                cleared_pkgs,
                ..
            } => {
                assert!(!success && cleared_pkgs.is_empty());
                break;
            }
            WorkerEvent::WorkerPanicked(e) => panic!("{e}"),
            _ => {}
        }
    }
    assert!(
        extra.is_file(),
        "restore failed but the map lost its textures"
    );
}

#[test]
fn underpass_restore_and_undo_preserve_the_loaded_map_while_rl_is_running() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("workshop-restore-guard");
    let mut app = make_test_gui(&dir);
    let path = dir.join(WORKSHOP_SAFE_SLOT);
    let original = b"\xc1\x83\x2a\x9eUNCHANGED_ARENA_FILE_0000000000000000000000000000";
    fs::write(&path, original).unwrap();
    for data in [b"workshop map 1", b"workshop map 2"] {
        rl_swapper::upk_engine::commit_swapped_bytes(&path, data).unwrap();
        app.record_swap(ActiveSwapRecord {
            target_pkg: WORKSHOP_SAFE_SLOT.into(),
            kind: "WORKSHOP".into(),
            ..Default::default()
        });
    }
    app.rl_running = true;
    app.undo_last_swap();
    assert!(app.status_is_error, "Undo ran while the game was open");
    app.restore_target_pkg(WORKSHOP_SAFE_SLOT, "Underpass");
    assert_eq!(fs::read(&path).unwrap(), b"workshop map 2");
    assert!(app.peek_next_undo_rec().is_some());
    app.rl_running = false;
    app.undo_last_swap();
    assert_eq!(fs::read(&path).unwrap(), b"workshop map 1");
    app.restore_target_pkg(WORKSHOP_SAFE_SLOT, "Underpass");
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn workshop_refresh_preserves_the_same_listing_across_reordering_and_removal() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = make_test_gui(&cooked("online-selection"));
    let listing = |name: &str| OnlineWorkshopItem {
        name: name.into(),
        download_url: format!("https://example.test/{name}"),
        source: "Example".into(),
        thumb_url: None,
        short_desc: String::new(),
        likes: 0,
        downloads: 0,
        direct_download: true,
    };
    app.workshop_online_items = vec![listing("one"), listing("two")];
    app.workshop_selected_online_idx = Some(1);
    app.tx
        .send(WorkerEvent::WorkshopCatalogDone(Ok(vec![
            listing("two"),
            listing("one"),
        ])))
        .unwrap();
    app.drain_worker_events(&egui::Context::default());
    assert_eq!(app.workshop_selected_online_idx, Some(0));
    app.tx
        .send(WorkerEvent::WorkshopCatalogDone(Ok(vec![listing("one")])))
        .unwrap();
    app.drain_worker_events(&egui::Context::default());
    assert!(app.workshop_selected_online_idx.is_none());
}

#[test]
fn failed_foreground_operation_does_not_cancel_unrelated_background_jobs() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = make_test_gui(&cooked("failed-foreground"));
    app.is_busy = true;
    app.replays_loading = true;
    app.update_checking = true;
    app.workshop_online_loading = true;
    app.pending_color_profiles.insert("job".into());
    app.tx
        .send(WorkerEvent::WorkerPanicked("Swap failed".into()))
        .unwrap();
    app.drain_worker_events(&egui::Context::default());
    assert!(!app.is_busy && app.status_is_error);
    assert!(app.replays_loading && app.update_checking && app.workshop_online_loading);
    assert!(app.pending_color_profiles.contains("job"));
}

#[test]
fn old_audio_and_icons_cannot_change_pending_work_for_a_new_install() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = make_test_gui(&cooked("old-preview"));
    let old_preview = app.audio_preview_gen;
    let old_install = app.cooked_dir_gen;
    app.invalidate_caches();
    app.audio_loading_preview_key = Some("new".into());
    app.pending_icons.insert("item".into());
    app.tx
        .send(WorkerEvent::AudioPreviewReady {
            gen: old_preview,
            key: "old".into(),
            stream_idx: 0,
            res: Ok((
                vec![],
                0.0,
                Some(("engine".into(), "OldInstall.bnk".into())),
            )),
        })
        .unwrap();
    app.tx
        .send(WorkerEvent::IconReady {
            cooked_dir_gen: old_install,
            cache_key: "item".into(),
            rgba: RgbaImage::new(1, 1),
        })
        .unwrap();
    app.drain_worker_events(&egui::Context::default());
    assert!(app.pending_icons.contains("item"));
    assert!(!app.audio_pkg_bnk_cache.contains_key("engine"));
    assert_eq!(app.audio_loading_preview_key.as_deref(), Some("new"));
}

#[test]
fn manual_swap_and_undo_invalidate_the_active_badge() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("badge");
    let mut app = make_test_gui(&dir);
    app.state.active_preset_name = Some("First".into());
    app.record_swap(ActiveSwapRecord {
        target_pkg: "A.upk".into(),
        ..Default::default()
    });
    assert!(app.state.active_preset_name.is_none());
    let file = dir.join("Coalesced_DEU.bin");
    fs::write(&file, b"original text file for tests").unwrap();
    rl_swapper::upk_engine::commit_swapped_bytes(&file, b"edited text").unwrap();
    app.record_swap(ActiveSwapRecord {
        target_pkg: "Coalesced_DEU.bin".into(),
        kind: "TEXT".into(),
        ..Default::default()
    });
    app.state.active_preset_name = Some("Second".into());
    app.undo_last_swap();
    assert!(!app.status_is_error, "{}", app.status_text);
    assert!(app.state.active_preset_name.is_none());
    assert!(app.state.active_swaps.contains_key("a.upk"));
}

#[test]
fn revision_undo_refreshes_game_text_and_preserves_unrelated_changes() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("text-revision");
    let mut app = make_test_gui(&dir);
    let target = "Coalesced_FRA.bin";
    let p = dir.join(target);
    fs::write(&p, b"original game text file").unwrap();
    for data in ["first", "second"] {
        rl_swapper::upk_engine::commit_swapped_bytes(&p, data.as_bytes()).unwrap();
        app.record_swap(ActiveSwapRecord {
            target_pkg: target.into(),
            kind: "TEXT".into(),
            ..Default::default()
        });
    }
    app.coalesced_selected_file = target.into();
    app.coalesced_load_attempted = true;
    app.pfp_custom_path = "Unsaved draft".into();
    app.sky_brightness = 0.6;
    let old = app.coalesced_rev;
    app.undo_last_swap();
    assert!(!app.status_is_error, "{}", app.status_text);
    assert_eq!(fs::read(p).unwrap(), b"first");
    assert!(!app.coalesced_load_attempted && app.coalesced_rev != old);
    assert_eq!(app.pfp_custom_path, "Unsaved draft");
    assert_eq!(app.sky_brightness, 0.6);
}

#[test]
fn malformed_ini_backup_keeps_undo_available_for_retry() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("malformed-ini");
    let mut app = make_test_gui(&dir);
    let input = ta_input_ini_path().unwrap();
    assert!(input.starts_with(test_hub()));
    let backup = ta_input_bak_path(&input);
    fs::create_dir_all(input.parent().unwrap()).unwrap();
    fs::create_dir(&backup).unwrap();
    app.record_swap(ActiveSwapRecord {
        target_pkg: "TAInput.ini".into(),
        ..Default::default()
    });
    app.undo_last_swap();
    assert!(app.status_is_error);
    assert!(app.state.active_swaps.contains_key("tainput.ini"));
    assert_eq!(app.state.swap_history.last().unwrap(), "tainput.ini");
    fs::remove_dir(&backup).unwrap();
    let original = b"[TAGame.PlayerInput_TA]\r\nTapTime=0.25\r\n";
    fs::write(&backup, original).unwrap();
    app.undo_last_swap();
    assert!(!app.status_is_error, "{}", app.status_text);
    assert!(!app.state.active_swaps.contains_key("tainput.ini"));
    assert!(app.inp_ini_exists && !app.inp_has_backup);
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
fn undo_restores_paired_sky_and_lighting_revisions_in_order() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("sky-revisions");
    let mut app = make_test_gui(&dir);
    let sky = "ARC_Sky.upk";
    let companion = sky_lighting_companion_pkg(sky).unwrap();
    for version in [1, 2] {
        for name in [companion, sky] {
            let path = dir.join(name);
            if version == 1 {
                fs::write(
                    &path,
                    b"\xc1\x83\x2a\x9eUNCHANGED_ARENA_FILE_0000000000000000000000000000",
                )
                .unwrap();
            }
            let bytes = format!("{name}-{version}");
            rl_swapper::upk_engine::commit_swapped_bytes(&path, bytes.as_bytes()).unwrap();
            app.record_swap(ActiveSwapRecord {
                kind: "SKY".into(),
                target_pkg: name.into(),
                ..Default::default()
            });
        }
    }
    app.undo_last_swap();
    assert!(!app.status_is_error, "{}", app.status_text);
    for name in [sky, companion] {
        assert_eq!(
            fs::read(dir.join(name)).unwrap(),
            format!("{name}-1").as_bytes()
        );
    }
    assert_eq!(app.peek_next_undo_rec().unwrap().target_pkg, sky);
    app.undo_last_swap();
    assert!(!app.status_is_error, "{}", app.status_text);
    assert!(app.state.active_swaps.is_empty());
}

#[test]
fn undo_does_not_split_a_sky_and_broken_lighting_backup() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = cooked("sky-pair");
    let mut app = make_test_gui(&dir);
    let sky = "ARC_Sky.upk";
    let companion = sky_lighting_companion_pkg(sky).unwrap();
    for name in [companion, sky] {
        let path = dir.join(name);
        fs::write(
            &path,
            b"\xc1\x83\x2a\x9eUNCHANGED_ARENA_FILE_0000000000000000000000000000",
        )
        .unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&path, b"modified sky").unwrap();
        app.record_swap(ActiveSwapRecord {
            kind: "SKY".into(),
            target_pkg: name.into(),
            ..Default::default()
        });
    }
    fs::write(dir.join(companion), b"updated externally").unwrap();
    let history = app.state.swap_history.clone();
    app.undo_last_swap();
    assert!(app.status_is_error, "{}", app.status_text);
    assert_eq!(app.state.swap_history, history);
    assert_eq!(fs::read(dir.join(sky)).unwrap(), b"modified sky");
    assert_eq!(
        fs::read(dir.join(companion)).unwrap(),
        b"updated externally"
    );
}
