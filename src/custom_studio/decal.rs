//! Custom Decal & AlphaConsole pack parser, diffuse donor upgrader & injector.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::pfp_banner::*;
#[allow(unused_imports)]
use super::texture2d::*;
#[allow(unused_imports)]
use super::ball_and_tint::*;

// ── 3. Custom Decal & AlphaConsole (.ZIP / .JSON / .PNG) Engine ──────────────

#[derive(Debug, Clone)]
pub struct AlphaConsoleDecalPack {
    pub name: String,
    pub body_id: Option<i64>,
    pub skin_id: Option<i64>,
    pub diffuse_base_img: Option<RgbaImage>,
    pub skin_img: Option<RgbaImage>,
    pub mask_img: Option<RgbaImage>,
    pub chassis_diffuse_img: Option<RgbaImage>,
    pub source_label: String,
}

#[derive(Debug, Clone)]
pub struct AlphaConsoleBallPack {
    pub name: String,
    pub group: String,
    pub diffuse_img: RgbaImage,
    pub normal_img: Option<RgbaImage>,
    pub mask_img: Option<RgbaImage>,
    pub source_label: String,
}

pub(super) enum AcAssetStore {
    Zip(Vec<Vec<u8>>, HashMap<String, usize>),
    Dir(PathBuf),
}

impl AcAssetStore {
    pub(super) fn from_zip_path(path: &Path) -> Result<(Self, Vec<(String, String)>), String> {
        let f = File::open(path).map_err(|e| format!("Failed opening archive: {e}"))?;
        let mut archive = zip::ZipArchive::new(f).map_err(|e| format!("Invalid ZIP archive: {e}"))?;
        let mut blobs = Vec::new();
        let mut index = HashMap::new();
        let mut jsons = Vec::new();
        const MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;
        const MAX_TOTAL_BYTES: usize = 256 * 1024 * 1024;
        let mut total_bytes = 0usize;
        for i in 0..archive.len() {
            let Ok(mut entry) = archive.by_index(i) else {
                continue;
            };
            if entry.is_dir() {
                continue;
            }
            let raw_name = entry.name().replace('\\', "/");
            if raw_name.to_lowercase().contains("__macosx/") {
                continue;
            }
            let cap = (entry.size() as usize).min(4 * 1024 * 1024);
            let mut buf = Vec::with_capacity(cap);
            if (&mut entry).take((MAX_ENTRY_BYTES + 1) as u64).read_to_end(&mut buf).is_err() {
                continue;
            }
            if buf.len() > MAX_ENTRY_BYTES || total_bytes.saturating_add(buf.len()) > MAX_TOTAL_BYTES {
                continue;
            }
            total_bytes += buf.len();
            if raw_name.to_lowercase().ends_with(".json") {
                if let Ok(txt) = std::str::from_utf8(&buf) {
                    jsons.push((raw_name.clone(), txt.to_string()));
                }
            }
            let blob_idx = blobs.len();
            blobs.push(buf);
            let low = raw_name.to_lowercase();
            let base = Path::new(&raw_name)
                .file_name()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| low.clone());
            index.insert(low, blob_idx);
            index.entry(base).or_insert(blob_idx);
        }
        Ok((Self::Zip(blobs, index), jsons))
    }

    pub(super) fn load_image(&self, rel_or_name: &str, cache: &mut HashMap<String, RgbaImage>) -> Option<RgbaImage> {
        let clean = rel_or_name.trim().replace('\\', "/");
        if clean.is_empty() {
            return None;
        }
        let low = clean.to_lowercase();
        if let Some(im) = cache.get(&low) {
            return Some(im.clone());
        }
        let base = Path::new(&clean)
            .file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| low.clone());
        if let Some(im) = cache.get(&base) {
            return Some(im.clone());
        }

        let loaded = match self {
            AcAssetStore::Zip(blobs, map) => {
                let &blob_idx = map.get(&low).or_else(|| map.get(&base))?;
                image::load_from_memory(&blobs[blob_idx]).ok().map(|im| im.to_rgba8())?
            }
            AcAssetStore::Dir(root) => {
                let p1 = root.join(&clean);
                let p2 = root.join(&base);
                let found = if p1.is_file() {
                    Some(p1)
                } else if p2.is_file() {
                    Some(p2)
                } else {
                    find_file_ci(root, &base)
                }?;
                image::open(found).ok().map(|im| im.to_rgba8())?
            }
        };
        cache.insert(low, loaded.clone());
        cache.insert(base, loaded.clone());
        Some(loaded)
    }
}

pub(super) fn find_file_ci(dir: &Path, file_low: &str) -> Option<PathBuf> {
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                if p.file_name()
                    .map(|n| n.to_string_lossy().to_lowercase() == file_low)
                    .unwrap_or(false)
                {
                    return Some(p);
                }
            } else if p.is_dir() {
                if let Ok(sub) = fs::read_dir(&p) {
                    for se in sub.flatten() {
                        let sp = se.path();
                        if sp.is_file()
                            && sp
                                .file_name()
                                .map(|n| n.to_string_lossy().to_lowercase() == file_low)
                                .unwrap_or(false)
                        {
                            return Some(sp);
                        }
                    }
                }
            }
        }
    }
    None
}

pub(super) fn json_field_ci<'a>(obj: &'a serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<&'a serde_json::Value> {
    for want in keys {
        if let Some((_, v)) = obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(want)) {
            return Some(v);
        }
    }
    None
}

pub(super) fn json_i64_ci(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<i64> {
    let v = json_field_ci(obj, keys)?;
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

pub(super) fn parse_decal_preset_obj(
    name: &str,
    obj: &serde_json::Map<String, serde_json::Value>,
    store: &AcAssetStore,
    cache: &mut HashMap<String, RgbaImage>,
    src_label: &str,
) -> Option<AlphaConsoleDecalPack> {
    let body_id = json_i64_ci(obj, &["BodyID", "body_id", "Body"]);
    let skin_id = json_i64_ci(obj, &["SkinID", "skin_id", "DecalID"]);

    let body_params = json_field_ci(obj, &["Body", "Params", "Decal", "Textures"])
        .and_then(|v| v.as_object())
        .unwrap_or(obj);

    let mut find_tex = |map: &serde_json::Map<String, serde_json::Value>, keys: &[&str]| -> Option<RgbaImage> {
        let val = json_field_ci(map, keys)?;
        let s = val.as_str()?.trim();
        if s.is_empty() {
            return None;
        }
        store.load_image(s, cache)
    };

    let diffuse_base_img = find_tex(body_params, &["Diffuse", "BaseDiffuse", "BodyDiffuse"]);
    let skin_1d = find_tex(body_params, &["1_Diffuse_Skin", "Decal", "SkinDiffuse"]);
    let skin_legacy = find_tex(body_params, &["Skin", "BodySkin"]);
    let skin_img = skin_1d
        .or(skin_legacy)
        .or_else(|| diffuse_base_img.clone());
    let mask_img = find_tex(
        body_params,
        &[
            "2_Diffuse_Skin_Mask",
            "1_Diffuse_Skin_Mask",
            "SkinMask",
            "Mask",
            "Masks",
            "BodyMasks",
            "Diffuse_Mask",
        ],
    );
    let chassis_diffuse_img = json_field_ci(obj, &["Chassis"])
        .and_then(|v| v.as_object())
        .and_then(|m| find_tex(m, &["Diffuse", "1_Diffuse_Skin", "Masks"]));

    if skin_img.is_none() && mask_img.is_none() && diffuse_base_img.is_none() {
        return None;
    }

    Some(AlphaConsoleDecalPack {
        name: name.to_string(),
        body_id,
        skin_id,
        diffuse_base_img,
        skin_img,
        mask_img,
        chassis_diffuse_img,
        source_label: src_label.to_string(),
    })
}

pub(super) fn parse_ball_preset_obj(
    name: &str,
    obj: &serde_json::Map<String, serde_json::Value>,
    store: &AcAssetStore,
    cache: &mut HashMap<String, RgbaImage>,
    src_label: &str,
) -> Option<AlphaConsoleBallPack> {
    let group = json_field_ci(obj, &["Group"])
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let params = json_field_ci(obj, &["Params", "Textures", "Ball", "Body"])
        .and_then(|v| v.as_object())
        .unwrap_or(obj);

    let mut find_tex = |keys: &[&str]| -> Option<RgbaImage> {
        let s = json_field_ci(params, keys)?.as_str()?.trim();
        if s.is_empty() {
            return None;
        }
        store.load_image(s, cache)
    };

    let diffuse_img = find_tex(&["Diffuse", "1_Diffuse_Skin", "Albedo", "Texture"])?;
    let normal_img = find_tex(&["Normal", "NormalMap", "Bump", "Masks_N"]);
    let mask_img = find_tex(&["Masks", "Mask", "RGB"]);

    Some(AlphaConsoleBallPack {
        name: name.to_string(),
        group,
        diffuse_img,
        normal_img,
        mask_img,
        source_label: src_label.to_string(),
    })
}

pub(super) fn collect_jsons_from_path(path: &Path) -> Result<(AcAssetStore, Vec<(String, String)>, String), String> {
    let label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    if path.is_file() {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if ext == "zip" {
            let (store, jsons) = AcAssetStore::from_zip_path(path)?;
            return Ok((store, jsons, label));
        }
        if ext == "json" {
            let txt = fs::read_to_string(path).map_err(|e| format!("Failed reading JSON: {e}"))?;
            let dir = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
            return Ok((AcAssetStore::Dir(dir), vec![(label.clone(), txt)], label));
        }
        return Err("Unsupported single file".into());
    }
    if path.is_dir() {
        let mut jsons = Vec::new();
        if let Ok(entries) = fs::read_dir(path) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file()
                    && p.extension()
                        .map(|s| s.eq_ignore_ascii_case("json"))
                        .unwrap_or(false)
                {
                    if let Ok(txt) = fs::read_to_string(&p) {
                        jsons.push((p.file_name().unwrap_or_default().to_string_lossy().to_string(), txt));
                    }
                }
            }
        }
        return Ok((AcAssetStore::Dir(path.to_path_buf()), jsons, label));
    }
    Err(format!("Path does not exist: {}", path.display()))
}

