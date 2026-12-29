//! Encrypted UE3 `Coalesced_*.bin` Localization & In-Game Text Editor.
//!
//! Rocket League encrypts its 32 `.int` localization files (`StatEvents.int`, `TAGame.int`, `UIText.int`, etc.)
//! inside `CookedPCConsole\Coalesced_INT.bin` (and regional variants) using AES-256-ECB, preserving exact
//! ANSI/UTF-16 `FString` encoding plus the 4-byte trailing magic `[0x67, 0x3D, 0xF9, 0x82]`.

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes256;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::upk_engine::{
    commit_swapped_bytes, ensure_rl_closed_for_write, pristine_source_path_or_live, read_i32_le,
    read_u32_le,
};

pub const COALESCED_AES_KEY_B64: &str = "14wySpRClDxtZc6YgYVMQWiZIgzHoUZAk5uWPJMqb68=";
pub const COALESCED_EOF_MAGIC: [u8; 4] = [0x67, 0x3D, 0xF9, 0x82];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescedFString {
    pub text: String,
    pub is_utf16: bool,
}

impl CoalescedFString {
    pub fn with_text(&self, next: String) -> Self {
        let needs_utf16 = self.is_utf16 || !next.is_ascii();
        Self {
            text: next,
            is_utf16: needs_utf16,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CoalescedEntry {
    pub key: CoalescedFString,
    pub value: CoalescedFString,
}

#[derive(Debug, Clone)]
pub struct CoalescedSection {
    pub name: CoalescedFString,
    pub entries: Vec<CoalescedEntry>,
}

#[derive(Debug, Clone)]
pub struct CoalescedFile {
    pub filename: CoalescedFString,
    pub sections: Vec<CoalescedSection>,
}

#[derive(Debug, Clone)]
pub struct CoalescedArchive {
    pub files: Vec<CoalescedFile>,
    pub trailing_magic: [u8; 4],
}

fn coalesced_cipher() -> Result<Aes256, String> {
    let key = BASE64
        .decode(COALESCED_AES_KEY_B64)
        .map_err(|e| format!("Invalid Coalesced AES key: {e}"))?;
    Aes256::new_from_slice(&key).map_err(|e| format!("AES key init error: {e}"))
}

fn read_coal_fstring(buf: &[u8], pos: &mut usize) -> Result<CoalescedFString, String> {
    if *pos + 4 > buf.len() {
        return Err("Truncated Coalesced FString length".into());
    }
    let len = read_i32_le(buf, *pos);
    *pos += 4;
    if len == 0 {
        return Ok(CoalescedFString {
            text: String::new(),
            is_utf16: false,
        });
    }
    if len > 0 {
        let ulen = len as usize;
        if *pos + ulen > buf.len() {
            return Err("Truncated Coalesced ANSI FString".into());
        }
        let slice = &buf[*pos..*pos + ulen];
        *pos += ulen;
        let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
        // Preserve lossless single-byte codepoints if any >127
        let text: String = trimmed.iter().map(|&b| b as char).collect();
        Ok(CoalescedFString {
            text,
            is_utf16: false,
        })
    } else {
        let chars = len.unsigned_abs() as usize;
        let byte_len = chars.checked_mul(2).ok_or("UTF16 FString overflow")?;
        if *pos + byte_len > buf.len() {
            return Err("Truncated Coalesced UTF-16 FString".into());
        }
        let u16s: Vec<u16> = buf[*pos..*pos + byte_len]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        *pos += byte_len;
        let trimmed = u16s.strip_suffix(&[0]).unwrap_or(&u16s);
        Ok(CoalescedFString {
            text: String::from_utf16_lossy(trimmed),
            is_utf16: true,
        })
    }
}

fn write_coal_fstring(out: &mut Vec<u8>, fs_val: &CoalescedFString) {
    if fs_val.text.is_empty() {
        out.extend_from_slice(&0i32.to_le_bytes());
        return;
    }
    if fs_val.is_utf16 || !fs_val.text.chars().all(|c| (c as u32) <= 0xFF) {
        let mut units: Vec<u16> = fs_val.text.encode_utf16().collect();
        units.push(0);
        let len = -(units.len() as i32);
        out.extend_from_slice(&len.to_le_bytes());
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
    } else {
        let bytes: Vec<u8> = fs_val.text.chars().map(|c| c as u8).collect();
        let len = (bytes.len() + 1) as i32;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&bytes);
        out.push(0);
    }
}

fn skip_coal_fstring(buf: &[u8], pos: &mut usize) -> Result<(), String> {
    if *pos + 4 > buf.len() {
        return Err("Truncated Coalesced FString length".into());
    }
    let len = read_i32_le(buf, *pos);
    *pos += 4;
    if len == 0 {
        return Ok(());
    }
    let byte_len = if len > 0 {
        len as usize
    } else {
        len.unsigned_abs()
            .checked_mul(2)
            .ok_or("UTF16 FString overflow")? as usize
    };
    if *pos + byte_len > buf.len() {
        return Err("Truncated Coalesced FString payload".into());
    }
    *pos += byte_len;
    Ok(())
}

/// Fast, low-allocation extractor that decrypts `Coalesced_*.bin` and reads ONLY `Products.*`
/// section labels (`LongLabel` preferred over `Label`), skipping all other `.int` files without
/// allocating strings for them.
pub fn parse_product_labels_from_coalesced_bytes(
    encrypted: &[u8],
) -> Result<HashMap<String, String>, String> {
    if encrypted.is_empty() || encrypted.len() % 16 != 0 {
        return Err(format!(
            "Invalid Coalesced file length {} (must be non-empty 16-byte multiple)",
            encrypted.len()
        ));
    }
    let cipher = coalesced_cipher()?;
    let mut dec = encrypted.to_vec();
    for blk in dec.chunks_exact_mut(16) {
        cipher.decrypt_block(blk.into());
    }

    let mut pos = 0usize;
    if dec.len() < 8 {
        return Err("Decrypted Coalesced archive too small".into());
    }
    let file_count = read_u32_le(&dec, pos) as usize;
    pos += 4;
    if file_count == 0 || file_count > 5000 {
        return Err(format!("Unexpected Coalesced file count {}", file_count));
    }

    let mut labels = HashMap::new();
    for _ in 0..file_count {
        let filename = read_coal_fstring(&dec, &mut pos)?;
        if pos + 4 > dec.len() {
            return Err("Truncated section count".into());
        }
        let sec_count = read_u32_le(&dec, pos) as usize;
        pos += 4;
        let is_products = coalesced_file_stem(&filename.text).eq_ignore_ascii_case("products");

        if !is_products {
            for _ in 0..sec_count {
                skip_coal_fstring(&dec, &mut pos)?;
                if pos + 4 > dec.len() {
                    return Err("Truncated key/value count".into());
                }
                let kv_count = read_u32_le(&dec, pos) as usize;
                pos += 4;
                for _ in 0..kv_count {
                    skip_coal_fstring(&dec, &mut pos)?;
                    skip_coal_fstring(&dec, &mut pos)?;
                }
            }
            continue;
        }

        labels.reserve(sec_count);
        for _ in 0..sec_count {
            let sname = read_coal_fstring(&dec, &mut pos)?;
            if pos + 4 > dec.len() {
                return Err("Truncated key/value count".into());
            }
            let kv_count = read_u32_le(&dec, pos) as usize;
            pos += 4;
            let mut label: Option<String> = None;
            let mut long_label: Option<String> = None;
            for _ in 0..kv_count {
                let key = read_coal_fstring(&dec, &mut pos)?;
                if key.text.eq_ignore_ascii_case("LongLabel") {
                    let val = read_coal_fstring(&dec, &mut pos)?;
                    if !val.text.trim().is_empty() {
                        long_label = Some(val.text);
                    }
                } else if key.text.eq_ignore_ascii_case("Label") {
                    let val = read_coal_fstring(&dec, &mut pos)?;
                    if !val.text.trim().is_empty() {
                        label = Some(val.text);
                    }
                } else {
                    skip_coal_fstring(&dec, &mut pos)?;
                }
            }
            if let Some(best) = long_label.or(label) {
                labels.insert(sname.text.to_ascii_lowercase(), best);
            }
        }
    }

    Ok(labels)
}

/// Loads live Rocket League product display names from `Coalesced_INT.bin` (`Products.int`).
/// Prefers the live file so Rocket League patches/hotfixes take effect immediately, falling back
/// to the pristine backup if the live file cannot be parsed.
pub fn load_live_product_labels(cooked_dir: &Path) -> Result<HashMap<String, String>, String> {
    let live = cooked_dir.join("Coalesced_INT.bin");
    if live.is_file() {
        if let Ok(bytes) = fs::read(&live) {
            if let Ok(map) = parse_product_labels_from_coalesced_bytes(&bytes) {
                return Ok(map);
            }
        }
    }
    let fallback = pristine_source_path_or_live(&live);
    if fallback != live && fallback.is_file() {
        let bytes = fs::read(&fallback)
            .map_err(|e| format!("Failed reading {}: {e}", fallback.display()))?;
        return parse_product_labels_from_coalesced_bytes(&bytes);
    }
    Err("Coalesced_INT.bin not found or unreadable".into())
}

/// Decrypts and parses a `Coalesced_*.bin` archive.
pub fn parse_coalesced_bytes(encrypted: &[u8]) -> Result<CoalescedArchive, String> {
    if encrypted.is_empty() || encrypted.len() % 16 != 0 {
        return Err(format!(
            "Invalid Coalesced file length {} (must be non-empty 16-byte multiple)",
            encrypted.len()
        ));
    }
    let cipher = coalesced_cipher()?;
    let mut dec = encrypted.to_vec();
    for blk in dec.chunks_exact_mut(16) {
        cipher.decrypt_block(blk.into());
    }

    let mut pos = 0usize;
    if dec.len() < 8 {
        return Err("Decrypted Coalesced archive too small".into());
    }
    let file_count = read_u32_le(&dec, pos) as usize;
    pos += 4;
    if file_count == 0 || file_count > 5000 {
        return Err(format!("Unexpected Coalesced file count {}", file_count));
    }

    let mut files = Vec::with_capacity(file_count);
    for _ in 0..file_count {
        let filename = read_coal_fstring(&dec, &mut pos)?;
        if pos + 4 > dec.len() {
            return Err("Truncated section count".into());
        }
        let sec_count = read_u32_le(&dec, pos) as usize;
        pos += 4;
        let mut sections = Vec::with_capacity(sec_count.min(16384));
        for _ in 0..sec_count {
            let sname = read_coal_fstring(&dec, &mut pos)?;
            if pos + 4 > dec.len() {
                return Err("Truncated key/value count".into());
            }
            let kv_count = read_u32_le(&dec, pos) as usize;
            pos += 4;
            let mut entries = Vec::with_capacity(kv_count.min(4096));
            for _ in 0..kv_count {
                let key = read_coal_fstring(&dec, &mut pos)?;
                let value = read_coal_fstring(&dec, &mut pos)?;
                entries.push(CoalescedEntry { key, value });
            }
            sections.push(CoalescedSection { name: sname, entries });
        }
        files.push(CoalescedFile { filename, sections });
    }

    let trailing_magic = if pos + 4 <= dec.len() {
        dec[pos..pos + 4]
            .try_into()
            .unwrap_or(COALESCED_EOF_MAGIC)
    } else {
        COALESCED_EOF_MAGIC
    };

    Ok(CoalescedArchive { files, trailing_magic })
}

/// Serializes, pads to 16 bytes, and AES-256-ECB encrypts a `CoalescedArchive`.
pub fn serialize_coalesced_bytes(arc: &CoalescedArchive) -> Result<Vec<u8>, String> {
    let mut raw = Vec::with_capacity(1_850_000);
    raw.extend_from_slice(&(arc.files.len() as u32).to_le_bytes());
    for f in &arc.files {
        write_coal_fstring(&mut raw, &f.filename);
        raw.extend_from_slice(&(f.sections.len() as u32).to_le_bytes());
        for s in &f.sections {
            write_coal_fstring(&mut raw, &s.name);
            raw.extend_from_slice(&(s.entries.len() as u32).to_le_bytes());
            for kv in &s.entries {
                write_coal_fstring(&mut raw, &kv.key);
                write_coal_fstring(&mut raw, &kv.value);
            }
        }
    }
    raw.extend_from_slice(&arc.trailing_magic);
    while raw.len() % 16 != 0 {
        raw.push(0);
    }

    let cipher = coalesced_cipher()?;
    for blk in raw.chunks_exact_mut(16) {
        cipher.encrypt_block(blk.into());
    }
    Ok(raw)
}

/// Lists available `Coalesced_*.bin` files in `CookedPCConsole` (`Coalesced_INT.bin` sorted first).
pub fn list_coalesced_languages(cooked_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(cooked_dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let nm = e.file_name().to_string_lossy().to_string();
        let low = nm.to_ascii_lowercase();
        if low.starts_with("coalesced_") && low.ends_with(".bin") {
            out.push(nm);
        }
    }
    out.sort_by(|a, b| {
        let a_int = a.eq_ignore_ascii_case("Coalesced_INT.bin");
        let b_int = b.eq_ignore_ascii_case("Coalesced_INT.bin");
        (!a_int, a.to_lowercase()).cmp(&(!b_int, b.to_lowercase()))
    });
    out
}

pub fn load_coalesced_from_cooked(cooked_dir: &Path, filename: &str) -> Result<CoalescedArchive, String> {
    let path = cooked_dir.join(filename);
    if !path.is_file() {
        return Err(format!("Localization archive not found: {}", filename));
    }
    let bytes = fs::read(&path).map_err(|e| format!("Failed reading {}: {e}", filename))?;
    parse_coalesced_bytes(&bytes)
}

/// Loads the pristine vanilla `Coalesced_*.bin` (checking clean `.bak` -> `Pristine Vault` -> live)
/// so text diffs and preset clean-applies always start from an uncontaminated baseline.
pub fn load_pristine_coalesced_from_cooked(cooked_dir: &Path, filename: &str) -> Result<CoalescedArchive, String> {
    let live = cooked_dir.join(filename);
    let src = pristine_source_path_or_live(&live);
    if !src.is_file() {
        return Err(format!("Localization archive not found: {}", filename));
    }
    let bytes = fs::read(&src).map_err(|e| format!("Failed reading {}: {e}", src.display()))?;
    parse_coalesced_bytes(&bytes)
}

/// Validates round-trip encryption, creates a pristine `.bak` + vault backup, and atomically writes `Coalesced_*.bin`.
pub fn save_coalesced_to_cooked(
    cooked_dir: &Path,
    filename: &str,
    arc: &CoalescedArchive,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let path = cooked_dir.join(filename);
    if !path.is_file() {
        return Err(format!("Target localization file not found: {}", filename));
    }
    let encoded = serialize_coalesced_bytes(arc)?;
    parse_coalesced_bytes(&encoded)?; // Verify re-decryption before writing to disk
    commit_swapped_bytes(&path, &encoded).map_err(|e| format!("Failed writing {}: {e}", filename))?;
    Ok(format!("Applied custom in-game text to {}", filename))
}

/// Extracts the localization file stem regardless of locale extension (e.g. `..\\TAGame\\Localization\\FRA\\StatEvents.FRA` -> `"StatEvents"`).
pub fn coalesced_file_stem(filename: &str) -> &str {
    let base = filename.rsplit(['\\', '/']).next().unwrap_or(filename);
    base.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(base)
}

/// Applies a fun built-in text pack (`"clean_minimal"` or `"hype_clips"`) onto `StatEvents.*`.
pub fn apply_text_preset_pack(arc: &mut CoalescedArchive, pack_id: &str) -> usize {
    let replacements: &[(&str, &str)] = match pack_id {
        "clean_minimal" => &[
            ("Events.Goal StatEvent_TA", "GOAL"),
            ("Events.EpicSave StatEvent_TA", "EPIC"),
            ("Events.Save StatEvent_TA", "SAVE"),
            ("Events.Demolish StatEvent_TA", "DEMO"),
            ("Events.Demolition StatEvent_TA", "EXTERM"),
            ("Events.FlipReset StatEvent_TA", "RESET"),
            ("Events.AerialGoal StatEvent_TA", "AERIAL"),
            ("Events.OvertimeGoal StatEvent_TA", "OT GOAL"),
            ("Events.HatTrick StatEvent_TA", "HAT TRICK"),
            ("Events.OwnGoal StatEvent_TA", "OWN GOAL"),
        ],
        "hype_clips" => &[
            ("Events.Goal StatEvent_TA", "CLIPPED!"),
            ("Events.EpicSave StatEvent_TA", "DENIED!"),
            ("Events.Save StatEvent_TA", "NOPE"),
            ("Events.Demolish StatEvent_TA", "DELETED!"),
            ("Events.Demolition StatEvent_TA", "LOBBY WIPED!"),
            ("Events.FlipReset StatEvent_TA", "CLEAN RESET!"),
            ("Events.AerialGoal StatEvent_TA", "PEAKED!"),
            ("Events.OvertimeGoal StatEvent_TA", "CLUTCHED!"),
            ("Events.OwnGoal StatEvent_TA", "UNLUCKY"),
            ("Events.MVP StatEvent_TA", "CARRIED"),
        ],
        _ => return 0,
    };

    let mut changed = 0usize;
    for f in &mut arc.files {
        if !coalesced_file_stem(&f.filename.text).eq_ignore_ascii_case("statevents") {
            continue;
        }
        for s in &mut f.sections {
            if let Some((_, next_val)) = replacements.iter().find(|(sec, _)| s.name.text.eq_ignore_ascii_case(sec)) {
                for kv in &mut s.entries {
                    if kv.key.text == "Label" {
                        kv.value = kv.value.with_text((*next_val).to_string());
                        changed += 1;
                    }
                }
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesced_synthetic_roundtrip_and_utf16_edit() {
        let arc = CoalescedArchive {
            files: vec![CoalescedFile {
                filename: CoalescedFString {
                    text: "..\\..\\TAGame\\Localization\\INT\\StatEvents.int".into(),
                    is_utf16: true,
                },
                sections: vec![CoalescedSection {
                    name: CoalescedFString {
                        text: "Events.Goal StatEvent_TA".into(),
                        is_utf16: true,
                    },
                    entries: vec![CoalescedEntry {
                        key: CoalescedFString { text: "Label".into(), is_utf16: true },
                        value: CoalescedFString { text: "Goal".into(), is_utf16: true },
                    }],
                }],
            }],
            trailing_magic: COALESCED_EOF_MAGIC,
        };
        let mut modified = arc.clone();
        let hits = apply_text_preset_pack(&mut modified, "hype_clips");
        assert_eq!(hits, 1);
        let enc = serialize_coalesced_bytes(&modified).unwrap();
        assert_eq!(enc.len() % 16, 0);
        let dec = parse_coalesced_bytes(&enc).unwrap();
        assert_eq!(dec.trailing_magic, COALESCED_EOF_MAGIC);
        assert_eq!(dec.files[0].sections[0].entries[0].value.text, "CLIPPED!");
    }

    #[test]
    fn live_coalesced_int_roundtrips_bit_exact_when_rl_installed() {
        let Some(inst) = crate::upk_engine::discover_rl_installations().into_iter().next() else {
            return;
        };
        let path = inst.cooked_dir.join("Coalesced_INT.bin");
        if !path.is_file() {
            return;
        }
        let orig = fs::read(&path).unwrap();
        let parsed = parse_coalesced_bytes(&orig).expect("parse Coalesced_INT.bin");
        assert!(parsed.files.len() >= 20);
        let reencoded = serialize_coalesced_bytes(&parsed).expect("serialize Coalesced_INT.bin");
        assert_eq!(reencoded.len(), orig.len(), "Re-encoded Coalesced_INT.bin length mismatch");
        assert_eq!(reencoded, orig, "Coalesced_INT.bin must round-trip bit-for-bit identically");
    }

    #[test]
    fn coalesced_non_english_stem_matches_fra_deu_jpn() {
        assert_eq!(coalesced_file_stem("StatEvents.int"), "StatEvents");
        assert_eq!(coalesced_file_stem("StatEvents.FRA"), "StatEvents");
        assert_eq!(coalesced_file_stem("TAGame\\Localization\\DEU\\TAGame.DEU"), "TAGame");
        assert_eq!(coalesced_file_stem("..\\Localization/JPN/Menus.JPN"), "Menus");

        let mut arc = CoalescedArchive {
            files: vec![CoalescedFile {
                filename: CoalescedFString {
                    text: "TAGame\\Localization\\FRA\\StatEvents.FRA".into(),
                    is_utf16: true,
                },
                sections: vec![CoalescedSection {
                    name: CoalescedFString {
                        text: "Events.Goal StatEvent_TA".into(),
                        is_utf16: true,
                    },
                    entries: vec![CoalescedEntry {
                        key: CoalescedFString {
                            text: "Label".into(),
                            is_utf16: true,
                        },
                        value: CoalescedFString {
                            text: "BUT !".into(),
                            is_utf16: true,
                        },
                    }],
                }],
            }],
            trailing_magic: COALESCED_EOF_MAGIC,
        };
        let hits = apply_text_preset_pack(&mut arc, "hype_clips");
        assert_eq!(hits, 1);
        assert_eq!(arc.files[0].sections[0].entries[0].value.text, "CLIPPED!");
    }

    #[test]
    fn product_labels_extractor_skips_other_files_and_prefers_long_label() {
        let arc = CoalescedArchive {
            files: vec![
                CoalescedFile {
                    filename: CoalescedFString {
                        text: "..\\..\\TAGame\\Localization\\INT\\StatEvents.int".into(),
                        is_utf16: false,
                    },
                    sections: vec![CoalescedSection {
                        name: CoalescedFString {
                            text: "Events.Goal StatEvent_TA".into(),
                            is_utf16: false,
                        },
                        entries: vec![CoalescedEntry {
                            key: CoalescedFString { text: "Label".into(), is_utf16: false },
                            value: CoalescedFString { text: "Goal".into(), is_utf16: false },
                        }],
                    }],
                },
                CoalescedFile {
                    filename: CoalescedFString {
                        text: "..\\..\\TAGame\\Localization\\INT\\Products.int".into(),
                        is_utf16: true,
                    },
                    sections: vec![
                        CoalescedSection {
                            name: CoalescedFString {
                                text: "boost_alphadevreward".into(),
                                is_utf16: false,
                            },
                            entries: vec![CoalescedEntry {
                                key: CoalescedFString { text: "Label".into(), is_utf16: false },
                                value: CoalescedFString { text: "Dev Boost".into(), is_utf16: true },
                            }],
                        },
                        CoalescedSection {
                            name: CoalescedFString {
                                text: "Body_Sourdough".into(),
                                is_utf16: false,
                            },
                            entries: vec![
                                CoalescedEntry {
                                    key: CoalescedFString { text: "Label".into(), is_utf16: false },
                                    value: CoalescedFString { text: "Short".into(), is_utf16: false },
                                },
                                CoalescedEntry {
                                    key: CoalescedFString { text: "LongLabel".into(), is_utf16: false },
                                    value: CoalescedFString { text: "Jäger 619".into(), is_utf16: true },
                                },
                            ],
                        },
                    ],
                },
            ],
            trailing_magic: COALESCED_EOF_MAGIC,
        };
        let enc = serialize_coalesced_bytes(&arc).unwrap();
        let labels = parse_product_labels_from_coalesced_bytes(&enc).unwrap();
        assert_eq!(labels.len(), 2);
        assert_eq!(labels.get("boost_alphadevreward").map(String::as_str), Some("Dev Boost"));
        assert_eq!(labels.get("body_sourdough").map(String::as_str), Some("Jäger 619"));
    }

    #[test]
    fn live_product_labels_resolves_dev_boost_and_gwagon_when_rl_installed() {
        let Some(inst) = crate::upk_engine::discover_rl_installations().into_iter().next() else {
            return;
        };
        if !inst.cooked_dir.join("Coalesced_INT.bin").is_file() {
            return;
        }
        let labels = load_live_product_labels(&inst.cooked_dir).expect("load live Products.int");
        assert!(labels.len() > 5000);
        assert_eq!(labels.get("boost_alphadevreward").map(String::as_str), Some("Dev Boost"));
        assert_eq!(
            labels.get("body_sandtote").map(String::as_str),
            Some("Mercedes-AMG G 63 'G-Wagon'")
        );
    }
}
