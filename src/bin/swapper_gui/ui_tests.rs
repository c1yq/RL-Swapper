//! Render the real tab widgets in the space left by the sidebar, tabs and footer.
use super::*;
use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};
use egui::{Event, FullOutput, Pos2, RawInput, Rect};
use rl_swapper::replays::ReplayGoal;
use rl_swapper::studio_builders::BnkStreamInfo;

fn test_app() -> RLSwapperGui {
    let dir = test_hub().join("layout");
    let mut app = make_test_gui(&dir);
    app.snap_state = Some((dir, String::new(), 0, 0));
    app.cooked_dir_exists = false;
    app.items_by_slot.clear();
    app
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    configure_minimal_black_style(&ctx);
    ctx
}

fn render(
    ctx: &egui::Context,
    size: Vec2,
    events: Vec<Event>,
    mut draw: impl FnMut(&mut egui::Ui),
) -> (FullOutput, Rect) {
    let mut used = Rect::NOTHING;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                draw(ui);
                used = ui.min_rect();
            });
    });
    (out, used)
}

fn panel(size: Vec2, mut draw: impl FnMut(&mut egui::Ui)) -> FullOutput {
    let ctx = context();
    // Grids and scroll bars need a measurement pass before checking their bounds.
    for _ in 0..3 {
        render(&ctx, size, vec![], &mut draw);
    }
    let (out, used) = render(&ctx, size, vec![], draw);
    assert!(
        used.right() <= size.x + 1.0 && used.bottom() <= size.y + 1.0,
        "panel {used:?} exceeds {size:?}"
    );
    out
}

fn visible(out: &FullOutput, text: &str) -> Rect {
    out.shapes
        .iter()
        .find_map(|s| {
            if let egui::Shape::Text(t) = &s.shape {
                if t.galley.text() == text {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    assert!(!t.galley.elided, "shortened {text:?} at {rect:?}");
                    assert!(
                        s.clip_rect.expand(1.0).contains_rect(rect),
                        "{text:?} at {rect:?} clipped by {:?}",
                        s.clip_rect
                    );
                    return Some(rect);
                }
            }
            None
        })
        .unwrap_or_else(|| panic!("missing {text:?}"))
}

#[test]
fn config_actions_fit_with_read_only_backup_and_long_preset() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.inp_ini_exists = true;
    app.inp_config_dir_cache = Some(test_hub().clone());
    app.inp_has_backup = true;
    app.inp_ini_readonly_now = true;
    app.gfx_ini_readonly_now = true;
    app.gfx_has_backup = true;
    app.state.active_graphics_preset = Some("Édition spéciale ".repeat(20));
    for size in [Vec2::new(632., 474.), Vec2::new(972., 654.)] {
        let controls = panel(size, |ui| app.render_controls_ini_tab(ui));
        let graphics = panel(size, |ui| app.render_graphics_ini_tab(ui));
        for out in [&controls, &graphics] {
            for label in ["Read-Only", "Restore", "Import Config"] {
                visible(out, label);
            }
        }
        visible(&controls, "Apply Controls");
        visible(&controls, "How long a press takes to register as a hold.");
        for label in [
            "Apply Graphics",
            "Preview Changes",
            "Translucent Walls",
            "Floor Reflections",
        ] {
            visible(&graphics, label);
        }
    }
}

#[test]
fn current_graphics_file_describes_values_instead_of_default_preset() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.gfx_cfg.screen_percentage = 94;
    app.gfx_cfg.max_lod_size = 512;
    app.gfx_cfg.ui_lod_size = 2048;
    app.gfx_cfg.max_anisotropy = 8;
    let size = Vec2::new(632., 474.);
    let out = panel(size, |ui| app.render_graphics_ini_tab(ui));
    visible(&out, "Custom Graphics");
    visible(
        &out,
        "3D scale 94%\nWorld textures 512px\nUI textures 2048px\nAnisotropy 8x",
    );
    app.gfx_cfg = app.gfx_selected_preset.config();
    let selected = panel(size, |ui| app.render_graphics_ini_tab(ui));
    visible(&selected, app.gfx_selected_preset.short_desc());
}

