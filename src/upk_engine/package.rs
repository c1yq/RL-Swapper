//! UPK header/prefix parsing, zlib chunk codec, Name/Import/Export tables & package rebuilder.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::backup::*;
#[allow(unused_imports)]
use super::props_and_paint::*;
#[allow(unused_imports)]
use super::swap::*;

// ── UPK Prefix & Header Structures ───────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct UpkPrefix {
    pub file_version: u16,
    pub licensee_version: u16,
    pub total_header_size: usize,
    pub folder_name: String,
    pub package_flags: u32,
    pub package_flags_off: usize,
    pub name_count: usize,
    pub name_offset: usize,
    pub export_count: usize,
    pub export_offset: usize,
    pub import_count: usize,
    pub import_offset: usize,
    pub depends_offset: usize,
    pub garbage_size: usize,
    pub compressed_chunks_offset: usize,
    pub ctr_nonce: Option<[u8; 12]>,
    // Summary byte offsets for patching
    pub total_header_size_off: usize,
    pub name_count_off: usize,
    pub name_offset_off: usize,
    pub export_count_off: usize,
    pub export_offset_off: usize,
    pub import_count_off: usize,
    pub import_offset_off: usize,
    pub depends_offset_off: usize,
    pub import_export_guids_offset_off: usize,
    pub thumbnail_table_offset_off: usize,
    pub generations_count: usize,
    pub generations_entries_off: usize,
    pub compression_flags_off: usize,
    pub texture_allocations_off: usize,
    pub compression_meta_off: usize,
}

pub fn parse_upk_prefix(raw: &[u8]) -> Result<UpkPrefix, String> {
    if raw.len() < 64 {
        return Err("UPK file too small".into());
    }
    if read_u32_le(raw, 0) != PACKAGE_FILE_TAG {
        return Err("Invalid UPK package magic tag".into());
    }
    let fv = u16::from_le_bytes([raw[4], raw[5]]);
    let lv = u16::from_le_bytes([raw[6], raw[7]]);
    let total_header_size = read_i32_le(raw, 8).max(0) as usize;
    let (folder_name, mut pos) = read_fstring_at(raw, 12).ok_or("Invalid UPK folder FString")?;
    if pos + 64 > raw.len() {
        return Err("Truncated UPK summary header".into());
    }
    let package_flags_off = pos;
    let package_flags = read_u32_le(raw, pos);
    pos += 4;
    let name_count_off = pos;
    let name_count = read_i32_le(raw, pos).max(0) as usize;
    let name_offset_off = pos + 4;
    let name_offset = read_i32_le(raw, pos + 4).max(0) as usize;
    let export_count_off = pos + 8;
    let export_count = read_i32_le(raw, pos + 8).max(0) as usize;
    let export_offset_off = pos + 12;
    let export_offset = read_i32_le(raw, pos + 12).max(0) as usize;
    let import_count_off = pos + 16;
    let import_count = read_i32_le(raw, pos + 16).max(0) as usize;
    let import_offset_off = pos + 20;
    let import_offset = read_i32_le(raw, pos + 20).max(0) as usize;
    let depends_offset_off = pos + 24;
    let depends_offset = read_i32_le(raw, pos + 24).max(0) as usize;
    pos += 28;

    let import_export_guids_offset_off = pos;
    let thumbnail_table_offset_off = pos + 12;
    // Skip 4 ints + 16-byte GUID
    pos += 32;
    if pos + 4 > raw.len() {
        return Err("Truncated UPK summary at generations".into());
    }
    let generations_count = read_i32_le(raw, pos).max(0) as usize;
    let generations_entries_off = pos + 4;
    let gen_bytes = generations_count.checked_mul(12).ok_or("Invalid UPK generations count")?;
    pos = pos
        .checked_add(4 + gen_bytes)
        .filter(|&p| p + 16 <= raw.len())
        .ok_or("Truncated UPK summary past generations")?;
    // EngineVersion(4), CookerVersion(4), CompressionFlags(4)
    let compression_flags_off = pos + 8;
    pos += 12;
    if pos + 4 > raw.len() {
        return Err("Truncated UPK summary at outerchunks".into());
    }
    let outer_chunks = read_i32_le(raw, pos).max(0) as usize;
    let chunk_bytes = outer_chunks.checked_mul(16).ok_or("Invalid UPK outer chunks count")?;
    pos = pos
        .checked_add(4 + chunk_bytes)
        .filter(|&p| p + 4 <= raw.len())
        .ok_or("Truncated UPK summary past outerchunks")?;
    // PackageSource + AdditionalPackagesToCook
    pos += 4;
    if let Some((_, next_p)) = read_fstring_array_skip(raw, pos) {
        pos = next_p;
    }
    // TextureAllocations skip: each FTextureType has 5 i32s (20 bytes) + TArray<i32>
    let texture_allocations_off = pos;
    if pos + 4 <= raw.len() {
        let ta_raw = read_i32_le(raw, pos);
        if (0..=16384).contains(&ta_raw) {
            let ta_count = ta_raw as usize;
            let mut tpos = pos + 4;
            let mut ok = true;
            for _ in 0..ta_count {
                if tpos.checked_add(24).map_or(true, |e| e > raw.len() || e > name_offset) {
                    ok = false;
                    break;
                }
                let exp_raw = read_i32_le(raw, tpos + 20);
                if exp_raw < 0 {
                    ok = false;
                    break;
                }
                let Some(step) = (exp_raw as usize).checked_mul(4).and_then(|b| b.checked_add(24)) else {
                    ok = false;
                    break;
                };
                let Some(next_tpos) = tpos.checked_add(step) else {
                    ok = false;
                    break;
                };
                if next_tpos > raw.len() || next_tpos > name_offset {
                    ok = false;
                    break;
                }
                tpos = next_tpos;
            }
            if ok && tpos <= name_offset {
                pos = tpos;
            }
        }
    }

    let compression_meta_off = pos;
    let mut garbage_size = 0usize;
    let mut compressed_chunks_offset = 0usize;
    let mut ctr_nonce = None;
    if lv >= 22 && pos + 12 <= name_offset && name_offset <= raw.len() {
        let g = read_i32_le(raw, pos);
        let c = read_i32_le(raw, pos + 4);
        if g >= 0 && c >= 0 {
            garbage_size = g as usize;
            compressed_chunks_offset = c as usize;
        }
        if (package_flags & 0x800) != 0 && pos + 24 <= name_offset {
            let mut n = [0u8; 12];
            n.copy_from_slice(&raw[pos + 12..pos + 24]);
            ctr_nonce = Some(n);
        }
    }

    Ok(UpkPrefix {
        file_version: fv,
        licensee_version: lv,
        total_header_size,
        folder_name,
        package_flags,
        package_flags_off,
        name_count,
        name_offset,
        export_count,
        export_offset,
        import_count,
        import_offset,
        depends_offset,
        garbage_size,
        compressed_chunks_offset,
        ctr_nonce,
        total_header_size_off: 8,
        name_count_off,
        name_offset_off,
        export_count_off,
        export_offset_off,
        import_count_off,
        import_offset_off,
        depends_offset_off,
        import_export_guids_offset_off,
        thumbnail_table_offset_off,
        generations_count,
        generations_entries_off,
        compression_flags_off,
        texture_allocations_off,
        compression_meta_off,
    })
}

pub(super) fn read_fstring_array_skip(raw: &[u8], offset: usize) -> Option<(usize, usize)> {
    if offset + 4 > raw.len() {
        return None;
    }
    let cnt = read_i32_le(raw, offset);
    if cnt < 0 || cnt > 512 {
        return None;
    }
    let mut pos = offset + 4;
    for _ in 0..cnt {
        let (_, next) = read_fstring_at(raw, pos)?;
        pos = next;
    }
    Some((cnt as usize, pos))
}

/// Validates whether `plain` decrypted header bytes are valid for `pfx`.
pub fn is_valid_decrypted_header(plain: &[u8], pfx: &UpkPrefix) -> bool {
    let c_off = pfx.compressed_chunks_offset;
    if c_off + 8 <= plain.len() && c_off > 0 {
        let num_c = read_i32_le(plain, c_off);
        let u0 = read_i32_le(plain, c_off + 4) as usize;
        return (1..=512).contains(&num_c) && u0 == pfx.depends_offset;
    }
    if let Some((first_name, next_pos)) = read_fstring_at(plain, 0) {
        if !first_name.is_empty()
            && first_name.len() <= 128
            && next_pos > 4
            && plain[next_pos - 1] == 0
            && first_name.chars().all(|c| c.is_ascii_graphic() || c == ' ')
        {
            return true;
        }
    }
    false
}

