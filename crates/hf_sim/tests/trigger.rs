//! Integration tests for scenario triggers (phase 22, task 21.2).

use hf_data::load_default;
use hf_sim::Relation::{Ally, Enemy, Neutral};
use hf_sim::Resource::{Food, Gold, Stone, Timber};
use hf_sim::match_state::{GameState, VictoryCondition};
use hf_sim::systems::trigger::{self, Condition, Effect, Trigger};
use hf_sim::{DefId, EntityId, PlayerId, Pos, Relation, Resource, SimEvent, Terrain, Tile, World};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

#[rustfmt::skip]
fn world() -> World { World::new_with(42, load_default().expect("default data loads")) }

#[rustfmt::skip]
fn t(x: u16, y: u16) -> Tile { Tile { x, y } }

#[rustfmt::skip]
fn def(w: &World, key: &str) -> DefId { w.data.unit_key(key).expect("unit key exists") }

#[rustfmt::skip]
fn node(w: &World, key: &str) -> DefId { *w.data.node_ids.get(key).expect("node key exists") }

#[rustfmt::skip]
fn trig(c: Vec<Condition>, e: Vec<Effect>, once: bool) -> Trigger {
    Trigger { conditions: c, effects: e, once, fired: false }
}

#[rustfmt::skip]
fn add(w: &mut World, c: Vec<Condition>, e: Vec<Effect>, once: bool) {
    w.triggers.push(trig(c, e, once));
}

fn fire(w: &mut World) -> Vec<SimEvent> {
    let mut events = Vec::new();
    trigger::run(w, &mut events);
    events
}

#[rustfmt::skip]
fn shoot(w: &mut World, c: Vec<Condition>, e: Vec<Effect>) -> Vec<SimEvent> {
    w.triggers.push(trig(c, e, true));
    let events = fire(w);
    w.triggers.clear();
    events
}

#[rustfmt::skip]
fn expect(w: &mut World, c: Vec<Condition>, e: Vec<Effect>, out: Vec<SimEvent>) {
    assert_eq!(shoot(w, c, e), out);
}

#[rustfmt::skip]
fn fires(w: &mut World, c: Vec<Condition>, e: Vec<Effect>) { expect(w, c, e, vec![fired(0)]); }

#[rustfmt::skip]
fn ping(w: &mut World, c: Vec<Condition>, text: &str) {
    let out = shoot(w, c, vec![say(text)]);
    assert_eq!(out, vec![msg(text), fired(0)]);
}

#[rustfmt::skip]
fn silent(w: &mut World, c: Vec<Condition>) {
    assert!(shoot(w, c, vec![say("silent")]).is_empty());
}

#[rustfmt::skip]
fn msg(text: &str) -> SimEvent { SimEvent::Message { text: text.to_owned() } }

#[rustfmt::skip]
fn say(text: &str) -> Effect { Effect::Message { text: text.to_owned() } }

#[rustfmt::skip]
fn fired(index: u16) -> SimEvent { SimEvent::TriggerFired { index } }

#[rustfmt::skip]
fn timer(ticks: u32) -> Condition { Condition::Timer { ticks } }

#[rustfmt::skip]
fn flag(id: u16) -> Condition { Condition::Flag { id } }

#[rustfmt::skip]
fn set_flag(id: u16) -> Effect { Effect::SetFlag { id } }

#[rustfmt::skip]
fn res(player: u8, res: Resource, amount: i64) -> Condition {
    Condition::Resources { player, res, amount }
}

#[rustfmt::skip]
fn give(player: u8, res: Resource, amount: i64) -> Effect {
    Effect::GiveResources { player, res, amount }
}

#[rustfmt::skip]
fn area(player: u8, tile: Tile, radius: u16, count: u16) -> Condition {
    Condition::UnitsInArea { player, tile, radius, count }
}

#[rustfmt::skip]
fn destroyed(def: DefId, player: Option<u8>) -> Condition {
    Condition::ObjectDestroyed { def, player }
}

#[rustfmt::skip]
fn research(player: u8, tech: DefId) -> Condition {
    Condition::Research { player, tech }
}

#[rustfmt::skip]
fn spawn_fx(def: DefId, player: u8, tile: Tile, count: u16) -> Effect {
    Effect::Spawn { def, player, tile, count }
}

#[rustfmt::skip]
fn win_fx(player: Option<u8>) -> Effect { Effect::Win { player } }

#[rustfmt::skip]
fn diplo(a: u8, b: u8, relation: Relation) -> Effect {
    Effect::ChangeDiplomacy { a, b, relation }
}

#[rustfmt::skip]
fn win(player: Option<u8>) -> SimEvent {
    SimEvent::Victory { winner: player.map(PlayerId), condition: VictoryCondition::Conquest }
}

