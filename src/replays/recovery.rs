//! Safe replay actions for selections from a previous library scan.
use super::*;

#[derive(Clone, Debug)]
pub struct ArchivedReplay {
    pub original: PathBuf,
    pub copy: PathBuf,
    digest: String,
}

fn verify_selection(row: &ReplaySummary) -> Result<(), String> {
    let path = &row.path;
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("replay"))
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
    {
        return Err("Selected replay is no longer available. Refresh the list.".into());
    }
    let (header, size, modified) = read_replay_header_slice(path)?;
    if size != row.size_bytes
        || modified != row.modified_epoch
        || crate::upk_engine::sha256_bytes(&header) != row.header_digest
    {
        return Err(
            "Selected replay changed on disk. Refresh and check the match before retrying.".into(),
        );
    }
    Ok(())
}

pub fn rename_selected_replay(row: &ReplaySummary, name: &str) -> Result<(), String> {
    verify_selection(row)?;
    rename_replay_in_place(&row.path, name)
}

pub fn export_selected_replay(row: &ReplaySummary, dest: &Path) -> Result<(), String> {
    verify_selection(row)?;
    export_checked(&row.path, dest, || verify_selection(row))
}

/// Copy the complete replay and publish without replacing any file that appeared in the meantime.
fn copy_verified(src: &Path, dst: &Path, expected: &str) -> Result<(), String> {
    let dir = dst.parent().ok_or("Missing replay folder")?;
    let staging = tempfile::Builder::new()
        .prefix(".replay-")
        .tempdir_in(dir)
        .map_err(|e| e.to_string())?;
    let file = staging.path().join("copy");
    atomic_copy_file(src, &file)?;
    if sha256_file_meta(&file)?.0 != expected {
        return Err("Replay copy did not match the saved original. No files replaced.".into());
    }
    publish_new_file(&file, dst).map_err(|e| format!("Cannot save {} · {e}", dst.display()))
}

pub fn archive_replay(row: &ReplaySummary) -> Result<ArchivedReplay, String> {
    archive_in(row, &get_swapper_hub_dir().join("Backups/Replays/Removed"))
}

fn archive_in(row: &ReplaySummary, root: &Path) -> Result<ArchivedReplay, String> {
    verify_selection(row)?;
    let platform = match row.platform.as_str() {
        "Epic" => "epic",
        "Steam" => "steam",
        _ => return Err("Unknown replay platform".into()),
    };
    let digest = sha256_file_meta(&row.path)?.0;
    let folder = root.join(platform).join(&digest[..16]);
    fs::create_dir_all(&folder)
        .map_err(|e| format!("Cannot create the replay backup folder · {e}"))?;
    let copy = folder.join(row.path.file_name().ok_or("Missing filename")?);
    if !copy.try_exists().map_err(|e| e.to_string())? {
        copy_verified(&row.path, &copy, &digest)?;
    }
    verify_selection(row)?;
    if !copy.symlink_metadata().is_ok_and(|m| m.is_file())
        || sha256_file_meta(&copy)?.0 != digest
        || sha256_file_meta(&row.path)?.0 != digest
    {
        return Err("Replay or backup changed. Kept the original file.".into());
    }
    fs::remove_file(&row.path)
        .map_err(|e| format!("Replay was backed up but could not be removed · {e}"))?;
    Ok(ArchivedReplay {
        original: row.path.clone(),
        copy,
        digest,
    })
}

impl ArchivedReplay {
    pub fn restore(&self) -> Result<(), String> {
        if self.original.try_exists().map_err(|e| e.to_string())? {
            return Err("A replay already uses that filename. The backup was kept.".into());
        }
        copy_verified(&self.copy, &self.original, &self.digest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replays::tests::build_synthetic_replay;

    fn fixture(root: &Path) -> ReplaySummary {
        let path = root.join("match.replay");
        fs::write(&path, build_synthetic_replay(Some("Game A"))).unwrap();
        let (header, size, modified) = read_replay_header_slice(&path).unwrap();
        parse_replay_header_bytes(&header, path, "Epic", size, modified).unwrap()
    }

    #[test]
    fn export_checks_the_selected_replay_and_preserves_a_previous_copy_on_failure() {
        let dir = tempfile::tempdir().unwrap();
        let row = fixture(dir.path());
        let dest = dir.path().join("export.replay");
        export_selected_replay(&row, &dest).unwrap();
        let saved = fs::read(&row.path).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), saved);
        fs::write(&row.path, build_synthetic_replay(Some("Game B"))).unwrap();
        assert!(export_selected_replay(&row, &dest).is_err());
        assert!(export_checked(&row.path, &dest, || Err("Changed after staging".into())).is_err());
        assert_eq!(fs::read(&dest).unwrap(), saved);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn export_cannot_report_success_when_the_target_is_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let row = fixture(dir.path());
        let original = fs::read(&row.path).unwrap();
        assert!(export_replay_copy(&row.path, &row.path).is_err());
        assert_eq!(fs::read(&row.path).unwrap(), original);
    }

    #[test]
    fn replay_removal_can_be_undone_without_overwriting_another_match() {
        let dir = tempfile::tempdir().unwrap();
        let row = fixture(dir.path());
        let original = fs::read(&row.path).unwrap();
        let backup = archive_in(&row, &dir.path().join("backups")).unwrap();
        assert!(!row.path.exists());
        fs::write(&row.path, b"new match").unwrap();
        assert!(backup.restore().is_err());
        assert_eq!(fs::read(&row.path).unwrap(), b"new match");
        fs::remove_file(&row.path).unwrap();
        backup.restore().unwrap();
        assert_eq!(fs::read(&row.path).unwrap(), original);
    }

    #[test]
    fn stale_replay_selection_blocks_rename_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let row = fixture(dir.path());
        let replacement = build_synthetic_replay(Some("Game B"));
        fs::write(&row.path, &replacement).unwrap();
        assert!(rename_selected_replay(&row, "wrong match").is_err());
        assert!(archive_in(&row, &dir.path().join("backups")).is_err());
        assert_eq!(fs::read(&row.path).unwrap(), replacement);
    }

    #[test]
    fn failed_archive_or_damaged_copy_never_removes_a_replay() {
        let dir = tempfile::tempdir().unwrap();
        let row = fixture(dir.path());
        let dest = dir.path().join("blocked");
        fs::write(&dest, b"busy").unwrap();
        assert!(archive_in(&row, &dest).is_err());
        assert!(row.path.exists());
        let backup = archive_in(&row, &dir.path().join("backups")).unwrap();
        fs::write(&backup.copy, b"broken").unwrap();
        assert!(backup.restore().is_err());
        assert!(!row.path.exists());
    }
}
