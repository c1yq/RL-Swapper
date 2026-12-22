//! Epic Games Launcher v2 (`com.epicgames.eglv2`) account switcher backend.
//!
//! Stores profiles in `%LocalAppData%\EpicAccountSwitcher\accounts\<sanitized_display_name>\`
//! for 100% compatibility with standalone EpicAccountSwitcher profiles:
//! - `cred.dpapi` — Windows Credential Manager blob (`credentials.com.epicgames.eglv2.prod`),
//!   re-encrypted with Windows DPAPI (`CurrentUser`, never stored in plaintext)
//! - `cred.meta.json` — `{"UserName": "...", "Persist": 3}`
//! - `auth.json` — copy of `%LocalAppData%\com.epicgames.eglv2\auth\auth.json`
//! - `access-token-prod.dpapi` — copy of `%LocalAppData%\com.epicgames.eglv2\auth\access-token-prod.dpapi`

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime};

pub const EPIC_CRED_TARGET: &str = "credentials.com.epicgames.eglv2.prod";
const CRED_TYPE_GENERIC: u32 = 1;
const CRED_PERSIST_ENTERPRISE: u32 = 3;
const ERROR_NOT_FOUND: u32 = 1168;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicAuthInfo {
    pub account_id: String,
    pub display_name: String,
    pub email: String,
}

#[derive(Debug, Clone)]
pub struct EpicAccountProfile {
    pub folder_name: String,
    pub folder_path: PathBuf,
    pub account_id: String,
    pub display_name: String,
    pub email: String,
    pub saved_at_label: String,
    pub has_access_token: bool,
}

#[derive(Debug, Clone)]
struct StoredCredential {
    blob: Vec<u8>,
    user_name: String,
    persist: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CredMetaJson {
    #[serde(rename = "UserName", default = "default_cred_username")]
    user_name: String,
    #[serde(rename = "Persist", default = "default_cred_persist")]
    persist: u32,
}

fn default_cred_username() -> String {
    "credentials".to_string()
}

fn default_cred_persist() -> u32 {
    CRED_PERSIST_ENTERPRISE
}

// ── Paths ────────────────────────────────────────────────────────────────────

pub fn local_app_data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

pub fn epic_auth_dir() -> PathBuf {
    local_app_data_dir().join("com.epicgames.eglv2").join("auth")
}

pub fn epic_auth_json_path() -> PathBuf {
    epic_auth_dir().join("auth.json")
}

pub fn epic_access_token_path() -> PathBuf {
    epic_auth_dir().join("access-token-prod.dpapi")
}

pub fn epic_launcher_exe_path() -> PathBuf {
    let eglv2 = local_app_data_dir()
        .join("Epic Games")
        .join("Launcher")
        .join("EpicGamesLauncher.exe");
    if eglv2.is_file() {
        return eglv2;
    }
    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(pf) = std::env::var_os(env_key).map(PathBuf::from) {
            let win64 = pf.join(r"Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe");
            if win64.is_file() {
                return win64;
            }
            let win32 = pf.join(r"Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe");
            if win32.is_file() {
                return win32;
            }
        }
    }
    eglv2
}

pub fn accounts_root_dir() -> PathBuf {
    crate::upk_engine::get_accounts_dir()
}

pub fn is_eglv2_detected() -> bool {
    let local = local_app_data_dir();
    local.join("com.epicgames.eglv2").is_dir()
        || local
            .join("Epic Games")
            .join("Launcher")
            .join("EpicGamesLauncher.exe")
            .is_file()
}

// ── Windows Credential Manager + DPAPI FFI ───────────────────────────────────

