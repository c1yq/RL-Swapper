//! Native UE3 `SkeletalMesh` & `StaticMesh` LOD0 Extractor, Compact 3D Mesh Cache (`RL3D`),
//! Real-Time Software Z-Buffer 3D Car Viewport Renderer (with Paint Finishes & Window Wrap),
//! and Orthographic 3D Sticker UV Baker.

use crate::upk_engine::{
    find_export_properties, get_swapper_hub_dir, parse_property_stream,
    pristine_source_path_or_live, read_f32_le, read_i32_le, read_u32_le, unpack_upk_from_disk,
    UnpackedUpk,
};
use image::{imageops, imageops::FilterType, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const RL3D_MAGIC: &[u8; 4] = b"RL3D";
pub const RL3D_VERSION: u32 = 1;

// ── 10 Official Rocket League Paint Finishes ─────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecalPaintFinish {
    Glossy,
    Matte,
    SemiGloss,
    Metallic,
    MetallicPearl,
    Pearlescent,
    Anodized,
    AnodizedPearl,
    Toon,
    Furry,
}

impl Default for DecalPaintFinish {
    fn default() -> Self {
        Self::Glossy
    }
}

impl DecalPaintFinish {
    pub const ALL: [Self; 10] = [
        Self::Glossy,
        Self::Matte,
        Self::SemiGloss,
        Self::Metallic,
        Self::MetallicPearl,
        Self::Pearlescent,
        Self::Anodized,
        Self::AnodizedPearl,
        Self::Toon,
        Self::Furry,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Glossy => "glossy",
            Self::Matte => "matte",
            Self::SemiGloss => "semigloss",
            Self::Metallic => "metallic",
            Self::MetallicPearl => "metallic_pearl",
            Self::Pearlescent => "pearlescent",
            Self::Anodized => "anodized",
            Self::AnodizedPearl => "anodized_pearl",
            Self::Toon => "toon",
            Self::Furry => "furry",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "matte" => Self::Matte,
            "semigloss" | "semi-gloss" => Self::SemiGloss,
            "metallic" => Self::Metallic,
            "metallic_pearl" | "metallic pearl" => Self::MetallicPearl,
            "pearlescent" => Self::Pearlescent,
            "anodized" => Self::Anodized,
            "anodized_pearl" | "anodized pearl" => Self::AnodizedPearl,
            "toon" => Self::Toon,
            "furry" => Self::Furry,
            _ => Self::Glossy,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Glossy => "Glossy",
            Self::Matte => "Matte",
            Self::SemiGloss => "Semi-Gloss",
            Self::Metallic => "Metallic",
            Self::MetallicPearl => "Metallic Pearl",
            Self::Pearlescent => "Pearlescent",
            Self::Anodized => "Anodized",
            Self::AnodizedPearl => "Anodized Pearl",
            Self::Toon => "Toon",
            Self::Furry => "Furry",
        }
    }

    /// Returns `(roughness, metallic, specular_strength, pearl_shift, detail_normal_name)`.
    pub fn shader_profile(self) -> (f32, f32, f32, f32, Option<&'static str>) {
        match self {
            Self::Glossy => (0.14, 0.05, 0.72, 0.0, None),
            Self::Matte => (0.88, 0.00, 0.08, 0.0, Some("Matte_N")),
            Self::SemiGloss => (0.42, 0.04, 0.36, 0.0, None),
            Self::Metallic => (0.28, 0.72, 0.65, 0.0, Some("Sparkle_N")),
            Self::MetallicPearl => (0.26, 0.72, 0.68, 0.55, Some("Sparkle_N")),
            Self::Pearlescent => (0.20, 0.18, 0.62, 0.80, None),
            Self::Anodized => (0.07, 0.96, 1.15, 0.0, None),
            Self::AnodizedPearl => (0.08, 0.94, 1.12, 0.72, None),
            Self::Toon => (0.95, 0.00, 0.00, 0.0, None),
            Self::Furry => (0.84, 0.00, 0.12, 0.0, Some("Fur_N")),
        }
    }
}

// ── 3D Mesh Data Structures & Binary Mesh Cache ──────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeshSection {
    #[serde(rename = "indexStart")]
    pub index_start: u32,
    #[serde(rename = "indexCount")]
    pub index_count: u32,
    #[serde(rename = "materialIndex")]
    pub material_index: u16,
    #[serde(default)]
    pub role: String, // "skin" | "chassis"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MeshCacheHeader {
    #[serde(rename = "bodyName")]
    pub body_name: String,
    #[serde(rename = "vertexCount")]
    pub vertex_count: u32,
    #[serde(rename = "indexCount")]
    pub index_count: u32,
    #[serde(rename = "posBytes")]
    pub pos_bytes: u32,
    #[serde(rename = "normBytes")]
    pub norm_bytes: u32,
    #[serde(rename = "uvBytes")]
    pub uv_bytes: u32,
    #[serde(rename = "idxBytes")]
    pub idx_bytes: u32,
    pub sections: Vec<MeshSection>,
}

