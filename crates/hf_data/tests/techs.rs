use hf_data::{GameData, LoadError, Op, Stat, TechDef, TechKind, load_default, load_from_str};
const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");
const TECHS: &str = include_str!("../../../assets/data/techs.toml");
const MINI_BUILDINGS: &str = "[[building]]\nid = \"b\"\nname = \"B\"\nera = 1\nbuild_s = 1\nhp = 10\nw = 1\nh = 1\nsight = 1\n";
const MINI_TECHS: &str = "[[tech]]\nid = \"t\"\nname = \"T\"\nera = 1\nbuilding = \"b\"\ncost = { food = 1 }\nresearch_s = 1\n";
fn load() -> GameData {
    load_default().expect("default data must load")
}
fn tech<'a>(data: &'a GameData, key: &str) -> &'a TechDef {
    let id = data
        .tech_key(key)
        .unwrap_or_else(|| panic!("missing tech key {key}"));
    data.tech(id)
        .unwrap_or_else(|| panic!("missing tech def {key}"))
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

fn unit_error(from: &str, to: &str) -> LoadError {
    fail(&changed(UNITS, from, to), BUILDINGS, RESOURCES, TECHS, "")
}

fn building_error(from: &str, to: &str) -> LoadError {
    fail(UNITS, &changed(BUILDINGS, from, to), RESOURCES, TECHS, "")
}

macro_rules! assert_error {
    ($error:expr, $expected:expr) => {
        assert!(
            $error.messages.iter().any(|message| message == $expected),
            "missing {:?} in {:?}",
            $expected,
            $error.messages
        );
    };
}

#[test]
fn optional_tech_fields_have_defaults() {
    let data = load_from_str("", MINI_BUILDINGS, "", MINI_TECHS, "").unwrap();
    let tech = tech(&data, "t");
    assert_eq!(tech.era, 1);
    assert_eq!(tech.kind, TechKind::Normal);
    assert!(tech.requires.is_empty());
    assert!(tech.effects.is_empty());
    assert!(tech.requires_any.is_empty());
    assert_eq!(tech.requires_any_n, 0);
    assert!(tech.requires_any_alt.is_empty());
    assert_eq!(tech.requires_any_alt_n, 0);
    assert_eq!(tech.research_ticks, 20);
    assert_eq!(tech.cost.food, 1_000);
    assert_eq!(tech.building, data.building_key("b").unwrap());
    assert_eq!(data.tech_count(), 1);
    assert_eq!(data.techs().count(), 1);
}

#[test]
fn default_data_has_sixty_ordered_techs() {
    let data = load();
    assert_eq!(data.tech_count(), 60);
    assert_eq!(data.techs().count(), 60);
    assert_eq!(data.tech_key("shoulder_packs").unwrap().0, 91);
    assert_eq!(data.tech_key("era_4").unwrap().0, 134);
    assert_eq!(data.tech_key("yew_staves").unwrap().0, 135);
    assert_eq!(data.tech_key("long_barrels").unwrap().0, 150);
}

#[test]
fn loaded_effects_match_the_contract() {
    let data = load();
    let pull = tech(&data, "pull_carts");
    assert_eq!(pull.effects.len(), 2);
    assert_eq!(
        (
            pull.effects[0].stat,
            pull.effects[0].op,
            pull.effects[0].value
        ),
        (Stat::SpeedPermille, Op::MulPermille, 1100)
    );
    assert_eq!(pull.effects[0].tags, vec!["settler".to_string()]);
    assert_eq!(
        (
            pull.effects[1].stat,
            pull.effects[1].op,
            pull.effects[1].value
        ),
        (Stat::Carry, Op::Add, 5)
    );
    assert_eq!(pull.effects[1].tags, vec!["settler".to_string()]);

    let cloaks = tech(&data, "thick_cloaks");
    assert_eq!(cloaks.effects.len(), 2);
    assert_eq!(
        (
            cloaks.effects[0].stat,
            cloaks.effects[0].op,
            cloaks.effects[0].value
        ),
        (Stat::Hp, Op::Add, 10)
    );
    assert_eq!(
        (
            cloaks.effects[1].stat,
            cloaks.effects[1].op,
            cloaks.effects[1].value
        ),
        (Stat::ArmorMelee, Op::Add, 1)
    );
    assert_eq!(cloaks.effects[0].tags, vec!["settler".to_string()]);
    assert_eq!(cloaks.effects[1].tags, vec!["settler".to_string()]);
}

#[test]
fn arrow_slits_has_arrow_range_effect() {
    let data = load();
    let arrow_slits = tech(&data, "arrow_slits");
    assert_eq!(arrow_slits.effects.len(), 1);
    let effect = &arrow_slits.effects[0];
    assert_eq!(effect.stat, Stat::ArrowRangeTiles);
    assert_eq!(effect.op, Op::Add);
    assert_eq!(effect.value, 1);
    assert_eq!(effect.tags, vec!["building".to_string()]);
}

