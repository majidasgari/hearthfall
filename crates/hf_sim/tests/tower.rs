//! Phase 13 tower integration tests (task 12.2).

use hf_data::Stat;
use hf_sim::{DefId, EntityId, PlayerId, Pos, ProjectileKind, SimEvent, Stance, Tile, World};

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

fn entity_pos(world: &World, id: EntityId) -> Pos {
    world.entities.get(id).expect("entity is live").pos
}

fn entity_def(world: &World, id: EntityId) -> DefId {
    world.entities.get(id).expect("entity is live").def
}

fn hp(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is live").hp
}

fn set_hp(world: &mut World, id: EntityId, value: i32) {
    world.entities.get_mut(id).expect("entity is live").hp = value;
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

/// Grants player 0 the named technology directly (tech list stays sorted).
fn research(world: &mut World, key: &str) {
    let tech = world.data.tech_key(key).expect("tech definition");
    world.players[0].techs.push(tech);
    world.players[0].techs.sort_unstable();
}

/// Puts `unit_id` into `building`'s garrison through the live state fields.
fn put_in_garrison(world: &mut World, building: EntityId, unit_id: EntityId) {
    let building_pos = entity_pos(world, building);
    world
        .entities
        .get_mut(building)
        .expect("building is live")
        .building
        .as_mut()
        .expect("building state")
        .garrison
        .push(unit_id);
    let unit = world.entities.get_mut(unit_id).expect("unit is live");
    unit.pos = building_pos;
    unit.unit.as_mut().expect("unit state").garrisoned = Some(building);
}

fn fired_events(events: &[SimEvent]) -> Vec<(Pos, Pos, u8)> {
    events
        .iter()
        .filter_map(|event| match event {
            SimEvent::ProjectileFired { from, to, kind } => Some((*from, *to, *kind)),
            _ => None,
        })
        .collect()
}

fn dealt(events: &[SimEvent], target: EntityId) -> i32 {
    events
        .iter()
        .filter_map(|event| match event {
            SimEvent::Dealt {
                target: id, amount, ..
            } if *id == target => Some(*amount),
            _ => None,
        })
        .sum()
}

#[test]
fn watchtower_fires_an_arrow_at_eight_tiles_and_not_at_nine() {
    let mut world = World::new(1);
    let tower = spawn_building(&mut world, "watchtower", P0, Tile { x: 10, y: 10 });
    let target = spawn_unit(&mut world, "levy", P1, Tile { x: 18, y: 10 });
    calm(&mut world, target);
    let tower_pos = entity_pos(&world, tower);
    let target_pos = entity_pos(&world, target);
    assert_eq!(tower_pos.dist(target_pos), 8000);

    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(
        fired_events(&events),
        vec![(tower_pos, target_pos, ProjectileKind::Arrow.code())]
    );
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Arrow);
    assert_eq!(shot.attack, 5);
    assert_eq!(shot.speed, ProjectileKind::Arrow.speed());
    assert_eq!(shot.splash_radius, ProjectileKind::Arrow.splash_radius());
    assert_eq!(shot.accuracy_permille, 1000);
    assert!(!shot.pierce);
    assert_eq!(shot.target, Some(target));
    assert_eq!(shot.owner, P0);
    assert_eq!(shot.built_from_def, entity_def(&world, tower));
    assert_ne!(
        shot.pos, tower_pos,
        "the projectile advances in the tick it is fired"
    );
    assert_eq!(shot.from, tower_pos);
    assert_eq!(shot.target_pos, target_pos);

    let before = hp(&world, target);
    let mut damage = 0;
    for _ in 0..110 {
        events.clear();
        world.step(&[], &mut events);
        damage += dealt(&events, target);
    }
    assert_eq!(damage, 5, "the levy has no pierce armor");
    assert_eq!(hp(&world, target), before - 5);

    let mut far = World::new(1);
    spawn_building(&mut far, "watchtower", P0, Tile { x: 10, y: 10 });
    let far_target = spawn_unit(&mut far, "levy", P1, Tile { x: 19, y: 10 });
    calm(&mut far, far_target);
    assert_eq!(entity_pos(&far, far_target).dist(tower_pos), 9000);
    for tick in 0..80 {
        events.clear();
        far.step(&[], &mut events);
        assert!(
            fired_events(&events).is_empty(),
            "no shot at a target 9 tiles away (tick {tick})"
        );
        assert!(far.projectiles.is_empty());
    }
}

