//! Universal surgical ExportTable rewiring, item swapper, hitbox tags, health checker & RL auto-discovery.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::package::*;
#[allow(unused_imports)]
use super::backup::*;
#[allow(unused_imports)]
use super::props_and_paint::*;

// ── Universal Surgical ExportTable Rewiring & Item Package Swapper ─────────

pub(super) fn ue3_split_fname(text: &str) -> (String, i32) {
    if let Some((base, suffix)) = text.rsplit_once('_') {
        if !base.is_empty()
            && suffix.chars().all(|c| c.is_ascii_digit())
            && (suffix == "0" || !suffix.starts_with('0'))
        {
            if let Ok(num) = suffix.parse::<i32>() {
                return (base.to_string(), num + 1);
            }
        }
    }
    (text.to_string(), 0)
}

pub(super) fn serialize_name_entry(name: &str, flags: u64) -> Vec<u8> {
    if name.is_ascii() {
        let raw = name.as_bytes();
        let mut out = Vec::with_capacity(4 + raw.len() + 1 + 8);
        out.extend_from_slice(&((raw.len() as i32) + 1).to_le_bytes());
        out.extend_from_slice(raw);
        out.push(0);
        out.extend_from_slice(&flags.to_le_bytes());
        out
    } else {
        let mut u16s: Vec<u16> = name.encode_utf16().collect();
        u16s.push(0);
        let mut out = Vec::with_capacity(4 + u16s.len() * 2 + 8);
        out.extend_from_slice(&(-(u16s.len() as i32)).to_le_bytes());
        for w in u16s {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&flags.to_le_bytes());
        out
    }
}

/// Reads the target UPK's own decrypted ExportTable so every segment's exact `(base_name, stored_instance)`
/// matches Rocket League's cooked asset path bit-for-bit.
pub fn extract_target_fnames_from_upk(
    target_pristine_path: &Path,
    target_key: &[u8; 32],
    target_asset_path: &str,
    target_pkg_stem: &str,
) -> (Vec<(String, i32)>, (String, i32)) {
    let fallback_chain: Vec<(String, i32)> = target_asset_path
        .split('.')
        .filter(|s| !s.is_empty())
        .map(ue3_split_fname)
        .collect();
    let fallback_sf = ue3_split_fname(target_pkg_stem);
    let Ok(raw) = fs::read(target_pristine_path) else {
        return (fallback_chain, fallback_sf);
    };
    extract_target_fnames_from_bytes(&raw, target_key, target_asset_path, target_pkg_stem)
}

pub fn extract_target_fnames_from_bytes(
    raw: &[u8],
    target_key: &[u8; 32],
    target_asset_path: &str,
    target_pkg_stem: &str,
) -> (Vec<(String, i32)>, (String, i32)) {
    let fallback_chain: Vec<(String, i32)> = target_asset_path
        .split('.')
        .filter(|s| !s.is_empty())
        .map(ue3_split_fname)
        .collect();
    let fallback_sf = ue3_split_fname(target_pkg_stem);

    let Ok(pfx) = parse_upk_prefix(raw) else {
        return (fallback_chain, fallback_sf);
    };
    let enc_sz = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_al = (enc_sz + 15) & !15;
    if enc_sz == 0 || pfx.name_offset + enc_al > raw.len() {
        return (fallback_chain, fallback_sf);
    }
    let eb = &raw[pfx.name_offset..pfx.name_offset + enc_al];
    let plain = if let Some(nonce) = pfx.ctr_nonce {
        aes_ctr_crypt(target_key, &nonce, eb)
    } else {
        aes_ecb_decrypt(target_key, eb)
    };
    let hdr = &plain[..enc_sz.min(plain.len())];
    if pfx.compressed_chunks_offset + 8 > hdr.len() {
        return (fallback_chain, fallback_sf);
    }
    let num_c = read_i32_le(hdr, pfx.compressed_chunks_offset);
    let u0 = read_i32_le(hdr, pfx.compressed_chunks_offset + 4) as usize;
    if num_c < 1 || u0 != pfx.depends_offset {
        return (fallback_chain, fallback_sf);
    }

    // Walk NameTable
    let mut names_list = Vec::with_capacity(pfx.name_count);
    let mut npos = 0usize;
    for _ in 0..pfx.name_count {
        let Some((nm, next_p)) = read_fstring_at(hdr, npos) else {
            return (fallback_chain, fallback_sf);
        };
        if next_p + 8 > hdr.len() {
            return (fallback_chain, fallback_sf);
        }
        names_list.push(nm);
        npos = next_p + 8;
    }

    // Walk ImportTable
    let ci = pfx.import_offset.saturating_sub(pfx.name_offset);
    let ce = pfx.export_offset.saturating_sub(pfx.name_offset);
    let cd = pfx.depends_offset.saturating_sub(pfx.name_offset);
    if ci > ce || ce > cd || cd > hdr.len() {
        return (fallback_chain, fallback_sf);
    }
    let imp_cnt = (ce - ci) / 28;
    let mut imp_names = Vec::with_capacity(imp_cnt);
    for i in 0..imp_cnt {
        let off = ci + i * 28;
        let on_i = read_i32_le(hdr, off + 20) as usize;
        imp_names.push(names_list.get(on_i).cloned().unwrap_or_default());
    }

    // Walk ExportTable
    struct LiteExp {
        cls_name: String,
        outer: i32,
        base: String,
        inst: i32,
        fmt: String,
    }
    let mut exps = Vec::with_capacity(pfx.export_count);
    let mut epos = ce;
    for _ in 0..pfx.export_count {
        if epos + 52 > cd {
            break;
        }
        let cls_i = read_i32_le(hdr, epos);
        let out_i = read_i32_le(hdr, epos + 8);
        let nm_i = read_i32_le(hdr, epos + 12) as usize;
        let inst_i = read_i32_le(hdr, epos + 16);
        let nc = read_i32_le(hdr, epos + 48).max(0) as usize;
        let cname = if cls_i < 0 {
            imp_names.get((cls_i.unsigned_abs().saturating_sub(1)) as usize).cloned().unwrap_or_default()
        } else {
            "Class".to_string()
        };
        let base = names_list.get(nm_i).cloned().unwrap_or_default();
        let fmt = if inst_i > 0 {
            format!("{}_{}", base, inst_i - 1)
        } else {
            base.clone()
        };
        exps.push(LiteExp { cls_name: cname, outer: out_i, base, inst: inst_i, fmt });
        epos += 52 + nc * 4 + 20;
    }

    let path_and_chain = |idx1: usize| -> (String, Vec<(String, i32)>) {
        let mut pts_s = Vec::new();
        let mut pts_f = Vec::new();
        let mut cur = idx1 as i32;
        for _ in 0..16 {
            if cur <= 0 || (cur as usize) > exps.len() {
                break;
            }
            let e = &exps[(cur - 1) as usize];
            pts_s.push(e.fmt.clone());
            pts_f.push((e.base.clone(), e.inst));
            cur = e.outer;
        }
        pts_s.reverse();
        pts_f.reverse();
        (pts_s.join("."), pts_f)
    };

    let t_low = target_asset_path.to_lowercase();
    let mut matched = None;
    for i in 0..exps.len() {
        let (fp, ch) = path_and_chain(i + 1);
        let fpl = fp.to_lowercase();
        if fpl == t_low && !fpl.starts_with("productslots.") {
            matched = Some(ch);
            break;
        }
    }
    if matched.is_none() {
        for i in 0..exps.len() {
            let (fp, ch) = path_and_chain(i + 1);
            if fp.to_lowercase() == t_low {
                matched = Some(ch);
                break;
            }
        }
    }
    if matched.is_none() {
        let cands: Vec<Vec<(String, i32)>> = exps
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let c = e.cls_name.to_lowercase();
                if c.starts_with("productasset_") && !c.starts_with("productassetreference") {
                    let (fp, ch) = path_and_chain(i + 1);
                    if !fp.to_lowercase().starts_with("productslots.") {
                        return Some(ch);
                    }
                }
                None
            })
            .collect();
        if cands.len() == 1 {
            matched = Some(cands.into_iter().next().unwrap());
        }
    }

    let mut sf_fname = fallback_sf;
    let stem_low = target_pkg_stem.to_lowercase();
    for e in &exps {
        if e.cls_name.eq_ignore_ascii_case("package") && e.outer == 0 && e.fmt.to_lowercase() == stem_low {
            sf_fname = (e.base.clone(), e.inst);
            break;
        }
    }

    (matched.unwrap_or(fallback_chain), sf_fname)
}

#[derive(Clone)]
pub(super) struct RewireExp {
    pub(super) idx1: i32,
    pub(super) cls_i: i32,
    pub(super) out_i: i32,
    pub(super) nm_i: usize,
    pub(super) inst_i: i32,
    pub(super) obj_flags: u64,
    pub(super) serial_sz: i32,
    pub(super) serial_off: i64,
    pub(super) exp_flags: i32,
    pub(super) raw: Vec<u8>,
}

