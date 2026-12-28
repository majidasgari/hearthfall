//! Unit tests for `astar.rs`, loaded with `#[path]` to keep the source file under 400 lines.

use super::*;
use crate::map::{Map, Terrain};
use crate::path::{MoveLayer, PassGrid};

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

fn block(grid: &mut PassGrid, cells: &[(u16, u16)]) {
    for &(x, y) in cells {
        grid.set(t(x, y), false);
    }
}

fn step_cost(a: Tile, b: Tile) -> u32 {
    match (a.x.abs_diff(b.x), a.y.abs_diff(b.y)) {
        (1, 0) | (0, 1) => COST_STRAIGHT,
        (1, 1) => COST_DIAGONAL,
        _ => panic!("not a neighbour step: {a:?} -> {b:?}"),
    }
}

/// Sums the cost of `start` followed by every tile in `path`.
fn path_cost(start: Tile, path: &[Tile]) -> u32 {
    let mut total = 0;
    let mut prev = start;
    for &next in path {
        total += step_cost(prev, next);
        prev = next;
    }
    total
}

/// Every step is adjacent, passable, and a diagonal never cuts a blocked corner.
fn assert_legal_path(grid: &PassGrid, start: Tile, path: &[Tile]) {
    let mut prev = start;
    for &next in path {
        let dx = i32::from(next.x) - i32::from(prev.x);
        let dy = i32::from(next.y) - i32::from(prev.y);
        assert!(dx.abs() <= 1 && dy.abs() <= 1 && (dx != 0 || dy != 0));
        assert!(grid.get(next), "path enters blocked tile {next:?}");
        if dx != 0 && dy != 0 {
            assert!(grid.get(t(next.x, prev.y)) && grid.get(t(prev.x, next.y)));
        }
        prev = next;
    }
}

/// Calls `step(budget)` until the search is terminal.
fn run_to_end(search: &mut AstarSearch, budget: u32) -> AstarStatus {
    loop {
        let status = search.step(budget);
        if status != AstarStatus::Partial {
            return status;
        }
    }
}

fn empty_fail() -> AstarResult {
    AstarResult {
        path: vec![],
        complete: false,
    }
}

#[test]
fn octile_values() {
    assert_eq!(octile(t(0, 0), t(3, 4)), 52);
    assert_eq!(octile(t(3, 4), t(0, 0)), 52);
    assert_eq!(octile(t(5, 5), t(5, 5)), 0);
    assert_eq!(octile(t(0, 0), t(1, 0)), 10);
    assert_eq!(octile(t(0, 0), t(1, 1)), 14);
    assert_eq!(octile(t(10, 20), t(13, 24)), 52);
    assert_eq!(octile(t(u16::MAX, 0), t(0, u16::MAX)), 14 * 65535);
}

#[test]
fn straight_line_costs_ten_per_tile() {
    let grid = open_grid(10, 5, MoveLayer::Land);
    let start = t(1, 2);
    let goal = t(6, 2);
    let result = astar(&grid, start, goal, 0);
    assert!(result.complete);
    assert_eq!(result.path.len(), 5);
    assert_eq!(result.path.last(), Some(&goal));
    assert_eq!(path_cost(start, &result.path), 50);
    assert_eq!(
        path_cost(start, &result.path),
        10 * result.path.len() as u32
    );
    assert_legal_path(&grid, start, &result.path);

    let vertical = astar(&grid, t(2, 0), t(2, 4), 0);
    assert!(vertical.complete);
    assert_eq!(vertical.path, vec![t(2, 1), t(2, 2), t(2, 3), t(2, 4)]);
    assert_eq!(path_cost(t(2, 0), &vertical.path), 40);
}

#[test]
fn diagonal_line_costs_fourteen_per_tile() {
    let grid = open_grid(8, 8, MoveLayer::Land);
    let start = t(1, 1);
    let goal = t(5, 5);
    let result = astar(&grid, start, goal, 0);
    assert!(result.complete);
    assert_eq!(result.path, vec![t(2, 2), t(3, 3), t(4, 4), t(5, 5)]);
    assert_eq!(result.path.len(), 4);
    assert_eq!(path_cost(start, &result.path), 56);
    assert_eq!(
        path_cost(start, &result.path),
        14 * result.path.len() as u32
    );
    assert_legal_path(&grid, start, &result.path);
}

#[test]
fn wall_with_gap_routes_through_gap() {
    let mut grid = open_grid(9, 7, MoveLayer::Land);
    block(&mut grid, &[(4, 0), (4, 1), (4, 2), (4, 4), (4, 5), (4, 6)]);
    let start = t(1, 1);
    let goal = t(7, 1);
    let result = astar(&grid, start, goal, 0);
    assert!(result.complete);
    assert_eq!(result.path.last(), Some(&goal));
    assert!(result.path.contains(&t(4, 3)), "path must use the gap");
    assert_eq!(path_cost(start, &result.path), 76);
    assert!(path_cost(start, &result.path) > octile(start, goal));
    assert_legal_path(&grid, start, &result.path);
}

