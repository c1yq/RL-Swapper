//! Rocket League `TASystemSettings.ini` Graphics Preset & Advanced Tweaks Manager.
//!
//! Safely patches `[SystemSettings]` inside `Documents\My Games\Rocket League\TAGame\Config\TASystemSettings.ini`
//! while backing up the untouched original file, optionally preserving the user's resolution/FPS,
//! and supporting community graphics presets beyond Rocket League's in-game menu (including the
//! community **Dark Textures** preset, Competitive Dark, Potato / Max FPS, Pro Esport, and Ultra Crisp).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn rl_config_dir() -> Option<PathBuf> {
    let docs = dirs::document_dir()
        .or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Documents")))?;
    let p = docs
        .join("My Games")
        .join("Rocket League")
        .join("TAGame")
        .join("Config");
    Some(p)
}

pub fn ta_system_settings_path() -> Option<PathBuf> {
    Some(rl_config_dir()?.join("TASystemSettings.ini"))
}

pub fn ta_system_settings_bak_path(ini_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.swapper-bak", ini_path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsPresetId {
    DarkTextures,
    DarkTexturesCompetitive,
    PotatoMaxFps,
    ProEsport,
    UltraCrisp,
}

impl GraphicsPresetId {
    pub const ALL: [Self; 5] = [
        Self::DarkTextures,
        Self::DarkTexturesCompetitive,
        Self::PotatoMaxFps,
        Self::ProEsport,
        Self::UltraCrisp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::DarkTextures => "Dark Textures (Community)",
            Self::DarkTexturesCompetitive => "Dark Textures (Comp / No Blur)",
            Self::PotatoMaxFps => "Potato / Max FPS",
            Self::ProEsport => "Pro Esport (Clean High FPS)",
            Self::UltraCrisp => "Ultra Crisp (4K LOD)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::DarkTextures => "DARK TEXTURES",
            Self::DarkTexturesCompetitive => "DARK COMP",
            Self::PotatoMaxFps => "POTATO FPS",
            Self::ProEsport => "PRO ESPORT",
            Self::UltraCrisp => "ULTRA 4K",
        }
    }

    pub fn sidebar_tag(self) -> &'static str {
        match self {
            Self::DarkTextures => "DARK",
            Self::DarkTexturesCompetitive => "COMP",
            Self::PotatoMaxFps => "FPS",
            Self::ProEsport => "PRO",
            Self::UltraCrisp => "4K",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            Self::DarkTextures => "Signature dark lighting (DynamicLights/DirectionalLightmaps/FP off, 2048px textures, Bloom+AO+DOF, 0 frame lag).",
            Self::DarkTexturesCompetitive => "Same Dark Textures lighting & 2048px textures, but removes Motion Blur, DOF, Lens Flares & Bloom for visibility.",
            Self::PotatoMaxFps => "Strips shadows, lights, reflections & lowers world textures to 256px (LODBias=2) for max FPS on low-end GPUs.",
            Self::ProEsport => "Clean competitive lighting with zero shadows/bloom/blur, 0 frame lag, and crisp 1024-2048px car/pitch textures.",
            Self::UltraCrisp => "Beyond-Ultra visuals: 4096px textures (LODBias=-1), 16x Anisotropy, 2048px shadows, Bloom, AO & reflections.",
        }
    }

    pub fn config(self) -> GraphicsIniSettings {
        match self {
            // Matches the exact community `Dark Textures` TASystemSettings.ini preset
            Self::DarkTextures => GraphicsIniSettings {
                preset_label: self.name().into(),
                dark_lighting: true,
                dynamic_shadows: false,
                bloom: true,
                depth_of_field: true,
                motion_blur: true,
                ambient_occlusion: true,
                lens_flares: true,
                light_shafts: true,
                distortion: false,
                reflections: false,
                zero_frame_lag: true,
                high_quality_materials: true,
                static_decals: true,
                dynamic_decals: true,
                fog_volumes: false,
                vsync: false,
                wait_for_gpu: false,
                detail_mode: 2,
                max_anisotropy: 0,
                particle_lod_bias: 0,
                skeletal_lod_bias: 0,
                max_draw_distance_scale: 0,
                max_filter_blur: 1,
                max_lod_size: 2048,
                ui_lod_size: 2048,
                lod_bias: 0,
                shadow_res: 1120,
                display_mode: DisplayModeOverride::Keep,
                custom_fps: None,
            },
            Self::DarkTexturesCompetitive => GraphicsIniSettings {
                preset_label: self.name().into(),
                dark_lighting: true,
                dynamic_shadows: false,
                bloom: false,
                depth_of_field: false,
                motion_blur: false,
                ambient_occlusion: false,
                lens_flares: false,
                light_shafts: false,
                distortion: false,
                reflections: false,
                zero_frame_lag: true,
                high_quality_materials: true,
                static_decals: true,
                dynamic_decals: true,
                fog_volumes: false,
                vsync: false,
                wait_for_gpu: false,
                detail_mode: 1,
                max_anisotropy: 4,
                particle_lod_bias: 1,
                skeletal_lod_bias: 0,
                max_draw_distance_scale: 1,
                max_filter_blur: 1,
                max_lod_size: 2048,
                ui_lod_size: 2048,
                lod_bias: 0,
                shadow_res: 512,
                display_mode: DisplayModeOverride::Keep,
                custom_fps: None,
            },
            Self::PotatoMaxFps => GraphicsIniSettings {
                preset_label: self.name().into(),
                dark_lighting: true,
                dynamic_shadows: false,
                bloom: false,
                depth_of_field: false,
                motion_blur: false,
                ambient_occlusion: false,
                lens_flares: false,
                light_shafts: false,
                distortion: false,
                reflections: false,
                zero_frame_lag: true,
                high_quality_materials: false,
                static_decals: false,
                dynamic_decals: false,
                fog_volumes: false,
                vsync: false,
                wait_for_gpu: false,
                detail_mode: 0,
                max_anisotropy: 0,
                particle_lod_bias: 2,
                skeletal_lod_bias: 1,
                max_draw_distance_scale: 0,
                max_filter_blur: 1,
                max_lod_size: 256,
                ui_lod_size: 1024,
                lod_bias: 2,
                shadow_res: 256,
                display_mode: DisplayModeOverride::Keep,
                custom_fps: None,
            },
            Self::ProEsport => GraphicsIniSettings {
                preset_label: self.name().into(),
                dark_lighting: false,
                dynamic_shadows: false,
                bloom: false,
                depth_of_field: false,
                motion_blur: false,
                ambient_occlusion: false,
                lens_flares: false,
                light_shafts: false,
                distortion: false,
                reflections: false,
                zero_frame_lag: true,
                high_quality_materials: true,
                static_decals: false,
                dynamic_decals: true,
                fog_volumes: false,
                vsync: false,
                wait_for_gpu: false,
                detail_mode: 1,
                max_anisotropy: 8,
                particle_lod_bias: 1,
                skeletal_lod_bias: 0,
                max_draw_distance_scale: 1,
                max_filter_blur: 1,
                max_lod_size: 1024,
                ui_lod_size: 2048,
                lod_bias: 0,
                shadow_res: 512,
                display_mode: DisplayModeOverride::Keep,
                custom_fps: None,
            },
            Self::UltraCrisp => GraphicsIniSettings {
                preset_label: self.name().into(),
                dark_lighting: false,
                dynamic_shadows: true,
                bloom: true,
                depth_of_field: false,
                motion_blur: false,
                ambient_occlusion: true,
                lens_flares: true,
                light_shafts: true,
                distortion: true,
                reflections: true,
                zero_frame_lag: true,
                high_quality_materials: true,
                static_decals: true,
                dynamic_decals: true,
                fog_volumes: true,
                vsync: false,
                wait_for_gpu: false,
                detail_mode: 2,
                max_anisotropy: 16,
                particle_lod_bias: 0,
                skeletal_lod_bias: 0,
                max_draw_distance_scale: 1,
                max_filter_blur: 16,
                max_lod_size: 4096,
                ui_lod_size: 4096,
                lod_bias: -1,
                shadow_res: 2048,
                display_mode: DisplayModeOverride::Keep,
                custom_fps: None,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DisplayModeOverride {
    #[default]
    Keep,
    Borderless,
    Fullscreen,
    Windowed,
}

impl DisplayModeOverride {
    pub const ALL: [Self; 4] = [Self::Keep, Self::Borderless, Self::Fullscreen, Self::Windowed];

    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => "KEEP",
            Self::Borderless => "BORDERLESS",
            Self::Fullscreen => "FULLSCREEN",
            Self::Windowed => "WINDOWED",
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphicsIniSettings {
    pub preset_label: String,
    pub dark_lighting: bool,
    pub dynamic_shadows: bool,
    pub bloom: bool,
    pub depth_of_field: bool,
    pub motion_blur: bool,
    pub ambient_occlusion: bool,
    pub lens_flares: bool,
    pub light_shafts: bool,
    pub distortion: bool,
    pub reflections: bool,
    pub zero_frame_lag: bool,
    pub high_quality_materials: bool,
    pub static_decals: bool,
    #[serde(default = "default_true")]
    pub dynamic_decals: bool,
    #[serde(default)]
    pub fog_volumes: bool,
    #[serde(default)]
    pub vsync: bool,
    #[serde(default)]
    pub wait_for_gpu: bool,
    pub detail_mode: i32,
    pub max_anisotropy: i32,
    pub particle_lod_bias: i32,
    pub skeletal_lod_bias: i32,
    pub max_draw_distance_scale: i32,
    pub max_filter_blur: i32,
    pub max_lod_size: u32,
    pub ui_lod_size: u32,
    pub lod_bias: i32,
    pub shadow_res: u32,
    #[serde(default)]
    pub display_mode: DisplayModeOverride,
    #[serde(default)]
    pub custom_fps: Option<u32>,
}

impl Default for GraphicsIniSettings {
    fn default() -> Self {
        GraphicsPresetId::DarkTextures.config()
    }
}

fn b_str(v: bool) -> &'static str {
    if v { "True" } else { "False" }
}

const TEXTURE_GROUPS: [&str; 28] = [
    "TEXTUREGROUP_World",
    "TEXTUREGROUP_WorldNormalMap",
    "TEXTUREGROUP_WorldSpecular",
    "TEXTUREGROUP_Character",
    "TEXTUREGROUP_CharacterNormalMap",
    "TEXTUREGROUP_CharacterSpecular",
    "TEXTUREGROUP_Weapon",
    "TEXTUREGROUP_WeaponNormalMap",
    "TEXTUREGROUP_WeaponSpecular",
    "TEXTUREGROUP_Vehicle",
    "TEXTUREGROUP_VehicleNormalMap",
    "TEXTUREGROUP_VehicleSpecular",
    "TEXTUREGROUP_Cinematic",
    "TEXTUREGROUP_Effects",
    "TEXTUREGROUP_EffectsNotFiltered",
    "TEXTUREGROUP_Skybox",
    "TEXTUREGROUP_UI",
    "TEXTUREGROUP_Lightmap",
    "TEXTUREGROUP_Shadowmap",
    "TEXTUREGROUP_RenderTarget",
    "TEXTUREGROUP_MobileFlattened",
    "TEXTUREGROUP_ProcBuilding_Face",
    "TEXTUREGROUP_ProcBuilding_LightMap",
    "TEXTUREGROUP_Terrain_Heightmap",
    "TEXTUREGROUP_Terrain_Weightmap",
    "TEXTUREGROUP_ImageBasedReflection",
    "TEXTUREGROUP_Bokeh",
    "TEXTUREGROUP_ColorLookupTable",
];

impl GraphicsIniSettings {
    /// Produces the exact `[SystemSettings]` key->value overrides for this preset/config.
    pub fn to_kv_overrides(&self) -> Vec<(String, String)> {
        let lights_on = !self.dark_lighting;
        let mut pairs: Vec<(String, String)> = vec![
            ("StaticDecals".into(), b_str(self.static_decals).into()),
            ("DynamicDecals".into(), b_str(self.dynamic_decals).into()),
            ("UnbatchedDecals".into(), b_str(self.dynamic_decals || self.static_decals).into()),
            ("DecalCullDistanceScale".into(), if self.static_decals { "1.000000" } else { "0.500000" }.into()),
            ("DynamicLights".into(), b_str(lights_on).into()),
            ("DynamicShadows".into(), b_str(self.dynamic_shadows).into()),
            ("LightEnvironmentShadows".into(), b_str(self.dynamic_shadows || lights_on).into()),
            ("CompositeDynamicLights".into(), b_str(lights_on).into()),
            ("SHSecondaryLighting".into(), b_str(lights_on).into()),
            ("DirectionalLightmaps".into(), b_str(lights_on).into()),
            ("MotionBlur".into(), b_str(self.motion_blur).into()),
            ("MotionBlurPause".into(), b_str(!self.motion_blur).into()),
            ("MotionBlurSkinning".into(), "0".into()),
            ("DepthOfField".into(), b_str(self.depth_of_field).into()),
            ("AmbientOcclusion".into(), b_str(self.ambient_occlusion).into()),
            ("Bloom".into(), b_str(self.bloom).into()),
            ("bAllowLightShafts".into(), b_str(self.light_shafts).into()),
            ("Distortion".into(), b_str(self.distortion).into()),
            ("FilteredDistortion".into(), b_str(self.distortion).into()),
            ("DropParticleDistortion".into(), "False".into()),
            ("SpeedTreeLeaves".into(), b_str(lights_on).into()),
            ("SpeedTreeFronds".into(), b_str(lights_on).into()),
            ("LensFlares".into(), b_str(self.lens_flares).into()),
            ("FogVolumes".into(), b_str(self.fog_volumes).into()),
            ("FloatingPointRenderTargets".into(), b_str(lights_on).into()),
            ("OneFrameThreadLag".into(), b_str(!self.zero_frame_lag).into()),
            ("WaitForGPU".into(), b_str(self.wait_for_gpu).into()),
            ("UseVsync".into(), b_str(self.vsync).into()),
            ("AllowRadialBlur".into(), b_str(self.motion_blur).into()),
            ("AllowImageReflections".into(), b_str(self.reflections).into()),
            ("AllowImageReflectionShadowing".into(), b_str(self.reflections && self.dynamic_shadows).into()),
            ("bAllowHighQualityMaterials".into(), b_str(self.high_quality_materials).into()),
            ("MaxFilterBlurSampleCount".into(), self.max_filter_blur.to_string()),
            ("SkeletalMeshLODBias".into(), self.skeletal_lod_bias.to_string()),
            ("ParticleLODBias".into(), self.particle_lod_bias.to_string()),
            ("DetailMode".into(), self.detail_mode.to_string()),
            ("MaxDrawDistanceScale".into(), self.max_draw_distance_scale.to_string()),
            ("MaxAnisotropy".into(), self.max_anisotropy.to_string()),
            ("AllowApexCloth".into(), b_str(self.detail_mode >= 2 && lights_on).into()),
            ("bEnableForegroundShadowsOnWorld".into(), b_str(self.dynamic_shadows).into()),
            ("bAllowFracturedDamage".into(), b_str(self.detail_mode >= 2 && lights_on).into()),
            ("AllowPerFrameSleep".into(), b_str(!self.zero_frame_lag).into()),
            ("AllowPerFrameYield".into(), b_str(!self.zero_frame_lag).into()),
            ("MaxShadowResolution".into(), self.shadow_res.to_string()),
            ("MobileShadowTextureResolution".into(), self.shadow_res.to_string()),
            ("MaxWholeSceneDominantShadowResolution".into(), (self.shadow_res.max(1120)).to_string()),
        ];

        for &tg in &TEXTURE_GROUPS {
            let max_lod = if tg == "TEXTUREGROUP_UI" || tg == "TEXTUREGROUP_RenderTarget" {
                self.ui_lod_size
            } else if tg == "TEXTUREGROUP_Cinematic" {
                (self.max_lod_size * 2).min(4096)
            } else {
                self.max_lod_size
            };
            let bias = if tg == "TEXTUREGROUP_UI" || tg == "TEXTUREGROUP_RenderTarget" {
                0
            } else {
                self.lod_bias
            };
            let val = if tg == "TEXTUREGROUP_Shadowmap" {
                format!(
                    "(MinLODSize=1,MaxLODSize={},LODBias={},MinMagFilter=Aniso,MipFilter=Point,NumStreamedMips=3,MipGenSettings=TMGS_SimpleAverage)",
                    max_lod, bias
                )
            } else {
                format!(
                    "(MinLODSize=1,MaxLODSize={},LODBias={},MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
                    max_lod, bias
                )
            };
            pairs.push((tg.to_string(), val));
        }
        // Also update TEXTUREGROUP_Pitch if present in newer RL configs
        pairs.push((
            "TEXTUREGROUP_Pitch".into(),
            format!(
                "(MinLODSize=1,MaxLODSize={},LODBias={},MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
                self.max_lod_size.max(512),
                self.lod_bias
            ),
        ));

        match self.display_mode {
            DisplayModeOverride::Keep => {}
            DisplayModeOverride::Borderless => {
                pairs.push(("Fullscreen".into(), "False".into()));
                pairs.push(("Borderless".into(), "True".into()));
            }
            DisplayModeOverride::Fullscreen => {
                pairs.push(("Fullscreen".into(), "True".into()));
                pairs.push(("Borderless".into(), "False".into()));
            }
            DisplayModeOverride::Windowed => {
                pairs.push(("Fullscreen".into(), "False".into()));
                pairs.push(("Borderless".into(), "False".into()));
            }
        }

        if let Some(fps) = self.custom_fps {
            if fps == 0 {
                pairs.push(("bSmoothFrameRate".into(), "False".into()));
                pairs.push(("CustomFPS".into(), "0".into()));
            } else {
                let c = fps.clamp(30, 1000);
                pairs.push(("bSmoothFrameRate".into(), "True".into()));
                pairs.push(("MaxSmoothedFrameRate".into(), format!("{}.000000", c)));
                pairs.push(("CustomFPS".into(), c.to_string()));
            }
        }
        pairs
    }
}

#[derive(Debug, Clone)]
pub struct IniDiffRow {
    pub key: String,
    pub current: String,
    pub next: String,
    pub changed: bool,
}

fn shorten_ini_val_for_diff(key: &str, val: &str) -> String {
    if key.starts_with("TEXTUREGROUP_") {
        let ml = val
            .split("MaxLODSize=")
            .nth(1)
            .and_then(|s| s.split([',', ')']).next())
            .unwrap_or("?");
        let lb = val
            .split("LODBias=")
            .nth(1)
            .and_then(|s| s.split([',', ')']).next())
            .unwrap_or("0");
        format!("MaxLOD={} Bias={}", ml, lb)
    } else {
        val.to_string()
    }
}

/// Computes a clean diff of `[SystemSettings]` keys between `existing_ini` text and `cfg`.
pub fn compute_graphics_ini_diff_from_text(existing_ini: &str, cfg: &GraphicsIniSettings) -> Vec<IniDiffRow> {
    let txt = existing_ini.strip_prefix('\u{feff}').unwrap_or(existing_ini);
    let mut cur_kv: HashMap<String, String> = HashMap::new();
    let mut in_sec = false;
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with('[') && t.ends_with(']') {
            in_sec = t.eq_ignore_ascii_case("[SystemSettings]");
            continue;
        }
        if in_sec && !t.starts_with(';') && !t.starts_with('#') {
            if let Some((k, v)) = t.split_once('=') {
                cur_kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
    }

    let mut rows = Vec::new();
    for (k, v) in cfg.to_kv_overrides() {
        let lk = k.to_ascii_lowercase();
        let cur_raw = cur_kv.get(&lk).map(|s| s.as_str()).unwrap_or("(unset)");
        let cur_disp = if cur_raw == "(unset)" {
            "(unset)".to_string()
        } else {
            shorten_ini_val_for_diff(&k, cur_raw)
        };
        let next_disp = shorten_ini_val_for_diff(&k, &v);
        let changed = !cur_raw.eq_ignore_ascii_case(&v);
        rows.push(IniDiffRow {
            key: k,
            current: cur_disp,
            next: next_disp,
            changed,
        });
    }
    rows
}

/// Reads an `.ini` file cleanly across UTF-16 LE/BE BOMs and UTF-8 (stripping any leading UTF-8 BOM).
pub fn read_ini_text_lossy(path: &Path) -> Result<String, String> {
    let raw = fs::read(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let txt = if raw.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else if raw.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&raw).into_owned()
    };
    Ok(txt.strip_prefix('\u{feff}').unwrap_or(&txt).to_string())
}

/// Reads the live `TASystemSettings.ini` and computes the diff against `cfg`.
pub fn compute_graphics_ini_diff(cfg: &GraphicsIniSettings) -> Vec<IniDiffRow> {
    let txt = ta_system_settings_path()
        .and_then(|p| read_ini_text_lossy(&p).ok())
        .unwrap_or_default();
    compute_graphics_ini_diff_from_text(&txt, cfg)
}

/// Patches ONLY `[SystemSettings]` in `existing_ini` with `overrides`, preserving every other
/// section (`[SystemSettingsScreenshot]`, `[SystemSettingsMobile]`, etc.) and preserving the
/// user's own `ResX`, `ResY`, `Fullscreen`, `Borderless`, and `CustomFPS` untouched!
pub fn patch_system_settings_ini_text(existing_ini: &str, overrides: &[(String, String)]) -> String {
    let clean_ini = existing_ini.strip_prefix('\u{feff}').unwrap_or(existing_ini);
    let mut ovr_map: HashMap<String, (&str, &str)> = HashMap::new();
    for (k, v) in overrides {
        ovr_map.insert(k.to_ascii_lowercase(), (k.as_str(), v.as_str()));
    }

    let mut out_lines: Vec<String> = Vec::new();
    let mut found_sec = false;
    let mut in_sec = false;
    let mut written: std::collections::HashSet<String> = std::collections::HashSet::new();

    for raw in clean_ini.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_sec {
                for (k, v) in overrides {
                    let lk = k.to_ascii_lowercase();
                    if !written.contains(&lk) {
                        out_lines.push(format!("{}={}", k, v));
                        written.insert(lk);
                    }
                }
            }
            in_sec = trimmed.eq_ignore_ascii_case("[SystemSettings]");
            if in_sec {
                found_sec = true;
            }
            out_lines.push(raw.to_string());
            continue;
        }
        if in_sec && !trimmed.starts_with(';') && !trimmed.starts_with('#') {
            if let Some((k, _)) = trimmed.split_once('=') {
                let lk = k.trim().to_ascii_lowercase();
                if let Some(&(orig_k, new_v)) = ovr_map.get(&lk) {
                    if written.insert(lk) {
                        out_lines.push(format!("{}={}", orig_k, new_v));
                    }
                    continue;
                }
            }
        }
        out_lines.push(raw.to_string());
    }

    if in_sec {
        for (k, v) in overrides {
            let lk = k.to_ascii_lowercase();
            if !written.contains(&lk) {
                out_lines.push(format!("{}={}", k, v));
                written.insert(lk);
            }
        }
    } else if !found_sec {
        if !out_lines.is_empty() {
            out_lines.push(String::new());
        }
        out_lines.push("[SystemSettings]".into());
        for (k, v) in overrides {
            out_lines.push(format!("{}={}", k, v));
        }
    }

    out_lines.join("\r\n") + "\r\n"
}

/// Parses `[SystemSettings]` from `TASystemSettings.ini` text into a `GraphicsIniSettings` snapshot.
pub fn parse_graphics_settings_from_text(txt_raw: &str) -> GraphicsIniSettings {
    let txt = txt_raw.strip_prefix('\u{feff}').unwrap_or(txt_raw);

    let mut kv: HashMap<String, String> = HashMap::new();
    let mut in_sec = false;
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with('[') && t.ends_with(']') {
            in_sec = t.eq_ignore_ascii_case("[SystemSettings]");
            continue;
        }
        if in_sec && !t.starts_with(';') && !t.starts_with('#') {
            if let Some((k, v)) = t.split_once('=') {
                kv.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
    }

    let get_bool = |k: &str, def: bool| -> bool {
        kv.get(k)
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(def)
    };
    let get_opt_bool = |k: &str| -> Option<bool> {
        kv.get(k)
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
    };
    let get_i32 = |k: &str, def: i32| -> i32 {
        kv.get(k)
            .and_then(|v| {
                v.parse::<i32>()
                    .ok()
                    .or_else(|| v.parse::<f32>().ok().map(|f| f.round() as i32))
            })
            .unwrap_or(def)
    };

    let parse_tg_max_lod = |key: &str| -> Option<u32> {
        kv.get(key)?
            .split("MaxLODSize=")
            .nth(1)
            .and_then(|s| s.split([',', ')']).next())
            .and_then(|s| s.trim().parse::<u32>().ok())
    };
    let parse_tg_bias = |key: &str| -> Option<i32> {
        kv.get(key)?
            .split("LODBias=")
            .nth(1)
            .and_then(|s| s.split([',', ')']).next())
            .and_then(|s| s.trim().parse::<i32>().ok())
    };

    let dyn_lights = get_bool("dynamiclights", true);
    let dir_maps = get_bool("directionallightmaps", true);
    let dark_lighting = !dyn_lights && !dir_maps;
    let detail_mode = get_i32("detailmode", 0);

    let max_lod = parse_tg_max_lod("texturegroup_world").unwrap_or(1024);
    let lod_bias = parse_tg_bias("texturegroup_world").unwrap_or(0);
    let ui_lod_size = parse_tg_max_lod("texturegroup_ui").unwrap_or(2048);

    let display_mode = match (get_opt_bool("fullscreen"), get_opt_bool("borderless")) {
        (Some(true), _) => DisplayModeOverride::Fullscreen,
        (Some(false), Some(true)) => DisplayModeOverride::Borderless,
        (Some(false), Some(false)) => DisplayModeOverride::Windowed,
        _ => DisplayModeOverride::Keep,
    };

    let smooth_opt = get_opt_bool("bsmoothframerate");
    let custom_fps_val = kv.get("customfps").and_then(|v| {
        v.parse::<i32>()
            .ok()
            .or_else(|| v.parse::<f32>().ok().map(|f| f.round() as i32))
    });
    let max_smoothed_val = kv.get("maxsmoothedframerate").and_then(|v| {
        v.parse::<i32>()
            .ok()
            .or_else(|| v.parse::<f32>().ok().map(|f| f.round() as i32))
    });
    let custom_fps = if custom_fps_val == Some(0) || smooth_opt == Some(false) {
        Some(0)
    } else if let Some(c) = custom_fps_val.filter(|&v| (30..=1000).contains(&v)) {
        Some(c as u32)
    } else if smooth_opt == Some(true) {
        max_smoothed_val
            .filter(|&v| (30..=1000).contains(&v))
            .map(|v| v as u32)
    } else {
        None
    };

    let mut cfg = GraphicsIniSettings {
        preset_label: if dark_lighting { "Dark Textures (Active)".into() } else { "Current INI".into() },
        dark_lighting,
        dynamic_shadows: get_bool("dynamicshadows", false),
        bloom: get_bool("bloom", false),
        depth_of_field: get_bool("depthoffield", false),
        motion_blur: get_bool("motionblur", false),
        ambient_occlusion: get_bool("ambientocclusion", false),
        lens_flares: get_bool("lensflares", false),
        light_shafts: get_bool("ballowlightshafts", false),
        distortion: get_bool("distortion", true),
        reflections: get_bool("allowimagereflections", true),
        zero_frame_lag: !get_bool("oneframethreadlag", true),
        high_quality_materials: get_bool("ballowhighqualitymaterials", false),
        static_decals: get_bool("staticdecals", false),
        dynamic_decals: get_bool("dynamicdecals", true),
        fog_volumes: get_bool("fogvolumes", !dark_lighting && detail_mode >= 2),
        vsync: get_bool("usevsync", false),
        wait_for_gpu: get_bool("waitforgpu", false),
        detail_mode,
        max_anisotropy: get_i32("maxanisotropy", 4),
        particle_lod_bias: get_i32("particlelodbias", 1),
        skeletal_lod_bias: get_i32("skeletalmeshlodbias", 0),
        max_draw_distance_scale: get_i32("maxdrawdistancescale", 1),
        max_filter_blur: get_i32("maxfilterblursamplecount", 16),
        max_lod_size: max_lod,
        ui_lod_size,
        lod_bias,
        shadow_res: get_i32("maxshadowresolution", 1120).max(128) as u32,
        display_mode,
        custom_fps,
    };
    if dark_lighting && cfg.bloom && cfg.ambient_occlusion {
        cfg.preset_label = "Dark Textures (Community)".into();
    }
    cfg
}

/// Reads the current `[SystemSettings]` from `TASystemSettings.ini` into a `GraphicsIniSettings` summary.
pub fn read_current_graphics_settings() -> Option<(GraphicsIniSettings, bool, bool)> {
    let p = ta_system_settings_path()?;
    if !p.is_file() {
        return None;
    }
    let read_only = fs::metadata(&p).map(|m| m.permissions().readonly()).unwrap_or(false);
    let has_bak = ta_system_settings_bak_path(&p).is_file();
    let txt_raw = read_ini_text_lossy(&p).ok()?;
    Some((parse_graphics_settings_from_text(&txt_raw), read_only, has_bak))
}

/// Infers a short human-readable preset badge from an existing `GraphicsIniSettings` snapshot.
pub fn infer_graphics_preset_badge(cfg: &GraphicsIniSettings) -> Option<&'static str> {
    if cfg.dark_lighting {
        if cfg.max_lod_size <= 256 {
            Some("POTATO FPS")
        } else if cfg.bloom || cfg.ambient_occlusion || cfg.motion_blur {
            Some("DARK TEXTURES")
        } else {
            Some("DARK COMP")
        }
    } else if cfg.max_lod_size >= 4096 && cfg.max_anisotropy >= 16 {
        Some("ULTRA 4K")
    } else if cfg.zero_frame_lag && !cfg.dynamic_shadows && !cfg.bloom && !cfg.motion_blur {
        Some("PRO ESPORT")
    } else {
        None
    }
}

fn set_readonly(path: &Path, readonly: bool) -> Result<(), String> {
    let mut perms = fs::metadata(path)
        .map_err(|e| format!("Failed reading permissions: {e}"))?
        .permissions();
    perms.set_readonly(readonly);
    fs::set_permissions(path, perms).map_err(|e| format!("Failed updating read-only flag: {e}"))
}

const INI_ABSENT_MARKER: &[u8] = b"; RLSWAPPER_ABSENT_ORIGINAL\r\n";

fn backup_ini_if_needed(ini_path: &Path, bak: &Path) -> Result<(), String> {
    if bak.is_file() {
        return Ok(());
    }
    if ini_path.is_file() {
        crate::upk_engine::atomic_copy_file(ini_path, bak)
            .map_err(|e| format!("Failed creating TASystemSettings.ini backup: {e}"))?;
    } else {
        crate::upk_engine::atomic_write_bytes(bak, INI_ABSENT_MARKER)
            .map_err(|e| format!("Failed creating TASystemSettings.ini backup marker: {e}"))?;
    }
    Ok(())
}

/// Backs up `TASystemSettings.ini` (first time only), patches `[SystemSettings]`,
/// and sets the Read-Only attribute if `lock_readonly` is `true` so Rocket League does not
/// revert advanced tweaks when opening Video Settings.
pub fn apply_graphics_ini_settings(
    cfg: &GraphicsIniSettings,
    lock_readonly: bool,
) -> Result<String, String> {
    let ini_path = ta_system_settings_path()
        .ok_or("Could not locate Documents\\My Games\\Rocket League\\TAGame\\Config folder")?;
    if let Some(parent) = ini_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bak = ta_system_settings_bak_path(&ini_path);
    let existing = if ini_path.is_file() {
        read_ini_text_lossy(&ini_path)
            .map_err(|e| format!("Failed reading existing TASystemSettings.ini (aborted to avoid data loss): {e}"))?
    } else {
        String::new()
    };
    let overrides = cfg.to_kv_overrides();
    let patched = patch_system_settings_ini_text(&existing, &overrides);
    let created_bak = !bak.is_file();
    backup_ini_if_needed(&ini_path, &bak)?;
    let write_res: Result<(), String> = (|| {
        if ini_path.is_file() {
            set_readonly(&ini_path, false)?;
        }
        crate::upk_engine::atomic_write_bytes(&ini_path, patched.as_bytes())
            .map_err(|e| format!("Failed writing TASystemSettings.ini: {e}"))?;
        Ok(())
    })();
    if let Err(e) = write_res {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(e);
    }
    if lock_readonly {
        set_readonly(&ini_path, true)?;
    }
    let ro_note = if lock_readonly { " [READ-ONLY LOCKED]" } else { "" };
    Ok(format!(
        "Applied '{}' to TASystemSettings.ini{} — restart Rocket League to see changes.",
        cfg.preset_label, ro_note
    ))
}

/// Imports an external community `TASystemSettings.ini` file cleanly (preserving the user's
/// current `ResX`, `ResY`, `Fullscreen`, `Borderless`, and `CustomFPS` if `keep_res` is `true`).
pub fn import_custom_graphics_ini(
    src_ini: &Path,
    keep_res: bool,
    lock_readonly: bool,
) -> Result<String, String> {
    let incoming = read_ini_text_lossy(src_ini)?;
    if !incoming.to_ascii_lowercase().contains("[systemsettings]") {
        return Err("Selected file does not contain a [SystemSettings] section.".into());
    }
    let ini_path = ta_system_settings_path()
        .ok_or("Could not locate Rocket League Config folder")?;
    if let Some(parent) = ini_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut final_txt = incoming;
    if keep_res && ini_path.is_file() {
        if let Ok(cur_txt) = read_ini_text_lossy(&ini_path) {
            let cur_txt = cur_txt.trim_start_matches('\u{feff}');
            let mut keep_pairs = Vec::new();
            let mut in_sec = false;
            for line in cur_txt.lines() {
                let t = line.trim();
                if t.starts_with('[') && t.ends_with(']') {
                    in_sec = t.eq_ignore_ascii_case("[SystemSettings]");
                    continue;
                }
                if in_sec && !t.starts_with(';') && !t.starts_with('#') {
                    if let Some((k, v)) = t.split_once('=') {
                        let lk = k.trim().to_ascii_lowercase();
                        if matches!(
                            lk.as_str(),
                            "resx"
                                | "resy"
                                | "fullscreen"
                                | "borderless"
                                | "customfps"
                                | "bsmoothframerate"
                                | "maxsmoothedframerate"
                        ) {
                            keep_pairs.push((k.trim().to_string(), v.trim().to_string()));
                        }
                    }
                }
            }
            if !keep_pairs.is_empty() {
                final_txt = patch_system_settings_ini_text(&final_txt, &keep_pairs);
            }
        }
    }
    let bak = ta_system_settings_bak_path(&ini_path);
    let created_bak = !bak.is_file();
    backup_ini_if_needed(&ini_path, &bak)?;
    let write_res: Result<(), String> = (|| {
        if ini_path.is_file() {
            set_readonly(&ini_path, false)?;
        }
        crate::upk_engine::atomic_write_bytes(&ini_path, final_txt.as_bytes())
            .map_err(|e| format!("Failed writing TASystemSettings.ini: {e}"))?;
        Ok(())
    })();
    if let Err(e) = write_res {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(e);
    }
    if lock_readonly {
        set_readonly(&ini_path, true)?;
    }
    Ok(format!(
        "Imported '{}' into TASystemSettings.ini{}",
        src_ini.file_name().unwrap_or_default().to_string_lossy(),
        if lock_readonly { " [READ-ONLY]" } else { "" }
    ))
}

/// Parses `[SystemSettings]` from `TASystemSettings.ini` text and returns `Some(true)` iff
/// `Fullscreen=False` and `Borderless=True` (case-insensitive), `Some(false)` when `[SystemSettings]`
/// is present otherwise, or `None` if `[SystemSettings]` is absent.
fn parse_borderless_from_ini(txt_raw: &str) -> Option<bool> {
    let txt = txt_raw.strip_prefix('\u{feff}').unwrap_or(txt_raw);
    let mut in_sec = false;
    let mut found_sec = false;
    let mut fullscreen: Option<bool> = None;
    let mut borderless: Option<bool> = None;
    for raw in txt.lines() {
        let t = raw.trim();
        if t.starts_with('[') && t.ends_with(']') {
            in_sec = t.eq_ignore_ascii_case("[SystemSettings]");
            if in_sec {
                found_sec = true;
            }
            continue;
        }
        if in_sec && !t.starts_with(';') && !t.starts_with('#') {
            if let Some((k, v)) = t.split_once('=') {
                let lk = k.trim().to_ascii_lowercase();
                let val_bool = v.trim().eq_ignore_ascii_case("true") || v.trim() == "1";
                if lk == "fullscreen" {
                    fullscreen = Some(val_bool);
                } else if lk == "borderless" {
                    borderless = Some(val_bool);
                }
            }
        }
    }
    if !found_sec {
        return None;
    }
    Some(fullscreen == Some(false) && borderless == Some(true))
}

/// Returns `Some(true)` if Rocket League's `TASystemSettings.ini` `[SystemSettings]` currently has
/// `Fullscreen=False` and `Borderless=True`, `Some(false)` if configured for Fullscreen/Windowed,
/// or `None` if `TASystemSettings.ini` cannot be read.
pub fn is_rl_borderless_enabled() -> Option<bool> {
    let p = ta_system_settings_path()?;
    if !p.is_file() {
        return None;
    }
    let txt_raw = read_ini_text_lossy(&p).ok()?;
    parse_borderless_from_ini(&txt_raw)
}

/// Switches Rocket League's `TASystemSettings.ini` `[SystemSettings]` to Borderless mode
/// (`Fullscreen=False`, `Borderless=True`), creating a first-time `.swapper-bak` backup and
/// preserving the user's Read-Only attribute if it was set.
pub fn set_rl_borderless_mode() -> Result<String, String> {
    let ini_path = ta_system_settings_path()
        .ok_or("Could not locate Documents\\My Games\\Rocket League\\TAGame\\Config folder")?;
    if !ini_path.is_file() {
        return Err("TASystemSettings.ini not found — launch Rocket League once first.".into());
    }
    let was_readonly = fs::metadata(&ini_path)
        .map(|m| m.permissions().readonly())
        .unwrap_or(false);
    let bak = ta_system_settings_bak_path(&ini_path);
    let existing = read_ini_text_lossy(&ini_path)
        .map_err(|e| format!("Failed reading TASystemSettings.ini: {e}"))?;
    let overrides = vec![
        ("Fullscreen".to_string(), "False".to_string()),
        ("Borderless".to_string(), "True".to_string()),
    ];
    let patched = patch_system_settings_ini_text(&existing, &overrides);
    backup_ini_if_needed(&ini_path, &bak)?;
    if was_readonly {
        set_readonly(&ini_path, false)?;
    }
    let write_res = crate::upk_engine::atomic_write_bytes(&ini_path, patched.as_bytes())
        .map_err(|e| format!("Failed writing TASystemSettings.ini: {e}"));
    if was_readonly {
        let _ = set_readonly(&ini_path, true);
    }
    write_res?;
    Ok("Switched Rocket League to Borderless (Fullscreen=False, Borderless=True) — restart RL to apply.".into())
}

/// Restores `TASystemSettings.ini` from its untouched `.swapper-bak` backup (and removes Read-Only).
pub fn restore_graphics_ini_backup() -> Result<String, String> {
    let ini_path = ta_system_settings_path()
        .ok_or("Could not locate Rocket League Config folder")?;
    let bak = ta_system_settings_bak_path(&ini_path);
    if !bak.is_file() {
        return Err("No TASystemSettings.ini backup found yet.".into());
    }
    if ini_path.is_file() {
        set_readonly(&ini_path, false)?;
    }
    let was_absent = fs::read(&bak).is_ok_and(|b| b == INI_ABSENT_MARKER);
    if was_absent {
        if ini_path.is_file() {
            crate::upk_engine::remove_file_checked(&ini_path)
                .map_err(|e| format!("Failed removing created TASystemSettings.ini: {e}"))?;
        }
    } else {
        crate::upk_engine::atomic_copy_file(&bak, &ini_path)
            .map_err(|e| format!("Failed restoring backup: {e}"))?;
        set_readonly(&ini_path, false)?;
    }
    crate::upk_engine::remove_file_checked(&bak)
        .map_err(|e| format!("Restored TASystemSettings.ini, but failed removing backup file: {e}"))?;
    Ok("Restored original TASystemSettings.ini from backup (Read-Only cleared).".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_textures_preset_patches_system_settings_and_preserves_res_and_other_sections() {
        let sample = "[SystemSettings]\r\nResX=2560\r\nResY=1440\r\nDynamicLights=True\r\nDirectionalLightmaps=True\r\nOneFrameThreadLag=True\r\nTEXTUREGROUP_World=(MinLODSize=1,MaxLODSize=1024,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)\r\n\r\n[SystemSettingsScreenshot]\r\nMaxAnisotropy=16\r\n";
        let cfg = GraphicsPresetId::DarkTextures.config();
        let patched = patch_system_settings_ini_text(sample, &cfg.to_kv_overrides());
        assert!(patched.contains("ResX=2560"), "Must preserve user ResX");
        assert!(patched.contains("ResY=1440"), "Must preserve user ResY");
        assert!(patched.contains("DynamicLights=False"), "Dark Textures must disable DynamicLights");
        assert!(patched.contains("DirectionalLightmaps=False"), "Dark Textures must disable DirectionalLightmaps");
        assert!(patched.contains("FloatingPointRenderTargets=False"), "Dark Textures must disable FloatingPointRenderTargets");
        assert!(patched.contains("OneFrameThreadLag=False"), "Dark Textures must set OneFrameThreadLag=False");
        assert!(patched.contains("TEXTUREGROUP_World=(MinLODSize=1,MaxLODSize=2048,LODBias=0"), "Dark Textures must set 2048px World textures");
        assert!(patched.contains("[SystemSettingsScreenshot]\r\nMaxAnisotropy=16"), "Must preserve other sections intact");

        // UTF-8 BOM + duplicate keys in [SystemSettings] must not create a second [SystemSettings] or duplicate keys
        let bom_dup = "\u{feff}[SystemSettings]\r\nDynamicLights=True\r\nDynamicLights=True\r\nResX=1920\r\n";
        let patched_bom = patch_system_settings_ini_text(bom_dup, &cfg.to_kv_overrides());
        assert_eq!(patched_bom.matches("[SystemSettings]").count(), 1, "Must never duplicate [SystemSettings] on BOM");
        assert_eq!(
            patched_bom.lines().filter(|l| l.starts_with("DynamicLights=")).count(),
            1,
            "Must deduplicate overridden keys"
        );
        assert!(patched_bom.contains("ResX=1920"), "Must preserve ResX with BOM");
    }

    #[test]
    fn borderless_mode_patch_and_detection() {
        let fs_ini = "[SystemSettings]\r\nResX=1920\r\nFullscreen=True\r\nBorderless=False\r\n\r\n[SystemSettingsEditor]\r\nFullscreen=True\r\n";
        assert_eq!(parse_borderless_from_ini(fs_ini), Some(false));

        let overrides = vec![
            ("Fullscreen".to_string(), "False".to_string()),
            ("Borderless".to_string(), "True".to_string()),
        ];
        let patched = patch_system_settings_ini_text(fs_ini, &overrides);
        assert_eq!(parse_borderless_from_ini(&patched), Some(true));
        assert!(patched.contains("ResX=1920"), "Must preserve resolution");
        assert!(
            patched.contains("[SystemSettingsEditor]\r\nFullscreen=True"),
            "Must not alter Fullscreen in other sections"
        );

        let mut cfg = GraphicsPresetId::ProEsport.config();
        cfg.display_mode = DisplayModeOverride::Borderless;
        cfg.custom_fps = Some(360);
        let diff = compute_graphics_ini_diff_from_text(fs_ini, &cfg);
        assert!(diff.iter().any(|r| r.key == "Fullscreen" && r.changed && r.next == "False"));
        assert!(diff.iter().any(|r| r.key == "Borderless" && r.changed && r.next == "True"));
        assert!(diff.iter().any(|r| r.key == "CustomFPS" && r.changed && r.next == "360"));
    }

    #[test]
    fn vsync_reflections_distortion_wait_for_gpu_and_ui_lod_round_trip() {
        let base_ini = "[SystemSettings]\r\nResX=1920\r\nResY=1080\r\nFullscreen=True\r\nBorderless=False\r\n";
        let mut cfg = GraphicsPresetId::ProEsport.config();
        cfg.vsync = true;
        cfg.wait_for_gpu = true;
        cfg.reflections = true;
        cfg.distortion = true;
        cfg.dynamic_decals = false;
        cfg.fog_volumes = true;
        cfg.shadow_res = 2048;
        cfg.ui_lod_size = 4096;
        cfg.display_mode = DisplayModeOverride::Fullscreen;
        cfg.custom_fps = Some(240);

        let patched = patch_system_settings_ini_text(base_ini, &cfg.to_kv_overrides());
        assert!(patched.contains("UseVsync=True"));
        assert!(patched.contains("WaitForGPU=True"));
        assert!(patched.contains("AllowImageReflections=True"));
        assert!(patched.contains("Distortion=True"));
        assert!(patched.contains("DynamicDecals=False"));
        assert!(patched.contains("FogVolumes=True"));

        let parsed = parse_graphics_settings_from_text(&patched);
        assert!(parsed.vsync);
        assert!(parsed.wait_for_gpu);
        assert!(parsed.reflections);
        assert!(parsed.distortion);
        assert!(!parsed.dynamic_decals);
        assert!(parsed.fog_volumes);
        assert_eq!(parsed.shadow_res, 2048);
        assert_eq!(parsed.ui_lod_size, 4096);
        assert_eq!(parsed.display_mode, DisplayModeOverride::Fullscreen);
        assert_eq!(parsed.custom_fps, Some(240));
    }
}
