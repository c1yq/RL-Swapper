//! `CatalogItem`, `PaintColorSpec`, UE3 property scanner, `UpkPaintPlan`, & authentic Rocket League paint injector.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::package::*;
#[allow(unused_imports)]
use super::backup::*;
#[allow(unused_imports)]
use super::swap::*;
use std::collections::HashSet;

// ── Catalog Items & Paint Color Specs ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    #[serde(alias = "ID", default)]
    pub id: i64,
    #[serde(alias = "Product", default)]
    pub product: String,
    #[serde(alias = "Slot", default)]
    pub slot: String,
    #[serde(alias = "AssetPackage", default)]
    pub asset_package: String,
    #[serde(alias = "AssetPath", default)]
    pub asset_path: String,
    #[serde(alias = "Quality", default)]
    pub quality: String,
}

#[derive(Deserialize)]
pub(super) struct RawCatalogFile {
    #[serde(alias = "Items", alias = "items")]
    pub(super) items: Vec<CatalogItem>,
}

/// Sanitizes a raw display name from Rocket League's `Products.int`, rejecting internal
/// placeholders (`-sfx ...-`, `None`, `TBD`, multiline text) and stripping UE3 markup tokens
/// (`{TM}`, `{R}`, `{C}`, `®`, `™`) while normalizing typographic quotes and whitespace.
pub fn sanitize_live_product_label(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
        return None;
    }
    if trimmed.len() >= 2 && trimmed.starts_with('-') && trimmed.ends_with('-') {
        return None;
    }
    if matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "none" | "tbd" | "placeholder" | "test"
    ) {
        return None;
    }
    let mut s = trimmed.to_string();
    for tok in ["{TM}", "{tm}", "{Tm}", "{tM}", "{R}", "{r}", "{C}", "{c}", "®", "™"] {
        if s.contains(tok) {
            s = s.replace(tok, "");
        }
    }
    if s.contains(['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}']) {
        s = s
            .replace(['\u{2018}', '\u{2019}'], "'")
            .replace(['\u{201C}', '\u{201D}'], "\"");
    }
    let mut out = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn lookup_live_product_label(
    item: &CatalogItem,
    live_labels: &HashMap<String, String>,
) -> Option<String> {
    if !item.asset_path.is_empty() {
        if let Some(obj) = item.asset_path.rsplit('.').next() {
            let key = obj.trim().to_ascii_lowercase();
            if let Some(raw) = live_labels.get(&key) {
                return sanitize_live_product_label(raw);
            }
        }
    }
    if !item.asset_package.is_empty() {
        let low = item.asset_package.trim().to_ascii_lowercase();
        let stem = low
            .strip_suffix("_sf.upk")
            .or_else(|| low.strip_suffix(".upk"))
            .unwrap_or(&low);
        if let Some(raw) = live_labels.get(stem) {
            return sanitize_live_product_label(raw);
        }
    }
    None
}

/// Applies live `Products.int` names onto `items` in two passes:
/// 1. Updates Bodies and all non-Decal items, recording renamed Body names (`old -> new`).
/// 2. Updates Decals while preserving `<Body>: ` prefixes (resolving renamed Body prefixes too)
///    and avoiding double-prefixing on universal colon decals (e.g. `Flutterby: Multichrome`).
///
/// Returns the number of catalog entries whose display name changed.
pub fn apply_live_product_names(
    items: &mut [CatalogItem],
    live_labels: &HashMap<String, String>,
) -> usize {
    if live_labels.is_empty() {
        return 0;
    }

    let mut known_bodies: HashSet<String> = HashSet::new();
    for it in items.iter() {
        if it.slot == "Body" {
            let p = it.product.trim();
            if !p.is_empty() {
                known_bodies.insert(p.to_lowercase());
            }
        }
    }

    let mut body_renames: HashMap<String, String> = HashMap::new();
    let mut updated = 0usize;

    // Pass 1: Bodies and all non-Decal slots
    for it in items.iter_mut() {
        if it.slot == "Decal" {
            continue;
        }
        let old = it.product.trim().to_string();
        if let Some(clean) = lookup_live_product_label(it, live_labels) {
            if clean != old {
                if it.slot == "Body" {
                    body_renames.insert(old.to_lowercase(), clean.clone());
                    known_bodies.insert(clean.to_lowercase());
                }
                it.product = clean;
                updated += 1;
            }
        }
    }

    // Pass 2: Decals (preserve car prefixes & propagate Body renames)
    for it in items.iter_mut() {
        if it.slot != "Decal" {
            continue;
        }
        let old = it.product.trim();
        let live_opt = lookup_live_product_label(it, live_labels);
        let candidate = if let Some((car_raw, old_suf_raw)) = old.split_once(": ") {
            let car_trim = car_raw.trim();
            let car_low = car_trim.to_lowercase();
            let is_body_prefix =
                known_bodies.contains(&car_low) || body_renames.contains_key(&car_low);
            let live_is_bare = live_opt.as_ref().is_some_and(|l| !l.contains(": "));
            if is_body_prefix || live_is_bare {
                let new_car = body_renames
                    .get(&car_low)
                    .map(String::as_str)
                    .unwrap_or(car_trim);
                let new_suf = live_opt.as_deref().unwrap_or(old_suf_raw.trim());
                let prefix_check = format!("{}: ", new_car.to_lowercase());
                if new_suf.to_lowercase().starts_with(&prefix_check) {
                    new_suf.to_string()
                } else {
                    format!("{new_car}: {new_suf}")
                }
            } else if let Some(clean) = live_opt {
                clean
            } else {
                continue;
            }
        } else if let Some(clean) = live_opt {
            clean
        } else {
            continue;
        };

        if candidate != old {
            it.product = candidate;
            updated += 1;
        }
    }

    updated
}