#[test]
fn era_requirements_are_loaded() {
    let data = load();
    let era2 = tech(&data, "era_2");
    assert_eq!(era2.kind, TechKind::Era);
    let keys: Vec<&str> = era2
        .requires_any
        .iter()
        .map(|id| data.building(*id).unwrap().key.as_str())
        .collect();
    assert_eq!(
        keys,
        ["granary", "sawpit", "quarry_post", "barracks", "harbor"]
    );
    assert_eq!(era2.requires_any_n, 2);
    assert!(era2.requires_any_alt.is_empty());
    assert_eq!(era2.requires_any_alt_n, 0);
    assert_eq!(era2.cost.food, 450_000);
    assert_eq!(era2.research_ticks, 2_000);

    let era3 = tech(&data, "era_3");
    assert_eq!(era3.kind, TechKind::Era);
    assert_eq!(era3.era, 2);
    assert_eq!((era3.cost.food, era3.cost.gold), (700_000, 300_000));
    assert_eq!(era3.research_ticks, 2_700);

    let era4 = tech(&data, "era_4");
    assert_eq!(era4.kind, TechKind::Era);
    assert_eq!(era4.era, 3);
    assert_eq!((era4.cost.food, era4.cost.gold), (1_000_000, 750_000));
    assert_eq!(era4.research_ticks, 3_300);
    let alt: Vec<&str> = era4
        .requires_any_alt
        .iter()
        .map(|id| data.building(*id).unwrap().key.as_str())
        .collect();
    assert_eq!(alt, ["keep"]);
    assert_eq!(era4.requires_any_alt_n, 1);
}

#[test]
fn economy_is_era_one_and_normal_techs_stand_alone() {
    let data = load();
    let early_buildings = ["hall", "sawpit", "quarry_post", "granary"];
    for tech in data.techs() {
        match tech.kind {
            TechKind::Normal => {
                assert!(tech.requires.is_empty(), "{} has requires", tech.key);
                let building = data.building(tech.building).unwrap();
                if early_buildings.contains(&building.key.as_str()) {
                    assert_eq!(tech.era, 1, "{} must be era 1", tech.key);
                }
            }
            TechKind::Era => {
                assert!(tech.effects.is_empty(), "{} has effects", tech.key);
            }
        }
    }
}

#[test]
fn requires_tech_resolves_to_the_declared_tech() {
    let data = load();
    let powder = data.tech_key("black_powder").unwrap();
    let towers = data.tech_key("tower_bombards").unwrap();
    for key in ["gunner", "bombard"] {
        let id = data.unit_key(key).unwrap();
        assert_eq!(data.unit(id).unwrap().requires_tech, Some(powder));
    }
    let id = data.building_key("bombard_tower").unwrap();
    assert_eq!(data.building(id).unwrap().requires_tech, Some(towers));
    assert_eq!(
        data.units().filter(|u| u.requires_tech.is_some()).count(),
        2
    );
    assert_eq!(
        data.buildings()
            .filter(|b| b.requires_tech.is_some())
            .count(),
        1
    );
}

#[test]
fn validation_rejects_bad_effect_vocabulary() {
    let error = tech_error(
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carts\", op = \"add\", value = 5, tags = [\"settler\"] }]",
    );
    assert_error!(
        error,
        "tech \"shoulder_packs\": effect stat unknown \"carts\""
    );
    let error = tech_error(
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carry\", op = \"sub\", value = 5, tags = [\"settler\"] }]",
    );
    assert_error!(error, "tech \"shoulder_packs\": effect op unknown \"sub\"");
    let error = tech_error("value = 1100", "value = 0");
    assert_error!(
        error,
        "tech \"pull_carts\": effect mul_permille value 0 must be > 0"
    );
    let error = tech_error(
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"solider\"] }]",
    );
    assert_error!(
        error,
        "tech \"shoulder_packs\": effect tag unknown unit tag or unit \"solider\""
    );
    let error = tech_error("tags = [\"tree\"]", "tags = [\"bush\"]");
    assert_error!(
        error,
        "tech \"honed_axes\": effect gather_permille tag unknown node \"bush\""
    );
}

#[test]
fn validation_rejects_bad_tech_fields() {
    let error = tech_error(
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 5",
    );
    assert_error!(error, "tech \"shoulder_packs\": era 5 out of range 1..=4");
    let error = tech_error(
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1\nbuilding = \"hall\"",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1\nbuilding = \"town_center\"",
    );
    assert_error!(
        error,
        "tech \"shoulder_packs\": building unknown \"town_center\""
    );
    let error = tech_error("requires = []", "requires = [\"ghost\"]");
    assert_error!(
        error,
        "tech \"shoulder_packs\": requires unknown tech \"ghost\""
    );
    let error = tech_error(
        "id = \"era_2\"\nname = \"Advance to Freehold\"\nera = 1\nbuilding = \"hall\"\ncost = { food = 450 }\nresearch_s = 100\nrequires = []\nkind = \"era\"\neffects = []",
        "id = \"era_2\"\nname = \"Advance to Freehold\"\nera = 1\nbuilding = \"hall\"\ncost = { food = 450 }\nresearch_s = 100\nrequires = []\nkind = \"era\"\neffects = [{ stat = \"attack\", op = \"add\", value = 1 }]",
    );
    assert_error!(error, "tech \"era_2\": kind \"era\" must have no effects");
    let error = tech_error(
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1\nbuilding = \"hall\"\ncost = { food = 100 }\nresearch_s = 30\nrequires = []\nkind = \"normal\"",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1\nbuilding = \"hall\"\ncost = { food = 100 }\nresearch_s = 30\nrequires = []\nkind = \"weird\"",
    );
    assert_error!(error, "tech \"shoulder_packs\": kind unknown \"weird\"");
    let error = tech_error("research_s = 30", "research_s = 0");
    assert_error!(error, "tech \"shoulder_packs\": research_s 0 must be > 0");
    let error = tech_error("cost = { food = 100 }", "cost = { food = -1 }");
    assert_error!(error, "tech \"shoulder_packs\": cost.food is negative");
}

