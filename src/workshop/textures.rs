//! Validate all texture sources first and only publish fully written files.
use super::*;
use crate::upk_engine::{atomic_copy_file, publish_new_file, sha256_file_meta};

pub(super) struct Install<'a> {
    dir: &'a Path,
    staging: tempfile::TempDir,
    seen: HashSet<String>,
    files: Vec<(String, String)>,
    skipped: usize,
}

impl<'a> Install<'a> {
    pub(super) fn new(dir: &'a Path) -> Result<Self, String> {
        let staging = tempfile::Builder::new()
            .prefix(".textures-")
            .tempdir_in(dir)
            .map_err(|e| format!("Cannot stage textures in {} · {e}", dir.display()))?;
        Ok(Self {
            dir,
            staging,
            seen: HashSet::new(),
            files: Vec::new(),
            skipped: 0,
        })
    }

    pub(super) fn skipped(&self) -> usize {
        self.skipped
    }

    pub(super) fn add_folder(&mut self, src: &Path) -> Result<(), String> {
        for entry in walkdir::WalkDir::new(src).max_depth(3).sort_by_file_name() {
            let entry = entry.map_err(|e| format!("Cannot read Workshop textures · {e}"))?;
            if !entry.file_type().is_file() {
                continue;
            }
            if entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("upk") || ext.eq_ignore_ascii_case("tfc")
                })
            {
                self.add(entry.path())?;
            }
        }
        Ok(())
    }

    pub(super) fn add(&mut self, src: &Path) -> Result<(), String> {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| is_single_normal_filename(n))
            .ok_or("Invalid Workshop texture name")?;
        let meta = src
            .symlink_metadata()
            .map_err(|e| format!("Cannot read Workshop file {} · {e}", src.display()))?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(format!("Invalid or empty Workshop texture {name}"));
        }
        if !self.seen.insert(name.to_ascii_lowercase()) {
            self.skipped += 1;
            return Ok(());
        }
        let dst = self.dir.join(name);
        match dst.symlink_metadata() {
            Ok(meta) if meta.is_file() && meta.len() > 0 => {
                self.skipped += 1;
                return Ok(());
            }
            Ok(_) => return Err(format!("Invalid texture destination {}", dst.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("Cannot inspect {} · {e}", dst.display())),
        }
        let staged = self.staging.path().join(name);
        atomic_copy_file(src, &staged)?;
        let (hash, size, _) = sha256_file_meta(&staged)?;
        if size != meta.len() {
            return Err(format!("Texture changed while copying {name}"));
        }
        self.files.push((name.to_owned(), hash));
        Ok(())
    }

    pub(super) fn commit(
        self,
        finish: impl FnOnce() -> Result<(), String>,
    ) -> Result<Vec<String>, String> {
        let mut published = 0;
        let result = (|| {
            for (name, _) in &self.files {
                publish_new_file(&self.staging.path().join(name), &self.dir.join(name))
                    .map_err(|e| format!("Cannot install {name} · {e}"))?;
                published += 1;
            }
            finish()
        })();
        if let Err(mut e) = result {
            for (name, hash) in &self.files[..published] {
                let path = self.dir.join(name);
                if !sha256_file_meta(&path).is_ok_and(|(h, _, _)| h == *hash)
                    || fs::remove_file(&path).is_err()
                {
                    e.push_str(&format!(" · Check {name}, rollback could not remove it"));
                }
            }
            return Err(e);
        }
        Ok(self.files.into_iter().map(|(name, _)| name).collect())
    }
}

pub(super) fn extract_cache(file: File, dir: &Path) -> Result<usize, String> {
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid textures ZIP · {e}"))?;
    let staging = tempfile::Builder::new()
        .prefix(".extract-")
        .tempdir_in(dir.parent().unwrap_or(dir))
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    const MAX: u64 = 512 * 1024 * 1024;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if !entry.is_file() {
            continue;
        }
        let Some(name) = Path::new(entry.name())
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if name.starts_with('.')
            || !is_single_normal_filename(&name)
            || !lower.ends_with(".upk") && !lower.ends_with(".tfc")
        {
            continue;
        }
        if !seen.insert(lower) {
            continue;
        }
        if entry.size() == 0 || entry.size() > MAX {
            return Err(format!("Invalid texture size for {name}"));
        }
        let mut out = File::create(staging.path().join(&name)).map_err(|e| e.to_string())?;
        let size =
            io::copy(&mut (&mut entry).take(MAX + 1), &mut out).map_err(|e| e.to_string())?;
        if size != entry.size() {
            return Err(format!("Incomplete texture {name}"));
        }
        out.sync_all().map_err(|e| e.to_string())?;
        files.push(name);
    }
    // A damaged download cannot truncate a previously cached file.
    for name in &files {
        atomic_copy_file(&staging.path().join(name), &dir.join(name))?;
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_map_commit_removes_only_new_unchanged_files() {
        let root = tempfile::tempdir().unwrap();
        let dst = root.path().join("game");
        let src = root.path().join("library");
        fs::create_dir(&dst).unwrap();
        fs::create_dir(&src).unwrap();
        for name in ["mine.upk", "other.upk", "new.tfc"] {
            fs::write(src.join(name), b"data").unwrap();
        }
        fs::write(dst.join("mine.upk"), b"existing").unwrap();
        let mut install = Install::new(&dst).unwrap();
        install.add_folder(&src).unwrap();
        assert_eq!(install.skipped(), 1);
        let err = install
            .commit(|| {
                assert!(dst.join("new.tfc").is_file());
                fs::write(dst.join("other.upk"), b"modified").unwrap();
                Err("failed commit".into())
            })
            .unwrap_err();
        assert!(err.contains("other.upk"));
        assert!(!dst.join("new.tfc").exists());
        assert_eq!(fs::read(dst.join("other.upk")).unwrap(), b"modified");
        assert_eq!(fs::read(dst.join("mine.upk")).unwrap(), b"existing");
    }
    #[test]
    fn concurrent_new_file_is_never_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let dst = root.path().join("game");
        fs::create_dir(&dst).unwrap();
        let src = root.path().join("new.upk");
        fs::write(&src, b"pack").unwrap();
        let mut install = Install::new(&dst).unwrap();
        install.add(&src).unwrap();
        fs::write(dst.join("new.upk"), b"external").unwrap();
        assert!(install.commit(|| Ok(())).is_err());
        assert_eq!(fs::read(dst.join("new.upk")).unwrap(), b"external");
    }
}
