//! Hunting, herding and carcass decay integration tests (phase 07, task 6.4).

use hf_sim::{EntityId, PlayerId, Pos, SimEvent, Tile, World};

fn spawn_settler(world: &mut World, owner: PlayerId, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler definition");
    world
        .spawn_unit(def, owner, Pos::tile_center(tile))
        .expect("settler spawns")
}

fn spawn_animal(world: &mut World, key: &str, tile: Tile) -> EntityId {
    let def = world.data.node_key(key).expect("node definition");
    world.spawn_resource(def, tile).expect("animal spawns")
}

fn pos_of(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is alive").pos
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is alive").hp
}

fn moving(world: &World, id: EntityId) -> bool {
    world
        .entities
        .get(id)
        .expect("entity is alive")
        .unit
        .as_ref()
        .expect("entity has unit state")
        .moving
}

fn claim(world: &World, id: EntityId) -> Option<PlayerId> {
    world
        .entities
        .get(id)
        .expect("entity is alive")
        .resource
        .as_ref()
        .expect("entity has resource state")
        .owner
}

fn remaining_of(world: &World, id: EntityId) -> i64 {
    world
        .entities
        .get(id)
        .expect("entity is alive")
        .resource
        .as_ref()
        .expect("entity has resource state")
        .remaining
}

#[test]
fn elk_flees_approaching_unit_and_stops_when_no_unit_is_near() {
    let mut world = World::new(41);
    spawn_settler(&mut world, PlayerId(0), Tile { x: 8, y: 10 });
    let near = spawn_animal(&mut world, "elk", Tile { x: 10, y: 10 });
    let far = spawn_animal(&mut world, "elk", Tile { x: 20, y: 10 });
    let near_start = pos_of(&world, near);
    let far_start = pos_of(&world, far);
    let mut events = Vec::new();

    world.step(&[], &mut events);
    // Herd runs after movement, so the first step only chooses the flee dest.
    assert_eq!(pos_of(&world, near), near_start);
    assert!(moving(&world, near));
    assert!(
        !moving(&world, far),
        "no unit is within three tiles of the far elk"
    );
    assert_eq!(pos_of(&world, far), far_start);

    for _ in 0..12 {
        world.step(&[], &mut events);
    }
    let near_now = pos_of(&world, near);
    assert!(
        near_now.x > near_start.x,
        "the elk should flee east, got {near_now:?}"
    );
    assert_eq!(near_now.y, near_start.y, "the unit is due west of the elk");
    assert!(moving(&world, near));

    // The far elk never got a reason to move.
    assert_eq!(pos_of(&world, far), far_start);
    assert!(!moving(&world, far));
}

#[test]
fn goat_is_claimed_follows_its_claimer_and_loses_the_claim() {
    let mut world = World::new(43);
    let goat = spawn_animal(&mut world, "goat", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, PlayerId(0), Tile { x: 7, y: 10 });
    let settler_start = pos_of(&world, settler);
    let goat_start = pos_of(&world, goat);
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), Some(PlayerId(0)));
    assert!(moving(&world, goat));
    assert_eq!(pos_of(&world, goat), goat_start, "herd moves next tick");

    for _ in 0..19 {
        world.step(&[], &mut events);
    }
    let after_20 = pos_of(&world, goat);
    assert!(after_20.dist(settler_start) < goat_start.dist(settler_start));
    assert!(after_20.dist(settler_start) > 1_500);
    assert!(moving(&world, goat));

    for _ in 0..100 {
        world.step(&[], &mut events);
    }
    let stopped = pos_of(&world, goat);
    assert!(
        stopped.dist(settler_start) <= 1_500,
        "goat stops within 1.5 tiles"
    );
    assert!(
        stopped.x < after_20.x,
        "the goat kept walking toward the settler"
    );
    assert!(!moving(&world, goat));
    for _ in 0..10 {
        world.step(&[], &mut events);
    }
    assert_eq!(pos_of(&world, goat), stopped, "a stopped goat stays put");
    assert!(!moving(&world, goat));

    // Move the claimer far away: no real unit within three tiles, so no claim.
    world
        .entities
        .get_mut(settler)
        .expect("settler is alive")
        .pos = Pos::new(30_000, 10_500);
    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), None);
    assert!(!moving(&world, goat));
}

#[test]
fn another_players_unit_within_two_tiles_steals_a_goat_claim() {
    let mut world = World::new(45);
    let goat = spawn_animal(&mut world, "goat", Tile { x: 20, y: 20 });
    let owner = spawn_settler(&mut world, PlayerId(0), Tile { x: 21, y: 20 });
    let mut events = Vec::new();

    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), Some(PlayerId(0)));

    let thief = spawn_settler(&mut world, PlayerId(1), Tile { x: 18, y: 20 });
    let goat_pos = pos_of(&world, goat);
    assert!(
        pos_of(&world, owner).dist(goat_pos) < pos_of(&world, thief).dist(goat_pos),
        "the p0 unit is nearer, yet the p1 unit within two tiles must steal"
    );
    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), Some(PlayerId(1)));

    // The thief leaves; the p0 unit is within two tiles and takes the claim back.
    world.entities.get_mut(thief).expect("thief is alive").pos = Pos::new(40_500, 20_500);
    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), Some(PlayerId(0)));

    // The last unit also leaves, so nothing is left within three tiles.
    world.entities.get_mut(owner).expect("owner is alive").pos = Pos::new(40_500, 30_500);
    world.step(&[], &mut events);
    assert_eq!(claim(&world, goat), None);
}

