//! User-Confirmed GitHub Release Auto-Updater (`https://github.com/c1yq/RL-Swapper`).
//!
//! Checks the GitHub Releases API asynchronously without ever modifying binaries
//! automatically. Downloads, verifies PE headers, stages `<dir>\RL_Swapper.new.exe`,
//! and swaps/relaunches ONLY after the user explicitly accepts the update.

use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const GITHUB_REPO_OWNER: &str = "c1yq";
pub const GITHUB_REPO_NAME: &str = "RL-Swapper";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/c1yq/RL-Swapper/releases";
pub const GITHUB_LATEST_API_URL: &str =
    "https://api.github.com/repos/c1yq/RL-Swapper/releases/latest";
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Opens an `http://` or `https://` URL safely via Win32 `ShellExecuteW` (never `cmd.exe`),
/// preventing shell metacharacter (`&`, `|`) injection and avoiding console window flashes.
#[cfg(target_os = "windows")]
pub fn open_url_safely(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Refused to open non-HTTP(S) URL.".into());
    }
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::shellapi::ShellExecuteW;
    use winapi::um::winuser::SW_SHOWNORMAL;
    let op: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = std::ffi::OsStr::new(trimmed).encode_wide().chain(Some(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
    };
    if res <= 32 {
        return Err(format!("Failed opening URL (ShellExecuteW code {})", res));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_url_safely(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Refused to open non-HTTP(S) URL.".into());
    }
    std::process::Command::new("xdg-open")
        .arg(trimmed)
        .spawn()
        .map_err(|e| format!("Failed opening browser: {e}"))?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ReleaseUpdateInfo {
    pub tag_name: String,
    pub release_name: String,
    pub notes: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GhReleasePayload {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GhReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Parses GitHub release tags such as `"v5"`, `"v5.1"`, `"v5.1.2"`, `"4.2.0"`, `"v5.2.1+win64"`,
/// or `"v5-pt"` into `(major, minor, patch, is_stable)` for deterministic ordering.
pub fn parse_version_tuple(raw: &str) -> Option<(u64, u64, u64, bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split_once('+').map_or(trimmed, |(before, _)| before);
    let (core, is_stable) = match without_build.split_once('-') {
        Some((c, _pre)) => (c, false),
        None => (without_build, true),
    };
    let mut parts = core.split('.').map(|s| s.trim());
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(s) if !s.is_empty() => s.parse::<u64>().ok()?,
        _ => 0,
    };
    let patch = match parts.next() {
        Some(s) if !s.is_empty() => s.parse::<u64>().ok()?,
        _ => 0,
    };
    Some((major, minor, patch, is_stable))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    extra: u64,
    prerelease: Option<Vec<PreId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Alpha(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (PreId::Num(a), PreId::Num(b)) => a.cmp(b),
            (PreId::Num(_), PreId::Alpha(_)) => std::cmp::Ordering::Less,
            (PreId::Alpha(_), PreId::Num(_)) => std::cmp::Ordering::Greater,
            (PreId::Alpha(a), PreId::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let core_ord = (self.major, self.minor, self.patch, self.extra)
            .cmp(&(other.major, other.minor, other.patch, other.extra));
        if core_ord != std::cmp::Ordering::Equal {
            return core_ord;
        }
        match (&self.prerelease, &other.prerelease) {
            (None, None) => std::cmp::Ordering::Equal,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(_), None) => std::cmp::Ordering::Less,
            (Some(a), Some(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_version_semver(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split_once('+').map_or(trimmed, |(before, _)| before);
    let (core, pre_opt) = match without_build.split_once('-') {
        Some((c, pre)) if !pre.trim().is_empty() => (c, Some(pre.trim())),
        Some((c, _)) => (c, Some("")),
        None => (without_build, None),
    };
    let mut parts = core.split('.').map(|s| s.trim());
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(s) if !s.is_empty() => s.parse::<u64>().ok()?,
        _ => 0,
    };
    let patch = match parts.next() {
        Some(s) if !s.is_empty() => s.parse::<u64>().ok()?,
        _ => 0,
    };
    let extra = match parts.next() {
        Some(s) if !s.is_empty() => s.parse::<u64>().ok()?,
        _ => 0,
    };
    let prerelease = pre_opt.map(|p| {
        p.split('.')
            .map(|seg| {
                let s = seg.trim();
                if let Ok(n) = s.parse::<u64>() {
                    PreId::Num(n)
                } else {
                    PreId::Alpha(s.to_ascii_lowercase())
                }
            })
            .collect()
    });
    Some(ParsedVersion {
        major,
        minor,
        patch,
        extra,
        prerelease,
    })
}

/// Returns `true` strictly when `candidate` represents a newer release than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_version_semver(current), parse_version_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn is_installer_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("setup") || n.contains("installer")
}

fn select_best_asset(assets: &[GhReleaseAsset]) -> Option<&GhReleaseAsset> {
    let is_exe = |a: &GhReleaseAsset| a.name.to_ascii_lowercase().ends_with(".exe");
    let is_zip = |a: &GhReleaseAsset| a.name.to_ascii_lowercase().ends_with(".zip");
    let mentions_swapper = |a: &GhReleaseAsset| a.name.to_ascii_lowercase().contains("swapper");
    let is_installer = |a: &GhReleaseAsset| is_installer_name(&a.name);

    assets
        .iter()
        .find(|a| is_exe(a) && mentions_swapper(a) && !is_installer(a))
        .or_else(|| assets.iter().find(|a| is_exe(a) && !is_installer(a)))
        .or_else(|| assets.iter().find(|a| is_zip(a) && mentions_swapper(a)))
        .or_else(|| assets.iter().find(|a| is_zip(a)))
}

/// Queries `https://api.github.com/repos/c1yq/RL-Swapper/releases/latest` and returns `Some(info)`
/// ONLY when a newer stable release than `CURRENT_APP_VERSION` exists.
pub fn check_latest_github_release() -> Result<Option<ReleaseUpdateInfo>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(format!("RL-Swapper/{}", CURRENT_APP_VERSION))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(GITHUB_LATEST_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("Update check failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status().as_u16()));
    }

    let payload: GhReleasePayload = resp
        .json()
        .map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;

    if payload.draft || payload.prerelease {
        return Ok(None);
    }
    if !is_newer_version(CURRENT_APP_VERSION, &payload.tag_name) {
        return Ok(None);
    }

    let best = select_best_asset(&payload.assets);
    let html_url = if payload.html_url.is_empty() {
        GITHUB_RELEASES_URL.to_string()
    } else {
        payload.html_url
    };
    let release_name = if payload.name.trim().is_empty() {
        format!("RL Swapper {}", payload.tag_name)
    } else {
        payload.name
    };

    Ok(Some(ReleaseUpdateInfo {
        tag_name: payload.tag_name,
        release_name,
        notes: payload.body.trim().to_string(),
        html_url,
        download_url: best.map(|a| a.browser_download_url.clone()),
        asset_name: best.map(|a| a.name.clone()),
        asset_size: best.filter(|a| a.size > 0).map(|a| a.size),
    }))
}

const MAX_UPDATE_BYTES: usize = 200 * 1024 * 1024;

/// Validates that `bytes` looks like a real Windows PE executable (`MZ` + `PE\0\0` signature + >= 512 KB).
pub fn validate_windows_pe_bytes(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 512 * 1024 {
        return Err(format!(
            "Downloaded binary is too small ({} bytes) — update aborted for safety.",
            bytes.len()
        ));
    }
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return Err("Downloaded file is not a valid Windows executable (missing MZ header).".into());
    }
    let pe_off = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    let pe_end = pe_off
        .checked_add(4)
        .ok_or_else(|| "Downloaded file has an invalid PE header offset.".to_string())?;
    if pe_end > bytes.len() || &bytes[pe_off..pe_end] != b"PE\0\0" {
        return Err("Downloaded file is not a valid Windows PE executable (missing PE signature).".into());
    }
    Ok(())
}

/// Removes leftover `*.old.exe` / `*.new.exe` staging files from a prior update on app startup.
pub fn cleanup_old_update_artifacts() {
    let Ok(cur) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = cur.parent() else {
        return;
    };
    let stem = cur
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("RL_Swapper");
    let _ = fs::remove_file(dir.join(format!("{}.old.exe", stem)));
    let _ = fs::remove_file(dir.join(format!("{}.new.exe", stem)));
    let _ = fs::remove_file(dir.join(format!("{}.update.tmp", stem)));
}

/// Downloads the release `.exe` (or extracts the `.exe` inside a release `.zip`) into
/// `<current_exe_dir>\<stem>.new.exe`, validating the PE header before returning.
pub fn download_update_binary_with_progress<F>(
    info: &ReleaseUpdateInfo,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u64, Option<u64>),
{
    let dl_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "This release has no downloadable Windows binary asset.".to_string())?;
    let cur_exe = std::env::current_exe().map_err(|e| format!("Cannot resolve current executable: {e}"))?;
    let exe_dir = cur_exe
        .parent()
        .ok_or_else(|| "Cannot resolve executable directory".to_string())?;
    let stem = cur_exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("RL_Swapper");

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(format!("RL-Swapper/{}", CURRENT_APP_VERSION))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut resp = client
        .get(dl_url)
        .send()
        .map_err(|e| format!("Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", resp.status().as_u16()));
    }

    let resp_len = resp.content_length();
    let total = resp_len.or(info.asset_size);
    if let Some(t) = total {
        if t as usize > MAX_UPDATE_BYTES {
            return Err(format!("Update asset too large ({} MB) — aborted for safety.", t / (1024 * 1024)));
        }
    }
    let mut raw_buf: Vec<u8> = Vec::with_capacity(total.unwrap_or(14_000_000).min(64_000_000) as usize);
    let mut chunk = [0u8; 65536];
    let mut downloaded = 0u64;
    on_progress(0, total);
    loop {
        let n = resp
            .read(&mut chunk)
            .map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        if raw_buf.len().saturating_add(n) > MAX_UPDATE_BYTES {
            return Err("Update download exceeded 200 MB safety limit.".into());
        }
        raw_buf.extend_from_slice(&chunk[..n]);
        downloaded += n as u64;
        on_progress(downloaded, total);
    }
    if let Some(expected) = resp_len {
        if downloaded != expected {
            return Err(format!(
                "Download incomplete ({} of {} bytes received) — please retry.",
                downloaded, expected
            ));
        }
    }

    let is_zip = info
        .asset_name
        .as_deref()
        .map_or(false, |n| n.to_ascii_lowercase().ends_with(".zip"))
        || (raw_buf.len() >= 4 && &raw_buf[0..4] == b"PK\x03\x04");

    let exe_bytes = if is_zip {
        let cursor = std::io::Cursor::new(&raw_buf);
        let mut archive = zip::ZipArchive::new(cursor).map_err(|e| format!("Invalid update ZIP: {e}"))?;
        let idx = select_zip_exe_entry_index(&mut archive)
            .ok_or_else(|| "Release ZIP does not contain a portable .exe binary.".to_string())?;
        let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        let cap = (entry.size() as usize).min(64 * 1024 * 1024);
        let mut extracted = Vec::with_capacity(cap);
        let mut limited = (&mut entry).take((MAX_UPDATE_BYTES + 1) as u64);
        limited.read_to_end(&mut extracted).map_err(|e| e.to_string())?;
        if extracted.len() > MAX_UPDATE_BYTES {
            return Err("Extracted update binary exceeded 200 MB safety limit.".into());
        }
        extracted
    } else {
        raw_buf
    };

    validate_windows_pe_bytes(&exe_bytes)?;

    let staged_path = exe_dir.join(format!("{}.new.exe", stem));
    let mut f = File::create(&staged_path).map_err(|e| {
        format!(
            "Cannot write update to {} (folder may need write permission): {e}",
            staged_path.display()
        )
    })?;
    f.write_all(&exe_bytes).map_err(|e| format!("Failed writing update file: {e}"))?;
    f.sync_all().ok();
    Ok(staged_path)
}

fn select_zip_exe_entry_index<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Option<usize> {
    let mut chosen_idx = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let norm = entry.name().replace('\\', "/");
        let low = norm.to_ascii_lowercase();
        if low.starts_with("__macosx/") || low.contains("/__macosx/") {
            continue;
        }
        let base = norm.rsplit('/').next().unwrap_or(&norm);
        if base.starts_with("._") {
            continue;
        }
        let base_low = base.to_ascii_lowercase();
        if !base_low.ends_with(".exe") || is_installer_name(&base_low) {
            continue;
        }
        if base_low.contains("swapper") {
            return Some(i);
        }
        if chosen_idx.is_none() {
            chosen_idx = Some(i);
        }
    }
    chosen_idx
}

#[cfg(target_os = "windows")]
fn strip_windows_verbatim_prefix(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

/// Spawns a detached hidden Windows helper script that waits for the current process to exit,
/// atomically swaps `<cur_exe>` with `staged_exe` (with rollback to `.old.exe` on error),
/// and relaunches the updated application.
#[cfg(target_os = "windows")]
pub fn apply_downloaded_update_and_relaunch(staged_exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if !staged_exe.is_file() {
        return Err("Staged update executable not found.".into());
    }
    let cur_exe = std::env::current_exe().map_err(|e| format!("Cannot resolve current executable: {e}"))?;
    let exe_dir = cur_exe
        .parent()
        .ok_or_else(|| "Cannot resolve executable directory".to_string())?;
    let stem = cur_exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("RL_Swapper");
    let old_exe = exe_dir.join(format!("{}.old.exe", stem));
    let pid = std::process::id();

    // Write a short self-deleting batch script in %TEMP% to perform the post-exit swap safely
    let bat_path = std::env::temp_dir().join(format!("rl_swapper_update_{}.cmd", pid));
    let esc = |p: &Path| strip_windows_verbatim_prefix(p).replace('%', "%%");
    let cur_s = esc(&cur_exe);
    let dir_s = esc(exe_dir);
    let old_s = esc(&old_exe);
    let new_s = esc(staged_exe);
    let script = format!(
        "@echo off\r\n\
         chcp 65001 >NUL\r\n\
         setlocal\r\n\
         for /L %%I in (1,1,30) do (\r\n\
           tasklist /NH /FO CSV /FI \"PID eq {pid}\" 2>NUL | find /I \"\"\"{pid}\"\"\" >NUL\r\n\
           if errorlevel 1 goto swap\r\n\
           ping -n 2 127.0.0.1 >NUL\r\n\
         )\r\n\
         :swap\r\n\
         if exist \"{old_s}\" del /F /Q \"{old_s}\" >NUL 2>&1\r\n\
         for /L %%R in (1,1,15) do (\r\n\
           move /Y \"{cur_s}\" \"{old_s}\" >NUL 2>&1\r\n\
           if not errorlevel 1 goto place_new\r\n\
           ping -n 2 127.0.0.1 >NUL\r\n\
         )\r\n\
         goto launch\r\n\
         :place_new\r\n\
         move /Y \"{new_s}\" \"{cur_s}\" >NUL 2>&1\r\n\
         if errorlevel 1 (\r\n\
           if exist \"{old_s}\" move /Y \"{old_s}\" \"{cur_s}\" >NUL 2>&1\r\n\
         )\r\n\
         :launch\r\n\
         start \"\" /D \"{dir_s}\" \"{cur_s}\"\r\n\
         del /F /Q \"%~f0\" >NUL 2>&1\r\n"
    );
    fs::write(&bat_path, script).map_err(|e| format!("Failed creating update helper script: {e}"))?;

    std::process::Command::new("cmd.exe")
        .args(["/D", "/Q", "/C"])
        .raw_arg("call \"%RL_SWAPPER_UPD_BAT%\"")
        .env("RL_SWAPPER_UPD_BAT", strip_windows_verbatim_prefix(&bat_path))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed launching update helper: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn apply_downloaded_update_and_relaunch(_staged_exe: &Path) -> Result<(), String> {
    Err("In-place executable self-update is only supported on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parsing_and_comparison_handles_github_tags() {
        assert_eq!(parse_version_tuple("v5"), Some((5, 0, 0, true)));
        assert_eq!(parse_version_tuple("5.0.0"), Some((5, 0, 0, true)));
        assert_eq!(parse_version_tuple("v5-pt"), Some((5, 0, 0, false)));
        assert_eq!(parse_version_tuple("v4.1"), Some((4, 1, 0, true)));
        assert_eq!(parse_version_tuple("V5.2.3"), Some((5, 2, 3, true)));

        assert!(!is_newer_version("5.0.0", "v5"));
        assert!(!is_newer_version("5.0.0", "v5-pt"));
        assert!(!is_newer_version("5.0.0", "v4.1"));
        assert!(is_newer_version("5.0.0", "v5.1"));
        assert!(is_newer_version("5.0.0", "v5.0.1"));
        assert!(is_newer_version("5.0.0", "v6"));
        assert!(is_newer_version("v5-pt", "v5"));
    }

    #[test]
    fn asset_selection_and_pe_validation() {
        let assets = vec![
            GhReleaseAsset {
                name: "source.zip".into(),
                browser_download_url: "https://example.com/source.zip".into(),
                size: 1000,
            },
            GhReleaseAsset {
                name: "RL_Swapper.exe".into(),
                browser_download_url: "https://example.com/RL_Swapper.exe".into(),
                size: 14_000_000,
            },
        ];
        let picked = select_best_asset(&assets).unwrap();
        assert_eq!(picked.name, "RL_Swapper.exe");

        // Also match GitHub Releases asset names with spaces or dots ("RL Swapper.exe" / "RL.Swapper.exe")
        let spaced_assets = vec![GhReleaseAsset {
            name: "RL.Swapper.exe".into(),
            browser_download_url: "https://example.com/RL.Swapper.exe".into(),
            size: 15_000_000,
        }];
        assert_eq!(select_best_asset(&spaced_assets).unwrap().name, "RL.Swapper.exe");

        // Prefer standalone portable binary over NSIS/Setup installer when both are attached
        let mixed_assets = vec![
            GhReleaseAsset {
                name: "RL-Swapper-Setup.exe".into(),
                browser_download_url: "https://example.com/RL-Swapper-Setup.exe".into(),
                size: 16_000_000,
            },
            GhReleaseAsset {
                name: "RL_Swapper.exe".into(),
                browser_download_url: "https://example.com/RL_Swapper.exe".into(),
                size: 17_000_000,
            },
        ];
        assert_eq!(select_best_asset(&mixed_assets).unwrap().name, "RL_Swapper.exe");

        assert!(validate_windows_pe_bytes(b"<html>404</html>").is_err());
        let mut fake_pe = vec![0u8; 600 * 1024];
        fake_pe[0] = b'M';
        fake_pe[1] = b'Z';
        // Missing PE\0\0 signature must fail
        assert!(validate_windows_pe_bytes(&fake_pe).is_err());
        fake_pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        fake_pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        assert!(validate_windows_pe_bytes(&fake_pe).is_ok());

        // Installer-only release MUST NOT be selected as portable self-update target
        let installer_only = vec![GhReleaseAsset {
            name: "RL-Swapper-Setup.exe".into(),
            browser_download_url: "https://example.com/RL-Swapper-Setup.exe".into(),
            size: 16_000_000,
        }];
        assert!(select_best_asset(&installer_only).is_none());
    }

    #[test]
    fn semver_build_metadata_four_part_and_prerelease_ordering() {
        assert_eq!(parse_version_tuple("v5.2.1+win64"), Some((5, 2, 1, true)));
        assert!(is_newer_version("5.2.0", "v5.2.1+win64"));
        assert!(is_newer_version("5.2.0", "5.2.0.1"));
        assert!(is_newer_version("5.3.0-rc.1", "5.3.0-rc.2"));
        assert!(is_newer_version("5.3.0-rc.2", "5.3.0"));
        assert!(!is_newer_version("5.3.0", "5.3.0-rc.2"));
    }

    #[test]
    fn zip_exe_selector_skips_macosx_dirs_and_installers() {
        use std::io::Write;
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default();
            zw.add_directory("RL_Swapper.exe/", opts).unwrap();
            zw.start_file("__MACOSX/._RL_Swapper.exe", opts).unwrap();
            zw.write_all(b"junk").unwrap();
            zw.start_file("RL_Swapper_Setup.exe", opts).unwrap();
            zw.write_all(b"installer").unwrap();
            zw.start_file("bin/RL_Swapper.exe", opts).unwrap();
            zw.write_all(b"real").unwrap();
            zw.finish().unwrap();
        }
        cursor.set_position(0);
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let idx = select_zip_exe_entry_index(&mut archive).expect("should find portable exe");
        assert_eq!(archive.by_index(idx).unwrap().name(), "bin/RL_Swapper.exe");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn cmd_env_var_invocation_handles_ampersand_and_spaces_in_path() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::temp_dir().join("rl_test_upd_A&B dir");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let bat = root.join("run_check.cmd");
        let marker = root.join("ok.txt");
        let script = format!("@echo off\r\necho OK>\"{}\"\r\n", strip_windows_verbatim_prefix(&marker));
        fs::write(&bat, script).unwrap();

        let status = std::process::Command::new("cmd.exe")
            .args(["/D", "/Q", "/C"])
            .raw_arg("call \"%RL_SWAPPER_UPD_BAT%\"")
            .env("RL_SWAPPER_UPD_BAT", strip_windows_verbatim_prefix(&bat))
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .expect("cmd.exe launch");
        assert!(status.success());
        assert!(marker.is_file(), "batch script in &-path must execute cleanly");
        let _ = fs::remove_dir_all(&root);
    }
}
