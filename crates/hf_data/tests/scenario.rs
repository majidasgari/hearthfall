use hf_data::load_default;
use hf_data::scenario::{
    Scenario, ScenarioCondition, ScenarioEffect, ScenarioObject, ScenarioPaint, ScenarioPlayer,
    ScenarioTrigger, parse_scenario_str, scenario_to_toml, validate_scenario,
};

const VALID_TOML: &str = r#"
id = "test_scenario"
name = "Test Scenario"
briefing = "A short test briefing."
size = 16
seed = 7
[[player]]
slot = 0
name = "You"
faction = "aldermere"
team = 0
ai = ""
[[player]]
slot = 1
name = "Rival"
faction = "korvash"
team = 1
ai = "standard"
[[object]]
kind = "building"
def = "hall"
player = 0
tile = [4, 5]
[[object]]
kind = "unit"
def = "settler"
player = 0
tile = [2, 3]
[[object]]
kind = "node"
def = "gold"
player = 255
tile = [8, 8]
[[object]]
kind = "relic"
def = ""
player = 0
tile = [10, 2]
[[paint]]
tile = [1, 1]
terrain = "sand"
elevation = 3
[[paint]]
tile = [2, 1]
terrain = "deep_water"
[[trigger]]
once = true
[[trigger.condition]]
kind = "timer"
seconds = 20
[[trigger.condition]]
kind = "object_destroyed"
def = "hall"
player = 1
[[trigger.condition]]
kind = "units_in_area"
player = 0
tile = [5, 5]
radius = 3
count = 2
[[trigger.condition]]
kind = "resources"
player = 0
res = "food"
amount = 500
[[trigger.condition]]
kind = "research"
player = 0
tech = "era_2"
[[trigger.condition]]
kind = "flag"
id = 1
[[trigger.effect]]
kind = "message"
text = "Hello"
[[trigger.effect]]
kind = "spawn"
def = "levy"
player = 1
tile = [12, 12]
count = 3
[[trigger.effect]]
kind = "give_resources"
player = 0
res = "timber"
amount = 200
[[trigger.effect]]
kind = "change_diplomacy"
a = 0
b = 1
relation = "ally"
[[trigger.effect]]
kind = "move_camera"
tile = [5, 5]
[[trigger.effect]]
kind = "win"
[[trigger.effect]]
kind = "lose"
player = 1
[[trigger.effect]]
kind = "set_flag"
id = 2
"#;

fn valid_scenario() -> Scenario {
    parse_scenario_str(VALID_TOML).expect("valid scenario TOML")
}

#[test]
fn toml_roundtrip_parses_the_documented_shape() {
    let scenario = valid_scenario();
    let text = scenario_to_toml(&scenario).expect("serialize scenario");
    let restored = parse_scenario_str(&text).expect("parse serialized scenario");
    assert_eq!(restored, scenario);
    assert_eq!(scenario.trigger.len(), 1);
    let trigger = &scenario.trigger[0];
    assert!(trigger.once);
    assert_eq!(trigger.condition.len(), 6);
    assert_eq!(trigger.effect.len(), 8);
    assert_eq!(
        trigger.condition[0],
        ScenarioCondition::Timer { seconds: 20 }
    );
    assert_eq!(trigger.effect[6], ScenarioEffect::Lose { player: 1 });
}
#[test]
fn once_defaults_to_true_when_omitted() {
    let text = "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\n\n[[trigger]]\n\
        [[trigger.effect]]\nkind = \"message\"\ntext = \"hi\"\n";
    let scenario = parse_scenario_str(text).expect("parse trigger without once");
    assert!(scenario.trigger[0].once);
}

#[test]
fn deny_unknown_fields_rejects_extra_keys() {
    let cases = [
        "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\nsurprise = true\n",
        "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\n\n[[object]]\nkind = \"unit\"\n\
         def = \"settler\"\ntile = [1, 1]\nbogus = 3\n",
        "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\n\n[[trigger]]\n\
         [[trigger.effect]]\nkind = \"message\"\ntext = \"hi\"\nextra = 1\n",
    ];
    for text in cases {
        let error = parse_scenario_str(text).expect_err("unknown field rejected");
        assert_eq!(error.file, "scenario");
    }
}

#[test]
fn valid_scenario_passes_validation_with_default_data() {
    let data = load_default().expect("default data loads");
    let scenario = valid_scenario();
    validate_scenario(&scenario, &data).expect("valid scenario validates");
    let mut with_relic_def = scenario.clone();
    with_relic_def.object[3].def = "relic".to_owned();
    validate_scenario(&with_relic_def, &data).expect("relic def name is accepted");
}

#[test]
fn validation_error_names_bad_def_id_and_object_index() {
    let data = load_default().expect("default data loads");
    let mut scenario = valid_scenario();
    scenario.object.insert(
        1,
        ScenarioObject {
            kind: "unit".to_owned(),
            def: "not_a_real_unit".to_owned(),
            player: 0,
            tile: [1, 1],
        },
    );
    let error = validate_scenario(&scenario, &data).expect_err("bad unit def rejected");
    assert_eq!(error.file, "scenario");
    assert!(
        error
            .messages
            .iter()
            .any(|m| m.contains("not_a_real_unit") && m.contains("object[1]")),
        "messages: {:?}",
        error.messages
    );
}