pub fn load_catalog_items(cooked_dir: Option<&Path>) -> Vec<CatalogItem> {
    let mut list: Vec<CatalogItem> = serde_json::from_str::<RawCatalogFile>(EMBEDDED_ITEMS_JSON)
        .map(|f| f.items)
        .unwrap_or_default();

    for it in &mut list {
        if it.slot.eq_ignore_ascii_case("PlayerAvatarBorder") {
            it.slot = "Avatar Border".to_string();
        }
        if !it.asset_package.to_lowercase().ends_with(".upk") && !it.asset_package.is_empty() {
            it.asset_package = format!("{}.upk", it.asset_package);
        }
    }

    // Filter/normalize casing to packages present on disk if cooked_dir exists
    if let Some(dir) = cooked_dir {
        if dir.is_dir() {
            if let Ok(entries) = fs::read_dir(dir) {
                let disk_map: HashMap<String, String> = entries
                    .filter_map(|e| e.ok())
                    .map(|e| {
                        let nm = e.file_name().to_string_lossy().to_string();
                        (nm.to_lowercase(), nm)
                    })
                    .collect();

                for it in &mut list {
                    let low = it.asset_package.to_lowercase();
                    if let Some(real_nm) = disk_map.get(&low) {
                        it.asset_package = real_nm.clone();
                        if it.slot == "Body" {
                            register_detected_body_hitbox_from_cooked(dir, &it.asset_package);
                        }
                    }
                }
            }
            if let Ok(live_labels) = crate::coalesced::load_live_product_labels(dir) {
                apply_live_product_names(&mut list, &live_labels);
            }
        }
    }
    list
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaintColorSpec {
    pub name: String,
    pub hex_srgb: String,
    pub linear_rgb: (f32, f32, f32),
    pub is_custom: bool,
}

impl PaintColorSpec {
    pub fn srgb_hex_to_linear(hex: &str) -> (String, (f32, f32, f32)) {
        let h = hex.trim().trim_start_matches('#');
        let (r8, g8, b8) = if h.is_ascii() && h.len() == 6 {
            (
                u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
                u8::from_str_radix(&h[2..4], 16).unwrap_or(255),
                u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
            )
        } else {
            (255, 255, 255)
        };
        let to_lin = |c: u8| -> f32 {
            let s = (c as f32) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        (
            format!("#{:02X}{:02X}{:02X}", r8, g8, b8),
            (to_lin(r8), to_lin(g8), to_lin(b8)),
        )
    }

    pub fn from_custom_hex(hex: &str) -> Self {
        let (norm, lin) = Self::srgb_hex_to_linear(hex);
        Self {
            name: format!("Custom {}", norm),
            hex_srgb: norm,
            linear_rgb: lin,
            is_custom: true,
        }
    }

    pub fn rgb8(&self) -> [u8; 3] {
        let h = self.hex_srgb.trim_start_matches('#');
        if h.is_ascii() && h.len() == 6 {
            [
                u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
                u8::from_str_radix(&h[2..4], 16).unwrap_or(255),
                u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
            ]
        } else {
            [255, 255, 255]
        }
    }

    /// Returns `true` for Rocket League's metallic finishes (`Gold`, `Rose Gold`, `White Gold`, `Onyx`, `Platinum`).
    pub fn is_metallic(&self) -> bool {
        matches!(
            self.name.as_str(),
            "Gold" | "Rose Gold" | "White Gold" | "Onyx" | "Platinum"
        )
    }
}

/// Official Rocket League paint palette calibrated directly against `TAGame.upk`'s `ProductPaint.Paints.*` table.
pub fn official_paints() -> Vec<PaintColorSpec> {
    vec![
        PaintColorSpec { name: "Titanium White".into(), hex_srgb: "#F5F5F7".into(), linear_rgb: (0.8500, 0.8500, 0.8600), is_custom: false },
        PaintColorSpec { name: "Black".into(),          hex_srgb: "#141418".into(), linear_rgb: (0.0150, 0.0150, 0.0160), is_custom: false },
        PaintColorSpec { name: "Gold".into(),           hex_srgb: "#E5B842".into(), linear_rgb: (0.8046, 0.5542, 0.1801), is_custom: false },
        PaintColorSpec { name: "Rose Gold".into(),      hex_srgb: "#E8A69E".into(), linear_rgb: (1.0000, 0.6661, 0.6320), is_custom: false },
        PaintColorSpec { name: "White Gold".into(),     hex_srgb: "#E6D3BD".into(), linear_rgb: (0.7403, 0.5621, 0.4040), is_custom: false },
        PaintColorSpec { name: "Onyx".into(),           hex_srgb: "#121316".into(), linear_rgb: (0.0160, 0.0160, 0.0190), is_custom: false },
        PaintColorSpec { name: "Platinum".into(),       hex_srgb: "#DCE0E6".into(), linear_rgb: (0.7893, 0.7818, 0.7667), is_custom: false },
        PaintColorSpec { name: "Crimson".into(),        hex_srgb: "#D91E1E".into(), linear_rgb: (0.6000, 0.0000, 0.0000), is_custom: false },
        PaintColorSpec { name: "Sky Blue".into(),       hex_srgb: "#29B6F6".into(), linear_rgb: (0.0200, 0.5000, 0.8000), is_custom: false },
        PaintColorSpec { name: "Cobalt".into(),         hex_srgb: "#2E5BFF".into(), linear_rgb: (0.0800, 0.2000, 1.0000), is_custom: false },
        PaintColorSpec { name: "Purple".into(),         hex_srgb: "#8E24AA".into(), linear_rgb: (0.2500, 0.0000, 0.5000), is_custom: false },
        PaintColorSpec { name: "Pink".into(),           hex_srgb: "#F464B8".into(), linear_rgb: (0.8000, 0.2000, 0.6000), is_custom: false },
        PaintColorSpec { name: "Forest Green".into(),   hex_srgb: "#169B3A".into(), linear_rgb: (0.0000, 0.5000, 0.0000), is_custom: false },
        PaintColorSpec { name: "Lime".into(),           hex_srgb: "#9AF018".into(), linear_rgb: (0.5000, 1.0000, 0.0000), is_custom: false },
        PaintColorSpec { name: "Saffron".into(),        hex_srgb: "#F5D814".into(), linear_rgb: (0.7500, 0.7500, 0.0000), is_custom: false },
        PaintColorSpec { name: "Orange".into(),         hex_srgb: "#FF6E14".into(), linear_rgb: (1.0000, 0.3000, 0.0000), is_custom: false },
        PaintColorSpec { name: "Burnt Sienna".into(),   hex_srgb: "#8C3E14".into(), linear_rgb: (0.3000, 0.0700, 0.0000), is_custom: false },
        PaintColorSpec { name: "Grey".into(),           hex_srgb: "#7A7F87".into(), linear_rgb: (0.2500, 0.2500, 0.2500), is_custom: false },
    ]
}

// ── UObject Serialized Property Scanner ──────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ParsedProperty {
    pub name: String,
    pub tag_type: String,
    pub struct_name: String,
    pub size: usize,
    pub value_offset: usize, // relative to start of buffer passed in
}

pub fn parse_property_stream(upk: &UnpackedUpk, raw: &[u8], start_pos: usize) -> (usize, Vec<ParsedProperty>, bool) {
    let mut props = Vec::new();
    let mut pos = start_pos;
    for _ in 0..256 {
        if pos + 8 > raw.len() {
            return (pos, props, false);
        }
        let name_idx = read_i32_le(raw, pos);
        let name_num = read_i32_le(raw, pos + 4);
        let name = upk.resolve_name(name_idx);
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
        let tag_type = upk.resolve_name(type_idx);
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
                struct_name = upk.resolve_name(sn_idx).to_string();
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

pub fn find_export_properties(upk: &UnpackedUpk, exp: &ExportEntry, buf: &[u8]) -> Vec<ParsedProperty> {
    if exp.serial_size < 8 || exp.serial_offset + exp.serial_size > buf.len() {
        return Vec::new();
    }
    let slice = &buf[exp.serial_offset..exp.serial_offset + exp.serial_size];
    let limit = slice.len().min(64);
    for start in (0..limit).step_by(4) {
        let (_, props, ended) = parse_property_stream(upk, slice, start);
        if ended && !props.is_empty() {
            return props;
        }
    }
    // Fallback for Actors/WorldInfo (whose serialized NetIndex + Object header lands at e.g. byte 26)
    for start in 0..limit {
        if start % 4 == 0 {
            continue;
        }
        let (_, props, ended) = parse_property_stream(upk, slice, start);
        if ended && !props.is_empty() {
            return props;
        }
    }
    Vec::new()
}

/// Returns `true` when a UE3 shader/material parameter name represents spatial coordinates, UV tiling,
/// transforms, offsets, speeds, scalar brightness multipliers, or scaling — NEVER an RGB color channel.
pub fn is_spatial_vector_param_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    [
        "uv", "tiling", "position", "offset", "scale", "rotation", "speed", "direction",
        "parallax", "bounds", "size", "coord", "width", "height", "radius", "velocity",
        "accel", "gravity", "pivot", "normal", "panning", "distort", "brightness",
        "intensity", "opacity", "alpha", "transform", "matrix",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

/// Returns `true` for Rocket League shader vector parameters that represent non-paint channels
/// (team colors, headlights, taillights, boost glow on car chassis, chrome lips) unless explicitly
/// designated as paint parameters by the item's `ProductAttribute_PaintSettings_TA`.
pub fn is_protected_non_paint_param(name: &str, is_skin_pkg: bool) -> bool {
    let low = name.to_ascii_lowercase();
    if is_spatial_vector_param_name(&low) {
        return true;
    }
    if matches!(
        low.as_str(),
        "teamcolor"
            | "headlightcolor"
            | "taillightcolor"
            | "brakelightcolor"
            | "boostglowcolor"
            | "rimcolor"
            | "tirecolor"
            | "glasscolor"
            | "windshieldcolor"
            | "windowcolor"
            | "fresnelcolor"
    ) {
        return true;
    }
    // On Decals (Skins), `CustomColor` is the player's Secondary/Accent garage color and `TrimColor`
    // is the car body's trim — only `PaintColor` (or explicit PaintSettings param) should be painted.
    if is_skin_pkg && matches!(low.as_str(), "customcolor" | "trimcolor") {
        return true;
    }
    false
}

/// Writes 3 linear RGB `f32` channels at `abs`, preserving pre-existing emissive HDR intensity (`> 1.15`)
/// proportionally for bright/vivid colors while keeping true Black / Onyx genuinely dark (`hdr = 1.0`).
pub fn write_rgb_f32_preserving_hdr(buf: &mut [u8], abs: usize, r: f32, g: f32, b: f32) {
    write_rgb_f32_with_glow(buf, abs, r, g, b, 1.0, false);
}

/// Writes 3 linear RGB `f32` channels at `abs` with optional emissive/particle `glow_scale` multiplier.
pub fn write_rgb_f32_with_glow(
    buf: &mut [u8],
    abs: usize,
    r: f32,
    g: f32,
    b: f32,
    glow_scale: f32,
    force_glow_scale: bool,
) {
    if abs + 12 > buf.len() {
        return;
    }
    let cr = read_f32_le(buf, abs).abs();
    let cg = read_f32_le(buf, abs + 4).abs();
    let cb = read_f32_le(buf, abs + 8).abs();
    let orig_max = if cr.is_finite() && cg.is_finite() && cb.is_finite() {
        cr.max(cg).max(cb)
    } else {
        1.0
    };
    let mut hdr = compute_calibrated_hdr(orig_max, r, g, b);
    let g_clamped = glow_scale.clamp(0.20, 3.0);
    if (orig_max > 1.15 || force_glow_scale) && r.max(g).max(b) > 0.06 {
        hdr = (hdr * g_clamped).clamp(0.15, 10.0);
    }
    write_f32_le(buf, abs, r * hdr);
    write_f32_le(buf, abs + 4, g * hdr);
    write_f32_le(buf, abs + 8, b * hdr);
}

#[inline]
fn compute_calibrated_hdr(orig_max: f32, r: f32, g: f32, b: f32) -> f32 {
    let target_max = r.max(g).max(b);
    if orig_max > 1.15 && target_max > 0.06 {
        (orig_max / target_max.max(0.50)).clamp(1.0, 5.0)
    } else {
        1.0
    }
}

pub(super) fn patch_raw_distribution_lookup(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    prop_abs: usize,
    prop_size: usize,
    r: f32,
    g: f32,
    b: f32,
) -> usize {
    if prop_abs + prop_size > buf.len() || prop_size < 16 {
        return 0;
    }
    let sub = &buf[prop_abs..prop_abs + prop_size];
    let (_, sub_props, _) = parse_property_stream(upk, sub, 0);
    let mut hits = 0usize;
    for sp in sub_props {
        if sp.name == "LookupTable" && sp.tag_type == "ArrayProperty" && sp.size == 36 {
            let arr_abs = prop_abs + sp.value_offset;
            if arr_abs + 36 <= buf.len() && read_i32_le(buf, arr_abs) == 8 {
                let f_off = arr_abs + 4;
                // UE3 constant LookupTable stores 8 floats: [min, max, r0, g0, b0, r1, g1, b1]
                write_rgb_f32_preserving_hdr(buf, f_off + 8, r, g, b);
                write_rgb_f32_preserving_hdr(buf, f_off + 20, r, g, b);
                let nr = read_f32_le(buf, f_off + 8);
                let ng = read_f32_le(buf, f_off + 12);
                let nb = read_f32_le(buf, f_off + 16);
                write_f32_le(buf, f_off, nr.min(ng).min(nb));
                write_f32_le(buf, f_off + 4, nr.max(ng).max(nb));
                hits += 1;
            }
        }
    }
    hits
}

pub(super) fn is_car_trim_param_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("trimcolor") || n.contains("paintcolor") || n == "tintcolor" || n == "paint"
}

pub(super) fn patch_skin_params_trim_in_place(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    exp: &ExportEntry,
    props: &[ParsedProperty],
    r: f32,
    g: f32,
    b: f32,
) -> usize {
    let mut edits = 0usize;
    for p in props {
        if p.name == "SkinParameters" && p.tag_type == "StructProperty" && p.size >= 8 {
            let sp_abs = exp.serial_offset + p.value_offset;
            let (_, sp_subs, _) = parse_property_stream(upk, &buf[sp_abs..sp_abs + p.size], 0);
            for sub in sp_subs {
                if sub.name == "VectorParameters" && sub.tag_type == "ArrayProperty" && sub.size >= 4 {
                    let vp_abs = sp_abs + sub.value_offset;
                    let cnt = read_i32_le(buf, vp_abs).clamp(0, 32) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &buf[vp_abs..vp_abs + sub.size];
                        let (nr, ep, ok) = parse_property_stream(upk, slice, rel);
                        if !ok && ep.is_empty() {
                            break;
                        }
                        let nm = ep
                            .iter()
                            .find(|x| x.name == "Name" && x.size >= 8)
                            .map(|n| upk.resolve_name(read_i32_le(buf, vp_abs + n.value_offset)))
                            .unwrap_or("");
                        if is_car_trim_param_name(nm) {
                            if let Some(vp) = ep.iter().find(|x| x.name == "Value" && x.size == 16) {
                                write_rgb_f32_preserving_hdr(buf, vp_abs + vp.value_offset, r, g, b);
                                edits += 1;
                            }
                        }
                        rel = nr;
                    }
                }
            }
        }
    }
    edits
}

// ── Authentic PaintSettings Analyzer (`UpkPaintPlan`) ────────────────────────

/// Structured paint execution plan extracted directly from Rocket League's
/// `ProductAttribute_PaintSettings_TA` & `ProductOverride_*` exports BEFORE neutralization.
#[derive(Debug, Clone)]
pub struct UpkPaintPlan {
    pub is_body_pkg: bool,
    pub is_skin_pkg: bool,
    pub is_wheel_pkg: bool,
    pub is_attachment_pkg: bool,
    pub is_boost_or_trail_or_ge: bool,
    pub b_paint_body: bool,
    pub b_paint_particles: bool,
    pub primary_param: String,
    pub target_params: Vec<String>,
    pub material_groups: Vec<Vec<i32>>,
    pub preferred_painted_mats: Vec<i32>,
    pub all_group_mats: HashSet<i32>,
    /// Optional base-material `DefaultValue` HDR maxima keyed by lowercase parameter name (e.g. Halo `CustomColor`).
    pub expr_default_max: HashMap<String, f32>,
}

impl UpkPaintPlan {
    pub fn analyze(upk: &UnpackedUpk, buf: &[u8], color: &PaintColorSpec) -> Self {
        let mut is_body_pkg = false;
        let mut is_skin_pkg = false;
        let mut is_wheel_pkg = false;
        let mut is_attachment_pkg = false;
        let mut is_boost_or_trail_or_ge = false;

        for exp in &upk.exports {
            match upk.export_class_name(exp) {
                "ProductAsset_Body_TA" => is_body_pkg = true,
                "ProductAsset_Skin_TA" => is_skin_pkg = true,
                "ProductAsset_Wheel_TA" => is_wheel_pkg = true,
                "ProductAsset_Attachment_TA" => is_attachment_pkg = true,
                "ProductAsset_Boost_TA"
                | "ProductAsset_SupersonicTrail_TA"
                | "ProductAsset_GoalExplosion_TA" => is_boost_or_trail_or_ge = true,
                _ => {}
            }
        }
        if is_body_pkg {
            is_skin_pkg = false;
        }

        let mut b_paint_body = false;
        let mut b_paint_particles = false;
        let mut primary_param = String::new();
        let mut target_params: Vec<String> = Vec::new();
        let mut material_groups: Vec<Vec<i32>> = Vec::new();
        let mut all_group_mats: HashSet<i32> = HashSet::new();
        let mut expr_default_max: HashMap<String, f32> = HashMap::new();

        let mut push_param = |nm: &str| {
            let trimmed = nm.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("None")
                || trimmed.eq_ignore_ascii_case("RLSwapperNoPaint")
                || is_spatial_vector_param_name(trimmed)
            {
                return;
            }
            if !target_params.iter().any(|x| x.eq_ignore_ascii_case(trimmed)) {
                target_params.push(trimmed.to_string());
            }
        };

        for exp in &upk.exports {
            if exp.serial_size < 12 || exp.serial_offset + exp.serial_size > buf.len() {
                continue;
            }
            let cls = upk.export_class_name(exp);

            if cls == "ProductAttribute_PaintSettings_TA" {
                let props = find_export_properties(upk, exp, buf);
                for p in &props {
                    let abs = exp.serial_offset + p.value_offset;
                    if p.name == "PaintParameterName" && p.tag_type == "NameProperty" && p.size >= 8 {
                        let nm = upk.resolve_name(read_i32_le(buf, abs));
                        if !nm.is_empty() && !nm.eq_ignore_ascii_case("None") && !nm.eq_ignore_ascii_case("RLSwapperNoPaint") {
                            if primary_param.is_empty() {
                                primary_param = nm.to_string();
                            }
                            push_param(nm);
                        }
                    } else if p.name == "bPaintBody" && p.tag_type == "BoolProperty" && buf[abs] != 0 {
                        b_paint_body = true;
                    } else if p.name == "bPaintParticles" && p.tag_type == "BoolProperty" && buf[abs] != 0 {
                        b_paint_particles = true;
                    } else if p.name == "MaterialGroups" && p.tag_type == "StructProperty" && p.size >= 8 {
                        let (_, subs, _) = parse_property_stream(upk, &buf[abs..abs + p.size], 0);
                        let mut grp = Vec::new();
                        for s in subs {
                            if s.name == "Materials" && s.tag_type == "ArrayProperty" && s.size >= 4 {
                                let sa = abs + s.value_offset;
                                let cnt = read_i32_le(buf, sa).clamp(0, 32) as usize;
                                if sa + 4 + cnt * 4 <= buf.len() {
                                    for i in 0..cnt {
                                        let obj_ref = read_i32_le(buf, sa + 4 + i * 4);
                                        if obj_ref > 0 && (obj_ref as usize) <= upk.exports.len() {
                                            grp.push(obj_ref);
                                            all_group_mats.insert(obj_ref);
                                        }
                                    }
                                }
                            }
                        }
                        if !grp.is_empty() {
                            material_groups.push(grp);
                        }
                    } else if p.name == "PaintAdditionalParameters" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                        let cnt = read_i32_le(buf, abs).clamp(0, 32) as usize;
                        if p.size == 4 + cnt * 8 && abs + p.size <= buf.len() {
                            for i in 0..cnt {
                                let nm = upk.resolve_name(read_i32_le(buf, abs + 4 + i * 8));
                                push_param(nm);
                            }
                        } else {
                            let mut rel = 4usize;
                            for _ in 0..cnt {
                                let slice = &buf[abs..abs + p.size];
                                let (nr, ep, ok) = parse_property_stream(upk, slice, rel);
                                if !ok && ep.is_empty() {
                                    break;
                                }
                                for e in &ep {
                                    if e.tag_type == "NameProperty"
                                        && e.size >= 8
                                        && matches!(e.name.as_str(), "PaintParameterName" | "ParameterName" | "Name")
                                    {
                                        let nm = upk.resolve_name(read_i32_le(buf, abs + e.value_offset));
                                        push_param(nm);
                                    }
                                }
                                rel = nr;
                            }
                        }
                    }
                }
            } else if cls.starts_with("ProductOverride_") {
                let props = find_export_properties(upk, exp, buf);
                for p in &props {
                    if p.name == "ParameterOverrides" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                        let arr_abs = exp.serial_offset + p.value_offset;
                        let cnt = read_i32_le(buf, arr_abs).clamp(0, 64) as usize;
                        let mut rel = 4usize;
                        for _ in 0..cnt {
                            let slice = &buf[arr_abs..arr_abs + p.size];
                            let (nr, ep, ok) = parse_property_stream(upk, slice, rel);
                            if !ok && ep.is_empty() {
                                break;
                            }
                            let has_color_val = ep.iter().any(|x| {
                                (x.struct_name == "LinearColor" && x.size == 16)
                                    || (x.struct_name == "Vector" && x.size == 12)
                            });
                            if has_color_val {
                                if let Some(kn) = ep.iter().find(|x| {
                                    matches!(x.name.as_str(), "PaintParameterName" | "Key" | "ParameterName")
                                        && x.size >= 8
                                }) {
                                    let nm = upk.resolve_name(read_i32_le(buf, arr_abs + kn.value_offset));
                                    push_param(nm);
                                }
                            }
                            rel = nr;
                        }
                    }
                }
            } else if cls == "MaterialExpressionVectorParameter" {
                let props = find_export_properties(upk, exp, buf);
                let pnm = props
                    .iter()
                    .find(|p| p.name == "ParameterName" && p.size >= 8)
                    .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                    .unwrap_or("");
                if !pnm.is_empty() {
                    if let Some(dv) = props.iter().find(|p| p.name == "DefaultValue" && p.size == 16) {
                        let o = exp.serial_offset + dv.value_offset;
                        let mx = read_f32_le(buf, o)
                            .abs()
                            .max(read_f32_le(buf, o + 4).abs())
                            .max(read_f32_le(buf, o + 8).abs());
                        if mx.is_finite() {
                            let entry = expr_default_max.entry(pnm.to_ascii_lowercase()).or_insert(0.0);
                            if mx > *entry {
                                *entry = mx;
                            }
                        }
                    }
                }
            }
        }

        if primary_param.is_empty() {
            primary_param = if is_body_pkg || b_paint_body {
                "TrimColor".to_string()
            } else if is_skin_pkg {
                "PaintColor".to_string()
            } else {
                "CustomColor".to_string()
            };
        }
        push_param(&primary_param);

        // Choose preferred MaterialGroup (metallic group when using Gold / Rose Gold / White Gold / Onyx / Platinum!)
        let preferred_painted_mats = if material_groups.is_empty() {
            Vec::new()
        } else if color.is_metallic() {
            material_groups
                .iter()
                .find(|grp| {
                    grp.iter().any(|&obj_ref| {
                        upk.full_export_path(obj_ref as usize)
                            .to_ascii_lowercase()
                            .contains("metallic")
                    })
                })
                .cloned()
                .unwrap_or_else(|| material_groups[0].clone())
        } else {
            material_groups[0].clone()
        };

        Self {
            is_body_pkg,
            is_skin_pkg,
            is_wheel_pkg,
            is_attachment_pkg,
            is_boost_or_trail_or_ge,
            b_paint_body,
            b_paint_particles,
            primary_param,
            target_params,
            material_groups,
            preferred_painted_mats,
            all_group_mats,
            expr_default_max,
        }
    }

    #[inline]
    pub fn matches_target_param(&self, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        self.target_params.iter().any(|t| t.eq_ignore_ascii_case(name))
    }

    pub fn calibrated_linear_for_param(&self, param_name: &str, color: &PaintColorSpec) -> (f32, f32, f32) {
        let (r, g, b) = color.linear_rgb;
        let orig_max = self
            .expr_default_max
            .get(&param_name.to_ascii_lowercase())
            .copied()
            .unwrap_or(1.0);
        let hdr = compute_calibrated_hdr(orig_max, r, g, b);
        (r * hdr, g * hdr, b * hdr)
    }
}

