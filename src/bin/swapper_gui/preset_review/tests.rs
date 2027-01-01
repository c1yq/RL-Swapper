use super::*;
use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};

fn fixture(id: &str) -> (PathBuf, LoadoutPreset) {
    test_hub();
    let input = ta_input_ini_path().unwrap();
    assert!(input.starts_with(test_hub()));
    fs::create_dir_all(input.parent().unwrap()).unwrap();
    fs::write(input, b"[TAGame.PlayerInput_TA]\r\nTapTime=0.5\r\n").unwrap();
    let dir = test_hub()
        .join("Epic Games")
        .join(id)
        .join("TAGame/CookedPCConsole");
    fs::create_dir_all(&dir).unwrap();
    let mut preset = LoadoutPreset {
        name: "My Preset".into(),
        input_cfg: Some(InputIniSettings {
            trigger_deadzone: 0.05,
            ..Default::default()
        }),
        graphics_cfg: Some(GraphicsIniSettings {
            screen_percentage: 80,
            ..Default::default()
        }),
        workshop_map_id: Some("Missing training map".into()),
        ..Default::default()
    };
    for (slot, from, to) in [
        ("Body", "Octane", "Fennec"),
        ("Wheels", "OEM", "Cristiano"),
        ("Engine Audio", "Dominus", "Fennec"),
    ] {
        let donor = format!("{slot}_{to}.upk");
        let target = format!("{slot}_{from}.upk");
        fs::write(dir.join(&donor), b"donor").unwrap();
        fs::write(dir.join(&target), b"target").unwrap();
        preset.item_swaps.push(ActiveSwapRecord {
            slot: slot.into(),
            kind: "ITEM".into(),
            donor_pkg: donor,
            target_pkg: target,
            target_desc: from.into(),
            donor_desc: to.into(),
            ..Default::default()
        });
    }
    (dir, preset)
}

fn scan(dir: &Path, pr: &LoadoutPreset) -> Pack {
    let path = dir.join("sample.rlpack");
    export_rlpack_file(pr, &path).unwrap();
    Pack::scan(Source::Import(path), dir, &HashMap::new(), &[]).unwrap()
}

#[test]
fn merge_keeps_choices_and_clean_requires_every_dependency() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("merge");
    pr.item_swaps[0].kind = "PAINT".into();
    pr.item_swaps[0].second_paint_hex = Some("112233".into());
    let mut pack = scan(&dir, &pr);
    assert_eq!(pack.rows.len(), 6);
    assert_eq!(
        pack.rows.iter().map(|r| r.checked).collect::<Vec<_>>(),
        [true, true, false, false, false, false]
    );
    assert!(pack.reason().is_none());
    pack.clean = true;
    pack.confirmed = true;
    pack.reset = Some(Ok(Reset::default()));
    assert!(pack.reason().unwrap().contains("Missing training map"));
    pack.clean = false;
    let (filtered, mut run) = pack.prepare().unwrap();
    assert_eq!(filtered.item_swaps.len(), 2);
    assert_eq!(
        filtered.item_swaps[0].second_paint_hex.as_deref(),
        Some("112233")
    );
    assert!(
        filtered.graphics_cfg.is_none()
            && filtered.input_cfg.is_none()
            && filtered.workshop_map_id.is_none()
    );
    run.verify(&dir, &[], &[], &HashMap::new()).unwrap();
    assert_eq!(run.source.load().unwrap().item_swaps.len(), 3);
    let mut errors = vec![];
    run.record(1, &mut errors);
    errors.push("second write failed".into());
    run.record(1, &mut errors);
    let report = run.finish(&[], "");
    assert_eq!(report.summary(), "1 applied · 4 skipped · 1 failed");
    assert_eq!(report.entries[1].errors[0], "second write failed");
}

#[test]
fn stale_and_conflicting_targets_stop_before_writing() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("stale");
    let target = pr.item_swaps[0].target_pkg.clone();
    pr.item_swaps[1].target_pkg = target.to_ascii_uppercase();
    let mut pack = scan(&dir, &pr);
    assert!(pack.reason().unwrap().contains("Two choices"));
    pack.rows[1].checked = false;
    let (_, run) = pack.prepare().unwrap();
    fs::write(dir.join(&target), b"changed externally").unwrap();
    assert!(run.verify(&dir, &[], &[], &HashMap::new()).is_err());
    assert!(!bak_path_for(&dir.join(target)).exists());
    let mut pack = scan(&dir, &pr);
    for row in &mut pack.rows {
        row.checked = false;
    }
    assert!(pack.prepare().is_err());
}

