//! Persistent GUI state, preset/custom-library storage helpers, worker events, and item filtering.

use crate::*;

pub const ORDERED_SLOTS: &[&str] = &[
    "Body",
    "Decal",
    "Wheels",
    "Rocket Boost",
    "Goal Explosion",
    "Trail",
    "Topper",
    "Antenna",
    "Paint Finish",
    "Engine Audio",
    "Player Banner",
    "Avatar Border",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveTab {
    Cosmetics,
    Workshop,
    Skyboxes,
    Graphics,
    Controls,
    Decals,
    AvatarPfp,
    Banner,
    MatchBall,
    HudStudio,
    Audio,
    FlagsAndLoading,
    TextEditor,
    Presets,
    Replays,
    Health,
    Accounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CropTarget {
    Pfp,
    Banner,
    Flag,
    LoadingScreen,
}

impl CropTarget {
    pub(crate) fn aspect(self) -> f32 {
        match self {
            Self::Pfp => 1.0,
            Self::Flag => 1464.0 / 1024.0,
            Self::Banner => 4.2,
            Self::LoadingScreen => 16.0 / 9.0,
        }
    }

    pub(crate) fn output_dims(self, rw: u32) -> (u32, u32) {
        match self {
            Self::Pfp => {
                let d = rw.clamp(128, 1024);
                (d, d)
            }
            Self::Flag => (1464, 1024),
            Self::Banner => (840, 200),
            Self::LoadingScreen => (2048, 1152),
        }
    }
}

pub(crate) struct ImageCropModal {
    pub(crate) target: CropTarget,
    pub(crate) filename: String,
    pub(crate) source_path: Option<PathBuf>,
    pub(crate) source_img: RgbaImage,
    pub(crate) preview_tex: TextureHandle,
    pub(crate) zoom: f32,
    pub(crate) pan_x: f32,
    pub(crate) pan_y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioTrimDrag {
    None,
    LeftHandle,
    RightHandle,
    RangeWindow,
}

pub(crate) struct AudioTrimModal {
    pub(crate) label: String,
    pub(crate) source_path: PathBuf,
    pub(crate) raw_pcm: DecodedPcmAudio,
    pub(crate) peaks: Vec<f32>,
    pub(crate) edits: CustomAudioEditParams,
    pub(crate) drag: AudioTrimDrag,
    pub(crate) drag_grab_offset_secs: f32,
}

pub(crate) fn compute_waveform_peaks(pcm: &DecodedPcmAudio, bins: usize) -> Vec<f32> {
    let bins = bins.max(16);
    if pcm.samples_i16.is_empty() {
        return vec![0.05; bins];
    }
    let ch = (pcm.channels as usize).max(1);
    let total_frames = pcm.samples_i16.len() / ch;
    if total_frames == 0 {
        return vec![0.05; bins];
    }
    let mut out = vec![0.0f32; bins];
    let mut max_p = 0.0f32;
    for b in 0..bins {
        let f0 = (b * total_frames) / bins;
        let f1 = (((b + 1) * total_frames) / bins).max(f0 + 1).min(total_frames);
        let s0 = f0 * ch;
        let s1 = (f1 * ch).min(pcm.samples_i16.len());
        let mut pk = 0i32;
        for &s in &pcm.samples_i16[s0..s1] {
            let a = (s as i32).abs();
            if a > pk {
                pk = a;
            }
        }
        let v = (pk as f32) / 32768.0;
        if v > max_p {
            max_p = v;
        }
        out[b] = v;
    }
    let inv = if max_p > 1e-4 { 1.0 / max_p } else { 1.0 };
    for v in &mut out {
        *v = (*v * inv).clamp(0.04, 1.0);
    }
    out
}

pub(crate) struct IconJob {
    pub(crate) cooked_dir_gen: u64,
    pub(crate) cache_key: String,
    pub(crate) cooked_dir: PathBuf,
    pub(crate) item: CatalogItem,
    pub(crate) paint: Option<PaintColorSpec>,
    pub(crate) sz: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct WorkshopDownloadProgress {
    pub name: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub phase: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct ActiveSwapRecord {
    pub target_pkg: String,
    pub donor_desc: String,
    pub target_desc: String,
    pub kind: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub donor_pkg: String,
    #[serde(default)]
    pub donor_asset_path: String,
    #[serde(default)]
    pub target_asset_path: String,
    #[serde(default)]
    pub paint_hex: Option<String>,
    #[serde(default)]
    pub paint_name: Option<String>,
    #[serde(default)]
    pub strip_paint: bool,
    #[serde(default)]
    pub second_param: Option<String>,
    #[serde(default)]
    pub second_label: Option<String>,
    #[serde(default)]
    pub second_paint_hex: Option<String>,
    #[serde(default)]
    pub second_paint_name: Option<String>,
    #[serde(default)]
    pub glow_scale: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomDecalRef {
    pub name: String,
    pub target_pkg: String,
    pub target_desc: String,
    #[serde(default)]
    pub target_asset_path: String,
    #[serde(default)]
    pub preferred_donor_pkg: Option<String>,
    #[serde(default)]
    pub skin_file: Option<String>,
    #[serde(default)]
    pub diffuse_base_file: Option<String>,
    #[serde(default)]
    pub mask_file: Option<String>,
    #[serde(default)]
    pub finish_id: Option<String>,
    #[serde(default)]
    pub cover_glass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomPfpRef {
    pub border_pkg: String,
    pub border_desc: String,
    pub image_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomBannerRef {
    pub banner_pkg: String,
    pub banner_desc: String,
    pub image_file: String,
    #[serde(default)]
    pub player_name: String,
    #[serde(default)]
    pub bake_name: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomBallRef {
    pub name: String,
    pub diffuse_file: String,
    #[serde(default)]
    pub normal_file: Option<String>,
    #[serde(default)]
    pub mask_file: Option<String>,
    #[serde(default)]
    pub include_mutators: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomFlagRef {
    pub antenna_pkg: String,
    pub antenna_desc: String,
    #[serde(default)]
    pub antenna_asset_path: String,
    pub image_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomLoadingRef {
    pub target_pkg: String,
    pub target_desc: String,
    pub image_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomSkyRef {
    pub label: String,
    pub target_pkgs: Vec<(String, String)>,
    pub image_file: String,
    #[serde(default = "default_one_f32")]
    pub brightness: f32,
    #[serde(default)]
    pub hide_clouds: bool,
    #[serde(default = "default_true_bool")]
    pub match_lighting: bool,
    #[serde(default)]
    pub mapping_mode: SkyMappingMode,
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveCustomAudioEntry {
    pub target_bnk: String,
    pub target_desc: String,
    pub category: String,
    pub source_file: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub stream_index: Option<usize>,
    #[serde(default)]
    pub target_wem_ids: Vec<u32>,
    #[serde(default)]
    pub edits: CustomAudioEditParams,
    #[serde(default)]
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub(crate) struct TextOverrideEntry {
    pub file_stem: String,
    pub section: String,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub entry_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveTextEditsRef {
    pub target_bin: String,
    pub overrides: Vec<TextOverrideEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct ActiveStudioState {
    #[serde(default)]
    pub decal: Option<ActiveCustomDecalRef>,
    #[serde(default)]
    pub pfp: Option<ActiveCustomPfpRef>,
    #[serde(default)]
    pub banner: Option<ActiveCustomBannerRef>,
    #[serde(default)]
    pub ball: Option<ActiveCustomBallRef>,
    #[serde(default)]
    pub hud: Option<HudStudioConfig>,
    #[serde(default)]
    pub workshop_map_id: Option<String>,
    #[serde(default)]
    pub flag: Option<ActiveCustomFlagRef>,
    #[serde(default)]
    pub loading: Option<ActiveCustomLoadingRef>,
    #[serde(default)]
    pub sky: Option<ActiveCustomSkyRef>,
    #[serde(default)]
    pub custom_audio: Vec<ActiveCustomAudioEntry>,
    #[serde(default)]
    pub text_edits: Option<ActiveTextEditsRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SwapRevision {
    pub record: ActiveSwapRecord,
    pub digest: String,
    pub studio: ActiveStudioState,
    pub history_index: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct InstallLoadout {
    swaps: HashMap<String, ActiveSwapRecord>,
    history: Vec<String>,
    studio: ActiveStudioState,
    preset: Option<String>,
    extras: Vec<String>,
    hashes: HashMap<String, String>,
    revisions: HashMap<String, Vec<SwapRevision>>,
    current: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AppPersistentState {
    #[serde(default)]
    pub parked: HashMap<String, InstallLoadout>,
    #[serde(default)]
    pub extra_hashes: HashMap<String, String>,
    #[serde(default)]
    pub revisions: HashMap<String, Vec<SwapRevision>>,
    #[serde(default)]
    pub current_hashes: HashMap<String, String>,
    pub cooked_dir: String,
    #[serde(default)]
    pub rl_exe_mtime: u64,
    #[serde(default)]
    pub rl_exe_size: u64,
    pub active_swaps: HashMap<String, ActiveSwapRecord>,
    pub swap_history: Vec<String>,
    #[serde(default)]
    pub active_studio: ActiveStudioState,
    #[serde(default)]
    pub favorite_pkgs: HashSet<String>,
    #[serde(default)]
    pub active_preset_name: Option<String>,
    #[serde(default)]
    pub steam_no_eac: bool,
    #[serde(default)]
    pub skipped_update_tag: Option<String>,
    #[serde(default)]
    pub active_graphics_preset: Option<String>,
    #[serde(default)]
    pub last_slot_idx: usize,
    #[serde(default)]
    pub installed_workshop_extras: Vec<String>,
    #[serde(default = "default_true_bool")]
    pub ui_sounds_enabled: bool,
}

/// Only refresh editors affected by an undo. Other panels may contain unsaved drafts.
#[derive(Default)]
pub(crate) struct StudioRefresh {
    pub decal: bool,
    pub pfp: bool,
    pub banner: bool,
    pub flag: bool,
    pub loading: bool,
    pub ball: bool,
    pub hud: bool,
    pub sky: bool,
}

impl ActiveStudioState {
    pub(crate) fn restore_target(&mut self, pkg: &str, kind: &str, mut before: Self) -> StudioRefresh {
        let mut refresh = StudioRefresh::default();
        macro_rules! restore_field {
            ($field:ident, $name:ident) => {
                if self.$field.as_ref().is_some_and(|x| x.$name.eq_ignore_ascii_case(pkg))
                    || before.$field.as_ref().is_some_and(|x| x.$name.eq_ignore_ascii_case(pkg)) {
                    self.$field = before.$field.take().filter(|x| x.$name.eq_ignore_ascii_case(pkg));
                    refresh.$field = true;
                }
            };
        }
        restore_field!(decal, target_pkg);
        restore_field!(pfp, border_pkg);
        restore_field!(banner, banner_pkg);
        restore_field!(flag, antenna_pkg);
        if kind == "LOADING"
            && (self.loading.as_ref().is_some_and(|x| x.target_pkg == "__ALL_MAP_IMAGES__")
                || before.loading.as_ref().is_some_and(|x| x.target_pkg == "__ALL_MAP_IMAGES__"))
        {
            self.loading = before.loading;
            refresh.loading = true;
        } else {
            restore_field!(loading, target_pkg);
        }
        if self.text_edits.as_ref().is_some_and(|x| x.target_bin.eq_ignore_ascii_case(pkg))
            || before.text_edits.as_ref().is_some_and(|x| x.target_bin.eq_ignore_ascii_case(pkg))
        {
            self.text_edits = before.text_edits.filter(|x| x.target_bin.eq_ignore_ascii_case(pkg));
        }
        if kind == "BALL" { self.ball = before.ball; refresh.ball = true; }
        if kind == "HUD" { self.hud = before.hud; refresh.hud = true; }
        if kind == "SKY" { self.sky = before.sky; refresh.sky = true; }
        if pkg.eq_ignore_ascii_case(WORKSHOP_SAFE_SLOT) { self.workshop_map_id = before.workshop_map_id; }
        self.custom_audio.retain(|c| !c.target_bnk.eq_ignore_ascii_case(pkg));
        self.custom_audio.extend(before.custom_audio.into_iter().filter(|c| c.target_bnk.eq_ignore_ascii_case(pkg)));
        refresh
    }
}

impl AppPersistentState {
    /// Profiles follow the selected game folder, including startup auto-detection.
    pub fn select_install(&mut self, folder: String) {
        let key = |p: &str| p.trim_end_matches(['/', '\\']).replace('/', "\\").to_lowercase();
        let old = key(&self.cooked_dir);
        let new = key(&folder);
        self.cooked_dir = folder;
        if old == new { return; }
        let mut next = self.parked.remove(&new).unwrap_or_default();
        std::mem::swap(&mut self.active_swaps, &mut next.swaps);
        std::mem::swap(&mut self.swap_history, &mut next.history);
        std::mem::swap(&mut self.active_studio, &mut next.studio);
        std::mem::swap(&mut self.active_preset_name, &mut next.preset);
        std::mem::swap(&mut self.installed_workshop_extras, &mut next.extras);
        std::mem::swap(&mut self.extra_hashes, &mut next.hashes);
        std::mem::swap(&mut self.revisions, &mut next.revisions);
        std::mem::swap(&mut self.current_hashes, &mut next.current);
        if !old.is_empty() { self.parked.insert(old, next); }
    }

    pub fn track_extra(&mut self, folder: &str, name: String) {
        if let Ok((hash, _, _)) = sha256_file_meta(&Path::new(folder).join(&name)) {
            self.extra_hashes.insert(name.to_lowercase(), hash);
        }
        if !self.installed_workshop_extras.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
            self.installed_workshop_extras.push(name);
        }
    }

    pub fn uses_workshop_map(&self, id: &str) -> bool {
        std::iter::once(&self.active_studio).chain(self.parked.values().map(|p| &p.studio))
            .any(|s| s.workshop_map_id.as_deref().is_some_and(|name| name.eq_ignore_ascii_case(id)))
    }

    pub fn forget_revision(&mut self, key: &str) {
        self.current_hashes.remove(key);
        self.revisions.remove(key);
    }

    // Both installations use the same Documents INIs. Never let a parked profile
    // restore an older, now nonexistent backup or claim an outdated preset.
    pub fn invalidate_shared_config(&mut self, key: &str) {
        if !matches!(key, "tainput.ini" | "tasystemsettings.ini") { return; }
        for profile in self.parked.values_mut() {
            profile.preset = None;
            profile.swaps.remove(key);
            profile.history.retain(|entry| entry != key);
            profile.revisions.remove(key);
            profile.current.remove(key);
        }
    }

    pub fn invalidate_preset(&mut self, name: &str) {
        for preset in std::iter::once(&mut self.active_preset_name)
            .chain(self.parked.values_mut().map(|p| &mut p.preset))
        {
            if preset.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(name)) { *preset = None; }
        }
    }
}

impl Default for AppPersistentState {
    fn default() -> Self {
        Self {
            parked: HashMap::new(),
            extra_hashes: HashMap::new(),
            revisions: HashMap::new(),
            current_hashes: HashMap::new(),
            cooked_dir: String::new(),
            rl_exe_mtime: 0,
            rl_exe_size: 0,
            active_swaps: HashMap::new(),
            swap_history: Vec::new(),
            active_studio: ActiveStudioState::default(),
            favorite_pkgs: HashSet::new(),
            active_preset_name: None,
            steam_no_eac: false,
            skipped_update_tag: None,
            active_graphics_preset: None,
            last_slot_idx: 0,
            installed_workshop_extras: Vec::new(),
            ui_sounds_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomDecal {
    pub name: String,
    pub target_pkg: String,
    pub target_desc: String,
    #[serde(default)]
    pub target_asset_path: String,
    #[serde(default)]
    pub preferred_donor_pkg: Option<String>,
    #[serde(default)]
    pub skin_png_b64: Option<String>,
    #[serde(default)]
    pub diffuse_base_png_b64: Option<String>,
    #[serde(default)]
    pub mask_png_b64: Option<String>,
    #[serde(default)]
    pub finish_id: Option<String>,
    #[serde(default)]
    pub cover_glass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomPfp {
    pub border_pkg: String,
    pub border_desc: String,
    pub image_png_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomBanner {
    pub banner_pkg: String,
    pub banner_desc: String,
    pub image_png_b64: String,
    #[serde(default)]
    pub player_name: String,
    #[serde(default)]
    pub bake_name: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomBall {
    pub name: String,
    pub diffuse_png_b64: String,
    #[serde(default)]
    pub normal_png_b64: Option<String>,
    #[serde(default)]
    pub mask_png_b64: Option<String>,
    #[serde(default)]
    pub include_mutators: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomFlag {
    pub antenna_pkg: String,
    pub antenna_desc: String,
    #[serde(default)]
    pub antenna_asset_path: String,
    pub image_png_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomLoading {
    pub target_pkg: String,
    pub target_desc: String,
    pub image_png_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomSky {
    pub label: String,
    pub target_pkgs: Vec<(String, String)>,
    pub image_png_b64: String,
    #[serde(default = "default_one_f32")]
    pub brightness: f32,
    #[serde(default)]
    pub hide_clouds: bool,
    #[serde(default = "default_true_bool")]
    pub match_lighting: bool,
    #[serde(default)]
    pub mapping_mode: SkyMappingMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PresetCustomAudioClip {
    pub target_bnk: String,
    pub target_desc: String,
    pub category: String,
    pub ext: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub stream_index: Option<usize>,
    #[serde(default)]
    pub target_wem_ids: Vec<u32>,
    #[serde(default)]
    pub edits: CustomAudioEditParams,
    #[serde(default)]
    pub muted: bool,
    pub audio_b64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(crate) struct LoadoutPreset {
    pub name: String,
    pub created_at: String,
    #[serde(default)]
    pub item_swaps: Vec<ActiveSwapRecord>,
    #[serde(default)]
    pub custom_decal: Option<PresetCustomDecal>,
    #[serde(default)]
    pub custom_pfp: Option<PresetCustomPfp>,
    #[serde(default)]
    pub custom_banner: Option<PresetCustomBanner>,
    #[serde(default)]
    pub custom_ball: Option<PresetCustomBall>,
    #[serde(default)]
    pub custom_hud: Option<HudStudioConfig>,
    #[serde(default)]
    pub workshop_map_id: Option<String>,
    #[serde(default)]
    pub graphics_cfg: Option<GraphicsIniSettings>,
    #[serde(default)]
    pub input_cfg: Option<InputIniSettings>,
    #[serde(default)]
    pub custom_flag: Option<PresetCustomFlag>,
    #[serde(default)]
    pub custom_loading: Option<PresetCustomLoading>,
    #[serde(default)]
    pub custom_sky: Option<PresetCustomSky>,
    #[serde(default)]
    pub custom_audio: Vec<PresetCustomAudioClip>,
    #[serde(default)]
    pub text_edits: Option<ActiveTextEditsRef>,
}

#[derive(Default)]
pub(crate) struct StudioStateDelta {
    pub(crate) decal: Option<ActiveCustomDecalRef>,
    pub(crate) pfp: Option<ActiveCustomPfpRef>,
    pub(crate) banner: Option<ActiveCustomBannerRef>,
    pub(crate) ball: Option<ActiveCustomBallRef>,
    pub(crate) hud: Option<HudStudioConfig>,
    pub(crate) workshop_map_id: Option<String>,
    pub(crate) flag: Option<ActiveCustomFlagRef>,
    pub(crate) loading: Option<ActiveCustomLoadingRef>,
    pub(crate) sky: Option<ActiveCustomSkyRef>,
    pub(crate) custom_audio_add: Vec<ActiveCustomAudioEntry>,
    pub(crate) custom_audio_remove: Vec<(String, Vec<u32>)>,
    pub(crate) text_edits: Option<ActiveTextEditsRef>,
    pub(crate) clear_text_edits: bool,
    pub(crate) workshop_extras_add: Vec<String>,
    pub(crate) workshop_extras_cleared: bool,
    pub(crate) graphics_synced: bool,
    pub(crate) input_synced: bool,
    pub(crate) force_refresh_swaps: bool,
    pub(crate) clean_reset: bool,
    pub(crate) sync_studio_widgets: bool,
    pub(crate) active_preset_name: Option<String>,
    pub(crate) pfp_preview_dirty: bool,
    pub(crate) preset_report: Option<crate::preset_review::Report>,
}

pub(crate) struct AudioPreviewPlayer {
    active_wav: Option<Box<[u8]>>,
    pub(crate) playing_key: Option<String>,
    pub(crate) started_at: Option<std::time::Instant>,
    pub(crate) duration_secs: f32,
}

impl Default for AudioPreviewPlayer {
    fn default() -> Self {
        Self {
            active_wav: None,
            playing_key: None,
            started_at: None,
            duration_secs: 0.0,
        }
    }
}

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(
        pszSound: *const u16,
        hmod: *mut std::ffi::c_void,
        fdwSound: u32,
    ) -> i32;
}

impl AudioPreviewPlayer {
    pub(crate) fn stop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            // Stop playback BEFORE dropping the boxed WAV buffer in memory.
            let _ = PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        }
        self.active_wav = None;
        self.playing_key = None;
        self.started_at = None;
        self.duration_secs = 0.0;
    }

    pub(crate) fn play_wav(&mut self, key: String, wav: Vec<u8>, duration_secs: f32) -> Result<(), String> {
        self.stop();
        if wav.len() < 44 {
            return Err("Decoded WAV buffer was too small".into());
        }
        let boxed = wav.into_boxed_slice();
        #[cfg(target_os = "windows")]
        unsafe {
            // SND_ASYNC (0x0001) | SND_NODEFAULT (0x0002) | SND_MEMORY (0x0004)
            let ok = PlaySoundW(
                boxed.as_ptr() as *const u16,
                std::ptr::null_mut(),
                0x0001 | 0x0002 | 0x0004,
            );
            if ok == 0 {
                return Err("Windows PlaySoundW rejected WAV playback format".into());
            }
        }
        self.active_wav = Some(boxed);
        self.playing_key = Some(key);
        self.started_at = Some(std::time::Instant::now());
        self.duration_secs = duration_secs.max(0.05);
        Ok(())
    }

    pub(crate) fn poll_is_playing(&mut self) -> bool {
        if let (Some(_), Some(started)) = (&self.playing_key, self.started_at) {
            if started.elapsed().as_secs_f32() >= self.duration_secs + 0.15 {
                self.stop();
                return false;
            }
            return true;
        }
        false
    }
}

impl Drop for AudioPreviewPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

pub(crate) enum ReplayChange {
    Renamed,
    Exported(PathBuf),
    Archived(ArchivedReplay),
    Restored(PathBuf),
}

pub(crate) enum WorkerEvent {
    PresetReview(u64, Box<crate::preset_review::ReviewEvent>),
    ReplayListReady(Vec<ReplaySummary>),
    ReplayBackupDone(Result<(usize, PathBuf), String>),
    ReplayChangeDone(Result<ReplayChange, String>),
    HealthReady {
        gen: u64,
        report: CookedHealthReport,
    },
    AudioBnkIndexReady {
        gen: u64,
        cooked_dir: String,
        revision: u64,
        banks: Vec<BnkBankSummary>,
    },
    GameplaySfxCatalogReady {
        gen: u64,
        cooked_dir: String,
        revision: u64,
        entries: Vec<GameplaySfxEntry>,
    },
    AudioPkgBnkResolved {
        gen: u64,
        pkg_key: String,
        bnk_name: Option<String>,
    },
    AudioPreviewReady {
        gen: u64,
        key: String,
        stream_idx: usize,
        res: Result<(Vec<u8>, f32, Option<(String, String)>), String>,
    },
    CustomAudioLoaded {
        gen: u64,
        path: PathBuf,
        name: String,
        res: Result<(DecodedPcmAudio, Vec<u8>, f32), String>,
    },
    ColorProfileReady {
        gen: u64,
        pkg_key: String,
        profile: Option<ItemColorProfile>,
    },
    IconReady {
        cooked_dir_gen: u64,
        cache_key: String,
        rgba: RgbaImage,
    },
    CategorySyncDone {
        slot: String,
        local: usize,
        web: usize,
    },
    WorkshopCatalogDone(Result<Vec<OnlineWorkshopItem>, String>),
    WorkshopThumbDone {
        url: String,
        rgba: Option<RgbaImage>,
    },
    WorkshopDownloadProgress(WorkshopDownloadProgress),
    WorkshopDownloadDone(Result<(WorkshopMapEntry, Vec<String>), String>),
    WorkshopDeleteDone(Result<String, String>),
    WorkshopTexturesDone(Result<(usize, usize, usize, Vec<String>), String>),
    WorkshopLoadDone {
        success: bool,
        message: String,
        rec: Option<Box<ActiveSwapRecord>>,
        missing_deps: Vec<String>,
        workshop_map_id: Option<String>,
        installed_extras: Vec<String>,
    },
    UpdateCheckDone {
        manual: bool,
        res: Result<Option<ReleaseUpdateInfo>, String>,
    },
    UpdateDownloadProgress {
        downloaded: u64,
        total: Option<u64>,
    },
    UpdateDownloadDone(Result<PathBuf, String>),
    RlRestartDone(Result<String, String>),
    EpicAccountsLoaded {
        detected: bool,
        active: Option<EpicAuthInfo>,
        profiles: Vec<EpicAccountProfile>,
    },
    EpicAccountOpDone(Result<String, String>),
    WorkerPanicked(String),
    BackgroundFailed(BackgroundJob),
    OperationProgress {
        done: usize,
        total: usize,
        label: String,
    },
    OperationDone {
        success: bool,
        message: String,
        swapped_pkgs: Vec<ActiveSwapRecord>,
        cleared_pkgs: Vec<String>,
        studio_delta: Option<Box<StudioStateDelta>>,
    },
}


pub(crate) fn find_item_by_id_in_slots(slots: &HashMap<String, Vec<CatalogItem>>, id: i64) -> Option<CatalogItem> {
    slots.values().flatten().find(|it| it.id == id).cloned()
}

/// Inserts a cached key into `map` while maintaining bounded FIFO eviction without clearing hot items.
pub(crate) fn evict_fifo_insert<V>(map: &mut HashMap<String, V>, order: &mut VecDeque<String>, max_len: usize, key: String, val: V) {
    if !map.contains_key(&key) {
        while map.len() >= max_len {
            if let Some(old) = order.pop_front() {
                map.remove(&old);
            } else {
                map.clear();
                break;
            }
        }
        order.push_back(key.clone());
    }
    map.insert(key, val);
}

pub(crate) fn fmt_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", (n as f64) / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", (n as f64) / 1_000.0)
    } else {
        n.to_string()
    }
}

/// Runs `f` with an ASCII-lowercased `&str` using a stack buffer when `s.len() <= 128` (zero heap allocations).
#[inline]
pub(crate) fn with_ascii_lower<R>(s: &str, f: impl FnOnce(&str) -> R) -> R {
    if s.is_ascii() && s.len() <= 128 {
        let mut buf = [0u8; 128];
        for (dst, &b) in buf[..s.len()].iter_mut().zip(s.as_bytes()) {
            *dst = b.to_ascii_lowercase();
        }
        // SAFETY: `s` is ASCII and `to_ascii_lowercase` preserves valid ASCII UTF-8 bytes.
        let low = unsafe { std::str::from_utf8_unchecked(&buf[..s.len()]) };
        f(low)
    } else {
        let low = s.to_lowercase();
        f(&low)
    }
}

#[inline]
fn fold_latin_char(ch: char) -> Option<&'static str> {
    match ch {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => Some("a"),
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some("e"),
        'í' | 'ì' | 'î' | 'ï' | 'ı' | 'İ' | 'Í' | 'Ì' | 'Î' | 'Ï' => Some("i"),
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => Some("o"),
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => Some("u"),
        'ñ' | 'Ñ' => Some("n"),
        'ç' | 'Ç' => Some("c"),
        'ş' | 'Ş' => Some("s"),
        'ğ' | 'Ğ' => Some("g"),
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => Some("y"),
        'æ' | 'Æ' => Some("ae"),
        'œ' | 'Œ' => Some("oe"),
        'ß' => Some("ss"),
        '\u{2018}' | '\u{2019}' => Some("'"),
        '\u{201C}' | '\u{201D}' => Some("\""),
        _ => None,
    }
}

fn fold_into_stack_buf(s: &str, buf: &mut [u8; 256]) -> Option<usize> {
    let mut len = 0usize;
    for ch in s.chars() {
        if ch.is_ascii() {
            if len >= buf.len() {
                return None;
            }
            buf[len] = ch.to_ascii_lowercase() as u8;
            len += 1;
        } else if let Some(rep) = fold_latin_char(ch) {
            let rb = rep.as_bytes();
            if len + rb.len() > buf.len() {
                return None;
            }
            buf[len..len + rb.len()].copy_from_slice(rb);
            len += rb.len();
        } else {
            let mut tmp = [0u8; 4];
            for lc in ch.to_lowercase() {
                let enc = lc.encode_utf8(&mut tmp).as_bytes();
                if len + enc.len() > buf.len() {
                    return None;
                }
                buf[len..len + enc.len()].copy_from_slice(enc);
                len += enc.len();
            }
        }
    }
    Some(len)
}

fn fold_to_owned_search_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii() {
            out.push(ch.to_ascii_lowercase());
        } else if let Some(rep) = fold_latin_char(ch) {
            out.push_str(rep);
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

#[inline]
fn bytes_contains(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > hay.len() {
        return false;
    }
    let first = needle[0];
    let limit = hay.len() - needle.len();
    for i in 0..=limit {
        if hay[i] == first && hay[i + 1..i + needle.len()] == needle[1..] {
            return true;
        }
    }
    false
}

/// Zero-allocation case-insensitive (and Latin diacritic-folding) substring check against an
/// already-lowercased `needle_low`.
#[inline]
pub(crate) fn contains_case_insensitive_low(haystack: &str, needle_low: &str) -> bool {
    if needle_low.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_low.is_ascii() {
        let hb = haystack.as_bytes();
        let nb = needle_low.as_bytes();
        if nb.len() > hb.len() {
            return false;
        }
        let first = nb[0];
        let limit = hb.len() - nb.len();
        for i in 0..=limit {
            if hb[i].to_ascii_lowercase() == first
                && hb[i + 1..i + nb.len()].eq_ignore_ascii_case(&nb[1..])
            {
                return true;
            }
        }
        false
    } else {
        let mut hbuf = [0u8; 256];
        let mut nbuf = [0u8; 256];
        if let (Some(hl), Some(nl)) = (
            fold_into_stack_buf(haystack, &mut hbuf),
            fold_into_stack_buf(needle_low, &mut nbuf),
        ) {
            bytes_contains(&hbuf[..hl], &nbuf[..nl])
        } else {
            fold_to_owned_search_string(haystack).contains(&fold_to_owned_search_string(needle_low))
        }
    }
}

/// Checks whether a package is pinned in `favorite_pkgs` with zero heap allocations for ASCII package names.
#[inline]
pub(crate) fn is_pkg_fav_cached(pkg_name: &str, favorite_pkgs: &HashSet<String>) -> bool {
    if favorite_pkgs.is_empty() {
        return false;
    }
    with_ascii_lower(pkg_name, |low| favorite_pkgs.contains(low))
}

/// Checks whether a package has either an active swap record or a cached disk `.bak` entry in `health_bak_set`.
#[inline]
pub(crate) fn is_pkg_swapped_cached(
    pkg_name: &str,
    active_swaps: &HashMap<String, ActiveSwapRecord>,
    health_bak_set: &HashSet<String>,
) -> bool {
    with_ascii_lower(pkg_name, |low| {
        active_swaps.contains_key(low) || health_bak_set.contains(low)
    })
}

/// Checks whether a package has either an active swap record or a `.upk.bak` backup in `cooked_dir`.
/// Never decompresses `.upk` files on the UI thread (damaged borders are detected during background health scans).
pub(crate) fn is_pkg_swapped_in_state(pkg_name: &str, active_swaps: &HashMap<String, ActiveSwapRecord>, cooked_dir: &Path) -> bool {
    with_ascii_lower(pkg_name, |low| active_swaps.contains_key(low))
        || bak_path_for(&cooked_dir.join(pkg_name)).exists()
}

/// Filters catalog item indices by search query, optional Body hitbox, and optional Swapped-Only state.
pub(crate) fn filter_cosmetic_indices(
    list: &[CatalogItem],
    query_low: &str,
    hb_filter: Option<CarHitbox>,
    swapped_only: bool,
    active_swaps: &HashMap<String, ActiveSwapRecord>,
    cooked_dir: &Path,
) -> Vec<usize> {
    list.iter()
        .enumerate()
        .filter(|(_, it)| {
            let q_ok = query_low.is_empty()
                || contains_case_insensitive_low(&it.product, query_low)
                || contains_case_insensitive_low(&it.asset_package, query_low)
                || contains_case_insensitive_low(&it.asset_path, query_low);
            let hb_ok = hb_filter.map_or(true, |hb| body_hitbox_for_item(&it.product, &it.asset_package) == hb);
            let sw_ok = !swapped_only || is_pkg_swapped_in_state(&it.asset_package, active_swaps, cooked_dir);
            q_ok && hb_ok && sw_ok
        })
        .map(|(i, _)| i)
        .collect()
}

/// Filters and sorts online workshop map indices by query, 1-click availability, source, and sort order.
pub(crate) fn filter_sort_workshop_indices(
    items: &[OnlineWorkshopItem],
    query_low: &str,
    direct_only: bool,
    source_filter: usize,
    sort_mode: usize,
) -> Vec<usize> {
    let mut idxs: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let dir_ok = !direct_only || m.direct_download;
            let src_ok = match source_filter {
                1 => contains_case_insensitive_low(&m.source, "modify")
                    || contains_case_insensitive_low(&m.source, "bakkes"),
                2 => contains_case_insensitive_low(&m.source, "lethamyr"),
                3 => contains_case_insensitive_low(&m.source, "steam"),
                _ => true,
            };
            let q_ok = query_low.is_empty()
                || contains_case_insensitive_low(&m.name, query_low)
                || contains_case_insensitive_low(&m.source, query_low)
                || contains_case_insensitive_low(&m.short_desc, query_low);
            dir_ok && src_ok && q_ok
        })
        .map(|(i, _)| i)
        .collect();

    match sort_mode {
        1 => idxs.sort_by(|&a, &b| items[b].downloads.cmp(&items[a].downloads).then_with(|| a.cmp(&b))),
        2 => idxs.sort_by_cached_key(|&a| items[a].name.to_ascii_lowercase()),
        _ => {}
    }
    idxs
}

/// Stable-sorts `idxs` so items pinned in `favorite_pkgs` appear at the top of the list.
pub(crate) fn sort_cosmetic_indices_with_favorites(
    idxs: &mut [usize],
    list: &[CatalogItem],
    favorite_pkgs: &HashSet<String>,
) {
    if favorite_pkgs.is_empty() {
        return;
    }
    idxs.sort_by_key(|&i| {
        let is_fav = list
            .get(i)
            .map_or(false, |it| is_pkg_fav_cached(&it.asset_package, favorite_pkgs));
        (!is_fav, i)
    });
}

pub(crate) fn active_studio_dir() -> PathBuf {
    let d = get_appdata_dir().join("Active Studio");
    let _ = fs::create_dir_all(&d);
    d
}

pub(crate) fn decode_b64_png_to_rgba(b64: &str) -> Option<RgbaImage> {
    let raw = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
    image::load_from_memory(&raw).ok().map(|im| im.to_rgba8())
}

#[cfg(test)]
pub(crate) fn encode_rgba_to_b64_png(img: &RgbaImage) -> Option<String> {
    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut cursor, ImageFormat::Png)
        .ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(buf))
}

pub(crate) fn save_studio_png_file(filename: &str, img: &RgbaImage, max_dim: u32) -> Option<String> {
    let (w, h) = img.dimensions();
    let scaled = if w > max_dim || h > max_dim {
        image::DynamicImage::ImageRgba8(img.clone())
            .resize(max_dim, max_dim, FilterType::Lanczos3)
            .to_rgba8()
    } else {
        img.clone()
    };
    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    image::DynamicImage::ImageRgba8(scaled)
        .write_to(&mut cursor, ImageFormat::Png)
        .ok()?;
    // A previous loadout or undo step may still refer to the original image.
    let digest = rl_swapper::upk_engine::sha256_bytes(&buf);
    let name = format!("{}-{filename}", &digest[..20]);
    let path = active_studio_dir().join(&name);
    if fs::read(&path).as_deref().ok() != Some(buf.as_slice()) {
        atomic_write_bytes(&path, &buf).ok()?;
    }
    Some(name)
}

pub(crate) fn load_studio_png_b64(filename: &str) -> Result<String, String> {
    let bytes = fs::read(active_studio_dir().join(filename))
        .map_err(|e| format!("Cannot read Active Studio image {filename} · {e}"))?;
    image::load_from_memory(&bytes)
        .map_err(|_| format!("Damaged Active Studio image {filename}. Replace it before continuing."))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

pub(crate) fn load_studio_png_rgba(filename: &str) -> Option<RgbaImage> {
    image::open(active_studio_dir().join(filename))
        .ok()
        .map(|im| im.to_rgba8())
}

// ── Per-Preset Folder (`Downloads\RL Swapper\Presets\<Name>\`) & Custom Items Library ──

pub(crate) fn sanitize_folder_label(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('_').to_string();
    if trimmed.is_empty() {
        "Preset".into()
    } else {
        trimmed
    }
}

/// Exports a complete `LoadoutPreset` (swaps, decals, avatar, banner, ball, boost HUD, workshop, graphics)
/// into a single compressed `.rlpack` file ready to share on Discord.
pub(crate) fn export_rlpack_file(pr: &LoadoutPreset, dest: &Path) -> Result<(), String> {
    use std::io::Write;
    let json = serde_json::to_vec_pretty(pr).map_err(|e| format!("Serialize error: {e}"))?;
    let file = std::io::Cursor::new(Vec::new());
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zw.start_file("loadout.json", opts)
        .map_err(|e| format!("Zip write error: {e}"))?;
    zw.write_all(&json).map_err(|e| e.to_string())?;
    let archive = zw.finish().map_err(|e| format!("Finalize .rlpack failed: {e}"))?;
    atomic_write_bytes(dest, archive.get_ref())
}

/// Imports a `LoadoutPreset` from either a compressed `.rlpack` bundle or a raw `.json` file.
pub(crate) fn import_rlpack_or_json_file(src: &Path) -> Result<LoadoutPreset, String> {
    use std::io::Read;
    let raw = fs::read(src).map_err(|e| format!("Read failed: {e}"))?;
    // Check ZIP magic `PK\x03\x04` (`.rlpack`)
    if raw.starts_with(b"PK\x03\x04") {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(raw))
            .map_err(|e| format!("Invalid .rlpack archive: {e}"))?;
        let entry_name = if archive.index_for_name("loadout.json").is_some() {
            "loadout.json"
        } else if archive.index_for_name("preset.json").is_some() {
            "preset.json"
        } else {
            return Err("Archive does not contain loadout.json".to_string());
        };
        let mut entry = archive
            .by_name(entry_name)
            .map_err(|_| "Archive does not contain loadout.json".to_string())?;
        let mut txt = String::new();
        entry.read_to_string(&mut txt).map_err(|e| e.to_string())?;
        return serde_json::from_str::<LoadoutPreset>(&txt)
            .map_err(|e| format!("Invalid .rlpack loadout.json: {e}"));
    }
    let txt = String::from_utf8(raw).map_err(|_| "File is not valid UTF-8 JSON or .rlpack".to_string())?;
    serde_json::from_str::<LoadoutPreset>(&txt).map_err(|e| format!("Invalid preset JSON: {e}"))
}

pub(crate) fn preset_folder_for_name(name: &str) -> PathBuf {
    let root = get_presets_dir();
    let label = sanitize_folder_label(name);
    let old = root.join(&label);
    if label == name || fs::read(old.join("preset.json")).ok()
        .and_then(|bytes| serde_json::from_slice::<LoadoutPreset>(&bytes).ok())
        .is_some_and(|p| p.name.eq_ignore_ascii_case(name))
    {
        return old;
    }
    let digest = rl_swapper::upk_engine::sha256_bytes(name.to_ascii_lowercase().as_bytes());
    root.join(format!("{label}-{}", &digest[..16]))
}

pub(crate) fn preset_folder_key(name: &str) -> String {
    preset_folder_for_name(name).to_string_lossy().to_ascii_lowercase()
}

fn write_b64_png_to_path(b64: &str, dst: &Path) -> Option<()> {
    let raw = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
    image::load_from_memory(&raw).ok()?;
    atomic_write_bytes(dst, &raw).ok()
}

pub(crate) fn read_path_to_b64_png(p: &Path) -> Option<String> {
    if !p.is_file() {
        return None;
    }
    let bytes = fs::read(p).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Save only to a new folder or a known preset. Never adopt an unrelated directory.
pub(crate) fn save_preset_to_folder(pr: &LoadoutPreset) -> Option<PathBuf> {
    let dir = preset_folder_for_name(&pr.name);
    let created = match fs::create_dir(&dir) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
        Err(_) => return None,
    };
    let result = save_preset_in_folder(pr, &dir);
    if created && result.is_none() { let _ = fs::remove_dir(&dir); }
    result
}

static PRESET_WRITE_LOCK: Mutex<()> = Mutex::new(());

fn preset_images(pr: &LoadoutPreset) -> [(&'static str, Option<&str>); 11] {
    [
        ("decal_skin.png", pr.custom_decal.as_ref().and_then(|d| d.skin_png_b64.as_deref())),
        ("decal_base.png", pr.custom_decal.as_ref().and_then(|d| d.diffuse_base_png_b64.as_deref())),
        ("decal_mask.png", pr.custom_decal.as_ref().and_then(|d| d.mask_png_b64.as_deref())),
        ("pfp.png", pr.custom_pfp.as_ref().map(|p| p.image_png_b64.as_str())),
        ("banner.png", pr.custom_banner.as_ref().map(|b| b.image_png_b64.as_str())),
        ("ball_diffuse.png", pr.custom_ball.as_ref().map(|b| b.diffuse_png_b64.as_str())),
        ("ball_normal.png", pr.custom_ball.as_ref().and_then(|b| b.normal_png_b64.as_deref())),
        ("ball_mask.png", pr.custom_ball.as_ref().and_then(|b| b.mask_png_b64.as_deref())),
        ("flag.png", pr.custom_flag.as_ref().map(|f| f.image_png_b64.as_str())),
        ("loading.png", pr.custom_loading.as_ref().map(|l| l.image_png_b64.as_str())),
        ("sky.png", pr.custom_sky.as_ref().map(|s| s.image_png_b64.as_str())),
    ]
}

/// Only files referenced by the previous preset belong to it. A user may
/// also have drafts, notes or a different image with a standard file name.
fn preset_files(pr: &LoadoutPreset) -> Vec<&'static str> {
    let mut files: Vec<_> = preset_images(pr).into_iter()
        .filter_map(|(name, data)| data.map(|_| name)).collect();
    if pr.workshop_map_id.is_some() { files.push("workshop_preview.png"); }
    files
}

fn existing_preset(dir: &Path) -> Option<LoadoutPreset> {
    let p = dir.join("preset.json");
    if !p.symlink_metadata().ok()?.is_file() { return None; }
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

/// Stage every managed file first, then publish the metadata last. A failed
/// rename rolls back earlier moves without touching the user's other files.
pub(crate) fn save_preset_in_folder(pr: &LoadoutPreset, dir: &Path) -> Option<PathBuf> {
    let _guard = PRESET_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !dir.symlink_metadata().ok()?.is_dir() { return None; }
    let previous = if fs::read_dir(dir).ok()?.next().is_some() {
        let old = existing_preset(dir)?;
        if !old.name.eq_ignore_ascii_case(&pr.name) { return None; }
        Some(old)
    } else {
        None
    };
    let staged = tempfile::Builder::new().prefix(".saving-").tempdir_in(dir).ok()?;
    let next = staged.path();
    let images = preset_images(pr);
    for (name, data) in images {
        if let Some(b64) = data { write_b64_png_to_path(b64, &next.join(name))?; }
    }
    if let Some(map) = pr.workshop_map_id.as_deref().and_then(find_library_map_by_id_or_slug) {
        if let Some(thumb) = map.thumb_file_rel {
            let path = get_workshop_library_dir().join(map.id).join(thumb);
            if path.is_file() { fs::copy(path, next.join("workshop_preview.png")).ok()?; }
        }
    }
    let json = serde_json::to_vec_pretty(pr).ok()?;
    atomic_write_bytes(&next.join("preset.json"), &json).ok()?;
    commit_preset_files(dir, staged, previous.as_ref(), Some(pr))?;
    Some(dir.to_path_buf())
}

/// Returns true if the user's other files kept the folder open.
pub(crate) fn delete_preset_files(name: &str) -> Result<bool, String> {
    let _guard = PRESET_WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = preset_folder_for_name(name);
    let meta = match dir.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        result => result.map_err(|e| e.to_string())?,
    };
    let previous = meta.is_dir().then(|| existing_preset(&dir)).flatten()
        .filter(|pr| pr.name == name)
        .ok_or("Preset folder changed or unreadable. Nothing deleted.")?;
    let staged = tempfile::Builder::new().prefix(".deleting-").tempdir_in(&dir)
        .map_err(|e| e.to_string())?;
    commit_preset_files(&dir, staged, Some(&previous), None)
        .ok_or("Could not remove the preset. Check the folder and file permissions.")?;
    Ok(fs::remove_dir(&dir).is_err())
}

fn commit_preset_files(
    dir: &Path, staged: tempfile::TempDir, previous: Option<&LoadoutPreset>, new: Option<&LoadoutPreset>,
) -> Option<()> {
    let next = staged.path();
    let old = next.join("previous");
    fs::create_dir(&old).ok()?;
    let mut owned = previous.map(preset_files).unwrap_or_default();
    let mut names = owned.clone();
    if previous.is_some() { owned.push("preset.json"); }
    for file in new.map(preset_files).unwrap_or_default() {
        if !names.contains(&file) { names.push(file); }
    }
    names.push("preset.json");
    let mut moved = Vec::new();
    let result = (|| -> std::io::Result<()> {
        for name in names {
            let dest = dir.join(name);
            let backup = old.join(name);
            let source = next.join(name);
            let existing = match dest.symlink_metadata() {
                Ok(meta) => Some(meta),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            if let Some(meta) = existing {
                if !owned.contains(&name) || !meta.is_file() {
                    return Err(std::io::Error::other(format!("Not a preset file: {name}")));
                }
                fs::rename(&dest, &backup)?;
                moved.push((backup, dest.clone()));
            }
            if source.try_exists()? {
                fs::rename(&source, &dest)?;
                moved.push((dest, source));
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let mut recovered = true;
        for (from, to) in moved.into_iter().rev() {
            if fs::rename(from, to).is_err() { recovered = false; }
        }
        // On a second disk error keep the original bytes for manual recovery.
        if !recovered { let _ = staged.keep(); }
        return None;
    }
    Some(())
}

/// Loads a `LoadoutPreset` from `Downloads\RL Swapper\Presets\<Name>\`, automatically picking up
/// any edits made directly to the `.png` files inside that preset folder.
pub(crate) fn load_preset_from_folder(dir: &Path) -> Option<LoadoutPreset> {
    let json_p = dir.join("preset.json");
    let txt = fs::read_to_string(&json_p).ok()?;
    let mut pr: LoadoutPreset = serde_json::from_str(&txt).ok()?;

    if let Some(ref mut dec) = pr.custom_decal {
        if dec.skin_png_b64.is_some() {
            if let Some(b64) = read_path_to_b64_png(&dir.join("decal_skin.png")) {
                dec.skin_png_b64 = Some(b64);
            }
        }
        if dec.diffuse_base_png_b64.is_some() {
            if let Some(b64) = read_path_to_b64_png(&dir.join("decal_base.png")) {
                dec.diffuse_base_png_b64 = Some(b64);
            }
        }
        if dec.mask_png_b64.is_some() {
            if let Some(b64) = read_path_to_b64_png(&dir.join("decal_mask.png")) {
                dec.mask_png_b64 = Some(b64);
            }
        }
    }
    if let Some(ref mut pfp) = pr.custom_pfp {
        if let Some(b64) = read_path_to_b64_png(&dir.join("pfp.png")) {
            pfp.image_png_b64 = b64;
        }
    }
    if let Some(ref mut ban) = pr.custom_banner {
        if let Some(b64) = read_path_to_b64_png(&dir.join("banner.png")) {
            ban.image_png_b64 = b64;
        }
    }
    if let Some(ref mut ball) = pr.custom_ball {
        if let Some(b64) = read_path_to_b64_png(&dir.join("ball_diffuse.png")) {
            ball.diffuse_png_b64 = b64;
        }
        if ball.normal_png_b64.is_some() {
            if let Some(b64) = read_path_to_b64_png(&dir.join("ball_normal.png")) {
                ball.normal_png_b64 = Some(b64);
            }
        }
        if ball.mask_png_b64.is_some() {
            if let Some(b64) = read_path_to_b64_png(&dir.join("ball_mask.png")) {
                ball.mask_png_b64 = Some(b64);
            }
        }
    }
    if let Some(ref mut fl) = pr.custom_flag {
        if let Some(b64) = read_path_to_b64_png(&dir.join("flag.png")) {
            fl.image_png_b64 = b64;
        }
    }
    if let Some(ref mut ld) = pr.custom_loading {
        if let Some(b64) = read_path_to_b64_png(&dir.join("loading.png")) {
            ld.image_png_b64 = b64;
        }
    }
    if let Some(ref mut sk) = pr.custom_sky {
        if let Some(b64) = read_path_to_b64_png(&dir.join("sky.png")) {
            sk.image_png_b64 = b64;
        }
    }
    Some(pr)
}

pub(crate) fn load_all_presets_from_hub() -> Vec<LoadoutPreset> {
    let mut map: Vec<LoadoutPreset> = Vec::new();
    let presets_root = get_presets_dir();
    if let Ok(entries) = fs::read_dir(&presets_root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Some(pr) = load_preset_from_folder(&p) {
                    if !map.iter().any(|x| x.name.eq_ignore_ascii_case(&pr.name)) {
                        map.push(pr);
                    }
                }
            }
        }
    }

    // One-time migration of legacy presets from `presets_v4.json` into per-preset folders.
    // Once migrated (marker file exists), manually deleted preset folders are never resurrected.
    let migrated_marker = presets_root.join(".migrated_v4");
    if !migrated_marker.exists() {
        let mut complete = true;
        match fs::read_to_string(presets_file_path()) {
            Ok(raw) => match serde_json::from_str::<Vec<LoadoutPreset>>(&raw) {
                Ok(list) => {
                    for pr in list {
                        if !map.iter().any(|x| x.name.eq_ignore_ascii_case(&pr.name)) {
                            let folder = preset_folder_for_name(&pr.name);
                            if folder.join("preset.json").exists() || save_preset_to_folder(&pr).is_none() {
                                complete = false;
                            }
                            map.push(pr);
                        }
                    }
                }
                Err(_) => complete = false,
            },
            Err(e) => complete = e.kind() == std::io::ErrorKind::NotFound,
        }
        if complete {
            let _ = atomic_write_bytes(&migrated_marker, b"v4");
        }
    }
    map
}

pub(crate) fn save_custom_image_to_library(category: &str, label: &str, img: &RgbaImage) -> Option<PathBuf> {
    let dir = get_custom_items_dir(category);
    let base = sanitize_folder_label(
        Path::new(label)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(label),
    );
    let dst = dir.join(format!("{}.png", base));
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).ok()?;
    atomic_write_bytes(&dst, png.get_ref()).ok()?;
    Some(dst)
}

pub(crate) fn list_saved_custom_images(category: &str) -> Vec<(String, PathBuf)> {
    let dir = get_custom_items_dir(category);
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()).unwrap_or("").eq_ignore_ascii_case("png") {
                let nm = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                out.push((nm, p));
            }
        }
    }
    out.sort_by_cached_key(|a| a.0.to_ascii_lowercase());
    out
}

pub(crate) fn save_custom_decal_to_library(pack: &AlphaConsoleDecalPack, car_label: &str) {
    let root = get_custom_items_dir("Decals");
    let sub = root.join(sanitize_folder_label(&pack.name));
    if fs::create_dir_all(&sub).is_err() {
        return;
    }
    if let Some(ref im) = pack.skin_img {
        let _ = im.save(sub.join("skin.png"));
    }
    if let Some(ref im) = pack.diffuse_base_img {
        let _ = im.save(sub.join("diffuse_base.png"));
    }
    if let Some(ref im) = pack.mask_img {
        let _ = im.save(sub.join("mask.png"));
    }
    let meta = serde_json::json!({
        "name": pack.name,
        "car_label": car_label,
        "body_id": pack.body_id,
        "skin_id": pack.skin_id,
    });
    let _ = fs::write(sub.join("decal_meta.json"), serde_json::to_string_pretty(&meta).unwrap_or_default());
}

pub(crate) fn list_saved_custom_decals() -> Vec<(String, PathBuf)> {
    let root = get_custom_items_dir("Decals");
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && (p.join("skin.png").is_file() || p.join("diffuse_base.png").is_file()) {
                let nm = e.file_name().to_string_lossy().to_string();
                out.push((nm, p));
            }
        }
    }
    out.sort_by_cached_key(|a| a.0.to_ascii_lowercase());
    out
}

pub(crate) fn save_custom_ball_to_library(pack: &AlphaConsoleBallPack) {
    let root = get_custom_items_dir("Balls");
    let sub = root.join(sanitize_folder_label(&pack.name));
    if fs::create_dir_all(&sub).is_err() {
        return;
    }
    let _ = pack.diffuse_img.save(sub.join("diffuse.png"));
    if let Some(ref im) = pack.normal_img {
        let _ = im.save(sub.join("normal.png"));
    }
    if let Some(ref im) = pack.mask_img {
        let _ = im.save(sub.join("mask.png"));
    }
}

/// Publish a completed clip without overwriting an unrelated library file.
pub(crate) fn store_audio_clip(label: &str, ext: &str, raw: &[u8]) -> Result<PathBuf, String> {
    if raw.is_empty() { return Err("Audio clip is empty".into()); }
    let dir = get_custom_items_dir("Audio");
    let base = sanitize_folder_label(label);
    let digest = rl_swapper::upk_engine::sha256_bytes(raw);
    let candidate = dir.join(format!("{base}.{ext}"));
    let fallback = dir.join(format!("{base}-{}.{ext}", &digest[..16]));
    for dst in [candidate, fallback] {
        if dst.try_exists().map_err(|e| e.to_string())? {
            if sha256_file_meta(&dst)?.0 == digest { return Ok(dst); }
            continue;
        }
        let temp = dir.join(format!(".{}-{}-{}.tmp", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), &digest[..16]));
        atomic_write_bytes(&temp, raw)?;
        let result = rl_swapper::upk_engine::publish_new_file(&temp, &dst);
        let _ = fs::remove_file(&temp);
        match result {
            Ok(()) => return Ok(dst),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not save audio: {e}")),
        }
    }
    Err("Audio name already taken by another clip".into())
}

pub(crate) fn save_custom_audio_to_library(src: &Path) -> Result<PathBuf, String> {
    if src.parent() == Some(get_custom_items_dir("Audio").as_path()) { return Ok(src.to_owned()); }
    let label = src.file_stem().and_then(|s| s.to_str()).unwrap_or("custom_sound");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("wav");
    store_audio_clip(label, ext, &fs::read(src).map_err(|e| e.to_string())?)
}

pub(crate) fn list_saved_custom_audio() -> Vec<(String, PathBuf)> {
    let dir = get_custom_items_dir("Audio");
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "wav" | "mp3" | "ogg" | "flac" | "wem") {
                let nm = e.file_name().to_string_lossy().to_string();
                out.push((nm, p));
            }
        }
    }
    out.sort_by_cached_key(|a| a.0.to_ascii_lowercase());
    out
}

pub(crate) fn list_saved_custom_balls() -> Vec<(String, PathBuf)> {
    let root = get_custom_items_dir("Balls");
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && p.join("diffuse.png").is_file() {
                let nm = e.file_name().to_string_lossy().to_string();
                out.push((nm, p));
            }
        }
    }
    out.sort_by_cached_key(|a| a.0.to_ascii_lowercase());
    out
}

pub(crate) fn format_preset_summary(pr: &LoadoutPreset) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !pr.item_swaps.is_empty() {
        let preview: Vec<String> = pr
            .item_swaps
            .iter()
            .take(3)
            .map(|r| match &r.paint_name {
                Some(pn) => format!("{} [{}]", r.donor_desc, pn),
                None => r.donor_desc.clone(),
            })
            .collect();
        parts.push(format!("{} swaps ({})", pr.item_swaps.len(), preview.join(", ")));
    }
    if let Some(ref d) = pr.custom_decal {
        parts.push(format!("Decal: {}", d.target_desc));
    }
    if let Some(ref p) = pr.custom_pfp {
        parts.push(format!("PFP: {}", p.border_desc));
    }
    if let Some(ref b) = pr.custom_banner {
        parts.push(format!("Banner: {}", b.banner_desc));
    }
    if pr.custom_ball.is_some() {
        parts.push("Custom Ball".into());
    }
    if pr.custom_hud.is_some() {
        parts.push("Custom HUD".into());
    }
    if pr.workshop_map_id.is_some() {
        parts.push("Workshop".into());
    }
    if pr.custom_sky.is_some() {
        parts.push("Sky".into());
    }
    if pr.custom_flag.is_some() {
        parts.push("Flag".into());
    }
    if pr.custom_loading.is_some() {
        parts.push("Loading".into());
    }
    if !pr.custom_audio.is_empty() {
        parts.push(format!("{} Custom Audio", pr.custom_audio.len()));
    }
    if pr.graphics_cfg.is_some() {
        parts.push("Graphics".into());
    }
    if pr.input_cfg.is_some() {
        parts.push("Controls".into());
    }
    if pr.text_edits.is_some() {
        parts.push("Text".into());
    }
    if parts.is_empty() {
        format!("Empty preset · {}", pr.created_at)
    } else {
        format!("{} · {}", parts.join(" · "), pr.created_at)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DroppedFileKind {
    WorkshopMap,
    PresetJson,
    DecalOrBallPack,
    ImageAsset,
    Unsupported,
}

/// Classifies an OS-dropped file path by extension and container headers for automatic routing.
pub(crate) fn classify_dropped_file(path: &Path) -> DroppedFileKind {
    if path.is_dir() {
        return DroppedFileKind::DecalOrBallPack;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "udk" | "upk" => DroppedFileKind::WorkshopMap,
        "png" | "jpg" | "jpeg" | "webp" => DroppedFileKind::ImageAsset,
        "rldecal" => DroppedFileKind::DecalOrBallPack,
        "rlpack" => DroppedFileKind::PresetJson,
        "json" => {
            if let Ok(txt) = fs::read_to_string(path) {
                if serde_json::from_str::<LoadoutPreset>(&txt).is_ok() {
                    return DroppedFileKind::PresetJson;
                }
            }
            DroppedFileKind::DecalOrBallPack
        }
        "zip" => {
            if let Ok(file) = fs::File::open(path) {
                if let Ok(mut archive) = zip::ZipArchive::new(file) {
                    for i in 0..archive.len() {
                        if let Ok(entry) = archive.by_index(i) {
                            let low = entry.name().to_ascii_lowercase();
                            if low.ends_with(".udk") || low.ends_with(".upk") {
                                return DroppedFileKind::WorkshopMap;
                            }
                        }
                    }
                }
            }
            DroppedFileKind::DecalOrBallPack
        }
        _ => DroppedFileKind::Unsupported,
    }
}

pub(crate) fn detect_cooked_dir_checked() -> Option<PathBuf> {
    if let Some(inst) = discover_rl_installations().into_iter().next() {
        return Some(inst.cooked_dir);
    }
    for c in [
        r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole",
        r"C:\Program Files (x86)\Steam\steamapps\common\rocketleague\TAGame\CookedPCConsole",
        r"D:\Epic Games\rocketleague\TAGame\CookedPCConsole",
        r"D:\SteamLibrary\steamapps\common\rocketleague\TAGame\CookedPCConsole",
        r"E:\Epic Games\rocketleague\TAGame\CookedPCConsole",
        r"E:\SteamLibrary\steamapps\common\rocketleague\TAGame\CookedPCConsole",
    ] {
        let p = PathBuf::from(c);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

pub(crate) fn detect_default_cooked_dir() -> String {
    detect_cooked_dir_checked()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| r"C:\Program Files\Epic Games\rocketleague\TAGame\CookedPCConsole".to_string())
}

pub(crate) fn state_file_path() -> PathBuf {
    get_config_dir().join("state.json")
}

pub(crate) fn presets_file_path() -> PathBuf {
    get_config_dir().join("presets_v4.json")
}