/// Decrypts the encrypted header table of a UPK and returns `(decrypted_header_bytes, key, is_ctr)`.
pub fn decrypt_upk_header(upk_path: &Path, raw: &[u8], pfx: &UpkPrefix) -> Result<(Vec<u8>, [u8; 32], bool), String> {
    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_aligned = (enc_size + 15) & !15;
    if pfx.name_offset + enc_aligned > raw.len() || enc_size == 0 {
        return Err("Invalid encrypted header bounds".into());
    }
    let enc_block = &raw[pfx.name_offset..pfx.name_offset + enc_aligned];

    // 1. Try exact lookup key first
    if let Some(k) = lookup_package_key(upk_path) {
        if let Some(nonce) = pfx.ctr_nonce {
            let ctr = aes_ctr_crypt(&k, &nonce, enc_block);
            if is_valid_decrypted_header(&ctr, pfx) {
                return Ok((ctr, k, true));
            }
        }
        let ecb = aes_ecb_decrypt(&k, enc_block);
        if is_valid_decrypted_header(&ecb, pfx) {
            return Ok((ecb, k, false));
        }
    }

    // 2. Parallel probe across all keys using minimal block probing before full decrypt
    let db = get_key_db();
    let c_off = pfx.compressed_chunks_offset;
    let has_c_probe = c_off > 0 && c_off + 8 <= enc_block.len();
    let probe_matches = |k: &[u8; 32]| -> bool {
        if has_c_probe {
            let blk_start = c_off & !15;
            let blk_end = ((c_off + 8 + 15) & !15).min(enc_block.len());
            if blk_start < blk_end {
                let mut probe = enc_block[blk_start..blk_end].to_vec();
                if let Some(nonce) = pfx.ctr_nonce {
                    let mut iv = [0u8; 16];
                    let nlen = nonce.len().min(12);
                    iv[..nlen].copy_from_slice(&nonce[..nlen]);
                    let mut cipher = Aes256Ctr::new(k.into(), &iv.into());
                    cipher.seek(blk_start as u64);
                    cipher.apply_keystream(&mut probe);
                } else if let Ok(cipher) = Aes256::new_from_slice(k) {
                    for ch in probe.chunks_exact_mut(16) {
                        cipher.decrypt_block(aes::Block::from_mut_slice(ch));
                    }
                }
                let rel = c_off - blk_start;
                if rel + 8 <= probe.len() {
                    let num_c = read_i32_le(&probe, rel);
                    let u0 = read_i32_le(&probe, rel + 4) as usize;
                    return (1..=512).contains(&num_c) && u0 == pfx.depends_offset;
                }
            }
        }
        let head_len = enc_block.len().min(256);
        let head = if let Some(nonce) = pfx.ctr_nonce {
            aes_ctr_crypt(k, &nonce, &enc_block[..head_len])
        } else {
            aes_ecb_decrypt(k, &enc_block[..head_len])
        };
        is_valid_decrypted_header(&head, pfx)
    };

    let found = db.keys_list.par_iter().find_map_first(|k| {
        if !probe_matches(k) {
            return None;
        }
        if let Some(nonce) = pfx.ctr_nonce {
            let ctr = aes_ctr_crypt(k, &nonce, enc_block);
            if is_valid_decrypted_header(&ctr, pfx) {
                return Some((ctr, *k, true));
            }
        } else {
            let ecb = aes_ecb_decrypt(k, enc_block);
            if is_valid_decrypted_header(&ecb, pfx) {
                return Some((ecb, *k, false));
            }
        }
        None
    });

    found.ok_or_else(|| format!("Could not find AES key for {}", upk_path.display()))
}

// ── Zlib Chunk Decompression & Compression ───────────────────────────────────

#[derive(Debug, Clone)]
pub struct CompressedChunkEntry {
    pub uncompressed_offset: usize,
    pub uncompressed_size: usize,
    pub compressed_offset: usize,
    pub compressed_size: usize,
    pub chunk_nonce: Option<[u8; 12]>,
}

pub fn parse_chunk_table(plain_hdr: &[u8], pfx: &UpkPrefix, is_ctr: bool) -> Vec<CompressedChunkEntry> {
    let mut out = Vec::new();
    let c_off = pfx.compressed_chunks_offset;
    if c_off + 4 > plain_hdr.len() {
        return out;
    }
    let count = read_i32_le(plain_hdr, c_off);
    if count <= 0 || count > 512 {
        return out;
    }
    let has_nonce = pfx.licensee_version >= 33 || is_ctr;
    let stride = if has_nonce { 36 } else { 24 };
    for i in 0..(count as usize) {
        let off = c_off + 4 + i * stride;
        if off + stride > plain_hdr.len() {
            break;
        }
        let u_off = read_i64_le(plain_hdr, off).max(0) as usize;
        let u_sz = read_i32_le(plain_hdr, off + 8).max(0) as usize;
        let c_off_val = read_i64_le(plain_hdr, off + 12).max(0) as usize;
        let c_sz = read_i32_le(plain_hdr, off + 20).max(0) as usize;
        if u_sz > 256 * 1024 * 1024 || u_off > 512 * 1024 * 1024 {
            break;
        }
        let nonce = if has_nonce {
            let mut n = [0u8; 12];
            n.copy_from_slice(&plain_hdr[off + 24..off + 36]);
            Some(n)
        } else {
            None
        };
        out.push(CompressedChunkEntry {
            uncompressed_offset: u_off,
            uncompressed_size: u_sz,
            compressed_offset: c_off_val,
            compressed_size: c_sz,
            chunk_nonce: nonce,
        });
    }
    out
}

pub fn serialize_chunk_table(chunks: &[CompressedChunkEntry], has_nonce: bool) -> Vec<u8> {
    let stride = if has_nonce { 36 } else { 24 };
    let mut buf = vec![0u8; 4 + chunks.len() * stride];
    write_i32_le(&mut buf, 0, chunks.len() as i32);
    for (i, ch) in chunks.iter().enumerate() {
        let off = 4 + i * stride;
        write_i64_le(&mut buf, off, ch.uncompressed_offset as i64);
        write_i32_le(&mut buf, off + 8, ch.uncompressed_size as i32);
        write_i64_le(&mut buf, off + 12, ch.compressed_offset as i64);
        write_i32_le(&mut buf, off + 20, ch.compressed_size as i32);
        if has_nonce {
            if let Some(n) = ch.chunk_nonce {
                buf[off + 24..off + 36].copy_from_slice(&n);
            }
        }
    }
    buf
}

pub fn decompress_chunk_payload(payload: &[u8]) -> Result<Vec<u8>, String> {
    if payload.len() < 16 {
        return Err("Chunk payload too short".into());
    }
    let magic = read_u32_le(payload, 0);
    let block_size_i = read_i32_le(payload, 4);
    let total_uncomp_i = read_i32_le(payload, 12);
    if magic != PACKAGE_FILE_TAG
        || block_size_i <= 0
        || total_uncomp_i <= 0
        || total_uncomp_i > 256 * 1024 * 1024
    {
        return Err("Invalid chunk payload header".into());
    }
    let block_size = block_size_i as usize;
    let total_uncomp = total_uncomp_i as usize;
    let num_blocks = total_uncomp.div_ceil(block_size);
    let hdr_bytes = num_blocks
        .checked_mul(8)
        .and_then(|n| n.checked_add(16))
        .ok_or_else(|| "Chunk block header overflow".to_string())?;
    if hdr_bytes > payload.len() {
        return Err("Truncated chunk block header".into());
    }
    let mut hdr_off = 16usize;
    let mut blocks = Vec::with_capacity(num_blocks);
    for _ in 0..num_blocks {
        let b_comp_i = read_i32_le(payload, hdr_off);
        let b_uncomp_i = read_i32_le(payload, hdr_off + 4);
        if b_comp_i <= 0 || b_uncomp_i < 0 {
            return Err("Invalid chunk block size".into());
        }
        blocks.push((b_comp_i as usize, b_uncomp_i as usize));
        hdr_off += 8;
    }
    let mut data_off = hdr_off;
    let mut out = Vec::with_capacity(total_uncomp);
    for (b_comp, _b_uncomp) in blocks {
        let Some(end) = data_off.checked_add(b_comp) else {
            return Err("Chunk block offset overflow".into());
        };
        if end > payload.len() {
            return Err("Truncated zlib block slice".into());
        }
        let mut decoder = ZlibDecoder::new(&payload[data_off..end]);
        decoder
            .read_to_end(&mut out)
            .map_err(|e| format!("Zlib decompress error: {e}"))?;
        data_off = end;
    }
    Ok(out)
}

pub fn compress_chunk_payload(uncompressed: &[u8]) -> Vec<u8> {
    let block_size = 131072usize;
    let total_uncomp = uncompressed.len();
    let num_blocks = (total_uncomp + block_size - 1) / block_size.max(1);
    let comp_blocks: Vec<(Vec<u8>, usize)> = if total_uncomp > block_size {
        use rayon::prelude::*;
        uncompressed
            .par_chunks(block_size)
            .map(|slice| {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(slice).unwrap();
                (encoder.finish().unwrap(), slice.len())
            })
            .collect()
    } else {
        uncompressed
            .chunks(block_size)
            .map(|slice| {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                encoder.write_all(slice).unwrap();
                (encoder.finish().unwrap(), slice.len())
            })
            .collect()
    };

    let total_comp: usize = comp_blocks.iter().map(|(c, _)| c.len()).sum();
    let mut out = vec![0u8; 16 + num_blocks * 8 + total_comp];
    write_u32_le(&mut out, 0, PACKAGE_FILE_TAG);
    write_i32_le(&mut out, 4, block_size as i32);
    write_i32_le(&mut out, 8, total_comp as i32);
    write_i32_le(&mut out, 12, total_uncomp as i32);

    let mut hdr_off = 16usize;
    let mut data_off = 16 + num_blocks * 8;
    for (c, u_len) in comp_blocks {
        write_i32_le(&mut out, hdr_off, c.len() as i32);
        write_i32_le(&mut out, hdr_off + 4, u_len as i32);
        hdr_off += 8;
        out[data_off..data_off + c.len()].copy_from_slice(&c);
        data_off += c.len();
    }
    out
}

