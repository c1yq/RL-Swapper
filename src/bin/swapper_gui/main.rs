#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub(crate) use base64::Engine;
pub(crate) use eframe::egui::{
    self, Align, Color32, ColorImage, FontId, Layout, RichText, Rounding, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
pub(crate) use image::{imageops, imageops::FilterType, ImageFormat, RgbaImage};
pub(crate) use rl_swapper::coalesced::{
    apply_text_preset_pack, coalesced_file_stem, list_coalesced_languages,
    load_live_product_labels, load_pristine_coalesced_from_cooked,
    save_coalesced_to_cooked, CoalescedArchive,
};
pub(crate) use rl_swapper::replays::{
    backup_all_replays_to_hub, discover_replay_dirs, export_selected_replay, list_all_replays,
    archive_replay, rename_selected_replay, ArchivedReplay, ReplaySummary,
};
pub(crate) use rl_swapper::epic_accounts::{
    accounts_root_dir, delete_profile, epic_launcher_exe_path, get_active_account,
    is_eglv2_detected, load_profiles, save_current_account, sign_out_and_add_new,
    switch_to_profile, EpicAccountProfile, EpicAuthInfo,
};
pub(crate) use rl_swapper::custom_studio::{
    compose_pfp_with_border_preview, inject_alphaconsole_decal_with_options, inject_custom_banner,
    inject_custom_pfp, list_avatar_border_packages_with_catalog,
    list_player_banner_packages_with_catalog, parse_alphaconsole_ball_source,
    parse_alphaconsole_decal_source, AlphaConsoleBallPack, AlphaConsoleDecalPack,
};
pub(crate) use rl_swapper::graphics_ini::{
    apply_graphics_ini_settings, compute_graphics_ini_diff_from_text, import_custom_graphics_ini,
    infer_graphics_preset_badge, infer_graphics_preset_id, read_current_graphics_settings,
    read_ini_text_lossy, restore_graphics_ini_backup, ta_system_settings_bak_path,
    ta_system_settings_path, GraphicsIniSettings, GraphicsPresetId, IniDiffRow,
};
pub(crate) use rl_swapper::icon_system::{
    composite_icon_with_paint, extract_ball_texture_preview, IconCacheManager,
};
pub(crate) use rl_swapper::input_ini::{
    apply_input_ini_settings, import_custom_input_ini, read_current_input_settings,
    restore_input_ini_backup, ta_input_bak_path, ta_input_ini_path, InputIniSettings,
    InputPresetId,
};
pub(crate) use rl_swapper::mesh_3d::{
    bake_orthographic_sticker_onto_uv, load_car_body_mesh, render_car_mesh_3d_preview, CarMesh3D,
    DecalPaintFinish, StickerProjectionView,
};
pub(crate) use rl_swapper::studio_builders::{
    analyze_sky_lighting_palette, build_custom_hud_with_legacy,
    build_playable_stereo_wav, decode_user_audio_file, export_decal_project,
    extract_and_decode_item_or_bnk_preview, format_duration_short,
    generate_builtin_ball_look_for_cooked, generate_procedural_sky, import_decal_project,
    inject_custom_antenna_flag, inject_custom_ball_all_modes, inject_custom_loading_screen,
    inject_custom_sky_batch_with_mapping, inject_custom_sky_into_arena_with_mapping,
    inject_custom_sound_into_bnk_wems, inject_custom_sound_into_bnk_with_edits,
    list_loading_screen_targets, list_sky_arenas,
    load_pristine_vanilla_ball_1024, match_catalog_item_to_bnk, mute_bnk_bank, mute_bnk_wems,
    process_pcm_with_edits, render_flag_preview, render_hud_live_preview,
    render_loading_screen_preview, reset_custom_hud_detailed,
    restore_bnk_wems_from_pristine, resolve_upk_primary_bnk_filename,
    scan_all_bnk_summaries, scan_gameplay_sfx_catalog, sky_lighting_companion_pkg,
    swap_bnk_audio_streams, swap_item_audio_only, BnkBankSummary,
    CustomAudioEditParams, DecodedPcmAudio, GameplaySfxEntry, HudStudioConfig,
    SkyLightingPalette, SkyMappingMode, BUILTIN_BALL_LOOKS, HUD_PACKAGES, SKY_PRESETS,
};
pub(crate) use rl_swapper::updater::{
    apply_downloaded_update_and_relaunch, check_latest_github_release, cleanup_old_update_artifacts,
    download_update_binary_with_progress, open_url_safely, ReleaseUpdateInfo, CURRENT_APP_VERSION,
};
pub(crate) use rl_swapper::templates::{
    bake_name_onto_banner, compute_crop_rect, crop_and_resize_rgba, generate_ball_template,
    generate_banner_template, generate_decal_template_for_car, render_2d_ball_orb_preview,
    render_2d_banner_scoreboard_preview, render_2d_car_decal_with_mask_preview,
};
pub(crate) use rl_swapper::upk_engine::{
    append_swap_history_log, apply_live_product_names, atomic_write_bytes, bak_path_for,
    body_hitbox_for_item,
    body_hitbox_x_shift,
    try_clear_manifest_modded, clear_rl_texture_cache, detect_car_uv_label,
    discover_rl_installations, ensure_rl_closed_for_write, get_appdata_dir, get_config_dir,
    get_custom_items_dir,
    get_manifest_record, get_presets_dir, get_swapper_hub_dir, infer_platform_from_cooked_dir,
    inspect_cooked_health, inspect_item_color_profile_opt, is_rocket_league_running,
    load_catalog_items, official_paints, package_needs_restore, remove_file_checked,
    repair_cooked_health_detailed, restart_rocket_league,
    restore_single_package, restore_or_verify, sha256_file_meta, swap_item_packages_with_options,
    swap_item_packages_with_paint_options, vault_backup_path, vault_dir_for_cooked, CarHitbox,
    CatalogItem, CookedHealthReport, ItemColorProfile, MultiTonePaintOptions,
    PaintChannelOverride, PaintColorSpec, RlPlatform,
};
pub(crate) use rl_swapper::workshop::{
    count_cached_workshop_textures, delete_library_map,
    download_and_install_workshop_textures_with_progress, download_online_workshop_map_with_progress,
    fetch_all_online_workshop_maps, fetch_or_cache_thumb, find_library_map_by_id_or_slug,
    get_workshop_library_dir, import_workshop_file_or_zip,
    install_workshop_textures_folder_tracked, is_workshop_textures_item, list_library_maps,
    load_workshop_map_into_underpass_with_extras,
    scan_upk_external_dependencies, OnlineWorkshopItem, WorkshopMapEntry, WORKSHOP_SAFE_SLOT,
};
pub(crate) use serde::{Deserialize, Serialize};
pub(crate) use std::collections::{HashMap, HashSet, VecDeque};
pub(crate) use std::fs;
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::sync::atomic::{AtomicBool, Ordering};
pub(crate) use std::sync::mpsc::{self, Receiver, Sender};
pub(crate) use std::sync::{Arc, Mutex};
pub(crate) use std::thread;
pub(crate) use std::time::{Duration, Instant};


mod catalog;
mod intro;
mod modals;
mod ops;
mod preset_review;
mod state;
mod storage;
mod workers;
pub(crate) use workers::BackgroundJob;
mod tabs;
mod text_edits;
mod theme;
mod ui_sound;
#[cfg(test)]
mod ui_tests;

pub(crate) use intro::AsciiBirdIntro;
pub(crate) use state::*;
pub(crate) use theme::*;
pub(crate) use ui_sound::{begin_ui_sound_frame, play_ui_click, set_ui_sounds_enabled, sound_played_this_frame};

pub(crate) struct RLSwapperGui {
    pub(crate) cooked_dir: String,
    pub(crate) state: AppPersistentState,
    storage: storage::Storage,
    pub(crate) active_tab: ActiveTab,
    pub(crate) active_slot_idx: usize,

    // Memory-compact catalog (moved directly into slot buckets; no duplicate full Vec)
    pub(crate) items_by_slot: HashMap<String, Vec<CatalogItem>>,
    pub(crate) catalog_report: catalog::CatalogReport,
    pub(crate) coalesced_int_sig: Option<(u64, std::time::SystemTime)>,
    pub(crate) avatar_borders: Vec<(String, String)>,
    pub(crate) player_banners: Vec<(String, String)>,
    pub(crate) paints: Vec<PaintColorSpec>,
    pub(crate) selected_paint_idx: Option<usize>,
    pub(crate) custom_hex_color: [u8; 3],
    pub(crate) use_custom_hex: bool,
    pub(crate) strip_owned_paint: bool,
    // Dynamic Multi-Channel / Two-Tone Paint + Glow
    pub(crate) second_paint_enabled: bool,
    pub(crate) second_channel_idx: usize,
    pub(crate) second_paint_idx: Option<usize>,
    pub(crate) second_use_custom_hex: bool,
    pub(crate) second_custom_hex_color: [u8; 3],
    pub(crate) paint_glow_scale: f32,
    pub(crate) color_profile_cache: HashMap<String, ItemColorProfile>,
    pub(crate) pending_color_profiles: HashSet<String>,
    pub(crate) cooked_dir_gen: u64,
    pub(crate) last_want_pkg: String,
    pub(crate) intro: Option<AsciiBirdIntro>,

    // Cosmetic Slot State
    pub(crate) want_search: String,
    pub(crate) have_search: String,
    pub(crate) selected_want_idx: usize,
    pub(crate) selected_have_idx: usize,
    pub(crate) body_hitbox_filter: Option<CarHitbox>,
    pub(crate) cosmetic_swapped_only: bool,
    pub(crate) cache_slot_key: (String, Option<CarHitbox>, String),
    pub(crate) cached_want_idxs: Vec<usize>,
    pub(crate) cache_have_key: (String, Option<CarHitbox>, String, bool, u64),
    pub(crate) cached_have_idxs: Vec<usize>,

    // Bounded Async Icons & Background Channel Wakeup
    pub(crate) egui_ctx: Option<egui::Context>,
    pub(crate) icon_mgr: Arc<IconCacheManager>,
    pub(crate) icon_job_tx: Sender<IconJob>,
    pub(crate) tx: Sender<WorkerEvent>,
    pub(crate) rx: Receiver<WorkerEvent>,
    pub(crate) gpu_icons: HashMap<String, TextureHandle>,
    pub(crate) gpu_icon_order: VecDeque<String>,
    pub(crate) pending_icons: HashSet<String>,
    pub(crate) pending_icon_uploads: VecDeque<(u64, String, RgbaImage)>,
    pub(crate) pending_ws_uploads: VecDeque<(String, RgbaImage)>,
    pub(crate) is_busy: bool,
    pub(crate) op_progress: Option<(usize, usize, String)>,
    pub(crate) status_text: String,
    pub(crate) status_is_error: bool,

    // Studio: Decals (lazy init)
    pub(crate) decal_car_label: &'static str,
    pub(crate) decal_filter_car_only: bool,
    pub(crate) decal_target_idx: usize,
    pub(crate) decal_target_search: String,
    pub(crate) cache_decal_key: Option<(String, &'static str, bool)>,
    pub(crate) cached_decal_idxs: Vec<usize>,
    pub(crate) saved_decals_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_decals_at: Option<Instant>,
    pub(crate) ac_decal_packs: Vec<AlphaConsoleDecalPack>,
    pub(crate) ac_decal_idx: usize,
    pub(crate) decal_diffuse_base_img: Option<RgbaImage>,
    pub(crate) decal_custom_img: Option<RgbaImage>,
    pub(crate) decal_mask_img: Option<RgbaImage>,
    pub(crate) decal_custom_path: String,
    pub(crate) decal_primary_rgb: [u8; 3],
    pub(crate) decal_accent_rgb: [u8; 3],
    pub(crate) decal_preview_tex: Option<TextureHandle>,
    pub(crate) decal_preview_dirty: bool,
    pub(crate) decal_initialized: bool,
    pub(crate) decal_3d_mode: bool,
    pub(crate) decal_yaw: f32,
    pub(crate) decal_pitch: f32,
    pub(crate) decal_zoom: f32,
    pub(crate) decal_meshes: HashMap<String, CarMesh3D>,
    pub(crate) decal_failed_meshes: HashSet<String>,
    pub(crate) decal_finish_override: Option<DecalPaintFinish>,
    pub(crate) decal_cover_glass: bool,
    pub(crate) decal_sticker_view: StickerProjectionView,
    pub(crate) decal_sticker_mirror: bool,
    pub(crate) decal_show_advanced: bool,

    // Studio: Avatar PFP
    pub(crate) pfp_border_idx: usize,
    pub(crate) pfp_search: String,
    pub(crate) cache_pfp_q: Option<String>,
    pub(crate) cached_pfp_idxs: Vec<usize>,
    pub(crate) saved_pfps_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_pfps_at: Option<Instant>,
    pub(crate) pfp_custom_img: Option<RgbaImage>,
    pub(crate) pfp_composited_img: Option<RgbaImage>,
    pub(crate) pfp_custom_path: String,
    pub(crate) pfp_source_path: Option<PathBuf>,
    pub(crate) pfp_preview_tex: Option<TextureHandle>,
    pub(crate) pfp_preview_pkg: Option<String>,
    pub(crate) pfp_preview_dirty: bool,

    // Studio: Banner (lazy init)
    pub(crate) banner_target_idx: usize,
    pub(crate) banner_search: String,
    pub(crate) cache_banner_q: Option<String>,
    pub(crate) cached_banner_idxs: Vec<usize>,
    pub(crate) saved_banners_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_banners_at: Option<Instant>,
    pub(crate) banner_custom_img: Option<RgbaImage>,
    pub(crate) banner_custom_path: String,
    pub(crate) banner_source_path: Option<PathBuf>,
    pub(crate) banner_player_name: String,
    pub(crate) banner_bake_name: bool,
    pub(crate) banner_preview_tex: Option<TextureHandle>,
    pub(crate) banner_preview_dirty: bool,
    pub(crate) banner_initialized: bool,

    // Studio: Match Ball (lazy init)
    pub(crate) ac_ball_packs: Vec<AlphaConsoleBallPack>,
    pub(crate) ac_ball_idx: usize,
    pub(crate) saved_balls_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_balls_at: Option<Instant>,
    pub(crate) ball_custom_img: Option<RgbaImage>,
    pub(crate) ball_normal_img: Option<RgbaImage>,
    pub(crate) ball_mask_img: Option<RgbaImage>,
    pub(crate) ball_custom_path: String,
    pub(crate) ball_orb_tex: Option<TextureHandle>,
    pub(crate) ball_norm_tex: Option<TextureHandle>,
    pub(crate) ball_mask_tex: Option<TextureHandle>,
    pub(crate) ball_orb_dirty: bool,
    pub(crate) ball_initialized: bool,
    pub(crate) ball_include_mutators: bool,
    pub(crate) ball_show_advanced: bool,

    // Studio: HUD, Flags & Loading Screens
    pub(crate) hud_cfg: HudStudioConfig,
    pub(crate) hud_preview_tex: Option<TextureHandle>,
    pub(crate) hud_preview_dirty: bool,

    pub(crate) fl_mode: u8,
    pub(crate) flag_target_idx: usize,
    pub(crate) flag_search: String,
    pub(crate) flag_search_cache_key: Option<String>,
    pub(crate) cached_flag_antenna_idxs: Vec<usize>,
    pub(crate) saved_flags_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_flags_at: Option<Instant>,
    pub(crate) saved_loads_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_loads_at: Option<Instant>,
    pub(crate) flag_custom_img: Option<RgbaImage>,
    pub(crate) flag_custom_label: String,
    pub(crate) flag_source_path: Option<PathBuf>,
    pub(crate) flag_preview_tex: Option<TextureHandle>,
    pub(crate) flag_preview_dirty: bool,
    pub(crate) loading_targets: Vec<(String, String)>,
    pub(crate) loading_target_idx: usize,
    pub(crate) loading_custom_img: Option<RgbaImage>,
    pub(crate) loading_custom_label: String,
    pub(crate) loading_source_path: Option<PathBuf>,
    pub(crate) loading_preview_tex: Option<TextureHandle>,
    pub(crate) loading_preview_dirty: bool,

    // Graphics Presets (TASystemSettings.ini) & Controls (TAInput.ini)
    pub(crate) gfx_selected_preset: GraphicsPresetId,
    pub(crate) gfx_cfg: GraphicsIniSettings,
    pub(crate) gfx_lock_readonly: bool,
    pub(crate) gfx_ini_readonly_now: bool,
    pub(crate) gfx_ini_dark_now: bool,
    pub(crate) gfx_inferred_preset: Option<String>,
    pub(crate) gfx_has_backup: bool,
    pub(crate) gfx_keep_res_on_import: bool,
    pub(crate) gfx_show_diff: bool,
    pub(crate) gfx_ini_path_cache: Option<String>,
    pub(crate) gfx_ini_raw_cache: String,
    pub(crate) gfx_diff_cache_dirty: bool,
    pub(crate) gfx_diff_cache_sig: String,
    pub(crate) gfx_diff_cached_rows: Vec<IniDiffRow>,
    pub(crate) inp_cfg: InputIniSettings,
    pub(crate) inp_lock_readonly: bool,
    pub(crate) inp_ini_readonly_now: bool,
    pub(crate) inp_has_backup: bool,
    pub(crate) inp_ini_exists: bool,
    pub(crate) inp_config_dir_cache: Option<PathBuf>,

    // In-Game Text Editor (`Coalesced_*.bin`)
    pub(crate) coalesced_langs: Vec<String>,
    pub(crate) coalesced_selected_file: String,
    pub(crate) coalesced_archive: Option<CoalescedArchive>,
    pub(crate) coalesced_cat_idx: usize,
    pub(crate) coalesced_search: String,
    pub(crate) coalesced_dirty: bool,
    pub(crate) coalesced_load_attempted: bool,
    pub(crate) coalesced_source: Option<String>,
    pub(crate) coalesced_rev: u64,
    pub(crate) coalesced_rows_cache_key: (String, usize, String, u64),
    pub(crate) coalesced_cached_rows: Vec<(usize, usize, usize)>,

    // Independent Audio Swapper
    pub(crate) audio_cat_idx: usize,
    pub(crate) audio_donor_search: String,
    pub(crate) audio_target_search: String,
    pub(crate) audio_donor_idx: usize,
    pub(crate) audio_target_idx: usize,
    pub(crate) audio_bnk_cache: Vec<BnkBankSummary>,
    pub(crate) audio_bnk_cache_key: (String, u64),
    pub(crate) audio_bnk_scanning: bool,
    pub(crate) audio_bnk_scan_gen: u64,
    pub(crate) gameplay_sfx_scan_gen: u64,
    pub(crate) modal_was_open: bool,
    pub(crate) audio_donor_cache_key: (usize, String, u64, usize),
    pub(crate) audio_cached_donors: Vec<usize>,
    pub(crate) audio_target_cache_key: (usize, String, u64, usize),
    pub(crate) audio_cached_targets: Vec<usize>,
    pub(crate) audio_selected_stream_idx: Option<usize>,
    pub(crate) audio_player: AudioPreviewPlayer,
    pub(crate) audio_preview_gen: u64,
    pub(crate) audio_loading_preview_key: Option<String>,
    pub(crate) audio_custom_path: Option<PathBuf>,
    pub(crate) audio_custom_label: String,
    pub(crate) audio_custom_pcm: Option<DecodedPcmAudio>,
    pub(crate) audio_custom_edits: CustomAudioEditParams,
    pub(crate) audio_custom_wav: Option<Vec<u8>>,
    pub(crate) audio_custom_duration: f32,
    pub(crate) audio_custom_filter_cat: usize,
    pub(crate) audio_pkg_bnk_cache: HashMap<String, Option<String>>,
    pub(crate) audio_pkg_resolving: HashSet<String>,
    pub(crate) audio_item_bnk_map: HashMap<String, usize>,
    pub(crate) saved_custom_audio_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_custom_audio_at: Option<Instant>,
    pub(crate) custom_audio_load_gen: u64,
    pub(crate) gameplay_sfx_cache: Vec<GameplaySfxEntry>,
    pub(crate) gameplay_sfx_cache_key: (String, u64),
    pub(crate) gameplay_sfx_scanning: bool,
    pub(crate) gameplay_sfx_search: String,
    pub(crate) gameplay_sfx_group_filter: usize,
    pub(crate) gameplay_sfx_selected_idx: usize,
    pub(crate) gameplay_sfx_selected_var_idx: Option<usize>,

    // Arena Skyboxes Studio
    pub(crate) sky_arenas: Vec<(String, String)>,
    pub(crate) sky_selected_idx: usize,
    pub(crate) sky_search: String,
    pub(crate) sky_preset_idx: usize,
    pub(crate) sky_custom_img: Option<RgbaImage>,
    pub(crate) sky_label: String,
    pub(crate) sky_brightness: f32,
    pub(crate) sky_hide_clouds: bool,
    pub(crate) sky_match_lighting: bool,
    pub(crate) sky_mapping_mode: SkyMappingMode,
    pub(crate) sky_palette_preview: Option<SkyLightingPalette>,
    pub(crate) sky_preview_tex: Option<TextureHandle>,
    pub(crate) sky_preview_dirty: bool,
    pub(crate) saved_skies_cache: Vec<(String, PathBuf)>,
    pub(crate) saved_skies_at: Option<Instant>,

    // Replay Browser & Exporter
    pub(crate) replays_cache: Vec<ReplaySummary>,
    pub(crate) replays_dirty: bool,
    pub(crate) replays_loading: bool,
    pub(crate) replays_rev: u64,
    pub(crate) replays_filter_key: (String, usize, u64),
    pub(crate) replays_cached_idxs: Vec<usize>,
    pub(crate) replays_search: String,
    pub(crate) replays_selected_idx: usize,
    pub(crate) replays_rename_buf: String,
    pub(crate) replays_rename_path: Option<PathBuf>,
    pub(crate) last_archived_replay: Option<ArchivedReplay>,

    // Epic Games Launcher v2 Account Switcher
    pub(crate) epic_active_account: Option<EpicAuthInfo>,
    pub(crate) epic_profiles: Vec<EpicAccountProfile>,
    pub(crate) epic_accounts_dirty: bool,
    pub(crate) epic_eglv2_detected: bool,
    pub(crate) epic_confirm_delete: Option<PathBuf>,
    pub(crate) epic_window_was_focused: bool,

    // Interactive Image Cutter Modal (PFP 1:1, Banner 14:3, Flag 10:7, Loading 16:9)
    pub(crate) crop_modal: Option<ImageCropModal>,
    // Interactive Audio Waveform Cutter Modal
    pub(crate) audio_trim_modal: Option<AudioTrimModal>,

    // Workshop
    pub(crate) workshop_library: Vec<WorkshopMapEntry>,
    pub(crate) workshop_selected_idx: usize,
    pub(crate) workshop_selected_online_idx: Option<usize>,
    pub(crate) workshop_local_thumb: (String, Option<TextureHandle>),
    pub(crate) workshop_missing_deps: Vec<String>,
    pub(crate) workshop_online_items: Vec<OnlineWorkshopItem>,
    pub(crate) workshop_online_loading: bool,
    pub(crate) workshop_online_attempted: bool,
    pub(crate) workshop_online_search: String,
    pub(crate) workshop_direct_only: bool,
    pub(crate) workshop_source_filter: usize,
    pub(crate) workshop_sort_mode: usize,
    pub(crate) cache_ws_key: (String, bool, usize, usize, usize),
    pub(crate) cached_ws_idxs: Vec<usize>,
    pub(crate) workshop_online_thumbs: HashMap<String, TextureHandle>,
    pub(crate) ws_thumb_order: VecDeque<String>,
    pub(crate) workshop_online_pending_thumbs: HashSet<String>,
    pub(crate) workshop_online_failed_thumbs: HashSet<String>,
    pub(crate) ws_thumb_tx: Sender<String>,
    pub(crate) workshop_dl_progress: Option<WorkshopDownloadProgress>,
    pub(crate) ws_show_advanced: bool,
    pub(crate) workshop_cached_tex_count: usize,

    // System
    pub(crate) presets: Vec<LoadoutPreset>,
    pub(crate) new_preset_name: String,
    pub(crate) review: preset_review::Review,
    pub(crate) health_report: Option<CookedHealthReport>,
    pub(crate) health_bak_set: HashSet<String>,
    pub(crate) health_scan_gen: u64,
    pub(crate) cooked_dir_exists: bool,
    pub(crate) swaps_revision: u64,
    pub(crate) show_reset_modal: bool,
    pub(crate) update_checking: bool,
    pub(crate) update_available: Option<ReleaseUpdateInfo>,
    pub(crate) show_update_modal: bool,
    pub(crate) update_downloading: bool,
    pub(crate) update_dl_progress: Option<(u64, Option<u64>)>,
    pub(crate) update_error: Option<String>,
    pub(crate) rl_running: bool,
    pub(crate) rl_running_flag: Arc<AtomicBool>,
    pub(crate) rl_restarting: bool,
    pub(crate) rl_platform: RlPlatform,
    pub(crate) dwm_blackout_applied: bool,
    pub(crate) intro_small_icon_hidden: bool,
    pub(crate) owned_hicons: Vec<isize>,
    #[allow(dead_code)]
    pub(crate) snap_state: Option<(PathBuf, String, usize, u8)>,
}

impl Drop for RLSwapperGui {
    fn drop(&mut self) {
        destroy_win32_hicons(&mut self.owned_hicons);
    }
}

impl RLSwapperGui {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_minimal_black_style(&cc.egui_ctx);

        let state_path = state_file_path();
        let legacy_state_path = get_appdata_dir().join("swapper_state_v4.json");
        let (mut state, storage) = storage::Storage::load(&state_path, &legacy_state_path);

        if state.cooked_dir.is_empty() || !Path::new(&state.cooked_dir).is_dir() {
            state.select_install(detect_default_cooked_dir());
        }
        let cooked_path = PathBuf::from(&state.cooked_dir);

        let catalog::InstalledCatalog {
            items_by_slot, avatar_borders, player_banners, catalog_report,
        } = catalog::InstalledCatalog::load(&cooked_path);

        let icon_mgr = Arc::new(IconCacheManager::new());
        icon_mgr.index_cooked_dir(&cooked_path);
        let (tx, rx) = mpsc::channel();

        // Bounded persistent icon worker pool (2 threads, wakes UI via request_repaint)
        let (icon_job_tx, icon_job_rx) = mpsc::channel::<IconJob>();
        let icon_rx_shared = Arc::new(Mutex::new(icon_job_rx));
        for _ in 0..2 {
            let mgr = Arc::clone(&icon_mgr);
            let rx_w = Arc::clone(&icon_rx_shared);
            let tx_w = tx.clone();
            let ctx_w = cc.egui_ctx.clone();
            thread::spawn(move || {
                loop {
                    let job = {
                        let Ok(guard) = rx_w.lock() else { break };
                        guard.recv()
                    };
                    let Ok(j) = job else { break };
                    let (base_im, _) = mgr.get_icon_sync(&j.cooked_dir, &j.item, j.sz >= 48);
                    let comp = composite_icon_with_paint(&base_im, j.paint.as_ref(), j.sz);
                    let _ = tx_w.send(WorkerEvent::IconReady {
                        cooked_dir_gen: j.cooked_dir_gen,
                        cache_key: j.cache_key,
                        rgba: comp,
                    });
                    ctx_w.request_repaint();
                }
            });
        }

        // Bounded persistent Workshop thumbnail worker pool (2 threads, wakes UI via request_repaint)
        let (ws_thumb_tx, ws_thumb_rx) = mpsc::channel::<String>();
        let ws_rx_shared = Arc::new(Mutex::new(ws_thumb_rx));
        for _ in 0..2 {
            let rx_w = Arc::clone(&ws_rx_shared);
            let tx_w = tx.clone();
            let ctx_w = cc.egui_ctx.clone();
            thread::spawn(move || {
                loop {
                    let next_url = {
                        let Ok(guard) = rx_w.lock() else { break };
                        guard.recv()
                    };
                    let Ok(url) = next_url else { break };
                    let rgba = fetch_or_cache_thumb(&url);
                    let _ = tx_w.send(WorkerEvent::WorkshopThumbDone { url, rgba });
                    ctx_w.request_repaint();
                }
            });
        }

        let presets = load_all_presets_from_hub();
        let workshop_library = list_library_maps();
        let rl_platform = infer_platform_from_cooked_dir(&cooked_path);
        let initial_rl_running = is_rocket_league_running();
        let rl_running_flag = Arc::new(AtomicBool::new(initial_rl_running));
        if std::env::var_os("RL_SWAPPER_SCREENSHOT_DIR").is_none() {
            let flag_bg = rl_running_flag.clone();
            let ctx_bg = cc.egui_ctx.clone();
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(2));
                    let now = is_rocket_league_running();
                    let prev = flag_bg.swap(now, Ordering::Relaxed);
                    if now != prev {
                        ctx_bg.request_repaint();
                    }
                }
            });
        }

        if std::env::var_os("RL_SWAPPER_SCREENSHOT_DIR").is_none() {
            cleanup_old_update_artifacts();
        }
        let loading_targets = list_loading_screen_targets(&cooked_path);
        let sky_arenas = list_sky_arenas(&cooked_path);
        let (
            gfx_cfg,
            gfx_selected_preset,
            gfx_ini_dark_now,
            gfx_inferred_preset,
            gfx_ini_readonly_now,
            gfx_has_backup,
        ) = read_current_graphics_settings()
            .map(|(c, ro, bak)| {
                let dark = c.dark_lighting;
                let badge = infer_graphics_preset_badge(&c).map(|s| s.to_string());
                let sel_pid = infer_graphics_preset_id(&c).unwrap_or(GraphicsPresetId::ProEsport);
                (c, sel_pid, dark, badge, ro, bak)
            })
            .unwrap_or_else(|| {
                (
                    GraphicsPresetId::ProEsport.config(),
                    GraphicsPresetId::ProEsport,
                    false,
                    None,
                    false,
                    false,
                )
            });
        let (inp_cfg, inp_ini_readonly_now, inp_has_backup, inp_ini_exists) = read_current_input_settings()
            .map(|(c, ro, bak)| (c, ro, bak, true))
            .unwrap_or_else(|| {
                (
                    InputIniSettings::default(),
                    false,
                    false,
                    ta_input_ini_path().is_some_and(|p| p.is_file()),
                )
            });
        let inp_config_dir_cache = ta_input_ini_path().and_then(|f| f.parent().map(|d| d.to_path_buf()));
        let gfx_ini_path_cache = ta_system_settings_path().map(|p| p.display().to_string());
        let cooked_dir_exists = cooked_path.is_dir();
        let saved_slot_idx = state.last_slot_idx.min(ORDERED_SLOTS.len() - 1);
        let is_snap_mode = std::env::var_os("RL_SWAPPER_SCREENSHOT_DIR").is_some();
        set_ui_sounds_enabled(state.ui_sounds_enabled);

        let mut app = Self {
            cooked_dir: state.cooked_dir.clone(),
            state,
            storage,
            active_tab: ActiveTab::Cosmetics,
            active_slot_idx: saved_slot_idx,
            items_by_slot,
            catalog_report,
            coalesced_int_sig: ops::coalesced_int_signature(&cooked_path),
            avatar_borders,
            player_banners,
            paints: official_paints(),
            selected_paint_idx: None,
            custom_hex_color: [0, 229, 255],
            use_custom_hex: false,
            strip_owned_paint: false,
            second_paint_enabled: false,
            second_channel_idx: 0,
            second_paint_idx: None,
            second_use_custom_hex: false,
            second_custom_hex_color: [255, 80, 120],
            paint_glow_scale: 1.0,
            color_profile_cache: HashMap::new(),
            pending_color_profiles: HashSet::new(),
            cooked_dir_gen: 1,
            last_want_pkg: String::new(),
            intro: if is_snap_mode {
                None
            } else {
                AsciiBirdIntro::new(include_bytes!("../../../assets/logo.png"))
            },
            want_search: String::new(),
            have_search: String::new(),
            selected_want_idx: 0,
            selected_have_idx: 0,
            body_hitbox_filter: None,
            cosmetic_swapped_only: false,
            cache_slot_key: (String::new(), None, "\x01".into()),
            cached_want_idxs: Vec::new(),
            cache_have_key: (String::new(), None, "\x01".into(), false, 0),
            cached_have_idxs: Vec::new(),
            egui_ctx: Some(cc.egui_ctx.clone()),
            icon_mgr,
            icon_job_tx,
            tx,
            rx,
            gpu_icons: HashMap::new(),
            gpu_icon_order: VecDeque::new(),
            pending_icons: HashSet::new(),
            pending_icon_uploads: VecDeque::new(),
            pending_ws_uploads: VecDeque::new(),
            is_busy: false,
            op_progress: None,
            status_text: "Ready".into(),
            status_is_error: false,
            decal_car_label: "Octane",
            decal_filter_car_only: true,
            decal_target_idx: 0,
            decal_target_search: String::new(),
            cache_decal_key: None,
            cached_decal_idxs: Vec::new(),
            saved_decals_cache: Vec::new(),
            saved_decals_at: None,
            ac_decal_packs: Vec::new(),
            ac_decal_idx: 0,
            decal_diffuse_base_img: None,
            decal_custom_img: None,
            decal_mask_img: None,
            decal_custom_path: "Octane UV".into(),
            decal_primary_rgb: [30, 64, 175],
            decal_accent_rgb: [56, 189, 248],
            decal_preview_tex: None,
            decal_preview_dirty: true,
            decal_initialized: false,
            decal_3d_mode: true,
            decal_yaw: 36.0,
            decal_pitch: 18.0,
            decal_zoom: 1.05,
            decal_meshes: HashMap::new(),
            decal_failed_meshes: HashSet::new(),
            decal_finish_override: None,
            decal_cover_glass: false,
            decal_sticker_view: StickerProjectionView::Top,
            decal_sticker_mirror: true,
            decal_show_advanced: false,
            pfp_border_idx: 0,
            pfp_search: String::new(),
            cache_pfp_q: None,
            cached_pfp_idxs: Vec::new(),
            saved_pfps_cache: Vec::new(),
            saved_pfps_at: None,
            pfp_custom_img: None,
            pfp_composited_img: None,
            pfp_custom_path: String::new(),
            pfp_source_path: None,
            pfp_preview_tex: None,
            pfp_preview_pkg: None,
            pfp_preview_dirty: true,
            banner_target_idx: 0,
            banner_search: String::new(),
            cache_banner_q: None,
            cached_banner_idxs: Vec::new(),
            saved_banners_cache: Vec::new(),
            saved_banners_at: None,
            banner_custom_img: None,
            banner_custom_path: "Banner Template".into(),
            banner_source_path: None,
            banner_player_name: String::new(),
            banner_bake_name: false,
            banner_preview_tex: None,
            banner_preview_dirty: true,
            banner_initialized: false,
            ac_ball_packs: Vec::new(),
            ac_ball_idx: 0,
            saved_balls_cache: Vec::new(),
            saved_balls_at: None,
            ball_custom_img: None,
            ball_normal_img: None,
            ball_mask_img: None,
            ball_custom_path: "Vanilla Match Ball".into(),
            ball_orb_tex: None,
            ball_norm_tex: None,
            ball_mask_tex: None,
            ball_orb_dirty: true,
            ball_initialized: false,
            ball_include_mutators: true,
            ball_show_advanced: false,
            hud_cfg: HudStudioConfig::default(),
            hud_preview_tex: None,
            hud_preview_dirty: true,
            fl_mode: 0,
            flag_target_idx: 0,
            flag_search: String::new(),
            flag_search_cache_key: None,
            cached_flag_antenna_idxs: Vec::new(),
            saved_flags_cache: Vec::new(),
            saved_flags_at: None,
            saved_loads_cache: Vec::new(),
            saved_loads_at: None,
            flag_custom_img: None,
            flag_custom_label: String::new(),
            flag_source_path: None,
            flag_preview_tex: None,
            flag_preview_dirty: true,
            loading_targets,
            loading_target_idx: 0,
            loading_custom_img: None,
            loading_custom_label: "Neon Synth Sunset (Built-in)".into(),
            loading_source_path: None,
            loading_preview_tex: None,
            loading_preview_dirty: true,
            gfx_selected_preset,
            gfx_cfg,
            gfx_lock_readonly: true,
            gfx_ini_readonly_now,
            gfx_ini_dark_now,
            gfx_inferred_preset,
            gfx_has_backup,
            gfx_keep_res_on_import: true,
            gfx_show_diff: false,
            gfx_ini_path_cache,
            gfx_ini_raw_cache: String::new(),
            gfx_diff_cache_dirty: true,
            gfx_diff_cache_sig: String::new(),
            gfx_diff_cached_rows: Vec::new(),
            inp_cfg,
            inp_lock_readonly: false,
            inp_ini_readonly_now,
            inp_has_backup,
            inp_ini_exists,
            inp_config_dir_cache,
            coalesced_langs: Vec::new(),
            coalesced_selected_file: String::new(),
            coalesced_archive: None,
            coalesced_cat_idx: 0,
            coalesced_search: String::new(),
            coalesced_dirty: false,
            coalesced_load_attempted: false,
            coalesced_source: None,
            coalesced_rev: 1,
            coalesced_rows_cache_key: (String::new(), usize::MAX, String::new(), 0),
            coalesced_cached_rows: Vec::new(),
            audio_cat_idx: 0,
            audio_donor_search: String::new(),
            audio_target_search: String::new(),
            audio_donor_idx: 0,
            audio_target_idx: 0,
            audio_bnk_cache: Vec::new(),
            audio_bnk_cache_key: (String::new(), 0),
            audio_bnk_scanning: false,
            audio_bnk_scan_gen: 0,
            gameplay_sfx_scan_gen: 0,
            modal_was_open: false,
            audio_donor_cache_key: (usize::MAX, String::new(), 0, 0),
            audio_cached_donors: Vec::new(),
            audio_target_cache_key: (usize::MAX, String::new(), 0, 0),
            audio_cached_targets: Vec::new(),
            audio_selected_stream_idx: None,
            audio_player: AudioPreviewPlayer::default(),
            audio_preview_gen: 0,
            audio_loading_preview_key: None,
            audio_custom_path: None,
            audio_custom_label: String::new(),
            audio_custom_pcm: None,
            audio_custom_edits: CustomAudioEditParams::default(),
            audio_custom_wav: None,
            audio_custom_duration: 0.0,
            audio_custom_filter_cat: 0,
            audio_pkg_bnk_cache: HashMap::new(),
            audio_pkg_resolving: HashSet::new(),
            audio_item_bnk_map: HashMap::new(),
            saved_custom_audio_cache: Vec::new(),
            saved_custom_audio_at: None,
            custom_audio_load_gen: 0,
            gameplay_sfx_cache: Vec::new(),
            gameplay_sfx_cache_key: (String::new(), 0),
            gameplay_sfx_scanning: false,
            gameplay_sfx_search: String::new(),
            gameplay_sfx_group_filter: 0,
            gameplay_sfx_selected_idx: 0,
            gameplay_sfx_selected_var_idx: None,
            sky_arenas,
            sky_selected_idx: 0,
            sky_search: String::new(),
            sky_preset_idx: 0,
            sky_custom_img: None,
            sky_label: String::new(),
            sky_brightness: 1.0,
            sky_hide_clouds: true,
            sky_match_lighting: true,
            sky_mapping_mode: SkyMappingMode::Panorama360,
            sky_palette_preview: None,
            sky_preview_tex: None,
            sky_preview_dirty: true,
            saved_skies_cache: Vec::new(),
            saved_skies_at: None,
            replays_cache: Vec::new(),
            replays_dirty: true,
            replays_loading: false,
            replays_rev: 0,
            replays_filter_key: (String::new(), usize::MAX, 0),
            replays_cached_idxs: Vec::new(),
            replays_search: String::new(),
            replays_selected_idx: 0,
            replays_rename_buf: String::new(),
            replays_rename_path: None,
            last_archived_replay: None,
            crop_modal: None,
            audio_trim_modal: None,
            workshop_library,
            workshop_selected_idx: 0,
            workshop_selected_online_idx: None,
            workshop_local_thumb: (String::new(), None),
            workshop_missing_deps: Vec::new(),
            workshop_online_items: Vec::new(),
            workshop_online_loading: false,
            workshop_online_attempted: false,
            workshop_online_search: String::new(),
            workshop_direct_only: false,
            workshop_source_filter: 0,
            workshop_sort_mode: 0,
            cache_ws_key: (String::new(), false, 0, 0, usize::MAX),
            cached_ws_idxs: Vec::new(),
            workshop_online_thumbs: HashMap::new(),
            ws_thumb_order: VecDeque::new(),
            workshop_online_pending_thumbs: HashSet::new(),
            workshop_online_failed_thumbs: HashSet::new(),
            ws_thumb_tx,
            workshop_dl_progress: None,
            ws_show_advanced: false,
            workshop_cached_tex_count: count_cached_workshop_textures(),
            presets,
            new_preset_name: "My Preset".into(),
            review: Default::default(),
            health_report: None,
            health_bak_set: HashSet::new(),
            health_scan_gen: 0,
            cooked_dir_exists,
            swaps_revision: 1,
            show_reset_modal: false,
            update_checking: false,
            update_available: None,
            show_update_modal: false,
            update_downloading: false,
            update_dl_progress: None,
            update_error: None,
            rl_running: initial_rl_running,
            rl_running_flag,
            rl_restarting: false,
            rl_platform,
            epic_active_account: None,
            epic_profiles: Vec::new(),
            epic_accounts_dirty: true,
            epic_eglv2_detected: false,
            epic_confirm_delete: None,
            epic_window_was_focused: true,
            dwm_blackout_applied: false,
            intro_small_icon_hidden: false,
            owned_hicons: Vec::new(),
            snap_state: std::env::var_os("RL_SWAPPER_SCREENSHOT_DIR").map(|d| {
                let pfx = std::env::var("RL_SWAPPER_SCREENSHOT_PREFIX").unwrap_or_else(|_| "ui".into());
                (PathBuf::from(d), pfx, 0usize, 0u8)
            }),
        };
        if !is_snap_mode {
            app.trigger_update_check(false);
            app.refresh_epic_accounts();
        }
        app.refresh_config_status(false);
        app.refresh_health_report();
        app.sync_studio_from_active(false);
        app
    }

    fn trigger_update_check(&mut self, manual: bool) {
        if self.update_checking || self.update_downloading {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        if manual {
            self.status_is_error = false;
            self.status_text = "Checking GitHub for updates...".into();
        }
        self.spawn_background(BackgroundJob::UpdateCheck, move |tx| {
            let res = check_latest_github_release();
            let _ = tx.send(WorkerEvent::UpdateCheckDone { manual, res });
        });
    }

    fn trigger_update_download(&mut self, ctx: &egui::Context) {
        if self.update_downloading {
            return;
        }
        if let Some(reason) = self.update_restart_blocker() {
            self.update_error = Some(reason.into());
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        self.update_downloading = true;
        self.update_error = None;
        self.update_dl_progress = Some((0, info.asset_size));
        self.status_is_error = false;
        self.status_text = format!("Downloading {}...", info.tag_name);
        let tx = self.tx.clone();
        let ctx_cl = ctx.clone();
        thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut last_sent = 0u64;
                download_update_binary_with_progress(&info, |dl, tot| {
                    if dl == 0 || dl.saturating_sub(last_sent) >= 65536 {
                        last_sent = dl;
                        let _ = tx.send(WorkerEvent::UpdateDownloadProgress {
                            downloaded: dl,
                            total: tot,
                        });
                        ctx_cl.request_repaint();
                    }
                })
            }))
            .unwrap_or_else(|_| Err("Update download encountered an unexpected error".into()));
            let _ = tx.send(WorkerEvent::UpdateDownloadDone(res));
            ctx_cl.request_repaint();
        });
    }

    fn current_slot(&self) -> &'static str {
        ORDERED_SLOTS[self.active_slot_idx.min(ORDERED_SLOTS.len() - 1)]
    }

}

