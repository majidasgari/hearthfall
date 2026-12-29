//! Behavioral regression test: faction archer range bonuses affect real combat reach.

use hf_sim::{Command, EntityId, PlayerId, Pos, SimEvent, Tile, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn fires_at_five_tiles(era: u8) -> bool {
    let mut world = World::new(21);
    assert!(world.set_faction(P0, "aldermere"));
    world.players[0].era = era;
    let bowman = spawn(&mut world, "bowman", P0, Tile { x: 10, y: 10 });
    let levy = spawn(&mut world, "levy", P1, Tile { x: 15, y: 10 });
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Attack {
                units: vec![bowman],
                target: levy,
                queue: false,
            },
        )],
        &mut events,
    );
    world
        .projectiles
        .iter()
        .any(|projectile| projectile.owner == P0)
        || events
            .iter()
            .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
}

#[test]
fn aldermere_era_three_archer_range_bonus_allows_five_tile_shot() {
    assert!(fires_at_five_tiles(3));
}

#[test]
fn aldermere_era_two_archer_does_not_reach_five_tiles() {
    assert!(!fires_at_five_tiles(2));
}

#[test]
fn ram_remains_melee_after_long_barrels_range_bonus() {
    let mut world = World::new(21);
    assert!(world.set_faction(P0, "ashfeld"));
    let ram_def = world.data.unit_key("ram").expect("ram definition");
    let ram = spawn(&mut world, "ram", P0, Tile { x: 10, y: 10 });
    let levy = spawn(&mut world, "levy", P1, Tile { x: 11, y: 10 });
    let tech = world.data.tech_key("long_barrels").expect("tech key");
    world.players[0].techs.push(tech);
    let def = world.data.unit(ram_def).expect("ram def").clone();
    assert_eq!(world.unit_stat(P0, &def, hf_data::Stat::RangeTiles), 1);

    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Attack {
                units: vec![ram],
                target: levy,
                queue: false,
            },
        )],
        &mut events,
    );
    assert!(world.projectiles.is_empty());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
    );
    assert!(events.iter().any(
        |event| matches!(event, SimEvent::Attacked { target, by } if *target == levy && *by == ram)
    ));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Dealt { target, .. } if *target == levy))
    );
}
