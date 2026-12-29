use hf_data::{GameData, LoadError, load_default, load_from_dir, load_from_str};

const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");
const TECHS: &str = include_str!("../../../assets/data/techs.toml");

fn load() -> GameData {
    load_default().expect("default data must load")
}

fn fail(units: &str, buildings: &str, resources: &str, techs: &str, factions: &str) -> LoadError {
    load_from_str(units, buildings, resources, techs, factions).expect_err("expected a load error")
}

fn changed(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(changed.as_str(), text, "pattern not found: {from:?}");
    changed
}

fn tech_error(from: &str, to: &str) -> LoadError {
    fail(UNITS, BUILDINGS, RESOURCES, &changed(TECHS, from, to), "")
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
    let error = fail("[[unit]\n", BUILDINGS, RESOURCES, TECHS, "");
    assert_eq!(error.file, "units.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = fail(UNITS, "[[building]\n", RESOURCES, TECHS, "");
    assert_eq!(error.file, "buildings.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = fail(UNITS, BUILDINGS, "[[node]\n", TECHS, "");
    assert_eq!(error.file, "resources.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = fail(UNITS, BUILDINGS, RESOURCES, "[[tech]\n", "");
    assert_eq!(error.file, "techs.toml");
    assert!(error.to_string().contains("line"), "{error}");
}

#[test]
fn unknown_fields_are_rejected_at_every_level() {
    let error = fail("[extra]\n", BUILDINGS, RESOURCES, TECHS, "");
    assert_eq!(error.file, "units.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let bad = changed(
        UNITS,
        "cost = { food = 50 }",
        "cost = { food = 50, wood = 1 }",
    );
    assert!(
        fail(&bad, BUILDINGS, RESOURCES, TECHS, "")
            .to_string()
            .contains("wood")
    );
    let bad = changed(
        UNITS,
        "bonuses = []",
        "bonuses = [{ against = \"mounted\", amount = 1, extra = 1 }]",
    );
    assert!(
        fail(&bad, BUILDINGS, RESOURCES, TECHS, "")
            .to_string()
            .contains("extra")
    );
    let bad = changed(BUILDINGS, "name = \"Hall\"", "name = \"Hall\"\nextra = 1");
    assert!(
        fail(UNITS, &bad, RESOURCES, TECHS, "")
            .to_string()
            .contains("extra")
    );
    let error = fail(UNITS, BUILDINGS, "[extra]\n", TECHS, "");
    assert_eq!(error.file, "resources.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let bad = changed(RESOURCES, "speed = 0", "speed = 0\nextra = 1");
    assert!(
        fail(UNITS, BUILDINGS, &bad, TECHS, "")
            .to_string()
            .contains("extra")
    );
    let error = fail(UNITS, BUILDINGS, RESOURCES, "[extra]\n", "");
    assert_eq!(error.file, "techs.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let bad = changed(TECHS, "research_s = 30", "research_s = 30\nextra = 1");
    assert!(
        fail(UNITS, BUILDINGS, RESOURCES, &bad, "")
            .to_string()
            .contains("extra")
    );
    let bad = changed(
        TECHS,
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"], extra = 1 }]",
    );
    assert!(
        fail(UNITS, BUILDINGS, RESOURCES, &bad, "")
            .to_string()
            .contains("extra")
    );
}

#[test]
fn error_file_labels_cover_all_four_tables() {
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
    let techs = changed(
        TECHS,
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 0",
    );
    let cases: [(&str, &str, &str, &str, &str); 15] = [
        (units.as_str(), BUILDINGS, RESOURCES, TECHS, "units.toml"),
        (
            UNITS,
            buildings.as_str(),
            RESOURCES,
            TECHS,
            "buildings.toml",
        ),
        (
            UNITS,
            BUILDINGS,
            resources.as_str(),
            TECHS,
            "resources.toml",
        ),
        (UNITS, BUILDINGS, RESOURCES, techs.as_str(), "techs.toml"),
        (
            units.as_str(),
            buildings.as_str(),
            RESOURCES,
            TECHS,
            "units.toml, buildings.toml",
        ),
        (
            units.as_str(),
            BUILDINGS,
            resources.as_str(),
            TECHS,
            "units.toml, resources.toml",
        ),
        (
            units.as_str(),
            BUILDINGS,
            RESOURCES,
            techs.as_str(),
            "units.toml, techs.toml",
        ),
        (
            UNITS,
            buildings.as_str(),
            resources.as_str(),
            TECHS,
            "buildings.toml, resources.toml",
        ),
        (
            UNITS,
            buildings.as_str(),
            RESOURCES,
            techs.as_str(),
            "buildings.toml, techs.toml",
        ),
        (
            UNITS,
            BUILDINGS,
            resources.as_str(),
            techs.as_str(),
            "resources.toml, techs.toml",
        ),
        (
            units.as_str(),
            buildings.as_str(),
            resources.as_str(),
            TECHS,
            "units.toml, buildings.toml, resources.toml",
        ),
        (
            units.as_str(),
            buildings.as_str(),
            RESOURCES,
            techs.as_str(),
            "units.toml, buildings.toml, techs.toml",
        ),
        (
            units.as_str(),
            BUILDINGS,
            resources.as_str(),
            techs.as_str(),
            "units.toml, resources.toml, techs.toml",
        ),
        (
            UNITS,
            buildings.as_str(),
            resources.as_str(),
            techs.as_str(),
            "buildings.toml, resources.toml, techs.toml",
        ),
        (
            units.as_str(),
            buildings.as_str(),
            resources.as_str(),
            techs.as_str(),
            "units.toml, buildings.toml, resources.toml, techs.toml",
        ),
    ];
    for (u, b, r, t, label) in cases {
        assert_eq!(fail(u, b, r, t, "").file, label);
    }
    let error = fail(&units, &buildings, &resources, &techs, "");
    assert_eq!(
        error.file,
        "units.toml, buildings.toml, resources.toml, techs.toml"
    );
    assert_eq!(error.messages.len(), 4);
}

#[test]
fn tech_identity_rules_are_checked() {
    let error = tech_error("id = \"shoulder_packs\"", "id = \"Shoulder_Packs\"");
    assert!(
        error
            .messages
            .iter()
            .any(|message| message == "tech \"Shoulder_Packs\": id must match [a-z0-9_]+")
    );
    let error = tech_error("id = \"pull_carts\"", "id = \"shoulder_packs\"");
    assert!(
        error
            .messages
            .iter()
            .any(|message| message == "tech \"shoulder_packs\": duplicate id")
    );
    let error = tech_error("id = \"shoulder_packs\"", "id = \"settler\"");
    assert!(
        error
            .messages
            .iter()
            .any(|message| message == "tech \"settler\": id already used by a unit")
    );
    let error = tech_error("id = \"shoulder_packs\"", "id = \"hall\"");
    assert!(
        error
            .messages
            .iter()
            .any(|message| message == "tech \"hall\": id already used by a building")
    );
}

#[test]
fn tech_messages_follow_other_tables() {
    let units = changed(
        UNITS,
        "id = \"gunner\"\nname = \"Gunner\"\nera = 4\nfrom = \"archery_yard\"\nrequires_tech = \"black_powder\"",
        "id = \"gunner\"\nname = \"Gunner\"\nera = 4\nfrom = \"archery_yard\"\nrequires_tech = \"ghost_powder\"",
    );
    let techs = changed(
        TECHS,
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 0",
    );
    let error = fail(&units, BUILDINGS, RESOURCES, &techs, "");
    assert_eq!(error.file, "units.toml, techs.toml");
    assert_eq!(error.messages.len(), 2);
    assert!(error.messages[0].starts_with("unit \"gunner\""));
    assert!(error.messages[1].starts_with("tech \"shoulder_packs\""));
}
