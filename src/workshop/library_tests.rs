use super::*;

struct TestHub {
    _lock: std::sync::MutexGuard<'static, ()>,
    root: tempfile::TempDir,
    previous: Option<std::ffi::OsString>,
}

impl TestHub {
    fn new() -> Self {
        let lock = crate::upk_engine::TEST_HUB_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let root = tempfile::tempdir().unwrap();
        let previous = std::env::var_os("RL_SWAPPER_HUB_OVERRIDE");
        std::env::set_var("RL_SWAPPER_HUB_OVERRIDE", root.path().join("Hub"));
        Self {
            _lock: lock,
            root,
            previous,
        }
    }
    fn import(&self, name: &str, version: u8) -> WorkshopMapEntry {
        let source = self.root.path().join("Play.udk");
        let mut bytes = [0u8; 160];
        bytes[..4].copy_from_slice(&PACKAGE_FILE_TAG.to_le_bytes());
        bytes[4..6].copy_from_slice(&868u16.to_le_bytes());
        bytes[8..12].copy_from_slice(&120u32.to_le_bytes());
        bytes[159] = version;
        fs::write(&source, bytes).unwrap();
        import_workshop_file_or_zip(&source, Some(name), None).unwrap()
    }
}
impl Drop for TestHub {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(val) => std::env::set_var("RL_SWAPPER_HUB_OVERRIDE", val),
            None => std::env::remove_var("RL_SWAPPER_HUB_OVERRIDE"),
        }
    }
}

#[test]
fn import_does_not_replace_an_unrecognized_library_directory() {
    let fixture = TestHub::new();
    let folder = get_workshop_library_dir().join("rings");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("draft.txt"), b"personal").unwrap();
    let entry = fixture.import("Rings", 1);
    assert_ne!(entry.id, "rings");
    assert_eq!(fs::read(folder.join("draft.txt")).unwrap(), b"personal");
}

#[test]
fn importing_a_different_version_preserves_the_original_and_deduplicates_retries() {
    let fixture = TestHub::new();
    let first = fixture.import("Rings", 1);
    let path = get_workshop_library_dir()
        .join(&first.id)
        .join(&first.map_file_rel);
    let second = fixture.import("Rings", 2);
    assert_ne!(first.id, second.id);
    assert_eq!(fs::read(path).unwrap()[159], 1);
    assert_eq!(fixture.import("Rings", 2).id, second.id);
    assert_eq!(list_library_maps().len(), 2);
}

#[test]
fn delete_removes_map_but_preserves_user_files() {
    let fixture = TestHub::new();
    let entry = fixture.import("Sky", 5);
    let folder = get_workshop_library_dir().join(&entry.id);
    fs::create_dir(folder.join("drafts")).unwrap();
    fs::write(folder.join("drafts/personal.txt"), b"notes").unwrap();
    delete_library_map(&entry).unwrap();
    assert!(!folder.join(&entry.map_file_rel).exists());
    assert!(!folder.join("workshop.json").exists());
    assert_eq!(
        fs::read(folder.join("drafts/personal.txt")).unwrap(),
        b"notes"
    );
}

#[test]
fn stale_delete_request_cannot_remove_changed_map_metadata() {
    let fixture = TestHub::new();
    let entry = fixture.import("Sky", 1);
    let folder = get_workshop_library_dir().join(&entry.id);
    fs::write(folder.join("workshop.json"), b"broken").unwrap();
    assert!(delete_library_map(&entry).is_err());
    assert!(folder.join(&entry.map_file_rel).is_file());
}

#[test]
fn missing_bundled_texture_does_not_replace_underpass() {
    let fixture = TestHub::new();
    let mut entry = fixture.import("Sky", 1);
    let dir = fixture.root.path().join("TAGame/CookedPCConsole");
    fs::create_dir_all(&dir).unwrap();
    let underpass = dir.join(WORKSHOP_SAFE_SLOT);
    let original = b"\xc1\x83\x2a\x9eUNCHANGED_ARENA_FILE_0000000000000000000000000000";
    fs::write(&underpass, original).unwrap();
    entry.extra_files_rel.push("Missing_Texture.upk".into());
    fs::write(
        get_workshop_library_dir()
            .join(&entry.id)
            .join("workshop.json"),
        serde_json::to_vec(&entry).unwrap(),
    )
    .unwrap();
    let result = load_workshop_map_into_underpass_with_extras(&dir, &entry);
    assert!(result.is_err());
    assert_eq!(fs::read(&underpass).unwrap(), original);
    assert!(!crate::upk_engine::bak_path_for(&underpass).exists());
}

#[test]
fn changed_package_is_not_deleted_as_the_original_import() {
    let fixture = TestHub::new();
    let entry = fixture.import("Sky", 1);
    let folder = get_workshop_library_dir().join(&entry.id);
    let path = folder.join(&entry.map_file_rel);
    let mut bytes = fs::read(&path).unwrap();
    bytes[159] = 2;
    fs::write(&path, &bytes).unwrap();
    assert!(delete_library_map(&entry).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert!(folder.join("workshop.json").is_file());
}

fn test_underpass(fixture: &TestHub) -> PathBuf {
    let dir = fixture.root.path().join("TAGame/CookedPCConsole");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(WORKSHOP_SAFE_SLOT),
        b"\xc1\x83\x2a\x9eUNCHANGED_ARENA_FILE_0000000000000000000000000000",
    )
    .unwrap();
    dir
}

