//! Integrity checks for the original controls and graphics files.

use crate::input_ini::INPUT_INI_ABSENT_MARKER;
use crate::upk_engine::{
    atomic_write_bytes, atomic_write_with_mode, remove_file_checked, sha256_bytes,
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

static WRITE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Original {
    missing: bool,
    digest: String,
}

pub fn receipt_path(backup: &Path) -> PathBuf {
    backup.with_extension("swapper-bak.json")
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Cannot inspect {} · {e}", path.display())),
        Ok(meta) if !meta.is_file() => {
            Err(format!("Expected a regular file at {}", path.display()))
        }
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|e| format!("Cannot read {} · {e}", path.display())),
    }
}

fn read_receipt(backup: &Path) -> Result<Option<Original>, String> {
    let path = receipt_path(backup);
    read_file(&path)?
        .map(|b| {
            serde_json::from_slice(&b)
                .map_err(|e| format!("Cannot validate {} · {e}", path.display()))
        })
        .transpose()
}

/// Read the exact bytes that will be restored. Legacy backups have no digest.
fn verified(backup: &Path) -> Result<Option<Vec<u8>>, String> {
    let raw = read_file(backup)?.ok_or_else(|| format!("Missing backup {}", backup.display()))?;
    if let Some(record) = read_receipt(backup)? {
        if record.digest != sha256_bytes(&raw) || (record.missing && raw != INPUT_INI_ABSENT_MARKER)
        {
            return Err(format!(
                "Backup changed or damaged · {}. Preserved current settings.",
                backup.display()
            ));
        }
        return Ok((!record.missing).then_some(raw));
    }
    if raw == INPUT_INI_ABSENT_MARKER {
        return Ok(None);
    }
    if raw.is_empty() {
        return Err(format!("Empty settings backup · {}", backup.display()));
    }
    crate::graphics_ini::validate_editable_ini(backup)?;
    Ok(Some(raw))
}

/// Returns whether a restore will remove an INI that the app created.
pub fn validate_restore(ini: &Path, backup: &Path) -> Result<bool, String> {
    read_file(ini)?;
    verified(backup).map(|original| original.is_none())
}

/// Refuse to silently promote a modified live INI after the user lost its backup.
pub fn validate_existing(ini: &Path, backup: &Path) -> Result<(), String> {
    if backup.try_exists().map_err(|e| e.to_string())? {
        validate_restore(ini, backup)?;
    } else if let Some(record) = read_receipt(backup)? {
        let current = read_file(ini)?;
        let unchanged = match current {
            Some(bytes) => !record.missing && sha256_bytes(&bytes) == record.digest,
            None => record.missing,
        };
        if !unchanged {
            return Err(format!(
                "Missing original settings backup · {}",
                backup.display()
            ));
        }
    }
    Ok(())
}

/// Imports replace an entire file. A patch must match the exact bytes it was built from.
pub(crate) enum Baseline<'a> {
    Import,
    Patch(Option<&'a [u8]>),
}
pub(crate) fn apply(
    ini: &Path,
    backup: &Path,
    next: &[u8],
    readonly: bool,
    expected: Baseline<'_>,
) -> Result<(), String> {
    let _guard = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let current = read_file(ini)?;
    if matches!(expected, Baseline::Patch(bytes) if current.as_deref()!=bytes) {
        return Err(format!(
            "{} changed during editing. Refresh and retry.",
            ini.display()
        ));
    }
    validate_existing(ini, backup)?;
    let new = !backup.try_exists().map_err(|e| e.to_string())?;
    if new {
        let raw = current.as_deref().unwrap_or(INPUT_INI_ABSENT_MARKER);
        let receipt = Original {
            missing: current.is_none(),
            digest: sha256_bytes(raw),
        };
        let data = serde_json::to_vec(&receipt).map_err(|e| e.to_string())?;
        // A crash between these writes leaves a receipt matching the untouched live file.
        atomic_write_bytes(&receipt_path(backup), &data)?;
        atomic_write_bytes(backup, raw)?;
        verified(backup)?;
    }
    if read_file(ini)? != current {
        return Err(format!(
            "{} changed during backup. Preserved both versions.",
            ini.display()
        ));
    }
    if let Err(e) = atomic_write_with_mode(ini, next, readonly) {
        if new && remove_file_checked(backup).is_ok() {
            let _ = remove_file_checked(&receipt_path(backup));
        }
        return Err(e);
    }
    Ok(())
}

