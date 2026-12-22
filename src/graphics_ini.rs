//! Rocket League `TASystemSettings.ini` True Engine Tweaks & Texture LOD Manager.
//!
//! Verified directly against DX11 `RocketLeague.exe`, `Engine.upk`, and `TAGame.upk`:
//! 1. **Zero Dead UE3 Keys**: Stripped legacy UE3/DX9/Mobile keys (`DirectionalLightmaps`,
//!    `FloatingPointRenderTargets`, `CompositeDynamicLights`, `SHSecondaryLighting`,
//!    `SkeletalMeshLODBias`, `MaxDrawDistanceScale`, `bSmoothFrameRate`, `MaxSmoothedFrameRate`,
//!    `MobileShadowTextureResolution`) do not exist in `RocketLeague.exe` and are never emitted.
//! 2. **Zero Cloud-Save Fighting**: Rocket League syncs its in-game Video menu settings
//!    (`Resolution`, `WindowMode`, `MaxFPS`/`CustomFPS`, `bVsync`, `bShowLensFlares`,
//!    `bShowLightShafts`, `bShowWeatherFX`, and `VideoOptions` checkboxes) from your `.save`
//!    profile (`VideoSettingsSave_TA` & `VideoSettingsSavePC_TA`) during `Profile_TA_0 OnLoaded`.
//!    Those in-game settings are therefore preserved untouched in `TASystemSettings.ini`.
//! 3. **Only True Working `[SystemSettings]` Engine Tweaks**: Exposes only verified DX11 C++
//!    engine options that Rocket League's in-game Video menu hides and `.save` never overrides
//!    (render-thread latency, CPU frame sleep/yield, `DynamicLights` flat/dark arena lighting,
//!    `bUseTranslucentArenaShaders`, `ScreenPercentage` 3D render scale, reflections, heat-wave
//!    distortion, radial blur, fog volumes, APEX cloth/fracture physics, decals, particle LOD,
//!    anisotropy, and `128px..4096px` `TEXTUREGROUP_*` overrides).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn rl_config_dir() -> Option<PathBuf> {
    if cfg!(test) {
        // Unit tests can run concurrently with unrelated hub override tests.
        thread_local! {
            static ROOT: PathBuf = std::env::temp_dir().join(format!(
                "rl-ini-{}-{:?}-{}", std::process::id(), std::thread::current().id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
            ));
        }
        return Some(ROOT.with(Clone::clone));
    }
    if std::env::var_os("RL_SWAPPER_HUB_OVERRIDE").is_some() {
        return Some(crate::upk_engine::get_swapper_hub_dir().join("Test Config"));
    }
    let docs = dirs::document_dir()
        .or_else(|| std::env::var("USERPROFILE").ok().map(|u| PathBuf::from(u).join("Documents")))?;
    Some(
        docs.join("My Games")
            .join("Rocket League")
            .join("TAGame")
            .join("Config"),
    )
}

pub fn ta_system_settings_path() -> Option<PathBuf> {
    Some(rl_config_dir()?.join("TASystemSettings.ini"))
}

pub fn ta_system_settings_bak_path(ini_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.swapper-bak", ini_path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsPresetId {
    ProEsport,
    DarkTextures,
    DarkTexturesCompetitive,
    PotatoMaxFps,
    UltraCrisp,
}