#[test]
fn diagonal_corner_cutting_is_refused() {
    // One blocked orthogonal neighbour is enough to forbid the diagonal.
    let mut single = open_grid(4, 4, MoveLayer::Land);
    single.set(t(1, 0), false);
    let result = astar(&single, t(0, 0), t(1, 1), 0);
    assert!(result.complete);
    assert_eq!(result.path, vec![t(0, 1), t(1, 1)]);
    assert_eq!(path_cost(t(0, 0), &result.path), 20);
    assert_legal_path(&single, t(0, 0), &result.path);

    // Two cliffs touching diagonally leave no diagonal gap between them.
    let mut pair = open_grid(5, 5, MoveLayer::Land);
    pair.set(t(1, 1), false);
    pair.set(t(2, 2), false);
    let start = t(1, 2);
    let goal = t(2, 1);
    let result = astar(&pair, start, goal, 0);
    assert!(result.complete);
    assert!(
        result.path.len() > 1,
        "the direct diagonal would cut the cliffs"
    );
    assert_eq!(path_cost(start, &result.path), 60);
    assert_legal_path(&pair, start, &result.path);

    // Without corner cutting an open grid still uses diagonals freely.
    let open = open_grid(5, 5, MoveLayer::Land);
    let direct = astar(&open, t(1, 1), t(2, 2), 0);
    assert!(direct.complete);
    assert_eq!(direct.path, vec![t(2, 2)]);
}

#[test]
fn unreachable_island_ends_on_closest_passable_tile() {
    let mut grid = open_grid(9, 9, MoveLayer::Land);
    let goal = t(4, 4);
    let ring = [
        (3, 3),
        (4, 3),
        (5, 3),
        (3, 4),
        (5, 4),
        (3, 5),
        (4, 5),
        (5, 5),
    ];
    for (x, y) in ring {
        grid.set(t(x, y), false);
    }
    let start = t(0, 0);
    let result = astar(&grid, start, goal, 0);
    assert!(!result.complete);
    let last = *result.path.last().expect("closest tile is not the start");
    assert!(grid.get(last));
    assert_eq!(octile(last, goal), 20);
    assert_legal_path(&grid, start, &result.path);

    let mut search = AstarSearch::new(&grid, start, goal).expect("start passable");
    assert_eq!(search.step(0), AstarStatus::Partial);
    assert_eq!(search.expansions(), 0);
    assert_eq!(search.step(u32::MAX), AstarStatus::Failed);
    assert_eq!(
        search.step(1),
        AstarStatus::Failed,
        "terminal status is sticky"
    );
    assert_eq!(search.take_path(), result.path);
}

#[test]
fn blocked_goal_fails_at_the_closest_tile() {
    let mut grid = open_grid(7, 7, MoveLayer::Land);
    let goal = t(5, 5);
    grid.set(goal, false);
    let start = t(1, 1);
    let result = astar(&grid, start, goal, 0);
    assert!(!result.complete);
    assert_legal_path(&grid, start, &result.path);
    let end = *result.path.last().expect("adjacent tile is reachable");
    assert_ne!(end, goal);
    assert_eq!(octile(end, goal), 10);
    assert_eq!(path_cost(start, &result.path), octile(start, end));
}

#[test]
fn water_and_land_layers_use_their_own_passability() {
    let mut map = Map::new(8, 4, Terrain::Grass);
    for y in 0..4 {
        for x in 4..8 {
            assert!(map.set_terrain(t(x, y), Terrain::Shallows));
        }
    }
    let land = PassGrid::from_map(&map, MoveLayer::Land);
    let water = PassGrid::from_map(&map, MoveLayer::Water);
    let amphibious = PassGrid::from_map(&map, MoveLayer::Amphibious);

    // Land cannot step onto water: the goal tile is blocked, so the search ends at the shore.
    let shore = astar(&land, t(0, 1), t(5, 1), 0);
    assert!(!shore.complete);
    assert_eq!(shore.path.last(), Some(&t(3, 1)));
    assert_legal_path(&land, t(0, 1), &shore.path);
    assert!(astar(&land, t(0, 0), t(3, 0), 0).complete);

    // A ship cannot start on land, and a water goal never pulls it onto grass.
    assert!(AstarSearch::new(&water, t(0, 0), t(5, 1)).is_none());
    let no_start = astar(&water, t(0, 0), t(5, 1), 0);
    assert_eq!(no_start, empty_fail());
    let ship = astar(&water, t(5, 1), t(7, 3), 0);
    assert!(ship.complete);
    assert!(ship.path.iter().all(|&tile| water.get(tile)));
    let wrong_shore = astar(&water, t(5, 1), t(1, 1), 0);
    assert!(!wrong_shore.complete);
    assert_eq!(wrong_shore.path.last(), Some(&t(4, 1)));
    assert_legal_path(&water, t(5, 1), &wrong_shore.path);

    // Amphibious units cross the shoreline.
    let cross = astar(&amphibious, t(0, 1), t(7, 3), 0);
    assert!(cross.complete);
    assert_legal_path(&amphibious, t(0, 1), &cross.path);
}

