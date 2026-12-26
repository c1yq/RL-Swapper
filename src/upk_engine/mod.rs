//! Offline Unreal Engine 3 `.upk` parser, AES-256 crypto, zlib chunk rebuilder, backup vault, paint injector & swapper.


use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, KeyIvInit, StreamCipher, StreamCipherSeek};
use aes::Aes256;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::{Rgba, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Aes256Ctr = ctr::Ctr128BE<Aes256>;


mod package;
mod backup;
mod props_and_paint;
mod swap;

pub use package::*;
pub use backup::*;
pub use props_and_paint::*;
pub use swap::*;

pub const PACKAGE_FILE_TAG: u32 = 0x9E2A83C1;
pub const DEFAULT_KEY: [u8; 32] = [
    0xC7, 0xDF, 0x6B, 0x13, 0x25, 0x2A, 0xCC, 0x71, 0x47, 0xBB, 0x51, 0xC9, 0x8A, 0xD7, 0xE3, 0x4B,
    0x7F, 0xE5, 0x00, 0xB7, 0x7C, 0x89, 0x23, 0xFA, 0x6B, 0x53, 0x6D, 0x1E, 0x5B, 0x9A, 0x9C, 0x52,
];

pub static EMBEDDED_ITEMS_JSON: &str = include_str!("../../items.json");
pub static EMBEDDED_KEYS_MAP_JSON: &str = include_str!("../../keys_map.json");
pub static EMBEDDED_KEYS_TXT: &str = include_str!("../../keys.txt");

// ── Byte Helpers ─────────────────────────────────────────────────────────────

#[inline]
pub fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(
        off.checked_add(4)
            .and_then(|end| buf.get(off..end))
            .and_then(|s| s.try_into().ok())
            .unwrap_or([0; 4]),
    )
}

#[inline]
pub fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    i32::from_le_bytes(
        off.checked_add(4)
            .and_then(|end| buf.get(off..end))
            .and_then(|s| s.try_into().ok())
            .unwrap_or([0; 4]),
    )
}

#[inline]
pub fn read_i64_le(buf: &[u8], off: usize) -> i64 {
    i64::from_le_bytes(
        off.checked_add(8)
            .and_then(|end| buf.get(off..end))
            .and_then(|s| s.try_into().ok())
            .unwrap_or([0; 8]),
    )
}

#[inline]
pub fn read_f32_le(buf: &[u8], off: usize) -> f32 {
    f32::from_le_bytes(
        off.checked_add(4)
            .and_then(|end| buf.get(off..end))
            .and_then(|s| s.try_into().ok())
            .unwrap_or([0; 4]),
    )
}