#[cfg(target_os = "windows")]
unsafe fn find_own_main_hwnd() -> winapi::shared::windef::HWND {
    use std::os::windows::ffi::OsStrExt;
    use winapi::shared::minwindef::DWORD;
    use winapi::um::processthreadsapi::GetCurrentProcessId;
    use winapi::um::winuser::{FindWindowW, GetActiveWindow, GetWindowThreadProcessId};

    let my_pid = GetCurrentProcessId();
    let title: Vec<u16> = std::ffi::OsStr::new("RL Swapper").encode_wide().chain(Some(0)).collect();
    let mut hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
    if !hwnd.is_null() {
        let mut wpid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut wpid);
        if wpid != my_pid {
            hwnd = std::ptr::null_mut();
        }
    }
    if hwnd.is_null() {
        let act = GetActiveWindow();
        if !act.is_null() {
            let mut wpid: DWORD = 0;
            GetWindowThreadProcessId(act, &mut wpid);
            if wpid == my_pid {
                hwnd = act;
            }
        }
    }
    hwnd
}

#[cfg(target_os = "windows")]
fn apply_win32_oled_black_titlebar() -> bool {
    use winapi::shared::minwindef::{BOOL, DWORD};
    use winapi::um::dwmapi::DwmSetWindowAttribute;

    unsafe {
        let hwnd = find_own_main_hwnd();
        if hwnd.is_null() {
            return false;
        }
        const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
        const DWMWA_BORDER_COLOR: DWORD = 34;
        const DWMWA_CAPTION_COLOR: DWORD = 35;
        const DWMWA_TEXT_COLOR: DWORD = 36;

        let dark: BOOL = 1;
        let caption_black: DWORD = 0x0000_0000; // pure #000000 OLED pitch black
        let border_subtle: DWORD = 0x002E_2622; // matches BORDER_SUBTLE (34, 38, 46 in BGR)
        let text_primary: DWORD = 0x00F6_F2EE; // matches TEXT_PRIMARY (238, 242, 246 in BGR)

        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const BOOL as *const _,
            std::mem::size_of::<BOOL>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_black as *const DWORD as *const _,
            std::mem::size_of::<DWORD>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_subtle as *const DWORD as *const _,
            std::mem::size_of::<DWORD>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text_primary as *const DWORD as *const _,
            std::mem::size_of::<DWORD>() as DWORD,
        );
        true
    }
}

#[cfg(target_os = "windows")]
fn create_transparent_16x16_hicon() -> Option<isize> {
    use winapi::um::winuser::CreateIcon;
    let and_mask = [0xFFu8; 32]; // 16x16 @ 1bpp = 2 bytes/row * 16 rows
    let xor_mask = [0x00u8; 32];
    let h = unsafe { CreateIcon(std::ptr::null_mut(), 16, 16, 1, 1, and_mask.as_ptr(), xor_mask.as_ptr()) };
    if h.is_null() { None } else { Some(h as isize) }
}

