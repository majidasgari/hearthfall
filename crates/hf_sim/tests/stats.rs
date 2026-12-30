//! Phase 19 (task 18.3) statistics tests: score weights and event wiring.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::systems::stats;
use hf_sim::{Command, PlayerStats, Resource, SimEvent, Stance, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn unit_def(world: &World, key: &str) -> DefId {
    world.data.unit_key(key).expect("unit definition")
}

fn building_def(world: &World, key: &str) -> DefId {
    world.data.building_key(key).expect("building definition")
}

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = unit_def(world, key);
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = building_def(world, key);
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

/// Removes an entity the way `death::run` does: store its owner/def first.
fn remove_with_dead_owner(world: &mut World, id: EntityId) {
    let entity = world.entities.get(id).expect("entity alive");
    let entry = (id, entity.owner, entity.def);
    world.entities.remove(id);
    world.dead_owners.push(entry);
}

#[test]
fn score_weights_are_exact() {
    let stats = PlayerStats {
        units_trained: 7,
        kills: 3,
        losses: 9,
        damage_dealt: 4_999,
        resources_gathered: [100_000, 50_000, 30_000, 19_999],
        buildings_built: 4,
        buildings_lost: 2,
        techs: 5,
        pop_peak: 25,
        relics: 2,
    };
    assert_eq!(stats.military(), 159);
    assert_eq!(stats.economy(), 219);
    assert_eq!(stats.technology(), 200);
    assert_eq!(stats.society(), 150);
    assert_eq!(stats.score(), 728);
    assert_eq!(PlayerStats::default().score(), 0);
}

#[test]
fn trained_built_research_and_deposited_events_update_stats() {
    let mut world = World::new(1);
    let hall = spawn_building(&mut world, "hall", P0, Tile { x: 2, y: 2 });
    let levy = unit_def(&world, "levy");
    let tech = building_def(&world, "barracks");
    let events = vec![
        SimEvent::Trained {
            player: P0,
            def: levy,
        },
        SimEvent::Trained {
            player: P0,
            def: levy,
        },
        SimEvent::Built { id: hall },
        SimEvent::ResearchDone {
            player: P0,
            def: tech,
        },
        SimEvent::Deposited {
            player: P0,
            res: Resource::Food,
            amount: 2_500,
        },
        SimEvent::Deposited {
            player: P0,
            res: Resource::Timber,
            amount: 1_000,
        },
        SimEvent::Deposited {
            player: P1,
            res: Resource::Gold,
            amount: 500,
        },
        SimEvent::Deposited {
            player: P1,
            res: Resource::Stone,
            amount: 750,
        },
    ];
    stats::run(&mut world, &events);

    assert_eq!(world.stats[0].units_trained, 2);
    assert_eq!(world.stats[0].buildings_built, 1);
    assert_eq!(world.stats[0].techs, 1);
    assert_eq!(world.stats[0].resources_gathered, [2_500, 1_000, 0, 0]);
    assert_eq!(world.stats[1].resources_gathered, [0, 0, 500, 750]);
    assert_eq!(world.stats[2], PlayerStats::default());

    // An empty tick must not reset accumulated statistics.
    stats::run(&mut world, &[]);
    assert_eq!(world.stats[0].units_trained, 2);
    assert_eq!(world.stats[0].buildings_built, 1);
    assert_eq!(world.stats[0].techs, 1);
    assert_eq!(world.stats[0].resources_gathered, [2_500, 1_000, 0, 0]);
}

#[test]
fn died_events_count_losses_and_attribute_kills() {
    let mut world = World::new(2);
    let attacker = spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let victim = spawn_unit(&mut world, "levy", P1, Tile { x: 6, y: 5 });
    remove_with_dead_owner(&mut world, victim);

    let events = vec![
        SimEvent::Attacked {
            target: victim,
            by: attacker,
        },
        SimEvent::Dealt {
            target: victim,
            amount: 40,
            by: P0,
        },
        SimEvent::Dealt {
            target: victim,
            amount: -10,
            by: P0,
        },
        SimEvent::Died { id: victim },
    ];
    stats::run(&mut world, &events);

    assert_eq!(world.stats[0].damage_dealt, 40);
    assert_eq!(world.stats[0].kills, 1);
    assert_eq!(world.stats[0].losses, 0);
    assert_eq!(world.stats[1].losses, 1);
    assert_eq!(world.stats[1].kills, 0);
}

#[test]
fn building_losses_count_and_attribute_kills_through_dead_owners() {
    let mut world = World::new(3);
    let attacker = spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let hall = spawn_building(&mut world, "hall", P1, Tile { x: 10, y: 10 });
    // The attacker dies in the same tick before `Died` for the building arrives.
    remove_with_dead_owner(&mut world, attacker);
    remove_with_dead_owner(&mut world, hall);

    let events = vec![
        SimEvent::Attacked {
            target: hall,
            by: attacker,
        },
        SimEvent::Dealt {
            target: hall,
            amount: 120,
            by: P0,
        },
        SimEvent::Died { id: hall },
    ];
    stats::run(&mut world, &events);

    assert_eq!(world.stats[0].damage_dealt, 120);
    assert_eq!(world.stats[0].kills, 1);
    assert_eq!(world.stats[0].losses, 0);
    assert_eq!(world.stats[1].buildings_lost, 1);
    assert_eq!(world.stats[1].losses, 0);
    assert_eq!(world.stats[1].kills, 0);
}

#[test]
fn resource_node_death_is_not_a_loss_or_kill() {
    let mut world = World::new(4);
    let attacker = spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let tree_def = world.data.node_key("tree").expect("tree node");
    let tree = world
        .spawn_resource(tree_def, Tile { x: 8, y: 8 })
        .expect("tree spawns");
    remove_with_dead_owner(&mut world, tree);

    let events = vec![
        SimEvent::Attacked {
            target: tree,
            by: attacker,
        },
        SimEvent::Dealt {
            target: tree,
            amount: 10,
            by: P0,
        },
        SimEvent::Died { id: tree },
    ];
    stats::run(&mut world, &events);

    for slot in 0..8 {
        assert_eq!(world.stats[slot].kills, 0);
        assert_eq!(world.stats[slot].losses, 0);
        assert_eq!(world.stats[slot].buildings_lost, 0);
    }
}

#[test]
fn full_step_combat_kill_updates_stats() {
    let mut world = World::new(5);
    let attacker = spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let victim = spawn_unit(&mut world, "levy", P1, Tile { x: 6, y: 5 });
    {
        let entity = world.entities.get_mut(victim).expect("victim alive");
        entity.hp = 1;
        entity.unit.as_mut().expect("unit state").stance = Stance::NoAttack;
    }
    let mut events = Vec::new();
    world.step(
        &[(
            P0,
            Command::Attack {
                units: vec![attacker],
                target: victim,
                queue: false,
            },
        )],
        &mut events,
    );

    assert!(
        events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == victim))
    );
    assert_eq!(world.stats[0].kills, 1);
    assert!(world.stats[0].damage_dealt > 0);
    assert_eq!(world.stats[0].losses, 0);
    assert_eq!(world.stats[1].losses, 1);
    assert_eq!(world.stats[1].kills, 0);
    assert_eq!(world.stats[0].pop_peak, 1);
    assert_eq!(world.stats[1].pop_peak, 0);
}