#[rustfmt::skip]
fn ended(player: Option<u8>) -> GameState {
    GameState::Ended { winner: player.map(PlayerId), condition: VictoryCondition::Conquest }
}

#[rustfmt::skip]
fn victories(events: &[SimEvent]) -> usize {
    events.iter().filter(|e| matches!(e, SimEvent::Victory { .. })).count()
}

#[rustfmt::skip]
fn spawn(w: &mut World, key: &str, owner: PlayerId, tile: Tile) -> EntityId {
    let unit = def(w, key);
    w.spawn_unit(unit, owner, Pos::tile_center(tile)).expect("unit spawns")
}

/// `(tile, pos)` of every live unit owned by `owner`, in entity slot order.
#[rustfmt::skip]
fn units(w: &World, owner: PlayerId) -> Vec<(Tile, Pos)> {
    w.entities.iter().filter(|e| e.owner == owner && e.hp > 0 && e.unit.is_some() && e.resource.is_none())
        .map(|e| (e.pos.tile(), e.pos)).collect()
}

#[rustfmt::skip]
fn tiles(w: &World, owner: PlayerId) -> Vec<Tile> {
    units(w, owner).into_iter().map(|(tile, _)| tile).collect()
}

#[test]
fn timer_once_non_once_and_empty_conditions() {
    let mut w = world();
    add(&mut w, vec![timer(20)], vec![say("hello")], true);
    add(&mut w, vec![timer(5)], vec![say("tick")], false);
    w.tick = 4;
    assert!(fire(&mut w).is_empty() && !w.triggers[0].fired && !w.triggers[1].fired);
    let tick = vec![msg("tick"), fired(1)];
    for at in 5..=19 {
        w.tick = at;
        assert_eq!(fire(&mut w), tick);
    }
    assert!(w.triggers[1].fired);
    let both = vec![msg("hello"), fired(0), msg("tick"), fired(1)];
    w.tick = 20;
    assert_eq!(fire(&mut w), both);
    assert!(w.triggers[0].fired);
    w.tick = 21;
    assert_eq!(fire(&mut w), tick);
    // Empty condition lists are all true; once triggers fire exactly once.
    let mut w = world();
    add(&mut w, vec![], vec![], true);
    add(&mut w, vec![], vec![say("again")], false);
    assert_eq!(fire(&mut w), vec![fired(0), msg("again"), fired(1)]);
    assert!(w.triggers[0].fired);
    assert_eq!(fire(&mut w), vec![msg("again"), fired(1)]);
    // A pre-fired once trigger is skipped entirely, even with true conditions.
    w.triggers.clear();
    let mut skipped = trig(vec![timer(0)], vec![set_flag(99)], true);
    skipped.fired = true;
    w.triggers.push(skipped);
    assert!(fire(&mut w).is_empty() && !w.flags.contains(&99));
}
#[test]
fn and_conditions_and_research() {
    let mut w = world();
    w.tick = 10;
    w.players[0].resources[Gold.index()] = 0;
    let cond = || vec![timer(10), flag(3), res(0, Gold, 100)];
    silent(&mut w, cond());
    w.flags.insert(3);
    silent(&mut w, cond());
    w.players[0].resources[Gold.index()] = 99;
    silent(&mut w, cond());
    w.players[0].resources[Gold.index()] = 100;
    ping(&mut w, cond(), "ready");
    let tech = *w.data.tech_ids.get("shoulder_packs").expect("tech exists");
    let done = || research(0, tech);
    w.players[1].techs.push(tech);
    silent(&mut w, vec![done()]);
    w.players[0].techs.push(tech);
    ping(&mut w, vec![done()], "done");
    silent(&mut w, vec![research(9, tech)]);
}
#[test]
fn object_destroyed_and_units_in_area_conditions() {
    let mut w = world();
    let footman = def(&w, "footman");
    let cond = || destroyed(footman, Some(0));
    let p0 = spawn(&mut w, "footman", P0, t(6, 5));
    silent(&mut w, vec![cond()]);
    spawn(&mut w, "footman", P1, t(5, 5)); // other owner ignored
    silent(&mut w, vec![cond()]);
    w.entities.get_mut(p0).expect("p0 alive").hp = 0; // hp 0 counts as destroyed
    ping(&mut w, vec![cond()], "dead");
    // player: None waits for every live entity of the def, any owner.
    let mut w = world();
    let a = spawn(&mut w, "footman", P0, t(4, 4));
    let b = spawn(&mut w, "footman", P1, t(5, 4));
    spawn(&mut w, "levy", P1, t(10, 10)); // unrelated def never matters
    let any = || destroyed(footman, None);
    w.entities.remove(a); // removed entities count as destroyed
    silent(&mut w, vec![any()]);
    w.entities.get_mut(b).expect("b alive").hp = 0;
    ping(&mut w, vec![any()], "gone");
    // UnitsInArea: Chebyshev radius around the centre tile, live owned units only.
    let mut w = world();
    let c = t(10, 10);
    spawn(&mut w, "footman", P0, c);
    spawn(&mut w, "footman", P0, t(12, 10)); // dx 2: boundary
    spawn(&mut w, "footman", P0, t(8, 12)); // dx -2, dy 2: boundary
    spawn(&mut w, "footman", P0, t(13, 10)); // dx 3: outside
    spawn(&mut w, "footman", P1, t(10, 11)); // other owner
    let dead = spawn(&mut w, "footman", P0, t(11, 11));
    w.entities.get_mut(dead).expect("dead unit").hp = 0;
    let hall = w.data.building_key("hall").expect("hall def");
    w.spawn_building(hall, P0, c).expect("hall spawns"); // buildings do not count
    w.spawn_resource(node(&w, "goat"), t(10, 9)).expect("goat"); // animals are resources
    ping(&mut w, vec![area(0, c, 2, 3)], "three");
    silent(&mut w, vec![area(0, c, 2, 4)]);
    silent(&mut w, vec![area(0, c, 1, 2)]);
    ping(&mut w, vec![area(0, c, 1, 1)], "near");
}
#[test]
fn resources_condition_and_give_resources_saturate() {
    let mut w = world();
    w.players[0].resources[Gold.index()] = 500;
    silent(&mut w, vec![res(0, Gold, 501)]);
    let mut fx = vec![give(1, Food, 250), give(1, Timber, -50)];
    fx.push(give(2, Stone, i64::MAX));
    let food = w.players[1].resources[Food.index()];
    let timber = w.players[1].resources[Timber.index()];
    let p0_before = w.players[0].resources;
    expect(&mut w, vec![res(0, Gold, 500)], fx, vec![fired(0)]);
    assert_eq!(w.players[1].resources[Food.index()], food + 250);
    assert_eq!(w.players[1].resources[Timber.index()], timber - 50);
    assert_eq!(w.players[2].resources[Stone.index()], i64::MAX);
    assert_eq!(w.players[0].resources, p0_before);
    // Saturation at i64::MIN and out-of-range player guards.
    w.players[3].resources[Stone.index()] = i64::MIN + 10;
    let guard = vec![give(3, Stone, -100), give(8, Food, 5), give(200, Gold, 5)];
    expect(&mut w, vec![], guard, vec![fired(0)]);
    assert_eq!(w.players[3].resources[Stone.index()], i64::MIN);
    silent(&mut w, vec![res(8, Food, 0)]);
}
#[test]
fn flag_chain_sets_flag_then_wins_before_victory_system() {
    let mut w = world();
    spawn(&mut w, "settler", P0, t(10, 10));
    add(&mut w, vec![], vec![set_flag(7)], false);
    let fx = vec![say("flag set"), win_fx(Some(1)), say("after win")];
    add(&mut w, vec![flag(7)], fx, true);
    w.tick = 20;
    let mut events = Vec::new();
    w.step(&[], &mut events);
    let mut expected = vec![fired(0), msg("flag set"), win(Some(1))];
    expected.extend([msg("after win"), fired(1)]);
    assert_eq!(events, expected);
    assert!(w.flags.contains(&7) && !w.is_running());
    assert_eq!(w.state, ended(Some(1)));
    assert_eq!(victories(&events), 1);
    // Later ticks: the non-once trigger runs again, the once Win trigger does not.
    let mut later = Vec::new();
    w.step(&[], &mut later);
    assert_eq!(later, vec![fired(0)]);
}
#[test]
fn spawn_placement_determinism_and_obstacles() {
    let mut w = world();
    let center = t(10, 11);
    spawn(&mut w, "levy", P1, center); // radius 0 occupied
    let tree = node(&w, "tree");
    w.spawn_resource(tree, t(9, 10)).expect("tree 1");
    w.spawn_resource(tree, t(10, 10)).expect("tree 2");
    let settler = def(&w, "settler");
    let fx = vec![spawn_fx(settler, 0, center, 3)];
    expect(&mut w, vec![timer(0)], fx, vec![fired(0)]);
    // Ring 1 row-major: (9,10) and (10,10) hold trees, so units take (11,10), (9,11), (11,11).
    let spots = [t(11, 10), t(9, 11), t(11, 11)].map(Pos::tile_center);
    assert_eq!(units(&w, P0), spots.map(|p| (p.tile(), p)));
    for e in w.entities.iter().filter(|e| e.owner == P0) {
        assert_eq!((e.def, e.hp), (settler, 30));
    }
    assert_eq!(units(&w, P1), vec![(center, Pos::tile_center(center))]);
    // Same setup twice produces identical placements and world checksums.
    fn scenario() -> (Vec<(Tile, Pos)>, u64) {
        let mut w = world();
        let tree = node(&w, "tree");
        for tile in [t(30, 30), t(31, 30), t(29, 29)] {
            w.spawn_resource(tree, tile).expect("tree spawns");
        }
        let footman = def(&w, "footman");
        fires(&mut w, vec![], vec![spawn_fx(footman, 2, t(30, 30), 12)]);
        (units(&w, P2), w.checksum())
    }
    let first = scenario();
    assert_eq!(first.0.len(), 12);
    assert_eq!(first, scenario());
    // Occupied, out-of-bounds and cliff tiles are skipped in ring order.
    let mut w = world();
    spawn(&mut w, "levy", P1, t(0, 0)); // radius 0 occupied
    w.map.set_terrain(t(1, 0), Terrain::Cliff);
    fires(&mut w, vec![], vec![spawn_fx(settler, 0, t(0, 0), 2)]);
    assert_eq!(tiles(&w, P0), vec![t(0, 1), t(1, 1)]);
    // A 4x4 hall at (20,20) covers the centre tile (21,21) and all of ring 1.
    let mut w = world();
    let hall = w.data.building_key("hall").expect("hall def");
    w.spawn_building(hall, P1, t(20, 20)).expect("hall");
    fires(&mut w, vec![], vec![spawn_fx(settler, 0, t(21, 21), 1)]);
    assert_eq!(tiles(&w, P0), vec![t(19, 19)]);
    // Fully blocked search area: nothing spawns, no panic or hang, still fires.
    let mut blocked = world();
    for dy in -8..=8i32 {
        for dx in -8..=8i32 {
            let tile = t((32 + dx) as u16, (32 + dy) as u16);
            blocked.map.set_terrain(tile, Terrain::DeepWater);
        }
    }
    let spawn = spawn_fx(settler, 0, t(32, 32), 5);
    expect(&mut blocked, vec![], vec![spawn], vec![fired(0)]);
    assert!(units(&blocked, P0).is_empty());
    // Invalid def and count 0 are no-ops but the trigger still fires.
    let mut w = world();
    fires(&mut w, vec![], vec![spawn_fx(DefId(60_000), 0, t(5, 5), 3)]);
    fires(&mut w, vec![], vec![spawn_fx(settler, 0, t(5, 5), 0)]);
    assert!(units(&w, P0).is_empty());
}
#[test]
fn diplomacy_camera_win_and_lose() {
    let mut w = world();
    let spot = t(12, 34);
    assert_eq!(w.diplomacy[0][3], Enemy);
    fires(&mut w, vec![], vec![diplo(0, 3, Ally)]);
    fires(&mut w, vec![], vec![diplo(0, 1, Neutral)]);
    let fx = vec![say("look"), Effect::MoveCamera { tile: spot }];
    let out = vec![msg("look"), SimEvent::MoveCamera { tile: spot }, fired(0)];
    expect(&mut w, vec![], fx, out);
    assert_eq!((w.diplomacy[0][3], w.diplomacy[3][0]), (Ally, Ally));
    assert_eq!((w.diplomacy[0][1], w.diplomacy[1][0]), (Neutral, Neutral));
    let before = w.diplomacy;
    let bad = [(0, 8, Ally), (200, 3, Ally), (9, 250, Neutral)];
    let guards = bad.map(|(a, b, r)| diplo(a, b, r)).to_vec();
    expect(&mut w, vec![], guards, vec![fired(0)]);
    assert_eq!(w.diplomacy, before);
    // Win(None) defaults to P0; a later Win cannot emit a second Victory.
    let mut w = world();
    expect(
        &mut w,
        vec![],
        vec![win_fx(None)],
        vec![win(Some(0)), fired(0)],
    );
    assert_eq!(w.state, ended(Some(0)));
    add(&mut w, vec![], vec![win_fx(Some(2))], false);
    assert_eq!(fire(&mut w), vec![fired(0)]);
    assert_eq!(w.state, ended(Some(0)));
    // Lose ends the match with no winner even though victory would crown P0 at tick 20.
    let mut w = world();
    for player in &mut w.players {
        player.active = player.id == P0;
    }
    spawn(&mut w, "settler", P0, t(8, 8));
    let lose = vec![Effect::Lose { player: 0 }, say("defeat")];
    add(&mut w, vec![timer(20)], lose, true);
    w.tick = 20;
    let mut events = Vec::new();
    w.step(&[], &mut events);
    assert_eq!(events, vec![win(None), msg("defeat"), fired(0)]);
    assert_eq!(w.state, ended(None));
}
