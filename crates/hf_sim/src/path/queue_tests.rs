//! Unit tests for `queue.rs`, loaded with `#[path]` to keep the source file under 400 lines.

use super::*;
use crate::path::astar::astar;
use hf_core::Tile;

fn e(index: u32) -> EntityId {
    EntityId {
        index,
        generation: 1,
    }
}

fn t(x: u16, y: u16) -> Tile {
    Tile { x, y }
}

fn req(entity: EntityId, start: (u16, u16), goal: (u16, u16), layer: MoveLayer) -> PathRequest {
    PathRequest {
        entity,
        start: t(start.0, start.1),
        goal: t(goal.0, goal.1),
        layer,
        player: hf_core::PlayerId(0),
    }
}

fn open_grid(w: u16, h: u16, layer: MoveLayer) -> PassGrid {
    PassGrid {
        w,
        h,
        layer,
        cell: vec![1; usize::from(w) * usize::from(h)],
    }
}

/// Processes with `step` budget per call until the queue is empty.
fn drain(queue: &mut PathQueue, grid: &PassGrid, step: u32) -> Vec<(EntityId, Vec<Tile>, bool)> {
    let mut out = Vec::new();
    let mut guard = 0;
    while !queue.is_empty() {
        queue.process(grid, step, &mut out);
        guard += 1;
        assert!(guard < 10_000, "queue did not drain");
    }
    out
}

#[test]
fn replacement_keeps_fifo_position() {
    let grid = open_grid(7, 7, MoveLayer::Land);
    let mut q = PathQueue::default();
    assert!(q.is_empty());
    q.push(req(e(1), (0, 0), (5, 0), MoveLayer::Land));
    q.push(req(e(2), (0, 0), (5, 5), MoveLayer::Land));
    q.push(req(e(3), (0, 6), (0, 0), MoveLayer::Land));
    q.push(req(e(2), (0, 0), (3, 3), MoveLayer::Land));
    assert_eq!(q.len(), 3);
    assert!(!q.is_empty());

    let mut out = Vec::new();
    q.process(&grid, u32::MAX, &mut out);
    assert!(q.is_empty());
    let order: Vec<EntityId> = out.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(order, vec![e(1), e(2), e(3)]);
    assert_eq!(out[0].1.last(), Some(&t(5, 0)));
    assert_eq!(out[1].1.last(), Some(&t(3, 3)));
    assert_eq!(out[2].1.last(), Some(&t(0, 0)));
    assert!(out.iter().all(|(_, _, complete)| *complete));
}

#[test]
fn leftover_budget_from_a_finished_search_starts_the_next() {
    let grid = open_grid(6, 6, MoveLayer::Land);
    let mut q = PathQueue::default();
    q.push(req(e(1), (0, 0), (2, 0), MoveLayer::Land));
    q.push(req(e(2), (0, 1), (2, 1), MoveLayer::Land));
    let mut out = Vec::new();
    // A two-tile path needs 3 expansions (start, middle, goal), so 4 finishes the first
    // search and leaves only 1 for the second one.
    q.process(&grid, 4, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, e(1));
    assert_eq!(out[0].1, astar(&grid, t(0, 0), t(2, 0), 0).path);
    assert!(out[0].2);
    assert_eq!(q.len(), 1);
    assert!(q.contains(e(2)));

    let rest = drain(&mut q, &grid, 100);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].0, e(2));
    assert_eq!(rest[0].1, astar(&grid, t(0, 1), t(2, 1), 0).path);
    assert!(rest[0].2);
}

#[test]
fn tiny_budget_never_solves_the_whole_queue() {
    let grid = open_grid(20, 20, MoveLayer::Land);
    let mut q = PathQueue::default();
    for i in 0..12u32 {
        q.push(req(
            e(i),
            (0, 0),
            (19, 19 - (i % 5) as u16),
            MoveLayer::Land,
        ));
    }
    let mut out = Vec::new();
    q.process(&grid, 1, &mut out);
    assert!(out.is_empty(), "one expansion cannot finish a far search");
    assert_eq!(q.len(), 12);

    q.process(&grid, 37, &mut out);
    assert!(out.len() < 12, "a tiny budget must not solve everything");
    assert!(!q.is_empty());
    // Repeated budgeted calls end with exactly the one-shot answers.
    let mut guard = 0;
    while !q.is_empty() {
        q.process(&grid, 37, &mut out);
        guard += 1;
        assert!(guard < 10_000, "queue did not drain");
    }
    assert_eq!(out.len(), 12);
    assert_eq!(q.len(), 0);
    for i in 0..12u32 {
        let (_, path, complete) = out
            .iter()
            .find(|(id, _, _)| *id == e(i))
            .expect("every entity has a result");
        assert!(complete);
        let direct = astar(&grid, t(0, 0), t(19, 19 - (i % 5) as u16), 0);
        assert_eq!(*path, direct.path);
    }
}

#[test]
fn newer_push_cancels_an_active_search() {
    let grid = open_grid(14, 14, MoveLayer::Land);
    let mut q = PathQueue::default();
    q.push(req(e(1), (0, 0), (13, 0), MoveLayer::Land));
    let mut out = Vec::new();
    q.process(&grid, 2, &mut out);
    assert!(out.is_empty());
    assert_eq!(q.len(), 1);
    assert!(q.contains(e(1)));

    q.push(req(e(1), (0, 0), (0, 13), MoveLayer::Land));
    assert_eq!(q.len(), 1, "the stale active search is dropped, not kept");
    let results = drain(&mut q, &grid, 50);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, e(1));
    assert_eq!(results[0].1.last(), Some(&t(0, 13)));
    assert!(results[0].2);
    assert_eq!(results[0].1, astar(&grid, t(0, 0), t(0, 13), 0).path);
}

