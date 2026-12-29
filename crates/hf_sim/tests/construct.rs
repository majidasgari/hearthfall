//! Integration tests for construction and repair (phase 08, task 7.2).

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use hf_sim::{
    BuildingState, Command, GatherPhase, Order, Resource, Route, SimEvent, UnitState, World,
};

const PLAYER: PlayerId = PlayerId(0);

fn spawn_settler(world: &mut World, tile: Tile) -> EntityId {
    let def = world.data.unit_key("settler").expect("settler definition");
    world
        .spawn_unit(def, PLAYER, Pos::tile_center(tile))
        .expect("settler spawns")
}

fn building_def(world: &World, key: &str) -> DefId {
    world.data.building_key(key).expect("building definition")
}

fn fund(world: &mut World) {
    world.players[PLAYER.index()].resources = [1_000_000; 4];
}

/// Spawns a finished hall and gives the player a large stockpile, so build and
/// repair commands are accepted.
fn spawn_hall(world: &mut World) {
    let def = building_def(world, "hall");
    world
        .spawn_building(def, PLAYER, Tile { x: 2, y: 2 })
        .expect("hall spawns");
    fund(world);
}

fn building_of(world: &World, def: DefId) -> Option<EntityId> {
    world
        .entities
        .iter()
        .find(|entity| entity.def == def && entity.building.is_some())
        .map(|entity| entity.id)
}

fn building_state(world: &World, id: EntityId) -> BuildingState {
    world
        .entities
        .get(id)
        .expect("building is alive")
        .building
        .clone()
        .expect("building state exists")
}

fn unit_state(world: &World, id: EntityId) -> UnitState {
    world
        .entities
        .get(id)
        .expect("unit is alive")
        .unit
        .clone()
        .expect("unit state exists")
}

fn hp_of(world: &World, id: EntityId) -> i32 {
    world.entities.get(id).expect("entity is alive").hp
}

fn build_cmd(units: Vec<EntityId>, def: DefId, tile: Tile) -> Command {
    Command::Build {
        units,
        def,
        tile,
        queue: false,
    }
}

fn repair_cmd(units: Vec<EntityId>, target: EntityId) -> Command {
    Command::Repair {
        units,
        target,
        queue: false,
    }
}

/// Asserts a unit was reset to idle at its current position with clean routing.
fn assert_idle(world: &World, id: EntityId) {
    let unit = unit_state(world, id);
    let pos = world.entities.get(id).expect("unit is alive").pos;
    assert_eq!(unit.order, Order::Idle);
    assert!(unit.gather.is_none());
    assert_eq!(unit.dest, pos);
    assert!(!unit.moving);
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert_eq!(unit.wait_ticks, 0);
    assert_eq!(unit.repaths, 0);
}

#[test]
fn one_builder_completes_a_barracks_on_tick_1000() {
    let mut world = World::new(1);
    spawn_hall(&mut world);
    let barracks = building_def(&world, "barracks");
    let bar_def = world
        .data
        .building(barracks)
        .expect("barracks definition")
        .clone();
    assert_eq!(bar_def.build_ticks, 1000);
    assert!(bar_def.dropoff.is_empty());

    let settler = spawn_settler(&mut world, Tile { x: 9, y: 10 });
    let mut events = Vec::new();
    // The first step applies the command and performs the first build tick.
    world.step(
        &[(
            PLAYER,
            build_cmd(vec![settler], barracks, Tile { x: 10, y: 10 }),
        )],
        &mut events,
    );
    assert!(events.is_empty(), "no completion on the first tick");
    let site = building_of(&world, barracks).expect("barracks site spawned");
    assert_eq!(hp_of(&world, site), (bar_def.hp / 10).max(1));
    let state = building_state(&world, site);
    assert_eq!(state.build_ticks_left, 999);
    assert_eq!(state.build_acc, 0);
    assert!(!state.is_complete());

    let mut built_ticks = Vec::new();
    for tick in 2..=1000u32 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built_ticks.push(tick);
        }
        let state = building_state(&world, site);
        if tick < 1000 {
            assert_eq!(
                state.build_ticks_left,
                1000 - tick,
                "one builder takes exactly one build tick per tick"
            );
            assert!(
                !state.is_complete(),
                "barracks must still be under construction on tick {tick}"
            );
        } else {
            assert_eq!(state.build_ticks_left, 0);
            assert!(state.is_complete());
        }
    }
    assert_eq!(built_ticks, vec![1000]);
    assert_eq!(hp_of(&world, site), bar_def.hp);
    assert_idle(&world, settler);
}