/// Surgically rewires donor's `ProductAsset_*_TA` export & `Core.Package` outer chain inside decrypted `header`
/// to match `target_chain` and `target_sf_fname`.
pub(super) fn rewire_header_surgical(
    header: &[u8],
    import_off: usize,
    export_off: usize,
    depends_off: usize,
    name_count: usize,
    import_count: usize,
    export_count: usize,
    compressed_chunks_offset: usize,
    donor_asset_path: &str,
    donor_pkg_stem: &str,
    target_chain: &[(String, i32)],
    target_sf_fname: &(String, i32),
    chunk_stride: usize,
) -> Result<(Vec<u8>, isize, usize, usize, usize, usize, usize, usize), String> {
    if target_chain.is_empty() {
        return Err("Target AssetPath cannot be empty".into());
    }

    // Walk existing NameTable
    let mut names_list = Vec::with_capacity(name_count + 8);
    let mut name_flags_list = Vec::with_capacity(name_count + 8);
    let mut npos = 0usize;
    for _ in 0..name_count {
        let Some((nm, next_p)) = read_fstring_at(header, npos) else {
            return Err("NameTable truncated during surgical rewire".into());
        };
        if next_p + 8 > import_off {
            return Err("NameTable overran ImportTable".into());
        }
        names_list.push(nm);
        name_flags_list.push(read_i64_le(header, next_p) as u64);
        npos = next_p + 8;
    }
    let nt_end = npos;
    let nt_tail = &header[nt_end..import_off];
    let mut extra_nt = Vec::new();

    let orig_imp_count = import_count.min((export_off.saturating_sub(import_off)) / 28);
    let imp_bytes_len = orig_imp_count * 28;
    let mut imp_blob = header[import_off..import_off + imp_bytes_len].to_vec();
    let imp_tail = &header[import_off + imp_bytes_len..export_off];
    let mut new_imp_count = orig_imp_count;
    let mut imp_obj_names = Vec::with_capacity(orig_imp_count);
    let mut pkg_import_cls_idx: Option<i32> = None;
    for i in 0..orig_imp_count {
        let off = i * 28;
        let cn_n = read_i32_le(&imp_blob, off + 8) as usize;
        let on_n = read_i32_le(&imp_blob, off + 20) as usize;
        let on_i = read_i32_le(&imp_blob, off + 24);
        let on_base = names_list.get(on_n).map(|s| s.as_str()).unwrap_or("");
        let cn_base = names_list.get(cn_n).map(|s| s.as_str()).unwrap_or("");
        let on_fmt = if on_i > 0 {
            format!("{}_{}", on_base, on_i - 1)
        } else {
            on_base.to_string()
        };
        imp_obj_names.push(on_fmt);
        if pkg_import_cls_idx.is_none()
            && on_base.eq_ignore_ascii_case("package")
            && cn_base.eq_ignore_ascii_case("class")
        {
            pkg_import_cls_idx = Some(-((i + 1) as i32));
        }
    }

    // Parse ExportTable
    let mut exps = Vec::with_capacity(export_count + 4);
    let mut epos = export_off;
    for idx in 0..export_count {
        if epos + 52 > depends_off {
            return Err("ExportTable truncated before DependsOffset".into());
        }
        let cls_i = read_i32_le(header, epos);
        let out_i = read_i32_le(header, epos + 8);
        let nm_i = read_i32_le(header, epos + 12) as usize;
        let inst_i = read_i32_le(header, epos + 16);
        let obj_flags = read_i64_le(header, epos + 24) as u64;
        let serial_sz = read_i32_le(header, epos + 32);
        let serial_off = read_i64_le(header, epos + 36);
        let exp_flags = read_i32_le(header, epos + 44);
        let net_cnt = read_i32_le(header, epos + 48).max(0) as usize;
        let entry_len = 52 + net_cnt * 4 + 20;
        if epos + entry_len > depends_off {
            return Err("ExportTable entry overran DependsOffset".into());
        }
        exps.push(RewireExp {
            idx1: (idx + 1) as i32,
            cls_i,
            out_i,
            nm_i,
            inst_i,
            obj_flags,
            serial_sz,
            serial_off,
            exp_flags,
            raw: header[epos..epos + entry_len].to_vec(),
        });
        epos += entry_len;
    }
    let exp_tail = &header[epos..depends_off];

    let fmt_exp_name = |names: &[String], nm_i: usize, inst_i: i32| -> String {
        let base = names.get(nm_i).map(|s| s.as_str()).unwrap_or("");
        if inst_i > 0 {
            format!("{}_{}", base, inst_i - 1)
        } else {
            base.to_string()
        }
    };
    let cls_name_of = |exps: &[RewireExp], names: &[String], cls_i: i32| -> String {
        if cls_i < 0 {
            imp_obj_names.get((cls_i.unsigned_abs().saturating_sub(1)) as usize).cloned().unwrap_or_default()
        } else if cls_i == 0 {
            "Class".to_string()
        } else if let Some(e) = exps.get((cls_i - 1) as usize) {
            fmt_exp_name(names, e.nm_i, e.inst_i)
        } else {
            String::new()
        }
    };
    let full_exp_path = |exps: &[RewireExp], names: &[String], idx1: i32| -> String {
        let mut pts = Vec::new();
        let mut cur = idx1;
        for _ in 0..16 {
            if cur <= 0 || (cur as usize) > exps.len() {
                break;
            }
            let e = &exps[(cur - 1) as usize];
            pts.push(fmt_exp_name(names, e.nm_i, e.inst_i));
            cur = e.out_i;
        }
        pts.reverse();
        pts.join(".")
    };

    // Locate donor ProductAsset_*_TA export
    let donor_low = donor_asset_path.to_lowercase();
    let mut donor_pa_idx: Option<usize> = None;
    for i in 0..exps.len() {
        let fp = full_exp_path(&exps, &names_list, exps[i].idx1).to_lowercase();
        if fp == donor_low && !fp.starts_with("productslots.") {
            donor_pa_idx = Some(i);
            break;
        }
    }
    if donor_pa_idx.is_none() {
        for i in 0..exps.len() {
            if full_exp_path(&exps, &names_list, exps[i].idx1).to_lowercase() == donor_low {
                donor_pa_idx = Some(i);
                break;
            }
        }
    }
    if donor_pa_idx.is_none() {
        let donor_leaf = donor_asset_path.split('.').next_back().unwrap_or("").to_lowercase();
        let pa_cands: Vec<usize> = (0..exps.len())
            .filter(|&i| {
                let cn = cls_name_of(&exps, &names_list, exps[i].cls_i).to_lowercase();
                cn.starts_with("productasset_")
                    && !cn.starts_with("productassetreference")
                    && !full_exp_path(&exps, &names_list, exps[i].idx1)
                        .to_lowercase()
                        .starts_with("productslots.")
            })
            .collect();
        donor_pa_idx = pa_cands
            .iter()
            .copied()
            .find(|&i| fmt_exp_name(&names_list, exps[i].nm_i, exps[i].inst_i).to_lowercase() == donor_leaf)
            .or_else(|| pa_cands.first().copied());
    }
    let Some(donor_pa_pos) = donor_pa_idx else {
        return Err(format!("Could not locate donor ProductAsset export '{}'", donor_asset_path));
    };

    let default_name_flags = name_flags_list
        .get(exps[donor_pa_pos].nm_i)
        .copied()
        .unwrap_or(0x0007_0010_0000_0000);

    pub(super) fn ensure_fname(
        names_list: &mut Vec<String>,
        extra_nt: &mut Vec<u8>,
        default_name_flags: u64,
        base_str: &str,
        stored_inst: i32,
    ) -> (usize, i32) {
        let low = base_str.to_lowercase();
        if let Some(pos) = names_list.iter().position(|n| n.to_lowercase() == low) {
            return (pos, stored_inst);
        }
        extra_nt.extend_from_slice(&serialize_name_entry(base_str, default_name_flags));
        names_list.push(base_str.to_string());
        (names_list.len() - 1, stored_inst)
    }

    // Template Core.Package export (8- or 12-byte None stub)
    let donor_out = exps[donor_pa_pos].out_i;
    let tpl_pkg = if donor_out > 0 && (donor_out as usize) <= exps.len() {
        let c = &exps[(donor_out - 1) as usize];
        if cls_name_of(&exps, &names_list, c.cls_i).eq_ignore_ascii_case("package")
            && c.serial_sz >= 8
            && c.serial_off > 0
        {
            Some((c.cls_i, c.obj_flags, c.serial_sz, c.serial_off, c.exp_flags))
        } else {
            None
        }
    } else {
        None
    }
    .or_else(|| {
        exps.iter().find_map(|c| {
            if cls_name_of(&exps, &names_list, c.cls_i).eq_ignore_ascii_case("package")
                && c.serial_sz >= 8
                && c.serial_off > 0
            {
                Some((c.cls_i, c.obj_flags, c.serial_sz, c.serial_off, c.exp_flags))
            } else {
                None
            }
        })
    });

    // Walk donor PA's root Package export (`out_i == 0`). Only rename it in-place when it owns
    // `donor_pa_pos` exclusively (no sibling exports or cross-package imports).
    // Preserving a shared donor root Package (e.g. `Package body_grain` when swapping Octane -> Fennec)
    // keeps `body_grain.FXActor`, `body_grain.Body_Grain_SK`, and `IMP: body_grain.Body_Grain_BoostConeMesh_SM`
    // at their exact native paths so `Startup.upk`'s `Parent_Boost_Mesh` matches `CarTypePath = 'body_grain.FXActor'`
    // instead of wrongly applying `Body_Octane.FXActor`'s single right-side boost cone override onto the Fennec.
    let mut donor_root_pos: Option<usize> = None;
    {
        let mut cur = exps[donor_pa_pos].out_i;
        for _ in 0..8 {
            if cur <= 0 || (cur as usize) > exps.len() {
                break;
            }
            let pos = (cur - 1) as usize;
            if exps[pos].out_i == 0 && cls_name_of(&exps, &names_list, exps[pos].cls_i).eq_ignore_ascii_case("package") {
                let d_root_nm = fmt_exp_name(&names_list, exps[pos].nm_i, exps[pos].inst_i).to_lowercase();
                let d_stem_base = donor_pkg_stem
                    .to_lowercase()
                    .trim_end_matches("_sf")
                    .to_string();
                let d_pa_top = donor_asset_path
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                if (d_root_nm == d_stem_base || d_root_nm == d_pa_top) && !d_root_nm.is_empty() {
                    let ridx1 = exps[pos].idx1;
                    let donor_pa_idx1 = exps[donor_pa_pos].idx1;
                    let has_other_exp = exps.iter().any(|e| e.idx1 != donor_pa_idx1 && e.out_i == ridx1);
                    let has_any_imp = (0..new_imp_count).any(|k| read_i32_le(&imp_blob, k * 28 + 16) == ridx1);
                    // A standalone decal owns its material and texture exports.
                    // Moving only its product leaves the original donor skin
                    // registered twice when both packages are loaded.
                    let standalone_skin = d_root_nm.starts_with("skin_")
                        && target_chain.first().is_some_and(|(root, _)| root.to_ascii_lowercase().starts_with("skin_"))
                        && cls_name_of(&exps, &names_list, exps[donor_pa_pos].cls_i)
                            .eq_ignore_ascii_case("ProductAsset_Skin_TA")
                        && !exps.iter().any(|e| e.idx1 != donor_pa_idx1
                            && cls_name_of(&exps, &names_list, e.cls_i).starts_with("ProductAsset_"));
                    if standalone_skin || (!has_other_exp && !has_any_imp) {
                        donor_root_pos = Some(pos);
                    }
                }
                break;
            }
            cur = exps[pos].out_i;
        }
    }

    // Preserve external Startup.upk / cross-package FObjectImports whose outer_index pointed to a
    // donor root Package export before it was renamed in-place (e.g. Fennec's boost cone mesh
    // `IMP: body_grain.Body_Grain_BoostConeMesh_SM` when swapping Octane -> Fennec). Without this,
    // renaming `EXP[Package body_grain]` to `Body_Octane` would silently mutate that import into
    // non-existent `Body_Octane.Body_Grain_BoostConeMesh_SM`, breaking boost cone visuals in-game.
    fn reparent_imports_under_renamed_root(
        renamed_root_idx1: i32,
        old_root_nm_i: usize,
        old_root_inst_i: i32,
        exps: &[RewireExp],
        names_list: &mut Vec<String>,
        extra_nt: &mut Vec<u8>,
        default_name_flags: u64,
        imp_blob: &mut Vec<u8>,
        new_imp_count: &mut usize,
    ) {
        let scan_count = *new_imp_count;
        for imp_i in 0..scan_count {
            let cur_out = read_i32_le(imp_blob, imp_i * 28 + 16);
            if cur_out <= 0 {
                continue;
            }
            let mut chain: Vec<(usize, i32)> = Vec::new();
            let mut cur = cur_out;
            let mut hits_root = false;
            for _ in 0..16 {
                if cur == renamed_root_idx1 {
                    chain.push((old_root_nm_i, old_root_inst_i));
                    hits_root = true;
                    break;
                }
                if cur <= 0 || (cur as usize) > exps.len() {
                    break;
                }
                let e = &exps[(cur - 1) as usize];
                chain.push((e.nm_i, e.inst_i));
                cur = e.out_i;
            }
            if !hits_root {
                continue;
            }
            chain.reverse();
            let (core_nm_i, _) = ensure_fname(names_list, extra_nt, default_name_flags, "Core", 0);
            let (pkg_nm_i, _) = ensure_fname(names_list, extra_nt, default_name_flags, "Package", 0);
            let mut parent_imp_idx: i32 = 0;
            for (seg_nm_i, seg_inst_i) in chain {
                let seg_name_low = names_list.get(seg_nm_i).map(|s| s.to_lowercase()).unwrap_or_default();
                let existing = (0..*new_imp_count).find_map(|k| {
                    let off = k * 28;
                    let c_pkg = read_i32_le(imp_blob, off) as usize;
                    let c_nm = read_i32_le(imp_blob, off + 8) as usize;
                    let k_out = read_i32_le(imp_blob, off + 16);
                    let o_nm = read_i32_le(imp_blob, off + 20) as usize;
                    let o_inst = read_i32_le(imp_blob, off + 24);
                    if k_out == parent_imp_idx
                        && o_inst == seg_inst_i
                        && names_list.get(o_nm).map(|s| s.to_lowercase()) == Some(seg_name_low.clone())
                        && names_list.get(c_nm).is_some_and(|s| s.eq_ignore_ascii_case("package"))
                        && names_list.get(c_pkg).is_some_and(|s| s.eq_ignore_ascii_case("core"))
                    {
                        Some(-((k + 1) as i32))
                    } else {
                        None
                    }
                });
                if let Some(found_imp) = existing {
                    parent_imp_idx = found_imp;
                } else {
                    let mut rec = [0u8; 28];
                    write_i32_le(&mut rec, 0, core_nm_i as i32);
                    write_i32_le(&mut rec, 4, 0);
                    write_i32_le(&mut rec, 8, pkg_nm_i as i32);
                    write_i32_le(&mut rec, 12, 0);
                    write_i32_le(&mut rec, 16, parent_imp_idx);
                    write_i32_le(&mut rec, 20, seg_nm_i as i32);
                    write_i32_le(&mut rec, 24, seg_inst_i);
                    imp_blob.extend_from_slice(&rec);
                    *new_imp_count += 1;
                    parent_imp_idx = -(*new_imp_count as i32);
                }
            }
            write_i32_le(imp_blob, imp_i * 28 + 16, parent_imp_idx);
        }
    }

    // Build/reuse Core.Package outer chain
    let mut cur_outer = 0i32;
    for (seg_idx, (seg_base, seg_inst)) in target_chain[..target_chain.len() - 1].iter().enumerate() {
        let found = exps.iter().find_map(|e| {
            if cls_name_of(&exps, &names_list, e.cls_i).eq_ignore_ascii_case("package")
                && e.out_i == cur_outer
                && names_list.get(e.nm_i).map(|s| s.to_lowercase()) == Some(seg_base.to_lowercase())
                && e.inst_i == *seg_inst
            {
                Some(e.idx1)
            } else {
                None
            }
        });
        if let Some(existing_idx1) = found {
            cur_outer = existing_idx1;
        } else if seg_idx == 0
            && donor_root_pos.is_some()
            && !seg_base.eq_ignore_ascii_case("archetypes")
            && !seg_base.eq_ignore_ascii_case("engine")
        {
            let rpos = donor_root_pos.unwrap();
            let old_root_idx1 = exps[rpos].idx1;
            let old_root_nm_i = exps[rpos].nm_i;
            let old_root_inst_i = exps[rpos].inst_i;
            let (seg_nm_i, seg_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, seg_base, *seg_inst);
            let name_changed = old_root_nm_i != seg_nm_i || old_root_inst_i != seg_inst_i;
            exps[rpos].nm_i = seg_nm_i;
            exps[rpos].inst_i = seg_inst_i;
            write_i32_le(&mut exps[rpos].raw, 12, seg_nm_i as i32);
            write_i32_le(&mut exps[rpos].raw, 16, seg_inst_i);
            if name_changed {
                reparent_imports_under_renamed_root(
                    old_root_idx1,
                    old_root_nm_i,
                    old_root_inst_i,
                    &exps,
                    &mut names_list,
                    &mut extra_nt,
                    default_name_flags,
                    &mut imp_blob,
                    &mut new_imp_count,
                );
            }
            cur_outer = exps[rpos].idx1;
        } else {
            let (seg_nm_i, seg_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, seg_base, *seg_inst);
            let fallback_pkg_cls = if let Some(ci) = pkg_import_cls_idx {
                ci
            } else {
                let (core_ni, _) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, "Core", 0);
                let (class_ni, _) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, "Class", 0);
                let (pkg_ni, _) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, "Package", 0);
                let mut raw_imp = [0u8; 28];
                write_i32_le(&mut raw_imp, 0, core_ni as i32);
                write_i32_le(&mut raw_imp, 8, class_ni as i32);
                write_i32_le(&mut raw_imp, 20, pkg_ni as i32);
                imp_blob.extend_from_slice(&raw_imp);
                new_imp_count += 1;
                let ci = -(new_imp_count as i32);
                pkg_import_cls_idx = Some(ci);
                ci
            };
            let (p_cls, p_oflags, p_ssz, p_soff, p_eflags) = tpl_pkg.unwrap_or((
                fallback_pkg_cls,
                0x0007_0004_0000_0000,
                exps[donor_pa_pos].serial_sz.min(8),
                exps[donor_pa_pos].serial_off,
                1,
            ));
            let p_pflags: i32 = if cur_outer == 0 { 0x2000_0005 } else { 0 };
            let mut raw_pkg = vec![0u8; 72];
            write_i32_le(&mut raw_pkg, 0, p_cls);
            write_i32_le(&mut raw_pkg, 8, cur_outer);
            write_i32_le(&mut raw_pkg, 12, seg_nm_i as i32);
            write_i32_le(&mut raw_pkg, 16, seg_inst_i);
            raw_pkg[24..32].copy_from_slice(&p_oflags.to_le_bytes());
            write_i32_le(&mut raw_pkg, 32, p_ssz);
            write_i64_le(&mut raw_pkg, 36, p_soff);
            write_i32_le(&mut raw_pkg, 44, p_eflags);
            write_i32_le(&mut raw_pkg, 68, p_pflags);
            let new_idx1 = (exps.len() + 1) as i32;
            exps.push(RewireExp {
                idx1: new_idx1,
                cls_i: p_cls,
                out_i: cur_outer,
                nm_i: seg_nm_i,
                inst_i: seg_inst_i,
                obj_flags: p_oflags,
                serial_sz: p_ssz,
                serial_off: p_soff,
                exp_flags: p_eflags,
                raw: raw_pkg,
            });
            cur_outer = new_idx1;
        }
    }

    // Evict sibling shadow exports matching target leaf path
    let (leaf_base, leaf_inst) = &target_chain[target_chain.len() - 1];
    let (leaf_nm_i, leaf_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, leaf_base, *leaf_inst);
    let donor_pa_idx1 = exps[donor_pa_pos].idx1;
    for i in 0..exps.len() {
        if exps[i].idx1 != donor_pa_idx1
            && exps[i].out_i == cur_outer
            && names_list.get(exps[i].nm_i).map(|s| s.to_lowercase()) == Some(leaf_base.to_lowercase())
            && exps[i].inst_i == leaf_inst_i
        {
            let ev_str = format!("__swapped_shadow_{}", exps[i].idx1);
            let (ev_nm_i, ev_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, &ev_str, 0);
            exps[i].nm_i = ev_nm_i;
            exps[i].inst_i = ev_inst_i;
            write_i32_le(&mut exps[i].raw, 12, ev_nm_i as i32);
            write_i32_le(&mut exps[i].raw, 16, ev_inst_i);
        }
    }

    // Rewire donor ProductAsset_*_TA export
    exps[donor_pa_pos].out_i = cur_outer;
    exps[donor_pa_pos].nm_i = leaf_nm_i;
    exps[donor_pa_pos].inst_i = leaf_inst_i;
    write_i32_le(&mut exps[donor_pa_pos].raw, 8, cur_outer);
    write_i32_le(&mut exps[donor_pa_pos].raw, 12, leaf_nm_i as i32);
    write_i32_le(&mut exps[donor_pa_pos].raw, 16, leaf_inst_i);

    // Rewire donor root _SF Package export if target root _SF Package isn't already present
    let (sf_base, sf_inst) = target_sf_fname;
    let sf_exists = exps.iter().any(|e| {
        cls_name_of(&exps, &names_list, e.cls_i).eq_ignore_ascii_case("package")
            && e.out_i == 0
            && names_list.get(e.nm_i).map(|s| s.to_lowercase()) == Some(sf_base.to_lowercase())
            && e.inst_i == *sf_inst
    });
    if !sf_exists {
        let dstem_low = donor_pkg_stem.to_lowercase();
        let mut renamed_sf = false;
        for i in 0..exps.len() {
            if cls_name_of(&exps, &names_list, exps[i].cls_i).eq_ignore_ascii_case("package")
                && exps[i].out_i == 0
                && fmt_exp_name(&names_list, exps[i].nm_i, exps[i].inst_i).to_lowercase() == dstem_low
            {
                let old_sf_idx1 = exps[i].idx1;
                let sf_owns_children = exps.iter().any(|e| e.idx1 != old_sf_idx1 && e.out_i == old_sf_idx1);
                if sf_owns_children {
                    break;
                }
                let old_sf_nm_i = exps[i].nm_i;
                let old_sf_inst_i = exps[i].inst_i;
                let (sf_nm_i, sf_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, sf_base, *sf_inst);
                let name_changed = old_sf_nm_i != sf_nm_i || old_sf_inst_i != sf_inst_i;
                exps[i].nm_i = sf_nm_i;
                exps[i].inst_i = sf_inst_i;
                write_i32_le(&mut exps[i].raw, 12, sf_nm_i as i32);
                write_i32_le(&mut exps[i].raw, 16, sf_inst_i);
                if name_changed {
                    reparent_imports_under_renamed_root(
                        old_sf_idx1,
                        old_sf_nm_i,
                        old_sf_inst_i,
                        &exps,
                        &mut names_list,
                        &mut extra_nt,
                        default_name_flags,
                        &mut imp_blob,
                        &mut new_imp_count,
                    );
                }
                renamed_sf = true;
                break;
            }
        }
        if !renamed_sf && !sf_base.is_empty() {
            if let Some((p_cls, p_oflags, p_ssz, p_soff, p_eflags)) = tpl_pkg {
                let (sf_nm_i, sf_inst_i) = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, sf_base, *sf_inst);
                let mut raw_pkg = vec![0u8; 72];
                write_i32_le(&mut raw_pkg, 0, p_cls);
                write_i32_le(&mut raw_pkg, 8, 0);
                write_i32_le(&mut raw_pkg, 12, sf_nm_i as i32);
                write_i32_le(&mut raw_pkg, 16, sf_inst_i);
                raw_pkg[24..32].copy_from_slice(&p_oflags.to_le_bytes());
                write_i32_le(&mut raw_pkg, 32, p_ssz);
                write_i64_le(&mut raw_pkg, 36, p_soff);
                write_i32_le(&mut raw_pkg, 44, p_eflags);
                write_i32_le(&mut raw_pkg, 68, 0x2000_0005);
                let new_idx1 = (exps.len() + 1) as i32;
                exps.push(RewireExp {
                    idx1: new_idx1,
                    cls_i: p_cls,
                    out_i: 0,
                    nm_i: sf_nm_i,
                    inst_i: sf_inst_i,
                    obj_flags: p_oflags,
                    serial_sz: p_ssz,
                    serial_off: p_soff,
                    exp_flags: p_eflags,
                    raw: raw_pkg,
                });
            }
        }
    }

    // Stamp an invisible, zero-impact NameTable marker so every surgically swapped UPK is structurally identifiable
    let _ = ensure_fname(&mut names_list, &mut extra_nt, default_name_flags, "RLSwapperMod", 0);

    let new_nt_len = nt_end + extra_nt.len() + nt_tail.len();
    let new_import_rel = new_nt_len;
    let new_export_rel = new_import_rel + imp_blob.len() + imp_tail.len();
    let exp_bytes_len: usize = exps.iter().map(|e| e.raw.len()).sum::<usize>() + exp_tail.len();
    let new_depends_rel = new_export_rel + exp_bytes_len;
    let header_delta = new_depends_rel as isize - depends_off as isize;

    if header_delta != 0 {
        for e in &mut exps {
            if e.serial_off > 0 {
                let updated = (e.serial_off as isize + header_delta) as i64;
                e.serial_off = updated;
                write_i64_le(&mut e.raw, 36, updated);
            }
        }
    }

    let mut beyond = header[depends_off..].to_vec();
    if header_delta != 0 {
        let c_rel_is = compressed_chunks_offset as isize - depends_off as isize;
        if c_rel_is >= 0 {
            let c_rel = c_rel_is as usize;
            if c_rel + 4 <= beyond.len() {
                let num_chunks = read_i32_le(&beyond, c_rel).clamp(0, 512) as usize;
                for i in 0..num_chunks {
                    let e_off = c_rel + 4 + i * chunk_stride;
                    if e_off + chunk_stride > beyond.len() {
                        break;
                    }
                    let u_off = read_i64_le(&beyond, e_off);
                    write_i64_le(&mut beyond, e_off, (u_off as isize + header_delta) as i64);
                }
            }
        }
    }

    let mut new_hdr = Vec::with_capacity(new_depends_rel + beyond.len());
    new_hdr.extend_from_slice(&header[..nt_end]);
    new_hdr.extend_from_slice(&extra_nt);
    new_hdr.extend_from_slice(nt_tail);
    new_hdr.extend_from_slice(&imp_blob);
    new_hdr.extend_from_slice(imp_tail);
    for e in &exps {
        new_hdr.extend_from_slice(&e.raw);
    }
    new_hdr.extend_from_slice(exp_tail);
    new_hdr.extend_from_slice(&beyond);

    Ok((
        new_hdr,
        header_delta,
        names_list.len(),
        new_imp_count,
        exps.len(),
        new_import_rel,
        new_export_rel,
        new_depends_rel,
    ))
}

