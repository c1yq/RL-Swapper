//! Match preset edits against the installed language before changing game files.
use super::*;

pub(super) fn load_for_editor(
    dir: &Path,
    file: &str,
) -> Result<(CoalescedArchive, String), String> {
    let bytes = fs::read(dir.join(file)).map_err(|e| format!("Cannot read {file} · {e}"))?;
    let archive = rl_swapper::coalesced::parse_coalesced_bytes(&bytes)?;
    Ok((archive, rl_swapper::upk_engine::sha256_bytes(&bytes)))
}

pub(super) fn verify_editor_source(path: &Path, expected: Option<&str>) -> Result<(), String> {
    if expected != Some(sha256_file_meta(path)?.0.as_str()) {
        return Err("The language file changed on disk. Your draft is still open. Copy your edits before reloading.".into());
    }
    Ok(())
}

pub(super) fn prepare(dir: &Path, edits: &ActiveTextEditsRef) -> Result<CoalescedArchive, String> {
    let file = &edits.target_bin;
    let lower = file.to_ascii_lowercase();
    if !lower.starts_with("coalesced_")
        || !lower.ends_with(".bin")
        || file.contains(['\\', '/', ':', '\0'])
    {
        return Err(format!("Invalid language filename '{file}'"));
    }
    let archive = load_pristine_coalesced_from_cooked(dir, file)?;
    resolve(archive, edits)
}

fn resolve(
    mut archive: CoalescedArchive,
    edits: &ActiveTextEditsRef,
) -> Result<CoalescedArchive, String> {
    if edits.overrides.is_empty() {
        return Err("No text overrides found.".into());
    }
    // Index overrides by file and section. Count matched overrides, not matching
    // rows. One legacy override may affect several occurrences of the same key.
    let mut sections: HashMap<(String, String), HashMap<(&str, Option<usize>), usize>> =
        HashMap::new();
    for (i, change) in edits.overrides.iter().enumerate() {
        let index = sections
            .entry((
                change.file_stem.to_ascii_lowercase(),
                change.section.to_ascii_lowercase(),
            ))
            .or_default();
        if index.insert((&change.key, change.entry_index), i).is_some() {
            return Err(format!(
                "Duplicate Game Text override for {} · {}",
                change.section, change.key
            ));
        }
    }
    let mut matched = vec![false; edits.overrides.len()];
    for file in &mut archive.files {
        let stem = coalesced_file_stem(&file.filename.text).to_ascii_lowercase();
        for section in &mut file.sections {
            let Some(changes) =
                sections.get(&(stem.clone(), section.name.text.to_ascii_lowercase()))
            else {
                continue;
            };
            for (position, item) in section.entries.iter_mut().enumerate() {
                let key = item.key.text.as_str();
                if let Some(&id) = changes
                    .get(&(key, Some(position)))
                    .or_else(|| changes.get(&(key, None)))
                {
                    item.value = item.value.with_text(edits.overrides[id].value.clone());
                    matched[id] = true;
                }
            }
        }
    }
    if let Some(i) = matched.iter().position(|m| !*m) {
        let change = &edits.overrides[i];
        return Err(format!(
            "{} no longer matches {} / {} / {}. Review the preset before applying.",
            edits.target_bin, change.file_stem, change.section, change.key
        ));
    }
    Ok(archive)
}

impl RLSwapperGui {
    /// A target of None means the whole editor is about to be reset.
    pub(crate) fn guard_text_draft(&mut self, target: Option<&str>) -> bool {
        if !self.coalesced_dirty
            || target.is_some_and(|p| !p.eq_ignore_ascii_case(&self.coalesced_selected_file))
        {
            return false;
        }
        let message = format!(
            "Apply or discard unsaved Game Text edits in {} first.",
            self.coalesced_selected_file
        );
        self.review.fail_worker(&message);
        self.status_text = message;
        self.status_is_error = true;
        true
    }