impl GraphicsPresetId {
    pub const ALL: [Self; 5] = [
        Self::ProEsport,
        Self::DarkTextures,
        Self::DarkTexturesCompetitive,
        Self::PotatoMaxFps,
        Self::UltraCrisp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ProEsport => "Pro Esport (Low Latency)",
            Self::DarkTextures => "Dark Textures (Community)",
            Self::DarkTexturesCompetitive => "Dark Textures (Comp FPS)",
            Self::PotatoMaxFps => "Potato / Max FPS (85% Scale)",
            Self::UltraCrisp => "Ultra Crisp (4K Car & Sky LOD)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::ProEsport => "PRO ESPORT",
            Self::DarkTextures => "DARK TEXTURES",
            Self::DarkTexturesCompetitive => "DARK COMP",
            Self::PotatoMaxFps => "POTATO FPS",
            Self::UltraCrisp => "ULTRA 4K",
        }
    }

    pub fn sidebar_tag(self) -> &'static str {
        match self {
            Self::ProEsport => "PRO",
            Self::DarkTextures => "DARK",
            Self::DarkTexturesCompetitive => "COMP",
            Self::PotatoMaxFps => "FPS",
            Self::UltraCrisp => "4K",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            Self::ProEsport => {
                "0 render-thread lag, no CPU frame sleep, opaque arena walls, no distortion/radial-blur/fog/cloth, crisp 2048px car & UI textures."
            }
            Self::DarkTextures => {
                "Community Dark Textures arena look (DynamicLights=False), 0 frame lag, 2048px textures, clean reflections/distortion off."
            }
            Self::DarkTexturesCompetitive => {
                "Dark Textures lighting + opaque arena walls, no APEX cloth/fracture, no fog/distortion/radial-blur, 1024px world & 2048px UI."
            }
            Self::PotatoMaxFps => {
                "Maximum FPS boost: 85% 3D render scale (100% sharp UI), Dark lighting, 256px world textures (LODBias=2), particles Low, all extra passes off."
            }
            Self::UltraCrisp => {
                "Beyond-Ultra texture sharpness: 4096px Vehicle/World/Skybox/UI (LODBias=-1), 16x Anisotropy, 100% scale, 0 frame lag."
            }
        }
    }

    pub fn config(self) -> GraphicsIniSettings {
        match self {
            Self::ProEsport => GraphicsIniSettings {
                preset_label: self.name().into(),
                zero_frame_lag: true,
                disable_frame_sleep: true,
                wait_for_gpu: false,
                dark_lighting: false,
                translucent_arena_shaders: false,
                screen_percentage: 100,
                reflections: false,
                distortion: false,
                radial_blur: false,
                fog_volumes: false,
                apex_physics: false,
                static_decals: false,
                dynamic_decals: true,
                max_anisotropy: 8,
                particle_lod_bias: 1,
                max_lod_size: 2048,
                ui_lod_size: 2048,
                lod_bias: 0,
            },
            Self::DarkTextures => GraphicsIniSettings {
                preset_label: self.name().into(),
                zero_frame_lag: true,
                disable_frame_sleep: true,
                wait_for_gpu: false,
                dark_lighting: true,
                translucent_arena_shaders: true,
                screen_percentage: 100,
                reflections: false,
                distortion: false,
                radial_blur: false,
                fog_volumes: false,
                apex_physics: false,
                static_decals: true,
                dynamic_decals: true,
                max_anisotropy: 4,
                particle_lod_bias: 0,
                max_lod_size: 2048,
                ui_lod_size: 2048,
                lod_bias: 0,
            },
            Self::DarkTexturesCompetitive => GraphicsIniSettings {
                preset_label: self.name().into(),
                zero_frame_lag: true,
                disable_frame_sleep: true,
                wait_for_gpu: false,
                dark_lighting: true,
                translucent_arena_shaders: false,
                screen_percentage: 100,
                reflections: false,
                distortion: false,
                radial_blur: false,
                fog_volumes: false,
                apex_physics: false,
                static_decals: false,
                dynamic_decals: true,
                max_anisotropy: 4,
                particle_lod_bias: 1,
                max_lod_size: 1024,
                ui_lod_size: 2048,
                lod_bias: 0,
            },
            Self::PotatoMaxFps => GraphicsIniSettings {
                preset_label: self.name().into(),
                zero_frame_lag: true,
                disable_frame_sleep: true,
                wait_for_gpu: false,
                dark_lighting: true,
                translucent_arena_shaders: false,
                screen_percentage: 85,
                reflections: false,
                distortion: false,
                radial_blur: false,
                fog_volumes: false,
                apex_physics: false,
                static_decals: false,
                dynamic_decals: false,
                max_anisotropy: 1,
                particle_lod_bias: 2,
                max_lod_size: 256,
                ui_lod_size: 2048,
                lod_bias: 2,
            },
            Self::UltraCrisp => GraphicsIniSettings {
                preset_label: self.name().into(),
                zero_frame_lag: true,
                disable_frame_sleep: true,
                wait_for_gpu: false,
                dark_lighting: false,
                translucent_arena_shaders: true,
                screen_percentage: 100,
                reflections: true,
                distortion: true,
                radial_blur: false,
                fog_volumes: true,
                apex_physics: true,
                static_decals: true,
                dynamic_decals: true,
                max_anisotropy: 16,
                particle_lod_bias: 0,
                max_lod_size: 4096,
                ui_lod_size: 4096,
                lod_bias: -1,
            },
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_screen_percentage() -> u32 {
    100
}

fn default_anisotropy() -> i32 {
    4
}

fn default_lod_2048() -> u32 {
    2048
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsIniSettings {
    pub preset_label: String,
    // 1. Engine Latency & Pacing
    /// `OneFrameThreadLag=False` when `true` (eliminates 1 frame of render-thread input lag).
    pub zero_frame_lag: bool,
    /// `AllowPerFrameSleep=False` & `AllowPerFrameYield=False` when `true`.
    #[serde(default = "default_true")]
    pub disable_frame_sleep: bool,
    /// `WaitForGPU=True/False` (keep `false` for lowest latency).
    pub wait_for_gpu: bool,

    // 2. Hidden Engine Arena & Render Tweaks
    /// `DynamicLights=False` (+ `LightEnvironmentShadows=False`, `SpeedTreeLeaves/Fronds=False`).
    pub dark_lighting: bool,
    /// `bUseTranslucentArenaShaders=True/False` (disabling boosts FPS & arena wall clarity).
    pub translucent_arena_shaders: bool,
    /// `ScreenPercentage` (`50..=100`, 3D internal render scale while UI stays native 100%).
    #[serde(default = "default_screen_percentage")]
    pub screen_percentage: u32,
    /// `AllowImageReflections` & `AllowImageReflectionShadowing`.
    pub reflections: bool,
    /// `Distortion`, `FilteredDistortion` & `DropParticleDistortion` (boost/goal heat-haze).
    pub distortion: bool,
    /// `AllowRadialBlur` (supersonic/goal explosion radial blur).
    pub radial_blur: bool,
    /// `FogVolumes` (arena volumetric fog).
    pub fog_volumes: bool,
    /// `AllowApexCloth` & `bAllowFracturedDamage` (PhysX flag/topper cloth & fracture physics).
    pub apex_physics: bool,
    /// `StaticDecals` & `DecalCullDistanceScale`.
    pub static_decals: bool,
    /// `DynamicDecals` & `UnbatchedDecals`.
    #[serde(default = "default_true")]
    pub dynamic_decals: bool,

    // 3. Texture LODs, Filtering & Particles
    #[serde(default = "default_anisotropy")]
    pub max_anisotropy: i32,
    pub particle_lod_bias: i32,
    #[serde(default = "default_lod_2048")]
    pub max_lod_size: u32,
    #[serde(default = "default_lod_2048")]
    pub ui_lod_size: u32,
    pub lod_bias: i32,
}

impl Default for GraphicsIniSettings {
    fn default() -> Self {
        GraphicsPresetId::ProEsport.config()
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
    /// Produces ONLY verified DX11 `RocketLeague.exe` `[SystemSettings]` overrides that are not
    /// clobbered in RAM by `VideoSettingsSave_TA` / `VideoSettingsSavePC_TA`.
    pub fn to_kv_overrides(&self) -> Vec<(String, String)> {
        let lights_on = !self.dark_lighting;
        let pct = self.screen_percentage.clamp(50, 100);
        let aniso = self.max_anisotropy.clamp(1, 16);
        let part_bias = self.particle_lod_bias.clamp(0, 2);

        let mut pairs: Vec<(String, String)> = vec![
            // Latency & Frame Pacing
            ("OneFrameThreadLag".into(), b_str(!self.zero_frame_lag).into()),
            ("AllowPerFrameSleep".into(), b_str(!self.disable_frame_sleep).into()),
            ("AllowPerFrameYield".into(), b_str(!self.disable_frame_sleep).into()),
            ("WaitForGPU".into(), b_str(self.wait_for_gpu).into()),
            // Arena Lighting & Shaders
            ("DynamicLights".into(), b_str(lights_on).into()),
            ("LightEnvironmentShadows".into(), b_str(lights_on).into()),
            ("bAllowWholeSceneDominantShadows".into(), b_str(lights_on).into()),
            ("SpeedTreeLeaves".into(), b_str(lights_on).into()),
            ("SpeedTreeFronds".into(), b_str(lights_on).into()),
            (
                "bUseTranslucentArenaShaders".into(),
                b_str(self.translucent_arena_shaders).into(),
            ),
            // Internal 3D Render Scale
            ("ScreenPercentage".into(), format!("{}.000000", pct)),
            // Reflections, Distortion, Radial Blur, Fog, Physics & Decals
            ("AllowImageReflections".into(), b_str(self.reflections).into()),
            ("AllowImageReflectionShadowing".into(), b_str(self.reflections).into()),
            ("Distortion".into(), b_str(self.distortion).into()),
            ("FilteredDistortion".into(), b_str(self.distortion).into()),
            ("DropParticleDistortion".into(), b_str(!self.distortion).into()),
            ("AllowRadialBlur".into(), b_str(self.radial_blur).into()),
            ("FogVolumes".into(), b_str(self.fog_volumes).into()),
            ("AllowApexCloth".into(), b_str(self.apex_physics).into()),
            ("bAllowFracturedDamage".into(), b_str(self.apex_physics).into()),
            ("StaticDecals".into(), b_str(self.static_decals).into()),
            ("DynamicDecals".into(), b_str(self.dynamic_decals).into()),
            (
                "UnbatchedDecals".into(),
                b_str(self.dynamic_decals || self.static_decals).into(),
            ),
            (
                "DecalCullDistanceScale".into(),
                if self.static_decals { "1.000000" } else { "0.500000" }.into(),
            ),
            // Filtering & Particle Density
            ("MaxAnisotropy".into(), aniso.to_string()),
            ("ParticleLODBias".into(), part_bias.to_string()),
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

        pairs.push((
            "TEXTUREGROUP_Pitch".into(),
            format!(
                "(MinLODSize=1,MaxLODSize={},LODBias={},MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
                self.max_lod_size.max(512),
                self.lod_bias
            ),
        ));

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

fn ini_values_equivalent(key: &str, cur_raw: &str, next_raw: &str) -> bool {
    if cur_raw.eq_ignore_ascii_case(next_raw) {
        return true;
    }
    if key.starts_with("TEXTUREGROUP_") {
        return shorten_ini_val_for_diff(key, cur_raw) == shorten_ini_val_for_diff(key, next_raw);
    }
    if let (Ok(a), Ok(b)) = (cur_raw.parse::<f32>(), next_raw.parse::<f32>()) {
        return (a - b).abs() < 0.0005;
    }
    false
}

/// Computes a clean diff of `[SystemSettings]` keys between `existing_ini` text and `cfg`.
pub fn compute_graphics_ini_diff_from_text(
    existing_ini: &str,
    cfg: &GraphicsIniSettings,
) -> Vec<IniDiffRow> {
    let txt = existing_ini.strip_prefix('\u{feff}').unwrap_or(existing_ini);
    let mut cur_kv: HashMap<String, String> = HashMap::new();
    let mut in_sec = false;
    for raw in txt.lines() {
        let t = raw.trim();
        if let Some(t) = ini_section(t) {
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
        let changed = cur_raw == "(unset)" || !ini_values_equivalent(&k, cur_raw, &v);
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
    Ok(decode_ini(&raw).0)
}

#[derive(Clone, Copy)]
pub(crate) enum IniEncoding {
    Utf8,
    Utf8Bom,
    Latin1,
    Utf16Le,
    Utf16Be,
}

impl IniEncoding {
    fn encode(self, text: &str) -> Vec<u8> {
        if matches!(self, Self::Latin1) && text.chars().any(|c| (c as u32) > 0xFF) {
            // UE3 upgrades ANSI INI files to UTF-16LE BOM when codepoints > U+00FF are introduced.
            return Self::Utf16Le.encode(text);
        }
        let mut bytes = match self {
            Self::Utf8 | Self::Latin1 => Vec::new(),
            Self::Utf8Bom => vec![0xef, 0xbb, 0xbf],
            Self::Utf16Le => vec![0xff, 0xfe],
            Self::Utf16Be => vec![0xfe, 0xff],
        };
        match self {
            Self::Utf8 | Self::Utf8Bom => bytes.extend_from_slice(text.as_bytes()),
            Self::Latin1 => bytes.extend(text.chars().map(|c| c as u8)),
            Self::Utf16Le => bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
            Self::Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
        }
        bytes
    }

    pub(crate) fn write(self, path: &Path, text: &str) -> Result<(), String> {
        crate::upk_engine::atomic_write_bytes(path, &self.encode(text))
    }
}

fn decode_ini(raw: &[u8]) -> (String, IniEncoding) {
    match raw {
        [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] => {
            let little = raw[0] == 0xff;
            let convert = if little { u16::from_le_bytes } else { u16::from_be_bytes };
            let units: Vec<_> = rest.chunks_exact(2).map(|p| convert([p[0], p[1]])).collect();
            let encoding = if little { IniEncoding::Utf16Le } else { IniEncoding::Utf16Be };
            (String::from_utf16_lossy(&units), encoding)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => (String::from_utf8_lossy(rest).into_owned(), IniEncoding::Utf8Bom),
        _ => match std::str::from_utf8(raw) {
            Ok(s) => (s.to_owned(), IniEncoding::Utf8),
            Err(_)
                if !raw
                    .iter()
                    .any(|&b| b == 0 || (b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r'))) =>
            {
                (raw.iter().map(|&b| b as char).collect(), IniEncoding::Latin1)
            }
            Err(_) => (String::from_utf8_lossy(raw).into_owned(), IniEncoding::Utf8),
        },
    }
}

/// A preview can be lossy. An edit must first round-trip the original bytes exactly.
pub(crate) fn read_ini_for_edit(path: &Path) -> Result<(String, IniEncoding), String> {
    let raw = fs::read(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let (text, encoding) = decode_ini(&raw);
    if text.contains('\0') || encoding.encode(&text) != raw {
        return Err(format!("{} has incomplete or unsupported text encoding. No changes were made.", path.display()));
    }
    Ok((text, encoding))
}

/// Preserve section boundaries even when the header has a trailing comment.
pub(crate) fn ini_section(line: &str) -> Option<&str> {
    let line = line.trim();
    if !line.starts_with('[') {
        return None;
    }
    let (header, tail) = line.split_at(line.find(']')? + 1);
    let tail = tail.trim_start();
    (tail.is_empty() || tail.starts_with([';', '#']) || tail.starts_with("//")).then_some(header)
}

/// Only a real section with at least one active assignment qualifies for import.
pub(crate) fn has_ini_settings(text: &str, sections: &[&str]) -> bool {
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = ini_section(line)
                .is_some_and(|header| sections.iter().any(|name| header.eq_ignore_ascii_case(name)));
        } else if in_section && !line.starts_with([';', '#', '/'])
            && line.split_once('=').is_some_and(|(key, _)| !key.trim().is_empty())
        {
            return true;
        }
    }
    false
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
/// user's own `ResX`, `ResY`, `Fullscreen`, `Borderless`, `UseVsync`, and `CustomFPS` untouched.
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
        if let Some(trimmed) = ini_section(trimmed) {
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

    let eol = if clean_ini.contains('\n') && !clean_ini.contains("\r\n") { "\n" } else { "\r\n" };
    out_lines.join(eol) + eol
}

/// Parses `[SystemSettings]` from `TASystemSettings.ini` text into a `GraphicsIniSettings` snapshot.
pub fn parse_graphics_settings_from_text(txt_raw: &str) -> GraphicsIniSettings {
    let txt = txt_raw.strip_prefix('\u{feff}').unwrap_or(txt_raw);

    let mut kv: HashMap<String, String> = HashMap::new();
    let mut in_sec = false;
    for raw in txt.lines() {
        let t = raw.trim();
        if let Some(t) = ini_section(t) {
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

    // Fixed: DirectionalLightmaps does not exist in DX11 RocketLeague.exe — DynamicLights=False is
    // the sole ground-truth flag for Dark Textures / flat arena lighting.
    let dark_lighting = !get_bool("dynamiclights", true);
    let max_lod = parse_tg_max_lod("texturegroup_vehicle")
        .or_else(|| parse_tg_max_lod("texturegroup_world"))
        .unwrap_or(2048);
    let lod_bias = parse_tg_bias("texturegroup_vehicle")
        .or_else(|| parse_tg_bias("texturegroup_world"))
        .unwrap_or(0);
    let ui_lod_size = parse_tg_max_lod("texturegroup_ui").unwrap_or(2048);
    let screen_percentage = (get_i32("screenpercentage", 100).clamp(50, 100)) as u32;
    let disable_frame_sleep =
        !get_bool("allowperframesleep", true) && !get_bool("allowperframeyield", true);
    let apex_physics =
        get_bool("allowapexcloth", true) || get_bool("ballowfractureddamage", true);

    let mut cfg = GraphicsIniSettings {
        preset_label: "Current TASystemSettings.ini".into(),
        zero_frame_lag: !get_bool("oneframethreadlag", true),
        disable_frame_sleep,
        wait_for_gpu: get_bool("waitforgpu", false),
        dark_lighting,
        translucent_arena_shaders: get_bool("busetranslucentarenashaders", true),
        screen_percentage,
        reflections: get_bool("allowimagereflections", true),
        distortion: get_bool("distortion", true),
        radial_blur: get_bool("allowradialblur", true),
        fog_volumes: get_bool("fogvolumes", true),
        apex_physics,
        static_decals: get_bool("staticdecals", false),
        dynamic_decals: get_bool("dynamicdecals", true),
        max_anisotropy: get_i32("maxanisotropy", 4).clamp(1, 16),
        particle_lod_bias: get_i32("particlelodbias", 1).clamp(0, 2),
        max_lod_size: max_lod,
        ui_lod_size,
        lod_bias,
    };
    if let Some(pid) = infer_graphics_preset_id(&cfg) {
        cfg.preset_label = pid.name().into();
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

/// Infers a matching `GraphicsPresetId` from a `GraphicsIniSettings` snapshot when one matches closely.
pub fn infer_graphics_preset_id(cfg: &GraphicsIniSettings) -> Option<GraphicsPresetId> {
    if cfg.dark_lighting {
        if cfg.max_lod_size <= 256 || cfg.screen_percentage < 95 {
            Some(GraphicsPresetId::PotatoMaxFps)
        } else if !cfg.translucent_arena_shaders {
            Some(GraphicsPresetId::DarkTexturesCompetitive)
        } else {
            Some(GraphicsPresetId::DarkTextures)
        }
    } else if cfg.max_lod_size >= 4096 && cfg.max_anisotropy >= 16 {
        Some(GraphicsPresetId::UltraCrisp)
    } else if cfg.zero_frame_lag
        && cfg.disable_frame_sleep
        && !cfg.translucent_arena_shaders
        && !cfg.reflections
        && !cfg.distortion
        && !cfg.fog_volumes
    {
        Some(GraphicsPresetId::ProEsport)
    } else {
        None
    }
}

/// Infers a short human-readable preset badge from an existing `GraphicsIniSettings` snapshot.
pub fn infer_graphics_preset_badge(cfg: &GraphicsIniSettings) -> Option<&'static str> {
    infer_graphics_preset_id(cfg).map(|p| p.short_badge())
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
/// revert custom texture group LODs when opening Video Settings.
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
    let (existing, encoding) = if ini_path.is_file() {
        read_ini_for_edit(&ini_path).map_err(|e| {
            format!(
                "Failed reading existing TASystemSettings.ini (aborted to avoid data loss): {e}"
            )
        })?
    } else {
        (String::new(), IniEncoding::Utf8)
    };
    let overrides = cfg.to_kv_overrides();
    let patched = patch_system_settings_ini_text(&existing, &overrides);
    let created_bak = !bak.is_file();
    backup_ini_if_needed(&ini_path, &bak)?;
    let write_res = encoding.write(&ini_path, &patched)
        .map_err(|e| format!("Failed writing TASystemSettings.ini: {e}"));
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
        "Applied '{}' to TASystemSettings.ini{} — restart Rocket League to apply.",
        cfg.preset_label, ro_note
    ))
}

/// Imports an external community `TASystemSettings.ini` file cleanly (preserving the user's
/// current `ResX`, `ResY`, `Fullscreen`, `Borderless`, `UseVsync`, `UncappedFramerate`, and
/// `CustomFPS` if `keep_res` is `true`).
pub fn import_custom_graphics_ini(
    src_ini: &Path,
    keep_res: bool,
    lock_readonly: bool,
) -> Result<String, String> {
    let (incoming, encoding) = read_ini_for_edit(src_ini)?;
    if !has_ini_settings(&incoming, &["[SystemSettings]"]) {
        return Err("Select a graphics INI with settings under [SystemSettings].".into());
    }
    let ini_path = ta_system_settings_path().ok_or("Could not locate Rocket League Config folder")?;
    if let Some(parent) = ini_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut final_txt = incoming;
    if keep_res && ini_path.is_file() {
        let (cur_txt, _) = read_ini_for_edit(&ini_path)?;
        let cur_txt = cur_txt.trim_start_matches('\u{feff}');
        let mut keep_pairs = Vec::<(String, String)>::new();
        let mut in_sec = false;
        for line in cur_txt.lines() {
            let t = line.trim();
            if let Some(t) = ini_section(t) {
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
                            | "usevsync"
                            | "uncappedframerate"
                            | "customfps"
                    ) {
                        // Use the effective (last) setting even if the import omits this key.
                        keep_pairs.retain(|(old, _)| !old.eq_ignore_ascii_case(k.trim()));
                        keep_pairs.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
        }
        if !keep_pairs.is_empty() {
            final_txt = patch_system_settings_ini_text(&final_txt, &keep_pairs);
        }
    }
    let bak = ta_system_settings_bak_path(&ini_path);
    let created_bak = !bak.is_file();
    backup_ini_if_needed(&ini_path, &bak)?;
    let write_res = encoding.write(&ini_path, &final_txt)
        .map_err(|e| format!("Failed writing TASystemSettings.ini: {e}"));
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

fn parse_borderless_from_ini(txt_raw: &str) -> Option<bool> {
    let txt = txt_raw.strip_prefix('\u{feff}').unwrap_or(txt_raw);
    let mut in_sec = false;
    let mut found_sec = false;
    let mut fullscreen: Option<bool> = None;
    let mut borderless: Option<bool> = None;
    for raw in txt.lines() {
        let t = raw.trim();
        if let Some(t) = ini_section(t) {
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

pub fn is_rl_borderless_enabled() -> Option<bool> {
    let p = ta_system_settings_path()?;
    if !p.is_file() {
        return None;
    }
    let txt_raw = read_ini_text_lossy(&p).ok()?;
    parse_borderless_from_ini(&txt_raw)
}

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
    let (existing, encoding) =
        read_ini_for_edit(&ini_path).map_err(|e| format!("Failed reading TASystemSettings.ini: {e}"))?;
    let overrides = vec![
        ("Fullscreen".to_string(), "False".to_string()),
        ("Borderless".to_string(), "True".to_string()),
    ];
    let patched = patch_system_settings_ini_text(&existing, &overrides);
    let created_bak = !bak.is_file();
    backup_ini_if_needed(&ini_path, &bak)?;
    if let Err(e) = encoding.write(&ini_path, &patched) {
        if created_bak {
            let _ = fs::remove_file(&bak);
        }
        return Err(format!("Failed writing TASystemSettings.ini: {e}"));
    }
    if was_readonly {
        set_readonly(&ini_path, true)?;
    }
    Ok("Switched Rocket League to Borderless (Fullscreen=False, Borderless=True) — restart RL to apply.".into())
}

/// Restores `TASystemSettings.ini` from its untouched `.swapper-bak` backup (and removes Read-Only).
pub fn restore_graphics_ini_backup() -> Result<String, String> {
    let ini_path =
        ta_system_settings_path().ok_or("Could not locate Rocket League Config folder")?;
    let bak = ta_system_settings_bak_path(&ini_path);
    if !bak.is_file() {
        return Err("No TASystemSettings.ini backup found yet.".into());
    }
    let was_absent = fs::read(&bak)
        .map_err(|e| format!("Failed reading TASystemSettings.ini backup: {e}"))? == INI_ABSENT_MARKER;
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
    fn regression_invalid_ini_imports_do_not_overwrite_either_config() {
        let root = rl_config_dir().unwrap();
        assert!(root.starts_with(std::env::temp_dir()));
        fs::create_dir_all(&root).unwrap();
        let file = root.join("unrelated.ini");
        fs::write(&file, "; [SystemSettings]\r\n[Unrelated]\r\nTest=True\r\n").unwrap();
        let gfx_path = ta_system_settings_path().unwrap();
        let input_path = crate::input_ini::ta_input_ini_path().unwrap();
        fs::write(&gfx_path, b"graphics settings").unwrap();
        fs::write(&input_path, b"control bindings").unwrap();
        let gfx = import_custom_graphics_ini(&file, false, false);
        let input = crate::input_ini::import_custom_input_ini(&file, false);
        assert!(gfx.is_err() && input.is_err(), "{gfx:?}, {input:?}");
        assert_eq!(fs::read(gfx_path).unwrap(), b"graphics settings");
        assert_eq!(fs::read(input_path).unwrap(), b"control bindings");
    }

    #[test]
    fn regression_ini_edits_keep_encoding_and_restore_original_bytes() {
        use crate::input_ini::*;
        let root = rl_config_dir().unwrap();
        assert!(root.starts_with(std::env::temp_dir()));
        fs::create_dir_all(&root).unwrap();
        let config = ta_input_ini_path().unwrap();
        let original = "[TAGame.PlayerInput_TA]\r\n; Caf\u{e9} \u{65e5}\r\nTapTime=0.3\r\n";
        let cfg = InputPresetId::FastSwivelQuickTap.config();
        for bom in [&[0xff, 0xfe][..], &[0xfe, 0xff], &[0xef, 0xbb, 0xbf]] {
            let mut raw = bom.to_vec();
            match bom[0] {
                0xff => raw.extend(original.encode_utf16().flat_map(u16::to_le_bytes)),
                0xfe => raw.extend(original.encode_utf16().flat_map(u16::to_be_bytes)),
                _ => raw.extend_from_slice(original.as_bytes()),
            }
            fs::write(&config, &raw).unwrap();
            apply_input_ini_settings(&cfg, false).unwrap();
            assert!(fs::read(&config).unwrap().starts_with(bom));
            let text = read_ini_text_lossy(&config).unwrap();
            assert!(text.contains("Caf\u{e9} \u{65e5}"));
            assert_eq!(parse_input_ini_text(&text).tap_time, cfg.tap_time);
            restore_input_ini_backup().unwrap();
            assert_eq!(fs::read(&config).unwrap(), raw);
        }
    }

    #[test]
    fn graphics_import_keeps_effective_resolution_and_separate_commented_sections() {
        let root = rl_config_dir().unwrap();
        assert!(root.starts_with(std::env::temp_dir()));
        fs::create_dir_all(&root).unwrap();
        let ini = ta_system_settings_path().unwrap();
        let source = root.join("community.ini");
        let original = b"[SystemSettings]\nResX=1280\nResX=2560\nResY=1440\n";
        fs::write(&ini, original).unwrap();
        let text = "[SystemSettings] ; game\nFullscreen=True\n[SystemSettingsScreenshot] # photo\nResX=4096\nFullscreen=True\n";
        fs::write(&source, IniEncoding::Utf16Le.encode(text)).unwrap();
        import_custom_graphics_ini(&source, true, true).unwrap();
        set_rl_borderless_mode().unwrap();
        let data = fs::read(&ini).unwrap();
        assert!(data.starts_with(&[0xff, 0xfe]));
        assert!(fs::metadata(&ini).unwrap().permissions().readonly());
        let edited = read_ini_text_lossy(&ini).unwrap();
        assert_eq!(parse_borderless_from_ini(&edited), Some(true));
        assert!(edited.contains("ResX=2560\nResY=1440\n"));
        assert!(!edited.contains("ResX=1280"));
        assert!(edited.ends_with("[SystemSettingsScreenshot] # photo\nResX=4096\nFullscreen=True\n"));
        restore_graphics_ini_backup().unwrap();
        assert_eq!(fs::read(ini).unwrap(), original);
    }

    #[test]
    fn malformed_utf16_is_not_rewritten_or_promoted_to_backup() {
        let dir = rl_config_dir().unwrap();
        assert!(dir.starts_with(std::env::temp_dir()));
        fs::create_dir_all(&dir).unwrap();
        let ini = ta_system_settings_path().unwrap();
        let bad = [0xffu8, 0xfe, 0x5b, 0, 0x41];
        fs::write(&ini, bad).unwrap();
        assert!(apply_graphics_ini_settings(&GraphicsPresetId::ProEsport.config(), false).is_err());
        assert_eq!(fs::read(&ini).unwrap(), bad);
        assert!(!ta_system_settings_bak_path(&ini).exists());
    }

    #[test]
    fn latin1_ue3_ini_roundtrips_losslessly() {
        let dir = rl_config_dir().unwrap();
        assert!(dir.starts_with(std::env::temp_dir()));
        fs::create_dir_all(&dir).unwrap();
        let ini = crate::input_ini::ta_input_ini_path().unwrap();
        // UE3 Windows ANSI/Latin-1 binding with AZERTY `²` (0xB2) and German `Ö` (0xD6)
        let mut raw = b"[TAGame.PlayerInput_TA]\r\n; Clavier ".to_vec();
        raw.extend_from_slice(&[0xB2, b' ', 0xD6, b'\r', b'\n']);
        raw.extend_from_slice(b"TapTime=0.3\r\n");
        fs::write(&ini, &raw).unwrap();
        let cfg = crate::input_ini::InputPresetId::FastSwivelQuickTap.config();
        crate::input_ini::apply_input_ini_settings(&cfg, false).unwrap();
        let after = fs::read(&ini).unwrap();
        assert!(after.windows(3).any(|w| w == [0xB2, b' ', 0xD6]), "Latin-1 bytes must be preserved");
        crate::input_ini::restore_input_ini_backup().unwrap();
        assert_eq!(fs::read(&ini).unwrap(), raw);
    }

    #[test]
    fn dark_textures_preset_emits_only_verified_dx11_keys_and_preserves_res() {
        let sample = "[SystemSettings]\r\nResX=2560\r\nResY=1440\r\nCustomFPS=240\r\nUseVsync=False\r\nDynamicLights=True\r\nOneFrameThreadLag=True\r\nAllowPerFrameSleep=True\r\nAllowPerFrameYield=True\r\nbUseTranslucentArenaShaders=True\r\nScreenPercentage=100.000000\r\nTEXTUREGROUP_World=(MinLODSize=1,MaxLODSize=1024,LODBias=0)\r\n\r\n[SystemSettingsScreenshot]\r\nMaxAnisotropy=16\r\n";
        let cfg = GraphicsPresetId::DarkTexturesCompetitive.config();
        let patched = patch_system_settings_ini_text(sample, &cfg.to_kv_overrides());
        assert!(patched.contains("ResX=2560"), "Must preserve user ResX");
        assert!(patched.contains("ResY=1440"), "Must preserve user ResY");
        assert!(patched.contains("CustomFPS=240"), "Must preserve user CustomFPS");
        assert!(patched.contains("DynamicLights=False"), "Must disable DynamicLights");
        assert!(patched.contains("OneFrameThreadLag=False"));
        assert!(patched.contains("AllowPerFrameSleep=False"));
        assert!(patched.contains("AllowPerFrameYield=False"));
        assert!(patched.contains("bUseTranslucentArenaShaders=False"));
        // Dead stripped UE3 keys must never be injected
        for dead in [
            "DirectionalLightmaps=",
            "FloatingPointRenderTargets=",
            "CompositeDynamicLights=",
            "SHSecondaryLighting=",
            "SkeletalMeshLODBias=",
            "MaxDrawDistanceScale=",
            "bSmoothFrameRate=",
            "MaxSmoothedFrameRate=",
            "MobileShadowTextureResolution=",
        ] {
            assert!(
                !patched.contains(dead),
                "Dead stripped UE3 key {dead} must not be emitted"
            );
        }
        assert!(
            patched.contains("[SystemSettingsScreenshot]\r\nMaxAnisotropy=16"),
            "Must preserve other sections intact"
        );

        // Detection works even when DirectionalLightmaps is True in stock RL config!
        let stock_with_only_dynlights_off =
            "[SystemSettings]\r\nDynamicLights=False\r\nDirectionalLightmaps=True\r\n";
        let parsed_dark = parse_graphics_settings_from_text(stock_with_only_dynlights_off);
        assert!(
            parsed_dark.dark_lighting,
            "DynamicLights=False alone must detect dark_lighting"
        );
    }

    #[test]
    fn screen_percentage_translucent_shaders_and_lod_round_trip() {
        let base_ini = "[SystemSettings]\r\nResX=1920\r\nResY=1080\r\nFullscreen=True\r\nBorderless=False\r\n";
        let mut cfg = GraphicsPresetId::PotatoMaxFps.config();
        cfg.screen_percentage = 75;
        cfg.wait_for_gpu = true;
        cfg.translucent_arena_shaders = false;
        cfg.apex_physics = false;
        cfg.radial_blur = false;
        cfg.ui_lod_size = 4096;
        cfg.max_lod_size = 128;

        let patched = patch_system_settings_ini_text(base_ini, &cfg.to_kv_overrides());
        assert!(patched.contains("ScreenPercentage=75.000000"));
        assert!(patched.contains("WaitForGPU=True"));
        assert!(patched.contains("bUseTranslucentArenaShaders=False"));
        assert!(patched.contains("AllowApexCloth=False"));
        assert!(patched.contains("bAllowFracturedDamage=False"));
        assert!(patched.contains("AllowRadialBlur=False"));

        let parsed = parse_graphics_settings_from_text(&patched);
        assert_eq!(parsed.screen_percentage, 75);
        assert!(parsed.wait_for_gpu);
        assert!(!parsed.translucent_arena_shaders);
        assert!(!parsed.apex_physics);
        assert!(!parsed.radial_blur);
        assert_eq!(parsed.ui_lod_size, 4096);
        assert_eq!(parsed.max_lod_size, 128);

        let diff = compute_graphics_ini_diff_from_text(&patched, &parsed);
        assert!(
            diff.iter().all(|r| !r.changed),
            "Round-tripped config must show 0 changed keys in diff"
        );
    }

    #[test]
    fn borderless_helper_still_works() {
        let fs_ini = "[SystemSettings]\r\nResX=1920\r\nFullscreen=True\r\nBorderless=False\r\n\r\n[SystemSettingsEditor]\r\nFullscreen=True\r\n";
        assert_eq!(parse_borderless_from_ini(fs_ini), Some(false));
        let overrides = vec![
            ("Fullscreen".to_string(), "False".to_string()),
            ("Borderless".to_string(), "True".to_string()),
        ];
        let patched = patch_system_settings_ini_text(fs_ini, &overrides);
        assert_eq!(parse_borderless_from_ini(&patched), Some(true));
    }
}