#[test]
fn three_builders_finish_a_barracks_on_tick_589() {
    let mut world = World::new(2);
    spawn_hall(&mut world);
    let barracks = building_def(&world, "barracks");
    let bar_def = world
        .data
        .building(barracks)
        .expect("barracks definition")
        .clone();
    let builders = vec![
        spawn_settler(&mut world, Tile { x: 9, y: 11 }),
        spawn_settler(&mut world, Tile { x: 13, y: 11 }),
        spawn_settler(&mut world, Tile { x: 11, y: 13 }),
    ];
    let mut events = Vec::new();
    // 100 + 35 * (3 - 1) = 170 build speed per tick: 1000 ticks take
    // ceil(100000 / 170) = 589 ticks, with the first tick running the command.
    world.step(
        &[(
            PLAYER,
            build_cmd(builders.clone(), barracks, Tile { x: 10, y: 10 }),
        )],
        &mut events,
    );
    let site = building_of(&world, barracks).expect("barracks site spawned");
    let state = building_state(&world, site);
    assert_eq!(
        state.build_ticks_left, 999,
        "170 speed yields one build tick"
    );
    assert_eq!(state.build_acc, 70);
    assert!(!state.is_complete());

    let mut built_ticks = Vec::new();
    for tick in 2..=589u32 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built_ticks.push(tick);
        }
        if tick == 588 {
            let state = building_state(&world, site);
            assert_eq!(state.build_ticks_left, 1);
            assert_eq!(state.build_acc, 60);
            assert!(!state.is_complete(), "not complete on tick 588");
            assert!(built_ticks.is_empty());
        }
    }
    assert_eq!(built_ticks, vec![589], "completes exactly on tick 589");
    let state = building_state(&world, site);
    assert_eq!(state.build_ticks_left, 0);
    assert_eq!(state.build_acc, 30);
    assert!(state.is_complete());
    assert_eq!(hp_of(&world, site), bar_def.hp);
    for &builder in &builders {
        assert_idle(&world, builder);
    }
}

#[test]
fn repair_restores_two_hp_per_tick_and_charges_integer_thousandths() {
    let mut world = World::new(3);
    let barracks = building_def(&world, "barracks");
    let bar_def = world
        .data
        .building(barracks)
        .expect("barracks definition")
        .clone();
    let site = world
        .spawn_building(barracks, PLAYER, Tile { x: 10, y: 10 })
        .expect("barracks spawns");
    world.entities.get_mut(site).expect("barracks is alive").hp = 500;
    world.players[PLAYER.index()].resources = [0, 1_000_000, 0, 0];
    let settler = spawn_settler(&mut world, Tile { x: 9, y: 10 });
    let per_hp = bar_def.cost.timber / i64::from(bar_def.hp);
    assert_eq!(per_hp, 133, "160_000 / 1200 rounds down");

    let mut events = Vec::new();
    world.step(&[(PLAYER, repair_cmd(vec![settler], site))], &mut events);
    assert_eq!(hp_of(&world, site), 502);
    let resources = world.player(PLAYER).expect("player exists").resources;
    assert_eq!(resources[Resource::Timber.index()], 1_000_000 - 2 * per_hp);
    assert_eq!(resources[Resource::Food.index()], 0);
    assert_eq!(resources[Resource::Gold.index()], 0);
    assert_eq!(resources[Resource::Stone.index()], 0);

    // A second tick heals another two points and charges again.
    world.step(&[], &mut events);
    assert_eq!(hp_of(&world, site), 504);
    assert_eq!(
        world.player(PLAYER).expect("player exists").resources[Resource::Timber.index()],
        1_000_000 - 4 * per_hp
    );
}

