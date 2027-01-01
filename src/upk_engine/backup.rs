//! Unified `Downloads\RL Swapper` hub paths, manifest-backed 3-tier Pristine Vault,
//! atomic file commits, contamination detection, restore & border self-healing.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::package::*;
#[allow(unused_imports)]
use super::props_and_paint::*;
#[allow(unused_imports)]
use super::swap::*;

use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};

// ── Pure-Rust Streaming SHA-256 (FIPS 180-4, zero extra dependencies) ────────

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

struct Sha256Hasher {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256Hasher {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    #[inline]
    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut input: &[u8]) {
        self.total_len = self.total_len.wrapping_add(input.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if input.len() < need {
                self.buf[self.buf_len..self.buf_len + input.len()].copy_from_slice(input);
                self.buf_len += input.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&input[..need]);
            let blk = self.buf;
            Self::compress(&mut self.state, &blk);
            self.buf_len = 0;
            input = &input[need..];
        }
        while input.len() >= 64 {
            let mut blk = [0u8; 64];
            blk.copy_from_slice(&input[..64]);
            Self::compress(&mut self.state, &blk);
            input = &input[64..];
        }
        if !input.is_empty() {
            self.buf[..input.len()].copy_from_slice(input);
            self.buf_len = input.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..64] {
                *b = 0;
            }
            let blk = self.buf;
            Self::compress(&mut self.state, &blk);
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let blk = self.buf;
        Self::compress(&mut self.state, &blk);

        let mut hex = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write as _;
            let _ = write!(hex, "{:08x}", word);
        }
        hex
    }
}

/// Computes lowercase hex SHA-256 of an in-memory byte slice.
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256Hasher::new();
    h.update(data);
    h.finalize_hex()
}

/// Streams a file from disk in 64 KB chunks and returns `(hex_sha256, size_bytes, mtime_unix_secs)`.
pub fn sha256_file_meta(path: &Path) -> Result<(String, u64, u64), String> {
    let meta = fs::metadata(path).map_err(|e| format!("Failed reading metadata for {}: {e}", path.display()))?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut f = fs::File::open(path).map_err(|e| format!("Failed opening {}: {e}", path.display()))?;
    let mut h = Sha256Hasher::new();
    let mut chunk = [0u8; 65536];
    loop {
        let n = f.read(&mut chunk).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&chunk[..n]);
    }
    Ok((h.finalize_hex(), size, mtime))
}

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

pub(super) fn ensure_hub_subdirs_and_migrate(hub: &Path, run_legacy_migration: bool) {
    for sub in [
        "Accounts",
        "Active Studio",
        "Backups/Pristine Vault",
        "Backups/Replays",
        "Cache/Icons",
        "Cache/Map Previews",
        "Cache/Meshes",
        "Cache/Templates",
        "Cache/Workshop Thumbs",
        "Config",
        "Custom Items/Audio",
        "Custom Items/Balls",
        "Custom Items/Banners",
        "Custom Items/Decals",
        "Custom Items/Flags",
        "Custom Items/HUD",
        "Custom Items/Loading Screens",
        "Custom Items/PFP",
        "Custom Items/Skies",
        "Presets",
        "Workshop/Maps",
        "Workshop/Textures",
    ] {
        let _ = fs::create_dir_all(hub.join(sub));
    }

    if !run_legacy_migration {
        return;
    }

    let marker = hub.join("Config").join("_migrated_v9_local.marker");
    if marker.exists() {
        return;
    }

    // 1. Non-destructively migrate from previous `Downloads\RL Swapper` hub
    if let Ok(user_prof) = std::env::var("USERPROFILE") {
        let dl_hub = PathBuf::from(user_prof).join("Downloads").join("RL Swapper");
        if dl_hub.is_dir() && dl_hub != hub {
            copy_dir_non_destructive(&dl_hub.join("Backups"), &hub.join("Backups"));
            copy_dir_non_destructive(&dl_hub.join("Presets"), &hub.join("Presets"));
            copy_dir_non_destructive(&dl_hub.join("Active Studio"), &hub.join("Active Studio"));
            copy_dir_non_destructive(&dl_hub.join("Custom Items"), &hub.join("Custom Items"));
            copy_dir_non_destructive(&dl_hub.join("Workshop Maps"), &hub.join("Workshop/Maps"));
            copy_dir_non_destructive(&dl_hub.join("Workshop Textures"), &hub.join("Workshop/Textures"));
            copy_dir_non_destructive(&dl_hub.join("Cache"), &hub.join("Cache"));
            copy_dir_non_destructive(&dl_hub.join("templates"), &hub.join("Cache/Templates"));
            copy_dir_non_destructive(&dl_hub.join("map_preview_cache"), &hub.join("Cache/Map Previews"));
            for (src_name, dst_name) in [
                ("swapper_state_v4.json", "state.json"),
                ("presets_v4.json", "presets_v4.json"),
                ("swap_history.log", "swap_history.log"),
                ("keys.txt", "keys.txt"),
            ] {
                let s = dl_hub.join(src_name);
                let d = hub.join("Config").join(dst_name);
                if s.is_file() && !d.exists() {
                    let _ = fs::copy(&s, &d);
                }
            }
        }
    }

    // 2. Non-destructively migrate from older `%LOCALAPPDATA%\RLSwapper` and `%LOCALAPPDATA%\EpicAccountSwitcher`
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let local_root = PathBuf::from(&local_app);
        let legacy = local_root.join("RLSwapper");
        if legacy.is_dir() && legacy != hub {
            copy_dir_non_destructive(&legacy.join("pristine_backups"), &hub.join("Backups/Pristine Vault"));
            copy_dir_non_destructive(&legacy.join("active_studio"), &hub.join("Active Studio"));
            copy_dir_non_destructive(&legacy.join("icon_cache"), &hub.join("Cache/Icons"));
            copy_dir_non_destructive(&legacy.join("workshop_maps"), &hub.join("Workshop/Maps"));
            for (src_name, dst_name) in [
                ("swapper_state_v4.json", "state.json"),
                ("presets_v4.json", "presets_v4.json"),
            ] {
                let s = legacy.join(src_name);
                let d = hub.join("Config").join(dst_name);
                if s.is_file() && !d.exists() {
                    let _ = fs::copy(&s, &d);
                }
            }
        }
        let legacy_epic = local_root.join("EpicAccountSwitcher").join("accounts");
        if legacy_epic.is_dir() && legacy_epic != hub.join("Accounts") {
            copy_dir_non_destructive(&legacy_epic, &hub.join("Accounts"));
        }
    }

    let _ = fs::write(&marker, b"RL Swapper v9 LocalAppData Hub initialized\n");
}

/// Returns the unified `%LOCALAPPDATA%\RL Swapper` hub directory (or `RL_SWAPPER_HUB_OVERRIDE` in tests),
/// automatically creating its organized subfolder hierarchy and migrating legacy data once.
pub fn get_swapper_hub_dir() -> PathBuf {
    if let Ok(ovr) = std::env::var("RL_SWAPPER_HUB_OVERRIDE") {
        if !ovr.trim().is_empty() {
            let p = PathBuf::from(ovr);
            ensure_hub_subdirs_and_migrate(&p, false);
            return p;
        }
    }
    if cfg!(test) {
        static TEST_ROOT: OnceLock<PathBuf> = OnceLock::new();
        let root = TEST_ROOT.get_or_init(|| {
            let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            std::env::temp_dir().join(format!("rl-lib-{}-{nonce}", std::process::id()))
        });
        ensure_hub_subdirs_and_migrate(root, false);
        return root.clone();
    }
    static HUB_DIR: OnceLock<PathBuf> = OnceLock::new();
    HUB_DIR
        .get_or_init(|| {
            let base = std::env::var("LOCALAPPDATA")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .or_else(dirs::data_local_dir)
                .or_else(|| {
                    std::env::var("USERPROFILE")
                        .ok()
                        .map(|u| PathBuf::from(u).join("AppData").join("Local"))
                })
                .unwrap_or_else(|| PathBuf::from("."));
            let p = base.join("RL Swapper");
            ensure_hub_subdirs_and_migrate(&p, true);
            p
        })
        .clone()
}

pub fn get_appdata_dir() -> PathBuf {
    get_swapper_hub_dir()
}

pub fn get_config_dir() -> PathBuf {
    let p = get_swapper_hub_dir().join("Config");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn get_accounts_dir() -> PathBuf {
    let p = get_swapper_hub_dir().join("Accounts");
    let _ = fs::create_dir_all(&p);
    p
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

/// Appends a human-readable entry to `%LOCALAPPDATA%\RL Swapper\Config\swap_history.log`.
pub fn append_swap_history_log(action: &str) {
    use std::io::Write;
    let log_path = get_config_dir().join("swap_history.log");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(f, "[t={}] {}", ts, action);
    }
}

/// Strips a trailing `.bak` suffix case-insensitively (UTF-8 char-boundary safe).
pub fn strip_bak_suffix_ci(name: &str) -> &str {
    if name.len() >= 4
        && name.is_char_boundary(name.len() - 4)
        && name[name.len() - 4..].eq_ignore_ascii_case(".bak")
    {
        &name[..name.len() - 4]
    } else {
        name
    }
}

fn target_path_without_bak(path: &Path) -> PathBuf {
    let fname = path.file_name().unwrap_or_default().to_string_lossy();
    let clean = strip_bak_suffix_ci(&fname);
    if clean.len() == fname.len() {
        path.to_path_buf()
    } else {
        match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.join(clean),
            _ => PathBuf::from(clean),
        }
    }
}