pub(crate) fn restore(ini: &Path, backup: &Path) -> Result<(), String> {
    let _guard = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let current = read_file(ini)?;
    let original = verified(backup)?;
    if read_file(ini)? != current {
        return Err(format!(
            "{} changed during restore. Try again.",
            ini.display()
        ));
    }
    match original {
        Some(raw) => atomic_write_bytes(ini, &raw)?,
        None => remove_file_checked(ini)?,
    }
    remove_file_checked(backup)
        .map_err(|e| format!("Restored settings. Could not remove backup · {e}"))?;
    remove_file_checked(&receipt_path(backup))
        .map_err(|e| format!("Restored settings. Could not remove verification record · {e}"))
}

#[cfg(test)]
mod tests {
    use crate::{graphics_ini::*, input_ini::*};
    use std::fs;

    #[test]
    fn corrupted_input_backup_does_not_replace_live_bindings() {
        let path = ta_input_ini_path().unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = b"[TAGame.PlayerInput_TA]\r\nTapTime=0.25\r\n";
        fs::write(&path, original).unwrap();
        apply_input_ini_settings(&InputIniSettings::default(), false).unwrap();
        let live = fs::read(&path).unwrap();
        let backup = ta_input_bak_path(&path);
        fs::write(&backup, b"[TAGame.PlayerInput_TA]\r\nTapTime=0.35\r\n").unwrap();
        assert!(restore_input_ini_backup().is_err());
        assert_eq!(fs::read(&path).unwrap(), live);
        assert!(backup.exists());
        fs::write(&backup, original).unwrap();
        restore_input_ini_backup().unwrap();
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[test]
    fn graphics_backup_truncated_to_zero_cannot_be_applied_or_restored() {
        let path = ta_system_settings_path().unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"[SystemSettings]\r\nResX=1280\r\n").unwrap();
        apply_graphics_ini_settings(&GraphicsPresetId::ProEsport.config(), false).unwrap();
        let live = fs::read(&path).unwrap();
        let backup = ta_system_settings_bak_path(&path);
        fs::write(&backup, b"").unwrap();
        assert!(
            apply_graphics_ini_settings(&GraphicsPresetId::UltraCrisp.config(), false).is_err()
        );
        assert!(restore_graphics_ini_backup().is_err());
        assert_eq!(fs::read(path).unwrap(), live);
        assert!(backup.is_file());
    }

    #[test]
    fn a_real_file_equal_to_the_old_absence_marker_is_restored_as_a_file() {
        let path = ta_system_settings_path().unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, INPUT_INI_ABSENT_MARKER).unwrap();
        apply_graphics_ini_settings(&GraphicsPresetId::ProEsport.config(), false).unwrap();
        restore_graphics_ini_backup().unwrap();
        assert_eq!(fs::read(path).unwrap(), INPUT_INI_ABSENT_MARKER);
    }

    #[test]
    fn original_absence_is_preserved_and_incompatible_live_path_blocks_restore() {
        let path = ta_system_settings_path().unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        apply_graphics_ini_settings(&GraphicsPresetId::ProEsport.config(), false).unwrap();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(restore_graphics_ini_backup().is_err());
        assert!(ta_system_settings_bak_path(&path).is_file());
        fs::remove_dir(&path).unwrap();
        restore_graphics_ini_backup().unwrap();
        assert!(!path.exists() && !ta_system_settings_bak_path(&path).exists());
    }
}