fn read_mic_parent_ref(upk: &UnpackedUpk, exp: &ExportEntry, buf: &[u8]) -> i32 {
    let props = find_export_properties(upk, exp, buf);
    props
        .iter()
        .find(|p| p.name == "Parent" && p.tag_type == "ObjectProperty" && p.size == 4)
        .map(|p| read_i32_le(buf, exp.serial_offset + p.value_offset))
        .unwrap_or(0)
}

fn is_particle_color_param(param_nm: &str, plan: &UpkPaintPlan) -> bool {
    if param_nm.is_empty() || is_spatial_vector_param_name(param_nm) {
        return false;
    }
    if plan.matches_target_param(param_nm) {
        return true;
    }
    let low = param_nm.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "customcolor"
            | "innercolor"
            | "paintcolor"
            | "corecolor"
            | "trailcolor"
            | "secondarycolor"
            | "color"
            | "tint"
            | "tintcolor"
            | "boostcolor"
            | "flamecolor"
            | "glowcolor"
            | "emissivecolor"
    ) || low.contains("color")
        || low.contains("tint")
}

// ── Dynamic Per-Item Multi-Channel / Two-Tone Paint Inspection & Injection ───

#[derive(Debug, Clone, PartialEq)]
pub struct ItemColorChannel {
    /// Exact UE3 shader/particle parameter name (e.g. `"InnerColor"`, `"DragonColorSecond"`, `"RimColor"`, `"HeadlightColor"`).
    pub param_name: String,
    /// Human-friendly UI label (e.g. `"Inner Core"`, `"Dragon 2"`, `"Rim Lip"`, `"Headlights"`).
    pub label: String,
    /// Default sRGB `[r, g, b]` sampled from the UPK.
    pub default_rgb: [u8; 3],
}

#[derive(Debug, Clone, Default)]
pub struct ItemColorProfile {
    pub pkg_name: String,
    pub primary_param: String,
    pub primary_label: String,
    pub secondary_channels: Vec<ItemColorChannel>,
    /// True for boosts, trails, goal explosions, or items with emissive HDR shaders (`> 1.15`).
    pub supports_glow: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaintChannelOverride {
    pub param_name: String,
    pub label: String,
    pub color: PaintColorSpec,
}

#[derive(Debug, Clone)]
pub struct MultiTonePaintOptions {
    pub primary: Option<PaintColorSpec>,
    pub secondary: Option<PaintChannelOverride>,
    pub glow_scale: f32,
}

impl Default for MultiTonePaintOptions {
    fn default() -> Self {
        Self {
            primary: None,
            secondary: None,
            glow_scale: 1.0,
        }
    }
}

impl MultiTonePaintOptions {
    pub fn is_active(&self) -> bool {
        self.primary.is_some() || self.secondary.is_some()
    }