/// Parses AlphaConsole Decal `.zip`, `.json`, folder, OR standalone `.png/.jpg/.webp` into preset(s).
pub fn parse_alphaconsole_decal_source(path: &Path) -> Result<Vec<AlphaConsoleDecalPack>, String> {
    let label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        let im = image::open(path).map_err(|e| format!("Failed loading image: {e}"))?.to_rgba8();
        return Ok(vec![AlphaConsoleDecalPack {
            name: path.file_stem().unwrap_or_default().to_string_lossy().to_string(),
            body_id: None,
            skin_id: None,
            diffuse_base_img: None,
            skin_img: Some(im),
            mask_img: None,
            chassis_diffuse_img: None,
            source_label: label,
        }]);
    }

    let (store, jsons, src_label) = collect_jsons_from_path(path)?;
    let mut cache = HashMap::new();
    let mut out = Vec::new();
    for (_jname, txt) in &jsons {
        let clean = txt.trim_start_matches('\u{feff}');
        let Ok(val) = serde_json::from_str::<serde_json::Value>(clean) else {
            continue;
        };
        if let Some(root) = val.as_object() {
            if json_field_ci(root, &["Body", "BodyID", "1_Diffuse_Skin"]).is_some() {
                let nm = json_field_ci(root, &["Name"])
                    .and_then(|v| v.as_str())
                    .unwrap_or(&src_label);
                if let Some(pack) = parse_decal_preset_obj(nm, root, &store, &mut cache, &src_label) {
                    out.push(pack);
                }
            } else {
                for (preset_name, sub_val) in root {
                    if let Some(sub_obj) = sub_val.as_object() {
                        if let Some(pack) = parse_decal_preset_obj(preset_name, sub_obj, &store, &mut cache, &src_label) {
                            out.push(pack);
                        }
                    }
                }
            }
        }
    }

    // Fallback: ZIP or folder (including Saved `Custom Items/Decals/<Name>/` folders) without an AlphaConsole JSON manifest
    if out.is_empty() {
        match store {
            AcAssetStore::Zip(_, ref map) => {
                let mut png_names: Vec<&String> = map
                    .keys()
                    .filter(|k| {
                        (k.ends_with(".png") || k.ends_with(".jpg") || k.ends_with(".jpeg") || k.ends_with(".webp"))
                            && !k.contains("mask")
                    })
                    .collect();
                png_names.sort();
                if let Some(first) = png_names.first() {
                    if let Some(im) = store.load_image(first, &mut cache) {
                        out.push(AlphaConsoleDecalPack {
                            name: src_label.clone(),
                            body_id: None,
                            skin_id: None,
                            diffuse_base_img: None,
                            skin_img: Some(im),
                            mask_img: None,
                            chassis_diffuse_img: None,
                            source_label: src_label,
                        });
                    }
                }
            }
            AcAssetStore::Dir(ref dir) => {
                let load_if = |fname: &str| -> Option<RgbaImage> {
                    let p = dir.join(fname);
                    if p.is_file() {
                        image::open(p).ok().map(|i| i.to_rgba8())
                    } else {
                        None
                    }
                };
                let mut meta_name = src_label.clone();
                let mut meta_body_id = None;
                let mut meta_skin_id = None;
                let meta_p = dir.join("decal_meta.json");
                if let Ok(raw) = fs::read_to_string(&meta_p) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let Some(nm) = v.get("name").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()) {
                            meta_name = nm.to_string();
                        }
                        meta_body_id = v.get("body_id").and_then(|x| x.as_i64());
                        meta_skin_id = v.get("skin_id").and_then(|x| x.as_i64());
                    }
                }
                let mut diff_im = load_if("diffuse_base.png").or_else(|| load_if("diffuse.png"));
                let mut skin_im = load_if("skin.png");
                let mut mask_im = load_if("mask.png");
                let chassis_im = load_if("chassis.png");

                if diff_im.is_none() && skin_im.is_none() {
                    let mut imgs: Vec<PathBuf> = fs::read_dir(dir)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.is_file()
                                && p.extension()
                                    .and_then(|s| s.to_str())
                                    .map_or(false, |e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
                        })
                        .collect();
                    imgs.sort();
                    for p in imgs {
                        let nm_low = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                        if let Ok(im) = image::open(&p).map(|i| i.to_rgba8()) {
                            if nm_low.contains("mask") && mask_im.is_none() {
                                mask_im = Some(im);
                            } else if nm_low.contains("diff") && diff_im.is_none() {
                                diff_im = Some(im);
                            } else if skin_im.is_none() {
                                skin_im = Some(im);
                            }
                        }
                    }
                }

                if skin_im.is_some() || diff_im.is_some() {
                    out.push(AlphaConsoleDecalPack {
                        name: meta_name,
                        body_id: meta_body_id,
                        skin_id: meta_skin_id,
                        diffuse_base_img: diff_im,
                        skin_img: skin_im,
                        mask_img: mask_im,
                        chassis_diffuse_img: chassis_im,
                        source_label: src_label,
                    });
                }
            }
        }
    }

    if out.is_empty() {
        return Err("No valid AlphaConsole Decal textures found in selection.".into());
    }
    Ok(out)
}