#[derive(Debug, Clone)]
pub struct CarMesh3D {
    pub body_name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub sections: Vec<MeshSection>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

impl CarMesh3D {
    pub fn recompute_bounds(&mut self) {
        if self.positions.is_empty() {
            self.bounds_min = [-1.0; 3];
            self.bounds_max = [1.0; 3];
            return;
        }
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                if p[k].is_finite() {
                    mn[k] = mn[k].min(p[k]);
                    mx[k] = mx[k].max(p[k]);
                }
            }
        }
        self.bounds_min = mn;
        self.bounds_max = mx;
    }

    /// Encodes this 3D mesh into the compact `RL3D` binary cache format.
    pub fn encode_binary(&self) -> Vec<u8> {
        let v_cnt = self.positions.len();
        let i_cnt = self.indices.len();
        let pos_bytes = (v_cnt * 12) as u32;
        let norm_bytes = (v_cnt * 12) as u32;
        let uv_bytes = (v_cnt * 8) as u32;
        let idx_bytes = (i_cnt * 4) as u32;

        let hdr = MeshCacheHeader {
            body_name: self.body_name.clone(),
            vertex_count: v_cnt as u32,
            index_count: i_cnt as u32,
            pos_bytes,
            norm_bytes,
            uv_bytes,
            idx_bytes,
            sections: self.sections.clone(),
        };
        let json = serde_json::to_vec(&hdr).unwrap_or_default();
        let json_len = json.len() as u32;
        let data_start = (12 + json.len() + 3) & !3;
        let total = data_start + (pos_bytes + norm_bytes + uv_bytes + idx_bytes) as usize;

        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(RL3D_MAGIC);
        out.extend_from_slice(&RL3D_VERSION.to_le_bytes());
        out.extend_from_slice(&json_len.to_le_bytes());
        out.extend_from_slice(&json);
        out.resize(data_start, 0);

        for p in &self.positions {
            out.extend_from_slice(&p[0].to_le_bytes());
            out.extend_from_slice(&p[1].to_le_bytes());
            out.extend_from_slice(&p[2].to_le_bytes());
        }
        for i in 0..v_cnt {
            let n = self.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]);
            out.extend_from_slice(&n[0].to_le_bytes());
            out.extend_from_slice(&n[1].to_le_bytes());
            out.extend_from_slice(&n[2].to_le_bytes());
        }
        for i in 0..v_cnt {
            let uv = self.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
            out.extend_from_slice(&uv[0].to_le_bytes());
            out.extend_from_slice(&uv[1].to_le_bytes());
        }
        for &idx in &self.indices {
            out.extend_from_slice(&idx.to_le_bytes());
        }
        out
    }

    /// Decodes an `RL3D` binary cache payload back into `CarMesh3D`.
    pub fn decode_binary(raw: &[u8]) -> Result<Self, String> {
        if raw.len() < 16 || &raw[0..4] != RL3D_MAGIC {
            return Err("Invalid RL3D mesh cache header".into());
        }
        let json_len = read_u32_le(raw, 8) as usize;
        if 12 + json_len > raw.len() {
            return Err("Truncated RL3D mesh header".into());
        }
        let hdr: MeshCacheHeader = serde_json::from_slice(&raw[12..12 + json_len])
            .map_err(|e| format!("Invalid RL3D mesh JSON: {e}"))?;
        let data_start = (12 + json_len + 3) & !3;
        let v_cnt = hdr.vertex_count as usize;
        let i_cnt = hdr.index_count as usize;
        let pos_bytes = hdr.pos_bytes as usize;
        let norm_bytes = hdr.norm_bytes as usize;
        let uv_bytes = hdr.uv_bytes as usize;
        let idx_bytes = hdr.idx_bytes as usize;
        if v_cnt.checked_mul(12) != Some(pos_bytes)
            || v_cnt.checked_mul(12) != Some(norm_bytes)
            || v_cnt.checked_mul(8) != Some(uv_bytes)
            || i_cnt.checked_mul(4) != Some(idx_bytes)
        {
            return Err("Corrupted RL3D mesh buffer sizes do not match vertex/index counts".into());
        }
        let needed = data_start
            .checked_add(pos_bytes)
            .and_then(|n| n.checked_add(norm_bytes))
            .and_then(|n| n.checked_add(uv_bytes))
            .and_then(|n| n.checked_add(idx_bytes))
            .ok_or_else(|| "RL3D mesh buffer size overflow".to_string())?;
        if needed > raw.len() {
            return Err("Truncated RL3D mesh binary buffers".into());
        }

        let mut pos_off = data_start;
        let mut positions = Vec::with_capacity(v_cnt);
        for _ in 0..v_cnt {
            positions.push([
                read_f32_le(raw, pos_off),
                read_f32_le(raw, pos_off + 4),
                read_f32_le(raw, pos_off + 8),
            ]);
            pos_off += 12;
        }
        let mut normals = Vec::with_capacity(v_cnt);
        for _ in 0..v_cnt {
            normals.push([
                read_f32_le(raw, pos_off),
                read_f32_le(raw, pos_off + 4),
                read_f32_le(raw, pos_off + 8),
            ]);
            pos_off += 12;
        }
        let mut uvs = Vec::with_capacity(v_cnt);
        for _ in 0..v_cnt {
            uvs.push([read_f32_le(raw, pos_off), read_f32_le(raw, pos_off + 4)]);
            pos_off += 8;
        }
        let mut indices = Vec::with_capacity(i_cnt);
        for _ in 0..i_cnt {
            indices.push(read_u32_le(raw, pos_off));
            pos_off += 4;
        }

        let mut mesh = Self {
            body_name: hdr.body_name,
            positions,
            normals,
            uvs,
            indices,
            sections: hdr.sections,
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
        };
        mesh.recompute_bounds();
        Ok(mesh)
    }
}

// ── IEEE-754 Half-Float & UE3 FPackedNormal Unpackers ────────────────────────

#[inline]
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits & 0x8000) as u32) << 16;
    let exp = ((bits >> 10) & 0x1F) as i32;
    let mant = (bits & 0x03FF) as u32;
    if exp == 0 {
        if mant == 0 {
            return f32::from_bits(sign);
        }
        let v = (mant as f32) * (1.0 / 16_777_216.0);
        return if sign != 0 { -v } else { v };
    }
    if exp == 31 {
        return f32::from_bits(sign | 0x7F80_0000 | (mant << 13));
    }
    let exp32 = ((exp + 112) as u32) << 23;
    f32::from_bits(sign | exp32 | (mant << 13))
}

#[inline]
fn unpack_ue3_normal(bytes: &[u8]) -> [f32; 3] {
    let nx = (bytes[0] as f32 - 127.5) / 127.5;
    let ny = (bytes[1] as f32 - 127.5) / 127.5;
    let nz = (bytes[2] as f32 - 127.5) / 127.5;
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if len > 1e-5 {
        [nx / len, ny / len, nz / len]
    } else {
        [0.0, 0.0, 1.0]
    }
}

// ── UE3 `SkeletalMesh` & `StaticMesh` LOD0 Binary Extractors ────────────────