    pub fn summary_label(&self) -> Option<String> {
        let glow_tag = if (self.glow_scale - 1.0).abs() > 0.08 {
            format!(" · {:.1}x", self.glow_scale)
        } else {
            String::new()
        };
        match (&self.primary, &self.secondary) {
            (Some(p), Some(s)) => Some(format!("{} + {} ({}){}", p.name, s.color.name, s.label, glow_tag)),
            (Some(p), None) => Some(format!("{}{}", p.name, glow_tag)),
            (None, Some(s)) => Some(format!("{}: {}{}", s.label, s.color.name, glow_tag)),
            (None, None) => None,
        }
    }
}

fn linear_to_srgb_u8(c: f32) -> u8 {
    let x = c.clamp(0.0, 1.0);
    let s = if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

fn linear_rgb_to_srgb8(r: f32, g: f32, b: f32) -> [u8; 3] {
    let m = r.abs().max(g.abs()).max(b.abs());
    let scale = if m > 1.0 { 1.0 / m } else { 1.0 };
    [
        linear_to_srgb_u8(r * scale),
        linear_to_srgb_u8(g * scale),
        linear_to_srgb_u8(b * scale),
    ]
}

fn friendly_channel_label(param: &str, plan: &UpkPaintPlan, has_inner: bool) -> String {
    match param.to_ascii_lowercase().as_str() {
        "customcolor" => {
            if plan.is_boost_or_trail_or_ge {
                if has_inner { "Outer Flame".into() } else { "Primary Glow".into() }
            } else if plan.is_wheel_pkg {
                "Wheel Spokes".into()
            } else if plan.is_attachment_pkg {
                "Topper Glow".into()
            } else {
                "Primary".into()
            }
        }
        "innercolor" => "Inner Core".into(),
        "carboostglowcolor" => "Nozzle Glow".into(),
        "dragoncolor" => "Dragon 1".into(),
        "dragoncolorsecond" => "Dragon 2".into(),
        "rimcolor" => "Rim Lip".into(),
        "trimcolor" => "Body Trim".into(),
        "paintcolor" => "Decal Paint".into(),
        "headlightcolor" => "Headlights".into(),
        "taillightcolor" | "brakelightcolor" => "Taillights".into(),
        "boostglowcolor" => "Exhaust Glow".into(),
        "emissivecolor" => "Emissive Glow".into(),
        "secondarycolor" => "Secondary".into(),
        "corecolor" => "Core Glow".into(),
        "flamecolor" => "Flames".into(),
        "smokecolor" => "Smoke".into(),
        "trailcolor" => "Trail Color".into(),
        "expone" => "Blast 1".into(),
        "exptwo" => "Blast 2".into(),
        "colorexp" => "Blast Glow".into(),
        _ => {
            // Split CamelCase cleanly (e.g. `AccentColor` -> `Accent Color`)
            let mut out = String::new();
            for (i, ch) in param.chars().enumerate() {
                if ch == '_' {
                    out.push(' ');
                } else {
                    if i > 0 && ch.is_uppercase() && !out.ends_with(' ') {
                        out.push(' ');
                    }
                    out.push(ch);
                }
            }
            out.trim().to_string()
        }
    }
}

fn secondary_channel_priority(param: &str) -> u8 {
    match param.to_ascii_lowercase().as_str() {
        "innercolor" => 1,
        "dragoncolorsecond" => 2,
        "secondarycolor" => 3,
        "rimcolor" => 4,
        "emissivecolor" => 5,
        "corecolor" => 6,
        "flamecolor" => 7,
        "smokecolor" => 8,
        "carboostglowcolor" => 9,
        "headlightcolor" => 10,
        "taillightcolor" | "brakelightcolor" => 11,
        "boostglowcolor" => 12,
        _ => 50,
    }
}

/// Inspects an already-unpacked UPK and discovers all real paintable & optional secondary color channels.
pub fn inspect_upk_color_profile(upk: &UnpackedUpk, pkg_name: &str) -> ItemColorProfile {
    let buf = &upk.file_bytes;
    let dummy = PaintColorSpec {
        name: "Neutral".into(),
        hex_srgb: "#FFFFFF".into(),
        linear_rgb: (1.0, 1.0, 1.0),
        is_custom: false,
    };
    let plan = UpkPaintPlan::analyze(upk, buf, &dummy);

    let mut active_skin_refs: HashSet<i32> = HashSet::new();
    if plan.is_skin_pkg {
        for &m in &plan.all_group_mats {
            active_skin_refs.insert(m);
        }
        for exp in &upk.exports {
            if upk.export_class_name(exp) == "ProductAsset_Skin_TA" {
                let props = find_export_properties(upk, exp, buf);
                if let Some(sp) = props.iter().find(|p| p.name == "Skin" && p.size == 4) {
                    let sref = read_i32_le(buf, exp.serial_offset + sp.value_offset);
                    if sref > 0 {
                        active_skin_refs.insert(sref);
                    }
                }
            }
        }
    }

    // Collect discovered real parameters: (lowercase_key -> (canonical_name, default_srgb8, max_hdr))
    let mut found: Vec<(String, [u8; 3], f32)> = Vec::new();
    let mut max_hdr_any = 0.0f32;
    let mut record = |nm: &str, r: f32, g: f32, b: f32| {
        let trimmed = nm.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("None")
            || is_spatial_vector_param_name(trimmed)
        {
            return;
        }
        let low = trimmed.to_ascii_lowercase();
        // Never expose TeamColor or lens/fresnel/window technical channels
        if matches!(
            low.as_str(),
            "teamcolor" | "fresnelcolor" | "glasscolor" | "windshieldcolor" | "windowcolor" | "tirecolor"
        ) {
            return;
        }
        if plan.is_skin_pkg && matches!(low.as_str(), "customcolor" | "trimcolor") {
            return;
        }
        if plan.is_body_pkg && matches!(low.as_str(), "customcolor") {
            return;
        }
        let hdr = if r.is_finite() && g.is_finite() && b.is_finite() {
            r.abs().max(g.abs()).max(b.abs())
        } else {
            1.0
        };
        if hdr > max_hdr_any {
            max_hdr_any = hdr;
        }
        if let Some(existing) = found.iter_mut().find(|(n, _, _)| n.eq_ignore_ascii_case(trimmed)) {
            if hdr > existing.2 {
                existing.2 = hdr;
            }
        } else {
            found.push((trimmed.to_string(), linear_rgb_to_srgb8(r, g, b), hdr));
        }
    };

    for exp in &upk.exports {
        if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > buf.len() {
            continue;
        }
        let cls = upk.export_class_name(exp);
        if cls == "MaterialInstanceConstant" {
            if plan.is_skin_pkg && !active_skin_refs.is_empty() && !active_skin_refs.contains(&(exp.index as i32)) {
                continue;
            }
            let props = find_export_properties(upk, exp, buf);
            for p in &props {
                if p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                    let a = exp.serial_offset + p.value_offset;
                    let cnt = read_i32_le(buf, a).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let (nr, ep, ok) = parse_property_stream(upk, &buf[a..a + p.size], rel);
                        if !ok && ep.is_empty() {
                            break;
                        }
                        let nm = ep
                            .iter()
                            .find(|x| x.name == "ParameterName" && x.size >= 8)
                            .map(|x| upk.resolve_name(read_i32_le(buf, a + x.value_offset)))
                            .unwrap_or("");
                        if let Some(v) = ep.iter().find(|x| x.name == "ParameterValue" && x.size == 16) {
                            let o = a + v.value_offset;
                            record(nm, read_f32_le(buf, o), read_f32_le(buf, o + 4), read_f32_le(buf, o + 8));
                        }
                        rel = nr;
                    }
                }
            }
        } else if cls == "DistributionVectorParticleParameter" && !plan.is_body_pkg && !plan.is_skin_pkg {
            let props = find_export_properties(upk, exp, buf);
            let nm = props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("");
            if is_particle_color_param(nm, &plan) {
                if let Some(c) = props.iter().find(|p| p.name == "Constant" && p.size == 12) {
                    let o = exp.serial_offset + c.value_offset;
                    record(nm, read_f32_le(buf, o), read_f32_le(buf, o + 4), read_f32_le(buf, o + 8));
                }
            }
        } else if (cls.starts_with("FXActor_Boost") || cls == "FXActor_TA") && plan.is_boost_or_trail_or_ge {
            let props = find_export_properties(upk, exp, buf);
            if let Some(p) = props.iter().find(|p| p.name == "CarBoostGlowColor" && p.size == 16) {
                let o = exp.serial_offset + p.value_offset;
                record(
                    "CarBoostGlowColor",
                    read_f32_le(buf, o),
                    read_f32_le(buf, o + 4),
                    read_f32_le(buf, o + 8),
                );
            }
        } else if cls == "MaterialExpressionVectorParameter" {
            let props = find_export_properties(upk, exp, buf);
            let nm = props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("");
            if plan.matches_target_param(nm) {
                if let Some(dv) = props.iter().find(|p| p.name == "DefaultValue" && p.size == 16) {
                    let o = exp.serial_offset + dv.value_offset;
                    record(nm, read_f32_le(buf, o), read_f32_le(buf, o + 4), read_f32_le(buf, o + 8));
                }
            }
        }
    }

    // Choose actual primary parameter (if plan.primary_param doesn't exist in UPK, e.g. Dueling Dragons `DragonColor`,
    // prefer a real `*Color` shader parameter in `target_params` that isn't a secondary/inner/two variant!)
    let is_secondary_ish = |low: &str| {
        low.contains("second")
            || low.contains("inner")
            || low.ends_with('2')
            || low.ends_with("two")
            || low.contains("rim")
    };
    let primary_exists = found.iter().any(|(n, _, _)| n.eq_ignore_ascii_case(&plan.primary_param));
    let primary_param = if primary_exists || plan.is_body_pkg || plan.is_skin_pkg {
        plan.primary_param.clone()
    } else if let Some((best, _, _)) = found.iter().find(|(n, _, _)| {
        let low = n.to_ascii_lowercase();
        plan.matches_target_param(n)
            && low.ends_with("color")
            && !is_protected_non_paint_param(n, plan.is_skin_pkg)
            && !is_secondary_ish(&low)
    }) {
        best.clone()
    } else if let Some((best, _, _)) = found.iter().find(|(n, _, _)| {
        let low = n.to_ascii_lowercase();
        low.ends_with("color")
            && !is_protected_non_paint_param(n, plan.is_skin_pkg)
            && !is_secondary_ish(&low)
    }) {
        best.clone()
    } else if let Some((best, _, _)) = found.iter().find(|(n, _, _)| {
        let low = n.to_ascii_lowercase();
        plan.matches_target_param(n)
            && low.contains("color")
            && !is_protected_non_paint_param(n, plan.is_skin_pkg)
            && !is_secondary_ish(&low)
    }) {
        best.clone()
    } else if let Some((best, _, _)) = found.iter().find(|(n, _, _)| {
        let low = n.to_ascii_lowercase();
        low.contains("color")
            && !is_protected_non_paint_param(n, plan.is_skin_pkg)
            && !is_secondary_ish(&low)
    }) {
        best.clone()
    } else if let Some((best, _, _)) = found.iter().find(|(n, _, _)| {
        let low = n.to_ascii_lowercase();
        plan.matches_target_param(n)
            && !is_protected_non_paint_param(n, plan.is_skin_pkg)
            && !is_secondary_ish(&low)
    }) {
        best.clone()
    } else if let Some((first_nm, _, _)) = found.iter().find(|(n, _, _)| !is_protected_non_paint_param(n, plan.is_skin_pkg)) {
        first_nm.clone()
    } else {
        plan.primary_param.clone()
    };

    let has_inner = found.iter().any(|(n, _, _)| n.eq_ignore_ascii_case("InnerColor"));
    let primary_label = friendly_channel_label(&primary_param, &plan, has_inner);

    let mut secondary_channels: Vec<ItemColorChannel> = found
        .into_iter()
        .filter(|(n, _, _)| !n.eq_ignore_ascii_case(&primary_param))
        .map(|(n, rgb, _)| ItemColorChannel {
            label: friendly_channel_label(&n, &plan, has_inner),
            param_name: n,
            default_rgb: rgb,
        })
        .collect();
    secondary_channels.sort_by_key(|c| (secondary_channel_priority(&c.param_name), c.label.clone()));
    secondary_channels.truncate(6);