#[test]
fn keep_fires_an_arrow_with_attack_eleven() {
    let mut world = World::new(2);
    let keep = spawn_building(&mut world, "keep", P0, Tile { x: 10, y: 10 });
    let target = spawn_unit(&mut world, "levy", P1, Tile { x: 17, y: 12 });
    calm(&mut world, target);
    let keep_pos = entity_pos(&world, keep);
    let target_pos = entity_pos(&world, target);
    assert!(keep_pos.dist(target_pos) <= 8000);

    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert_eq!(
        fired_events(&events),
        vec![(keep_pos, target_pos, ProjectileKind::Arrow.code())]
    );
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Arrow);
    assert_eq!(shot.attack, 11);
    assert_eq!(shot.target, Some(target));
    assert_eq!(shot.built_from_def, entity_def(&world, keep));
    assert_eq!(shot.from, keep_pos);
    assert_eq!(shot.target_pos, target_pos);

    let before = hp(&world, target);
    let mut damage = 0;
    for _ in 0..100 {
        events.clear();
        world.step(&[], &mut events);
        damage += dealt(&events, target);
    }
    assert_eq!(damage, 11);
    assert_eq!(hp(&world, target), before - 11);
}

#[test]
fn bombard_tower_needs_the_tech_and_then_fires_a_splashing_bullet() {
    let mut world = World::new(3);
    let tower = spawn_building(&mut world, "bombard_tower", P0, Tile { x: 10, y: 10 });
    let target = spawn_unit(&mut world, "levy", P1, Tile { x: 15, y: 10 });
    calm(&mut world, target);
    set_hp(&mut world, target, 1000);
    let tower_pos = entity_pos(&world, tower);
    let target_pos = entity_pos(&world, target);
    let bystander = spawn_unit(&mut world, "levy", P1, Tile { x: 16, y: 10 });
    calm(&mut world, bystander);
    set_hp(&mut world, bystander, 1000);
    world
        .entities
        .get_mut(bystander)
        .expect("bystander is live")
        .pos = Pos::new(target_pos.x + 450, target_pos.y);

    let mut events = Vec::new();
    for _ in 0..10 {
        events.clear();
        world.step(&[], &mut events);
        assert!(
            fired_events(&events).is_empty(),
            "tower_bombards is missing"
        );
        assert!(world.projectiles.is_empty());
    }

    research(&mut world, "tower_bombards");
    events.clear();
    world.step(&[], &mut events);
    assert_eq!(
        fired_events(&events),
        vec![(tower_pos, target_pos, ProjectileKind::Bullet.code())]
    );
    assert_eq!(world.projectiles.len(), 1);
    let shot = &world.projectiles[0];
    assert_eq!(shot.kind, ProjectileKind::Bullet);
    assert_eq!(shot.attack, 100);
    assert_eq!(shot.splash_radius, 500);
    assert_eq!(shot.speed, ProjectileKind::Bullet.speed());
    assert_eq!(shot.accuracy_permille, 1000);
    assert!(!shot.pierce);
    assert_eq!(shot.target, Some(target));
    assert_eq!(shot.owner, P0);
    assert_eq!(shot.built_from_def, entity_def(&world, tower));
    assert_ne!(
        shot.pos, tower_pos,
        "the projectile advances in the tick it is fired"
    );
    assert_eq!(shot.from, tower_pos);
    assert_eq!(shot.target_pos, target_pos);

    let mut damage = 0;
    let mut splash_damage = 0;
    for _ in 0..60 {
        events.clear();
        world.step(&[], &mut events);
        damage += dealt(&events, target);
        splash_damage += dealt(&events, bystander);
    }
    assert_eq!(damage, 100);
    assert_eq!(hp(&world, target), 900);
    assert_eq!(splash_damage, 50);
    assert_eq!(hp(&world, bystander), 950);
}

