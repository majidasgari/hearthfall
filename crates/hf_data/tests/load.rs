use hf_data::{GameData, LoadError, load_default, load_from_dir, load_from_str};

const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");

fn load() -> GameData {
    load_default().expect("default data must load")
}

fn fail(units: &str, buildings: &str, resources: &str) -> LoadError {
    load_from_str(units, buildings, resources).expect_err("expected a load error")
}

fn changed(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(changed.as_str(), text, "pattern not found: {from:?}");
    changed
}

#[test]
fn load_from_dir_matches_default() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
    assert_eq!(load_from_dir(&dir).unwrap(), load());
}

#[test]
fn game_data_postcard_round_trip() {
    let data = load();
    let bytes = postcard::to_allocvec(&data).unwrap();
    let decoded: GameData = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, data);
}

#[test]
fn syntax_errors_include_file_and_line() {
    let error = fail("[[unit]\n", BUILDINGS, RESOURCES);
    assert_eq!(error.file, "units.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = fail(UNITS, "[[building]\n", RESOURCES);
    assert_eq!(error.file, "buildings.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = fail(UNITS, BUILDINGS, "[[node]\n");
    assert_eq!(error.file, "resources.toml");
    assert!(error.to_string().contains("line"), "{error}");
}

#[test]
fn unknown_fields_are_rejected_at_every_level() {
    let error = fail("[extra]\n", BUILDINGS, RESOURCES);
    assert_eq!(error.file, "units.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let bad = changed(
        UNITS,
        "cost = { food = 50 }",
        "cost = { food = 50, wood = 1 }",
    );
    assert!(
        fail(&bad, BUILDINGS, RESOURCES)
            .to_string()
            .contains("wood")
    );
    let bad = changed(
        UNITS,
        "bonuses = []",
        "bonuses = [{ against = \"mounted\", amount = 1, extra = 1 }]",
    );
    assert!(
        fail(&bad, BUILDINGS, RESOURCES)
            .to_string()
            .contains("extra")
    );
    let bad = changed(BUILDINGS, "name = \"Hall\"", "name = \"Hall\"\nextra = 1");
    assert!(fail(UNITS, &bad, RESOURCES).to_string().contains("extra"));
    let error = fail(UNITS, BUILDINGS, "[extra]\n");
    assert_eq!(error.file, "resources.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let bad = changed(RESOURCES, "speed = 0", "speed = 0\nextra = 1");
    assert!(fail(UNITS, BUILDINGS, &bad).to_string().contains("extra"));
}

#[test]
fn error_file_labels_cover_all_three_tables() {
    let units = changed(
        UNITS,
        "era = 1\nfrom = \"hall\"",
        "era = 0\nfrom = \"hall\"",
    );
    let buildings = changed(
        BUILDINGS,
        "name = \"Hall\"\nera = 1",
        "name = \"Hall\"\nera = 5",
    );
    let resources = changed(RESOURCES, "rate = 320", "rate = 330");
    assert_eq!(fail(&units, BUILDINGS, RESOURCES).file, "units.toml");
    assert_eq!(fail(UNITS, &buildings, RESOURCES).file, "buildings.toml");
    assert_eq!(fail(UNITS, BUILDINGS, &resources).file, "resources.toml");
    assert_eq!(
        fail(&units, &buildings, RESOURCES).file,
        "units.toml, buildings.toml"
    );
    assert_eq!(
        fail(UNITS, &buildings, &resources).file,
        "buildings.toml, resources.toml"
    );
    assert_eq!(
        fail(&units, BUILDINGS, &resources).file,
        "units.toml, resources.toml"
    );
    let error = fail(&units, &buildings, &resources);
    assert_eq!(error.file, "units.toml, buildings.toml, resources.toml");
    assert_eq!(error.messages.len(), 3);
}