#[cfg(windows)]
mod win_native {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct FILETIME {
        dwLowDateTime: u32,
        dwHighDateTime: u32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct CREDENTIALW {
        Flags: u32,
        Type: u32,
        TargetName: *mut u16,
        Comment: *mut u16,
        LastWritten: FILETIME,
        CredentialBlobSize: u32,
        CredentialBlob: *mut u8,
        Persist: u32,
        AttributeCount: u32,
        Attributes: *mut std::ffi::c_void,
        TargetAlias: *mut u16,
        UserName: *mut u16,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DATA_BLOB {
        cbData: u32,
        pbData: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "advapi32")]
    extern "system" {
        fn CredReadW(
            TargetName: *const u16,
            Type: u32,
            Flags: u32,
            Credential: *mut *mut CREDENTIALW,
        ) -> i32;
        fn CredWriteW(Credential: *const CREDENTIALW, Flags: u32) -> i32;
        fn CredDeleteW(TargetName: *const u16, Type: u32, Flags: u32) -> i32;
        fn CredFree(Buffer: *mut std::ffi::c_void);
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            pDataIn: *const DATA_BLOB,
            szDataDescr: *const u16,
            pOptionalEntropy: *const DATA_BLOB,
            pvReserved: *mut std::ffi::c_void,
            pPromptStruct: *mut std::ffi::c_void,
            dwFlags: u32,
            pDataOut: *mut DATA_BLOB,
        ) -> i32;
        fn CryptUnprotectData(
            pDataIn: *const DATA_BLOB,
            ppszDataDescr: *mut *mut u16,
            pOptionalEntropy: *const DATA_BLOB,
            pvReserved: *mut std::ffi::c_void,
            pPromptStruct: *mut std::ffi::c_void,
            dwFlags: u32,
            pDataOut: *mut DATA_BLOB,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hMem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    unsafe fn wide_ptr_to_string(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
            if len > 4096 {
                break;
            }
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }

    pub(super) fn read_windows_credential(target: &str) -> Option<StoredCredential> {
        let w_target = to_wide_null(target);
        let mut ptr_cred: *mut CREDENTIALW = ptr::null_mut();
        let ok = unsafe { CredReadW(w_target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr_cred) };
        if ok == 0 || ptr_cred.is_null() {
            return None;
        }
        let res = unsafe {
            let c = &*ptr_cred;
            let blob = if c.CredentialBlobSize > 0 && !c.CredentialBlob.is_null() {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            } else {
                Vec::new()
            };
            let un = wide_ptr_to_string(c.UserName);
            let persist = if c.Persist == 0 {
                CRED_PERSIST_ENTERPRISE
            } else {
                c.Persist
            };
            StoredCredential {
                blob,
                user_name: if un.is_empty() {
                    "credentials".to_string()
                } else {
                    un
                },
                persist,
            }
        };
        unsafe { CredFree(ptr_cred as *mut std::ffi::c_void) };
        Some(res)
    }

    pub(super) fn write_windows_credential(target: &str, data: &StoredCredential) -> Result<(), String> {
        let mut w_target = to_wide_null(target);
        let un = if data.user_name.is_empty() {
            "credentials"
        } else {
            data.user_name.as_str()
        };
        let mut w_user = to_wide_null(un);
        let mut blob_buf = data.blob.clone();
        let cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: w_target.as_mut_ptr(),
            Comment: ptr::null_mut(),
            LastWritten: FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            },
            CredentialBlobSize: blob_buf.len() as u32,
            CredentialBlob: if blob_buf.is_empty() {
                ptr::null_mut()
            } else {
                blob_buf.as_mut_ptr()
            },
            Persist: if data.persist == 0 {
                CRED_PERSIST_ENTERPRISE
            } else {
                data.persist
            },
            AttributeCount: 0,
            Attributes: ptr::null_mut(),
            TargetAlias: ptr::null_mut(),
            UserName: w_user.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&cred, 0) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("CredWriteW failed with Win32 error {}", err));
        }
        Ok(())
    }

    pub(super) fn delete_windows_credential(target: &str) -> Result<(), String> {
        let w_target = to_wide_null(target);
        let ok = unsafe { CredDeleteW(w_target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_NOT_FOUND {
                return Err(format!("CredDeleteW failed with Win32 error {}", err));
            }
        }
        Ok(())
    }

    pub(super) fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut in_buf = plain.to_vec();
        let blob_in = DATA_BLOB {
            cbData: in_buf.len() as u32,
            pbData: if in_buf.is_empty() {
                ptr::null_mut()
            } else {
                in_buf.as_mut_ptr()
            },
        };
        let mut blob_out = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &blob_in,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!("CryptProtectData failed with Win32 error {}", err));
        }
        let out = unsafe {
            let slice = if blob_out.cbData > 0 && !blob_out.pbData.is_null() {
                std::slice::from_raw_parts(blob_out.pbData, blob_out.cbData as usize).to_vec()
            } else {
                Vec::new()
            };
            if !blob_out.pbData.is_null() {
                LocalFree(blob_out.pbData as *mut std::ffi::c_void);
            }
            slice
        };
        Ok(out)
    }

    pub(super) fn dpapi_unprotect(protected: &[u8]) -> Result<Vec<u8>, String> {
        let mut in_buf = protected.to_vec();
        let blob_in = DATA_BLOB {
            cbData: in_buf.len() as u32,
            pbData: if in_buf.is_empty() {
                ptr::null_mut()
            } else {
                in_buf.as_mut_ptr()
            },
        };
        let mut blob_out = DATA_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &blob_in,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut blob_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!(
                "CryptUnprotectData failed (Win32 error {}). Saved DPAPI profiles can only be decrypted on the same Windows user account.",
                err
            ));
        }
        let out = unsafe {
            let slice = if blob_out.cbData > 0 && !blob_out.pbData.is_null() {
                std::slice::from_raw_parts(blob_out.pbData, blob_out.cbData as usize).to_vec()
            } else {
                Vec::new()
            };
            if !blob_out.pbData.is_null() {
                LocalFree(blob_out.pbData as *mut std::ffi::c_void);
            }
            slice
        };
        Ok(out)
    }
}

