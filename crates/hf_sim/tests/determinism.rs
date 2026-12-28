//! Determinism test: identical worlds and command scripts must produce identical state.

use hf_core::{DefId, EntityId, PlayerId, Pos};
use hf_sim::{Command, SimEvent, World};

const ENTITY_COUNT: usize = 30;
const TICKS: u32 = 1000;
/// Valid deletes: (tick, index of the entity in the insertion order).
const DELETES: [(u32, usize); 6] = [
    (30, 0),
    (130, 5),
    (230, 10),
    (330, 15),
    (430, 20),
    (530, 25),
];

fn insert_entities(world: &mut World) -> Vec<EntityId> {
    let mut ids = Vec::with_capacity(ENTITY_COUNT);
    for i in 0..ENTITY_COUNT {
        let pos = Pos::new(
            1000 + (i as i32 % 8) * 1500 + 250,
            1000 + (i as i32 / 8) * 2200 + 500,
        );
        let owner = PlayerId((i % 3) as u8);
        let id = world
            .entities
            .insert(DefId((i % 5) as u16), owner, pos, 100 + i as i32);
        ids.push(id);
    }
    ids
}

fn commands_for_tick(tick: u32, ids: &[EntityId]) -> Vec<(PlayerId, Command)> {
    let mut cmds = Vec::new();
    let to = Pos::new(
        2000 + (tick as i32 % 11) * 375,
        3000 + (tick as i32 % 13) * 425,
    );
    cmds.push((
        PlayerId(0),
        Command::Move {
            units: vec![ids[29], ids[28]],
            to,
            queue: tick.is_multiple_of(2),
        },
    ));
    cmds.push((
        PlayerId(1),
        Command::Stop {
            units: vec![ids[26], ids[27]],
        },
    ));
    // Nature (255) is never a valid command issuer.
    cmds.push((
        PlayerId::NATURE,
        Command::Move {
            units: vec![ids[25]],
            to: Pos::new(500, 500),
            queue: false,
        },
    ));

    // Valid deletes: each issuer owns the target entity.
    for (delete_tick, index) in DELETES {
        if tick == delete_tick {
            let owner = PlayerId((index % 3) as u8);
            cmds.push((owner, Command::Delete { entity: ids[index] }));
        }
    }
    // Stale id: ids[0] was removed at tick 30.
    if tick == 60 {
        cmds.push((PlayerId(0), Command::Delete { entity: ids[0] }));
    }
    // Wrong generation for an entity that is still alive.
    if tick == 160 {
        let stale = EntityId {
            index: ids[6].index,
            generation: ids[6].generation + 1,
        };
        cmds.push((PlayerId(0), Command::Delete { entity: stale }));
    }
    // Never-created ids.
    if tick == 70 {
        cmds.push((
            PlayerId(0),
            Command::Delete {
                entity: EntityId::default(),
            },
        ));
        cmds.push((
            PlayerId(0),
            Command::Delete {
                entity: EntityId {
                    index: 1000,
                    generation: 0,
                },
            },
        ));
    }
    // Nature trying to delete a player's entity.
    if tick == 80 {
        cmds.push((PlayerId::NATURE, Command::Delete { entity: ids[2] }));
    }
    // A player trying to delete another player's entity (ids[3] belongs to player 0).
    if tick == 90 {
        cmds.push((PlayerId(1), Command::Delete { entity: ids[3] }));
    }
    cmds
}

#[test]
fn determinism_1000_ticks() {
    let mut world_a = World::new(7);
    let mut world_b = World::new(7);
    let ids_a = insert_entities(&mut world_a);
    let ids_b = insert_entities(&mut world_b);
    assert_eq!(ids_a, ids_b);
    assert_eq!(world_a.checksum(), world_b.checksum());

    let mut events_a = Vec::new();
    let mut events_b = Vec::new();
    let mut samples = vec![world_a.checksum()];

    for tick in 0..TICKS {
        let cmds = commands_for_tick(tick, &ids_a);
        world_a.step(&cmds, &mut events_a);
        world_b.step(&cmds, &mut events_b);
        if (tick + 1).is_multiple_of(100) {
            let checksum_a = world_a.checksum();
            let checksum_b = world_b.checksum();
            assert_eq!(
                checksum_a,
                checksum_b,
                "checksums diverged after tick {}",
                tick + 1
            );
            samples.push(checksum_a);
        }
    }

    assert_eq!(world_a.tick, TICKS);
    assert_eq!(world_b.tick, TICKS);
    // Something changed over time; the checksums are not all identical.
    assert!(samples.iter().any(|&sample| sample != samples[0]));
    assert_eq!(events_a, events_b);

    let died = events_a
        .iter()
        .filter(|event| matches!(event, SimEvent::Died { .. }))
        .count();
    assert_eq!(died, DELETES.len());
    assert_eq!(world_a.entities.len(), ENTITY_COUNT - DELETES.len());
    assert_eq!(world_b.entities.len(), world_a.entities.len());

    assert_ne!(World::new(1).checksum(), World::new(2).checksum());
}