fn classify_material_role(upk: &UnpackedUpk, sk_serial: &[u8], props_end: usize, mat_idx: u16) -> String {
    // After FBoxSphereBounds (28 bytes), Materials TArray<UObject*> starts at props_end + 28
    let mat_arr_off = props_end + 28;
    if mat_arr_off + 4 <= sk_serial.len() {
        let cnt = read_i32_le(sk_serial, mat_arr_off).clamp(0, 16) as usize;
        let mi = mat_idx as usize;
        if mi < cnt && mat_arr_off + 4 + (mi + 1) * 4 <= sk_serial.len() {
            let obj_ref = read_i32_le(sk_serial, mat_arr_off + 4 + mi * 4);
            let name = if obj_ref > 0 {
                upk.full_export_path(obj_ref as usize).to_lowercase()
            } else if obj_ref < 0 {
                upk.imports
                    .get((-obj_ref - 1) as usize)
                    .map(|im| upk.resolve_name(im.object_name).to_lowercase())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            if name.contains("chassis") || name.contains("window") || name.contains("glass") || name.contains("trim") {
                return "chassis".into();
            }
            if name.contains("skin") || name.contains("body") || name.contains("paint") {
                return "skin".into();
            }
        }
    }
    if mat_idx == 0 {
        "skin".into()
    } else {
        "chassis".into()
    }
}

/// Extracts LOD0 `CarMesh3D` from a `SkeletalMesh` export inside an unpacked `.upk`.
pub fn extract_skeletal_mesh_export(upk: &UnpackedUpk, exp_idx: usize, body_name: &str) -> Result<CarMesh3D, String> {
    let exp = upk.exports.get(exp_idx).ok_or("Invalid SkeletalMesh export index")?;
    if exp.serial_offset + exp.serial_size > upk.file_bytes.len() || exp.serial_size < 256 {
        return Err("SkeletalMesh export too small".into());
    }
    let ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];

    let mut props_end = 0usize;
    for st in (0..32).step_by(4) {
        let (ep, pr, ok) = parse_property_stream(upk, ser, st);
        if ok && !pr.is_empty() {
            props_end = ep;
            break;
        }
    }
    if props_end == 0 {
        return Err("Could not parse SkeletalMesh tagged properties".into());
    }

    // 1. Locate LOD0 GPU VertexBuffer:
    //    Header immediately preceding `(ElemSize: u32, ElemCount: u32)` (-36 bytes):
    //    NumTexCoords (1..=4), bUseFullPrecisionUVs (0|1), bUsePackedPosition (0|1),
    //    MeshExtension (3x f32), MeshOrigin (3x f32), ElemSize (20..=64), ElemCount (200..=100_000).
    let mut vb_match: Option<(usize, u32, bool, bool, [f32; 3], [f32; 3], usize, usize)> = None;
    for off in (props_end + 64)..ser.len().saturating_sub(48) {
        let esz = read_u32_le(ser, off) as usize;
        let ecnt = read_u32_le(ser, off + 4) as usize;
        if !(20..=64).contains(&esz) || !(200..=120_000).contains(&ecnt) {
            continue;
        }
        let blen = esz.saturating_mul(ecnt);
        if off + 8 + blen > ser.len() || off < 36 {
            continue;
        }
        let num_uvs = read_u32_le(ser, off - 36);
        let full_uv = read_u32_le(ser, off - 32);
        let packed_pos = read_u32_le(ser, off - 28);
        if !(1..=4).contains(&num_uvs) || full_uv > 1 || packed_pos > 1 {
            continue;
        }
        let uv_stride = if full_uv == 1 { 8 } else { 4 };
        let expected_f32_pos = 16 + 12 + (num_uvs as usize) * uv_stride;
        let expected_packed_pos = 16 + 4 + (num_uvs as usize) * uv_stride;
        if esz != expected_f32_pos && esz != expected_packed_pos {
            continue;
        }
        let ext = [
            read_f32_le(ser, off - 24),
            read_f32_le(ser, off - 20),
            read_f32_le(ser, off - 16),
        ];
        let orig = [
            read_f32_le(ser, off - 12),
            read_f32_le(ser, off - 8),
            read_f32_le(ser, off - 4),
        ];
        if !ext.iter().all(|f| f.is_finite() && f.abs() < 1e6)
            || !orig.iter().all(|f| f.is_finite() && f.abs() < 1e6)
        {
            continue;
        }
        vb_match = Some((off, num_uvs, full_uv == 1, esz == expected_packed_pos, ext, orig, esz, ecnt));
        break;
    }

    let (vb_off, _num_uvs, full_uv, is_4b_pos, ext, orig, esz, vert_count) =
        vb_match.ok_or("Could not locate LOD0 GPU VertexBuffer in SkeletalMesh")?;

    let mut positions = Vec::with_capacity(vert_count);
    let mut normals = Vec::with_capacity(vert_count);
    let mut uvs = Vec::with_capacity(vert_count);

    let v_base = vb_off + 8;
    for v in 0..vert_count {
        let vo = v_base + v * esz;
        let n = unpack_ue3_normal(&ser[vo + 4..vo + 8]);
        let (px, py, pz, uv_off) = if !is_4b_pos {
            (
                read_f32_le(ser, vo + 16),
                read_f32_le(ser, vo + 20),
                read_f32_le(ser, vo + 24),
                vo + 28,
            )
        } else {
            // UE3 FPackedPosition (X:11, Y:11, Z:10 signed two's complement in [-1023..1023] / [-511..511])
            let p = read_u32_le(ser, vo + 16);
            let sx = (((p & 0x7FF) as i32) << 21 >> 21) as f32 / 1023.0;
            let sy = ((((p >> 11) & 0x7FF) as i32) << 21 >> 21) as f32 / 1023.0;
            let sz = ((((p >> 22) & 0x3FF) as i32) << 22 >> 22) as f32 / 511.0;
            (
                sx * ext[0] + orig[0],
                sy * ext[1] + orig[1],
                sz * ext[2] + orig[2],
                vo + 20,
            )
        };
        let (u, vt) = if full_uv {
            (read_f32_le(ser, uv_off), read_f32_le(ser, uv_off + 4))
        } else {
            let ub = u16::from_le_bytes([ser[uv_off], ser[uv_off + 1]]);
            let vb = u16::from_le_bytes([ser[uv_off + 2], ser[uv_off + 3]]);
            (f16_to_f32(ub), f16_to_f32(vb))
        };
        positions.push([px, py, pz]);
        normals.push(n);
        uvs.push([u, vt]);
    }

    // 2. Locate LOD0 Sections + MultiSizeIndexContainer strictly inside `[props_end .. vb_off]`.
    let mut sections: Vec<MeshSection> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for off in (props_end + 32)..vb_off.saturating_sub(32) {
        let scnt = read_u32_le(ser, off);
        if !(1..=12).contains(&scnt) {
            continue;
        }
        let mut found_ib = false;
        for sstride in [13usize, 12, 14, 16, 20, 24, 28, 32] {
            let sec_end = off + 4 + (scnt as usize) * sstride;
            if sec_end + 9 > vb_off {
                continue;
            }
            let mut ok = true;
            let mut next_base = 0u32;
            let mut cand_secs = Vec::with_capacity(scnt as usize);
            for s in 0..scnt as usize {
                let so = off + 4 + s * sstride;
                let mat = u16::from_le_bytes([ser[so], ser[so + 1]]);
                let chk = u16::from_le_bytes([ser[so + 2], ser[so + 3]]);
                let base = read_u32_le(ser, so + 4);
                let ntri = read_u32_le(ser, so + 8);
                if mat > 16 || chk > 16 || base != next_base || ntri == 0 || ntri > 100_000 {
                    ok = false;
                    break;
                }
                cand_secs.push(MeshSection {
                    index_start: base,
                    index_count: ntri * 3,
                    material_index: mat,
                    role: classify_material_role(upk, ser, props_end, mat),
                });
                next_base = base + ntri * 3;
            }
            if !ok || next_base < 300 {
                continue;
            }

            // Right at `sec_end` (or within 8 bytes) sits MultiSizeIndexContainer:
            // (data_type_size: u8, elem_size: u32, elem_count: u32, indices...)
            for ib_pad in 0..=8 {
                let ib = sec_end + ib_pad;
                if ib + 9 > vb_off {
                    break;
                }
                let dsize = ser[ib] as usize;
                let ie_sz = read_u32_le(ser, ib + 1) as usize;
                let ie_cnt = read_u32_le(ser, ib + 5) as usize;
                if (dsize == 2 || dsize == 4)
                    && ie_sz == dsize
                    && ie_cnt == next_base as usize
                    && ib + 9 + ie_sz * ie_cnt <= vb_off
                {
                    let mut parsed_idx = Vec::with_capacity(ie_cnt);
                    let mut all_in_range = true;
                    let idx_base = ib + 9;
                    for k in 0..ie_cnt {
                        let v_idx = if dsize == 2 {
                            u16::from_le_bytes([ser[idx_base + k * 2], ser[idx_base + k * 2 + 1]]) as u32
                        } else {
                            read_u32_le(ser, idx_base + k * 4)
                        };
                        if v_idx as usize >= vert_count {
                            all_in_range = false;
                            break;
                        }
                        parsed_idx.push(v_idx);
                    }
                    if all_in_range {
                        sections = cand_secs;
                        indices = parsed_idx;
                        found_ib = true;
                        break;
                    }
                }
            }
            if found_ib {
                break;
            }
        }
        if !indices.is_empty() {
            break;
        }
    }

    // Fallback: locate any MultiSizeIndexContainer before `vb_off` whose indices fit `0..vert_count`
    if indices.is_empty() {
        for ib in (props_end + 32)..vb_off.saturating_sub(16) {
            let dsize = ser[ib] as usize;
            if dsize != 2 && dsize != 4 {
                continue;
            }
            let ie_sz = read_u32_le(ser, ib + 1) as usize;
            let ie_cnt = read_u32_le(ser, ib + 5) as usize;
            if ie_sz == dsize && (600..=300_000).contains(&ie_cnt) && ie_cnt % 3 == 0 {
                let end = ib + 9 + ie_sz * ie_cnt;
                if end <= vb_off {
                    let mut parsed = Vec::with_capacity(ie_cnt);
                    let mut valid = true;
                    let mut max_seen = 0u32;
                    for k in 0..ie_cnt {
                        let vi = if dsize == 2 {
                            u16::from_le_bytes([ser[ib + 9 + k * 2], ser[ib + 10 + k * 2]]) as u32
                        } else {
                            read_u32_le(ser, ib + 9 + k * 4)
                        };
                        if vi as usize >= vert_count {
                            valid = false;
                            break;
                        }
                        max_seen = max_seen.max(vi);
                        parsed.push(vi);
                    }
                    if valid && (max_seen as usize) * 2 >= vert_count {
                        sections = vec![MeshSection {
                            index_start: 0,
                            index_count: ie_cnt as u32,
                            material_index: 0,
                            role: "skin".into(),
                        }];
                        indices = parsed;
                        break;
                    }
                }
            }
        }
    }

    if indices.is_empty() {
        return Err("Could not locate LOD0 triangle index buffer in SkeletalMesh".into());
    }

    let mut mesh = CarMesh3D {
        body_name: body_name.to_string(),
        positions,
        normals,
        uvs,
        indices,
        sections,
        bounds_min: [0.0; 3],
        bounds_max: [0.0; 3],
    };
    mesh.recompute_bounds();
    Ok(mesh)
}