#[test]
fn validation_rejects_bad_requires_any() {
    let error = tech_error(
        "requires_any = [\"granary\", \"sawpit\"",
        "requires_any = [\"ghost\", \"sawpit\"",
    );
    assert_error!(
        error,
        "tech \"era_2\": requires_any unknown building \"ghost\""
    );
    let error = tech_error("requires_any_n = 2", "requires_any_n = 6");
    assert_error!(error, "tech \"era_2\": requires_any_n 6 exceeds 5 entries");
    let error = tech_error("requires_any_n = 2", "requires_any_n = 0");
    assert_error!(
        error,
        "tech \"era_2\": requires_any_n is 0 but requires_any is not empty"
    );
    let error = tech_error(
        "requires_any = [\"granary\", \"sawpit\"",
        "requires_any = [\"granary\", \"granary\"",
    );
    assert_error!(
        error,
        "tech \"era_2\": duplicate requires_any building \"granary\""
    );
    let error = tech_error(
        "requires_any_alt = [\"keep\"]",
        "requires_any_alt = [\"ghost\"]",
    );
    assert_error!(
        error,
        "tech \"era_4\": requires_any_alt unknown building \"ghost\""
    );
    let error = tech_error("requires_any_alt_n = 1", "requires_any_alt_n = 2");
    assert_error!(
        error,
        "tech \"era_4\": requires_any_alt_n 2 exceeds 1 entries"
    );
    let error = tech_error("requires_any_alt_n = 1", "requires_any_alt_n = 0");
    assert_error!(
        error,
        "tech \"era_4\": requires_any_alt_n is 0 but requires_any_alt is not empty"
    );
    let error = tech_error(
        "requires_any_n = 2\n\n[[tech]]\nid = \"era_3\"",
        "requires_any_n = 2\nrequires_any_alt_n = 1\n\n[[tech]]\nid = \"era_3\"",
    );
    assert_error!(
        error,
        "tech \"era_2\": requires_any_alt_n is 1 but requires_any_alt is empty"
    );
}

#[test]
fn requires_tech_unknown_is_rejected() {
    let error = unit_error(
        "id = \"gunner\"\nname = \"Gunner\"\nera = 4\nfrom = \"archery_yard\"\nrequires_tech = \"black_powder\"",
        "id = \"gunner\"\nname = \"Gunner\"\nera = 4\nfrom = \"archery_yard\"\nrequires_tech = \"ghost_powder\"",
    );
    assert_error!(
        error,
        "unit \"gunner\": requires_tech unknown tech \"ghost_powder\""
    );
    let error = building_error(
        "id = \"bombard_tower\"\nname = \"Bombard Tower\"\nera = 4\nrequires_tech = \"tower_bombards\"",
        "id = \"bombard_tower\"\nname = \"Bombard Tower\"\nera = 4\nrequires_tech = \"ghost_towers\"",
    );
    assert_error!(
        error,
        "building \"bombard_tower\": requires_tech unknown tech \"ghost_towers\""
    );
}

#[test]
fn techs_toml_errors_carry_the_techs_file_label() {
    let error = fail(UNITS, BUILDINGS, RESOURCES, "[[tech]\n", "");
    assert_eq!(error.file, "techs.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = tech_error(
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 1",
        "id = \"shoulder_packs\"\nname = \"Shoulder Packs\"\nera = 0",
    );
    assert_eq!(error.file, "techs.toml");
    assert_error!(error, "tech \"shoulder_packs\": era 0 out of range 1..=4");
    let error = fail(
        UNITS,
        BUILDINGS,
        RESOURCES,
        &changed(TECHS, "research_s = 30", "research_s = 30\nextra = 1"),
        "",
    );
    assert_eq!(error.file, "techs.toml");
    assert!(error.to_string().contains("extra"), "{error}");
}

#[test]
fn arrow_slits_is_the_only_arrow_range_producer() {
    let data = load();
    let producers: Vec<&str> = data
        .techs()
        .filter(|t| t.effects.iter().any(|e| e.stat == Stat::ArrowRangeTiles))
        .map(|t| t.key.as_str())
        .collect();
    assert_eq!(producers, ["arrow_slits"]);
}
