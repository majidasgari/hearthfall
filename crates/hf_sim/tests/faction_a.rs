//! Phase 16 faction tests for Aldermere, Korvash, Durnholt and Saltreach.

use hf_data::{BuildingDef, Def, FactionDef, GameData, Stat, UnitDef};
use hf_sim::path::{MoveLayer, layer_for};
use hf_sim::{Command, DefId, EntityId, PlayerId, Pos, Tile, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn unit_def(data: &GameData, key: &str) -> UnitDef {
    let id = data
        .unit_key(key)
        .unwrap_or_else(|| panic!("missing unit {key}"));
    data.unit(id).expect("unit def").clone()
}

fn building_def(data: &GameData, key: &str) -> BuildingDef {
    let id = data
        .building_key(key)
        .unwrap_or_else(|| panic!("missing building {key}"));
    data.building(id).expect("building def").clone()
}

fn add_tech(world: &mut World, player: PlayerId, key: &str) -> DefId {
    let id = world
        .data
        .tech_key(key)
        .unwrap_or_else(|| panic!("missing tech {key}"));
    let entry = &mut world.players[player.index()];
    entry.techs.push(id);
    entry.techs.sort_unstable();
    assert!(world.has_tech(player, id), "{key} must be researched");
    id
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is alive").hp
}

fn spawn_at(world: &mut World, def: DefId, owner: PlayerId, tile: Tile) -> EntityId {
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn faction_def<'a>(data: &'a GameData, key: &str) -> &'a FactionDef {
    let id = data
        .faction_key(key)
        .unwrap_or_else(|| panic!("missing faction {key}"));
    match data.def(id) {
        Some(Def::Faction(def)) => {
            assert_eq!(data.faction(id).map(|f| f.key.as_str()), Some(key));
            assert_eq!(def.key, key);
            def
        }
        _ => panic!("{key} must be a Def::Faction"),
    }
}

#[test]
fn first_four_factions_load_with_unique_units_and_techs() {
    let world = World::new(15);
    let data = &world.data;
    assert_eq!(data.faction_count(), 8);
    assert_eq!(data.factions().count(), 8);
    let expected = [
        (
            "aldermere",
            "mere_longbow",
            "mere_longbow_4",
            "yew_staves",
            "volley_drill",
        ),
        (
            "korvash",
            "steppe_lasso",
            "steppe_lasso_4",
            "remount",
            "endless_herds",
        ),
        (
            "durnholt",
            "shieldbreaker",
            "shieldbreaker_4",
            "deep_foundations",
            "iron_gates",
        ),
        (
            "saltreach",
            "reef_corsair",
            "reef_corsair_4",
            "tar_hulls",
            "free_ports",
        ),
    ];
    for (key, unit, upgrade, tech_3, tech_4) in expected {
        let faction = faction_def(data, key);
        assert!(data.unit_key(unit).is_some(), "missing unit {unit}");
        assert!(
            data.unit_key(upgrade).is_some(),
            "missing upgrade {upgrade}"
        );
        assert!(data.tech_key(tech_3).is_some(), "missing tech {tech_3}");
        assert!(data.tech_key(tech_4).is_some(), "missing tech {tech_4}");
        assert_eq!(data.unit(faction.unit).map(|d| d.key.as_str()), Some(unit));
        assert_eq!(
            data.unit(faction.unit_upgrade).map(|d| d.key.as_str()),
            Some(upgrade)
        );
        assert_eq!(
            data.tech(faction.tech_3).map(|t| t.key.as_str()),
            Some(tech_3)
        );
        assert_eq!(
            data.tech(faction.tech_4).map(|t| t.key.as_str()),
            Some(tech_4)
        );
    }
}

