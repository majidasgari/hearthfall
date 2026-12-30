//! Local avoidance (integer separation) and the stuck detector.

use hf_core::{EntityId, Pos, isqrt};

use crate::entity::{Order, Route};
use crate::world::World;

/// Distance (position units) below which two units push each other apart.
const SEPARATION_DISTANCE: i64 = 350;
/// Largest push one unit receives from one neighbour per tick.
const SEPARATION_MAX_PUSH: i64 = 8;
/// Distance a moving unit must cover in a tick to count as progress.
const STUCK_MIN_MOVE: i64 = 5;
/// Ticks without progress before a unit repaths.
const STUCK_WAIT_TICKS: u16 = 60;
/// Repath attempts before a unit gives up on the current trip.
const MAX_REPATHS: u8 = 4;

/// Pushes overlapping unit pairs apart (deterministic, integer, each pair once).
///
/// The grid is rebuilt from the current positions every tick in slot order. All
/// units are scanned, but a pair is separated only when at least one of its units
/// is moving, so an idle unit — in particular one that has arrived at its `dest` —
/// is never moved and keeps its exact position. A pair is handled when visiting
/// its lower `EntityId`, so each pair is applied once.
///
/// Every separated pair uses the contract push `min(8, (350 - dist) / 4)`, and
/// each moving member of the pair moves by that push; an idle member never moves.
/// On exactly the same position the lower id moves `+x` and the higher id `-x`
/// when both move. Units with a missing or non-unit definition are ignored,
/// exactly like the movement system ignores them.
pub fn separate(world: &mut World) {
    let w = usize::from(world.map.width());
    let h = usize::from(world.map.height());
    if w == 0 || h == 0 {
        world.sep_grid.clear();
        return;
    }
    let cells = w * h;
    if world.sep_grid.len() != cells {
        world.sep_grid = vec![Vec::new(); cells];
    } else {
        for cell in &mut world.sep_grid {
            cell.clear();
        }
    }
    for entity in world.entities.iter() {
        if entity.unit.is_none() || world.data.unit(entity.def).is_none() {
            continue;
        }
        if entity
            .unit
            .as_ref()
            .is_some_and(|unit| unit.garrisoned.is_some())
        {
            continue;
        }
        if let Some(index) = cell_index(entity.pos.tile(), w, h) {
            world.sep_grid[index].push(entity.id);
        }
    }

    let ids: Vec<EntityId> = world
        .entities
        .iter()
        .filter(|entity| {
            entity.unit.is_some()
                && world.data.unit(entity.def).is_some()
                && entity
                    .unit
                    .as_ref()
                    .is_some_and(|unit| unit.garrisoned.is_none())
        })
        .map(|entity| entity.id)
        .collect();
    let mut neighbours = Vec::new();
    for id in ids {
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        let Some(index) = cell_index(entity.pos.tile(), w, h) else {
            continue;
        };
        let (cx, cy) = (index % w, index / w);
        neighbours.clear();
        for ny in cy.saturating_sub(1)..=(cy + 1).min(h - 1) {
            for nx in cx.saturating_sub(1)..=(cx + 1).min(w - 1) {
                neighbours.extend_from_slice(&world.sep_grid[ny * w + nx]);
            }
        }
        for &other in &neighbours {
            if other <= id {
                continue;
            }
            let (Some(a), Some(b)) = (world.entities.get(id), world.entities.get(other)) else {
                continue;
            };
            let (Some(ua), Some(ub)) = (a.unit.as_ref(), b.unit.as_ref()) else {
                continue;
            };
            if ua.garrisoned.is_some() || ub.garrisoned.is_some() {
                continue;
            }
            let (a_moving, b_moving) = (ua.moving, ub.moving);
            if !a_moving && !b_moving {
                continue;
            }
            let (apos, bpos) = (a.pos, b.pos);
            let dx = i64::from(bpos.x) - i64::from(apos.x);
            let dy = i64::from(bpos.y) - i64::from(apos.y);
            let dist = isqrt(dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)));
            if dist >= SEPARATION_DISTANCE {
                continue;
            }
            let push = ((SEPARATION_DISTANCE - dist) / 4).min(SEPARATION_MAX_PUSH);
            if push <= 0 {
                continue;
            }
            // Lower id (`a`) moves away along -delta; the higher id along +delta.
            let (ax, ay) = if dist == 0 {
                (push, 0)
            } else {
                (-(dx * push) / dist, -(dy * push) / dist)
            };
            if a_moving {
                let next = clamp_pos(apos.x + ax as i32, apos.y + ay as i32, w, h);
                if let Some(entity) = world.entities.get_mut(id) {
                    entity.pos = next;
                }
            }
            if b_moving {
                let next = clamp_pos(bpos.x - ax as i32, bpos.y - ay as i32, w, h);
                if let Some(entity) = world.entities.get_mut(other) {
                    entity.pos = next;
                }
            }
        }
    }
}

