//! Match the embedded catalog against the selected installation using filenames only.
use crate::*;

pub(crate) struct InstalledCatalog {
    pub items_by_slot: HashMap<String, Vec<CatalogItem>>,
    pub avatar_borders: Vec<(String, String)>,
    pub player_banners: Vec<(String, String)>,
    pub catalog_report: CatalogReport,
}

#[derive(Default)]
pub(crate) struct CatalogReport {
    pub ready: bool,
    pub open: bool,
    unlisted: Vec<(String, String)>,
    missing: Vec<(String, String)>,
    show_missing: bool,
    search: String,
}

fn slot_for_file(name: &str, disk: &HashMap<String, String>) -> Option<&'static str> {
    let stem = name.strip_suffix("_sf.upk")?;
    let (prefix, token) = stem.split_once('_')?;
    if token.is_empty() || stem.ends_with("_t") {
        return None;
    }
    let slot = match prefix {
        "body" => "Body",
        "skin" => "Decal",
        "wheel" => "Wheels",
        "boost" => "Rocket Boost",
        "explosion" => "Goal Explosion",
        "ss" => "Trail",
        "hat" => "Topper",
        "antenna" | "flag" | "countryflag" | "streamerflag" => "Antenna",
        "paintfinish" => "Paint Finish",
        "engineaudio" => "Engine Audio",
        "playerbanner" => "Player Banner",
        "avatarborder" => "Avatar Border",
        _ => return None,
    };
    // Exclude helpers and loose content. Engine audio has a matching body instead of a thumbnail.
    let companion = if prefix == "engineaudio" {
        format!("body_{token}_sf.upk")
    } else {
        format!("{stem}_t_sf.upk")
    };
    disk.contains_key(&companion).then_some(slot)
}

fn package_names(folder: &Path) -> std::io::Result<HashMap<String, String>> {
    let mut disk = HashMap::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".upk") && entry.file_type()?.is_file() {
            disk.insert(lower, name);
        }
    }
    Ok(disk)
}

impl InstalledCatalog {
    pub fn load(folder: &Path) -> Self {
        let mut items = load_catalog_items(None);
        let mut catalog_report = CatalogReport::default();
        if let Ok(disk) = package_names(folder) {
            let mut known = HashSet::new();
            items.retain_mut(|item| {
                let key = item.asset_package.to_ascii_lowercase();
                let first = known.insert(key.clone());
                if let Some(name) = disk.get(&key) {
                    item.asset_package.clone_from(name);
                    true
                } else {
                    if first && !key.is_empty() && ORDERED_SLOTS.contains(&item.slot.as_str()) {
                        catalog_report
                            .missing
                            .push((item.slot.clone(), item.asset_package.clone()));
                    }
                    false
                }
            });
            for (key, name) in &disk {
                if !known.contains(key) {
                    if let Some(slot) = slot_for_file(key, &disk) {
                        catalog_report.unlisted.push((slot.into(), name.clone()));
                    }
                }
            }
            for rows in [&mut catalog_report.unlisted, &mut catalog_report.missing] {
                rows.sort_by_cached_key(|(slot, name)| (slot.clone(), name.to_ascii_lowercase()));
            }
            catalog_report.ready = true;
        }

        let avatar_borders = list_avatar_border_packages_with_catalog(folder, &items);
        let player_banners = list_player_banner_packages_with_catalog(folder, &items);
        let mut items_by_slot: HashMap<String, Vec<CatalogItem>> = HashMap::new();
        for it in items {
            if !it.slot.is_empty() {
                items_by_slot.entry(it.slot.clone()).or_default().push(it);
            }
        }
        for list in items_by_slot.values_mut() {
            list.sort_by_cached_key(|a| a.product.to_ascii_lowercase());
        }
        Self {
            items_by_slot,
            avatar_borders,
            player_banners,
            catalog_report,
        }
    }
}

