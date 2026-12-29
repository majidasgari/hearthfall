//! Flow fields: one direction per tile toward a goal, built by a deterministic Dijkstra sweep.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use hf_core::{PlayerId, Tile};
use serde::{Deserialize, Serialize};

use super::astar::{COST_DIAGONAL, COST_STRAIGHT};
use super::{DIRS, MoveLayer, PassGrid};

/// A group of at least this many units heading to the same goal uses a flow field.
pub const FLOW_MIN_GROUP: usize = 8;

/// `dir` byte meaning "no direction" (blocked, unreachable, or the goal itself).
pub const NO_DIRECTION: u8 = 255;

/// Directions toward one goal for one movement layer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowField {
    pub goal: Tile,
    pub layer: MoveLayer,
    /// Owner the field was computed for; gates are passable per owner.
    pub player: PlayerId,
    /// `w * h` bytes: 0..=7 = DIRS index, 255 = no direction.
    pub dir: Vec<u8>,
    /// Grid dimensions. The closed contract lists only goal/layer/dir, but `dir_at` cannot
    /// compute `y * w + x` without the width; these two extra fields stay private.
    w: u16,
    h: u16,
}

impl FlowField {
    /// Some(DIRS index) when this tile has a direction reducing the cost to the goal;
    /// None for non-passable/unreachable tiles, out-of-bounds and the goal itself.
    pub fn dir_at(&self, t: Tile) -> Option<u8> {
        if t.x >= self.w || t.y >= self.h {
            return None;
        }
        let idx = usize::from(t.y) * usize::from(self.w) + usize::from(t.x);
        match self.dir.get(idx) {
            Some(&d) if usize::from(d) < DIRS.len() => Some(d),
            _ => None,
        }
    }

    /// Memory of the direction table (`dir.len()`).
    pub fn size_bytes(&self) -> usize {
        self.dir.len()
    }
}

fn tile_at(idx: usize, w: usize) -> Tile {
    Tile {
        x: (idx % w) as u16,
        y: (idx / w) as u16,
    }
}

/// True when both orthogonal neighbours of a diagonal step out of `from` are passable.
fn diagonal_is_clear(grid: &PassGrid, from: Tile, dx: i32, dy: i32) -> bool {
    let side_x = Tile {
        x: (i32::from(from.x) + dx) as u16,
        y: from.y,
    };
    let side_y = Tile {
        x: from.x,
        y: (i32::from(from.y) + dy) as u16,
    };
    grid.get(side_x) && grid.get(side_y)
}

fn step_cost(dx: i32, dy: i32) -> u32 {
    if dx != 0 && dy != 0 {
        COST_DIAGONAL
    } else {
        COST_STRAIGHT
    }
}

/// Dijkstra sweep outward from `goal` with 10/14 costs and no corner cutting, then one
/// direction per tile: the legal neighbour with the lowest cost to the goal (tie: lowest
/// DIRS index). Uses `grid.layer` for [`FlowField::layer`]. If the goal is not passable every
/// direction is 255.
pub fn compute(grid: &PassGrid, goal: Tile) -> FlowField {
    compute_for(grid, goal, PlayerId(0))
}

