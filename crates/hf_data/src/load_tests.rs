use super::load_from_str;

const UNITS: &str = "[[unit]]\nid = \"x\"\nname = \"X\"\nera = 1\ncost = { food = 1 }\nhp = 10\nattack = 0\narmor_melee = 0\narmor_pierce = 0\nrange = 0\nreload_ms = 0\nspeed = 100\nline = \"x\"\nsight = 1\n";
const BUILDINGS: &str = "[[building]]\nid = \"b\"\nname = \"B\"\nera = 1\nbuild_s = 20\nhp = 100\nw = 1\nh = 1\nsight = 1\n";
const NODES: &str =
    "[[node]]\nid = \"tree\"\nname = \"Tree\"\nyields = \"timber\"\namount = 100\nrate = 380\n";
const TECHS: &str = "[[tech]]\nid = \"t\"\nname = \"T\"\nera = 1\nbuilding = \"b\"\ncost = { food = 1 }\nresearch_s = 1\n";
const FACTIONS: &str = "";

#[test]
fn syntax_errors_include_file_and_line() {
    let error = load_from_str("[[unit]\n", BUILDINGS, NODES, TECHS, FACTIONS).unwrap_err();
    assert_eq!(error.file, "units.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = load_from_str(UNITS, "[[building]\n", NODES, TECHS, FACTIONS).unwrap_err();
    assert_eq!(error.file, "buildings.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = load_from_str(UNITS, BUILDINGS, "[[node]\n", TECHS, FACTIONS).unwrap_err();
    assert_eq!(error.file, "resources.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = load_from_str(UNITS, BUILDINGS, NODES, "[[tech]\n", FACTIONS).unwrap_err();
    assert_eq!(error.file, "techs.toml");
    assert!(error.to_string().contains("line"), "{error}");
    let error = load_from_str(UNITS, BUILDINGS, NODES, TECHS, "[[faction]\n").unwrap_err();
    assert_eq!(error.file, "factions.toml");
    assert!(error.to_string().contains("line"), "{error}");
}

#[test]
fn defaults_and_empty_strings() {
    let units = UNITS.replace(
        "sight = 1",
        "from = \"\"\nupgrades_to = \"\"\nrequires_tech = \"\"\nsight = 1",
    );
    let buildings = BUILDINGS.replace("name = \"B\"", "name = \"B\"\nrequires_tech = \"\"");
    let data = load_from_str(&units, &buildings, NODES, TECHS, FACTIONS).unwrap();
    let unit = data.unit(data.unit_key("x").unwrap()).unwrap();
    assert_eq!(
        (unit.accuracy_permille, unit.carry, unit.min_range),
        (1000, 10, 0)
    );
    assert_eq!((unit.from, unit.upgrades_to), (None, None));
    assert_eq!(unit.requires_tech, None);
    let building = data.building(data.building_key("b").unwrap()).unwrap();
    assert_eq!(building.requires_tech, None);
}

#[test]
fn optional_node_fields_default() {
    let data = load_from_str(UNITS, BUILDINGS, NODES, TECHS, FACTIONS).unwrap();
    let node = data.node(data.node_key("tree").unwrap()).unwrap();
    assert!(!node.blocks);
    assert_eq!(node.speed, 0);
    assert_eq!((node.amount_milli, node.rate_per_tick), (100_000, 19));
    assert_eq!(data.node_count(), 1);
    assert_eq!(data.node(node.def_id), Some(node));
    assert_eq!(data.faction_count(), 0);
}
