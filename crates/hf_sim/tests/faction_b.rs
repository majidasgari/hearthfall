//! Phase 16 faction integration tests: Vaelmark, Sunmarch, Thornwood, Ashfeld.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_data::{BuildingDef, Stat, TechDef, UnitDef};
use hf_sim::{Command, SimEvent, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn faction_world(key: &str) -> World {
    let mut world = World::new(16);
    assert!(world.set_faction(P0, key), "faction {key} exists");
    world
}

fn unit_def(world: &World, key: &str) -> UnitDef {
    let id = world.data.unit_key(key).expect("unit key");
    world.data.unit(id).expect("unit def").clone()
}

fn building_def(world: &World, key: &str) -> BuildingDef {
    let id = world.data.building_key(key).expect("building key");
    world.data.building(id).expect("building def").clone()
}

fn tech_id(world: &World, key: &str) -> DefId {
    world.data.tech_key(key).expect("tech key")
}

fn tech_def(world: &World, key: &str) -> TechDef {
    let id = tech_id(world, key);
    world.data.tech(id).expect("tech def").clone()
}

fn grant(world: &mut World, owner: PlayerId, key: &str) -> DefId {
    let id = tech_id(world, key);
    let techs = &mut world.players[owner.0 as usize].techs;
    techs.push(id);
    techs.sort_unstable();
    id
}

fn research_left(world: &World, building: EntityId) -> Option<DefId> {
    let state = world.entities.get(building)?.building.as_ref()?;
    state.research.map(|(def, _)| def)
}

fn unit_hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity alive").hp
}

fn is_moving(world: &World, id: EntityId) -> bool {
    world
        .entities
        .get(id)
        .expect("entity")
        .unit
        .as_ref()
        .expect("unit")
        .moving
}

#[test]
fn vaelmark_bonuses_team_bonus_and_techs() {
    let world = faction_world("vaelmark");
    assert!(!World::new(16).set_faction(P2, "no_such_faction"));

    // Levy line costs 20% less.
    let levy = unit_def(&world, "levy");
    let c = world.unit_cost(P0, &levy);
    assert_eq!((c.food, c.timber, c.gold, c.stone), (44_000, 0, 12_000, 0));
    assert_eq!(
        world.unit_cost(P0, &unit_def(&world, "footman")).food,
        96_000
    );

    // Infantry gain +10% speed only from era II; settlers are untouched.
    let mut w = faction_world("vaelmark");
    let settler = unit_def(&w, "settler");
    assert_eq!(w.unit_stat(P0, &levy, Stat::SpeedPermille), 960);
    assert_eq!(w.unit_stat(P0, &settler, Stat::SpeedPermille), 900);
    w.players[0].era = 2;
    assert_eq!(w.unit_stat(P0, &levy, Stat::SpeedPermille), 1056);
    assert_eq!(w.unit_stat(P0, &settler, Stat::SpeedPermille), 900);
    w.players[0].era = 3;
    assert_eq!(w.unit_stat(P0, &levy, Stat::SpeedPermille), 1056);
    assert_eq!(w.unit_stat(P2, &levy, Stat::SpeedPermille), 960);

    // Team bonus: Barracks trains 15% faster for a teammate, not an enemy.
    w.players[1].team = 0;
    w.players[2].team = 2;
    assert_eq!(w.unit_stat(P0, &levy, Stat::TrainPermille), 870);
    assert_eq!(w.unit_stat(P1, &levy, Stat::TrainPermille), 870);
    assert_eq!(w.unit_stat(P2, &levy, Stat::TrainPermille), 1000);
    assert_eq!(w.unit_stat(P1, &settler, Stat::TrainPermille), 1000);

    // Unique unit and its upgrade carry extra HP beyond Swordguard.
    let oathsworn = unit_def(&w, "oathsworn");
    let oathsworn_4 = unit_def(&w, "oathsworn_4");
    let swordguard = unit_def(&w, "swordguard");
    assert_eq!(oathsworn.hp, 140);
    assert_eq!(world.unit_stat(P0, &oathsworn, Stat::Hp), 140);
    assert_eq!(oathsworn_4.hp, 170);
    assert!(oathsworn.hp > swordguard.hp);

    // war_songs: +1 attack to infantry (levy 5 -> 6), not settlers.
    let war_songs = grant(&mut w, P0, "war_songs");
    assert!(w.has_tech(P0, war_songs));
    assert_eq!(w.unit_stat(P0, &levy, Stat::Attack), 6);
    assert_eq!(w.unit_stat(P0, &settler, Stat::Attack), 3);
    assert_eq!(w.unit_stat(P2, &levy, Stat::Attack), 5);

    // last_stand: +15% HP to infantry (footman 50 -> 57).
    let footman = unit_def(&w, "footman");
    let last_stand = grant(&mut w, P0, "last_stand");
    assert!(w.has_tech(P0, last_stand));
    assert_eq!(w.unit_stat(P0, &footman, Stat::Hp), 57);
    assert_eq!(w.unit_stat(P0, &settler, Stat::Hp), 30);
}

