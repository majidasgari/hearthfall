use hf_data::load_default;
use hf_data::scenario::{
    Scenario, ScenarioEffect, ScenarioObject, ScenarioPaint, ScenarioPlayer, ScenarioTrigger,
    parse_scenario_str,
};
use hf_sim::scenario::build_world;
use hf_sim::systems::trigger::{Condition, Effect};
use hf_sim::{
    GameState, PlayerId, Pos, Relation, Resource, SimEvent, Terrain, Tile, VictoryCondition,
};

const WORLD_TOML: &str = r#"
id = "world_test"
name = "World Test"
size = 16
seed = 42

[[player]]
slot = 0
name = "You"
faction = "aldermere"
team = 0
ai = ""

[[player]]
slot = 2
name = "Rival"
faction = ""
team = 1
ai = "easy"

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
player = 0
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
tile = [15, 15]
terrain = "deep_water"
"#;

const TRIGGER_TOML: &str = r#"
id = "trigger_test"
name = "Trigger Test"
size = 32
seed = 9

[[player]]
slot = 0
faction = "aldermere"

[[trigger]]
once = true
condition = [
  { kind = "object_destroyed", def = "hall", player = 1 },
  { kind = "units_in_area", player = 0, tile = [3, 4], radius = 2, count = 3 },
  { kind = "resources", player = 0, res = "food", amount = 500 },
  { kind = "research", player = 0, tech = "era_2" },
  { kind = "flag", id = 7 },
]
effect = [
  { kind = "spawn", def = "levy", player = 1, tile = [5, 6], count = 4 },
  { kind = "give_resources", player = 0, res = "timber", amount = 200 },
  { kind = "change_diplomacy", a = 0, b = 1, relation = "ally" },
  { kind = "move_camera", tile = [2, 2] },
  { kind = "win" },
  { kind = "lose", player = 1 },
  { kind = "set_flag", id = 9 },
]

[[trigger]]
once = false
condition = [ { kind = "timer", seconds = 2 } ]
effect = [ { kind = "message", text = "Second trigger" } ]
"#;

fn tile(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn base_scenario(id: &str, size: u16) -> Scenario {
    Scenario {
        id: id.to_owned(),
        name: id.to_owned(),
        briefing: String::new(),
        size,
        seed: 1,
        player: vec![ScenarioPlayer {
            slot: 0,
            name: "P".to_owned(),
            faction: String::new(),
            team: 0,
            ai: String::new(),
        }],
        object: Vec::new(),
        trigger: Vec::new(),
        paint: Vec::new(),
    }
}

#[test]
fn build_world_applies_map_players_settings_and_objects() {
    let data = load_default().expect("default data loads");
    let scenario = parse_scenario_str(WORLD_TOML).expect("valid TOML");
    let world = build_world(&data, &scenario);

    assert_eq!(world.rng, hf_sim::Pcg32::new(42, 0x4846_4641_4c4c));
    assert_eq!(world.map.width(), 16);
    assert_eq!(world.map.height(), 16);
    assert_eq!(world.map.terrain(tile(0, 0)), Some(Terrain::Grass));
    assert_eq!(world.map.terrain(tile(1, 1)), Some(Terrain::Sand));
    assert_eq!(world.map.elevation(tile(1, 1)), Some(3));
    assert_eq!(world.map.terrain(tile(15, 15)), Some(Terrain::DeepWater));
    assert!(world.path_queue.is_empty());
    assert!(world.flows.is_empty());

    assert_eq!(world.state, GameState::Running);
    assert_eq!(world.settings.map, "world_test");
    assert_eq!(world.settings.map_size, 16);
    assert_eq!(world.settings.teams, vec![0, 1]);
    assert_eq!(world.victory.condition, VictoryCondition::Conquest);
    assert_eq!(world.victory.hill_center, tile(8, 8));

    assert!(world.players[0].active);
    assert_eq!(world.players[0].team, 0);
    assert_eq!(
        world.players[0].faction,
        data.faction_ids.get("aldermere").copied()
    );
    assert_eq!(
        world.players[0].resources,
        [200_000, 200_000, 100_000, 200_000]
    );
    assert!(world.players[2].active);
    assert_eq!(world.players[2].team, 1);
    assert_eq!(world.players[2].faction, None);
    for index in [1usize, 3, 4, 5, 6, 7] {
        assert!(!world.players[index].active, "slot {index} inactive");
        assert_eq!(world.players[index].faction, None);
    }

    let hall_def = data.building_key("hall").expect("hall def");
    let settler_def = data.unit_key("settler").expect("settler def");
    let gold_def = data.node_key("gold").expect("gold def");
    let relic_def = data.node_key("relic").expect("relic def");
    assert_eq!(world.entities.len(), 4, "only listed objects are spawned");
    assert!(world.participants[0]);
    assert!(!world.participants[1]);

    let hall = world
        .entities
        .iter()
        .find(|e| e.def == hall_def)
        .expect("hall");
    let hall_building = data.building(hall_def).expect("hall building def");
    let expected_hall_pos = Pos::new(
        4 * 1000 + i32::from(hall_building.w) * 500,
        5 * 1000 + i32::from(hall_building.h) * 500,
    );
    assert_eq!(hall.owner, PlayerId(0));
    assert_eq!(hall.pos, expected_hall_pos);

    let settler = world
        .entities
        .iter()
        .find(|e| e.def == settler_def)
        .expect("settler");
    assert_eq!(settler.owner, PlayerId(0));
    assert_eq!(settler.pos, Pos::tile_center(tile(2, 3)));
    assert!(settler.unit.is_some());

    let gold = world
        .entities
        .iter()
        .find(|e| e.def == gold_def)
        .expect("gold");
    assert_eq!(gold.owner, PlayerId::NATURE);
    assert_eq!(gold.pos, Pos::tile_center(tile(8, 8)));
    assert!(gold.resource.is_some());

    let relic = world
        .entities
        .iter()
        .find(|e| e.def == relic_def)
        .expect("relic");
    assert_eq!(relic.owner, PlayerId::NATURE);
    assert_eq!(relic.pos, Pos::tile_center(tile(10, 2)));
}

#[test]
fn triggers_convert_with_def_ids_and_scaled_amounts() {
    let data = load_default().expect("default data loads");
    let scenario = parse_scenario_str(TRIGGER_TOML).expect("valid TOML");
    let world = build_world(&data, &scenario);

    assert_eq!(world.triggers.len(), 2);
    let first = &world.triggers[0];
    assert!(first.once);
    assert!(!first.fired);
    assert_eq!(
        first.conditions,
        vec![
            Condition::ObjectDestroyed {
                def: data.building_key("hall").unwrap(),
                player: Some(1),
            },
            Condition::UnitsInArea {
                player: 0,
                tile: tile(3, 4),
                radius: 2,
                count: 3,
            },
            Condition::Resources {
                player: 0,
                res: Resource::Food,
                amount: 500_000,
            },
            Condition::Research {
                player: 0,
                tech: data.tech_ids["era_2"],
            },
            Condition::Flag { id: 7 },
        ]
    );
    assert_eq!(
        first.effects,
        vec![
            Effect::Spawn {
                def: data.unit_key("levy").unwrap(),
                player: 1,
                tile: tile(5, 6),
                count: 4,
            },
            Effect::GiveResources {
                player: 0,
                res: Resource::Timber,
                amount: 200_000,
            },
            Effect::ChangeDiplomacy {
                a: 0,
                b: 1,
                relation: Relation::Ally,
            },
            Effect::MoveCamera { tile: tile(2, 2) },
            Effect::Win { player: None },
            Effect::Lose { player: 1 },
            Effect::SetFlag { id: 9 },
        ]
    );

    let second = &world.triggers[1];
    assert!(!second.once);
    assert_eq!(second.conditions, vec![Condition::Timer { ticks: 40 }]);
    assert_eq!(
        second.effects,
        vec![Effect::Message {
            text: "Second trigger".to_owned()
        }]
    );
}

#[test]
fn timer_trigger_fires_message_after_ticks() {
    let data = load_default().expect("default data loads");
    let scenario = parse_scenario_str(TRIGGER_TOML).expect("valid TOML");
    let mut world = build_world(&data, &scenario);
    let mut events = Vec::new();
    for _ in 0..45 {
        world.step(&[], &mut events);
    }
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Message { text } if text == "Second trigger")),
        "events: {events:?}"
    );
    assert!(world.triggers[1].fired);
}