/// Extracts LOD0 `CarMesh3D` from a UE3 `StaticMesh` export (`PositionVertexBuffer` + `VertexBuffer` + `IndexBuffer`).
pub fn extract_static_mesh_export(upk: &UnpackedUpk, exp_idx: usize, label: &str) -> Result<CarMesh3D, String> {
    let exp = upk.exports.get(exp_idx).ok_or("Invalid StaticMesh export index")?;
    if exp.serial_offset + exp.serial_size > upk.file_bytes.len() || exp.serial_size < 128 {
        return Err("StaticMesh export too small".into());
    }
    let ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let mut props_end = 4usize;
    for st in (0..32).step_by(4) {
        let (ep, pr, ok) = parse_property_stream(upk, ser, st);
        if ok && !pr.is_empty() {
            props_end = ep;
            break;
        }
    }

    // Locate PositionVertexBuffer: (Stride=12, NumVertices=N, ElemSize=12, ElemCount=N)
    let mut pos_vb: Option<(usize, usize)> = None;
    for off in props_end..ser.len().saturating_sub(32) {
        let s1 = read_u32_le(ser, off);
        let n1 = read_u32_le(ser, off + 4) as usize;
        let s2 = read_u32_le(ser, off + 8);
        let n2 = read_u32_le(ser, off + 12) as usize;
        if s1 == 12 && s2 == 12 && n1 == n2 && (24..=120_000).contains(&n1) && off + 16 + n1 * 12 <= ser.len() {
            pos_vb = Some((off, n1));
            break;
        }
    }
    let (p_off, nverts) = pos_vb.ok_or("StaticMesh PositionVertexBuffer not found")?;
    let mut positions = Vec::with_capacity(nverts);
    let p_base = p_off + 16;
    for v in 0..nverts {
        let vo = p_base + v * 12;
        positions.push([read_f32_le(ser, vo), read_f32_le(ser, vo + 4), read_f32_le(ser, vo + 8)]);
    }

    // Locate Tangent+UV VertexBuffer immediately after PositionVertexBuffer (`p_end ..`)
    let p_end = p_base + nverts * 12;
    let mut normals = vec![[0.0, 0.0, 1.0]; nverts];
    let mut uvs = vec![[0.0, 0.0]; nverts];
    let mut uv_end = p_end;
    for off in p_end..(p_end + 64).min(ser.len().saturating_sub(24)) {
        let esz = read_u32_le(ser, off) as usize;
        let ecnt = read_u32_le(ser, off + 4) as usize;
        if ecnt == nverts && (12..=48).contains(&esz) && off + 8 + esz * nverts <= ser.len() {
            let full_uv = off >= 4 && read_u32_le(ser, off - 4) == 1;
            let vbase = off + 8;
            for v in 0..nverts {
                let vo = vbase + v * esz;
                normals[v] = unpack_ue3_normal(&ser[vo + 4..vo + 8]);
                if esz >= 12 {
                    let (u, vt) = if full_uv && esz >= 16 {
                        (read_f32_le(ser, vo + 8), read_f32_le(ser, vo + 12))
                    } else {
                        let ub = u16::from_le_bytes([ser[vo + 8], ser[vo + 9]]);
                        let vb = u16::from_le_bytes([ser[vo + 10], ser[vo + 11]]);
                        (f16_to_f32(ub), f16_to_f32(vb))
                    };
                    uvs[v] = [u, vt];
                }
            }
            uv_end = vbase + esz * nverts;
            break;
        }
    }

    // Locate RawIndexBuffer (`ElemSize = 2 | 4`, `ElemCount = M`, `M % 3 == 0`) after `uv_end`
    let mut indices = Vec::new();
    for off in uv_end..ser.len().saturating_sub(16) {
        let esz = read_u32_le(ser, off) as usize;
        let ecnt = read_u32_le(ser, off + 4) as usize;
        if (esz == 2 || esz == 4) && (36..=300_000).contains(&ecnt) && ecnt % 3 == 0 {
            let end = off + 8 + esz * ecnt;
            if end <= ser.len() {
                let mut cand = Vec::with_capacity(ecnt);
                let mut ok = true;
                for k in 0..ecnt {
                    let vi = if esz == 2 {
                        u16::from_le_bytes([ser[off + 8 + k * 2], ser[off + 9 + k * 2]]) as u32
                    } else {
                        read_u32_le(ser, off + 8 + k * 4)
                    };
                    if vi as usize >= nverts {
                        ok = false;
                        break;
                    }
                    cand.push(vi);
                }
                if ok {
                    indices = cand;
                    break;
                }
            }
        }
    }
    if indices.is_empty() {
        return Err("StaticMesh IndexBuffer not found".into());
    }

    let sec = MeshSection {
        index_start: 0,
        index_count: indices.len() as u32,
        material_index: 0,
        role: "skin".into(),
    };
    let mut mesh = CarMesh3D {
        body_name: label.to_string(),
        positions,
        normals,
        uvs,
        indices,
        sections: vec![sec],
        bounds_min: [0.0; 3],
        bounds_max: [0.0; 3],
    };
    mesh.recompute_bounds();
    Ok(mesh)
}