/// Parses AlphaConsole Ball `.zip`, `.json`, folder, OR standalone `.png/.jpg/.webp` (`Diffuse` + `Normal` + optional `Masks`).
pub fn parse_alphaconsole_ball_source(path: &Path) -> Result<Vec<AlphaConsoleBallPack>, String> {
    let label = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        let im = image::open(path).map_err(|e| format!("Failed loading image: {e}"))?.to_rgba8();
        return Ok(vec![AlphaConsoleBallPack {
            name: path.file_stem().unwrap_or_default().to_string_lossy().to_string(),
            group: String::new(),
            diffuse_img: im,
            normal_img: None,
            mask_img: None,
            source_label: label,
        }]);
    }

    let (store, jsons, src_label) = collect_jsons_from_path(path)?;
    let mut cache = HashMap::new();
    let mut out = Vec::new();
    for (_jname, txt) in &jsons {
        let clean = txt.trim_start_matches('\u{feff}');
        let Ok(val) = serde_json::from_str::<serde_json::Value>(clean) else {
            continue;
        };
        if let Some(root) = val.as_object() {
            if json_field_ci(root, &["Params", "Diffuse"]).is_some() {
                if let Some(pack) = parse_ball_preset_obj(&src_label, root, &store, &mut cache, &src_label) {
                    out.push(pack);
                }
            } else {
                for (preset_name, sub_val) in root {
                    if let Some(sub_obj) = sub_val.as_object() {
                        if let Some(pack) = parse_ball_preset_obj(preset_name, sub_obj, &store, &mut cache, &src_label) {
                            out.push(pack);
                        }
                    }
                }
            }
        }
    }

    if out.is_empty() {
        match store {
            AcAssetStore::Zip(_, ref map) => {
                let mut img_names: Vec<&String> = map
                    .keys()
                    .filter(|k| k.ends_with(".png") || k.ends_with(".jpg") || k.ends_with(".jpeg") || k.ends_with(".webp"))
                    .collect();
                img_names.sort();
                if let Some(diff_k) = img_names
                    .iter()
                    .find(|k| k.contains("diff"))
                    .or_else(|| img_names.iter().find(|k| !k.contains("norm") && !k.contains("mask")))
                    .or_else(|| img_names.first())
                {
                    if let Some(diff_im) = store.load_image(diff_k, &mut cache) {
                        let normal_im = img_names
                            .iter()
                            .find(|k| k.contains("norm"))
                            .and_then(|k| store.load_image(k, &mut cache));
                        let mask_im = img_names
                            .iter()
                            .find(|k| k.contains("mask"))
                            .and_then(|k| store.load_image(k, &mut cache));
                        out.push(AlphaConsoleBallPack {
                            name: src_label.clone(),
                            group: String::new(),
                            diffuse_img: diff_im,
                            normal_img: normal_im,
                            mask_img: mask_im,
                            source_label: src_label,
                        });
                    }
                }
            }
            AcAssetStore::Dir(ref dir) => {
                let load_if = |fname: &str| -> Option<RgbaImage> {
                    let p = dir.join(fname);
                    if p.is_file() {
                        image::open(p).ok().map(|i| i.to_rgba8())
                    } else {
                        None
                    }
                };
                let mut diff_im = load_if("diffuse.png");
                let mut norm_im = load_if("normal.png");
                let mut mask_im = load_if("mask.png");
                if diff_im.is_none() {
                    let mut imgs: Vec<PathBuf> = fs::read_dir(dir)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| {
                            p.is_file()
                                && p.extension()
                                    .and_then(|s| s.to_str())
                                    .map_or(false, |e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
                        })
                        .collect();
                    imgs.sort();
                    for p in imgs {
                        let nm_low = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                        if let Ok(im) = image::open(&p).map(|i| i.to_rgba8()) {
                            if nm_low.contains("norm") && norm_im.is_none() {
                                norm_im = Some(im);
                            } else if nm_low.contains("mask") && mask_im.is_none() {
                                mask_im = Some(im);
                            } else if diff_im.is_none() {
                                diff_im = Some(im);
                            }
                        }
                    }
                }
                if let Some(d) = diff_im {
                    out.push(AlphaConsoleBallPack {
                        name: src_label.clone(),
                        group: String::new(),
                        diffuse_img: d,
                        normal_img: norm_im,
                        mask_img: mask_im,
                        source_label: src_label,
                    });
                }
            }
        }
    }

    if out.is_empty() {
        return Err("No valid AlphaConsole Ball textures found in selection.".into());
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub(super) struct DecalShaderProfile {
    pub(super) pa_path: String,
    pub(super) has_diffuse_mat: bool,
    pub(super) has_1skin: bool,
    pub(super) has_2mask: bool,
    pub(super) is_color_locked: bool,
    pub(super) use_colors_off: bool,
    pub(super) clean_default_mic: bool,
}

/// Checks whether a `MaterialInstanceConstant`'s compiled static switch table disables team colors
/// (`UseColors = 0`) while enabling direct diffuse color (`UseDiffuseAsColor = 1`), matching
/// Rocket League's full-color Esports decals (`skin_grain_complexity_away_SF.upk`, etc.).
pub(super) fn mic_has_use_colors_disabled(upk: &UnpackedUpk, mic_idx: usize) -> bool {
    let Some(exp) = upk.exports.get(mic_idx) else {
        return false;
    };
    if exp.serial_offset + exp.serial_size > upk.file_bytes.len() {
        return false;
    }
    let props = find_export_properties(upk, exp, &upk.file_bytes);
    let tail_start = props.last().map(|p| p.value_offset + p.size + 8).unwrap_or(0);
    let sl = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
    if tail_start >= sl.len() {
        return false;
    }
    let mut use_colors_zero = false;
    let mut use_diffuse_as_color_one = false;
    let mut off = tail_start;
    while off + 12 <= sl.len() {
        let ni = read_i32_le(sl, off);
        let inst = read_i32_le(sl, off + 4);
        if ni > 0 && (ni as usize) < upk.names.len() && inst == 0 {
            let nm = upk.resolve_name(ni);
            if nm == "UseColors" {
                if read_i32_le(sl, off + 8) == 0 {
                    use_colors_zero = true;
                }
            } else if nm == "UseDiffuseAsColor" {
                if read_i32_le(sl, off + 8) == 1 {
                    use_diffuse_as_color_one = true;
                }
            }
        }
        off += 4;
    }
    use_colors_zero && use_diffuse_as_color_one
}

pub(super) fn inspect_decal_profile(upk: &UnpackedUpk, preferred_pa: Option<&str>) -> Option<DecalShaderProfile> {
    let mut pa_exp = preferred_pa.and_then(|target_pa| {
        let low = target_pa.to_lowercase();
        upk.exports.iter().find(|e| {
            upk.export_class_name(e) == "ProductAsset_Skin_TA"
                && upk.full_export_path(e.index).to_lowercase() == low
        })
    });
    if pa_exp.is_none() {
        pa_exp = upk
            .exports
            .iter()
            .find(|e| upk.export_class_name(e) == "ProductAsset_Skin_TA");
    }
    let pa = pa_exp?;
    let props = find_export_properties(upk, pa, &upk.file_bytes);
    let is_color_locked = props.iter().any(|pr| {
        matches!(
            pr.name.as_str(),
            "ForcedTeamColors" | "ForcedCustomColor" | "bTeamFinishDisabled" | "bCustomFinishDisabled"
        )
    });
    let skin_mic_idxs: Vec<usize> = upk
        .exports
        .iter()
        .enumerate()
        .filter(|(idx, exp)| {
            if upk.export_class_name(exp) != "MaterialInstanceConstant" {
                return false;
            }
            let full = upk.full_export_path(*idx + 1).to_lowercase();
            let obj = upk.resolve_name(exp.object_name).to_lowercase();
            !obj.contains("chassis") && !obj.contains("painted") && !full.starts_with("body_")
        })
        .map(|(i, _)| i)
        .collect();
    let has_1skin = skin_mic_idxs
        .iter()
        .any(|&m| find_mic_tex_param_exp(upk, m, "1_Diffuse_Skin").is_some());
    let has_2mask = skin_mic_idxs
        .iter()
        .any(|&m| find_mic_tex_param_exp(upk, m, "2_Diffuse_Skin_Mask").is_some());
    let use_colors_off = skin_mic_idxs
        .iter()
        .any(|&m| mic_has_use_colors_disabled(upk, m));

    Some(DecalShaderProfile {
        pa_path: upk.full_export_path(pa.index),
        has_diffuse_mat: upk.find_name_index("Body_Paintable_Diffuse_Mat").is_some(),
        has_1skin,
        has_2mask,
        is_color_locked,
        use_colors_off,
        clean_default_mic: skin_mic_idxs.len() == 1,
    })
}

pub(super) fn car_skin_prefix_for_target(target_pkg: &str) -> Option<String> {
    let low = target_pkg.to_lowercase();
    let mut segs = low.split('_');
    match (segs.next(), segs.next()) {
        (Some(p1), Some(p2)) if (p1 == "skin" || p1 == "body") && !p2.is_empty() => {
            return Some(format!("skin_{}_", p2));
        }
        _ => {}
    }
    match crate::upk_engine::detect_car_uv_label(&low) {
        Some("Octane") => Some("skin_octane_".into()),
        Some("Fennec") => Some("skin_grain_".into()),
        Some("Dominus") => Some("skin_musclecar_".into()),
        Some("Breakout") => Some("skin_force_".into()),
        Some("Backfire") => Some("skin_backfire_".into()),
        _ => None,
    }
}

pub(super) fn resolve_pristine_donor_path(p: &Path) -> Option<PathBuf> {
    let src = pristine_source_path_or_live(p);
    src.is_file().then_some(src)
}

pub(super) fn find_diffuse_donor_for_target(
    cooked_dir: &Path,
    target_pkg: &str,
    preferred_skin_pkg: Option<&str>,
    allow_locked_pref: bool,
    prefer_no_team_colors: bool,
) -> Option<(PathBuf, String, bool)> {
    // Honor preferred_skin_pkg (e.g. SkinID: 8362 -> skin_grain_complexity_away_SF.upk) from its
    // PRISTINE backup whenever it natively supports 2_Diffuse_Skin_Mask.
    if let Some(pref) = preferred_skin_pkg {
        let p = cooked_dir.join(pref);
        if let Some(pristine) = resolve_pristine_donor_path(&p) {
            if let Ok((upk, _)) = unpack_upk_from_disk(&pristine) {
                if let Some(prof) = inspect_decal_profile(&upk, None) {
                    if prof.has_diffuse_mat
                        && prof.has_1skin
                        && prof.has_2mask
                        && (allow_locked_pref || prefer_no_team_colors || !prof.is_color_locked)
                    {
                        return Some((pristine, prof.pa_path, true));
                    }
                }
            }
        }
    }

    let prefix = car_skin_prefix_for_target(target_pkg)?;

    // Fast-path known pristine donors per car before scanning the whole directory:
    // - Full-color opaque/Esports decals (`prefer_no_team_colors`) use `UseColors=0, UseDiffuseAsColor=1`
    //   so the artwork renders at 100% true color without team-color tinting or white accent washout.
    // - Transparent/team-colored decals use unlocked `UseColors=1` donors so Blue/Orange team paints stay active.
    let fast_names: &[&str] = if prefer_no_team_colors {
        match prefix.as_str() {
            "skin_grain_" => &["skin_grain_complexity_away_SF.upk", "skin_grain_dignitas_home_SF.upk"],
            "skin_octane_" => &["skin_octane_complexity_away_SF.upk", "skin_octane_dignitas_home_SF.upk"],
            "skin_musclecar_" => &["skin_musclecar_bds_home_SF.upk", "skin_musclecar_complexity_away_SF.upk"],
            _ => &[],
        }
    } else {
        match prefix.as_str() {
            "skin_grain_" => &["skin_grain_bugbite_SF.upk"],
            "skin_octane_" => &["skin_octane_leaves_SF.upk"],
            "skin_musclecar_" => &["skin_musclecar_bubblebobbler_SF.upk"],
            _ => &[],
        }
    };
    for &fname in fast_names {
        let raw_p = cooked_dir.join(fname);
        if let Some(pristine) = resolve_pristine_donor_path(&raw_p) {
            if let Ok((upk, _)) = unpack_upk_from_disk(&pristine) {
                if let Some(prof) = inspect_decal_profile(&upk, None) {
                    let match_mode = if prefer_no_team_colors {
                        prof.use_colors_off
                    } else {
                        !prof.is_color_locked
                    };
                    if prof.has_diffuse_mat && prof.has_1skin && prof.has_2mask && match_mode {
                        return Some((pristine, prof.pa_path, true));
                    }
                }
            }
        }
    }

    let mut cands: Vec<PathBuf> = fs::read_dir(cooked_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let nm = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            nm.starts_with(&prefix) && nm.ends_with("_sf.upk") && !nm.ends_with("_t_sf.upk")
        })
        .collect();
    cands.sort();

    let mut best: Option<(u8, PathBuf, String, bool)> = None;
    for raw_p in cands {
        let nm = raw_p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let Some(pristine) = resolve_pristine_donor_path(&raw_p) else {
            continue;
        };
        let Ok((upk, _)) = unpack_upk_from_disk(&pristine) else {
            continue;
        };
        let Some(prof) = inspect_decal_profile(&upk, None) else {
            continue;
        };
        if !prof.has_diffuse_mat || !prof.has_1skin {
            continue;
        }
        let (rank, ideal_match) = if prefer_no_team_colors {
            let r = match (prof.use_colors_off, prof.has_2mask, prof.clean_default_mic) {
                (true, true, true) => 0u8,
                (true, true, false) => 1u8,
                (false, true, true) => 2u8,
                (false, true, false) => 3u8,
                (true, false, _) => 4u8,
                (false, false, _) => 5u8,
            };
            (r, prof.use_colors_off && prof.has_2mask)
        } else {
            let known_clean = matches!(
                nm.as_str(),
                "skin_octane_leaves_sf.upk" | "skin_grain_bugbite_sf.upk" | "skin_musclecar_bubblebobbler_sf.upk"
            );
            let r = match (!prof.is_color_locked, prof.has_2mask, known_clean, prof.clean_default_mic) {
                (true, true, true, _) => 0u8,
                (true, true, false, true) => 1u8,
                (true, true, false, false) => 2u8,
                (true, false, _, _) => 3u8,
                (false, true, _, _) => 4u8,
                (false, false, _, _) => 5u8,
            };
            (r, !prof.is_color_locked && prof.has_2mask)
        };
        if best.as_ref().map_or(true, |(br, _, _, _)| rank < *br) {
            best = Some((rank, pristine, prof.pa_path, ideal_match));
            if rank == 0 {
                break;
            }
        }
    }
    best.map(|(_, p, pa, u)| (p, pa, u))
}