/// Applies surgical ExportTable rewiring + header capacity expansion + AES key re-encryption onto `donor_data`.
/// Reads the 16-byte `PackageGuid` from the unencrypted UPK prefix header if present.
pub fn extract_package_guid(raw: &[u8]) -> Option<[u8; 16]> {
    let pfx = parse_upk_prefix(raw).ok()?;
    let goff = pfx.import_export_guids_offset_off + 16;
    if goff + 16 <= raw.len() {
        let mut g = [0u8; 16];
        g.copy_from_slice(&raw[goff..goff + 16]);
        Some(g)
    } else {
        None
    }
}

/// Surgically rewires donor UPK to target `ProductAsset` + root packages while optionally adopting `target_guid`.
pub fn build_surgically_rewired_upk_with_guid(
    donor_data: &[u8],
    donor_key: &[u8; 32],
    output_key: &[u8; 32],
    donor_asset_path: &str,
    donor_pkg_stem: &str,
    target_chain: &[(String, i32)],
    target_sf_fname: &(String, i32),
    target_guid: Option<[u8; 16]>,
) -> Result<Vec<u8>, String> {
    let pfx = parse_upk_prefix(donor_data)?;
    let is_ctr = pfx.ctr_nonce.is_some();
    let chunk_stride = if pfx.licensee_version >= 33 || is_ctr { 36 } else { 24 };

    let name_off = pfx.name_offset;
    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(name_off);
    let enc_aligned = (enc_size + 15) & !15;
    if enc_size == 0 || name_off + enc_aligned > donor_data.len() {
        return Err("Invalid UPK header bounds in donor package".into());
    }
    let enc_block = &donor_data[name_off..name_off + enc_aligned];
    let plain_full = if let Some(nonce) = pfx.ctr_nonce {
        aes_ctr_crypt(donor_key, &nonce, enc_block)
    } else {
        aes_ecb_decrypt(donor_key, enc_block)
    };
    let header_plain = &plain_full[..enc_size];

    let import_rel = pfx.import_offset.saturating_sub(name_off);
    let export_rel = pfx.export_offset.saturating_sub(name_off);
    let depends_rel = pfx.depends_offset.saturating_sub(name_off);

    let (
        mut new_hdr,
        header_delta,
        new_name_count,
        new_import_count,
        new_export_count,
        new_import_rel,
        new_export_rel,
        new_depends_rel,
    ) = rewire_header_surgical(
        header_plain,
        import_rel,
        export_rel,
        depends_rel,
        pfx.name_count,
        pfx.import_count,
        pfx.export_count,
        pfx.compressed_chunks_offset,
        donor_asset_path,
        donor_pkg_stem,
        target_chain,
        target_sf_fname,
        chunk_stride,
    )?;

    let new_enc_aligned = (new_hdr.len() + 15) & !15;
    let size_growth = new_enc_aligned as isize - enc_aligned as isize;
    let avail_gap = (pfx.total_header_size.saturating_sub(name_off)) as isize - enc_aligned as isize;

    let extra_file_shift: isize = if size_growth > avail_gap || header_delta > pfx.garbage_size as isize {
        let needed = (size_growth - avail_gap).max(header_delta - pfx.garbage_size as isize).max(0) as usize;
        let shift = ((needed + 255) & !15) as isize;
        let c_off_hdr = (pfx.compressed_chunks_offset as isize + header_delta).max(0) as usize;
        if c_off_hdr + 4 <= new_hdr.len() {
            let num_chunks = read_i32_le(&new_hdr, c_off_hdr).clamp(0, 512) as usize;
            for i in 0..num_chunks {
                let e_off = c_off_hdr + 4 + i * chunk_stride;
                if e_off + chunk_stride > new_hdr.len() {
                    break;
                }
                let comp_off = read_i64_le(&new_hdr, e_off + 12);
                write_i64_le(&mut new_hdr, e_off + 12, (comp_off as isize + shift) as i64);
            }
        }
        shift
    } else {
        0
    };

    let c_off_final = (pfx.compressed_chunks_offset as isize + header_delta).max(0) as usize;
    let padded_len = new_enc_aligned;
    new_hdr.resize(padded_len, 0);

    let new_enc_block = if let Some(nonce) = pfx.ctr_nonce {
        aes_ctr_crypt(output_key, &nonce, &new_hdr)
    } else {
        aes_ecb_encrypt(output_key, &new_hdr)
    };

    // Splice prefix + new_enc_block + gap adjustment + chunk payloads
    let mut output = Vec::with_capacity((donor_data.len() as isize + extra_file_shift).max(0) as usize);
    let mut prefix = donor_data[..name_off].to_vec();

    if header_delta != 0
        || extra_file_shift != 0
        || new_name_count != pfx.name_count
        || new_import_count != pfx.import_count
        || new_export_count != pfx.export_count
    {
        if extra_file_shift != 0 {
            write_i32_le(&mut prefix, pfx.total_header_size_off, (pfx.total_header_size as isize + extra_file_shift) as i32);
        }
        write_i32_le(&mut prefix, pfx.name_count_off, new_name_count as i32);
        write_i32_le(&mut prefix, pfx.import_count_off, new_import_count as i32);
        write_i32_le(&mut prefix, pfx.export_count_off, new_export_count as i32);
        write_i32_le(&mut prefix, pfx.import_offset_off, (name_off + new_import_rel) as i32);
        write_i32_le(&mut prefix, pfx.export_offset_off, (name_off + new_export_rel) as i32);
        write_i32_le(&mut prefix, pfx.depends_offset_off, (name_off + new_depends_rel) as i32);
        let old_guids_off = read_i32_le(&prefix, pfx.import_export_guids_offset_off);
        if old_guids_off > 0 {
            write_i32_le(
                &mut prefix,
                pfx.import_export_guids_offset_off,
                (old_guids_off as isize + header_delta) as i32,
            );
        }
        let old_thumb_off = read_i32_le(&prefix, pfx.thumbnail_table_offset_off);
        if old_thumb_off > 0 {
            write_i32_le(
                &mut prefix,
                pfx.thumbnail_table_offset_off,
                (old_thumb_off as isize + header_delta) as i32,
            );
        }
        if pfx.generations_count > 0 {
            let last_gen = pfx.generations_entries_off + (pfx.generations_count - 1) * 12;
            if last_gen + 8 <= prefix.len() {
                write_i32_le(&mut prefix, last_gen, new_export_count as i32);
                write_i32_le(&mut prefix, last_gen + 4, new_name_count as i32);
            }
        }
        let new_comp_meta = pfx.compression_meta_off;
        if new_comp_meta + 8 <= prefix.len() {
            write_i32_le(
                &mut prefix,
                new_comp_meta,
                (pfx.garbage_size as isize + extra_file_shift - header_delta) as i32,
            );
            write_i32_le(
                &mut prefix,
                new_comp_meta + 4,
                c_off_final as i32,
            );
        }
    }
    if let Some(guid) = target_guid {
        let goff = pfx.import_export_guids_offset_off + 16;
        if goff + 16 <= prefix.len() {
            prefix[goff..goff + 16].copy_from_slice(&guid);
        }
    }

    output.extend_from_slice(&prefix);
    output.extend_from_slice(&new_enc_block[..new_enc_aligned]);

    let old_gap_start = name_off + enc_aligned;
    let old_gap_end = pfx.total_header_size;
    let new_gap_target_len = (old_gap_end as isize - old_gap_start as isize + (extra_file_shift - size_growth)).max(0) as usize;
    let clamped_gap_end = old_gap_end.min(donor_data.len());
    let existing_gap = if old_gap_start < clamped_gap_end {
        &donor_data[old_gap_start..clamped_gap_end]
    } else {
        &[]
    };
    if new_gap_target_len <= existing_gap.len() {
        output.extend_from_slice(&existing_gap[..new_gap_target_len]);
    } else {
        output.extend_from_slice(existing_gap);
        output.resize(output.len() + (new_gap_target_len - existing_gap.len()), 0);
    }

    output.extend_from_slice(&donor_data[clamped_gap_end..]);

    // Re-encrypt CTR chunks if needed
    if pfx.ctr_nonce.is_some() && output_key != donor_key && c_off_final + 4 <= new_hdr.len() {
        let num_chunks = read_i32_le(&new_hdr, c_off_final).clamp(0, 512) as usize;
        for i in 0..num_chunks {
            let e_off = c_off_final + 4 + i * 36;
            if e_off + 36 > new_hdr.len() {
                break;
            }
            let comp_off = read_i64_le(&new_hdr, e_off + 12).max(0) as usize;
            let comp_sz = read_i32_le(&new_hdr, e_off + 20).max(0) as usize;
            if comp_sz > 0 && comp_off + comp_sz <= output.len() {
                let mut chunk_nonce = [0u8; 12];
                chunk_nonce.copy_from_slice(&new_hdr[e_off + 24..e_off + 36]);
                let plain_ch = aes_ctr_crypt(donor_key, &chunk_nonce, &output[comp_off..comp_off + comp_sz]);
                let re_enc = aes_ctr_crypt(output_key, &chunk_nonce, &plain_ch);
                output[comp_off..comp_off + comp_sz].copy_from_slice(&re_enc);
            }
        }
    }

    Ok(output)
}

/// Surgically rewires donor UPK to target `ProductAsset` + root packages.
pub fn build_surgically_rewired_upk(
    donor_data: &[u8],
    donor_key: &[u8; 32],
    output_key: &[u8; 32],
    donor_asset_path: &str,
    donor_pkg_stem: &str,
    target_chain: &[(String, i32)],
    target_sf_fname: &(String, i32),
) -> Result<Vec<u8>, String> {
    build_surgically_rewired_upk_with_guid(
        donor_data,
        donor_key,
        output_key,
        donor_asset_path,
        donor_pkg_stem,
        target_chain,
        target_sf_fname,
        None,
    )
}

/// Self-check verifier: re-parses and decrypts a rebuilt `.upk` buffer in memory and confirms
/// header table invariants, chunk bounds, and (optionally) that `expected_asset_path` resolves cleanly.
pub fn verify_written_upk(
    upk_bytes: &[u8],
    upk_path: &Path,
    expected_asset_path: Option<&str>,
) -> Result<(), String> {
    let pfx = parse_upk_prefix(upk_bytes)
        .map_err(|e| format!("Self-check failed on {}: {}", upk_path.display(), e))?;
    let (plain, _, _) = decrypt_upk_header(upk_path, upk_bytes, &pfx)
        .map_err(|e| format!("Self-check header decryption failed on {}: {}", upk_path.display(), e))?;
    if !is_valid_decrypted_header(&plain, &pfx) {
        return Err(format!("Self-check invalid decrypted header table in {}", upk_path.display()));
    }
    if pfx.import_offset < pfx.name_offset
        || pfx.export_offset < pfx.import_offset
        || pfx.depends_offset < pfx.export_offset
    {
        return Err(format!("Self-check table ordering violated in {}", upk_path.display()));
    }
    if let Some(want_path) = expected_asset_path.filter(|s| !s.trim().is_empty()) {
        let (unpacked, _) = unpack_upk_from_raw(upk_bytes.to_vec(), upk_path)
            .map_err(|e| format!("Self-check chunk unpack failed on {}: {}", upk_path.display(), e))?;
        let want_low = want_path.to_lowercase();
        let found = unpacked.exports.iter().any(|e| {
            unpacked.full_export_path(e.index).to_lowercase() == want_low
        });
        if !found {
            return Err(format!(
                "Self-check could not resolve expected asset '{}' in {}",
                want_path,
                upk_path.display()
            ));
        }
    }
    Ok(())
}

/// Ensures `RocketLeague.exe` is closed before mutating `.upk` files in a live `CookedPCConsole` directory
/// (isolated `%TEMP%` sandboxes and explicit `RL_SWAPPER_ALLOW_LIVE_WRITE` tests are permitted).
pub fn ensure_rl_closed_for_write(cooked_dir: &Path) -> Result<(), String> {
    if std::env::var_os("RL_SWAPPER_ALLOW_LIVE_WRITE").is_some() {
        return Ok(());
    }
    let tmp_low = std::env::temp_dir().to_string_lossy().replace('/', "\\").to_lowercase();
    let target_low = cooked_dir.to_string_lossy().replace('/', "\\").to_lowercase();
    let tmp_prefix = tmp_low.trim_end_matches('\\');
    if !tmp_prefix.is_empty()
        && (target_low == tmp_prefix
            || target_low
                .strip_prefix(tmp_prefix)
                .is_some_and(|rest| rest.starts_with('\\')))
    {
        return Ok(());
    }
    if is_rocket_league_running() {
        return Err("Rocket League is currently running — close RocketLeague.exe before modifying .upk files.".into());
    }
    Ok(())
}

/// Redirects `ProductAttribute_PaintSettings_TA` (`PaintParameterName`, `MaterialName`) and `ProductOverride_*`
/// paint parameter names to `"RLSwapperNoPaint"` so Rocket League's inventory paint attribute is completely ignored,
/// rendering an owned painted item cleanly unpainted.
/// Lazily inserts `"RLSwapperNoPaint"` into `added_names` ONLY when at least one NameProperty is actually rewritten.
pub fn strip_paint_settings_in_upk(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    added_names: &mut Vec<String>,
) -> usize {
    let mut cached_no_paint_idx: Option<i32> = None;
    let mut get_no_paint_idx = |added: &mut Vec<String>| -> i32 {
        if let Some(id) = cached_no_paint_idx {
            return id;
        }
        let id = if let Some(id) = upk.find_name_index("RLSwapperNoPaint") {
            id
        } else if let Some(pos) = added.iter().position(|n| n.eq_ignore_ascii_case("RLSwapperNoPaint")) {
            (upk.names.len() + pos) as i32
        } else {
            added.push("RLSwapperNoPaint".to_string());
            (upk.names.len() + added.len() - 1) as i32
        };
        cached_no_paint_idx = Some(id);
        id
    };

    let mut edits = 0usize;
    for exp in &upk.exports {
        if exp.serial_size < 12 || exp.serial_offset + exp.serial_size > buf.len() {
            continue;
        }
        let cls = upk.export_class_name(exp);
        if cls == "ProductAttribute_PaintSettings_TA" {
            let props = find_export_properties(upk, exp, buf);
            for p in props {
                let abs = exp.serial_offset + p.value_offset;
                if p.tag_type == "NameProperty"
                    && p.size == 8
                    && abs + 8 <= buf.len()
                    && matches!(
                        p.name.as_str(),
                        "PaintParameterName" | "MaterialName" | "PaintFinishParameterName"
                    )
                {
                    let no_paint_idx = get_no_paint_idx(added_names);
                    write_i32_le(buf, abs, no_paint_idx);
                    write_i32_le(buf, abs + 4, 0);
                    edits += 1;
                } else if p.tag_type == "BoolProperty"
                    && abs < buf.len()
                    && matches!(p.name.as_str(), "bPaintBody" | "bPaintParticles")
                {
                    buf[abs] = 0;
                    edits += 1;
                }
            }
        } else if cls.starts_with("ProductOverride_") {
            let props = find_export_properties(upk, exp, buf);
            for p in &props {
                if p.name == "ParameterOverrides" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                    let arr_abs = exp.serial_offset + p.value_offset;
                    if arr_abs.checked_add(p.size).map_or(true, |e| e > buf.len()) {
                        continue;
                    }
                    let cnt = read_i32_le(buf, arr_abs).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &buf[arr_abs..arr_abs + p.size];
                        let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
                        if !ended && elem_props.is_empty() {
                            break;
                        }
                        for ep in &elem_props {
                            if ep.name == "PaintParameterName" && ep.tag_type == "NameProperty" && ep.size == 8 {
                                let abs = arr_abs + ep.value_offset;
                                if abs + 8 <= buf.len() {
                                    let no_paint_idx = get_no_paint_idx(added_names);
                                    write_i32_le(buf, abs, no_paint_idx);
                                    write_i32_le(buf, abs + 4, 0);
                                    edits += 1;
                                }
                            }
                        }
                        rel = next_rel;
                    }
                }
            }
        }
    }
    edits
}

