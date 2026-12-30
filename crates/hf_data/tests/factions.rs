use hf_data::{FactionDef, GameData, LoadError, Op, Stat, TechKind, load_default, load_from_str};

const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");
const TECHS: &str = include_str!("../../../assets/data/techs.toml");
const FACTIONS: &str = include_str!("../../../assets/data/factions.toml");

const EXPECTED_FACTIONS: &str = "\
aldermere|Aldermere|mere_longbow|mere_longbow_4|yew_staves|volley_drill
korvash|Korvash|steppe_lasso|steppe_lasso_4|remount|endless_herds
durnholt|Durnholt|shieldbreaker|shieldbreaker_4|deep_foundations|iron_gates
saltreach|Saltreach|reef_corsair|reef_corsair_4|tar_hulls|free_ports
vaelmark|Vaelmark|oathsworn|oathsworn_4|war_songs|last_stand
sunmarch|Sunmarch|sun_lancer|sun_lancer_4|pilgrim_roads|radiant_order
thornwood|Thornwood|briar_stalker|briar_stalker_4|snares|living_walls
ashfeld|Ashfeld|ember_cannoneer|ember_cannoneer_4|fine_powder|long_barrels";

fn load() -> GameData {
    load_default().expect("default data must load")
}

fn faction<'a>(data: &'a GameData, key: &str) -> &'a FactionDef {
    let id = data
        .faction_key(key)
        .unwrap_or_else(|| panic!("missing faction key {key}"));
    data.faction(id)
        .unwrap_or_else(|| panic!("missing faction def {key}"))
}

fn fail_factions(factions: &str) -> LoadError {
    load_from_str(UNITS, BUILDINGS, RESOURCES, TECHS, factions).expect_err("expected a load error")
}

fn changed(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(changed.as_str(), text, "pattern not found: {from:?}");
    changed
}