pub(super) fn upsert_mic_texture_params(
    upk: &UnpackedUpk,
    mic_exp_idx: usize,
    desired_params: &[(&str, i32)],
    added_names: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let exp = &upk.exports[mic_exp_idx];
    let mut mic_slice = upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size].to_vec();
    let props = find_export_properties(upk, exp, &upk.file_bytes);
    let tp = props
        .iter()
        .find(|p| p.name == "TextureParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4)?;
    let arr_rel = tp.value_offset;
    let mut cnt = read_i32_le(&mic_slice, arr_rel).clamp(0, 64) as usize;
    let mut array_data_len = tp.size;
    let mut rel = 4usize;
    let mut elem_tmpl: Option<Vec<u8>> = None;
    let mut updated_names: HashSet<String> = HashSet::new();
    let mut touched = false;

    for _ in 0..cnt {
        let slice = &mic_slice[arr_rel..arr_rel + array_data_len];
        let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
        if !ended && elem_props.is_empty() {
            break;
        }
        if elem_tmpl.is_none() && next_rel > rel {
            elem_tmpl = Some(slice[rel..next_rel].to_vec());
        }
        let pname = elem_props
            .iter()
            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
            .map(|pn| upk.resolve_name(read_i32_le(&mic_slice, arr_rel + pn.value_offset)).to_string())
            .unwrap_or_default();
        if let Some(&(_, target_exp1)) = desired_params.iter().find(|(want, _)| want.eq_ignore_ascii_case(&pname)) {
            if let Some(pv) = elem_props.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                write_i32_le(&mut mic_slice, arr_rel + pv.value_offset, target_exp1);
                updated_names.insert(pname.to_lowercase());
                touched = true;
            }
        }
        rel = next_rel;
    }

    let missing: Vec<(&str, i32)> = desired_params
        .iter()
        .copied()
        .filter(|(want, _)| !updated_names.contains(&want.to_lowercase()))
        .collect();

    if !missing.is_empty() {
        if let Some(tmpl) = elem_tmpl {
            let (_, tmpl_props, ok) = parse_property_stream(upk, &tmpl, 0);
            if ok {
                let pn_off = tmpl_props.iter().find(|ep| ep.name == "ParameterName").map(|ep| ep.value_offset);
                let pv_off = tmpl_props.iter().find(|ep| ep.name == "ParameterValue").map(|ep| ep.value_offset);
                let guid_off = tmpl_props.iter().find(|ep| ep.name == "ExpressionGUID" && ep.size == 16).map(|ep| ep.value_offset);

                if let (Some(pn_val_off), Some(pv_val_off)) = (pn_off, pv_off) {
                    let insert_pos = arr_rel + array_data_len;
                    let mut extra = Vec::with_capacity(missing.len() * tmpl.len());
                    for (want_nm, target_exp1) in missing {
                        let nm_idx = resolve_or_add_name(upk, added_names, want_nm);
                        let mut elem = tmpl.clone();
                        write_i32_le(&mut elem, pn_val_off, nm_idx);
                        write_i32_le(&mut elem, pn_val_off + 4, 0);
                        write_i32_le(&mut elem, pv_val_off, target_exp1);
                        if let Some(go) = guid_off {
                            elem[go..go + 16].fill(0);
                        }
                        extra.extend_from_slice(&elem);
                        cnt += 1;
                        array_data_len += elem.len();
                        touched = true;
                    }
                    mic_slice.splice(insert_pos..insert_pos, extra);
                    write_i32_le(&mut mic_slice, arr_rel, cnt as i32);
                    write_i32_le(&mut mic_slice, arr_rel - 8, array_data_len as i32);
                }
            }
        }
    }

    if touched {
        Some(mic_slice)
    } else {
        None
    }
}