    let supports_glow = plan.b_paint_particles
        || plan.is_boost_or_trail_or_ge
        || max_hdr_any > 1.15
        || plan.expr_default_max.values().any(|&v| v > 1.15);

    ItemColorProfile {
        pkg_name: pkg_name.to_string(),
        primary_param,
        primary_label,
        secondary_channels,
        supports_glow,
    }
}

/// Inspects a donor item package on disk (`.bak` -> vault -> live file) and returns `Some(ItemColorProfile)`
/// on success, or `None` if the package cannot currently be read/unpacked (avoiding permanent caching of transient I/O errors).
pub fn inspect_item_color_profile_opt(cooked_dir: &Path, pkg_name: &str) -> Option<ItemColorProfile> {
    let live = cooked_dir.join(pkg_name);
    let src = pristine_source_path_or_live(&live);
    let (upk, _) = unpack_upk_from_disk(&src).ok()?;
    Some(inspect_upk_color_profile(&upk, pkg_name))
}

/// Inspects a donor item package on disk (`.bak` -> vault -> live file) and returns its real `ItemColorProfile`.
pub fn inspect_item_color_profile(cooked_dir: &Path, pkg_name: &str) -> ItemColorProfile {
    inspect_item_color_profile_opt(cooked_dir, pkg_name).unwrap_or_else(|| ItemColorProfile {
        pkg_name: pkg_name.to_string(),
        primary_param: "CustomColor".into(),
        primary_label: "Primary".into(),
        secondary_channels: Vec::new(),
        supports_glow: false,
    })
}

/// Injects custom Paint Color(s) (`primary` and/or optional `secondary` channel override + `glow_scale`)
/// into a UPK buffer in-place using an already-analyzed `UpkPaintPlan`.
pub fn inject_paint_color_with_options(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    opts: &MultiTonePaintOptions,
    plan: &UpkPaintPlan,
) -> usize {
    if !opts.is_active() {
        return 0;
    }
    let glow = opts.glow_scale.clamp(0.20, 3.0);
    let force_glow = plan.b_paint_particles || plan.is_boost_or_trail_or_ge;
    let primary_rgb = opts.primary.as_ref().map(|c| c.linear_rgb);
    let sec_param_opt = opts.secondary.as_ref().map(|s| (s.param_name.as_str(), s.color.linear_rgb));

    let mut edits = 0usize;
    let mut scale_over_life_fallback: Vec<(usize, usize)> = Vec::new();
    let mut active_skin_refs: HashSet<i32> = HashSet::new();

    // First, find any existing Skin Material references so Decal painting stays strictly scoped to the skin MIC
    if plan.is_skin_pkg {
        for &m in &plan.all_group_mats {
            active_skin_refs.insert(m);
        }
        for exp in &upk.exports {
            if upk.export_class_name(exp) == "ProductAsset_Skin_TA" {
                let props = find_export_properties(upk, exp, buf);
                if let Some(sp) = props.iter().find(|p| p.name == "Skin" && p.tag_type == "ObjectProperty" && p.size == 4) {
                    let sref = read_i32_le(buf, exp.serial_offset + sp.value_offset);
                    if sref > 0 {
                        active_skin_refs.insert(sref);
                    }
                }
            }
        }
    }

    let preferred_first_mic = plan
        .preferred_painted_mats
        .iter()
        .copied()
        .find(|&obj_ref| {
            obj_ref > 0
                && upk
                    .exports
                    .get((obj_ref - 1) as usize)
                    .map_or(false, |e| upk.export_class_name(e) == "MaterialInstanceConstant")
        });

    for exp in &upk.exports {
        if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > buf.len() {
            continue;
        }
        let cls = upk.export_class_name(exp);
        let full_low = upk.full_export_path(exp.index).to_ascii_lowercase();

        // 1. Neutralize ProductAttribute_PaintSettings_TA ONLY when primary paint is applied
        //    (so secondary-only tweaks like custom Fennec headlights preserve owned painted trim!).
        if cls == "ProductAttribute_PaintSettings_TA" {
            if primary_rgb.is_some() {
                let props = find_export_properties(upk, exp, buf);
                let none_idx = upk.find_name_index("None");
                for p in props {
                    let abs = exp.serial_offset + p.value_offset;
                    if p.tag_type == "NameProperty" && p.size == 8 && abs + 8 <= buf.len() {
                        if let Some(ni) = none_idx {
                            write_i32_le(buf, abs, ni);
                            write_i32_le(buf, abs + 4, 0);
                        }
                    } else if p.tag_type == "BoolProperty"
                        && abs < buf.len()
                        && matches!(p.name.as_str(), "bPaintBody" | "bPaintParticles")
                    {
                        buf[abs] = 0;
                    }
                }
            }
            continue;
        }

        let props = find_export_properties(upk, exp, buf);

        // 2. Activate Painted* variants on ProductAsset_* when primary paint is active
        if cls.starts_with("ProductAsset_") {
            if let Some((r, g, b)) = primary_rgb {
                for p in &props {
                    if p.tag_type == "ObjectProperty" && p.size == 4 && !p.name.starts_with("Painted") {
                        let target_nm = format!("Painted{}", p.name);
                        if let Some(pp) = props.iter().find(|x| {
                            x.tag_type == "ObjectProperty"
                                && x.size == 4
                                && x.name.eq_ignore_ascii_case(&target_nm)
                        }) {
                            let painted_ref = read_i32_le(buf, exp.serial_offset + pp.value_offset);
                            if painted_ref > 0 {
                                write_i32_le(buf, exp.serial_offset + p.value_offset, painted_ref);
                                edits += 1;
                            }
                        }
                    }
                }

                if cls == "ProductAsset_Skin_TA" {
                    if let Some(painted_mic) = preferred_first_mic {
                        if let Some(skin_p) = props.iter().find(|p| p.name == "Skin" && p.tag_type == "ObjectProperty" && p.size == 4) {
                            let abs = exp.serial_offset + skin_p.value_offset;
                            let cur_ref = read_i32_le(buf, abs);
                            if cur_ref != painted_mic {
                                write_i32_le(buf, abs, painted_mic);
                                active_skin_refs.insert(painted_mic);
                                edits += 1;
                            }
                        }
                    }
                }

                if cls == "ProductAsset_Attachment_TA" {
                    if let Some(painted_mic) = preferred_first_mic {
                        for p in &props {
                            if p.name == "Attachments" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                                let arr_abs = exp.serial_offset + p.value_offset;
                                let cnt = read_i32_le(buf, arr_abs).clamp(0, 16) as usize;
                                let mut rel = 4usize;
                                for _ in 0..cnt {
                                    let slice = &buf[arr_abs..arr_abs + p.size];
                                    let (nr, ep, ok) = parse_property_stream(upk, slice, rel);
                                    if !ok && ep.is_empty() {
                                        break;
                                    }
                                    if let Some(mp) = ep.iter().find(|x| x.name == "Material" && x.tag_type == "ObjectProperty" && x.size == 4) {
                                        let m_abs = arr_abs + mp.value_offset;
                                        let cur_m = read_i32_le(buf, m_abs);
                                        if cur_m == 0 || !plan.all_group_mats.contains(&cur_m) {
                                            write_i32_le(buf, m_abs, painted_mic);
                                            edits += 1;
                                        }
                                    }
                                    rel = nr;
                                }
                            }
                        }
                    }
                }

                if cls == "ProductAsset_Body_TA" {
                    edits += patch_skin_params_trim_in_place(upk, buf, exp, &props, r, g, b);
                }
            }
            continue;
        }

        // 3. Patch ProductOverride_* color tables
        if cls.starts_with("ProductOverride_") {
            for p in &props {
                if p.name == "ParameterOverrides" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                    let arr_abs = exp.serial_offset + p.value_offset;
                    let cnt = read_i32_le(buf, arr_abs).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &buf[arr_abs..arr_abs + p.size];
                        let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
                        if !ended && elem_props.is_empty() {
                            break;
                        }
                        let key_nm = elem_props
                            .iter()
                            .find(|ep| matches!(ep.name.as_str(), "PaintParameterName" | "Key" | "ParameterName") && ep.size >= 8)
                            .map(|kn| upk.resolve_name(read_i32_le(buf, arr_abs + kn.value_offset)))
                            .unwrap_or("");
                        let allow_primary = plan.matches_target_param(key_nm)
                            && !is_protected_non_paint_param(key_nm, plan.is_skin_pkg);
                        let chosen = if let Some((snm, srgb)) = sec_param_opt {
                            if key_nm.eq_ignore_ascii_case(snm) {
                                Some(srgb)
                            } else if allow_primary {
                                primary_rgb
                            } else {
                                None
                            }
                        } else if allow_primary {
                            primary_rgb
                        } else {
                            None
                        };
                        if let Some((r, g, b)) = chosen {
                            if !is_spatial_vector_param_name(key_nm) {
                                for ep in &elem_props {
                                    if (ep.struct_name == "LinearColor" && ep.size == 16)
                                        || (ep.struct_name == "Vector" && ep.size == 12 && matches!(ep.name.as_str(), "CustomColor" | "Value"))
                                    {
                                        write_rgb_f32_with_glow(buf, arr_abs + ep.value_offset, r, g, b, glow, force_glow);
                                        edits += 1;
                                    }
                                }
                            }
                        }
                        rel = next_rel;
                    }
                }
            }
            continue;
        }

        // 4. Patch Particle Color Distributions (NEVER corrupt MaxOutput / MinOutput / MaxInput / MinInput!)
        if cls.starts_with("DistributionVector") {
            if plan.is_body_pkg || plan.is_skin_pkg {
                continue;
            }
            let param_nm = props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("");
            let is_color_module = full_low.contains("particlemodulecolor");
            let is_particle_param = cls == "DistributionVectorParticleParameter";

            if is_particle_param {
                let sec_hit = sec_param_opt.and_then(|(snm, srgb)| {
                    if param_nm.eq_ignore_ascii_case(snm) { Some(srgb) } else { None }
                });
                let chosen = sec_hit.or_else(|| {
                    if is_particle_color_param(param_nm, plan) {
                        primary_rgb
                    } else {
                        None
                    }
                });
                if let Some((r, g, b)) = chosen {
                    for p in &props {
                        if p.struct_name == "Vector" && p.size == 12 && p.name == "Constant" {
                            write_rgb_f32_with_glow(buf, exp.serial_offset + p.value_offset, r, g, b, glow, true);
                            edits += 1;
                        }
                    }
                }
            } else if is_color_module && !is_spatial_vector_param_name(param_nm) {
                if let Some((r, g, b)) = primary_rgb {
                    for p in &props {
                        if p.struct_name == "Vector"
                            && p.size == 12
                            && matches!(p.name.as_str(), "Constant" | "Min" | "Max")
                        {
                            write_rgb_f32_with_glow(buf, exp.serial_offset + p.value_offset, r, g, b, glow, true);
                            edits += 1;
                        }
                    }
                }
            }
            continue;
        }

        if cls == "ParticleModuleColorScaleOverLife" {
            if !plan.is_body_pkg && !plan.is_skin_pkg && primary_rgb.is_some() {
                for p in &props {
                    if p.name == "ColorScaleOverLife" && p.tag_type == "StructProperty" {
                        scale_over_life_fallback.push((exp.serial_offset + p.value_offset, p.size));
                    }
                }
            }
            continue;
        }

        if cls.starts_with("ParticleModuleColor") {
            if !plan.is_body_pkg && !plan.is_skin_pkg {
                if let Some((r, g, b)) = primary_rgb {
                    for p in &props {
                        if matches!(p.name.as_str(), "StartColor" | "ColorOverLife") && p.tag_type == "StructProperty" {
                            edits += patch_raw_distribution_lookup(
                                upk,
                                buf,
                                exp.serial_offset + p.value_offset,
                                p.size,
                                r,
                                g,
                                b,
                            );
                        }
                    }
                }
            }
            continue;
        }

        // 5. Patch Boost FXActor CarBoostGlowColor (honors secondary override if user picked `CarBoostGlowColor`!)
        if cls.starts_with("FXActor_Boost") || cls == "FXActor_TA" {
            if plan.is_boost_or_trail_or_ge {
                let chosen = sec_param_opt
                    .and_then(|(snm, srgb)| {
                        if snm.eq_ignore_ascii_case("CarBoostGlowColor") { Some(srgb) } else { None }
                    })
                    .or(primary_rgb);
                if let Some((r, g, b)) = chosen {
                    for p in &props {
                        if p.name == "CarBoostGlowColor" && p.size == 16 {
                            write_rgb_f32_with_glow(buf, exp.serial_offset + p.value_offset, r, g, b, glow, true);
                            edits += 1;
                        }
                    }
                }
            }
            continue;
        }

        // 6. Patch MaterialExpressionVectorParameter
        if cls == "MaterialExpressionVectorParameter" {
            let expr_param_nm = props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("");
            let sec_hit = sec_param_opt.and_then(|(snm, srgb)| {
                if expr_param_nm.eq_ignore_ascii_case(snm) { Some(srgb) } else { None }
            });
            let chosen = sec_hit.or_else(|| {
                let allow = if plan.is_body_pkg || plan.b_paint_body {
                    is_car_trim_param_name(expr_param_nm)
                } else {
                    plan.matches_target_param(expr_param_nm)
                        && !is_protected_non_paint_param(expr_param_nm, plan.is_skin_pkg)
                };
                if allow { primary_rgb } else { None }
            });
            if let Some((r, g, b)) = chosen {
                if let Some(dv) = props.iter().find(|p| p.name == "DefaultValue" && p.size == 16) {
                    write_rgb_f32_with_glow(buf, exp.serial_offset + dv.value_offset, r, g, b, glow, force_glow);
                    edits += 1;
                }
            }
            continue;
        }

        // 7. Patch MaterialInstanceConstant VectorParameterValues strictly by PaintSettings + optional secondary override
        if cls == "MaterialInstanceConstant" {
            if plan.is_skin_pkg && !active_skin_refs.is_empty() && !active_skin_refs.contains(&(exp.index as i32)) {
                continue;
            }
            for p in &props {
                if p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                    let arr_abs = exp.serial_offset + p.value_offset;
                    let cnt = read_i32_le(buf, arr_abs).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    for _ in 0..cnt {
                        let slice = &buf[arr_abs..arr_abs + p.size];
                        let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
                        if !ended && elem_props.is_empty() {
                            break;
                        }
                        let pname = elem_props
                            .iter()
                            .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                            .map(|pn| upk.resolve_name(read_i32_le(buf, arr_abs + pn.value_offset)))
                            .unwrap_or("");
                        let sec_hit = sec_param_opt.and_then(|(snm, srgb)| {
                            if pname.eq_ignore_ascii_case(snm) { Some(srgb) } else { None }
                        });
                        let chosen = sec_hit.or_else(|| {
                            let allow = if plan.is_body_pkg || plan.b_paint_body {
                                is_car_trim_param_name(pname)
                            } else {
                                plan.matches_target_param(pname)
                                    && !is_protected_non_paint_param(pname, plan.is_skin_pkg)
                            };
                            if allow { primary_rgb } else { None }
                        });
                        if let Some((r, g, b)) = chosen {
                            if let Some(pv) = elem_props.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 16) {
                                write_rgb_f32_with_glow(
                                    buf,
                                    arr_abs + pv.value_offset,
                                    r,
                                    g,
                                    b,
                                    glow,
                                    force_glow,
                                );
                                edits += 1;
                            }
                        }
                        rel = next_rel;
                    }
                }
            }
            continue;
        }
    }

    // 8. Safe fallback for uncommon older items whose MIC color parameters aren't named CustomColor/PaintColor
    if edits == 0 && !plan.is_body_pkg && plan.preferred_painted_mats.is_empty() {
        if let Some((r, g, b)) = primary_rgb {
            for exp in &upk.exports {
                if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > buf.len() {
                    continue;
                }
                let cls = upk.export_class_name(exp);
                if cls != "MaterialInstanceConstant" && cls != "MaterialExpressionVectorParameter" {
                    continue;
                }
                if plan.is_skin_pkg && !active_skin_refs.is_empty() && !active_skin_refs.contains(&(exp.index as i32)) {
                    continue;
                }
                let props = find_export_properties(upk, exp, buf);
                if cls == "MaterialExpressionVectorParameter" {
                    let pnm = props
                        .iter()
                        .find(|p| p.name == "ParameterName" && p.size >= 8)
                        .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                        .unwrap_or("");
                    let low = pnm.to_ascii_lowercase();
                    if (low.contains("color") || low.contains("tint") || low.contains("paint") || low.contains("emissive"))
                        && !is_protected_non_paint_param(pnm, plan.is_skin_pkg)
                    {
                        if let Some(dv) = props.iter().find(|p| p.name == "DefaultValue" && p.size == 16) {
                            write_rgb_f32_with_glow(buf, exp.serial_offset + dv.value_offset, r, g, b, glow, force_glow);
                            edits += 1;
                        }
                    }
                } else {
                    for p in &props {
                        if p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4 {
                            let arr_abs = exp.serial_offset + p.value_offset;
                            let cnt = read_i32_le(buf, arr_abs).clamp(0, 64) as usize;
                            let mut rel = 4usize;
                            for _ in 0..cnt {
                                let slice = &buf[arr_abs..arr_abs + p.size];
                                let (next_rel, elem_props, ended) = parse_property_stream(upk, slice, rel);
                                if !ended && elem_props.is_empty() {
                                    break;
                                }
                                let pname = elem_props
                                    .iter()
                                    .find(|ep| ep.name == "ParameterName" && ep.size >= 8)
                                    .map(|pn| upk.resolve_name(read_i32_le(buf, arr_abs + pn.value_offset)))
                                    .unwrap_or("");
                                let low = pname.to_ascii_lowercase();
                                if (low.contains("color") || low.contains("tint") || low.contains("paint") || low.contains("emissive"))
                                    && !is_protected_non_paint_param(pname, plan.is_skin_pkg)
                                {
                                    if let Some(pv) = elem_props.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 16) {
                                        write_rgb_f32_with_glow(buf, arr_abs + pv.value_offset, r, g, b, glow, force_glow);
                                        edits += 1;
                                    }
                                }
                                rel = next_rel;
                            }
                        }
                    }
                }
            }
        }
    }

    // 9. ParticleModuleColorScaleOverLife fallback ONLY when no primary shader/particle color existed
    if edits == 0 && !plan.is_body_pkg && !plan.is_skin_pkg {
        if let Some((r, g, b)) = primary_rgb {
            for (abs, sz) in scale_over_life_fallback {
                edits += patch_raw_distribution_lookup(upk, buf, abs, sz, r, g, b);
            }
        }
    }

    edits
}