#[test]
fn pop_peak_is_sampled_and_relics_are_overwritten() {
    let mut world = World::new(6);
    let first = spawn_unit(&mut world, "levy", P0, Tile { x: 4, y: 4 });
    spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 4 });
    spawn_unit(&mut world, "levy", P0, Tile { x: 6, y: 4 });
    spawn_unit(&mut world, "levy", P2, Tile { x: 7, y: 4 });
    world.players[0].relics = 2;
    let mut events = Vec::new();
    world.step(&[], &mut events);

    assert_eq!(world.stats[0].pop_peak, 3);
    assert_eq!(world.stats[0].relics, 2);
    assert_eq!(world.stats[1].pop_peak, 0);
    assert_eq!(world.stats[2].pop_peak, 1);

    // Shrinking population keeps the peak; relics mirror the player's count.
    world.entities.remove(first);
    world.players[0].relics = 0;
    world.step(&[], &mut events);
    assert_eq!(world.stats[0].pop_peak, 3);
    assert_eq!(world.stats[0].relics, 0);

    // A new high updates the peak; relics sync again.
    spawn_unit(&mut world, "levy", P0, Tile { x: 8, y: 4 });
    spawn_unit(&mut world, "levy", P0, Tile { x: 9, y: 4 });
    world.players[2].relics = 5;
    world.step(&[], &mut events);
    assert_eq!(world.stats[0].pop_peak, 4);
    assert_eq!(world.stats[2].relics, 5);
    assert_eq!(world.stats[2].pop_peak, 1);
}