/// Resolves a car label or body package name (`"Octane"`, `"Fennec"`, `"Dominus"`, `"Breakout"`, or `<pkg>.upk`)
/// and loads its 3D `CarMesh3D` (cached as `.rlmesh` in `Downloads\RL Swapper\Cache\Meshes\`).
pub fn load_car_body_mesh(cooked_dir: &Path, car_or_pkg: &str) -> Result<CarMesh3D, String> {
    let pkg_name = if car_or_pkg.to_lowercase().ends_with(".upk") {
        car_or_pkg.to_string()
    } else {
        match car_or_pkg.to_lowercase().as_str() {
            "fennec" => "body_grain_SF.upk".into(),
            "dominus" => "Body_MuscleCar_SF.upk".into(),
            "breakout" => "Body_Force_SF.upk".into(),
            "backfire" => "Body_Backfire_SF.upk".into(),
            _ => "Body_Octane_SF.upk".into(),
        }
    };

    let stem = pkg_name
        .trim_end_matches(".upk")
        .trim_end_matches(".UPK")
        .to_lowercase();
    let cache_path = get_swapper_hub_dir().join("Cache").join("Meshes").join(format!("{}.rlmesh", stem));
    if cache_path.is_file() {
        if let Ok(raw) = fs::read(&cache_path) {
            if let Ok(m) = CarMesh3D::decode_binary(&raw) {
                return Ok(m);
            }
        }
    }

    let live_p = cooked_dir.join(&pkg_name);
    let src_p = pristine_source_path_or_live(&live_p);
    if !src_p.is_file() {
        return Err(format!("Body package not found: {}", src_p.display()));
    }

    let (upk, _) = unpack_upk_from_disk(&src_p)?;

    // Prefer the SkeletalMesh referenced by non-Dev `ProductAsset_Body_TA.Mesh`, falling back to largest SkeletalMesh
    let mut target_sk_idx: Option<usize> = None;
    for exp in &upk.exports {
        if upk.export_class_name(exp) == "ProductAsset_Body_TA"
            && !upk.resolve_name(exp.object_name).to_lowercase().ends_with("_dev")
        {
            let props = find_export_properties(&upk, exp, &upk.file_bytes);
            if let Some(mp) = props.iter().find(|p| p.name == "Mesh" && p.tag_type == "ObjectProperty" && p.size == 4) {
                let obj = read_i32_le(&upk.file_bytes, exp.serial_offset + mp.value_offset);
                if obj > 0 {
                    let idx0 = (obj - 1) as usize;
                    if idx0 < upk.exports.len() && upk.export_class_name(&upk.exports[idx0]) == "SkeletalMesh" {
                        target_sk_idx = Some(idx0);
                        break;
                    }
                }
            }
        }
    }
    if target_sk_idx.is_none() {
        target_sk_idx = upk
            .exports
            .iter()
            .enumerate()
            .filter(|(_, e)| upk.export_class_name(e) == "SkeletalMesh")
            .max_by_key(|(_, e)| e.serial_size)
            .map(|(i, _)| i);
    }

    let mesh = if let Some(sk_i) = target_sk_idx {
        extract_skeletal_mesh_export(&upk, sk_i, car_or_pkg)?
    } else if let Some((sm_i, _)) = upk
        .exports
        .iter()
        .enumerate()
        .filter(|(_, e)| upk.export_class_name(e) == "StaticMesh")
        .max_by_key(|(_, e)| e.serial_size)
    {
        extract_static_mesh_export(&upk, sm_i, car_or_pkg)?
    } else {
        return Err(format!("No 3D mesh export found inside {}", pkg_name));
    };

    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&cache_path, mesh.encode_binary());
    Ok(mesh)
}

// ── Software Z-Buffer 3D Car Renderer (Orbit Camera + 10 Finishes + Window Wrap) ──

#[inline]
fn sample_rgba_bilinear(img: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return [1.0, 1.0, 1.0, 1.0];
    }
    let uf = u.rem_euclid(1.0) * (w.saturating_sub(1) as f32);
    let vf = v.rem_euclid(1.0) * (h.saturating_sub(1) as f32);
    let x0 = (uf.floor() as u32).min(w - 1);
    let y0 = (vf.floor() as u32).min(h - 1);
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = uf - x0 as f32;
    let fy = vf - y0 as f32;
    let p00 = img.get_pixel(x0, y0).0;
    let p10 = img.get_pixel(x1, y0).0;
    let p01 = img.get_pixel(x0, y1).0;
    let p11 = img.get_pixel(x1, y1).0;
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    let mut out = [0.0f32; 4];
    for c in 0..4 {
        out[c] = (p00[c] as f32 * w00 + p10[c] as f32 * w10 + p01[c] as f32 * w01 + p11[c] as f32 * w11) / 255.0;
    }
    out
}