fn normalize_path_key(p: &Path) -> String {
    p.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn is_under_temp_dir(p: &Path) -> bool {
    let tmp = normalize_path_key(&std::env::temp_dir());
    let cand = normalize_path_key(p);
    !tmp.is_empty()
        && (cand == tmp || cand.strip_prefix(&tmp).is_some_and(|rest| rest.starts_with('\\')))
}

/// Normalizes a game file's parent into a per-installation root key so `CookedPCConsole\*.upk`
/// from the same Rocket League installation share one vault scope, while separate Steam / Epic
/// installs stay strictly isolated.
fn install_root_key_for_file(file_path: &Path) -> Option<String> {
    let parent = file_path.parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    let parent_name = parent
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if parent_name.eq_ignore_ascii_case("CookedPCConsole") {
        if let Some(tagame) = parent.parent() {
            if !tagame.as_os_str().is_empty() {
                return Some(normalize_path_key(tagame));
            }
        }
    }
    Some(normalize_path_key(parent))
}

fn install_root_key_for_cooked_dir(cooked_dir: &Path) -> String {
    install_root_key_for_file(&cooked_dir.join("_probe.upk"))
        .unwrap_or_else(|| normalize_path_key(cooked_dir))
}

// ── Persistent Per-Install Backup Manifest (`backup_manifest.json`) ──────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupFileRecord {
    pub orig_filename: String,
    #[serde(default)]
    pub pristine_sha256: Option<String>,
    #[serde(default)]
    pub pristine_size: Option<u64>,
    #[serde(default)]
    pub pristine_mtime_secs: Option<u64>,
    #[serde(default)]
    pub modded_sha256: Option<String>,
    #[serde(default)]
    pub modded_size: Option<u64>,
    #[serde(default)]
    pub modded_mtime_secs: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct BackupManifestFile {
    #[serde(skip)]
    load_error: Option<String>,
    #[serde(skip)]
    disk_digest: Option<String>,
    #[serde(default)]
    version: u32,
    #[serde(default)]
    primary_install_root: Option<String>,
    #[serde(default)]
    installs: HashMap<String, HashMap<String, BackupFileRecord>>,
}

fn manifest_store() -> &'static Mutex<HashMap<PathBuf, BackupManifestFile>> {
    static STORE: OnceLock<Mutex<HashMap<PathBuf, BackupManifestFile>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn manifest_file_path(hub: &Path) -> PathBuf {
    hub.join("Backups").join("backup_manifest.json")
}

fn load_or_init_manifest_locked<'a>(
    store: &'a mut HashMap<PathBuf, BackupManifestFile>,
    hub: &Path,
) -> &'a mut BackupManifestFile {
    store.entry(hub.to_path_buf()).or_insert_with(|| {
        let mp = manifest_file_path(hub);
        let load_error = match fs::read_to_string(&mp) {
            Ok(raw) => match serde_json::from_str::<BackupManifestFile>(&raw) {
                Ok(mut parsed) => {
                    parsed.disk_digest = Some(sha256_bytes(raw.as_bytes()));
                    parsed.version = 1;
                    return parsed;
                }
                Err(e) => Some(format!("Invalid backup manifest at {}: {e}", mp.display())),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("Cannot read backup manifest at {}: {e}", mp.display())),
        };
        BackupManifestFile {
            load_error,
            disk_digest: None,
            version: 1,
            primary_install_root: None,
            installs: HashMap::new(),
        }
    })
}

fn verify_manifest(hub: &Path, manifest: &BackupManifestFile) -> Result<(), String> {
    if let Some(error) = &manifest.load_error {
        return Err(error.clone());
    }
    let path = manifest_file_path(hub);
    let actual = match fs::read(&path) {
        Ok(bytes) => Some(sha256_bytes(&bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Cannot verify {} · {e}", path.display())),
    };
    if actual != manifest.disk_digest {
        return Err("The backup manifest changed outside RL Swapper. Restart and check Backups before continuing.".into());
    }
    Ok(())
}

fn save_manifest_atomic(hub: &Path, manifest: &mut BackupManifestFile) -> Result<(), String> {
    verify_manifest(hub, manifest)?;
    let js = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    atomic_write_bytes(&manifest_file_path(hub), &js)
        .map_err(|e| format!("Failed saving backup manifest: {e}"))?;
    manifest.disk_digest = Some(sha256_bytes(&js));
    Ok(())
}

fn with_manifest<R, F: FnOnce(&mut BackupManifestFile, &Path) -> R>(f: F) -> R {
    let hub = get_swapper_hub_dir();
    let mut guard = manifest_store().lock().unwrap_or_else(|e| e.into_inner());
    let mf = load_or_init_manifest_locked(&mut guard, &hub);
    f(mf, &hub)
}

fn manifest_lookup_keys(target_path: &Path) -> (String, String, String) {
    let clean_path = target_path_without_bak(target_path);
    let orig = clean_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let file_key = orig.to_ascii_lowercase();
    let inst_key = install_root_key_for_file(&clean_path).unwrap_or_else(|| "__default__".into());
    (inst_key, file_key, orig)
}

pub fn get_manifest_record(target_path: &Path) -> Option<BackupFileRecord> {
    let (inst_key, file_key, _) = manifest_lookup_keys(target_path);
    with_manifest(|mf, _| {
        mf.installs
            .get(&inst_key)
            .and_then(|m| m.get(&file_key))
            .cloned()
    })
}

/// Recover active targets after a state-file loss, even without a sibling .bak.
/// The permanent vault alone is not evidence that a package is active.
pub fn tracked_modifications(cooked: &Path) -> Result<Vec<String>, String> {
    let key = install_root_key_for_cooked_dir(cooked);
    with_manifest(|mf, hub| {
        verify_manifest(hub, mf)?;
        let mut tracked = Vec::new();
        if let Some(files) = mf.installs.get(&key) {
            for (file, rec) in files {
                if rec.modded_sha256.is_none() { continue; }
                let name = &rec.orig_filename;
                if !name.eq_ignore_ascii_case(file) || name.contains(['/', '\\', ':', '\0'])
                    || !Path::new(name).file_name().is_some_and(|s| s == name.as_str())
                {
                    return Err(format!("Invalid filename in backup records · {name}"));
                }
                tracked.push(name.clone());
            }
        }
        tracked.sort();
        Ok(tracked)
    })
}

pub fn record_manifest_pristine(target_path: &Path, sha256: String, size: u64, mtime_secs: u64) {
    let _ = try_record_pristine(target_path, sha256, size, mtime_secs);
}

fn try_record_pristine(target_path: &Path, sha256: String, size: u64, mtime_secs: u64) -> Result<(), String> {
    let (inst_key, file_key, orig) = manifest_lookup_keys(target_path);
    with_manifest(|mf, hub| {
        let mut next = mf.clone();
        let entry = next
            .installs
            .entry(inst_key)
            .or_default()
            .entry(file_key)
            .or_insert_with(|| BackupFileRecord {
                orig_filename: orig.clone(),
                ..Default::default()
            });
        entry.orig_filename = orig;
        entry.pristine_sha256 = Some(sha256);
        entry.pristine_size = Some(size);
        entry.pristine_mtime_secs = Some(mtime_secs);
        save_manifest_atomic(hub, &mut next)?;
        *mf = next;
        Ok(())
    })
}

pub fn record_manifest_modded(target_path: &Path, sha256: String, size: u64, mtime_secs: u64) {
    let _ = try_record_modded(target_path, sha256, size, mtime_secs);
}

fn try_record_modded(target_path: &Path, sha256: String, size: u64, mtime_secs: u64) -> Result<(), String> {
    let (inst_key, file_key, orig) = manifest_lookup_keys(target_path);
    with_manifest(|mf, hub| {
        let mut next = mf.clone();
        let entry = next
            .installs
            .entry(inst_key)
            .or_default()
            .entry(file_key)
            .or_insert_with(|| BackupFileRecord {
                orig_filename: orig.clone(),
                ..Default::default()
            });
        entry.orig_filename = orig;
        entry.modded_sha256 = Some(sha256);
        entry.modded_size = Some(size);
        entry.modded_mtime_secs = Some(mtime_secs);
        save_manifest_atomic(hub, &mut next)?;
        *mf = next;
        Ok(())
    })
}

pub fn clear_manifest_modded(target_path: &Path) {
    let _ = try_clear_manifest_modded(target_path);
}

pub fn try_clear_manifest_modded(target_path: &Path) -> Result<(), String> {
    let (inst_key, file_key, _) = manifest_lookup_keys(target_path);
    with_manifest(|mf, hub| {
        let mut next = mf.clone();
        let Some(rec) = next.installs.get_mut(&inst_key).and_then(|i| i.get_mut(&file_key)) else {
            return Ok(());
        };
        if rec.modded_sha256.take().is_none() { return Ok(()); }
        rec.modded_size = None;
        rec.modded_mtime_secs = None;
        save_manifest_atomic(hub, &mut next)?;
        *mf = next;
        Ok(())
    })
}

pub fn remove_manifest_record(target_path: &Path) {
    let (inst_key, file_key, _) = manifest_lookup_keys(target_path);
    with_manifest(|mf, hub| {
        let mut next = mf.clone();
        if next.installs.get_mut(&inst_key).and_then(|i| i.remove(&file_key)).is_some()
            && save_manifest_atomic(hub, &mut next).is_ok()
        {
            *mf = next;
        }
    });
}

/// Resolves the per-install Pristine Vault directory for a given installation root key.
/// The primary RL installation keeps `Backups\Pristine Vault` (100% compatible with existing backups),
/// while any secondary RL installation (or un-overridden `%TEMP%` test path) gets an isolated subdir.
fn resolve_vault_dir_for_root(inst_root: &str, path_is_temp: bool) -> PathBuf {
    let hub = get_swapper_hub_dir();
    let hub_overridden = std::env::var("RL_SWAPPER_HUB_OVERRIDE")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);

    if path_is_temp && !hub_overridden {
        let tag = &sha256_bytes(inst_root.as_bytes())[..8];
        let dir = std::env::temp_dir()
            .join("rl_swapper_test_vaults")
            .join(format!("Pristine Vault_{}", tag));
        let _ = fs::create_dir_all(&dir);
        return dir;
    }

    let primary_dir = hub.join("Backups").join("Pristine Vault");
    let use_primary = with_manifest(|mf, hub_ref| {
        match mf.primary_install_root.as_deref() {
            None => {
                // If another install already recorded roots in the manifest and `inst_root` is not among them,
                // while `Backups\Pristine Vault` already holds files, avoid hijacking the legacy vault on a read-only scan.
                let other_roots_exist = !mf.installs.is_empty() && !mf.installs.contains_key(inst_root);
                let vault_occupied = fs::read_dir(&primary_dir)
                    .ok()
                    .and_then(|mut it| it.find(|e| e.as_ref().is_ok_and(|x| x.path().is_file())))
                    .is_some();
                if other_roots_exist && vault_occupied {
                    false
                } else {
                    let prev = mf.primary_install_root.clone();
                    mf.primary_install_root = Some(inst_root.to_string());
                    if save_manifest_atomic(hub_ref, mf).is_ok() {
                        true
                    } else {
                        mf.primary_install_root = prev;
                        true
                    }
                }
            }
            Some(p) => p == inst_root,
        }
    });

    if use_primary {
        let dir = hub.join("Backups").join("Pristine Vault");
        let _ = fs::create_dir_all(&dir);
        dir
    } else {
        let tag = &sha256_bytes(inst_root.as_bytes())[..8];
        let dir = hub.join("Backups").join(format!("Pristine Vault_{}", tag));
        let _ = fs::create_dir_all(&dir);
        dir
    }
}

/// Returns the scoped Pristine Vault directory for `cooked_dir`.
pub fn vault_dir_for_cooked(cooked_dir: &Path) -> PathBuf {
    let inst_root = install_root_key_for_cooked_dir(cooked_dir);
    resolve_vault_dir_for_root(&inst_root, is_under_temp_dir(cooked_dir))
}

pub fn vault_backup_path(upk_path: &Path) -> PathBuf {
    let name = upk_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let clean = strip_bak_suffix_ci(&name);
    if let Some(inst_root) = install_root_key_for_file(upk_path) {
        resolve_vault_dir_for_root(&inst_root, is_under_temp_dir(upk_path)).join(clean)
    } else {
        get_pristine_vault_dir().join(clean)
    }
}

pub fn bak_path_for(upk_path: &Path) -> PathBuf {
    let s = upk_path.to_string_lossy();
    if s.len() >= 4
        && s.is_char_boundary(s.len() - 4)
        && s[s.len() - 4..].eq_ignore_ascii_case(".bak")
    {
        upk_path.to_path_buf()
    } else {
        PathBuf::from(format!("{}.bak", s))
    }
}

// ── Per-Path Mutex Table (Prevents Concurrent Rayon Races) ───────────────────

fn acquire_path_lock(target_path: &Path) -> Arc<Mutex<()>> {
    static PATH_LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();
    let key = normalize_path_key(&target_path_without_bak(target_path));
    let mut map = PATH_LOCKS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if map.len() > 4096 {
        map.retain(|_, v| Arc::strong_count(v) > 1);
    }
    map.entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

// ── Read-Only & Atomic File Helpers ──────────────────────────────────────────

pub fn clear_file_readonly(path: &Path) {
    let _ = set_file_readonly(path, false);
}

pub(crate) fn set_file_readonly(path: &Path, readonly: bool) -> Result<(), String> {
    let mut perm = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    if perm.readonly() == readonly { return Ok(()); }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perm.set_mode(if readonly { perm.mode() & !0o222 } else { perm.mode() | 0o200 });
    }
    #[cfg(not(unix))]
    perm.set_readonly(readonly);
    fs::set_permissions(path, perm).map_err(|e| format!("Cannot set permissions for {} · {e}", path.display()))
}

fn clear_readonly(path: &Path) {
    clear_file_readonly(path);
}

pub(crate) fn make_temp_sibling(dst: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let id = SEQ.fetch_add(1, AtomicOrdering::Relaxed);
    let pid = std::process::id();
    let fname = dst
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let tmp_name = format!("{}.rlswapper_tmp.{}.{}", fname, pid, id);
    match dst.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    }
}

