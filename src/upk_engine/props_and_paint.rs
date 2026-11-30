//! `CatalogItem`, `PaintColorSpec`, UE3 property scanner & binary paint color injector.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::package::*;
#[allow(unused_imports)]
use super::backup::*;
#[allow(unused_imports)]
use super::swap::*;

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

    // Filter to packages present on disk if cooked_dir exists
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
                    }
                }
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
        let (r8, g8, b8) = if h.len() == 6 {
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
        if h.len() == 6 {
            [
                u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
                u8::from_str_radix(&h[2..4], 16).unwrap_or(255),
                u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
            ]
        } else {
            [255, 255, 255]
        }
    }
}

pub fn official_paints() -> Vec<PaintColorSpec> {
    vec![
        PaintColorSpec { name: "Titanium White".into(), hex_srgb: "#F5F5F7".into(), linear_rgb: (0.880, 0.880, 0.885), is_custom: false },
        PaintColorSpec { name: "Black".into(),          hex_srgb: "#1C1C1F".into(), linear_rgb: (0.012, 0.012, 0.013), is_custom: false },
        PaintColorSpec { name: "Gold".into(),           hex_srgb: "#E5B842".into(), linear_rgb: (0.760, 0.460, 0.055), is_custom: false },
        PaintColorSpec { name: "Rose Gold".into(),      hex_srgb: "#E09F87".into(), linear_rgb: (0.740, 0.340, 0.240), is_custom: false },
        PaintColorSpec { name: "White Gold".into(),     hex_srgb: "#EDE6D6".into(), linear_rgb: (0.840, 0.780, 0.660), is_custom: false },
        PaintColorSpec { name: "Onyx".into(),           hex_srgb: "#121316".into(), linear_rgb: (0.006, 0.006, 0.008), is_custom: false },
        PaintColorSpec { name: "Platinum".into(),       hex_srgb: "#D8DEE6".into(), linear_rgb: (0.690, 0.730, 0.790), is_custom: false },
        PaintColorSpec { name: "Crimson".into(),        hex_srgb: "#E02424".into(), linear_rgb: (0.680, 0.018, 0.018), is_custom: false },
        PaintColorSpec { name: "Sky Blue".into(),       hex_srgb: "#29B6F6".into(), linear_rgb: (0.035, 0.450, 0.880), is_custom: false },
        PaintColorSpec { name: "Cobalt".into(),         hex_srgb: "#2558E8".into(), linear_rgb: (0.025, 0.100, 0.720), is_custom: false },
        PaintColorSpec { name: "Purple".into(),         hex_srgb: "#8E24AA".into(), linear_rgb: (0.260, 0.022, 0.580), is_custom: false },
        PaintColorSpec { name: "Pink".into(),           hex_srgb: "#F472B6".into(), linear_rgb: (0.850, 0.160, 0.380), is_custom: false },
        PaintColorSpec { name: "Forest Green".into(),   hex_srgb: "#1B8A3D".into(), linear_rgb: (0.018, 0.300, 0.035), is_custom: false },
        PaintColorSpec { name: "Lime".into(),           hex_srgb: "#84E119".into(), linear_rgb: (0.240, 0.820, 0.015), is_custom: false },
        PaintColorSpec { name: "Saffron".into(),        hex_srgb: "#FACC15".into(), linear_rgb: (0.880, 0.620, 0.015), is_custom: false },
        PaintColorSpec { name: "Orange".into(),         hex_srgb: "#F97316".into(), linear_rgb: (0.880, 0.200, 0.008), is_custom: false },
        PaintColorSpec { name: "Burnt Sienna".into(),   hex_srgb: "#7C3A16".into(), linear_rgb: (0.180, 0.032, 0.006), is_custom: false },
        PaintColorSpec { name: "Grey".into(),           hex_srgb: "#7A7F87".into(), linear_rgb: (0.190, 0.195, 0.205), is_custom: false },
    ]
}

