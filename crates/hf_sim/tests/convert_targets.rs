//! Chaplain conversion rejects resource and animal nodes (task 14.1).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_sim::{Command, SimEvent, UnitState, World};

const P0: PlayerId = PlayerId(0);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world.spawn_unit(def, owner, pos).expect("unit spawn")
}

fn spawn_node(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).expect("node definition");
    world.spawn_resource(def, tile).expect("node spawn")
}

fn unit(world: &World, id: EntityId) -> &UnitState {
    world
        .entities
        .get(id)
        .expect("live entity")
        .unit
        .as_ref()
        .expect("unit state")
}

fn owner(world: &World, id: EntityId) -> PlayerId {
    world.entities.get(id).expect("live entity").owner
}

fn step(world: &mut World, cmds: &[(PlayerId, Command)]) -> Vec<SimEvent> {
    let mut events = Vec::new();
    world.step(cmds, &mut events);
    events
}

#[test]
fn attack_order_on_non_unit_nodes_never_starts_conversion() {
    let mut world = World::new(14120);
    let chaplain = spawn_unit(&mut world, "chaplain", P0, Pos::new(5000, 5000));
    let tree = spawn_node(&mut world, "tree", Tile { x: 5, y: 5 });
    let gold = spawn_node(&mut world, "gold", Tile { x: 6, y: 5 });
    let goat = spawn_node(&mut world, "goat", Tile { x: 5, y: 6 });
    let relic = world
        .spawn_relic(Tile { x: 6, y: 6 })
        .expect("relic spawns");

    for target in [tree, gold, goat, relic] {
        assert_eq!(owner(&world, target), PlayerId::NATURE);
        let rng_before = world.rng.clone();
        let attack = Command::Attack {
            units: vec![chaplain],
            target,
            queue: false,
        };
        let events = step(&mut world, &[(P0, attack)]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, SimEvent::Converted { .. })),
            "no Converted event for target {target:?}"
        );
        assert_eq!(
            unit(&world, chaplain).target,
            Some(target),
            "Attack order is accepted for hostile NATURE target {target:?}"
        );
        assert_eq!(unit(&world, chaplain).convert_progress, 0);
        assert_eq!(unit(&world, chaplain).faith_cd, 0);
        assert_eq!(owner(&world, target), PlayerId::NATURE);
        assert_eq!(world.rng, rng_before, "no RNG roll for target {target:?}");

        let mut converted = false;
        for _ in 0..299 {
            if step(&mut world, &[])
                .iter()
                .any(|event| matches!(event, SimEvent::Converted { .. }))
            {
                converted = true;
                break;
            }
        }
        assert!(!converted, "no conversion completes for target {target:?}");
        assert_eq!(owner(&world, target), PlayerId::NATURE);
        assert_eq!(unit(&world, chaplain).convert_progress, 0);
        assert_eq!(unit(&world, chaplain).faith_cd, 0);
        assert_eq!(world.rng, rng_before, "no RNG roll while stepping");
    }
}