#[test]
fn imported_media_and_linked_banks_cannot_escape_review() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("bank");
    fs::write(dir.join("Sounds.bnk"), b"bank").unwrap();
    pr.custom_pfp = Some(PresetCustomPfp {
        border_pkg: "../outside.upk".into(),
        border_desc: "Avatar".into(),
        image_png_b64: "broken".into(),
    });
    for id in 1..=2 {
        pr.custom_audio.push(PresetCustomAudioClip {
            target_bnk: "Sounds.bnk".into(),
            target_desc: "Jump".into(),
            category: "GAMEPLAY".into(),
            display_name: "Jump".into(),
            ext: "wav".into(),
            stream_index: None,
            target_wem_ids: vec![id],
            edits: Default::default(),
            muted: true,
            audio_b64: String::new(),
            source_file: Some("untrusted.wav".into()),
        });
    }
    let mut pack = scan(&dir, &pr);
    assert!(pack
        .preset
        .custom_audio
        .iter()
        .all(|ca| ca.source_file.is_none()));
    assert!(pack
        .rows
        .iter()
        .find(|r| r.part == Part::Avatar)
        .unwrap()
        .issue
        .is_some());
    for r in &mut pack.rows {
        r.checked = matches!(r.part, Part::Bank(_));
    }
    assert_eq!(pack.rows.iter().filter(|r| r.checked).count(), 1);
    let (filtered, mut run) = pack.prepare().unwrap();
    assert_eq!(filtered.custom_audio.len(), 2);
    assert!(filtered.custom_pfp.is_none());
    let mut errors = vec![];
    run.record(1, &mut errors);
    errors.push("partial".to_string());
    run.record(1, &mut errors);
    assert!(run.finish(&[], "").summary().ends_with("1 partial"));

    pr.custom_pfp.as_mut().unwrap().border_pkg = "Body_Octane.upk".into();
    pr.custom_audio[0].muted = false;
    let pack = scan(&dir, &pr);
    assert!(pack.rows.iter().any(|r| r
        .issue
        .as_ref()
        .is_some_and(|s| s.contains("Invalid avatar"))));
    assert!(pack.rows.iter().any(|r| r
        .issue
        .as_ref()
        .is_some_and(|s| s.contains("embedded audio"))));
}

#[test]
fn saving_a_copy_and_editing_png_requires_a_fresh_review() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("saved");
    pr.name = "My saved test preset".into();
    let png = RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]));
    pr.custom_pfp = Some(PresetCustomPfp {
        border_pkg: "Avatar.upk".into(),
        border_desc: "Avatar".into(),
        image_png_b64: encode_rgba_to_b64_png(&png).unwrap(),
    });
    let folder = save_preset_to_folder(&pr).unwrap();
    let before = fs::read(folder.join("preset.json")).unwrap();
    let mut pack = scan(&dir, &pr);
    assert_eq!(pack.name, "My saved test preset (2)");
    let copy = pack.name.clone();
    pack.name = pr.name.clone();
    assert!(save_import(&mut pack, &[]).is_err());
    pack.name = copy.clone();
    save_import(&mut pack, &[]).unwrap();
    assert_eq!(fs::read(folder.join("preset.json")).unwrap(), before);
    assert_eq!(
        load_preset_from_folder(&preset_folder_for_name(&copy))
            .unwrap()
            .workshop_map_id,
        pr.workshop_map_id
    );
    let saved = Pack::scan(Source::Saved(pr.name.clone()), &dir, &HashMap::new(), &[]).unwrap();
    let (_, run) = saved.prepare().unwrap();
    run.verify(&dir, &[], &[], &HashMap::new()).unwrap();
    fs::write(folder.join("pfp.png"), b"edited").unwrap();
    assert!(run
        .verify(&dir, &[], &[], &HashMap::new())
        .unwrap_err()
        .contains("images changed"));
}