pub(super) fn find_mic_tex_param_exp(upk: &UnpackedUpk, mic_idx: usize, param_name: &str) -> Option<usize> {
    let exp = upk.exports.get(mic_idx)?;
    let props = find_export_properties(upk, exp, &upk.file_bytes);
    let tp = props.iter().find(|p| p.name == "TextureParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4)?;
    let arr_abs = exp.serial_offset + tp.value_offset;
    let cnt = read_i32_le(&upk.file_bytes, arr_abs).clamp(0, 64) as usize;
    let mut rel = 4usize;
    for _ in 0..cnt {
        let slice = &upk.file_bytes[arr_abs..arr_abs + tp.size];
        let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
        if !ended && elem_props.is_empty() {
            break;
        }
        let pname = elem_props
            .iter()
            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
            .map(|pn| upk.resolve_name(read_i32_le(&upk.file_bytes, arr_abs + pn.value_offset)))
            .unwrap_or("");
        if pname.eq_ignore_ascii_case(param_name) {
            if let Some(pv) = elem_props.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 4) {
                let obj_ref = read_i32_le(&upk.file_bytes, arr_abs + pv.value_offset);
                if obj_ref > 0 {
                    let eidx = (obj_ref - 1) as usize;
                    if eidx < upk.exports.len() && upk.export_class_name(&upk.exports[eidx]) == "Texture2D" {
                        return Some(eidx);
                    }
                }
            }
        }
        rel = next_rel;
    }
    None
}

/// Injects an AlphaConsole decal pack (Diffuse + `1_Diffuse_Skin` + optional `2_Diffuse_Skin_Mask` + Chassis)
/// into any target decal UPK cleanly: natively in-place whenever the target shader matches (`8273`/esports,
/// `leaves`, OR legacy `MIC_Body_Octane` `Diffuse`+`Skin`), and single-pass pristine-donor rewiring otherwise.
pub fn inject_alphaconsole_decal(
    cooked_dir: &Path,
    target_decal_pkg: &str,
    pack: &AlphaConsoleDecalPack,
    preferred_donor_pkg: Option<&str>,
) -> Result<String, String> {
    inject_alphaconsole_decal_at(cooked_dir, target_decal_pkg, None, pack, preferred_donor_pkg)
}

/// Variant of `inject_alphaconsole_decal` allowing an explicit `ProductAsset_Skin_TA` `target_asset_path`
/// for multi-skin packages (e.g. `body_octane_premium_skins_SF.upk`).
pub fn inject_alphaconsole_decal_at(
    cooked_dir: &Path,
    target_decal_pkg: &str,
    target_asset_path_opt: Option<&str>,
    pack: &AlphaConsoleDecalPack,
    preferred_donor_pkg: Option<&str>,
) -> Result<String, String> {
    inject_alphaconsole_decal_with_options(
        cooked_dir,
        target_decal_pkg,
        target_asset_path_opt,
        pack,
        preferred_donor_pkg,
        None,
        false,
    )
}

