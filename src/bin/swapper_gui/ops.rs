//! Non-rendering `RLSwapperGui` operations: cache syncing, background worker polling, restores, presets & drag-drop.

use crate::*;

/// Validate the same target set that the writer will consume. This is also
/// called by standalone reset, where no preset review has run.
fn check_restore_target(cooked: &Path, name: &str) -> Result<(), String> {
    let lower = name.to_ascii_lowercase();
    let settings = match lower.as_str() {
        "tainput.ini" => Some(ta_input_ini_path().map(|p| (ta_input_bak_path(&p), p))),
        "tasystemsettings.ini" => Some(ta_system_settings_path().map(|p| (ta_system_settings_bak_path(&p), p))),
        _ => None,
    };
    if let Some(paths) = settings {
        let (backup, ini) = paths.ok_or("Cannot locate the Rocket League Config folder.")?;
        return rl_swapper::ini_backup::validate_existing(&ini, &backup);
    }
    if !valid_restore_filename(name) {
        return Err(format!("Invalid restore target '{name}'"));
    }
    rl_swapper::upk_engine::check_restore_sources(&cooked.join(name))
}

fn valid_restore_filename(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':', '\0'])
        && Path::new(name).file_name().is_some_and(|s| s == name)
        && matches!(Path::new(name).extension().and_then(|s| s.to_str())
            .unwrap_or_default().to_ascii_lowercase().as_str(), "upk" | "bin" | "bnk" | "bmp" | "ini")
}