#[test]
fn stale_library_entry_cannot_load_a_different_package() {
    let fixture = TestHub::new();
    let entry = fixture.import("Stale", 1);
    let folder = get_workshop_library_dir().join(&entry.id);
    let dir = test_underpass(&fixture);
    let mut replacement = entry.clone();
    replacement.name = "Different map".into();
    fs::write(
        folder.join("workshop.json"),
        serde_json::to_vec(&replacement).unwrap(),
    )
    .unwrap();
    assert!(load_workshop_map_into_underpass(&dir, &entry).is_err());
    assert!(!crate::upk_engine::bak_path_for(&dir.join(WORKSHOP_SAFE_SLOT)).exists());
}

#[test]
fn bundled_texture_collision_does_not_load_a_map_with_the_wrong_texture() {
    let fixture = TestHub::new();
    let mut entry = fixture.import("Collision", 3);
    let dir = test_underpass(&fixture);
    let folder = get_workshop_library_dir().join(&entry.id);
    entry.extra_files_rel.push("Practice.tfc".into());
    // Older imports do not have file fingerprints.
    entry.file_digests = None;
    fs::write(folder.join("Practice.tfc"), b"new").unwrap();
    fs::write(
        folder.join("workshop.json"),
        serde_json::to_vec(&entry).unwrap(),
    )
    .unwrap();
    fs::write(dir.join("Practice.tfc"), b"old").unwrap();
    let target = dir.join(WORKSHOP_SAFE_SLOT);
    let before = fs::read(&target).unwrap();
    assert!(load_workshop_map_into_underpass(&dir, &entry)
        .unwrap_err()
        .contains("Practice.tfc"));
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(fs::read(dir.join("Practice.tfc")).unwrap(), b"old");
    fs::write(dir.join("Practice.tfc"), b"new").unwrap();
    let (_, _, installed) = load_workshop_map_into_underpass_with_extras(&dir, &entry).unwrap();
    assert!(installed.is_empty());
}

#[test]
fn edited_map_is_rejected_at_preflight_and_again_before_commit() {
    let fixture = TestHub::new();
    let entry = fixture.import("Late edit", 1);
    let folder = get_workshop_library_dir().join(&entry.id);
    let path = folder.join(&entry.map_file_rel);
    let dir = test_underpass(&fixture);
    let target = dir.join(WORKSHOP_SAFE_SLOT);
    let original = fs::read(&target).unwrap();
    check_workshop_map_for_apply(&dir, &entry, &[]).unwrap();
    let mut changed = fs::read(&path).unwrap();
    changed[159] = 4;
    fs::write(&path, &changed).unwrap();
    fs::write(get_workshop_textures_dir().join("shared.tfc"), b"shared").unwrap();
    assert!(check_workshop_map_for_apply(&dir, &entry, &[]).is_err());
    assert!(load_workshop_map_into_underpass(&dir, &entry)
        .unwrap_err()
        .contains(&entry.map_file_rel));
    assert_eq!(fs::read(&target).unwrap(), original);
    assert!(!dir.join("shared.tfc").exists());
    assert!(!crate::upk_engine::bak_path_for(&target).exists());
    let separate = fixture.import("Late edit", 4);
    assert_ne!(separate.id, entry.id);
    check_workshop_map_for_apply(&dir, &separate, &[]).unwrap();
    assert_eq!(fs::read(path).unwrap(), changed);
}

#[test]
fn legacy_listing_loads_and_a_verified_cleanup_can_retire_a_conflict() {
    let fixture = TestHub::new();
    let mut entry = fixture.import("Classic", 1);
    let dir = test_underpass(&fixture);
    let folder = get_workshop_library_dir().join(&entry.id);
    entry.file_digests = None;
    entry.extra_files_rel.push("Practice.tfc".into());
    fs::write(folder.join("Practice.tfc"), b"new").unwrap();
    let metadata = serde_json::to_string(&entry).unwrap();
    assert!(!metadata.contains("file_digests"));
    fs::write(folder.join("workshop.json"), metadata).unwrap();
    let entry = find_library_map_by_id_or_slug(&entry.id).unwrap();
    let installed = dir.join("Practice.tfc");
    fs::write(&installed, b"old").unwrap();
    assert!(check_workshop_map_for_apply(&dir, &entry, &[]).is_err());
    check_workshop_map_for_apply(&dir, &entry, std::slice::from_ref(&installed)).unwrap();
    assert_eq!(fs::read(&installed).unwrap(), b"old");
}

#[test]
fn incompatible_texture_destination_is_reported_instead_of_skipped() {
    let fixture = TestHub::new();
    let src = fixture.root.path().join("src");
    let dst = fixture.root.path().join("dst");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(dst.join("extra.tfc")).unwrap();
    fs::write(src.join("extra.tfc"), b"texture").unwrap();
    assert!(install_workshop_textures_folder_tracked(&src, &dst).is_err());
}