/// Strips owned inventory paint on `target_item` in-place (or swaps `donor_item` -> `target_item` while stripping paint).
pub fn swap_item_packages_with_options(
    cooked_dir: &Path,
    donor_item: &CatalogItem,
    target_item: &CatalogItem,
    paint_color: Option<&PaintColorSpec>,
    strip_owned_paint: bool,
) -> Result<String, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let same_pkg = donor_item.asset_package.eq_ignore_ascii_case(&target_item.asset_package)
        && donor_item.asset_path.eq_ignore_ascii_case(&target_item.asset_path);

    if same_pkg && strip_owned_paint && paint_color.is_none() {
        let target_path = cooked_dir.join(&target_item.asset_package);
        if !target_path.exists() {
            return Err(format!("Target package not found: {}", target_path.display()));
        }
        let pristine = pristine_source_path_for_swap(&target_path)?;
        let (upk, orig_raw) = unpack_upk_from_disk(&pristine)?;
        let mut mod_bytes = upk.file_bytes.clone();
        let mut added_names = Vec::new();
        let edits = strip_paint_settings_in_upk(&upk, &mut mod_bytes, &mut added_names);
        if edits == 0 {
            if package_needs_restore(&target_path) {
                let _ = restore_or_verify(&target_path);
                clear_rl_texture_cache();
            }
            return Ok(format!(
                "{} has no paintable attributes to strip (restored clean vanilla)",
                target_item.product
            ));
        }
        let built = rebuild_upk_with_mod_resized_added_and_names_to_vec(
            &orig_raw,
            &upk,
            &mod_bytes,
            &[],
            &[],
            &added_names,
            &upk.key,
        )?;
        verify_written_upk(&built, &target_path, Some(&target_item.asset_path))?;
        commit_swapped_bytes(&target_path, &built)?;
        clear_rl_texture_cache();
        return Ok(format!(
            "Stripped owned paint on {} ({} settings patched)",
            target_item.product, edits
        ));
    }

    if !strip_owned_paint {
        return swap_item_packages(cooked_dir, donor_item, target_item, paint_color);
    }

    if let Some(pc) = paint_color {
        let paint_opts = MultiTonePaintOptions {
            primary: Some(pc.clone()),
            secondary: None,
            glow_scale: 1.0,
        };
        return swap_item_packages_with_paint_options(cooked_dir, donor_item, target_item, &paint_opts, true);
    }

    // Swap donor -> target AND strip owned paint settings so owned painted target won't tint unpainted donor
    let target_path = cooked_dir.join(&target_item.asset_package);
    let donor_raw_path = cooked_dir.join(&donor_item.asset_package);
    if !target_path.exists() {
        return Err(format!("Target package not found: {}", target_path.display()));
    }
    if !donor_raw_path.exists() {
        return Err(format!("Donor package not found: {}", donor_raw_path.display()));
    }
    let target_pristine = pristine_source_path_for_swap(&target_path)?;
    let target_raw = fs::read(&target_pristine).map_err(|e| e.to_string())?;
    let target_pfx = parse_upk_prefix(&target_raw)?;
    let (_, target_key, _) = decrypt_upk_header(&target_pristine, &target_raw, &target_pfx)?;

    let donor_path_buf = pristine_source_path_for_swap(&donor_raw_path)?;
    let (donor_upk, donor_orig_raw) = unpack_upk_from_disk(&donor_path_buf)?;
    let mut mod_bytes = donor_upk.file_bytes.clone();
    let mut added_names = Vec::new();
    let stripped = strip_paint_settings_in_upk(&donor_upk, &mut mod_bytes, &mut added_names);
    let donor_data = rebuild_upk_with_mod_resized_added_and_names_to_vec(
        &donor_orig_raw,
        &donor_upk,
        &mod_bytes,
        &[],
        &[],
        &added_names,
        &donor_upk.key,
    )?;

    let target_stem = target_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let donor_stem = donor_raw_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let (target_chain, target_sf_fname) = extract_target_fnames_from_upk(
        &target_pristine,
        &target_key,
        &target_item.asset_path,
        &target_stem,
    );
    let target_guid = extract_package_guid(&target_raw);
    let final_bytes = build_surgically_rewired_upk_with_guid(
        &donor_data,
        &donor_upk.key,
        &target_key,
        &donor_item.asset_path,
        &donor_stem,
        &target_chain,
        &target_sf_fname,
        target_guid,
    )?;
    verify_written_upk(&final_bytes, &target_path, Some(&target_item.asset_path))?;
    commit_swapped_bytes(&target_path, &final_bytes)?;
    clear_rl_texture_cache();
    Ok(format!(
        "Swapped {} [No Paint · {} stripped] -> {} ({})",
        donor_item.product, stripped, target_item.product, target_item.asset_package
    ))
}

/// Swaps `donor_item` into `target_item` with optional multi-channel (two-tone + glow) paint options
/// or owned-paint stripping.
pub fn swap_item_packages_with_paint_options(
    cooked_dir: &Path,
    donor_item: &CatalogItem,
    target_item: &CatalogItem,
    paint_opts: &MultiTonePaintOptions,
    strip_owned_paint: bool,
) -> Result<String, String> {
    if strip_owned_paint && !paint_opts.is_active() {
        return swap_item_packages_with_options(cooked_dir, donor_item, target_item, None, true);
    }
    ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(&target_item.asset_package);
    let donor_raw_path = cooked_dir.join(&donor_item.asset_package);
    if !target_path.exists() {
        return Err(format!("Target package not found: {}", target_path.display()));
    }
    if !donor_raw_path.exists() {
        return Err(format!("Donor package not found: {}", donor_raw_path.display()));
    }

    let same_pkg = donor_item.asset_package.eq_ignore_ascii_case(&target_item.asset_package)
        && donor_item.asset_path.eq_ignore_ascii_case(&target_item.asset_path);
    if same_pkg && !paint_opts.is_active() && !strip_owned_paint {
        if package_needs_restore(&target_path) {
            if !restore_or_verify(&target_path) {
                return Err(format!("Failed restoring {} to vanilla before identity swap", target_item.asset_package));
            }
            clear_rl_texture_cache();
        }
        return Ok(format!("Restored {} to clean vanilla ({})", target_item.product, target_item.asset_package));
    }

    let target_pristine = pristine_source_path_for_swap(&target_path)?;
    let target_raw = fs::read(&target_pristine).map_err(|e| e.to_string())?;
    let target_pfx = parse_upk_prefix(&target_raw)?;
    let (_, target_key, _) = decrypt_upk_header(&target_pristine, &target_raw, &target_pfx)?;

    let donor_path_buf = pristine_source_path_for_swap(&donor_raw_path)?;
    let donor_path = donor_path_buf.as_path();

    let mut color_edits = 0usize;
    let mut tex_tints = 0usize;
    let mut stripped_count = 0usize;
    let (donor_data, donor_key) = if paint_opts.is_active() {
        let (donor_upk, donor_orig_raw) = unpack_upk_from_disk(donor_path)?;
        let mut mod_bytes = donor_upk.file_bytes.clone();
        let ref_color = paint_opts
            .primary
            .as_ref()
            .or_else(|| paint_opts.secondary.as_ref().map(|s| &s.color))
            .unwrap();
        let paint_plan = UpkPaintPlan::analyze(&donor_upk, &mod_bytes, ref_color);
        color_edits = inject_paint_color_with_options(&donor_upk, &mut mod_bytes, paint_opts, &paint_plan);
        let (paint_reps, mut all_added_names, resized_edits) =
            build_paint_resized_replacements_with_options(&donor_upk, &mod_bytes, paint_opts, &paint_plan);
        color_edits += resized_edits;
        if strip_owned_paint {
            stripped_count = strip_paint_settings_in_upk(&donor_upk, &mut mod_bytes, &mut all_added_names);
        }
        let built = if !paint_reps.is_empty() || !all_added_names.is_empty() {
            let extra_reps = if paint_reps.is_empty() && color_edits == 0 {
                if let Some(ref prim) = paint_opts.primary {
                    let tex_reps = crate::custom_studio::build_tinted_texture_replacements_into(
                        &donor_upk,
                        cooked_dir,
                        prim,
                        &mut all_added_names,
                    );
                    tex_tints = tex_reps.len();
                    tex_reps
                } else {
                    Vec::new()
                }
            } else {
                paint_reps
            };
            rebuild_upk_with_mod_resized_added_and_names_to_vec(
                &donor_orig_raw,
                &donor_upk,
                &mod_bytes,
                &extra_reps,
                &[],
                &all_added_names,
                &donor_upk.key,
            )?
        } else if color_edits == 0 {
            if let Some(ref prim) = paint_opts.primary {
                let (tex_reps, tex_added_names) =
                    crate::custom_studio::build_tinted_texture_replacements_with_names(&donor_upk, cooked_dir, prim);
                tex_tints = tex_reps.len();
                if tex_reps.is_empty() {
                    rebuild_upk_selective_chunks_to_vec(&donor_orig_raw, &donor_upk, &mod_bytes, &donor_upk.key)?
                } else {
                    rebuild_upk_with_mod_resized_added_and_names_to_vec(
                        &donor_orig_raw,
                        &donor_upk,
                        &mod_bytes,
                        &tex_reps,
                        &[],
                        &tex_added_names,
                        &donor_upk.key,
                    )?
                }
            } else {
                rebuild_upk_selective_chunks_to_vec(&donor_orig_raw, &donor_upk, &mod_bytes, &donor_upk.key)?
            }
        } else {
            rebuild_upk_selective_chunks_to_vec(&donor_orig_raw, &donor_upk, &mod_bytes, &donor_upk.key)?
        };
        let _ = stripped_count;
        (built, donor_upk.key)
    } else {
        let raw = fs::read(donor_path).map_err(|e| e.to_string())?;
        let pfx = parse_upk_prefix(&raw)?;
        let (_, k, _) = decrypt_upk_header(donor_path, &raw, &pfx)?;
        (raw, k)
    };

    let target_stem = target_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let donor_stem = donor_raw_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let (target_chain, target_sf_fname) = extract_target_fnames_from_bytes(
        &target_raw,
        &target_key,
        &target_item.asset_path,
        &target_stem,
    );
    let target_guid = extract_package_guid(&target_raw);
    let final_bytes = build_surgically_rewired_upk_with_guid(
        &donor_data,
        &donor_key,
        &target_key,
        &donor_item.asset_path,
        &donor_stem,
        &target_chain,
        &target_sf_fname,
        target_guid,
    )?;

    verify_written_upk(&final_bytes, &target_path, Some(&target_item.asset_path))?;
    commit_swapped_bytes(&target_path, &final_bytes)?;
    clear_rl_texture_cache();

    let color_note = paint_opts
        .summary_label()
        .map(|lbl| {
            if tex_tints > 0 {
                format!(" [{} · {} tinted textures]", lbl, tex_tints)
            } else {
                format!(" [{} · {} shader edits]", lbl, color_edits)
            }
        })
        .unwrap_or_default();
    Ok(format!(
        "Swapped {}{} -> {} ({})",
        donor_item.product, color_note, target_item.product, target_item.asset_package
    ))
}

/// Swaps `donor_item` into `target_item` inside `cooked_dir` using surgical ExportTable rewiring,
/// header expansion, and optional binary Paint Color Shader injection.
pub fn swap_item_packages(
    cooked_dir: &Path,
    donor_item: &CatalogItem,
    target_item: &CatalogItem,
    paint_color: Option<&PaintColorSpec>,
) -> Result<String, String> {
    let opts = MultiTonePaintOptions {
        primary: paint_color.cloned(),
        secondary: None,
        glow_scale: 1.0,
    };
    swap_item_packages_with_paint_options(cooked_dir, donor_item, target_item, &opts, false)
}

// ── Car Body Hitbox Compatibility Tags ───────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CarHitbox {
    Octane,
    Dominus,
    Hybrid,
    Breakout,
    Plank,
    Merc,
    Custom,
}

impl CarHitbox {
    pub const ALL: [CarHitbox; 7] = [
        CarHitbox::Octane,
        CarHitbox::Dominus,
        CarHitbox::Hybrid,
        CarHitbox::Breakout,
        CarHitbox::Plank,
        CarHitbox::Merc,
        CarHitbox::Custom,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            CarHitbox::Octane => "Octane",
            CarHitbox::Dominus => "Dominus",
            CarHitbox::Hybrid => "Hybrid",
            CarHitbox::Breakout => "Breakout",
            CarHitbox::Plank => "Plank",
            CarHitbox::Merc => "Merc",
            CarHitbox::Custom => "Custom",
        }
    }
}

/// Authoritative package-to-hitbox table extracted directly from Rocket League's cooked
/// `ProductAsset_Body_TA.HandlingPreset` (`HandlingPreset_TA`) imports/exports across all
/// shipped PC bodies (plus verified legacy/console bodies).
pub fn static_body_hitbox_for_package(asset_package: &str) -> Option<CarHitbox> {
    let low = asset_package.trim().to_ascii_lowercase();
    let stem = low.strip_suffix(".upk").unwrap_or(&low);
    match stem {
        // Custom (non-standard HandlingPreset_TA export: Body_Tritip_Handling)
        "body_tritip_sf" => Some(CarHitbox::Custom),
        // Merc (Presets.Merc + Sweet Tooth)
        "body_banjo_sf" | "body_bb_sf" | "body_fbrn_sf" | "body_frog_sf"
        | "body_galaxy_sf" | "body_greenclaw_sf" | "body_lawrence_sf" | "body_legs_sf"
        | "body_lime_sf" | "body_maui_sf" | "body_maui_t2_sf" | "body_moonflax_suv_sf"
        | "body_mudpie_sf" | "body_sweettooth_sf" | "body_umbragenesis_sf" | "body_vanquish_sf"
        | "p1de5a14868664de6550d_sf" => Some(CarHitbox::Merc),
        // Plank (Presets.Plank + Batmobile 2016)
        "body_chip_sf" | "body_cured_sf" | "body_darkcar_sf" | "body_enspier_tier1_sf"
        | "body_enspier_tier2_sf" | "body_enspier_tier3_sf" | "body_flatbread_sf" | "body_fracture_sf"
        | "body_orion_sf" | "body_pumpernickel_sf" | "body_scallop_sf" | "body_ten_sf" => {
            Some(CarHitbox::Plank)
        }
        // Breakout (Presets.LongCar + Samus's Gunship)
        "body_aa_sf" | "body_bawu_sf" | "body_beak_tier1_sf" | "body_beak_tier2_fire_sf"
        | "body_beak_tier2_ice_sf" | "body_beak_tier2_sf" | "body_bullet_sf" | "body_carcar_sf"
        | "body_crikey_sf" | "body_eagle_sf" | "body_focaccia_sf" | "body_force_sf"
        | "body_futura_sf" | "body_garage_sf" | "body_hero_sf" | "body_jinn_sf"
        | "body_keanu_sf" | "body_manual_sf" | "body_mitty_sf" | "body_muffin_sf"
        | "body_norton_sf" | "body_norton_tier2_sf" | "body_numb_sf" | "body_pete_sf"
        | "body_ran_sf" | "body_rebar_tier2_sf" | "body_ryzat2_sf" | "body_safari_sf"
        | "body_seba_sf" | "body_slick_sf" | "body_smoke_sf" | "body_spike_sf"
        | "body_squash_sf" | "body_thrice_sf" | "body_turtlemodem_sf" | "body_wheatbread_sf"
        | "body_whiplash_sf" | "body_zuse_sf" | "p3662d87dbaeade010561_sf" => {
            Some(CarHitbox::Breakout)
        }
        // Hybrid (Presets.Hybrid)
        "body_bluetorque_sf" | "body_brick_sf" | "body_condormotor_sf" | "body_endo_sf"
        | "body_fuego_sf" | "body_future_sf" | "body_melonpan_sf" | "body_neobike_sf"
        | "body_nerd_sf" | "body_peach_sf" | "body_pickle_sf" | "body_retro_sf"
        | "body_rio_sf" | "body_seasalt_t1_sf" | "body_seasalt_t2_sf" | "body_sheepbolt_sf"
        | "body_skunkz_sf" | "body_sourdough_sf" | "body_spartan_sf" | "body_tagtiger_sf"
        | "body_torch2_sf" | "body_torch_sf" | "body_unicorn_sf" | "body_venom_sf"
        | "body_wedding_sf" | "body_wurst_sf" | "p2e0952cbed2da5a64be9_sf"
        | "pa904d0d86423b5395a35_sf" | "pfa41cbf9e2912099eb3c_sf" => Some(CarHitbox::Hybrid),
        // Dominus (Presets.MuscleCar)
        "body_aftershock_sf" | "body_akuma_t1_sf" | "body_akuma_t2_sf" | "body_alokin_sf"
        | "body_arrow_sf" | "body_atoyot_sf" | "body_burnishedraven_sf" | "body_butter_t1_sf"
        | "body_butter_t2_sf" | "body_carrot_sf" | "body_challah_sf" | "body_charged_sf"
        | "body_chrisp_sf" | "body_claw_sf" | "body_cutie_sf" | "body_diggy_sf"
        | "body_doggy_sf" | "body_droftwo_sf" | "body_durian_tier1_sf" | "body_durian_tier2_sf"
        | "body_durian_tier3_sf" | "body_econ_sf" | "body_edison_sf" | "body_eggplant_sf"
        | "body_fancyflake_sf" | "body_feline_sf" | "body_ghost_sf" | "body_greycar_sf"
        | "body_heaven_sf" | "body_hydet1_sf" | "body_hydet2_sf" | "body_interceptor_sf"
        | "body_ivorycascade_sf" | "body_jam_sf" | "body_kusanagi_t1_sf" | "body_kusanagi_t2_sf"
        | "body_kusanagi_t3_sf" | "body_levain_sf" | "body_lux_sf" | "body_macht_sf"
        | "body_magnet_sf" | "body_mango_tier1_sf" | "body_mango_tier2_sf"
        | "body_mango_tier3_sf" | "body_maser_sf" | "body_moonflax_sportscar_sf" | "body_msg_sf"
        | "body_multigrain_sf" | "body_musclecar2_sf" | "body_musclecar_se_glow_sf"
        | "body_musclecar_sf" | "body_neocar_sf" | "body_neocar_xbb_sf" | "body_neonmarmot_sf"
        | "body_neptuneshell_sf" | "body_oblong_sf" | "body_odb_sf" | "body_oramac_sf"
        | "body_pixie_sf" | "body_quartz_sf" | "body_raddish_tier1_sf" | "body_raddish_tier2_sf"
        | "body_rafael_sf" | "body_rage_sf" | "body_revivalline_sf" | "body_ron_sf"
        | "body_rye_tier1_sf" | "body_rye_tier2_sf" | "body_rye_tier3_sf" | "body_sassy_sf"
        | "body_scar_a_sf" | "body_scar_b_sf" | "body_scar_c_sf" | "body_shark_sf"
        | "body_sixty_sf" | "body_slime_sf" | "body_sportytack_sf" | "body_sprinkle_sf"
        | "body_stubbyhog_sf" | "body_sudswobbly_sf" | "body_superomega_sf" | "body_tomb_sf"
        | "body_topple_sf" | "body_torment_sf" | "body_trackspice_sf" | "body_trap_sf"
        | "body_zedthirty_sf" | "body_zmoney_sf" | "p8089f6d552e32d801779_sf"
        | "pf737edeb48d91e8978d5_sf" => Some(CarHitbox::Dominus),
        // Octane (Presets.Octane + Armadillo / Hogsticker / Mario NSR)
        "body_amber_sf" | "body_backfire_sf" | "body_berry_sf" | "body_bober_t1_sf"
        | "body_bober_t2_sf" | "body_bone_sf" | "body_calzone_sf" | "body_cannonboy_sf"
        | "body_cobaltdagger_sf" | "body_daggy_sf" | "body_drof_sf" | "body_dub_t1_sf"
        | "body_dub_t2_sf" | "body_elm_sf" | "body_gearscar_sf" | "body_gilliam_sf"
        | "body_grain_sf" | "body_hic_t1_sf" | "body_hic_t2_sf" | "body_import_sf"
        | "body_jekyll_sf" | "body_lemonade_sf" | "body_lionsmane_sf" | "body_maple_sf"
        | "body_marauder_sf" | "body_melon_tier_01_sf" | "body_melon_tier_02_sf"
        | "body_melon_tier_03_sf" | "body_number6_sf" | "body_o2_sf" | "body_octane_sf"
        | "body_opticorange_sf" | "body_ramen_sf" | "body_rattrap_sf" | "body_rattrap_tier2_sf"
        | "body_rhino2_sf" | "body_rhino_sf" | "body_ruckus_sf" | "body_ryzarevt1_sf"
        | "body_sandscreen_sf" | "body_scarab_sf" | "body_spark_sf" | "body_takumi_ii_sf"
        | "body_tomahawk_sf" | "body_twinzer_sf" | "body_warthog_sf" | "body_wastelandtruck_sf"
        | "body_zaku_t1_sf" | "body_zaku_t2_sf" | "body_zippy_sf" | "body_zrf_sf"
        | "p06e5d5989f3b473d14ca_sf" => Some(CarHitbox::Octane),
        _ => None,
    }
}