#[test]
fn garrisoned_archers_and_settlers_each_add_one_arrow() {
    for (key, expected) in [("bowman", 2usize), ("settler", 2), ("levy", 1)] {
        let mut world = World::new(4);
        let tower = spawn_building(&mut world, "watchtower", P0, Tile { x: 10, y: 10 });
        let guard = spawn_unit(&mut world, key, P0, Tile { x: 10, y: 10 });
        let target = spawn_unit(&mut world, "levy", P1, Tile { x: 17, y: 10 });
        calm(&mut world, target);
        put_in_garrison(&mut world, tower, guard);
        // A stale id in the list contributes no arrow.
        world
            .entities
            .get_mut(tower)
            .expect("tower is live")
            .building
            .as_mut()
            .expect("building state")
            .garrison
            .push(EntityId {
                index: 900,
                generation: 1,
            });
        let tower_pos = entity_pos(&world, tower);
        let target_pos = entity_pos(&world, target);
        let tower_def = entity_def(&world, tower);
        let guard_def = entity_def(&world, guard);

        let mut events = Vec::new();
        world.step(&[], &mut events);
        let fired = fired_events(&events);
        assert_eq!(fired.len(), expected, "{key} garrison");
        assert!(
            fired.iter().all(|(from, to, kind)| {
                *from == tower_pos && *to == target_pos && *kind == ProjectileKind::Arrow.code()
            }),
            "{key} arrows all come from the tower"
        );
        assert_eq!(world.projectiles.len(), expected, "{key} garrison");
        assert_eq!(world.projectiles[0].attack, 5, "{key} primary arrow");
        assert_eq!(world.projectiles[0].built_from_def, tower_def);
        for extra in &world.projectiles[1..] {
            assert_eq!(extra.kind, ProjectileKind::Arrow, "{key} extra arrow");
            assert_eq!(extra.attack, 4, "{key} extra arrow");
            assert_eq!(extra.speed, ProjectileKind::Arrow.speed());
            assert_eq!(extra.splash_radius, ProjectileKind::Arrow.splash_radius());
            assert_eq!(extra.accuracy_permille, 1000);
            assert!(!extra.pierce);
            assert_eq!(extra.target, Some(target));
            assert_eq!(extra.owner, P0);
            assert_eq!(extra.built_from_def, guard_def);
            assert_ne!(
                extra.pos, tower_pos,
                "{key} extra arrow advances in the firing tick"
            );
            assert_eq!(extra.from, tower_pos);
            assert_eq!(extra.target_pos, target_pos);
        }
    }
}

#[test]
fn watchtower_reloads_every_forty_ticks() {
    let mut world = World::new(5);
    spawn_building(&mut world, "watchtower", P0, Tile { x: 10, y: 10 });
    let target = spawn_unit(&mut world, "levy", P1, Tile { x: 18, y: 10 });
    calm(&mut world, target);
    set_hp(&mut world, target, 100_000);

    let mut fired_ticks = Vec::new();
    let mut events = Vec::new();
    for tick in 0..=120u32 {
        events.clear();
        world.step(&[], &mut events);
        if !fired_events(&events).is_empty() {
            fired_ticks.push(tick);
        }
    }
    assert_eq!(fired_ticks, vec![0, 40, 80, 120]);
}

#[test]
fn arrow_slits_extends_watchtower_range_to_nine_tiles() {
    let mut world = World::new(6);
    let tower = spawn_building(&mut world, "watchtower", P0, Tile { x: 10, y: 10 });
    let target = spawn_unit(&mut world, "levy", P1, Tile { x: 19, y: 10 });
    calm(&mut world, target);
    let tower_def = entity_def(&world, tower);
    let range_before = {
        let def = world
            .data
            .building(tower_def)
            .expect("watchtower definition");
        world.building_stat(P0, def, Stat::RangeTiles)
    };
    assert_eq!(range_before, 8);

    let mut events = Vec::new();
    world.step(&[], &mut events);
    assert!(fired_events(&events).is_empty(), "range 8 misses 9 tiles");
    assert!(world.projectiles.is_empty());

    research(&mut world, "arrow_slits");
    let range_after = {
        let def = world
            .data
            .building(tower_def)
            .expect("watchtower definition");
        world.building_stat(P0, def, Stat::RangeTiles)
    };
    assert_eq!(range_after, 9);

    let tower_pos = entity_pos(&world, tower);
    let target_pos = entity_pos(&world, target);
    events.clear();
    world.step(&[], &mut events);
    assert_eq!(
        fired_events(&events),
        vec![(tower_pos, target_pos, ProjectileKind::Arrow.code())]
    );
    assert_eq!(world.projectiles.len(), 1);
    assert_eq!(world.projectiles[0].target, Some(target));
}
