use std::fs;
use std::path::PathBuf;

use hf_data::{load_default, load_from_dir};

fn temp_assets(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("hf_mods_{}_{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let data = root.join("assets/data");
    fs::create_dir_all(&data).expect("create data dir");
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
    for file in [
        "units.toml",
        "buildings.toml",
        "resources.toml",
        "techs.toml",
        "factions.toml",
    ] {
        let text = fs::read_to_string(repo.join(file)).expect("read built-in data");
        fs::write(data.join(file), text).expect("copy built-in data");
    }
    root
}

fn write_mod(root: &std::path::Path, name: &str, units: &str) {
    let dir = root.join("mods").join(name).join("data");
    fs::create_dir_all(&dir).expect("create mod dir");
    fs::write(dir.join("units.toml"), units).expect("write mod units");
}

#[test]
fn load_from_dir_without_mods_matches_default() {
    let root = temp_assets("plain");
    let data = load_from_dir(&root.join("assets/data")).expect("load base data");
    assert_eq!(data, load_default().expect("default data"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn mod_data_overrides_built_in_units_and_later_mods_win() {
    let root = temp_assets("override");
    let base = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/units.toml"),
    )
    .expect("read units");
    let first = base.replacen("name = \"Settler\"", "name = \"Mod Settler\"", 1);
    let second = first.replacen("name = \"Mod Settler\"", "name = \"Final Settler\"", 1);
    write_mod(&root, "a_first", &first);
    write_mod(&root, "b_second", &second);
    let data = load_from_dir(&root.join("assets/data")).expect("load modded data");
    let settler = data
        .unit_ids
        .get("settler")
        .and_then(|id| data.unit(*id))
        .expect("settler exists");
    assert_eq!(settler.name, "Final Settler");
    let _ = fs::remove_dir_all(root);
}
