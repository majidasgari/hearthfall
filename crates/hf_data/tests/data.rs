use hf_data::{
    BuildingDef, Def, GameData, LoadError, Op, Stat, UnitDef, data_hash, load_default,
    load_from_str,
};
const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");
const TECHS: &str = include_str!("../../../assets/data/techs.toml");
const FACTIONS: &str = include_str!("../../../assets/data/factions.toml");
fn load() -> GameData {
    load_default().expect("default data must load")
}
fn unit<'a>(data: &'a GameData, key: &str) -> &'a UnitDef {
    let id = data
        .unit_key(key)
        .unwrap_or_else(|| panic!("missing unit key {key}"));
    data.unit(id)
        .unwrap_or_else(|| panic!("missing unit def {key}"))
}
fn building<'a>(data: &'a GameData, key: &str) -> &'a BuildingDef {
    let id = data
        .building_key(key)
        .unwrap_or_else(|| panic!("missing building key {key}"));
    data.building(id)
        .unwrap_or_else(|| panic!("missing building def {key}"))
}
fn fail(units: &str, buildings: &str, resources: &str, techs: &str, factions: &str) -> LoadError {
    load_from_str(units, buildings, resources, techs, factions).expect_err("expected a load error")
}
fn changed(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(changed.as_str(), text, "pattern not found: {from:?}");
    changed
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
fn default_data_has_expected_counts() {
    let data = load();
    assert_eq!(
        (data.unit_count(), data.building_count(), data.node_count()),
        (54, 25, 12)
    );
    assert_eq!(data.units().count(), 54);
    assert_eq!(data.buildings().count(), 25);
    assert_eq!(data.nodes().count(), 12);
    assert_eq!((data.tech_count(), data.techs().count()), (60, 60));
    assert_eq!((data.faction_count(), data.factions().count()), (8, 8));
}
#[test]
fn def_ids_follow_file_order() {
    let data = load();
    assert_eq!(data.defs.len(), 159);
    for (index, def) in data.defs.iter().enumerate() {
        let id = match def {
            Def::Unit(unit) => unit.def_id,
            Def::Building(building) => building.def_id,
            Def::Node(node) => node.def_id,
            Def::Tech(tech) => tech.def_id,
            Def::Faction(faction) => faction.def_id,
        };
        assert_eq!(usize::from(id.0), index);
    }
    assert!(data.unit_key("settler").unwrap().0 < 54);
    assert_eq!(data.unit_key("ember_cannoneer_4").unwrap().0, 53);
    assert_eq!(data.building_key("hall").unwrap().0, 54);
    assert_eq!(data.building_key("keep").unwrap().0, 76);
    assert_eq!(data.node_key("berry_bush").unwrap().0, 79);
    assert_eq!(data.tech_key("shoulder_packs").unwrap().0, 91);
    assert_eq!(data.tech_key("era_4").unwrap().0, 134);
    assert_eq!(data.faction_key("aldermere").unwrap().0, 151);
    assert_eq!(data.faction_key("ashfeld").unwrap().0, 158);
}
#[test]
fn spec_spot_checks() {
    let data = load();
    let settler = unit(&data, "settler");
    assert_eq!(settler.cost.food, 50_000);
    assert_eq!(settler.train_ticks, 440);
    assert_eq!(settler.speed, 900);
    let hall = building(&data, "hall");
    assert_eq!(hall.cost.timber, 300_000);
    assert_eq!(hall.cost.stone, 120_000);
    assert_eq!(hall.hp, 2400);
    assert_eq!((hall.w, hall.h), (4, 4));
    assert_eq!(hall.build_ticks, 2800);
    assert_eq!(hall.pop, 5);
    assert_eq!(hall.garrison, 15);
    let warden = unit(&data, "warden");
    assert_eq!((warden.hp, warden.attack), (80, 13));
    assert_eq!((warden.armor_melee, warden.armor_pierce), (1, 2));
    let bombard = unit(&data, "bombard");
    assert!(
        bombard
            .bonuses
            .iter()
            .any(|bonus| bonus.against == "building" && bonus.amount == 180)
    );
    assert_eq!(unit(&data, "gunner").accuracy_permille, 700);
    let great_sling = unit(&data, "great_sling");
    assert_eq!((great_sling.min_range, great_sling.range), (4, 16));
    let spear_levy = unit(&data, "spear_levy");
    assert!(
        spear_levy
            .bonuses
            .iter()
            .any(|bonus| bonus.against == "mounted" && bonus.amount == 12)
    );
    let powder_raft = unit(&data, "powder_raft");
    assert_eq!(powder_raft.reload_ticks, 0);
    assert_eq!(powder_raft.attack, 110);
    let timber_gate = building(&data, "timber_gate");
    assert_eq!((timber_gate.w, timber_gate.h), (1, 4));
    let great_monument = building(&data, "great_monument");
    assert_eq!((great_monument.w, great_monument.h), (5, 5));
}
#[test]
fn stat_and_op_render_toml_vocabulary() {
    assert_eq!(Stat::GatherPermille.as_str(), "gather_permille");
    assert_eq!(Stat::BuildingHpPermille.as_str(), "building_hp_permille");
    assert_eq!(Op::Add.as_str(), "add");
    assert_eq!(Op::MulPermille.as_str(), "mul_permille");
}
#[test]
fn upgrade_chain_resolves_by_id() {
    let data = load();
    let chain = ["levy", "footman", "swordguard", "warden"];
    for pair in chain.windows(2) {
        let current = unit(&data, pair[0]);
        assert_eq!(Some(unit(&data, pair[1]).def_id), current.upgrades_to);
    }
    assert_eq!(unit(&data, "warden").upgrades_to, None);
}
#[test]
fn data_hash_is_stable_and_sensitive() {
    let first = load();
    let second = load();
    assert_eq!(data_hash(&first), data_hash(&second));
    let changed_units = changed(UNITS, "cost = { food = 50 }", "cost = { food = 51 }");
    let data = load_from_str(&changed_units, BUILDINGS, RESOURCES, TECHS, FACTIONS).unwrap();
    assert_ne!(data_hash(&first), data_hash(&data));
    let changed_techs = changed(TECHS, "research_s = 30", "research_s = 31");
    let data = load_from_str(UNITS, BUILDINGS, RESOURCES, &changed_techs, FACTIONS).unwrap();
    assert_ne!(data_hash(&first), data_hash(&data));
    let changed_factions = changed(FACTIONS, "name = \"Aldermere\"", "name = \"Aldermer\"");
    let data = load_from_str(UNITS, BUILDINGS, RESOURCES, TECHS, &changed_factions).unwrap();
    assert_ne!(data_hash(&first), data_hash(&data));
}
#[test]
fn validation_reports_every_message() {
    let text = changed(
        UNITS,
        "era = 1\nfrom = \"hall\"",
        "era = 0\nfrom = \"hall\"",
    );
    let text = changed(&text, "speed = 900", "speed = 0");
    let error = fail(&text, BUILDINGS, RESOURCES, TECHS, "");
    assert_error!(error, "unit \"settler\": era 0 out of range 1..=4");
    assert_error!(error, "unit \"settler\": speed 0 must be > 0");
}
#[test]
fn huge_inputs_become_load_errors() {
    let huge = "9223372036854775807";
    let error = unit_error(
        "cost = { food = 50 }",
        &format!("cost = {{ food = {huge} }}"),
    );
    assert_error!(
        error,
        &format!("unit \"settler\": cost.food {huge} is too large")
    );
    let error = unit_error(
        "cost = { food = 50 }\ntrain_s = 22",
        &format!("cost = {{ food = 50 }}\ntrain_s = {huge}"),
    );
    assert_error!(
        error,
        &format!("unit \"settler\": train_s {huge} is too large")
    );
    let error = building_error("build_s = 900", &format!("build_s = {huge}"));
    assert_error!(
        error,
        &format!("building \"great_monument\": build_s {huge} is too large")
    );
    let error = unit_error(
        "reload_ms = 2000\nspeed = 900",
        &format!("reload_ms = {huge}\nspeed = 900"),
    );
    assert_error!(
        error,
        &format!("unit \"settler\": reload_ms {huge} is too large")
    );
}
#[test]
fn validation_unit_id_rules() {
    let error = unit_error("id = \"settler\"", "id = \"Settler\"");
    assert_error!(error, "unit \"Settler\": id must match [a-z0-9_]+");
    let error = unit_error("id = \"levy\"", "id = \"\"");
    assert_error!(error, "unit \"\": id must not be empty");
    let error = unit_error("id = \"levy\"", "id = \"settler\"");
    assert_error!(error, "unit \"settler\": duplicate id");
    let error = unit_error("id = \"levy\"", "id = \"hall\"");
    assert_error!(error, "unit \"hall\": id already used by a building");
}
#[test]
fn validation_building_id_rules() {
    let error = building_error("id = \"cottage\"", "id = \"hall\"");
    assert_error!(error, "building \"hall\": duplicate id");
    let error = building_error("id = \"cottage\"", "id = \"settler\"");
    assert_error!(error, "building \"settler\": id already used by a unit");
}
#[test]
fn validation_era_and_cost() {
    let error = unit_error("era = 1\nfrom = \"hall\"", "era = 0\nfrom = \"hall\"");
    assert_error!(error, "unit \"settler\": era 0 out of range 1..=4");
    let error = building_error("name = \"Hall\"\nera = 1", "name = \"Hall\"\nera = 5");
    assert_error!(error, "building \"hall\": era 5 out of range 1..=4");
    let error = unit_error("cost = { food = 50 }", "cost = { food = -1 }");
    assert_error!(error, "unit \"settler\": cost.food is negative");
    let error = building_error(
        "cost = { timber = 300, stone = 120 }",
        "cost = { timber = 300, stone = -1 }",
    );
    assert_error!(error, "building \"hall\": cost.stone is negative");
}
#[test]
fn validation_combat_stats() {
    let error = unit_error("hp = 80\nattack = 13", "hp = 0\nattack = 13");
    assert_error!(error, "unit \"warden\": hp 0 must be > 0");
    let error = unit_error(
        "attack = 13\narmor_melee = 1\narmor_pierce = 2",
        "attack = -1\narmor_melee = 1\narmor_pierce = 2",
    );
    assert_error!(error, "unit \"warden\": attack -1 must be >= 0");
    let error = building_error("hp = 2400", "hp = 0");
    assert_error!(error, "building \"hall\": hp 0 must be > 0");
    let error = building_error("attack = 100\nrange = 8", "attack = -1\nrange = 8");
    assert_error!(error, "building \"bombard_tower\": attack -1 must be >= 0");
}
#[test]
fn validation_speed_and_range() {
    let error = unit_error("speed = 900", "speed = 0");
    assert_error!(error, "unit \"settler\": speed 0 must be > 0");
    let error = unit_error(
        "speed = 960\nline = \"levy\"\nupgrades_to = \"footman\"",
        "speed = 950\nline = \"levy\"\nupgrades_to = \"footman\"",
    );
    assert_error!(error, "unit \"levy\": speed 950 is not a multiple of 20");
    let error = unit_error("range = 16", "range = 25");
    assert_error!(error, "unit \"great_sling\": range 25 must be <= 24");
    let error = unit_error("min_range = 4", "min_range = 20");
    assert_error!(
        error,
        "unit \"great_sling\": min_range 20 must be <= range 16"
    );
    let error = building_error("attack = 100\nrange = 8", "attack = 100\nrange = 25");
    assert_error!(error, "building \"bombard_tower\": range 25 must be <= 24");
}
#[test]
fn validation_train_fields() {
    let error = unit_error(
        "from = \"hall\"\ncost = { food = 50 }",
        "cost = { food = 50 }",
    );
    assert_error!(
        error,
        "unit \"settler\": from is required when train_s is set"
    );
    let error = unit_error("cost = { food = 50 }\ntrain_s = 22", "cost = { food = 50 }");
    assert_error!(
        error,
        "unit \"settler\": train_s is required when from is set"
    );
    let error = unit_error(
        "cost = { food = 50 }\ntrain_s = 22",
        "cost = { food = 50 }\ntrain_s = 0",
    );
    assert_error!(error, "unit \"settler\": train_s must be > 0");
    let error = unit_error(
        "reload_ms = 2000\nspeed = 900",
        "reload_ms = 0\nspeed = 900",
    );
    assert_error!(
        error,
        "unit \"settler\": reload_ms must be > 0 when attack > 0"
    );
}
#[test]
fn validation_train_references() {
    let error = unit_error("from = \"hall\"", "from = \"town_center\"");
    assert_error!(
        error,
        "unit \"settler\": from unknown building \"town_center\""
    );
    let error = unit_error("from = \"barracks\"", "from = \"hall\"");
    assert_error!(error, "unit \"levy\": building \"hall\" does not train it");
    let error = building_error(
        "trains = [\"levy\", \"spear_levy\"]",
        "trains = [\"levy\", \"spear_levy\", \"ghost\"]",
    );
    assert_error!(
        error,
        "building \"barracks\": trains unknown unit \"ghost\""
    );
    let error = building_error(
        "trains = [\"levy\", \"spear_levy\"]",
        "trains = [\"levy\", \"spear_levy\", \"bowman\"]",
    );
    assert_error!(
        error,
        "building \"barracks\": trains unit \"bowman\" whose from is not this building"
    );
}
#[test]
fn validation_upgrades() {
    let error = unit_error("upgrades_to = \"footman\"", "upgrades_to = \"ghost\"");
    assert_error!(error, "unit \"levy\": upgrades_to unknown unit \"ghost\"");
    let error = unit_error("upgrades_to = \"footman\"", "upgrades_to = \"knight\"");
    assert_error!(
        error,
        "unit \"levy\": upgrades_to \"knight\" has a different line"
    );
    let error = unit_error("line = \"settler\"", "line = \"\"");
    assert_error!(error, "unit \"settler\": line must not be empty");
}
#[test]
fn validation_tags_and_bonuses() {
    let error = unit_error(
        "line = \"settler\"\ntags = [\"civilian\"]",
        "line = \"settler\"\ntags = [\"solider\"]",
    );
    assert_error!(error, "unit \"settler\": unknown tag \"solider\"");
    let error = unit_error(
        "line = \"settler\"\ntags = [\"civilian\"]",
        "line = \"settler\"\ntags = [\"civilian\", \"civilian\"]",
    );
    assert_error!(error, "unit \"settler\": duplicate tag \"civilian\"");
    let error = unit_error(
        "bonuses = [{ against = \"building\", amount = 180 }]",
        "bonuses = [{ against = \"wall\", amount = 180 }]",
    );
    assert_error!(error, "unit \"bombard\": unknown bonus target \"wall\"");
    let error = unit_error(
        "bonuses = [{ against = \"building\", amount = 180 }]",
        "bonuses = [{ against = \"building\", amount = 0 }]",
    );
    assert_error!(
        error,
        "unit \"bombard\": bonus against \"building\" has amount 0"
    );
}
#[test]
fn validation_building_fields() {
    let error = building_error("w = 5", "w = 0");
    assert_error!(error, "building \"great_monument\": w 0 out of range 1..=8");
    let error = building_error("h = 5", "h = 9");
    assert_error!(error, "building \"great_monument\": h 9 out of range 1..=8");
    let error = building_error("needs = [\"barracks\"]", "needs = [\"barrack\"]");
    assert_error!(
        error,
        "building \"archery_yard\": needs unknown building \"barrack\""
    );
    let error = building_error(
        "dropoff = [\"food\", \"timber\", \"gold\", \"stone\"]",
        "dropoff = [\"food\", \"timber\", \"gold\", \"wood\"]",
    );
    assert_error!(
        error,
        "building \"hall\": dropoff unknown resource \"wood\""
    );
    let error = building_error("reload_ms = 3400", "reload_ms = 0");
    assert_error!(
        error,
        "building \"bombard_tower\": reload_ms must be > 0 when attack > 0"
    );
}