/// Returns the longitudinal hitbox shift (`HandlingPresetXOffset`, in Unreal Units)
/// for bodies whose hitbox is shifted forward (+) or backward (-) relative to the
/// standard family origin (e.g. Formula 1 -12.50, 1966 Cadillac DeVille +10.25,
/// Ace +7.75, Lightning McQueen +6.75, Primo +6.50, Mazda RX-7 +3.25).
pub fn body_hitbox_x_shift(asset_package: &str) -> Option<f32> {
    let low = asset_package.trim().to_ascii_lowercase();
    let stem = low.strip_suffix(".upk").unwrap_or(&low);
    match stem {
        "body_fracture_sf" => Some(-12.50),       // Formula 1 2021
        "body_cured_sf" => Some(-12.50),          // Formula 1 2022
        "body_hero_sf" => Some(-5.00),            // The Incredibile
        "body_smoke_sf" => Some(10.25),           // 1966 Cadillac DeVille
        "body_aa_sf" => Some(7.75),               // Ace
        "body_pixie_sf" => Some(6.75),            // Lightning McQueen
        "p8089f6d552e32d801779_sf" => Some(6.75), // Lightning McQueen (Variant 2)
        "body_skunkz_sf" => Some(6.50),           // Primo
        "body_sandscreen_sf" => Some(6.50),       // Jeep Wrangler
        "body_banjo_sf" => Some(5.00),            // The Mystery Machine
        "body_cobaltdagger_sf" => Some(5.00),     // Volkswagen Golf GTI Edition 50
        "body_greenclaw_sf" => Some(5.00),        // Pizza Planet Delivery Truck
        "body_opticorange_sf" => Some(5.00),      // Gummi Ship
        "body_wedding_sf" => Some(5.00),          // Hearse
        "body_pete_sf" => Some(3.25),             // Fast & Furious Mazda RX-7
        "body_bluetorque_sf" => Some(3.00),       // Porsche Cayenne Turbo Electric
        "body_macht_sf" => Some(3.00),            // Mercedes-AMG GT 63 S
        "body_cutie_sf" => Some(2.00),            // Chevrolet Corvette Stingray
        "body_sheepbolt_sf" => Some(2.00),        // Rivian R1S
        "body_tagtiger_sf" => Some(2.00),         // Chrysler Pacifica
        "body_topple_sf" => Some(2.00),           // BMW M4 GT3 EVO
        "body_trackspice_sf" => Some(2.00),       // Mercedes-Benz 190E Evo II
        "p1de5a14868664de6550d_sf" => Some(2.00), // Sandtote
        _ => None,
    }
}

fn detected_hitbox_cache() -> &'static std::sync::RwLock<HashMap<String, CarHitbox>> {
    static CACHE: OnceLock<std::sync::RwLock<HashMap<String, CarHitbox>>> = OnceLock::new();
    CACHE.get_or_init(|| std::sync::RwLock::new(HashMap::new()))
}

fn map_handling_preset_name(preset_name: &str) -> CarHitbox {
    match preset_name.trim().to_ascii_lowercase().as_str() {
        "octane" => CarHitbox::Octane,
        "musclecar" | "dominus" => CarHitbox::Dominus,
        "longcar" | "breakout" => CarHitbox::Breakout,
        "hybrid" => CarHitbox::Hybrid,
        "plank" | "batmobile" | "darkcar" => CarHitbox::Plank,
        "merc" | "van" => CarHitbox::Merc,
        _ => CarHitbox::Custom,
    }
}

/// Parses a decrypted UPK header (`plain_hdr`, starting at `pfx.name_offset`) to detect the
/// car body's `HandlingPreset_TA` import or custom export without decompressing any chunks.
pub(crate) fn parse_hitbox_from_decrypted_header(plain_hdr: &[u8], pfx: &UpkPrefix) -> Option<CarHitbox> {
    let base = pfx.name_offset;
    let mut names = Vec::with_capacity(pfx.name_count.min(plain_hdr.len() / 12));
    let mut npos = 0usize;
    for _ in 0..pfx.name_count {
        let (s, next_p) = read_fstring_at(plain_hdr, npos)?;
        if next_p + 8 > plain_hdr.len() {
            return None;
        }
        npos = next_p + 8;
        names.push(s);
    }

    let resolve = |idx: i32| -> &str {
        if idx >= 0 && (idx as usize) < names.len() {
            &names[idx as usize]
        } else {
            ""
        }
    };

    // 1. Check ImportTable for a `HandlingPreset_TA` import (standard Presets.* or custom)
    let mut ipos = pfx.import_offset.checked_sub(base)?;
    let mut imports: Vec<(i32, i32)> = Vec::with_capacity(pfx.import_count.min(plain_hdr.len() / 28));
    for _ in 0..pfx.import_count {
        if ipos.checked_add(28).map_or(true, |end| end > plain_hdr.len()) {
            return None;
        }
        let class_name = read_i32_le(plain_hdr, ipos + 8);
        let object_name = read_i32_le(plain_hdr, ipos + 20);
        imports.push((class_name, object_name));
        if resolve(class_name).eq_ignore_ascii_case("HandlingPreset_TA") {
            return Some(map_handling_preset_name(resolve(object_name)));
        }
        ipos += 28;
    }

    // 2. Fallback: check ExportTable for an embedded custom `HandlingPreset_TA` export (e.g. Psyclops)
    let mut epos = pfx.export_offset.checked_sub(base)?;
    for _ in 0..pfx.export_count {
        if epos.checked_add(68).map_or(true, |end| end > plain_hdr.len()) {
            return None;
        }
        let cls_i = read_i32_le(plain_hdr, epos);
        let net_cnt = read_i32_le(plain_hdr, epos + 48).max(0) as usize;
        if net_cnt > 4096 {
            return None;
        }
        let entry_sz = 52 + net_cnt * 4 + 20;
        if epos.checked_add(entry_sz).map_or(true, |end| end > plain_hdr.len()) {
            return None;
        }
        if cls_i < 0 {
            if let Some(&(_, imp_obj_nm)) = imports.get((-cls_i - 1) as usize) {
                if resolve(imp_obj_nm).eq_ignore_ascii_case("HandlingPreset_TA") {
                    return Some(CarHitbox::Custom);
                }
            }
        }
        epos += entry_sz;
    }

    None
}

/// Reads a car body's authoritative `CarHitbox` directly from the UPK header on disk
/// (without decompressing any zlib chunks). Prefers the Pristine Vault backup when present
/// so active swaps never alter the detected hitbox of an owned body.
pub fn detect_body_hitbox_from_upk(upk_path: &Path) -> Option<CarHitbox> {
    let vault = vault_backup_path(upk_path);
    let read_path = if vault.exists() { vault.as_path() } else { upk_path };
    let mut file = fs::File::open(read_path).ok()?;
    let mut pfx_buf = vec![0u8; 512];
    let n = file.read(&mut pfx_buf).ok()?;
    pfx_buf.truncate(n);
    let pfx = parse_upk_prefix(&pfx_buf).ok()?;
    let enc_size = pfx
        .total_header_size
        .saturating_sub(pfx.garbage_size)
        .saturating_sub(pfx.name_offset);
    let enc_aligned = (enc_size + 15) & !15;
    let need = pfx.name_offset.checked_add(enc_aligned)?;
    if enc_size == 0 || need > 16 * 1024 * 1024 {
        return None;
    }
    let mut hdr_raw = pfx_buf;
    if hdr_raw.len() < need {
        let cur = hdr_raw.len();
        hdr_raw.resize(need, 0);
        file.read_exact(&mut hdr_raw[cur..]).ok()?;
    }
    let (plain_hdr, _, _) = decrypt_upk_header(upk_path, &hdr_raw, &pfx).ok()?;
    parse_hitbox_from_decrypted_header(&plain_hdr, &pfx)
}

/// Inspects a body `.upk` in `cooked_dir` and caches its real `CarHitbox` for future/unlisted
/// cars not yet present in `static_body_hitbox_for_package`.
pub fn register_detected_body_hitbox_from_cooked(cooked_dir: &Path, asset_package: &str) {
    let low = asset_package.trim().to_ascii_lowercase();
    let stem = low.strip_suffix(".upk").unwrap_or(&low);
    if stem.is_empty()
        || stem == "body_genericmystery_sf"
        || stem == "blackmarkettest_skin_sf"
        || static_body_hitbox_for_package(stem).is_some()
    {
        return;
    }
    if let Ok(guard) = detected_hitbox_cache().read() {
        if guard.contains_key(stem) {
            return;
        }
    }
    let path = cooked_dir.join(asset_package);
    if let Some(hb) = detect_body_hitbox_from_upk(&path) {
        if let Ok(mut guard) = detected_hitbox_cache().write() {
            guard.insert(stem.to_string(), hb);
        }
    }
}

/// Resolves Rocket League's official hitbox family for any Body `CatalogItem`.
/// Uses the exact UPK-verified package table first, then any runtime UPK header detection
/// for newly added bodies, and finally cleaned-up name heuristics as an offline fallback.
pub fn body_hitbox_for_item(product: &str, asset_package: &str) -> CarHitbox {
    if let Some(hb) = static_body_hitbox_for_package(asset_package) {
        return hb;
    }

    let low_f = asset_package.trim().to_ascii_lowercase();
    let stem = low_f.strip_suffix(".upk").unwrap_or(&low_f);
    if !stem.is_empty() {
        if let Ok(guard) = detected_hitbox_cache().read() {
            if let Some(&hb) = guard.get(stem) {
                return hb;
            }
        }
    }

    let low_p = product.to_lowercase();

    // Custom Hitbox
    if low_p == "psyclops" {
        return CarHitbox::Custom;
    }

    // Merc Hitbox (avoid matching "mercedes" as "merc"!)
    if ((low_p == "merc" || low_p.starts_with("merc ") || low_p.contains(" merc") || low_f.contains("body_merc"))
        && !low_p.contains("mercedes"))
        || low_p.contains("battle bus")
        || low_p.contains("nomad")
        || low_p.contains("sweet tooth")
        || low_p.contains("turtle van")
        || low_p.contains("behemoth")
        || low_p.contains("defender")
        || low_p.contains("bronco")
        || low_p.contains("mystery machine")
        || low_p.contains("pizza planet")
        || low_p.contains("wrangler rubicon")
        || low_p.contains("chevrolet astro")
        || low_f.contains("vanquish")
    {
        return CarHitbox::Merc;
    }

    // Plank Hitbox
    if low_p.contains("batmobile (2016)")
        || low_p == "mantis"
        || low_p == "paladin"
        || low_p == "sentinel"
        || low_p == "centio"
        || low_p.contains("twin mill")
        || low_p.starts_with("artemis")
        || low_p.contains("formula 1")
        || low_p.contains("bugatti")
    {
        return CarHitbox::Plank;
    }

    // Breakout Hitbox
    if low_p.starts_with("breakout")
        || low_p.contains("animus")
        || low_p == "cyclone"
        || low_p == "komodo"
        || low_p == "samurai"
        || low_p == "whiplash"
        || low_p.contains("quadra")
        || low_p.contains("ferrari f40")
        || low_p.contains("ferrari fxx")
        || low_p.contains("mclaren 765")
        || low_p.contains("mclaren senna")
        || low_p.contains("porsche 918")
        || low_p.contains("corvette zr1")
        || low_p.contains("cadillac deville")
        || low_p.contains("firebird")
        || low_p.contains("rx-7")
        || low_p.contains("ioniq 6")
        || low_p.starts_with("emperor")
        || low_p.starts_with("nexus")
        || low_p == "fuse"
        || low_p == "diesel"
        || low_p.contains("azura")
        || low_p.contains("redline")
        || low_p.contains("samus")
        || low_f.contains("body_force")
        || low_f.contains("body_carcar")
    {
        return CarHitbox::Breakout;
    }

    // Hybrid Hitbox
    if low_p == "endo"
        || low_p == "esper"
        || low_p.contains("ger 619")
        || low_p == "nimbus"
        || low_p.starts_with("r3mx")
        || low_p == "tygris"
        || low_p == "venom"
        || low_p.starts_with("x-devil")
        || low_p == "insidio"
        || low_p.contains("skyline")
        || low_p.contains("silvia")
        || low_p.contains("fiero")
        || low_p.contains("cybertruck")
        || low_p.contains("escalade")
        || low_p.contains("cayenne")
        || low_p.contains("urus")
        || low_p.contains("rivian")
        || low_p.contains("pacifica")
        || low_p.contains("sierra 2500")
        || low_p.contains("ram 1500")
        || low_p.contains("primo")
    {
        return CarHitbox::Hybrid;
    }

    // Dominus Hitbox
    if low_p.starts_with("dominus")
        || low_p == "aftershock"
        || low_p.contains("audi r8")
        || low_p.contains("time machine")
        || low_p.contains("charger")
        || low_p.contains("diestro")
        || low_p.contains("viper")
        || low_p == "ecto-1"
        || (low_p.contains("mustang") && !low_p.contains("mach-e"))
        || (low_p.contains("bmw") && !low_p.contains("1 series"))
        || low_p.contains("mclaren")
        || low_p.contains("gazella")
        || low_p.starts_with("guardian")
        || low_p == "hotshot"
        || low_p.contains("imperator")
        || low_p == "ripper"
        || low_p.starts_with("ronin")
        || low_p.starts_with("maverick")
        || low_p.contains("lamborghini")
        || low_p.contains("porsche")
        || low_p.contains("nascar")
        || low_p.contains("ferrari")
        || low_p.contains("mercedes")
        || low_p.contains("corvette")
        || low_p.contains("cadillac")
        || (low_p.contains("aston martin") && !low_p.contains("db5"))
        || low_p.contains("bumblebee")
        || low_p.contains("maestro")
        || low_p.contains("chikara")
        || low_p == "masamune"
        || low_p.contains("maserati")
        || low_p.contains("k.i.t.t.")
        || low_p == "nemesis"
        || low_p.contains("peregrine")
        || low_p.contains("lockjaw")
        || low_p.contains("tyranno")
        || low_p.contains("batmobile (1989)")
        || low_p.contains("batmobile (2022)")
        || low_p.contains("mcqueen")
        || low_p.contains("werewolf")
        || low_p == "mamba"
        || low_p.contains("nissan z")
        || low_p.contains("350z")
        || low_p.contains("fairlady")
        || low_p.contains("gt-r nismo")
    {
        return CarHitbox::Dominus;
    }

    // Octane Hitbox (standard & compact hatchbacks/SUVs)
    CarHitbox::Octane
}

// ── Active Swaps Scanner & Game Integrity Health Checker ─────────────────────