#[test]
fn unknown_defs_off_map_tiles_paint_order_and_diplomacy() {
    let data = load_default().expect("default data loads");
    let mut scenario = base_scenario("misc", 8);
    let object = |kind: &str, def: &str, x: u16, y: u16| ScenarioObject {
        kind: kind.to_owned(),
        def: def.to_owned(),
        player: 0,
        tile: [x, y],
    };
    scenario.object = vec![
        object("unit", "missing_unit", 1, 1),
        object("building", "missing_building", 1, 1),
        object("building", "hall", 7, 7),
        object("node", "missing_node", 2, 2),
        object("relic", "", 40, 40),
        object("mystery", "x", 1, 1),
    ];
    scenario.paint = vec![
        ScenarioPaint {
            tile: [1, 1],
            terrain: "DEEPWATER".into(),
            elevation: None,
        },
        ScenarioPaint {
            tile: [1, 1],
            terrain: "Cliff".into(),
            elevation: Some(5),
        },
        ScenarioPaint {
            tile: [2, 2],
            terrain: "Deep_Water".into(),
            elevation: None,
        },
        ScenarioPaint {
            tile: [40, 40],
            terrain: "road".into(),
            elevation: Some(7),
        },
    ];
    scenario.trigger = vec![ScenarioTrigger {
        once: true,
        condition: Vec::new(),
        effect: vec![
            ScenarioEffect::ChangeDiplomacy {
                a: 0,
                b: 1,
                relation: "hostile".into(),
            },
            ScenarioEffect::ChangeDiplomacy {
                a: 0,
                b: 2,
                relation: "mystery".into(),
            },
        ],
    }];
    let world = build_world(&data, &scenario);
    assert_eq!(world.entities.len(), 0);
    assert!(world.flags.is_empty());
    assert_eq!(world.map.terrain(tile(1, 1)), Some(Terrain::Cliff));
    assert_eq!(world.map.elevation(tile(1, 1)), Some(5));
    assert_eq!(world.map.terrain(tile(2, 2)), Some(Terrain::DeepWater));
    assert_eq!(world.map.terrain(tile(40, 40)), None);
    assert_eq!(
        world.triggers[0].effects,
        vec![
            Effect::ChangeDiplomacy {
                a: 0,
                b: 1,
                relation: Relation::Enemy
            },
            Effect::ChangeDiplomacy {
                a: 0,
                b: 2,
                relation: Relation::Neutral
            },
        ]
    );
}