#[cfg(target_os = "windows")]
fn create_rgba_hicon(img: &RgbaImage) -> Option<isize> {
    use winapi::um::wingdi::{CreateBitmap, DeleteObject};
    use winapi::um::winuser::{CreateIconIndirect, ICONINFO};

    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let mask_stride = (((w + 15) / 16) * 2) as usize;
    let mut and_mask = vec![0x00u8; mask_stride * h as usize];
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for (y, row) in img.rows().enumerate() {
        for (x, px) in row.enumerate() {
            let [r, g, b, a] = px.0;
            if a < 128 {
                and_mask[y * mask_stride + (x / 8)] |= 0x80u8 >> (x % 8);
                bgra.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                bgra.extend_from_slice(&[b, g, r, a]);
            }
        }
    }

    unsafe {
        let h_color = CreateBitmap(w as i32, h as i32, 1, 32, bgra.as_ptr() as *const _);
        if h_color.is_null() {
            return None;
        }
        let h_mask = CreateBitmap(w as i32, h as i32, 1, 1, and_mask.as_ptr() as *const _);
        if h_mask.is_null() {
            DeleteObject(h_color as *mut _);
            return None;
        }
        let mut ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: h_mask,
            hbmColor: h_color,
        };
        let hicon = CreateIconIndirect(&mut ii);
        DeleteObject(h_color as *mut _);
        DeleteObject(h_mask as *mut _);
        if hicon.is_null() { None } else { Some(hicon as isize) }
    }
}

#[cfg(target_os = "windows")]
fn set_win32_titlebar_small_icon(hicon: isize) -> bool {
    use winapi::shared::minwindef::{LPARAM, WPARAM};
    use winapi::um::winuser::{SendMessageW, ICON_SMALL, WM_SETICON};

    unsafe {
        let hwnd = find_own_main_hwnd();
        if hwnd.is_null() {
            return false;
        }
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, hicon as LPARAM);
        true
    }
}

#[cfg(target_os = "windows")]
fn set_win32_both_icons(small_hicon: isize, big_hicon: isize) -> bool {
    use winapi::shared::minwindef::{LPARAM, WPARAM};
    use winapi::um::winuser::{SendMessageW, ICON_BIG, ICON_SMALL, WM_SETICON};

    unsafe {
        let hwnd = find_own_main_hwnd();
        if hwnd.is_null() {
            return false;
        }
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, small_hicon as LPARAM);
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, big_hicon as LPARAM);
        true
    }
}

