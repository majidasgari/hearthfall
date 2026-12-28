//! Deterministic path request queue with a per-tick node budget.
//!
//! `process` receives one layer's grid at a time, so the queue keeps one active search per
//! layer plus a single FIFO list of pending requests. Requests of the other layers are left
//! untouched for the call with their own grid.

use hf_core::{EntityId, Tile};
use serde::{Deserialize, Serialize};

use super::astar::{AstarSearch, AstarStatus};
use super::{MoveLayer, PassGrid};

/// Default number of A* node expansions allowed per tick.
pub const NODE_BUDGET_PER_TICK: u32 = 4000;

/// One entity's request for a start-exclusive tile path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathRequest {
    pub entity: EntityId,
    pub start: Tile,
    pub goal: Tile,
    pub layer: MoveLayer,
}

/// Order-preserving path request queue with incremental searches.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PathQueue {
    pending: Vec<PathRequest>,
    /// One running search per layer (at most one is created by `process` per layer).
    active: Vec<(PathRequest, AstarSearch)>,
}

impl PathQueue {
    /// Adds a request; a newer request for the same entity replaces the pending one in place.
    ///
    /// An active search for the same entity is cancelled (dropped without emitting a result),
    /// so a stale path can never be returned for a superseded order.
    pub fn push(&mut self, req: PathRequest) {
        self.active.retain(|(r, _)| r.entity != req.entity);
        if let Some(slot) = self.pending.iter_mut().find(|r| r.entity == req.entity) {
            *slot = req;
        } else {
            self.pending.push(req);
        }
    }

    /// True when nothing is pending or active.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.active.is_empty()
    }

    /// Number of pending plus active requests (one per entity).
    pub fn len(&self) -> usize {
        self.pending.len() + self.active.len()
    }

    /// Drops every pending and active request.
    pub fn clear(&mut self) {
        self.pending.clear();
        self.active.clear();
    }

    /// True when this entity has an active or pending request.
    pub fn contains(&self, entity: EntityId) -> bool {
        self.pending.iter().any(|r| r.entity == entity)
            || self.active.iter().any(|(r, _)| r.entity == entity)
    }

    /// Distinct layers among pending plus active requests, sorted ascending.
    pub fn layers(&self) -> Vec<MoveLayer> {
        let mut layers: Vec<MoveLayer> = self
            .pending
            .iter()
            .map(|r| r.layer)
            .chain(self.active.iter().map(|(r, _)| r.layer))
            .collect();
        layers.sort();
        layers.dedup();
        layers
    }

    /// Spends `budget_nodes` expansions on requests for `grid.layer`, appending results.
    ///
    /// The active search for the layer is continued first, then pending requests of the same
    /// layer start in FIFO order. Each result is `(entity, start-exclusive path, complete)`;
    /// a request whose start is blocked yields an empty incomplete path without spending
    /// budget. Requests of other layers stay pending or active for their own grid.
    pub fn process(
        &mut self,
        grid: &PassGrid,
        budget_nodes: u32,
        out: &mut Vec<(EntityId, Vec<Tile>, bool)>,
    ) {
        let mut remaining = budget_nodes;
        while remaining > 0 {
            if let Some(pos) = self.active.iter().position(|(r, _)| r.layer == grid.layer) {
                let (status, used) = {
                    let (_, search) = &mut self.active[pos];
                    let before = search.expansions();
                    let status = search.step(remaining);
                    (status, search.expansions().saturating_sub(before))
                };
                remaining = remaining.saturating_sub(used);
                if status != AstarStatus::Partial {
                    let (req, search) = self.active.remove(pos);
                    let path = search.take_path();
                    out.push((req.entity, path, status == AstarStatus::Found));
                }
                continue;
            }
            let Some(pos) = self.pending.iter().position(|r| r.layer == grid.layer) else {
                break;
            };
            let req = self.pending.remove(pos);
            match AstarSearch::new(grid, req.start, req.goal) {
                Some(search) => self.active.push((req, search)),
                None => out.push((req.entity, Vec::new(), false)),
            }
        }
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