#[test]
fn sunmarch_bonuses_team_bonus_and_techs() {
    let mut world = faction_world("sunmarch");

    // Chaplain HP +50%: 35 -> 52, including freshly spawned units.
    let chaplain = unit_def(&world, "chaplain");
    let chaplain_id = world
        .spawn_unit(chaplain.def_id, P0, Pos::tile_center(Tile { x: 5, y: 5 }))
        .expect("chaplain spawns");
    assert_eq!(world.unit_stat(P0, &chaplain, Stat::Hp), 52);
    assert_eq!(unit_hp(&world, chaplain_id), 52);
    assert_eq!(world.unit_stat(P1, &chaplain, Stat::Hp), 35);

    // First Abbey tech is free even with an empty stockpile.
    world.players[0].era = 3;
    let abbey_def = world.data.building_key("abbey").expect("abbey");
    let abbey = world
        .spawn_building(abbey_def, P0, Tile { x: 10, y: 10 })
        .expect("abbey");
    let first = tech_id(&world, "fervent_preaching");
    world.players[0].resources = [0; 4];
    let mut events = Vec::new();
    let cmd = Command::Research {
        building: abbey,
        def: first,
    };
    world.step(&[(P0, cmd)], &mut events);
    assert_eq!(world.players[0].resources, [0; 4]);
    assert_eq!(research_left(&world, abbey), Some(first));
    for _ in 0..2000 {
        if research_left(&world, abbey).is_none() {
            break;
        }
        world.step(&[], &mut events);
    }
    assert!(world.has_tech(P0, first), "free abbey tech completed");

    // The second Abbey tech costs its normal 150 gold.
    let second = world
        .spawn_building(abbey_def, P0, Tile { x: 20, y: 10 })
        .expect("abbey");
    let long_faith = tech_def(&world, "long_faith");
    let c = world.tech_cost(P0, &long_faith);
    assert_eq!((c.food, c.timber, c.gold, c.stone), (0, 0, 150_000, 0));
    world.players[0].resources = [0, 0, 200_000, 0];
    let cmd = Command::Research {
        building: second,
        def: long_faith.def_id,
    };
    world.step(&[(P0, cmd)], &mut events);
    assert_eq!(world.players[0].resources[2], 50_000);
    assert_eq!(research_left(&world, second), Some(long_faith.def_id));

    // Team bonus: relic gold +25% for teammates and self, not enemies.
    let mut w = faction_world("sunmarch");
    w.players[1].team = 0;
    w.players[2].team = 2;
    assert_eq!(w.relic_gold_permille(P0), 1250);
    assert_eq!(w.relic_gold_permille(P1), 1250);
    assert_eq!(w.relic_gold_permille(P2), 1000);
    w.players[0].relics = 1;
    let before = w.players[0].resources[2];
    w.step(&[], &mut events);
    assert_eq!(w.players[0].resources[2] - before, 31);

    // Sun Lancer: charge special and 1.5x first-hit damage (14 -> 21).
    let mut c = World::new(18);
    let lancer_def = unit_def(&c, "sun_lancer");
    assert!(lancer_def.special.iter().any(|s| s == "charge"));
    assert!(c.data.unit_key("sun_lancer_4").is_some());
    assert_eq!(lancer_def.attack, 14);
    let lancer = c
        .spawn_unit(
            lancer_def.def_id,
            P0,
            Pos::tile_center(Tile { x: 10, y: 10 }),
        )
        .expect("lancer");
    let levy_id = c.data.unit_key("levy").expect("levy");
    let levy = c
        .spawn_unit(levy_id, P1, Pos::tile_center(Tile { x: 11, y: 10 }))
        .expect("levy");
    assert_eq!(c.compute_damage(lancer, levy, lancer_def.attack, false), 14);
    let hp_before = unit_hp(&c, levy);
    let mut combat_events = Vec::new();
    let attack = Command::Attack {
        units: vec![lancer],
        target: levy,
        queue: false,
    };
    c.step(&[(P0, attack)], &mut combat_events);
    assert_eq!(hp_before - unit_hp(&c, levy), 21);
    assert!(combat_events.iter().any(|event| matches!(
        event,
        SimEvent::Dealt { target, amount, .. } if *target == levy && *amount == 21
    )));

    // pilgrim_roads: chaplain speed 700 -> 770.
    let mut tw = faction_world("sunmarch");
    assert_eq!(tw.unit_stat(P0, &chaplain, Stat::SpeedPermille), 700);
    grant(&mut tw, P0, "pilgrim_roads");
    assert_eq!(tw.unit_stat(P0, &chaplain, Stat::SpeedPermille), 770);
    let levy_def = unit_def(&tw, "levy");
    assert_eq!(tw.unit_stat(P0, &levy_def, Stat::SpeedPermille), 960);

    // radiant_order: chaplain HP 52 -> 62 after the cleric +20% HP tech.
    assert_eq!(tw.unit_stat(P0, &chaplain, Stat::Hp), 52);
    grant(&mut tw, P0, "radiant_order");
    assert_eq!(tw.unit_stat(P0, &chaplain, Stat::Hp), 62);
}