#[cfg(target_os = "windows")]
fn destroy_win32_hicons(handles: &mut Vec<isize>) {
    use winapi::shared::windef::HICON;
    use winapi::um::winuser::DestroyIcon;
    for h in handles.drain(..) {
        if h != 0 {
            unsafe {
                let _ = DestroyIcon(h as HICON);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_win32_oled_black_titlebar() -> bool {
    true
}

#[cfg(not(target_os = "windows"))]
fn create_transparent_16x16_hicon() -> Option<isize> {
    None
}

#[cfg(not(target_os = "windows"))]
fn create_rgba_hicon(_img: &RgbaImage) -> Option<isize> {
    None
}

#[cfg(not(target_os = "windows"))]
fn set_win32_titlebar_small_icon(_hicon: isize) -> bool {
    true
}

#[cfg(not(target_os = "windows"))]
fn set_win32_both_icons(_small_hicon: isize, _big_hicon: isize) -> bool {
    true
}

#[cfg(not(target_os = "windows"))]
fn destroy_win32_hicons(handles: &mut Vec<isize>) {
    handles.clear();
}

impl RLSwapperGui {
    fn begin_frame(&mut self, ctx: &egui::Context) {
        begin_ui_sound_frame();
        if ctx.style().visuals.window_fill != BG_SURFACE || !ctx.style().visuals.dark_mode {
            configure_minimal_black_style(ctx);
        }
        if self.egui_ctx.is_none() {
            self.egui_ctx = Some(ctx.clone());
        }
        if !self.dwm_blackout_applied {
            self.dwm_blackout_applied = apply_win32_oled_black_titlebar();
        }
        if self.intro.is_some() && !self.intro_small_icon_hidden {
            if let Some(h) = create_transparent_16x16_hicon() {
                if set_win32_titlebar_small_icon(h) {
                    self.owned_hicons.push(h);
                    self.intro_small_icon_hidden = true;
                } else {
                    let mut tmp = vec![h];
                    destroy_win32_hicons(&mut tmp);
                }
            } else {
                self.intro_small_icon_hidden = true;
            }
        }

        // Poll audio preview timer globally and stop audio cleanly when leaving the Audio tab (unless cutter modal is open)
        if self.active_tab != ActiveTab::Audio
            && self.audio_trim_modal.is_none()
            && (self.audio_player.playing_key.is_some() || self.audio_loading_preview_key.is_some())
        {
            self.stop_audio_preview();
        } else if self.audio_player.poll_is_playing() || self.audio_loading_preview_key.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                WorkerEvent::PresetReview(request, result) => self.review_event(request, *result),
                WorkerEvent::HealthReady { gen, report: rep } => {
                    if gen != self.health_scan_gen {
                        continue;
                    }
                    let new_set: HashSet<String> = rep
                        .bak_filenames
                        .iter()
                        .map(|s| s.to_ascii_lowercase())
                        .collect();
                    let set_changed = new_set != self.health_bak_set;
                    self.health_bak_set = new_set;
                    self.cooked_dir_exists = rep.cooked_exists;
                    self.health_report = Some(rep);
                    if set_changed {
                        self.bump_swaps_revision();
                    }
                }
                WorkerEvent::AudioBnkIndexReady { gen, cooked_dir, revision, banks } => {
                    if gen == self.audio_bnk_scan_gen {
                        self.audio_bnk_scanning = false;
                        if cooked_dir == self.cooked_dir && revision == self.swaps_revision {
                            self.audio_bnk_cache = banks;
                            self.audio_bnk_cache_key = (cooked_dir, revision);
                            self.rebuild_audio_item_bnk_map();
                        }
                    }
                }
                WorkerEvent::GameplaySfxCatalogReady { gen, cooked_dir, revision, entries } => {
                    if gen == self.gameplay_sfx_scan_gen {
                        self.gameplay_sfx_scanning = false;
                        if cooked_dir == self.cooked_dir && revision == self.swaps_revision {
                            self.gameplay_sfx_cache = entries;
                            self.gameplay_sfx_cache_key = (cooked_dir, revision);
                        }
                    }
                }
                WorkerEvent::AudioPkgBnkResolved { gen, pkg_key, bnk_name } => {
                    if gen == self.cooked_dir_gen {
                        self.audio_pkg_resolving.remove(&pkg_key);
                        self.audio_pkg_bnk_cache.insert(pkg_key, bnk_name);
                        self.rebuild_audio_item_bnk_map();
                    }
                }
                WorkerEvent::AudioPreviewReady { gen, key, stream_idx, res } => {
                    if gen != self.audio_preview_gen
                        || self.audio_loading_preview_key.as_deref() != Some(key.as_str()) {
                        continue;
                    }
                    self.audio_loading_preview_key = None;
                    match res {
                        Ok((wav, dur, resolved_pair)) => {
                            let mut normalized_key = key;
                            if let Some((pkg_k, bnk_n)) = resolved_pair {
                                normalized_key =
                                    format!("{}#{}", bnk_n.to_ascii_lowercase(), stream_idx);
                                self.audio_pkg_bnk_cache.insert(pkg_k, Some(bnk_n));
                                self.rebuild_audio_item_bnk_map();
                            }
                            if gen == self.audio_preview_gen && self.active_tab == ActiveTab::Audio {
                                if let Err(e) = self.audio_player.play_wav(normalized_key, wav, dur) {
                                    self.status_is_error = true;
                                    self.status_text = e;
                                }
                            }
                        }
                        Err(e) => {
                            if gen == self.audio_preview_gen {
                                self.status_is_error = true;
                                self.status_text = format!("Preview failed: {}", e);
                            }
                        }
                    }
                }
                WorkerEvent::CustomAudioLoaded { gen, path, name, res } => {
                    if gen != self.custom_audio_load_gen {
                        continue;
                    }
                    match res {
                        Ok((pcm, wav, dur)) => {
                            self.saved_custom_audio_at = None;
                            self.audio_custom_path = Some(path);
                            self.audio_custom_label = name.clone();
                            self.audio_custom_pcm = Some(pcm);
                            self.audio_custom_edits = CustomAudioEditParams {
                                trim_start_secs: 0.0,
                                trim_end_secs: dur,
                                gain_db: 0.0,
                                fade_out_secs: 0.0,
                            };
                            self.audio_custom_wav = Some(wav);
                            self.audio_custom_duration = dur;
                            if self.active_tab == ActiveTab::Audio
                                && self.crop_modal.is_none()
                                && !self.show_reset_modal
                                && !self.show_update_modal
                            {
                                self.open_audio_trim_modal_from_current();
                            }
                            self.status_is_error = false;
                            self.status_text = format!(
                                "Loaded '{}' ({}) — slide handles to cut or click Apply Cut",
                                name,
                                format_duration_short(dur)
                            );
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = format!("Could not load audio file: {}", e);
                        }
                    }
                }
                WorkerEvent::ColorProfileReady { gen, pkg_key, profile } => {
                    if gen == self.cooked_dir_gen {
                        self.pending_color_profiles.remove(&pkg_key);
                        if let Some(prof) = profile {
                            self.color_profile_cache.insert(pkg_key, prof);
                        }
                    }
                }
                WorkerEvent::IconReady { cooked_dir_gen, cache_key, rgba } => {
                    if cooked_dir_gen != self.cooked_dir_gen {
                        continue;
                    }
                    self.pending_icon_uploads
                        .push_back((cooked_dir_gen, cache_key, rgba));
                }
                WorkerEvent::CategorySyncDone { slot, local, web } => {
                    self.is_busy = false;
                    self.op_progress = None;
                    self.status_is_error = false;
                    self.cooked_dir_gen = self.cooked_dir_gen.wrapping_add(1);
                    self.gpu_icons.clear();
                    self.gpu_icon_order.clear();
                    self.pending_icons.clear();
                    self.pending_icon_uploads.clear();
                    self.status_text = format!("Synced {}: {} local · {} online", slot, local, web);
                }
                WorkerEvent::WorkshopCatalogDone(res) => {
                    self.workshop_online_loading = false;
                    match res {
                        Ok(items) => {
                            let cnt = items.len();
                            let selected = self.workshop_selected_online_idx
                                .and_then(|i| self.workshop_online_items.get(i));
                            self.workshop_selected_online_idx = selected.and_then(|old|
                                items.iter().position(|new| new.download_url == old.download_url));
                            self.workshop_online_items = items;
                            self.cache_ws_key.4 = usize::MAX;
                            self.status_is_error = false;
                            self.status_text = format!("{} online maps ready", cnt);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::WorkshopThumbDone { url, rgba } => {
                    if let Some(im) = rgba {
                        self.pending_ws_uploads.push_back((url, im));
                    } else {
                        self.workshop_online_pending_thumbs.remove(&url);
                        if self.workshop_online_failed_thumbs.len() >= MAX_FAILED_THUMBS {
                            self.workshop_online_failed_thumbs.clear();
                        }
                        self.workshop_online_failed_thumbs.insert(url);
                    }
                }
                WorkerEvent::WorkshopDownloadProgress(prog) => {
                    self.workshop_dl_progress = Some(prog);
                }
                WorkerEvent::WorkshopDeleteDone(result) => {
                    self.is_busy = false;
                    self.status_is_error = result.is_err();
                    self.status_text = match result {
                        Ok(name) => {
                            self.refresh_workshop_library();
                            format!("Deleted map '{name}'")
                        }
                        Err(error) => error,
                    };
                }
                WorkerEvent::WorkshopDownloadDone(res) => {
                    self.is_busy = false;
                    self.op_progress = None;
                    self.workshop_dl_progress = None;
                    match res {
                        Ok((entry, deps)) => {
                            self.workshop_library = list_library_maps();
                            if let Some(pos) = self.workshop_library.iter().position(|e| e.id == entry.id) {
                                self.workshop_selected_idx = pos;
                            }
                            self.workshop_selected_online_idx = None;
                            self.workshop_missing_deps = deps;
                            self.workshop_local_thumb = (String::new(), None);
                            self.status_is_error = false;
                            self.status_text = format!("Downloaded '{}'", entry.name);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::WorkshopTexturesDone(res) => {
                    self.is_busy = false;
                    self.op_progress = None;
                    self.workshop_dl_progress = None;
                    match res {
                        Ok((copied, _skipped, cached_total, newly_copied_files)) => {
                            self.workshop_cached_tex_count = cached_total;
                            for f in newly_copied_files {
                                self.state.track_extra(&self.cooked_dir, f);
                            }
                            self.save_state();
                            if let Some(sel) = self.workshop_library.get(self.workshop_selected_idx) {
                                self.workshop_missing_deps = scan_upk_external_dependencies(
                                    &get_workshop_library_dir().join(&sel.id).join(&sel.map_file_rel),
                                    Path::new(&self.cooked_dir),
                                );
                            }
                            append_swap_history_log(&format!(
                                "WORKSHOP TEXTURES: installed {} new packages ({} cached in Hub)",
                                copied, cached_total
                            ));
                            self.status_is_error = false;
                            self.status_text = format!(
                                "Workshop Textures installed ({} new in CookedPCConsole · {} cached in Hub)",
                                copied, cached_total
                            );
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::WorkshopLoadDone { success, message, rec, missing_deps, workshop_map_id, installed_extras } => {
                    self.is_busy = false;
                    self.op_progress = None;
                    self.status_is_error = !success;
                    self.status_text = message;
                    self.workshop_missing_deps = missing_deps;
                    let prior_studio = self.state.active_studio.clone();
                    if success {
                        self.state.active_studio.workshop_map_id = workshop_map_id;
                        for ex in installed_extras {
                            self.state.track_extra(&self.cooked_dir, ex);
                        }
                    }
                    if let Some(r) = rec {
                        self.record_swap_in_batch(*r, &prior_studio);
                        self.save_state();
                    }
                    self.refresh_health_report();
                }
                WorkerEvent::RlRestartDone(res) => {
                    self.rl_restarting = false;
                    let now_run = is_rocket_league_running();
                    self.rl_running_flag.store(now_run, Ordering::Relaxed);
                    self.rl_running = now_run;
                    match res {
                        Ok(msg) => {
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::EpicAccountsLoaded {
                    detected,
                    active,
                    profiles,
                } => {
                    self.epic_eglv2_detected = detected;
                    self.epic_active_account = active;
                    self.epic_profiles = profiles;
                    if let Some(ref pend) = self.epic_confirm_delete {
                        if !self.epic_profiles.iter().any(|p| &p.folder_path == pend) {
                            self.epic_confirm_delete = None;
                        }
                    }
                }
                WorkerEvent::EpicAccountOpDone(res) => {
                    self.is_busy = false;
                    self.op_progress = None;
                    self.refresh_epic_accounts();
                    match res {
                        Ok(msg) => {
                            self.status_is_error = false;
                            self.status_text = msg;
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::UpdateCheckDone { manual, res } => {
                    self.update_checking = false;
                    match res {
                        Ok(Some(info)) => {
                            let tag = info.tag_name.clone();
                            self.update_available = Some(info);
                            self.show_update_modal = true;
                            self.status_is_error = false;
                            self.status_text = format!("Update available: {} (accept to install)", tag);
                        }
                        Ok(None) => {
                            self.update_available = None;
                            if manual {
                                self.status_is_error = false;
                                self.status_text = format!("Up to date (v{})", CURRENT_APP_VERSION);
                            }
                        }
                        Err(e) => {
                            if manual {
                                self.status_is_error = true;
                                self.status_text = e;
                            }
                        }
                    }
                }
                WorkerEvent::UpdateDownloadProgress { downloaded, total } => {
                    self.update_dl_progress = Some((downloaded, total));
                }
                WorkerEvent::UpdateDownloadDone(res) => {
                    self.update_downloading = false;
                    self.update_dl_progress = None;
                    if let Some(reason) = self.update_restart_blocker() {
                        self.update_error = Some(reason.into());
                        self.show_update_modal = true;
                        continue;
                    }
                    match res {
                        Ok(staged_exe) => match apply_downloaded_update_and_relaunch(&staged_exe) {
                            Ok(()) => {
                                self.status_is_error = false;
                                self.status_text = "Restarting to install update...".into();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            Err(e) => {
                                self.update_error = Some(e.clone());
                                self.status_is_error = true;
                                self.status_text = e;
                            }
                        },
                        Err(e) => {
                            self.update_error = Some(e.clone());
                            self.status_is_error = true;
                            self.status_text = e;
                        }
                    }
                }
                WorkerEvent::ReplayListReady(replays) => self.accept_replay_list(replays),
                WorkerEvent::ReplayChangeDone(result) => {
                    self.is_busy = false;
                    self.status_is_error = result.is_err();
                    if matches!(&result, Ok(ReplayChange::Archived(_) | ReplayChange::Restored(_) | ReplayChange::Renamed)) {
                        self.replays_dirty = true;
                    }
                    self.status_text = match result {
                        Ok(ReplayChange::Archived(saved)) => {
                            let msg = format!("Replay removed. Recovery copy saved at {}", saved.copy.display());
                            self.last_archived_replay = Some(saved);
                            msg
                        }
                        Ok(ReplayChange::Restored(path)) => {
                            self.last_archived_replay = None;
                            self.replays_rename_path = Some(path);
                            self.replays_search.clear();
                            "Replay restored to its original folder.".into()
                        }
                        Ok(ReplayChange::Renamed) => "Renamed replay".into(),
                        Ok(ReplayChange::Exported(path)) => format!("Exported replay to {}", path.display()),
                        Err(e) => e,
                    };
                }
                WorkerEvent::ReplayBackupDone(result) => {
                    self.is_busy = false;
                    self.status_is_error = result.is_err();
                    self.status_text = match result {
                        Ok((0, _)) => "No new replay copies needed".into(),
                        Ok((count, dir)) => format!("Saved {count} new replay backup(s) in {}", dir.display()),
                        Err(e) => e,
                    };
                }
                WorkerEvent::BackgroundFailed(job) => self.background_failed(job),
                WorkerEvent::WorkerPanicked(msg) => {
                    self.review.fail_worker(&msg);
                    self.is_busy = false;
                    self.op_progress = None;
                    self.workshop_dl_progress = None;
                    self.status_is_error = true;
                    self.status_text = msg;
                }
                WorkerEvent::OperationProgress { done, total, label } => {
                    self.op_progress = Some((done, total, label));
                }
                WorkerEvent::OperationDone { success, message, swapped_pkgs, cleared_pkgs, studio_delta } => {
                    let mut studio_delta = studio_delta.map(|delta| *delta);
                    let reviewed = self.review.done(&message, &mut studio_delta);
                    self.is_busy = false;
                    self.op_progress = None;
                    self.status_is_error = !success;
                    self.status_text = message;
                    let mut changed = false;
                    let mut cosmetic_pairs: Vec<(String, String)> = Vec::new();
                    let no_swapped_pkgs = swapped_pkgs.is_empty();
                    let sd_has_decal = studio_delta.as_ref().is_some_and(|s| s.decal.is_some());
                    let sd_has_pfp = studio_delta.as_ref().is_some_and(|s| s.pfp.is_some());
                    let sd_has_banner = studio_delta.as_ref().is_some_and(|s| s.banner.is_some());
                    let sd_has_flag = studio_delta.as_ref().is_some_and(|s| s.flag.is_some());
                    let sd_custom_audio_targets: HashSet<String> = studio_delta
                        .as_ref()
                        .map(|s| {
                            s.custom_audio_add
                                .iter()
                                .map(|ca| ca.target_bnk.to_ascii_lowercase())
                                .chain(s.custom_audio_remove.iter().map(|(b, _)| b.to_ascii_lowercase()))
                                .collect()
                        })
                        .unwrap_or_default();
                    let sd_has_loading = studio_delta.as_ref().is_some_and(|s| s.loading.is_some());
                    let sd_sky_targets: HashSet<String> = studio_delta
                        .as_ref()
                        .and_then(|s| s.sky.as_ref())
                        .map(|sk| sk.target_pkgs.iter().map(|(_, p)| p.to_ascii_lowercase()).collect())
                        .unwrap_or_default();
                    for pkg in cleared_pkgs {
                        let key = pkg.to_lowercase();
                        self.color_profile_cache.remove(&key);
                        self.health_bak_set.remove(&key);
                        if let Some(ref mut rep) = self.health_report {
                            rep.bak_filenames.retain(|x| !x.eq_ignore_ascii_case(&pkg));
                        }
                        if self.state.active_swaps.remove(&key).is_some() {
                            self.state.swap_history.retain(|x| x != &key);
                        }
                        self.state.forget_revision(&key);
                        self.mark_package_restored_side_effects(&pkg);
                        changed = true;
                    }
                    let prior_studio = self.state.active_studio.clone();
                    for rec in swapped_pkgs {
                        let tk = rec.target_pkg.to_lowercase();
                        self.color_profile_cache.remove(&tk);
                        if !matches!(tk.as_str(), "tainput.ini" | "tasystemsettings.ini") {
                            self.health_bak_set.insert(tk);
                        }
                        // Clear conflicting active_studio entries overwritten by another swap kind
                        if !sd_has_decal
                            && self.state.active_studio.decal.as_ref().is_some_and(|d| d.target_pkg.eq_ignore_ascii_case(&rec.target_pkg))
                        {
                            self.state.active_studio.decal = None;
                        }
                        if !sd_has_pfp
                            && self.state.active_studio.pfp.as_ref().is_some_and(|p| p.border_pkg.eq_ignore_ascii_case(&rec.target_pkg))
                        {
                            self.state.active_studio.pfp = None;
                            self.pfp_preview_dirty = true;
                        }
                        if !sd_has_banner
                            && self.state.active_studio.banner.as_ref().is_some_and(|b| b.banner_pkg.eq_ignore_ascii_case(&rec.target_pkg))
                        {
                            self.state.active_studio.banner = None;
                        }
                        if !sd_has_flag
                            && self.state.active_studio.flag.as_ref().is_some_and(|f| f.antenna_pkg.eq_ignore_ascii_case(&rec.target_pkg))
                        {
                            self.state.active_studio.flag = None;
                        }
                        let tk_low = rec.target_pkg.to_ascii_lowercase();
                        if !sd_custom_audio_targets.contains(&tk_low) {
                            self.state.active_studio.custom_audio.retain(|ca| !ca.target_bnk.eq_ignore_ascii_case(&rec.target_pkg));
                        }
                        if !sd_has_loading
                            && self.state.active_studio.loading.as_ref().is_some_and(|l| l.target_pkg.eq_ignore_ascii_case(&rec.target_pkg))
                        {
                            self.state.active_studio.loading = None;
                        }
                        if !sd_sky_targets.contains(&tk_low) {
                            if let Some(ref mut sky) = self.state.active_studio.sky {
                                sky.target_pkgs.retain(|(_, p)| !p.eq_ignore_ascii_case(&rec.target_pkg));
                                if sky.target_pkgs.is_empty() {
                                    self.state.active_studio.sky = None;
                                }
                            }
                        }
                        if rec.kind == "ITEM" || rec.kind == "PAINT" {
                            cosmetic_pairs.push((rec.donor_pkg.clone(), rec.target_pkg.clone()));
                        }
                        if success && rec.kind == "TEXT" && rec.target_pkg.eq_ignore_ascii_case(&self.coalesced_selected_file) {
                            self.coalesced_dirty = false;
                        }
                        self.record_swap_in_batch(rec, &prior_studio);
                        changed = true;
                    }
                    if reviewed && changed {
                        self.state.active_preset_name = None;
                    }
                    if let Some(sd) = studio_delta {
                        if sd.clean_reset {
                            self.state.active_studio = ActiveStudioState::default();
                            self.state.active_preset_name = None;
                            if no_swapped_pkgs {
                                self.workshop_missing_deps.clear();
                            }
                            self.sync_studio_from_active(true);
                            changed = true;
                        }
                        if sd.force_refresh_swaps {
                            changed = true;
                        }
                        let should_sync_studio = sd.sync_studio_widgets;
                        if let Some(d) = sd.decal {
                            self.state.active_studio.decal = Some(d);
                            changed = true;
                        }
                        if let Some(p) = sd.pfp {
                            self.state.active_studio.pfp = Some(p);
                            self.pfp_preview_dirty = true;
                            changed = true;
                        }
                        if let Some(b) = sd.banner {
                            self.state.active_studio.banner = Some(b);
                            changed = true;
                        }
                        if let Some(bl) = sd.ball {
                            self.state.active_studio.ball = Some(bl);
                            changed = true;
                        }
                        if let Some(h) = sd.hud {
                            self.state.active_studio.hud = Some(h);
                            changed = true;
                        }
                        if let Some(wid) = sd.workshop_map_id {
                            self.state.active_studio.workshop_map_id = Some(wid);
                            changed = true;
                        }
                        if let Some(fl) = sd.flag {
                            self.state.active_studio.flag = Some(fl);
                            changed = true;
                        }
                        if let Some(ld) = sd.loading {
                            self.state.active_studio.loading = Some(ld);
                            changed = true;
                        }
                        if let Some(sk) = sd.sky {
                            if !sd.clean_reset {
                                if let Some(ref mut cur_sky) = self.state.active_studio.sky {
                                    let same_settings = cur_sky.image_file == sk.image_file
                                        && (cur_sky.brightness - sk.brightness).abs() < 1e-3
                                        && cur_sky.hide_clouds == sk.hide_clouds
                                        && cur_sky.match_lighting == sk.match_lighting
                                        && cur_sky.mapping_mode == sk.mapping_mode;
                                    if same_settings {
                                        for (t, p) in sk.target_pkgs {
                                            if let Some(ex) = cur_sky.target_pkgs.iter_mut().find(|(_, ep)| ep.eq_ignore_ascii_case(&p)) {
                                                *ex = (t, p);
                                            } else {
                                                cur_sky.target_pkgs.push((t, p));
                                            }
                                        }
                                    } else {
                                        self.state.active_studio.sky = Some(sk);
                                    }
                                } else {
                                    self.state.active_studio.sky = Some(sk);
                                }
                            } else {
                                self.state.active_studio.sky = Some(sk);
                            }
                            changed = true;
                        }
                        for (rm_bnk, rm_wems) in sd.custom_audio_remove {
                            let rm_key = rm_bnk.to_lowercase();
                            let old_rec_snapshot = self.state.active_swaps.get(&rm_key).cloned();
                            if rm_wems.is_empty() {
                                self.state.active_studio.custom_audio.retain(|x| !x.target_bnk.eq_ignore_ascii_case(&rm_bnk));
                            } else {
                                self.state.active_studio.custom_audio.retain_mut(|x| {
                                    if !x.target_bnk.eq_ignore_ascii_case(&rm_bnk) {
                                        return true;
                                    }
                                    if x.target_wem_ids.is_empty() {
                                        return x.stream_index.is_some();
                                    }
                                    x.target_wem_ids.retain(|id| !rm_wems.contains(id));
                                    !x.target_wem_ids.is_empty()
                                });
                            }
                            if let Some(rec) = self.state.active_swaps.get_mut(&rm_key) {
                                if let Some(next_ca) = self
                                    .state
                                    .active_studio
                                    .custom_audio
                                    .iter()
                                    .rev()
                                    .find(|x| x.target_bnk.eq_ignore_ascii_case(&rm_bnk))
                                {
                                    rec.donor_desc = if next_ca.muted {
                                        next_ca.display_name.clone()
                                    } else {
                                        format!("Custom: {}", next_ca.display_name)
                                    };
                                    rec.target_desc = next_ca.target_desc.clone();
                                } else {
                                    rec.donor_desc = "Custom Audio (Partial)".into();
                                    rec.target_desc = rm_bnk.clone();
                                }
                                // Keep `current_hashes` and `revisions` in sync after partial `.bnk` restore so `Ctrl+Z` never wedges
                                let bnk_path = Path::new(&self.cooked_dir).join(&rm_bnk);
                                if let Some(new_digest) = get_manifest_record(&bnk_path).and_then(|r| r.modded_sha256) {
                                    if let (Some(old_rec), Some(before)) = (old_rec_snapshot, self.state.current_hashes.get(&rm_key).cloned()) {
                                        if before != new_digest {
                                            let stack = self.state.revisions.entry(rm_key.clone()).or_default();
                                            stack.push(SwapRevision {
                                                record: old_rec,
                                                digest: before,
                                                studio: prior_studio.clone(),
                                                history_index: self.state.swap_history.iter().position(|v| v == &rm_key).unwrap_or(0),
                                            });
                                            if stack.len() > 8 {
                                                stack.remove(0);
                                                let keep: Vec<_> = stack.iter().map(|r| r.digest.as_str()).collect();
                                                rl_swapper::upk_engine::retain_swap_revisions(&bnk_path, &keep);
                                            }
                                        }
                                    }
                                    self.state.current_hashes.insert(rm_key.clone(), new_digest);
                                }
                            }
                            changed = true;
                        }
                        for ca in sd.custom_audio_add {
                            if ca.stream_index.is_none() && ca.target_wem_ids.is_empty() {
                                self.state
                                    .active_studio
                                    .custom_audio
                                    .retain(|x| !x.target_bnk.eq_ignore_ascii_case(&ca.target_bnk));
                            } else if !ca.target_wem_ids.is_empty() {
                                self.state.active_studio.custom_audio.retain_mut(|x| {
                                    if !x.target_bnk.eq_ignore_ascii_case(&ca.target_bnk) {
                                        return true;
                                    }
                                    if x.target_wem_ids.is_empty() {
                                        return !(x.stream_index.is_none());
                                    }
                                    x.target_wem_ids.retain(|id| !ca.target_wem_ids.contains(id));
                                    !x.target_wem_ids.is_empty()
                                });
                            } else {
                                self.state.active_studio.custom_audio.retain(|x| {
                                    !(x.target_bnk.eq_ignore_ascii_case(&ca.target_bnk)
                                        && (x.stream_index == ca.stream_index || x.stream_index.is_none())
                                        && x.target_wem_ids.is_empty())
                                });
                            }
                            self.state.active_studio.custom_audio.push(ca);
                            changed = true;
                        }
                        if sd.clear_text_edits {
                            if self.state.active_studio.text_edits.as_ref().is_some_and(|t|
                                t.target_bin.eq_ignore_ascii_case(&self.coalesced_selected_file)) {
                                self.state.active_studio.text_edits = None;
                            }
                            self.coalesced_archive = None;
                            self.coalesced_load_attempted = false;
                            self.coalesced_dirty = false;
                            self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
                            changed = true;
                        }
                        if sd.workshop_extras_cleared {
                            self.state.installed_workshop_extras.clear();
                            self.state.extra_hashes.clear();
                            changed = true;
                        }
                        for ex in sd.workshop_extras_add {
                            self.state.track_extra(&self.cooked_dir, ex);
                            changed = true;
                        }
                        if let Some(te) = sd.text_edits {
                            if self.coalesced_selected_file.eq_ignore_ascii_case(&te.target_bin) {
                                self.coalesced_archive = None;
                                self.coalesced_load_attempted = false;
                                self.coalesced_dirty = false;
                                self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
                            }
                            self.state.active_studio.text_edits = Some(te);
                            changed = true;
                        }
                        if sd.graphics_synced {
                            if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                                let inferred = infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                                if let Some(pid) = infer_graphics_preset_id(&cfg) {
                                    self.gfx_selected_preset = pid;
                                }
                                self.gfx_ini_dark_now = cfg.dark_lighting;
                                self.gfx_inferred_preset = inferred.clone();
                                self.state.active_graphics_preset = if bak {
                                    inferred.or_else(|| Some("CUSTOM".into()))
                                } else {
                                    None
                                };
                                self.gfx_ini_readonly_now = ro;
                                self.gfx_has_backup = bak;
                                self.gfx_cfg = cfg;
                                self.gfx_diff_cache_dirty = true;
                                changed = true;
                            } else {
                                self.state.active_graphics_preset = None;
                                self.gfx_inferred_preset = None;
                                self.gfx_has_backup = false;
                                self.gfx_ini_readonly_now = false;
                                self.gfx_diff_cache_dirty = true;
                                changed = true;
                            }
                        }
                        if sd.input_synced {
                            self.inp_ini_exists = ta_input_ini_path().is_some_and(|p| p.is_file());
                            if let Some((cfg, ro, bak)) = read_current_input_settings() {
                                self.inp_cfg = cfg;
                                self.inp_ini_readonly_now = ro;
                                self.inp_has_backup = bak;
                                changed = true;
                            } else {
                                self.inp_has_backup = false;
                                self.inp_ini_readonly_now = false;
                                changed = true;
                            }
                        }
                        if let Some(apn) = sd.active_preset_name {
                            if success {
                                self.state.active_preset_name = Some(apn);
                                changed = true;
                            }
                        }
                        if sd.pfp_preview_dirty {
                            self.pfp_preview_dirty = true;
                        }
                        if should_sync_studio {
                            self.sync_studio_from_active(false);
                        }
                    }
                    if changed {
                        if !self.has_active_loadout() {
                            self.state.active_preset_name = None;
                        }
                        self.bump_swaps_revision();
                        self.save_state();
                    }
                    if success && !cosmetic_pairs.is_empty() {
                        self.reset_cosmetic_after_swap(&cosmetic_pairs);
                    }
                    self.refresh_health_report();
                }
            }
        }

    }
}

impl eframe::App for RLSwapperGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.begin_frame(ctx);
        self.drain_worker_events(ctx);
        // Frame-time budget for GPU texture uploads (prevents scroll hitches when 50+ icons finish at once)
        const MAX_GPU_UPLOADS_PER_FRAME: usize = 10;
        let mut uploaded_this_frame = 0usize;
        while uploaded_this_frame < MAX_GPU_UPLOADS_PER_FRAME {
            if let Some((gen, cache_key, rgba)) = self.pending_icon_uploads.pop_front() {
                if gen != self.cooked_dir_gen {
                    continue;
                }
                self.pending_icons.remove(&cache_key);
                let tex =
                    ctx.load_texture(&cache_key, rgba_to_egui_image(&rgba), TextureOptions::LINEAR);
                evict_fifo_insert(
                    &mut self.gpu_icons,
                    &mut self.gpu_icon_order,
                    MAX_GPU_ICONS,
                    cache_key,
                    tex,
                );
                uploaded_this_frame += 1;
            } else if let Some((url, im)) = self.pending_ws_uploads.pop_front() {
                self.workshop_online_pending_thumbs.remove(&url);
                let tex = ctx.load_texture(
                    &format!("ws_{}", url),
                    rgba_to_egui_image(&im),
                    TextureOptions::LINEAR,
                );
                evict_fifo_insert(
                    &mut self.workshop_online_thumbs,
                    &mut self.ws_thumb_order,
                    MAX_WS_THUMBS,
                    url,
                    tex,
                );
                uploaded_this_frame += 1;
            } else {
                break;
            }
        }
        if !self.pending_icon_uploads.is_empty() || !self.pending_ws_uploads.is_empty() {
            ctx.request_repaint();
        }

        // Global shortcuts & drag-and-drop routing (paused while startup intro plays)
        if self.intro.is_none() {
            self.poll_review();
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.review.open() {
                    self.review.close();
                    self.poll_review();
                } else if self.crop_modal.is_some() {
                    self.crop_modal = None;
                } else if self.audio_trim_modal.is_some() {
                    self.stop_audio_preview();
                    self.audio_trim_modal = None;
                } else if self.show_update_modal {
                    if !self.update_downloading {
                        self.show_update_modal = false;
                    }
                } else if self.show_reset_modal {
                    self.show_reset_modal = false;
                } else if self.catalog_report.open {
                    self.catalog_report.open = false;
                }
            }
            if !ctx.wants_keyboard_input()
                && !self.review.open()
                && self.crop_modal.is_none()
                && self.audio_trim_modal.is_none()
                && !self.show_reset_modal
                && !self.show_update_modal
                && !self.catalog_report.open
                && !self.is_busy
                && !self.rl_restarting
                && self.peek_next_undo_rec().is_some()
                && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z))
            {
                self.undo_last_swap();
            }
            if !self.review.open() && self.crop_modal.is_none()
                && self.audio_trim_modal.is_none()
                && !self.show_reset_modal
                && !self.show_update_modal
                && !self.catalog_report.open
                && !self.is_busy
            {
                self.handle_dropped_files(ctx);
            }
        }

        let was_rl_running = self.rl_running;
        self.rl_running = self.rl_running_flag.load(Ordering::Relaxed) || self.rl_restarting;
        if was_rl_running && !self.rl_running && self.cooked_dir_exists && !self.is_busy {
            let next_sig = ops::coalesced_int_signature(Path::new(&self.cooked_dir));
            if next_sig != self.coalesced_int_sig {
                self.reload_installed_catalog();
            }
        }

        // Auto-refresh Epic accounts when window regains focus while viewing Accounts tab
        let focused_now = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if focused_now && !self.epic_window_was_focused && self.active_tab == ActiveTab::Accounts {
            self.epic_accounts_dirty = true;
        }
        self.epic_window_was_focused = focused_now;

        let swap_cnt = self.active_change_count();
        let cooked_ok = self.cooked_dir_exists;
        self.show_storage_status(ctx);

        // Sharp OLED Pitch-Black Sidebar (constant 180px avoids egui cached-panel width artifacts)
        egui::SidePanel::left("main_sidebar")
            .exact_width(180.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(10.0)),
            )
            .show(ctx, |ui| {
                // Crisp 1px vertical rule along right edge
                if self.review.open() { ui.disable(); }
                let sr = ui.max_rect().expand2(Vec2::new(10.0, 10.0));
                ui.painter().line_segment(
                    [egui::pos2(sr.right(), sr.top()), egui::pos2(sr.right(), sr.bottom())],
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                );

                // Single authoritative game/folder status indicator
                let (scol, slbl) = if self.rl_restarting {
                    (LEMON, "Restarting RL")
                } else if self.rl_running {
                    (LEMON, "RL Running")
                } else if cooked_ok {
                    (MINT, "Ready")
                } else {
                    (CORAL, "No Game Folder")
                };
                ui.horizontal(|sui| {
                    sui.spacing_mut().item_spacing.x = 5.0;
                    paint_dot(sui, scol, 2.5);
                    sui.label(RichText::new(slbl).font(font_xs()).color(scol));
                });

                ui.add_space(4.0);
                let footer_h = if cooked_ok { 104.0 } else { 70.0 };
                let nav_h = (ui.available_height() - footer_h).max(160.0);
                ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), nav_h), Layout::top_down(Align::LEFT), |nui| {
                    egui::ScrollArea::vertical()
                        .id_salt("sidebar_nav_scroll")
                        .auto_shrink([false, false])
                        .show(nui, |nui| {
                            nui.spacing_mut().item_spacing.y = 2.0;

                            sidebar_section_label(nui, "SWAP");
                            if sidebar_nav_item(nui, self.active_tab == ActiveTab::Cosmetics, "Cosmetics", None) {
                                self.active_tab = ActiveTab::Cosmetics;
                            }
                            let maps_active = matches!(self.active_tab, ActiveTab::Workshop | ActiveTab::Skyboxes);
                            if sidebar_nav_item(nui, maps_active, "Maps & Sky", None) {
                                if !maps_active {
                                    self.active_tab = ActiveTab::Workshop;
                                }
                            }

                            sidebar_section_label(nui, "STUDIO");
                            let garage_active = matches!(self.active_tab, ActiveTab::Decals | ActiveTab::MatchBall);
                            if sidebar_nav_item(nui, garage_active, "Garage", None) {
                                if !garage_active {
                                    self.active_tab = ActiveTab::Decals;
                                }
                            }
                            let prof_active = matches!(
                                self.active_tab,
                                ActiveTab::AvatarPfp | ActiveTab::Banner | ActiveTab::FlagsAndLoading
                            );
                            if sidebar_nav_item(nui, prof_active, "Profile", None) {
                                if !prof_active {
                                    self.active_tab = ActiveTab::AvatarPfp;
                                }
                            }
                            let hud_text_active = matches!(self.active_tab, ActiveTab::HudStudio | ActiveTab::TextEditor);
                            if sidebar_nav_item(nui, hud_text_active, "HUD & Text", None) {
                                if !hud_text_active {
                                    self.active_tab = ActiveTab::HudStudio;
                                }
                            }
                            if sidebar_nav_item(nui, self.active_tab == ActiveTab::Audio, "Audio", None) {
                                self.active_tab = ActiveTab::Audio;
                            }

                            sidebar_section_label(nui, "SYSTEM");
                            let cfg_badge = self
                                .state
                                .active_graphics_preset
                                .as_deref()
                                .or_else(|| if self.gfx_has_backup { self.gfx_inferred_preset.as_deref() } else { None })
                                .map(|lbl| {
                                    let short = if lbl.contains("DARK TEXTURES") {
                                        "DARK"
                                    } else if lbl.contains("DARK COMP") {
                                        "COMP"
                                    } else if lbl.contains("POTATO") {
                                        "FPS"
                                    } else if lbl.contains("PRO") {
                                        "PRO"
                                    } else if lbl.contains("ULTRA") {
                                        "4K"
                                    } else {
                                        "CFG"
                                    };
                                    (short.to_string(), MINT)
                                })
                                .or_else(|| if self.inp_has_backup { Some(("CFG".into(), MINT)) } else { None });
                            let cfg_active = matches!(self.active_tab, ActiveTab::Graphics | ActiveTab::Controls);
                            if sidebar_nav_item(nui, cfg_active, "Config", cfg_badge) {
                                if !cfg_active {
                                    self.refresh_config_status(false);
                                    self.active_tab = ActiveTab::Graphics;
                                }
                            }
                            let lib_badge = if swap_cnt > 0 {
                                Some((swap_cnt.to_string(), MINT))
                            } else {
                                None
                            };
                            let lib_active = matches!(
                                self.active_tab,
                                ActiveTab::Presets | ActiveTab::Replays | ActiveTab::Health
                            );
                            if sidebar_nav_item(nui, lib_active, "Library", lib_badge) {
                                if !lib_active {
                                    self.active_tab = ActiveTab::Presets;
                                }
                            }
                            let acc_badge = if !self.epic_profiles.is_empty() {
                                Some((self.epic_profiles.len().to_string(), TEXT_MUTED))
                            } else {
                                None
                            };
                            if sidebar_nav_item(nui, self.active_tab == ActiveTab::Accounts, "Accounts", acc_badge) {
                                if self.active_tab != ActiveTab::Accounts {
                                    self.epic_accounts_dirty = true;
                                    self.active_tab = ActiveTab::Accounts;
                                }
                            }
                        });
                });

                // Pinned Terminal Footer Controls (uniform heights & fonts)
                ui.with_layout(Layout::bottom_up(Align::LEFT), |fui| {
                    fui.spacing_mut().item_spacing.y = 6.0;
                    let fw = fui.available_width();

                    fui.horizontal(|hui| {
                        hui.spacing_mut().item_spacing.x = 6.0;
                        let hw = ((fw - 6.0) * 0.5).max(66.0);
                        if hui
                            .add_sized([hw, CTRL_H], pill_button("Files", TEXT_SECONDARY))
                            .on_hover_text(format!("Open saved presets & custom files:\n{}", get_swapper_hub_dir().display()))
                            .clicked()
                        {
                            let _ = std::process::Command::new("explorer").arg(get_swapper_hub_dir()).spawn();
                        }
                        if hui
                            .add_enabled(
                                !self.is_busy,
                                TactileButton {
                                    inner: egui::Button::new(
                                        RichText::new("Folder")
                                            .font(font_sm())
                                            .color(if cooked_ok { TEXT_SECONDARY } else { LEMON }),
                                    )
                                    .fill(BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .rounding(Rounding::ZERO)
                                    .min_size(Vec2::new(hw, CTRL_H)),
                                },
                            )
                            .on_hover_text(format!("Change Rocket League folder:\n{}", self.cooked_dir))
                            .clicked()
                        {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.apply_cooked_dir(folder);
                            }
                        }
                    });

                    fui.horizontal(|hui| {
                        hui.spacing_mut().item_spacing.x = 6.0;
                        let hw = ((fw - 6.0) * 0.5).max(66.0);
                        let next_undo = self.peek_next_undo_rec();
                        let needs_close = self.rl_running && next_undo.is_some_and(|rec|
                            !matches!(rec.kind.as_str(), "CONTROLS" | "GRAPHICS"));
                        let undo_tip = next_undo
                            .map(|r| format!("Undo: Restore {} (Ctrl+Z)", r.target_desc))
                            .unwrap_or_else(|| "Nothing to undo (Ctrl+Z)".into());
                        if hui
                            .add_enabled(
                                next_undo.is_some() && !needs_close && !self.is_busy && !self.rl_restarting,
                                TactileButton {
                                    inner: egui::Button::new(RichText::new("Undo").font(font_sm()).color(TEXT_SECONDARY))
                                        .fill(BG_CARD)
                                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                        .rounding(Rounding::ZERO)
                                        .min_size(Vec2::new(hw, CTRL_H)),
                                },
                            )
                            .on_hover_text(undo_tip)
                            .on_disabled_hover_text(if needs_close { "Close Rocket League before undoing this swap" }
                                else if next_undo.is_none() { "Nothing to undo" } else { "Waiting for the current task to finish" })
                            .clicked()
                        {
                            self.undo_last_swap();
                        }
                        let reset_lbl = if swap_cnt > 0 {
                            format!("Reset {}", swap_cnt)
                        } else {
                            "Reset".into()
                        };
                        if hui
                            .add_sized(
                                [hw, CTRL_H],
                                pill_button(&reset_lbl, if swap_cnt > 0 { CORAL } else { TEXT_SECONDARY }),
                            )
                            .on_hover_text("Inspect active changes or restore originals")
                            .clicked()
                        {
                            self.refresh_health_report();
                            self.show_reset_modal = true;
                        }
                    });

                    if cooked_ok {
                        let plat = self.rl_platform;
                        let accent = if self.rl_running { LEMON } else { MINT };
                        let btn_lbl = if self.rl_restarting {
                            "Restarting..."
                        } else if self.rl_running {
                            "Restart RL"
                        } else {
                            "Launch RL"
                        };
                        let tip = format!(
                            "Start or restart Rocket League ({})\nSkips intro videos automatically\nRight-click to toggle Steam -noeac ({})",
                            plat.label(),
                            if self.state.steam_no_eac { "On" } else { "Off" }
                        );
                        let btn = egui::Button::new(RichText::new(btn_lbl).font(font_md()).color(accent))
                            .fill(with_alpha(accent, 14))
                            .stroke(Stroke::new(1.0_f32, with_alpha(accent, 120)))
                            .rounding(Rounding::ZERO)
                            .min_size(Vec2::new(fw, CTA_H));
                        let lresp = fui.add_enabled(!self.is_busy && !self.rl_restarting, btn).on_hover_text(tip);
                        if lresp.clicked() {
                            play_ui_click();
                            let was_running = self.rl_running;
                            self.rl_restarting = true;
                            self.rl_running = true;
                            self.status_is_error = false;
                            self.status_text = if was_running {
                                "Closing & restarting Rocket League...".into()
                            } else {
                                "Launching Rocket League...".into()
                            };
                            let cdir = PathBuf::from(&self.cooked_dir);
                            let no_eac = self.state.steam_no_eac;
                            self.spawn_background(BackgroundJob::Launch, move |tx| {
                                let _ = tx.send(WorkerEvent::RlRestartDone(restart_rocket_league(
                                    &cdir,
                                    Some(plat),
                                    no_eac,
                                )));
                            });
                        } else if lresp.secondary_clicked() {
                            self.state.steam_no_eac = !self.state.steam_no_eac;
                            self.save_state();
                            self.status_is_error = false;
                            self.status_text = format!(
                                "Steam -noeac launch flag: {}",
                                if self.state.steam_no_eac { "Enabled" } else { "Disabled" }
                            );
                        }
                    }

                    let (dr, _) = fui.allocate_exact_size(Vec2::new(fw, 4.0), Sense::hover());
                    fui.painter().line_segment(
                        [egui::pos2(dr.left(), dr.center().y), egui::pos2(dr.right(), dr.center().y)],
                        Stroke::new(1.0_f32, BORDER_SUBTLE),
                    );
                });
            });

        // Fixed-height 28px Terminal Status Bar (zero layout jump while busy)
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(12.0, 5.0)),
            )
            .show(ctx, |ui| {
                let sr = ui.max_rect().expand2(Vec2::new(12.0, 5.0));
                if self.review.open() { ui.disable(); }
                ui.painter().line_segment(
                    [egui::pos2(sr.left(), sr.top()), egui::pos2(sr.right(), sr.top())],
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                );
                let mut req_manual_upd = false;
                let mut req_open_upd = false;

                ui.horizontal(|ui| {
                    let dot_col = if self.is_busy {
                        WHITE_CTA_BG
                    } else if self.status_is_error {
                        CORAL
                    } else {
                        MINT
                    };
                    paint_dot(ui, dot_col, 2.5);
                    let col = if self.status_is_error { CORAL } else { TEXT_SECONDARY };
                    let active_status_msg: &str = if self.is_busy {
                        self.op_progress
                            .as_ref()
                            .filter(|(_, _, lbl)| !lbl.is_empty())
                            .map(|(_, _, lbl)| lbl.as_str())
                            .unwrap_or(self.status_text.as_str())
                    } else {
                        self.status_text.as_str()
                    };
                    let right_reserve = if self.is_busy { 320.0 } else { 220.0 };
                    let msg_w = (ui.available_width() - right_reserve).max(90.0);
                    let msg_resp = ui
                        .allocate_ui(Vec2::new(msg_w, 18.0), |lui| {
                            lui.add(
                                egui::Label::new(RichText::new(active_status_msg).font(font_sm()).color(col))
                                    .truncate(),
                            )
                        })
                        .inner;
                    if active_status_msg.len() > 42 {
                        msg_resp.on_hover_text(active_status_msg);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        if let Some(ref upd) = self.update_available {
                            let lbl = format!("Update {}", upd.tag_name);
                            let resp = rui.add(
                                egui::Label::new(RichText::new(lbl).font(font_xs()).color(MINT))
                                    .sense(if self.is_busy { Sense::hover() } else { Sense::click() }),
                            );
                            if !self.is_busy && resp.hovered() {
                                rui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if !self.is_busy && resp.on_hover_text("Review and install update").clicked() {
                                req_open_upd = true;
                            }
                        } else {
                            let lbl = if self.update_checking {
                                format!("v{} · Checking...", CURRENT_APP_VERSION)
                            } else {
                                format!("v{} · Updates", CURRENT_APP_VERSION)
                            };
                            let resp = rui.add(
                                egui::Label::new(RichText::new(lbl).font(font_xs()).color(TEXT_MUTED))
                                    .sense(if self.is_busy { Sense::hover() } else { Sense::click() }),
                            );
                            if !self.is_busy && resp.hovered() {
                                rui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if !self.is_busy && resp.on_hover_text("Check GitHub for updates").clicked() {
                                req_manual_upd = true;
                            }
                        }

                        rui.label(RichText::new("·").font(font_xs()).color(BORDER_SUBTLE));
                        let sfx_on = self.state.ui_sounds_enabled;
                        let sfx_resp = rui.add(
                            egui::Label::new(
                                RichText::new(if sfx_on { "SFX On" } else { "Muted" })
                                    .font(font_xs())
                                    .color(if sfx_on { TEXT_SECONDARY } else { TEXT_MUTED }),
                            )
                            .sense(Sense::click()),
                        );
                        if sfx_resp.hovered() {
                            rui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if sfx_resp
                            .on_hover_text(if sfx_on {
                                "Click sounds: On (click to mute)"
                            } else {
                                "Click sounds: Off (click to enable)"
                            })
                            .clicked()
                        {
                            self.state.ui_sounds_enabled = !self.state.ui_sounds_enabled;
                            set_ui_sounds_enabled(self.state.ui_sounds_enabled);
                            if self.state.ui_sounds_enabled {
                                play_ui_click();
                            }
                            self.save_state();
                        }

                        if self.is_busy {
                            rui.add_space(10.0);
                            let det: Option<(f32, String)> = if let Some((done, total, _)) = &self.op_progress {
                                if *total > 0 {
                                    let f = ((*done).min(*total) as f32 / *total as f32).clamp(0.0, 1.0);
                                    let pct = (f * 100.0).round() as u32;
                                    Some((f, format!("{}%", pct)))
                                } else {
                                    None
                                }
                            } else if let Some(ref dl) = self.workshop_dl_progress {
                                dl.total.filter(|&t| t > 0).map(|tot| {
                                    let f = (dl.downloaded.min(tot) as f32 / tot as f32).clamp(0.0, 1.0);
                                    (f, format!("{}%", (f * 100.0).round() as u32))
                                })
                            } else {
                                None
                            };

                            if let Some((_, ref tag)) = det {
                                rui.label(RichText::new(tag).font(font_xs()).color(MINT));
                            }
                            let (track_rect, _) = rui.allocate_exact_size(Vec2::new(96.0, 6.0), Sense::hover());
                            let p = rui.painter();
                            p.rect_filled(track_rect, Rounding::ZERO, BG_CARD);
                            p.rect_stroke(track_rect, Rounding::ZERO, Stroke::new(1.0_f32, BORDER_SUBTLE));
                            if let Some((frac, _)) = det {
                                let fill_w = (track_rect.width() * frac).clamp(0.0, track_rect.width());
                                if fill_w > 0.5 {
                                    p.rect_filled(
                                        egui::Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_rect.height())),
                                        Rounding::ZERO,
                                        MINT,
                                    );
                                }
                            } else {
                                let t = (ctx.input(|i| i.time) * 0.85) as f32;
                                let cyc = t - t.floor();
                                let pos = if cyc < 0.5 { cyc * 2.0 } else { (1.0 - cyc) * 2.0 };
                                let seg_w = 24.0_f32;
                                let x0 = track_rect.left() + pos * (track_rect.width() - seg_w).max(0.0);
                                p.rect_filled(
                                    egui::Rect::from_min_size(egui::pos2(x0, track_rect.top()), Vec2::new(seg_w, track_rect.height())),
                                    Rounding::ZERO,
                                    MINT,
                                );
                                ctx.request_repaint_after(Duration::from_millis(33));
                            }
                        }
                    });
                });

                if req_open_upd && !self.is_busy {
                    self.show_update_modal = true;
                } else if req_manual_upd && !self.is_busy {
                    self.trigger_update_check(true);
                }
            });

        let any_modal_open = self.intro.is_none()
            && (self.review.open()
                || self.crop_modal.is_some()
                || self.audio_trim_modal.is_some()
                || self.show_update_modal
                || self.show_reset_modal
                || self.catalog_report.open);
        if any_modal_open && !self.modal_was_open {
            if let Some(focused_id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(focused_id));
            }
        }
        self.modal_was_open = any_modal_open;

        // Main Workspace Canvas (Pure OLED Black)
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_CANVAS).inner_margin(egui::Margin::symmetric(14.0, 10.0)))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!any_modal_open, |ui| {
                ui.set_max_width(ui.available_width());
                let tab_needs_rl_closed = !matches!(
                    self.active_tab,
                    ActiveTab::Graphics | ActiveTab::Controls | ActiveTab::Replays | ActiveTab::Workshop
                );
                if !cooked_ok {
                    egui::Frame::none()
                        .fill(with_alpha(CORAL, 18))
                        .stroke(Stroke::new(1.0_f32, with_alpha(CORAL, 110)))
                        .rounding(Rounding::ZERO)
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                        .show(ui, |wui| {
                            wui.horizontal(|hui| {
                                hui.label(RichText::new("Rocket League folder not found").font(font_md()).color(CORAL));
                                hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                                    if rui.add_enabled(!self.is_busy, pill_button("Choose Folder", TEXT_PRIMARY)).clicked() {
                                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                            self.apply_cooked_dir(folder);
                                        }
                                    }
                                    if rui.add_enabled(!self.is_busy, pill_button("Auto-Detect", TEXT_SECONDARY)).clicked() {
                                        if let Some(found) = detect_cooked_dir_checked() {
                                            self.apply_cooked_dir(found);
                                        } else {
                                            self.status_is_error = true;
                                            self.status_text = "Could not find Rocket League automatically — pick the folder manually.".into();
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                } else if self.rl_running && tab_needs_rl_closed {
                    egui::Frame::none()
                        .fill(with_alpha(LEMON, 14))
                        .stroke(Stroke::new(1.0_f32, with_alpha(LEMON, 100)))
                        .rounding(Rounding::ZERO)
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |wui| {
                            wui.label(
                                RichText::new("Rocket League is running — close the game before applying file changes.")
                                    .font(font_sm())
                                    .color(LEMON),
                            );
                        });
                    ui.add_space(6.0);
                }
                self.render_group_subtabs(ui, swap_cnt);
                match self.active_tab {
                    ActiveTab::Cosmetics => self.render_cosmetics_view(ui),
                    ActiveTab::Workshop => self.render_workshop_maps_studio(ctx, ui),
                    ActiveTab::Skyboxes => self.render_skyboxes_studio(ctx, ui),
                    ActiveTab::Graphics => self.render_graphics_ini_tab(ui),
                    ActiveTab::Controls => self.render_controls_ini_tab(ui),
                    ActiveTab::Decals => self.render_custom_decal_studio(ctx, ui),
                    ActiveTab::AvatarPfp => self.render_custom_pfp_studio(ctx, ui),
                    ActiveTab::Banner => self.render_custom_banner_studio(ctx, ui),
                    ActiveTab::MatchBall => self.render_custom_ball_studio(ctx, ui),
                    ActiveTab::HudStudio => self.render_custom_hud_studio(ctx, ui),
                    ActiveTab::Audio => self.render_audio_swapper_tab(ui),
                    ActiveTab::FlagsAndLoading => self.render_flags_and_loading_studio(ctx, ui),
                    ActiveTab::TextEditor => self.render_coalesced_text_tab(ui),
                    ActiveTab::Presets => self.render_presets_tab(ui),
                    ActiveTab::Replays => self.render_replays_tab(ui),
                    ActiveTab::Health => self.render_active_health_tab(ui),
                    ActiveTab::Accounts => self.render_epic_accounts_tab(ui),
                }
                });
            });

        // Clear drag-and-drop hover overlay showing exact destination before drop
        let hovered_cnt = ctx.input(|i| i.raw.hovered_files.len());
        if hovered_cnt > 0 && self.intro.is_none() && !any_modal_open {
            let drop_hint = match self.active_tab {
                ActiveTab::AvatarPfp => "Drop image to crop Avatar",
                ActiveTab::Banner => "Drop image to crop Player Banner",
                ActiveTab::FlagsAndLoading => "Drop image for Antenna Flag / Loading Screen",
                ActiveTab::Skyboxes => "Drop panorama image for Arena Skybox",
                ActiveTab::Decals => "Drop image or decal pack (.png / .zip / .rldecal)",
                ActiveTab::MatchBall => "Drop ball texture or pack (.png / .zip)",
                ActiveTab::Workshop => "Drop Workshop map (.udk / .zip)",
                ActiveTab::Audio => "Drop custom audio (.wav / .mp3 / .ogg / .flac)",
                ActiveTab::Presets => "Drop preset pack (.rlpack / .json)",
                _ => "Drop file to import into RL Swapper",
            };
            let sr = ctx.screen_rect();
            egui::Area::new(egui::Id::new("drag_drop_overlay"))
                .fixed_pos(sr.min)
                .order(egui::Order::Foreground)
                .interactable(false)
                .show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(sr.size(), Sense::hover());
                    ui.painter().rect_filled(rect, Rounding::ZERO, SCRIM_COLOR);
                    let box_r = rect.shrink(28.0);
                    ui.painter().rect_stroke(box_r, Rounding::ZERO, Stroke::new(1.5_f32, MINT));
                    ui.painter().text(
                        box_r.center(),
                        egui::Align2::CENTER_CENTER,
                        drop_hint,
                        font_xl(),
                        TEXT_PRIMARY,
                    );
                });
        }

        if self.intro.is_none() {
            if self.review.open() {
                self.render_preset_review(ctx);
            } else if self.crop_modal.is_some() {
                self.render_image_crop_modal(ctx);
            } else if self.audio_trim_modal.is_some() {
                self.render_audio_trim_modal(ctx);
            } else if self.show_update_modal {
                self.render_update_modal(ctx);
            } else if self.show_reset_modal {
                self.render_reset_modal(ctx);
            } else if self.catalog_report.open {
                let act = self.catalog_report.render(ctx);
                if let Some(copied) = act.copied_count {
                    self.status_is_error = false;
                    self.status_text = format!("Copied {} package entries to clipboard", copied);
                }
                if act.refresh_catalog {
                    self.reload_installed_catalog();
                    self.status_is_error = false;
                    self.status_text = if self.catalog_report.live_names_loaded {
                        format!(
                            "Catalog refreshed ({} live names synced from Coalesced_INT.bin)",
                            self.catalog_report.live_names_total
                        )
                    } else {
                        "Catalog refreshed".into()
                    };
                }
            }
        }
        if let Some(ref mut intro) = self.intro {
            if !intro.render(ctx) {
                self.intro = None;
                let logo_bytes = include_bytes!("../../../assets/logo.png");
                if let (Some(sm_rgba), Some(big_rgba)) = (
                    make_rounded_icon_rgba(logo_bytes, 32),
                    make_rounded_icon_rgba(logo_bytes, 128),
                ) {
                    if let (Some(h_sm), Some(h_big)) = (create_rgba_hicon(&sm_rgba), create_rgba_hicon(&big_rgba)) {
                        set_win32_both_icons(h_sm, h_big);
                        self.owned_hicons.push(h_sm);
                        self.owned_hicons.push(h_big);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(egui::IconData {
                        rgba: big_rgba.into_raw(),
                        width: 128,
                        height: 128,
                    }))));
                }
            }
        }

        // Frame-end uniform terminal click fallback for any egui::Button, ComboBox,
        // selectable_label, checkbox, or clickable widget that didn't already trigger play_ui_click().
        if self.intro.is_none()
            && !sound_played_this_frame()
            && ctx.input(|i| i.pointer.primary_clicked())
        {
            let clicked_interactive = ctx.output(|o| {
                o.events.iter().any(|ev| {
                    matches!(
                        ev,
                        egui::output::OutputEvent::Clicked(w)
                            if !matches!(
                                w.typ,
                                egui::WidgetType::TextEdit
                                    | egui::WidgetType::Slider
                                    | egui::WidgetType::DragValue
                            )
                    )
                }) || o.cursor_icon == egui::CursorIcon::PointingHand
            });
            if clicked_interactive {
                play_ui_click();
            }
        }

        self.handle_env_screenshot(ctx);
    }
}