#[inline]
pub fn write_u32_le(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
pub fn write_i32_le(buf: &mut [u8], off: usize, val: i32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
pub fn write_i64_le(buf: &mut [u8], off: usize, val: i64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

#[inline]
pub fn write_f32_le(buf: &mut [u8], off: usize, val: f32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

pub fn read_fstring_at(buf: &[u8], offset: usize) -> Option<(String, usize)> {
    if offset + 4 > buf.len() {
        return None;
    }
    let raw_len = read_i32_le(buf, offset);
    let pos = offset + 4;
    if raw_len == 0 {
        return Some((String::new(), pos));
    }
    if raw_len > 0 {
        let len = raw_len as usize;
        if len > 4096 || pos + len > buf.len() {
            return None;
        }
        let slice = &buf[pos..pos + len];
        let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
        let s = String::from_utf8_lossy(trimmed).into_owned();
        Some((s, pos + len))
    } else {
        let char_count = raw_len.unsigned_abs() as usize;
        let byte_len = char_count.saturating_mul(2);
        if char_count > 4096 || pos.saturating_add(byte_len) > buf.len() {
            return None;
        }
        let mut u16_buf = Vec::with_capacity(char_count);
        for i in 0..char_count {
            let ch = u16::from_le_bytes([buf[pos + i * 2], buf[pos + i * 2 + 1]]);
            if ch != 0 {
                u16_buf.push(ch);
            }
        }
        Some((String::from_utf16_lossy(&u16_buf), pos + byte_len))
    }
}

// ── AES-256 ECB & CTR Crypto ─────────────────────────────────────────────────

pub fn aes_ecb_decrypt(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new_from_slice(key).expect("32-byte key");
    let aligned_len = data.len() & !15;
    let mut out = data[..aligned_len].to_vec();
    for chunk in out.chunks_exact_mut(16) {
        let block = aes::Block::from_mut_slice(chunk);
        cipher.decrypt_block(block);
    }
    out
}

pub fn aes_ecb_encrypt(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new_from_slice(key).expect("32-byte key");
    let padded_len = (data.len() + 15) & !15;
    let mut out = vec![0u8; padded_len];
    out[..data.len()].copy_from_slice(data);
    for chunk in out.chunks_exact_mut(16) {
        let block = aes::Block::from_mut_slice(chunk);
        cipher.encrypt_block(block);
    }
    out
}

pub fn aes_ctr_crypt(key: &[u8; 32], nonce_12: &[u8], data: &[u8]) -> Vec<u8> {
    let mut iv = [0u8; 16];
    let copy_len = nonce_12.len().min(12);
    iv[..copy_len].copy_from_slice(&nonce_12[..copy_len]);
    let mut cipher = Aes256Ctr::new(key.into(), &iv.into());
    let mut out = data.to_vec();
    cipher.apply_keystream(&mut out);
    out
}

// ── Keys & Catalog Management ────────────────────────────────────────────────

pub struct KeyDatabase {
    pub keys_list: Vec<[u8; 32]>,
    pub pkg_to_key: HashMap<String, [u8; 32]>,
    pub external_keys_loaded: usize,
}

static GLOBAL_KEY_DB: OnceLock<KeyDatabase> = OnceLock::new();

/// Parses a single AES-256 key line from `keys.txt` in either Base64 (32 decoded bytes)
/// or Hex (64 hex chars, optional `0x` prefix). Supports trailing `#` or `//` comments.
pub fn parse_aes256_key_line(line: &str) -> Option<[u8; 32]> {
    // Try decoding the FULL trimmed line first: valid Base64 keys may legitimately
    // contain "//", so a trailing comment is only stripped when the full line fails
    // to parse.
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let no_comment = trimmed
        .split('#')
        .next()
        .unwrap_or("")
        .split("//")
        .next()
        .unwrap_or("")
        .trim();
    for cand in [trimmed, no_comment] {
        if cand.is_empty() {
            continue;
        }
        // Try 64-char hex (with optional 0x prefix)
        let hex_cand = cand
            .strip_prefix("0x")
            .or_else(|| cand.strip_prefix("0X"))
            .unwrap_or(cand);
        if hex_cand.len() == 64 && hex_cand.bytes().all(|b| b.is_ascii_hexdigit()) {
            let mut arr = [0u8; 32];
            for i in 0..32 {
                arr[i] = u8::from_str_radix(&hex_cand[i * 2..i * 2 + 2], 16).ok()?;
            }
            return Some(arr);
        }
        // Try standard Base64 (32 bytes)
        if let Ok(decoded) = BASE64.decode(cand) {
            if decoded.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&decoded);
                return Some(arr);
            }
        }
    }
    None
}

pub fn get_key_db() -> &'static KeyDatabase {
    GLOBAL_KEY_DB.get_or_init(|| {
        let mut keys_list = Vec::new();
        keys_list.push(DEFAULT_KEY);
        for line in EMBEDDED_KEYS_TXT.lines() {
            if let Some(arr) = parse_aes256_key_line(line) {
                keys_list.push(arr);
            }
        }
        let embedded_len = keys_list.len();

        let mut pkg_to_key = HashMap::new();
        if let Ok(raw_map) = serde_json::from_str::<HashMap<String, serde_json::Value>>(EMBEDDED_KEYS_MAP_JSON) {
            for (k, v) in raw_map {
                let low = k.to_lowercase();
                if let Some(idx) = v.as_u64() {
                    let i = idx as usize;
                    // keys_map.json indices are 0-based into EMBEDDED_KEYS_TXT lines (keys_list[i + 1])
                    if i + 1 < embedded_len {
                        pkg_to_key.insert(low, keys_list[i + 1]);
                    }
                } else if let Some(b64) = v.as_str() {
                    if let Some(arr) = parse_aes256_key_line(b64) {
                        pkg_to_key.insert(low, arr);
                    }
                }
            }
        }

        // Also append any user-supplied extra AES keys from `%LOCALAPPDATA%\RL Swapper\Config\keys.txt`
        // (or legacy root `keys.txt` / `<exe_dir>\keys.txt`) so newly dumped community keys work immediately.
        let mut seen: std::collections::HashSet<[u8; 32]> = keys_list.iter().copied().collect();
        let mut external_keys_loaded = 0usize;
        let mut ext_candidates = vec![
            get_config_dir().join("keys.txt"),
            get_swapper_hub_dir().join("keys.txt"),
        ];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                ext_candidates.push(dir.join("keys.txt"));
            }
        }
        for path in ext_candidates {
            if let Ok(txt) = fs::read_to_string(&path) {
                for line in txt.lines() {
                    if let Some(arr) = parse_aes256_key_line(line) {
                        if seen.insert(arr) {
                            keys_list.push(arr);
                            external_keys_loaded += 1;
                        }
                    }
                }
            }
        }

        KeyDatabase {
            keys_list,
            pkg_to_key,
            external_keys_loaded,
        }
    })
}

