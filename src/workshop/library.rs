//! Workshop library operations. Each distinct map keeps its own stable ID.
use super::*;
use crate::upk_engine::{atomic_write_bytes, sha256_file_meta};
use std::sync::Mutex;

static LIBRARY_WRITE: Mutex<()> = Mutex::new(());

fn valid_filename(s: &str, extensions: &[&str]) -> bool {
    is_single_normal_filename(s)
        && Path::new(s)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

pub(super) fn valid_entry(entry: &WorkshopMapEntry) -> bool {
    let mut names = HashSet::from([entry.map_file_rel.to_ascii_lowercase()]);
    is_single_normal_filename(&entry.id)
        && !entry.id.starts_with('.')
        && valid_filename(&entry.map_file_rel, &["udk", "upk"])
        && entry.extra_files_rel.iter().all(|n| {
            valid_filename(n, &["udk", "upk", "tfc"])
                && !n.eq_ignore_ascii_case(WORKSHOP_SAFE_SLOT)
                && names.insert(n.to_ascii_lowercase())
        })
        && entry
            .thumb_file_rel
            .as_ref()
            .is_none_or(|n| valid_filename(n, &["png", "jpg", "jpeg", "webp"]))
}

pub(super) fn read_entry(dir: &Path) -> Option<WorkshopMapEntry> {
    let path = dir.join("workshop.json");
    if !dir.symlink_metadata().ok()?.is_dir() || !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let entry: WorkshopMapEntry = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (valid_entry(&entry) && dir.file_name()?.to_str()?.eq_ignore_ascii_case(&entry.id))
        .then_some(entry)
}

pub(super) fn current_dir(entry: &WorkshopMapEntry) -> Result<PathBuf, String> {
    if !valid_entry(entry) {
        return Err("Invalid Workshop map ID or filename".into());
    }
    let dir = get_workshop_library_dir().join(&entry.id);
    if read_entry(&dir).as_ref() != Some(entry) {
        return Err(
            "This map changed on disk. Refresh Workshop and check the map before retrying.".into(),
        );
    }
    Ok(dir)
}

pub(super) fn verify_file(entry: &WorkshopMapEntry, name: &str, path: &Path) -> Result<(), String> {
    if !path
        .symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() > 0)
    {
        return Err(format!("Missing or invalid Workshop file · {name}"));
    }
    if let Some(hashes) = &entry.file_digests {
        if hashes.get(name) != Some(&sha256_file_meta(path)?.0) {
            return Err(format!("{name} has changed since import. The local files were kept. Import the edited version as a separate map."));
        }
    }
    Ok(())
}

/// A bundled dependency must match the installed file before this map can be used.
pub(super) fn check_bundled(
    entry: &WorkshopMapEntry,
    dir: &Path,
    cooked: &Path,
    retiring: &[PathBuf],
) -> Result<(), String> {
    for name in &entry.extra_files_rel {
        let src = dir.join(name);
        verify_file(entry, name, &src)?;
        let dst = cooked.join(name);
        if retiring.contains(&dst) {
            continue;
        }
        match dst.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Ok(meta) if meta.is_file() && sha256_file_meta(&src)?.0 == sha256_file_meta(&dst)?.0 => (),
            Ok(_) => return Err(format!("A different file already exists at {}. Resolve the map texture conflict before loading.", dst.display())),
            Err(e) => return Err(format!("Cannot inspect {} · {e}", dst.display())),
        }
    }
    Ok(())
}

fn same_files(
    staged: &Path,
    current: &Path,
    next: &WorkshopMapEntry,
    old: &WorkshopMapEntry,
) -> bool {
    if old.map_file_rel != next.map_file_rel
        || old.extra_files_rel.len() != next.extra_files_rel.len()
        || old.source_url != next.source_url
        || !next
            .extra_files_rel
            .iter()
            .all(|n| old.extra_files_rel.contains(n))
    {
        return false;
    }
    std::iter::once(&next.map_file_rel).chain(&next.extra_files_rel).all(|name| {
        let from=staged.join(name);
        let to=current.join(name);
        let (Ok(a), Ok(b))=(from.symlink_metadata(),to.symlink_metadata()) else {return false;};
        a.is_file() && b.is_file() && a.len()==b.len()
            && matches!((sha256_file_meta(&from),sha256_file_meta(&to)),(Ok((x,_,_)),Ok((y,_,_))) if x==y
                && old.file_digests.as_ref().is_none_or(|hashes| hashes.get(name) == Some(&y)))
    })
}

