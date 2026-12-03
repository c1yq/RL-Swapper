//! Unified `Downloads\RL Swapper` hub paths, 3-tier Pristine Vault, restore & border self-healing.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::package::*;
#[allow(unused_imports)]
use super::props_and_paint::*;
#[allow(unused_imports)]
use super::swap::*;

// ── Unified `Downloads\RL Swapper` Hub, 3-Tier Pristine Vault & Self-Healing Cutout Engine ──

pub(super) fn copy_dir_non_destructive(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_non_destructive(&sp, &dp);
        } else if sp.is_file() && !dp.exists() {
            let _ = fs::copy(&sp, &dp);
        }
    }
}

pub(super) fn ensure_hub_subdirs_and_migrate(hub: &Path) {
    for sub in [
        "Presets",
        "Custom Items/Decals",
        "Custom Items/PFP",
        "Custom Items/Banners",
        "Custom Items/Balls",
        "Custom Items/HUD",
        "Custom Items/Skies",
        "Custom Items/Flags",
        "Custom Items/Loading Screens",
        "Workshop Maps",
        "Workshop Textures",
        "Backups/Pristine Vault",
        "Active Studio",
        "Cache/Icons",
        "Cache/Meshes",
        "Cache/Workshop Thumbs",
    ] {
        let _ = fs::create_dir_all(hub.join(sub));
    }

    let marker = hub.join("_migrated_v8.marker");
    if marker.exists() {
        return;
    }

    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let legacy = PathBuf::from(local_app).join("RLSwapper");
        if legacy.is_dir() && legacy != hub {
            copy_dir_non_destructive(&legacy.join("pristine_backups"), &hub.join("Backups/Pristine Vault"));
            copy_dir_non_destructive(&legacy.join("active_studio"), &hub.join("Active Studio"));
            copy_dir_non_destructive(&legacy.join("icon_cache"), &hub.join("Cache/Icons"));
            copy_dir_non_destructive(&legacy.join("workshop_maps"), &hub.join("Workshop Maps"));
            for fname in ["swapper_state_v4.json", "presets_v4.json"] {
                let s = legacy.join(fname);
                let d = hub.join(fname);
                if s.is_file() && !d.exists() {
                    let _ = fs::copy(&s, &d);
                }
            }
        }
    }
    let _ = fs::write(&marker, b"RL Swapper v8 Downloads Hub initialized\n");
}

/// Returns the user-visible `Downloads\RL Swapper` hub directory (or `RL_SWAPPER_HUB_OVERRIDE` in tests),
/// automatically creating its subfolder hierarchy and migrating legacy `%LOCALAPPDATA%\RLSwapper` data once.
pub fn get_swapper_hub_dir() -> PathBuf {
    if let Ok(ovr) = std::env::var("RL_SWAPPER_HUB_OVERRIDE") {
        if !ovr.trim().is_empty() {
            let p = PathBuf::from(ovr);
            ensure_hub_subdirs_and_migrate(&p);
            return p;
        }
    }
    static HUB_DIR: OnceLock<PathBuf> = OnceLock::new();
    HUB_DIR
        .get_or_init(|| {
            let base = std::env::var("USERPROFILE")
                .map(|u| PathBuf::from(u).join("Downloads"))
                .ok()
                .filter(|d| d.is_dir())
                .or_else(|| std::env::var("LOCALAPPDATA").ok().map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from("."));
            let p = base.join("RL Swapper");
            ensure_hub_subdirs_and_migrate(&p);
            p
        })
        .clone()
}

pub fn get_appdata_dir() -> PathBuf {
    get_swapper_hub_dir()
}

pub fn get_presets_dir() -> PathBuf {
    let p = get_swapper_hub_dir().join("Presets");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn get_custom_items_dir(category: &str) -> PathBuf {
    let p = get_swapper_hub_dir().join("Custom Items").join(category);
    let _ = fs::create_dir_all(&p);
    p
}

pub fn get_pristine_vault_dir() -> PathBuf {
    let p = get_swapper_hub_dir().join("Backups").join("Pristine Vault");
    let _ = fs::create_dir_all(&p);
    p
}

/// Appends a human-readable entry to `Downloads\RL Swapper\swap_history.log`.
pub fn append_swap_history_log(action: &str) {
    use std::io::Write;
    let log_path = get_swapper_hub_dir().join("swap_history.log");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(f, "[t={}] {}", ts, action);
    }
}