fn faction_error(from: &str, to: &str) -> LoadError {
    fail_factions(&changed(FACTIONS, from, to))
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
fn default_factions_load_in_expected_order() {
    let data = load();
    assert_eq!(data.faction_count(), 8);
    assert_eq!(data.factions().count(), 8);
    for (index, line) in EXPECTED_FACTIONS.lines().enumerate() {
        let fields: Vec<&str> = line.split('|').collect();
        let (key, name, unit, upgrade, tech_3, tech_4) = (
            fields[0], fields[1], fields[2], fields[3], fields[4], fields[5],
        );
        let def = faction(&data, key);
        assert_eq!(usize::from(def.def_id.0), 152 + index);
        assert_eq!(def.key, key);
        assert_eq!(def.name, name);
        assert_eq!(Some(def.unit), data.unit_key(unit));
        assert_eq!(Some(def.unit_upgrade), data.unit_key(upgrade));
        assert_eq!(Some(def.tech_3), data.tech_key(tech_3));
        assert_eq!(Some(def.tech_4), data.tech_key(tech_4));
        assert_eq!(data.faction(def.def_id), Some(def));
    }
    assert!(data.faction(data.unit_key("settler").unwrap()).is_none());
}

#[test]
fn faction_effects_load_with_era_res_and_defaults() {
    let data = load();
    let aldermere = faction(&data, "aldermere");
    assert_eq!(aldermere.effects.len(), 3);
    let first = &aldermere.effects[0];
    assert_eq!(
        (first.stat, first.op, first.value, first.era),
        (Stat::RangeTiles, Op::Add, 1, 3)
    );
    assert_eq!(first.tags, vec!["archer".to_string()]);
    assert_eq!(first.res, "");
    assert_eq!(aldermere.effects[1].era, 4);
    let cost = &aldermere.effects[2];
    assert_eq!(
        (cost.stat, cost.op, cost.value, cost.tags.len()),
        (Stat::CostPermille, Op::MulPermille, 750, 1)
    );
    assert_eq!(cost.tags, vec!["field".to_string()]);
    assert_eq!((cost.era, cost.res.as_str()), (0, ""));
    let team = &aldermere.team_effects[0];
    assert_eq!(
        (team.stat, team.op, team.value),
        (Stat::TrainPermille, Op::MulPermille, 870)
    );

    let vaelmark = faction(&data, "vaelmark");
    assert_eq!(vaelmark.effects[1].stat, Stat::SpeedPermille);
    assert_eq!(vaelmark.effects[1].era, 2);

    let thornwood = faction(&data, "thornwood");
    let free_sawpit = &thornwood.effects[1];
    assert_eq!(
        (free_sawpit.stat, free_sawpit.op, free_sawpit.value),
        (Stat::CostPermille, Op::MulPermille, 0)
    );
    assert_eq!(free_sawpit.res, "food");
    assert_eq!(free_sawpit.tags, vec!["sawpit".to_string()]);
    let free_outpost = &thornwood.team_effects[0];
    assert_eq!(
        (free_outpost.value, free_outpost.res.as_str()),
        (0, "stone")
    );

    let sunmarch = faction(&data, "sunmarch");
    assert_eq!(sunmarch.effects[0].stat, Stat::HpPermille);
    assert_eq!(sunmarch.effects[1].stat, Stat::FreeFirstAbbeyTech);
    assert_eq!(sunmarch.team_effects[0].stat, Stat::RelicGoldPermille);
    let ashfeld = faction(&data, "ashfeld");
    assert_eq!(ashfeld.effects[1].res, "food");
    assert_eq!(ashfeld.team_effects[0].stat, Stat::BuildPermille);
}

#[test]
fn empty_factions_string_parses_to_zero_factions() {
    let data = load_from_str(UNITS, BUILDINGS, RESOURCES, TECHS, "").unwrap();
    assert_eq!(data.faction_count(), 0);
    assert_eq!(data.factions().count(), 0);
    assert_eq!(data.defs.len(), 152);
}

#[test]
fn unique_units_and_techs_match_the_contract() {
    let data = load();
    let keep = data.building(data.building_key("keep").unwrap()).unwrap();
    assert_eq!(keep.trains.len(), 9);
    let base_keys = [
        "mere_longbow",
        "steppe_lasso",
        "shieldbreaker",
        "reef_corsair",
        "oathsworn",
        "sun_lancer",
        "briar_stalker",
        "ember_cannoneer",
    ];
    for key in base_keys {
        let id = data.unit_key(key).unwrap();
        assert!(keep.trains.contains(&id), "keep must train {key}");
        let unit = data.unit(id).unwrap();
        assert_eq!(unit.from, Some(keep.def_id));
        assert_eq!(unit.era, 3);
        assert!(unit.upgrades_to.is_some());
    }
    let bow = data.unit(data.unit_key("mere_longbow").unwrap()).unwrap();
    assert_eq!(bow.cost.food, 140_000);
    assert_eq!(bow.cost.timber, 90_000);
    assert_eq!(bow.train_ticks, 680);
    assert_eq!(bow.range, 9);
    assert_eq!(bow.sight, 7);
    let bow_4 = data.unit(data.unit_key("mere_longbow_4").unwrap()).unwrap();
    assert_eq!((bow_4.era, bow_4.from, bow_4.train_ticks), (4, None, 0));
    assert_eq!(bow_4.upgrades_to, None);
    assert_eq!(bow_4.line, bow.line);
    let cannon = data
        .unit(data.unit_key("ember_cannoneer").unwrap())
        .unwrap();
    assert_eq!(cannon.accuracy_permille, 850);
    assert_eq!(cannon.special, vec!["splash".to_string()]);

    let yew = data.tech(data.tech_key("yew_staves").unwrap()).unwrap();
    assert_eq!(yew.era, 3);
    assert_eq!(yew.building, keep.def_id);
    assert_eq!(yew.kind, TechKind::Normal);
    assert_eq!(yew.cost.timber, 150_000);
    assert_eq!(yew.cost.gold, 150_000);
    assert_eq!(yew.research_ticks, 1_000);
    assert_eq!(yew.effects[0].stat, Stat::RangeTiles);
    let final_tech = data.tech(data.tech_key("long_barrels").unwrap()).unwrap();
    assert_eq!((final_tech.era, final_tech.building), (4, keep.def_id));
    assert_eq!(final_tech.effects[0].tags, vec!["siege".to_string()]);
}

#[test]
fn validation_faction_identity_and_name() {
    let error = faction_error("id = \"aldermere\"", "id = \"Aldermere\"");
    assert_error!(error, "faction \"Aldermere\": id must match [a-z0-9_]+");
    let error = faction_error("id = \"aldermere\"", "id = \"\"");
    assert_error!(error, "faction \"\": id must not be empty");
    let error = faction_error("id = \"korvash\"", "id = \"aldermere\"");
    assert_error!(error, "faction \"aldermere\": duplicate id");
    for other in ["levy", "hall", "yew_staves", "tree"] {
        let error = faction_error("id = \"aldermere\"", &format!("id = \"{other}\""));
        assert_error!(
            error,
            &format!("faction \"{other}\": id already used by another table")
        );
    }
    let error = faction_error("name = \"Aldermere\"", "name = \"\"");
    assert_error!(error, "faction \"aldermere\": name must not be empty");
    let error = faction_error("name = \"Aldermere\"", "name = \"   \"");
    assert_error!(error, "faction \"aldermere\": name must not be empty");
}

#[test]
fn validation_faction_unit_references() {
    let error = faction_error("unit = \"mere_longbow\"", "unit = \"ghost\"");
    assert_error!(error, "faction \"aldermere\": unit unknown unit \"ghost\"");
    let error = faction_error("unit = \"mere_longbow\"", "unit = \"levy\"");
    assert_error!(
        error,
        "faction \"aldermere\": unit \"levy\" must be trained at keep"
    );
    let error = faction_error(
        "unit_upgrade = \"mere_longbow_4\"",
        "unit_upgrade = \"ghost\"",
    );
    assert_error!(
        error,
        "faction \"aldermere\": unit_upgrade unknown unit \"ghost\""
    );
    let error = faction_error(
        "unit_upgrade = \"mere_longbow_4\"",
        "unit_upgrade = \"footman\"",
    );
    assert_error!(
        error,
        "faction \"aldermere\": unit_upgrade \"footman\" has a different line"
    );
}

#[test]
fn validation_faction_tech_references() {
    let error = faction_error("tech_3 = \"yew_staves\"", "tech_3 = \"ghost\"");
    assert_error!(
        error,
        "faction \"aldermere\": tech_3 unknown tech \"ghost\""
    );
    let error = faction_error("tech_4 = \"volley_drill\"", "tech_4 = \"ghost\"");
    assert_error!(
        error,
        "faction \"aldermere\": tech_4 unknown tech \"ghost\""
    );
    let error = faction_error("tech_3 = \"yew_staves\"", "tech_3 = \"melee_attack_1\"");
    assert_error!(
        error,
        "faction \"aldermere\": tech_3 \"melee_attack_1\" must have building \"keep\""
    );
    assert_error!(
        error,
        "faction \"aldermere\": tech_3 \"melee_attack_1\" must be era 3"
    );
    let error = faction_error("tech_4 = \"volley_drill\"", "tech_4 = \"yew_staves\"");
    assert_error!(
        error,
        "faction \"aldermere\": tech_4 \"yew_staves\" must be era 4"
    );
}

#[test]
fn validation_faction_effect_vocabulary() {
    let error = faction_error("stat = \"range_tiles\"", "stat = \"reach\"");
    assert_error!(
        error,
        "faction \"aldermere\": effect stat unknown \"reach\""
    );
    let error = faction_error("op = \"add\"", "op = \"sub\"");
    assert_error!(error, "faction \"aldermere\": effect op unknown \"sub\"");
    let error = faction_error("value = 900", "value = -5");
    assert_error!(
        error,
        "faction \"korvash\": effect mul_permille value -5 must be >= 0"
    );
    let error = faction_error(
        "value = 1150, tags = [\"goat\"",
        "value = 0, tags = [\"goat\"",
    );
    assert_error!(
        error,
        "faction \"korvash\": effect mul_permille value 0 must be > 0"
    );
    let error = faction_error("era = 3", "era = 5");
    assert_error!(
        error,
        "faction \"aldermere\": effect era 5 out of range 0..=4"
    );
    let error = faction_error("res = \"food\"", "res = \"wood\"");
    assert_error!(
        error,
        "faction \"thornwood\": effect res unknown resource \"wood\""
    );
    let error = faction_error("tags = [\"tree\"]", "tags = [\"bush\"]");
    assert_error!(
        error,
        "faction \"thornwood\": effect gather_permille tag unknown node \"bush\""
    );
    let error = faction_error("tags = [\"archery_yard\"]", "tags = [\"ghost_yard\"]");
    assert_error!(
        error,
        "faction \"aldermere\": effect tag unknown unit tag or unit \"ghost_yard\""
    );
    let error = faction_error("stat = \"train_permille\"", "stat = \"training\"");
    assert_error!(
        error,
        "faction \"aldermere\": effect stat unknown \"training\""
    );
}

#[test]
fn validation_faction_unknown_fields_are_rejected() {
    let error = fail_factions(&changed(
        FACTIONS,
        "name = \"Aldermere\"",
        "name = \"Aldermere\"\nextra = 1",
    ));
    assert_eq!(error.file, "factions.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let error = fail_factions(&changed(
        FACTIONS,
        "res = \"food\"",
        "res = \"food\", extra = 1",
    ));
    assert_eq!(error.file, "factions.toml");
    assert!(error.to_string().contains("extra"), "{error}");
    let error = fail_factions("[extra]\n");
    assert_eq!(error.file, "factions.toml");
    assert!(error.to_string().contains("extra"), "{error}");
}