#[test]
fn aldermere_archer_range_field_cost_team_bonus_and_unique_techs() {
    let mut world = World::new(16);
    assert!(world.set_faction(P0, "aldermere"));
    assert!(!world.set_faction(P0, "no_such_faction"));
    assert_eq!(world.team_of(P0), 0);
    world.players[1].team = 0;

    let bowman = unit_def(&world.data, "bowman");
    let levy = unit_def(&world.data, "levy");
    let field = building_def(&world.data, "field");
    let hall = building_def(&world.data, "hall");
    let longbow = unit_def(&world.data, "mere_longbow");
    let longbow4 = unit_def(&world.data, "mere_longbow_4");

    // Bonus 1: archer range +1 at era 3 and another +1 at era 4.
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 4);
    world.players[0].era = 3;
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 5);
    world.players[0].era = 4;
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 6);
    assert_eq!(world.unit_stat(P0, &levy, Stat::RangeTiles), 0);
    world.players[1].era = 4;
    assert_eq!(world.unit_stat(P1, &bowman, Stat::RangeTiles), 4);

    // Bonus 2: fields cost 75% timber.
    assert_eq!(field.cost.timber, 70_000);
    assert_eq!(world.building_cost(P0, &field).timber, 52_500);
    assert_eq!(world.building_cost(P0, &field).food, 0);
    assert_eq!(world.building_cost(P1, &field).timber, 70_000);
    assert_eq!(world.building_cost(P0, &hall).timber, hall.cost.timber);

    // Team bonus: archery-yard train speed on a teammate's bowmen, not enemy.
    assert_eq!(world.team_of(P1), 0);
    assert_eq!(world.unit_stat(P1, &bowman, Stat::TrainPermille), 870);
    assert_eq!(world.unit_stat(P2, &bowman, Stat::TrainPermille), 1000);
    assert_eq!(world.unit_stat(P1, &levy, Stat::TrainPermille), 1000);

    // Unique unit: range 9, upgrade 10 (the upgrade row has no `from`).
    assert_eq!(longbow.range, 9);
    assert_eq!(longbow4.range, 10);
    assert_eq!(world.unit_stat(P1, &longbow, Stat::RangeTiles), 9);
    assert_eq!(world.unit_stat(P1, &longbow4, Stat::RangeTiles), 10);

    // Unique techs: yew_staves +1 bowman range, volley_drill +2 attack.
    let range_before = world.unit_stat(P0, &bowman, Stat::RangeTiles);
    add_tech(&mut world, P0, "yew_staves");
    assert_eq!(
        world.unit_stat(P0, &bowman, Stat::RangeTiles),
        range_before + 1
    );
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 7);
    assert_eq!(world.unit_stat(P1, &bowman, Stat::RangeTiles), 4);
    assert_eq!(world.unit_stat(P0, &bowman, Stat::Attack), 4);
    add_tech(&mut world, P0, "volley_drill");
    assert_eq!(world.unit_stat(P0, &bowman, Stat::Attack), 6);
    assert_eq!(world.unit_stat(P1, &bowman, Stat::Attack), 4);
}

