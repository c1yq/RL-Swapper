//! Thread failures must only release the job which owned the corresponding UI state.
use super::*;

#[derive(Clone, Debug)]
pub(crate) enum BackgroundJob {
    Health(u64),
    ReplayScan,
    WorkshopCatalog,
    UpdateCheck,
    Launch,
    AudioIndex(u64),
    GameSounds(u64),
    AudioBank(u64, String),
    AudioPreview(u64),
    CustomSound(u64),
    Color(u64, String),
    Review(u64),
}

fn failure(job: Option<BackgroundJob>) -> WorkerEvent {
    match job {
        Some(id) => WorkerEvent::BackgroundFailed(id),
        None => WorkerEvent::WorkerPanicked(
            "The operation stopped unexpectedly. Check Backups before retrying.".into(),
        ),
    }
}

impl RLSwapperGui {
    fn launch_worker(
        &self,
        job: Option<BackgroundJob>,
        work: impl FnOnce(Sender<WorkerEvent>, Option<egui::Context>) + Send + 'static,
    ) {
        let tx = self.tx.clone();
        let ctx = self.egui_ctx.clone();
        let running = job.clone();
        let spawned = thread::Builder::new().spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                work(tx.clone(), ctx.clone())
            }));
            if result.is_err() {
                let _ = tx.send(failure(running));
            }
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
        if spawned.is_err() {
            let _ = self.tx.send(failure(job));
            if let Some(ctx) = &self.egui_ctx {
                ctx.request_repaint();
            }
        }
    }

    pub(crate) fn spawn_op_with_repaint(
        &self,
        work: impl FnOnce(Sender<WorkerEvent>) + Send + 'static,
    ) {
        self.launch_worker(None, move |tx, _| work(tx));
    }

    pub(crate) fn spawn_op_with_progress(
        &self,
        work: impl FnOnce(Sender<WorkerEvent>, Option<egui::Context>) + Send + 'static,
    ) {
        self.launch_worker(None, work);
    }

    pub(crate) fn spawn_background(
        &self,
        job: BackgroundJob,
        work: impl FnOnce(Sender<WorkerEvent>) + Send + 'static,
    ) {
        self.launch_worker(Some(job), move |tx, _| work(tx));
    }

    pub(super) fn background_failed(&mut self, job: BackgroundJob) {
        use BackgroundJob::*;
        let action = match job {
            Health(gen) if gen == self.health_scan_gen => {
                let report = self
                    .health_report
                    .get_or_insert_with(CookedHealthReport::default);
                report.scan_error =
                    Some("Backup scan interrupted. Open Backups again to retry.".into());
                "Backup scan"
            }
            ReplayScan => {
                self.replays_loading = false;
                "Replay scan"
            }
            WorkshopCatalog => {
                self.workshop_online_loading = false;
                "Workshop catalog refresh"
            }
            UpdateCheck => {
                self.update_checking = false;
                "Update check"
            }
            Launch => {
                self.rl_restarting = false;
                self.rl_running = self.rl_running_flag.load(Ordering::Relaxed);
                "Rocket League launch"
            }
            AudioIndex(gen) if gen == self.audio_bnk_scan_gen => {
                self.audio_bnk_scanning = false;
                "Audio scan"
            }
            GameSounds(gen) if gen == self.gameplay_sfx_scan_gen => {
                self.gameplay_sfx_scanning = false;
                "Game sounds scan"
            }
            AudioBank(gen, key) if gen == self.cooked_dir_gen => {
                self.audio_pkg_resolving.remove(&key);
                self.audio_pkg_bnk_cache.insert(key, None);
                "Audio bank lookup"
            }
            Color(gen, key) if gen == self.cooked_dir_gen => {
                self.pending_color_profiles.remove(&key);
                "Color lookup"
            }
            AudioPreview(gen) if gen == self.audio_preview_gen => {
                self.audio_loading_preview_key = None;
                "Audio preview"
            }
            CustomSound(gen) if gen == self.custom_audio_load_gen => "Audio import",
            Review(request) => {
                self.review_event(request, crate::preset_review::ReviewEvent::Failed);
                return;
            }
            _ => return, // Superseded scan after a folder switch or a newer selection.
        };
        if !self.is_busy && !self.update_downloading {
            self.status_is_error = true;
            self.status_text = format!("{action} stopped unexpectedly. Try again.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};

    #[test]
    fn replay_scan_panic_cannot_unlock_a_write_or_cancel_the_update() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut app = make_test_gui(&test_hub().join("worker-isolation"));
        app.replays_loading = true;
        app.is_busy = true;
        app.update_checking = true;
        app.status_text = "Applying preset".into();
        app.op_progress = Some((2, 4, "Loading".into()));
        app.spawn_background(BackgroundJob::ReplayScan, |_| {
            panic!("simulated scan failure")
        });
        let event = app.rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(
            event,
            WorkerEvent::BackgroundFailed(BackgroundJob::ReplayScan)
        ));
        app.tx.send(event).unwrap();
        app.drain_worker_events(&egui::Context::default());
        assert!(!app.replays_loading);
        assert!(app.is_busy && app.update_checking);
        assert_eq!(app.op_progress.as_ref().unwrap().0, 2);
        assert_eq!(app.status_text, "Applying preset");
    }

    #[test]
    fn stale_scan_failures_do_not_cancel_the_replacement_scan() {
        let _lock = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut app = make_test_gui(&test_hub().join("scan-generation"));
        app.audio_bnk_scan_gen = 3;
        app.audio_bnk_scanning = true;
        app.background_failed(BackgroundJob::AudioIndex(2));
        assert!(app.audio_bnk_scanning);
        app.background_failed(BackgroundJob::AudioIndex(3));
        assert!(!app.audio_bnk_scanning);
        app.background_failed(BackgroundJob::Health(app.health_scan_gen));
        assert!(app.health_report.as_ref().unwrap().scan_error.is_some());
    }
}