fn review_result(app: &mut RLSwapperGui) {
    match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
        WorkerEvent::PresetReview(request, result) => app.review_event(request, *result),
        _ => panic!("expected a review event"),
    }
}

#[test]
fn queue_cancel_and_generation_change_discard_old_results() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, pr) = fixture("queued");
    let a = dir.join("first.json");
    let b = dir.join("second.rlpack");
    fs::write(&a, serde_json::to_vec(&pr).unwrap()).unwrap();
    export_rlpack_file(&pr, &b).unwrap();
    let mut app = make_test_gui(&dir);
    app.import_preset_file(&a);
    app.import_preset_file(&b);
    app.review.close();
    app.poll_review();
    review_result(&mut app);
    review_result(&mut app);
    let Some(Stage::Ready(pack)) = &app.review.stage else {
        panic!()
    };
    assert!(matches!(&pack.source,Source::Import(p) if p==&b));
    app.cooked_dir_gen += 1;
    assert!(app.review.stale(&app));
    app.poll_review();
    assert!(matches!(app.review.stage, Some(Stage::Loading)));
    review_result(&mut app);
    app.bump_swaps_revision();
    assert!(app.review.stale(&app));
    app.review.close();
    assert!(app.presets.is_empty());
    assert!(app.review.queue.is_empty());
}

#[test]
fn controls_only_worker_preserves_unselected_files_and_clean_lists_ini() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("controls");
    let input = ta_input_ini_path().unwrap();
    let graphics = ta_system_settings_path().unwrap();
    assert!(input.starts_with(test_hub()) && graphics.starts_with(test_hub()));
    fs::create_dir_all(input.parent().unwrap()).unwrap();
    fs::write(&input, b"[TAGame.PlayerInput_TA]\r\nTapTime=0.5\r\n").unwrap();
    let original = fs::read(&input).unwrap();
    fs::write(&graphics, b"[SystemSettings]\r\nScreenPercentage=100\r\n").unwrap();
    let other = fs::read(&graphics).unwrap();
    let mut pack = scan(&dir, &pr);
    for row in &mut pack.rows {
        row.checked = row.part == Part::Controls;
    }
    let (filtered, run) = pack.prepare().unwrap();
    let mut app = make_test_gui(&dir);
    app.apply_reviewed(filtered, run);
    loop {
        match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
            WorkerEvent::OperationDone {
                success,
                message,
                studio_delta,
                swapped_pkgs,
                ..
            } => {
                assert!(success, "{message}");
                assert_eq!(message, "1 applied · 5 skipped · 0 failed");
                assert_eq!(swapped_pkgs.len(), 1);
                let sd = studio_delta.unwrap();
                assert!(sd.input_synced && !sd.graphics_synced && sd.active_preset_name.is_none());
                break;
            }
            WorkerEvent::WorkerPanicked(e) => panic!("{e}"),
            _ => {}
        }
    }
    assert_ne!(fs::read(&input).unwrap(), original);
    assert_eq!(fs::read(ta_input_bak_path(&input)).unwrap(), original);
    assert_eq!(fs::read(&graphics).unwrap(), other);
    assert!(!ta_system_settings_bak_path(&graphics).exists());
    assert_eq!(fs::read(dir.join("Body_Octane.upk")).unwrap(), b"target");
    assert_eq!(
        fs::read(dir.join("Engine Audio_Dominus.upk")).unwrap(),
        b"target"
    );
    pr.input_cfg = None;
    pr.workshop_map_id = None;
    let mut clean = scan(&dir, &pr);
    clean.clean = true;
    let reset = Reset::inspect(&dir, vec![], &[], &HashMap::new()).unwrap();
    assert!(reset.restore.contains(&"TAInput.ini".to_string()));
    clean.reset = Some(Ok(reset));
    assert!(clean.reason().unwrap().contains("Confirm"));
    clean.confirmed = true;
    let (_, proof) = clean.prepare().unwrap();
    assert!(proof.verify(&dir, &[], &[], &HashMap::new()).is_err());
    restore_input_ini_backup().unwrap();
    assert_eq!(fs::read(&input).unwrap(), original);
}

