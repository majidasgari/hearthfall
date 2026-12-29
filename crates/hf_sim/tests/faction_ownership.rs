//! Faction ownership of unique units/techs and upgrade-row building inheritance.

use hf_data::{Stat, UnitDef};
use hf_sim::{Command, EntityId, PlayerId, Tile, World, apply_command};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn unit_def(world: &World, key: &str) -> UnitDef {
    let id = world.data.unit_key(key).expect("unit key");
    world.data.unit(id).expect("unit def").clone()
}

fn issue(world: &mut World, issuer: PlayerId, cmd: &Command) -> bool {
    apply_command(world, issuer, cmd, &mut Vec::new())
}

fn spawn_keep(world: &mut World, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key("keep").expect("keep key");
    world.spawn_building(def, owner, tile).expect("keep spawns")
}

#[test]
fn faction_for_def_maps_unique_units_and_techs() {
    let world = World::new(16_001);
    let data = &world.data;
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
        (
            "vaelmark",
            "oathsworn",
            "oathsworn_4",
            "war_songs",
            "last_stand",
        ),
        (
            "sunmarch",
            "sun_lancer",
            "sun_lancer_4",
            "pilgrim_roads",
            "radiant_order",
        ),
        (
            "thornwood",
            "briar_stalker",
            "briar_stalker_4",
            "snares",
            "living_walls",
        ),
        (
            "ashfeld",
            "ember_cannoneer",
            "ember_cannoneer_4",
            "fine_powder",
            "long_barrels",
        ),
    ];
    for (key, unit, upgrade, tech_3, tech_4) in expected {
        let faction = data.faction_key(key).expect("faction key");
        let unit = data.unit_key(unit).expect("unit key");
        let upgrade = data.unit_key(upgrade).expect("upgrade key");
        let tech_3 = data.tech_key(tech_3).expect("tech_3 key");
        let tech_4 = data.tech_key(tech_4).expect("tech_4 key");
        assert_eq!(world.faction_for_def(unit), Some(faction));
        assert_eq!(world.faction_for_def(upgrade), Some(faction));
        assert_eq!(world.faction_for_def(tech_3), Some(faction));
        assert_eq!(world.faction_for_def(tech_4), Some(faction));
    }
    let levy = data.unit_key("levy").expect("levy key");
    let masonry = data.tech_key("masonry").expect("masonry key");
    let keep = data.building_key("keep").expect("keep key");
    assert_eq!(world.faction_for_def(levy), None);
    assert_eq!(world.faction_for_def(masonry), None);
    assert_eq!(world.faction_for_def(keep), None);
}

#[test]
fn unique_units_and_techs_require_their_faction() {
    let mut world = World::new(16_002);
    assert!(world.set_faction(P0, "durnholt"));
    assert!(world.set_faction(P1, "aldermere"));
    for slot in 0..3 {
        world.players[slot].era = 3;
        world.players[slot].resources = [5_000_000; 4];
    }
    let keep0 = spawn_keep(&mut world, P0, Tile { x: 10, y: 10 });
    let keep1 = spawn_keep(&mut world, P1, Tile { x: 20, y: 10 });
    let keep2 = spawn_keep(&mut world, P2, Tile { x: 30, y: 10 });

    // Durnholt and the factionless player cannot train Aldermere's unique unit.
    let longbow = world.data.unit_key("mere_longbow").expect("unit key");
    let train = |world: &mut World, issuer: PlayerId, keep: EntityId| {
        issue(
            world,
            issuer,
            &Command::Train {
                building: keep,
                def: longbow,
                count: 1,
            },
        )
    };
    assert!(!train(&mut world, P0, keep0));
    assert!(train(&mut world, P1, keep1));
    assert!(!train(&mut world, P2, keep2));

    // Unique techs are likewise restricted to their owning faction.
    let yew = world.data.tech_key("yew_staves").expect("yew key");
    let deep = world.data.tech_key("deep_foundations").expect("deep key");
    assert!(!world.tech_available(P0, yew));
    assert!(world.tech_available(P1, yew));
    assert!(!world.tech_available(P2, yew));
    assert!(world.tech_available(P0, deep));
    assert!(!world.tech_available(P1, deep));
    assert!(!world.tech_available(P2, deep));
}

#[test]
fn upgrade_rows_inherit_line_building_key() {
    let mut world = World::new(16_003);
    assert!(world.set_faction(P0, "korvash"));

    // Korvash: stables cost 90% applies to upgrade rows with no `from`.
    let lancer = unit_def(&world, "lancer");
    let vanguard = unit_def(&world, "vanguard_lancer");
    let paragon = unit_def(&world, "paragon");
    assert!(lancer.from.is_none() && vanguard.from.is_none() && paragon.from.is_none());
    let cost = world.unit_cost(P0, &lancer);
    assert_eq!((cost.food, cost.gold), (135_000, 45_000));
    let cost = world.unit_cost(P0, &vanguard);
    assert_eq!((cost.food, cost.gold), (450_000, 540_000));
    let cost = world.unit_cost(P0, &paragon);
    assert_eq!((cost.food, cost.gold), (1_080_000, 630_000));
    for def in [&lancer, &vanguard, &paragon] {
        let base = world.unit_cost(P1, def);
        assert_eq!((base.food, base.gold), (def.cost.food, def.cost.gold));
    }

    // Vaelmark team bonus: barracks train speed applies to Warden via line "levy".
    let mut world = World::new(16_004);
    assert!(world.set_faction(P0, "vaelmark"));
    world.players[1].team = 0;
    world.players[2].team = 2;
    let warden = unit_def(&world, "warden");
    assert!(warden.from.is_none());
    assert_eq!(warden.line, "levy");
    assert_eq!(world.unit_stat(P0, &warden, Stat::TrainPermille), 870);
    assert_eq!(world.unit_stat(P1, &warden, Stat::TrainPermille), 870);
    assert_eq!(world.unit_stat(P2, &warden, Stat::TrainPermille), 1000);
}