#[test]
fn korvash_stables_hunt_outrider_sight_lasso_and_unique_techs() {
    let mut world = World::new(17);
    assert!(world.set_faction(P0, "korvash"));
    world.players[1].team = 0;

    let knight = unit_def(&world.data, "knight");
    let outrider = unit_def(&world.data, "outrider");
    let settler = unit_def(&world.data, "settler");
    let levy = unit_def(&world.data, "levy");

    // Bonus 1: stables units cost x0.9.
    assert_eq!(knight.cost.food, 65_000);
    assert_eq!(knight.cost.gold, 70_000);
    let cost = world.unit_cost(P0, &knight);
    assert_eq!(
        (cost.food, cost.timber, cost.gold, cost.stone),
        (58_500, 0, 63_000, 0)
    );
    assert_eq!(world.unit_cost(P0, &outrider).food, 72_000);
    assert_eq!(world.unit_cost(P1, &knight), knight.cost);
    assert_eq!(world.unit_cost(P0, &levy), levy.cost);

    // Bonus 2: hunt gather +15% for goat, elk and tusker only.
    for node in ["elk", "goat", "tusker"] {
        assert_eq!(world.gather_permille(P0, &settler, node), 1150, "{node}");
    }
    assert_eq!(world.gather_permille(P0, &settler, "stone"), 1000);
    assert_eq!(world.gather_permille(P2, &settler, "elk"), 1000);

    // Team bonus: outrider sight +3 on a teammate's outriders, not enemy.
    assert_eq!(world.team_of(P1), 0);
    assert_eq!(world.unit_stat(P1, &outrider, Stat::SightTiles), 11);
    assert_eq!(world.unit_stat(P2, &outrider, Stat::SightTiles), 8);
    assert_eq!(world.unit_stat(P1, &levy, Stat::SightTiles), 5);

    // Unique unit: Steppe Lasso has the slow special and slows its victim.
    let lasso = unit_def(&world.data, "steppe_lasso");
    let lasso4 = unit_def(&world.data, "steppe_lasso_4");
    assert!(lasso.special.iter().any(|s| s == "slow"));
    assert!(lasso4.special.iter().any(|s| s == "slow"));

    let mut duel = World::new(18);
    assert!(duel.set_faction(P0, "korvash"));
    let lasso_id = duel
        .spawn_unit(lasso.def_id, P0, Pos::tile_center(Tile { x: 10, y: 10 }))
        .expect("lasso spawns");
    let enemy = duel
        .spawn_unit(levy.def_id, P1, Pos::tile_center(Tile { x: 11, y: 10 }))
        .expect("levy spawns");
    assert_eq!(duel.speed_of(enemy), 960);
    let mut events = Vec::new();
    duel.step(
        &[(
            P0,
            Command::Attack {
                units: vec![lasso_id],
                target: enemy,
                queue: false,
            },
        )],
        &mut events,
    );
    for _ in 0..20 {
        if duel.speed_of(enemy) != 960 {
            break;
        }
        events.clear();
        duel.step(&[], &mut events);
    }
    assert_eq!(
        duel.speed_of(enemy),
        672,
        "slow is 700 permille of 960 after a lasso hit"
    );

    // Unique techs: remount cavalry speed x1.1, endless_herds cavalry hp +20.
    let knight_id = spawn_at(&mut world, knight.def_id, P0, Tile { x: 20, y: 20 });
    assert_eq!(world.speed_of(knight_id), 1300);
    add_tech(&mut world, P0, "remount");
    assert_eq!(world.unit_stat(P0, &knight, Stat::SpeedPermille), 1430);
    assert_eq!(world.speed_of(knight_id), 1430);
    assert_eq!(world.unit_stat(P0, &levy, Stat::SpeedPermille), 960);
    add_tech(&mut world, P0, "endless_herds");
    assert_eq!(world.unit_stat(P0, &knight, Stat::Hp), 130);
    let fresh = spawn_at(&mut world, knight.def_id, P0, Tile { x: 21, y: 20 });
    assert_eq!(hp_of(&world, fresh), 130);
    assert_eq!(world.unit_stat(P2, &knight, Stat::Hp), 110);
}

#[test]
fn durnholt_building_hp_stone_gather_watchtower_sight_shieldbreaker_and_techs() {
    let mut world = World::new(19);
    assert!(world.set_faction(P0, "durnholt"));
    world.players[1].team = 0;

    let hall = building_def(&world.data, "hall");
    let watchtower = building_def(&world.data, "watchtower");
    let settler = unit_def(&world.data, "settler");

    // Bonus 1: building hp +20%.
    assert_eq!(hall.hp, 2400);
    assert_eq!(world.building_hp_max(P2, &hall), 2400);
    assert_eq!(world.building_hp_max(P0, &hall), 2880);
    let hall_id = world
        .spawn_building(hall.def_id, P0, Tile { x: 2, y: 2 })
        .expect("hall spawns");
    assert_eq!(hp_of(&world, hall_id), 2880);

    // Bonus 2: stone gather +15%, other nodes unchanged.
    assert_eq!(world.gather_permille(P0, &settler, "stone"), 1150);
    assert_eq!(world.gather_permille(P0, &settler, "tree"), 1000);
    assert_eq!(world.gather_permille(P0, &settler, "gold"), 1000);
    assert_eq!(world.gather_permille(P2, &settler, "stone"), 1000);

    // Team bonus: watchtower sight +2 on a teammate, not enemy.
    assert_eq!(world.team_of(P1), 0);
    assert_eq!(watchtower.sight, 9);
    assert_eq!(world.building_stat(P1, &watchtower, Stat::SightTiles), 11);
    assert_eq!(world.building_stat(P2, &watchtower, Stat::SightTiles), 9);

    // Unique unit: Shieldbreaker +25 vs buildings, upgrade +35.
    let shieldbreaker = unit_def(&world.data, "shieldbreaker");
    let shieldbreaker4 = unit_def(&world.data, "shieldbreaker_4");
    let palisade = building_def(&world.data, "palisade");
    let wall = world
        .spawn_building(palisade.def_id, P2, Tile { x: 8, y: 8 })
        .expect("palisade spawns");
    let attacker = spawn_at(&mut world, shieldbreaker.def_id, P0, Tile { x: 5, y: 5 });
    let attacker4 = spawn_at(&mut world, shieldbreaker4.def_id, P0, Tile { x: 5, y: 5 });
    let _ = world.map.set_elevation(Tile { x: 5, y: 5 }, 0);
    let _ = world.map.set_elevation(Tile { x: 8, y: 8 }, 0);
    let base = 10;
    assert_eq!(world.compute_damage(attacker, wall, base, false), base + 25);
    assert_eq!(
        world.compute_damage(attacker4, wall, base, false),
        base + 35
    );

    // Unique techs: deep_foundations then iron_gates each multiply hp by 1.1.
    add_tech(&mut world, P0, "deep_foundations");
    assert_eq!(world.building_hp_max(P0, &hall), 3168);
    add_tech(&mut world, P0, "iron_gates");
    assert_eq!(world.building_hp_max(P0, &hall), 3484);
    assert_eq!(world.building_hp_max(P2, &hall), 2400);
    let upgraded = world
        .spawn_building(hall.def_id, P0, Tile { x: 20, y: 2 })
        .expect("second hall spawns");
    assert_eq!(hp_of(&world, upgraded), 3484);
}