#[test]
fn validation_rejects_unknown_objects_and_relic_def() {
    let data = load_default().expect("default data loads");
    let mut scenario = valid_scenario();
    let object = |kind: &str, def: &str| ScenarioObject {
        kind: kind.to_owned(),
        def: def.to_owned(),
        player: 0,
        tile: [1, 1],
    };
    scenario.object = vec![
        object("building", "no_such_building"),
        object("node", "no_such_node"),
        object("dragon", "x"),
        object("relic", "relic"),
    ];
    let error = validate_scenario(&scenario, &data).expect_err("bad objects rejected");
    let joined = error.messages.join("\n");
    assert!(joined.contains("object[0]") && joined.contains("no_such_building"));
    assert!(joined.contains("object[1]") && joined.contains("no_such_node"));
    assert!(joined.contains("object[2]") && joined.contains("dragon"));
    assert!(!joined.contains("object[3]"));

    scenario.object = vec![object("relic", "wrong")];
    let error = validate_scenario(&scenario, &data).expect_err("bad relic def rejected");
    assert!(error.messages[0].contains("object[0]") && error.messages[0].contains("wrong"));
}

#[test]
fn validation_rejects_bad_players_paint_and_triggers() {
    let data = load_default().expect("default data loads");
    let scenario = Scenario {
        id: "bad".into(),
        name: "Bad".into(),
        briefing: String::new(),
        size: 8,
        seed: 1,
        player: vec![ScenarioPlayer {
            slot: 8,
            name: "Out".into(),
            faction: "unknown_faction".into(),
            team: 0,
            ai: "impossible".into(),
        }],
        object: Vec::new(),
        trigger: vec![ScenarioTrigger {
            once: true,
            condition: vec![
                ScenarioCondition::ObjectDestroyed {
                    def: "missing_def".into(),
                    player: Some(9),
                },
                ScenarioCondition::Resources {
                    player: 0,
                    res: "mana".into(),
                    amount: 1,
                },
                ScenarioCondition::Research {
                    player: 0,
                    tech: "unknown_tech".into(),
                },
                ScenarioCondition::UnitsInArea {
                    player: 0,
                    tile: [9, 0],
                    radius: 1,
                    count: 1,
                },
            ],
            effect: vec![
                ScenarioEffect::Spawn {
                    def: "unknown_unit".into(),
                    player: 8,
                    tile: [0, 9],
                    count: 1,
                },
                ScenarioEffect::GiveResources {
                    player: 0,
                    res: "wood".into(),
                    amount: 1,
                },
                ScenarioEffect::ChangeDiplomacy {
                    a: 0,
                    b: 8,
                    relation: "frenemy".into(),
                },
                ScenarioEffect::MoveCamera { tile: [8, 8] },
                ScenarioEffect::Win { player: Some(8) },
                ScenarioEffect::Lose { player: 8 },
            ],
        }],
        paint: vec![
            ScenarioPaint {
                tile: [0, 0],
                terrain: "lava".into(),
                elevation: None,
            },
            ScenarioPaint {
                tile: [8, 1],
                terrain: "deep_water".into(),
                elevation: None,
            },
        ],
    };
    let error = validate_scenario(&scenario, &data).expect_err("bad scenario rejected");
    assert_eq!(error.file, "scenario");
    let joined = error.messages.join("\n");
    for needle in [
        "player[0]",
        "slot 8",
        "unknown_faction",
        "unknown ai 'impossible'",
        "missing_def",
        "'mana'",
        "unknown_tech",
        "trigger[0].condition[3]",
        "unknown_unit",
        "'wood'",
        "frenemy",
        "trigger[0].effect[3]: tile [8, 8]",
        "paint[0]: unknown terrain 'lava'",
        "paint[1]: tile [8, 1] outside map size 8",
    ] {
        assert!(joined.contains(needle), "missing {needle:?} in:\n{joined}");
    }
}

#[test]
fn terrain_names_accept_case_and_deep_water_aliases() {
    let data = load_default().expect("default data loads");
    let mut scenario = valid_scenario();
    let names = [
        "Grass",
        "DIRT",
        "Sand",
        "SNOW",
        "Shallows",
        "Deep_Water",
        "deepwater",
        "Road",
        "Cliff",
    ];
    scenario.paint = names
        .iter()
        .enumerate()
        .map(|(index, terrain)| ScenarioPaint {
            tile: [index as u16, 0],
            terrain: (*terrain).to_owned(),
            elevation: None,
        })
        .collect();
    validate_scenario(&scenario, &data).expect("all terrain aliases accepted");
}

#[test]
fn load_scenario_file_reads_validates_and_reports_errors() {
    let data = load_default().expect("default data loads");
    let dir = std::env::temp_dir();
    let valid_path = dir.join(format!("hf_scenario_valid_{}.toml", std::process::id()));
    std::fs::write(&valid_path, VALID_TOML).expect("write temp scenario");
    let loaded = hf_data::scenario::load_scenario_file(&valid_path, &data)
        .expect("valid scenario file loads");
    assert_eq!(loaded.id, "test_scenario");
    let _ = std::fs::remove_file(&valid_path);

    let bad_path = dir.join(format!("hf_scenario_bad_{}.toml", std::process::id()));
    let bad = VALID_TOML.replace("\"settler\"", "\"ghost_unit\"");
    std::fs::write(&bad_path, bad).expect("write bad temp scenario");
    let error = hf_data::scenario::load_scenario_file(&bad_path, &data)
        .expect_err("bad scenario file rejected");
    assert_eq!(error.file, "scenario");
    assert!(
        error
            .messages
            .iter()
            .any(|m| m.contains("ghost_unit") && m.contains("object[1]"))
    );
    let _ = std::fs::remove_file(&bad_path);
}