/// Decompresses all chunks in a UPK (fast path for thumbnail & map image extraction).
pub fn decompress_all_upk_chunks(upk_path: &Path) -> Result<Vec<Vec<u8>>, String> {
    let raw = fs::read(upk_path).map_err(|e| e.to_string())?;
    let pfx = parse_upk_prefix(&raw)?;
    if let Ok((plain_hdr, key, is_ctr)) = decrypt_upk_header(upk_path, &raw, &pfx) {
        let chunks = parse_chunk_table(&plain_hdr, &pfx, is_ctr);
        if !chunks.is_empty() {
            let mut out = Vec::with_capacity(chunks.len());
            for ch in chunks {
                if ch.compressed_offset + ch.compressed_size <= raw.len() {
                    let slice = &raw[ch.compressed_offset..ch.compressed_offset + ch.compressed_size];
                    let payload = if is_ctr {
                        let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                        aes_ctr_crypt(&key, &nonce, slice)
                    } else {
                        slice.to_vec()
                    };
                    if let Ok(uncomp) = decompress_chunk_payload(&payload) {
                        out.push(uncomp);
                    }
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }

    // Fallback scan for unencrypted zlib chunk headers
    let mut out = Vec::new();
    let mut idx = 4usize.max(pfx.total_header_size);
    let magic_bytes = PACKAGE_FILE_TAG.to_le_bytes();
    while idx + 16 <= raw.len() {
        if let Some(rel) = raw[idx..].windows(4).position(|w| w == magic_bytes) {
            let pos = idx + rel;
            if pos + 16 <= raw.len() {
                let bsz = read_i32_le(&raw, pos + 4);
                let c_comp = read_i32_le(&raw, pos + 8);
                let c_uncomp = read_i32_le(&raw, pos + 12);
                if bsz == 131072 && c_comp > 0 && c_uncomp > 0 {
                    let n_blocks = ((c_uncomp as usize) + 131071) / 131072;
                    let full_len = 16 + n_blocks * 8 + (c_comp as usize);
                    if pos + full_len <= raw.len() {
                        if let Ok(uncomp) = decompress_chunk_payload(&raw[pos..pos + full_len]) {
                            out.push(uncomp);
                            idx = pos + full_len;
                            continue;
                        }
                    }
                }
            }
            idx = pos + 4;
        } else {
            break;
        }
    }
    if out.is_empty() {
        Err(format!("No valid chunks found in {}", upk_path.display()))
    } else {
        Ok(out)
    }
}

// ── Unpacked UPK Representation (Names, Imports, Exports) ────────────────────

#[derive(Debug, Clone)]
pub struct NameEntry {
    pub name: String,
    pub flags: u64,
    pub raw_offset: usize,
    pub raw_size: usize,
}

#[derive(Debug, Clone)]
pub struct ImportEntry {
    pub index: i32, // 1-based positive index (referred as -index in object refs)
    pub class_package: i32,
    pub class_name: i32,
    pub outer_index: i32,
    pub object_name: i32,
    pub object_name_num: i32,
    pub raw_offset: usize,
}

#[derive(Debug, Clone)]
pub struct ExportEntry {
    pub index: usize, // 1-based
    pub class_index: i32,
    pub super_index: i32,
    pub outer_index: i32,
    pub object_name: i32,
    pub object_name_num: i32,
    pub archetype_index: i32,
    pub object_flags: u64,
    pub serial_size: usize,
    pub serial_offset: usize,
    pub raw_offset: usize,
    pub raw_size: usize,
}

#[derive(Debug, Clone)]
pub struct UnpackedUpk {
    pub pfx: UpkPrefix,
    pub key: [u8; 32],
    pub is_ctr: bool,
    pub chunks: Vec<CompressedChunkEntry>,
    pub names: Vec<NameEntry>,
    pub imports: Vec<ImportEntry>,
    pub exports: Vec<ExportEntry>,
    pub file_bytes: Vec<u8>,
}

impl UnpackedUpk {
    pub fn resolve_name(&self, name_idx: i32) -> &str {
        if name_idx >= 0 && (name_idx as usize) < self.names.len() {
            &self.names[name_idx as usize].name
        } else {
            ""
        }
    }

    pub fn resolve_name_with_num(&self, name_idx: i32, num: i32) -> String {
        let base = self.resolve_name(name_idx);
        if num > 0 {
            format!("{}_{}", base, num - 1)
        } else {
            base.to_string()
        }
    }

    pub fn export_class_name(&self, exp: &ExportEntry) -> &str {
        if exp.class_index < 0 {
            let imp_idx = (-exp.class_index - 1) as usize;
            if imp_idx < self.imports.len() {
                return self.resolve_name(self.imports[imp_idx].object_name);
            }
        } else if exp.class_index > 0 {
            let e_idx = (exp.class_index - 1) as usize;
            if e_idx < self.exports.len() {
                return self.resolve_name(self.exports[e_idx].object_name);
            }
        }
        "Class"
    }

    pub fn full_export_path(&self, exp_index_1based: usize) -> String {
        let mut parts = Vec::new();
        let mut cur = exp_index_1based as i32;
        let mut depth = 0;
        while cur > 0 && (cur as usize) <= self.exports.len() && depth < 16 {
            let e = &self.exports[(cur - 1) as usize];
            parts.push(self.resolve_name_with_num(e.object_name, e.object_name_num));
            cur = e.outer_index;
            depth += 1;
        }
        parts.reverse();
        parts.join(".")
    }

    pub fn find_name_index(&self, target: &str) -> Option<i32> {
        let low = target.to_lowercase();
        self.names
            .iter()
            .position(|n| n.name.to_lowercase() == low)
            .map(|i| i as i32)
    }
}

pub fn unpack_upk_from_disk(upk_path: &Path) -> Result<(UnpackedUpk, Vec<u8>), String> {
    let orig_raw = fs::read(upk_path).map_err(|e| e.to_string())?;
    unpack_upk_from_raw(orig_raw, upk_path)
}

pub fn unpack_upk_from_raw(orig_raw: Vec<u8>, upk_path: &Path) -> Result<(UnpackedUpk, Vec<u8>), String> {
    let pfx = parse_upk_prefix(&orig_raw)?;
    let (plain_hdr, key, is_ctr) = decrypt_upk_header(upk_path, &orig_raw, &pfx)?;
    let chunks = parse_chunk_table(&plain_hdr, &pfx, is_ctr);
    if chunks.is_empty() {
        return Err(format!("No compressed chunks found in {}", upk_path.display()));
    }

    if pfx.name_offset > orig_raw.len() {
        return Err(format!("Corrupt UPK name_offset in {}", upk_path.display()));
    }
    let total_uncomp_end = chunks
        .iter()
        .filter_map(|c| c.uncompressed_offset.checked_add(c.uncompressed_size))
        .max()
        .unwrap_or(pfx.depends_offset)
        .max(pfx.depends_offset)
        .max(pfx.name_offset);

    let mut file_bytes = vec![0u8; total_uncomp_end];
    file_bytes[..pfx.name_offset].copy_from_slice(&orig_raw[..pfx.name_offset]);
    let hdr_copy_end = pfx.depends_offset.min(pfx.name_offset.saturating_add(plain_hdr.len())).min(file_bytes.len());
    let hdr_slice_len = hdr_copy_end.saturating_sub(pfx.name_offset);
    if hdr_slice_len > 0 && hdr_slice_len <= plain_hdr.len() {
        file_bytes[pfx.name_offset..pfx.name_offset + hdr_slice_len]
            .copy_from_slice(&plain_hdr[..hdr_slice_len]);
    }

    // Decompress chunks in parallel with rayon!
    let decompressed_slices: Result<Vec<(usize, Vec<u8>)>, String> = chunks
        .par_iter()
        .map(|ch| {
            if ch.compressed_offset + ch.compressed_size > orig_raw.len() {
                return Err("Chunk offset out of bounds".to_string());
            }
            let raw_slice = &orig_raw[ch.compressed_offset..ch.compressed_offset + ch.compressed_size];
            let payload = if is_ctr {
                let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                aes_ctr_crypt(&key, &nonce, raw_slice)
            } else {
                raw_slice.to_vec()
            };
            let uncomp = decompress_chunk_payload(&payload)?;
            Ok((ch.uncompressed_offset, uncomp))
        })
        .collect();

    for (u_off, uncomp) in decompressed_slices? {
        let end = (u_off + uncomp.len()).min(file_bytes.len());
        file_bytes[u_off..end].copy_from_slice(&uncomp[..end - u_off]);
    }

    // Parse NameTable
    let mut names = Vec::with_capacity(pfx.name_count.min(file_bytes.len() / 12));
    let mut npos = pfx.name_offset;
    for _ in 0..pfx.name_count {
        let start = npos;
        let (s, next_p) = read_fstring_at(&file_bytes, npos).ok_or("Failed reading NameEntry")?;
        if next_p + 8 > file_bytes.len() {
            return Err("Truncated NameEntry flags".into());
        }
        let flags = read_i64_le(&file_bytes, next_p) as u64;
        npos = next_p + 8;
        names.push(NameEntry {
            name: s,
            flags,
            raw_offset: start,
            raw_size: npos - start,
        });
    }

    // Parse ImportTable
    let mut imports = Vec::with_capacity(pfx.import_count.min(file_bytes.len() / 28));
    let mut ipos = pfx.import_offset;
    for i in 0..pfx.import_count {
        if ipos.checked_add(28).map_or(true, |end| end > file_bytes.len()) {
            return Err("Truncated UPK ImportTable".into());
        }
        imports.push(ImportEntry {
            index: (i + 1) as i32,
            class_package: read_i32_le(&file_bytes, ipos),
            class_name: read_i32_le(&file_bytes, ipos + 8),
            outer_index: read_i32_le(&file_bytes, ipos + 16),
            object_name: read_i32_le(&file_bytes, ipos + 20),
            object_name_num: read_i32_le(&file_bytes, ipos + 24),
            raw_offset: ipos,
        });
        ipos += 28;
    }

    // Parse ExportTable
    let mut exports = Vec::with_capacity(pfx.export_count.min(file_bytes.len() / 68));
    let mut epos = pfx.export_offset;
    for i in 0..pfx.export_count {
        if epos.checked_add(68).map_or(true, |end| end > file_bytes.len()) {
            return Err("Truncated UPK ExportTable".into());
        }
        let cls_i = read_i32_le(&file_bytes, epos);
        let sup_i = read_i32_le(&file_bytes, epos + 4);
        let out_i = read_i32_le(&file_bytes, epos + 8);
        let obj_nm = read_i32_le(&file_bytes, epos + 12);
        let obj_num = read_i32_le(&file_bytes, epos + 16);
        let arch_i = read_i32_le(&file_bytes, epos + 20);
        let flags = read_i64_le(&file_bytes, epos + 24) as u64;
        let ser_sz = read_i32_le(&file_bytes, epos + 32).max(0) as usize;
        let ser_off = read_i64_le(&file_bytes, epos + 36).max(0) as usize;
        let net_cnt = read_i32_le(&file_bytes, epos + 48).max(0) as usize;
        if net_cnt > 4096 {
            return Err("Invalid net object count in UPK ExportTable".into());
        }
        let entry_sz = 52 + net_cnt * 4 + 20;
        if epos.checked_add(entry_sz).map_or(true, |end| end > file_bytes.len()) {
            return Err("Truncated UPK ExportTable entry".into());
        }
        exports.push(ExportEntry {
            index: i + 1,
            class_index: cls_i,
            super_index: sup_i,
            outer_index: out_i,
            object_name: obj_nm,
            object_name_num: obj_num,
            archetype_index: arch_i,
            object_flags: flags,
            serial_size: ser_sz,
            serial_offset: ser_off,
            raw_offset: epos,
            raw_size: entry_sz,
        });
        epos += entry_sz;
    }

    Ok((
        UnpackedUpk {
            pfx,
            key,
            is_ctr,
            chunks,
            names,
            imports,
            exports,
            file_bytes,
        },
        orig_raw,
    ))
}

/// High-speed selective chunk rebuilder returning the built `.upk` bytes in memory.
pub fn rebuild_upk_selective_chunks_to_vec(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    modified_file_bytes: &[u8],
    output_key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    if orig_unpacked.chunks.is_empty() {
        return Err("Cannot rebuild UPK with empty chunk table".into());
    }
    let pfx = &orig_unpacked.pfx;
    let is_ctr = orig_unpacked.is_ctr;
    let donor_key = &orig_unpacked.key;

    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_aligned = (enc_size + 15) & !15;
    let enc_end = pfx
        .name_offset
        .checked_add(enc_aligned)
        .ok_or_else(|| "Header size overflow".to_string())?;
    if enc_end > orig_raw.len() || pfx.name_offset > modified_file_bytes.len() {
        return Err("Corrupt UPK header bounds in selective rebuild".into());
    }
    let enc_block = &orig_raw[pfx.name_offset..enc_end];

    let mut plain_hdr = if is_ctr {
        let nonce = pfx.ctr_nonce.unwrap_or([0u8; 12]);
        aes_ctr_crypt(donor_key, &nonce, enc_block)
    } else {
        aes_ecb_decrypt(donor_key, enc_block)
    };

    // Copy any header table edits (e.g. ExportTable rewiring) from modified_file_bytes into plain_hdr
    let table_len = pfx.depends_offset.saturating_sub(pfx.name_offset).min(plain_hdr.len());
    plain_hdr[..table_len].copy_from_slice(&modified_file_bytes[pfx.name_offset..pfx.name_offset + table_len]);
    if modified_file_bytes.len() != orig_unpacked.file_bytes.len() {
        return Err("Selective UPK rebuild requires unchanged uncompressed length".into());
    }

    // Process chunks in parallel using rayon!
    let payloads_and_sizes: Vec<(Vec<u8>, usize, Option<[u8; 12]>)> = orig_unpacked
        .chunks
        .par_iter()
        .map(|ch| {
            let start = ch.uncompressed_offset;
            let end = (start + ch.uncompressed_size).min(modified_file_bytes.len());
            let orig_slice = &orig_unpacked.file_bytes[start..end];
            let mod_slice = &modified_file_bytes[start..end];

            if orig_slice == mod_slice && modified_file_bytes.len() == orig_unpacked.file_bytes.len() {
                let raw_chunk = &orig_raw[ch.compressed_offset..ch.compressed_offset + ch.compressed_size];
                let payload = if is_ctr && output_key != donor_key {
                    let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                    let dec = aes_ctr_crypt(donor_key, &nonce, raw_chunk);
                    aes_ctr_crypt(output_key, &nonce, &dec)
                } else {
                    raw_chunk.to_vec()
                };
                (payload, end - start, ch.chunk_nonce)
            } else {
                let comp = compress_chunk_payload(mod_slice);
                let payload = if is_ctr {
                    let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                    aes_ctr_crypt(output_key, &nonce, &comp)
                } else {
                    comp
                };
                (payload, end - start, ch.chunk_nonce)
            }
        })
        .collect();

    let mut rebuilt_chunks = Vec::with_capacity(orig_unpacked.chunks.len());
    let mut cur_comp_off = orig_unpacked.chunks[0].compressed_offset;
    for (i, (payload, u_sz, nonce)) in payloads_and_sizes.iter().enumerate() {
        rebuilt_chunks.push(CompressedChunkEntry {
            uncompressed_offset: orig_unpacked.chunks[i].uncompressed_offset,
            uncompressed_size: *u_sz,
            compressed_offset: cur_comp_off,
            compressed_size: payload.len(),
            chunk_nonce: *nonce,
        });
        cur_comp_off += payload.len();
    }

    let has_nonce = pfx.licensee_version >= 33 || is_ctr;
    let chunk_table_bytes = serialize_chunk_table(&rebuilt_chunks, has_nonce);
    let c_off = pfx.compressed_chunks_offset;
    if c_off.checked_add(chunk_table_bytes.len()).map_or(true, |e| e > plain_hdr.len()) {
        return Err("CompressedChunks table exceeds decrypted UPK header bounds".into());
    }
    plain_hdr[c_off..c_off + chunk_table_bytes.len()].copy_from_slice(&chunk_table_bytes);

    let new_enc_hdr = if is_ctr {
        let nonce = pfx.ctr_nonce.unwrap_or([0u8; 12]);
        aes_ctr_crypt(output_key, &nonce, &plain_hdr)
    } else {
        aes_ecb_encrypt(output_key, &plain_hdr[..enc_aligned])
    };

    let gap_start = pfx.name_offset + enc_aligned;
    let gap_end = orig_unpacked.chunks[0].compressed_offset.min(orig_raw.len());
    let gap_slice = if gap_start < gap_end {
        &orig_raw[gap_start..gap_end]
    } else {
        &[]
    };
    let total_out_len = pfx.name_offset + enc_aligned + gap_slice.len() + payloads_and_sizes.iter().map(|(p, _, _)| p.len()).sum::<usize>();
    let mut out_buf = Vec::with_capacity(total_out_len);
    out_buf.extend_from_slice(&orig_raw[..pfx.name_offset]);
    out_buf.extend_from_slice(&new_enc_hdr[..enc_aligned]);
    out_buf.extend_from_slice(gap_slice);
    for (p, _, _) in payloads_and_sizes {
        out_buf.extend_from_slice(&p);
    }
    Ok(out_buf)
}

/// High-speed selective chunk rebuilder:
/// Only recompresses chunks whose uncompressed slice actually changed, reusing unmodified compressed chunks verbatim!
pub fn rebuild_upk_selective_chunks(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    modified_file_bytes: &[u8],
    output_key: &[u8; 32],
    output_path: &Path,
) -> Result<(), String> {
    let out_buf = rebuild_upk_selective_chunks_to_vec(orig_raw, orig_unpacked, modified_file_bytes, output_key)?;
    super::backup::atomic_write_bytes(output_path, &out_buf)
}

pub(super) fn resolve_name_with_extra<'a>(upk: &'a UnpackedUpk, added_names: &'a [String], name_idx: i32) -> &'a str {
    if name_idx < 0 {
        return "";
    }
    let idx = name_idx as usize;
    if idx < upk.names.len() {
        &upk.names[idx].name
    } else if let Some(s) = added_names.get(idx - upk.names.len()) {
        s.as_str()
    } else {
        ""
    }
}

pub fn parse_property_stream_with_extra(
    upk: &UnpackedUpk,
    added_names: &[String],
    raw: &[u8],
    start_pos: usize,
) -> (usize, Vec<ParsedProperty>, bool) {
    let mut props = Vec::new();
    let mut pos = start_pos;
    for _ in 0..256 {
        if pos + 8 > raw.len() {
            return (pos, props, false);
        }
        let name_idx = read_i32_le(raw, pos);
        let name_num = read_i32_le(raw, pos + 4);
        let name = resolve_name_with_extra(upk, added_names, name_idx);
        if name.is_empty() || name_num < 0 || name_num > 2048 {
            return (pos, props, false);
        }
        if name == "None" {
            return (pos + 8, props, true);
        }
        if pos + 24 > raw.len() {
            return (pos, props, false);
        }
        let type_idx = read_i32_le(raw, pos + 8);
        let type_num = read_i32_le(raw, pos + 12);
        let prop_size = read_i32_le(raw, pos + 16);
        let arr_idx = read_i32_le(raw, pos + 20);
        let tag_type = resolve_name_with_extra(upk, added_names, type_idx);
        if type_num != 0 || prop_size < 0 || arr_idx < 0 || arr_idx > 1024 {
            return (pos, props, false);
        }
        let sz = prop_size as usize;
        let mut hdr_end = pos + 24;
        let mut struct_name = String::new();

        match tag_type {
            "StructProperty" => {
                if hdr_end + 8 > raw.len() {
                    return (pos, props, false);
                }
                let sn_idx = read_i32_le(raw, hdr_end);
                struct_name = resolve_name_with_extra(upk, added_names, sn_idx).to_string();
                hdr_end += 8;
            }
            "BoolProperty" => {
                if hdr_end + 1 > raw.len() {
                    return (pos, props, false);
                }
                props.push(ParsedProperty {
                    name: name.to_string(),
                    tag_type: tag_type.to_string(),
                    struct_name,
                    size: 1,
                    value_offset: hdr_end,
                });
                pos = hdr_end + 1;
                continue;
            }
            "ByteProperty" => {
                if hdr_end + 8 > raw.len() {
                    return (pos, props, false);
                }
                hdr_end += 8;
            }
            "IntProperty" | "FloatProperty" | "NameProperty" | "ObjectProperty" | "ComponentProperty"
            | "InterfaceProperty" | "ArrayProperty" | "StrProperty" | "DelegateProperty" => {}
            _ => return (pos, props, false),
        }

        if hdr_end + sz > raw.len() {
            return (pos, props, false);
        }
        props.push(ParsedProperty {
            name: name.to_string(),
            tag_type: tag_type.to_string(),
            struct_name,
            size: sz,
            value_offset: hdr_end,
        });
        pos = hdr_end + sz;
    }
    (pos, props, false)
}

/// Replaces one export's serialized payload (even if larger/smaller), shifts downstream ExportTable offsets
/// and chunk boundaries cleanly, reuses untouched chunks verbatim, and writes the rebuilt `.upk`.
pub(super) fn extract_inline_tex2d_alloc_info(
    upk: &UnpackedUpk,
    added_names: &[String],
    serial: &[u8],
) -> Option<(i32, i32, i32, i32, i32)> {
    let limit = serial.len().min(64);
    let mut end_off = 0usize;
    let mut sx = 0i32;
    let mut sy = 0i32;
    let mut fmt_name = String::new();
    let mut srgb = true;
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (eo, props, ok) = parse_property_stream_with_extra(upk, added_names, serial, st);
        if ok && !props.is_empty() {
            end_off = eo;
            for p in props {
                match p.name.as_str() {
                    "SizeX" if p.size == 4 => sx = read_i32_le(serial, p.value_offset),
                    "SizeY" if p.size == 4 => sy = read_i32_le(serial, p.value_offset),
                    "Format" if p.size >= 8 => {
                        let idx = read_i32_le(serial, p.value_offset);
                        fmt_name = resolve_name_with_extra(upk, added_names, idx).to_string();
                    }
                    "SRGB" if p.tag_type == "BoolProperty" && p.value_offset < serial.len() => {
                        srgb = serial[p.value_offset] != 0;
                    }
                    _ => {}
                }
            }
            break;
        }
    }
    if end_off == 0 || sx <= 0 || sy <= 0 {
        return None;
    }
    let fmt_code = match fmt_name.as_str() {
        "PF_A8R8G8B8" => 2,
        "PF_G8" => 3,
        "PF_DXT1" => 5,
        "PF_DXT3" => 6,
        "PF_DXT5" => 7,
        _ => return None,
    };
    let mut mip_count = 1i32;
    if end_off + 16 <= serial.len() {
        let sa_flags = read_u32_le(serial, end_off);
        // UE3 file_version 868 FUntypedBulkData uses 8-byte i64 BulkDataOffsetInFile -> 20 bytes when unused/empty (0x21)
        let sa_len = if (sa_flags & 0x21) != 0 { 20 } else { 16 };
        let mut found_mc = None;
        for cand_len in [sa_len, 20, 16, 12] {
            if end_off + cand_len + 8 <= serial.len() {
                let mc = read_i32_le(serial, end_off + cand_len);
                let first_mip_flags = read_u32_le(serial, end_off + cand_len + 4);
                if (1..=16).contains(&mc) && (first_mip_flags & !0xFFFF) == 0 {
                    found_mc = Some(mc);
                    break;
                }
            }
        }
        if let Some(mc) = found_mc {
            mip_count = mc;
        }
    }
    let default_flags = if srgb && fmt_code != 3 { 0x1 } else { 0x0 };
    Some((sx, sy, mip_count, fmt_code, default_flags))
}

pub(super) fn build_updated_texture_allocations_bytes(
    orig_raw: &[u8],
    pfx: &UpkPrefix,
    updates: &HashMap<i32, (i32, i32, i32, i32, i32)>,
) -> Option<(Vec<u8>, usize)> {
    if updates.is_empty() || pfx.texture_allocations_off + 4 > pfx.compression_meta_off {
        return None;
    }
    let old_len = pfx.compression_meta_off - pfx.texture_allocations_off;
    let ta_raw = read_i32_le(orig_raw, pfx.texture_allocations_off);
    if !(0..=16384).contains(&ta_raw) {
        return None;
    }
    let ta_count = ta_raw as usize;
    let mut tpos = pfx.texture_allocations_off + 4;
    struct TaEntry {
        sx: i32,
        sy: i32,
        mips: i32,
        fmt: i32,
        flags: i32,
        exps: Vec<i32>,
    }
    let mut kept: Vec<TaEntry> = Vec::with_capacity(ta_count + updates.len());
    let mut orig_flags_by_exp: HashMap<i32, i32> = HashMap::new();
    for _ in 0..ta_count {
        if tpos.checked_add(24).map_or(true, |e| e > pfx.compression_meta_off) {
            return None;
        }
        let sx = read_i32_le(orig_raw, tpos);
        let sy = read_i32_le(orig_raw, tpos + 4);
        let mips = read_i32_le(orig_raw, tpos + 8);
        let fmt = read_i32_le(orig_raw, tpos + 12);
        let flags = read_i32_le(orig_raw, tpos + 16);
        let exp_raw = read_i32_le(orig_raw, tpos + 20);
        if exp_raw < 0 {
            return None;
        }
        let exp_len = exp_raw as usize;
        let step = exp_len.checked_mul(4).and_then(|b| b.checked_add(24))?;
        if tpos.checked_add(step).map_or(true, |e| e > pfx.compression_meta_off) {
            return None;
        }
        let mut exps = Vec::with_capacity(exp_len);
        for k in 0..exp_len {
            let id = read_i32_le(orig_raw, tpos + 24 + k * 4);
            orig_flags_by_exp.entry(id).or_insert(flags);
            if !updates.contains_key(&id) && !exps.contains(&id) {
                exps.push(id);
            }
        }
        if !exps.is_empty() {
            kept.push(TaEntry { sx, sy, mips, fmt, flags, exps });
        }
        tpos += step;
    }
    if tpos != pfx.compression_meta_off {
        return None;
    }

    let mut sorted_upd: Vec<(i32, (i32, i32, i32, i32, i32))> = updates.iter().map(|(&k, &v)| (k, v)).collect();
    sorted_upd.sort_by_key(|(id, _)| *id);
    for (exp_id, (sx, sy, mips, fmt_code, def_flags)) in sorted_upd {
        let flags = orig_flags_by_exp.get(&exp_id).copied().unwrap_or(def_flags);
        if let Some(existing) = kept
            .iter_mut()
            .find(|e| e.sx == sx && e.sy == sy && e.mips == mips && e.fmt == fmt_code && e.flags == flags)
        {
            if !existing.exps.contains(&exp_id) {
                existing.exps.push(exp_id);
            }
        } else {
            kept.push(TaEntry {
                sx,
                sy,
                mips,
                fmt: fmt_code,
                flags,
                exps: vec![exp_id],
            });
        }
    }

    let mut out = Vec::with_capacity(4 + kept.len() * 28);
    out.extend_from_slice(&(kept.len() as i32).to_le_bytes());
    for e in &kept {
        out.extend_from_slice(&e.sx.to_le_bytes());
        out.extend_from_slice(&e.sy.to_le_bytes());
        out.extend_from_slice(&e.mips.to_le_bytes());
        out.extend_from_slice(&e.fmt.to_le_bytes());
        out.extend_from_slice(&e.flags.to_le_bytes());
        out.extend_from_slice(&(e.exps.len() as i32).to_le_bytes());
        for &id in &e.exps {
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
    Some((out, old_len))
}

#[derive(Debug, Clone)]
pub struct AddedImportSpec {
    pub class_package: i32,
    pub class_name: i32,
    pub outer_index: i32,
    pub object_name: i32,
}

#[derive(Debug, Clone)]
pub struct AddedExportSpec {
    pub name: String,
    pub template_exp_idx: usize,
    pub override_class: Option<i32>,
    pub override_outer: Option<i32>,
    pub clear_archetype: bool,
    pub serial_bytes: Vec<u8>,
}

/// Replaces zero or more exports with resized serial blobs on top of `base_mod_bytes`, optionally
/// appends brand-new imports, names, and exports (with optional class/outer overrides), shifts header
/// & chunk tables cleanly, and returns encrypted UPK bytes.
#[allow(clippy::too_many_arguments)]
pub fn rebuild_upk_full_to_vec(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    base_mod_bytes: &[u8],
    replacements: &[(usize, Vec<u8>)],
    added_exports: &[AddedExportSpec],
    added_imports: &[AddedImportSpec],
    added_names: &[String],
    output_key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    if replacements.is_empty() && added_exports.is_empty() && added_imports.is_empty() && added_names.is_empty() {
        return rebuild_upk_selective_chunks_to_vec(orig_raw, orig_unpacked, base_mod_bytes, output_key);
    }
    if orig_unpacked.chunks.is_empty() {
        return Err("Cannot rebuild UPK with empty chunk table".into());
    }
    if base_mod_bytes.len() != orig_unpacked.file_bytes.len() {
        return Err("base_mod_bytes length mismatch".into());
    }

    #[derive(Clone, Copy)]
    struct RepSpan {
        exp_idx: usize,
        old_off: usize,
        old_end: usize,
        delta: isize,
        new_len: usize,
    }

    for &(exp_idx, _) in replacements {
        if exp_idx >= orig_unpacked.exports.len() {
            return Err("Export index out of range".into());
        }
    }
    let mut sorted_idx: Vec<usize> = (0..replacements.len()).collect();
    sorted_idx.sort_by_key(|&ri| orig_unpacked.exports[replacements[ri].0].serial_offset);

    let mut spans = Vec::with_capacity(replacements.len());
    let mut prev_end = 0usize;
    let mut total_delta = 0isize;
    for ri in sorted_idx {
        let (exp_idx, ref new_bytes) = replacements[ri];
        let exp = &orig_unpacked.exports[exp_idx];
        let old_off = exp.serial_offset;
        let old_end = old_off + exp.serial_size;
        if old_off < prev_end || old_end > base_mod_bytes.len() {
            return Err("Invalid or overlapping export serial bounds".into());
        }
        let delta = new_bytes.len() as isize - exp.serial_size as isize;
        total_delta += delta;
        prev_end = old_end;
        spans.push((RepSpan { exp_idx, old_off, old_end, delta, new_len: new_bytes.len() }, new_bytes.as_slice()));
    }

    let added_serial_len: usize = added_exports.iter().map(|spec| spec.serial_bytes.len()).sum();
    let mut mod_bytes = Vec::with_capacity(((base_mod_bytes.len() as isize + total_delta).max(0) as usize) + added_serial_len);
    let mut cursor = 0usize;
    for (sp, new_bytes) in &spans {
        mod_bytes.extend_from_slice(&base_mod_bytes[cursor..sp.old_off]);
        mod_bytes.extend_from_slice(new_bytes);
        cursor = sp.old_end;
    }
    mod_bytes.extend_from_slice(&base_mod_bytes[cursor..]);

    // Append new export payloads cleanly at the end of mod_bytes (expanding only the final chunk)
    let mut added_locs: Vec<(usize, usize)> = Vec::with_capacity(added_exports.len());
    for spec in added_exports {
        let off = mod_bytes.len();
        mod_bytes.extend_from_slice(&spec.serial_bytes);
        added_locs.push((off, spec.serial_bytes.len()));
    }

    // Update replaced export serial_sizes and shift every existing export's serial_offset accurately
    for (sp, _) in &spans {
        let raw_off = orig_unpacked.exports[sp.exp_idx].raw_offset;
        write_i32_le(&mut mod_bytes, raw_off + 32, sp.new_len as i32);
    }
    let mut exp_shifts = vec![0isize; orig_unpacked.exports.len()];
    for (idx, exp) in orig_unpacked.exports.iter().enumerate() {
        let mut shift = 0isize;
        for (sp, _) in &spans {
            if idx != sp.exp_idx && sp.old_off < exp.serial_offset {
                shift += sp.delta;
            }
        }
        exp_shifts[idx] = shift;
        if shift != 0 {
            write_i64_le(&mut mod_bytes, exp.raw_offset + 36, (exp.serial_offset as isize + shift) as i64);
        }
    }

    let pfx = &orig_unpacked.pfx;
    let is_ctr = orig_unpacked.is_ctr;
    let donor_key = &orig_unpacked.key;
    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_aligned = (enc_size + 15) & !15;
    if enc_size == 0 || pfx.name_offset.checked_add(enc_aligned).map_or(true, |e| e > orig_raw.len()) {
        return Err("Invalid UPK header bounds in rebuild_upk_full_to_vec".into());
    }
    let enc_block = &orig_raw[pfx.name_offset..pfx.name_offset + enc_aligned];

    let mut plain_hdr = if is_ctr {
        let nonce = pfx.ctr_nonce.unwrap_or([0u8; 12]);
        aes_ctr_crypt(donor_key, &nonce, enc_block)
    } else {
        aes_ecb_decrypt(donor_key, enc_block)
    };
    let table_len = pfx.depends_offset.saturating_sub(pfx.name_offset).min(plain_hdr.len());
    if pfx.name_offset.checked_add(table_len).map_or(true, |e| e > mod_bytes.len()) {
        return Err("Modified UPK buffer shorter than header table range".into());
    }
    plain_hdr[..table_len].copy_from_slice(&mod_bytes[pfx.name_offset..pfx.name_offset + table_len]);
    let depends_rel = pfx.depends_offset.saturating_sub(pfx.name_offset);
    if enc_size > depends_rel && enc_size <= plain_hdr.len() {
        plain_hdr.truncate(enc_size);
    }

    // Expand NameTable, ImportTable & ExportTable when any new names/imports/exports are provided
    let mut extra_nt = Vec::new();
    let mut extra_imp = Vec::new();
    let mut extra_exp = Vec::new();
    let mut new_name_count = pfx.name_count;
    let mut new_import_count = pfx.import_count;
    let mut new_export_count = pfx.export_count;
    let mut new_import_rel = pfx.import_offset.saturating_sub(pfx.name_offset);
    let mut new_export_rel = pfx.export_offset.saturating_sub(pfx.name_offset);
    let mut new_depends_rel = depends_rel;

    if !added_exports.is_empty() || !added_imports.is_empty() || !added_names.is_empty() {
        let mut npos = 0usize;
        let mut names_list = Vec::with_capacity(pfx.name_count + added_names.len() + added_exports.len());
        let def_flags = 0x0007_0010_0000_0000u64;
        for _ in 0..pfx.name_count {
            let Some((nm, next_p)) = read_fstring_at(&plain_hdr, npos) else {
                return Err("NameTable truncated while adding exports".into());
            };
            names_list.push(nm);
            npos = next_p + 8;
        }
        let nt_end = npos;
        if nt_end > new_import_rel || new_import_rel > plain_hdr.len() {
            return Err("Corrupt UPK table ordering while expanding NameTable".into());
        }
        let nt_tail = &plain_hdr[nt_end..new_import_rel];

        for req_nm in added_names {
            if !names_list.iter().any(|n| n.eq_ignore_ascii_case(req_nm)) {
                extra_nt.extend_from_slice(&serialize_name_entry(req_nm, def_flags));
                names_list.push(req_nm.clone());
            }
        }

        for imp in added_imports {
            let mut raw_i = [0u8; 28];
            write_i32_le(&mut raw_i, 0, imp.class_package);
            write_i32_le(&mut raw_i, 4, 0);
            write_i32_le(&mut raw_i, 8, imp.class_name);
            write_i32_le(&mut raw_i, 12, 0);
            write_i32_le(&mut raw_i, 16, imp.outer_index);
            write_i32_le(&mut raw_i, 20, imp.object_name);
            write_i32_le(&mut raw_i, 24, 0);
            extra_imp.extend_from_slice(&raw_i);
        }

        for (i, spec) in added_exports.iter().enumerate() {
            let nm_low = spec.name.to_ascii_lowercase();
            let nm_idx = if let Some(p) = names_list.iter().position(|n| n.to_ascii_lowercase() == nm_low) {
                p
            } else {
                extra_nt.extend_from_slice(&serialize_name_entry(&spec.name, def_flags));
                names_list.push(spec.name.clone());
                names_list.len() - 1
            };
            let tmpl_exp = orig_unpacked.exports.get(spec.template_exp_idx).ok_or("Template export index out of range")?;
            let tmpl_rel = tmpl_exp
                .raw_offset
                .checked_sub(pfx.name_offset)
                .ok_or("Template export offset precedes NameTable")?;
            if tmpl_rel.checked_add(52).map_or(true, |e| e > plain_hdr.len()) {
                return Err("Template export header truncated".into());
            }
            let net_cnt = read_i32_le(&plain_hdr, tmpl_rel + 48).max(0) as usize;
            if net_cnt > 4096 {
                return Err("Template export has invalid net object count".into());
            }
            let entry_len = 52 + net_cnt * 4 + 20;
            if tmpl_rel.checked_add(entry_len).map_or(true, |e| e > plain_hdr.len()) {
                return Err("Template export entry exceeds decrypted header bounds".into());
            }
            let mut raw_e = plain_hdr[tmpl_rel..tmpl_rel + entry_len].to_vec();
            if let Some(cls_ovr) = spec.override_class {
                write_i32_le(&mut raw_e, 0, cls_ovr);
                write_i32_le(&mut raw_e, 4, 0); // SuperIndex = 0
            }
            write_i32_le(&mut raw_e, 8, spec.override_outer.unwrap_or(tmpl_exp.outer_index));
            write_i32_le(&mut raw_e, 12, nm_idx as i32);
            write_i32_le(&mut raw_e, 16, 0); // Instance = 0
            if spec.clear_archetype {
                write_i32_le(&mut raw_e, 20, 0);
            }
            write_i32_le(&mut raw_e, 32, added_locs[i].1 as i32);
            write_i64_le(&mut raw_e, 36, added_locs[i].0 as i64); // will shift by header_delta below
            extra_exp.extend_from_slice(&raw_e);
        }

        new_name_count = names_list.len();
        new_import_count = pfx.import_count + added_imports.len();
        new_export_count = if added_exports.is_empty() {
            pfx.export_count
        } else {
            orig_unpacked.exports.len() + added_exports.len()
        };
        let nt_delta = extra_nt.len();
        let imp_delta = extra_imp.len();
        new_import_rel += nt_delta;
        new_export_rel += nt_delta + imp_delta;
        new_depends_rel = depends_rel + nt_delta + imp_delta + extra_exp.len();
        let header_delta = (new_depends_rel as isize) - (depends_rel as isize);

        // Build expanded plain_hdr before CompressedChunks
        let imp_rel_start = pfx.import_offset.saturating_sub(pfx.name_offset);
        let exp_rel_start = pfx.export_offset.saturating_sub(pfx.name_offset);
        if imp_rel_start > exp_rel_start || exp_rel_start > depends_rel || depends_rel > plain_hdr.len() {
            return Err("Corrupt UPK table offsets while building expanded header".into());
        }
        let imp_blob = &plain_hdr[imp_rel_start..exp_rel_start];
        let exp_blob = &plain_hdr[exp_rel_start..depends_rel];
        let beyond = &plain_hdr[depends_rel..];

        let mut expanded_hdr = Vec::with_capacity(new_depends_rel + beyond.len());
        expanded_hdr.extend_from_slice(&plain_hdr[..nt_end]);
        expanded_hdr.extend_from_slice(&extra_nt);
        expanded_hdr.extend_from_slice(nt_tail);
        expanded_hdr.extend_from_slice(imp_blob);
        expanded_hdr.extend_from_slice(&extra_imp);
        expanded_hdr.extend_from_slice(exp_blob);
        expanded_hdr.extend_from_slice(&extra_exp);
        expanded_hdr.extend_from_slice(beyond);

        // Shift ALL ExportEntry serial_offsets in expanded_hdr by +header_delta
        let mut ep_cursor = new_export_rel;
        for _ in 0..new_export_count {
            if ep_cursor.checked_add(52).map_or(true, |e| e > expanded_hdr.len()) {
                return Err("Truncated ExportEntry while shifting expanded UPK header".into());
            }
            let net_cnt = read_i32_le(&expanded_hdr, ep_cursor + 48).max(0) as usize;
            if net_cnt > 4096 {
                return Err("Invalid net object count while shifting expanded UPK header".into());
            }
            let entry_len = 52 + net_cnt * 4 + 20;
            if ep_cursor.checked_add(entry_len).map_or(true, |e| e > expanded_hdr.len()) {
                return Err("ExportEntry exceeds expanded UPK header bounds".into());
            }
            let cur_off = read_i64_le(&expanded_hdr, ep_cursor + 36);
            if cur_off > 0 {
                write_i64_le(&mut expanded_hdr, ep_cursor + 36, cur_off + header_delta as i64);
            }
            ep_cursor += entry_len;
        }
        plain_hdr = expanded_hdr;
    }

    let mut ta_updates: HashMap<i32, (i32, i32, i32, i32, i32)> = HashMap::new();
    for (sp, new_bytes) in &spans {
        if orig_unpacked.export_class_name(&orig_unpacked.exports[sp.exp_idx]) == "Texture2D" {
            if let Some(info) = extract_inline_tex2d_alloc_info(orig_unpacked, added_names, new_bytes) {
                ta_updates.insert(sp.exp_idx as i32, info);
            }
        }
    }
    for (i, spec) in added_exports.iter().enumerate() {
        let is_tex = if let Some(cls_ovr) = spec.override_class {
            if cls_ovr < 0 {
                let imp_idx = (-cls_ovr - 1) as usize;
                let obj_nm_idx = if let Some(im) = orig_unpacked.imports.get(imp_idx) {
                    Some(im.object_name)
                } else {
                    added_imports
                        .get(imp_idx.saturating_sub(orig_unpacked.imports.len()))
                        .map(|ai| ai.object_name)
                };
                obj_nm_idx
                    .map(|ni| resolve_name_with_extra(orig_unpacked, added_names, ni) == "Texture2D")
                    .unwrap_or(false)
            } else {
                false
            }
        } else {
            orig_unpacked
                .exports
                .get(spec.template_exp_idx)
                .map(|e| orig_unpacked.export_class_name(e) == "Texture2D")
                .unwrap_or(false)
        };
        if is_tex {
            if let Some(info) = extract_inline_tex2d_alloc_info(orig_unpacked, added_names, &spec.serial_bytes) {
                ta_updates.insert((orig_unpacked.exports.len() + i) as i32, info);
            }
        }
    }
    let updated_ta = build_updated_texture_allocations_bytes(orig_raw, pfx, &ta_updates);
    let ta_delta: isize = updated_ta
        .as_ref()
        .map(|(new_ta, old_ta_len)| new_ta.len() as isize - *old_ta_len as isize)
        .unwrap_or(0);

    let header_delta = (new_depends_rel as isize) - (depends_rel as isize);
    if ta_delta != 0 {
        let mut ep_cursor = new_export_rel;
        for _ in 0..new_export_count {
            if ep_cursor.checked_add(52).map_or(true, |e| e > plain_hdr.len()) {
                return Err("Truncated ExportEntry while applying TextureAllocations delta".into());
            }
            let net_cnt = read_i32_le(&plain_hdr, ep_cursor + 48).max(0) as usize;
            if net_cnt > 4096 {
                return Err("Invalid net object count while applying TextureAllocations delta".into());
            }
            let entry_len = 52 + net_cnt * 4 + 20;
            if ep_cursor.checked_add(entry_len).map_or(true, |e| e > plain_hdr.len()) {
                return Err("ExportEntry exceeds header bounds while applying TextureAllocations delta".into());
            }
            let cur_off = read_i64_le(&plain_hdr, ep_cursor + 36);
            if cur_off > 0 {
                write_i64_le(&mut plain_hdr, ep_cursor + 36, cur_off + ta_delta as i64);
            }
            ep_cursor += entry_len;
        }
    }

    let map_bound = |x: usize| -> usize {
        let mut cum = 0isize;
        for (sp, _) in &spans {
            if x <= sp.old_off {
                return (x as isize + cum) as usize;
            } else if x < sp.old_end {
                return (sp.old_end as isize + cum + sp.delta) as usize;
            }
            cum += sp.delta;
        }
        (x as isize + cum) as usize
    };

    let last_ch_idx = orig_unpacked.chunks.len().saturating_sub(1);
    let payloads_and_bounds: Vec<(Vec<u8>, usize, usize, Option<[u8; 12]>)> = orig_unpacked
        .chunks
        .par_iter()
        .enumerate()
        .filter_map(|(c_idx, ch)| {
            let old_s = ch.uncompressed_offset;
            let old_e = (old_s + ch.uncompressed_size).min(orig_unpacked.file_bytes.len());
            let new_s = map_bound(old_s);
            let mut new_e = map_bound(old_e).min(mod_bytes.len());
            if c_idx == last_ch_idx && !added_exports.is_empty() {
                new_e = mod_bytes.len();
            }
            // Skip chunks whose entire span collapsed to 0 bytes inside a larger replaced export
            // (UE3 & decompress_chunk_payload reject 0-byte uncompressed chunks).
            if new_s >= new_e {
                return None;
            }
            let overlaps = spans.iter().any(|(sp, _)| old_e > sp.old_off && old_s < sp.old_end)
                || (c_idx == last_ch_idx && !added_exports.is_empty());

            if !overlaps
                && (new_e - new_s) == (old_e - old_s)
                && &orig_unpacked.file_bytes[old_s..old_e] == &mod_bytes[new_s..new_e]
            {
                let raw_chunk = &orig_raw[ch.compressed_offset..ch.compressed_offset + ch.compressed_size];
                let payload = if is_ctr && output_key != donor_key {
                    let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                    let dec = aes_ctr_crypt(donor_key, &nonce, raw_chunk);
                    aes_ctr_crypt(output_key, &nonce, &dec)
                } else {
                    raw_chunk.to_vec()
                };
                Some((payload, (new_s as isize + header_delta + ta_delta) as usize, new_e - new_s, ch.chunk_nonce))
            } else {
                let slice = &mod_bytes[new_s..new_e];
                let comp = compress_chunk_payload(slice);
                let payload = if is_ctr {
                    let nonce = ch.chunk_nonce.unwrap_or([0u8; 12]);
                    aes_ctr_crypt(output_key, &nonce, &comp)
                } else {
                    comp
                };
                Some((payload, (new_s as isize + header_delta + ta_delta) as usize, new_e - new_s, ch.chunk_nonce))
            }
        })
        .collect();

    let new_enc_aligned = (plain_hdr.len() + 15) & !15;
    let size_growth = new_enc_aligned as isize - enc_aligned as isize;
    let avail_gap = (pfx.total_header_size.saturating_sub(pfx.name_offset)) as isize - enc_aligned as isize;
    let needed_space = (size_growth + ta_delta - avail_gap).max(header_delta + ta_delta - pfx.garbage_size as isize);
    let extra_file_shift: isize = if needed_space > 0 {
        ((needed_space as usize + 255) & !15) as isize
    } else {
        0
    };

    let mut rebuilt_chunks = Vec::with_capacity(orig_unpacked.chunks.len());
    let mut cur_comp_off = (orig_unpacked.chunks[0].compressed_offset as isize + extra_file_shift) as usize;
    for (payload, u_off, u_sz, nonce) in &payloads_and_bounds {
        rebuilt_chunks.push(CompressedChunkEntry {
            uncompressed_offset: *u_off,
            uncompressed_size: *u_sz,
            compressed_offset: cur_comp_off,
            compressed_size: payload.len(),
            chunk_nonce: *nonce,
        });
        cur_comp_off += payload.len();
    }

    let has_nonce = pfx.licensee_version >= 33 || is_ctr;
    let chunk_table_bytes = serialize_chunk_table(&rebuilt_chunks, has_nonce);
    let c_off = (pfx.compressed_chunks_offset as isize + header_delta).max(0) as usize;
    if c_off.checked_add(chunk_table_bytes.len()).map_or(true, |e| e > plain_hdr.len()) {
        return Err("CompressedChunks table exceeds expanded UPK header bounds".into());
    }
    plain_hdr[c_off..c_off + chunk_table_bytes.len()].copy_from_slice(&chunk_table_bytes);
    plain_hdr.resize(new_enc_aligned, 0);

    let new_enc_hdr = if is_ctr {
        let nonce = pfx.ctr_nonce.unwrap_or([0u8; 12]);
        aes_ctr_crypt(output_key, &nonce, &plain_hdr)
    } else {
        aes_ecb_encrypt(output_key, &plain_hdr[..new_enc_aligned])
    };

    let old_gap_start = pfx.name_offset + enc_aligned;
    let old_gap_end = orig_unpacked.chunks[0].compressed_offset;
    let mut out_prefix = if let Some((ref new_ta, _)) = updated_ta {
        let mut v = Vec::with_capacity((pfx.name_offset as isize + ta_delta).max(0) as usize);
        v.extend_from_slice(&orig_raw[..pfx.texture_allocations_off]);
        v.extend_from_slice(new_ta);
        v.extend_from_slice(&orig_raw[pfx.compression_meta_off..pfx.name_offset]);
        v
    } else {
        orig_raw[..pfx.name_offset].to_vec()
    };
    if header_delta != 0
        || ta_delta != 0
        || extra_file_shift != 0
        || new_name_count != pfx.name_count
        || new_import_count != pfx.import_count
        || new_export_count != pfx.export_count
    {
        if extra_file_shift != 0 {
            write_i32_le(&mut out_prefix, pfx.total_header_size_off, (pfx.total_header_size as isize + extra_file_shift) as i32);
        }
        if ta_delta != 0 {
            write_i32_le(&mut out_prefix, pfx.name_offset_off, (pfx.name_offset as isize + ta_delta) as i32);
        }
        write_i32_le(&mut out_prefix, pfx.name_count_off, new_name_count as i32);
        write_i32_le(&mut out_prefix, pfx.import_count_off, new_import_count as i32);
        write_i32_le(&mut out_prefix, pfx.export_count_off, new_export_count as i32);
        write_i32_le(&mut out_prefix, pfx.import_offset_off, (pfx.name_offset as isize + ta_delta + new_import_rel as isize) as i32);
        write_i32_le(&mut out_prefix, pfx.export_offset_off, (pfx.name_offset as isize + ta_delta + new_export_rel as isize) as i32);
        write_i32_le(&mut out_prefix, pfx.depends_offset_off, (pfx.name_offset as isize + ta_delta + new_depends_rel as isize) as i32);
        let old_guids_off = read_i32_le(&out_prefix, pfx.import_export_guids_offset_off);
        if old_guids_off > 0 {
            write_i32_le(&mut out_prefix, pfx.import_export_guids_offset_off, (old_guids_off as isize + header_delta + ta_delta) as i32);
        }
        let old_thumb_off = read_i32_le(&out_prefix, pfx.thumbnail_table_offset_off);
        if old_thumb_off > 0 {
            write_i32_le(&mut out_prefix, pfx.thumbnail_table_offset_off, (old_thumb_off as isize + header_delta + ta_delta) as i32);
        }
        if pfx.generations_count > 0 {
            let last_gen = pfx.generations_entries_off + (pfx.generations_count - 1) * 12;
            if last_gen + 8 <= out_prefix.len() {
                write_i32_le(&mut out_prefix, last_gen, new_export_count as i32);
                write_i32_le(&mut out_prefix, last_gen + 4, new_name_count as i32);
            }
        }
        let new_comp_meta = (pfx.compression_meta_off as isize + ta_delta) as usize;
        if new_comp_meta + 8 <= out_prefix.len() {
            write_i32_le(&mut out_prefix, new_comp_meta, (pfx.garbage_size as isize + extra_file_shift - header_delta - ta_delta) as i32);
            write_i32_le(&mut out_prefix, new_comp_meta + 4, c_off as i32);
        }
    }

    let new_gap_target_len = (old_gap_end as isize - old_gap_start as isize + extra_file_shift - size_growth - ta_delta).max(0) as usize;
    let total_out_len = out_prefix.len() + new_enc_aligned + new_gap_target_len + payloads_and_bounds.iter().map(|(p, _, _, _)| p.len()).sum::<usize>();
    let mut out_buf = Vec::with_capacity(total_out_len);
    out_buf.extend_from_slice(&out_prefix);
    out_buf.extend_from_slice(&new_enc_hdr[..new_enc_aligned]);
    let clamped_gap_end = old_gap_end.min(orig_raw.len());
    let existing_gap = if old_gap_start < clamped_gap_end {
        &orig_raw[old_gap_start..clamped_gap_end]
    } else {
        &[]
    };
    if new_gap_target_len <= existing_gap.len() {
        out_buf.extend_from_slice(&existing_gap[..new_gap_target_len]);
    } else {
        out_buf.extend_from_slice(existing_gap);
        out_buf.resize(out_buf.len() + (new_gap_target_len - existing_gap.len()), 0);
    }
    for (p, _, _, _) in payloads_and_bounds {
        out_buf.extend_from_slice(&p);
    }

    Ok(out_buf)
}

/// Replaces zero or more exports with resized serial blobs on top of `base_mod_bytes`, optionally
/// appends brand-new top-level exports (`(name, template_exp_idx, serial_bytes)`), shifts header
/// & chunk tables cleanly, and returns encrypted UPK bytes.
pub fn rebuild_upk_with_mod_resized_added_and_names_to_vec(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    base_mod_bytes: &[u8],
    replacements: &[(usize, Vec<u8>)],
    added_exports: &[(String, usize, Vec<u8>)],
    added_names: &[String],
    output_key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    let specs: Vec<AddedExportSpec> = added_exports
        .iter()
        .map(|(nm, tmpl, ser)| AddedExportSpec {
            name: nm.clone(),
            template_exp_idx: *tmpl,
            override_class: None,
            override_outer: None,
            clear_archetype: false,
            serial_bytes: ser.clone(),
        })
        .collect();
    rebuild_upk_full_to_vec(
        orig_raw,
        orig_unpacked,
        base_mod_bytes,
        replacements,
        &specs,
        &[],
        added_names,
        output_key,
    )
}

/// Replaces exports and/or appends new exports on top of `base_mod_bytes`.
pub fn rebuild_upk_with_mod_resized_and_added_exports_to_vec(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    base_mod_bytes: &[u8],
    replacements: &[(usize, Vec<u8>)],
    added_exports: &[(String, usize, Vec<u8>)],
    output_key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    rebuild_upk_with_mod_resized_added_and_names_to_vec(
        orig_raw,
        orig_unpacked,
        base_mod_bytes,
        replacements,
        added_exports,
        &[],
        output_key,
    )
}

/// Replaces zero or more exports with resized serial blobs on top of `base_mod_bytes`.
pub fn rebuild_upk_with_mod_and_resized_exports_to_vec(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    base_mod_bytes: &[u8],
    replacements: &[(usize, Vec<u8>)],
    output_key: &[u8; 32],
) -> Result<Vec<u8>, String> {
    rebuild_upk_with_mod_resized_and_added_exports_to_vec(
        orig_raw,
        orig_unpacked,
        base_mod_bytes,
        replacements,
        &[],
        output_key,
    )
}

/// Replaces zero or more exports with resized serial blobs on top of `base_mod_bytes` and writes the UPK.
pub fn rebuild_upk_with_mod_and_resized_exports(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    base_mod_bytes: &[u8],
    replacements: &[(usize, Vec<u8>)],
    output_key: &[u8; 32],
    output_path: &Path,
) -> Result<(), String> {
    let out_buf = rebuild_upk_with_mod_and_resized_exports_to_vec(
        orig_raw,
        orig_unpacked,
        base_mod_bytes,
        replacements,
        output_key,
    )?;
    super::backup::atomic_write_bytes(output_path, &out_buf)
}

pub fn rebuild_upk_resized_export(
    orig_raw: &[u8],
    orig_unpacked: &UnpackedUpk,
    target_export_idx: usize,
    new_serial: &[u8],
    output_key: &[u8; 32],
    output_path: &Path,
) -> Result<(), String> {
    rebuild_upk_with_mod_and_resized_exports(
        orig_raw,
        orig_unpacked,
        &orig_unpacked.file_bytes,
        &[(target_export_idx, new_serial.to_vec())],
        output_key,
        output_path,
    )
}