impl RLSwapperGui {
    pub(crate) fn render_group_subtabs(&mut self, ui: &mut egui::Ui, swap_cnt: usize) {
        let bk_label = if swap_cnt > 0 {
            format!("Backups ({})", swap_cnt)
        } else {
            "Backups".into()
        };
        let tabs: Vec<(ActiveTab, String)> = match self.active_tab {
            ActiveTab::Workshop | ActiveTab::Skyboxes => vec![
                (ActiveTab::Workshop, "Workshop Maps".into()),
                (ActiveTab::Skyboxes, "Arena Skyboxes".into()),
            ],
            ActiveTab::Decals | ActiveTab::MatchBall => vec![
                (ActiveTab::Decals, "Decals".into()),
                (ActiveTab::MatchBall, "Match Ball".into()),
            ],
            ActiveTab::AvatarPfp | ActiveTab::Banner | ActiveTab::FlagsAndLoading => vec![
                (ActiveTab::AvatarPfp, "Avatar".into()),
                (ActiveTab::Banner, "Banner".into()),
                (ActiveTab::FlagsAndLoading, "Flags & Screens".into()),
            ],
            ActiveTab::HudStudio | ActiveTab::TextEditor => vec![
                (ActiveTab::HudStudio, "Boost HUD".into()),
                (ActiveTab::TextEditor, "Game Text".into()),
            ],
            ActiveTab::Graphics | ActiveTab::Controls => vec![
                (ActiveTab::Graphics, "Graphics".into()),
                (ActiveTab::Controls, "Controls".into()),
            ],
            ActiveTab::Presets | ActiveTab::Replays | ActiveTab::Health => vec![
                (ActiveTab::Presets, "Presets".into()),
                (ActiveTab::Replays, "Replays".into()),
                (ActiveTab::Health, bk_label),
            ],
            ActiveTab::Cosmetics | ActiveTab::Audio | ActiveTab::Accounts => return,
        };

        let mut next_tab: Option<ActiveTab> = None;
        ui.horizontal_wrapped(|hui| {
            hui.spacing_mut().item_spacing.x = 6.0;
            for (t, lbl) in &tabs {
                if segmented_btn(hui, self.active_tab == *t, lbl) {
                    next_tab = Some(*t);
                }
            }
        });
        ui.add_space(6.0);

        if let Some(t) = next_tab {
            if t != self.active_tab {
                match t {
                    ActiveTab::Graphics | ActiveTab::Controls => self.refresh_config_status(false),
                    ActiveTab::Health => self.refresh_health_report(),
                    ActiveTab::Replays => self.replays_dirty = true,
                    _ => {}
                }
                self.active_tab = t;
            }
        }
    }

    fn handle_env_screenshot(&mut self, ctx: &egui::Context) {
        let Some((dir, pfx, idx, phase)) = self.snap_state.clone() else {
            return;
        };
        let shots: [(&str, ActiveTab, bool, bool, Option<CropTarget>); 21] = [
            ("body", ActiveTab::Cosmetics, false, false, None),
            ("workshop", ActiveTab::Workshop, false, false, None),
            ("skyboxes", ActiveTab::Skyboxes, false, false, None),
            ("graphics", ActiveTab::Graphics, false, false, None),
            ("controls", ActiveTab::Controls, false, false, None),
            ("decal_3d", ActiveTab::Decals, false, false, None),
            ("pfp", ActiveTab::AvatarPfp, false, false, None),
            ("banner", ActiveTab::Banner, false, false, None),
            ("ball", ActiveTab::MatchBall, false, false, None),
            ("hud", ActiveTab::HudStudio, false, false, None),
            ("text_editor", ActiveTab::TextEditor, false, false, None),
            ("audio", ActiveTab::Audio, false, false, None),
            ("flags_loading", ActiveTab::FlagsAndLoading, false, false, None),
            ("presets", ActiveTab::Presets, false, false, None),
            ("replays", ActiveTab::Replays, false, false, None),
            ("health", ActiveTab::Health, false, false, None),
            ("accounts", ActiveTab::Accounts, false, false, None),
            ("reset_modal", ActiveTab::Cosmetics, true, false, None),
            ("packages_modal", ActiveTab::Cosmetics, false, true, None),
            ("crop_pfp", ActiveTab::AvatarPfp, false, false, Some(CropTarget::Pfp)),
            ("crop_loading_16x9", ActiveTab::FlagsAndLoading, false, false, Some(CropTarget::LoadingScreen)),
        ];
        let mut saved_now = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    let _ = fs::create_dir_all(&dir);
                    if let Some((name, _, _, _, _)) = shots.get(idx) {
                        let [w, h] = image.size;
                        if let Some(rgba) = RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec()) {
                            let _ = rgba.save(dir.join(format!("{}_{}.png", pfx, name)));
                        }
                    }
                    saved_now = true;
                }
            }
        });
        let mut next_open_crop: Option<CropTarget> = None;
        if let Some(ref mut st) = self.snap_state {
            if saved_now {
                if st.2 + 1 >= shots.len() {
                    self.show_reset_modal = false;
                    self.catalog_report.open = false;
                    self.crop_modal = None;
                    self.audio_trim_modal = None;
                    self.snap_state = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    st.2 += 1;
                    st.3 = 0;
                    self.active_tab = shots[st.2].1;
                    self.show_reset_modal = shots[st.2].2;
                    self.catalog_report.open = shots[st.2].3;
                    next_open_crop = shots[st.2].4;
                    if next_open_crop.is_none() {
                        self.crop_modal = None;
                    }
                    self.audio_trim_modal = None;
                }
            } else if phase < 6 {
                st.3 = phase + 1;
                self.active_tab = shots[idx].1;
                self.show_reset_modal = shots[idx].2;
                self.catalog_report.open = shots[idx].3;
                if let Some(ct) = shots[idx].4 {
                    if self.crop_modal.as_ref().map(|m| m.target) != Some(ct) {
                        next_open_crop = Some(ct);
                    }
                }
            } else if phase == 6 {
                st.3 = 7;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            ctx.request_repaint();
        }
        if let Some(ct) = next_open_crop {
            let sample = RgbaImage::from_fn(640, 360, |x, y| {
                let r = ((x as f32 / 640.0) * 210.0) as u8;
                let g = ((y as f32 / 360.0) * 190.0) as u8;
                image::Rgba([r.saturating_add(30), g.saturating_add(35), 140, 255])
            });
            self.open_image_cropper(ctx, ct, None, sample, "sample_16x9.png".into());
        }
    }

}

fn build_app_logo_icon_data() -> Option<egui::IconData> {
    let logo_bytes = include_bytes!("../../../assets/logo.png");
    make_rounded_icon_rgba(logo_bytes, 128).map(|rounded_rgba| egui::IconData {
        rgba: rounded_rgba.into_raw(),
        width: 128,
        height: 128,
    })
}