/// Injects single custom Paint Color into UPK in-place using an already-analyzed `UpkPaintPlan`.
pub fn inject_paint_color_into_upk_with_plan(
    upk: &UnpackedUpk,
    buf: &mut [u8],
    color: &PaintColorSpec,
    plan: &UpkPaintPlan,
) -> usize {
    let opts = MultiTonePaintOptions {
        primary: Some(color.clone()),
        secondary: None,
        glow_scale: 1.0,
    };
    inject_paint_color_with_options(upk, buf, &opts, plan)
}

/// Convenience wrapper that analyzes `UpkPaintPlan` and applies in-place paint color edits.
pub fn inject_paint_color_into_upk(upk: &UnpackedUpk, buf: &mut [u8], color: &PaintColorSpec) -> usize {
    let plan = UpkPaintPlan::analyze(upk, buf, color);
    inject_paint_color_into_upk_with_plan(upk, buf, color, &plan)
}

/// Performs resized export replacements needed for authentic Rocket League painting:
/// 1. **Car Bodies**: inserts `TrimColor` into `ProductAsset_Body_TA.SkinParameters.VectorParameters` AND
///    every Trim/Chassis MIC listed in `MaterialGroups` (fixes Octane, Fennec, Dominus `MuscleCar_Chassis_MIC`, etc.).
/// 2. **Painted MICs Missing Paint Parameter** (e.g. Halo `Hat_Halo_MAT_INST`): inserts `primary_param`
///    (e.g. `CustomColor`) with calibrated HDR RGB into `VectorParameterValues`.
/// 3. **Unpainted -> Painted Wheel/Trim MIC Shader Promotion**: clones the painted `MaterialGroups` MIC
///    (including its compiled `StaticPermutationResource` switches like `UseCustomColor=1` or metallic shaders
///    like `MIC_Wheel_Dragon_painted_Metallic` / `MIC_Vehicle_Trim_Metallic_MuscleCar`) onto unpainted sibling MICs
///    sharing the exact same `Parent` material.
fn ensure_paint_name_idx(upk: &UnpackedUpk, added_names: &mut Vec<String>, nm: &str) -> i32 {
    if let Some(id) = upk.find_name_index(nm) {
        id
    } else if let Some(pos) = added_names.iter().position(|n| n.eq_ignore_ascii_case(nm)) {
        (upk.names.len() + pos) as i32
    } else {
        added_names.push(nm.to_string());
        (upk.names.len() + added_names.len() - 1) as i32
    }
}