#[test]
fn thornwood_bonuses_team_bonus_and_techs() {
    let world = faction_world("thornwood");

    // Tree gather +15% only; gold stays at 1000.
    let settler = unit_def(&world, "settler");
    assert_eq!(world.gather_permille(P0, &settler, "tree"), 1150);
    assert_eq!(world.gather_permille(P0, &settler, "gold"), 1000);
    assert_eq!(world.gather_permille(P1, &settler, "tree"), 1000);

    // Sawpit techs cost no food; other components are unchanged.
    let honed = tech_def(&world, "honed_axes");
    let c = world.tech_cost(P0, &honed);
    assert_eq!((c.food, c.timber, c.gold, c.stone), (0, 0, 0, 0));
    let felling = tech_def(&world, "felling_wedges");
    let c = world.tech_cost(P0, &felling);
    assert_eq!((c.food, c.timber), (0, 50_000));
    assert_eq!(world.tech_cost(P1, &honed).food, 100_000);

    // Team bonus: Outposts cost no stone (timber 25 stays); enemies pay stone.
    let outpost = building_def(&world, "outpost");
    let c = world.building_cost(P0, &outpost);
    assert_eq!((c.timber, c.stone), (25_000, 0));
    let mut tw = faction_world("thornwood");
    tw.players[1].team = 0;
    tw.players[2].team = 2;
    assert_eq!(tw.building_cost(P1, &outpost).stone, 0);
    assert_eq!(tw.building_cost(P2, &outpost).stone, 5_000);
    assert_eq!(tw.building_cost(P2, &outpost).timber, 25_000);

    // Briar Stalker special and forest stealth only when stationary by a tree.
    let briar = unit_def(&world, "briar_stalker");
    assert!(briar.special.iter().any(|s| s == "stealth_forest"));
    assert!(world.data.unit_key("briar_stalker_4").is_some());
    let mut sw = World::new(27);
    let tree = sw.data.node_key("tree").expect("tree node");
    sw.spawn_resource(tree, Tile { x: 10, y: 10 })
        .expect("tree");
    let stalker = sw
        .spawn_unit(briar.def_id, P0, Pos::tile_center(Tile { x: 11, y: 10 }))
        .expect("stalker");
    assert!(!is_moving(&sw, stalker));
    assert!(sw.is_stationary_stealthed(stalker));
    let far = sw
        .spawn_unit(briar.def_id, P0, Pos::tile_center(Tile { x: 30, y: 30 }))
        .expect("far stalker");
    assert!(!sw.is_stationary_stealthed(far));
    let mut events = Vec::new();
    let move_cmd = Command::Move {
        units: vec![stalker],
        to: Pos::tile_center(Tile { x: 40, y: 40 }),
        queue: false,
    };
    sw.step(&[(P0, move_cmd)], &mut events);
    assert!(!sw.is_stationary_stealthed(stalker));
    for _ in 0..2000 {
        if !is_moving(&sw, stalker) {
            break;
        }
        sw.step(&[], &mut events);
    }
    assert!(!sw.is_stationary_stealthed(stalker));

    // snares: archer range +1 (bowman 4 -> 5).
    let bowman = unit_def(&world, "bowman");
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 4);
    let mut techs = faction_world("thornwood");
    grant(&mut techs, P0, "snares");
    assert_eq!(techs.unit_stat(P0, &bowman, Stat::RangeTiles), 5);
    assert_eq!(techs.unit_stat(P0, &settler, Stat::RangeTiles), 0);

    // living_walls: Hall HP 2400 -> 2640.
    let hall = building_def(&techs, "hall");
    assert_eq!(techs.building_hp_max(P0, &hall), 2400);
    grant(&mut techs, P0, "living_walls");
    assert_eq!(techs.building_hp_max(P0, &hall), 2640);
    let hall_id = techs
        .spawn_building(hall.def_id, P0, Tile { x: 20, y: 20 })
        .expect("hall");
    assert_eq!(unit_hp(&techs, hall_id), 2640);
}