#[test]
fn missing_input_cannot_start_a_clean_reset() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("missing-input");
    pr.workshop_map_id = None;
    let input = ta_input_ini_path().unwrap();
    assert!(input.starts_with(test_hub()));
    fs::remove_file(&input).unwrap();
    let mut pack = scan(&dir, &pr);
    assert!(pack.reason().is_none());
    pack.clean = true;
    pack.confirmed = true;
    pack.reset = Some(Ok(Reset::default()));
    assert!(pack.reason().unwrap().contains("TAInput.ini"));
    fs::write(&input, b"[Engine.PlayerInput]\r\n").unwrap();
    fs::write(
        ta_input_bak_path(&input),
        rl_swapper::input_ini::INPUT_INI_ABSENT_MARKER,
    )
    .unwrap();
    let mut clean = scan(&dir, &pr);
    clean.clean = true;
    clean.confirmed = true;
    clean.reset = Some(Reset::inspect(&dir, vec![], &[], &HashMap::new()));
    assert!(clean.reason().unwrap().contains("remove TAInput.ini"));
    fs::remove_file(ta_input_bak_path(&input)).unwrap();
}

#[test]
fn confirmed_clean_apply_of_saved_preset_restores_first_and_sets_badge() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut pr) = fixture("full-reset");
    pr.name = "Controls preset".into();
    pr.workshop_map_id = None;
    pr.item_swaps.clear();
    pr.graphics_cfg = None;
    let input = ta_input_ini_path().unwrap();
    let original = fs::read(&input).unwrap();
    apply_input_ini_settings(&InputIniSettings::default(), false).unwrap();
    save_preset_to_folder(&pr).unwrap();
    let mut pack = Pack::scan(Source::Saved(pr.name.clone()), &dir, &HashMap::new(), &[]).unwrap();
    pack.clean = true;
    pack.confirmed = true;
    pack.reset = Some(Reset::inspect(&dir, vec![], &[], &HashMap::new()));
    let (selection, run) = pack.prepare().unwrap();
    let mut app = make_test_gui(&dir);
    app.apply_reviewed(selection, run);
    loop {
        match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
            WorkerEvent::OperationDone {
                success,
                message,
                cleared_pkgs,
                studio_delta,
                ..
            } => {
                assert!(success, "{message}");
                assert!(cleared_pkgs.contains(&"TAInput.ini".into()));
                let delta = studio_delta.unwrap();
                assert!(delta.clean_reset);
                assert_eq!(delta.active_preset_name, Some(pr.name));
                assert_eq!(
                    delta.preset_report.unwrap().summary(),
                    "1 applied · 0 skipped · 0 failed"
                );
                break;
            }
            WorkerEvent::WorkerPanicked(e) => panic!("{e}"),
            _ => {}
        }
    }
    assert_eq!(fs::read(ta_input_bak_path(&input)).unwrap(), original);
    restore_input_ini_backup().unwrap();
}

#[test]
fn dialog_keeps_apply_and_cancel_visible_at_minimum_size() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, pr) = fixture("render");
    let mut app = make_test_gui(&dir);
    app.cooked_dir_exists = true;
    app.review.stage = Some(Stage::Ready(Box::new(scan(&dir, &pr))));
    let ctx = egui::Context::default();
    configure_minimal_black_style(&ctx);
    for size in [egui::vec2(840., 560.), egui::vec2(1240., 760.)] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut visible = HashSet::new();
        for _ in 0..4 {
            visible.clear();
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let frame = ctx.run(raw, |ctx| app.render_preset_review(ctx));
            for shape in frame.shapes {
                if let egui::epaint::Shape::Text(t) = shape.shape {
                    let center = t.pos + t.galley.size() * 0.5;
                    if screen.contains(center) && shape.clip_rect.contains(center) {
                        visible.insert(t.galley.text().to_owned());
                    }
                }
            }
        }
        for label in [
            "Cancel",
            "Apply 2 changes",
            "My Preset",
            "Merge selected",
            "Clean Apply",
            "Save to library",
        ] {
            assert!(
                visible.contains(label),
                "missing {label} at {size:?} · {visible:?}"
            );
        }
    }
}
