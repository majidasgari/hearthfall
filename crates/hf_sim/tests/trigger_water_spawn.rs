//! Regression tests for water-layer `Effect::Spawn` placement.

use hf_data::load_default;
use hf_sim::systems::trigger::{self, Effect, Trigger};
use hf_sim::{PlayerId, Pos, SimEvent, Terrain, Tile, World};

#[rustfmt::skip]
fn world() -> World { World::new_with(42, load_default().expect("default data loads")) }

#[rustfmt::skip]
fn t(x: u16, y: u16) -> Tile { Tile { x, y } }

fn spawn_ferry(terrain: Terrain) -> (World, Tile) {
    let mut w = world();
    let tile = t(10, 10);
    assert!(w.map.set_terrain(tile, terrain));
    let ferry = w.data.unit_key("ferry").expect("ferry exists");
    w.triggers.push(Trigger {
        conditions: vec![],
        effects: vec![Effect::Spawn {
            def: ferry,
            player: 0,
            tile,
            count: 1,
        }],
        once: true,
        fired: false,
    });
    let mut events = Vec::new();
    trigger::run(&mut w, &mut events);
    assert!(events.contains(&SimEvent::TriggerFired { index: 0 }));
    (w, tile)
}

fn assert_one_ferry_at(w: &World, tile: Tile) {
    let ferry = w.data.unit_key("ferry").expect("ferry exists");
    let owner = PlayerId(0);
    let spawned: Vec<_> = w
        .entities
        .iter()
        .filter(|e| e.owner == owner && e.hp > 0 && e.unit.is_some() && e.resource.is_none())
        .collect();
    assert_eq!(spawned.len(), 1);
    let unit = spawned[0];
    assert_eq!(unit.def, ferry);
    assert_eq!(unit.pos, Pos::tile_center(tile));
}

#[test]
fn spawn_ship_on_shallows() {
    let (w, tile) = spawn_ferry(Terrain::Shallows);
    assert_one_ferry_at(&w, tile);
}

#[test]
fn spawn_ship_on_deep_water() {
    let (w, tile) = spawn_ferry(Terrain::DeepWater);
    assert_one_ferry_at(&w, tile);
}