// ── UObject Serialized Property Scanner & Binary Color Injector ──────────────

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
/// offsets, speeds, scalar brightness multipliers, or scaling — NEVER an RGB color channel.
pub fn is_spatial_vector_param_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    [
        "uv", "tiling", "position", "offset", "scale", "rotation", "speed", "direction",
        "parallax", "bounds", "size", "coord", "width", "height", "radius", "velocity",
        "accel", "gravity", "pivot", "normal", "panning", "distort", "brightness",
        "intensity", "opacity", "alpha",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

/// Writes 3 linear RGB `f32` channels at `abs`, scaling by any pre-existing HDR multiplier `(1.0..=6.0)`
/// when the target color is non-black so bright neon glows retain their intensity.
pub fn write_rgb_f32_preserving_hdr(buf: &mut [u8], abs: usize, r: f32, g: f32, b: f32) {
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
    let target_max = r.max(g).max(b);
    let hdr = if orig_max > 1.15 && target_max > 0.05 {
        orig_max.min(6.0)
    } else {
        1.0
    };
    write_f32_le(buf, abs, r * hdr);
    write_f32_le(buf, abs + 4, g * hdr);
    write_f32_le(buf, abs + 8, b * hdr);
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

/// Injects `PaintColorSpec` linear RGB values into a decrypted `UnpackedUpk`'s byte buffer
/// across shaders, `MaterialInstanceConstant`, `FXActor` boosts, and `ParticleModuleColor` distributions.
pub(super) fn is_car_trim_param_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("trimcolor") || n.contains("paintcolor") || n == "tintcolor" || n == "paint"
}

pub(super) fn patch_skin_params_trim_in_place(upk: &UnpackedUpk, buf: &mut [u8], exp: &ExportEntry, props: &[ParsedProperty], r: f32, g: f32, b: f32) -> usize {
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

/// Injects custom Paint Color (`Color` / `CustomColor` / `Tint` / `TrimColor`) into shader parameters inside UPK.
pub fn inject_paint_color_into_upk(upk: &UnpackedUpk, buf: &mut [u8], color: &PaintColorSpec) -> usize {
    let (r, g, b) = color.linear_rgb;
    let is_body_pkg = upk.exports.iter().any(|e| upk.export_class_name(e) == "ProductAsset_Body_TA");
    let mut edits = 0usize;
    let mut scale_over_life_fallback: Vec<(usize, usize)> = Vec::new();

    for exp in &upk.exports {
        if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > buf.len() {
            continue;
        }
        let cls = upk.export_class_name(exp);
        let full_low = upk.full_export_path(exp.index).to_ascii_lowercase();

        // Neutralize ProductAttribute_PaintSettings_TA so sacrifice item paint doesn't override
        // without falsely counting neutralization as an actual color edit.
        if cls == "ProductAttribute_PaintSettings_TA" {
            let props = find_export_properties(upk, exp, buf);
            if let Some(none_idx) = upk.find_name_index("None") {
                for p in props {
                    let abs = exp.serial_offset + p.value_offset;
                    if p.tag_type == "NameProperty" && p.size == 8 && abs + 8 <= buf.len() {
                        write_i32_le(buf, abs, none_idx);
                        write_i32_le(buf, abs + 4, 0);
                    }
                }
            }
            continue;
        }

        let props = find_export_properties(upk, exp, buf);

        // Activate Painted* archetype / FX / Mesh when ProductAsset_* has a separate painted variant
        // (e.g. Paper Dragon: GoalExplosionFX -> PaintedGoalExplosionFX) and patch existing TrimColor in SkinParameters.
        if cls.starts_with("ProductAsset_") {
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
            if cls == "ProductAsset_Body_TA" {
                edits += patch_skin_params_trim_in_place(upk, buf, exp, &props, r, g, b);
            }
            continue;
        }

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
                        if !is_spatial_vector_param_name(key_nm) {
                            for ep in &elem_props {
                                if (ep.struct_name == "LinearColor" && ep.size == 16)
                                    || (ep.struct_name == "Vector" && ep.size == 12 && matches!(ep.name.as_str(), "CustomColor" | "Value"))
                                {
                                    write_rgb_f32_preserving_hdr(buf, arr_abs + ep.value_offset, r, g, b);
                                    edits += 1;
                                }
                            }
                        }
                        rel = next_rel;
                    }
                }
            }
        }

        if cls.starts_with("DistributionVector") {
            let param_nm = props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("");
            let is_color_dist = full_low.contains("particlemodulecolor")
                || param_nm.to_ascii_lowercase().contains("color")
                || param_nm.to_ascii_lowercase().contains("team")
                || param_nm.to_ascii_lowercase().contains("tint");
            if is_color_dist && !is_spatial_vector_param_name(param_nm) {
                for p in &props {
                    if p.struct_name == "Vector"
                        && p.size == 12
                        && matches!(p.name.as_str(), "Constant" | "MaxOutput" | "Min" | "Max")
                    {
                        write_rgb_f32_preserving_hdr(buf, exp.serial_offset + p.value_offset, r, g, b);
                        edits += 1;
                    }
                }
            }
            continue;
        }

        if cls == "ParticleModuleColorScaleOverLife" {
            for p in &props {
                if p.name == "ColorScaleOverLife" && p.tag_type == "StructProperty" {
                    scale_over_life_fallback.push((exp.serial_offset + p.value_offset, p.size));
                }
            }
            continue;
        }

        if cls.starts_with("ParticleModuleColor") {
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
            continue;
        }

        // Skip MaterialExpressionVectorParameter / Constant3Vector with spatial parameter names
        let expr_param_nm = if cls.starts_with("MaterialExpression") {
            props
                .iter()
                .find(|p| p.name == "ParameterName" && p.size >= 8)
                .map(|p| upk.resolve_name(read_i32_le(buf, exp.serial_offset + p.value_offset)))
                .unwrap_or("")
        } else {
            ""
        };
        if !expr_param_nm.is_empty() && is_spatial_vector_param_name(expr_param_nm) {
            continue;
        }
        if is_body_pkg && cls.starts_with("MaterialExpression") && !is_car_trim_param_name(expr_param_nm) {
            continue;
        }

        for p in props {
            if is_spatial_vector_param_name(&p.name) {
                continue;
            }
            if !is_body_pkg && ((p.struct_name == "LinearColor" && p.size == 16) || (p.name == "CarBoostGlowColor" && p.size == 16)) {
                write_rgb_f32_preserving_hdr(buf, exp.serial_offset + p.value_offset, r, g, b);
                edits += 1;
            } else if p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4 {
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
                    let allow = if is_body_pkg {
                        is_car_trim_param_name(pname)
                    } else {
                        !is_spatial_vector_param_name(pname)
                    };
                    if allow {
                        if let Some(pv) = elem_props.iter().find(|ep| ep.name == "ParameterValue" && ep.size == 16) {
                            write_rgb_f32_preserving_hdr(buf, arr_abs + pv.value_offset, r, g, b);
                            edits += 1;
                        }
                    }
                    rel = next_rel;
                }
            }
        }
    }

    // Apply ParticleModuleColorScaleOverLife only when no primary particle/shader color existed
    if edits == 0 && !is_body_pkg {
        for (abs, sz) in scale_over_life_fallback {
            edits += patch_raw_distribution_lookup(upk, buf, abs, sz, r, g, b);
        }
    }
    edits
}