#[test]
fn dealt_without_attacked_and_died_credits_damage_and_kill_to_by_player() {
    let mut world = World::new(7);
    let victim = spawn_unit(&mut world, "levy", P1, Tile { x: 6, y: 5 });
    remove_with_dead_owner(&mut world, victim);

    let events = vec![
        SimEvent::Dealt {
            target: victim,
            amount: 25,
            by: P0,
        },
        SimEvent::Died { id: victim },
    ];
    stats::run(&mut world, &events);

    assert_eq!(world.stats[0].damage_dealt, 25);
    assert_eq!(world.stats[0].kills, 1);
    assert_eq!(world.stats[1].losses, 1);
    assert_eq!(world.stats[1].kills, 0);
}

#[test]
fn dealt_by_overrides_stale_attacker_for_damage_and_kill() {
    let mut world = World::new(8);
    let attacker = spawn_unit(&mut world, "levy", P0, Tile { x: 5, y: 5 });
    let victim = spawn_unit(&mut world, "levy", P1, Tile { x: 6, y: 5 });
    remove_with_dead_owner(&mut world, victim);

    let events = vec![
        SimEvent::Attacked {
            target: victim,
            by: attacker,
        },
        SimEvent::Dealt {
            target: victim,
            amount: 30,
            by: P1,
        },
        SimEvent::Died { id: victim },
    ];
    stats::run(&mut world, &events);

    assert_eq!(world.stats[0].damage_dealt, 0);
    assert_eq!(world.stats[0].kills, 0);
    assert_eq!(world.stats[1].damage_dealt, 30);
    assert_eq!(world.stats[1].kills, 1);
    assert_eq!(world.stats[1].losses, 1);
}

#[test]
fn watchtower_kill_credits_damage_and_kill_to_owner() {
    let mut world = World::new(9);
    spawn_building(&mut world, "watchtower", P0, Tile { x: 5, y: 5 });
    let levy = spawn_unit(&mut world, "levy", P1, Tile { x: 8, y: 5 });
    {
        let entity = world.entities.get_mut(levy).expect("levy alive");
        entity.hp = 1;
        entity.unit.as_mut().expect("unit state").stance = Stance::NoAttack;
    }

    let mut events = Vec::new();
    let mut died = false;
    for _ in 0..200 {
        events.clear();
        world.step(&[], &mut events);
        if events
            .iter()
            .any(|event| matches!(event, SimEvent::Died { id } if *id == levy))
        {
            died = true;
            break;
        }
    }
    assert!(died, "watchtower kills the levy");
    assert!(world.stats[0].damage_dealt > 0);
    assert_eq!(world.stats[0].kills, 1);
    assert_eq!(world.stats[1].losses, 1);
    assert_eq!(world.stats[1].kills, 0);
}