#[test]
fn budgeted_steps_match_a_full_run() {
    let mut grid = open_grid(12, 10, MoveLayer::Land);
    block(
        &mut grid,
        &[
            (5, 0),
            (5, 1),
            (5, 2),
            (5, 3),
            (5, 4),
            (5, 6),
            (5, 7),
            (5, 8),
            (5, 9),
        ],
    );
    let start = t(1, 1);
    let goal = t(10, 8);
    let full = astar(&grid, start, goal, 0);
    assert!(full.complete);

    let mut search = AstarSearch::new(&grid, start, goal).expect("start passable");
    assert_eq!(search.expansions(), 0);
    assert_eq!(search.step(0), AstarStatus::Partial);
    assert_eq!(search.expansions(), 0);
    assert_eq!(run_to_end(&mut search, 10), AstarStatus::Found);
    let expansions = search.expansions();
    assert!(expansions > 10, "a budget of 10 must need several calls");
    assert_eq!(search.take_path(), full.path);

    // The same search split across a postcard round trip still matches the one-shot run.
    let mut paused = AstarSearch::new(&grid, start, goal).expect("start passable");
    for _ in 0..3 {
        assert_eq!(paused.step(5), AstarStatus::Partial);
    }
    assert!(paused.expansions() < expansions);
    let bytes = postcard::to_allocvec(&paused).expect("encode search");
    let mut resumed: AstarSearch = postcard::from_bytes(&bytes).expect("decode search");
    assert_eq!(resumed.expansions(), paused.expansions());
    assert_eq!(run_to_end(&mut resumed, 10), AstarStatus::Found);
    assert_eq!(
        resumed.step(0),
        AstarStatus::Found,
        "terminal status is sticky"
    );
    assert_eq!(resumed.expansions(), expansions);
    assert_eq!(resumed.take_path(), full.path);
}

#[test]
fn astar_budget_stops_early_without_completing() {
    let grid = open_grid(12, 10, MoveLayer::Land);
    let start = t(0, 0);
    let goal = t(11, 9);
    let full = astar(&grid, start, goal, 0);
    assert!(full.complete);
    let cut = astar(&grid, start, goal, 1);
    assert!(!cut.complete);
    assert!(cut.path.len() < full.path.len());
    assert_eq!(astar(&grid, start, goal, 5000), full);
}

#[test]
fn start_equals_goal_short_circuits() {
    let grid = open_grid(4, 4, MoveLayer::Land);
    let done = AstarResult {
        path: vec![],
        complete: true,
    };
    assert_eq!(astar(&grid, t(2, 2), t(2, 2), 0), done);

    // astar() agrees before checking passability...
    let mut blocked = grid.clone();
    blocked.set(t(2, 2), false);
    assert_eq!(astar(&blocked, t(2, 2), t(2, 2), 3), done);
    // ...but AstarSearch::new refuses a blocked start, even for start == goal.
    assert!(AstarSearch::new(&blocked, t(2, 2), t(2, 2)).is_none());

    let mut search = AstarSearch::new(&grid, t(2, 2), t(2, 2)).expect("passable start");
    assert_eq!(search.expansions(), 0);
    assert_eq!(search.step(1), AstarStatus::Found);
    assert_eq!(search.expansions(), 0);
    assert_eq!(search.step(0), AstarStatus::Found);
    assert_eq!(search.take_path(), Vec::<Tile>::new());
}

#[test]
fn blocked_start_is_never_passable() {
    let mut grid = open_grid(5, 5, MoveLayer::Land);
    grid.set(t(1, 1), false);
    assert!(AstarSearch::new(&grid, t(1, 1), t(3, 3)).is_none());
    assert!(AstarSearch::new(&grid, t(9, 9), t(3, 3)).is_none());
    assert_eq!(astar(&grid, t(1, 1), t(3, 3), 0), empty_fail());
    assert_eq!(astar(&grid, t(1, 1), t(3, 3), 4), empty_fail());

    let mut search = AstarSearch::new(&grid, t(0, 0), t(4, 4)).expect("start passable");
    assert_eq!(run_to_end(&mut search, 3), AstarStatus::Found);
    assert_eq!(search.step(0), AstarStatus::Found);
}

#[test]
fn identical_inputs_give_identical_paths() {
    let mut grid = open_grid(14, 9, MoveLayer::Land);
    block(
        &mut grid,
        &[
            (6, 0),
            (6, 1),
            (6, 2),
            (6, 3),
            (6, 4),
            (6, 6),
            (6, 7),
            (6, 8),
            (3, 4),
            (10, 4),
        ],
    );
    let start = t(1, 0);
    let goal = t(13, 8);
    let a = astar(&grid, start, goal, 0);
    let b = astar(&grid, start, goal, 0);
    assert!(a.complete);
    assert_eq!(a, b);
    assert_legal_path(&grid, start, &a.path);

    let mut search = AstarSearch::new(&grid, start, goal).expect("start passable");
    assert_eq!(run_to_end(&mut search, 7), AstarStatus::Found);
    assert_eq!(search.take_path(), a.path);
}