#[derive(Debug, Clone, Default)]
pub struct CookedHealthReport {
    pub cooked_exists: bool,
    pub scan_error: Option<String>,
    pub total_bak_files: usize,
    pub missing_vault_backups: Vec<String>,
    pub damaged_avatar_borders: Vec<String>,
    pub contaminated_backups: Vec<(String, String)>,
    pub stale_vanilla_baks: Vec<String>,
    pub externally_updated_files: Vec<String>,
    pub cache_file_count: usize,
    pub cache_bytes: u64,
    pub underpass_swapped: bool,
    pub bak_filenames: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct HealthRepairSummary {
    pub unresolved: Vec<String>,
    pub synced_vault: usize,
    pub repaired_borders: usize,
    pub healed_contaminated_baks: usize,
    pub unrecoverable_contaminated: Vec<String>,
    pub cleaned_stale_baks: usize,
    pub adopted_updated_files: usize,
    pub cleaned_temp_files: usize,
    pub cleaned_stale_pkgs: Vec<String>,
    pub adopted_updated_pkgs: Vec<String>,
    pub repaired_border_pkgs: Vec<String>,
}

/// Scans `cooked_dir`, scoped `Pristine Vault`, and the RL texture cache to report integrity & contamination.
pub fn inspect_cooked_health(cooked_dir: &Path) -> CookedHealthReport {
    let mut rep = CookedHealthReport {
        cooked_exists: cooked_dir.is_dir(),
        scan_error: None,
        total_bak_files: 0,
        missing_vault_backups: Vec::new(),
        damaged_avatar_borders: Vec::new(),
        contaminated_backups: Vec::new(),
        stale_vanilla_baks: Vec::new(),
        externally_updated_files: Vec::new(),
        cache_file_count: 0,
        cache_bytes: 0,
        underpass_swapped: false,
        bak_filenames: Vec::new(),
    };

    let mut border_candidates: Vec<(String, String, PathBuf)> = Vec::new();
    let mut bak_low_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut bak_check_items: Vec<(String, PathBuf, PathBuf)> = Vec::new();

    let entries = match fs::read_dir(cooked_dir) {
        Ok(entries) => entries,
        Err(e) => {
            rep.scan_error = Some(format!("Cannot read {} · {e}", cooked_dir.display()));
            return rep;
        }
    };
    {
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    rep.scan_error = Some(format!("Incomplete folder scan · {e}"));
                    continue;
                }
            };
            let nm = entry.file_name().to_string_lossy().to_string();
            let low = nm.to_lowercase();
            if low.ends_with(".upk.bak")
                || low.ends_with(".bnk.bak")
                || low.ends_with(".bin.bak")
                || low.ends_with(".bmp.bak")
            {
                rep.total_bak_files += 1;
                let base_pkg = strip_bak_suffix_ci(&nm).to_string();
                let base_low = base_pkg.to_lowercase();
                if base_pkg.eq_ignore_ascii_case("Labs_Underpass_P.upk") {
                    rep.underpass_swapped = true;
                }
                bak_low_set.insert(base_low);
                rep.bak_filenames.push(base_pkg.clone());
                let live_p = cooked_dir.join(&base_pkg);
                let vpath = vault_backup_path(&live_p);
                if !vpath.is_file() || detect_file_contamination(&vpath, Some(&live_p)).is_some() {
                    rep.missing_vault_backups.push(base_pkg.clone());
                }
                bak_check_items.push((base_pkg, entry.path(), live_p));
            } else if (low.starts_with("avatarborder_") || low == "paca6f52bcd3aad77dd19_sf.upk")
                && !low.ends_with("_t_sf.upk")
                && low.ends_with("_sf.upk")
            {
                border_candidates.push((nm, low, entry.path()));
            }
        }
    }

    if !bak_check_items.is_empty() {
        let checked: Vec<(Option<(String, String)>, Option<String>, Option<String>)> = bak_check_items
            .into_par_iter()
            .map(|(base_pkg, bak_p, live_p)| {
                let contam = detect_file_contamination(&bak_p, Some(&live_p))
                    .map(|reason| (base_pkg.clone(), reason));
                let stale = if contam.is_none() && live_p.is_file() {
                    let same_size = fs::metadata(&bak_p)
                        .ok()
                        .zip(fs::metadata(&live_p).ok())
                        .is_some_and(|(a, b)| a.len() == b.len() && a.len() > 0);
                    let live_eq_bak = if same_size {
                        match (sha256_file_meta(&bak_p), sha256_file_meta(&live_p)) {
                            (Ok((h1, _, _)), Ok((h2, _, _))) => h1 == h2,
                            _ => false,
                        }
                    } else {
                        false
                    };
                    if live_eq_bak {
                        Some(base_pkg.clone())
                    } else {
                        None
                    }
                } else {
                    None
                };
                let ext_updated = if stale.is_none()
                    && live_p.is_file()
                    && check_live_identity(&live_p).is_err()
                    && validate_backup_file_integrity(&live_p)
                    && detect_file_contamination(&live_p, Some(&live_p)).is_none()
                {
                    Some(base_pkg)
                } else {
                    None
                };
                (contam, stale, ext_updated)
            })
            .collect();
        for (c, s, u) in checked {
            if let Some(item) = c {
                rep.contaminated_backups.push(item);
            }
            if let Some(pkg) = s {
                rep.stale_vanilla_baks.push(pkg);
            }
            if let Some(pkg) = u {
                rep.externally_updated_files.push(pkg);
            }
        }
        rep.contaminated_backups.sort_by(|a, b| a.0.cmp(&b.0));
        rep.stale_vanilla_baks.sort();
        rep.externally_updated_files.sort();
    }

    if !border_candidates.is_empty() {
        let mut damaged: Vec<String> = border_candidates
            .into_par_iter()
            .filter_map(|(nm, low, path)| {
                if !bak_low_set.contains(&low) && is_avatar_border_modified(&path) {
                    Some(nm)
                } else {
                    None
                }
            })
            .collect();
        damaged.sort();
        rep.damaged_avatar_borders = damaged;
    }

    if let Some(cache_dir) = rl_tagame_cache_dir() {
        if let Ok(entries) = fs::read_dir(&cache_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        rep.cache_file_count += 1;
                        rep.cache_bytes = rep.cache_bytes.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    // The per-install manifest is also evidence of an active swap if a .bak
    // was removed independently. Do not count unmodified vault copies.
    match tracked_modifications(cooked_dir) {
        Err(error) => rep.scan_error = Some(error),
        Ok(files) => for name in files {
            if bak_low_set.insert(name.to_lowercase()) {
                if name.eq_ignore_ascii_case("Labs_Underpass_P.upk") { rep.underpass_swapped = true; }
                let path = cooked_dir.join(&name);
                if check_restore_sources(&path).is_err() {
                    if check_live_identity(&path).is_err() && validate_backup_file_integrity(&path)
                        && detect_file_contamination(&path, Some(&path)).is_none() {
                        rep.externally_updated_files.push(name.clone());
                    } else {
                        rep.contaminated_backups.push((name.clone(), "No verified restore source".into()));
                    }
                }
                rep.bak_filenames.push(name);
            }
        }
    }
    rep.bak_filenames.sort();
    rep
}

/// Comprehensive health repair: enforces RL-closed guard, self-heals contaminated `.bak` files from
/// clean `Pristine Vault` copies, syncs validated uncontaminated `.bak` files into `Pristine Vault`,
/// cleans stale verified-vanilla `.bak` & orphan temp files, and repairs damaged avatar borders
/// (preferring clean `Pristine Vault` originals before lossy cutout repair).
pub fn repair_cooked_health_detailed(cooked_dir: &Path) -> Result<HealthRepairSummary, String> {
    ensure_rl_closed_for_write(cooked_dir)?;
    let rep = inspect_cooked_health(cooked_dir);
    if let Some(error) = rep.scan_error { return Err(error); }
    let mut sum = HealthRepairSummary::default();

    sum.cleaned_temp_files += cleanup_orphan_temp_files(cooked_dir);
    sum.cleaned_temp_files += cleanup_orphan_temp_files(&vault_dir_for_cooked(cooked_dir));

    let resolve_live_path = |pkg: &str| -> PathBuf { cooked_dir.join(pkg) };

    // 1. Heal contaminated `.bak` files from clean Pristine Vault copies (or repair avatar border `.bak`)
    for (pkg, _reason) in &rep.contaminated_backups {
        let live_p = resolve_live_path(pkg);
        let bak = bak_path_for(&live_p);
        let vpath = vault_backup_path(&live_p);
        if vpath.is_file() && detect_file_contamination(&vpath, Some(&live_p)).is_none() {
            if atomic_copy_file(&vpath, &bak).is_ok() {
                if let Ok((sha, sz, mt)) = sha256_file_meta(&vpath) {
                    record_manifest_pristine(&live_p, sha, sz, mt);
                }
                invalidate_avatar_border_cache(&live_p);
                sum.healed_contaminated_baks += 1;
                continue;
            }
        }
        if get_manifest_record(&live_p).and_then(|r| r.pristine_sha256).is_none()
            && is_avatar_border_modified(&bak) && repair_avatar_border_upk(&bak) {
            if !vpath.is_file() || detect_file_contamination(&vpath, Some(&live_p)).is_some() {
                let _ = atomic_copy_file(&bak, &vpath);
            }
            if let Ok((sha, sz, mt)) = sha256_file_meta(&bak) {
                record_manifest_pristine(&live_p, sha, sz, mt);
            }
            sum.healed_contaminated_baks += 1;
        } else {
            sum.unrecoverable_contaminated.push(pkg.clone());
        }
    }

    // 2. Sync validated, uncontaminated `.bak` files into Pristine Vault
    for pkg in &rep.missing_vault_backups {
        let live_p = resolve_live_path(pkg);
        let bak = bak_path_for(&live_p);
        let vpath = vault_backup_path(&live_p);
        if bak.is_file()
            && (get_manifest_record(&live_p).and_then(|r| r.pristine_sha256).is_some()
                || validate_backup_file_integrity(&bak))
            && detect_file_contamination(&bak, Some(&live_p)).is_none()
        {
            if atomic_copy_file(&bak, &vpath).is_ok() && detect_file_contamination(&vpath, Some(&live_p)).is_none() {
                if let Ok((sha, sz, mt)) = sha256_file_meta(&bak) {
                    record_manifest_pristine(&live_p, sha, sz, mt);
                }
                sum.synced_vault += 1;
            }
        }
    }

    // 3. Recheck all copies immediately before removing a redundant backup.
    for pkg in &rep.stale_vanilla_baks {
        let live_p = resolve_live_path(pkg);
        let bak = bak_path_for(&live_p);
        let vpath = vault_backup_path(&live_p);
        if bak.is_file() && detect_file_contamination(&bak, Some(&live_p)).is_none() {
            let Ok((hash, _, _)) = sha256_file_meta(&bak) else { continue };
            if !sha256_file_meta(&live_p).is_ok_and(|(h, _, _)| h == hash) {
                continue;
            }
            if !vpath.exists() && atomic_copy_file(&bak, &vpath).is_err() {
                continue;
            }
            if !sha256_file_meta(&vpath).is_ok_and(|(h, _, _)| h == hash) {
                continue;
            }
            if remove_file_checked(&bak).is_ok() {
                clear_manifest_modded(&live_p);
                sum.cleaned_stale_baks += 1;
                sum.cleaned_stale_pkgs.push(pkg.clone());
            }
        }
    }

    // 3b. Adopt valid post-patch vanilla files updated outside RL Swapper (archiving old vault copy first)
    for pkg in &rep.externally_updated_files {
        let live_p = resolve_live_path(pkg);
        if adopt_externally_updated_vanilla(&live_p).is_ok() {
            sum.adopted_updated_files += 1;
            sum.adopted_updated_pkgs.push(pkg.clone());
        }
    }

    // 4. Repair orphaned/damaged AvatarBorder_*_SF.upk files (clean Pristine Vault first, then cutout repair)
    for nm in &rep.damaged_avatar_borders {
        let live_p = cooked_dir.join(nm);
        if check_live_identity(&live_p).is_err() { continue; }
        let vpath = vault_backup_path(&live_p);
        let expected_sha = get_manifest_record(&live_p).and_then(|r| r.pristine_sha256);
        let vault_matches = match expected_sha.as_ref() {
            Some(exp) => sha256_file_meta(&vpath).is_ok_and(|(h, _, _)| &h == exp),
            None => true,
        };
        if vpath.is_file()
            && vault_matches
            && detect_file_contamination(&vpath, Some(&live_p)).is_none()
            && atomic_copy_file(&vpath, &live_p).is_ok()
        {
            clear_file_readonly(&live_p);
            invalidate_avatar_border_cache(&live_p);
            clear_manifest_modded(&live_p);
            sum.repaired_borders += 1;
            sum.repaired_border_pkgs.push(nm.clone());
        } else if expected_sha.is_none() && repair_avatar_border_upk(&live_p) {
            clear_manifest_modded(&live_p);
            sum.repaired_borders += 1;
            sum.repaired_border_pkgs.push(nm.clone());
        }
    }

    // A copy, permission change, or manifest write may have failed. Never
    // claim a clean result merely because no successful step was counted.
    let remaining = inspect_cooked_health(cooked_dir);
    if let Some(error) = remaining.scan_error {
        return Err(format!("Repair could not be verified · {error}"));
    }
    sum.unrecoverable_contaminated = remaining.contaminated_backups.into_iter().map(|(name, _)| name).collect();
    sum.unresolved.extend(remaining.missing_vault_backups);
    sum.unresolved.extend(remaining.damaged_avatar_borders);
    sum.unresolved.extend(remaining.stale_vanilla_baks);
    sum.unresolved.extend(remaining.externally_updated_files);
    sum.unresolved.sort();
    sum.unresolved.dedup();
    if sum.repaired_borders > 0 { clear_rl_texture_cache(); }
    Ok(sum)
}

/// Repairs any orphaned/modified `AvatarBorder_*_SF.upk` files and syncs missing `.bak` files to the Pristine Vault.
pub fn repair_cooked_health(cooked_dir: &Path) -> (usize, usize) {
    match repair_cooked_health_detailed(cooked_dir) {
        Ok(sum) => (sum.synced_vault + sum.healed_contaminated_baks, sum.repaired_borders),
        Err(_) => (0, 0),
    }
}

fn rl_tagame_cache_dir() -> Option<PathBuf> {
    let docs = dirs::document_dir()
        .or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Documents")))?;
    Some(
        docs.join("My Games")
            .join("Rocket League")
            .join("TAGame")
            .join("Cache"),
    )
}

/// Clears Rocket League's local cooked cache so swapped items & maps appear immediately.
pub fn clear_rl_texture_cache() {
    // A locked cache file must not invalidate an otherwise successful swap.
    let _ = clear_rl_texture_cache_checked();
}

pub fn clear_rl_texture_cache_checked() -> Result<usize, String> {
    if cfg!(test) || std::env::var_os("RL_SWAPPER_HUB_OVERRIDE").is_some() {
        return Ok(0);
    }
    let dir = rl_tagame_cache_dir().ok_or("Could not locate the Rocket League cache")?;
    clear_cache_files(&dir)
}

fn clear_cache_files(dir: &Path) -> Result<usize, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(format!("Cannot open the game cache · {e}")),
    };
    let mut removed = 0;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Cannot list cache files · {e}"))?;
        if entry.file_type().map_err(|e| format!("Cannot check cache file · {e}"))?.is_file() {
            match fs::remove_file(entry.path()) {
                Ok(()) => removed += 1,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(format!("Cleared {removed} files. Could not remove {} · {e}", entry.path().display())),
            }
        }
    }
    Ok(removed)
}

/// Checks if `RocketLeague.exe` is currently running on Windows.
pub fn is_rocket_league_running() -> bool {
    #[cfg(target_os = "windows")]
    unsafe {
        use winapi::um::handleapi::{CloseHandle, INVALID_HANDLE_VALUE};
        use winapi::um::tlhelp32::{
            CreateToolhelp32Snapshot, Process32First, Process32Next, PROCESSENTRY32, TH32CS_SNAPPROCESS,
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
                if exe_bytes.eq_ignore_ascii_case(b"rocketleague.exe") {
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
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Finds an item by its official Rocket League Product ID (used by AlphaConsole BodyID / SkinID presets).
pub fn find_catalog_item_by_id(catalog: &[CatalogItem], id: i64) -> Option<CatalogItem> {
    catalog.iter().find(|it| it.id == id).cloned()
}

/// Maps a car body or decal package/product name to the canonical UV label (`Octane`, `Fennec`, `Dominus`, etc.).
pub fn detect_car_uv_label(pkg_or_name: &str) -> Option<&'static str> {
    let low = pkg_or_name.to_lowercase();
    if (low.contains("skin_grain_")
        || low.contains("body_grain")
        || (low.contains("fennec") && !low.contains("zr-f") && !low.contains("zrf")))
        && !low.contains("multigrain")
        && !low.contains("migraine")
    {
        Some("Fennec")
    } else if (low.contains("musclecar") || low.contains("dominus")) && !low.contains("dominus gt") && !low.contains("musclecar2") {
        Some("Dominus")
    } else if (low.contains("octane") || low.contains("pepe_")) && !low.contains("zsr") {
        Some("Octane")
    } else if low.contains("skin_force_") || low.contains("body_force") || low.contains("breakout") {
        Some("Breakout")
    } else if low.contains("skin_backfire_") || low.contains("backfire") {
        Some("Backfire")
    } else {
        None
    }
}

// ── Steam & Epic Games Rocket League Auto-Discovery + Launcher ──────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RlPlatform {
    Epic,
    Steam,
    Manual,
}

impl RlPlatform {
    pub fn label(self) -> &'static str {
        match self {
            Self::Epic => "Epic Games",
            Self::Steam => "Steam",
            Self::Manual => "Local",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RlInstallation {
    pub platform: RlPlatform,
    pub root_dir: PathBuf,
    pub cooked_dir: PathBuf,
    pub exe_path: PathBuf,
}

#[cfg(target_os = "windows")]
pub(super) fn read_win_reg_sz(hive_is_hkcu: bool, subkey: &str, value_name: &str) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use winapi::shared::minwindef::HKEY;
    use winapi::um::winnt::KEY_READ;
    use winapi::um::winreg::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    };

    unsafe {
        let root: HKEY = if hive_is_hkcu { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
        let sub_w: Vec<u16> = std::ffi::OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
        let val_w: Vec<u16> = std::ffi::OsStr::new(value_name).encode_wide().chain(Some(0)).collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut byte_len = (buf.len() * 2) as u32;
        let mut reg_type = 0u32;
        let status = RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        );
        RegCloseKey(hkey);
        if status != 0 || byte_len < 2 {
            return None;
        }
        let u16_len = (byte_len as usize) / 2;
        let slice = &buf[..u16_len];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let s = String::from_utf16_lossy(&slice[..end]).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn read_win_reg_sz(_hive_is_hkcu: bool, _subkey: &str, _value_name: &str) -> Option<String> {
    None
}

/// Parses Steam `libraryfolders.vdf` text and extracts library root paths.
pub fn parse_steam_library_folders_vdf(vdf_text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf_text.lines() {
        let trimmed = line.trim();
        let mut parts = Vec::new();
        let mut chars = trimmed.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '"' {
                let mut val = String::new();
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            val.push(esc);
                        }
                    } else if c == '"' {
                        break;
                    } else {
                        val.push(c);
                    }
                }
                parts.push(val);
            }
        }
        if parts.len() >= 2 && (parts[0].eq_ignore_ascii_case("path") || parts[0].chars().all(|c| c.is_ascii_digit())) {
            let cand = PathBuf::from(&parts[1]);
            if parts[1].contains(':') || parts[1].starts_with('/') {
                out.push(cand);
            }
        }
    }
    out
}