#[test]
fn ashfeld_bonuses_team_bonus_and_techs() {
    let mut world = faction_world("ashfeld");

    // Siege costs 15% less: Ram timber 180 -> 153, gold 70 -> 59.5.
    let ram = unit_def(&world, "ram");
    let c = world.unit_cost(P0, &ram);
    assert_eq!((c.timber, c.gold), (153_000, 59_500));
    let boulder = unit_def(&world, "boulder_engine");
    assert_eq!(world.unit_cost(P0, &boulder).timber, 144_500);
    assert_eq!(world.unit_cost(P0, &boulder).gold, 110_500);

    // Forge techs cost 25% less food; other resources and buildings unchanged.
    let forge_tech = world
        .data
        .techs()
        .find(|tech| {
            tech.cost.food > 0
                && world
                    .data
                    .building(tech.building)
                    .is_some_and(|building| building.key == "forge")
        })
        .expect("forge tech with food cost")
        .clone();
    let c = world.tech_cost(P0, &forge_tech);
    assert_eq!(c.food, forge_tech.cost.food * 750 / 1000);
    assert_eq!(c.timber, forge_tech.cost.timber);
    assert_eq!(c.gold, forge_tech.cost.gold);
    assert_eq!(c.stone, forge_tech.cost.stone);
    let hall_tech = tech_def(&world, "shoulder_packs");
    assert_eq!(world.tech_cost(P0, &hall_tech).food, 100_000);

    // Team bonus: Engine Works built 20% faster for teammates, not enemies.
    world.players[1].team = 0;
    world.players[2].team = 2;
    let engine = building_def(&world, "engine_works");
    let barracks = building_def(&world, "barracks");
    assert_eq!(world.build_permille(P0, &engine), 1200);
    assert_eq!(world.build_permille(P1, &engine), 1200);
    assert_eq!(world.build_permille(P2, &engine), 1000);
    assert_eq!(world.build_permille(P1, &barracks), 1000);

    // Ember Cannoneer: splash special, range 7 (upgrade range 8).
    let ember = unit_def(&world, "ember_cannoneer");
    assert!(ember.special.iter().any(|s| s == "splash"));
    assert_eq!(ember.range, 7);
    let ember_4 = unit_def(&world, "ember_cannoneer_4");
    assert_eq!(ember_4.range, 8);

    // fine_powder: siege attack +1 (Boulder Engine 38 -> 39).
    assert_eq!(world.unit_stat(P0, &boulder, Stat::Attack), 38);
    grant(&mut world, P0, "fine_powder");
    assert_eq!(world.unit_stat(P0, &boulder, Stat::Attack), 39);
    assert_eq!(world.unit_stat(P0, &ram, Stat::Attack), 4);
    assert_eq!(
        world.unit_stat(P0, &unit_def(&world, "levy"), Stat::Attack),
        5
    );

    // long_barrels: siege range +1 (Boulder Engine 7 -> 8).
    assert_eq!(world.unit_stat(P0, &boulder, Stat::RangeTiles), 7);
    grant(&mut world, P0, "long_barrels");
    assert_eq!(world.unit_stat(P0, &boulder, Stat::RangeTiles), 8);
}
