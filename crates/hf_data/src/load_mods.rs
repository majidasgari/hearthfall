//! Mod overlay discovery for [`crate::load_from_dir`].

use std::fs;
use std::path::{Path, PathBuf};

use super::{
    BUILDINGS_FILE, FACTION_FILE, GameData, RESOURCES_FILE, TECHS_FILE, UNITS_FILE, load_from_str,
};
use crate::LoadError;

/// Applies every `mods/<name>/data/<file>` overlay in sorted order to `text`.
pub(crate) fn overlay_mod_text(
    mods: &[PathBuf],
    file: &str,
    text: &mut String,
) -> Result<(), LoadError> {
    for data_dir in mods {
        let path = data_dir.join(file);
        if path.is_file() {
            *text = fs::read_to_string(&path)
                .map_err(|error| load_error!(file, "failed to read {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

fn read_toml(dir: &Path, file: &str) -> Result<String, LoadError> {
    let path = dir.join(file);
    fs::read_to_string(&path)
        .map_err(|error| load_error!(file, "failed to read {}: {error}", path.display()))
}

fn read_toml_with_mods(dir: &Path, file: &str, mods: &[PathBuf]) -> Result<String, LoadError> {
    let mut text = read_toml(dir, file)?;
    overlay_mod_text(mods, file, &mut text)?;
    Ok(text)
}
/// Sorted `mods/<name>/data` directories that apply to `dir`.
///
/// Both `<assets>/mods`, `<project>/mods` (for `<project>/assets/data`) and
/// `./mods` are searched; duplicates are skipped.
pub fn find_mod_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push_root = |candidate: PathBuf| {
        if candidate.is_dir() && !roots.contains(&candidate) {
            roots.push(candidate);
        }
    };
    if dir.file_name().is_some_and(|name| name == "data")
        && let Some(assets) = dir.parent()
    {
        if let Some(root) = assets.parent() {
            push_root(root.join("mods"));
        }
        push_root(assets.join("mods"));
    }
    push_root(dir.join("mods"));
    if let Some(parent) = dir.parent() {
        push_root(parent.join("mods"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(folder) = exe.parent()
    {
        push_root(folder.join("mods"));
    }
    push_root(PathBuf::from("mods"));
    let mut names: Vec<_> = roots
        .into_iter()
        .flat_map(|root| {
            let Ok(entries) = fs::read_dir(&root) else {
                return Vec::new();
            };
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .map(|path| path.join("data"))
                .filter(|path| path.is_dir())
                .collect::<Vec<_>>()
        })
        .collect();
    names.sort();
    names.dedup();
    names
}
/// Loads the definitions embedded from `assets/data`, then overlays any
/// `mods/<name>/data/<file>` files found in the working or executable directory.
pub fn load_default() -> Result<GameData, LoadError> {
    let mod_dirs = find_mod_dirs(Path::new("assets/data"));
    if mod_dirs.is_empty() {
        return load_from_str(
            include_str!("../../../assets/data/units.toml"),
            include_str!("../../../assets/data/buildings.toml"),
            include_str!("../../../assets/data/resources.toml"),
            include_str!("../../../assets/data/techs.toml"),
            include_str!("../../../assets/data/factions.toml"),
        );
    }
    let mut tables = [
        include_str!("../../../assets/data/units.toml").to_owned(),
        include_str!("../../../assets/data/buildings.toml").to_owned(),
        include_str!("../../../assets/data/resources.toml").to_owned(),
        include_str!("../../../assets/data/techs.toml").to_owned(),
        include_str!("../../../assets/data/factions.toml").to_owned(),
    ];
    for (index, file) in [
        UNITS_FILE,
        BUILDINGS_FILE,
        RESOURCES_FILE,
        TECHS_FILE,
        FACTION_FILE,
    ]
    .into_iter()
    .enumerate()
    {
        overlay_mod_text(&mod_dirs, file, &mut tables[index])?;
    }
    let [units, buildings, resources, techs, factions] = &tables;
    load_from_str(units, buildings, resources, techs, factions)
}
/// Loads data from `dir`, then overlays every `mods/<name>/data/<file>` entry found
/// next to the assets tree (or in `mods/` under the working directory), sorted by
/// mod name so later mods win. Mods override whole data files.
pub fn load_from_dir(dir: &Path) -> Result<GameData, LoadError> {
    let mod_dirs = find_mod_dirs(dir);
    let units = read_toml_with_mods(dir, UNITS_FILE, &mod_dirs)?;
    let buildings = read_toml_with_mods(dir, BUILDINGS_FILE, &mod_dirs)?;
    let resources = read_toml_with_mods(dir, RESOURCES_FILE, &mod_dirs)?;
    let techs = read_toml_with_mods(dir, TECHS_FILE, &mod_dirs)?;
    let factions = read_toml_with_mods(dir, FACTION_FILE, &mod_dirs)?;
    load_from_str(&units, &buildings, &resources, &techs, &factions)
}