/// Parses Epic `LauncherInstalled.dat` JSON and extracts Rocket League (`AppName == "Sugar"`) install root(s).
pub fn parse_epic_launcher_installed_dat(json_text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return out;
    };
    if let Some(list) = val.get("InstallationList").and_then(|v| v.as_array()) {
        for item in list {
            let app = item.get("AppName").and_then(|v| v.as_str()).unwrap_or("");
            if app.eq_ignore_ascii_case("Sugar") {
                if let Some(loc) = item.get("InstallLocation").and_then(|v| v.as_str()) {
                    if !loc.trim().is_empty() {
                        out.push(PathBuf::from(loc.trim()));
                    }
                }
            }
        }
    }
    out
}

/// Discovers installed Rocket League copies across Steam (`libraryfolders.vdf` + Registry),
/// Epic Games (`LauncherInstalled.dat` + `Manifests\*.item`), and standard disk locations.
pub fn discover_rl_installations() -> Vec<RlInstallation> {
    let mut cands: Vec<(RlPlatform, PathBuf)> = Vec::new();

    // 1. Epic Games Launcher metadata
    let prog_data = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".into());
    let epic_dat = PathBuf::from(&prog_data)
        .join("Epic")
        .join("UnrealEngineLauncher")
        .join("LauncherInstalled.dat");
    if let Ok(txt) = fs::read_to_string(&epic_dat) {
        for root in parse_epic_launcher_installed_dat(&txt) {
            cands.push((RlPlatform::Epic, root));
        }
    }
    let epic_manifests = PathBuf::from(&prog_data)
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    if let Ok(entries) = fs::read_dir(&epic_manifests) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("item")) {
                if let Ok(txt) = fs::read_to_string(&p) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                        let app = v.get("AppName").and_then(|s| s.as_str()).unwrap_or("");
                        let disp = v.get("DisplayName").and_then(|s| s.as_str()).unwrap_or("");
                        if app.eq_ignore_ascii_case("Sugar") || disp.eq_ignore_ascii_case("Rocket League") {
                            if let Some(loc) = v.get("InstallLocation").and_then(|s| s.as_str()) {
                                cands.push((RlPlatform::Epic, PathBuf::from(loc)));
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Steam Registry + libraryfolders.vdf
    let mut steam_roots = Vec::new();
    if let Some(s1) = read_win_reg_sz(true, r"Software\Valve\Steam", "SteamPath") {
        steam_roots.push(PathBuf::from(s1.replace('/', "\\")));
    }
    if let Some(s2) = read_win_reg_sz(false, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath") {
        steam_roots.push(PathBuf::from(s2));
    }
    steam_roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
    for sr in steam_roots {
        cands.push((RlPlatform::Steam, sr.join("steamapps").join("common").join("rocketleague")));
        let vdf_p = sr.join("steamapps").join("libraryfolders.vdf");
        if let Ok(vdf_txt) = fs::read_to_string(&vdf_p) {
            for lib in parse_steam_library_folders_vdf(&vdf_txt) {
                cands.push((RlPlatform::Steam, lib.join("steamapps").join("common").join("rocketleague")));
            }
        }
    }

    // 3. Common drive fallbacks
    for (plat, root_str) in [
        (RlPlatform::Epic, r"C:\Program Files\Epic Games\rocketleague"),
        (RlPlatform::Steam, r"C:\Program Files (x86)\Steam\steamapps\common\rocketleague"),
        (RlPlatform::Epic, r"D:\Epic Games\rocketleague"),
        (RlPlatform::Steam, r"D:\SteamLibrary\steamapps\common\rocketleague"),
        (RlPlatform::Epic, r"E:\Epic Games\rocketleague"),
        (RlPlatform::Steam, r"E:\SteamLibrary\steamapps\common\rocketleague"),
    ] {
        cands.push((plat, PathBuf::from(root_str)));
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (plat, root) in cands {
        let cooked = root.join("TAGame").join("CookedPCConsole");
        if !cooked.is_dir() {
            continue;
        }
        let key = cooked
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase();
        if seen.insert(key) {
            let exe = root.join("Binaries").join("Win64").join("RocketLeague.exe");
            out.push(RlInstallation {
                platform: plat,
                root_dir: root,
                cooked_dir: cooked,
                exe_path: exe,
            });
        }
    }
    out
}

/// Detects the platform (`Epic`, `Steam`, or `Manual`) corresponding to a `CookedPCConsole` folder.
pub fn infer_platform_from_cooked_dir(cooked_dir: &Path) -> RlPlatform {
    let low = cooked_dir.to_string_lossy().to_lowercase();
    if low.contains("steamapps") || low.contains("\\steam\\") {
        RlPlatform::Steam
    } else if low.contains("epic games") || low.contains("epicgames") {
        RlPlatform::Epic
    } else {
        for inst in discover_rl_installations() {
            if inst.cooked_dir.to_string_lossy().eq_ignore_ascii_case(&cooked_dir.to_string_lossy()) {
                return inst.platform;
            }
        }
        RlPlatform::Manual
    }
}

/// Terminates running `RocketLeague.exe` process(es) and waits up to `timeout_ms` for file handles to unlock.
/// Returns `Ok(true)` if at least one running process was closed, or `Ok(false)` if RL was not running.
pub fn close_rocket_league_and_wait(timeout_ms: u64) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use winapi::um::handleapi::{CloseHandle, INVALID_HANDLE_VALUE};
        use winapi::um::processthreadsapi::{OpenProcess, TerminateProcess};
        use winapi::um::tlhelp32::{
            CreateToolhelp32Snapshot, Process32First, Process32Next, PROCESSENTRY32, TH32CS_SNAPPROCESS,
        };
        use winapi::um::winnt::PROCESS_TERMINATE;

        let mut pids: Vec<u32> = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap != INVALID_HANDLE_VALUE {
                let mut entry: PROCESSENTRY32 = std::mem::zeroed();
                entry.dwSize = std::mem::size_of::<PROCESSENTRY32>() as u32;
                if Process32First(snap, &mut entry) != 0 {
                    loop {
                        let name = std::ffi::CStr::from_ptr(entry.szExeFile.as_ptr())
                            .to_string_lossy()
                            .to_lowercase();
                        if name == "rocketleague.exe" {
                            pids.push(entry.th32ProcessID);
                        }
                        if Process32Next(snap, &mut entry) == 0 {
                            break;
                        }
                    }
                }
                CloseHandle(snap);
            }
        }
        if pids.is_empty() {
            return Ok(false);
        }
        let mut signaled = false;
        for pid in pids {
            unsafe {
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !h.is_null() {
                    if TerminateProcess(h, 0) != 0 {
                        signaled = true;
                    }
                    CloseHandle(h);
                }
            }
        }
        if !signaled && is_rocket_league_running() {
            return Err("Could not close RocketLeague.exe (try closing it manually).".into());
        }
        let start = std::time::Instant::now();
        let limit = std::time::Duration::from_millis(timeout_ms.max(250));
        while is_rocket_league_running() {
            if start.elapsed() >= limit {
                return Err("Timed out waiting for RocketLeague.exe to close.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        // Brief grace delay so Epic Games Launcher / Steam registers the process exit before relaunching
        std::thread::sleep(std::time::Duration::from_millis(350));
        Ok(true)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = timeout_ms;
        Ok(false)
    }
}

#[cfg(target_os = "windows")]
fn shell_open_launch_uri(uri: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::shellapi::ShellExecuteW;
    use winapi::um::winuser::SW_SHOWNORMAL;

    let op: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = std::ffi::OsStr::new(uri).encode_wide().chain(Some(0)).collect();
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
        return Err(format!("Failed opening launch URI (ShellExecuteW code {})", res));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn shell_open_launch_uri(uri: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(uri)
        .spawn()
        .map_err(|e| format!("Failed opening launch URI: {e}"))?;
    Ok(())
}

/// Builds fast-boot UE3 flags for Rocket League (`-nomovie`, `-nosplash`, and optional `-noeac`).
pub fn build_fast_launch_args(_cooked_dir: &Path, steam_no_eac: bool) -> Vec<&'static str> {
    let mut args = vec!["-nomovie", "-nosplash"];
    if steam_no_eac {
        args.push("-noeac");
    }
    args
}

pub fn build_steam_launch_uri(cooked_dir: &Path, steam_no_eac: bool) -> String {
    let args = build_fast_launch_args(cooked_dir, steam_no_eac).join("%20");
    format!("steam://rungameid/252950//{}", args)
}

/// Launches Rocket League via Epic Games (`Sugar`), Steam (`252950`, with fast-boot flags), or direct executable.
pub fn launch_rocket_league(
    cooked_dir: &Path,
    override_platform: Option<RlPlatform>,
    steam_no_eac: bool,
) -> Result<String, String> {
    if is_rocket_league_running() {
        return Err("Rocket League is already running.".into());
    }
    let plat = override_platform.unwrap_or_else(|| infer_platform_from_cooked_dir(cooked_dir));

    match plat {
        RlPlatform::Steam => {
            let uri = build_steam_launch_uri(cooked_dir, steam_no_eac);
            shell_open_launch_uri(&uri).map_err(|e| format!("Failed launching Steam URI: {e}"))?;
            Ok(if steam_no_eac {
                "Launching Rocket League via Steam (fast boot, -noeac)...".into()
            } else {
                "Launching Rocket League via Steam (fast boot)...".into()
            })
        }
        RlPlatform::Epic => {
            let uri = "com.epicgames.launcher://apps/9773aa1aa54f4f7b80e44bef04986cea%3A530145df28a24424923f5828cc9031a1%3ASugar?action=launch&silent=true";
            shell_open_launch_uri(uri).map_err(|e| format!("Failed launching Epic Games URI: {e}"))?;
            Ok("Launching Rocket League via Epic Games...".into())
        }
        RlPlatform::Manual => {
            let exe = cooked_dir
                .parent()
                .and_then(|p| p.parent())
                .map(|r| r.join("Binaries").join("Win64").join("RocketLeague.exe"))
                .ok_or("Could not resolve RocketLeague.exe from CookedPCConsole path")?;
            if !exe.is_file() {
                return Err(format!("RocketLeague.exe not found at {}", exe.display()));
            }
            let mut cmd = std::process::Command::new(&exe);
            cmd.args(build_fast_launch_args(cooked_dir, steam_no_eac));
            cmd.spawn().map_err(|e| format!("Failed starting RocketLeague.exe: {e}"))?;
            Ok("Launched RocketLeague.exe (fast boot)".into())
        }
    }
}

/// Closes Rocket League if it is currently running and immediately relaunches it with fast-boot flags.
pub fn restart_rocket_league(
    cooked_dir: &Path,
    override_platform: Option<RlPlatform>,
    steam_no_eac: bool,
) -> Result<String, String> {
    let was_running = close_rocket_league_and_wait(4000)?;
    let msg = launch_rocket_league(cooked_dir, override_platform, steam_no_eac)?;
    Ok(if was_running {
        format!("Closed RL — {}", msg)
    } else {
        msg
    })
}

#[cfg(test)]
mod health_tests {
    use super::*;

    #[test]
    fn manual_cache_cleanup_counts_only_removed_files_and_reports_failures() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("child");
        fs::create_dir(&nested).unwrap();
        let fixture = nested.join("keep.dat");
        fs::write(&fixture, b"keep").unwrap();
        assert!(clear_cache_files(&fixture).is_err());
        fs::write(dir.path().join("one.cache"), b"cache").unwrap();
        assert_eq!(clear_cache_files(dir.path()).unwrap(), 1);
        assert_eq!(clear_cache_files(dir.path()).unwrap(), 0);
        assert_eq!(fs::read(fixture).unwrap(), b"keep");
    }

    #[test]
    fn inaccessible_game_directory_is_never_reported_as_clean() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("NoSuchGame");
        let report = inspect_cooked_health(&path);
        assert!(!report.cooked_exists);
        assert!(report.scan_error.as_deref().unwrap().contains("NoSuchGame"));
        assert!(repair_cooked_health_detailed(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn inspect_cooked_health_detects_upk_bnk_and_bin_backups() {
        let root = std::env::temp_dir().join("rl_test_health_all_baks");
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();

        fs::write(cooked.join("Boost_Alpha_SF.upk.bak"), b"upk").unwrap();
        fs::write(cooked.join("VO_ScoreGoal.bnk.bak"), b"bnk").unwrap();
        fs::write(cooked.join("Coalesced_INT.bin.bak"), b"bin").unwrap();

        let rep = inspect_cooked_health(&cooked);
        assert_eq!(rep.total_bak_files, 3);
        assert!(rep.bak_filenames.iter().any(|s| s == "Boost_Alpha_SF.upk"));
        assert!(rep.bak_filenames.iter().any(|s| s == "VO_ScoreGoal.bnk"));
        assert!(rep.bak_filenames.iter().any(|s| s == "Coalesced_INT.bin"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_fast_launch_args_includes_nosplash_and_optional_noeac() {
        let root = std::env::temp_dir().join("rl_test_fast_launch_args");
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();

        assert_eq!(build_fast_launch_args(&cooked, false), vec!["-nomovie", "-nosplash"]);
        assert_eq!(build_fast_launch_args(&cooked, true), vec!["-nomovie", "-nosplash", "-noeac"]);
        assert_eq!(
            build_steam_launch_uri(&cooked, true),
            "steam://rungameid/252950//-nomovie%20-nosplash%20-noeac"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mercedes_amg_gt_r_is_not_classified_as_merc_hitbox() {
        assert_ne!(body_hitbox_for_item("Mercedes-AMG GT R", "Body_AMG_SF.upk"), CarHitbox::Merc);
        assert_eq!(body_hitbox_for_item("Merc", "Body_Merc_SF.upk"), CarHitbox::Merc);
    }

    #[test]
    fn update_61_and_previously_mismatched_bodies_have_verified_hitboxes() {
        // Update 61 bodies
        assert_eq!(body_hitbox_for_item("Audi R8", "pf737edeb48d91e8978d5_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("Ferrari FXX-K EVO", "p3662d87dbaeade010561_SF.upk"), CarHitbox::Breakout);
        assert_eq!(body_hitbox_for_item("Ford Focus RS", "p06e5d5989f3b473d14ca_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Cadillac Escalade-V", "p2e0952cbed2da5a64be9_SF.upk"), CarHitbox::Hybrid);
        assert_eq!(body_hitbox_for_item("Nissan Skyline RLE T1", "pa904d0d86423b5395a35_SF.upk"), CarHitbox::Hybrid);
        assert_eq!(body_hitbox_for_item("Nissan Skyline RLE T2", "pfa41cbf9e2912099eb3c_SF.upk"), CarHitbox::Hybrid);

        // Previously misclassified cars across all 7 categories
        assert_eq!(body_hitbox_for_item("007's Aston Martin DB5", "body_amber_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("BMW 1 Series", "body_bober_T1_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Ford Mustang Mach-E RLE", "body_elm_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Shokunin", "body_zaku_t1_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Patty Wagon", "body_lionsmane_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Gummi Ship", "body_opticorange_SF.upk"), CarHitbox::Octane);
        assert_eq!(body_hitbox_for_item("Batmobile (1989)", "body_eggplant_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("McLaren 570S", "body_ron_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("McLaren 765LT", "body_ran_SF.upk"), CarHitbox::Breakout);
        assert_eq!(body_hitbox_for_item("McLaren Senna", "body_bullet_SF.upk"), CarHitbox::Breakout);
        assert_eq!(body_hitbox_for_item("Centio", "body_pumpernickel_SF.upk"), CarHitbox::Plank);
        assert_eq!(body_hitbox_for_item("Bugatti Centodieci", "body_ten_SF.upk"), CarHitbox::Plank);
        assert_eq!(body_hitbox_for_item("Lightning McQueen", "body_pixie_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("Homer's Car", "body_sprinkle_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("Nissan Z Performance", "body_sassy_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("Nissan 350Z", "body_zedthirty_SF.upk"), CarHitbox::Dominus);
        assert_eq!(body_hitbox_for_item("Porsche 918 Spyder", "body_bawu_SF.upk"), CarHitbox::Breakout);
        assert_eq!(body_hitbox_for_item("Porsche Cayenne Turbo Electric", "body_bluetorque_SF.upk"), CarHitbox::Hybrid);
        assert_eq!(body_hitbox_for_item("Fast & Furious Mazda RX-7", "body_pete_SF.upk"), CarHitbox::Breakout);
        assert_eq!(body_hitbox_for_item("Ford Bronco Raptor RLE", "body_fbrn_SF.upk"), CarHitbox::Merc);
        assert_eq!(body_hitbox_for_item("The Mystery Machine", "body_banjo_SF.upk"), CarHitbox::Merc);
        assert_eq!(body_hitbox_for_item("Psyclops", "body_tritip_SF.upk"), CarHitbox::Custom);

        // Longitudinal shifted hitbox offsets
        assert_eq!(body_hitbox_x_shift("body_cured_sf.upk"), Some(-12.5));
        assert_eq!(body_hitbox_x_shift("body_smoke_SF.upk"), Some(10.25));
        assert_eq!(body_hitbox_x_shift("body_pixie_SF.upk"), Some(6.75));
        assert_eq!(body_hitbox_x_shift("body_pete_SF.upk"), Some(3.25));
        assert_eq!(body_hitbox_x_shift("pf737edeb48d91e8978d5_SF.upk"), None);
        assert_eq!(body_hitbox_x_shift("Body_Octane_SF.upk"), None);
    }

    #[test]
    fn parse_hitbox_from_decrypted_header_reads_standard_and_custom_presets() {
        let build_hdr = |preset_name: &str, as_custom_export: bool| -> (Vec<u8>, UpkPrefix) {
            let mut hdr = Vec::new();
            let names = ["None", "TAGame", "HandlingPreset_TA", "Presets", preset_name];
            for n in names {
                hdr.extend_from_slice(&serialize_name_entry(n, 0));
            }
            let import_offset = hdr.len();
            let import_count = if as_custom_export { 1 } else { 2 };
            let push_imp = |buf: &mut Vec<u8>, cls_pkg: i32, cls_nm: i32, outer: i32, obj_nm: i32| {
                buf.extend_from_slice(&cls_pkg.to_le_bytes());
                buf.extend_from_slice(&0i32.to_le_bytes());
                buf.extend_from_slice(&cls_nm.to_le_bytes());
                buf.extend_from_slice(&0i32.to_le_bytes());
                buf.extend_from_slice(&outer.to_le_bytes());
                buf.extend_from_slice(&obj_nm.to_le_bytes());
                buf.extend_from_slice(&0i32.to_le_bytes());
            };
            if as_custom_export {
                // IMP[-1]: Core.Class HandlingPreset_TA
                push_imp(&mut hdr, 1, 2, 0, 2);
            } else {
                // IMP[-1]: Package Presets, IMP[-2]: HandlingPreset_TA <preset_name>
                push_imp(&mut hdr, 1, 1, 0, 3);
                push_imp(&mut hdr, 1, 2, -1, 4);
            }
            let export_offset = hdr.len();
            let export_count = if as_custom_export { 1 } else { 0 };
            if as_custom_export {
                let mut exp = vec![0u8; 72];
                exp[0..4].copy_from_slice(&(-1i32).to_le_bytes()); // class = IMP[-1] (HandlingPreset_TA)
                exp[12..16].copy_from_slice(&4i32.to_le_bytes());  // object_name = preset_name
                hdr.extend_from_slice(&exp);
            }
            let pfx = UpkPrefix {
                file_version: 868,
                licensee_version: 32,
                total_header_size: hdr.len(),
                folder_name: "None".into(),
                package_flags: 0,
                package_flags_off: 0,
                name_count: names.len(),
                name_offset: 0,
                export_count,
                export_offset,
                import_count,
                import_offset,
                depends_offset: hdr.len(),
                garbage_size: 0,
                compressed_chunks_offset: 0,
                ctr_nonce: None,
                total_header_size_off: 0,
                name_count_off: 0,
                name_offset_off: 0,
                export_count_off: 0,
                export_offset_off: 0,
                import_count_off: 0,
                import_offset_off: 0,
                depends_offset_off: 0,
                import_export_guids_offset_off: 0,
                thumbnail_table_offset_off: 0,
                generations_count: 0,
                generations_entries_off: 0,
                compression_flags_off: 0,
                texture_allocations_off: 0,
                compression_meta_off: 0,
            };
            (hdr, pfx)
        };

        let (hdr_dom, pfx_dom) = build_hdr("MuscleCar", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_dom, &pfx_dom), Some(CarHitbox::Dominus));

        let (hdr_brk, pfx_brk) = build_hdr("LongCar", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_brk, &pfx_brk), Some(CarHitbox::Breakout));

        let (hdr_hyb, pfx_hyb) = build_hdr("Hybrid", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_hyb, &pfx_hyb), Some(CarHitbox::Hybrid));

        let (hdr_plk, pfx_plk) = build_hdr("Plank", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_plk, &pfx_plk), Some(CarHitbox::Plank));

        let (hdr_mrc, pfx_mrc) = build_hdr("Merc", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_mrc, &pfx_mrc), Some(CarHitbox::Merc));

        let (hdr_oct, pfx_oct) = build_hdr("Octane", false);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_oct, &pfx_oct), Some(CarHitbox::Octane));

        let (hdr_cust, pfx_cust) = build_hdr("Body_Tritip_Handling", true);
        assert_eq!(parse_hitbox_from_decrypted_header(&hdr_cust, &pfx_cust), Some(CarHitbox::Custom));
    }

    #[test]
    fn package_needs_restore_is_false_after_clean_restore_with_permanent_vault() {
        let root = std::env::temp_dir().join("rl_test_pkg_needs_restore");
        let _ = fs::remove_dir_all(&root);
        let cooked = root.join("TAGame").join("CookedPCConsole");
        fs::create_dir_all(&cooked).unwrap();

        let target = cooked.join("Beach_P.upk");
        fs::write(&target, b"\xc1\x83\x2a\x9eVANILLA_BEACH_P_BYTES___________").unwrap();
        assert!(!package_needs_restore(&target));

        commit_swapped_bytes(&target, b"MODDED_BEACH_P_BYTES").unwrap();
        assert!(package_needs_restore(&target));
        assert!(restore_single_package(&target));
        // Pristine Vault stays permanently on disk, but the file is clean vanilla -> must NOT need restore!
        assert!(vault_backup_path(&target).is_file());
        assert!(!bak_path_for(&target).exists());
        assert!(!package_needs_restore(&target));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rewire_header_surgical_preserves_donor_fxactor_and_boost_cone_paths() {
        // Synthetic UPK header matching Fennec (`body_grain_SF.upk`):
        // - EXP[1]: Core.Package `body_grain` (outer=0)
        // - EXP[2]: ProductAsset_Body_TA `Body_Grain` (outer=+1)
        // - EXP[3]: FXActor_TA `FXActor` (outer=+1 -> `body_grain.FXActor`)
        // - EXP[4]: Core.Package `body_grain_SF` (outer=0)
        // - IMP[-1]: Core.Class `Package`
        // - IMP[-2]: Core.Class `ProductAsset_Body_TA`
        // - IMP[-3]: Engine.StaticMesh `Body_Grain_BoostConeMesh_SM` (outer=+1 -> EXP[1] `body_grain`)
        // - IMP[-4]: Core.Class `FXActor_TA`
        // - IMP[-5]: Engine.StaticMesh `SF_Outer_Test` (outer=+4 -> EXP[4] `body_grain_SF`)
        let mut hdr = Vec::new();
        let names = [
            "Core",
            "Class",
            "Package",
            "Engine",
            "StaticMesh",
            "ProductAsset_Body_TA",
            "body_grain",
            "Body_Grain",
            "Body_Grain_BoostConeMesh_SM",
            "FXActor_TA",
            "FXActor",
            "body_grain_SF",
            "SF_Outer_Test",
        ];
        for n in &names {
            hdr.extend_from_slice(&serialize_name_entry(n, 0x0007_0010_0000_0000));
        }
        let import_off = hdr.len();
        let push_imp = |buf: &mut Vec<u8>, cp: i32, cn: i32, out: i32, on: i32| {
            let mut r = [0u8; 28];
            write_i32_le(&mut r, 0, cp);
            write_i32_le(&mut r, 8, cn);
            write_i32_le(&mut r, 16, out);
            write_i32_le(&mut r, 20, on);
            buf.extend_from_slice(&r);
        };
        push_imp(&mut hdr, 0, 1, 0, 2);   // IMP[-1]: Core.Class Package
        push_imp(&mut hdr, 0, 1, 0, 5);   // IMP[-2]: Core.Class ProductAsset_Body_TA
        push_imp(&mut hdr, 3, 4, 1, 8);   // IMP[-3]: Engine.StaticMesh Body_Grain_BoostConeMesh_SM (outer=+1)
        push_imp(&mut hdr, 0, 1, 0, 9);   // IMP[-4]: Core.Class FXActor_TA
        push_imp(&mut hdr, 3, 4, 4, 12);  // IMP[-5]: Engine.StaticMesh SF_Outer_Test (outer=+4 -> body_grain_SF)

        let export_off = hdr.len();
        let mut exp1 = vec![0u8; 72];
        write_i32_le(&mut exp1, 0, -1); // Core.Package
        write_i32_le(&mut exp1, 8, 0);  // outer=0
        write_i32_le(&mut exp1, 12, 6); // body_grain
        write_i32_le(&mut exp1, 32, 12);
        write_i64_le(&mut exp1, 36, 4096);
        hdr.extend_from_slice(&exp1);

        let mut exp2 = vec![0u8; 72];
        write_i32_le(&mut exp2, 0, -2); // ProductAsset_Body_TA
        write_i32_le(&mut exp2, 8, 1);  // outer=+1
        write_i32_le(&mut exp2, 12, 7); // Body_Grain
        write_i32_le(&mut exp2, 32, 128);
        write_i64_le(&mut exp2, 36, 4108);
        hdr.extend_from_slice(&exp2);

        let mut exp3 = vec![0u8; 72];
        write_i32_le(&mut exp3, 0, -4);  // FXActor_TA
        write_i32_le(&mut exp3, 8, 1);   // outer=+1
        write_i32_le(&mut exp3, 12, 10); // FXActor
        write_i32_le(&mut exp3, 32, 64);
        write_i64_le(&mut exp3, 36, 4236);
        hdr.extend_from_slice(&exp3);

        let mut exp4 = vec![0u8; 72];
        write_i32_le(&mut exp4, 0, -1);  // Core.Package
        write_i32_le(&mut exp4, 8, 0);   // outer=0
        write_i32_le(&mut exp4, 12, 11); // body_grain_SF
        write_i32_le(&mut exp4, 32, 12);
        write_i64_le(&mut exp4, 36, 4300);
        hdr.extend_from_slice(&exp4);

        let depends_off = hdr.len();
        hdr.extend_from_slice(&[0u8; 16]);
        let chunks_off = hdr.len();
        hdr.extend_from_slice(&0i32.to_le_bytes());

        let target_chain = vec![("Body_Octane".to_string(), 0), ("Body_Octane".to_string(), 0)];
        let target_sf = ("Body_Octane_SF".to_string(), 0);
        let (new_hdr, delta, new_nc, new_ic, new_ec, new_ioff, new_eoff, new_doff) = rewire_header_surgical(
            &hdr,
            import_off,
            export_off,
            depends_off,
            names.len(),
            5,
            4,
            chunks_off,
            "body_grain.Body_Grain",
            "body_grain_SF",
            &target_chain,
            &target_sf,
            36,
        )
        .expect("rewire must succeed");

        assert_eq!(new_ec, 5, "Must append dedicated Core.Package 'Body_Octane' at EXP[5] while keeping EXP[1] 'body_grain'");
        assert_eq!(new_ic, 6, "Must append preserved Core.Package 'body_grain_SF' import at IMP[-6]");
        assert_eq!(new_eoff - new_ioff, 6 * 28);
        assert_eq!((chunks_off as isize + delta) as usize - new_doff, chunks_off - depends_off);

        let mut new_names = Vec::new();
        let mut p = 0usize;
        for _ in 0..new_nc {
            let (s, np) = read_fstring_at(&new_hdr, p).unwrap();
            new_names.push(s);
            p = np + 8;
        }
        // EXP[1] must stay 'body_grain' so EXP[3] stays 'body_grain.FXActor' and IMP[-3] stays 'body_grain.Body_Grain_BoostConeMesh_SM'
        assert_eq!(new_names[read_i32_le(&new_hdr, new_eoff + 12) as usize], "body_grain");
        // EXP[2] (ProductAsset_Body_TA) must move under EXP[5] ('Body_Octane') and be named 'Body_Octane'
        assert_eq!(read_i32_le(&new_hdr, new_eoff + 72 + 8), 5);
        assert_eq!(new_names[read_i32_le(&new_hdr, new_eoff + 72 + 12) as usize], "Body_Octane");
        // EXP[3] (FXActor) must keep outer=+1 ('body_grain')
        assert_eq!(read_i32_le(&new_hdr, new_eoff + 144 + 8), 1);
        assert_eq!(new_names[read_i32_le(&new_hdr, new_eoff + 144 + 12) as usize], "FXActor");
        // EXP[5] must be Core.Package 'Body_Octane' (outer=0)
        assert_eq!(read_i32_le(&new_hdr, new_eoff + 288 + 8), 0);
        assert_eq!(new_names[read_i32_le(&new_hdr, new_eoff + 288 + 12) as usize], "Body_Octane");
        // IMP[-3] (BoostConeMesh) stays outer=+1 ('body_grain')
        assert_eq!(read_i32_le(&new_hdr, new_ioff + 2 * 28 + 16), 1);
        // IMP[-5] (under renamed body_grain_SF) reparented to IMP[-6] (Core.Package 'body_grain_SF')
        assert_eq!(read_i32_le(&new_hdr, new_ioff + 4 * 28 + 16), -6);
        assert_eq!(new_names[read_i32_le(&new_hdr, new_ioff + 5 * 28 + 20) as usize], "body_grain_SF");

        // Live read-only check on real Fennec -> Octane if Rocket League is installed locally
        if let Some(inst) = discover_rl_installations().into_iter().next() {
            let cooked = inst.cooked_dir;
            let fennec_p = pristine_source_path_or_live(&cooked.join("body_grain_SF.upk"));
            let octane_p = pristine_source_path_or_live(&cooked.join("Body_Octane_SF.upk"));
            if fennec_p.is_file() && octane_p.is_file() {
                if let (Ok(f_raw), Some(f_key), Some(o_key)) = (
                    fs::read(&fennec_p),
                    lookup_package_key(&cooked.join("body_grain_SF.upk")),
                    lookup_package_key(&cooked.join("Body_Octane_SF.upk")),
                ) {
                    let (t_chain, t_sf) = extract_target_fnames_from_upk(
                        &octane_p,
                        &o_key,
                        "Body_Octane.Body_Octane",
                        "Body_Octane_SF",
                    );
                    let built = build_surgically_rewired_upk(
                        &f_raw,
                        &f_key,
                        &o_key,
                        "body_grain.Body_Grain",
                        "body_grain_SF",
                        &t_chain,
                        &t_sf,
                    )
                    .expect("live Fennec -> Octane rewire must succeed");
                    verify_written_upk(&built, &cooked.join("Body_Octane_SF.upk"), Some("Body_Octane.Body_Octane"))
                        .expect("rewired Body_Octane_SF.upk must pass self-check");
                    let (unpacked, _) = unpack_upk_from_raw(built, &cooked.join("Body_Octane_SF.upk")).unwrap();
                    let imp_name = |idx: i32| -> &str {
                        unpacked
                            .names
                            .get(idx.max(0) as usize)
                            .map(|n| n.name.as_str())
                            .unwrap_or("")
                    };
                    // 1. FXActor MUST remain `body_grain.FXActor` so `Parent_Boost_Mesh` matches Fennec (not Octane!)
                    let has_fennec_fxactor = unpacked.exports.iter().any(|e| {
                        unpacked.export_class_name(e) == "FXActor_TA"
                            && unpacked.full_export_path(e.index).eq_ignore_ascii_case("body_grain.FXActor")
                    });
                    assert!(
                        has_fennec_fxactor,
                        "Fennec FXActor must stay 'body_grain.FXActor' (never 'Body_Octane.FXActor')"
                    );
                    let has_octane_fxactor = unpacked.exports.iter().any(|e| {
                        unpacked.export_class_name(e) == "FXActor_TA"
                            && unpacked.full_export_path(e.index).eq_ignore_ascii_case("Body_Octane.FXActor")
                    });
                    assert!(!has_octane_fxactor, "Must NOT emit 'Body_Octane.FXActor' on swapped Fennec");
                    // 2. Boost cone import outer MUST resolve to `body_grain`
                    let boost_imp = unpacked
                        .imports
                        .iter()
                        .find(|im| imp_name(im.object_name).eq_ignore_ascii_case("Body_Grain_BoostConeMesh_SM"))
                        .expect("Fennec boost cone import must remain present");
                    let outer_nm = if boost_imp.outer_index > 0 {
                        unpacked.full_export_path(boost_imp.outer_index as usize)
                    } else if boost_imp.outer_index < 0 {
                        imp_name(unpacked.imports[(boost_imp.outer_index.unsigned_abs() - 1) as usize].object_name).to_string()
                    } else {
                        String::new()
                    };
                    assert!(
                        outer_nm.eq_ignore_ascii_case("body_grain"),
                        "Boost cone outer must stay 'body_grain' (not Body_Octane), got '{}'",
                        outer_nm
                    );
                    // 3. Fennec skeletal mesh stays under `body_grain.Body_Grain_SK`
                    let has_fennec_sk = unpacked.exports.iter().any(|e| {
                        unpacked.full_export_path(e.index).eq_ignore_ascii_case("body_grain.Body_Grain_SK")
                    });
                    assert!(has_fennec_sk, "Fennec SkeletalMesh must stay 'body_grain.Body_Grain_SK'");
                }
            }
        }
    }
}