/// Only an absent backup is a stale entry. A bad path or unreadable backup
/// must leave the restore record in place for a retry.
fn restore_settings_backup(pkg: &str) -> Option<Result<String, String>> {
    let (backup, restore): (_, fn() -> Result<String, String>) = if pkg.eq_ignore_ascii_case("TAInput.ini") {
        (ta_input_ini_path().map(|p| ta_input_bak_path(&p)), restore_input_ini_backup)
    } else if pkg.eq_ignore_ascii_case("TASystemSettings.ini") {
        (ta_system_settings_path().map(|p| ta_system_settings_bak_path(&p)), restore_graphics_ini_backup)
    } else {
        return None;
    };
    let Some(path) = backup else {
        return Some(Err("Could not locate Rocket League Config folder.".into()));
    };
    Some(match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => restore(),
        Ok(_) => Err(format!("Expected a regular backup file at {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
            Ok(format!("Removed stale {pkg} entry (no backup on disk)")),
        Err(e) => Err(format!("Cannot inspect {} · {e}", path.display())),
    })
}

pub(crate) fn coalesced_int_signature(cooked_dir: &Path) -> Option<(u64, std::time::SystemTime)> {
    let meta = fs::metadata(cooked_dir.join("Coalesced_INT.bin")).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

impl RLSwapperGui {
    /// Reloads installed packages and live `Products.int` display names without resetting unrelated
    /// studio state or clearing GPU icon caches.
    pub(crate) fn reload_installed_catalog(&mut self) {
        let folder = PathBuf::from(&self.cooked_dir);
        let was_open = self.catalog_report.open;
        let catalog = catalog::InstalledCatalog::load(&folder);
        self.items_by_slot = catalog.items_by_slot;
        self.catalog_report = catalog.catalog_report;
        self.catalog_report.open = was_open;
        self.coalesced_int_sig = coalesced_int_signature(&folder);
        self.avatar_borders = catalog.avatar_borders;
        self.player_banners = catalog.player_banners;
        self.cache_slot_key.0.clear();
        self.cache_have_key.0.clear();
        self.cache_decal_key = None;
        self.cache_pfp_q = None;
        self.cache_banner_q = None;
        self.flag_search_cache_key = None;
        self.audio_donor_cache_key = (usize::MAX, String::new(), 0, 0);
        self.audio_target_cache_key = (usize::MAX, String::new(), 0, 0);
        self.sync_cosmetic_caches();
    }
    /// Recomputes `cached_want_idxs` & `cached_have_idxs` for the active slot/filters and clamps selections.
    pub(crate) fn sync_cosmetic_caches(&mut self) {
        let slot = self.current_slot();
        let is_body_slot = slot == "Body";
        let hb_filter = if is_body_slot { self.body_hitbox_filter } else { None };
        let cooked_p = Path::new(&self.cooked_dir);

        let want_key = (slot.to_string(), hb_filter, self.want_search.to_lowercase());
        if self.cache_slot_key != want_key {
            let empty_map = HashMap::new();
            let mut idxs = self
                .items_by_slot
                .get(slot)
                .map(|list| {
                    let mut v = filter_cosmetic_indices(list, &want_key.2, hb_filter, false, &empty_map, cooked_p);
                    sort_cosmetic_indices_with_favorites(&mut v, list, &self.state.favorite_pkgs);
                    v
                })
                .unwrap_or_default();
            idxs.shrink_to_fit();
            self.cached_want_idxs = idxs;
            self.cache_slot_key = want_key;
        }

        let have_key = (
            slot.to_string(),
            hb_filter,
            self.have_search.to_lowercase(),
            self.cosmetic_swapped_only,
            self.swaps_revision,
        );
        if self.cache_have_key != have_key {
            let favs = &self.state.favorite_pkgs;
            let active = &self.state.active_swaps;
            let bak_set = &self.health_bak_set;
            let mut idxs = self
                .items_by_slot
                .get(slot)
                .map(|list| {
                    let mut v: Vec<usize> = list
                        .iter()
                        .enumerate()
                        .filter(|(_, it)| {
                            let q_ok = have_key.2.is_empty()
                                || contains_case_insensitive_low(&it.product, &have_key.2)
                                || contains_case_insensitive_low(&it.asset_package, &have_key.2)
                                || contains_case_insensitive_low(&it.asset_path, &have_key.2);
                            let hb_ok = hb_filter.map_or(true, |hb| {
                                body_hitbox_for_item(&it.product, &it.asset_package) == hb
                            });
                            let sw_ok = !have_key.3
                                || is_pkg_swapped_cached(&it.asset_package, active, bak_set);
                            q_ok && hb_ok && sw_ok
                        })
                        .map(|(i, _)| i)
                        .collect();
                    sort_cosmetic_indices_with_favorites(&mut v, list, favs);
                    v
                })
                .unwrap_or_default();
            idxs.shrink_to_fit();
            self.cached_have_idxs = idxs;
            self.cache_have_key = have_key;
        }

        if self.selected_want_idx >= self.cached_want_idxs.len() {
            self.selected_want_idx = 0;
        }
        if self.selected_have_idx >= self.cached_have_idxs.len() {
            self.selected_have_idx = 0;
        }
    }

    /// Switches the active Cosmetics slot, clears search queries, and immediately resyncs index caches.
    pub(crate) fn switch_cosmetic_slot(&mut self, next_slot: usize) {
        self.active_slot_idx = next_slot.min(ORDERED_SLOTS.len() - 1);
        self.state.last_slot_idx = self.active_slot_idx;
        self.selected_want_idx = 0;
        self.selected_have_idx = 0;
        self.second_paint_enabled = false;
        self.second_channel_idx = 0;
        self.paint_glow_scale = 1.0;
        self.want_search.clear();
        self.have_search.clear();
        self.sync_cosmetic_caches();
        self.save_state();
    }

    /// Resets selected Paint back to Default and clears Cosmetic search bars after each swap.
    pub(crate) fn reset_cosmetic_after_swap(&mut self, swapped: &[(String, String)]) {
        self.selected_paint_idx = None;
        self.use_custom_hex = false;
        self.strip_owned_paint = false;
        self.second_paint_enabled = false;
        self.second_channel_idx = 0;
        self.paint_glow_scale = 1.0;
        self.want_search.clear();
        self.have_search.clear();
        self.sync_cosmetic_caches();
        if let Some((last_donor_pkg, last_target_pkg)) = swapped.last() {
            let slot = self.current_slot();
            if let Some(list) = self.items_by_slot.get(slot) {
                if let Some(w_pos) = self.cached_want_idxs.iter().position(|&raw_i| {
                    list.get(raw_i)
                        .map_or(false, |it| it.asset_package.eq_ignore_ascii_case(last_donor_pkg))
                }) {
                    self.selected_want_idx = w_pos;
                }
                if let Some(h_pos) = self.cached_have_idxs.iter().position(|&raw_i| {
                    list.get(raw_i)
                        .map_or(false, |it| it.asset_package.eq_ignore_ascii_case(last_target_pkg))
                }) {
                    self.selected_have_idx = h_pos;
                }
            }
        }
    }

    pub(crate) fn save_presets(&self) {
        // Until migration finishes the old file may hold the only readable
        // copy of a missing preset. Never replace it with a partial scan.
        if !get_presets_dir().join(".migrated_v4").is_file() { return; }
        if let Ok(json) = serde_json::to_string_pretty(&self.presets) {
            let _ = atomic_write_bytes(&presets_file_path(), json.as_bytes());
        }
        // Folder removal belongs only to an explicit delete action. A partial
        // directory scan or a failed JSON read must never imply deletion.
    }

    pub(crate) fn toggle_favorite_pkg(&mut self, pkg_name: &str, item_label: &str) {
        let key = pkg_name.to_lowercase();
        let added = if self.state.favorite_pkgs.contains(&key) {
            self.state.favorite_pkgs.remove(&key);
            false
        } else {
            self.state.favorite_pkgs.insert(key);
            true
        };
        // The two pickers can have different filters. Preserve the actual rows, not their ranks.
        let want = self.cached_want_idxs.get(self.selected_want_idx).copied();
        let have = self.cached_have_idxs.get(self.selected_have_idx).copied();
        self.cache_slot_key.0.clear();
        self.cache_have_key.0.clear();
        self.sync_cosmetic_caches();
        self.selected_want_idx = want.and_then(|id| self.cached_want_idxs.iter().position(|&i| i == id)).unwrap_or(0);
        self.selected_have_idx = have.and_then(|id| self.cached_have_idxs.iter().position(|&i| i == id)).unwrap_or(0);
        self.save_state();
        self.status_is_error = false;
        self.status_text = if added {
            format!("Pinned '{}' to top of list", item_label)
        } else {
            format!("Unpinned '{}'", item_label)
        };
    }

    pub(crate) fn refresh_health_report(&mut self) {
        self.health_scan_gen = self.health_scan_gen.wrapping_add(1);
        let gen = self.health_scan_gen;
        let cdir = PathBuf::from(&self.cooked_dir);
        self.spawn_background(BackgroundJob::Health(gen), move |tx| {
            let _ = tx.send(WorkerEvent::HealthReady {
                gen,
                report: inspect_cooked_health(&cdir),
            });
        });
    }

    pub(crate) fn invalidate_caches(&mut self) {
        self.cache_slot_key.0.clear();
        self.cache_have_key.0.clear();
        self.cache_decal_key = None;
        self.cache_pfp_q = None;
        self.cache_banner_q = None;
        self.cache_ws_key.4 = usize::MAX;
        self.decal_initialized = false;
        self.decal_preview_dirty = true;
        self.pfp_preview_dirty = true;
        self.banner_initialized = false;
        self.banner_preview_dirty = true;
        self.ball_initialized = false;
        self.ball_orb_dirty = true;
        self.gpu_icons.clear();
        self.gpu_icon_order.clear();
        self.pending_icons.clear();
        self.pending_icon_uploads.clear();
        self.cooked_dir_gen = self.cooked_dir_gen.wrapping_add(1);
        self.color_profile_cache.clear();
        self.pending_color_profiles.clear();
        self.pfp_preview_pkg = None;
        self.coalesced_archive = None;
        self.coalesced_langs.clear();
        self.coalesced_dirty = false;
        self.coalesced_load_attempted = false;
        self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
        self.gfx_diff_cache_dirty = true;
        self.flag_search_cache_key = None;
        self.saved_custom_audio_at = None;
        self.custom_audio_load_gen = self.custom_audio_load_gen.wrapping_add(1);
        self.saved_flags_at = None;
        self.saved_loads_at = None;
        self.saved_decals_at = None;
        self.saved_pfps_at = None;
        self.saved_banners_at = None;
        self.saved_balls_at = None;
        self.saved_skies_at = None;
        self.replays_dirty = true;
        self.workshop_cached_tex_count = count_cached_workshop_textures();
        self.audio_pkg_bnk_cache.clear();
        self.audio_pkg_resolving.clear();
        self.audio_item_bnk_map.clear();
        self.audio_bnk_cache.clear();
        self.audio_bnk_cache_key = (String::new(), 0);
        self.audio_bnk_scanning = false;
        self.audio_bnk_scan_gen = self.audio_bnk_scan_gen.wrapping_add(1);
        self.gameplay_sfx_cache.clear();
        self.gameplay_sfx_cache_key = (String::new(), 0);
        self.gameplay_sfx_scanning = false;
        self.gameplay_sfx_scan_gen = self.gameplay_sfx_scan_gen.wrapping_add(1);
        self.audio_cached_donors.clear();
        self.audio_cached_targets.clear();
        self.audio_donor_cache_key = (usize::MAX, String::new(), 0, 0);
        self.audio_target_cache_key = (usize::MAX, String::new(), 0, 0);
        self.decal_failed_meshes.clear();
        self.workshop_missing_deps.clear();
        self.stop_audio_preview();
    }

    /// A launcher root, TAGame folder or direct package folder may be picked.
    /// Keep a custom package directory when it already contains game packages.
    fn resolve_game_folder(folder: &Path) -> Option<PathBuf> {
        for path in [folder.join("TAGame/CookedPCConsole"), folder.join("CookedPCConsole")] {
            if path.is_dir() { return Some(path); }
        }
        let named_cooked = folder.file_name().is_some_and(|s| s.eq_ignore_ascii_case("CookedPCConsole"));
        let mut entries = fs::read_dir(folder).ok()?;
        if named_cooked || entries.any(|e| e.is_ok_and(|f| f.path().extension().is_some_and(|s|
            s.eq_ignore_ascii_case("upk") || s.eq_ignore_ascii_case("bnk")) && f.path().is_file()))
        {
            return Some(folder.to_path_buf());
        }
        None
    }

    /// The INIs are shared by all installations. Refresh file flags even if a
    /// launcher removed the live file, without discarding in-progress UI edits.
    pub(crate) fn refresh_config_status(&mut self, reload_editor: bool) {
        let input = ta_input_ini_path();
        self.inp_config_dir_cache = input.as_deref().and_then(Path::parent).map(Path::to_owned);
        self.inp_ini_exists = input.as_ref().is_some_and(|p| p.is_file());
        self.inp_has_backup = input.as_ref().is_some_and(|p| ta_input_bak_path(p).is_file());
        self.inp_ini_readonly_now = false;
        match read_current_input_settings() {
            Some((cfg, ro, _)) => {
                self.inp_ini_readonly_now = ro;
                if reload_editor { self.inp_cfg = cfg; }
            }
            None if reload_editor => self.inp_cfg = InputIniSettings::default(),
            None => (),
        }
        let graphics = ta_system_settings_path();
        self.gfx_ini_path_cache = graphics.as_ref().map(|p| p.display().to_string());
        self.gfx_has_backup = graphics.as_ref().is_some_and(|p| ta_system_settings_bak_path(p).is_file());
        self.gfx_ini_dark_now = false;
        self.gfx_inferred_preset = None;
        self.gfx_ini_readonly_now = false;
        self.gfx_diff_cache_dirty = true;
        match read_current_graphics_settings() {
            Some((cfg, ro, _)) => {
                self.gfx_ini_dark_now = cfg.dark_lighting;
                self.gfx_inferred_preset = infer_graphics_preset_badge(&cfg).map(str::to_owned);
                self.gfx_ini_readonly_now = ro;
                if reload_editor {
                    if let Some(id) = infer_graphics_preset_id(&cfg) { self.gfx_selected_preset = id; }
                    self.gfx_cfg = cfg;
                }
            }
            None if reload_editor => self.gfx_cfg = GraphicsIniSettings::default(),
            None => (),
        }
        // Malformed or missing tracked backups need attention. Only forget a
        // stale record when neither the backup nor a verification record exists.
        for (key, backup) in [
            ("tainput.ini", input.as_deref().map(ta_input_bak_path)),
            ("tasystemsettings.ini", graphics.as_deref().map(ta_system_settings_bak_path)),
        ] {
            let Some(backup) = backup else { continue; };
            if backup.try_exists().unwrap_or(true)
                || rl_swapper::ini_backup::receipt_path(&backup).try_exists().unwrap_or(true) { continue; }
            if key == "tasystemsettings.ini" { self.state.active_graphics_preset = None; }
            if self.state.active_swaps.remove(key).is_some() {
                self.state.swap_history.retain(|entry| entry != key);
                self.state.forget_revision(key);
                self.state.invalidate_shared_config(key);
                self.state.active_preset_name = None;
                self.bump_swaps_revision();
            }
        }
    }

    pub(crate) fn apply_cooked_dir(&mut self, folder: PathBuf) {
        if self.is_busy || self.rl_restarting || self.guard_text_draft(None) { return; }
        let Some(folder) = Self::resolve_game_folder(&folder) else {
            self.status_text = "Choose Rocket League, TAGame or its CookedPCConsole folder. Kept the previous folder.".into();
            self.status_is_error = true;
            return;
        };
        self.cooked_dir = folder.to_string_lossy().to_string();
        self.state.select_install(self.cooked_dir.clone());
        self.health_report = None;
        self.health_bak_set.clear();
        self.bump_swaps_revision();
        self.cooked_dir_exists = folder.is_dir();
        self.rl_platform = infer_platform_from_cooked_dir(&folder);
        self.icon_mgr.index_cooked_dir(&folder);
        let catalog = catalog::InstalledCatalog::load(&folder);
        self.items_by_slot = catalog.items_by_slot;
        self.catalog_report = catalog.catalog_report;
        self.coalesced_int_sig = coalesced_int_signature(&folder);
        self.avatar_borders = catalog.avatar_borders;
        self.player_banners = catalog.player_banners;
        self.cached_want_idxs.clear();
        self.cached_have_idxs.clear();
        self.selected_want_idx = 0;
        self.selected_have_idx = 0;
        self.last_want_pkg.clear();
        self.second_channel_idx = 0;
        self.loading_targets = list_loading_screen_targets(&folder);
        self.sky_arenas = list_sky_arenas(&folder);
        self.decal_meshes.clear();
        self.decal_failed_meshes.clear();
        self.refresh_config_status(true);
        // Refresh RocketLeague.exe fingerprint for the newly selected folder so switching Epic <-> Steam
        // never triggers a false-positive patch wipe on next launch.
        if let Some(rl_exe) = folder
            .parent()
            .and_then(|p| p.parent())
            .map(|r| r.join("Binaries").join("Win64").join("RocketLeague.exe"))
        {
            if let Ok(meta) = rl_exe.metadata() {
                self.state.rl_exe_size = meta.len();
                self.state.rl_exe_mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
            }
        }
        self.invalidate_caches();
        self.sync_cosmetic_caches();
        self.sync_studio_from_active(true);
        self.refresh_health_report();
        self.save_state();
        self.status_is_error = !folder.is_dir();
        self.status_text = format!("Game folder: {}", self.cooked_dir);
    }
}

pub(crate) fn collect_restore_targets(cooked: &Path, mut targets: Vec<String>) -> Result<Vec<String>, String> {
    targets.extend(rl_swapper::upk_engine::tracked_modifications(cooked)?);
    for entry in fs::read_dir(cooked).map_err(|e| format!("Cannot read {}: {e}", cooked.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if [".upk.bak", ".bnk.bak", ".bin.bak", ".bmp.bak"].iter().any(|ext| lower.ends_with(ext)) {
            targets.push(name[..name.len()-4].to_owned());
        }
    }
    if ta_input_ini_path().is_some_and(|p| ta_input_bak_path(&p).try_exists().unwrap_or(true)) {
        targets.push("TAInput.ini".into());
    }
    if ta_system_settings_path().is_some_and(|p| ta_system_settings_bak_path(&p).try_exists().unwrap_or(true)) {
        targets.push("TASystemSettings.ini".into());
    }
    targets.sort_by_cached_key(|s| s.to_ascii_lowercase());
    targets.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Ok(targets)
}

/// A filename alone is not evidence that the file belongs to this installation.
pub(crate) fn verified_workshop_extras(
    cooked: &Path, names: &[String], hashes: &HashMap<String, String>,
) -> Result<(Vec<PathBuf>, usize), String> {
    let mut verified = Vec::new();
    let mut legacy = 0;
    for name in names {
        let path = cooked.join(name);
        if path.parent() != Some(cooked) { return Err(format!("Invalid Workshop filename: {name}")); }
        if !path.try_exists().map_err(|e| e.to_string())? { continue; }
        // Old state files stored names alone. Preserve these files and retire
        // their tracking entries on success, without claiming their contents.
        let Some(expected) = hashes.get(&name.to_lowercase()) else {
            legacy += 1;
            continue;
        };
        if bak_path_for(&path).exists() || vault_backup_path(&path).exists()
            || *expected != sha256_file_meta(&path)?.0
        {
            return Err(format!("Preserved unverified Workshop file {name}"));
        }
        verified.push(path);
    }
    Ok((verified, legacy))
}

fn remove_workshop_extras(
    cooked: &Path, names: &[String], hashes: &HashMap<String, String>,
) -> Result<String, String> {
    let (verified, legacy) = verified_workshop_extras(cooked, names, hashes)?;
    for path in verified { remove_file_checked(&path)?; }
    Ok(if legacy == 0 { String::new() } else {
        format!(". Kept {legacy} older Workshop file(s) without checksums")
    })
}

/// Only clear redundant backups after the live bytes match the recorded original.
/// A different digest alone cannot distinguish a game update from a damaged file.
pub(crate) fn reconcile_stale_backups_before_reapply(cooked: &Path) -> Result<(usize, usize), String> {
    let vault = vault_dir_for_cooked(cooked);
    let mut names = HashSet::new();
    for dir in [cooked, vault.as_path()] {
        for entry in fs::read_dir(dir).map_err(|e| format!("Cannot inspect {}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let base = if dir == cooked {
                if !lower.ends_with(".bak") { continue; }
                &name[..name.len() - 4]
            } else {
                &name
            };
            if [".upk", ".bnk", ".bin"].iter().any(|ext| base.to_ascii_lowercase().ends_with(ext)) {
                names.insert(base.to_owned());
            }
        }
    }

    let mut preserved = 0;
    let mut redundant = Vec::new();
    for name in names {
        let live = cooked.join(&name);
        let bak = bak_path_for(&live);
        let vp = vault_backup_path(&live);
        if !live.try_exists().map_err(|e| format!("{name}: {e}"))? {
            preserved += 1;
            continue;
        }
        let rec = get_manifest_record(&live).unwrap_or_default();
        // A dormant vault copy must not block an unrelated loadout after a game update.
        if rec.modded_sha256.is_none() && !bak.try_exists().map_err(|e| e.to_string())? {
            continue;
        }
        let hash = sha256_file_meta(&live)?.0;
        if rec.pristine_sha256.as_ref() == Some(&hash) {
            if bak.try_exists().map_err(|e| format!("{name}: {e}"))? {
                if sha256_file_meta(&bak)?.0 != hash || sha256_file_meta(&vp)?.0 != hash {
                    return Err(format!("Backup mismatch for {name}. Run Backup Health before re-applying."));
                }
                redundant.push((live, bak));
            }
        } else if rec.modded_sha256.as_ref() == Some(&hash) {
            preserved += 1;
        } else {
            return Err(format!("Unrecognized game file {name}. Backups preserved. Verify game files and review backups before re-applying."));
        }
    }
    for (live, bak) in &redundant {
        try_clear_manifest_modded(live)?;
        remove_file_checked(bak)?;
    }
    Ok((preserved, redundant.len()))
}

impl RLSwapperGui {


    pub(crate) fn sync_studio_from_active(&mut self, clear_unsaved: bool) {
        self.sync_decal_editor(clear_unsaved);
        self.sync_pfp_editor(clear_unsaved);
        self.sync_banner_editor(clear_unsaved);
        self.sync_ball_editor(clear_unsaved);
        self.sync_hud_editor(clear_unsaved);
        self.sync_flag_editor(clear_unsaved);
        self.sync_loading_editor(clear_unsaved);
        self.sync_sky_editor(clear_unsaved);
    }

    fn sync_decal_editor(&mut self, clear_unsaved: bool) {
        if let Some(d) = self.state.active_studio.decal.clone() {
            let loaded_skin = d.skin_file.as_deref().and_then(load_studio_png_rgba);
            let base_im = d.diffuse_base_file.as_deref().and_then(load_studio_png_rgba);
            let mask_im = d.mask_file.as_deref().and_then(load_studio_png_rgba);
            if loaded_skin.is_some() || base_im.is_some() {
                if let Some(lbl) = detect_car_uv_label(&format!("{} {}", d.target_desc, d.target_pkg)) {
                    self.decal_car_label = lbl;
                }
                let seed_name = if d.name.trim().is_empty() { d.target_desc.clone() } else { d.name.clone() };
                let lib_dir = get_custom_items_dir("Decals").join(sanitize_folder_label(&seed_name));
                if !lib_dir.join("decal_meta.json").is_file() {
                    let seed_pack = AlphaConsoleDecalPack {
                        name: seed_name,
                        body_id: None,
                        skin_id: None,
                        diffuse_base_img: base_im.clone(),
                        skin_img: loaded_skin.clone(),
                        mask_img: mask_im.clone(),
                        chassis_diffuse_img: None,
                        source_label: "Active".into(),
                    };
                    save_custom_decal_to_library(&seed_pack, self.decal_car_label);
                }
                self.ac_decal_packs.clear();
                self.ac_decal_idx = 0;
                self.decal_diffuse_base_img = base_im.clone();
                self.decal_custom_img = loaded_skin.or(base_im);
                self.decal_mask_img = mask_im;
                self.decal_finish_override = d.finish_id.as_deref().map(DecalPaintFinish::from_id);
                self.decal_cover_glass = d.cover_glass;
                self.decal_custom_path = format!("{} (Active)", d.name);
                self.decal_target_search.clear();
                self.cache_decal_key = None;
                self.ensure_decal_target_cache();
                if let Some(decal_list) = self.items_by_slot.get("Decal") {
                    if let Some(pos) = self.cached_decal_idxs.iter().position(|&ri| {
                        decal_list
                            .get(ri)
                            .map_or(false, |it| it.asset_package.eq_ignore_ascii_case(&d.target_pkg))
                    }) {
                        self.decal_target_idx = pos;
                    }
                }
                self.decal_preview_dirty = true;
                self.decal_initialized = true;
            }
        } else if clear_unsaved {
            self.decal_initialized = false;
            self.ac_decal_packs.clear();
            self.ac_decal_idx = 0;
            self.decal_diffuse_base_img = None;
            self.decal_mask_img = None;
            self.decal_finish_override = None;
            self.decal_cover_glass = false;
            self.decal_custom_path = format!("{} UV", self.decal_car_label);
            self.decal_preview_dirty = true;
        }
    }

    fn sync_pfp_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref p) = self.state.active_studio.pfp {
            if let Some(im) = load_studio_png_rgba(&p.image_file) {
                let pfp_lib = get_custom_items_dir("PFP").join(format!("{}.png", sanitize_folder_label(&p.border_desc)));
                if !pfp_lib.is_file() {
                    let _ = save_custom_image_to_library("PFP", &p.border_desc, &im);
                }
                self.pfp_custom_img = Some(im);
                self.pfp_custom_path = format!("Active: {}", p.border_desc);
                self.pfp_search.clear();
                self.cache_pfp_q = None;
                if let Some(pos) = self
                    .avatar_borders
                    .iter()
                    .position(|(_, pkg)| pkg.eq_ignore_ascii_case(&p.border_pkg))
                {
                    self.pfp_border_idx = pos;
                }
                self.pfp_preview_dirty = true;
            }
        } else if clear_unsaved {
            self.pfp_custom_img = None;
            self.pfp_composited_img = None;
            self.pfp_custom_path.clear();
            self.pfp_source_path = None;
            self.pfp_preview_dirty = true;
        }
    }

    fn sync_banner_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref b) = self.state.active_studio.banner {
            if let Some(im) = load_studio_png_rgba(&b.image_file) {
                let ban_lib = get_custom_items_dir("Banners").join(format!("{}.png", sanitize_folder_label(&b.banner_desc)));
                if !ban_lib.is_file() {
                    let _ = save_custom_image_to_library("Banners", &b.banner_desc, &im);
                }
                self.banner_custom_img = Some(im);
                self.banner_player_name = b.player_name.clone();
                self.banner_bake_name = b.bake_name;
                self.banner_custom_path = format!("Active: {}", b.banner_desc);
                self.banner_search.clear();
                self.cache_banner_q = None;
                if let Some(pos) = self
                    .player_banners
                    .iter()
                    .position(|(_, pkg)| pkg.eq_ignore_ascii_case(&b.banner_pkg))
                {
                    self.banner_target_idx = pos;
                }
                self.banner_preview_dirty = true;
                self.banner_initialized = true;
            }
        } else if clear_unsaved {
            self.banner_initialized = false;
            self.banner_source_path = None;
            self.banner_preview_dirty = true;
        }
    }

    fn sync_ball_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref bl) = self.state.active_studio.ball {
            if let Some(diff) = load_studio_png_rgba(&bl.diffuse_file) {
                let norm = bl.normal_file.as_deref().and_then(load_studio_png_rgba);
                let mask = bl.mask_file.as_deref().and_then(load_studio_png_rgba);
                let ball_lib = get_custom_items_dir("Balls").join(sanitize_folder_label(&bl.name));
                if !ball_lib.join("diffuse.png").is_file() {
                    save_custom_ball_to_library(&AlphaConsoleBallPack {
                        name: bl.name.clone(),
                        group: String::new(),
                        diffuse_img: diff.clone(),
                        normal_img: norm.clone(),
                        mask_img: mask.clone(),
                        source_label: "Active".into(),
                    });
                }
                self.ac_ball_packs.clear();
                self.ac_ball_idx = 0;
                self.ball_custom_img = Some(diff);
                self.ball_normal_img = norm;
                self.ball_mask_img = mask;
                self.ball_include_mutators = bl.include_mutators;
                self.ball_custom_path = format!("{} (Active)", bl.name);
                self.ball_orb_dirty = true;
                self.ball_initialized = true;
            }
        } else if clear_unsaved {
            self.ball_initialized = false;
            self.ac_ball_packs.clear();
            self.ac_ball_idx = 0;
            self.ball_normal_img = None;
            self.ball_mask_img = None;
            self.ball_mask_tex = None;
            self.ball_custom_path = "Vanilla Match Ball".into();
            self.ball_orb_dirty = true;
        }
    }

    fn sync_hud_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref hud) = self.state.active_studio.hud {
            self.hud_cfg = hud.clone();
            self.hud_preview_dirty = true;
        } else if clear_unsaved {
            self.hud_cfg = HudStudioConfig::default();
            self.hud_preview_dirty = true;
        }
    }

    fn sync_flag_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref fl) = self.state.active_studio.flag {
            if let Some(im) = load_studio_png_rgba(&fl.image_file) {
                self.flag_custom_img = Some(im);
                self.flag_custom_label = fl.antenna_desc.clone();
                self.flag_source_path = None;
                self.flag_search.clear();
                self.flag_search_cache_key = None;
                if let Some(list) = self.items_by_slot.get("Antenna") {
                    if let Some(pos) = list.iter().position(|it| it.asset_package.eq_ignore_ascii_case(&fl.antenna_pkg)) {
                        self.flag_target_idx = pos;
                    }
                }
                self.flag_preview_dirty = true;
            }
        } else if clear_unsaved {
            self.flag_custom_img = None;
            self.flag_custom_label.clear();
            self.flag_source_path = None;
            self.flag_preview_dirty = true;
        }
    }

    fn sync_loading_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref ld) = self.state.active_studio.loading {
            if let Some(im) = load_studio_png_rgba(&ld.image_file) {
                self.loading_custom_img = Some(im);
                self.loading_custom_label = ld.target_desc.clone();
                self.loading_source_path = None;
                if let Some(pos) = self.loading_targets.iter().position(|(_, p)| p.eq_ignore_ascii_case(&ld.target_pkg)) {
                    self.loading_target_idx = pos;
                }
                self.loading_preview_dirty = true;
            }
        } else if clear_unsaved {
            self.loading_custom_img = None;
            self.loading_custom_label = "Neon Synth Sunset (Built-in)".into();
            self.loading_source_path = None;
            self.loading_preview_dirty = true;
        }
    }

    fn sync_sky_editor(&mut self, clear_unsaved: bool) {
        if let Some(ref sk) = self.state.active_studio.sky {
            self.sky_brightness = sk.brightness;
            self.sky_hide_clouds = sk.hide_clouds;
            self.sky_match_lighting = sk.match_lighting;
            self.sky_mapping_mode = sk.mapping_mode;
            if let Some(im) = load_studio_png_rgba(&sk.image_file) {
                self.sky_custom_img = Some(im);
                self.sky_label = sk.label.clone();
                self.sky_preview_dirty = true;
            }
        } else if clear_unsaved {
            self.sky_brightness = 1.0;
            self.sky_hide_clouds = true;
            self.sky_match_lighting = true;
            self.sky_mapping_mode = SkyMappingMode::Panorama360;
            self.sky_preview_dirty = true;
        }
    }

    pub(crate) fn open_image_cropper(
        &mut self,
        ctx: &egui::Context,
        target: CropTarget,
        source_path: Option<PathBuf>,
        raw_img: RgbaImage,
        filename: String,
    ) {
        let max_src = 8192u32;
        let source_img = if raw_img.width() > max_src || raw_img.height() > max_src {
            let (sw, sh) = (raw_img.width(), raw_img.height());
            let (nw, nh) = if sw >= sh {
                (max_src, (sh as u64 * max_src as u64 / sw as u64).max(1) as u32)
            } else {
                ((sw as u64 * max_src as u64 / sh as u64).max(1) as u32, max_src)
            };
            imageops::resize(&raw_img, nw, nh, FilterType::Lanczos3)
        } else {
            raw_img
        };

        let max_prev = 1024u32;
        let prev_img = if source_img.width() > max_prev || source_img.height() > max_prev {
            let (sw, sh) = (source_img.width(), source_img.height());
            let (nw, nh) = if sw >= sh {
                (max_prev, (sh as u64 * max_prev as u64 / sw as u64).max(1) as u32)
            } else {
                ((sw as u64 * max_prev as u64 / sh as u64).max(1) as u32, max_prev)
            };
            imageops::resize(&source_img, nw, nh, FilterType::Triangle)
        } else {
            source_img.clone()
        };
        let preview_tex = ctx.load_texture("crop_modal_source", rgba_to_egui_image(&prev_img), TextureOptions::LINEAR);
        self.crop_modal = Some(ImageCropModal {
            target,
            filename,
            source_path,
            source_img,
            preview_tex,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        });
    }

    pub(crate) fn apply_crop_result(
        &mut self,
        target: CropTarget,
        cropped: RgbaImage,
        filename: String,
        source_path: Option<PathBuf>,
    ) {
        match target {
            CropTarget::Pfp => {
                if save_custom_image_to_library("PFP", &filename, &cropped).is_none() {
                    self.status_is_error = true;
                    self.status_text = format!("Failed saving '{filename}' to Custom Items/PFP");
                    return;
                }
                self.pfp_custom_img = Some(cropped);
                self.pfp_custom_path = filename.clone();
                if source_path.is_some() {
                    self.pfp_source_path = source_path;
                }
                self.pfp_preview_dirty = true;
                self.banner_preview_dirty = true;
                self.saved_pfps_at = None;
                self.status_is_error = false;
                self.status_text = format!("Cut 1:1 avatar '{}' (saved to Custom Items/PFP)", filename);
            }
            CropTarget::Banner => {
                if save_custom_image_to_library("Banners", &filename, &cropped).is_none() {
                    self.status_is_error = true;
                    self.status_text = format!("Failed saving '{filename}' to Custom Items/Banners");
                    return;
                }
                self.banner_custom_img = Some(cropped);
                self.banner_custom_path = filename.clone();
                if source_path.is_some() {
                    self.banner_source_path = source_path;
                }
                self.banner_preview_dirty = true;
                self.saved_banners_at = None;
                self.status_is_error = false;
                self.status_text = format!("Cut 21:5 banner '{}' (saved to Custom Items/Banners)", filename);
            }
            CropTarget::Flag => {
                if save_custom_image_to_library("Flags", &filename, &cropped).is_none() {
                    self.status_is_error = true;
                    self.status_text = format!("Failed saving '{filename}' to Custom Items/Flags");
                    return;
                }
                self.flag_custom_img = Some(cropped);
                self.flag_custom_label = filename.clone();
                if source_path.is_some() {
                    self.flag_source_path = source_path;
                }
                self.flag_preview_dirty = true;
                self.saved_flags_at = None;
                self.status_is_error = false;
                self.status_text = format!("Cut 10:7 flag '{}' (saved to Custom Items/Flags)", filename);
            }
            CropTarget::LoadingScreen => {
                if save_custom_image_to_library("Loading Screens", &filename, &cropped).is_none() {
                    self.status_is_error = true;
                    self.status_text = format!("Failed saving '{filename}' to Custom Items/Loading Screens");
                    return;
                }
                self.loading_custom_img = Some(cropped);
                self.loading_custom_label = filename.clone();
                if source_path.is_some() {
                    self.loading_source_path = source_path;
                }
                self.loading_preview_dirty = true;
                self.saved_loads_at = None;
                self.status_is_error = false;
                self.status_text = format!("Cut 16:9 loading screen '{}' (saved to Custom Items/Loading Screens)", filename);
            }
        }
    }

    pub(crate) fn is_pkg_swapped(&self, pkg_name: &str) -> bool {
        is_pkg_swapped_cached(pkg_name, &self.state.active_swaps, &self.health_bak_set)
    }

    pub(crate) fn stop_audio_preview(&mut self) {
        self.audio_preview_gen = self.audio_preview_gen.wrapping_add(1);
        self.audio_loading_preview_key = None;
        self.audio_player.stop();
    }

    pub(crate) fn open_audio_trim_modal_from_current(&mut self) {
        let (Some(path), Some(pcm)) = (self.audio_custom_path.clone(), self.audio_custom_pcm.clone()) else {
            return;
        };
        self.stop_audio_preview();
        let raw_dur = pcm.duration_secs.max(0.05);
        let mut edits = self.audio_custom_edits;
        if edits.trim_end_secs <= 0.0 || edits.trim_end_secs > raw_dur {
            edits.trim_end_secs = raw_dur;
        }
        edits.trim_start_secs = edits.trim_start_secs.clamp(0.0, (edits.trim_end_secs - 0.01).max(0.0));
        let peaks = compute_waveform_peaks(&pcm, 180);
        let label = if self.audio_custom_label.is_empty() {
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Custom Sound")
                .to_string()
        } else {
            self.audio_custom_label.clone()
        };
        self.audio_trim_modal = Some(AudioTrimModal {
            label,
            source_path: path,
            raw_pcm: pcm,
            peaks,
            edits,
            drag: AudioTrimDrag::None,
            drag_grab_offset_secs: 0.0,
        });
    }

    pub(crate) fn bump_swaps_revision(&mut self) {
        self.swaps_revision = self.swaps_revision.wrapping_add(1);
    }

    pub(crate) fn mark_package_restored_side_effects(&mut self, pkg_name: &str) {
        let low = pkg_name.to_lowercase();
        self.state.active_preset_name = None;
        self.state.invalidate_shared_config(&low);
        self.color_profile_cache.remove(&low);
        if self.state.active_studio.decal.as_ref().map_or(false, |d| d.target_pkg.eq_ignore_ascii_case(pkg_name)) {
            self.state.active_studio.decal = None;
            self.decal_initialized = false;
            self.ac_decal_packs.clear();
            self.ac_decal_idx = 0;
            self.decal_diffuse_base_img = None;
            self.decal_mask_img = None;
            self.decal_finish_override = None;
            self.decal_cover_glass = false;
            self.decal_custom_path = format!("{} UV", self.decal_car_label);
            self.decal_preview_dirty = true;
        }
        if self.state.active_studio.pfp.as_ref().map_or(false, |p| p.border_pkg.eq_ignore_ascii_case(pkg_name)) {
            self.state.active_studio.pfp = None;
            self.pfp_custom_img = None;
            self.pfp_composited_img = None;
            self.pfp_custom_path.clear();
            self.pfp_source_path = None;
            self.pfp_preview_dirty = true;
        }
        if self.state.active_studio.banner.as_ref().map_or(false, |b| b.banner_pkg.eq_ignore_ascii_case(pkg_name)) {
            self.state.active_studio.banner = None;
            self.banner_initialized = false;
            self.banner_source_path = None;
            self.banner_preview_dirty = true;
        }
        if low.starts_with("avatarborder_") {
            self.pfp_preview_dirty = true;
        }
        if low == "gameinfo_soccar_sf.upk"
            || ((low.starts_with("gameinfo_")
                || low == "mutators_sf.upk"
                || low == "mutators_balls_sf.upk")
                && !self.state.active_swaps.values().any(|r| r.kind == "BALL")
                && !self.is_pkg_swapped("GameInfo_Soccar_SF.upk"))
        {
            self.state.active_studio.ball = None;
            self.ac_ball_packs.clear();
            self.ac_ball_idx = 0;
            if self.ball_initialized {
                let cooked = Path::new(&self.cooked_dir);
                if self.ac_ball_packs.is_empty() {
                    self.ball_custom_img = Some(extract_ball_texture_preview(cooked).unwrap_or_else(|| generate_ball_template(None)));
                    self.ball_normal_img = None;
                    self.ball_mask_img = None;
                    self.ball_mask_tex = None;
                    self.ball_custom_path = "Vanilla Match Ball".into();
                    self.ball_orb_dirty = true;
                }
            }
        } else if (low == "mutators_sf.upk" || low == "mutators_balls_sf.upk")
            && !self.is_pkg_swapped("Mutators_SF.upk")
            && !self.is_pkg_swapped("Mutators_Balls_SF.upk")
        {
            if let Some(ref mut bl) = self.state.active_studio.ball {
                bl.include_mutators = false;
            }
        }
        if low == "gfx_hud_sf.upk"
            || (HUD_PACKAGES.iter().any(|h| h.eq_ignore_ascii_case(pkg_name))
                && !HUD_PACKAGES.iter().any(|h| self.is_pkg_swapped(h)))
        {
            self.state.active_studio.hud = None;
        }
        if low == WORKSHOP_SAFE_SLOT.to_lowercase() {
            self.state.active_studio.workshop_map_id = None;
            self.workshop_missing_deps.clear();
        }
        if self.state.active_studio.flag.as_ref().map_or(false, |f| f.antenna_pkg.eq_ignore_ascii_case(pkg_name)) {
            self.state.active_studio.flag = None;
        }
        if let Some(ref l) = self.state.active_studio.loading {
            if l.target_pkg.eq_ignore_ascii_case(pkg_name)
                || (l.target_pkg == "__ALL_MAP_IMAGES__"
                    && !self.state.active_swaps.values().any(|r| r.kind == "LOADING"))
            {
                self.state.active_studio.loading = None;
            }
        }
        if let Some(ref mut sky) = self.state.active_studio.sky {
            sky.target_pkgs.retain(|(_, p)| !p.eq_ignore_ascii_case(pkg_name));
            if sky.target_pkgs.is_empty() {
                self.state.active_studio.sky = None;
            }
        }
        self.state.active_studio.custom_audio.retain(|ca| !ca.target_bnk.eq_ignore_ascii_case(pkg_name));
        if low == "tainput.ini" {
            self.health_bak_set.remove("tainput.ini");
            self.inp_ini_exists = ta_input_ini_path().is_some_and(|p| p.is_file());
            if let Some((cfg, ro, bak)) = read_current_input_settings() {
                self.inp_cfg = cfg;
                self.inp_ini_readonly_now = ro;
                self.inp_has_backup = bak;
            } else {
                self.inp_cfg = InputIniSettings::default();
                self.inp_has_backup = false;
                self.inp_ini_readonly_now = false;
            }
        }
        if low == "tasystemsettings.ini" {
            self.health_bak_set.remove("tasystemsettings.ini");
            self.state.active_graphics_preset = None;
            if let Some((cfg, ro, bak)) = read_current_graphics_settings() {
                if let Some(pid) = infer_graphics_preset_id(&cfg) { self.gfx_selected_preset = pid; }
                self.gfx_ini_dark_now = cfg.dark_lighting;
                self.gfx_inferred_preset = infer_graphics_preset_badge(&cfg).map(|s| s.to_string());
                self.gfx_cfg = cfg;
                self.gfx_ini_readonly_now = ro;
                self.gfx_has_backup = bak;
            } else {
                self.gfx_cfg = GraphicsIniSettings::default();
                self.gfx_ini_dark_now = false;
                self.gfx_inferred_preset = None;
                self.gfx_has_backup = false;
                self.gfx_ini_readonly_now = false;
            }
            self.gfx_diff_cache_dirty = true;
        }
        if low.starts_with("coalesced_") && low.ends_with(".bin") {
            if self.state.active_studio.text_edits.as_ref().map_or(false, |te| te.target_bin.eq_ignore_ascii_case(pkg_name)) {
                self.state.active_studio.text_edits = None;
            }
            self.invalidate_text_view(pkg_name);
        }
    }

    fn invalidate_text_view(&mut self, pkg_name: &str) {
        if self.coalesced_selected_file.eq_ignore_ascii_case(pkg_name) {
            self.coalesced_archive = None;
            self.coalesced_dirty = false;
            self.coalesced_load_attempted = false;
            self.coalesced_rev = self.coalesced_rev.wrapping_add(1);
        }
    }

    /// Restores a single target package to vanilla, updates persisted state, clears RL cache, and refreshes views.
    fn check_package_restore(&self) -> Result<(), String> {
        if self.rl_running {
            return Err("Close Rocket League before restoring game files.".into());
        }
        // The UI polls periodically. Recheck the process before touching any package.
        ensure_rl_closed_for_write(Path::new(&self.cooked_dir))
    }

    pub(crate) fn restore_target_pkg(&mut self, pkg_name: &str, display_label: &str) {
        if self.is_busy || self.rl_restarting || self.guard_text_draft(Some(pkg_name)) {
            return;
        }
        if !valid_restore_filename(pkg_name) {
            self.status_is_error = true;
            self.status_text = format!("Invalid restore target '{pkg_name}'");
            return;
        }
        self.stop_audio_preview();
        let cdir = Path::new(&self.cooked_dir);
        let key = pkg_name.to_ascii_lowercase();
        if matches!(key.as_str(), "tainput.ini" | "tasystemsettings.ini") {
            let result = check_restore_target(cdir, pkg_name).and_then(|()|
                restore_settings_backup(pkg_name).unwrap_or_else(|| Err("Unknown settings file".into())));
            match result {
                Ok(msg) => {
                    self.state.active_swaps.remove(&key);
                    self.state.swap_history.retain(|entry| entry != &key);
                    self.state.forget_revision(&key);
                    self.mark_package_restored_side_effects(pkg_name);
                    self.bump_swaps_revision();
                    self.save_state();
                    self.refresh_health_report();
                    self.status_is_error = false;
                    self.status_text = msg;
                }
                Err(e) => {
                    self.status_is_error = true;
                    self.status_text = e;
                }
            }
            return;
        }
        if let Err(e) = self.check_package_restore() {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        let target_p = cdir.join(pkg_name);
        if let Some(comp) = sky_lighting_companion_pkg(pkg_name) {
            let path = cdir.join(comp);
            if self.is_pkg_swapped(comp) || package_needs_restore(&path) {
                if let Err(e) = rl_swapper::upk_engine::check_restore_sources(&path) {
                    self.status_is_error = true;
                    self.status_text = format!("Restore stopped before changing {pkg_name}. Check {comp} · {e}");
                    return;
                }
            }
        }
        if !restore_or_verify(&target_p) {
            self.status_is_error = true;
            self.status_text = format!("Could not restore {display_label}. Check Backups and close Rocket League before retrying.");
            return;
        }
        let low = pkg_name.to_lowercase();
        self.health_bak_set.remove(&low);
        if let Some(ref mut rep) = self.health_report {
            rep.bak_filenames.retain(|x| !x.eq_ignore_ascii_case(pkg_name));
        }
        self.state.active_swaps.remove(&low);
        self.state.forget_revision(&low);
        self.state.swap_history.retain(|x| x != &low);
        self.mark_package_restored_side_effects(pkg_name);
        append_swap_history_log(&format!("RESTORE {} ({})", display_label, pkg_name));

        // If this is a sublevel skybox package, also restore its companion arena lighting/fog UPK
        let mut comp_err: Option<String> = None;
        if let Some(comp) = sky_lighting_companion_pkg(pkg_name) {
            let comp_p = Path::new(&self.cooked_dir).join(comp);
            let comp_bak = package_needs_restore(&comp_p);
            if self.is_pkg_swapped(comp) || comp_bak {
                if restore_or_verify(&comp_p) {
                    let clow = comp.to_lowercase();
                    self.health_bak_set.remove(&clow);
                    if let Some(ref mut rep) = self.health_report {
                        rep.bak_filenames.retain(|x| !x.eq_ignore_ascii_case(comp));
                    }
                    self.state.active_swaps.remove(&clow);
                    self.state.forget_revision(&clow);
                    self.state.swap_history.retain(|x| x != &clow);
                    self.mark_package_restored_side_effects(comp);
                } else {
                    comp_err = Some(format!("Restored {}, but failed restoring companion lighting {}", display_label, comp));
                }
            }
        }

        clear_rl_texture_cache();
        self.bump_swaps_revision();
        self.save_state();
        self.refresh_health_report();
        if let Some(err) = comp_err {
            self.status_is_error = true;
            self.status_text = err;
        } else {
            self.status_is_error = false;
            self.status_text = format!("Restored {}", display_label);
        }
    }

    pub(crate) fn active_paint_spec(&self) -> Option<PaintColorSpec> {
        if self.use_custom_hex {
            let hex = format!(
                "#{:02X}{:02X}{:02X}",
                self.custom_hex_color[0], self.custom_hex_color[1], self.custom_hex_color[2]
            );
            Some(PaintColorSpec::from_custom_hex(&hex))
        } else {
            self.selected_paint_idx.and_then(|i| self.paints.get(i).cloned())
        }
    }

    pub(crate) fn active_second_paint_spec(&self) -> Option<PaintColorSpec> {
        if !self.second_paint_enabled {
            return None;
        }
        if self.second_use_custom_hex {
            let hex = format!(
                "#{:02X}{:02X}{:02X}",
                self.second_custom_hex_color[0], self.second_custom_hex_color[1], self.second_custom_hex_color[2]
            );
            Some(PaintColorSpec::from_custom_hex(&hex))
        } else {
            self.second_paint_idx.and_then(|i| self.paints.get(i).cloned())
        }
    }

    pub(crate) fn active_multitone_paint_options(&self, profile: Option<&ItemColorProfile>) -> MultiTonePaintOptions {
        if self.strip_owned_paint {
            return MultiTonePaintOptions::default();
        }
        let primary = self.active_paint_spec();
        let secondary = profile
            .and_then(|prof| {
                if !self.second_paint_enabled || prof.secondary_channels.is_empty() {
                    return None;
                }
                let idx = self.second_channel_idx.min(prof.secondary_channels.len() - 1);
                let ch = &prof.secondary_channels[idx];
                let col = self.active_second_paint_spec()?;
                Some(PaintChannelOverride {
                    param_name: ch.param_name.clone(),
                    label: ch.label.clone(),
                    color: col,
                })
            });
        let glow_scale = if profile.map_or(false, |p| p.supports_glow) {
            self.paint_glow_scale.clamp(0.25, 2.5)
        } else {
            1.0
        };
        MultiTonePaintOptions {
            primary,
            secondary,
            glow_scale,
        }
    }

    pub(crate) fn queue_color_profile(&mut self, pkg_name: &str) {
        if pkg_name.is_empty() || !Path::new(&self.cooked_dir).is_dir() {
            return;
        }
        let key = pkg_name.to_lowercase();
        if self.color_profile_cache.contains_key(&key)
            || self.pending_color_profiles.contains(&key)
            || self.pending_color_profiles.len() >= 4
        {
            return;
        }
        if self.color_profile_cache.len() > 256 {
            self.color_profile_cache.clear();
        }
        self.pending_color_profiles.insert(key.clone());
        let cdir = PathBuf::from(&self.cooked_dir);
        let pkg = pkg_name.to_string();
        let gen = self.cooked_dir_gen;
        self.spawn_background(BackgroundJob::Color(gen, key.clone()), move |tx| {
            let profile = inspect_item_color_profile_opt(&cdir, &pkg);
            let _ = tx.send(WorkerEvent::ColorProfileReady {
                gen,
                pkg_key: key,
                profile,
            });
        });
    }

    pub(crate) fn queue_item_icon(
        icon_job_tx: &Sender<IconJob>,
        cooked_dir_gen: u64,
        cooked_dir: &str,
        gpu_icons: &HashMap<String, TextureHandle>,
        pending_icons: &mut HashSet<String>,
        item: &CatalogItem,
        paint: Option<&PaintColorSpec>,
        sz: u32,
    ) -> String {
        let base_key = format!("{}_{}", IconCacheManager::cache_key(item), sz);
        let full_key = match paint {
            Some(p) => format!("{}_{}", base_key, p.hex_srgb),
            None => base_key,
        };
        if gpu_icons.contains_key(&full_key)
            || pending_icons.contains(&full_key)
            || pending_icons.len() >= MAX_INFLIGHT_ICONS
        {
            return full_key;
        }
        pending_icons.insert(full_key.clone());
        let _ = icon_job_tx.send(IconJob {
            cooked_dir_gen,
            cache_key: full_key.clone(),
            cooked_dir: PathBuf::from(cooked_dir),
            item: item.clone(),
            paint: paint.cloned(),
            sz,
        });
        full_key
    }

    pub(crate) fn record_swap(&mut self, rec: ActiveSwapRecord) {
        let previous = self.state.active_studio.clone();
        self.record_swap_in_batch(rec, &previous);
        self.save_state();
    }

    pub(crate) fn record_swap_in_batch(&mut self, rec: ActiveSwapRecord, studio: &ActiveStudioState) {
        let k = rec.target_pkg.to_lowercase();
        self.state.active_preset_name = None;
        self.state.invalidate_shared_config(&k);
        let path = Path::new(&self.cooked_dir).join(&rec.target_pkg);
        if let Some(digest) = get_manifest_record(&path).and_then(|r| r.modded_sha256) {
            if let (Some(old), Some(before)) = (self.state.active_swaps.get(&k), self.state.current_hashes.get(&k)) {
                if before != &digest {
                    let stack = self.state.revisions.entry(k.clone()).or_default();
                    stack.push(SwapRevision {
                        record: old.clone(),
                        digest: before.clone(),
                        studio: studio.clone(),
                        history_index: self.state.swap_history.iter().position(|v| v == &k).unwrap_or(0),
                    });
                    if stack.len() > 8 {
                        stack.remove(0);
                        let keep: Vec<_> = stack.iter().map(|r| r.digest.as_str()).collect();
                        rl_swapper::upk_engine::retain_swap_revisions(&path, &keep);
                    }
                }
            } else {
                self.state.revisions.remove(&k);
            }
            self.state.current_hashes.insert(k.clone(), digest);
        }
        let paint_tag = rec
            .paint_name
            .as_deref()
            .map(|p| format!(" [{}]", p))
            .unwrap_or_default();
        append_swap_history_log(&format!(
            "{}: {}{} -> {} ({})",
            rec.kind, rec.donor_desc, paint_tag, rec.target_desc, rec.target_pkg
        ));
        self.state.active_swaps.insert(k.clone(), rec);
        self.state.swap_history.retain(|x| x != &k);
        self.state.swap_history.push(k);
        self.bump_swaps_revision();
    }

    pub(crate) fn peek_next_undo_rec(&self) -> Option<&ActiveSwapRecord> {
        self.state
            .swap_history
            .iter()
            .rev()
            .find_map(|k| self.state.active_swaps.get(k))
    }

    /// Restore one verified revision and keep older entries in their original undo order.
    fn undo_revision(&mut self, key: &str, rec: &ActiveSwapRecord, prior: SwapRevision) -> Result<(), String> {
        let path = Path::new(&self.cooked_dir).join(&rec.target_pkg);
        let current = self.state.current_hashes.get(key).map(String::as_str).unwrap_or("");
        rl_swapper::upk_engine::restore_swap_revision(&path, current, &prior.digest)?;
        if let Some(stack) = self.state.revisions.get_mut(key) {
            stack.pop();
            let keep: Vec<_> = stack.iter().map(|r| r.digest.as_str()).collect();
            rl_swapper::upk_engine::retain_swap_revisions(&path, &keep);
        }
        self.color_profile_cache.remove(key);
        self.state.active_swaps.insert(key.into(), prior.record);
        self.state.current_hashes.insert(key.into(), prior.digest);
        self.state.swap_history.retain(|k| k != key);
        let pos = prior.history_index.min(self.state.swap_history.len());
        self.state.swap_history.insert(pos, key.into());
        let changed = self.state.active_studio.restore_target(&rec.target_pkg, &rec.kind, prior.studio);
        if changed.decal { self.sync_decal_editor(true); }
        if changed.pfp { self.sync_pfp_editor(true); }
        if changed.banner { self.sync_banner_editor(true); }
        if changed.ball { self.sync_ball_editor(true); }
        if changed.hud { self.sync_hud_editor(true); }
        if changed.flag { self.sync_flag_editor(true); }
        if changed.loading { self.sync_loading_editor(true); }
        if changed.sky { self.sync_sky_editor(true); }
        self.state.active_preset_name = None;
        self.invalidate_text_view(&rec.target_pkg);
        Ok(())
    }

    pub(crate) fn undo_last_swap(&mut self) {
        if self.is_busy || self.rl_restarting { return; }
        let Some(rec) = self.peek_next_undo_rec().cloned() else {
            self.state.swap_history.clear();
            self.status_text = "Nothing to undo".into();
            self.status_is_error = false;
            return;
        };
        let key = rec.target_pkg.to_lowercase();
        if self.guard_text_draft(Some(&key)) { return; }
        if !valid_restore_filename(&rec.target_pkg) {
            self.status_is_error = true;
            self.status_text = format!("Invalid undo target '{}'", rec.target_pkg);
            return;
        }
        let prior = self.state.revisions.get(&key).and_then(|s| s.last()).cloned();
        if prior.is_none() || matches!(key.as_str(), "tainput.ini" | "tasystemsettings.ini") {
            // Use the very same validation and cache invalidation as an explicit restore.
            // History is removed only after the restore succeeds.
            self.restore_target_pkg(&rec.target_pkg, &rec.target_desc);
            return;
        }
        let prior = prior.unwrap();
        let dir = PathBuf::from(&self.cooked_dir);
        if let Err(e) = self.check_package_restore() {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        self.stop_audio_preview();
        // Preflight both halves before committing either one. Recheck under the
        // actual writer lock to detect edits between preflight and restoration.
        let mut linked = None;
        if let Some(comp) = sky_lighting_companion_pkg(&rec.target_pkg) {
            let id = comp.to_lowercase();
            let path = dir.join(comp);
            let earlier = self.state.revisions.get(&id).and_then(|s| s.last()).cloned();
            let restore_original = !prior.studio.sky.as_ref().is_some_and(|s| s.match_lighting)
                && (self.is_pkg_swapped(comp) || package_needs_restore(&path));
            if earlier.is_some() || restore_original {
                let verify = if let Some(ref rev) = earlier {
                    let current = self.state.current_hashes.get(&id).map(String::as_str).unwrap_or("");
                    rl_swapper::upk_engine::check_swap_revision(&path, current, &rev.digest)
                } else {
                    rl_swapper::upk_engine::check_restore_sources(&path)
                };
                if let Err(e) = verify {
                    self.status_is_error = true;
                    self.status_text = format!("Undo stopped before changing {}. Check {comp} · {e}", rec.target_pkg);
                    return;
                }
                linked = Some((comp, id, path, earlier));
            }
        }
        if let Err(e) = self.undo_revision(&key, &rec, prior) {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        let mut error = None;
        if let Some((comp, id, path, earlier)) = linked {
            if let Some(rev) = earlier {
                let current = ActiveSwapRecord { target_pkg: comp.into(), kind: rec.kind.clone(), ..Default::default() };
                if let Err(e) = self.undo_revision(&id, &current, rev) {
                    error = Some(format!("Sky restored, but {comp} could not be undone · {e}"));
                }
            } else if restore_or_verify(&path) {
                self.health_bak_set.remove(&id);
                if let Some(rep) = &mut self.health_report {
                    rep.bak_filenames.retain(|x| !x.eq_ignore_ascii_case(comp));
                }
                self.state.active_swaps.remove(&id);
                self.state.forget_revision(&id);
                self.state.swap_history.retain(|x| x != &id);
                self.mark_package_restored_side_effects(comp);
            } else {
                error = Some(format!("Sky restored, but lighting for {comp} still needs attention"));
            }
        }
        clear_rl_texture_cache();
        append_swap_history_log(&format!("UNDO REVISION {} ({})", rec.target_desc, rec.target_pkg));
        self.bump_swaps_revision();
        self.save_state();
        self.refresh_health_report();
        self.status_is_error = error.is_some();
        self.status_text = error.unwrap_or_else(|| format!("Restored previous swap for {}", rec.target_pkg));
    }

    pub(crate) fn reset_all_swaps(&mut self) {
        if self.is_busy || self.rl_restarting || self.guard_text_draft(None) {
            return;
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        if let Err(e) = ensure_rl_closed_for_write(&cdir) {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        self.stop_audio_preview();
        let active_pkgs: Vec<String> = self
            .state
            .active_swaps
            .values()
            .map(|r| r.target_pkg.clone())
            .collect();
        let ws_extras = self.state.installed_workshop_extras.clone();
        let extra_hashes = self.state.extra_hashes.clone();
        self.is_busy = true;
        self.op_progress = None;
        self.status_is_error = false;
        self.status_text = "Restoring all modded files back to vanilla...".into();
        self.spawn_op_with_progress(move |tx, ctx| {
            let mut failed_pkgs: Vec<String> = Vec::new();
            let mut cleared_pkgs: Vec<String> = Vec::new();
            let unique_pkgs = match collect_restore_targets(&cdir, active_pkgs) {
                Ok(targets) => targets,
                Err(message) => {
                    let _ = tx.send(WorkerEvent::OperationDone {
                        success: false, message, swapped_pkgs: vec![], cleared_pkgs, studio_delta: None,
                    });
                    return;
                }
            };
            let total_pkgs = unique_pkgs.len();
            let preflight = unique_pkgs.iter().try_for_each(|name| check_restore_target(&cdir, name))
                .and_then(|_| verified_workshop_extras(&cdir, &ws_extras, &extra_hashes).map(|_| ()))
                .and_then(|_| ensure_rl_closed_for_write(&cdir));
            if let Err(e) = preflight {
                let _ = tx.send(WorkerEvent::OperationDone {
                    success: false,
                    message: format!("Reset stopped before changing any files. {e}"),
                    swapped_pkgs: vec![], cleared_pkgs, studio_delta: None,
                });
                return;
            }
            if total_pkgs > 0 {
                let _ = tx.send(WorkerEvent::OperationProgress {
                    done: 0,
                    total: total_pkgs,
                    label: format!("Restoring 0/{} files to vanilla...", total_pkgs),
                });
                if let Some(ref c) = ctx {
                    c.request_repaint();
                }
            }

            let mut externally_updated_first: Option<String> = None;
            for (idx, pkg) in unique_pkgs.into_iter().enumerate() {
                let _ = tx.send(WorkerEvent::OperationProgress {
                    done: idx,
                    total: total_pkgs,
                    label: format!("Restoring {} ({}/{})", pkg, idx + 1, total_pkgs),
                });
                if let Some(ref c) = ctx {
                    c.request_repaint();
                }
                if let Some(result) = restore_settings_backup(&pkg) {
                    if result.is_ok() {
                        cleared_pkgs.push(pkg);
                    } else {
                        failed_pkgs.push(pkg);
                    }
                    continue;
                }
                let tp = cdir.join(&pkg);
                if restore_or_verify(&tp) {
                    cleared_pkgs.push(pkg);
                } else {
                    if externally_updated_first.is_none() && rl_swapper::upk_engine::check_live_identity(&tp).is_err() {
                        externally_updated_first = Some(pkg.clone());
                    }
                    failed_pkgs.push(pkg);
                }
            }
            if total_pkgs > 0 {
                let _ = tx.send(WorkerEvent::OperationProgress {
                    done: total_pkgs,
                    total: total_pkgs,
                    label: "Finishing restore & clearing cache...".into(),
                });
                if let Some(ref c) = ctx {
                    c.request_repaint();
                }
            }

            // A map that could not be restored may still need its textures.
            // Keep the extra files and their tracking together on partial reset.
            let note = if failed_pkgs.is_empty() {
                remove_workshop_extras(&cdir, &ws_extras, &extra_hashes)
                    .unwrap_or_else(|e| { failed_pkgs.push(e); String::new() })
            } else { String::new() };

            clear_rl_texture_cache();
            let all_ok = failed_pkgs.is_empty();
            if all_ok {
                append_swap_history_log("RESET ALL VANILLA");
            }
            let message = if all_ok {
                format!("Restored tracked files to vanilla{note}")
            } else if let Some(ext_pkg) = externally_updated_first {
                format!(
                    "Reset incomplete ({} errors): {} was updated outside RL Swapper (e.g. game patch). Open BACKUPS -> Fix Issues to accept the new vanilla file.",
                    failed_pkgs.len(),
                    ext_pkg
                )
            } else {
                format!(
                    "Reset incomplete ({} errors). Check original files and Backup Health. First failure: {}",
                    failed_pkgs.len(),
                    failed_pkgs[0]
                )
            };
            let _ = tx.send(WorkerEvent::OperationDone {
                success: all_ok,
                message,
                swapped_pkgs: vec![],
                cleared_pkgs,
                studio_delta: Some(Box::new(StudioStateDelta {
                    clean_reset: all_ok,
                    workshop_extras_cleared: all_ok,
                    graphics_synced: true,
                    input_synced: true,
                    force_refresh_swaps: true,
                    ..Default::default()
                })),
            });
        });
    }

    pub(crate) fn trigger_workshop_load(&mut self, sel: WorkshopMapEntry) {
        if self.is_busy {
            return;
        }
        if self.rl_running || self.rl_restarting {
            self.status_is_error = true;
            self.status_text = "Close Rocket League before loading a Workshop map.".into();
            return;
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        self.stop_audio_preview();
        self.is_busy = true;
        self.status_is_error = false;
        self.status_text = format!("Loading '{}' into Underpass...", sel.name);
        self.spawn_op_with_repaint(move |tx| {
            let ws_id = sel.id.clone();
            match load_workshop_map_into_underpass_with_extras(&cdir, &sel) {
                Ok((msg, missing_deps, installed_extras)) => {
                    let rec = ActiveSwapRecord {
                        target_pkg: WORKSHOP_SAFE_SLOT.into(),
                        donor_desc: sel.name,
                        target_desc: "Underpass".into(),
                        kind: "WORKSHOP".into(),
                        slot: String::new(),
                        donor_pkg: String::new(),
                        donor_asset_path: String::new(),
                        target_asset_path: String::new(),
                        paint_hex: None,
                        paint_name: None,
                        strip_paint: false,
                        ..Default::default()
                    };
                    let _ = tx.send(WorkerEvent::WorkshopLoadDone {
                        success: true,
                        message: msg,
                        rec: Some(Box::new(rec)),
                        missing_deps,
                        workshop_map_id: Some(ws_id),
                        installed_extras,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::WorkshopLoadDone {
                        success: false,
                        message: e,
                        rec: None,
                        missing_deps: Vec::new(),
                        workshop_map_id: None,
                        installed_extras: Vec::new(),
                    });
                }
            }
        });
    }

    pub(crate) fn trigger_workshop_textures_download(&mut self, ctx: &egui::Context, force_redownload: bool) {
        if self.is_busy {
            return;
        }
        let cdir_dl = PathBuf::from(&self.cooked_dir);
        if let Err(e) = ensure_rl_closed_for_write(&cdir_dl) {
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        self.is_busy = true;
        self.status_is_error = false;
        self.workshop_dl_progress = Some(WorkshopDownloadProgress {
            name: "Workshop Textures".into(),
            downloaded: 0,
            total: None,
            phase: "Connecting...".into(),
        });
        self.status_text = "Downloading & installing Workshop Textures...".into();
        let tx_dl = self.tx.clone();
        let ctx_cl = ctx.clone();
        thread::spawn(move || {
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut last_sent = 0u64;
                let mut last_phase = String::new();
                download_and_install_workshop_textures_with_progress(&cdir_dl, force_redownload, |dl, tot, phase| {
                    if dl == 0 || phase != last_phase || dl.saturating_sub(last_sent) >= 65536 {
                        last_sent = dl;
                        last_phase = phase.to_string();
                        let _ = tx_dl.send(WorkerEvent::WorkshopDownloadProgress(WorkshopDownloadProgress {
                            name: "Workshop Textures".into(),
                            downloaded: dl,
                            total: tot,
                            phase: phase.to_string(),
                        }));
                        ctx_cl.request_repaint();
                    }
                })
            }))
            .unwrap_or_else(|_| Err("Workshop textures download encountered an unexpected error".into()));
            let _ = tx_dl.send(WorkerEvent::WorkshopTexturesDone(res));
            ctx_cl.request_repaint();
        });
    }

    pub(crate) fn build_preset_from_active(&self, name: &str) -> Result<LoadoutPreset, String> {
        self.build_preset_from_active_ex(name, false)
    }

    fn build_preset_from_active_ex(&self, name: &str, use_direct_audio_paths: bool) -> Result<LoadoutPreset, String> {
        let mut item_swaps: Vec<ActiveSwapRecord> = Vec::new();
        let mut seen_keys: HashSet<String> = HashSet::new();
        for key in &self.state.swap_history {
            if let Some(r) = self.state.active_swaps.get(key) {
                if !r.donor_pkg.is_empty() && !r.target_pkg.is_empty() && seen_keys.insert(key.clone()) {
                    item_swaps.push(r.clone());
                }
            }
        }
        let mut leftover_keys: Vec<&String> = self
            .state
            .active_swaps
            .keys()
            .filter(|k| !seen_keys.contains(*k))
            .collect();
        leftover_keys.sort();
        for key in leftover_keys {
            if let Some(r) = self.state.active_swaps.get(key) {
                if !r.donor_pkg.is_empty() && !r.target_pkg.is_empty() {
                    item_swaps.push(r.clone());
                }
            }
        }

        let custom_decal = self.state.active_studio.decal.as_ref().map(|d| -> Result<_, String> {
            let skin_png_b64 = d.skin_file.as_deref().map(load_studio_png_b64).transpose()?;
            let diffuse_base_png_b64 = d.diffuse_base_file.as_deref().map(load_studio_png_b64).transpose()?;
            let mask_png_b64 = d.mask_file.as_deref().map(load_studio_png_b64).transpose()?;
            if skin_png_b64.is_none() && diffuse_base_png_b64.is_none() {
                return Err("Missing active decal image. Reopen the decal and apply it again.".into());
            }
            Ok(PresetCustomDecal {
                name: d.name.clone(),
                target_pkg: d.target_pkg.clone(),
                target_desc: d.target_desc.clone(),
                target_asset_path: d.target_asset_path.clone(),
                preferred_donor_pkg: d.preferred_donor_pkg.clone(),
                skin_png_b64,
                diffuse_base_png_b64,
                mask_png_b64,
                finish_id: d.finish_id.clone(),
                cover_glass: d.cover_glass,
            })
        }).transpose()?;

        let custom_pfp = self.state.active_studio.pfp.as_ref().map(|p| -> Result<_, String> {
            load_studio_png_b64(&p.image_file).map(|b64| PresetCustomPfp {
                border_pkg: p.border_pkg.clone(),
                border_desc: p.border_desc.clone(),
                image_png_b64: b64,
            })
        }).transpose()?;

        let custom_banner = self.state.active_studio.banner.as_ref().map(|b| -> Result<_, String> {
            load_studio_png_b64(&b.image_file).map(|b64| PresetCustomBanner {
                banner_pkg: b.banner_pkg.clone(),
                banner_desc: b.banner_desc.clone(),
                image_png_b64: b64,
                player_name: b.player_name.clone(),
                bake_name: b.bake_name,
            })
        }).transpose()?;

        let custom_ball = self.state.active_studio.ball.as_ref().map(|b| -> Result<_, String> {
            Ok(PresetCustomBall {
                name: b.name.clone(),
                diffuse_png_b64: load_studio_png_b64(&b.diffuse_file)?,
                normal_png_b64: b.normal_file.as_deref().map(load_studio_png_b64).transpose()?,
                mask_png_b64: b.mask_file.as_deref().map(load_studio_png_b64).transpose()?,
                include_mutators: b.include_mutators,
            })
        }).transpose()?;

        let custom_flag = self.state.active_studio.flag.as_ref().map(|fl| -> Result<_, String> {
            load_studio_png_b64(&fl.image_file).map(|b64| PresetCustomFlag {
                antenna_pkg: fl.antenna_pkg.clone(),
                antenna_desc: fl.antenna_desc.clone(),
                antenna_asset_path: fl.antenna_asset_path.clone(),
                image_png_b64: b64,
            })
        }).transpose()?;
        let custom_loading = self.state.active_studio.loading.as_ref().map(|ld| -> Result<_, String> {
            load_studio_png_b64(&ld.image_file).map(|b64| PresetCustomLoading {
                target_pkg: ld.target_pkg.clone(),
                target_desc: ld.target_desc.clone(),
                image_png_b64: b64,
            })
        }).transpose()?;
        let custom_sky = self.state.active_studio.sky.as_ref().map(|sk| -> Result<_, String> {
            load_studio_png_b64(&sk.image_file).map(|b64| PresetCustomSky {
                label: sk.label.clone(),
                target_pkgs: sk.target_pkgs.clone(),
                image_png_b64: b64,
                brightness: sk.brightness,
                hide_clouds: sk.hide_clouds,
                match_lighting: sk.match_lighting,
                mapping_mode: sk.mapping_mode,
            })
        }).transpose()?;
        let custom_audio: Vec<PresetCustomAudioClip> = self
            .state
            .active_studio
            .custom_audio
            .iter()
            .map(|ca| -> Result<_, String> {
                if ca.muted {
                    return Ok(PresetCustomAudioClip {
                        target_bnk: ca.target_bnk.clone(),
                        target_desc: ca.target_desc.clone(),
                        category: ca.category.clone(),
                        ext: String::new(),
                        display_name: ca.display_name.clone(),
                        stream_index: ca.stream_index,
                        target_wem_ids: ca.target_wem_ids.clone(),
                        edits: ca.edits,
                        muted: true,
                        audio_b64: String::new(),
                        source_file: None,
                    });
                }
                let p = Path::new(&ca.source_file);
                let meta = fs::metadata(p).map_err(|e| format!("Missing audio source {} · {e}", p.display()))?;
                if !meta.is_file() || meta.len() == 0 {
                    return Err(format!("Invalid audio source {}", p.display()));
                }
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("wav")
                    .to_ascii_lowercase();
                if use_direct_audio_paths {
                    return Ok(PresetCustomAudioClip {
                        target_bnk: ca.target_bnk.clone(),
                        target_desc: ca.target_desc.clone(),
                        category: ca.category.clone(),
                        ext,
                        display_name: ca.display_name.clone(),
                        stream_index: ca.stream_index,
                        target_wem_ids: ca.target_wem_ids.clone(),
                        edits: ca.edits,
                        muted: false,
                        audio_b64: String::new(),
                        source_file: Some(ca.source_file.clone()),
                    });
                }
                if meta.len() > 16 * 1024 * 1024 {
                    // For large raw audio files (e.g. long .wav trimmed to a short clip),
                    // try embedding the trimmed/processed WAV if it fits within 16 MB.
                    let (pcm, _) = decode_user_audio_file(p)?;
                    let edited_pcm = process_pcm_with_edits(&pcm, &ca.edits);
                    let edited_wav = build_playable_stereo_wav(&edited_pcm);
                    if edited_wav.len() > 16 * 1024 * 1024 {
                        return Err(format!("{} is still over 16 MB. Trim the clip before saving.", p.display()));
                    }
                    return Ok(PresetCustomAudioClip {
                        target_bnk: ca.target_bnk.clone(),
                        target_desc: ca.target_desc.clone(),
                        category: ca.category.clone(),
                        ext: "wav".into(),
                        display_name: ca.display_name.clone(),
                        stream_index: ca.stream_index,
                        target_wem_ids: ca.target_wem_ids.clone(),
                        edits: CustomAudioEditParams::default(),
                        muted: false,
                        audio_b64: base64::engine::general_purpose::STANDARD.encode(edited_wav),
                        source_file: None,
                    });
                }
                let raw = fs::read(p).map_err(|e| format!("Cannot read {} · {e}", p.display()))?;
                Ok(PresetCustomAudioClip {
                    target_bnk: ca.target_bnk.clone(),
                    target_desc: ca.target_desc.clone(),
                    category: ca.category.clone(),
                    ext,
                    display_name: ca.display_name.clone(),
                    stream_index: ca.stream_index,
                    target_wem_ids: ca.target_wem_ids.clone(),
                    edits: ca.edits,
                    muted: false,
                    audio_b64: base64::engine::general_purpose::STANDARD.encode(raw),
                    source_file: None,
                })
            })
            .collect::<Result<_, _>>()?;
        let input_cfg = if self.inp_has_backup || self.state.active_swaps.contains_key("tainput.ini") {
            Some(rl_swapper::input_ini::input_preset_snapshot()?)
        } else {
            None
        };
        let graphics_cfg = if self.state.active_graphics_preset.is_some()
            || self.gfx_has_backup
            || self.state.active_swaps.contains_key("tasystemsettings.ini")
        {
            Some(rl_swapper::graphics_ini::graphics_preset_snapshot()?)
        } else {
            None
        };

        Ok(LoadoutPreset {
            name: name.trim().to_string(),
            created_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            item_swaps,
            custom_decal,
            custom_pfp,
            custom_banner,
            custom_ball,
            custom_hud: self.state.active_studio.hud.clone(),
            workshop_map_id: self.state.active_studio.workshop_map_id.clone(),
            graphics_cfg,
            input_cfg,
            custom_flag,
            custom_loading,
            custom_sky,
            custom_audio,
            text_edits: self.state.active_studio.text_edits.clone(),
        })
    }

    pub(crate) fn has_active_loadout(&self) -> bool {
        !self.state.active_swaps.is_empty()
            || self.state.active_studio.decal.is_some()
            || self.state.active_studio.pfp.is_some()
            || self.state.active_studio.banner.is_some()
            || self.state.active_studio.ball.is_some()
            || self.state.active_studio.hud.is_some()
            || self.state.active_studio.workshop_map_id.is_some()
            || self.state.active_studio.flag.is_some()
            || self.state.active_studio.loading.is_some()
            || self.state.active_studio.sky.is_some()
            || !self.state.active_studio.custom_audio.is_empty()
            || self.state.active_studio.text_edits.is_some()
            || self.inp_has_backup
            || self.gfx_has_backup
    }

    /// Manually re-applies every currently tracked active swap & studio customization onto the
    /// live game files (first refreshing stale backups for any files updated/verified by Rocket League).
    pub(crate) fn reapply_all_active_swaps(&mut self) {
        if self.is_busy || self.rl_restarting {
            return;
        }
        if !self.has_active_loadout() {
            self.status_is_error = false;
            self.status_text = "No active swaps to re-apply".into();
            return;
        }
        let snap = match self.build_preset_from_active_ex("Active Loadout", true) {
            Ok(preset) => preset,
            Err(e) => {
                self.status_is_error = true;
                self.status_text = format!("Re-Apply stopped before writing. {e}");
                return;
            }
        };
        self.apply_preset_inner(snap, false, true, None);
    }

    #[cfg(test)]
    pub(crate) fn apply_preset(&mut self, pr: LoadoutPreset, clean_first: bool) {
        self.apply_preset_inner(pr, clean_first, false, None);
    }

    pub(crate) fn apply_reviewed(&mut self, pr: LoadoutPreset, run: preset_review::Run) {
        self.apply_preset_inner(pr, run.clean(), false, Some(run));
    }

    fn apply_preset_inner(
        &mut self,
        pr_cl: LoadoutPreset,
        clean_first: bool,
        refresh_updated_backups: bool,
        mut review: Option<preset_review::Run>,
    ) {
        if self.is_busy || self.rl_restarting {
            return;
        }
        if clean_first && self.guard_text_draft(None) { return; }
        if let Some(edits) = &pr_cl.text_edits {
            if self.guard_text_draft(Some(&edits.target_bin)) { return; }
        }
        let cdir = PathBuf::from(&self.cooked_dir);
        if let Err(e) = ensure_rl_closed_for_write(&cdir) {
            self.review.fail_worker(&e);
            self.status_is_error = true;
            self.status_text = e;
            return;
        }
        self.stop_audio_preview();
        // The worker gets only the reviewed subset. Reloading a saved folder here
        // would silently put unchecked settings and maps back into the operation.
        let previous_preset = self.state.active_preset_name.clone();
        let extra_hashes = self.state.extra_hashes.clone();
        let ws_extras = if clean_first {
            self.state.installed_workshop_extras.clone()
        } else {
            Vec::new()
        };
        let gfx_lock_ro = self.gfx_lock_readonly;
        let inp_lock_ro = self.inp_lock_readonly;
        let stale_seed: Vec<String> = if clean_first {
            self.state
                .active_swaps
                .values()
                .map(|r| r.target_pkg.clone())
                .collect()
        } else {
            Vec::new()
        };

        self.is_busy = true;
        self.op_progress = None;
        self.status_is_error = false;
        self.status_text = if refresh_updated_backups {
            "Re-applying all active swaps...".into()
        } else {
            format!("Applying preset '{}'...", pr_cl.name)
        };
        self.spawn_op_with_progress(move |tx, ctx| {
            let emit_prog = |done: usize, total: usize, label: String| {
                let _ = tx.send(WorkerEvent::OperationProgress { done, total, label });
                if let Some(ref c) = ctx {
                    c.request_repaint();
                }
            };
            let mut actually_cleared = Vec::new();
            let abort = |mut message: String, cleared_pkgs: Vec<String>| {
                if !cleared_pkgs.is_empty() {
                    message.push_str(&format!(". Already restored {}. Check Backups before retrying.", cleared_pkgs.join(", ")));
                }
                let _ = tx.send(WorkerEvent::OperationDone {
                    success: false, message, swapped_pkgs: vec![], cleared_pkgs, studio_delta: None,
                });
            };
            // Resolve dependencies before Clean Apply touches the current loadout.
            let workshop = if let Some(id) = &pr_cl.workshop_map_id {
                let Some(entry) = find_library_map_by_id_or_slug(id) else {
                    abort(format!("Workshop map '{id}' is missing. Import it before applying this preset."), vec![]);
                    return;
                };
                let retiring = if clean_first {
                    match verified_workshop_extras(&cdir, &ws_extras, &extra_hashes) {
                        Ok((files, _)) => files,
                        Err(e) => { abort(e, vec![]); return; }
                    }
                } else { Vec::new() };
                if let Err(e) = rl_swapper::workshop::check_workshop_map_for_apply(&cdir, &entry, &retiring) {
                    abort(e, vec![]);
                    return;
                }
                Some(entry)
            } else { None };
            if refresh_updated_backups {
                emit_prog(0, 0, "Checking vanilla backups...".into());
                if let Err(message) = reconcile_stale_backups_before_reapply(&cdir) {
                    let _ = tx.send(WorkerEvent::OperationDone {
                        success: false, message, swapped_pkgs: vec![], cleared_pkgs: vec![], studio_delta: None,
                    });
                    return;
                }
            }
            let clean_targets: Vec<String> = if clean_first {
                match collect_restore_targets(&cdir, stale_seed) {
                    Ok(targets) => targets,
                    Err(message) => { abort(message, vec![]); return; }
                }
            } else {
                Vec::new()
            };

            if let Some(run) = &review {
                emit_prog(0, 0, "Verifying reviewed files...".into());
                if let Err(message) = run.verify(&cdir, &clean_targets, &ws_extras, &extra_hashes) {
                    abort(message, vec![]);
                    return;
                }
            }

            // A removed phrase must not silently erase the rest of the user's language edits.
            let prepared_text = match pr_cl.text_edits.as_ref().map(|te| text_edits::prepare(&cdir, te)).transpose() {
                Ok(arc) => arc,
                Err(message) => { abort(message, vec![]); return; }
            };

            // A game update may have removed a package referenced by an older
            // preset. Check both ends before restoring any of the current swaps.
            if clean_first {
                for rec in &pr_cl.item_swaps {
                    if !matches!(rec.kind.as_str(), "ITEM" | "PAINT" | "AUDIO") {
                        continue;
                    }
                    if rec.kind == "AUDIO" && rec.donor_pkg.is_empty() {
                        continue;
                    }
                    for (role, name) in [("donor", &rec.donor_pkg), ("target", &rec.target_pkg)] {
                        let file = cdir.join(name);
                        let restored_first = clean_targets.iter().any(|key| key.eq_ignore_ascii_case(name));
                        if name.trim().is_empty() || file.parent() != Some(cdir.as_path())
                            || (!file.is_file() && !(restored_first && !file.exists()))
                        {
                            abort(format!("Clean Apply stopped before reset. Missing {role} package '{name}'."), vec![]);
                            return;
                        }
                    }
                }
            }

            let item_steps = pr_cl
                .item_swaps
                .iter()
                .filter(|r| {
                    !r.donor_pkg.is_empty()
                        && !r.target_pkg.is_empty()
                        && matches!(r.kind.as_str(), "ITEM" | "PAINT" | "AUDIO")
                })
                .count();
            let sky_steps = pr_cl
                .custom_sky
                .as_ref()
                .map(|sk| sk.target_pkgs.len().max(1))
                .unwrap_or(0);
            let total_steps = clean_targets.len()
                + item_steps
                + usize::from(pr_cl.custom_decal.is_some())
                + usize::from(pr_cl.custom_pfp.is_some())
                + usize::from(pr_cl.custom_banner.is_some())
                + usize::from(pr_cl.custom_ball.is_some())
                + usize::from(pr_cl.custom_hud.is_some())
                + usize::from(pr_cl.graphics_cfg.is_some())
                + usize::from(pr_cl.input_cfg.is_some())
                + usize::from(pr_cl.custom_flag.is_some())
                + usize::from(pr_cl.custom_loading.is_some())
                + sky_steps
                + pr_cl.custom_audio.len()
                + usize::from(pr_cl.text_edits.as_ref().is_some_and(|t| !t.overrides.is_empty()))
                + usize::from(pr_cl.workshop_map_id.is_some());
            let mut done_steps = 0usize;

            let mut cleanup_note = String::new();
            if clean_first {
                if let Err(e) = verified_workshop_extras(&cdir, &ws_extras, &extra_hashes) {
                    abort(e, vec![]);
                    return;
                }
                for pkg in &clean_targets {
                    if let Err(e) = check_restore_target(&cdir, pkg) {
                        abort(format!("Clean Apply stopped before reset. {e}"), vec![]);
                        return;
                    }
                }
                if let Err(e) = ensure_rl_closed_for_write(&cdir) {
                    abort(e, vec![]);
                    return;
                }
                for pkg in &clean_targets {
                    emit_prog(done_steps, total_steps, format!("Restoring {}...", pkg));
                    let restored = match restore_settings_backup(pkg) {
                        Some(result) => result.is_ok(),
                        None => restore_or_verify(&cdir.join(pkg)),
                    };
                    if !restored {
                        abort(format!("Clean Apply stopped: could not restore {pkg}"), actually_cleared);
                        return;
                    }
                    actually_cleared.push(pkg.clone());
                    done_steps += 1;
                }
                // Recheck after the restore in case files changed while it ran.
                match remove_workshop_extras(&cdir, &ws_extras, &extra_hashes) {
                    Ok(note) => cleanup_note = note,
                    Err(e) => { abort(e, actually_cleared); return; }
                }
            }
            let mut applied_recs = Vec::new();
            let mut err_list = Vec::new();
            let mut studio_delta = StudioStateDelta {
                clean_reset: clean_first,
                sync_studio_widgets: !refresh_updated_backups,
                workshop_extras_cleared: clean_first,
                ..Default::default()
            };

            for item_rec in &pr_cl.item_swaps {
                if item_rec.donor_pkg.is_empty()
                    || item_rec.target_pkg.is_empty()
                    || !matches!(item_rec.kind.as_str(), "ITEM" | "PAINT" | "AUDIO")
                {
                    continue;
                }
                emit_prog(
                    done_steps,
                    total_steps,
                    format!("Swapping {} -> {}...", item_rec.target_desc, item_rec.donor_desc),
                );
                if item_rec.kind == "AUDIO" {
                    if item_rec.target_pkg.to_ascii_lowercase().ends_with(".bnk")
                        || matches!(item_rec.slot.as_str(), "ANNOUNCER" | "CROWD_UI")
                    {
                        match swap_bnk_audio_streams(&cdir, &item_rec.donor_pkg, &item_rec.target_pkg) {
                            Ok(_) => applied_recs.push(item_rec.clone()),
                            Err(e) => err_list.push(e),
                        }
                        if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                        done_steps += 1;
                        continue;
                    }
                    if matches!(item_rec.slot.as_str(), "Rocket Boost" | "Goal Explosion") {
                        match swap_item_audio_only(&cdir, &item_rec.donor_pkg, &item_rec.target_pkg) {
                            Ok(_) => applied_recs.push(item_rec.clone()),
                            Err(e) => err_list.push(e),
                        }
                        if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                        done_steps += 1;
                        continue;
                    }
                }
                let donor = CatalogItem {
                    id: 0,
                    product: item_rec.donor_desc.clone(),
                    slot: item_rec.slot.clone(),
                    asset_package: item_rec.donor_pkg.clone(),
                    asset_path: item_rec.donor_asset_path.clone(),
                    quality: String::new(),
                };
                let target = CatalogItem {
                    id: 0,
                    product: item_rec.target_desc.clone(),
                    slot: item_rec.slot.clone(),
                    asset_package: item_rec.target_pkg.clone(),
                    asset_path: item_rec.target_asset_path.clone(),
                    quality: String::new(),
                };
                let official_palette = official_paints();
                let resolve_paint_spec = |hx: &str, name_opt: Option<&str>| -> PaintColorSpec {
                    // Strip legacy summary suffixes (`"Gold · 1.5x"` / `"Gold + Sky Blue"`) so older presets
                    // still match calibrated TAGame.upk linear RGB & metallic shader promotion cleanly.
                    let clean_name = name_opt
                        .map(|n| n.split(" · ").next().unwrap_or(n).split(" + ").next().unwrap_or(n).trim())
                        .filter(|n| !n.is_empty());
                    if let Some(cn) = clean_name {
                        if let Some(found) = official_palette.iter().find(|p| p.name.eq_ignore_ascii_case(cn)) {
                            return found.clone();
                        }
                    }
                    let norm_hx = hx.trim().trim_start_matches('#');
                    if let Some(found) = official_palette
                        .iter()
                        .find(|p| p.hex_srgb.trim_start_matches('#').eq_ignore_ascii_case(norm_hx))
                    {
                        return found.clone();
                    }
                    PaintColorSpec {
                        name: clean_name.unwrap_or(hx).to_string(),
                        hex_srgb: hx.to_string(),
                        linear_rgb: PaintColorSpec::srgb_hex_to_linear(hx).1,
                        is_custom: true,
                    }
                };
                let primary = item_rec
                    .paint_hex
                    .as_deref()
                    .map(|hx| resolve_paint_spec(hx, item_rec.paint_name.as_deref()));
                let secondary = match (item_rec.second_param.as_deref(), item_rec.second_paint_hex.as_deref()) {
                    (Some(param), Some(hx)) => Some(PaintChannelOverride {
                        param_name: param.to_string(),
                        label: item_rec.second_label.clone().unwrap_or_else(|| param.to_string()),
                        color: resolve_paint_spec(hx, item_rec.second_paint_name.as_deref()),
                    }),
                    _ => None,
                };
                let paint_opts = MultiTonePaintOptions {
                    primary,
                    secondary,
                    glow_scale: item_rec.glow_scale.unwrap_or(1.0),
                };
                match swap_item_packages_with_paint_options(&cdir, &donor, &target, &paint_opts, item_rec.strip_paint) {
                    Ok(_) => applied_recs.push(item_rec.clone()),
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref dec) = pr_cl.custom_decal {
                emit_prog(done_steps, total_steps, format!("Applying Decal '{}'...", dec.name));
                let pack = AlphaConsoleDecalPack {
                    name: dec.name.clone(),
                    body_id: None,
                    skin_id: None,
                    diffuse_base_img: dec.diffuse_base_png_b64.as_deref().and_then(decode_b64_png_to_rgba),
                    skin_img: dec.skin_png_b64.as_deref().and_then(decode_b64_png_to_rgba),
                    mask_img: dec.mask_png_b64.as_deref().and_then(decode_b64_png_to_rgba),
                    chassis_diffuse_img: None,
                    source_label: "Preset".into(),
                };
                let ap = if dec.target_asset_path.is_empty() { None } else { Some(dec.target_asset_path.as_str()) };
                let fin_opt = dec.finish_id.as_deref().map(DecalPaintFinish::from_id);
                match inject_alphaconsole_decal_with_options(&cdir, &dec.target_pkg, ap, &pack, dec.preferred_donor_pkg.as_deref(), fin_opt, dec.cover_glass) {
                    Ok(_) => {
                        applied_recs.push(ActiveSwapRecord {
                            target_pkg: dec.target_pkg.clone(),
                            donor_desc: dec.name.clone(),
                            target_desc: dec.target_desc.clone(),
                            kind: "DECAL".into(),
                            slot: "Decal".into(),
                            donor_pkg: String::new(),
                            donor_asset_path: String::new(),
                            target_asset_path: dec.target_asset_path.clone(),
                            paint_hex: None,
                            paint_name: fin_opt.map(|f| f.label().to_string()),
                            strip_paint: false,
                            ..Default::default()
                        });
                        studio_delta.decal = Some(ActiveCustomDecalRef {
                            name: dec.name.clone(),
                            target_pkg: dec.target_pkg.clone(),
                            target_desc: dec.target_desc.clone(),
                            target_asset_path: dec.target_asset_path.clone(),
                            preferred_donor_pkg: dec.preferred_donor_pkg.clone(),
                            skin_file: pack.skin_img.as_ref().and_then(|im| save_studio_png_file("decal_skin.png", im, 2048)),
                            diffuse_base_file: pack.diffuse_base_img.as_ref().and_then(|im| save_studio_png_file("decal_base.png", im, 2048)),
                            mask_file: pack.mask_img.as_ref().and_then(|im| save_studio_png_file("decal_mask.png", im, 2048)),
                            finish_id: dec.finish_id.clone(),
                            cover_glass: dec.cover_glass,
                        });
                    }
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref pfp) = pr_cl.custom_pfp {
                emit_prog(done_steps, total_steps, format!("Applying Avatar '{}'...", pfp.border_desc));
                if let Some(img) = decode_b64_png_to_rgba(&pfp.image_png_b64) {
                    match inject_custom_pfp(&cdir, &pfp.border_pkg, &img) {
                        Ok(_) => {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: pfp.border_pkg.clone(),
                                donor_desc: "Custom PFP".into(),
                                target_desc: pfp.border_desc.clone(),
                                kind: "PFP".into(),
                                slot: "Avatar Border".into(),
                                donor_pkg: String::new(),
                                donor_asset_path: String::new(),
                                target_asset_path: String::new(),
                                paint_hex: None,
                                paint_name: None,
                                strip_paint: false,
                                ..Default::default()
                            });
                            if let Some(f) = save_studio_png_file("pfp.png", &img, 1024) {
                                studio_delta.pfp = Some(ActiveCustomPfpRef {
                                    border_pkg: pfp.border_pkg.clone(),
                                    border_desc: pfp.border_desc.clone(),
                                    image_file: f,
                                });
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref ban) = pr_cl.custom_banner {
                emit_prog(done_steps, total_steps, format!("Applying Banner '{}'...", ban.banner_desc));
                if let Some(img) = decode_b64_png_to_rgba(&ban.image_png_b64) {
                    let final_img = if ban.bake_name {
                        bake_name_onto_banner(&img, &ban.player_name)
                    } else {
                        img.clone()
                    };
                    match inject_custom_banner(&cdir, &ban.banner_pkg, &final_img) {
                        Ok(_) => {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: ban.banner_pkg.clone(),
                                donor_desc: "Custom Banner".into(),
                                target_desc: ban.banner_desc.clone(),
                                kind: "BANNER".into(),
                                slot: "Player Banner".into(),
                                donor_pkg: String::new(),
                                donor_asset_path: String::new(),
                                target_asset_path: String::new(),
                                paint_hex: None,
                                paint_name: None,
                                strip_paint: false,
                                ..Default::default()
                            });
                            if let Some(f) = save_studio_png_file("banner.png", &img, 840) {
                                studio_delta.banner = Some(ActiveCustomBannerRef {
                                    banner_pkg: ban.banner_pkg.clone(),
                                    banner_desc: ban.banner_desc.clone(),
                                    image_file: f,
                                    player_name: ban.player_name.clone(),
                                    bake_name: ban.bake_name,
                                });
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref ball) = pr_cl.custom_ball {
                emit_prog(done_steps, total_steps, format!("Applying Match Ball '{}'...", ball.name));
                if let Some(diff_img) = decode_b64_png_to_rgba(&ball.diffuse_png_b64) {
                    let pack = AlphaConsoleBallPack {
                        name: ball.name.clone(),
                        group: String::new(),
                        diffuse_img: diff_img,
                        normal_img: ball.normal_png_b64.as_deref().and_then(decode_b64_png_to_rgba),
                        mask_img: ball.mask_png_b64.as_deref().and_then(decode_b64_png_to_rgba),
                        source_label: "Preset".into(),
                    };
                    match inject_custom_ball_all_modes(&cdir, &pack, ball.include_mutators) {
                        Ok((_, mod_pkgs)) => {
                            for mpkg in mod_pkgs {
                                applied_recs.push(ActiveSwapRecord {
                                    target_pkg: mpkg.clone(),
                                    donor_desc: ball.name.clone(),
                                    target_desc: if mpkg.contains("Mutator") { "Mutator Balls".into() } else { "Match Ball".into() },
                                    kind: "BALL".into(),
                                    slot: String::new(),
                                    donor_pkg: String::new(),
                                    donor_asset_path: String::new(),
                                    target_asset_path: String::new(),
                                    paint_hex: None,
                                    paint_name: None,
                                    strip_paint: false,
                                    ..Default::default()
                                });
                            }
                            if let Some(df) = save_studio_png_file("ball_diffuse.png", &pack.diffuse_img, 2048) {
                                studio_delta.ball = Some(ActiveCustomBallRef {
                                    name: ball.name.clone(),
                                    diffuse_file: df,
                                    normal_file: pack.normal_img.as_ref().and_then(|im| save_studio_png_file("ball_normal.png", im, 2048)),
                                    mask_file: pack.mask_img.as_ref().and_then(|im| save_studio_png_file("ball_mask.png", im, 2048)),
                                    include_mutators: ball.include_mutators,
                                });
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref hud) = pr_cl.custom_hud {
                emit_prog(done_steps, total_steps, format!("Applying HUD '{}'...", hud.preset_name));
                let result = if review.is_some() {
                    rl_swapper::studio_builders::build_hud_only(&cdir, hud)
                        .map(|(msg, packages)| (msg, packages, Vec::new()))
                } else {
                    build_custom_hud_with_legacy(&cdir, hud)
                };
                match result {
                    Ok((_, pkgs, legacy_cleared)) => {
                        actually_cleared.extend(legacy_cleared);
                        for hp in pkgs {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: hp.clone(),
                                donor_desc: hud.preset_name.clone(),
                                target_desc: hp,
                                kind: "HUD".into(),
                                slot: String::new(),
                                donor_pkg: String::new(),
                                donor_asset_path: String::new(),
                                target_asset_path: String::new(),
                                paint_hex: None,
                                paint_name: None,
                                strip_paint: false,
                                ..Default::default()
                            });
                        }
                        studio_delta.hud = Some(hud.clone());
                    }
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref gcfg) = pr_cl.graphics_cfg {
                emit_prog(done_steps, total_steps, "Applying Graphics INI...".into());
                match apply_graphics_ini_settings(gcfg, gfx_lock_ro) {
                    Ok(_) => {
                        applied_recs.push(ActiveSwapRecord {
                            target_pkg: "TASystemSettings.ini".into(),
                            donor_desc: gcfg.preset_label.clone(),
                            target_desc: "Graphics (TASystemSettings.ini)".into(),
                            kind: "GRAPHICS".into(),
                            slot: "Config".into(),
                            ..Default::default()
                        });
                        studio_delta.graphics_synced = true;
                    }
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref icfg) = pr_cl.input_cfg {
                emit_prog(done_steps, total_steps, "Applying Controls INI...".into());
                match apply_input_ini_settings(icfg, inp_lock_ro) {
                    Ok(_) => {
                        applied_recs.push(ActiveSwapRecord {
                            target_pkg: "TAInput.ini".into(),
                            donor_desc: "Custom Controls".into(),
                            target_desc: "Controls (TAInput.ini)".into(),
                            kind: "CONTROLS".into(),
                            slot: "Config".into(),
                            ..Default::default()
                        });
                        studio_delta.input_synced = true;
                    }
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref fl) = pr_cl.custom_flag {
                emit_prog(done_steps, total_steps, format!("Applying Flag '{}'...", fl.antenna_desc));
                if let Some(img) = decode_b64_png_to_rgba(&fl.image_png_b64) {
                    let cat_item = CatalogItem {
                        id: 0,
                        product: fl.antenna_desc.clone(),
                        slot: "Antenna".into(),
                        asset_package: fl.antenna_pkg.clone(),
                        asset_path: fl.antenna_asset_path.clone(),
                        quality: String::new(),
                    };
                    match inject_custom_antenna_flag(&cdir, &cat_item, &img) {
                        Ok(_) => {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: fl.antenna_pkg.clone(),
                                donor_desc: "Custom Flag".into(),
                                target_desc: fl.antenna_desc.clone(),
                                kind: "FLAG".into(),
                                slot: "Antenna".into(),
                                target_asset_path: fl.antenna_asset_path.clone(),
                                ..Default::default()
                            });
                            if let Some(f) = save_studio_png_file("flag.png", &img, 2048) {
                                studio_delta.flag = Some(ActiveCustomFlagRef {
                                    antenna_pkg: fl.antenna_pkg.clone(),
                                    antenna_desc: fl.antenna_desc.clone(),
                                    antenna_asset_path: fl.antenna_asset_path.clone(),
                                    image_file: f,
                                });
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref ld) = pr_cl.custom_loading {
                emit_prog(done_steps, total_steps, format!("Applying Loading Screen '{}'...", ld.target_desc));
                if let Some(img) = decode_b64_png_to_rgba(&ld.image_png_b64) {
                    match inject_custom_loading_screen(&cdir, &ld.target_pkg, &img) {
                        Ok((_, mod_pkgs)) => {
                            for mp in mod_pkgs {
                                applied_recs.push(ActiveSwapRecord {
                                    target_pkg: mp,
                                    donor_desc: "Custom Loading Screen".into(),
                                    target_desc: ld.target_desc.clone(),
                                    kind: "LOADING".into(),
                                    ..Default::default()
                                });
                            }
                            if let Some(f) = save_studio_png_file("loading.png", &img, 2048) {
                                studio_delta.loading = Some(ActiveCustomLoadingRef {
                                    target_pkg: ld.target_pkg.clone(),
                                    target_desc: ld.target_desc.clone(),
                                    image_file: f,
                                });
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(ref sk) = pr_cl.custom_sky {
                let sky_base = done_steps;
                if let Some(img) = decode_b64_png_to_rgba(&sk.image_png_b64) {
                    match inject_custom_sky_batch_with_mapping(
                        &cdir,
                        &sk.target_pkgs,
                        &img,
                        sk.brightness,
                        sk.hide_clouds,
                        sk.match_lighting,
                        sk.mapping_mode,
                        |idx, _tot, title| {
                            emit_prog(
                                sky_base + idx,
                                total_steps,
                                format!("Applying Skybox: {}", title),
                            );
                        },
                    ) {
                        Ok((succ, companions, skips)) => {
                            // Push companion lighting UPKs BEFORE primary skybox UPKs so primary skybox
                            // sits on top of swap_history and Undo restores both together.
                            for (title, pkg) in &companions {
                                applied_recs.push(ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: sk.label.clone(),
                                    target_desc: title.clone(),
                                    kind: "SKY".into(),
                                    slot: "Arena Lighting".into(),
                                    ..Default::default()
                                });
                            }
                            for (title, pkg) in &succ {
                                if !sk.match_lighting && !clean_first {
                                    if let Some(comp) = sky_lighting_companion_pkg(pkg) {
                                        let comp_p = cdir.join(comp);
                                        if package_needs_restore(&comp_p) {
                                            if restore_or_verify(&comp_p) {
                                                actually_cleared.push(comp.to_string());
                                            } else {
                                                err_list.push(format!("Could not restore lighting for {comp}"));
                                            }
                                        }
                                    }
                                }
                                applied_recs.push(ActiveSwapRecord {
                                    target_pkg: pkg.clone(),
                                    donor_desc: sk.label.clone(),
                                    target_desc: title.clone(),
                                    kind: "SKY".into(),
                                    slot: "Arena Skybox".into(),
                                    ..Default::default()
                                });
                            }
                            if !succ.is_empty() {
                                if let Some(f) = save_studio_png_file("sky.png", &img, 4096) {
                                    studio_delta.sky = Some(ActiveCustomSkyRef {
                                        label: sk.label.clone(),
                                        target_pkgs: succ,
                                        image_file: f,
                                        brightness: sk.brightness,
                                        hide_clouds: sk.hide_clouds,
                                        match_lighting: sk.match_lighting,
                                        mapping_mode: sk.mapping_mode,
                                    });
                                }
                            }
                            if review.is_some() {
                                err_list.extend(skips);
                            } else if !skips.is_empty() && applied_recs.iter().all(|r| r.kind != "SKY") {
                                err_list.push(skips[0].clone());
                            }
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps = sky_base + sky_steps;
            }

            for ca in &pr_cl.custom_audio {
                emit_prog(done_steps, total_steps, format!("Applying Audio '{}'...", ca.target_desc));
                if ca.muted {
                    let res = if !ca.target_wem_ids.is_empty() {
                        mute_bnk_wems(&cdir, &ca.target_bnk, &ca.target_wem_ids)
                    } else {
                        mute_bnk_bank(&cdir, &ca.target_bnk)
                    };
                    match res {
                        Ok(_) => {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: ca.target_bnk.clone(),
                                donor_desc: ca.display_name.clone(),
                                target_desc: ca.target_desc.clone(),
                                kind: "AUDIO".into(),
                                slot: ca.category.clone(),
                                ..Default::default()
                            });
                            studio_delta.custom_audio_add.push(ActiveCustomAudioEntry {
                                target_bnk: ca.target_bnk.clone(),
                                target_desc: ca.target_desc.clone(),
                                category: ca.category.clone(),
                                source_file: String::new(),
                                display_name: ca.display_name.clone(),
                                stream_index: ca.stream_index,
                                target_wem_ids: ca.target_wem_ids.clone(),
                                edits: ca.edits,
                                muted: true,
                            });
                        }
                        Err(e) => err_list.push(e),
                    }
                    if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                    done_steps += 1;
                    continue;
                }
                let resolved_dst: Option<PathBuf> = if let Some(ref direct) = ca.source_file {
                    let dp = PathBuf::from(direct);
                    if dp.is_file() {
                        Some(dp)
                    } else {
                        err_list.push(format!("Custom audio source file missing: {}", dp.display()));
                        None
                    }
                } else if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(ca.audio_b64.trim()) {
                    let ext_raw = ca.ext.trim().trim_start_matches('.').to_ascii_lowercase();
                    let ext = match ext_raw.as_str() {
                        "wav" | "mp3" | "ogg" | "flac" | "wem" => ext_raw.as_str(),
                        _ => "wav",
                    };
                    match store_audio_clip(&ca.display_name, ext, &raw) {
                        Ok(path) => Some(path),
                        Err(e) => { err_list.push(e); None }
                    }
                } else {
                    err_list.push(format!("Invalid audio data for {}", ca.display_name));
                    None
                };
                if let Some(dst_path) = resolved_dst {
                    let res = if !ca.target_wem_ids.is_empty() {
                        inject_custom_sound_into_bnk_wems(
                            &cdir,
                            &ca.target_bnk,
                            &dst_path,
                            &ca.target_wem_ids,
                            Some(&ca.edits),
                        )
                    } else {
                        inject_custom_sound_into_bnk_with_edits(
                            &cdir,
                            &ca.target_bnk,
                            &dst_path,
                            ca.stream_index,
                            Some(&ca.edits),
                        )
                    };
                    match res {
                        Ok(_) => {
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: ca.target_bnk.clone(),
                                donor_desc: format!("Custom: {}", ca.display_name),
                                target_desc: ca.target_desc.clone(),
                                kind: "AUDIO".into(),
                                slot: ca.category.clone(),
                                ..Default::default()
                            });
                            studio_delta.custom_audio_add.push(ActiveCustomAudioEntry {
                                target_bnk: ca.target_bnk.clone(),
                                target_desc: ca.target_desc.clone(),
                                category: ca.category.clone(),
                                source_file: dst_path.to_string_lossy().to_string(),
                                display_name: ca.display_name.clone(),
                                stream_index: ca.stream_index,
                                target_wem_ids: ca.target_wem_ids.clone(),
                                edits: ca.edits,
                                muted: false,
                            });
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let (Some(te), Some(arc)) = (&pr_cl.text_edits, prepared_text) {
                emit_prog(done_steps, total_steps, format!("Applying Game Text ({})...", te.target_bin));
                match save_coalesced_to_cooked(&cdir, &te.target_bin, &arc) {
                    Ok(_) => {
                        applied_recs.push(ActiveSwapRecord {
                            target_pkg: te.target_bin.clone(),
                            donor_desc: "Custom Game Text".into(),
                            target_desc: te.target_bin.clone(),
                            kind: "TEXT".into(),
                            slot: "Localization".into(),
                            ..Default::default()
                        });
                        studio_delta.text_edits = Some(te.clone());
                    }
                    Err(e) => err_list.push(e),
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }

            if let Some(entry) = workshop {
                emit_prog(done_steps, total_steps, "Loading Workshop Map...".into());
                {
                    match load_workshop_map_into_underpass_with_extras(&cdir, &entry) {
                        Ok((_, missing, extras)) => {
                            if review.is_some() && !missing.is_empty() {
                                err_list.push(format!("Missing Workshop dependencies · {}", missing.join(", ")));
                            }
                            studio_delta.workshop_extras_add.extend(extras);
                            let canonical_id = entry.id.clone();
                            applied_recs.push(ActiveSwapRecord {
                                target_pkg: WORKSHOP_SAFE_SLOT.into(),
                                donor_desc: entry.name,
                                target_desc: "Underpass".into(),
                                kind: "WORKSHOP".into(),
                                slot: String::new(),
                                donor_pkg: String::new(),
                                donor_asset_path: String::new(),
                                target_asset_path: String::new(),
                                paint_hex: None,
                                paint_name: None,
                                strip_paint: false,
                                ..Default::default()
                            });
                            studio_delta.workshop_map_id = Some(canonical_id);
                        }
                        Err(e) => err_list.push(e),
                    }
                }
                if let Some(run) = &mut review { run.record(applied_recs.len(), &mut err_list); }
                done_steps += 1;
            }
            if total_steps > 0 {
                emit_prog(done_steps.min(total_steps), total_steps, "Clearing Rocket League cache...".into());
            }

            clear_rl_texture_cache();
            if clean_first && review.as_ref().is_some_and(|run| run.saved()) && err_list.is_empty() {
                studio_delta.active_preset_name = Some(pr_cl.name.clone());
            } else if refresh_updated_backups && err_list.is_empty() {
                studio_delta.active_preset_name = previous_preset;
            }
            studio_delta.preset_report = review.map(|run| run.finish(&actually_cleared, &cleanup_note));
            let applied_cnt = applied_recs.len();
            let _ = tx.send(WorkerEvent::OperationDone {
                success: err_list.is_empty(),
                message: if let Some(report) = &studio_delta.preset_report {
                    report.summary()
                } else if err_list.is_empty() {
                    if refresh_updated_backups {
                        format!("Re-applied {} active swap(s) cleanly{cleanup_note}", applied_cnt)
                    } else {
                        format!("Applied '{}'{cleanup_note}", pr_cl.name)
                    }
                } else {
                    err_list.join("; ")
                },
                swapped_pkgs: applied_recs,
                cleared_pkgs: actually_cleared,
                studio_delta: Some(Box::new(studio_delta)),
            });
        });
    }


    pub(crate) fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|df| df.path.clone())
                .collect()
        });
        for p in dropped {
            match classify_dropped_file(&p) {
                DroppedFileKind::WorkshopMap => match import_workshop_file_or_zip(&p, None, None) {
                    Ok(entry) => {
                        self.workshop_library = list_library_maps();
                        if let Some(pos) = self.workshop_library.iter().position(|e| e.id == entry.id) {
                            self.workshop_selected_idx = pos;
                        }
                        self.workshop_selected_online_idx = None;
                        self.workshop_local_thumb = (String::new(), None);
                        self.workshop_missing_deps = scan_upk_external_dependencies(
                            &get_workshop_library_dir().join(&entry.id).join(&entry.map_file_rel),
                            Path::new(&self.cooked_dir),
                        );
                        self.active_tab = ActiveTab::Workshop;
                        self.status_is_error = false;
                        self.status_text = format!("Imported Workshop map '{}'", entry.name);
                    }
                    Err(e) => {
                        self.status_is_error = true;
                        self.status_text = e;
                    }
                },
                DroppedFileKind::PresetJson => self.import_preset_file(&p),
                DroppedFileKind::DecalOrBallPack => {
                    let is_rldecal = p
                        .extension()
                        .and_then(|s| s.to_str())
                        .map_or(false, |e| e.eq_ignore_ascii_case("rldecal"));
                    if is_rldecal {
                        self.active_tab = ActiveTab::Decals;
                        self.import_decal_file(&p);
                    } else if self.active_tab == ActiveTab::MatchBall {
                        self.import_ball_file(&p);
                    } else if parse_alphaconsole_decal_source(&p).is_ok() {
                        self.active_tab = ActiveTab::Decals;
                        self.import_decal_file(&p);
                    } else if parse_alphaconsole_ball_source(&p).is_ok() {
                        self.active_tab = ActiveTab::MatchBall;
                        self.import_ball_file(&p);
                    } else {
                        self.active_tab = ActiveTab::Decals;
                        self.import_decal_file(&p);
                    }
                }
                DroppedFileKind::ImageAsset => match self.active_tab {
                    ActiveTab::AvatarPfp => match image::open(&p) {
                        Ok(im) => {
                            let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                            self.open_image_cropper(ctx, CropTarget::Pfp, Some(p), im.to_rgba8(), fname);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = format!("Could not load dropped PFP image: {e}");
                        }
                    },
                    ActiveTab::Banner => match image::open(&p) {
                        Ok(im) => {
                            let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                            self.open_image_cropper(ctx, CropTarget::Banner, Some(p), im.to_rgba8(), fname);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = format!("Could not load dropped Banner image: {e}");
                        }
                    },
                    ActiveTab::MatchBall => self.import_ball_file(&p),
                    ActiveTab::FlagsAndLoading => match image::open(&p) {
                        Ok(im) => {
                            let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                            let ct = if self.fl_mode == 1 {
                                CropTarget::LoadingScreen
                            } else {
                                CropTarget::Flag
                            };
                            self.open_image_cropper(ctx, ct, Some(p), im.to_rgba8(), fname);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = format!("Could not load dropped image: {e}");
                        }
                    },
                    ActiveTab::Skyboxes => match image::open(&p) {
                        Ok(im) => {
                            let rgba = im.to_rgba8();
                            let lbl = p
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Custom Sky")
                                .to_string();
                            let _ = save_custom_image_to_library("Skies", &lbl, &rgba);
                            self.saved_skies_at = None;
                            self.sky_custom_img = Some(rgba);
                            self.sky_label = lbl.clone();
                            self.sky_mapping_mode = SkyMappingMode::DomeCap;
                            self.sky_preview_dirty = true;
                            self.status_is_error = false;
                            self.status_text = format!("Loaded custom skybox '{}'", lbl);
                        }
                        Err(e) => {
                            self.status_is_error = true;
                            self.status_text = format!("Could not load dropped skybox image: {e}");
                        }
                    },
                    _ => {
                        self.active_tab = ActiveTab::Decals;
                        self.import_decal_file(&p);
                    }
                },
                DroppedFileKind::Unsupported => {
                    self.status_is_error = true;
                    self.status_text = format!(
                        "Unsupported dropped file: {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
            }
        }
    }

    pub(crate) fn ensure_decal_target_cache(&mut self) {
        let q_low = self.decal_target_search.to_lowercase();
        let key = (q_low.clone(), self.decal_car_label, self.decal_filter_car_only);
        if self.cache_decal_key.as_ref() == Some(&key) {
            return;
        }
        let mut matches: Vec<(u8, usize)> = self
            .items_by_slot
            .get("Decal")
            .map(|list| {
                list.iter()
                    .enumerate()
                    .filter(|(_, d)| {
                        let car_ok = !self.decal_filter_car_only
                            || detect_car_uv_label(&format!("{} {}", d.product, d.asset_package))
                                == Some(self.decal_car_label);
                        let q_ok = q_low.is_empty()
                            || contains_case_insensitive_low(&d.product, &q_low)
                            || contains_case_insensitive_low(&d.asset_package, &q_low)
                            || contains_case_insensitive_low(&d.asset_path, &q_low);
                        car_ok && q_ok
                    })
                    .map(|(i, d)| {
                        let pkg_low = d.asset_package.to_lowercase();
                        let prod_low = d.product.to_lowercase();
                        let tier = if pkg_low.ends_with("_stripes_sf.upk") {
                            0u8
                        } else if prod_low.ends_with(": stripes")
                            || prod_low.ends_with(": flames")
                            || prod_low.ends_with(": lightning")
                            || prod_low.ends_with(": stars")
                            || prod_low.ends_with(": wings")
                            || prod_low.ends_with(": tech")
                            || prod_low.ends_with(": skulls")
                        {
                            1u8
                        } else if pkg_low.starts_with("skin_") {
                            2u8
                        } else {
                            3u8
                        };
                        (tier, i)
                    })
                    .collect()
            })
            .unwrap_or_default();
        matches.sort_by_key(|&(tier, idx)| (tier, idx));
        self.cached_decal_idxs = matches.into_iter().map(|(_, i)| i).collect();
        self.cache_decal_key = Some(key);
    }

    pub(crate) fn apply_selected_ac_decal_pack(&mut self) {
        if let Some(pack) = self.ac_decal_packs.get(self.ac_decal_idx).cloned() {
            self.decal_diffuse_base_img = pack.diffuse_base_img.clone();
            self.decal_custom_img = pack.skin_img.or(pack.diffuse_base_img);
            self.decal_mask_img = pack.mask_img;
            self.decal_finish_override = None;
            self.decal_cover_glass = false;
            self.decal_custom_path = format!("{} ({})", pack.name, pack.source_label);

            if let Some(bid) = pack.body_id {
                if let Some(body_item) = find_item_by_id_in_slots(&self.items_by_slot, bid) {
                    if let Some(lbl) = detect_car_uv_label(&format!("{} {}", body_item.product, body_item.asset_package)) {
                        self.decal_car_label = lbl;
                    }
                }
            }
            let mut matched_skin = false;
            if let Some(sid) = pack.skin_id {
                if let Some(skin_item) = find_item_by_id_in_slots(&self.items_by_slot, sid) {
                    matched_skin = true;
                    if let Some(lbl) = detect_car_uv_label(&format!("{} {}", skin_item.product, skin_item.asset_package)) {
                        self.decal_car_label = lbl;
                    }
                    self.decal_target_search.clear();
                    self.cache_decal_key = None;
                    self.ensure_decal_target_cache();
                    let decal_list = self.items_by_slot.get("Decal");
                    if let Some(pos) = self.cached_decal_idxs.iter().position(|&raw_i| {
                        decal_list.and_then(|l| l.get(raw_i)).map_or(false, |d| {
                            d.id == sid || d.asset_package.eq_ignore_ascii_case(&skin_item.asset_package)
                        })
                    }) {
                        self.decal_target_idx = pos;
                    } else {
                        self.decal_target_idx = 0;
                    }
                }
            }
            if !matched_skin {
                self.cache_decal_key = None;
                self.ensure_decal_target_cache();
                self.decal_target_idx = 0;
            }
            self.decal_preview_dirty = true;
            save_custom_decal_to_library(&self.ac_decal_packs[self.ac_decal_idx], self.decal_car_label);
            self.saved_decals_at = None;
            self.status_is_error = false;
            self.status_text = format!("Loaded decal '{}' (saved to Custom Items/Decals)", pack.name);
        }
    }

    pub(crate) fn apply_selected_ac_ball_pack(&mut self) {
        if let Some(pack) = self.ac_ball_packs.get(self.ac_ball_idx).cloned() {
            save_custom_ball_to_library(&pack);
            self.saved_balls_at = None;
            self.ball_custom_img = Some(pack.diffuse_img);
            self.ball_normal_img = pack.normal_img;
            self.ball_mask_img = pack.mask_img;
            self.ball_custom_path = format!("{} ({})", pack.name, pack.source_label);
            self.ball_orb_dirty = true;
            self.status_is_error = false;
            self.status_text = format!("Loaded ball '{}' (saved to Custom Items/Balls)", pack.name);
        }
    }

    pub(crate) fn ensure_car_mesh_loaded(&mut self, car_label: &str) {
        if self.decal_meshes.contains_key(car_label) || self.decal_failed_meshes.contains(car_label) {
            return;
        }
        match load_car_body_mesh(Path::new(&self.cooked_dir), car_label) {
            Ok(m) => {
                self.decal_meshes.insert(car_label.to_string(), m);
            }
            Err(_) => {
                self.decal_failed_meshes.insert(car_label.to_string());
            }
        }
    }

    pub(crate) fn import_decal_file(&mut self, p: &Path) {
        if p.extension()
            .and_then(|s| s.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("rldecal"))
        {
            if let Ok(txt) = fs::read_to_string(p) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(txt.trim_start_matches('\u{feff}')) {
                    if let Some(b) = v.get("body").and_then(|x| x.as_str()) {
                        if let Some(lbl) = detect_car_uv_label(b) {
                            self.decal_car_label = lbl;
                            self.cache_decal_key = None;
                        }
                    }
                }
            }
            let car = self.decal_car_label;
            self.ensure_car_mesh_loaded(car);
            let mesh_ref = self.decal_meshes.get(car);
            match import_decal_project(p, mesh_ref) {
                Ok((design, uv_opt)) => {
                    self.ac_decal_packs.clear();
                    if let Some(lbl) = detect_car_uv_label(&design.body) {
                        self.decal_car_label = lbl;
                        self.cache_decal_key = None;
                    }
                    self.decal_finish_override = Some(DecalPaintFinish::from_id(&design.finish));
                    self.decal_cover_glass = design.cover_glass;
                    self.decal_primary_rgb = design.base_color;
                    self.decal_accent_rgb = design.accent_color;
                    if let Some(uv) = uv_opt {
                        self.decal_custom_img = Some(uv);
                    }
                    self.decal_diffuse_base_img = None;
                    self.decal_mask_img = None;
                    self.decal_custom_path = design.name.clone();
                    self.decal_preview_dirty = true;
                    self.status_is_error = false;
                    self.status_text = format!("Loaded decal project '{}'", design.name);
                }
                Err(e) => {
                    self.status_is_error = true;
                    self.status_text = e;
                }
            }
            return;
        }

        match parse_alphaconsole_decal_source(p) {
            Ok(packs) => {
                self.ac_decal_packs = packs;
                self.ac_decal_idx = 0;
                self.apply_selected_ac_decal_pack();
            }
            Err(e) => {
                self.status_is_error = true;
                self.status_text = e;
            }
        }
    }

    pub(crate) fn import_ball_file(&mut self, p: &Path) {
        match parse_alphaconsole_ball_source(p) {
            Ok(packs) => {
                self.ac_ball_packs = packs;
                self.ac_ball_idx = 0;
                self.apply_selected_ac_ball_pack();
            }
            Err(e) => {
                self.status_is_error = true;
                self.status_text = e;
            }
        }
    }
}