fn main() -> eframe::Result<()> {
    let _instance = match storage::acquire_instance(&get_config_dir().join("session.lock")) {
        Ok(Some(file)) => file,
        Ok(None) => {
            if !storage::focus_existing() {
                rfd::MessageDialog::new().set_title("RL Swapper")
                    .set_description("RL Swapper is already open. Use the existing window to avoid conflicting edits.")
                    .show();
            }
            return Ok(());
        }
        Err(e) => {
            rfd::MessageDialog::new().set_title("RL Swapper")
                .set_description(format!("Cannot open the app's settings folder at {} · {e}", get_config_dir().display()))
                .show();
            return Ok(());
        }
    };
    let mut init_sz = [1180.0_f32, 740.0_f32];
    if let Ok(sz) = std::env::var("RL_SWAPPER_SCREENSHOT_SIZE") {
        if let Some((w, h)) = sz.split_once('x') {
            if let (Ok(wf), Ok(hf)) = (w.parse::<f32>(), h.parse::<f32>()) {
                init_sz = [wf, hf];
            }
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RL Swapper")
        .with_inner_size(init_sz)
        .with_min_inner_size([840.0, 560.0]);

    // Always set the sharp terminal bird on ViewportBuilder so the Windows taskbar icon is crisp from frame 0;
    // only the small titlebar logo is hidden cleanly via Win32 ICON_SMALL until the intro finishes.
    if let Some(icon) = build_app_logo_icon_data() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    eframe::run_native(
        "RL Swapper",
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(|cc| Ok(Box::new(RLSwapperGui::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn ordered_slots_and_catalog_coverage() {
        test_hub();
        let items = load_catalog_items(None);
        let mut by_slot: HashMap<String, Vec<CatalogItem>> = HashMap::new();
        for it in items {
            by_slot.entry(it.slot.clone()).or_default().push(it);
        }
        assert_eq!(ORDERED_SLOTS.len(), 12);
        for &slot in ORDERED_SLOTS {
            let cnt = by_slot.get(slot).map(|v| v.len()).unwrap_or(0);
            assert!(cnt > 0, "Slot '{}' must have embedded items", slot);
        }
        // Every Body item must resolve cleanly across all hitbox families (6 standard + Custom)
        let bodies = &by_slot["Body"];
        let mut seen_hb = HashSet::new();
        for b in bodies {
            seen_hb.insert(body_hitbox_for_item(&b.product, &b.asset_package).label());
        }
        assert_eq!(
            seen_hb.len(),
            CarHitbox::ALL.len(),
            "All hitbox families (including Custom) must appear across Body catalog"
        );
    }

    #[test]
    fn cosmetic_filtering_hitbox_search_and_swapped_only() {
        test_hub();
        let dir = std::env::temp_dir().join("rl_gui_test_cosmetic_filter");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let oct = CatalogItem {
            id: 1,
            product: "Octane".into(),
            slot: "Body".into(),
            asset_package: "Body_Octane_SF.upk".into(),
            asset_path: "Body_Octane.Body_Octane".into(),
            quality: "Common".into(),
        };
        let fen = CatalogItem {
            id: 2,
            product: "Fennec".into(),
            slot: "Body".into(),
            asset_package: "body_grain_SF.upk".into(),
            asset_path: "body_grain.body_grain".into(),
            quality: "Import".into(),
        };
        let merc = CatalogItem {
            id: 3,
            product: "Merc".into(),
            slot: "Body".into(),
            asset_package: "Body_Vanquish_SF.upk".into(),
            asset_path: "Body_Vanquish.Body_Vanquish".into(),
            quality: "Common".into(),
        };
        let list = vec![oct.clone(), fen, merc];

        // Hitbox filter Octane -> Octane + Fennec
        let mut active = HashMap::new();
        let hb_oct = filter_cosmetic_indices(&list, "", Some(CarHitbox::Octane), false, &active, &dir);
        assert_eq!(hb_oct, vec![0, 1]);

        // Search filter matches package or name
        let search_grain = filter_cosmetic_indices(&list, "grain", None, false, &active, &dir);
        assert_eq!(search_grain, vec![1]);

        // Swapped-only via active_swaps
        active.insert(
            "body_octane_sf.upk".into(),
            ActiveSwapRecord {
                target_pkg: "Body_Octane_SF.upk".into(),
                donor_desc: "Fennec".into(),
                target_desc: "Octane".into(),
                kind: "ITEM".into(),
                slot: "Body".into(),
                donor_pkg: "body_grain_SF.upk".into(),
                donor_asset_path: String::new(),
                target_asset_path: String::new(),
                paint_hex: None,
                paint_name: None,
                strip_paint: false,
                ..Default::default()
            },
        );
        let sw_idxs = filter_cosmetic_indices(&list, "", None, true, &active, &dir);
        assert_eq!(sw_idxs, vec![0]);

        // Swapped-only via .bak disk detection (even without active_swaps)
        active.clear();
        fs::write(dir.join("Body_Vanquish_SF.upk.bak"), b"bak").unwrap();
        let bak_idxs = filter_cosmetic_indices(&list, "", None, true, &active, &dir);
        assert_eq!(bak_idxs, vec![2]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fifo_eviction_and_paint_specs() {
        test_hub();
        let mut map = HashMap::new();
        let mut order = VecDeque::new();
        for i in 0..5 {
            evict_fifo_insert(&mut map, &mut order, 3, format!("k{}", i), i);
        }
        assert_eq!(map.len(), 3);
        assert!(!map.contains_key("k0"));
        assert!(!map.contains_key("k1"));
        assert!(map.contains_key("k2"));
        assert!(map.contains_key("k3"));
        assert!(map.contains_key("k4"));

        let paints = official_paints();
        assert_eq!(paints.len(), 18);
        let c = PaintColorSpec::from_custom_hex("#00ffd5");
        assert_eq!(c.hex_srgb, "#00FFD5");
        assert_eq!(c.rgb8(), [0x00, 0xFF, 0xD5]);
    }

    #[test]
    fn workshop_filtering_sorting_and_counts() {
        test_hub();
        let ws_items = vec![
            OnlineWorkshopItem {
                name: "Neon Rings".into(),
                source: "Lethamyr".into(),
                download_url: "https://example.com/1.zip".into(),
                thumb_url: None,
                direct_download: true,
                short_desc: "Hard dribble".into(),
                downloads: 500,
                likes: 20,
            },
            OnlineWorkshopItem {
                name: "Aim Training".into(),
                source: "Steam Workshop".into(),
                download_url: "https://steamcommunity.com/sharedfiles/filedetails/?id=1".into(),
                thumb_url: None,
                direct_download: false,
                short_desc: "Coco aim map".into(),
                downloads: 90000,
                likes: 1200,
            },
            OnlineWorkshopItem {
                name: "Bakkes Dribble".into(),
                source: "BakkesPlugins".into(),
                download_url: "https://example.com/3.zip".into(),
                thumb_url: None,
                direct_download: true,
                short_desc: "Challenge".into(),
                downloads: 4200,
                likes: 85,
            },
        ];
        // Sort by Most Downloaded
        let by_dl = filter_sort_workshop_indices(&ws_items, "", false, 0, 1);
        assert_eq!(by_dl, vec![1, 2, 0]);
        // Sort A-Z + 1-click only
        let az_dir = filter_sort_workshop_indices(&ws_items, "", true, 0, 2);
        assert_eq!(az_dir, vec![2, 0]);
        // Filter source BakkesPlugins
        let bp = filter_sort_workshop_indices(&ws_items, "", false, 1, 0);
        assert_eq!(bp, vec![2]);
        assert_eq!(fmt_compact_count(950), "950");
        assert_eq!(fmt_compact_count(12500), "12.5k");
        assert_eq!(fmt_compact_count(2_300_000), "2.3M");
    }

    #[test]
    fn dropped_file_classifier_and_preset_json_roundtrip() {
        test_hub();
        let dir = std::env::temp_dir().join("rl_gui_test_drops");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let udk = dir.join("map.udk");
        fs::write(&udk, b"udk").unwrap();
        assert_eq!(classify_dropped_file(&udk), DroppedFileKind::WorkshopMap);

        let png = dir.join("skin.png");
        fs::write(&png, b"png").unwrap();
        assert_eq!(classify_dropped_file(&png), DroppedFileKind::ImageAsset);

        // Workshop zip containing a .udk entry vs AlphaConsole decal zip
        let ws_zip_p = dir.join("ws.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&ws_zip_p).unwrap());
            z.start_file("Course/Map_P.udk", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"data").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(classify_dropped_file(&ws_zip_p), DroppedFileKind::WorkshopMap);

        let ac_zip_p = dir.join("ac.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&ac_zip_p).unwrap());
            z.start_file("MyDecal/MyDecal.json", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"{}").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(classify_dropped_file(&ac_zip_p), DroppedFileKind::DecalOrBallPack);

        let preset = LoadoutPreset {
            name: "Main Octane".into(),
            created_at: "2026-11-17 09:40".into(),
            item_swaps: vec![],
            custom_decal: None,
            custom_pfp: None,
            custom_banner: None,
            custom_ball: None,
            custom_hud: None,
            workshop_map_id: Some("rings_map".into()),
            graphics_cfg: Some(GraphicsPresetId::DarkTextures.config()),
            ..Default::default()
        };
        let pr_path = dir.join("preset.json");
        fs::write(&pr_path, serde_json::to_string_pretty(&preset).unwrap()).unwrap();
        assert_eq!(classify_dropped_file(&pr_path), DroppedFileKind::PresetJson);

        let rlpack_path = dir.join("main_octane.rlpack");
        export_rlpack_file(&preset, &rlpack_path).expect("Export .rlpack");
        assert_eq!(classify_dropped_file(&rlpack_path), DroppedFileKind::PresetJson);
        let imported_pack = import_rlpack_or_json_file(&rlpack_path).expect("Import .rlpack");
        assert_eq!(imported_pack.name, "Main Octane");
        assert!(imported_pack.graphics_cfg.is_some());

        let ac_json = dir.join("decal.json");
        fs::write(&ac_json, r#"{"Decal":{"BodyID":23}}"#).unwrap();
        assert_eq!(classify_dropped_file(&ac_json), DroppedFileKind::DecalOrBallPack);

        let txt = dir.join("notes.txt");
        fs::write(&txt, b"hello").unwrap();
        assert_eq!(classify_dropped_file(&txt), DroppedFileKind::Unsupported);

        let _ = fs::remove_dir_all(&dir);
    }

    pub(super) fn make_test_gui(dir: &Path) -> RLSwapperGui {
        let catalog = load_catalog_items(None);
        let mut items_by_slot: HashMap<String, Vec<CatalogItem>> = HashMap::new();
        for it in catalog {
            if !it.slot.is_empty() {
                items_by_slot.entry(it.slot.clone()).or_default().push(it);
            }
        }
        let (tx, rx) = mpsc::channel();
        let (icon_job_tx, _) = mpsc::channel();
        let (ws_thumb_tx, _) = mpsc::channel();
        let loading_targets = Vec::new();
        RLSwapperGui {
            cooked_dir: dir.to_string_lossy().to_string(),
            state: AppPersistentState::default(),
            storage: storage::Storage::default(),
            active_tab: ActiveTab::Cosmetics,
            active_slot_idx: 1, // Decal (3300+ items)
            items_by_slot,
            catalog_report: Default::default(),
            coalesced_int_sig: None,
            avatar_borders: Vec::new(),
            player_banners: Vec::new(),
            paints: official_paints(),
            selected_paint_idx: Some(0), // Titanium White
            custom_hex_color: [0, 229, 255],
            use_custom_hex: false,
            strip_owned_paint: false,
            second_paint_enabled: false,
            second_channel_idx: 0,
            second_paint_idx: None,
            second_use_custom_hex: false,
            second_custom_hex_color: [255, 80, 120],
            paint_glow_scale: 1.0,
            color_profile_cache: HashMap::new(),
            pending_color_profiles: HashSet::new(),
            cooked_dir_gen: 1,
            last_want_pkg: String::new(),
            intro: None,
            want_search: "z".into(),
            have_search: "w".into(),
            selected_want_idx: 0,
            selected_have_idx: 0,
            body_hitbox_filter: None,
            cosmetic_swapped_only: false,
            cache_slot_key: (String::new(), None, "\x01".into()),
            cached_want_idxs: Vec::new(),
            cache_have_key: (String::new(), None, "\x01".into(), false, 0),
            cached_have_idxs: Vec::new(),
            egui_ctx: None,
            icon_mgr: Arc::new(IconCacheManager::new()),
            icon_job_tx,
            tx,
            rx,
            gpu_icons: HashMap::new(),
            gpu_icon_order: VecDeque::new(),
            pending_icons: HashSet::new(),
            pending_icon_uploads: VecDeque::new(),
            pending_ws_uploads: VecDeque::new(),
            is_busy: false,
            op_progress: None,
            status_text: String::new(),
            status_is_error: false,
            decal_car_label: "Octane",
            decal_filter_car_only: true,
            decal_target_idx: 0,
            decal_target_search: String::new(),
            cache_decal_key: None,
            cached_decal_idxs: Vec::new(),
            saved_decals_cache: Vec::new(),
            saved_decals_at: None,
            ac_decal_packs: Vec::new(),
            ac_decal_idx: 0,
            decal_diffuse_base_img: None,
            decal_custom_img: None,
            decal_mask_img: None,
            decal_custom_path: String::new(),
            decal_primary_rgb: [30, 64, 175],
            decal_accent_rgb: [56, 189, 248],
            decal_preview_tex: None,
            decal_preview_dirty: true,
            decal_initialized: false,
            decal_3d_mode: true,
            decal_yaw: 36.0,
            decal_pitch: 18.0,
            decal_zoom: 1.05,
            decal_meshes: HashMap::new(),
            decal_failed_meshes: HashSet::new(),
            decal_finish_override: None,
            decal_cover_glass: false,
            decal_sticker_view: StickerProjectionView::Top,
            decal_sticker_mirror: true,
            decal_show_advanced: false,
            pfp_border_idx: 0,
            pfp_search: String::new(),
            cache_pfp_q: None,
            cached_pfp_idxs: Vec::new(),
            saved_pfps_cache: Vec::new(),
            saved_pfps_at: None,
            pfp_custom_img: None,
            pfp_composited_img: None,
            pfp_custom_path: String::new(),
            pfp_source_path: None,
            pfp_preview_tex: None,
            pfp_preview_pkg: None,
            pfp_preview_dirty: true,
            banner_target_idx: 0,
            banner_search: String::new(),
            cache_banner_q: None,
            cached_banner_idxs: Vec::new(),
            saved_banners_cache: Vec::new(),
            saved_banners_at: None,
            banner_custom_img: None,
            banner_custom_path: String::new(),
            banner_source_path: None,
            banner_player_name: String::new(),
            banner_bake_name: false,
            banner_preview_tex: None,
            banner_preview_dirty: true,
            banner_initialized: false,
            ac_ball_packs: Vec::new(),
            ac_ball_idx: 0,
            saved_balls_cache: Vec::new(),
            saved_balls_at: None,
            ball_custom_img: None,
            ball_normal_img: None,
            ball_mask_img: None,
            ball_custom_path: String::new(),
            ball_orb_tex: None,
            ball_norm_tex: None,
            ball_mask_tex: None,
            ball_orb_dirty: true,
            ball_initialized: false,
            ball_include_mutators: true,
            ball_show_advanced: false,
            hud_cfg: HudStudioConfig::default(),
            hud_preview_tex: None,
            hud_preview_dirty: true,
            fl_mode: 0,
            flag_target_idx: 0,
            flag_search: String::new(),
            flag_search_cache_key: None,
            cached_flag_antenna_idxs: Vec::new(),
            saved_flags_cache: Vec::new(),
            saved_flags_at: None,
            saved_loads_cache: Vec::new(),
            saved_loads_at: None,
            flag_custom_img: None,
            flag_custom_label: String::new(),
            flag_source_path: None,
            flag_preview_tex: None,
            flag_preview_dirty: true,
            loading_targets,
            loading_target_idx: 0,
            loading_custom_img: None,
            loading_custom_label: "Neon Synth Sunset (Built-in)".into(),
            loading_source_path: None,
            loading_preview_tex: None,
            loading_preview_dirty: true,
            gfx_selected_preset: GraphicsPresetId::DarkTextures,
            gfx_cfg: GraphicsPresetId::DarkTextures.config(),
            gfx_lock_readonly: true,
            gfx_ini_readonly_now: false,
            gfx_ini_dark_now: false,
            gfx_inferred_preset: None,
            gfx_has_backup: false,
            gfx_keep_res_on_import: true,
            gfx_show_diff: false,
            gfx_ini_path_cache: None,
            gfx_ini_raw_cache: String::new(),
            gfx_diff_cache_dirty: true,
            gfx_diff_cache_sig: String::new(),
            gfx_diff_cached_rows: Vec::new(),
            inp_cfg: InputIniSettings::default(),
            inp_lock_readonly: false,
            inp_ini_readonly_now: false,
            inp_has_backup: false,
            inp_ini_exists: false,
            inp_config_dir_cache: None,
            coalesced_langs: Vec::new(),
            coalesced_selected_file: String::new(),
            coalesced_archive: None,
            coalesced_cat_idx: 0,
            coalesced_search: String::new(),
            coalesced_dirty: false,
            coalesced_load_attempted: false,
            coalesced_source: None,
            coalesced_rev: 1,
            coalesced_rows_cache_key: (String::new(), usize::MAX, String::new(), 0),
            coalesced_cached_rows: Vec::new(),
            audio_cat_idx: 0,
            audio_donor_search: String::new(),
            audio_target_search: String::new(),
            audio_donor_idx: 0,
            audio_target_idx: 0,
            audio_bnk_cache: Vec::new(),
            audio_bnk_cache_key: (String::new(), 0),
            audio_bnk_scanning: false,
            audio_bnk_scan_gen: 0,
            gameplay_sfx_scan_gen: 0,
            modal_was_open: false,
            audio_donor_cache_key: (usize::MAX, String::new(), 0, 0),
            audio_cached_donors: Vec::new(),
            audio_target_cache_key: (usize::MAX, String::new(), 0, 0),
            audio_cached_targets: Vec::new(),
            audio_selected_stream_idx: None,
            audio_player: AudioPreviewPlayer::default(),
            audio_preview_gen: 0,
            audio_loading_preview_key: None,
            audio_custom_path: None,
            audio_custom_label: String::new(),
            audio_custom_pcm: None,
            audio_custom_edits: CustomAudioEditParams::default(),
            audio_custom_wav: None,
            audio_custom_duration: 0.0,
            audio_custom_filter_cat: 0,
            audio_pkg_bnk_cache: HashMap::new(),
            audio_pkg_resolving: HashSet::new(),
            audio_item_bnk_map: HashMap::new(),
            saved_custom_audio_cache: Vec::new(),
            saved_custom_audio_at: None,
            custom_audio_load_gen: 0,
            gameplay_sfx_cache: Vec::new(),
            gameplay_sfx_cache_key: (String::new(), 0),
            gameplay_sfx_scanning: false,
            gameplay_sfx_search: String::new(),
            gameplay_sfx_group_filter: 0,
            gameplay_sfx_selected_idx: 0,
            gameplay_sfx_selected_var_idx: None,
            sky_arenas: Vec::new(),
            sky_selected_idx: 0,
            sky_search: String::new(),
            sky_preset_idx: 0,
            sky_custom_img: None,
            sky_label: String::new(),
            sky_brightness: 1.0,
            sky_hide_clouds: true,
            sky_match_lighting: true,
            sky_mapping_mode: SkyMappingMode::Panorama360,
            sky_palette_preview: None,
            sky_preview_tex: None,
            sky_preview_dirty: true,
            saved_skies_cache: Vec::new(),
            saved_skies_at: None,
            replays_cache: Vec::new(),
            replays_dirty: true,
            replays_loading: false,
            replays_rev: 0,
            replays_filter_key: (String::new(), usize::MAX, 0),
            replays_cached_idxs: Vec::new(),
            replays_search: String::new(),
            replays_selected_idx: 0,
            replays_rename_buf: String::new(),
            replays_rename_path: None,
            last_archived_replay: None,
            epic_active_account: None,
            epic_profiles: Vec::new(),
            epic_accounts_dirty: false,
            epic_eglv2_detected: false,
            epic_confirm_delete: None,
            epic_window_was_focused: true,
            crop_modal: None,
            audio_trim_modal: None,
            workshop_library: Vec::new(),
            workshop_selected_idx: 0,
            workshop_selected_online_idx: None,
            workshop_local_thumb: (String::new(), None),
            workshop_missing_deps: Vec::new(),
            workshop_online_items: Vec::new(),
            workshop_online_loading: false,
            workshop_online_attempted: false,
            workshop_online_search: String::new(),
            workshop_direct_only: false,
            workshop_source_filter: 0,
            workshop_sort_mode: 0,
            cache_ws_key: (String::new(), false, 0, 0, usize::MAX),
            cached_ws_idxs: Vec::new(),
            workshop_online_thumbs: HashMap::new(),
            ws_thumb_order: VecDeque::new(),
            workshop_online_pending_thumbs: HashSet::new(),
            workshop_online_failed_thumbs: HashSet::new(),
            ws_thumb_tx,
            workshop_dl_progress: None,
            ws_show_advanced: false,
            workshop_cached_tex_count: 0,
            presets: Vec::new(),
            new_preset_name: String::new(),
            review: Default::default(),
            health_report: None,
            health_bak_set: HashSet::new(),
            health_scan_gen: 0,
            cooked_dir_exists: false,
            swaps_revision: 1,
            show_reset_modal: false,
            update_checking: false,
            update_available: None,
            show_update_modal: false,
            update_downloading: false,
            update_dl_progress: None,
            update_error: None,
            rl_running: false,
            rl_running_flag: Arc::new(AtomicBool::new(false)),
            rl_restarting: false,
            rl_platform: RlPlatform::Manual,
            dwm_blackout_applied: true,
            intro_small_icon_hidden: true,
            owned_hicons: Vec::new(),
            snap_state: None,
        }
    }

    #[test]
    fn slot_switch_with_active_search_never_panics_and_post_swap_resets_paint_and_search() {
        test_hub();
        let dir = std::env::temp_dir().join("rl_gui_test_slot_switch_and_reset");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut app = make_test_gui(&dir);

        // 1. Reproduce exact crash setup: search in huge slot (Decal, len > 3000) -> high raw indices
        app.sync_cosmetic_caches();
        assert!(app.cached_want_idxs.iter().any(|&idx| idx > 200));

        // 2. Switch immediately to smallest slot (Paint Finish, index 8, ~153 items)
        let pf_idx = ORDERED_SLOTS.iter().position(|&s| s == "Paint Finish").unwrap();
        app.switch_cosmetic_slot(pf_idx);
        assert!(app.want_search.is_empty());
        assert!(app.have_search.is_empty());
        let pf_len = app.items_by_slot["Paint Finish"].len();
        assert!(app.cached_want_idxs.iter().all(|&i| i < pf_len));
        assert!(app.cached_have_idxs.iter().all(|&i| i < pf_len));

        // 3. Test post-swap reset: switches Paint back to Default & resets search bars cleanly
        app.switch_cosmetic_slot(0); // Body
        app.want_search = "Fennec".into();
        app.have_search = "Octane".into();
        app.selected_paint_idx = Some(3);
        app.use_custom_hex = true;
        app.reset_cosmetic_after_swap(&[("body_grain_SF.upk".into(), "Body_Octane_SF.upk".into())]);
        assert_eq!(app.selected_paint_idx, None);
        assert!(!app.use_custom_hex);
        assert!(app.want_search.is_empty());
        assert!(app.have_search.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clicking_exact_item_text_selects_row_via_egui() {
        test_hub();
        let ctx = egui::Context::default();
        let run_frame = |events: Vec<egui::Event>, time: f64| -> (egui::Rect, (bool, bool)) {
            let mut row_rect = egui::Rect::NOTHING;
            let mut res = (false, false);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 200.0))),
                events,
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(raw, |c| {
                egui::CentralPanel::default().show(c, |ui| {
                    let top_before = ui.cursor().min;
                    let avail = ui.available_width();
                    res = minimal_row_ex(ui, false, 44.0, None, 32.0, "Titanium White Octane", Some(("MINT", MINT)));
                    row_rect = egui::Rect::from_min_size(top_before, egui::vec2(avail, 44.0));
                });
            });
            (row_rect, res)
        };

        let (row_rect, res0) = run_frame(vec![], 0.0);
        assert_eq!(res0, (false, false));
        let text_pt = egui::pos2(row_rect.left() + 62.0, row_rect.center().y);

        let _ = run_frame(
            vec![
                egui::Event::PointerMoved(text_pt),
                egui::Event::PointerButton {
                    pos: text_pt,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            0.05,
        );
        let (_, res2) = run_frame(
            vec![
                egui::Event::PointerMoved(text_pt),
                egui::Event::PointerButton {
                    pos: text_pt,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            0.10,
        );
        assert!(res2.0, "clicking exact item text inside minimal_row_ex must select the row");
    }

    #[test]
    fn presets_save_and_restore_custom_studio_decal_pfp_banner_ball() {
        test_hub();
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("rl_gui_test_studio_preset");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let make_img = |w: u32, h: u32, rgba: [u8; 4]| -> RgbaImage {
            RgbaImage::from_pixel(w, h, image::Rgba(rgba))
        };

        let tmp_files = [
            "test_preset_decal_skin.png",
            "test_preset_decal_base.png",
            "test_preset_decal_mask.png",
            "test_preset_pfp.png",
            "test_preset_banner.png",
            "test_preset_ball_diff.png",
            "test_preset_ball_norm.png",
            "test_preset_ball_mask.png",
        ];

        let mut app = make_test_gui(&dir);
        app.state.active_studio = ActiveStudioState {
            decal: Some(ActiveCustomDecalRef {
                name: "RLCS Custom".into(),
                target_pkg: "Skin_Octane_Flames_SF.upk".into(),
                target_desc: "Flames".into(),
                target_asset_path: "Skin_Octane_Flames.Body_Octane_Flames".into(),
                preferred_donor_pkg: None,
                skin_file: save_studio_png_file(tmp_files[0], &make_img(16, 16, [255, 20, 40, 255]), 1024),
                diffuse_base_file: save_studio_png_file(tmp_files[1], &make_img(16, 16, [20, 20, 30, 255]), 1024),
                mask_file: save_studio_png_file(tmp_files[2], &make_img(16, 16, [0, 255, 0, 255]), 1024),
                finish_id: Some("anodized".into()),
                cover_glass: true,
            }),
            pfp: Some(ActiveCustomPfpRef {
                border_pkg: "AvatarBorder_Season1_SF.upk".into(),
                border_desc: "Season 1 Border".into(),
                image_file: save_studio_png_file(tmp_files[3], &make_img(24, 24, [10, 200, 255, 255]), 512).unwrap(),
            }),
            banner: Some(ActiveCustomBannerRef {
                banner_pkg: "PlayerBanner_RLCS_SF.upk".into(),
                banner_desc: "RLCS Banner".into(),
                image_file: save_studio_png_file(tmp_files[4], &make_img(42, 10, [250, 180, 0, 255]), 840).unwrap(),
                player_name: "ProPlayer".into(),
                bake_name: true,
            }),
            ball: Some(ActiveCustomBallRef {
                name: "Gold Orb".into(),
                diffuse_file: save_studio_png_file(tmp_files[5], &make_img(32, 32, [255, 215, 0, 255]), 1024).unwrap(),
                normal_file: save_studio_png_file(tmp_files[6], &make_img(16, 16, [128, 128, 255, 255]), 1024),
                mask_file: save_studio_png_file(tmp_files[7], &make_img(16, 16, [255, 255, 255, 255]), 1024),
                include_mutators: true,
            }),
            hud: None,
            workshop_map_id: Some("leth_rings".into()),
            ..Default::default()
        };

        let built = app.build_preset_from_active("Full Custom Loadout").unwrap();
        let summary = format_preset_summary(&built);
        assert!(summary.contains("Decal: Flames"));
        assert!(summary.contains("PFP: Season 1 Border"));
        assert!(summary.contains("Banner: RLCS Banner"));
        assert!(summary.contains("Custom Ball"));
        assert!(summary.contains("Workshop"));

        let json = serde_json::to_string(&built).unwrap();
        let loaded: LoadoutPreset = serde_json::from_str(&json).unwrap();

        let dec = loaded.custom_decal.as_ref().unwrap();
        assert_eq!(dec.name, "RLCS Custom");
        assert_eq!(decode_b64_png_to_rgba(dec.skin_png_b64.as_ref().unwrap()).unwrap().dimensions(), (16, 16));
        assert_eq!(decode_b64_png_to_rgba(dec.diffuse_base_png_b64.as_ref().unwrap()).unwrap().dimensions(), (16, 16));
        assert_eq!(decode_b64_png_to_rgba(dec.mask_png_b64.as_ref().unwrap()).unwrap().dimensions(), (16, 16));

        let pfp = loaded.custom_pfp.as_ref().unwrap();
        assert_eq!(pfp.border_pkg, "AvatarBorder_Season1_SF.upk");
        assert_eq!(decode_b64_png_to_rgba(&pfp.image_png_b64).unwrap().dimensions(), (24, 24));

        let ban = loaded.custom_banner.as_ref().unwrap();
        assert_eq!(ban.player_name, "ProPlayer");
        assert!(ban.bake_name);
        assert_eq!(decode_b64_png_to_rgba(&ban.image_png_b64).unwrap().dimensions(), (42, 10));

        let ball = loaded.custom_ball.as_ref().unwrap();
        assert_eq!(ball.name, "Gold Orb");
        assert_eq!(decode_b64_png_to_rgba(&ball.diffuse_png_b64).unwrap().dimensions(), (32, 32));
        assert_eq!(decode_b64_png_to_rgba(ball.normal_png_b64.as_ref().unwrap()).unwrap().dimensions(), (16, 16));
        assert_eq!(decode_b64_png_to_rgba(ball.mask_png_b64.as_ref().unwrap()).unwrap().dimensions(), (16, 16));

        assert_eq!(loaded.workshop_map_id.as_deref(), Some("leth_rings"));

        for f in tmp_files {
            let _ = fs::remove_file(active_studio_dir().join(f));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    // Set once for the entire GUI test process, including any worker threads.
    pub(super) fn test_hub() -> &'static PathBuf {
        static HUB: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HUB.get_or_init(|| {
            let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let root = std::env::temp_dir().join(format!("rl-gui-{}-{nonce}", std::process::id()));
            fs::create_dir(&root).unwrap();
            std::env::set_var("RL_SWAPPER_HUB_OVERRIDE", &root);
            root
        })
    }

    pub(super) static TEST_HUB_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn sync_studio_from_active_reloads_and_resets_studio_widgets() {
        test_hub();
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("rl_gui_test_sync_studio");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let test_files = ["test_sync_decal.png", "test_sync_pfp.png", "test_sync_banner.png", "test_sync_ball.png"];
        let px = RgbaImage::from_pixel(32, 32, image::Rgba([50, 140, 240, 255]));
        let mut app = make_test_gui(&dir);
        app.state.active_studio = ActiveStudioState {
            decal: Some(ActiveCustomDecalRef {
                name: "Synced Decal".into(),
                target_pkg: "Skin_Octane_Stripes_SF.upk".into(),
                target_desc: "Octane: Stripes".into(),
                target_asset_path: String::new(),
                preferred_donor_pkg: None,
                skin_file: save_studio_png_file(test_files[0], &px, 512),
                diffuse_base_file: None,
                mask_file: None,
                finish_id: None,
                cover_glass: false,
            }),
            pfp: Some(ActiveCustomPfpRef {
                border_pkg: "AvatarBorder_Default_SF.upk".into(),
                border_desc: "Default".into(),
                image_file: save_studio_png_file(test_files[1], &px, 512).unwrap(),
            }),
            banner: Some(ActiveCustomBannerRef {
                banner_pkg: "PlayerBanner_RLCS_SF.upk".into(),
                banner_desc: "RLCS".into(),
                image_file: save_studio_png_file(test_files[2], &RgbaImage::from_pixel(84, 20, image::Rgba([20, 20, 20, 255])), 840).unwrap(),
                player_name: "c1ya".into(),
                bake_name: true,
            }),
            ball: Some(ActiveCustomBallRef {
                name: "Synced Ball".into(),
                diffuse_file: save_studio_png_file(test_files[3], &px, 512).unwrap(),
                normal_file: None,
                mask_file: None,
                include_mutators: false,
            }),
            hud: None,
            workshop_map_id: None,
            ..Default::default()
        };

        app.sync_studio_from_active(false);
        assert!(app.decal_initialized && app.decal_custom_img.is_some());
        assert_eq!(app.decal_custom_path, "Synced Decal (Active)");
        assert!(app.pfp_custom_img.is_some());
        assert_eq!(app.pfp_custom_path, "Active: Default");
        assert!(app.banner_initialized && app.banner_bake_name);
        assert_eq!(app.banner_player_name, "c1ya");
        assert!(app.ball_initialized && app.ball_custom_img.is_some());
        assert_eq!(app.ball_custom_path, "Synced Ball (Active)");

        app.state.active_studio = ActiveStudioState::default();
        app.sync_studio_from_active(true);
        assert!(!app.decal_initialized);
        assert!(app.pfp_custom_img.is_none());
        assert!(!app.banner_initialized);
        assert!(!app.ball_initialized);

        for f in test_files {
            let _ = fs::remove_file(active_studio_dir().join(f));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crop_target_and_apply_crop_result_produce_exact_aspect_assets() {
        test_hub();
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join("rl_gui_test_crop_apply");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let src = RgbaImage::from_pixel(1920, 1080, image::Rgba([100, 180, 250, 255]));
        let (_, _, rw_p, _) = compute_crop_rect(src.width(), src.height(), CropTarget::Pfp.aspect(), 1.5, 0.25, -0.25);
        let (pw, ph) = CropTarget::Pfp.output_dims(rw_p);
        let pfp_cut = crop_and_resize_rgba(&src, CropTarget::Pfp.aspect(), 1.5, 0.25, -0.25, pw, ph);
        assert_eq!(pfp_cut.dimensions().0, pfp_cut.dimensions().1);
        assert!((128..=1024).contains(&pfp_cut.dimensions().0));

        let (_, _, rw_b, _) = compute_crop_rect(src.width(), src.height(), CropTarget::Banner.aspect(), 1.0, 0.0, 0.0);
        let (bw, bh) = CropTarget::Banner.output_dims(rw_b);
        assert_eq!((bw, bh), (840, 200));
        let ban_cut = crop_and_resize_rgba(&src, CropTarget::Banner.aspect(), 1.0, 0.0, 0.0, bw, bh);
        assert_eq!(ban_cut.dimensions(), (840, 200));

        let (_, _, rw_f, _) = compute_crop_rect(src.width(), src.height(), CropTarget::Flag.aspect(), 1.0, 0.0, 0.0);
        let (fw, fh) = CropTarget::Flag.output_dims(rw_f);
        assert_eq!((fw, fh), (1464, 1024));
        let flag_cut = crop_and_resize_rgba(&src, CropTarget::Flag.aspect(), 1.0, 0.0, 0.0, fw, fh);
        assert_eq!(flag_cut.dimensions(), (1464, 1024));
        assert_eq!(CropTarget::LoadingScreen.output_dims(1920), (2048, 1152));

        let mut app = make_test_gui(&dir);
        app.apply_crop_result(CropTarget::Pfp, pfp_cut, "test_crop_avatar.png".into(), None);
        assert!(app.pfp_custom_img.is_some());
        assert!(app.pfp_preview_dirty);
        let _ = fs::remove_file(get_custom_items_dir("PFP").join("test_crop_avatar.png"));

        app.apply_crop_result(CropTarget::Banner, ban_cut, "test_crop_banner.png".into(), None);
        assert!(app.banner_custom_img.is_some());
        assert!(app.banner_preview_dirty);
        let _ = fs::remove_file(get_custom_items_dir("Banners").join("test_crop_banner.png"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_migration_retries_and_unreadable_presets_survive_saves() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = test_hub();
        let marker = get_presets_dir().join(".migrated_v4");
        let _ = fs::remove_file(&marker);
        let pr = LoadoutPreset { name: "Retry migration".into(), ..Default::default() };
        let folder = preset_folder_for_name(&pr.name);
        fs::create_dir_all(&folder).unwrap();
        let metadata = folder.join("preset.json");
        fs::write(&metadata, b"{truncated").unwrap();
        atomic_write_bytes(&presets_file_path(), &serde_json::to_vec(&[pr]).unwrap()).unwrap();
        let mut app = make_test_gui(root);
        app.presets = load_all_presets_from_hub();
        assert!(!marker.exists());
        app.save_presets();
        assert_eq!(fs::read(&metadata).unwrap(), b"{truncated");
        fs::remove_file(metadata).unwrap();
        load_all_presets_from_hub();
        assert!(marker.exists());
        assert!(load_preset_from_folder(&folder).is_some());
    }

    #[test]
    fn hub_dir_preset_folders_custom_library_and_favorites_work() {
        test_hub();
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hub = test_hub().clone();
        assert_eq!(get_swapper_hub_dir(), hub);
        assert!(get_presets_dir().is_dir());
        assert!(get_custom_items_dir("Decals").is_dir());
        assert!(get_custom_items_dir("PFP").is_dir());
        assert!(get_custom_items_dir("Banners").is_dir());
        assert!(get_custom_items_dir("Balls").is_dir());
        assert!(get_workshop_library_dir().is_dir());
        assert!(rl_swapper::workshop::get_workshop_textures_dir().is_dir());
        assert_eq!(count_cached_workshop_textures(), 0);

        // 1. Preset folder round-trip with live PNG editing
        let red_img = RgbaImage::from_pixel(16, 16, image::Rgba([255, 0, 0, 255]));
        let blue_img = RgbaImage::from_pixel(32, 32, image::Rgba([0, 120, 255, 255]));
        let pr = LoadoutPreset {
            name: "Tournament Setup".into(),
            created_at: "2026-11-18 01:30".into(),
            item_swaps: vec![],
            custom_decal: None,
            custom_pfp: Some(PresetCustomPfp {
                border_pkg: "AvatarBorder_Season1_SF.upk".into(),
                border_desc: "Season 1".into(),
                image_png_b64: encode_rgba_to_b64_png(&red_img).unwrap(),
            }),
            custom_banner: None,
            custom_ball: None,
            custom_hud: None,
            workshop_map_id: None,
            graphics_cfg: None,
            ..Default::default()
        };
        let folder = save_preset_to_folder(&pr).expect("preset folder created");
        assert!(folder.join("preset.json").is_file());
        assert!(folder.join("pfp.png").is_file());

        // Overwrite pfp.png directly in the preset folder and verify load_preset_from_folder picks up the new dimensions
        blue_img.save(folder.join("pfp.png")).unwrap();
        let reloaded = load_preset_from_folder(&folder).expect("preset loaded from folder");
        let loaded_pfp = decode_b64_png_to_rgba(&reloaded.custom_pfp.unwrap().image_png_b64).unwrap();
        assert_eq!(loaded_pfp.dimensions(), (32, 32));

        // 2. Custom Items Library persistence
        save_custom_image_to_library("PFP", "My_Avatar.png", &blue_img).unwrap();
        assert!(!list_saved_custom_images("PFP").is_empty());

        // 3. Favorites sorting
        let items = vec![
            CatalogItem {
                id: 1,
                product: "Aftershock".into(),
                slot: "Body".into(),
                asset_package: "Body_Aftershock_SF.upk".into(),
                asset_path: String::new(),
                quality: String::new(),
            },
            CatalogItem {
                id: 2,
                product: "Octane".into(),
                slot: "Body".into(),
                asset_package: "Body_Octane_SF.upk".into(),
                asset_path: String::new(),
                quality: String::new(),
            },
        ];
        let mut idxs = vec![0usize, 1usize];
        let mut favs = HashSet::new();
        favs.insert("body_octane_sf.upk".to_string());
        sort_cosmetic_indices_with_favorites(&mut idxs, &items, &favs);
        assert_eq!(idxs, vec![1, 0], "Favorited Octane must sort before Aftershock");

    }

    #[test]
    fn ascii_bird_intro_flaps_cleanly_from_logo_silhouette() {
        test_hub();
        let intro = AsciiBirdIntro::new(include_bytes!("../../../assets/logo.png"))
            .expect("AsciiBirdIntro must decode embedded logo.png");
        let count_lit = |t: f32| -> (usize, Vec<bool>) {
            let mut mask = Vec::with_capacity(56 * 32);
            let mut n = 0usize;
            for r in 0..32 {
                for c in 0..56 {
                    let hit = intro.sample_ascii_cell(c, r, t).is_some();
                    if hit {
                        n += 1;
                    }
                    mask.push(hit);
                }
            }
            (n, mask)
        };
        let (n_up, mask_up) = count_lit(0.0);
        let (n_down, mask_down) = count_lit(0.59);
        assert!(n_up > 200, "Upstroke bird must render rich ASCII silhouette, got {}", n_up);
        assert!(n_down > 200, "Downstroke bird must render rich ASCII silhouette, got {}", n_down);
        let diff = mask_up.iter().zip(mask_down.iter()).filter(|(a, b)| a != b).count();
        assert!(diff > 80, "Flapping downstroke must move wings visibly across grid, diff={}", diff);

        // Verify big-to-small glide to top-left corner
        let (s0, g0) = AsciiBirdIntro::motion_params(0.0);
        let (sm, gm) = AsciiBirdIntro::motion_params(2.0);
        let (s1, g1) = AsciiBirdIntro::motion_params(2.9);
        assert!((s0 - 1.0).abs() < 0.01 && g0 == 0.0);
        assert!(sm < 0.95 && sm > 0.2 && gm > 0.1 && gm < 0.9);
        assert!(s1 <= 0.18 && g1 >= 0.99);

        if let Ok(dump_path) = std::env::var("RL_SWAPPER_DUMP_INTRO") {
            let cell_w = 8u32;
            let cell_h = 14u32;
            let frame_w = 56 * cell_w;
            let frame_h = 32 * cell_h;
            let times = [0.0f32, 0.30, 0.59];
            let mut sheet = RgbaImage::from_pixel(frame_w * times.len() as u32, frame_h, image::Rgba([0, 0, 0, 255]));
            for (fi, &t) in times.iter().enumerate() {
                let ox = fi as u32 * frame_w;
                for r in 0..32 {
                    for c in 0..56 {
                        if let Some((ch, cr, cg, cb)) = intro.sample_ascii_cell(c, r, t) {
                            let s = ch.to_string();
                            rl_swapper::templates::draw_text_5x7(
                                &mut sheet,
                                &s,
                                ox + c as u32 * cell_w + 1,
                                r as u32 * cell_h + 3,
                                1,
                                image::Rgba([cr, cg, cb, 255]),
                            );
                        }
                    }
                }
            }
            let _ = sheet.save(dump_path);
        }
    }

    #[test]
    fn rounded_icon_has_transparent_corners_and_visible_bird() {
        test_hub();
        let icon = make_rounded_icon_rgba(include_bytes!("../../../assets/logo.png"), 64)
            .expect("rounded icon must decode logo.png");
        assert_eq!(icon.dimensions(), (64, 64));
        // Outer corners must be transparent (rounded icon), interior solid #000000
        assert_eq!(icon.get_pixel(0, 0).0[3], 0);
        assert_eq!(icon.get_pixel(63, 63).0[3], 0);
        assert_eq!(icon.get_pixel(32, 32).0[3], 255);
        // Bird silhouette in the center must be clearly visible
        let lit = icon.pixels().filter(|p| p.0[0] > 120 && p.0[1] > 120 && p.0[2] > 120).count();
        assert!(lit > 100, "Expected crisp bird silhouette pixels in center, got {}", lit);
    }

    #[test]
    fn cosmetics_search_keeps_focus_when_two_tone_row_toggles() {
        test_hub();
        let dir = std::env::temp_dir().join("rl_gui_test_search_focus_lock");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut app = make_test_gui(&dir);
        let ge_idx = ORDERED_SLOTS.iter().position(|&s| s == "Goal Explosion").unwrap();
        app.switch_cosmetic_slot(ge_idx);
        app.sync_cosmetic_caches();
        let top_pkg = app
            .cached_want_idxs
            .first()
            .and_then(|&i| app.items_by_slot["Goal Explosion"].get(i))
            .map(|it| it.asset_package.to_lowercase())
            .unwrap();

        let ctx = egui::Context::default();
        let want_te_id = egui::Id::new(("rl_search_te", &app.want_search as *const String as usize));
        let have_te_id = egui::Id::new(("rl_search_te", &app.have_search as *const String as usize));

        // Frame 1: no color profile (Row 2 hidden), focus want_search
        let _ = ctx.run(egui::RawInput::default(), |c| {
            egui::CentralPanel::default().show(c, |ui| {
                app.render_cosmetics_view(ui);
            });
            c.memory_mut(|m| m.request_focus(want_te_id));
        });

        // Frame 2: inject Two-Tone + Glow profile so Row 2 suddenly appears above columns while typing
        app.color_profile_cache.insert(
            top_pkg.clone(),
            ItemColorProfile {
                pkg_name: top_pkg.clone(),
                primary_param: "ColorPrimary".into(),
                primary_label: "Primary".into(),
                secondary_channels: vec![rl_swapper::upk_engine::ItemColorChannel {
                    param_name: "ColorAccent".into(),
                    label: "Secondary".into(),
                    default_rgb: [0, 200, 255],
                }],
                supports_glow: true,
            },
        );
        app.want_search.push_str("d");
        let _ = ctx.run(egui::RawInput::default(), |c| {
            egui::CentralPanel::default().show(c, |ui| {
                app.render_cosmetics_view(ui);
            });
        });
        assert!(ctx.memory(|m| m.has_focus(want_te_id)), "want_search lost focus when Row 2 appeared");
        assert!(!ctx.memory(|m| m.has_focus(have_te_id)), "have_search stole focus");

        // Frame 3: remove profile so Row 2 disappears again
        app.color_profile_cache.remove(&top_pkg);
        app.want_search.push_str("u");
        let _ = ctx.run(egui::RawInput::default(), |c| {
            egui::CentralPanel::default().show(c, |ui| {
                app.render_cosmetics_view(ui);
            });
        });
        assert!(ctx.memory(|m| m.has_focus(want_te_id)), "want_search lost focus when Row 2 vanished");
        assert!(!ctx.memory(|m| m.has_focus(have_te_id)), "have_search stole focus");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reapply_preserves_unknown_bytes_and_only_clears_verified_duplicates() {
        test_hub();
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join("rl_gui_test_reapply_reconcile");
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();

        // File A: swapped & UNTOUCHED -> keep .bak & Pristine Vault!
        let file_a = cooked.join("Park_P.upk");
        fs::write(&file_a, b"\xc1\x83\x2a\x9ePARK_VANILLA_ORIGINAL___________").unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&file_a, b"PARK_CUSTOM_SKYBOX").unwrap();

        // File B: swapped, then .bak marked read-only & RL overwrites live with new post-patch vanilla!
        let file_b = cooked.join("Body_Octane_SF.upk");
        fs::write(&file_b, b"\xc1\x83\x2a\x9eOCTANE_OLD_VANILLA______________").unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&file_b, b"OCTANE_MODDED_FENNEC").unwrap();
        let bak_b = bak_path_for(&file_b);
        let mut perm_b = fs::metadata(&bak_b).unwrap().permissions();
        perm_b.set_readonly(true);
        fs::set_permissions(&bak_b, perm_b).unwrap();
        fs::write(&file_b, b"OCTANE_NEW_POST_PATCH_OFFICIAL").unwrap();

        // File C: swapped, then RL verifies live back to exact original vanilla bytes -> delete .bak, keep vault!
        let file_c = cooked.join("Boost_Standard_SF.upk");
        fs::write(&file_c, b"\xc1\x83\x2a\x9eBOOST_VANILLA_ORIGINAL__________").unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&file_c, b"BOOST_ALPHA_MOD").unwrap();
        fs::write(&file_c, b"\xc1\x83\x2a\x9eBOOST_VANILLA_ORIGINAL__________").unwrap();

        assert!(ops::reconcile_stale_backups_before_reapply(&cooked).is_err());
        assert!(bak_b.is_file() && vault_backup_path(&file_b).is_file());
        assert_eq!(fs::read(&file_b).unwrap(), b"OCTANE_NEW_POST_PATCH_OFFICIAL");
        assert!(bak_path_for(&file_c).is_file());
        fs::write(&file_b, b"\xc1\x83\x2a\x9eOCTANE_OLD_VANILLA______________").unwrap();
        let (preserved, refreshed) = ops::reconcile_stale_backups_before_reapply(&cooked).unwrap();
        assert_eq!(preserved, 1);
        assert_eq!(refreshed, 2);

        assert!(bak_path_for(&file_a).is_file(), "Untouched modded file .bak MUST be preserved");
        assert!(vault_backup_path(&file_a).is_file(), "Untouched modded file Vault MUST be preserved");
        assert!(!bak_b.exists(), "Updated file's read-only .bak MUST be removed before re-apply");
        assert!(vault_backup_path(&file_b).is_file());
        assert!(!bak_path_for(&file_c).exists(), "Verified-vanilla .bak MUST be removed before re-apply");
        assert!(vault_backup_path(&file_c).is_file(), "Identical vanilla Vault copy should be preserved");

        // Case D: Live file temporarily missing -> .bak and Vault MUST be preserved
        let file_d = cooked.join("Body_Dominus_SF.upk");
        fs::write(&file_d, b"\xc1\x83\x2a\x9eDOMINUS_VANILLA_________________").unwrap();
        rl_swapper::upk_engine::commit_swapped_bytes(&file_d, b"DOMINUS_MODDED").unwrap();
        fs::remove_file(&file_d).unwrap();
        let (pres_d, refr_d) = ops::reconcile_stale_backups_before_reapply(&cooked).unwrap();
        assert_eq!(pres_d, 2); // file_a + file_d
        assert_eq!(refr_d, 0);
        assert!(bak_path_for(&file_d).is_file(), "Missing live file .bak MUST be preserved");
        assert!(vault_backup_path(&file_d).is_file(), "Missing live file Vault MUST be preserved");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn compute_waveform_peaks_normalizes_and_clamps() {
        test_hub();
        let empty = DecodedPcmAudio {
            sample_rate: 48_000,
            channels: 2,
            samples_i16: Vec::new(),
            duration_secs: 0.0,
        };
        let p_empty = compute_waveform_peaks(&empty, 64);
        assert_eq!(p_empty.len(), 64);
        assert!(p_empty.iter().all(|&v| v >= 0.04 && v <= 1.0));

        let mut samples = Vec::with_capacity(4800 * 2);
        for i in 0..4800 {
            let v = if i < 2400 { 4000i16 } else { 16000i16 };
            samples.push(v);
            samples.push(-v);
        }
        let pcm = DecodedPcmAudio {
            sample_rate: 48_000,
            channels: 2,
            samples_i16: samples,
            duration_secs: 0.1,
        };
        let p = compute_waveform_peaks(&pcm, 48);
        assert_eq!(p.len(), 48);
        assert!(p.iter().all(|&v| v >= 0.04 && v <= 1.0));
        assert!(p[36] > p[12], "Second louder half must normalize higher than quiet first half");
        assert!((p[36] - 1.0).abs() < 0.01);
    }

    #[test]
    fn ui_terminal_click_synthesis_generates_clean_stereo_pcm_without_clipping() {
        test_hub();
        let pcm = ui_sound::synthesize_terminal_click_pcm();
        assert!(pcm.len() >= 256 && pcm.len() % 2 == 0);
        let peak = pcm.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(peak > 2500 && peak < 32000, "terminal click peak {peak} out of expected range");
        // Tail must fade smoothly to zero (no pop)
        assert!(pcm[pcm.len() - 1].unsigned_abs() < 80);
        assert!(pcm[pcm.len() - 2].unsigned_abs() < 80);
    }

    #[test]
    fn oled_theme_stays_pitch_black_under_windows_light_mode_and_swatch_row_fits_label() {
        test_hub();
        let ctx = egui::Context::default();
        configure_minimal_black_style(&ctx);

        // Simulate Windows Light Mode system theme switch
        let light_input = egui::RawInput {
            system_theme: Some(egui::Theme::Light),
            screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 300.0))),
            ..Default::default()
        };
        let mut swatch_w = 0.0f32;
        let _ = ctx.run(light_input, |c| {
            assert_eq!(c.style().visuals.window_fill, BG_SURFACE);
            assert_eq!(c.style().visuals.widgets.inactive.bg_fill, BG_CARD);
            assert_eq!(c.style().visuals.widgets.open.bg_fill, BG_SELECTED);
            assert!(c.style().visuals.dark_mode);

            egui::CentralPanel::default().show(c, |ui| {
                // Constrain available width to 156px (same as closed Color ComboBox)
                ui.set_max_width(156.0);
                let x0 = ui.cursor().left();
                let _ = paint_swatch_row(ui, false, "Remove Paint (Unpainted)", Some([52, 211, 153]));
                swatch_w = ui.min_rect().right() - x0;
            });
        });
        assert!(
            swatch_w > 175.0,
            "paint_swatch_row must expand wider than 156px button to fit 'Remove Paint (Unpainted)', got {swatch_w}"
        );
    }

    fn operation_result(app: &RLSwapperGui) -> (bool, String, Vec<String>, bool) {
        loop {
            match app.rx.recv_timeout(Duration::from_secs(10)).unwrap() {
                WorkerEvent::OperationDone { success, message, cleared_pkgs, studio_delta, .. } => {
                    return (success, message, cleared_pkgs, studio_delta.is_some_and(|s| s.clean_reset));
                }
                WorkerEvent::WorkerPanicked(e) => panic!("{e}"),
                _ => {}
            }
        }
    }

    #[test]
    fn missing_preset_item_keeps_current_swap_and_backup_intact() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cooked = test_hub().join("MissingItem/TAGame/CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();
        let live = cooked.join("Coalesced_DEU.bin");
        fs::write(&live, b"Original package contents").unwrap();
        let bak = rl_swapper::upk_engine::commit_swapped_bytes(&live, b"active swap").unwrap();
        let mut app = make_test_gui(&cooked);
        for (missing, present, role) in [
            ("OldBody_SF.upk", "NewBody_SF.upk", "donor"),
            ("OldAudio.bnk", "NewAudio.bnk", "target"),
        ] {
            fs::write(cooked.join(present), b"stand-in").unwrap();
            let (donor, target) = if role == "donor" { (missing, present) } else { (present, missing) };
            let record = ActiveSwapRecord {
                kind: if missing.ends_with(".bnk") { "AUDIO" } else { "ITEM" }.into(),
                donor_pkg: donor.into(),
                target_pkg: target.into(),
                ..Default::default()
            };
            app.is_busy = false;
            app.apply_preset(LoadoutPreset {
                name: "Missing prior season item".into(),
                item_swaps: vec![record],
                ..Default::default()
            }, true);
            let result = operation_result(&app);
            assert!(!result.0 && result.1.contains(missing) && result.1.contains(role), "{}", result.1);
            assert!(result.2.is_empty() && !result.3);
            assert_eq!(fs::read(&live).unwrap(), b"active swap");
            assert_eq!(fs::read(&bak).unwrap(), b"Original package contents");
            assert_eq!(fs::read(vault_backup_path(&live)).unwrap(), b"Original package contents");
        }
    }

    #[test]
    fn replay_search_preserves_the_selected_match_and_folds_unicode() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = test_hub().join("ReplaySearch");
        let mut app = make_test_gui(&root);
        app.replays_cache = ["Warmup", "\u{c9}lite One", "\u{c9}lite Two"].iter().enumerate()
            .map(|(i, name)| ReplaySummary {
                path: root.join(format!("{i}.replay")), replay_name: name.to_string(),
                filename: format!("{i}.replay"), platform: "Epic".into(), size_bytes: 0, header_digest: String::new(),
                modified_epoch: 0, map_name: String::new(), friendly_map: String::new(),
                date_str: String::new(), match_type: String::new(), team0_score: 0,
                team1_score: 0, team_size: 1, total_seconds: 0.0, record_fps: 30.0,
                player_name: String::new(), goals: vec![], crc_valid: true,
            }).collect();
        app.replays_rename_path = Some(app.replays_cache[1].path.clone());
        app.replays_selected_idx = 1;
        app.replays_search = "\u{c9}LI".into();
        assert_eq!(app.sync_replay_selection(), [1, 2]);
        assert_eq!(app.replays_selected_idx, 0);
        app.replays_search.clear();
        assert_eq!(app.sync_replay_selection(), [0, 1, 2]);
        assert_eq!(app.replays_selected_idx, 1);
    }

    #[test]
    fn favorites_keep_both_selected_items_when_order_changes() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = test_hub().join("Favorites/TAGame/CookedPCConsole");
        fs::create_dir_all(&dir).unwrap();
        let mut app = make_test_gui(&dir);
        app.active_slot_idx = 0;
        app.want_search = "body_".into();
        app.sync_cosmetic_caches();
        app.selected_want_idx = 2;
        app.selected_have_idx = 1;
        let selection = |app: &RLSwapperGui| (
            app.cached_want_idxs[app.selected_want_idx],
            app.cached_have_idxs[app.selected_have_idx],
        );
        let before = selection(&app);
        let pin = app.items_by_slot["Body"][app.cached_want_idxs[5]].clone();
        for _ in 0..2 {
            app.toggle_favorite_pkg(&pin.asset_package, &pin.product);
            assert_eq!(selection(&app), before);
        }
    }

    #[test]
    fn changing_install_refreshes_both_cosmetic_pickers() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let a = test_hub().join("CatalogA/TAGame/CookedPCConsole");
        let b = test_hub().join("CatalogB/TAGame/CookedPCConsole");
        for (dir, name) in [(&a, "BODY_OCTANE_SF.upk"), (&b, "body_grain_SF.upk")] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(name), b"fixture").unwrap();
        }
        let mut app = make_test_gui(&a);
        app.switch_cosmetic_slot(0);
        app.have_search = "fennec".into();
        for (dir, product) in [(&a, "Octane"), (&b, "Fennec"), (&a, "Octane")] {
            app.apply_cooked_dir(dir.clone());
            assert_eq!(app.items_by_slot["Body"].len(), 1);
            assert_eq!(app.items_by_slot["Body"][0].product, product);
            assert_eq!(app.cached_want_idxs, [0]);
            assert_eq!(app.have_search, "fennec");
            if product == "Fennec" {
                assert_eq!(app.cached_have_idxs, [0]);
            } else {
                assert!(app.cached_have_idxs.is_empty());
            }
        }
    }

    #[test]
    fn reset_keeps_other_installations_and_replaced_workshop_textures() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let a = test_hub().join("A/TAGame/CookedPCConsole");
        let b = test_hub().join("B/TAGame/CookedPCConsole");
        for dir in [&a, &b] { fs::create_dir_all(dir).unwrap(); }
        let name = "PracticeTextures.tfc";
        fs::write(a.join(name), b"Added by Workshop").unwrap();
        fs::write(b.join(name), b"Independent version").unwrap();
        let mut app = make_test_gui(&a);
        app.state.cooked_dir = app.cooked_dir.clone();
        app.state.track_extra(&app.cooked_dir, name.into());
        app.apply_cooked_dir(b.clone());
        app.reset_all_swaps();
        assert!(operation_result(&app).0);
        assert_eq!(fs::read(b.join(name)).unwrap(), b"Independent version");
        assert!(a.join(name).exists());
        app.is_busy = false;
        app.apply_cooked_dir(a.clone());
        assert_eq!(app.state.installed_workshop_extras, [name]);
        fs::write(a.join(name), b"Manually replaced").unwrap();
        app.reset_all_swaps();
        assert!(!operation_result(&app).0);
        assert_eq!(fs::read(a.join(name)).unwrap(), b"Manually replaced");

        // Older versions saved names alone. They must not block all future resets.
        app.is_busy = false;
        app.state.extra_hashes.clear();
        app.reset_all_swaps();
        let result = operation_result(&app);
        assert!(result.0 && result.1.contains("without checksums"), "{}", result.1);
        assert_eq!(fs::read(a.join(name)).unwrap(), b"Manually replaced");
    }

    #[test]
    fn missing_sources_and_failed_clean_apply_do_not_clear_state() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cooked = test_hub().join("Failures/TAGame/CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();
        let file = cooked.join("Coalesced_INT.bin");
        fs::write(&file, b"Original local fixture").unwrap();
        let bak = rl_swapper::upk_engine::commit_swapped_bytes(&file, b"changed").unwrap();
        let vault = vault_backup_path(&file);
        let mut app = make_test_gui(&cooked);
        app.apply_preset(LoadoutPreset {
            name: "Rings".into(), workshop_map_id: Some("missing_map_1234".into()), ..Default::default()
        }, true);
        let result = operation_result(&app);
        assert!(!result.0 && result.1.contains("missing_map_1234"));
        assert_eq!(fs::read(&file).unwrap(), b"changed");
        let extra = "Demo.tfc";
        fs::write(cooked.join(extra), b"workshop").unwrap();
        app.state.track_extra(&app.cooked_dir, extra.into());
        fs::write(cooked.join(extra), b"replaced").unwrap();
        app.is_busy = false;
        app.apply_preset(LoadoutPreset { name: "Demo".into(), ..Default::default() }, true);
        let result = operation_result(&app);
        assert!(!result.0 && result.1.contains(extra) && result.2.is_empty());
        assert_eq!(fs::read(&file).unwrap(), b"changed");
        app.state.installed_workshop_extras.clear();
        fs::write(&bak, b"corrupt").unwrap();
        fs::write(&vault, b"corrupt").unwrap();
        app.is_busy = false;
        app.apply_preset(LoadoutPreset { name: "Demo".into(), ..Default::default() }, true);
        let result = operation_result(&app);
        assert!(!result.0 && result.2.is_empty() && !result.3);
        fs::remove_file(bak).unwrap();
        fs::remove_file(vault).unwrap();
        app.is_busy = false;
        app.record_swap(ActiveSwapRecord {target_pkg: "Coalesced_INT.bin".into(), ..Default::default()});
        app.reset_all_swaps();
        let result = operation_result(&app);
        assert!(!result.0 && result.2.is_empty() && !result.3);
        assert_eq!(fs::read(&file).unwrap(), b"changed");
    }

    #[test]
    fn undo_repeated_swaps_restores_each_revision_before_vanilla() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = test_hub().join("UndoTest/TAGame/CookedPCConsole");
        fs::create_dir_all(&dir).unwrap();
        let target = "Coalesced_DEU.bin";
        let live = dir.join(target);
        let original = "original untouched file";
        fs::write(&live, original).unwrap();
        let mut app = make_test_gui(&dir);
        for content in ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"] {
            rl_swapper::upk_engine::commit_swapped_bytes(&live, content.as_bytes()).unwrap();
            app.record_swap(ActiveSwapRecord {
                target_pkg: target.into(), kind: "TEXT".into(), target_desc: content.into(), ..Default::default()
            });
        }
        app.state = serde_json::from_slice(&fs::read(state_file_path()).unwrap()).unwrap();
        assert_eq!(app.state.revisions[&target.to_lowercase()].len(), 8);
        app.color_profile_cache.insert(target.to_lowercase(), ItemColorProfile::default());
        for previous in ["ten", "nine", "eight", "seven", "six", "five", "four", "three", original] {
            app.undo_last_swap();
            assert!(!app.status_is_error, "{}", app.status_text);
            assert!(!app.color_profile_cache.contains_key(&target.to_lowercase()));
            assert_eq!(fs::read_to_string(&live).unwrap(), previous);
            assert_eq!(fs::read_to_string(vault_backup_path(&live)).unwrap(), original);
        }
        assert!(app.state.swap_history.is_empty());
    }

    #[test]
    fn audio_and_unicode_preset_collisions_preserve_both_versions() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        test_hub();
        let dir = get_custom_items_dir("Audio");
        fs::write(dir.join("song.wav"), b"first").unwrap();
        fs::write(dir.join("song_1.wav"), b"existing").unwrap();
        let p = store_audio_clip("song", "wav", b"second").unwrap();
        assert_eq!(store_audio_clip("song", "wav", b"second").unwrap(), p);
        assert_eq!(fs::read(p).unwrap(), b"second");
        assert_eq!(fs::read(dir.join("song.wav")).unwrap(), b"first");
        assert_eq!(fs::read(dir.join("song_1.wav")).unwrap(), b"existing");
        let names = ["\u{4e09}", "\u{56db}", "abc?", "abc!", "abc"];
        for name in names {
            save_preset_to_folder(&LoadoutPreset { name: name.into(), ..Default::default() }).unwrap();
        }
        for name in names {
            assert_eq!(load_preset_from_folder(&preset_folder_for_name(name)).unwrap().name, name);
        }
    }

    #[test]
    fn oled_text_tokens_meet_wcag_aa_contrast() {
        fn rel_lum(c: Color32) -> f64 {
            let chan = |v: u8| {
                let s = (v as f64) / 255.0;
                if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
        }
        fn contrast(fg: Color32, bg: Color32) -> f64 {
            let (l1, l2) = (rel_lum(fg), rel_lum(bg));
            let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
            (hi + 0.05) / (lo + 0.05)
        }
        assert!(contrast(TEXT_MUTED, BG_CANVAS) >= 4.5, "TEXT_MUTED on BG_CANVAS failed WCAG AA");
        assert!(contrast(TEXT_MUTED, BG_CARD) >= 4.5, "TEXT_MUTED on BG_CARD failed WCAG AA");
        assert!(contrast(TEXT_SECONDARY, BG_CARD) >= 7.0, "TEXT_SECONDARY on BG_CARD below 7:1");
        assert!(contrast(TEXT_PRIMARY, BG_CANVAS) >= 15.0, "TEXT_PRIMARY on BG_CANVAS below 15:1");
    }

    #[test]
    fn minimal_switch_keeps_checkbox_left_of_label_inside_rtl_toolbar() {
        let ctx = egui::Context::default();
        configure_minimal_black_style(&ctx);
        let mut checked = false;
        let mut box_center_x = 0.0_f32;
        let mut label_center_x = 0.0_f32;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                    let before = rui.cursor();
                    let _ = minimal_switch(rui, &mut checked, "Swapped Only");
                    // Inspect rendered shapes to confirm switch box sits strictly left of label text
                    let _ = before;
                });
            });
        });
        // Run inside horizontal -> RTL -> scope (matching Workshop/Cosmetics toolbars)
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|hui| {
                    hui.with_layout(Layout::right_to_left(Align::Center), |rui| {
                        rui.scope(|sui| {
                            let _ = minimal_switch(sui, &mut checked, "Swapped Only");
                        });
                    });
                });
            });
        });
        for cs in &out.shapes {
            match &cs.shape {
                egui::epaint::Shape::Rect(r) if (r.rect.width() - 14.0).abs() < 0.5 && (r.rect.height() - 14.0).abs() < 0.5 => {
                    box_center_x = r.rect.center().x;
                }
                egui::epaint::Shape::Text(t) if t.galley.text() == "Swapped Only" => {
                    label_center_x = t.pos.x + t.galley.size().x * 0.5;
                }
                _ => {}
            }
        }
        assert!(box_center_x > 0.0 && label_center_x > 0.0, "Expected switch rect and label shapes");
        assert!(
            box_center_x < label_center_x,
            "Switch checkbox ({box_center_x}) must remain LEFT of label ({label_center_x}) even inside RTL toolbar"
        );

        // Also ensure minimal_switch inside a tall vertical column stays compact (<= 30px)
        let mut row_h = 0.0_f32;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical(|vui| {
                    let y0 = vui.cursor().top();
                    let _ = minimal_switch(vui, &mut checked, "Low Input Lag");
                    row_h = vui.cursor().top() - y0;
                });
            });
        });
        assert!(row_h > 14.0 && row_h <= 34.0, "Vertical minimal_switch stretched abnormally: {row_h}px");
    }

    #[test]
    fn confirm_danger_button_requires_two_clicks_and_supports_cancel() {
        let ctx = egui::Context::default();
        configure_minimal_black_style(&ctx);

        let find_text_center = |shapes: &[egui::epaint::ClippedShape], needle: &str| -> Option<egui::Pos2> {
            shapes.iter().find_map(|cs| {
                if let egui::epaint::Shape::Text(t) = &cs.shape {
                    if t.galley.text() == needle {
                        return Some(t.pos + t.galley.size() * 0.5);
                    }
                }
                None
            })
        };

        // Frame 1: locate initial "Delete" button center
        let out1 = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let confirmed = confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None);
                assert!(!confirmed);
            });
        });
        let delete_pos = find_text_center(&out1.shapes, "Delete").expect("Initial Delete button must render");

        // Click "Delete" -> arms confirmation without firing
        let mut fired_on_first = false;
        for pressed in [true, false] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(delete_pos));
            input.events.push(egui::Event::PointerButton {
                pos: delete_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None) {
                        fired_on_first = true;
                    }
                });
            });
        }
        assert!(!fired_on_first, "Destructive action must NOT fire on first click");

        // Next frame renders "Confirm Delete" and "Cancel"
        let out_armed = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None));
            });
        });
        let cancel_pos = find_text_center(&out_armed.shapes, "Cancel").expect("Cancel button must appear when armed");
        assert!(find_text_center(&out_armed.shapes, "Confirm Delete").is_some(), "Confirm Delete must appear when armed");

        // Click "Cancel" -> disarms without firing
        for pressed in [true, false] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(cancel_pos));
            input.events.push(egui::Event::PointerButton {
                pos: cancel_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None));
                });
            });
        }
        let out_disarmed = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None));
            });
        });
        let delete_pos2 = find_text_center(&out_disarmed.shapes, "Delete").expect("Delete must reappear after Cancel");

        // Arm again, then click "Confirm Delete" -> fires action!
        for pressed in [true, false] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(delete_pos2));
            input.events.push(egui::Event::PointerButton {
                pos: delete_pos2,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None));
                });
            });
        }
        let out_armed2 = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None));
            });
        });
        let confirm_pos = find_text_center(&out_armed2.shapes, "Confirm Delete").expect("Confirm Delete must appear");

        let mut fired_on_second = false;
        for pressed in [true, false] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(confirm_pos));
            input.events.push(egui::Event::PointerButton {
                pos: confirm_pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if confirm_danger_button(ui, "test_del", true, "Delete", "Confirm Delete", CTRL_H, None) {
                        fired_on_second = true;
                    }
                });
            });
        }
        assert!(fired_on_second, "Confirm Delete click must execute the destructive action");
    }

    #[test]
    fn oled_style_locks_dark_theme_zero_rounding_and_wide_scrollbar() {
        let ctx = egui::Context::default();
        configure_minimal_black_style(&ctx);
        for th in [egui::Theme::Dark, egui::Theme::Light] {
            let st = ctx.style_of(th);
            assert_eq!(st.visuals.panel_fill, Color32::BLACK);
            assert_eq!(st.visuals.window_rounding, Rounding::ZERO);
            assert!(st.spacing.scroll.bar_width >= 6.0);
        }
    }

    #[test]
    fn diacritic_folding_search_matches_accented_items_without_breaking_ascii() {
        assert!(contains_case_insensitive_low("Jäger 619", "jager"));
        assert!(contains_case_insensitive_low("Jäger 619", "jäger"));
        assert!(contains_case_insensitive_low("Lamborghini Huracán STO", "huracan"));
        assert!(contains_case_insensitive_low("Octane: Türkiye", "turkiye"));
        assert!(contains_case_insensitive_low("Octane: Côte d'Ivoire", "cote"));
        assert!(contains_case_insensitive_low("Arsène", "arsene"));
        assert!(contains_case_insensitive_low("Pelé", "pele"));
        assert!(contains_case_insensitive_low("ÆON:MODE", "aeon"));
        assert!(contains_case_insensitive_low("Dev Boost", "dev boost"));
        assert!(!contains_case_insensitive_low("Jäger 619", "fennec"));

        let catalog = load_catalog_items(None);
        let boosts: Vec<CatalogItem> = catalog
            .into_iter()
            .filter(|it| it.slot == "Rocket Boost")
            .collect();
        let alpha_hits = filter_cosmetic_indices(
            &boosts,
            "alpha",
            None,
            false,
            &HashMap::new(),
            Path::new("."),
        );
        assert!(
            alpha_hits.iter().any(|&i| boosts[i].id == 12968 && boosts[i].product == "Dev Boost"),
            "Searching 'alpha' must match Dev Boost via asset_path/asset_package"
        );
    }
}