#[test]
fn cosmetic_variants_keep_distinct_labels_in_both_lists() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.active_slot_idx = ORDERED_SLOTS.iter().position(|&s| s == "Body").unwrap();
    app.want_search.clear();
    app.have_search.clear();
    app.selected_paint_idx = None;
    app.catalog_report.ready = true;
    let mut variants: Vec<_> = load_catalog_items(None)
        .into_iter()
        .filter(|i| i.id == 403 || i.id == 4770)
        .collect();
    assert_eq!(variants.len(), 2);
    let mut copy = variants[0].clone();
    copy.id = 50001;
    copy.product = "Shared".into();
    variants.push(copy.clone());
    copy.id = 50002;
    variants.push(copy);
    app.items_by_slot.insert("Body".into(), variants);
    let out = panel(Vec2::new(632., 512.), |ui| app.render_cosmetics_view(ui));
    for title in [
        "Dominus · Common",
        "Dominus · Exotic",
        "Shared · #50001",
        "Shared · #50002",
    ] {
        visible(&out, title);
        assert_eq!(
            out.shapes
                .iter()
                .filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == title))
                .count(),
            2
        );
    }
    assert_eq!(app.items_by_slot["Body"][0].product, "Dominus");
}

#[test]
fn empty_cosmetics_distinguishes_folder_access_and_missing_items() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.selected_paint_idx = None;
    app.active_slot_idx = 0;
    app.want_search.clear();
    app.have_search.clear();
    let size = Vec2::new(632., 512.);
    let missing = panel(size, |ui| app.render_cosmetics_view(ui));
    visible(&missing, "Game Folder Not Set");
    app.cooked_dir_exists = true;
    let unreadable = panel(size, |ui| app.render_cosmetics_view(ui));
    visible(&unreadable, "Catalog Unavailable");
    app.catalog_report.ready = true;
    let empty = panel(size, |ui| app.render_cosmetics_view(ui));
    visible(&empty, "No Items Found");
    visible(&empty, "No selection");
    visible(&empty, "Cosmetics");
}

#[test]
fn replay_empty_hints_stay_in_their_own_column() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    let out = panel(Vec2::new(632., 474.), |ui| app.render_replays_tab(ui));
    let left = visible(&out, "Save a replay in Rocket League to see it here.");
    let right = visible(
        &out,
        "Select a match to view details, rename it, or export a copy.",
    );
    assert!(left.right() < 316. && right.left() > 316.);
    assert!(right.height() > 16.);
}

fn sample_replay(name: String) -> ReplaySummary {
    ReplaySummary {
        path: test_hub().join("test.replay"),
        header_digest: "sample".into(),
        filename: "test.replay".into(),
        platform: "Epic".into(),
        size_bytes: 4096,
        modified_epoch: 0,
        replay_name: name.clone(),
        map_name: String::new(),
        friendly_map: name.clone(),
        date_str: "2026-01-03 15:30".into(),
        match_type: "Ranked".into(),
        team0_score: 9,
        team1_score: 3,
        team_size: 3,
        total_seconds: 310.,
        record_fps: 30.,
        player_name: name.clone(),
        goals: vec![
            ReplayGoal {
                player_name: name,
                team: 0,
                frame: 150
            };
            12
        ],
        crc_valid: false,
    }
}