/// Full-featured Custom Decal builder supporting AlphaConsole layers, all 10 Rocket League Paint Finishes,
/// and optional `cover_glass` chassis/window wrapping.
pub fn inject_alphaconsole_decal_with_options(
    cooked_dir: &Path,
    target_decal_pkg: &str,
    target_asset_path_opt: Option<&str>,
    pack: &AlphaConsoleDecalPack,
    preferred_donor_pkg: Option<&str>,
    finish: Option<crate::mesh_3d::DecalPaintFinish>,
    cover_glass: bool,
) -> Result<String, String> {
    crate::upk_engine::ensure_rl_closed_for_write(cooked_dir)?;
    let target_path = cooked_dir.join(target_decal_pkg);
    if !target_path.exists() {
        return Err(format!("Target decal package not found: {}", target_path.display()));
    }
    if pack.skin_img.is_none() && pack.diffuse_base_img.is_none() && pack.mask_img.is_none() {
        return Err("No decal texture supplied".into());
    }

    let pristine_path = pristine_source_path_for_swap(&target_path)?;
    let (mut upk, mut orig_raw) = unpack_upk_from_disk(&pristine_path)?;

    let collect_skin_mics = |u: &UnpackedUpk| -> Vec<usize> {
        u.exports
            .iter()
            .enumerate()
            .filter(|(idx, exp)| {
                if u.export_class_name(exp) != "MaterialInstanceConstant" {
                    return false;
                }
                let full = u.full_export_path(*idx + 1).to_lowercase();
                let obj = u.resolve_name(exp.object_name).to_lowercase();
                !obj.contains("chassis") && !full.starts_with("body_")
            })
            .map(|(i, _)| i)
            .collect()
    };

    let initial_mics = collect_skin_mics(&upk);
    let has_legacy_skin_slot = initial_mics
        .iter()
        .any(|&m| find_mic_tex_param_exp(&upk, m, "Skin").is_some());

    // Legacy AlphaConsole packs (`Diffuse` full-color art + `Skin` RGB mask, `SkinID: 0`, e.g. Fennec
    // Blue Lock packs) were authored for stock `Body_Paintable_Mat` where `Skin.A` is unused. Injecting
    // their opaque `Skin` (`A = 255`) into `MAT_Body_NewWindshield` (`skin_grain_flames_SF.upk`) paints
    // 100% of the car solid Secondary Color (white!). Upgrading ALL full-color packs — including legacy
    // `Diffuse`+`Skin` — onto a clean `Body_Paintable_Diffuse_Mat` donor (`UseColors=0` for full-body
    // wraps / esports masks, or unlocked `UseColors=1` for transparent stickers & custom finishes) puts
    // the real artwork into `1_Diffuse_Skin` with zero `body_*` collision and zero whitewash.
    let is_legacy_diff_skin = pack.diffuse_base_img.is_some() && pack.skin_img.is_some() && pack.mask_img.is_none();
    let mask_is_esports_no_team_colors = pack.mask_img.as_ref().map_or(false, |m| {
        let total = (m.width() as u64 * m.height() as u64).max(1);
        let sum_r: u64 = m.pixels().map(|p| p.0[0] as u64).sum();
        (sum_r / total) < 24
    });
    let primary_art_ref = if is_legacy_diff_skin {
        pack.diffuse_base_img.as_ref()
    } else {
        pack.skin_img.as_ref().or(pack.diffuse_base_img.as_ref())
    };
    let art_is_full_opaque = primary_art_ref.map_or(false, |im| {
        let total = (im.width() as u64 * im.height() as u64).max(1);
        let transparent = im.pixels().filter(|p| p.0[3] < 240).count() as u64;
        transparent * 200 <= total
    });
    // Use `UseColors=0, UseDiffuseAsColor=1` Esports donor for legacy Diffuse+Skin wraps, full-opaque
    // Esports (`R≈0`) packs (e.g. `fenneccherry`, `isagi oct`), and full-bleed opaque wraps (when no
    // unlocked finish override is requested). Decals with transparent cutouts stay on unlocked
    // `UseColors=1` donors (`leaves`/`bugbite`) so Blue/Orange team paints show cleanly through alpha.
    let prefer_no_team_colors = is_legacy_diff_skin
        || (mask_is_esports_no_team_colors && art_is_full_opaque)
        || (pack.mask_img.is_none() && art_is_full_opaque && finish.is_none());

    let tgt_prof = inspect_decal_profile(&upk, target_asset_path_opt);
    let has_dmat = tgt_prof.as_ref().map_or(false, |p| p.has_diffuse_mat);
    let has_1s = tgt_prof.as_ref().map_or(false, |p| p.has_1skin);
    let has_2m = tgt_prof.as_ref().map_or(false, |p| p.has_2mask);
    let tgt_use_colors_off = tgt_prof.as_ref().map_or(false, |p| p.use_colors_off);
    let wants_mask = pack.mask_img.is_some() || is_legacy_diff_skin;
    let color_mode_ok = if prefer_no_team_colors {
        tgt_use_colors_off
    } else {
        finish.is_none() || !tgt_prof.as_ref().map_or(false, |p| p.is_color_locked)
    };
    let native_ok = has_dmat && has_1s && (!wants_mask || has_2m) && color_mode_ok;
    let needs_upgrade = !native_ok;

    let is_multi_skin_pkg = upk
        .exports
        .iter()
        .filter(|e| upk.export_class_name(e) == "ProductAsset_Skin_TA")
        .count()
        > 1;

    if needs_upgrade && !is_multi_skin_pkg {
        let allow_locked_pref = preferred_donor_pkg.is_some() || prefer_no_team_colors;
        if let Some((donor_path, donor_pa, donor_ideal)) = find_diffuse_donor_for_target(
            cooked_dir,
            target_decal_pkg,
            preferred_donor_pkg,
            allow_locked_pref,
            prefer_no_team_colors,
        ) {
            let donor_fname_clean = donor_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            let donor_fname_nobak = if donor_fname_clean.to_ascii_lowercase().ends_with(".bak") {
                &donor_fname_clean[..donor_fname_clean.len() - 4]
            } else {
                donor_fname_clean
            };
            let same_file = donor_fname_nobak.eq_ignore_ascii_case(target_decal_pkg);
            let worth_rewire = !same_file
                && (!has_dmat || !has_1s || (wants_mask && !has_2m) || (!color_mode_ok && donor_ideal));
            if worth_rewire {
                if let Some(target_asset_path) = tgt_prof.as_ref().map(|p| p.pa_path.clone()) {
                    let target_stem = target_path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                    let (target_chain, target_sf) =
                        extract_target_fnames_from_upk(&pristine_path, &upk.key, &target_asset_path, &target_stem);
                    let target_guid = extract_package_guid(&orig_raw);
                    let donor_stem = Path::new(donor_fname_nobak)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let donor_raw = fs::read(&donor_path).map_err(|e| e.to_string())?;
                    let donor_pfx = parse_upk_prefix(&donor_raw)?;
                    let (_, donor_key, _) = decrypt_upk_header(&donor_path, &donor_raw, &donor_pfx)?;
                    if let Ok(rewired) = build_surgically_rewired_upk_with_guid(
                        &donor_raw,
                        &donor_key,
                        &upk.key,
                        &donor_pa,
                        &donor_stem,
                        &target_chain,
                        &target_sf,
                        target_guid,
                    ) {
                        if let Ok((new_u, new_r)) = unpack_upk_from_raw(rewired, &target_path) {
                            upk = new_u;
                            orig_raw = new_r;
                        }
                    }
                }
            }
        }
    }

    let skin_mics = collect_skin_mics(&upk);

    // Pick a clean `skin_*`-scoped Texture2D template export so any newly appended Texture2D
    // exports (e.g. `RLSwapper_AC_Diffuse`) live inside the decal's OWN package (`skin_grain_flames.*`),
    // NEVER inside shared body packages (`body_grain.*`) that UE3 already loaded from `body_grain_SF.upk`.
    let mut primary_tmpl_idx: Option<usize> = None;
    let mut fallback_tmpl_idx: Option<usize> = None;
    let mut primary_idxs = Vec::new();
    let mut fallback_idxs = Vec::new();
    for (idx, exp) in upk.exports.iter().enumerate() {
        if upk.export_class_name(exp) != "Texture2D" || exp.serial_size < 512 {
            continue;
        }
        let full_low = upk.full_export_path(idx + 1).to_lowercase();
        let obj_low = upk.resolve_name(exp.object_name).to_lowercase();
        if obj_low.ends_with("_n")
            || obj_low.contains("normal")
            || obj_low.contains("curvature")
            || obj_low.contains("blank")
            || obj_low.contains("blackalpha")
            || obj_low.contains("fxmask")
            || obj_low.contains("gradmask")
            || obj_low.contains("chassis_")
        {
            continue;
        }
        let ser = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
        let (pe, _, _, _, _) = parse_tex2d_header_props(&upk, ser);
        let valid_mip_tmpl = pe > 0 && find_tex2d_mip_array_start(ser, pe).is_some();
        if full_low.starts_with("skin_") || full_low.contains(".skin_") {
            primary_idxs.push(idx);
            if valid_mip_tmpl && primary_tmpl_idx.is_none() {
                primary_tmpl_idx = Some(idx);
            }
        } else if !full_low.starts_with("body_") && !full_low.starts_with("itemsmode.") && !full_low.starts_with("boost_") {
            fallback_idxs.push(idx);
            if valid_mip_tmpl && fallback_tmpl_idx.is_none() {
                fallback_tmpl_idx = Some(idx);
            }
        } else if valid_mip_tmpl && fallback_tmpl_idx.is_none() {
            fallback_tmpl_idx = Some(idx);
        }
    }
    let chosen_tex_fallback = if !primary_idxs.is_empty() {
        primary_idxs
    } else {
        fallback_idxs
    };
    let tmpl_tex_idx = primary_tmpl_idx
        .or(fallback_tmpl_idx)
        .or_else(|| chosen_tex_fallback.first().copied());

    let mut replacements: Vec<(usize, Vec<u8>)> = Vec::new();
    let mut replaced_exp_set: HashSet<usize> = HashSet::new();
    let mut added_exports: Vec<(String, usize, Vec<u8>)> = Vec::new();
    let mut added_names: Vec<String> = Vec::new();

    let encode_tex_for = |tmpl_i: usize, img: &RgbaImage, force_dxt5: bool, names_out: &mut Vec<String>| -> Result<Vec<u8>, String> {
        let orig_ser = &upk.file_bytes[upk.exports[tmpl_i].serial_offset..upk.exports[tmpl_i].serial_offset + upk.exports[tmpl_i].serial_size];
        let (_, fmt, _, _, _) = parse_tex2d_header_props(&upk, orig_ser);
        let dim = cap_studio_tex_dim(img, (!force_dxt5).then_some(fmt.as_str()));
        Ok(build_inline_texture2d_serial_with_names(&upk, orig_ser, img, dim, dim, force_dxt5, names_out)?.0)
    };

    let is_diffuse_mat = !skin_mics.is_empty() && tmpl_tex_idx.is_some() && upk.find_name_index("1_Diffuse_Skin").is_some();
    let is_legacy_mic = !is_diffuse_mat && !skin_mics.is_empty() && tmpl_tex_idx.is_some() && has_legacy_skin_slot;

    let decal_tex_injected = if is_diffuse_mat || is_legacy_mic {
        let tmpl_i = tmpl_tex_idx.unwrap();
        let mut mic_param_targets: Vec<(&str, i32)> = Vec::new();
        let primary_slot = if is_diffuse_mat { "1_Diffuse_Skin" } else { "Skin" };

        // On `Body_Paintable_Diffuse_Mat`, legacy `Diffuse`+`Skin` packs MUST place `diffuse_base_img`
        // (the full-color car artwork) into `1_Diffuse_Skin` rather than the red/blue `skin_img` mask.
        // If falling back to legacy `MAT_Body_NewWindshield` (e.g. multi-skin pkg), strip solid `A=255`
        // from opaque `skin_img` masks so `Skin.A` never covers the whole car in Secondary Color (white).
        let effective_primary: Option<RgbaImage> = if is_diffuse_mat && is_legacy_diff_skin {
            pack.diffuse_base_img.clone()
        } else if is_legacy_mic && is_legacy_diff_skin {
            pack.skin_img.as_ref().map(|im| {
                let min_a = im.pixels().map(|p| p.0[3]).min().unwrap_or(0);
                if min_a >= 200 {
                    let mut fixed = im.clone();
                    for px in fixed.pixels_mut() {
                        px.0[3] = 0;
                    }
                    fixed
                } else {
                    im.clone()
                }
            })
        } else {
            pack.skin_img
                .clone()
                .or_else(|| pack.diffuse_base_img.clone())
        };

        // Synthesize a clean `2_Diffuse_Skin_Mask` when injecting onto `Body_Paintable_Diffuse_Mat`
        // without an explicit mask so the donor's original RGB pattern never paints over the decal.
        // For legacy `Diffuse`+`Skin` packs, preserve the windshield glass region (`B > 180`) from
        // `skin_img` (unless `cover_glass`) while keeping `R = 0, G = 0, A = 255` for true full-color art.
        let synthesized_mask: Option<RgbaImage> = if is_diffuse_mat && pack.mask_img.is_none() {
            effective_primary.as_ref().and_then(|s| {
                let has_mask_slot = skin_mics
                    .iter()
                    .any(|&m| find_mic_tex_param_exp(&upk, m, "2_Diffuse_Skin_Mask").is_some());
                if has_mask_slot {
                    let resized_skin = if is_legacy_diff_skin && !cover_glass {
                        pack.skin_img.as_ref().map(|sk| {
                            if sk.dimensions() == s.dimensions() {
                                sk.clone()
                            } else {
                                imageops::resize(sk, s.width(), s.height(), FilterType::Triangle)
                            }
                        })
                    } else {
                        None
                    };
                    let mut auto_m = RgbaImage::new(s.width(), s.height());
                    for y in 0..s.height() {
                        for x in 0..s.width() {
                            let a = s.get_pixel(x, y).0[3];
                            let glass_b = resized_skin
                                .as_ref()
                                .map(|sk| {
                                    let b = sk.get_pixel(x, y).0[2];
                                    if b > 180 { b } else { 0 }
                                })
                                .unwrap_or(0);
                            if is_legacy_diff_skin {
                                auto_m.put_pixel(x, y, Rgba([0, 0, glass_b, 255]));
                            } else {
                                auto_m.put_pixel(x, y, Rgba([255 - a, 0, glass_b, a]));
                            }
                        }
                    }
                    Some(auto_m)
                } else {
                    None
                }
            })
        } else {
            None
        };
        let effective_mask = if is_diffuse_mat {
            pack.mask_img.as_ref().or(synthesized_mask.as_ref())
        } else {
            None
        };

        let mut bind_slot = |param_name: &'static str,
                             img: &RgbaImage,
                             added_name: &str,
                             force_dxt5: bool,
                             reuse_exp1: Option<i32>|
         -> Result<i32, String> {
            if let Some(ei) = reuse_exp1 {
                mic_param_targets.push((param_name, ei));
                return Ok(ei);
            }
            let existing = skin_mics.iter().find_map(|&m| find_mic_tex_param_exp(&upk, m, param_name));
            let usable = existing.filter(|&ei| {
                // CRITICAL UE3 FIX (Fennec `body_grain.Body_Grain_D`, `body_ron.*`, etc.):
                // Never overwrite a Texture2D export scoped under a shared `body_*` / `vehicle_parent_*` /
                // `itemsmode.*` package! Because `body_grain_SF.upk` is already loaded in memory when
                // driving Fennec, UE3 ignores modified duplicate `body_grain.Body_Grain_D` exports inside
                // `skin_grain_*_SF.upk`. Returning `false` here appends a collision-free export under the
                // decal's own `skin_*` package (e.g. `skin_grain_flames.RLSwapper_AC_Diffuse`) instead!
                let fp_low = upk.full_export_path(ei + 1).to_lowercase();
                if fp_low.starts_with("body_")
                    || fp_low.starts_with("vehicle_parent_")
                    || fp_low.starts_with("itemsmode.")
                    || fp_low.contains("chassis_")
                {
                    return false;
                }
                if param_name == "2_Diffuse_Skin_Mask" {
                    !replaced_exp_set.contains(&ei)
                        && !upk.resolve_name(upk.exports[ei].object_name).to_lowercase().contains("blackalpha")
                } else {
                    param_name == primary_slot || !replaced_exp_set.contains(&ei)
                }
            });
            let target_idx = if param_name == primary_slot {
                usable.or_else(|| chosen_tex_fallback.first().copied())
            } else {
                usable
            };
            let exp1 = if let Some(ei) = target_idx {
                if replaced_exp_set.insert(ei) {
                    let ser = encode_tex_for(ei, img, force_dxt5, &mut added_names)?;
                    replacements.push((ei, ser));
                }
                (ei + 1) as i32
            } else {
                let idx1 = (upk.exports.len() + added_exports.len() + 1) as i32;
                let ser = encode_tex_for(tmpl_i, img, force_dxt5, &mut added_names)?;
                added_exports.push((added_name.into(), tmpl_i, ser));
                idx1
            };
            mic_param_targets.push((param_name, exp1));
            Ok(exp1)
        };

        let mut primary_exp1 = None;
        if let Some(ref p_img) = effective_primary {
            primary_exp1 = Some(bind_slot(primary_slot, p_img, "RLSwapper_AC_Skin", is_diffuse_mat, None)?);
        }
        // Bind `Diffuse` when on legacy `MAT_Body_NewWindshield` OR when it reuses `1_Diffuse_Skin`
        // at zero extra export cost (avoids duplicating 5.5 MB textures or touching shared `body_*`).
        if let Some(ref d_img) = pack.diffuse_base_img {
            let reuse = primary_exp1
                .filter(|_| effective_primary.as_ref().map_or(false, |s| s.as_raw() == d_img.as_raw()));
            if !is_diffuse_mat || reuse.is_some() {
                let _ = bind_slot("Diffuse", d_img, "RLSwapper_AC_Diffuse", false, reuse)?;
            }
        }
        if let Some(m_img) = effective_mask {
            let _ = bind_slot("2_Diffuse_Skin_Mask", m_img, "RLSwapper_AC_Mask", true, None)?;
        }

        let mut decal_tex_injected_mic = false;
        if !mic_param_targets.is_empty() {
            decal_tex_injected_mic = true;
            for &mic_i in &skin_mics {
                if let Some(new_mic) = upsert_mic_texture_params(&upk, mic_i, &mic_param_targets, &mut added_names) {
                    if replaced_exp_set.insert(mic_i) {
                        replacements.push((mic_i, new_mic));
                    }
                }
            }
        }
        decal_tex_injected_mic
    } else {
        false
    };

    if let Some(ref ch_img) = pack.chassis_diffuse_img.clone().or_else(|| {
        if cover_glass {
            if is_legacy_diff_skin {
                pack.diffuse_base_img.clone().or_else(|| pack.skin_img.clone())
            } else {
                pack.skin_img.clone().or_else(|| pack.diffuse_base_img.clone())
            }
        } else {
            None
        }
    }) {
        for (idx, exp) in upk.exports.iter().enumerate() {
            if upk.export_class_name(exp) != "Texture2D" || replaced_exp_set.contains(&idx) {
                continue;
            }
            let full = upk.full_export_path(idx + 1).to_lowercase();
            let hit = full.contains("chassis_") && (full.ends_with("_d") || full.contains("diffuse"))
                || (cover_glass && (full.contains("window") || full.contains("glass")));
            if hit {
                if let Ok(ser) = encode_tex_for(idx, ch_img, false, &mut added_names) {
                    replaced_exp_set.insert(idx);
                    replacements.push((idx, ser));
                }
            }
        }
    }

    if let Some(fin) = finish {
        crate::studio_builders::apply_decal_finish_overrides(
            &upk,
            fin,
            &skin_mics,
            tmpl_tex_idx,
            &mut replacements,
            &mut replaced_exp_set,
            &mut added_exports,
            &mut added_names,
        );
    }

    // Legacy single-image decals (texture-only package without MIC parameters)
    if !decal_tex_injected {
        if let Some(ref s_img) = pack.skin_img.as_ref().or(pack.diffuse_base_img.as_ref()) {
            let target_dim = cap_studio_tex_dim(s_img, None);
            for idx in &chosen_tex_fallback {
                if replaced_exp_set.contains(idx) {
                    continue;
                }
                let exp = &upk.exports[*idx];
                let orig_serial = &upk.file_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];
                let (_, fmt, _, _, _) = parse_tex2d_header_props(&upk, orig_serial);
                let dim = if fmt == "PF_A8R8G8B8" { target_dim.min(1024) } else { target_dim };
                if let Ok((new_serial, _, _)) =
                    build_inline_texture2d_serial_with_names(&upk, orig_serial, s_img, dim, dim, false, &mut added_names)
                {
                    replaced_exp_set.insert(*idx);
                    replacements.push((*idx, new_serial));
                }
            }
        }
    }

    if replacements.is_empty() && added_exports.is_empty() {
        let fallback_img = pack.skin_img.as_ref().or(pack.diffuse_base_img.as_ref()).ok_or("No decal image")?;
        let mut mod_bytes = upk.file_bytes.clone();
        let p = patch_any_inline_texture_mips(&upk, &mut mod_bytes, fallback_img);
        if p == 0 {
            return Err(format!("No injectable decal Texture2D found inside {}", target_decal_pkg));
        }
        let built_sel = rebuild_upk_selective_chunks_to_vec(&orig_raw, &upk, &mod_bytes, &upk.key)?;
        verify_written_upk(&built_sel, &target_path, None)?;
        commit_swapped_bytes(&target_path, &built_sel)?;
        clear_rl_texture_cache();
        return Ok(format!("Injected '{}' into {} ({} mips)", pack.name, target_decal_pkg, p));
    }

    let built = rebuild_upk_with_mod_resized_added_and_names_to_vec(
        &orig_raw,
        &upk,
        &upk.file_bytes,
        &replacements,
        &added_exports,
        &added_names,
        &upk.key,
    )?;
    verify_written_upk(&built, &target_path, None)?;
    commit_swapped_bytes(&target_path, &built)?;
    clear_rl_texture_cache();

    let layer_cnt = [pack.skin_img.is_some(), pack.mask_img.is_some(), pack.diffuse_base_img.is_some()]
        .into_iter()
        .filter(|&b| b)
        .count();
    let fin_note = finish.map(|f| format!(" · {}", f.label())).unwrap_or_default();
    let glass_note = if cover_glass { " · Cover Glass" } else { "" };
    Ok(format!(
        "Injected '{}' ({} layer(s){}{}) into {}",
        pack.name, layer_cnt, fin_note, glass_note, target_decal_pkg
    ))
}

