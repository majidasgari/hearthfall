use hf_core::Resource;
use hf_data::{GameData, LoadError, NodeDef, data_hash, load_default, load_from_str};

const UNITS: &str = include_str!("../../../assets/data/units.toml");
const BUILDINGS: &str = include_str!("../../../assets/data/buildings.toml");
const RESOURCES: &str = include_str!("../../../assets/data/resources.toml");
const TECHS: &str = include_str!("../../../assets/data/techs.toml");

fn load() -> GameData {
    load_default().expect("default data must load")
}

fn node<'a>(data: &'a GameData, key: &str) -> &'a NodeDef {
    let id = data
        .node_key(key)
        .unwrap_or_else(|| panic!("missing node key {key}"));
    data.node(id)
        .unwrap_or_else(|| panic!("missing node def {key}"))
}

fn fail(resources: &str) -> LoadError {
    load_from_str(UNITS, BUILDINGS, resources, TECHS, "").expect_err("expected a load error")
}

fn changed(text: &str, from: &str, to: &str) -> String {
    let changed = text.replacen(from, to, 1);
    assert_ne!(changed.as_str(), text, "pattern not found: {from:?}");
    changed
}

fn node_error(from: &str, to: &str) -> LoadError {
    fail(&changed(RESOURCES, from, to))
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
fn twelve_nodes_load_with_tabled_values() {
    let data = load();
    assert_eq!(data.node_count(), 12);
    assert_eq!(data.nodes().count(), 12);
    let expected = [
        (
            "berry_bush",
            "Berry Bush",
            Resource::Food,
            130_000,
            16,
            false,
            0,
        ),
        ("goat", "Goat", Resource::Food, 100_000, 17, false, 900),
        ("elk", "Elk", Resource::Food, 140_000, 20, false, 1000),
        ("tusker", "Tusker", Resource::Food, 340_000, 20, false, 800),
        ("field", "Field", Resource::Food, 200_000, 18, false, 0),
        (
            "shore_fish",
            "Shore Fish",
            Resource::Food,
            220_000,
            20,
            false,
            0,
        ),
        (
            "deep_fish",
            "Deep Fish",
            Resource::Food,
            220_000,
            15,
            false,
            0,
        ),
        (
            "fish_trap",
            "Fish Trap",
            Resource::Food,
            700_000,
            15,
            true,
            0,
        ),
        ("tree", "Tree", Resource::Timber, 100_000, 19, true, 0),
        ("gold", "Gold", Resource::Gold, 800_000, 18, true, 0),
        ("stone", "Stone", Resource::Stone, 350_000, 17, true, 0),
        ("relic", "Relic", Resource::Gold, 0, 1, false, 0),
    ];
    for (index, (key, name, yields, amount_milli, rate_per_tick, blocks, speed)) in
        expected.into_iter().enumerate()
    {
        let node = node(&data, key);
        assert_eq!(usize::from(node.def_id.0), 80 + index);
        assert_eq!(node.key, key);
        assert_eq!(node.name, name);
        assert_eq!(node.yields, yields);
        assert_eq!(node.amount_milli, amount_milli);
        assert_eq!(node.rate_per_tick, rate_per_tick);
        assert_eq!(node.blocks, blocks);
        assert_eq!(node.speed, speed);
        assert_eq!(node.is_animal(), matches!(key, "goat" | "elk" | "tusker"));
    }
    assert_eq!(node(&data, "tree").rate_per_tick, 19);
    assert_eq!(node(&data, "berry_bush").amount_milli, 130_000);
}

#[test]
fn node_ids_in_other_tables_are_not_a_collision() {
    let data = load();
    for key in ["field", "fish_trap"] {
        let node_id = data
            .node_key(key)
            .unwrap_or_else(|| panic!("missing node key {key}"));
        let building_id = data
            .building_key(key)
            .unwrap_or_else(|| panic!("missing building key {key}"));
        assert_ne!(node_id, building_id);
        assert!(data.node(node_id).is_some());
        assert!(data.building(building_id).is_some());
    }
}

#[test]
fn data_hash_changes_when_a_node_number_changes() {
    let first = load();
    let resources = changed(RESOURCES, "amount = 130", "amount = 131");
    let data = load_from_str(UNITS, BUILDINGS, &resources, TECHS, "").unwrap();
    assert_ne!(data_hash(&first), data_hash(&data));
}

#[test]
fn validation_node_id_rules() {
    let error = node_error("id = \"berry_bush\"", "id = \"Berry_Bush\"");
    assert_error!(error, "node \"Berry_Bush\": id must match [a-z0-9_]+");
    let error = node_error("id = \"berry_bush\"", "id = \"\"");
    assert_error!(error, "node \"\": id must not be empty");
    let error = node_error("id = \"gold\"", "id = \"stone\"");
    assert_error!(error, "node \"stone\": duplicate id");
}

#[test]
fn validation_node_yields() {
    let error = node_error("yields = \"timber\"", "yields = \"wood\"");
    assert_error!(error, "node \"tree\": yields unknown resource \"wood\"");
}

#[test]
fn validation_node_amount() {
    let error = node_error("amount = 130", "amount = 0");
    assert_error!(error, "node \"berry_bush\": amount 0 must be > 0");
    let huge = i64::MAX;
    let error = node_error("amount = 130", &format!("amount = {huge}"));
    assert_error!(
        error,
        &format!("node \"berry_bush\": amount {huge} is too large")
    );
}

#[test]
fn validation_node_rate() {
    let error = node_error("rate = 320", "rate = 0");
    assert_error!(error, "node \"berry_bush\": rate 0 must be > 0");
    let error = node_error("rate = 320", "rate = 330");
    assert_error!(
        error,
        "node \"berry_bush\": rate 330 is not a multiple of 20"
    );
    let error = node_error("rate = 320", "rate = 85899345920");
    assert_error!(error, "node \"berry_bush\": rate 85899345920 is too large");
}

#[test]
fn validation_node_speed() {
    let error = node_error("speed = 0", "speed = -20");
    assert_error!(error, "node \"berry_bush\": speed -20 must be >= 0");
    let error = node_error("speed = 0", "speed = 10");
    assert_error!(
        error,
        "node \"berry_bush\": speed 10 is not a multiple of 20"
    );
    let error = node_error("speed = 0", "speed = 2147483660");
    assert_error!(error, "node \"berry_bush\": speed 2147483660 is too large");
}

#[test]
fn validation_animal_nodes() {
    let error = node_error("speed = 900", "speed = 0");
    assert_error!(error, "node \"goat\": animal speed 0 must be > 0");
    let error = node_error("blocks = false\nspeed = 900", "blocks = true\nspeed = 900");
    assert_error!(error, "node \"goat\": animal blocks must be false");
    let error = node_error("blocks = false\nspeed = 900", "blocks = true\nspeed = 0");
    assert_error!(error, "node \"goat\": animal speed 0 must be > 0");
    assert_error!(error, "node \"goat\": animal blocks must be false");
}

#[test]
fn required_node_fields_are_required() {
    for (from, field) in [
        ("id = \"berry_bush\"\n", "id"),
        ("name = \"Berry Bush\"\n", "name"),
        ("yields = \"timber\"\n", "yields"),
        ("amount = 130\n", "amount"),
        ("rate = 380\n", "rate"),
    ] {
        let error = fail(&changed(RESOURCES, from, ""));
        assert_eq!(error.file, "resources.toml");
        assert!(error.to_string().contains(field), "{error}");
    }
}

#[test]
fn node_postcard_round_trip() {
    let data = load();
    let bytes = postcard::to_allocvec(&data).unwrap();
    let decoded: GameData = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, data);
    assert_eq!(node(&decoded, "tree"), node(&data, "tree"));
}