impl CatalogReport {
    pub fn render(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        egui::Window::new("Cosmetic packages")
            .open(&mut self.open)
            .collapsible(false)
            .default_width(570.0)
            .show(ctx, |ui| {
                if !self.ready {
                    ui.label("Choose a readable CookedPCConsole folder with DIR to see installed packages.");
                    return;
                }
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.show_missing, false, format!("Unlisted ({})", self.unlisted.len()));
                    ui.selectable_value(&mut self.show_missing, true, format!("Missing ({})", self.missing.len()));
                });
                let rows = if self.show_missing {
                    ui.label("These catalog packages are absent from this install and hidden in the pickers.");
                    &self.missing
                } else {
                    ui.label("These installed filenames suggest cosmetics. Their item mappings are unverified, so this list is read-only.");
                    &self.unlisted
                };
                ui.add_space(6.0);
                search_line(ui, &mut self.search, "Search by slot or package name...");
                let query = self.search.trim().to_ascii_lowercase();
                let matches: Vec<_> = rows.iter().filter(|(slot, name)| {
                    contains_case_insensitive_low(slot, &query) || contains_case_insensitive_low(name, &query)
                }).collect();
                ui.horizontal(|ui| {
                    ui.label(format!("{} of {} packages", matches.len(), rows.len()));
                    if ui.add_enabled(!matches.is_empty(), pill_button("Copy list", MINT)).clicked() {
                        let text = matches.iter().map(|(slot, name)| format!("{slot}\t{name}")).collect::<Vec<_>>().join("\n");
                        ui.ctx().copy_text(text);
                    }
                });
                egui::ScrollArea::both().id_salt(("package_rows", self.show_missing, &query))
                    .max_height(310.0)
                    .auto_shrink([false, false])
                    .show_rows(ui, 18.0, matches.len(), |ui, range| {
                        for i in range {
                            let (slot, name) = matches[i];
                            ui.horizontal(|ui| {
                                ui.add_sized([118.0, 18.0], egui::Label::new(RichText::new(slot).color(TEXT_SECONDARY)));
                                ui.monospace(name);
                            });
                        }
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_distinguishes_new_files_companions_and_missing_packages() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = std::env::temp_dir().join(format!("rl-catalog-{}-{id}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        for name in [
            "BODY_OCTANE_SF.upk",
            "body_OCTANE_T_SF.upk",
            "skin_Sample_SF.UPK",
            "SKIN_SAMPLE_t_sf.upk",
            "hat_Unknown_T_SF.upk",
            "body_Added_SF.upk",
            "engineaudio_Added_SF.upk",
            "wheel_Only_SF.upk",
            "wheel_Only_SF.upk.bak",
            "Other_SF.upk",
            "Other_T_SF.upk",
            "hat_Folder_T_SF.upk",
        ] {
            fs::write(folder.join(name), b"filename only").unwrap();
        }
        fs::create_dir(folder.join("hat_Folder_SF.upk")).unwrap();
        let result = InstalledCatalog::load(&folder);
        assert!(result.catalog_report.ready);
        assert_eq!(
            result.catalog_report.unlisted,
            [
                ("Decal".into(), "skin_Sample_SF.UPK".into()),
                ("Engine Audio".into(), "engineaudio_Added_SF.upk".into()),
            ]
        );
        assert_eq!(
            result.items_by_slot["Body"][0].asset_package,
            "BODY_OCTANE_SF.upk"
        );
        assert!(!result.items_by_slot.contains_key("Decal"));
        assert!(result
            .catalog_report
            .missing
            .iter()
            .any(|(_, file)| file == "body_grain_SF.upk"));
        fs::remove_dir_all(&folder).unwrap();
        assert!(!InstalledCatalog::load(&folder).catalog_report.ready);
    }

    #[test]
    fn catalog_has_unique_ids_and_named_honor_duel_products() {
        let catalog = load_catalog_items(None);
        let mut ids = HashSet::new();
        assert!(catalog.iter().all(|it| ids.insert(it.id)));
        for (id, name) in [
            (13036, "Honor Clash"),
            (13040, "En Garde"),
            (13052, "Jousting Lance"),
            (13111, "Honor Duelist"),
            (13141, "Octane: LCV Steel"),
        ] {
            let item = catalog.iter().find(|it| it.id == id).unwrap();
            assert_eq!(item.product, name);
            assert!(item.asset_package.contains("honduel"));
        }
    }
}
