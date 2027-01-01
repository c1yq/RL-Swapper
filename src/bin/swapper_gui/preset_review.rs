//! Preset review. File I/O is confined to the scan, save and apply workers.
use crate::*;
use std::collections::BTreeMap;
use std::time::SystemTime;

mod dialog;
#[cfg(test)]
mod regression;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub(super) enum Source {
    Saved(String),
    Import(PathBuf),
}

impl Source {
    fn imported(&self) -> bool {
        matches!(self, Self::Import(_))
    }

    fn load(&self) -> Result<LoadoutPreset, String> {
        let mut preset = match self {
            Self::Import(path) => import_rlpack_or_json_file(path)?,
            Self::Saved(name) => load_preset_from_folder(&preset_folder_for_name(name))
                .filter(|pr| pr.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    format!("Cannot read preset '{name}'. Check its folder and try again.")
                })?,
        };
        // Direct paths belong exclusively to an in-process Re-Apply All snapshot.
        for clip in &mut preset.custom_audio {
            clip.source_file = None;
        }
        Ok(preset)
    }
}

fn fingerprint(pr: &LoadoutPreset) -> Result<String, String> {
    let json = serde_json::to_vec(pr).map_err(|e| e.to_string())?;
    Ok(rl_swapper::upk_engine::sha256_bytes(&json))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FileState {
    Missing,
    Unreadable,
    Present {
        bytes: u64,
        modified: SystemTime,
        readonly: bool,
        digest: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Watch(BTreeMap<PathBuf, FileState>);

impl Watch {
    fn read(path: &Path) -> FileState {
        let m = match path.metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileState::Missing,
            Err(_) => return FileState::Unreadable,
        };
        let Ok(modified) = m.modified() else {
            return FileState::Unreadable;
        };
        // Editors and sync tools may preserve the original timestamp and length.
        // Keep the large game archives on the existing metadata + writer checks.
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let digest = if m.is_file()
            && (m.len() <= 256 * 1024 || matches!(ext.as_str(), "ini" | "swapper-bak"))
        {
            let Ok((hash, _, _)) = sha256_file_meta(path) else {
                return FileState::Unreadable;
            };
            Some(hash)
        } else {
            None
        };
        FileState::Present {
            bytes: m.len(),
            modified,
            readonly: m.permissions().readonly(),
            digest,
        }
    }

    fn add(&mut self, p: &Path) {
        self.0.entry(p.to_owned()).or_insert_with(|| Self::read(p));
    }

    fn check(&self) -> Result<(), String> {
        for (path, old) in &self.0 {
            if matches!(old, FileState::Unreadable) || *old != Self::read(path) {
                return Err(format!(
                    "{} changed. Review again before applying.",
                    path.display()
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Part {
    Item(usize),
    Decal,
    Avatar,
    Banner,
    Ball,
    Hud,
    Graphics,
    Controls,
    Flag,
    Loading,
    Sky,
    Bank(String),
    Text,
    Workshop,
}

#[derive(Debug)]
struct Choice {
    part: Part,
    label: String,
    current: String,
    proposed: String,
    targets: Vec<String>,
    details: Vec<String>,
    issue: Option<String>,
    missing: Vec<String>,
    checked: bool,
    watch: Watch,
}

fn filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':', '\0'])
        && Path::new(name).file_name().is_some_and(|f| f == name)
}

fn item_desc(r: &ActiveSwapRecord) -> String {
    let name = if r.donor_desc.trim().is_empty() {
        &r.donor_pkg
    } else {
        &r.donor_desc
    };
    if r.strip_paint {
        format!("{name} (unpainted)")
    } else if let Some(p) = r.paint_name.as_ref().or(r.paint_hex.as_ref()) {
        format!("{name} · {p}")
    } else {
        name.clone()
    }
}

impl Choice {
    fn new(part: Part, label: &str, current: &str, proposed: &str) -> Self {
        Self {
            part,
            label: label.into(),
            current: current.into(),
            proposed: proposed.into(),
            targets: vec![],
            details: vec![],
            issue: None,
            missing: vec![],
            checked: false,
            watch: Watch::default(),
        }
    }

    fn fail(&mut self, msg: impl Into<String>) {
        self.issue.get_or_insert_with(|| msg.into());
    }

    fn package(&mut self, dir: &Path, name: &str, donor: bool) {
        let lower = name.to_ascii_lowercase();
        let valid_type = match self.part {
            Part::Item(_) => lower.ends_with(".upk") || lower.ends_with(".bnk"),
            Part::Bank(_) => lower.ends_with(".bnk"),
            Part::Text => lower.starts_with("coalesced_") && lower.ends_with(".bin"),
            _ => lower.ends_with(".upk"),
        };
        if !filename(name) || !valid_type {
            self.fail(format!("Invalid package name '{name}'"));
            return;
        }
        if donor {
            self.details.push(format!("Source · {name}"));
        } else {
            self.targets.push(name.to_string());
        }
        let path = dir.join(name);
        self.watch.add(&path);
        self.watch.add(&bak_path_for(&path));
        if path.is_file() {
            if fs::File::open(&path).is_err() {
                self.fail(format!(
                    "Cannot read {name}. Close other apps using this file and refresh."
                ));
            }
        } else {
            if path.exists() {
                self.fail(format!("Not a file · {name}"));
            } else {
                self.missing.push(name.into());
            }
        }
    }

    fn image(&mut self, value: &str, label: &str) {
        if decode_b64_png_to_rgba(value).is_none() {
            self.fail(format!(
                "Invalid {label} image. Replace the image or skip this choice."
            ));
        }
    }

    fn ini(&mut self, path: Option<PathBuf>, backup: fn(&Path) -> PathBuf) {
        let Some(p) = path else {
            self.fail("Cannot locate the Rocket League config folder");
            return;
        };
        let bak = backup(&p);
        self.watch.add(&rl_swapper::ini_backup::receipt_path(&bak));
        if let Err(e) = rl_swapper::ini_backup::validate_existing(&p, &bak) {
            self.fail(e);
        }
        if self.part == Part::Controls && !p.is_file() {
            self.fail(
                "TAInput.ini is missing. Launch Rocket League once, then close it and refresh.",
            );
        }
        self.targets.push(
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        );
        for path in [&p, &bak] {
            self.watch.add(path);
            if path.is_file() {
                if path == &p {
                    if let Err(e) = rl_swapper::graphics_ini::validate_editable_ini(path) {
                        self.fail(e);
                    }
                }
            } else if path.exists() {
                self.fail(format!("Expected a file at {}", path.display()));
            }
        }
        if p.parent()
            .is_some_and(|parent| parent.exists() && !parent.is_dir())
        {
            self.fail("Invalid Rocket League config folder");
        }
    }

    fn blocker(&self, reset: Option<&Reset>) -> Option<String> {
        self.issue.clone().or_else(|| {
            self.missing
                .iter()
                .find(|name| {
                    !reset.is_some_and(|r| r.restore.iter().any(|s| s.eq_ignore_ascii_case(name)))
                })
                .map(|name| format!("Missing {name}. Verify game files or skip this choice."))
        })
    }
}

fn filenames(dir: &Path) -> Vec<String> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    files
}

fn workshop_choice(dir: &Path, id: &str) -> Choice {
    let mut row = Choice::new(Part::Workshop, "Workshop", "Underpass", id);
    row.package(dir, WORKSHOP_SAFE_SLOT, false);
    let Some(entry) = find_library_map_by_id_or_slug(id) else {
        row.fail(format!(
            "Map '{id}' is missing. Import it in Workshop or skip this choice."
        ));
        return row;
    };
    if !filename(&entry.id)
        || !filename(&entry.map_file_rel)
        || entry.extra_files_rel.iter().any(|s| !filename(s))
    {
        row.fail("Invalid Workshop library entry");
        return row;
    }
    row.proposed = entry.name;
    let library = get_workshop_library_dir().join(entry.id);
    let path = library.join(entry.map_file_rel);
    row.watch.add(&path);
    row.watch.add(&library.join("workshop.json"));
    if let Err(e) = rl_swapper::workshop::validate_workshop_map(&path) {
        row.fail(e);
        return row;
    }
    let textures = rl_swapper::workshop::get_workshop_textures_dir();
    row.watch.add(dir);
    // The map loader also installs bundled and cached files that aren't present yet.
    let mut supplied = HashSet::new();
    for extra in &entry.extra_files_rel {
        let source = library.join(extra);
        row.watch.add(&source);
        supplied.insert(extra.to_ascii_lowercase());
        if !source.is_file() {
            row.fail(format!("Missing map dependency {extra}"));
        }
        if !dir.join(extra).exists() {
            row.targets.push(extra.clone());
        }
    }
    for file in walkdir::WalkDir::new(&textures)
        .max_depth(3)
        .into_iter()
        .flatten()
    {
        if file.file_type().is_dir() {
            row.watch.add(file.path());
            continue;
        }
        let name = file.file_name().to_string_lossy();
        let key = name.to_ascii_lowercase();
        if file.file_type().is_file()
            && (key.ends_with(".upk") || key.ends_with(".tfc"))
            && supplied.insert(key)
            && !dir.join(name.as_ref()).exists()
        {
            row.watch.add(file.path());
            row.targets.push(name.into_owned());
        }
    }
    for dep in scan_upk_external_dependencies(&path, dir) {
        if !filename(&dep) {
            row.fail("Invalid map dependency");
            break;
        }
        if !supplied.contains(&dep.to_ascii_lowercase()) {
            row.fail(format!("Missing {dep}. Install Workshop textures first."));
        }
    }
    row.details
        .push("Also installs available Workshop textures".into());
    row
}

fn choices(
    pr: &LoadoutPreset,
    dir: &Path,
    active: &HashMap<String, ActiveSwapRecord>,
) -> Vec<Choice> {
    let mut rows = Vec::new();
    for (i, r) in pr.item_swaps.iter().enumerate() {
        let slot = r.slot.trim();
        let audio = r.kind == "AUDIO"
            || matches!(
                slot.to_ascii_lowercase().as_str(),
                "engine audio"
                    | "engineaudio"
                    | "player anthem"
                    | "anthem"
                    | "announcer"
                    | "crowd_ui"
                    | "gameplay"
            )
            || r.target_pkg.to_ascii_lowercase().ends_with(".bnk");
        let label = if r.kind == "AUDIO" {
            "Audio"
        } else if slot.is_empty() {
            "Item"
        } else {
            slot
        };
        let mut row = Choice::new(Part::Item(i), label, &r.target_desc, &item_desc(r));
        if !matches!(r.kind.as_str(), "ITEM" | "PAINT" | "AUDIO") {
            row.fail(format!("Unsupported swap type '{}'", r.kind));
        }
        if !audio && !r.target_pkg.to_ascii_lowercase().ends_with(".upk") {
            row.fail("A cosmetic requires a .upk target");
        }
        row.package(dir, &r.donor_pkg, true);
        row.package(dir, &r.target_pkg, false);
        row.checked = !audio && row.blocker(None).is_none();
        rows.push(row);
    }
    if let Some(d) = &pr.custom_decal {
        let mut row = Choice::new(Part::Decal, "Decal", &d.target_desc, &d.name);
        row.package(dir, &d.target_pkg, false);
        if let Some(name) = d.preferred_donor_pkg.as_deref().filter(|s| !s.is_empty()) {
            row.package(dir, name, true);
        }
        if d.skin_png_b64.is_none() && d.diffuse_base_png_b64.is_none() {
            row.fail("Missing decal image");
        }
        for b64 in [&d.skin_png_b64, &d.diffuse_base_png_b64, &d.mask_png_b64]
            .into_iter()
            .flatten()
        {
            row.image(b64, "decal");
        }
        rows.push(row);
    }
    if let Some(p) = &pr.custom_pfp {
        let mut row = Choice::new(Part::Avatar, "Avatar", &p.border_desc, "Custom avatar");
        row.package(dir, &p.border_pkg, false);
        row.image(&p.image_png_b64, "avatar");
        rows.push(row);
    }
    if let Some(p) = &pr.custom_banner {
        let mut row = Choice::new(Part::Banner, "Banner", &p.banner_desc, "Custom banner");
        row.package(dir, &p.banner_pkg, false);
        row.image(&p.image_png_b64, "banner");
        rows.push(row);
    }
    if let Some(b) = &pr.custom_ball {
        let mut row = Choice::new(Part::Ball, "Match ball", "Default", &b.name);
        row.watch.add(dir);
        row.package(dir, "GameInfo_Soccar_SF.upk", false);
        for pkg in rl_swapper::studio_builders::ball_extra_packages(dir, b.include_mutators) {
            row.package(dir, &pkg, false);
        }
        row.image(&b.diffuse_png_b64, "ball");
        for img in [&b.normal_png_b64, &b.mask_png_b64].into_iter().flatten() {
            row.image(img, "ball");
        }
        rows.push(row);
    }
    if let Some(h) = &pr.custom_hud {
        let mut row = Choice::new(Part::Hud, "Boost meter", "Default", &h.preset_name);
        for pkg in HUD_PACKAGES {
            row.watch.add(&dir.join(pkg));
            if dir.join(pkg).is_file() {
                row.package(dir, pkg, false);
            }
        }
        if row.targets.is_empty() {
            row.fail("No boost meter packages installed");
        }
        rows.push(row);
    }
    if let Some(g) = &pr.graphics_cfg {
        let live = read_current_graphics_settings();
        let current = live
            .as_ref()
            .map(|(cfg, _, _)| format!("{}% scale", cfg.screen_percentage))
            .unwrap_or_else(|| "New config".into());
        let mut row = Choice::new(
            Part::Graphics,
            "Graphics",
            &current,
            &format!("{} · {}% scale", g.preset_label, g.screen_percentage),
        );
        row.ini(ta_system_settings_path(), ta_system_settings_bak_path);
        if let Some(p) = ta_system_settings_path() {
            let text = read_ini_text_lossy(&p).unwrap_or_default();
            for diff in compute_graphics_ini_diff_from_text(&text, g) {
                if diff.changed {
                    row.details
                        .push(format!("{} · {} → {}", diff.key, diff.current, diff.next));
                }
            }
        }
        rows.push(row);
    }
    if let Some(c) = &pr.input_cfg {
        let live = read_current_input_settings();
        let current = live
            .as_ref()
            .map(|(cfg, _, _)| format!("{} deadzone", cfg.trigger_deadzone))
            .unwrap_or_else(|| "Unavailable".into());
        let mut row = Choice::new(
            Part::Controls,
            "Controls",
            &current,
            &format!("{} deadzone", c.trigger_deadzone),
        );
        row.ini(ta_input_ini_path(), ta_input_bak_path);
        let before = live.map(|v| v.0).unwrap_or_default();
        row.details.extend([
            format!("Swivel scale · {} → {}", before.look_scale, c.look_scale),
            format!("Tap time · {} → {}", before.tap_time, c.tap_time),
            format!(
                "Double tap · {} → {}",
                before.double_tap_time, c.double_tap_time
            ),
            format!(
                "Raw mouse · {} → {}",
                before.raw_mouse_input, c.raw_mouse_input
            ),
        ]);
        rows.push(row);
    }
    if let Some(f) = &pr.custom_flag {
        let mut row = Choice::new(Part::Flag, "Flag", &f.antenna_desc, "Custom flag");
        row.package(dir, &f.antenna_pkg, false);
        row.image(&f.image_png_b64, "flag");
        rows.push(row);
    }
    if let Some(l) = &pr.custom_loading {
        let mut row = Choice::new(
            Part::Loading,
            "Loading screen",
            &l.target_desc,
            "Custom image",
        );
        if l.target_pkg == "__ALL_MAP_IMAGES__" {
            row.watch.add(dir);
            for pkg in filenames(dir) {
                let key = pkg.to_ascii_lowercase();
                if key == "gfx_loadingscreen_sf.upk" || key.ends_with("_mapimage_sf.upk") {
                    row.package(dir, &pkg, false);
                }
            }
            if row.targets.is_empty() {
                row.fail("No map images installed");
            }
        } else {
            row.package(dir, &l.target_pkg, false);
        }
        row.image(&l.image_png_b64, "loading screen");
        rows.push(row);
    }
    if let Some(s) = &pr.custom_sky {
        let mut row = Choice::new(
            Part::Sky,
            "Skybox",
            &format!("{} arenas", s.target_pkgs.len()),
            &s.label,
        );
        if s.target_pkgs.is_empty() {
            row.fail("No arenas selected");
        }
        for (_, pkg) in &s.target_pkgs {
            row.package(dir, pkg, false);
            if let Some(other) = sky_lighting_companion_pkg(pkg) {
                if s.match_lighting || dir.join(other).is_file() {
                    row.package(dir, other, false);
                }
            }
        }
        row.image(&s.image_png_b64, "sky");
        rows.push(row);
    }
    for ca in &pr.custom_audio {
        let key = Part::Bank(ca.target_bnk.to_ascii_lowercase());
        let idx = rows.iter().position(|r| r.part == key).unwrap_or_else(|| {
            let mut row = Choice::new(key, "Custom audio", &ca.target_desc, "");
            row.package(dir, &ca.target_bnk, false);
            if !ca.target_bnk.to_ascii_lowercase().ends_with(".bnk") {
                row.fail("Expected an audio bank");
            }
            rows.push(row);
            rows.len() - 1
        });
        let row = &mut rows[idx];
        if !row.proposed.is_empty() {
            row.proposed.push_str(" + ");
        }
        row.proposed.push_str(if ca.muted {
            "Mute"
        } else if ca.display_name.is_empty() {
            "Custom clip"
        } else {
            &ca.display_name
        });
        row.details
            .push(format!("{} · {}", ca.category, ca.target_desc));
        if !ca.muted {
            let ext = ca.ext.trim().trim_start_matches('.').to_ascii_lowercase();
            let valid = base64::engine::general_purpose::STANDARD
                .decode(ca.audio_b64.trim())
                .ok()
                .filter(|bytes| !bytes.is_empty())
                .is_some_and(|bytes| {
                    rl_swapper::studio_builders::decode_user_audio_bytes(bytes, &ext).is_ok()
                });
            if !valid {
                row.fail(format!(
                    "Missing or invalid embedded audio for {}. Export the clip again.",
                    ca.target_desc
                ));
            }
        }
    }
    if let Some(t) = &pr.text_edits {
        let mut row = Choice::new(
            Part::Text,
            "Game text",
            &t.target_bin,
            &format!("{} overrides", t.overrides.len()),
        );
        row.package(dir, &t.target_bin, false);
        if t.overrides.is_empty() || !t.target_bin.to_ascii_lowercase().ends_with(".bin") {
            row.fail("Invalid game text overrides");
        } else if row.issue.is_none() {
            if let Err(e) = text_edits::prepare(dir, t) {
                row.fail(e);
            }
        }
        rows.push(row);
    }
    if let Some(id) = &pr.workshop_map_id {
        rows.push(workshop_choice(dir, id));
    }
    for row in &mut rows {
        if !matches!(row.part, Part::Graphics | Part::Controls) {
            if let Some(rec) = row
                .targets
                .iter()
                .find_map(|name| active.get(&name.to_lowercase()))
            {
                row.current = item_desc(rec);
            }
        }
        if row.current.trim().is_empty() {
            row.current = row
                .targets
                .first()
                .cloned()
                .unwrap_or_else(|| "Default".into());
        }
    }
    rows
}

#[derive(Default, Debug)]
pub(super) struct Reset {
    restore: Vec<String>,
    removes_input: bool,
    extras: Vec<PathBuf>,
    kept: usize,
    watch: Watch,
}

impl Reset {
    fn inspect(
        dir: &Path,
        active: Vec<String>,
        extras: &[String],
        hashes: &HashMap<String, String>,
    ) -> Result<Self, String> {
        let restore = ops::collect_restore_targets(dir, active)?;
        let (extras, kept) = ops::verified_workshop_extras(dir, extras, hashes)?;
        let mut watch = Watch::default();
        let mut removes_input = false;
        for name in &restore {
            if !filename(name) {
                return Err(format!("Invalid restore target {name}"));
            }
            let ini = match name.to_ascii_lowercase().as_str() {
                "tainput.ini" => ta_input_ini_path().map(|p| (ta_input_bak_path(&p), p)),
                "tasystemsettings.ini" => {
                    ta_system_settings_path().map(|p| (ta_system_settings_bak_path(&p), p))
                }
                _ => None,
            };
            if let Some((backup, path)) = ini {
                let absent = rl_swapper::ini_backup::validate_restore(&path, &backup)?;
                if name.eq_ignore_ascii_case("TAInput.ini") {
                    removes_input = absent;
                }
                watch.add(&rl_swapper::ini_backup::receipt_path(&backup));
                watch.add(&backup);
                watch.add(&path);
            } else {
                let path = dir.join(name);
                rl_swapper::upk_engine::check_restore_sources(&path)?;
                watch.add(&path);
                watch.add(&bak_path_for(&path));
                watch.add(&vault_backup_path(&path));
            }
        }
        Ok(Self {
            restore,
            removes_input,
            extras,
            kept,
            watch,
        })
    }
}

pub(super) struct Pack {
    platform: &'static str,
    source: Source,
    digest: String,
    preset: LoadoutPreset,
    rows: Vec<Choice>,
    name: String,
    clean: bool,
    confirmed: bool,
    reset: Option<Result<Reset, String>>,
    expanded: Option<usize>,
    notice: String,
}

impl Pack {
    fn scan(
        source: Source,
        dir: &Path,
        active: &HashMap<String, ActiveSwapRecord>,
        names: &[String],
    ) -> Result<Self, String> {
        let preset = source.load()?;
        let digest = fingerprint(&preset)?;
        let rows = choices(&preset, dir, active);
        let name = if source.imported() {
            unique_name(&preset.name, names)?
        } else {
            preset.name.clone()
        };
        Ok(Self {
            platform: infer_platform_from_cooked_dir(dir).label(),
            source,
            digest,
            preset,
            rows,
            name,
            clean: false,
            confirmed: false,
            reset: None,
            expanded: None,
            notice: String::new(),
        })
    }

    fn reason(&self) -> Option<String> {
        let reset = if self.clean {
            match &self.reset {
                Some(Ok(plan)) => Some(plan),
                Some(Err(e)) => return Some(e.clone()),
                None => return Some("Checking restore sources…".into()),
            }
        } else {
            None
        };
        let mut seen = HashSet::new();
        for row in self.rows.iter().filter(|r| r.checked || self.clean) {
            if row.part == Part::Controls && reset.is_some_and(|r| r.removes_input) {
                return Some(
                    "A reset would remove TAInput.ini. Use Merge selected for controls.".into(),
                );
            }
            if let Some(problem) = row.blocker(reset) {
                return Some(problem);
            }
            for target in &row.targets {
                if !seen.insert(target.to_lowercase()) {
                    return Some(format!(
                        "Two choices write {target}. Merge only one of them."
                    ));
                }
            }
        }
        if seen.is_empty() {
            return Some("Select at least one change.".into());
        }
        if self.clean && !self.confirmed {
            return Some("Confirm the reset before applying.".into());
        }
        None
    }

    fn prepare(mut self) -> Result<(LoadoutPreset, Run), String> {
        if let Some(e) = self.reason() {
            return Err(e);
        }
        let mut parts = HashMap::new();
        let mut report = Report::default();
        let mut watch = Watch::default();
        for row in self.rows {
            let include = row.checked || self.clean;
            if include {
                parts.insert(row.part, report.entries.len());
                watch.0.extend(row.watch.0);
            }
            report.entries.push(Entry {
                title: format!("{} · {}", row.label, row.proposed),
                targets: row.targets.join(", "),
                included: include,
                writes: 0,
                errors: vec![],
            });
        }
        let pr = &mut self.preset;
        let mut steps = VecDeque::new();
        let mut selected = |id: Part| {
            if let Some(&i) = parts.get(&id) {
                steps.push_back(i);
                true
            } else {
                false
            }
        };
        // Same order as the existing worker. Each clip in a bank maps to the same result.
        let mut i = 0;
        pr.item_swaps.retain(|_| {
            let keep = selected(Part::Item(i));
            i += 1;
            keep
        });
        if !selected(Part::Decal) {
            pr.custom_decal = None;
        }
        if !selected(Part::Avatar) {
            pr.custom_pfp = None;
        }
        if !selected(Part::Banner) {
            pr.custom_banner = None;
        }
        if !selected(Part::Ball) {
            pr.custom_ball = None;
        }
        if !selected(Part::Hud) {
            pr.custom_hud = None;
        }
        if !selected(Part::Graphics) {
            pr.graphics_cfg = None;
        }
        if !selected(Part::Controls) {
            pr.input_cfg = None;
        }
        if !selected(Part::Flag) {
            pr.custom_flag = None;
        }
        if !selected(Part::Loading) {
            pr.custom_loading = None;
        }
        if !selected(Part::Sky) {
            pr.custom_sky = None;
        }
        pr.custom_audio
            .retain(|ca| selected(Part::Bank(ca.target_bnk.to_ascii_lowercase())));
        if !selected(Part::Text) {
            pr.text_edits = None;
        }
        if !selected(Part::Workshop) {
            pr.workshop_map_id = None;
        }
        let reset = if self.clean {
            self.reset.transpose()?
        } else {
            None
        };
        Ok((
            self.preset,
            Run {
                source: self.source,
                digest: self.digest,
                watch,
                reset,
                steps,
                report,
                written: 0,
                errors: 0,
            },
        ))
    }
}

#[derive(Default)]
pub(super) struct Report {
    entries: Vec<Entry>,
    restored: Vec<String>,
    note: String,
}

struct Entry {
    title: String,
    targets: String,
    included: bool,
    writes: usize,
    errors: Vec<String>,
}

impl Report {
    pub(super) fn summary(&self) -> String {
        let mut totals = [0; 4];
        for e in &self.entries {
            let idx = if !e.included {
                1
            } else if e.writes == 0 {
                2
            } else if !e.errors.is_empty() {
                3
            } else {
                0
            };
            totals[idx] += 1;
        }
        let mut msg = format!(
            "{} applied · {} skipped · {} failed",
            totals[0], totals[1], totals[2]
        );
        if totals[3] > 0 {
            msg.push_str(&format!(" · {} partial", totals[3]));
        }
        msg
    }
}

pub(super) struct Run {
    source: Source,
    digest: String,
    watch: Watch,
    reset: Option<Reset>,
    steps: VecDeque<usize>,
    report: Report,
    written: usize,
    errors: usize,
}

impl Run {
    pub(super) fn clean(&self) -> bool {
        self.reset.is_some()
    }
    pub(super) fn saved(&self) -> bool {
        !self.source.imported()
    }

    pub(super) fn verify(
        &self,
        dir: &Path,
        restore: &[String],
        extras: &[String],
        hashes: &HashMap<String, String>,
    ) -> Result<(), String> {
        if fingerprint(&self.source.load()?)? != self.digest {
            return Err("The preset or its images changed. Review again before applying.".into());
        }
        if let Some(reset) = &self.reset {
            let (now, kept) = ops::verified_workshop_extras(dir, extras, hashes)?;
            if restore != reset.restore || now != reset.extras || reset.kept != kept {
                return Err("The reset list changed. Review again before applying.".into());
            }
            reset.watch.check()?;
        }
        self.watch.check()?;
        ensure_rl_closed_for_write(dir)
    }

    pub(super) fn record(&mut self, writes: usize, errors: &mut Vec<String>) {
        let Some(i) = self.steps.pop_front() else {
            return;
        };
        let entry = &mut self.report.entries[i];
        if writes == self.written && errors.len() == self.errors {
            errors.push(format!(
                "{} produced no changes. Verify its target files.",
                entry.title
            ));
        }
        entry.writes += writes - self.written;
        entry.errors.extend_from_slice(&errors[self.errors..]);
        self.written = writes;
        self.errors = errors.len();
    }

    pub(super) fn finish(mut self, restored: &[String], note: &str) -> Report {
        self.report.restored = restored.to_vec();
        self.report.note = note.trim_start_matches(". ").to_owned();
        if let Some(reset) = self.reset {
            self.report.restored.extend(
                reset
                    .extras
                    .iter()
                    .map(|p| format!("Removed {}", p.display())),
            );
        }
        self.report
    }
}

fn available(name: &str, names: &[String]) -> bool {
    !name.is_empty()
        && !names.iter().any(|n| n.eq_ignore_ascii_case(name))
        && matches!(fs::symlink_metadata(preset_folder_for_name(name)),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}

fn unique_name(base: &str, names: &[String]) -> Result<String, String> {
    let base = if base.trim().is_empty() || base.chars().count() > 150 {
        "My Preset"
    } else {
        base.trim()
    };
    for n in 1..=9999 {
        let name = if n == 1 {
            base.to_owned()
        } else {
            format!("{base} ({n})")
        };
        if available(&name, names) {
            return Ok(name);
        }
    }
    Err("Could not find a free preset name. Check the Presets folder.".into())
}

fn save_import(pack: &mut Pack, names: &[String]) -> Result<(), String> {
    let name = pack.name.trim();
    if !pack.source.imported() || !available(name, names) {
        return Err("Name already in use. Choose a different name.".into());
    }
    if fingerprint(&pack.source.load()?)? != pack.digest {
        return Err("The pack changed since review. Refresh it before saving.".into());
    }
    let dir = preset_folder_for_name(name);
    // Reserve a new folder atomically. Never reuse a directory on import.
    fs::create_dir(&dir).map_err(|e| format!("Cannot create preset folder · {e}"))?;
    let original_name = std::mem::replace(&mut pack.preset.name, name.to_owned());
    if save_preset_in_folder(&pack.preset, &dir).is_none() {
        pack.preset.name = original_name;
        // Only remove an empty directory reserved by this attempt.
        let _ = fs::remove_dir(&dir);
        return Err("Cannot write this preset. Check the images and available disk space.".into());
    }
    Ok(())
}

pub(super) enum ReviewEvent {
    Loaded(Result<Box<Pack>, String>),
    Restore(Result<Reset, String>),
    Saved(Box<Pack>, Result<(), String>),
    Failed,
}

enum Stage {
    Loading,
    Ready(Box<Pack>),
    Saving,
    Applying,
    Failure(String),
    Results(Report),
}

#[derive(Default)]
pub(super) struct Review {
    queue: VecDeque<Source>,
    stage: Option<Stage>,
    request: u64,
    revision: u64,
    generation: u64,
    dir: String,
}

impl Review {
    pub(super) fn open(&self) -> bool {
        self.stage.is_some()
    }

    fn stale(&self, app: &RLSwapperGui) -> bool {
        self.generation != app.cooked_dir_gen
            || self.revision != app.swaps_revision
            || self.dir != app.cooked_dir
    }

    pub(super) fn close(&mut self) {
        if matches!(self.stage, Some(Stage::Saving | Stage::Applying)) {
            return;
        }
        self.request = self.request.wrapping_add(1);
        self.stage = None;
        self.queue.pop_front();
    }

    pub(super) fn done(&mut self, message: &str, delta: &mut Option<StudioStateDelta>) -> bool {
        if !matches!(self.stage, Some(Stage::Applying)) {
            return false;
        }
        self.stage = Some(match delta.as_mut().and_then(|d| d.preset_report.take()) {
            Some(report) => Stage::Results(report),
            None => Stage::Failure(message.to_owned()),
        });
        true
    }

    pub(super) fn fail_worker(&mut self, message: &str) {
        if matches!(
            self.stage,
            Some(Stage::Applying | Stage::Saving | Stage::Loading)
        ) {
            self.stage = Some(Stage::Failure(message.into()));
        }
    }
}

impl RLSwapperGui {
    fn review_worker(&self, job: impl FnOnce() -> ReviewEvent + Send + 'static) {
        let request = self.review.request;
        self.spawn_background(BackgroundJob::Review(request), move |tx| {
            let result = job();
            let _ = tx.send(WorkerEvent::PresetReview(request, Box::new(result)));
        });
    }

    pub(super) fn review_event(&mut self, request: u64, event: ReviewEvent) {
        if self.review.request != request {
            return;
        }
        match event {
            ReviewEvent::Loaded(result) => {
                self.review.stage = Some(match result {
                    Ok(pack) => Stage::Ready(pack),
                    Err(e) => Stage::Failure(e),
                });
            }
            ReviewEvent::Restore(plan) => {
                if let Some(Stage::Ready(pack)) = &mut self.review.stage {
                    pack.reset = Some(plan);
                }
            }
            ReviewEvent::Saved(mut pack, result) => match result {
                Ok(()) => {
                    self.status_text = format!("Saved '{}' to Presets", pack.preset.name);
                    self.status_is_error = false;
                    self.presets.push(pack.preset);
                    self.review.stage = None;
                    self.review.queue.pop_front();
                }
                Err(e) => {
                    pack.notice = e;
                    pack.clean = false;
                    pack.confirmed = false;
                    pack.reset = None;
                    self.review.stage = Some(Stage::Ready(pack));
                }
            },
            ReviewEvent::Failed => {
                self.review.stage = Some(Stage::Failure(
                    "Unable to process this preset. Check the source files.".into(),
                ))
            }
        }
    }

    fn start_review(&mut self) {
        let Some(source) = self.review.queue.front().cloned() else {
            return;
        };
        self.review.request = self.review.request.wrapping_add(1);
        self.review.generation = self.cooked_dir_gen;
        self.review.revision = self.swaps_revision;
        self.review.dir = self.cooked_dir.clone();
        self.review.stage = Some(Stage::Loading);
        self.active_tab = ActiveTab::Presets;
        let dir = PathBuf::from(&self.cooked_dir);
        let active = self.state.active_swaps.clone();
        let names: Vec<_> = self.presets.iter().map(|p| p.name.clone()).collect();
        self.review_worker(move || {
            ReviewEvent::Loaded(Pack::scan(source, &dir, &active, &names).map(Box::new))
        });
    }

    pub(super) fn poll_review(&mut self) {
        if self.is_busy
            || self.crop_modal.is_some()
            || self.audio_trim_modal.is_some()
            || self.show_update_modal
            || self.show_reset_modal
            || self.catalog_report.open
        {
            return;
        }
        if !self.review.open()
            || (matches!(self.review.stage, Some(Stage::Loading | Stage::Ready(_)))
                && self.review.stale(self))
        {
            self.start_review();
        }
    }

    pub(super) fn review_saved(&mut self, name: String) {
        self.review.queue.push_back(Source::Saved(name));
        self.poll_review();
    }

    pub(super) fn import_preset_file(&mut self, path: &Path) {
        self.review.queue.push_back(Source::Import(path.to_owned()));
        self.poll_review();
    }

    fn check_reset(&self) {
        let dir = PathBuf::from(&self.cooked_dir);
        let seed = self
            .state
            .active_swaps
            .values()
            .map(|r| r.target_pkg.clone())
            .collect();
        let extras = self.state.installed_workshop_extras.clone();
        let hashes = self.state.extra_hashes.clone();
        self.review_worker(move || {
            ReviewEvent::Restore(Reset::inspect(&dir, seed, &extras, &hashes))
        });
    }
}
