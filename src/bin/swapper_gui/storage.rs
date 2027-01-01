//! Durable UI state and recovery. The primary file is always published last.
use super::*;
use std::io::{self, Write};

#[derive(Default)]
pub(super) struct Storage {
    error: Option<String>,
    notice: Option<(&'static str, String)>,
    close_pending: bool,
    closing: bool,
    // If startup could not read the file, never replace it with a default state.
    startup_error: Option<String>,
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot read {} · {e}", path.display())),
    }
}

fn last_good(path: &Path) -> PathBuf {
    path.with_file_name("state.previous.json")
}

fn preserve_bad_file(path: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let hash = rl_swapper::upk_engine::sha256_bytes(bytes);
    let dst = path.with_extension(format!("damaged-{}.json", &hash[..16]));
    match read_optional(&dst)? {
        Some(existing) if existing != bytes => {
            return Err(format!("Recovery file already exists at {}", dst.display()))
        }
        Some(_) => (),
        None => atomic_write_bytes(&dst, bytes)?,
    }
    Ok(dst)
}

impl Storage {
    pub(super) fn load(path: &Path, legacy: &Path) -> (AppPersistentState, Self) {
        let mut store = Self::default();
        let mut issue = None;
        for (index, candidate) in [path, &last_good(path), legacy].into_iter().enumerate() {
            let bytes = match read_optional(candidate) {
                Ok(Some(data)) => data,
                Ok(None) => continue,
                Err(e) => {
                    if index == 0 {
                        store.startup_error = Some(e.clone());
                    }
                    issue.get_or_insert(e);
                    continue;
                }
            };
            match serde_json::from_slice::<AppPersistentState>(&bytes) {
                Ok(state) => {
                    if index == 1 || issue.is_some() {
                        store.notice = Some((
                            "Recovered app settings. Check your loadout and Backups.",
                            format!("Loaded {}", candidate.display()),
                        ));
                    }
                    return (state, store);
                }
                Err(e) => {
                    issue.get_or_insert(format!("Cannot read {} · {e}", candidate.display()));
                }
            }
        }
        if let Some(e) = issue {
            store.notice = Some(("Started with defaults. Check Backups before restoring.", e));
        }
        (AppPersistentState::default(), store)
    }

    fn write(&mut self, path: &Path, state: &AppPersistentState) -> Result<(), String> {
        if let Some(e) = &self.startup_error {
            return Err(format!(
                "{e}. Restart after restoring access to your settings."
            ));
        }
        let bytes = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
        let backup = last_good(path);
        let previous = read_optional(path)?;
        let recovery = read_optional(&backup)?;
        let recovery_valid = recovery
            .as_deref()
            .is_some_and(|b| serde_json::from_slice::<AppPersistentState>(b).is_ok());
        if let Some(bad) = recovery.as_deref().filter(|_| !recovery_valid) {
            let preserved = preserve_bad_file(&backup, bad)?;
            self.notice = Some((
                "Rebuilt the settings backup and kept a copy of the damaged file.",
                preserved.display().to_string(),
            ));
        }
        let mut rotated = false;
        if let Some(old) = previous.as_ref() {
            if serde_json::from_slice::<AppPersistentState>(old).is_ok() {
                if old != &bytes || !recovery_valid {
                    atomic_write_bytes(&backup, old)?;
                    rotated = true;
                }
                if old == &bytes {
                    return Ok(());
                }
            } else {
                let preserved = preserve_bad_file(path, old)?;
                self.notice = Some((
                    "Kept a copy of the unreadable settings file. Check Backups.",
                    preserved.display().to_string(),
                ));
            }
        }
        if !rotated && !recovery_valid {
            atomic_write_bytes(&backup, &bytes)?;
        }
        atomic_write_bytes(path, &bytes)
    }

    fn persist(&mut self, path: &Path, state: &AppPersistentState) {
        self.error = self.write(path, state).err();
    }