#[test]
fn replay_refresh_keeps_a_draft_only_for_the_unchanged_match() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    let mut first = sample_replay("First".into());
    first.crc_valid = true;
    let mut second = first.clone();
    second.path = test_hub().join("second.replay");
    second.replay_name = "Second".into();
    app.accept_replay_list(vec![first.clone(), second.clone()]);
    app.replays_rename_path = Some(first.path.clone());
    app.replays_rename_buf = "Équipe draft".into();
    app.accept_replay_list(vec![second, first.clone()]);
    app.sync_replay_selection();
    assert_eq!(app.replays_selected_idx, 1);
    assert_eq!(app.replays_rename_buf, "Équipe draft");
    first.header_digest = "changed".into();
    first.replay_name = "Replaced".into();
    app.accept_replay_list(vec![first]);
    assert_eq!(app.replays_rename_buf, "Replaced");
    app.accept_replay_list(vec![]);
    assert!(app.replays_rename_path.is_none());
    assert!(app.replays_rename_buf.is_empty());
}

#[test]
fn damaged_replay_keeps_warning_and_export_visible_in_short_window() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.replays_cache.push(sample_replay("Équipe".repeat(45)));
    app.replays_selected_idx = usize::MAX;
    let out = panel(Vec2::new(632., 410.), |ui| app.render_replays_tab(ui));
    assert_eq!(app.replays_selected_idx, 0);
    for label in ["Damaged", "Export Replay...", "Delete Replay", "Goals (12)"] {
        visible(&out, label);
    }
}

#[test]
fn audio_empty_search_and_wrapping_filter_rows_fit_above_footer() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    for cat in 0..7 {
        app.audio_cat_idx = cat;
        let out = panel(Vec2::new(632., 512.), |ui| app.render_audio_swapper_tab(ui));
        if cat == 2 {
            visible(&out, "No Events Found");
        } else {
            visible(&out, "No Sounds Found");
        }
        if !matches!(cat, 2 | 6) {
            visible(&out, "Open Custom");
        }
    }
    app.audio_cat_idx = 0;
    app.audio_target_search = "No matches".into();
    let out = panel(Vec2::new(632., 458.), |ui| app.render_audio_swapper_tab(ui));
    visible(&out, "No Matching Sounds");
    visible(&out, "Clear Search");
    visible(&out, "Open Custom");
}

#[test]
fn audio_clip_inspector_keeps_all_button_with_long_bank_name() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    app.audio_bnk_cache.push(BnkBankSummary {
        filename: "test.bnk".into(),
        label: "Announcer".repeat(20),
        category: "ANNOUNCER",
        size_bytes: 1000,
        primary_duration_secs: 2.,
        streams: vec![
            BnkStreamInfo {
                wem_id: 7,
                offset: 0,
                size: 1024,
                duration_secs: 2.,
                sample_rate: 48000,
                channels: 2,
                format_tag: 0
            };
            11
        ],
    });
    for cat in [4, 6] {
        app.audio_cat_idx = cat;
        let out = panel(Vec2::new(632., 512.), |ui| app.render_audio_swapper_tab(ui));
        visible(&out, "All (11)");
        visible(&out, "Choose File");
    }
}

#[test]
fn workshop_only_changes_and_scan_errors_are_never_reported_as_clean() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    assert_eq!(app.empty_changes_message().0, "Checking backups");
    let mut report = inspect_cooked_health(&test_hub().join("missing-installation"));
    report.scan_error = Some("unavailable".into());
    app.health_report = Some(report);
    assert_eq!(app.empty_changes_message().0, "Scan incomplete");
    app.state.installed_workshop_extras = vec!["shared.upk".into()];
    assert_eq!(app.active_change_count(), 1);
    let out = panel(Vec2::new(632., 474.), |ui| app.render_active_health_tab(ui));
    visible(&out, "Workshop");
    visible(&out, "Restore All");
    app.inp_has_backup = true;
    app.state
        .active_swaps
        .insert("tainput.ini".into(), Default::default());
    app.health_bak_set.insert("tainput.ini".into());
    assert_eq!(app.active_change_count(), 2);
}