/// Like [`compute`], stamping the field with the owner whose pass grid it used.
pub fn compute_for(grid: &PassGrid, goal: Tile, player: PlayerId) -> FlowField {
    let count = usize::from(grid.w) * usize::from(grid.h);
    let mut field = FlowField {
        goal,
        layer: grid.layer,
        player,
        dir: vec![NO_DIRECTION; count],
        w: grid.w,
        h: grid.h,
    };
    let w = usize::from(grid.w);
    let Some(goal_idx) = grid.index(goal) else {
        return field;
    };
    if w == 0 || goal_idx >= count || !grid.get(goal) {
        return field;
    }

    let mut cost = vec![u32::MAX; count];
    let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
    cost[goal_idx] = 0;
    heap.push(Reverse((0, goal_idx as u32)));
    while let Some(Reverse((c, idx))) = heap.pop() {
        let i = idx as usize;
        if cost[i] != c {
            continue;
        }
        let tile = tile_at(i, w);
        for (d, &(dx, dy)) in DIRS.iter().enumerate() {
            let Some(nb) = grid.neighbour(tile, d as u8) else {
                continue;
            };
            if !grid.get(nb) {
                continue;
            }
            if dx != 0 && dy != 0 && !diagonal_is_clear(grid, tile, dx, dy) {
                continue;
            }
            let Some(nb_idx) = grid.index(nb) else {
                continue;
            };
            if nb_idx >= count {
                continue;
            }
            let next = c.saturating_add(step_cost(dx, dy));
            if next < cost[nb_idx] {
                cost[nb_idx] = next;
                heap.push(Reverse((next, nb_idx as u32)));
            }
        }
    }

    for (idx, &c) in cost.iter().enumerate() {
        if c == u32::MAX || idx == goal_idx {
            continue;
        }
        let tile = tile_at(idx, w);
        if !grid.get(tile) {
            continue;
        }
        for (d, &(dx, dy)) in DIRS.iter().enumerate() {
            let Some(nb) = grid.neighbour(tile, d as u8) else {
                continue;
            };
            if !grid.get(nb) {
                continue;
            }
            if dx != 0 && dy != 0 && !diagonal_is_clear(grid, tile, dx, dy) {
                continue;
            }
            let Some(nb_idx) = grid.index(nb) else {
                continue;
            };
            let Some(&nb_cost) = cost.get(nb_idx) else {
                continue;
            };
            if nb_cost == u32::MAX {
                continue;
            }
            if nb_cost.saturating_add(step_cost(dx, dy)) == c {
                field.dir[idx] = d as u8;
                break;
            }
        }
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Map, Terrain};
    use crate::path::astar::astar;

    fn t(x: u16, y: u16) -> Tile {
        Tile { x, y }
    }

    fn open_grid(w: u16, h: u16, layer: MoveLayer) -> PassGrid {
        PassGrid {
            w,
            h,
            layer,
            cell: vec![1; usize::from(w) * usize::from(h)],
        }
    }

    fn path_cost(start: Tile, path: &[Tile]) -> u32 {
        let mut total = 0;
        let mut prev = start;
        for &next in path {
            let dx = i32::from(next.x) - i32::from(prev.x);
            let dy = i32::from(next.y) - i32::from(prev.y);
            total += step_cost(dx, dy);
            prev = next;
        }
        total
    }

    /// Follows the field from `start`; panics if it does not reach the goal.
    fn follow(grid: &PassGrid, field: &FlowField, start: Tile) -> (Vec<Tile>, u32) {
        let limit = usize::from(grid.w) * usize::from(grid.h) + 1;
        let mut path = Vec::new();
        let mut at = start;
        let mut cost = 0;
        for _ in 0..limit {
            if at == field.goal {
                return (path, cost);
            }
            let d = field.dir_at(at).expect("tile should have a direction");
            let next = grid.neighbour(at, d).expect("direction stays in bounds");
            assert!(grid.get(next), "direction points at a blocked tile");
            let (dx, dy) = DIRS[usize::from(d)];
            if dx != 0 && dy != 0 {
                assert!(
                    grid.get(t(next.x, at.y)),
                    "flow field cuts a corner at {at:?}"
                );
                assert!(
                    grid.get(t(at.x, next.y)),
                    "flow field cuts a corner at {at:?}"
                );
            }
            cost += step_cost(dx, dy);
            path.push(next);
            at = next;
        }
        panic!("directions from {start:?} did not reach the goal");
    }

    #[test]
    fn open_map_gives_every_tile_a_direction_and_reaches_the_goal() {
        let grid = open_grid(12, 9, MoveLayer::Land);
        let goal = t(6, 4);
        let field = compute(&grid, goal);
        assert_eq!(field.goal, goal);
        assert_eq!(field.layer, MoveLayer::Land);
        assert_eq!(field.dir.len(), 12 * 9);
        assert_eq!(field.size_bytes(), 12 * 9);
        assert_eq!(field, compute(&grid, goal), "same input, same field");
        assert_eq!(field.dir_at(goal), None);
        assert_eq!(field.dir_at(t(12, 4)), None);
        assert_eq!(field.dir_at(t(0, 9)), None);

        for y in 0..9 {
            for x in 0..12 {
                let tile = t(x, y);
                if tile == goal {
                    continue;
                }
                assert!(field.dir_at(tile).is_some(), "no direction at {tile:?}");
                let (path, cost) = follow(&grid, &field, tile);
                assert!(!path.is_empty());
                assert_eq!(*path.last().unwrap(), goal);
                assert!(
                    path.len() as u32 <= cost / COST_STRAIGHT,
                    "path of {} steps costs {cost}",
                    path.len()
                );
                let optimal = astar(&grid, tile, goal, 0);
                assert!(optimal.complete);
                assert_eq!(cost, path_cost(tile, &optimal.path));
            }
        }
    }

    #[test]
    fn wall_with_gap_funnels_through_the_gap() {
        let mut grid = open_grid(11, 9, MoveLayer::Land);
        for y in 0..9 {
            if y != 4 {
                grid.set(t(5, y), false);
            }
        }
        let goal = t(9, 4);
        let field = compute(&grid, goal);
        let (path, _) = follow(&grid, &field, t(1, 1));
        assert!(
            path.contains(&t(5, 4)),
            "path must cross at the gap, got {path:?}"
        );
        assert_eq!(path.last(), Some(&goal));

        for y in [0, 2, 4, 6, 8] {
            let (path, _) = follow(&grid, &field, t(1, y));
            let crossed: Vec<Tile> = path.iter().copied().filter(|tile| tile.x == 5).collect();
            assert_eq!(crossed, vec![t(5, 4)], "tile row {y} must cross at the gap");
        }
        for y in 0..9 {
            if y != 4 {
                assert_eq!(field.dir_at(t(5, y)), None, "wall tile has no direction");
            }
        }
    }

    #[test]
    fn ship_field_never_points_onto_land() {
        let mut map = Map::new(10, 6, Terrain::Grass);
        for y in 0..6 {
            for x in 4..10 {
                assert!(map.set_terrain(t(x, y), Terrain::Shallows));
            }
        }
        let water = PassGrid::from_map(&map, MoveLayer::Water);
        let goal = t(8, 3);
        let field = compute(&water, goal);
        assert_eq!(field.layer, MoveLayer::Water);

        for y in 0..6 {
            for x in 0..10 {
                let tile = t(x, y);
                match field.dir_at(tile) {
                    Some(d) => {
                        assert!(water.get(tile), "land tile {tile:?} has a ship direction");
                        assert_eq!(field.dir_at(tile), Some(d));
                        let next = water.neighbour(tile, d).expect("direction inside the grid");
                        assert!(
                            water.get(next),
                            "ship field points onto land at {tile:?} -> {next:?}"
                        );
                    }
                    None => {
                        assert!(
                            !water.get(tile) || tile == goal,
                            "reachable water tile {tile:?} has no direction"
                        );
                    }
                }
            }
        }
        for y in 0..6 {
            for x in 4..10 {
                let (path, _) = follow(&water, &field, t(x, y));
                let end = path.last().copied().unwrap_or(t(x, y));
                assert_eq!(end, goal);
            }
        }

        // A land goal leaves every tile without a direction.
        let field = compute(&water, t(1, 1));
        assert!(field.dir.iter().all(|&d| d == NO_DIRECTION));
        assert_eq!(field.dir_at(t(8, 3)), None);
        assert_eq!(field.dir_at(t(1, 1)), None);
    }

    #[test]
    fn blocked_goal_and_out_of_bounds_goal_fail_safely() {
        let mut grid = open_grid(5, 4, MoveLayer::Amphibious);
        grid.set(t(1, 1), false);
        let goal = t(2, 2);
        let field = compute(&grid, goal);
        assert_eq!(field.layer, MoveLayer::Amphibious);
        assert_eq!(field.size_bytes(), 20);
        assert_eq!(field.dir_at(goal), None);
        assert_eq!(field.dir_at(t(1, 1)), None);
        assert_eq!(field.dir_at(t(5, 0)), None);
        assert_eq!(field.dir_at(t(0, 4)), None);
        assert_eq!(field.dir_at(t(u16::MAX, u16::MAX)), None);
        assert!(field.dir_at(t(0, 0)).is_some());
        assert_eq!(compute(&grid, goal), field);

        let blocked_goal = compute(&grid, t(1, 1));
        assert!(blocked_goal.dir.iter().all(|&d| d == NO_DIRECTION));
        assert_eq!(blocked_goal.dir_at(t(0, 0)), None);

        let outside_goal = compute(&grid, t(9, 9));
        assert!(outside_goal.dir.iter().all(|&d| d == NO_DIRECTION));
        assert_eq!(outside_goal.dir_at(t(0, 0)), None);

        let bytes = postcard::to_allocvec(&field).expect("encode field");
        let decoded: FlowField = postcard::from_bytes(&bytes).expect("decode field");
        assert_eq!(decoded, field);
        assert_eq!(decoded.dir_at(t(0, 0)), field.dir_at(t(0, 0)));
    }
}