/// Inserts or updates `"TrimColor"` directly inside Car Body `ProductAsset_Body_TA.SkinParameters.VectorParameters`
/// (which `CarMeshComponentBase_TA.SetMaterialParameters` binds to both base body and equipped decals) as well as
/// separate Trim `MaterialInstanceConstant`s (`MIC_Vehicle_Trim_*` such as Dominus).
pub fn build_body_trim_resized_replacements(
    upk: &UnpackedUpk,
    mod_bytes: &[u8],
    color: &PaintColorSpec,
) -> (Vec<(usize, Vec<u8>)>, Vec<String>, usize) {
    if !upk.exports.iter().any(|e| upk.export_class_name(e) == "ProductAsset_Body_TA") {
        return (Vec::new(), Vec::new(), 0);
    }

    let (r, g, b) = color.linear_rgb;
    let mut added_names: Vec<String> = Vec::new();
    let mut ensure_idx = |nm: &str| -> i32 {
        if let Some(id) = upk.find_name_index(nm) {
            id
        } else if let Some(pos) = added_names.iter().position(|n| n.eq_ignore_ascii_case(nm)) {
            (upk.names.len() + pos) as i32
        } else {
            added_names.push(nm.to_string());
            (upk.names.len() + added_names.len() - 1) as i32
        }
    };

    let push_fn = |out: &mut Vec<u8>, idx: i32| {
        out.extend_from_slice(&idx.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
    };
    let push_tag = |out: &mut Vec<u8>, prop_nm: i32, type_nm: i32, sz: i32| {
        push_fn(out, prop_nm);
        push_fn(out, type_nm);
        out.extend_from_slice(&sz.to_le_bytes());
        out.extend_from_slice(&0i32.to_le_bytes());
    };
    let push_linear = |out: &mut Vec<u8>, lin_r: f32, lin_g: f32, lin_b: f32| {
        out.extend_from_slice(&lin_r.to_le_bytes());
        out.extend_from_slice(&lin_g.to_le_bytes());
        out.extend_from_slice(&lin_b.to_le_bytes());
        out.extend_from_slice(&1.0f32.to_le_bytes());
    };

    let trim_i = ensure_idx("TrimColor");
    let none_i = ensure_idx("None");
    let name_p = ensure_idx("Name");
    let name_t = ensure_idx("NameProperty");
    let val_p = ensure_idx("Value");
    let struct_t = ensure_idx("StructProperty");
    let arr_t = ensure_idx("ArrayProperty");
    let lin_s = ensure_idx("LinearColor");
    let pname_p = ensure_idx("ParameterName");
    let pval_p = ensure_idx("ParameterValue");
    let guid_p = ensure_idx("ExpressionGUID");
    let guid_s = ensure_idx("Guid");
    let vpv_p = ensure_idx("VectorParameterValues");

    let build_skin_vec_elem = || -> Vec<u8> {
        let mut v = Vec::with_capacity(88);
        push_tag(&mut v, name_p, name_t, 8);
        push_fn(&mut v, trim_i);
        push_tag(&mut v, val_p, struct_t, 16);
        push_fn(&mut v, lin_s);
        push_linear(&mut v, r, g, b);
        push_fn(&mut v, none_i);
        v
    };
    let build_mic_vpv_elem = || -> Vec<u8> {
        let mut v = Vec::with_capacity(136);
        push_tag(&mut v, pname_p, name_t, 8);
        push_fn(&mut v, trim_i);
        push_tag(&mut v, pval_p, struct_t, 16);
        push_fn(&mut v, lin_s);
        push_linear(&mut v, r, g, b);
        push_tag(&mut v, guid_p, struct_t, 16);
        push_fn(&mut v, guid_s);
        v.extend_from_slice(&[0u8; 16]);
        push_fn(&mut v, none_i);
        v
    };

    let mut reps = Vec::new();
    let mut edits = 0usize;

    for (exp_idx, exp) in upk.exports.iter().enumerate() {
        if exp.serial_size < 16 || exp.serial_offset + exp.serial_size > mod_bytes.len() {
            continue;
        }
        let cls = upk.export_class_name(exp);
        let full_low = upk.full_export_path(exp.index).to_ascii_lowercase();
        let orig_ser = &mod_bytes[exp.serial_offset..exp.serial_offset + exp.serial_size];

        if cls == "ProductAsset_Body_TA" {
            let props = find_export_properties(upk, exp, mod_bytes);
            if let Some(sp) = props.iter().find(|p| p.name == "SkinParameters" && p.tag_type == "StructProperty" && p.size >= 8) {
                let sp_abs = sp.value_offset;
                if sp_abs >= 16 && read_i32_le(orig_ser, sp_abs - 16) == sp.size as i32 {
                    let (_, sp_subs, _) = parse_property_stream(upk, &orig_ser[sp_abs..sp_abs + sp.size], 0);
                    if let Some(vp) = sp_subs.iter().find(|s| s.name == "VectorParameters" && s.tag_type == "ArrayProperty" && s.size >= 4) {
                        let vp_rel = sp_abs + vp.value_offset;
                        if vp_rel >= 8 && read_i32_le(orig_ser, vp_rel - 8) == vp.size as i32 {
                            let cnt = read_i32_le(orig_ser, vp_rel).clamp(0, 32) as usize;
                            let mut rel = 4usize;
                            let mut has_trim = false;
                            for _ in 0..cnt {
                                let (nr, ep, ok) = parse_property_stream(upk, &orig_ser[vp_rel..vp_rel + vp.size], rel);
                                if !ok && ep.is_empty() {
                                    break;
                                }
                                if ep.iter().any(|x| x.name == "Name" && x.size >= 8 && is_car_trim_param_name(upk.resolve_name(read_i32_le(orig_ser, vp_rel + x.value_offset)))) {
                                    has_trim = true;
                                }
                                rel = nr;
                            }
                            if !has_trim {
                                let elem = build_skin_vec_elem();
                                let mut new_ser = orig_ser.to_vec();
                                write_i32_le(&mut new_ser, vp_rel, (cnt + 1) as i32);
                                write_i32_le(&mut new_ser, vp_rel - 8, (vp.size + elem.len()) as i32);
                                write_i32_le(&mut new_ser, sp_abs - 16, (sp.size + elem.len()) as i32);
                                new_ser.splice((vp_rel + 4)..(vp_rel + 4), elem);
                                reps.push((exp_idx, new_ser));
                                edits += 1;
                            }
                        }
                    }
                }
            }
        } else if cls == "MaterialInstanceConstant" && full_low.contains("trim") {
            let mut props_end = 0usize;
            let mut props = Vec::new();
            let limit = orig_ser.len().min(32);
            for st in (0..limit).step_by(4).chain((0..limit).filter(|x| x % 4 != 0)) {
                let (end_off, parsed, ok) = parse_property_stream(upk, orig_ser, st);
                if ok && !parsed.is_empty() {
                    props_end = end_off;
                    props = parsed;
                    break;
                }
            }
            if let Some(vpv) = props.iter().find(|p| p.name == "VectorParameterValues" && p.tag_type == "ArrayProperty" && p.size >= 4) {
                let vrel = vpv.value_offset;
                if vrel >= 8 && read_i32_le(orig_ser, vrel - 8) == vpv.size as i32 {
                    let cnt = read_i32_le(orig_ser, vrel).clamp(0, 64) as usize;
                    let mut rel = 4usize;
                    let mut has_trim = false;
                    for _ in 0..cnt {
                        let (nr, ep, ok) = parse_property_stream(upk, &orig_ser[vrel..vrel + vpv.size], rel);
                        if !ok && ep.is_empty() {
                            break;
                        }
                        if ep.iter().any(|x| x.name == "ParameterName" && x.size >= 8 && is_car_trim_param_name(upk.resolve_name(read_i32_le(orig_ser, vrel + x.value_offset)))) {
                            has_trim = true;
                        }
                        rel = nr;
                    }
                    if !has_trim {
                        let elem = build_mic_vpv_elem();
                        let mut new_ser = orig_ser.to_vec();
                        write_i32_le(&mut new_ser, vrel, (cnt + 1) as i32);
                        write_i32_le(&mut new_ser, vrel - 8, (vpv.size + elem.len()) as i32);
                        new_ser.splice((vrel + 4)..(vrel + 4), elem);
                        reps.push((exp_idx, new_ser));
                        edits += 1;
                    }
                }
            } else if props_end >= 8 && upk.resolve_name(read_i32_le(orig_ser, props_end - 8)).eq_ignore_ascii_case("None") {
                let elem = build_mic_vpv_elem();
                let mut arr_prop = Vec::with_capacity(28 + elem.len());
                push_tag(&mut arr_prop, vpv_p, arr_t, (4 + elem.len()) as i32);
                arr_prop.extend_from_slice(&1i32.to_le_bytes());
                arr_prop.extend_from_slice(&elem);
                let mut new_ser = orig_ser.to_vec();
                new_ser.splice((props_end - 8)..(props_end - 8), arr_prop);
                reps.push((exp_idx, new_ser));
                edits += 1;
            }
        }
    }

    if reps.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    (reps, added_names, edits)
}