/// Renders an interactive 3D car viewport (`dim x dim`) using 2x2 SSAA software z-buffering,
/// applying the chosen `DecalPaintFinish`, `primary_rgb`, `accent_rgb`, `decal_img`, `mask_img`, and `cover_glass`.
pub fn render_car_mesh_3d_preview(
    mesh: &CarMesh3D,
    decal_img: Option<&RgbaImage>,
    mask_img: Option<&RgbaImage>,
    primary_rgb: [u8; 3],
    accent_rgb: [u8; 3],
    finish: DecalPaintFinish,
    cover_glass: bool,
    yaw_deg: f32,
    pitch_deg: f32,
    zoom: f32,
    dim: u32,
) -> RgbaImage {
    let out_dim = dim.clamp(96, 512);
    // Use 2x2 SSAA up to 480 internal pixels for crisp edges with sub-12ms CPU cost
    let ss = if out_dim <= 280 { 2u32 } else { 1u32 };
    let rw = (out_dim * ss) as usize;
    let rh = (out_dim * ss) as usize;

    let mut color_buf = vec![[0u8, 0u8, 0u8, 255u8]; rw * rh];
    // Pure OLED pitch-black studio backdrop with subtle horizon hairline
    let horizon_y = (rh * 62) / 100;
    for x in 0..rw {
        if x % 6 < 3 {
            color_buf[horizon_y * rw + x] = [18, 22, 28, 255];
        }
    }
    let mut zbuf = vec![f32::INFINITY; rw * rh];

    let cx = 0.5 * (mesh.bounds_min[0] + mesh.bounds_max[0]);
    let cy = 0.5 * (mesh.bounds_min[1] + mesh.bounds_max[1]);
    let cz = 0.5 * (mesh.bounds_min[2] + mesh.bounds_max[2]);
    let dx = (mesh.bounds_max[0] - mesh.bounds_min[0]).max(1.0);
    let dy = (mesh.bounds_max[1] - mesh.bounds_min[1]).max(1.0);
    let dz = (mesh.bounds_max[2] - mesh.bounds_min[2]).max(1.0);
    let radius = 0.5 * (dx * dx + dy * dy + dz * dz).sqrt().max(10.0);

    // Unreal coordinates: +X forward, +Y right, +Z up.
    let yaw = yaw_deg.to_radians();
    let pitch = pitch_deg.clamp(-75.0, 75.0).to_radians();
    let cam_dist = radius * (2.65 / zoom.clamp(0.45, 3.0));
    let cam_pos = [
        cam_dist * pitch.cos() * yaw.cos(),
        cam_dist * pitch.cos() * yaw.sin(),
        cam_dist * pitch.sin(),
    ];

    // Orthonormal camera basis looking at origin (0,0,0)
    let mut fwd = [-cam_pos[0], -cam_pos[1], -cam_pos[2]];
    let flen = (fwd[0] * fwd[0] + fwd[1] * fwd[1] + fwd[2] * fwd[2]).sqrt().max(1e-5);
    fwd = [fwd[0] / flen, fwd[1] / flen, fwd[2] / flen];
    let world_up = [0.0f32, 0.0, 1.0];
    let mut right = [
        fwd[1] * world_up[2] - fwd[2] * world_up[1],
        fwd[2] * world_up[0] - fwd[0] * world_up[2],
        fwd[0] * world_up[1] - fwd[1] * world_up[0],
    ];
    let rlen = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt().max(1e-5);
    right = [right[0] / rlen, right[1] / rlen, right[2] / rlen];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];

    let fov_scale = 1.48f32;
    let half_w = rw as f32 * 0.5;
    let half_h = rh as f32 * 0.5;

    // Pre-transform vertices once
    let v_cnt = mesh.positions.len();
    let mut proj = vec![[0.0f32; 4]; v_cnt]; // [sx, sy, depth, valid>0]
    let mut view_dir = vec![[0.0f32; 3]; v_cnt];
    for i in 0..v_cnt {
        let p = [
            mesh.positions[i][0] - cx,
            mesh.positions[i][1] - cy,
            mesh.positions[i][2] - cz,
        ];
        let rel = [p[0] - cam_pos[0], p[1] - cam_pos[1], p[2] - cam_pos[2]];
        let vz = rel[0] * fwd[0] + rel[1] * fwd[1] + rel[2] * fwd[2];
        if vz <= radius * 0.08 {
            proj[i][3] = -1.0;
            continue;
        }
        let vx = rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2];
        let vy = rel[0] * up[0] + rel[1] * up[1] + rel[2] * up[2];
        let inv_z = fov_scale / vz;
        let sx = half_w + vx * inv_z * half_w;
        let sy = half_h - vy * inv_z * half_h;
        proj[i] = [sx, sy, vz, 1.0];

        let vd = [-rel[0], -rel[1], -rel[2]];
        let vdl = (vd[0] * vd[0] + vd[1] * vd[1] + vd[2] * vd[2]).sqrt().max(1e-5);
        view_dir[i] = [vd[0] / vdl, vd[1] / vdl, vd[2] / vdl];
    }

    let prim = [
        primary_rgb[0] as f32 / 255.0,
        primary_rgb[1] as f32 / 255.0,
        primary_rgb[2] as f32 / 255.0,
    ];
    let acc = [
        accent_rgb[0] as f32 / 255.0,
        accent_rgb[1] as f32 / 255.0,
        accent_rgb[2] as f32 / 255.0,
    ];
    let (rough, metal, spec_str, pearl_shift, _) = finish.shader_profile();
    let shininess = ((1.0 - rough).max(0.05) * 68.0).max(2.0);
    let key_light = {
        let l = [0.46f32, -0.42, 0.78];
        let ln = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / ln, l[1] / ln, l[2] / ln]
    };

    for sec in &mesh.sections {
        let is_skin = sec.role == "skin" || sec.material_index == 0 || cover_glass;
        let start = sec.index_start as usize;
        let end = (start + sec.index_count as usize).min(mesh.indices.len());
        for tri in (start..end).step_by(3) {
            if tri + 2 >= end {
                break;
            }
            let i0 = mesh.indices[tri] as usize;
            let i1 = mesh.indices[tri + 1] as usize;
            let i2 = mesh.indices[tri + 2] as usize;
            if i0 >= v_cnt || i1 >= v_cnt || i2 >= v_cnt {
                continue;
            }
            let (p0, p1, p2) = (proj[i0], proj[i1], proj[i2]);
            if p0[3] < 0.0 || p1[3] < 0.0 || p2[3] < 0.0 {
                continue;
            }
            let area2 = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
            if area2.abs() < 0.25 {
                continue;
            }
            let inv_area = 1.0 / area2;

            let min_x = p0[0].min(p1[0]).min(p2[0]).floor().max(0.0) as usize;
            let max_x = p0[0].max(p1[0]).max(p2[0]).ceil().min((rw - 1) as f32) as usize;
            let min_y = p0[1].min(p1[1]).min(p2[1]).floor().max(0.0) as usize;
            let max_y = p0[1].max(p1[1]).max(p2[1]).ceil().min((rh - 1) as f32) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            let uv0 = mesh.uvs[i0];
            let uv1 = mesh.uvs[i1];
            let uv2 = mesh.uvs[i2];
            let n0 = mesh.normals[i0];
            let n1 = mesh.normals[i1];
            let n2 = mesh.normals[i2];
            let vd0 = view_dir[i0];

            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = ((p1[0] - fx) * (p2[1] - fy) - (p1[1] - fy) * (p2[0] - fx)) * inv_area;
                    let w1 = ((p2[0] - fx) * (p0[1] - fy) - (p2[1] - fy) * (p0[0] - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let z = w0 * p0[2] + w1 * p1[2] + w2 * p2[2];
                    let pidx = py * rw + px;
                    if z >= zbuf[pidx] {
                        continue;
                    }
                    zbuf[pidx] = z;

                    let mut nx = w0 * n0[0] + w1 * n1[0] + w2 * n2[0];
                    let mut ny = w0 * n0[1] + w1 * n1[1] + w2 * n2[1];
                    let mut nz = w0 * n0[2] + w1 * n1[2] + w2 * n2[2];
                    let nl = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
                    nx /= nl;
                    ny /= nl;
                    nz /= nl;
                    // Double-sided normal flip toward camera
                    let ndotv_raw = nx * vd0[0] + ny * vd0[1] + nz * vd0[2];
                    if ndotv_raw < 0.0 {
                        nx = -nx;
                        ny = -ny;
                        nz = -nz;
                    }
                    let ndotv = ndotv_raw.abs().clamp(0.0, 1.0);
                    let ndotl = (nx * key_light[0] + ny * key_light[1] + nz * key_light[2]).max(0.0);

                    let base_col = if is_skin {
                        let u = w0 * uv0[0] + w1 * uv1[0] + w2 * uv2[0];
                        let v = w0 * uv0[1] + w1 * uv1[1] + w2 * uv2[1];
                        let mut c = prim;
                        if let Some(d_im) = decal_img {
                            let s = sample_rgba_bilinear(d_im, u, v);
                            let a = if let Some(m_im) = mask_img {
                                let m = sample_rgba_bilinear(m_im, u, v);
                                // Red = primary paint, Alpha = decal sticker opacity
                                let ac_mix = m[1].clamp(0.0, 1.0);
                                c = [
                                    prim[0] * (1.0 - ac_mix) + acc[0] * ac_mix,
                                    prim[1] * (1.0 - ac_mix) + acc[1] * ac_mix,
                                    prim[2] * (1.0 - ac_mix) + acc[2] * ac_mix,
                                ];
                                s[3].max(m[3])
                            } else {
                                s[3]
                            };
                            c = [
                                c[0] * (1.0 - a) + s[0] * a,
                                c[1] * (1.0 - a) + s[1] * a,
                                c[2] * (1.0 - a) + s[2] * a,
                            ];
                        }
                        if pearl_shift > 0.01 {
                            let fresnel = (1.0 - ndotv).powi(2) * pearl_shift;
                            c = [
                                c[0] * (1.0 - fresnel) + acc[0] * fresnel,
                                c[1] * (1.0 - fresnel) + acc[1] * fresnel,
                                c[2] * (1.0 - fresnel) + acc[2] * fresnel,
                            ];
                        }
                        c
                    } else {
                        // Dark chassis & window trim
                        [0.085, 0.092, 0.112]
                    };

                    let (r_out, g_out, b_out) = if finish == DecalPaintFinish::Toon && is_skin {
                        let band = if ndotl > 0.62 {
                            1.05
                        } else if ndotl > 0.25 {
                            0.72
                        } else {
                            0.38
                        };
                        let rim = if ndotv < 0.22 { 0.18 } else { 1.0 };
                        (base_col[0] * band * rim, base_col[1] * band * rim, base_col[2] * band * rim)
                    } else {
                        let hemi = 0.24 + 0.12 * (nz * 0.5 + 0.5);
                        let diff = hemi + (0.78 - 0.35 * metal) * ndotl;
                        let hx = key_light[0] + vd0[0];
                        let hy = key_light[1] + vd0[1];
                        let hz = key_light[2] + vd0[2];
                        let hl = (hx * hx + hy * hy + hz * hz).sqrt().max(1e-5);
                        let ndoth = ((nx * hx + ny * hy + nz * hz) / hl).max(0.0);
                        let spec = ndoth.powf(shininess) * spec_str;
                        let spec_tint = if metal > 0.5 {
                            [
                                0.35 + 0.65 * base_col[0],
                                0.35 + 0.65 * base_col[1],
                                0.35 + 0.65 * base_col[2],
                            ]
                        } else {
                            [1.0, 1.0, 1.0]
                        };
                        (
                            base_col[0] * diff + spec * spec_tint[0],
                            base_col[1] * diff + spec * spec_tint[1],
                            base_col[2] * diff + spec * spec_tint[2],
                        )
                    };

                    color_buf[pidx] = [
                        (r_out.clamp(0.0, 1.0) * 255.0) as u8,
                        (g_out.clamp(0.0, 1.0) * 255.0) as u8,
                        (b_out.clamp(0.0, 1.0) * 255.0) as u8,
                        255,
                    ];
                }
            }
        }
    }

    let raw_img = RgbaImage::from_fn(rw as u32, rh as u32, |x, y| {
        Rgba(color_buf[(y as usize) * rw + (x as usize)])
    });
    if ss > 1 {
        imageops::resize(&raw_img, out_dim, out_dim, FilterType::Triangle)
    } else {
        raw_img
    }
}