fn push_paint_fn(out: &mut Vec<u8>, idx: i32) {
    out.extend_from_slice(&idx.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
}

fn push_paint_tag(out: &mut Vec<u8>, prop_nm: i32, type_nm: i32, sz: i32) {
    push_paint_fn(out, prop_nm);
    push_paint_fn(out, type_nm);
    out.extend_from_slice(&sz.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
}

fn push_paint_linear(out: &mut Vec<u8>, lin_r: f32, lin_g: f32, lin_b: f32) {
    out.extend_from_slice(&lin_r.to_le_bytes());
    out.extend_from_slice(&lin_g.to_le_bytes());
    out.extend_from_slice(&lin_b.to_le_bytes());
    out.extend_from_slice(&1.0f32.to_le_bytes());
}

fn insert_vpv_param_into_mic(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    rep_map: &mut HashMap<usize, Vec<u8>>,
    added_names: &mut Vec<String>,
    exp_idx: usize,
    param_name: &str,
    lr: f32,
    lg: f32,
    lb: f32,
) -> bool {
    let exp = &upk.exports[exp_idx];
    if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > mod_bytes.len() {
        return false;
    }
    let orig_ser_owned: Vec<u8> = rep_map
        .get(&exp_idx)
        .cloned()
        .unwrap_or_else(|| mod_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size].to_vec());
    let orig_ser = orig_ser_owned.as_slice();

    let mut props_end = 0usize;
    let mut props = Vec::new();
    let limit = orig_ser.len().min(32);
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (end_off, parsed, ok) = parse_property_stream_with_extra(upk, added_names, orig_ser, st);
        if ok && !parsed.is_empty() {
            props_end = end_off;
            props = parsed;
            break;
        }
    }

    let param_i = ensure_paint_name_idx(upk, added_names, param_name);
    let none_i = ensure_paint_name_idx(upk, added_names, "None");
    let name_t = ensure_paint_name_idx(upk, added_names, "NameProperty");
    let struct_t = ensure_paint_name_idx(upk, added_names, "StructProperty");
    let arr_t = ensure_paint_name_idx(upk, added_names, "ArrayProperty");
    let lin_s = ensure_paint_name_idx(upk, added_names, "LinearColor");
    let pname_p = ensure_paint_name_idx(upk, added_names, "ParameterName");
    let pval_p = ensure_paint_name_idx(upk, added_names, "ParameterValue");
    let guid_p = ensure_paint_name_idx(upk, added_names, "ExpressionGUID");
    let guid_s = ensure_paint_name_idx(upk, added_names, "Guid");
    let vpv_p = ensure_paint_name_idx(upk, added_names, "VectorParameterValues");

    let mut elem = Vec::with_capacity(136);
    push_paint_tag(&mut elem, pname_p, name_t, 8);
    push_paint_fn(&mut elem, param_i);
    push_paint_tag(&mut elem, pval_p, struct_t, 16);
    push_paint_fn(&mut elem, lin_s);
    push_paint_linear(&mut elem, lr, lg, lb);
    push_paint_tag(&mut elem, guid_p, struct_t, 16);
    push_paint_fn(&mut elem, guid_s);
    elem.extend_from_slice(&[0u8; 16]);
    push_paint_fn(&mut elem, none_i);

    if let Some(vpv) = props
        .iter()
        .find(|p| p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4)
    {
        let vrel = vpv.value_offset;
        if vrel >= 8 && read_i32_le(orig_ser, vrel - 8) == vpv.size as i32 {
            let cnt = read_i32_le(orig_ser, vrel).clamp(0, 64) as usize;
            let mut rel = 4usize;
            let mut has_param = false;
            for _ in 0..cnt {
                let (nr, ep, ok) = parse_property_stream_with_extra(upk, added_names, &orig_ser[vrel..vrel + vpv.size], rel);
                if !ok && ep.is_empty() {
                    break;
                }
                if ep.iter().any(|x| {
                    x.name == "ParameterName"
                        && x.size >= 8
                        && resolve_name_with_extra(upk, added_names, read_i32_le(orig_ser, vrel + x.value_offset))
                            .eq_ignore_ascii_case(param_name)
                }) {
                    has_param = true;
                }
                rel = nr;
            }
            if !has_param {
                let mut new_ser = orig_ser.to_vec();
                write_i32_le(&mut new_ser, vrel, (cnt + 1) as i32);
                write_i32_le(&mut new_ser, vrel - 8, (vpv.size + elem.len()) as i32);
                new_ser.splice((vrel + 4)..(vrel + 4), elem);
                rep_map.insert(exp_idx, new_ser);
                return true;
            }
        }
    } else if props_end >= 8
        && resolve_name_with_extra(upk, added_names, read_i32_le(orig_ser, props_end - 8))
            .eq_ignore_ascii_case("None")
    {
        let mut arr_prop = Vec::with_capacity(28 + elem.len());
        push_paint_tag(&mut arr_prop, vpv_p, arr_t, (4 + elem.len()) as i32);
        arr_prop.extend_from_slice(&1i32.to_le_bytes());
        arr_prop.extend_from_slice(&elem);
        let mut new_ser = orig_ser.to_vec();
        new_ser.splice((props_end - 8)..(props_end - 8), arr_prop);
        rep_map.insert(exp_idx, new_ser);
        return true;
    }
    false
}

pub fn build_paint_resized_replacements(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    color: &PaintColorSpec,
    plan: &UpkPaintPlan,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>, usize) {
    build_paint_resized_replacements_with_glow(upk, mod_bytes, color, plan, 1.0)
}

pub fn build_paint_resized_replacements_with_glow(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    color: &PaintColorSpec,
    plan: &UpkPaintPlan,
    glow_scale: f32,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>, usize) {
    let opts = MultiTonePaintOptions {
        primary: Some(color.clone()),
        secondary: None,
        glow_scale,
    };
    build_paint_resized_replacements_with_options(upk, mod_bytes, &opts, plan)
}

fn find_mic_props_start_offset(upk: &UnpackedUpk, added_names: &[String], ser: &[u8]) -> usize {
    let limit = ser.len().min(32);
    for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
        let (_, parsed, ok) = parse_property_stream_with_extra(upk, added_names, ser, st);
        if ok && !parsed.is_empty() {
            return st;
        }
    }
    0
}