#[test]
fn start_equals_goal_finishes_without_expansions() {
    let grid = open_grid(5, 5, MoveLayer::Land);
    let mut q = PathQueue::default();
    q.push(req(e(1), (2, 2), (2, 2), MoveLayer::Land));
    q.push(req(e(2), (1, 1), (4, 4), MoveLayer::Land));
    let mut out = Vec::new();
    q.process(&grid, 3, &mut out);
    assert_eq!(
        out.len(),
        1,
        "the second request needed more than the remaining budget"
    );
    assert_eq!(out[0], (e(1), Vec::new(), true));
    assert_eq!(q.len(), 1);

    // A blocked start emits an incomplete empty result without consuming any budget.
    let mut blocked = grid.clone();
    blocked.set(t(1, 1), false);
    blocked.set(t(2, 2), false);
    let mut q = PathQueue::default();
    q.push(req(e(3), (1, 1), (4, 4), MoveLayer::Land));
    q.push(req(e(4), (2, 2), (4, 4), MoveLayer::Land));
    let mut out = Vec::new();
    q.process(&blocked, 1, &mut out);
    assert_eq!(
        out,
        vec![(e(3), Vec::new(), false), (e(4), Vec::new(), false)]
    );
    assert!(q.is_empty());
}

#[test]
fn zero_budget_does_nothing() {
    let grid = open_grid(4, 4, MoveLayer::Land);
    let mut q = PathQueue::default();
    q.push(req(e(1), (0, 0), (3, 3), MoveLayer::Land));
    let mut out = Vec::new();
    q.process(&grid, 0, &mut out);
    assert!(out.is_empty());
    assert_eq!(q.len(), 1);
    assert_eq!(q.layers(), vec![MoveLayer::Land]);

    let mut blocked = grid.clone();
    blocked.set(t(0, 0), false);
    q.process(&blocked, 0, &mut out);
    assert!(
        out.is_empty(),
        "a blocked start is not reported with a zero budget"
    );
    assert_eq!(q.len(), 1);
}

#[test]
fn layers_are_filtered_and_listed_sorted() {
    let land = open_grid(6, 6, MoveLayer::Land);
    let water = open_grid(6, 6, MoveLayer::Water);
    let amphibious = open_grid(6, 6, MoveLayer::Amphibious);
    let mut q = PathQueue::default();
    q.push(req(e(1), (0, 0), (5, 0), MoveLayer::Land));
    q.push(req(e(2), (0, 1), (5, 1), MoveLayer::Water));
    q.push(req(e(3), (0, 2), (5, 2), MoveLayer::Land));
    q.push(req(e(4), (0, 3), (5, 3), MoveLayer::Amphibious));
    q.push(req(e(5), (0, 4), (5, 4), MoveLayer::Water));
    assert_eq!(
        q.layers(),
        vec![MoveLayer::Land, MoveLayer::Water, MoveLayer::Amphibious]
    );
    assert_eq!(q.len(), 5);

    let mut out = Vec::new();
    q.process(&land, 1, &mut out);
    assert!(out.is_empty());
    assert_eq!(q.len(), 5, "starting a land search cancels nothing");
    assert_eq!(
        q.layers(),
        vec![MoveLayer::Land, MoveLayer::Water, MoveLayer::Amphibious]
    );

    q.process(&water, u32::MAX, &mut out);
    let ids: Vec<EntityId> = out.iter().map(|(id, _, _)| *id).collect();
    assert_eq!(ids, vec![e(2), e(5)], "water requests run in FIFO order");
    assert_eq!(q.len(), 3, "the active land search survived the water pass");
    assert_eq!(q.layers(), vec![MoveLayer::Land, MoveLayer::Amphibious]);
    assert!(q.contains(e(1)) && q.contains(e(3)) && q.contains(e(4)));
    assert!(!q.contains(e(2)));

    q.process(&amphibious, u32::MAX, &mut out);
    assert_eq!(out.last().map(|(id, _, _)| *id), Some(e(4)));
    assert_eq!(q.layers(), vec![MoveLayer::Land]);

    let before = out.len();
    q.process(&land, u32::MAX, &mut out);
    let ids: Vec<EntityId> = out[before..].iter().map(|(id, _, _)| *id).collect();
    assert_eq!(ids, vec![e(1), e(3)]);
    assert!(q.is_empty());
}

#[test]
fn queue_round_trips_and_clears() {
    let grid = open_grid(10, 10, MoveLayer::Land);
    let mut q = PathQueue::default();
    q.push(req(e(1), (0, 0), (9, 9), MoveLayer::Land));
    q.push(req(e(2), (0, 0), (9, 0), MoveLayer::Land));
    let mut out = Vec::new();
    q.process(&grid, 3, &mut out);
    assert!(out.is_empty());
    assert_eq!(q.len(), 2);

    let bytes = postcard::to_allocvec(&q).expect("encode queue");
    let mut restored: PathQueue = postcard::from_bytes(&bytes).expect("decode queue");
    let collected = drain(&mut restored, &grid, 200);
    assert_eq!(collected.len(), 2);
    assert_eq!(collected[0].0, e(1));
    assert_eq!(collected[0].1, astar(&grid, t(0, 0), t(9, 9), 0).path);
    assert_eq!(collected[1].1, astar(&grid, t(0, 0), t(9, 0), 0).path);
    assert!(collected.iter().all(|(_, _, complete)| *complete));

    q.clear();
    assert!(q.is_empty());
    assert_eq!(q.len(), 0);
    assert!(!q.contains(e(1)));
    assert!(q.layers().is_empty());
    q.process(&grid, 100, &mut out);
    assert!(out.is_empty());
}