fn replace_staged_file(tmp: &Path, dst: &Path) -> Result<(), String> {
    let original = fs::metadata(dst).ok().map(|m| m.permissions()).filter(|p| p.readonly());
    if original.is_some() {
        clear_readonly(dst);
    }
    if let Err(e) = fs::rename(tmp, dst) {
        if let Some(permissions) = original {
            fs::set_permissions(dst, permissions)
                .map_err(|err| format!("Failed replacing {}: {e}. Cannot restore read-only flag: {err}", dst.display()))?;
        }
        return Err(format!("Failed replacing {}: {e}", dst.display()));
    }
    Ok(())
}

/// Publish a fully flushed sibling without replacing an earlier backup or clip.
/// The caller removes the staging path after success or failure.
pub fn publish_new_file(temp: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let source: Vec<u16> = temp.as_os_str().encode_wide().chain([0]).collect();
        let target: Vec<u16> = dst.as_os_str().encode_wide().chain([0]).collect();
        if source[..source.len() - 1].contains(&0) || target[..target.len() - 1].contains(&0) {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        // SAFETY: both owned NUL-terminated buffers live for the entire call.
        // MoveFileW fails if another writer has already published the name.
        if unsafe { winapi::um::winbase::MoveFileW(source.as_ptr(), target.as_ptr()) } == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    fs::hard_link(temp, dst)
}

/// Atomically writes `data` to `dst` via a same-directory temp file + rename,
/// clearing any Windows Read-Only attribute on `dst` before and after replacement.
pub fn atomic_write_bytes(dst: &Path, data: &[u8]) -> Result<(), String> {
    atomic_write_with_mode(dst, data, false)
}

/// Set the requested attribute on the staged bytes. An attribute error must
/// never leave the live INI updated while the GUI reports a failed operation.
pub(crate) fn atomic_write_with_mode(dst: &Path, data: &[u8], readonly: bool) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating directory {}: {e}", parent.display()))?;
        }
    }
    let tmp = make_temp_sibling(dst);
    let write_res = (|| -> Result<(), String> {
        let mut f = fs::File::create(&tmp)
            .map_err(|e| format!("Failed creating temp file {}: {e}", tmp.display()))?;
        f.write_all(data)
            .map_err(|e| format!("Failed writing temp file {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("Failed flushing temp file {}: {e}", tmp.display()))?;
        drop(f);
        if readonly { set_file_readonly(&tmp, true)?; }
        replace_staged_file(&tmp, dst)
    })();
    if write_res.is_err() {
        clear_readonly(&tmp);
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

/// Atomically copies `src` to `dst` via a same-directory temp file + rename,
/// ensuring `dst` is never truncated on crash and never inherits a Read-Only flag.
pub fn atomic_copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    atomic_copy_checked(src, dst, |_| Ok(()))
}

/// Check the exact file about to be published while the old destination is still intact.
pub(crate) fn atomic_copy_checked(
    src: &Path, dst: &Path, check: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating directory {}: {e}", parent.display()))?;
        }
    }
    let tmp = make_temp_sibling(dst);
    let copy_res = (|| -> Result<(), String> {
        fs::copy(src, &tmp)
            .map_err(|e| format!("Failed copying {} -> {}: {e}", src.display(), tmp.display()))?;
        clear_readonly(&tmp);
        fs::OpenOptions::new().write(true).open(&tmp).and_then(|f| f.sync_all())
            .map_err(|e| format!("Failed syncing {}: {e}", tmp.display()))?;
        check(&tmp)?;
        replace_staged_file(&tmp, dst)
    })();
    if copy_res.is_err() {
        clear_readonly(&tmp);
        let _ = fs::remove_file(&tmp);
    }
    copy_res
}

/// Clears Read-Only and removes `path`, returning `Err` if the file still exists afterwards.
pub fn remove_file_checked(path: &Path) -> Result<(), String> {
    let original = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(meta) if meta.is_file() => meta.permissions(),
        Ok(_) => return Err(format!("Expected a regular file at {}", path.display())),
        Err(e) => return Err(format!("Failed checking {}: {e}", path.display())),
    };
    if original.readonly() { clear_readonly(path); }
    if let Err(e) = fs::remove_file(path) {
        if e.kind() == std::io::ErrorKind::NotFound { return Ok(()); }
        if original.readonly() {
            fs::set_permissions(path, original)
                .map_err(|err| format!("Failed removing {}: {e}. Could not restore read-only flag: {err}", path.display()))?;
        }
        return Err(format!("Failed removing {}: {e}", path.display()));
    }
    Ok(())
}

/// Removes any leftover `*.rlswapper_tmp.*` staging files from `dir` (e.g., after an abrupt crash).
pub fn cleanup_orphan_temp_files(dir: &Path) -> usize {
    let mut removed = 0usize;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let nm = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let Some((base, suffix)) = nm.rsplit_once(".rlswapper_tmp.") else { continue };
        let Some((pid, seq)) = suffix.split_once('.') else { continue };
        let (Ok(pid), Ok(seq)) = (pid.parse::<u32>(), seq.parse::<u64>()) else { continue };
        if base.is_empty() || pid == 0 || seq == 0 || pid == std::process::id() { continue; }
        let Ok(meta) = entry.metadata() else { continue };
        // Never race current writes or treat a similarly named document as scratch space.
        let stale = meta.modified().ok().and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() >= 24 * 60 * 60);
        if meta.is_file() && stale && remove_file_checked(&entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

// ── Avatar Border Detection & Self-Healing ───────────────────────────────────

fn border_health_cache() -> &'static Mutex<HashMap<PathBuf, (u64, u128, bool)>> {
    static BORDER_HEALTH_CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, u128, bool)>>> = OnceLock::new();
    BORDER_HEALTH_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Invalidates cached avatar-border health entries for `upk_path` (and its `.bak`) after writes/repairs.
pub fn invalidate_avatar_border_cache(upk_path: &Path) {
    if let Ok(mut guard) = border_health_cache().lock() {
        guard.remove(upk_path);
        guard.remove(&bak_path_for(upk_path));
        guard.remove(&target_path_without_bak(upk_path));
    }
}