fn pointer(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn search_typing_and_clear_keep_bounds_and_focus() {
    let ctx = context();
    let size = Vec2::new(156., 50.);
    let mut query = String::new();
    let mut frame = |events| {
        let (out, used) = render(&ctx, size, events, |ui| {
            search_line(ui, &mut query, "Search");
        });
        assert!(used.right() <= size.x, "{used:?}");
        (out, query.clone())
    };
    frame(vec![]);
    for pressed in [true, false] {
        frame(pointer(egui::pos2(32., 16.), pressed));
    }
    let (typed, text) = frame(vec![Event::Text("Équipe".repeat(12))]);
    assert_eq!(text, "Équipe".repeat(12));
    let clear = visible(&typed, "x").center();
    frame(pointer(clear, true));
    assert!(frame(pointer(clear, false)).1.is_empty());
    assert_eq!(frame(vec![Event::Text("Next".into())]).1, "Next");
}

#[test]
fn long_active_preset_keeps_actions_when_delete_is_armed() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    let name = "Test édition ".repeat(9);
    app.state.active_preset_name = Some(name.clone());
    app.presets = vec![LoadoutPreset {
        name,
        ..Default::default()
    }];
    let ctx = context();
    let size = Vec2::new(632., 474.);
    let mut frame = |events| {
        let (out, used) = render(&ctx, size, events, |ui| app.render_presets_tab(ui));
        assert!(used.right() <= size.x + 1.0, "{used:?}");
        out
    };
    frame(vec![]);
    let pos = visible(&frame(vec![]), "Delete").center();
    for pressed in [true, false] {
        frame(pointer(pos, pressed));
    }
    let out = frame(vec![]);
    for label in [
        "Active", "Review", "Folder", "JSON", "Share", "Confirm", "Cancel",
    ] {
        visible(&out, label);
    }
    let cancel = visible(&out, "Cancel").center();
    for pressed in [true, false] {
        frame(pointer(cancel, pressed));
    }
    visible(&frame(vec![]), "Delete");
    assert_eq!(app.presets.len(), 1);
}

#[test]
fn scrolling_to_last_replay_keeps_row_spacing_and_selected_match() {
    let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app();
    let ctx = context();
    let size = Vec2::new(632., 474.);
    let matches = (0..100)
        .map(|i| {
            let mut r = sample_replay(format!("Match {i}"));
            r.path = test_hub().join(format!("{i}.replay"));
            r
        })
        .collect();
    app.accept_replay_list(matches);
    let mut frame = |events| render(&ctx, size, events, |ui| app.render_replays_tab(ui)).0;
    for _ in 0..3 {
        frame(vec![]);
    }
    frame(vec![
        Event::PointerMoved(egui::pos2(124., 235.)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0., -100000.),
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    for _ in 0..3 {
        frame(vec![]);
    }
    let out = frame(vec![]);
    let last = visible(&out, "Match 99 (9-3)");
    let before = visible(&out, "Match 98 (9-3)");
    assert!((last.top() - before.top() - 54.).abs() < 1.);
    assert!(
        last.top() > size.y - 75.,
        "unused space below last row {last:?}"
    );
    assert_eq!(app.replays_selected_idx, 0);
}

#[test]
fn destructive_confirmation_expires_on_escape_or_navigation() {
    let ctx = context();
    let size = Vec2::new(400., 160.);
    let draw = |ui: &mut egui::Ui| {
        assert!(!confirm_danger_button(
            ui, "delete", true, "Delete", "Confirm", CTRL_H, None
        ))
    };
    for escape in [true, false] {
        let pos = visible(&render(&ctx, size, vec![], draw).0, "Delete").center();
        for pressed in [true, false] {
            render(&ctx, size, pointer(pos, pressed), draw);
        }
        visible(&render(&ctx, size, vec![], draw).0, "Confirm");
        if escape {
            let key = Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            render(&ctx, size, vec![key], draw);
        } else {
            render(&ctx, size, vec![], |_| {});
        }
        visible(&render(&ctx, size, vec![], draw).0, "Delete");
    }
}