// ── Orthographic 3D Sticker Projection & `.rldecal` Design Format ────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StickerProjectionView {
    Top,
    Left,
    Right,
    Front,
    Back,
}

impl StickerProjectionView {
    pub const ALL: [Self; 5] = [Self::Top, Self::Left, Self::Right, Self::Front, Self::Back];

    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Roof & Hood",
            Self::Left => "Left Side",
            Self::Right => "Right Side",
            Self::Front => "Front",
            Self::Back => "Rear",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecalStickerSpec {
    pub view: StickerProjectionView,
    pub offset_x: f32, // -1.0 .. 1.0
    pub offset_y: f32, // -1.0 .. 1.0
    pub scale: f32,    // 0.1 .. 2.5
    pub rotation_deg: f32,
    pub mirror_other_side: bool,
    pub image_png_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecalDesignFile {
    pub format: String, // "rldecal"
    pub version: u32,
    pub name: String,
    pub body: String,
    pub finish: String,
    #[serde(default)]
    pub cover_glass: bool,
    pub base_color: [u8; 3],
    pub accent_color: [u8; 3],
    #[serde(default)]
    pub use_gradient: bool,
    #[serde(default)]
    pub gradient_angle_deg: f32,
    #[serde(default)]
    pub skin_png_b64: Option<String>,
    #[serde(default)]
    pub stickers: Vec<DecalStickerSpec>,
}

/// Projects a 2D `sticker` onto `mesh`'s UV layout (`uv_canvas`, e.g. 1024x1024) from an orthographic 3D view.
pub fn bake_orthographic_sticker_onto_uv(
    mesh: &CarMesh3D,
    uv_canvas: &mut RgbaImage,
    sticker: &RgbaImage,
    view: StickerProjectionView,
    offset_x: f32,
    offset_y: f32,
    scale: f32,
    rotation_deg: f32,
    mirror_other_side: bool,
) {
    let cw = uv_canvas.width() as usize;
    let ch = uv_canvas.height() as usize;
    if cw == 0 || ch == 0 || mesh.positions.is_empty() {
        return;
    }

    let passes = if mirror_other_side && matches!(view, StickerProjectionView::Left | StickerProjectionView::Right) {
        vec![
            view,
            if view == StickerProjectionView::Left {
                StickerProjectionView::Right
            } else {
                StickerProjectionView::Left
            },
        ]
    } else {
        vec![view]
    };

    let bmin = mesh.bounds_min;
    let bmax = mesh.bounds_max;
    let mid = [
        0.5 * (bmin[0] + bmax[0]),
        0.5 * (bmin[1] + bmax[1]),
        0.5 * (bmin[2] + bmax[2]),
    ];
    let half = [
        0.5 * (bmax[0] - bmin[0]).max(1.0),
        0.5 * (bmax[1] - bmin[1]).max(1.0),
        0.5 * (bmax[2] - bmin[2]).max(1.0),
    ];

    let rot = rotation_deg.to_radians();
    let (cos_r, sin_r) = (rot.cos(), rot.sin());
    let inv_sc = 1.0 / scale.clamp(0.10, 4.0);

    for cur_view in passes {
        let proj_point = |p: [f32; 3], n: [f32; 3]| -> Option<(f32, f32)> {
            // Normal dot check so sticker only hits triangles facing the projector
            let facing = match cur_view {
                StickerProjectionView::Top => n[2],
                StickerProjectionView::Left => -n[1],
                StickerProjectionView::Right => n[1],
                StickerProjectionView::Front => n[0],
                StickerProjectionView::Back => -n[0],
            };
            if facing < 0.08 {
                return None;
            }
            let (nx, ny) = match cur_view {
                StickerProjectionView::Top => ((p[1] - mid[1]) / half[1], -(p[0] - mid[0]) / half[0]),
                StickerProjectionView::Left => ((p[0] - mid[0]) / half[0], -(p[2] - mid[2]) / half[2]),
                StickerProjectionView::Right => (-(p[0] - mid[0]) / half[0], -(p[2] - mid[2]) / half[2]),
                StickerProjectionView::Front => ((p[1] - mid[1]) / half[1], -(p[2] - mid[2]) / half[2]),
                StickerProjectionView::Back => (-(p[1] - mid[1]) / half[1], -(p[2] - mid[2]) / half[2]),
            };
            let dx = (nx - offset_x) * inv_sc;
            let dy = (ny - offset_y) * inv_sc;
            let rx = dx * cos_r - dy * sin_r;
            let ry = dx * sin_r + dy * cos_r;
            Some((rx * 0.5 + 0.5, ry * 0.5 + 0.5))
        };

        let v_cnt = mesh.positions.len();
        for sec in &mesh.sections {
            if sec.role != "skin" && sec.material_index != 0 {
                continue;
            }
            let s0 = sec.index_start as usize;
            let s1 = (s0 + sec.index_count as usize).min(mesh.indices.len());
            for tri in (s0..s1).step_by(3) {
                if tri + 2 >= s1 {
                    break;
                }
                let i0 = mesh.indices[tri] as usize;
                let i1 = mesh.indices[tri + 1] as usize;
                let i2 = mesh.indices[tri + 2] as usize;
                if i0 >= v_cnt || i1 >= v_cnt || i2 >= v_cnt {
                    continue;
                }
                let avg_n = [
                    (mesh.normals[i0][0] + mesh.normals[i1][0] + mesh.normals[i2][0]) / 3.0,
                    (mesh.normals[i0][1] + mesh.normals[i1][1] + mesh.normals[i2][1]) / 3.0,
                    (mesh.normals[i0][2] + mesh.normals[i1][2] + mesh.normals[i2][2]) / 3.0,
                ];
                let (Some(st0), Some(st1), Some(st2)) = (
                    proj_point(mesh.positions[i0], avg_n),
                    proj_point(mesh.positions[i1], avg_n),
                    proj_point(mesh.positions[i2], avg_n),
                ) else {
                    continue;
                };
                if (st0.0 < 0.0 && st1.0 < 0.0 && st2.0 < 0.0)
                    || (st0.0 > 1.0 && st1.0 > 1.0 && st2.0 > 1.0)
                    || (st0.1 < 0.0 && st1.1 < 0.0 && st2.1 < 0.0)
                    || (st0.1 > 1.0 && st1.1 > 1.0 && st2.1 > 1.0)
                {
                    continue;
                }

                // Rasterize triangle in UV canvas space
                let u0 = [mesh.uvs[i0][0].rem_euclid(1.0) * cw as f32, mesh.uvs[i0][1].rem_euclid(1.0) * ch as f32];
                let u1 = [mesh.uvs[i1][0].rem_euclid(1.0) * cw as f32, mesh.uvs[i1][1].rem_euclid(1.0) * ch as f32];
                let u2 = [mesh.uvs[i2][0].rem_euclid(1.0) * cw as f32, mesh.uvs[i2][1].rem_euclid(1.0) * ch as f32];
                // Skip UV seam-wrapping triangles
                if (u0[0] - u1[0]).abs() > cw as f32 * 0.45
                    || (u1[0] - u2[0]).abs() > cw as f32 * 0.45
                    || (u0[1] - u1[1]).abs() > ch as f32 * 0.45
                    || (u1[1] - u2[1]).abs() > ch as f32 * 0.45
                {
                    continue;
                }
                let area = (u1[0] - u0[0]) * (u2[1] - u0[1]) - (u1[1] - u0[1]) * (u2[0] - u0[0]);
                if area.abs() < 0.1 {
                    continue;
                }
                let inv_a = 1.0 / area;
                let min_x = u0[0].min(u1[0]).min(u2[0]).floor().max(0.0) as usize;
                let max_x = u0[0].max(u1[0]).max(u2[0]).ceil().min((cw - 1) as f32) as usize;
                let min_y = u0[1].min(u1[1]).min(u2[1]).floor().max(0.0) as usize;
                let max_y = u0[1].max(u1[1]).max(u2[1]).ceil().min((ch - 1) as f32) as usize;

                for py in min_y..=max_y {
                    let fy = py as f32 + 0.5;
                    for px in min_x..=max_x {
                        let fx = px as f32 + 0.5;
                        let w0 = ((u1[0] - fx) * (u2[1] - fy) - (u1[1] - fy) * (u2[0] - fx)) * inv_a;
                        let w1 = ((u2[0] - fx) * (u0[1] - fy) - (u2[1] - fy) * (u0[0] - fx)) * inv_a;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 {
                            continue;
                        }
                        let su = w0 * st0.0 + w1 * st1.0 + w2 * st2.0;
                        let sv = w0 * st0.1 + w1 * st1.1 + w2 * st2.1;
                        if !(0.0..=1.0).contains(&su) || !(0.0..=1.0).contains(&sv) {
                            continue;
                        }
                        let spx = sample_rgba_bilinear(sticker, su, sv);
                        let sa = spx[3];
                        if sa <= 0.01 {
                            continue;
                        }
                        let dst = uv_canvas.get_pixel(px as u32, py as u32).0;
                        let da = dst[3] as f32 / 255.0;
                        let inv = 1.0 - sa;
                        let out_a = sa + da * inv;
                        if out_a > 1e-5 {
                            uv_canvas.put_pixel(
                                px as u32,
                                py as u32,
                                Rgba([
                                    (((spx[0] * sa + (dst[0] as f32 / 255.0) * da * inv) / out_a) * 255.0)
                                        .round()
                                        .clamp(0.0, 255.0) as u8,
                                    (((spx[1] * sa + (dst[1] as f32 / 255.0) * da * inv) / out_a) * 255.0)
                                        .round()
                                        .clamp(0.0, 255.0) as u8,
                                    (((spx[2] * sa + (dst[2] as f32 / 255.0) * da * inv) / out_a) * 255.0)
                                        .round()
                                        .clamp(0.0, 255.0) as u8,
                                    (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
                                ]),
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_binary_roundtrip_and_f16_conversion() {
        assert!((f16_to_f32(0x3C00) - 1.0).abs() < 1e-6);
        assert!((f16_to_f32(0xBC00) + 1.0).abs() < 1e-6);
        assert_eq!(f16_to_f32(0x0000), 0.0);

        let mut mesh = CarMesh3D {
            body_name: "Octane".into(),
            positions: vec![[-10.0, -5.0, 0.0], [10.0, -5.0, 0.0], [0.0, 10.0, 4.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.1, 0.2], [0.9, 0.2], [0.5, 0.8]],
            indices: vec![0, 1, 2],
            sections: vec![MeshSection {
                index_start: 0,
                index_count: 3,
                material_index: 0,
                role: "skin".into(),
            }],
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
        };
        mesh.recompute_bounds();
        let encoded = mesh.encode_binary();
        assert_eq!(&encoded[0..4], b"RL3D");

        let decoded = CarMesh3D::decode_binary(&encoded).unwrap();
        assert_eq!(decoded.body_name, "Octane");
        assert_eq!(decoded.positions, mesh.positions);
        assert_eq!(decoded.uvs, mesh.uvs);
        assert_eq!(decoded.indices, vec![0, 1, 2]);
        assert_eq!(decoded.sections, mesh.sections);

        let img = render_car_mesh_3d_preview(
            &decoded,
            None,
            None,
            [30, 90, 220],
            [250, 200, 40],
            DecalPaintFinish::AnodizedPearl,
            false,
            35.0,
            18.0,
            1.0,
            128,
        );
        assert_eq!(img.dimensions(), (128, 128));
    }

    #[test]
    fn decode_binary_rejects_mismatched_vertex_count_and_buffer_sizes() {
        let fake_hdr = serde_json::json!({
            "version": 1,
            "body_name": "Corrupt",
            "vertex_count": 999999u32,
            "index_count": 3u32,
            "pos_bytes": 12u32,
            "norm_bytes": 12u32,
            "uv_bytes": 8u32,
            "idx_bytes": 12u32,
            "sections": []
        });
        let hdr_bytes = serde_json::to_vec(&fake_hdr).unwrap();
        let mut raw = Vec::new();
        raw.extend_from_slice(b"RL3D");
        raw.extend_from_slice(&1u32.to_le_bytes());
        raw.extend_from_slice(&(hdr_bytes.len() as u32).to_le_bytes());
        raw.extend_from_slice(&hdr_bytes);
        while raw.len() % 4 != 0 {
            raw.push(0);
        }
        raw.extend_from_slice(&[0u8; 44]);
        assert!(CarMesh3D::decode_binary(&raw).is_err());
    }
}