    pub(crate) fn change_language(&mut self, next: String) {
        if self.is_busy
            || self.coalesced_selected_file.eq_ignore_ascii_case(&next)
            || self.guard_text_draft(None)
        {
            return;
        }
        self.coalesced_selected_file = next;
        self.coalesced_archive = None;
        self.coalesced_load_attempted = false;
        self.ensure_coalesced_loaded();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{make_test_gui, test_hub, TEST_HUB_LOCK};
    use rl_swapper::coalesced::{
        CoalescedEntry, CoalescedFString, CoalescedFile, CoalescedSection,
    };
    fn text(s: &str) -> CoalescedFString {
        CoalescedFString {
            text: s.into(),
            is_utf16: false,
        }
    }
    fn fixture() -> (CoalescedArchive, ActiveTextEditsRef) {
        let phrase = CoalescedEntry {
            key: text("Title"),
            value: text("original"),
        };
        let section = CoalescedSection {
            name: text("Score"),
            entries: vec![phrase.clone(), phrase],
        };
        let file = CoalescedFile {
            filename: text("Stats.INT"),
            sections: vec![section],
        };
        let arc = CoalescedArchive {
            files: vec![file],
            trailing_magic: [0; 4],
        };
        let change = TextOverrideEntry {
            file_stem: "Stats".into(),
            section: "score".into(),
            key: "Title".into(),
            value: "Custom".into(),
            entry_index: None,
        };
        (
            arc,
            ActiveTextEditsRef {
                target_bin: "Coalesced_INT.bin".into(),
                overrides: vec![change],
            },
        )
    }
    #[test]
    fn one_repeated_override_cannot_hide_a_missing_key() {
        let (arc, mut edits) = fixture();
        let mut extra = edits.overrides[0].clone();
        extra.key = "Removed".into();
        edits.overrides.push(extra);
        assert!(resolve(arc, &edits).unwrap_err().contains("Removed"));
    }
    #[test]
    fn repeated_keys_respect_specific_overrides() {
        let (arc, mut edits) = fixture();
        let mut extra = edits.overrides[0].clone();
        extra.entry_index = Some(1);
        extra.value = "Special".into();
        edits.overrides.push(extra);
        let result = resolve(arc, &edits).unwrap();
        let entries = &result.files[0].sections[0].entries;
        assert_eq!(entries[0].value.text, "Custom");
        assert_eq!(entries[1].value.text, "Special");
    }
    #[test]
    fn external_change_after_editor_load_blocks_apply() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Coalesced_INT.bin");
        fs::write(&path, b"first").unwrap();
        let original = sha256_file_meta(&path).unwrap().0;
        assert!(verify_editor_source(&path, Some(&original)).is_ok());
        fs::write(&path, b"other").unwrap();
        assert!(verify_editor_source(&path, Some(&original)).is_err());
    }
    #[test]
    fn unsaved_text_survives_language_folder_undo_and_reset_attempts() {
        let _guard = TEST_HUB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = test_hub().join("drafts/TAGame/CookedPCConsole");
        fs::create_dir_all(&dir).unwrap();
        let mut app = make_test_gui(&dir);
        let (arc, edits) = fixture();
        app.coalesced_selected_file = edits.target_bin.clone();
        app.coalesced_dirty = true;
        app.coalesced_archive = Some(arc);
        app.change_language("Coalesced_DEU.bin".into());
        app.change_language(edits.target_bin.clone());
        app.apply_cooked_dir(dir.join("other"));
        app.reset_all_swaps();
        assert!(!app.is_busy);
        app.record_swap(ActiveSwapRecord {
            target_pkg: edits.target_bin.clone(),
            kind: "TEXT".into(),
            ..Default::default()
        });
        app.undo_last_swap();
        assert!(app.status_text.contains("unsaved"));
        assert_eq!(app.coalesced_selected_file, edits.target_bin);
        assert_eq!(Path::new(&app.cooked_dir), dir);
        assert!(app.coalesced_archive.is_some() && app.coalesced_dirty);
        assert!(!app.guard_text_draft(Some("wheels.upk")));
    }
}
