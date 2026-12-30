use hf_data::load_default;
use hf_data::scenario::{Scenario, ScenarioCondition, parse_scenario_str, validate_scenario};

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
fn building_complete_condition_parses_and_validates() {
    let data = load_default().expect("default data loads");
    let scenario = |def: &str, player: u8| {
        let mut s = valid_scenario();
        s.trigger[0].condition = vec![ScenarioCondition::BuildingComplete {
            def: def.to_owned(),
            player,
        }];
        s
    };
    let parsed = parse_scenario_str(
        "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\n[[trigger]]\n\
         [[trigger.condition]]\nkind = \"building_complete\"\ndef = \"great_monument\"\nplayer = 0\n",
    )
    .expect("parse building_complete");
    assert_eq!(
        parsed.trigger[0].condition,
        scenario("great_monument", 0).trigger[0].condition
    );
    validate_scenario(&scenario("great_monument", 0), &data).expect("valid condition");
    let bad_def = validate_scenario(&scenario("not_a_building", 0), &data).expect_err("bad def");
    assert!(
        bad_def
            .messages
            .iter()
            .any(|m| m.contains("not_a_building") && m.contains("trigger[0].condition[0]"))
    );
    let bad_slot = validate_scenario(&scenario("great_monument", 8), &data).expect_err("bad slot");
    let slot_errors = &bad_slot.messages;
    assert!(slot_errors.iter().any(|m| m.contains("player slot 8")));
}

#[test]
fn relics_condition_parses_and_validates() {
    let data = load_default().expect("default data loads");
    let scenario = |player: u8, count: u8| {
        let mut s = valid_scenario();
        s.trigger[0].condition = vec![ScenarioCondition::Relics { player, count }];
        s
    };
    let parsed = parse_scenario_str(
        "id = \"s\"\nname = \"S\"\nsize = 8\nseed = 1\n[[trigger]]\n\
         [[trigger.condition]]\nkind = \"relics\"\nplayer = 0\ncount = 1\n",
    )
    .expect("parse relics");
    assert_eq!(
        parsed.trigger[0].condition,
        scenario(0, 1).trigger[0].condition
    );
    validate_scenario(&scenario(0, 1), &data).expect("valid condition");
    let bad_slot = validate_scenario(&scenario(8, 1), &data).expect_err("bad slot");
    assert!(
        bad_slot
            .messages
            .iter()
            .any(|m| m.contains("player slot 8") && m.contains("trigger[0].condition[0]"))
    );
}