/// Injects `user_decal_img` directly into `target_decal_pkg` (convenience wrapper over `inject_alphaconsole_decal`).
pub fn inject_custom_decal(
    cooked_dir: &Path,
    target_decal_pkg: &str,
    user_decal_img: &RgbaImage,
) -> Result<String, String> {
    let pack = AlphaConsoleDecalPack {
        name: "Custom Decal".into(),
        body_id: None,
        skin_id: None,
        diffuse_base_img: None,
        skin_img: Some(user_decal_img.clone()),
        mask_img: None,
        chassis_diffuse_img: None,
        source_label: "Custom PNG".into(),
    };
    inject_alphaconsole_decal(cooked_dir, target_decal_pkg, &pack, None)
}

pub(super) fn patch_any_inline_texture_mips(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    user_img: &RgbaImage,
) -> usize {
    let mut patched = 0usize;
    for exp in &upk.exports {
        if upk.export_class_name(exp) != "Texture2D" || exp.serial_size < 2048 {
            continue;
        }
        let obj_nm = upk.resolve_name(exp.object_name).to_lowercase();
        if obj_nm.ends_with("_n") || obj_nm.contains("curvature") || obj_nm.contains("blank") {
            continue;
        }
        patched += patch_texture2d_export_mips(buf, exp.serial_offset, exp.serial_size, user_img, 32);
    }
    patched
}