/// Returns true if an `AvatarBorder_*_SF.upk` (or its `.bak`) has opaque custom PFP pixels in its center `(60, 60)`.
/// Results are memoized in-process keyed by `(path, file_size, modified_time)` and computed in a single
/// UPK unpack pass instead of decompressing the package twice.
pub fn is_avatar_border_modified(upk_path: &Path) -> bool {
    let raw_name = upk_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let fname = strip_bak_suffix_ci(&raw_name);
    if !(fname.starts_with("avatarborder_") || fname == "paca6f52bcd3aad77dd19_sf.upk")
        || fname.ends_with("_t_sf.upk")
        || !upk_path.exists()
    {
        return false;
    }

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
        if let Ok(guard) = border_health_cache().lock() {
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
        if let Ok(mut guard) = border_health_cache().lock() {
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
    let Ok(built) = rebuild_upk_selective_chunks_to_vec(&orig_raw, &unpacked, &mod_bytes, &unpacked.key) else {
        return false;
    };
    let ok = atomic_write_bytes(upk_path, &built).is_ok();
    if ok {
        invalidate_avatar_border_cache(upk_path);
    }
    ok
}

// ── Universal Contamination & Structural Integrity Checks ────────────────────

/// Fast header-only UPK structural check (reads only the small encrypted header prefix, never decompresses chunks).
/// Detects `RLSwapper_Sky`, `RLSwapperNoPaint`, and uncooked Workshop `.udk` maps inside `Labs_Underpass_P.upk`.
fn detect_upk_header_markers(path: &Path, clean_name_low: &str) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let mut prefix_buf = [0u8; 4096];
    let n = f.read(&mut prefix_buf).ok()?;
    if n < 64 {
        return None;
    }
    if read_u32_le(&prefix_buf[..n], 0) != PACKAGE_FILE_TAG {
        return None;
    }
    let pfx = parse_upk_prefix(&prefix_buf[..n]).ok()?;

    // Vanilla Labs_Underpass_P.upk is always cooked (PKG_COOKED = 0x8); Workshop .udk maps are uncooked.
    if clean_name_low == "labs_underpass_p.upk" && (pfx.package_flags & 0x8) == 0 {
        return Some("Contains an uncooked Workshop map instead of vanilla Underpass".into());
    }

    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_aligned = (enc_size + 15) & !15;
    let need = pfx.name_offset.checked_add(enc_aligned)?;
    // Cap header read to 16 MB for safety
    if enc_size == 0 || need > 16 * 1024 * 1024 {
        return None;
    }
    let mut head_buf = vec![0u8; need];
    use std::io::Seek;
    f.seek(std::io::SeekFrom::Start(0)).ok()?;
    f.read_exact(&mut head_buf).ok()?;

    // Decrypt using the clean target name so `.bak` files still hit the fast exact key lookup
    let key_lookup_path = target_path_without_bak(path);
    let (plain, _, _) = decrypt_upk_header(&key_lookup_path, &head_buf, &pfx).ok()?;

    if plain.windows(13).any(|w| w == b"RLSwapperMod\0") {
        return Some("Contains RLSwapperMod swapped-package marker".into());
    }
    if plain.windows(17).any(|w| w == b"__swapped_shadow_") {
        return Some("Contains __swapped_shadow_ surgical rewire marker".into());
    }
    if plain.windows(14).any(|w| w == b"RLSwapper_Sky\0") {
        return Some("Contains injected RLSwapper_Sky skybox export".into());
    }
    if plain.windows(17).any(|w| w == b"RLSwapperNoPaint\0") {
        return Some("Contains RLSwapperNoPaint stripped-paint marker".into());
    }
    None
}

/// Checks whether `path` is already modified/contaminated by RL Swapper (either matching a recorded
/// `modded_sha256` in `BackupManifest` or carrying structural swapper markers).
/// Returns `Some(reason)` if contaminated, or `None` if no modification markers are present.
pub fn detect_file_contamination(path: &Path, target_path_hint: Option<&Path>) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let hint = target_path_hint
        .map(target_path_without_bak)
        .unwrap_or_else(|| target_path_without_bak(path));
    let clean_low = hint
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();

    // A backup is trusted by positive identity, not merely by absence of known edits.
    if path != hint {
        if let Some(error) = with_manifest(|mf, _| mf.load_error.clone()) {
            return Some(error);
        }
        if let Some(expected) = get_manifest_record(&hint).and_then(|r| r.pristine_sha256) {
            return match sha256_file_meta(path) {
                Ok((actual, len, _)) if len > 0 && actual == expected => None,
                Ok(_) => Some("Backup differs from the pristine SHA-256".into()),
                Err(e) => Some(format!("Cannot verify backup: {e}")),
            };
        }
        if !validate_backup_file_integrity(path) {
            return Some("Invalid legacy backup header".into());
        }
    }

    // 1. Manifest modded hash check (exact cryptographic match against what RL Swapper itself wrote)
    if let Some(rec) = get_manifest_record(&hint) {
        if let Some(ref mod_sha) = rec.modded_sha256 {
            // Fast pre-filter by file size before hashing large UPKs
            let size_matches = rec
                .modded_size
                .and_then(|ms| fs::metadata(path).ok().map(|m| m.len() == ms))
                .unwrap_or(true);
            if size_matches {
                if let Ok((sha, _, _)) = sha256_file_meta(path) {
                    if sha == *mod_sha && rec.pristine_sha256.as_deref() != Some(sha.as_str()) {
                        return Some("Matches a file previously modified by RL Swapper".into());
                    }
                }
            }
        }
        // Header-only muted `.bnk` check when pristine bank had audio streams
        if clean_low.ends_with(".bnk") {
            if let (Some(psize), Ok(meta)) = (rec.pristine_size, fs::metadata(path)) {
                if psize > 256 && meta.len() <= 256 {
                    return Some("Contains a muted header-only soundbank".into());
                }
            }
        }
    }

    // 2. Structural UPK checks (catches pre-manifest already-modified files too!)
    if clean_low.ends_with(".upk") {
        if is_avatar_border_modified(path) {
            return Some("Contains injected custom PFP inside avatar border".into());
        }
        if let Some(reason) = detect_upk_header_markers(path, &clean_low) {
            return Some(reason);
        }
    }

    // 3. Structural `.bnk` check: BKHD-only muted soundbank (<= 128 bytes with BKHD magic & no DIDX)
    if clean_low.ends_with(".bnk") {
        if let Ok(meta) = fs::metadata(path) {
            if meta.len() >= 8 && meta.len() <= 128 {
                if let Ok(raw) = fs::read(path) {
                    if raw.starts_with(b"BKHD") && !raw.windows(4).any(|w| w == b"DIDX") {
                        let bkhd_sz = read_u32_le(&raw, 4) as usize;
                        if 8 + bkhd_sz == raw.len() {
                            return Some("Contains a muted header-only Wwise soundbank".into());
                        }
                    }
                }
            }
        }
    }

    None
}

/// Validates basic file-format header integrity before trusting a backup file for Pristine Vault sync.
pub fn validate_backup_file_integrity(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() == 0 {
        return false;
    }
    let clean_low = strip_bak_suffix_ci(
        &path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase(),
    )
    .to_string();

    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 64];
    let n = f.read(&mut head).unwrap_or(0);
    if clean_low.ends_with(".upk") {
        n >= 32 && read_u32_le(&head[..n], 0) == PACKAGE_FILE_TAG
    } else if clean_low.ends_with(".bnk") {
        n >= 8 && &head[0..4] == b"BKHD"
    } else if clean_low.ends_with(".bmp") {
        n >= 54 && &head[0..2] == b"BM"
    } else if clean_low.ends_with(".bin") {
        n >= 16
    } else {
        n > 0
    }
}

// ── Canonical Pristine Source Resolution ─────────────────────────────────────

/// A live package changed independently of the swapper. Never restore an older
/// release on top, or silently adopt the change while a swap is active.
pub fn check_live_identity(path: &Path) -> Result<(), String> {
    if !path.try_exists().map_err(|e| e.to_string())? { return Ok(()); }
    let Some(rec) = get_manifest_record(path) else { return Ok(()) };
    let hash = sha256_file_meta(path)?.0;
    if [rec.pristine_sha256.as_ref(), rec.modded_sha256.as_ref()].contains(&Some(&hash)) {
        return Ok(());
    }
    if rec.modded_sha256.is_some() || bak_path_for(path).exists() || !validate_backup_file_integrity(path) {
        return Err(format!("{} changed outside RL Swapper. Preserved live file and backups.", path.display()));
    }
    Ok(())
}

fn archive_original(vault: &Path) -> Result<(), String> {
    let hash = sha256_file_meta(vault)?.0;
    let archive = vault.parent().ok_or("Missing vault folder")?.join("Previous versions").join(&hash);
    if !archive.exists() { atomic_copy_file(vault, &archive)?; }
    if sha256_file_meta(&archive)?.0 != hash {
        return Err("Archived original failed verification".into());
    }
    Ok(())
}

/// Resolves the clean vanilla baseline source path to read before building a new swap:
/// 1. `<target>.bak` (if present and uncontaminated)
/// 2. `Pristine Vault/<target>` (if present and uncontaminated)
/// 3. `<target>` live file (if present and uncontaminated)
///
/// Returns `Err` if all available copies are detected as already modified (never silently stacks
/// a new swap on top of an already-modified file without a clean backup).
pub fn pristine_source_path_for_swap(target_path: &Path) -> Result<PathBuf, String> {
    check_live_identity(target_path)?;
    let bak = bak_path_for(target_path);
    let vpath = vault_backup_path(target_path);
    let fname = target_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    if bak.is_file() {
        if detect_file_contamination(&bak, Some(target_path)).is_none() {
            return Ok(bak);
        }
        if vpath.is_file() && detect_file_contamination(&vpath, Some(target_path)).is_none() {
            return Ok(vpath);
        }
        // Avatar borders can self-heal their cutout during commit
        if is_avatar_border_modified(&bak) {
            return Ok(bak);
        }
        let reason = detect_file_contamination(&bak, Some(target_path))
            .unwrap_or_else(|| "modified backup".into());
        return Err(format!(
            "Backup for '{}' is already modified ({}) and no clean Pristine Vault copy exists — run Verify Game Files in Epic/Steam first.",
            fname, reason
        ));
    }

    if vpath.is_file() && detect_file_contamination(&vpath, Some(target_path)).is_none() {
        // Distinguish "RL updated a previously-restored vanilla file" from "live is still modded while .bak went missing":
        // If manifest says this file is NOT currently modded (`modded_sha256.is_none()`) and live has NO
        // contamination markers, prefer the live file when it differs from the older vault copy!
        let live_is_clean_newer_vanilla = if target_path.is_file()
            && detect_file_contamination(target_path, Some(target_path)).is_none()
        {
            let rec_opt = get_manifest_record(target_path);
            let is_actively_modded_in_manifest = rec_opt
                .as_ref()
                .and_then(|r| r.modded_sha256.as_ref())
                .is_some();
            if !is_actively_modded_in_manifest {
                match (sha256_file_meta(target_path), sha256_file_meta(&vpath)) {
                    (Ok((lh, _, _)), Ok((vh, _, _))) => {
                        lh != vh
                            && rec_opt
                                .and_then(|r| r.pristine_sha256)
                                .as_deref()
                                == Some(vh.as_str())
                    }
                    _ => false,
                }
            } else {
                false
            }
        } else {
            false
        };
        if live_is_clean_newer_vanilla {
            return Ok(target_path.to_path_buf());
        }
        return Ok(vpath);
    }

    if target_path.is_file() {
        if let Some(reason) = detect_file_contamination(target_path, Some(target_path)) {
            if is_avatar_border_modified(target_path) {
                return Ok(target_path.to_path_buf());
            }
            return Err(format!(
                "Refused to back up already-modified '{}' ({}) with no clean backup — run Verify Game Files in Epic/Steam to restore vanilla first.",
                fname, reason
            ));
        }
        return Ok(target_path.to_path_buf());
    }

    Err(format!("Target file not found: {}", target_path.display()))
}

/// Non-failing variant for read-only previews, icon/mesh extraction, and donor reads:
/// checks clean `.bak` -> clean `Pristine Vault` (unless the unmodded live file was updated
/// by a newer Rocket League patch) -> clean live file -> fallback `.bak`/vault/live.
pub fn pristine_source_path_or_live(target_path: &Path) -> PathBuf {
    let bak = bak_path_for(target_path);
    let vpath = vault_backup_path(target_path);
    if bak.is_file() && detect_file_contamination(&bak, Some(target_path)).is_none() {
        return bak;
    }
    let live_clean = target_path.is_file() && detect_file_contamination(target_path, Some(target_path)).is_none();
    if vpath.is_file() && detect_file_contamination(&vpath, Some(target_path)).is_none() {
        let live_is_clean_newer_vanilla = if live_clean && validate_backup_file_integrity(target_path) {
            let rec_opt = get_manifest_record(target_path);
            let is_actively_modded_in_manifest = rec_opt
                .as_ref()
                .and_then(|r| r.modded_sha256.as_ref())
                .is_some();
            if !is_actively_modded_in_manifest {
                match (sha256_file_meta(target_path), sha256_file_meta(&vpath)) {
                    (Ok((lh, _, _)), Ok((vh, _, _))) => {
                        lh != vh
                            && rec_opt
                                .and_then(|r| r.pristine_sha256)
                                .as_deref()
                                == Some(vh.as_str())
                    }
                    _ => false,
                }
            } else {
                false
            }
        } else {
            false
        };
        if live_is_clean_newer_vanilla {
            return target_path.to_path_buf();
        }
        return vpath;
    }
    if live_clean {
        return target_path.to_path_buf();
    }
    if bak.is_file() {
        return bak;
    }
    if vpath.is_file() {
        return vpath;
    }
    target_path.to_path_buf()
}

// ── Core Pristine Backup & Atomic Swap Commit Engine ─────────────────────────

struct BackupEnsureOutcome {
    bak_path: PathBuf,
    created_bak_now: bool,
    already_verified: bool,
}