    fn should_delay_close(&self, writing: bool, dirty: bool) -> bool {
        !self.closing && (writing || dirty || self.error.is_some())
    }
}

impl RLSwapperGui {
    /// Check both before downloading and just before a restart can be scheduled.
    pub(crate) fn update_restart_blocker(&self) -> Option<&'static str> {
        if self.is_busy || self.rl_restarting {
            Some("Wait for the current operation to finish before installing.")
        } else if self.coalesced_dirty {
            Some("Apply or discard unsaved Game Text edits before installing.")
        } else if self.storage.error.is_some() || self.storage.startup_error.is_some() {
            Some("Resolve the app settings error before installing.")
        } else if self.review.open() {
            Some("Finish reviewing the preset before installing.")
        } else {
            None
        }
    }

    pub(crate) fn save_state(&mut self) {
        self.storage.persist(&state_file_path(), &self.state);
    }

    pub(super) fn show_storage_status(&mut self, ctx: &egui::Context) {
        let writing = self.is_busy || self.update_downloading || self.rl_restarting;
        let dirty = self.coalesced_dirty;
        if ctx.input(|i| i.viewport().close_requested())
            && self.storage.should_delay_close(writing, dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.storage.close_pending = true;
        }
        if self.storage.close_pending && !writing && !dirty && self.storage.error.is_none() {
            if self.status_is_error {
                self.storage.close_pending = false;
            } else {
                self.storage.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.storage.close_pending
            || self.storage.notice.is_some()
            || self.storage.error.is_some()
            || self.storage.startup_error.is_some()
        {
            egui::TopBottomPanel::top("storage_warning")
                .resizable(false)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(error) = self
                            .storage
                            .error
                            .as_ref()
                            .or(self.storage.startup_error.as_ref())
                        {
                            ui.colored_label(CORAL, "App settings could not be saved.")
                                .on_hover_text(error);
                            if self.storage.startup_error.is_none()
                                && ui
                                    .add_enabled(!writing, pill_button("Retry save", MINT))
                                    .clicked()
                            {
                                self.save_state();
                            }
                            if ui.add(pill_button("Open Config", TEXT_SECONDARY)).clicked() {
                                let _ = std::process::Command::new("explorer")
                                    .arg(get_config_dir())
                                    .spawn();
                            }
                        } else if let Some((note, details)) = self.storage.notice.as_ref() {
                            ui.colored_label(LEMON, *note).on_hover_text(details);
                            if ui.add(pill_button("Dismiss", TEXT_SECONDARY)).clicked() {
                                self.storage.notice = None;
                            }
                        }
                        if self.storage.close_pending {
                            if writing {
                                ui.colored_label(
                                    LEMON,
                                    "Waiting for this operation to finish before closing.",
                                );
                            } else {
                                let warning = if dirty {
                                    "Game Text has unsaved edits."
                                } else {
                                    "App settings are unsaved."
                                };
                                ui.colored_label(LEMON, warning);
                                if ui.add(pill_button("Close without saving", CORAL)).clicked() {
                                    self.storage.closing = true;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                            if ui.add(pill_button("Keep open", TEXT_SECONDARY)).clicked() {
                                self.storage.close_pending = false;
                            }
                        }
                    });
                });
        }
    }
}

/// A second writer would have stale in-memory backup records and loadout history.
/// Keep the OS lock until exit. A crash automatically releases it.
pub(super) fn acquire_instance(path: &Path) -> io::Result<Option<fs::File>> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => {
            file.set_len(0)?;
            writeln!(file, "{}", std::process::id())?;
            Ok(Some(file))
        }
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(windows)]
pub(super) fn focus_existing() -> bool {
    use winapi::um::winuser::{FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    let title: Vec<u16> = "RL Swapper".encode_utf16().chain([0]).collect();
    // SAFETY: the title buffer outlives FindWindowW. This only requests window activation.
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd) != 0
    }
}