#[test]
fn tusker_bites_an_adjacent_settler_every_forty_ticks() {
    let mut world = World::new(47);
    let tusker = spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, PlayerId(0), Tile { x: 11, y: 10 });
    assert_eq!(hp_of(&world, settler), 30);
    let mut events = Vec::new();

    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert_eq!(hp_of(&world, settler), 30, "no bite before the 40th tick");
    world.step(&[], &mut events);
    assert_eq!(hp_of(&world, settler), 26, "first bite on the 40th tick");
    for _ in 0..40 {
        world.step(&[], &mut events);
    }
    assert_eq!(hp_of(&world, settler), 22, "second bite after 80 ticks");
    assert_eq!(world.tick, 80);
    assert!(
        pos_of(&world, tusker).chebyshev_tiles(pos_of(&world, settler)) <= 1,
        "the tusker chased the idle settler and stayed in contact"
    );
    assert!(events.is_empty());
}

#[test]
fn lethal_tusker_bite_emits_died_and_removes_the_unit() {
    let mut world = World::new(49);
    spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, PlayerId(0), Tile { x: 11, y: 10 });
    world
        .entities
        .get_mut(settler)
        .expect("settler is alive")
        .hp = 4;
    let mut events = Vec::new();

    for _ in 0..39 {
        world.step(&[], &mut events);
    }
    assert!(events.is_empty());
    assert!(world.entities.contains(settler));
    world.step(&[], &mut events);
    assert_eq!(events, vec![SimEvent::Died { id: settler }]);
    assert!(!world.entities.contains(settler));
}

#[test]
fn lethal_tusker_bite_counts_a_unit_loss_in_stats() {
    let mut world = World::new(50);
    spawn_animal(&mut world, "tusker", Tile { x: 10, y: 10 });
    let settler = spawn_settler(&mut world, PlayerId(0), Tile { x: 11, y: 10 });
    world
        .entities
        .get_mut(settler)
        .expect("settler is alive")
        .hp = 4;
    let mut events = Vec::new();

    for _ in 0..40 {
        world.step(&[], &mut events);
    }
    assert!(!world.entities.contains(settler));
    assert!(events.contains(&SimEvent::Died { id: settler }));
    assert_eq!(world.stats[0].losses, 1);
}

#[test]
fn elk_carcass_decays_250_thousandths_per_second_and_is_removed_silently() {
    let mut world = World::new(51);
    let elk = spawn_animal(&mut world, "elk", Tile { x: 20, y: 20 });
    let start = {
        let entity = world.entities.get_mut(elk).expect("elk is alive");
        let resource = entity.resource.as_mut().expect("elk has resource state");
        resource.animal = false;
        entity.hp = 0;
        resource.remaining
    };
    let mut events = Vec::new();

    for _ in 0..200 {
        world.step(&[], &mut events);
    }
    assert_eq!(
        remaining_of(&world, elk),
        start - 2_500,
        "200 ticks (10 seconds) lose 2500 thousandths"
    );
    assert_eq!(world.tick, 200);
    assert!(events.is_empty());

    world
        .entities
        .get_mut(elk)
        .expect("elk is alive")
        .resource
        .as_mut()
        .expect("elk has resource state")
        .remaining = 100;
    for _ in 0..8 {
        world.step(&[], &mut events);
    }
    assert!(!world.entities.contains(elk), "empty carcass is removed");
    assert!(
        events
            .iter()
            .all(|event| *event != SimEvent::Died { id: elk }),
        "carcass removal emits no Died event"
    );
}

#[test]
fn goat_and_tusker_carcasses_do_not_decay() {
    let mut world = World::new(53);
    let goat = spawn_animal(&mut world, "goat", Tile { x: 5, y: 5 });
    let tusker = spawn_animal(&mut world, "tusker", Tile { x: 7, y: 5 });
    let goat_remaining = {
        let entity = world.entities.get_mut(goat).expect("goat is alive");
        entity
            .resource
            .as_mut()
            .expect("goat has resource state")
            .animal = false;
        entity.hp = 0;
        entity
            .resource
            .as_ref()
            .expect("goat has resource state")
            .remaining
    };
    let tusker_remaining = {
        let entity = world.entities.get_mut(tusker).expect("tusker is alive");
        entity
            .resource
            .as_mut()
            .expect("tusker has resource state")
            .animal = false;
        entity.hp = 0;
        entity
            .resource
            .as_ref()
            .expect("tusker has resource state")
            .remaining
    };
    let mut events = Vec::new();

    for _ in 0..200 {
        world.step(&[], &mut events);
    }
    assert_eq!(remaining_of(&world, goat), goat_remaining);
    assert_eq!(remaining_of(&world, tusker), tusker_remaining);
    assert!(world.entities.contains(goat));
    assert!(world.entities.contains(tusker));
}
