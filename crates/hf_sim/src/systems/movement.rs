//! Straight-line unit movement toward each unit's ordered target.

use hf_core::{EntityId, Pos, facing_from_delta, isqrt};

use crate::entity::{Order, UnitState};
use crate::world::World;

/// Advances every moving unit one tick toward its ordered destination.
///
/// Units are visited in entity-slot order so the result is deterministic.
/// Entities without unit state (buildings, resources), idle units and units
/// whose definition is missing or is not a unit are left untouched.
pub fn run(world: &mut World) {
    let ids: Vec<EntityId> = world.entities.iter().map(|entity| entity.id).collect();
    for id in ids {
        step_unit(world, id);
    }
}

fn step_unit(world: &mut World, id: EntityId) {
    let Some(entity) = world.entities.get(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_ref() else {
        return;
    };
    let Order::Move { to } = unit.order else {
        return;
    };
    let Some(def) = world.data.unit(entity.def) else {
        return;
    };
    // Speeds are validated as positive multiples of 20; clamping keeps a bad
    // definition from moving a unit backwards or dividing by zero.
    let step = (def.speed / 20).max(0);
    let Some(entity) = world.entities.get_mut(id) else {
        return;
    };
    let Some(unit) = entity.unit.as_mut() else {
        return;
    };
    advance(&mut entity.pos, unit, to, step);
}

/// Moves one unit toward `to` by at most `step` position units.
fn advance(pos: &mut Pos, unit: &mut UnitState, to: Pos, step: i32) {
    let dx = i64::from(to.x) - i64::from(pos.x);
    let dy = i64::from(to.y) - i64::from(pos.y);
    // Saturating arithmetic keeps extreme (non-map-sized) positions from
    // panicking; ordinary map coordinates never reach the saturation point.
    let dist_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
    let d = isqrt(dist_sq);
    let step = i64::from(step);
    if d <= step {
        *pos = to;
        unit.order = Order::Idle;
        if d > 0 {
            unit.facing = facing_from_delta(clamp_to_i32(dx), clamp_to_i32(dy));
        }
        return;
    }
    // Here d > step >= 0, so d > 0 and the divisions below cannot trap.
    let move_x = dx.saturating_mul(step) / d;
    let move_y = dy.saturating_mul(step) / d;
    *pos = Pos::new(
        clamp_to_i32(i64::from(pos.x).saturating_add(move_x)),
        clamp_to_i32(i64::from(pos.y).saturating_add(move_y)),
    );
    unit.facing = facing_from_delta(clamp_to_i32(dx), clamp_to_i32(dy));
}

/// Narrows an i64 to an i32, saturating at the i32 bounds.
fn clamp_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::{DefId, PlayerId};

    use crate::command::Stance;
    use crate::world::World;

    fn spawn_settler(world: &mut World, pos: Pos) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler def");
        world
            .spawn_unit(def, PlayerId(0), pos)
            .expect("settler spawns")
    }

    fn order(world: &mut World, id: EntityId, order: Order) {
        world
            .entities
            .get_mut(id)
            .expect("unit is live")
            .unit
            .as_mut()
            .expect("unit state exists")
            .order = order;
    }

    fn pos_of(world: &World, id: EntityId) -> Pos {
        world.entities.get(id).expect("unit is live").pos
    }

    fn unit_of(world: &World, id: EntityId) -> UnitState {
        world
            .entities
            .get(id)
            .expect("unit is live")
            .unit
            .clone()
            .expect("unit state exists")
    }

    #[test]
    fn settler_moves_45_per_tick_east_and_keeps_move_order() {
        let mut world = World::new(1);
        let id = spawn_settler(&mut world, Pos::new(0, 0));
        let to = Pos::new(900, 0);
        order(&mut world, id, Order::Move { to });
        // Start with a non-east facing so the turn to east is observable.
        world
            .entities
            .get_mut(id)
            .expect("unit is live")
            .unit
            .as_mut()
            .expect("unit state exists")
            .facing = 5;

        run(&mut world);
        assert_eq!(pos_of(&world, id), Pos::new(45, 0));
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Move { to });
        assert_eq!(unit.facing, 0);

        run(&mut world);
        assert_eq!(pos_of(&world, id), Pos::new(90, 0));
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Move { to });
        assert_eq!(unit.facing, 0);
    }

    #[test]
    fn reaching_target_clamps_pos_sets_idle_and_faces_old_delta() {
        let mut world = World::new(2);
        let id = spawn_settler(&mut world, Pos::new(100, 100));
        let to = Pos::new(130, 130);
        order(&mut world, id, Order::Move { to });

        run(&mut world);
        assert_eq!(pos_of(&world, id), to);
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.facing, 1, "delta (30, 30) faces south-east");

        // A unit already on target still finishes the order but keeps facing.
        order(&mut world, id, Order::Move { to });
        world
            .entities
            .get_mut(id)
            .expect("unit is live")
            .unit
            .as_mut()
            .expect("unit state exists")
            .facing = 5;
        run(&mut world);
        assert_eq!(pos_of(&world, id), to);
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.facing, 5);
    }

    #[test]
    fn diagonal_move_uses_integer_formula_and_faces_southeast() {
        let mut world = World::new(3);
        let id = spawn_settler(&mut world, Pos::new(0, 0));
        let to = Pos::new(1500, 1000);
        order(&mut world, id, Order::Move { to });

        // d = isqrt(1500^2 + 1000^2) = isqrt(3_250_000) = 1802;
        // step = 900 / 20 = 45; dx' = 1500 * 45 / 1802 = 37, dy' = 1000 * 45 / 1802 = 24.
        let d = 1802i64;
        assert_eq!(isqrt(1500 * 1500 + 1000 * 1000), d);
        assert_eq!(1500 * 45 / d, 37);
        assert_eq!(1000 * 45 / d, 24);

        run(&mut world);
        assert_eq!(pos_of(&world, id), Pos::new(37, 24));
        let unit = unit_of(&world, id);
        assert_eq!(unit.order, Order::Move { to });
        assert_eq!(unit.facing, 1);

        // Second tick from (37, 24): dx = 1463, dy = 976, d = 1758,
        // dx' = 37, dy' = 24.
        let d = isqrt(1463 * 1463 + 976 * 976);
        assert_eq!(d, 1758);
        assert_eq!(1463 * 45 / d, 37);
        assert_eq!(976 * 45 / d, 24);
        run(&mut world);
        assert_eq!(pos_of(&world, id), Pos::new(74, 48));
        assert_eq!(unit_of(&world, id).facing, 1);
    }

    #[test]
    fn idle_units_and_entities_without_unit_state_are_untouched() {
        let mut world = World::new(4);
        let idle = spawn_settler(&mut world, Pos::new(10, 20));
        let hall = world.data.building_key("hall").expect("hall def");
        let plain = world
            .entities
            .insert(hall, PlayerId(0), Pos::new(300, 400), 2400);
        let hp_before = world.entities.get(plain).expect("live").hp;
        let idle_hp_before = world.entities.get(idle).expect("live").hp;

        run(&mut world);
        assert_eq!(pos_of(&world, idle), Pos::new(10, 20));
        let unit = unit_of(&world, idle);
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.facing, 0);
        assert_eq!(world.entities.get(idle).expect("live").hp, idle_hp_before);

        let entity = world.entities.get(plain).expect("building is live");
        assert!(entity.unit.is_none());
        assert_eq!(entity.pos, Pos::new(300, 400));
        assert_eq!(entity.hp, hp_before);
    }

    #[test]
    fn missing_or_non_unit_definitions_are_skipped() {
        let mut world = World::new(5);
        let hall = world.data.building_key("hall").expect("hall def");
        let non_unit = world
            .entities
            .insert(hall, PlayerId(0), Pos::new(50, 50), 600);
        let missing = world
            .entities
            .insert(DefId(55_000), PlayerId(0), Pos::new(70, 70), 10);
        let target = Pos::new(500, 500);
        for (id, facing) in [(non_unit, 2), (missing, 4)] {
            // Unit state on a non-unit or unknown definition must be ignored.
            world.entities.get_mut(id).expect("entity is live").unit = Some(UnitState {
                stance: Stance::Aggressive,
                facing,
                order: Order::Move { to: target },
            });
        }

        run(&mut world);
        for (id, facing) in [(non_unit, 2), (missing, 4)] {
            let entity = world.entities.get(id).expect("entity is live");
            let unit = entity.unit.as_ref().expect("unit state exists");
            assert_eq!(unit.order, Order::Move { to: target });
            assert_eq!(unit.facing, facing);
        }
        assert_eq!(pos_of(&world, non_unit), Pos::new(50, 50));
        assert_eq!(pos_of(&world, missing), Pos::new(70, 70));
        // One definition is a building, the other is not in the data at all.
        assert!(world.data.unit(hall).is_none());
        assert!(world.data.unit(DefId(55_000)).is_none());
    }

    #[test]
    fn identical_worlds_step_identically() {
        fn build(seed: u64) -> World {
            let mut world = World::new(seed);
            let east = spawn_settler(&mut world, Pos::new(0, 0));
            order(
                &mut world,
                east,
                Order::Move {
                    to: Pos::new(900, 0),
                },
            );
            let diagonal = spawn_settler(&mut world, Pos::new(2000, 2000));
            order(&mut world, diagonal, Order::Move { to: Pos::new(0, 0) });
            let close = spawn_settler(&mut world, Pos::new(5000, 5000));
            order(
                &mut world,
                close,
                Order::Move {
                    to: Pos::new(5020, 5010),
                },
            );
            let _idle = spawn_settler(&mut world, Pos::new(-100, 50));
            let hall = world.data.building_key("hall").expect("hall def");
            world
                .entities
                .insert(hall, PlayerId(1), Pos::new(3000, 3000), 2400);
            world
        }

        let mut a = build(77);
        let mut b = build(77);
        assert_eq!(a.checksum(), b.checksum());
        let ids: Vec<EntityId> = a.entities.iter().map(|entity| entity.id).collect();
        for tick in 0..60 {
            let mut events = Vec::new();
            a.step(&[], &mut events);
            b.step(&[], &mut events);
            assert_eq!(
                a.checksum(),
                b.checksum(),
                "checksums differ at tick {tick}"
            );
            for &id in &ids {
                let ea = a.entities.get(id).expect("a is live");
                let eb = b.entities.get(id).expect("b is live");
                assert_eq!(ea.pos, eb.pos);
                assert_eq!(ea.unit, eb.unit);
                assert_eq!(ea.hp, eb.hp);
            }
        }
        // The world really moved and settled within the 60 ticks.
        let east = a.entities.get(ids[0]).expect("east unit is live");
        assert_eq!(east.pos, Pos::new(900, 0));
        assert_eq!(east.unit.as_ref().map(|unit| unit.order), Some(Order::Idle));
        let close = a.entities.get(ids[2]).expect("close unit is live");
        assert_eq!(close.pos, Pos::new(5020, 5010));
        assert_eq!(
            close.unit.as_ref().map(|unit| unit.order),
            Some(Order::Idle)
        );
    }
}