#[test]
fn saltreach_ship_cost_trade_harbor_sight_corsair_and_unique_techs() {
    let mut world = World::new(20);
    assert!(world.set_faction(P0, "saltreach"));
    world.players[1].team = 0;

    let fireship = unit_def(&world.data, "fireship");
    let war_galley = unit_def(&world.data, "war_galley");
    let bowman = unit_def(&world.data, "bowman");
    let harbor = building_def(&world.data, "harbor");
    let hall = building_def(&world.data, "hall");

    // Bonus 1: ship cost x0.85.
    assert_eq!(fireship.cost.timber, 75_000);
    assert_eq!(fireship.cost.gold, 45_000);
    let cost = world.unit_cost(P0, &fireship);
    assert_eq!(
        (cost.food, cost.timber, cost.gold, cost.stone),
        (0, 63_750, 38_250, 0)
    );
    let cost = world.unit_cost(P0, &war_galley);
    assert_eq!(
        (cost.food, cost.timber, cost.gold, cost.stone),
        (0, 72_250, 25_500, 0)
    );
    assert_eq!(world.unit_cost(P0, &bowman), bowman.cost);
    assert_eq!(world.unit_cost(P2, &fireship), fireship.cost);

    // Bonus 2: trade gold +20%.
    assert_eq!(world.trade_gold_permille(P0), 1200);
    assert_eq!(world.trade_gold_permille(P1), 1000);
    assert_eq!(world.trade_gold_permille(P2), 1000);

    // Team bonus: harbor sight +4 on a teammate, not enemy.
    assert_eq!(world.team_of(P1), 0);
    assert_eq!(harbor.sight, 8);
    assert_eq!(world.building_stat(P1, &harbor, Stat::SightTiles), 12);
    assert_eq!(world.building_stat(P2, &harbor, Stat::SightTiles), 8);
    assert_eq!(world.building_stat(P1, &hall, Stat::SightTiles), 8);

    // Unique unit: Reef Corsair is amphibious.
    let corsair = unit_def(&world.data, "reef_corsair");
    assert!(corsair.special.iter().any(|s| s == "amphibious"));
    assert_eq!(layer_for(&corsair), MoveLayer::Amphibious);

    // Unique techs: tar_hulls +1 ship armor_pierce, free_ports ship train 860.
    assert_eq!(world.unit_stat(P0, &fireship, Stat::ArmorPierce), 6);
    add_tech(&mut world, P0, "tar_hulls");
    assert_eq!(world.unit_stat(P0, &fireship, Stat::ArmorPierce), 7);
    assert_eq!(world.unit_stat(P0, &war_galley, Stat::ArmorPierce), 7);
    assert_eq!(world.unit_stat(P0, &bowman, Stat::ArmorPierce), 0);
    assert_eq!(world.unit_stat(P2, &fireship, Stat::ArmorPierce), 6);
    assert_eq!(world.unit_stat(P0, &fireship, Stat::TrainPermille), 1000);
    add_tech(&mut world, P0, "free_ports");
    assert_eq!(world.unit_stat(P0, &fireship, Stat::TrainPermille), 860);
    assert_eq!(world.unit_stat(P0, &war_galley, Stat::TrainPermille), 860);
    assert_eq!(world.unit_stat(P0, &bowman, Stat::TrainPermille), 1000);
    assert_eq!(world.unit_stat(P2, &fireship, Stat::TrainPermille), 1000);
}