pub fn build_paint_resized_replacements_with_options(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    opts: &MultiTonePaintOptions,
    plan: &UpkPaintPlan,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>, usize) {
    let glow_scale = opts.glow_scale;
    let mut added_names: Vec<String> = Vec::new();
    let mut rep_map: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut edits = 0usize;

    // 1. Car Bodies: insert TrimColor into ProductAsset_Body_TA.SkinParameters.VectorParameters
    //    AND into every MIC in MaterialGroups (including Dominus MuscleCar_Chassis_MIC!) + any *trim* MIC
    if let Some(ref color) = opts.primary {
        let (r, g, b) = color.linear_rgb;
        if plan.is_body_pkg || plan.b_paint_body {
        for (exp_idx, exp) in upk.exports.iter().enumerate() {
            if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > mod_bytes.len() {
                continue;
            }
            let cls = upk.export_class_name(exp);
            let full_low = upk.full_export_path(exp.index).to_ascii_lowercase();
            let orig_ser = &mod_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];

            if cls == "ProductAsset_Body_TA" {
                let props = find_export_properties(upk, exp, mod_bytes);
                if let Some(sp) = props
                    .iter()
                    .find(|p| p.name == "SkinParameters" && p.tag_type == "StructProperty" && p.size >= 8)
                {
                    let sp_abs = sp.value_offset;
                    if sp_abs >= 16 && read_i32_le(orig_ser, sp_abs - 16) == sp.size as i32 {
                        let (_, sp_subs, _) = parse_property_stream(upk, &orig_ser[sp_abs..sp_abs + sp.size], 0);
                        if let Some(vp) = sp_subs
                            .iter()
                            .find(|s| s.name == "VectorParameters" && s.tag_type == "ArrayProperty" && s.size >= 4)
                        {
                            let vp_rel = sp_abs + vp.value_offset;
                            if vp_rel >= 8 && read_i32_le(orig_ser, vp_rel - 8) == vp.size as i32 {
                                let cnt = read_i32_le(orig_ser, vp_rel).clamp(0, 32) as usize;
                                let mut rel = 4usize;
                                let mut has_trim = false;
                                for _ in 0..cnt {
                                    let (nr, ep, ok) =
                                        parse_property_stream(upk, &orig_ser[vp_rel..vp_rel + vp.size], rel);
                                    if !ok && ep.is_empty() {
                                        break;
                                    }
                                    if ep.iter().any(|x| {
                                        x.name == "Name"
                                            && x.size >= 8
                                            && is_car_trim_param_name(upk.resolve_name(read_i32_le(
                                                orig_ser,
                                                vp_rel + x.value_offset,
                                            )))
                                    }) {
                                        has_trim = true;
                                    }
                                    rel = nr;
                                }
                                if !has_trim {
                                    let trim_i = ensure_paint_name_idx(upk, &mut added_names, "TrimColor");
                                    let none_i = ensure_paint_name_idx(upk, &mut added_names, "None");
                                    let name_p = ensure_paint_name_idx(upk, &mut added_names, "Name");
                                    let name_t = ensure_paint_name_idx(upk, &mut added_names, "NameProperty");
                                    let val_p = ensure_paint_name_idx(upk, &mut added_names, "Value");
                                    let struct_t = ensure_paint_name_idx(upk, &mut added_names, "StructProperty");
                                    let lin_s = ensure_paint_name_idx(upk, &mut added_names, "LinearColor");
                                    let mut elem = Vec::with_capacity(88);
                                    push_paint_tag(&mut elem, name_p, name_t, 8);
                                    push_paint_fn(&mut elem, trim_i);
                                    push_paint_tag(&mut elem, val_p, struct_t, 16);
                                    push_paint_fn(&mut elem, lin_s);
                                    push_paint_linear(&mut elem, r, g, b);
                                    push_paint_fn(&mut elem, none_i);

                                    let mut new_ser = orig_ser.to_vec();
                                    write_i32_le(&mut new_ser, vp_rel, (cnt + 1) as i32);
                                    write_i32_le(&mut new_ser, vp_rel - 8, (vp.size + elem.len()) as i32);
                                    write_i32_le(&mut new_ser, sp_abs - 16, (sp.size + elem.len()) as i32);
                                    new_ser.splice((vp_rel + 4)..(vp_rel + 4), elem);
                                    rep_map.insert(exp_idx, new_ser);
                                    edits += 1;
                                }
                            }
                        }
                    }
                }
            } else if cls == "MaterialInstanceConstant"
                && (plan.all_group_mats.contains(&(exp.index as i32)) || full_low.contains("trim"))
            {
                if insert_vpv_param_into_mic(
                    upk,
                    mod_bytes,
                    &mut rep_map,
                    &mut added_names,
                    exp_idx,
                    "TrimColor",
                    r,
                    g,
                    b,
                ) {
                    edits += 1;
                }
            }
        }
    }

    // 2. Non-Body Painted MICs missing primary_param (e.g. Halo `Hat_Halo_MAT_INST` lacking `CustomColor`)
        if !plan.is_body_pkg && !plan.b_paint_body {
            let (mut cr, mut cg, mut cb) = plan.calibrated_linear_for_param(&plan.primary_param, color);
            let g_clamped = glow_scale.clamp(0.20, 3.0);
            if cr.max(cg).max(cb) > 0.06 {
                let is_emissive = plan.b_paint_particles
                    || plan.is_boost_or_trail_or_ge
                    || plan.expr_default_max.get(&plan.primary_param.to_ascii_lowercase()).copied().unwrap_or(0.0) > 1.15;
                if is_emissive {
                    cr = (cr * g_clamped).min(10.0);
                    cg = (cg * g_clamped).min(10.0);
                    cb = (cb * g_clamped).min(10.0);
                }
            }
            for &obj_ref in &plan.preferred_painted_mats {
                if obj_ref <= 0 {
                    continue;
                }
                let exp_idx = (obj_ref - 1) as usize;
                if let Some(exp) = upk.exports.get(exp_idx) {
                    if upk.export_class_name(exp) == "MaterialInstanceConstant" {
                        if insert_vpv_param_into_mic(
                            upk,
                            mod_bytes,
                            &mut rep_map,
                            &mut added_names,
                            exp_idx,
                            &plan.primary_param,
                            cr,
                            cg,
                            cb,
                        ) {
                            edits += 1;
                        }
                    }
                }
            }
        }
    }

    // 2b. Secondary paint channel: insert missing vector parameter into target/preferred MICs
    if let Some(ref sec) = opts.secondary {
        let (mut sr, mut sg, mut sb) = plan.calibrated_linear_for_param(&sec.param_name, &sec.color);
        let g_clamped = glow_scale.clamp(0.20, 3.0);
        if sr.max(sg).max(sb) > 0.06 {
            let is_emissive = plan.expr_default_max.get(&sec.param_name.to_ascii_lowercase()).copied().unwrap_or(0.0) > 1.15;
            if is_emissive {
                sr = (sr * g_clamped).min(10.0);
                sg = (sg * g_clamped).min(10.0);
                sb = (sb * g_clamped).min(10.0);
            }
        }
        let target_mats: Vec<i32> = if !plan.preferred_painted_mats.is_empty() {
            plan.preferred_painted_mats.iter().copied().collect()
        } else {
            plan.all_group_mats.iter().copied().collect()
        };
        for obj_ref in target_mats {
            if obj_ref <= 0 {
                continue;
            }
            let exp_idx = (obj_ref - 1) as usize;
            if let Some(exp) = upk.exports.get(exp_idx) {
                if upk.export_class_name(exp) == "MaterialInstanceConstant" {
                    if insert_vpv_param_into_mic(
                        upk,
                        mod_bytes,
                        &mut rep_map,
                        &mut added_names,
                        exp_idx,
                        &sec.param_name,
                        sr,
                        sg,
                        sb,
                    ) {
                        edits += 1;
                    }
                }
            }
        }
    }

    // 3. Painted MIC Shader Promotion:
    //    (a) For Wheels / Attachments: clone preferred painted MIC (e.g. `Wheel_Dieci_MIC_PAINTED` or
    //        `MIC_Wheel_Tunica_PAINTED` or `MIC_Wheel_Dragon_painted_Metallic`) onto unpainted sibling MICs
    //        with the EXACT same Parent material so compiled `UseCustomColor=1` / metallic shaders activate!
    //    (b) For Metallic paints on Car Bodies (e.g. Dominus Gold/Platinum): clone the metallic trim MIC
    //        (`MIC_Vehicle_Trim_Metallic_*`) onto the standard trim MIC (`MIC_Vehicle_Trim_*`).
    if let Some(ref color) = opts.primary {
    if !plan.is_skin_pkg {
        let mut promote_pairs: Vec<(usize, usize)> = Vec::new(); // (src_painted_exp_idx, dst_unpainted_exp_idx)

        if plan.is_body_pkg && color.is_metallic() && plan.material_groups.len() >= 2 {
            // Match metallic trim MIC in preferred_painted_mats against standard trim MIC in material_groups[0]
            for &src_ref in &plan.preferred_painted_mats {
                if src_ref <= 0 {
                    continue;
                }
                let src_idx = (src_ref - 1) as usize;
                let src_path = upk.full_export_path(src_ref as usize).to_ascii_lowercase();
                if !src_path.contains("metallic") {
                    continue;
                }
                if let Some(src_exp) = upk.exports.get(src_idx) {
                    if upk.export_class_name(src_exp) != "MaterialInstanceConstant" {
                        continue;
                    }
                    for &dst_ref in &plan.material_groups[0] {
                        if dst_ref <= 0 || dst_ref == src_ref {
                            continue;
                        }
                        let dst_idx = (dst_ref - 1) as usize;
                        let dst_path = upk.full_export_path(dst_ref as usize).to_ascii_lowercase();
                        if dst_path.contains("trim") && !dst_path.contains("metallic") {
                            if let Some(dst_exp) = upk.exports.get(dst_idx) {
                                if upk.export_class_name(dst_exp) == "MaterialInstanceConstant" {
                                    promote_pairs.push((src_idx, dst_idx));
                                }
                            }
                        }
                    }
                }
            }
        } else if !plan.is_body_pkg {
            for &src_ref in &plan.preferred_painted_mats {
                if src_ref <= 0 {
                    continue;
                }
                let src_idx = (src_ref - 1) as usize;
                let Some(src_exp) = upk.exports.get(src_idx) else {
                    continue;
                };
                if upk.export_class_name(src_exp) != "MaterialInstanceConstant" {
                    continue;
                }
                let src_parent = read_mic_parent_ref(upk, src_exp, mod_bytes);
                if src_parent == 0 {
                    continue;
                }
                let src_path = upk.full_export_path(src_ref as usize).to_ascii_lowercase();

                // Case 1: Metallic paint picked group[1] (e.g. `MIC_Wheel_Dragon_painted_Metallic`) -> promote group[0]
                if color.is_metallic() && src_path.contains("metallic") && plan.material_groups.len() >= 2 {
                    for &dst_ref in &plan.material_groups[0] {
                        if dst_ref > 0 && dst_ref != src_ref {
                            let dst_idx = (dst_ref - 1) as usize;
                            if let Some(dst_exp) = upk.exports.get(dst_idx) {
                                if upk.export_class_name(dst_exp) == "MaterialInstanceConstant"
                                    && read_mic_parent_ref(upk, dst_exp, mod_bytes) == src_parent
                                {
                                    promote_pairs.push((src_idx, dst_idx));
                                }
                            }
                        }
                    }
                }

                // Case 2: Unpainted sibling MIC not in `all_group_mats` sharing the exact same Parent
                //         (e.g. `Wheel_Dieci_MIC_PAINTED` -> `Wheel_Dieci_MIC`, `MIC_Wheel_Tunica_PAINTED` -> `MIC_Wheel_Tunica_STANDARD`)
                for (dst_idx, dst_exp) in upk.exports.iter().enumerate() {
                    let dst_ref = dst_exp.index as i32;
                    if dst_ref == src_ref || plan.all_group_mats.contains(&dst_ref) {
                        continue;
                    }
                    if upk.export_class_name(dst_exp) != "MaterialInstanceConstant" {
                        continue;
                    }
                    let dst_path = upk.full_export_path(dst_exp.index).to_ascii_lowercase();
                    if ["tire", "flame", "lens", "flare", "smoke", "boost", "glass", "windshield", "chassis"]
                        .iter()
                        .any(|skip| dst_path.contains(skip))
                    {
                        continue;
                    }
                    if read_mic_parent_ref(upk, dst_exp, mod_bytes) == src_parent {
                        promote_pairs.push((src_idx, dst_idx));
                    }
                }
            }
        }

        for (src_idx, dst_idx) in promote_pairs {
            let src_bytes = if let Some(v) = rep_map.get(&src_idx) {
                v.clone()
            } else {
                let sexp = &upk.exports[src_idx];
                if sexp.serial_offset + sexp.serial_size <= mod_bytes.len() {
                    mod_bytes[sexp.serial_offset..sexp.serial_offset + sexp.serial_size].to_vec()
                } else {
                    continue;
                }
            };
            let dexp = &upk.exports[dst_idx];
            let dst_orig = rep_map
                .get(&dst_idx)
                .cloned()
                .unwrap_or_else(|| {
                    if dexp.serial_offset + dexp.serial_size <= mod_bytes.len() {
                        mod_bytes[dexp.serial_offset..dexp.serial_offset + dexp.serial_size].to_vec()
                    } else {
                        Vec::new()
                    }
                });
            let src_ps = find_mic_props_start_offset(upk, &added_names, &src_bytes);
            let dst_ps = find_mic_props_start_offset(upk, &added_names, &dst_orig);
            let mut merged = Vec::with_capacity(dst_ps + src_bytes.len().saturating_sub(src_ps));
            if dst_ps <= dst_orig.len() && src_ps <= src_bytes.len() {
                merged.extend_from_slice(&dst_orig[..dst_ps]);
                merged.extend_from_slice(&src_bytes[src_ps..]);
            } else {
                merged = src_bytes;
            }
            rep_map.insert(dst_idx, merged);
            if let Some(ref sec) = opts.secondary {
                let (sr, sg, sb) = plan.calibrated_linear_for_param(&sec.param_name, &sec.color);
                let _ = insert_vpv_param_into_mic(
                    upk,
                    mod_bytes,
                    &mut rep_map,
                    &mut added_names,
                    dst_idx,
                    &sec.param_name,
                    sr,
                    sg,
                    sb,
                );
            }
            edits += 1;
        }
    }
    }

    if rep_map.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    let mut reps: Vec<(usize, Vec<u8>)> = rep_map.into_iter().collect();
    reps.sort_by_key(|(i, _)| *i);
    (reps, added_names, edits)
}

/// Backwards-compatible wrapper for Car Body trim insertion & painted MIC replacements.
pub fn build_body_trim_resized_replacements(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    color: &PaintColorSpec,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>, usize) {
    let plan = UpkPaintPlan::analyze(upk, mod_bytes, color);
    build_paint_resized_replacements(upk, mod_bytes, color, &plan)
}

#[cfg(test)]
mod live_name_sync_tests {
    use super::*;

    fn mk_item(id: i64, slot: &str, product: &str, pkg: &str, path: &str) -> CatalogItem {
        CatalogItem {
            id,
            product: product.into(),
            slot: slot.into(),
            asset_package: pkg.into(),
            asset_path: path.into(),
            quality: "Limited".into(),
        }
    }

    #[test]
    fn sanitize_and_apply_live_product_names_handles_bodies_decals_and_placeholders() {
        assert_eq!(sanitize_live_product_label("-sfx birthdayball-"), None);
        assert_eq!(sanitize_live_product_label("None"), None);
        assert_eq!(sanitize_live_product_label("Line1\nLine2"), None);
        assert_eq!(
            sanitize_live_product_label("Bone Shaker{TM}"),
            Some("Bone Shaker".into())
        );
        assert_eq!(
            sanitize_live_product_label("Jurassic Jeep® Wrangler"),
            Some("Jurassic Jeep Wrangler".into())
        );
        assert_eq!(
            sanitize_live_product_label("Jynxzi\u{2019}s  OG Chair"),
            Some("Jynxzi's OG Chair".into())
        );

        let mut items = vec![
            mk_item(12968, "Rocket Boost", "The Boost", "boost_alphadevreward_SF.upk", "boost_alphadevreward.boost_alphadevreward"),
            mk_item(90013, "Body", "Sandtote", "p1de5a14868664de6550d_SF.upk", "body_sandtote.body_sandtote"),
            mk_item(90050, "Decal", "Sandtote: Routine Barley 01", "pfcee27d80de07ae30151_SF.upk", "skin_sandtoteroutinebarley01.skin_sandtoteroutinebarley01"),
            mk_item(90017, "Decal", "Sunset Effigy LTE 01 (Universal)", "p3221a92cf85aa6429117_SF.upk", "skin_unisunseteffigylte01.skin_unisunseteffigylte01"),
            mk_item(8871, "Decal", "Flutterby: Multichrome", "skin_flutterby_SF.upk", "skin_flutterby.skin_flutterby"),
            mk_item(9223, "Player Anthem", "Hemi Birthday", "anthem_sfx_birthdayball_SF.upk", "anthem_sfx_birthdayball.anthem_sfx_birthdayball"),
            mk_item(90218, "Body", "Audi R8", "pf737edeb48d91e8978d5_SF.upk", "body_runwaybook.body_runwaybook"),
        ];

        let mut live = HashMap::new();
        live.insert("boost_alphadevreward".into(), "Dev Boost".into());
        live.insert("body_sandtote".into(), "Mercedes-AMG G 63 'G-Wagon'".into());
        live.insert("skin_sandtoteroutinebarley01".into(), "Monkey D. Luffy".into());
        live.insert("skin_unisunseteffigylte01".into(), "Five Nights".into());
        live.insert("skin_flutterby".into(), "Flutterby: Multichrome".into());
        live.insert("anthem_sfx_birthdayball".into(), "-sfx birthdayball-".into());

        let changed = apply_live_product_names(&mut items, &live);
        assert_eq!(changed, 4);
        assert_eq!(items[0].product, "Dev Boost");
        assert_eq!(items[1].product, "Mercedes-AMG G 63 'G-Wagon'");
        assert_eq!(items[2].product, "Mercedes-AMG G 63 'G-Wagon': Monkey D. Luffy");
        assert_eq!(items[3].product, "Five Nights");
        assert_eq!(items[4].product, "Flutterby: Multichrome");
        assert_eq!(items[5].product, "Hemi Birthday");
        assert_eq!(items[6].product, "Audi R8");
    }
}