#[test]
fn faction_errors_use_faction_file_labels() {
    let error = faction_error("name = \"Aldermere\"", "name = \"\"");
    assert_eq!(error.file, "factions.toml");
    let units = changed(
        UNITS,
        "era = 1\nfrom = \"hall\"",
        "era = 0\nfrom = \"hall\"",
    );
    let factions = changed(FACTIONS, "name = \"Aldermere\"", "name = \"\"");
    let error = load_from_str(&units, BUILDINGS, RESOURCES, TECHS, &factions).unwrap_err();
    assert_eq!(error.file, "units.toml, factions.toml");
    assert_eq!(error.messages.len(), 2);
    assert!(error.messages[0].starts_with("unit \"settler\""));
    assert!(error.messages[1].starts_with("faction \"aldermere\""));
    let techs = changed(TECHS, "research_s = 30", "research_s = 0");
    let error = load_from_str(UNITS, BUILDINGS, RESOURCES, &techs, &factions).unwrap_err();
    assert_eq!(error.file, "techs.toml, factions.toml");
    assert_eq!(error.messages.len(), 2);
}

#[test]
fn tech_effects_validate_era_res_and_allow_cost_zero() {
    let bad_era = changed(
        TECHS,
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"], era = 5 }]",
    );
    let error = load_from_str(UNITS, BUILDINGS, RESOURCES, &bad_era, "").unwrap_err();
    assert_error!(
        error,
        "tech \"shoulder_packs\": effect era 5 out of range 0..=4"
    );
    let bad_res = changed(
        TECHS,
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"], res = \"wood\" }]",
    );
    let error = load_from_str(UNITS, BUILDINGS, RESOURCES, &bad_res, "").unwrap_err();
    assert_error!(
        error,
        "tech \"shoulder_packs\": effect res unknown resource \"wood\""
    );
    let zero_cost = changed(
        TECHS,
        "effects = [{ stat = \"carry\", op = \"add\", value = 5, tags = [\"settler\"] }]",
        "effects = [{ stat = \"cost_permille\", op = \"mul_permille\", value = 0, tags = [] }]",
    );
    assert!(load_from_str(UNITS, BUILDINGS, RESOURCES, &zero_cost, "").is_ok());
    let negative = changed(TECHS, "value = 1100", "value = -5");
    let error = load_from_str(UNITS, BUILDINGS, RESOURCES, &negative, "").unwrap_err();
    assert_error!(
        error,
        "tech \"pull_carts\": effect mul_permille value -5 must be >= 0"
    );
}