/// Scans a `Texture2D` export serial slice byte-by-byte for inline mip blocks
/// (`(sz, sz) + 4B + pixels + (sx, sy)`) and replaces them with `user_img` in `BGRA8` or `DXT5`.
pub fn patch_texture2d_export_mips(
    buf: &mut [u8],
    serial_offset: usize,
    serial_size: usize,
    user_img: &RgbaImage,
    min_dim: u32,
) -> usize {
    let end = (serial_offset + serial_size).min(buf.len());
    let mut patched = 0usize;
    let mut pos = serial_offset;

    while pos + 20 <= end {
        let sz1 = read_u32_le(buf, pos) as usize;
        let sz2 = read_u32_le(buf, pos + 4) as usize;
        if sz1 == sz2 && (1024..=16_777_216).contains(&sz1) && (sz1 & (sz1 - 1)) == 0 {
            let mut matched_pad = None;
            // Inline FByteBulkData header has elem+disk = 8 bytes (pos += 8 to reach pixels); fallback 12/16
            for pad in [8usize, 12, 16] {
                if pos + pad + sz1 + 8 <= end {
                    let sx = read_u32_le(buf, pos + pad + sz1);
                    let sy = read_u32_le(buf, pos + pad + sz1 + 4);
                    if sx >= min_dim && sy >= min_dim && sx <= 4096 && sy <= 4096 {
                        let px_cnt = (sx as usize) * (sy as usize);
                        let dxt5_sz = (((sx as usize) + 3) / 4) * (((sy as usize) + 3) / 4) * 16;
                        if sz1 == px_cnt * 4 || sz1 == dxt5_sz {
                            matched_pad = Some((pad, sx, sy, sz1 == px_cnt * 4));
                            break;
                        }
                    }
                }
            }
            if let Some((pad, sx, sy, is_bgra)) = matched_pad {
                let resized = imageops::resize(user_img, sx, sy, FilterType::Lanczos3);
                let encoded = if is_bgra {
                    encode_bgra8(&resized)
                } else {
                    encode_dxt5(&resized)
                };
                if encoded.len() == sz1 {
                    let dst = pos + pad;
                    buf[dst..dst + sz1].copy_from_slice(&encoded);
                    patched += 1;
                    pos = dst + sz1 + 8;
                    continue;
                }
            }
        }
        pos += 1;
    }
    patched
}