/// Increments the stuck counter of units that barely moved; repaths at 60 and gives up at 4.
pub fn stuck(world: &mut World, starts: &[(EntityId, Pos)]) {
    for &(id, start) in starts {
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        if world.data.unit(entity.def).is_none() {
            continue;
        }
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        if !unit.moving {
            continue;
        }
        let moved = entity.pos.dist(start);
        let at_dest = entity.pos == unit.dest;
        let Some(entity) = world.entities.get_mut(id) else {
            continue;
        };
        let Some(unit) = entity.unit.as_mut() else {
            continue;
        };
        if moved < STUCK_MIN_MOVE && !at_dest {
            unit.wait_ticks = unit.wait_ticks.saturating_add(1);
            if unit.wait_ticks == STUCK_WAIT_TICKS {
                unit.wait_ticks = 0;
                unit.path.clear();
                unit.route = Route::Pending(unit.dest.tile());
                unit.repaths = unit.repaths.saturating_add(1);
                if unit.repaths >= MAX_REPATHS {
                    unit.moving = false;
                    unit.route = Route::None;
                    unit.order = Order::Idle;
                }
            }
        } else {
            unit.wait_ticks = 0;
        }
    }
}

/// `y * w + x` when the tile lies inside the map.
fn cell_index(tile: hf_core::Tile, w: usize, h: usize) -> Option<usize> {
    if usize::from(tile.x) < w && usize::from(tile.y) < h {
        Some(usize::from(tile.y) * w + usize::from(tile.x))
    } else {
        None
    }
}

