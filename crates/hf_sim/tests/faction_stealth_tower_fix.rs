//! Tower auto-targeting must skip a stationary stealthed Briar Stalker.

use hf_sim::{EntityId, PlayerId, Pos, SimEvent, Stance, Tile, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key(key).expect("unit definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("unit spawns")
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.building_key(key).expect("building definition");
    world
        .spawn_building(def, owner, tile)
        .expect("building spawns")
}

/// Keeps an enemy unit from auto-acquiring and chasing the tower.
fn calm(world: &mut World, id: EntityId) {
    world
        .entities
        .get_mut(id)
        .expect("unit is live")
        .unit
        .as_mut()
        .expect("unit state")
        .stance = Stance::NoAttack;
}

fn projectile_fired(events: &[SimEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, SimEvent::ProjectileFired { .. }))
}

#[test]
fn watchtower_skips_stationary_stealthed_stalker_and_fires_at_visible_hostile() {
    let mut world = World::new(42);
    spawn_building(&mut world, "watchtower", P0, Tile { x: 10, y: 8 });
    let stalker = spawn_unit(&mut world, "briar_stalker", P1, Tile { x: 11, y: 10 });
    calm(&mut world, stalker);
    let tree = world.data.node_key("tree").expect("tree node");
    let tree_id = world
        .spawn_resource(tree, Tile { x: 10, y: 10 })
        .expect("tree spawns");
    assert_ne!(tree_id, stalker);
    assert!(
        world.is_stationary_stealthed(stalker),
        "stalker next to tree must be stealthed"
    );

    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert!(
        world.projectiles.is_empty(),
        "tower must not fire at a stealthed stalker"
    );
    assert!(!projectile_fired(&events), "no ProjectileFired on stealth");

    let levy = spawn_unit(&mut world, "levy", P1, Tile { x: 15, y: 8 });
    calm(&mut world, levy);
    events.clear();
    world.step(&[], &mut events);
    assert!(projectile_fired(&events), "tower fires at visible levy");
    let shot = world.projectiles.last().expect("projectile fired");
    assert_eq!(
        shot.target,
        Some(levy),
        "tower must target the visible levy, not the stealthed stalker"
    );
}