#[cfg(not(windows))]
pub(super) fn focus_existing() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_recovers_last_valid_loadout_and_keeps_damaged_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("state.json");
        let mut store = Storage::default();
        let mut app = AppPersistentState::default();
        app.favorite_pkgs.insert("wheels.upk".into());
        store.write(&p, &app).unwrap();
        app.favorite_pkgs.insert("body.upk".into());
        store.write(&p, &app).unwrap();
        fs::write(&p, b"{oops").unwrap();
        let (state, mut recovered) = Storage::load(&p, &dir.path().join("legacy.json"));
        assert!(recovered.notice.is_some());
        assert!(state.favorite_pkgs.contains("wheels.upk"));
        assert!(!state.favorite_pkgs.contains("body.upk"));
        recovered.write(&p, &state).unwrap();
        assert!(fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .any(|e| fs::read(e.path()).unwrap() == b"{oops"));
        let (next, reopened) = Storage::load(&p, &dir.path().join("legacy.json"));
        assert_eq!(next.favorite_pkgs, state.favorite_pkgs);
        assert!(reopened.notice.is_none());
    }
    #[test]
    fn unchanged_save_repairs_corrupt_recovery_without_losing_the_damaged_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut store = Storage::default();
        let mut app = AppPersistentState::default();
        app.last_slot_idx = 7;
        store.write(&path, &app).unwrap();
        fs::write(last_good(&path), b"corrupt recovery").unwrap();
        store.write(&path, &app).unwrap();
        fs::write(&path, b"broken primary").unwrap();
        let (reopened, _) = Storage::load(&path, &dir.path().join("legacy.json"));
        assert_eq!(reopened.last_slot_idx, 7);
        assert!(fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .any(|e| fs::read(e.path()).unwrap() == b"corrupt recovery"));
    }

    #[test]
    fn unwritable_state_shows_retry_and_keeps_original() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("state.json");
        let mut store = Storage::default();
        let mut state = AppPersistentState::default();
        let original = serde_json::to_vec(&state).unwrap();
        fs::write(&p, &original).unwrap();
        fs::create_dir(last_good(&p)).unwrap();
        state.last_slot_idx = 4;
        store.persist(&p, &state);
        assert!(store.error.is_some() && store.should_delay_close(false, false));
        assert_eq!(fs::read(&p).unwrap(), original);
        fs::remove_dir(last_good(&p)).unwrap();
        store.persist(&p, &state);
        assert!(store.error.is_none() && !store.should_delay_close(false, false));
        assert!(store.should_delay_close(true, false) && store.should_delay_close(false, true));
        assert_eq!(fs::read(last_good(&p)).unwrap(), original);
        assert_eq!(
            serde_json::from_slice::<AppPersistentState>(&fs::read(&p).unwrap())
                .unwrap()
                .last_slot_idx,
            4
        );
    }
    #[test]
    fn restart_is_deferred_during_edits_writes_and_failed_settings_saves() {
        use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut app = make_test_gui(&test_hub().join("update-restart"));
        assert!(app.update_restart_blocker().is_none());
        app.coalesced_dirty = true;
        app.trigger_update_download(&egui::Context::default());
        assert!(app.update_error.as_deref().unwrap().contains("Game Text"));
        assert!(!app.update_downloading && app.coalesced_dirty);
        app.coalesced_dirty = false;
        app.is_busy = true;
        assert!(app.update_restart_blocker().is_some());
        app.is_busy = false;
        app.storage.error = Some("disk full".into());
        assert!(app.update_restart_blocker().is_some());
        app.storage.error = None;
        assert!(app.update_restart_blocker().is_none());
    }

    #[test]
    fn instance_lock_excludes_duplicate_writers_and_releases_after_exit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.lock");
        let first = acquire_instance(&path).unwrap().unwrap();
        assert!(acquire_instance(&path).unwrap().is_none());
        drop(first);
        assert!(acquire_instance(&path).unwrap().is_some());
    }
}