pub fn vault_backup_path(upk_path: &Path) -> PathBuf {
    let name = upk_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let clean = name.strip_suffix(".bak").unwrap_or(&name);
    get_pristine_vault_dir().join(clean)
}

pub fn bak_path_for(upk_path: &Path) -> PathBuf {
    let s = upk_path.to_string_lossy();
    if s.to_lowercase().ends_with(".bak") {
        upk_path.to_path_buf()
    } else {
        PathBuf::from(format!("{}.bak", s))
    }
}

/// Returns true if an `AvatarBorder_*_SF.upk` has opaque custom PFP pixels in its center `(60, 60)`.
/// Results are memoized in-process keyed by `(path, file_size, modified_time)` and computed in a single
/// UPK unpack pass instead of decompressing the package twice.
pub fn is_avatar_border_modified(upk_path: &Path) -> bool {
    let fname = upk_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if !(fname.starts_with("avatarborder_") || fname == "paca6f52bcd3aad77dd19_sf.upk")
        || fname.ends_with("_t_sf.upk")
        || !upk_path.exists()
    {
        return false;
    }

    static BORDER_HEALTH_CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<PathBuf, (u64, u128, bool)>>,
    > = std::sync::OnceLock::new();

    let sig = fs::metadata(upk_path).ok().map(|m| {
        let mtime = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        (m.len(), mtime)
    });

    if let Some((sz, mtime)) = sig {
        let cache = BORDER_HEALTH_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Ok(guard) = cache.lock() {
            if let Some(&(c_sz, c_mt, c_res)) = guard.get(upk_path) {
                if c_sz == sz && c_mt == mtime {
                    return c_res;
                }
            }
        }
    }

    let modified = if let Ok((upk, _)) = unpack_upk_from_disk(upk_path) {
        let marker = [0x00, 0xE1, 0x00, 0x00, 0x00, 0xE1, 0x00, 0x00]; // (57600, 57600)
        let bytes = &upk.file_bytes;
        let mut saw_120_marker = false;
        let mut center_opaque = false;
        let mut search_from = 0usize;
        while search_from + 8 <= bytes.len() {
            if let Some(rel) = bytes[search_from..].windows(8).position(|w| w == marker) {
                saw_120_marker = true;
                let pos = search_from + rel;
                let center_off = pos + 8 + (60 * 120 + 60) * 4;
                if center_off + 4 <= bytes.len() && bytes[center_off + 3] > 16 {
                    center_opaque = true;
                    break;
                }
                search_from = pos + 8;
            } else {
                break;
            }
        }
        if center_opaque {
            true
        } else if !saw_120_marker {
            crate::custom_studio::detect_modified_border_from_exports(&upk, upk_path.parent())
        } else {
            false
        }
    } else {
        false
    };

    if let Some((sz, mtime)) = sig {
        let cache = BORDER_HEALTH_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
        if let Ok(mut guard) = cache.lock() {
            if guard.len() > 1024 {
                guard.clear();
            }
            guard.insert(upk_path.to_path_buf(), (sz, mtime, modified));
        }
    }
    modified
}

pub(super) const SHADOW_ALPHAS: [u8; 9] = [150, 84, 68, 55, 40, 27, 17, 9, 3];

pub fn sanitize_avatar_border_cutout(img: &mut RgbaImage) {
    if img.width() != 120 || img.height() != 120 {
        return;
    }
    for y in 21..=98 {
        for x in 21..=98 {
            let d = (x - 21).min(98 - x).min(y - 21).min(98 - y) as usize;
            let px = if d == 0 {
                Rgba([40, 40, 40, 150])
            } else if d < SHADOW_ALPHAS.len() {
                Rgba([0, 0, 0, SHADOW_ALPHAS[d]])
            } else {
                Rgba([0, 0, 0, 0])
            };
            img.put_pixel(x, y, px);
        }
    }
}