pub fn lookup_package_key(upk_path: &Path) -> Option<[u8; 32]> {
    let db = get_key_db();
    let file_name = upk_path.file_name()?.to_string_lossy().to_lowercase();
    let no_bak = file_name.strip_suffix(".bak").unwrap_or(&file_name);
    let stem = no_bak
        .strip_suffix(".upk")
        .or_else(|| no_bak.strip_suffix(".udk"))
        .unwrap_or(no_bak);

    let base_no_sf = stem.strip_suffix("_sf").unwrap_or(stem);
    let base_no_t = base_no_sf.strip_suffix("_t").unwrap_or(base_no_sf);
    let base_no_mapimg = base_no_sf.strip_suffix("_mapimage").unwrap_or(base_no_sf);

    for cand in [
        stem.to_string(),
        format!("{}_sf", base_no_sf),
        base_no_sf.to_string(),
        format!("{}_sf", base_no_t),
        base_no_t.to_string(),
        format!("{}_sf", base_no_mapimg),
        base_no_mapimg.to_string(),
    ] {
        if let Some(k) = db.pkg_to_key.get(&cand) {
            return Some(*k);
        }
    }
    None
}


#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use super::package::*;
    #[allow(unused_imports)]
    use super::backup::*;
    #[allow(unused_imports)]
    use super::props_and_paint::*;
    #[allow(unused_imports)]
    use super::swap::*;

    #[test]
    fn lookup_package_key_resolves_upk_sf_bak_and_udk_extensions() {
        assert!(lookup_package_key(Path::new("Body_Octane_SF.upk")).is_some());
        assert!(lookup_package_key(Path::new("Body_Octane_SF.upk.bak")).is_some());
        assert!(lookup_package_key(Path::new("Body_Octane_T_SF.upk")).is_some());
        assert!(lookup_package_key(Path::new("Labs_Underpass_P.udk")).is_some());
    }

    #[test]
    fn parse_aes256_key_line_supports_base64_hex_and_comments() {
        let b64 = BASE64.encode(DEFAULT_KEY);
        assert_eq!(parse_aes256_key_line(&format!("  {} # default key", b64)), Some(DEFAULT_KEY));
        let hex: String = DEFAULT_KEY.iter().map(|b| format!("{:02x}", b)).collect();
        assert_eq!(parse_aes256_key_line(&format!("0x{} // hex key", hex)), Some(DEFAULT_KEY));
        assert_eq!(parse_aes256_key_line(&hex), Some(DEFAULT_KEY));
        assert_eq!(parse_aes256_key_line("# comment only"), None);
        assert_eq!(parse_aes256_key_line("short"), None);
    }

    #[test]
    fn truncated_prefix_and_fstring_min_never_panic() {
        let bad_fstr = i32::MIN.to_le_bytes();
        assert!(read_fstring_at(&bad_fstr, 0).is_none());

        let mut trunc = PACKAGE_FILE_TAG.to_le_bytes().to_vec();
        trunc.extend_from_slice(&[0u8; 80]);
        assert!(parse_upk_prefix(&trunc).is_err());
    }

    #[test]
    fn safe_le_readers_and_decompress_reject_oob_and_negative_sizes() {
        let short = [1u8, 2];
        assert_eq!(read_u32_le(&short, 0), 0);
        assert_eq!(read_i32_le(&short, usize::MAX), 0);
        assert_eq!(read_i64_le(&short, 0), 0);
        assert_eq!(read_f32_le(&short, 1), 0.0);

        let mut bad_chunk = Vec::new();
        bad_chunk.extend_from_slice(&PACKAGE_FILE_TAG.to_le_bytes());
        bad_chunk.extend_from_slice(&(-1i32).to_le_bytes()); // negative block_size
        bad_chunk.extend_from_slice(&16i32.to_le_bytes());
        bad_chunk.extend_from_slice(&128i32.to_le_bytes());
        assert!(decompress_chunk_payload(&bad_chunk).is_err());

        let mut bad_total = Vec::new();
        bad_total.extend_from_slice(&PACKAGE_FILE_TAG.to_le_bytes());
        bad_total.extend_from_slice(&131072i32.to_le_bytes());
        bad_total.extend_from_slice(&16i32.to_le_bytes());
        bad_total.extend_from_slice(&(-64i32).to_le_bytes()); // negative total_uncomp
        assert!(decompress_chunk_payload(&bad_total).is_err());
    }
}