#[cfg(not(windows))]
mod win_native {
    use super::*;
    pub(super) fn read_windows_credential(_target: &str) -> Option<StoredCredential> {
        None
    }
    pub(super) fn write_windows_credential(_target: &str, _data: &StoredCredential) -> Result<(), String> {
        Err("Epic Account Switcher is only supported on Windows.".into())
    }
    pub(super) fn delete_windows_credential(_target: &str) -> Result<(), String> {
        Err("Epic Account Switcher is only supported on Windows.".into())
    }
    pub(super) fn dpapi_protect(_plain: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI is only supported on Windows.".into())
    }
    pub(super) fn dpapi_unprotect(_protected: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI is only supported on Windows.".into())
    }
}

// ── Auth JSON parsing & profile helpers ──────────────────────────────────────

pub fn parse_auth_info_str(raw: &str) -> Option<EpicAuthInfo> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let prod = val.get("prod")?;
    let info = prod.get("account_info");
    let account_id = prod
        .get("account_id")
        .and_then(|v| v.as_str())
        .or_else(|| {
            info.and_then(|i| {
                i.get("account_id")
                    .or_else(|| i.get("id"))
                    .and_then(|v| v.as_str())
            })
        })
        .unwrap_or("")
        .trim()
        .to_string();
    let display_name = info
        .and_then(|i| i.get("display_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let email = info
        .and_then(|i| i.get("email"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if account_id.is_empty() && display_name.is_empty() && email.is_empty() {
        return None;
    }
    Some(EpicAuthInfo {
        account_id,
        display_name,
        email,
    })
}

pub fn read_auth_info(auth_json_path: &Path) -> Option<EpicAuthInfo> {
    let raw = fs::read_to_string(auth_json_path).ok()?;
    parse_auth_info_str(&raw)
}

pub fn get_active_account() -> Option<EpicAuthInfo> {
    let info = read_auth_info(&epic_auth_json_path())?;
    // Verify Windows Credential Manager entry is also present
    win_native::read_windows_credential(EPIC_CRED_TARGET)?;
    Some(info)
}

pub fn sanitize_folder_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.trim().chars() {
        let invalid = matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\x1f'
        );
        out.push(if invalid { '_' } else { ch });
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == ' ').to_string();
    let stem_upper = trimmed
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let reserved = matches!(
        stem_upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if trimmed.is_empty() {
        format!("account_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"))
    } else if reserved {
        format!("_{}", trimmed)
    } else {
        trimmed
    }
}

fn format_mtime(path: &Path) -> String {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(|st: SystemTime| {
            let dt: chrono::DateTime<chrono::Local> = st.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_default()
}

pub fn load_profiles_from(root: &Path) -> Vec<EpicAccountProfile> {
    let mut list = Vec::new();
    let Ok(rd) = fs::read_dir(root) else {
        return list;
    };
    for ent in rd.flatten() {
        let dir = ent.path();
        if !dir.is_dir() {
            continue;
        }
        let cred_path = dir.join("cred.dpapi");
        let auth_path = dir.join("auth.json");
        if !cred_path.is_file() || !auth_path.is_file() {
            continue;
        }
        let folder_name = dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let info = read_auth_info(&auth_path);
        let account_id = info
            .as_ref()
            .map(|i| i.account_id.clone())
            .unwrap_or_default();
        let display_name = info
            .as_ref()
            .filter(|i| !i.display_name.is_empty())
            .map(|i| i.display_name.clone())
            .unwrap_or_else(|| folder_name.clone());
        let email = info.map(|i| i.email).unwrap_or_default();
        let has_access_token = dir.join("access-token-prod.dpapi").is_file();
        let saved_at_label = format_mtime(&cred_path);

        list.push(EpicAccountProfile {
            folder_name,
            folder_path: dir,
            account_id,
            display_name,
            email,
            saved_at_label,
            has_access_token,
        });
    }
    list.sort_by_cached_key(|a| a.display_name.to_ascii_lowercase());
    list
}

pub fn load_profiles() -> Vec<EpicAccountProfile> {
    load_profiles_from(&accounts_root_dir())
}

// ── Process Management ───────────────────────────────────────────────────────

#[cfg(windows)]
fn is_epic_launcher_running() -> bool {
    unsafe {
        use winapi::um::handleapi::{CloseHandle, INVALID_HANDLE_VALUE};
        use winapi::um::tlhelp32::{
            CreateToolhelp32Snapshot, Process32First, Process32Next, PROCESSENTRY32,
            TH32CS_SNAPPROCESS,
        };
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: PROCESSENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32>() as u32;
        let mut found = false;
        if Process32First(snap, &mut entry) != 0 {
            loop {
                let exe_bytes = std::ffi::CStr::from_ptr(entry.szExeFile.as_ptr()).to_bytes();
                if exe_bytes.eq_ignore_ascii_case(b"epicgameslauncher.exe") {
                    found = true;
                    break;
                }
                if Process32Next(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
fn is_epic_launcher_running() -> bool {
    false
}

#[cfg(windows)]
pub fn close_epic_launcher() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if !is_epic_launcher_running() {
        return;
    }
    // 1. Ask Epic Games Launcher to close gracefully first
    let _ = Command::new("taskkill")
        .args(["/IM", "EpicGamesLauncher.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    for _ in 0..15 {
        if !is_epic_launcher_running() {
            thread::sleep(Duration::from_millis(200));
            return;
        }
        thread::sleep(Duration::from_millis(200));
    }

    // 2. Force-terminate any remaining launcher/webhelper instances WITHOUT `/T`
    //    so child games spawned by Epic Games Launcher are never killed.
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "EpicGamesLauncher.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "EpicWebHelper.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    thread::sleep(Duration::from_millis(350));
}

#[cfg(not(windows))]
pub fn close_epic_launcher() {}

pub fn launch_epic_launcher() -> Result<(), String> {
    let exe = epic_launcher_exe_path();
    if !exe.is_file() {
        return Err(format!(
            "Epic Games Launcher executable not found at {}",
            exe.display()
        ));
    }
    let mut cmd = Command::new(&exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn()
        .map_err(|e| format!("Failed to launch Epic Games Launcher: {}", e))?;
    Ok(())
}

// ── Account Operations ───────────────────────────────────────────────────────

pub fn save_current_account() -> Result<EpicAccountProfile, String> {
    let cred = win_native::read_windows_credential(EPIC_CRED_TARGET).ok_or_else(|| {
        "No signed-in Epic account found in Windows Credential Manager (credentials.com.epicgames.eglv2.prod).".to_string()
    })?;
    let auth_src = epic_auth_json_path();
    if !auth_src.is_file() {
        return Err(format!(
            "Epic auth.json not found at {}. Sign into the new Epic Games Launcher first.",
            auth_src.display()
        ));
    }

    let info = read_auth_info(&auth_src);
    let account_id = info
        .as_ref()
        .map(|i| i.account_id.clone())
        .unwrap_or_default();
    let has_real_display_name = info
        .as_ref()
        .is_some_and(|i| !i.display_name.is_empty());
    let display_name = info
        .as_ref()
        .filter(|i| !i.display_name.is_empty())
        .map(|i| i.display_name.clone())
        .or_else(|| {
            info.as_ref()
                .filter(|i| !i.account_id.is_empty())
                .map(|i| format!("Epic_{}", &i.account_id[..i.account_id.len().min(8)]))
        })
        .or_else(|| {
            info.as_ref()
                .filter(|i| !i.email.is_empty() && !i.email.contains('*'))
                .map(|i| i.email.clone())
        })
        .unwrap_or_else(|| "EpicAccount".to_string());
    let email = info.map(|i| i.email).unwrap_or_default();

    let root = accounts_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("Failed creating accounts directory: {}", e))?;

    // Match existing profile by unique `account_id` first; never match masked emails (`c***a@gmail.com`)
    // across distinct display names or reuse the generic `"EpicAccount"` fallback folder.
    let existing = load_profiles_from(&root);
    let unmasked_email = !email.is_empty() && !email.contains('*');
    let target_dir = existing
        .iter()
        .find(|p| {
            if !account_id.is_empty() && !p.account_id.is_empty() {
                p.account_id.eq_ignore_ascii_case(&account_id)
            } else if has_real_display_name && p.display_name.eq_ignore_ascii_case(&display_name) {
                true
            } else {
                unmasked_email && !has_real_display_name && p.email.eq_ignore_ascii_case(&email)
            }
        })
        .map(|p| p.folder_path.clone())
        .unwrap_or_else(|| {
            let base = sanitize_folder_name(&display_name);
            let mut candidate = root.join(&base);
            let mut suffix = 2u32;
            while candidate.exists() {
                candidate = root.join(format!("{}_{}", base, suffix));
                suffix += 1;
            }
            candidate
        });

    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating profile directory: {}", e))?;

    let protected_blob = win_native::dpapi_protect(&cred.blob)?;
    crate::upk_engine::atomic_write_bytes(&target_dir.join("cred.dpapi"), &protected_blob)
        .map_err(|e| format!("Failed writing cred.dpapi: {}", e))?;

    let meta = CredMetaJson {
        user_name: cred.user_name,
        persist: cred.persist,
    };
    let meta_str = serde_json::to_string(&meta).map_err(|e| e.to_string())?;
    crate::upk_engine::atomic_write_bytes(&target_dir.join("cred.meta.json"), meta_str.as_bytes())
        .map_err(|e| format!("Failed writing cred.meta.json: {}", e))?;

    crate::upk_engine::atomic_copy_file(&auth_src, &target_dir.join("auth.json"))
        .map_err(|e| format!("Failed copying auth.json: {}", e))?;

    let token_src = epic_access_token_path();
    let token_dst = target_dir.join("access-token-prod.dpapi");
    let has_access_token = if token_src.is_file() {
        crate::upk_engine::atomic_copy_file(&token_src, &token_dst)
            .map_err(|e| format!("Failed copying access-token-prod.dpapi: {}", e))?;
        true
    } else {
        let _ = fs::remove_file(&token_dst);
        false
    };

    let folder_name = target_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let saved_at_label = format_mtime(&target_dir.join("cred.dpapi"));

    Ok(EpicAccountProfile {
        folder_name,
        folder_path: target_dir,
        account_id,
        display_name,
        email,
        saved_at_label,
        has_access_token,
    })
}

pub fn switch_to_profile(profile: &EpicAccountProfile) -> Result<String, String> {
    if crate::upk_engine::is_rocket_league_running() {
        return Err("Rocket League is currently running — close RocketLeague.exe before switching Epic accounts.".into());
    }
    let cred_path = profile.folder_path.join("cred.dpapi");
    let meta_path = profile.folder_path.join("cred.meta.json");
    let auth_path = profile.folder_path.join("auth.json");
    let token_path = profile.folder_path.join("access-token-prod.dpapi");

    if !cred_path.is_file() || !auth_path.is_file() {
        return Err(format!(
            "Saved profile '{}' is missing cred.dpapi or auth.json.",
            profile.display_name
        ));
    }

    let protected_blob = fs::read(&cred_path)
        .map_err(|e| format!("Failed reading cred.dpapi: {}", e))?;
    let raw_blob = win_native::dpapi_unprotect(&protected_blob)?;

    let meta: CredMetaJson = fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(CredMetaJson {
            user_name: default_cred_username(),
            persist: default_cred_persist(),
        });

    close_epic_launcher();

    win_native::write_windows_credential(
        EPIC_CRED_TARGET,
        &StoredCredential {
            blob: raw_blob,
            user_name: meta.user_name,
            persist: meta.persist,
        },
    )?;

    let live_auth_dir = epic_auth_dir();
    fs::create_dir_all(&live_auth_dir)
        .map_err(|e| format!("Failed creating Epic auth directory: {}", e))?;
    crate::upk_engine::atomic_copy_file(&auth_path, &epic_auth_json_path())
        .map_err(|e| format!("Failed restoring auth.json: {}", e))?;

    let live_token = epic_access_token_path();
    if token_path.is_file() {
        crate::upk_engine::atomic_copy_file(&token_path, &live_token)
            .map_err(|e| format!("Failed restoring access-token-prod.dpapi: {}", e))?;
    } else if live_token.is_file() {
        let _ = fs::remove_file(&live_token);
    }

    launch_epic_launcher()?;
    Ok(format!("Switched Epic Games Launcher to {}", profile.display_name))
}

pub fn sign_out_and_add_new() -> Result<String, String> {
    if crate::upk_engine::is_rocket_league_running() {
        return Err("Rocket League is currently running — close RocketLeague.exe before signing out of Epic Games Launcher.".into());
    }
    let exe = epic_launcher_exe_path();
    if !exe.is_file() {
        return Err(format!(
            "Epic Games Launcher executable not found at {}",
            exe.display()
        ));
    }
    close_epic_launcher();
    win_native::delete_windows_credential(EPIC_CRED_TARGET)?;

    let auth_p = epic_auth_json_path();
    if auth_p.is_file() {
        let _ = fs::remove_file(&auth_p);
    }
    let tok_p = epic_access_token_path();
    if tok_p.is_file() {
        let _ = fs::remove_file(&tok_p);
    }

    launch_epic_launcher()?;
    Ok("Signed out of Epic Games Launcher — sign into your new account, then click Save Current.".into())
}

pub fn delete_profile_in(root: &Path, profile_dir: &Path) -> Result<(), String> {
    let canon_root = fs::canonicalize(root)
        .map_err(|e| format!("Accounts directory not found: {}", e))?;
    let canon_target = fs::canonicalize(profile_dir)
        .map_err(|e| format!("Profile directory not found: {}", e))?;
    if canon_target.parent() != Some(canon_root.as_path()) {
        return Err("Refusing to delete path outside RL Swapper Accounts directory.".into());
    }
    fs::remove_dir_all(&canon_target)
        .map_err(|e| format!("Failed deleting profile folder: {}", e))
}

pub fn delete_profile(profile: &EpicAccountProfile) -> Result<String, String> {
    delete_profile_in(&accounts_root_dir(), &profile.folder_path)?;
    Ok(format!("Deleted saved Epic profile '{}'", profile.display_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_auth_info_extracts_display_name_and_email() {
        let sample = r#"{
            "prod": {
                "account_id": "abc123def456",
                "account_info": {
                    "email": "player@example.com",
                    "display_name": "C1yq",
                    "cached_at_ms": 1733750000000
                }
            }
        }"#;
        let info = parse_auth_info_str(sample).expect("must parse valid EGLv2 auth.json");
        assert_eq!(info.account_id, "abc123def456");
        assert_eq!(info.display_name, "C1yq");
        assert_eq!(info.email, "player@example.com");
        assert!(parse_auth_info_str("{}").is_none());
        assert!(parse_auth_info_str(r#"{"prod":{"account_info":{}}}"#).is_none());
    }

    #[test]
    fn sanitize_folder_name_handles_invalid_and_reserved_names() {
        assert_eq!(sanitize_folder_name("  C1yq:Main/Alt* "), "C1yq_Main_Alt_");
        assert_eq!(sanitize_folder_name("CON"), "_CON");
        assert_eq!(sanitize_folder_name("nul"), "_nul");
        assert_eq!(sanitize_folder_name("NUL.gg"), "_NUL.gg");
        assert_eq!(sanitize_folder_name("con.1"), "_con.1");
        assert!(sanitize_folder_name("...   ").starts_with("account_"));
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_protect_and_unprotect_roundtrips_binary_blob() {
        let sample: Vec<u8> = (0..256).map(|i| (i * 17) as u8).collect();
        let protected = win_native::dpapi_protect(&sample).expect("CryptProtectData must succeed");
        assert_ne!(protected, sample);
        let plain = win_native::dpapi_unprotect(&protected).expect("CryptUnprotectData must succeed");
        assert_eq!(plain, sample);
    }

    #[test]
    fn load_profiles_and_delete_guard_work_in_temp_dir() {
        let tmp = std::env::temp_dir().join(format!(
            "rl_swapper_epic_acc_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let p1 = tmp.join("AltOne");
        let p2 = tmp.join("MainAcc");
        let incomplete = tmp.join("Broken");
        fs::create_dir_all(&p1).unwrap();
        fs::create_dir_all(&p2).unwrap();
        fs::create_dir_all(&incomplete).unwrap();

        fs::write(p1.join("cred.dpapi"), b"fake").unwrap();
        fs::write(
            p1.join("auth.json"),
            r#"{"prod":{"account_info":{"display_name":"Zed","email":"z@x.com"}}}"#,
        )
        .unwrap();

        fs::write(p2.join("cred.dpapi"), b"fake2").unwrap();
        fs::write(p2.join("access-token-prod.dpapi"), b"tok").unwrap();
        fs::write(
            p2.join("auth.json"),
            r#"{"prod":{"account_info":{"display_name":"Alpha","email":"a@x.com"}}}"#,
        )
        .unwrap();
        // Incomplete folder missing cred.dpapi must be ignored
        fs::write(incomplete.join("auth.json"), "{}").unwrap();

        let profiles = load_profiles_from(&tmp);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].display_name, "Alpha");
        assert!(profiles[0].has_access_token);
        assert_eq!(profiles[1].display_name, "Zed");
        assert!(!profiles[1].has_access_token);

        // Traversal / outside-root delete must be rejected
        assert!(delete_profile_in(&tmp, &tmp).is_err());
        assert!(delete_profile_in(&tmp, &p1).is_ok());
        assert!(!p1.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