/// Surgically repairs an `AvatarBorder_*_SF.upk` in-place by restoring its transparent 78x78 cutout.
pub fn repair_avatar_border_upk(upk_path: &Path) -> bool {
    let Ok((unpacked, orig_raw)) = unpack_upk_from_disk(upk_path) else {
        return false;
    };
    let mut mod_bytes = unpacked.file_bytes.clone();
    let marker = [0x00, 0xE1, 0x00, 0x00, 0x00, 0xE1, 0x00, 0x00]; // (57600, 57600)
    let mut patched_any = false;
    let mut search_from = 0usize;
    while search_from + 8 <= mod_bytes.len() {
        let Some(rel) = mod_bytes[search_from..].windows(8).position(|w| w == marker) else {
            break;
        };
        let pos = search_from + rel;
        let pix_start = pos + 8;
        if pix_start + 57600 <= mod_bytes.len() {
            let mut img = RgbaImage::new(120, 120);
            for i in 0..(120 * 120) {
                let b = mod_bytes[pix_start + i * 4];
                let g = mod_bytes[pix_start + i * 4 + 1];
                let r = mod_bytes[pix_start + i * 4 + 2];
                let a = mod_bytes[pix_start + i * 4 + 3];
                img.put_pixel((i % 120) as u32, (i / 120) as u32, Rgba([r, g, b, a]));
            }
            sanitize_avatar_border_cutout(&mut img);
            for i in 0..(120 * 120) {
                let p = img.get_pixel((i % 120) as u32, (i / 120) as u32);
                mod_bytes[pix_start + i * 4] = p[2];
                mod_bytes[pix_start + i * 4 + 1] = p[1];
                mod_bytes[pix_start + i * 4 + 2] = p[0];
                mod_bytes[pix_start + i * 4 + 3] = p[3];
            }
            patched_any = true;
            search_from = pix_start + 57600;
        } else {
            break;
        }
    }
    if !patched_any {
        return false;
    }
    rebuild_upk_selective_chunks(&orig_raw, &unpacked, &mod_bytes, &unpacked.key, upk_path).is_ok()
}

fn clear_readonly(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        let mut perm = meta.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = fs::set_permissions(path, perm);
        }
    }
}

/// Ensures that a pristine backup exists in both `<pkg>.bak` and `%LOCALAPPDATA%\RLSwapper\pristine_backups\<pkg>`,
/// and restores `<pkg>` to pristine before applying a new modification.
pub fn ensure_pristine_before_swap(target_path: &Path) -> Result<PathBuf, String> {
    let bak = bak_path_for(target_path);
    let vpath = vault_backup_path(target_path);

    if !vpath.exists() {
        let src = if bak.exists() { &bak } else { target_path };
        if src.exists() {
            if !is_avatar_border_modified(src) {
                clear_readonly(&vpath);
                if fs::copy(src, &vpath).is_ok() {
                    clear_readonly(&vpath);
                }
            }
        }
    }

    if bak.exists() {
        let restore_src = if is_avatar_border_modified(&bak) && vpath.exists() {
            &vpath
        } else {
            &bak
        };
        clear_readonly(target_path);
        fs::copy(restore_src, target_path).map_err(|e| e.to_string())?;
    } else if target_path.exists() {
        if is_avatar_border_modified(target_path) {
            if vpath.exists() && !is_avatar_border_modified(&vpath) {
                clear_readonly(target_path);
                let _ = fs::copy(&vpath, target_path);
            } else {
                repair_avatar_border_upk(target_path);
            }
        }
        clear_readonly(&bak);
        fs::copy(target_path, &bak).map_err(|e| e.to_string())?;
        clear_readonly(&bak);
        if !is_avatar_border_modified(target_path) {
            clear_readonly(&vpath);
            if fs::copy(target_path, &vpath).is_ok() {
                clear_readonly(&vpath);
            }
        }
    }

    Ok(bak)
}

/// Restores a single modified package using the 3-Tier system (`.bak` -> Pristine Vault -> Self-Healing Cutout Repair).
pub fn restore_single_package(upk_path: &Path) -> bool {
    let bak = bak_path_for(upk_path);
    let vpath = vault_backup_path(upk_path);
    let mut restored = false;

    let use_src = if bak.exists() {
        if is_avatar_border_modified(&bak) && vpath.exists() {
            Some(&vpath)
        } else {
            Some(&bak)
        }
    } else if vpath.exists() {
        Some(&vpath)
    } else {
        None
    };

    if let Some(src) = use_src {
        clear_readonly(upk_path);
        if fs::copy(src, upk_path).is_ok() {
            restored = true;
            if bak.exists() {
                clear_readonly(&bak);
                let _ = fs::remove_file(&bak);
            }
        }
    }

    if upk_path.exists() && is_avatar_border_modified(upk_path) && repair_avatar_border_upk(upk_path) {
        restored = true;
    }
    restored
}