/// Ensures clean backups exist in BOTH `<pkg>.bak` and `Pristine Vault\<pkg>` WITHOUT ever
/// overwriting an existing clean `Pristine Vault` copy or backing up an already-modified file,
/// and WITHOUT destructively overwriting `target_path` with `.bak`.
fn ensure_pristine_backup_locked(target_path: &Path) -> Result<BackupEnsureOutcome, String> {
    with_manifest(|mf, hub| verify_manifest(hub, mf))?;
    check_live_identity(target_path)?;
    let outcome = prepare_pristine_backups(target_path)?;
    let expected = get_manifest_record(target_path).and_then(|r| r.pristine_sha256)
        .ok_or("Missing pristine hash after backup")?;
    // Unchanged copies were just hashed by detect_file_contamination under this lock.
    if !outcome.already_verified {
        for path in [&outcome.bak_path, &vault_backup_path(target_path)] {
            if sha256_file_meta(path)?.0 != expected {
                return Err(format!("Backup verification failed: {}", path.display()));
            }
        }
    }
    // A cached record alone cannot prove that the manifest is still writable.
    with_manifest(|mf, hub| save_manifest_atomic(hub, mf))?;
    Ok(outcome)
}

fn prepare_pristine_backups(target_path: &Path) -> Result<BackupEnsureOutcome, String> {
    let bak = bak_path_for(target_path);
    let vpath = vault_backup_path(target_path);
    let fname = target_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();

    let bak_exists = bak.is_file();
    let vpath_exists = vpath.is_file();
    let bak_contam = if bak_exists {
        detect_file_contamination(&bak, Some(target_path))
    } else {
        None
    };
    let vpath_contam = if vpath_exists {
        detect_file_contamination(&vpath, Some(target_path))
    } else {
        None
    };

    // Case 1 & 2: `.bak` already exists
    if bak_exists {
        if let Some(reason) = bak_contam {
            if vpath_exists && vpath_contam.is_none() {
                // Self-heal contaminated `.bak` from clean Pristine Vault!
                atomic_copy_file(&vpath, &bak)?;
                let (sha, sz, mt) = sha256_file_meta(&vpath)?;
                try_record_pristine(target_path, sha, sz, mt)?;
                invalidate_avatar_border_cache(target_path);
                return Ok(BackupEnsureOutcome {
                    bak_path: bak,
                    created_bak_now: false,
                    already_verified: false,
                });
            }
            if get_manifest_record(target_path).and_then(|r| r.pristine_sha256).is_none()
                && is_avatar_border_modified(&bak) && repair_avatar_border_upk(&bak) {
                if !vpath_exists || vpath_contam.is_some() {
                    atomic_copy_file(&bak, &vpath)?;
                }
                let (sha, sz, mt) = sha256_file_meta(&bak)?;
                try_record_pristine(target_path, sha, sz, mt)?;
                return Ok(BackupEnsureOutcome {
                    bak_path: bak,
                    created_bak_now: false,
                    already_verified: false,
                });
            }
            return Err(format!(
                "Backup '{}' is already modified ({}) and no clean Pristine Vault copy exists — run Verify Game Files in Epic/Steam first.",
                bak.file_name().unwrap_or_default().to_string_lossy(),
                reason
            ));
        }

        let unchanged = vpath_exists && vpath_contam.is_none()
            && get_manifest_record(target_path).is_some_and(|r| r.pristine_sha256.is_some());
        // `.bak` is clean! Populate missing or contaminated Pristine Vault from `.bak` once.
        if !vpath_exists || vpath_contam.is_some() {
            if fs::metadata(&bak).map(|m| m.len() > 0).unwrap_or(false) {
                atomic_copy_file(&bak, &vpath)?;
            }
        }
        if get_manifest_record(target_path)
            .and_then(|r| r.pristine_sha256)
            .is_none()
        {
            let (sha, sz, mt) = sha256_file_meta(&bak)?;
            try_record_pristine(target_path, sha, sz, mt)?;
        }
        return Ok(BackupEnsureOutcome {
            bak_path: bak,
            created_bak_now: false,
            already_verified: unchanged,
        });
    }

    // Case 3: `!bak.exists()` AND `vpath.exists()`
    // - If live is actively modded (manifest `modded_sha256.is_some()` or contamination markers present),
    //   NEVER overwrite clean Pristine Vault — recreate `.bak` from `vpath`!
    // - If live is NOT modded (`modded_sha256.is_none()` and no contamination markers) and live differs from
    //   an older vault copy (e.g. Rocket League updated a previously restored file), refresh `vpath` & `.bak`
    //   from the fresh clean live file so we never back up / restore stale pre-patch files!
    if vpath_exists && vpath_contam.is_none() {
        let live_is_clean_newer_vanilla = if target_path.is_file()
            && detect_file_contamination(target_path, Some(target_path)).is_none()
        {
            let rec_opt = get_manifest_record(target_path);
            let is_actively_modded_in_manifest = rec_opt
                .as_ref()
                .and_then(|r| r.modded_sha256.as_ref())
                .is_some();
            if !is_actively_modded_in_manifest {
                match (sha256_file_meta(target_path), sha256_file_meta(&vpath)) {
                    (Ok((lh, _, _)), Ok((vh, _, _))) => {
                        lh != vh
                            && rec_opt
                                .and_then(|r| r.pristine_sha256)
                                .as_deref()
                                == Some(vh.as_str())
                    }
                    _ => false,
                }
            } else {
                false
            }
        } else {
            false
        };

        if live_is_clean_newer_vanilla {
            let (sha, sz, mt) = sha256_file_meta(target_path)?;
            if sz == 0 {
                return Err("Cannot back up an empty file".into());
            }
            if !validate_backup_file_integrity(target_path) {
                return Err("Refused malformed replacement package".into());
            }
            archive_original(&vpath)?;
            atomic_copy_file(target_path, &vpath)?;
            atomic_copy_file(target_path, &bak)?;
            try_record_pristine(target_path, sha, sz, mt)?;
            return Ok(BackupEnsureOutcome {
                bak_path: bak,
                created_bak_now: true,
                already_verified: false,
            });
        }

        atomic_copy_file(&vpath, &bak)?;
        if get_manifest_record(target_path)
            .and_then(|r| r.pristine_sha256)
            .is_none()
        {
            let (sha, sz, mt) = sha256_file_meta(&vpath)?;
            try_record_pristine(target_path, sha, sz, mt)?;
        }
        return Ok(BackupEnsureOutcome {
            bak_path: bak,
            created_bak_now: true,
            already_verified: false,
        });
    }

    // Case 4: Neither `.bak` nor a clean `Pristine Vault` copy exists — inspect live `target_path`
    if !target_path.is_file() {
        return Err(format!("Target file not found: {}", target_path.display()));
    }

    if let Some(rec) = get_manifest_record(target_path) {
        if rec.modded_sha256.is_some() && rec.pristine_sha256.as_ref() != Some(&sha256_file_meta(target_path)?.0) {
            return Err("Cannot rule out an already-modified file. Verify game files before swapping.".into());
        }
    }
    if let Some(reason) = detect_file_contamination(target_path, Some(target_path)) {
        if is_avatar_border_modified(target_path) && repair_avatar_border_upk(target_path) {
            // Repaired avatar border cutout cleanly; continue to back it up below
        } else {
            return Err(format!(
                "Refused to back up already-modified '{}' ({}) — run Verify Game Files in Epic/Steam to restore the clean original first.",
                fname, reason
            ));
        }
    }

    if !validate_backup_file_integrity(target_path) {
        return Err(format!("Refused invalid original: {fname}"));
    }
    let (sha, sz, mt) = sha256_file_meta(target_path)?;
    // Copy once to Pristine Vault and once to `.bak` (fixes the old double-copy bug!)
    if sz == 0 {
        return Err("Cannot back up an empty file".into());
    }
    atomic_copy_file(target_path, &vpath)?;
    atomic_copy_file(target_path, &bak)?;
    try_record_pristine(target_path, sha, sz, mt)?;

    Ok(BackupEnsureOutcome {
        bak_path: bak,
        created_bak_now: true,
        already_verified: false,
    })
}

fn undo_folder(path: &Path) -> PathBuf {
    let (root, file, _) = manifest_lookup_keys(path);
    get_swapper_hub_dir().join("Backups").join("Undo")
        .join(sha256_bytes(root.as_bytes())).join(sha256_bytes(file.as_bytes()))
}

/// Prune only content-addressed snapshots belonging to this package. The
/// pristine vault and files with other names are never part of the undo stack.
fn prune_revisions_locked(path: &Path, keep: &[&str]) {
    let dir = undo_folder(path);
    let Ok(entries) = fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(hash) = name.to_str() else { continue };
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !keep.contains(&hash) && entry.file_type().is_ok_and(|t| t.is_file())
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    let _ = fs::remove_dir(dir);
}

pub fn retain_swap_revisions(path: &Path, keep: &[&str]) {
    let lock = acquire_path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    prune_revisions_locked(path, keep);
}

/// Keeps the preceding verified modification separate from both vanilla copies.
fn commit_locked(path: &Path, write: impl FnOnce() -> Result<(), String>) -> Result<PathBuf, String> {
    let backup = ensure_pristine_backup_locked(path)?;
    let prior = get_manifest_record(path).ok_or("Missing backup record")?;
    let mut rollback = backup.bak_path.clone();
    if let Some(old) = &prior.modded_sha256 {
        if path.is_file() && sha256_file_meta(path)?.0 == *old && prior.pristine_sha256.as_ref() != Some(old) {
            rollback = undo_folder(path).join(old);
            if !rollback.is_file() { atomic_copy_file(path, &rollback)?; }
            if sha256_file_meta(&rollback)?.0 != *old {
                return Err("Previous swap snapshot failed verification".into());
            }
        }
    }
    if let Err(e) = write() {
        if backup.created_bak_now && prior.modded_sha256.is_none() {
            let _ = remove_file_checked(&backup.bak_path);
        }
        return Err(e);
    }
    let recorded = sha256_file_meta(path).and_then(|(hash, size, mt)| try_record_modded(path, hash, size, mt));
    if let Err(e) = recorded {
        atomic_copy_file(&rollback, path).map_err(|undo| format!("{e}. Rollback failed: {undo}"))?;
        return Err(format!("{e}. Previous file restored."));
    }
    invalidate_avatar_border_cache(path);
    Ok(backup.bak_path)
}