/// Never replace an unrelated folder, a damaged library entry, or a previous version.
/// Exact retries reuse the existing entry, including when a lower number was deleted.
pub(super) fn publish(
    staged: tempfile::TempDir,
    mut next: WorkshopMapEntry,
) -> Result<WorkshopMapEntry, String> {
    let _guard = LIBRARY_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let root = get_workshop_library_dir();
    let mut base = next.id.clone();
    base.truncate(80); // sanitize_slug produces ASCII
    if !is_single_normal_filename(&base) {
        base = format!("map_{base}");
    }
    let title = next.name.clone();
    let numbered = format!("{base}_");
    for old in list_library_maps() {
        let suffix = old
            .id
            .strip_prefix(&numbered)
            .and_then(|s| s.parse::<usize>().ok());
        let title_matches = if old.id == base {
            old.name.eq_ignore_ascii_case(&title)
        } else {
            suffix.is_some_and(|n| old.name.eq_ignore_ascii_case(&format!("{title} ({n})")))
        };
        if title_matches && same_files(staged.path(), &root.join(&old.id), &next, &old) {
            return Ok(old);
        }
    }

    for n in 1usize.. {
        next.id = if n == 1 {
            base.clone()
        } else {
            format!("{base}_{n}")
        };
        next.name = if n == 1 {
            title.clone()
        } else {
            format!("{title} ({n})")
        };
        let dest = root.join(&next.id);
        match dest.symlink_metadata() {
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("Cannot inspect {} · {e}", dest.display())),
        }
        if !valid_entry(&next) {
            return Err("Invalid map or texture filename".into());
        }
        let mut digests = std::collections::BTreeMap::new();
        for name in std::iter::once(&next.map_file_rel)
            .chain(&next.extra_files_rel)
            .chain(next.thumb_file_rel.iter())
        {
            let (digest, size, _) = sha256_file_meta(&staged.path().join(name))?;
            if size == 0 {
                return Err(format!("Empty file in map import · {name}"));
            }
            digests.insert(name.clone(), digest);
        }
        next.file_digests = Some(digests);
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        atomic_write_bytes(&staged.path().join("workshop.json"), &bytes)?;
        fs::rename(staged.path(), &dest)
            .map_err(|e| format!("Cannot publish map at {} · {e}", dest.display()))?;
        let _ = staged.keep();
        return Ok(next);
    }
    unreachable!()
}

pub(super) fn delete(entry: &WorkshopMapEntry) -> Result<(), String> {
    let _guard = LIBRARY_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    if !valid_entry(entry) {
        return Err("Invalid workshop map ID or filename".into());
    }
    let root = get_workshop_library_dir();
    let dir = current_dir(entry)?;
    let mut names: Vec<&str> = std::iter::once(entry.map_file_rel.as_str())
        .chain(entry.extra_files_rel.iter().map(String::as_str))
        .chain(entry.thumb_file_rel.as_deref())
        .collect();
    for name in &names {
        let path = dir.join(name);
        if path.try_exists().map_err(|e| e.to_string())? {
            verify_file(entry, name, &path)?;
        }
    }
    names.push("workshop.json");
    let trash = tempfile::Builder::new()
        .prefix(".removing-")
        .tempdir_in(&root)
        .map_err(|e| e.to_string())?;
    let mut moved = Vec::new();
    let result = (|| -> io::Result<()> {
        for name in names {
            let from = dir.join(name);
            let to = trash.path().join(name);
            match from.symlink_metadata() {
                Ok(meta) if meta.is_file() => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound && name != "workshop.json" => {
                    continue
                }
                Err(e) => return Err(e),
                _ => return Err(io::Error::other(format!("Not a map file: {name}"))),
            }
            fs::rename(&from, &to)?;
            moved.push((from, to));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let mut recovered = true;
        for (from, to) in moved.into_iter().rev() {
            if crate::upk_engine::publish_new_file(&to, &from).is_err() {
                recovered = false;
            }
        }
        if !recovered {
            return Err(format!(
                "Could not finish deleting the map · {e}. Original files saved at {}",
                trash.keep().display()
            ));
        }
        return Err(format!("Could not delete the map · {e}"));
    }
    // Only an empty directory may be removed. Untracked files stay where they were.
    let _ = fs::remove_dir(&dir);
    Ok(())
}

pub(super) fn add_thumbnail(entry: &mut WorkshopMapEntry, image: &RgbaImage) -> Result<(), String> {
    let _guard = LIBRARY_WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = get_workshop_library_dir().join(&entry.id);
    if read_entry(&dir).as_ref() != Some(entry) {
        return Err("Map changed while downloading thumbnail".into());
    }
    let thumbnail = dir.join("thumb.png");
    let temp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    image
        .save_with_format(temp.path(), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let mut updated = entry.clone();
    if let Some(hashes) = updated.file_digests.as_mut() {
        hashes.insert("thumb.png".into(), sha256_file_meta(temp.path())?.0);
    }
    temp.persist_noclobber(&thumbnail)
        .map_err(|e| e.to_string())?;
    updated.thumb_file_rel = Some("thumb.png".into());
    let bytes = serde_json::to_vec_pretty(&updated).map_err(|e| e.to_string())?;
    if let Err(e) = atomic_write_bytes(&dir.join("workshop.json"), &bytes) {
        let _ = fs::remove_file(thumbnail);
        return Err(e);
    }
    *entry = updated;
    Ok(())
}