/// Clamps a position into the map (`0 .. w*1000 - 1`).
fn clamp_pos(x: i32, y: i32, w: usize, h: usize) -> Pos {
    let max_x = (w as i64 * 1000 - 1) as i32;
    let max_y = (h as i64 * 1000 - 1) as i32;
    Pos::new(x.clamp(0, max_x), y.clamp(0, max_y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::PlayerId;

    use crate::command::Command;
    use crate::world::World;

    fn spawn_settlers(world: &mut World, count: usize, pos: Pos) -> Vec<EntityId> {
        let def = world.data.unit_key("settler").expect("settler def");
        (0..count)
            .map(|_| {
                world
                    .spawn_unit(def, PlayerId(0), pos)
                    .expect("settler spawns")
            })
            .collect()
    }

    #[test]
    fn moving_stacked_units_separate_and_stay_put_after_stop() {
        let mut world = World::new(6);
        let ids = spawn_settlers(&mut world, 12, Pos::new(5500, 5500));
        let to = Pos::new(11_500, 13_500);
        let mut events = Vec::new();
        // Individual orders keep one shared destination so this exercises
        // separation rather than M19 formation slot spreading.
        let commands: Vec<(PlayerId, Command)> = ids
            .iter()
            .map(|&id| {
                (
                    PlayerId(0),
                    Command::Move {
                        units: vec![id],
                        to,
                        queue: false,
                    },
                )
            })
            .collect();
        world.step(&commands, &mut events);
        for _ in 0..59 {
            world.step(&[], &mut events);
        }
        assert_eq!(world.tick, 60, "twelve settlers moved for 60 ticks");
        world.step(
            &[(PlayerId(0), Command::Stop { units: ids.clone() })],
            &mut events,
        );
        let stopped: Vec<Pos> = ids
            .iter()
            .map(|&id| world.entities.get(id).expect("live").pos)
            .collect();
        for (i, &a) in ids.iter().enumerate() {
            let pa = stopped[i];
            for (j, &b) in ids[i + 1..].iter().enumerate() {
                let pb = stopped[i + 1 + j];
                assert!(
                    pa.dist(pb) >= 300,
                    "units {a:?} and {b:?} are {} apart",
                    pa.dist(pb)
                );
            }
        }
        for &id in &ids {
            let unit = world
                .entities
                .get(id)
                .expect("live")
                .unit
                .as_ref()
                .expect("unit state");
            assert_eq!(unit.order, Order::Idle);
            assert!(!unit.moving);
        }
        for _ in 0..10 {
            world.step(&[], &mut events);
        }
        for (&id, before) in ids.iter().zip(stopped) {
            let after = world.entities.get(id).expect("live").pos;
            assert_eq!(after, before, "idle unit {id:?} moved after Stop");
        }
    }

    #[test]
    fn idle_unit_is_not_pushed_by_a_moving_neighbour() {
        let mut world = World::new(6);
        let idle_pos = Pos::new(5000, 5000);
        let idle = spawn_settlers(&mut world, 1, idle_pos)[0];
        let mover = spawn_settlers(&mut world, 1, Pos::new(5100, 5000))[0];
        world.step(
            &[(
                PlayerId(0),
                Command::Move {
                    units: vec![mover],
                    to: Pos::new(15_500, 5_000),
                    queue: false,
                },
            )],
            &mut Vec::new(),
        );
        let entity = world.entities.get(idle).expect("live");
        assert_eq!(entity.pos, idle_pos, "idle unit must not be pushed");
        let unit = entity.unit.as_ref().expect("unit state");
        assert_eq!(unit.dest, idle_pos);
        assert!(!unit.moving);
        let moved = world.entities.get(mover).expect("live").pos;
        assert_ne!(moved, Pos::new(5100, 5000), "moving unit must move");
    }

    #[test]
    fn stuck_units_repath_and_eventually_give_up() {
        let mut world = World::new(7);
        let def = world.data.unit_key("settler").expect("settler def");
        if let Some(hf_data::Def::Unit(unit)) = world.data.defs.get_mut(usize::from(def.0)) {
            unit.speed = 0;
        }
        let id = spawn_settlers(&mut world, 1, Pos::new(2500, 2500))[0];
        {
            let unit = world
                .entities
                .get_mut(id)
                .expect("live")
                .unit
                .as_mut()
                .expect("unit state");
            unit.order = Order::Move {
                to: Pos::new(9000, 9000),
            };
            unit.dest = Pos::new(9000, 9000);
            unit.moving = true;
            unit.route = Route::None;
        }
        for _ in 0..61 {
            world.step(&[], &mut Vec::new());
        }
        let unit = world
            .entities
            .get(id)
            .expect("live")
            .unit
            .clone()
            .expect("unit state");
        assert_eq!(unit.repaths, 1);
        assert!(unit.moving);
        assert!(unit.wait_ticks < STUCK_WAIT_TICKS);
        for _ in 0..183 {
            world.step(&[], &mut Vec::new());
        }
        let unit = world
            .entities
            .get(id)
            .expect("live")
            .unit
            .clone()
            .expect("unit state");
        assert!(unit.repaths >= MAX_REPATHS);
        assert!(!unit.moving);
        assert_eq!(unit.order, Order::Idle);
        assert_eq!(unit.route, Route::None);
    }
}