pub fn commit_swapped_bytes(target_path: &Path, data: &[u8]) -> Result<PathBuf, String> {
    let lock = acquire_path_lock(target_path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    commit_locked(target_path, || atomic_write_bytes(target_path, data))
}

pub fn commit_swapped_copy(src_path: &Path, target_path: &Path) -> Result<PathBuf, String> {
    commit_checked_copy(src_path, target_path, |_| Ok(()))
}

pub(crate) fn commit_checked_copy(
    src_path: &Path, target_path: &Path, check: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let lock = acquire_path_lock(target_path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    commit_locked(target_path, || atomic_copy_checked(src_path, target_path, check))
}

/// Read-only check for a linked undo. The writer repeats this under its own lock.
pub fn check_swap_revision(path: &Path, expected: &str, previous: &str) -> Result<(), String> {
    if previous.len() != 64 || !previous.bytes().all(|c| c.is_ascii_hexdigit())
        || sha256_file_meta(path)?.0 != expected
        || get_manifest_record(path).and_then(|r| r.modded_sha256).as_deref() != Some(expected)
    {
        return Err("The live package changed since this action. Undo cancelled.".into());
    }
    let snapshot = undo_folder(path).join(previous);
    if sha256_file_meta(&snapshot)?.0 != previous {
        return Err("Previous swap failed verification".into());
    }
    Ok(())
}

pub fn restore_swap_revision(path: &Path, expected: &str, previous: &str) -> Result<(), String> {
    let lock = acquire_path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    check_swap_revision(path, expected, previous)?;
    let snapshot = undo_folder(path).join(previous);
    commit_locked(path, || atomic_copy_file(&snapshot, path)).map(|_| ())
}

/// Compatibility helper: ensures a clean pristine backup exists in both `<pkg>.bak` and `Pristine Vault`,
/// and clears any Read-Only flag on `target_path` so callers can write safely.
/// Prefer `commit_swapped_bytes` / `commit_swapped_copy` for atomic write + rollback + manifest tracking.
pub fn ensure_pristine_before_swap(target_path: &Path) -> Result<PathBuf, String> {
    let lock = acquire_path_lock(target_path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());

    let outcome = ensure_pristine_backup_locked(target_path)?;
    clear_readonly(target_path);
    Ok(outcome.bak_path)
}

/// Non-mutating check before starting the cleanup phase of a preset.
pub fn check_restore_sources(path: &Path) -> Result<(), String> {
    check_live_identity(path)?;
    if !bak_path_for(path).exists() && get_manifest_record(path).and_then(|r| r.pristine_sha256)
        .is_some_and(|expected| sha256_file_meta(path).is_ok_and(|(hash, _, _)| hash == expected)) {
        return Ok(());
    }
    for source in [bak_path_for(path), vault_backup_path(path)] {
        if source.is_file() && detect_file_contamination(&source, Some(path)).is_none() {
            return Ok(());
        }
    }
    Err(format!("No verified restore source for {}", path.display()))
}

/// Adopts a valid, uncontaminated game file that was updated outside RL Swapper
/// (e.g., by a Rocket League patch or launcher Verify Game Files) while an older
/// pre-patch `.bak` / manifest entry was still active. Archives the previous
/// Pristine Vault copy into `Previous versions/` before refreshing the vault.
pub fn adopt_externally_updated_vanilla(path: &Path) -> Result<(), String> {
    let lock = acquire_path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if !path.is_file() {
        return Err(format!("Live file not found: {}", path.display()));
    }
    if check_live_identity(path).is_ok() {
        return Ok(());
    }
    if !validate_backup_file_integrity(path) {
        return Err(format!("Refused invalid or truncated game file: {}", path.display()));
    }
    if let Some(reason) = detect_file_contamination(path, Some(path)) {
        return Err(format!("Refused contaminated live file ({reason}): {}", path.display()));
    }
    let (sha, sz, mt) = sha256_file_meta(path)?;
    if sz == 0 {
        return Err("Cannot adopt an empty game file".into());
    }
    let vpath = vault_backup_path(path);
    if vpath.is_file() {
        archive_original(&vpath)?;
    }
    atomic_copy_file(path, &vpath)?;
    if sha256_file_meta(&vpath)?.0 != sha {
        return Err(format!("Pristine Vault verification failed: {}", vpath.display()));
    }
    try_record_pristine(path, sha, sz, mt)?;
    try_clear_manifest_modded(path)?;
    let bak = bak_path_for(path);
    if bak.exists() {
        remove_file_checked(&bak)?;
    }
    prune_revisions_locked(path, &[]);
    invalidate_avatar_border_cache(path);
    Ok(())
}

/// Successful no-op only when the file is proven to match the recorded original.
pub fn restore_or_verify(path: &Path) -> bool {
    if restore_single_package(path) { return true; }
    let lock = acquire_path_lock(path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if bak_path_for(path).try_exists().unwrap_or(true)
        || with_manifest(|mf, hub| verify_manifest(hub, mf)).is_err()
    {
        return false;
    }
    let Some(expected) = get_manifest_record(path).and_then(|r| r.pristine_sha256) else { return false };
    if !sha256_file_meta(path).is_ok_and(|(hash, _, _)| hash == expected)
        || try_clear_manifest_modded(path).is_err()
    {
        return false;
    }
    prune_revisions_locked(path, &[]);
    invalidate_avatar_border_cache(path);
    true
}

/// Returns `true` iff `upk_path` actually requires restoration (has a live `.bak` file, or has
/// a `Pristine Vault` copy while the live file is missing, contaminated, or still tracked as
/// modded in `BackupManifest`). Matches `restore_single_package`'s exact guard so callers never
/// confuse a permanent vault copy of an already-vanilla file with a locked-file restore failure.
pub fn package_needs_restore(upk_path: &Path) -> bool {
    if bak_path_for(upk_path).is_file() {
        return true;
    }
    if !vault_backup_path(upk_path).is_file() {
        return get_manifest_record(upk_path).is_some_and(|r| r.modded_sha256.is_some());
    }
    !upk_path.is_file()
        || detect_file_contamination(upk_path, Some(upk_path)).is_some()
        || get_manifest_record(upk_path).and_then(|r| r.modded_sha256).is_some()
}

/// Restores a single modified package using the 3-Tier system (clean `.bak` -> clean `Pristine Vault` -> Self-Healing Cutout Repair).
/// Returns `true` only when the live file was actually restored AND its `.bak` (if any) was cleanly removed.
pub fn restore_single_package(upk_path: &Path) -> bool {
    let lock = acquire_path_lock(upk_path);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if with_manifest(|mf, hub| verify_manifest(hub, mf)).is_err() { return false; }

    let bak = bak_path_for(upk_path);
    let vpath = vault_backup_path(upk_path);
    let mut restored = false;
    if check_live_identity(upk_path).is_err() { return false; }

    let bak_clean = bak.is_file() && detect_file_contamination(&bak, Some(upk_path)).is_none();
    let vpath_clean = vpath.is_file() && detect_file_contamination(&vpath, Some(upk_path)).is_none();

    // When `.bak` is absent, only restore from `Pristine Vault` if the live file is missing,
    // flagged as contaminated, or still tracked as modded in `BackupManifest` — never overwrite
    // a clean, newer post-update vanilla file with an older vault copy!
    let allow_vault_without_bak = !upk_path.is_file()
        || detect_file_contamination(upk_path, Some(upk_path)).is_some()
        || get_manifest_record(upk_path).and_then(|r| r.modded_sha256).is_some();

    // NEVER copy a contaminated `.bak`/vault over the live file and falsely delete `.bak`!
    // (Avatar borders with contaminated backups fall through to self-healing cutout repair below.)
    let use_src = if bak_clean {
        Some(&bak)
    } else if vpath_clean && (bak.is_file() || allow_vault_without_bak) {
        Some(&vpath)
    } else {
        None
    };

    if let Some(src) = use_src {
        // A successful restore removes the sibling .bak. Keep a verified
        // second copy when this is the only surviving original.
        if src == &bak && !vpath_clean {
            if atomic_copy_file(&bak, &vpath).is_err()
                || detect_file_contamination(&vpath, Some(upk_path)).is_some()
            {
                return false;
            }
        }
        if atomic_copy_file(src, upk_path).is_ok() {
            clear_readonly(upk_path);
            if let Some(original) = get_manifest_record(upk_path).and_then(|r| r.pristine_sha256) {
                if !sha256_file_meta(upk_path).is_ok_and(|(hash, _, _)| hash == original) {
                    return false;
                }
            }
            if try_clear_manifest_modded(upk_path).is_err() { return false; }
            let bak_removed = if bak.exists() {
                remove_file_checked(&bak).is_ok()
            } else {
                true
            };
            if bak_removed {
                restored = true;
                prune_revisions_locked(upk_path, &[]);
                invalidate_avatar_border_cache(upk_path);
            }
        }
    }

    if !restored && get_manifest_record(upk_path).and_then(|r| r.pristine_sha256).is_none()
        && upk_path.is_file() && is_avatar_border_modified(upk_path) && repair_avatar_border_upk(upk_path) {
        if bak.is_file() && is_avatar_border_modified(&bak) {
            let _ = remove_file_checked(&bak);
        }
        clear_manifest_modded(upk_path);
        restored = true;
    }
    restored
}

#[cfg(test)]
pub(crate) static TEST_HUB_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod backup_system_tests {
    use super::*;

    fn make_isolated_root(tag: &str) -> (PathBuf, PathBuf, std::sync::MutexGuard<'static, ()>) {
        let guard = TEST_HUB_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("rl_test_backup_{}", tag));
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();
        let vdir = vault_dir_for_cooked(&cooked);
        let _ = fs::remove_dir_all(&vdir);
        let _ = fs::create_dir_all(&vdir);
        (root, cooked, guard)
    }

    #[test]
    fn cleanup_preserves_active_writes_and_lookalike_filenames() {
        let temp = tempfile::tempdir().unwrap();
        let active = make_temp_sibling(&temp.path().join("Map.upk"));
        let note = temp.path().join("notes.rlswapper_tmp.archive.txt");
        let fresh = temp.path().join("Map.upk.rlswapper_tmp.123.12");
        let old = temp.path().join("Map.upk.rlswapper_tmp.123.13");
        for path in [&active, &note, &fresh, &old] {
            fs::write(path, b"still needed").unwrap();
        }
        for path in [&active, &note, &old] {
            fs::File::options().write(true).open(path).unwrap()
                .set_times(fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH)).unwrap();
        }
        assert_eq!(cleanup_orphan_temp_files(temp.path()), 1);
        assert!(active.is_file() && note.is_file() && fresh.is_file() && !old.exists());
    }

    #[test]
    fn restore_checks_pristine_hash_and_preserves_unverified_files() {
        let (_root, cooked, _guard) = make_isolated_root("verify_restore");
        let p = cooked.join("Coalesced_INT.bin");
        let original = b"original content 1234";
        fs::write(&p, original).unwrap();
        let bak = commit_swapped_bytes(&p, b"custom").unwrap();
        fs::write(&bak, b"original content 1235").unwrap();
        assert_eq!(pristine_source_path_for_swap(&p).unwrap(), vault_backup_path(&p));
        assert!(restore_single_package(&p));
        assert_eq!(fs::read(&p).unwrap(), original);
        commit_swapped_bytes(&p, b"custom").unwrap();
        fs::write(&bak, b"broken").unwrap();
        fs::write(vault_backup_path(&p), b"also broken").unwrap();
        assert!(!restore_single_package(&p));
        assert_eq!(fs::read(&p).unwrap(), b"custom");
        assert!(bak.exists());
    }

    #[test]
    fn failed_replacement_restores_readonly() {
        let (_root, cooked, _guard) = make_isolated_root("readonly_failure");
        let p = cooked.join("settings.ini");
        fs::write(&p, b"original").unwrap();
        let mut perm = fs::metadata(&p).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&p, perm).unwrap();
        assert!(replace_staged_file(&cooked.join("missing.tmp"), &p).is_err());
        assert!(fs::metadata(&p).unwrap().permissions().readonly());
        clear_readonly(&p);
    }

    #[test]
    fn external_manifest_edits_are_never_overwritten_by_cached_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = manifest_file_path(dir.path());
        let mut store = HashMap::new();
        let manifest = load_or_init_manifest_locked(&mut store, dir.path());
        save_manifest_atomic(dir.path(), manifest).unwrap();
        fs::write(&path, b"external edit").unwrap();
        assert!(save_manifest_atomic(dir.path(), manifest).is_err());
        assert_eq!(fs::read(path).unwrap(), b"external edit");
    }

    #[test]
    fn health_detects_damaged_vault_and_recovers_a_missing_sibling_backup() {
        let (_root, cooked, _guard) = make_isolated_root("recover_missing_sibling");
        let path = cooked.join("Coalesced_ESP.bin");
        let original = b"original language fixture";
        fs::write(&path, original).unwrap();
        let bak = commit_swapped_bytes(&path, b"edited").unwrap();
        let vault = vault_backup_path(&path);
        fs::write(&vault, b"damaged").unwrap();
        let report = crate::upk_engine::inspect_cooked_health(&cooked);
        assert_eq!(report.missing_vault_backups, ["Coalesced_ESP.bin"]);
        let outcome = crate::upk_engine::repair_cooked_health_detailed(&cooked).unwrap();
        assert_eq!(outcome.synced_vault, 1);
        assert!(outcome.unresolved.is_empty());
        assert_eq!(fs::read(&vault).unwrap(), original);
        fs::remove_file(bak).unwrap();
        assert_eq!(tracked_modifications(&cooked).unwrap(), ["Coalesced_ESP.bin"]);
        let report = crate::upk_engine::inspect_cooked_health(&cooked);
        assert_eq!(report.bak_filenames, ["Coalesced_ESP.bin"]);
        assert!(restore_or_verify(&path));
        assert_eq!(fs::read(path).unwrap(), original);
        assert!(tracked_modifications(&cooked).unwrap().is_empty());
    }

    #[test]
    fn restore_keeps_a_verified_vault_before_releasing_the_last_good_copy() {
        let (_root, cooked, _guard) = make_isolated_root("restore_last_copy");
        let path = cooked.join("Coalesced_FRA.bin");
        let original = b"original language fixture";
        fs::write(&path, original).unwrap();
        let bak = commit_swapped_bytes(&path, b"custom").unwrap();
        let vault = vault_backup_path(&path);
        fs::write(&vault, b"broken").unwrap();
        assert!(restore_single_package(&path));
        assert_eq!(fs::read(vault).unwrap(), original);
        assert_eq!(fs::read(path).unwrap(), original);
        assert!(!bak.exists());
    }

    #[test]
    fn invalid_manifest_is_not_replaced_with_an_empty_manifest() {
        let (root, _, _guard) = make_isolated_root("invalid_manifest");
        let path = manifest_file_path(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{truncated").unwrap();
        let mut store = HashMap::new();
        let mf = load_or_init_manifest_locked(&mut store, &root);
        assert!(save_manifest_atomic(&root, mf).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{truncated");
    }

    #[test]
    fn unavailable_vault_blocks_swap() {
        let (_root, cooked, _guard) = make_isolated_root("vault_failure");
        let p = cooked.join("Blocked.upk");
        fs::write(&p, b"original").unwrap();
        fs::create_dir(vault_backup_path(&p)).unwrap();
        assert!(commit_swapped_bytes(&p, b"custom").is_err());
        assert_eq!(fs::read(p).unwrap(), b"original");
    }

    #[test]
    fn sha256_matches_fips_vectors_and_streaming_file() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let (root, cooked, _g) = make_isolated_root("sha256_stream");
        let payload: Vec<u8> = (0..150_000u32).map(|i| (i.wrapping_mul(31) & 0xFF) as u8).collect();
        let p = cooked.join("stream_test.bin");
        fs::write(&p, &payload).unwrap();
        let (file_hash, sz, _) = sha256_file_meta(&p).unwrap();
        assert_eq!(sz, payload.len() as u64);
        assert_eq!(file_hash, sha256_bytes(&payload));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug1_never_overwrites_clean_pristine_vault_when_bak_missing() {
        let (root, cooked, _g) = make_isolated_root("bug1_vault_protect");
        let target = cooked.join("Park_P.upk");
        let vanilla = b"\xc1\x83\x2a\x9eVANILLA_ORIGINAL_PARK_DATA_1234567890";
        let modded_v1 = b"MODDED_SKYBOX_VERSION_1_ABCDEFGHIJKLM";
        let modded_v2 = b"MODDED_SKYBOX_VERSION_2_ZYXWVUTSRQPON";

        fs::write(&target, vanilla).unwrap();
        commit_swapped_bytes(&target, modded_v1).unwrap();

        let bak = bak_path_for(&target);
        let vpath = vault_backup_path(&target);
        assert_eq!(fs::read(&bak).unwrap(), vanilla);
        assert_eq!(fs::read(&vpath).unwrap(), vanilla);
        assert_eq!(fs::read(&target).unwrap(), modded_v1);

        // Simulate `.bak` being deleted while `target` is ALREADY modified and `Pristine Vault` is clean!
        fs::remove_file(&bak).unwrap();
        assert!(!bak.exists());

        // Now perform a second swap: MUST read clean vault, restore `.bak` from vault, and NEVER overwrite vault with modded_v1!
        let src = pristine_source_path_for_swap(&target).unwrap();
        assert_eq!(src, vpath, "Must resolve clean Pristine Vault when .bak is missing");
        commit_swapped_bytes(&target, modded_v2).unwrap();

        assert_eq!(fs::read(&vpath).unwrap(), vanilla, "Pristine Vault MUST stay vanilla!");
        assert_eq!(fs::read(&bak).unwrap(), vanilla, ".bak MUST be recreated from clean Pristine Vault, not modified live!");
        assert_eq!(fs::read(&target).unwrap(), modded_v2);

        // Restore must bring back original vanilla bytes
        assert!(restore_single_package(&target));
        assert_eq!(fs::read(&target).unwrap(), vanilla);
        assert!(!bak.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug1_refuses_to_backup_already_modified_file_when_no_clean_backup_exists() {
        let (root, cooked, _g) = make_isolated_root("bug1_refuse_contam");
        let target = cooked.join("Stadium_P.upk");
        let vanilla = b"\xc1\x83\x2a\x9eVANILLA_STADIUM_BYTES_0001______";
        let modded = b"MODDED_STADIUM_BYTES_9999";

        fs::write(&target, vanilla).unwrap();
        commit_swapped_bytes(&target, modded).unwrap();

        // Delete BOTH `.bak` and `Pristine Vault`, leaving ONLY the modified live file + manifest record
        let bak = bak_path_for(&target);
        let vpath = vault_backup_path(&target);
        fs::remove_file(&bak).unwrap();
        fs::remove_file(&vpath).unwrap();

        // Attempting to swap again must REFUSE rather than backing up the modified file!
        let err = commit_swapped_bytes(&target, b"MODDED_AGAIN").unwrap_err();
        assert!(
            err.contains("already-modified") || err.contains("already modified"),
            "Expected contamination refusal error, got: {err}"
        );
        assert!(!bak.exists(), "Must NOT create poisoned .bak");
        assert!(!vpath.exists(), "Must NOT create poisoned Pristine Vault entry");

        // Also test structural detection: header-only muted `.bnk` with no manifest at all
        let bnk = cooked.join("VO_ScoreGoal.bnk");
        let mut muted_bkhd = Vec::new();
        muted_bkhd.extend_from_slice(b"BKHD");
        muted_bkhd.extend_from_slice(&16u32.to_le_bytes());
        muted_bkhd.extend_from_slice(&[0u8; 16]);
        fs::write(&bnk, &muted_bkhd).unwrap();
        assert!(
            detect_file_contamination(&bnk, Some(&bnk)).is_some(),
            "Muted header-only .bnk must be flagged as contaminated"
        );
        assert!(commit_swapped_bytes(&bnk, b"BKHDnew").is_err());
        assert!(!bak_path_for(&bnk).exists());

        // Also test structural detection: uncooked Workshop `.udk` inside `Labs_Underpass_P.upk`
        let underpass = cooked.join("Labs_Underpass_P.upk");
        let mut uncooked_hdr = vec![0u8; 256];
        write_u32_le(&mut uncooked_hdr, 0, PACKAGE_FILE_TAG);
        write_u32_le(&mut uncooked_hdr, 4, (10u32 << 16) | 868u32); // fv=868, lv=10
        write_i32_le(&mut uncooked_hdr, 8, 200); // total_header_size
        write_i32_le(&mut uncooked_hdr, 12, 5); // folder_name "None\0"
        uncooked_hdr[16..21].copy_from_slice(b"None\0");
        write_u32_le(&mut uncooked_hdr, 21, 0x0000_0000); // package_flags without PKG_COOKED (0x8)
        fs::write(&underpass, &uncooked_hdr).unwrap();
        assert!(
            detect_file_contamination(&underpass, Some(&underpass)).is_some(),
            "Uncooked Workshop map in Labs_Underpass_P.upk must be detected as contaminated"
        );
        assert!(commit_swapped_bytes(&underpass, &uncooked_hdr).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug3_readonly_flags_do_not_break_first_swap_reswap_or_restore() {
        let (root, cooked, _g) = make_isolated_root("bug3_readonly");
        let target = cooked.join("Boost_Standard_SF.upk");
        let vanilla = b"\xc1\x83\x2a\x9eVANILLA_BOOST_DATA______________";
        let mod1 = b"MOD1_BOOST_DATA";
        let mod2 = b"MOD2_BOOST_DATA";

        fs::write(&target, vanilla).unwrap();
        // Set live file read-only before first swap!
        let mut p = fs::metadata(&target).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&target, p).unwrap();

        commit_swapped_bytes(&target, mod1).unwrap();
        assert_eq!(fs::read(&target).unwrap(), mod1);
        assert!(!fs::metadata(&target).unwrap().permissions().readonly());

        // Set `.bak` read-only before re-swap and restore!
        let bak = bak_path_for(&target);
        let mut bp = fs::metadata(&bak).unwrap().permissions();
        bp.set_readonly(true);
        fs::set_permissions(&bak, bp).unwrap();

        commit_swapped_bytes(&target, mod2).unwrap();
        assert_eq!(fs::read(&target).unwrap(), mod2);

        // Re-mark `.bak` read-only and restore
        let mut bp2 = fs::metadata(&bak).unwrap().permissions();
        bp2.set_readonly(true);
        fs::set_permissions(&bak, bp2).unwrap();

        assert!(restore_single_package(&target));
        assert_eq!(fs::read(&target).unwrap(), vanilla);
        assert!(!bak.exists(), "Read-only .bak must be removed on restore");
        assert!(
            !fs::metadata(&target).unwrap().permissions().readonly(),
            "Restored live file must NOT inherit read-only flag from .bak"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug7_per_install_vault_isolation_and_case_insensitive_bak_strip() {
        let _g = TEST_HUB_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root_a = std::env::temp_dir().join("rl_test_backup_bug7_install_a");
        let root_b = std::env::temp_dir().join("rl_test_backup_bug7_install_b");
        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
        let cooked_a = root_a.join("TAGame").join("CookedPCConsole");
        let cooked_b = root_b.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked_a).unwrap();
        fs::create_dir_all(&cooked_b).unwrap();

        let file_a = cooked_a.join("Body_Octane_SF.upk");
        let file_b = cooked_b.join("Body_Octane_SF.upk");
        fs::write(&file_a, b"\xc1\x83\x2a\x9eINSTALL_A_VANILLA_______________").unwrap();
        fs::write(&file_b, b"\xc1\x83\x2a\x9eINSTALL_B_VANILLA_______________").unwrap();

        assert_ne!(
            vault_backup_path(&file_a),
            vault_backup_path(&file_b),
            "Distinct RL installs must use separate scoped Pristine Vault directories"
        );

        commit_swapped_bytes(&file_a, b"INSTALL_A_MOD").unwrap();
        commit_swapped_bytes(&file_b, b"INSTALL_B_MOD").unwrap();
        assert_eq!(fs::read(vault_backup_path(&file_a)).unwrap(), b"\xc1\x83\x2a\x9eINSTALL_A_VANILLA_______________");
        assert_eq!(fs::read(vault_backup_path(&file_b)).unwrap(), b"\xc1\x83\x2a\x9eINSTALL_B_VANILLA_______________");

        assert_eq!(strip_bak_suffix_ci("Foo.upk.BAK"), "Foo.upk");
        assert_eq!(strip_bak_suffix_ci("Foo.upk.bak"), "Foo.upk");
        assert_eq!(
            vault_backup_path(&cooked_a.join("Foo.upk.BAK")),
            vault_backup_path(&cooked_a.join("Foo.upk"))
        );

        let _ = fs::remove_dir_all(&root_a);
        let _ = fs::remove_dir_all(&root_b);
    }

    #[test]
    fn bug6_concurrent_commits_same_path_stay_consistent() {
        let (root, cooked, _g) = make_isolated_root("bug6_concurrent");
        let target = cooked.join("EuroStadium_P.upk");
        let vanilla = b"\xc1\x83\x2a\x9eVANILLA_EURO_STADIUM_ORIGINAL___";
        fs::write(&target, vanilla).unwrap();

        let results: Vec<Result<PathBuf, String>> = (0..8usize)
            .into_par_iter()
            .map(|i| {
                let payload = format!("MODDED_THREAD_{:02}_PAYLOAD", i);
                commit_swapped_bytes(&target, payload.as_bytes())
            })
            .collect();

        assert!(results.iter().all(|r| r.is_ok()), "All concurrent commits must succeed: {:?}", results);
        assert_eq!(fs::read(bak_path_for(&target)).unwrap(), vanilla);
        assert_eq!(fs::read(vault_backup_path(&target)).unwrap(), vanilla);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn bug9_health_inspect_and_repair_heals_contaminated_bak_and_cleans_stale_bak() {
        let (root, cooked, _g) = make_isolated_root("bug9_health_heal");
        let target = cooked.join("Farm_P.upk");
        let vanilla = b"\xc1\x83\x2a\x9eVANILLA_FARM_BYTES_11111111111111111111111111111111";
        let modded = b"MODDED_FARM_BYTES_999999999999999999999999999999999";

        fs::write(&target, vanilla).unwrap();
        commit_swapped_bytes(&target, modded).unwrap();

        // Poison `.bak` with the modded bytes while `Pristine Vault` still has clean vanilla!
        let bak = bak_path_for(&target);
        fs::write(&bak, modded).unwrap();

        // Also create a second package where live == `.bak` (stale verified-vanilla `.bak`)
        let verified_pkg = cooked.join("Boost_Bubble_SF.upk");
        let vbytes = b"\xc1\x83\x2a\x9eVERIFIED_VANILLA_BOOST_BYTES_123456";
        fs::write(&verified_pkg, vbytes).unwrap();
        fs::write(bak_path_for(&verified_pkg), vbytes).unwrap();

        let rep = inspect_cooked_health(&cooked);
        assert!(
            rep.contaminated_backups.iter().any(|(p, _)| p == "Farm_P.upk"),
            "Health scan must detect contaminated Farm_P.upk.bak: {:?}",
            rep.contaminated_backups
        );
        assert!(
            rep.stale_vanilla_baks.iter().any(|p| p == "Boost_Bubble_SF.upk"),
            "Health scan must detect stale vanilla Boost_Bubble_SF.upk.bak: {:?}",
            rep.stale_vanilla_baks
        );

        let sum = repair_cooked_health_detailed(&cooked).unwrap();
        assert_eq!(sum.healed_contaminated_baks, 1);
        assert_eq!(sum.cleaned_stale_baks, 1);
        assert!(sum.unrecoverable_contaminated.is_empty());
        assert_eq!(fs::read(&bak).unwrap(), vanilla, "Contaminated .bak must be healed from Pristine Vault");
        assert!(!bak_path_for(&verified_pkg).exists(), "Stale verified-vanilla .bak must be removed");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn never_roll_back_external_changes_or_promote_truncated_files() {
        let (_root, cooked, _guard) = make_isolated_root("external");
        let p = cooked.join("Coalesced_INT.bin");
        let orig = b"original contents before update";
        fs::write(&p, orig).unwrap();
        let bak = commit_swapped_bytes(&p, b"custom").unwrap();
        let vault = vault_backup_path(&p);
        fs::write(&p, b"updated contents from the launcher").unwrap();
        assert!(!restore_single_package(&p));
        assert_eq!(fs::read(&p).unwrap(), b"updated contents from the launcher");
        assert_eq!(fs::read(&bak).unwrap(), orig);
        fs::write(&p, b"custom").unwrap();
        assert!(restore_single_package(&p));
        fs::write(&p, b"x").unwrap();
        assert!(commit_swapped_bytes(&p, b"second").is_err());
        assert_eq!(fs::read(vault).unwrap(), orig);
        assert!(!bak.exists());
        assert_eq!(fs::read(p).unwrap(), b"x");
    }

    #[test]
    fn stale_vault_does_not_override_newer_post_update_vanilla_file() {
        let (root, cooked, _g) = make_isolated_root("stale_vault_post_update");
        let target = cooked.join("Boost_Alpha_SF.upk");
        let v1 = b"\xc1\x83\x2a\x9eOFFICIAL_RL_VANILLA_VERSION_1_0000000000000000000000";
        let mod1 = b"MODDED_RL_SWAPPER_BYTES_0000000000000000000000000000";
        let v2 = b"\xc1\x83\x2a\x9eOFFICIAL_RL_VANILLA_VERSION_2_NEW_PATCH_BYTES_111111";

        fs::write(&target, v1).unwrap();
        commit_swapped_bytes(&target, mod1).unwrap();
        // Restore once so `.bak` is gone and `modded_sha256` is cleared, leaving v1 in Pristine Vault
        assert!(restore_single_package(&target));
        assert!(vault_backup_path(&target).is_file());

        // Simulate Rocket League updating live file to v2 while no `.bak` exists
        fs::write(&target, v2).unwrap();

        let src = pristine_source_path_for_swap(&target).unwrap();
        assert_eq!(
            fs::read(&src).unwrap(),
            v2,
            "pristine_source_path_for_swap must use newer post-update vanilla v2, not stale vault v1"
        );
        let src_or_live = pristine_source_path_or_live(&target);
        assert_eq!(
            fs::read(&src_or_live).unwrap(),
            v2,
            "pristine_source_path_or_live must also use newer post-update vanilla v2, not stale vault v1"
        );
        commit_swapped_bytes(&target, mod1).unwrap();
        assert_eq!(fs::read(bak_path_for(&target)).unwrap(), v2);
        assert_eq!(fs::read(vault_backup_path(&target)).unwrap(), v2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn strip_bak_suffix_ci_handles_multibyte_utf8_safely() {
        assert_eq!(strip_bak_suffix_ci("äöü.bak"), "äöü");
        assert_eq!(strip_bak_suffix_ci("🚀"), "🚀");
        assert_eq!(strip_bak_suffix_ci("a"), "a");
        assert_eq!(strip_bak_suffix_ci("Test.UPK.BAK"), "Test.UPK");
    }

    #[test]
    fn health_repair_adopts_externally_updated_vanilla_and_archives_old_vault() {
        let (root, cooked, _g) = make_isolated_root("adopt_ext_update");
        let target = cooked.join("Boost_Bubble_SF.upk");
        let v1 = b"\xc1\x83\x2a\x9eBUBBLE_VANILLA_PRE_PATCH_00000000000000000000000";
        let modded = b"BUBBLE_SWAPPED_ALPHA_MOD_11111111111111111111111";
        let v2 = b"\xc1\x83\x2a\x9eBUBBLE_VANILLA_DEC14_PATCH_222222222222222222222";

        fs::write(&target, v1).unwrap();
        commit_swapped_bytes(&target, modded).unwrap();
        let old_hash = sha256_bytes(v1);

        // Simulate Rocket League patching the live file while old `.bak` stays behind
        fs::write(&target, v2).unwrap();
        assert!(!restore_single_package(&target), "Restore must still refuse to overwrite newer game file");

        let rep = inspect_cooked_health(&cooked);
        assert!(
            rep.externally_updated_files.iter().any(|p| p == "Boost_Bubble_SF.upk"),
            "Health scan must detect externally updated Boost_Bubble_SF.upk: {:?}",
            rep.externally_updated_files
        );

        let sum = repair_cooked_health_detailed(&cooked).unwrap();
        assert_eq!(sum.adopted_updated_files, 1);
        assert_eq!(sum.adopted_updated_pkgs, vec!["Boost_Bubble_SF.upk".to_string()]);
        assert!(!bak_path_for(&target).exists(), "Obsolete pre-patch .bak must be removed");
        assert_eq!(fs::read(&target).unwrap(), v2, "New live vanilla file must remain untouched");
        assert_eq!(fs::read(vault_backup_path(&target)).unwrap(), v2, "Vault must now hold v2");

        let archived = vault_backup_path(&target)
            .parent()
            .unwrap()
            .join("Previous versions")
            .join(&old_hash);
        assert_eq!(fs::read(&archived).unwrap(), v1, "Old pre-patch vault copy must be archived");

        // Subsequent swaps and restores work cleanly against v2
        commit_swapped_bytes(&target, modded).unwrap();
        assert!(restore_single_package(&target));
        assert_eq!(fs::read(&target).unwrap(), v2);

        let _ = fs::remove_dir_all(&root);
    }
}