#[test]
fn repair_stops_when_the_owner_cannot_pay_and_rejects_a_full_hp_target() {
    let mut world = World::new(4);
    let barracks = building_def(&world, "barracks");
    let bar_def = world
        .data
        .building(barracks)
        .expect("barracks definition")
        .clone();
    let site = world
        .spawn_building(barracks, PLAYER, Tile { x: 10, y: 10 })
        .expect("barracks spawns");
    world.entities.get_mut(site).expect("barracks is alive").hp = 500;
    // Two hp cost 2 * (160_000 / 1200) = 266 timber; 265 is not enough.
    world.players[PLAYER.index()].resources = [0, 265, 0, 0];
    let before = world.player(PLAYER).expect("player exists").resources;
    let settler = spawn_settler(&mut world, Tile { x: 9, y: 10 });
    let mut events = Vec::new();
    world.step(&[(PLAYER, repair_cmd(vec![settler], site))], &mut events);
    assert_eq!(
        hp_of(&world, site),
        500,
        "an unaffordable repair does not heal"
    );
    assert_eq!(
        world.player(PLAYER).expect("player exists").resources,
        before,
        "an unaffordable repair charges nothing"
    );
    assert_idle(&world, settler);

    // A building already at full hp rejects a repair command outright.
    world.entities.get_mut(site).expect("barracks is alive").hp = bar_def.hp;
    fund(&mut world);
    world.step(&[(PLAYER, repair_cmd(vec![settler], site))], &mut events);
    let unit = unit_state(&world, settler);
    assert_eq!(unit.order, Order::Idle);
    assert_eq!(hp_of(&world, site), bar_def.hp);
}

#[test]
fn sawpit_completion_sends_the_builder_to_the_nearest_tree() {
    let mut world = World::new(5);
    let sawpit = building_def(&world, "sawpit");
    let sawpit_def = world
        .data
        .building(sawpit)
        .expect("sawpit definition")
        .clone();
    assert_eq!(sawpit_def.build_ticks, 700);
    assert_eq!(sawpit_def.dropoff, vec![Resource::Timber]);
    fund(&mut world);
    let tree = world.data.node_key("tree").expect("tree definition");
    let settler = spawn_settler(&mut world, Tile { x: 9, y: 10 });
    // From every tile around the 2x2 sawpit footprint the first tree is strictly
    // nearer than the second; both lie within 12 tiles.
    let near = world
        .spawn_resource(tree, Tile { x: 20, y: 10 })
        .expect("tree spawns");
    let _far = world
        .spawn_resource(tree, Tile { x: 21, y: 20 })
        .expect("tree spawns");
    let mut events = Vec::new();
    world.step(
        &[(
            PLAYER,
            build_cmd(vec![settler], sawpit, Tile { x: 10, y: 10 }),
        )],
        &mut events,
    );
    let site = building_of(&world, sawpit).expect("sawpit site spawned");
    assert_eq!(building_state(&world, site).build_ticks_left, 699);

    let mut built_ticks = Vec::new();
    for tick in 2..=700u32 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built_ticks.push(tick);
        }
    }
    assert_eq!(built_ticks, vec![700]);
    assert_eq!(hp_of(&world, site), sawpit_def.hp);
    assert_eq!(building_state(&world, site).build_ticks_left, 0);

    let tree_pos = world.entities.get(near).expect("tree is alive").pos;
    let unit = unit_state(&world, settler);
    assert_eq!(unit.order, Order::Gather { target: near });
    let gather = unit.gather.as_ref().expect("gather state exists");
    assert_eq!(gather.target, near);
    assert_eq!(gather.carrying, 0);
    assert_eq!(gather.res, Resource::Timber);
    assert_eq!(gather.phase, GatherPhase::ToNode);
    assert_eq!(unit.dest, tree_pos);
    assert!(unit.moving);
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert_eq!(unit.wait_ticks, 0);
    assert_eq!(unit.repaths, 0);
}

#[test]
fn sawpit_completion_without_a_nearby_tree_leaves_the_builder_idle() {
    let mut world = World::new(6);
    let sawpit = building_def(&world, "sawpit");
    fund(&mut world);
    let tree = world.data.node_key("tree").expect("tree definition");
    let _tree = world
        .spawn_resource(tree, Tile { x: 40, y: 40 })
        .expect("tree spawns");
    let settler = spawn_settler(&mut world, Tile { x: 9, y: 10 });
    let mut events = Vec::new();
    world.step(
        &[(
            PLAYER,
            build_cmd(vec![settler], sawpit, Tile { x: 10, y: 10 }),
        )],
        &mut events,
    );
    let site = building_of(&world, sawpit).expect("sawpit site spawned");
    let mut built_ticks = Vec::new();
    for tick in 2..=700u32 {
        events.clear();
        world.step(&[], &mut events);
        if events.contains(&SimEvent::Built { id: site }) {
            built_ticks.push(tick);
        }
    }
    assert_eq!(built_ticks, vec![700]);
    assert_idle(&world, settler);
}
