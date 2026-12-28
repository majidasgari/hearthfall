//! A* search over a [`PassGrid`] with a serializable open set and deterministic tie-breaking.
//!
//! Costs are integers (`10` straight, `14` diagonal), the heuristic is octile, and diagonals
//! never cut corners. The open set is a small binary heap over a `Vec`, so the whole search
//! state serializes with serde and a search can be continued after a round trip.

use hf_core::Tile;
use serde::{Deserialize, Serialize};

use super::{DIRS, PassGrid};

/// Cost of an orthogonal step.
pub const COST_STRAIGHT: u32 = 10;
/// Cost of a diagonal step.
pub const COST_DIAGONAL: u32 = 14;

/// Octile distance between two tiles, in the same units as the step costs.
pub fn octile(a: Tile, b: Tile) -> u32 {
    let dx = u32::from(a.x.abs_diff(b.x));
    let dy = u32::from(a.y.abs_diff(b.y));
    let (lo, hi) = if dx < dy { (dx, dy) } else { (dy, dx) };
    COST_STRAIGHT * (hi - lo) + COST_DIAGONAL * lo
}

/// Status of an incremental search.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AstarStatus {
    Found,
    Partial,
    Failed,
}

/// Outcome of [`astar`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AstarResult {
    pub path: Vec<Tile>,
    pub complete: bool,
}

/// One open-set entry. Ordering: lowest `f`, then highest `g`, then lowest node index.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct OpenEntry {
    f: u32,
    g: u32,
    node: u32,
}

fn entry_better(a: &OpenEntry, b: &OpenEntry) -> bool {
    if a.f != b.f {
        a.f < b.f
    } else if a.g != b.g {
        a.g > b.g
    } else {
        a.node < b.node
    }
}

/// Deterministic binary min-heap (as ordered by [`entry_better`]) over a serializable `Vec`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct OpenHeap {
    entries: Vec<OpenEntry>,
}

impl OpenHeap {
    fn push(&mut self, entry: OpenEntry) {
        self.entries.push(entry);
        let mut at = self.entries.len() - 1;
        while at > 0 {
            let parent = (at - 1) / 2;
            if entry_better(&self.entries[at], &self.entries[parent]) {
                self.entries.swap(at, parent);
                at = parent;
            } else {
                break;
            }
        }
    }

    fn pop(&mut self) -> Option<OpenEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let last = self.entries.len() - 1;
        self.entries.swap(0, last);
        let out = self.entries.pop();
        let len = self.entries.len();
        let mut at = 0;
        loop {
            let left = 2 * at + 1;
            let right = left + 1;
            let mut best = at;
            if left < len && entry_better(&self.entries[left], &self.entries[best]) {
                best = left;
            }
            if right < len && entry_better(&self.entries[right], &self.entries[best]) {
                best = right;
            }
            if best == at {
                break;
            }
            self.entries.swap(at, best);
            at = best;
        }
        out
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum State {
    Running,
    Found,
    Failed,
}

/// Incremental A* search. Owns a copy of the grid so it can be serialized and resumed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AstarSearch {
    grid: PassGrid,
    goal: Tile,
    start_idx: u32,
    goal_idx: u32,
    /// Cost from the start per node (`u32::MAX` = not reached yet).
    g: Vec<u32>,
    /// Parent node per node; the start has `u32::MAX`.
    parent: Vec<u32>,
    /// 1 once a node has been expanded.
    closed: Vec<u8>,
    open: OpenHeap,
    /// Closest expanded node to the goal and its octile distance.
    best: u32,
    best_h: u32,
    expansions: u32,
    state: State,
}

/// Adds a small tile delta; only called where the result stays inside the grid.
fn shift(t: Tile, dx: i32, dy: i32) -> Tile {
    Tile {
        x: (i32::from(t.x) + dx) as u16,
        y: (i32::from(t.y) + dy) as u16,
    }
}

impl AstarSearch {
    /// Creates a search from `start` to `goal`.
    ///
    /// Returns `None` if `start` is not passable (out of bounds counts as blocked), even when
    /// `start == goal`. The search always runs to a terminal status; a blocked or unreachable
    /// goal simply ends as `Failed`.
    pub fn new(grid: &PassGrid, start: Tile, goal: Tile) -> Option<AstarSearch> {
        if !grid.get(start) {
            return None;
        }
        let start_idx = grid.index(start)?;
        let count = grid.cell.len();
        if start_idx >= count {
            return None;
        }
        let goal_idx = match grid.index(goal) {
            Some(i) if i < count && grid.get(goal) => i as u32,
            _ => u32::MAX,
        };
        let start_h = octile(start, goal);
        let mut g = vec![u32::MAX; count];
        g[start_idx] = 0;
        let mut open = OpenHeap::default();
        if start != goal {
            open.push(OpenEntry {
                f: start_h,
                g: 0,
                node: start_idx as u32,
            });
        }
        Some(AstarSearch {
            grid: grid.clone(),
            goal,
            start_idx: start_idx as u32,
            goal_idx,
            g,
            parent: vec![u32::MAX; count],
            closed: vec![0; count],
            open,
            best: start_idx as u32,
            best_h: start_h,
            expansions: 0,
            state: if start == goal {
                State::Found
            } else {
                State::Running
            },
        })
    }

    /// Expands at most `budget_nodes` nodes.
    ///
    /// `Found` and `Failed` are terminal and are returned again on later calls. `step(0)`
    /// expands nothing and returns `Partial` unless the search already finished. Finding the
    /// goal consumes one unit of budget (the goal node is popped and counts as processed).
    pub fn step(&mut self, budget_nodes: u32) -> AstarStatus {
        if self.state != State::Running {
            return self.status();
        }
        let mut spent = 0;
        while spent < budget_nodes {
            let Some(entry) = self.pop_valid() else {
                self.state = State::Failed;
                return AstarStatus::Failed;
            };
            let node = entry.node;
            spent += 1;
            self.expansions = self.expansions.saturating_add(1);
            if node == self.goal_idx {
                self.state = State::Found;
                return AstarStatus::Found;
            }
            self.closed[node as usize] = 1;
            let h = octile(self.tile_of(node), self.goal);
            if h < self.best_h {
                self.best_h = h;
                self.best = node;
            }
            self.relax(node);
        }
        AstarStatus::Partial
    }

    /// Start-exclusive path.
    ///
    /// Ends at the goal when the search finished `Found`, at the closest reachable expanded
    /// tile when it finished `Failed` (or the best tile so far while partial). Empty when the
    /// best tile is the start, including `start == goal`.
    pub fn take_path(self) -> Vec<Tile> {
        let target = if self.state == State::Found {
            self.goal_idx
        } else {
            self.best
        };
        let mut path = Vec::new();
        let mut cur = target;
        let mut guard = self.parent.len() + 1;
        while cur != self.start_idx && cur != u32::MAX && guard > 0 {
            guard -= 1;
            let Some(&parent) = self.parent.get(cur as usize) else {
                break;
            };
            path.push(self.tile_of(cur));
            cur = parent;
        }
        path.reverse();
        path
    }

    /// Total nodes processed so far (the path queue charges its per-tick budget with this).
    pub fn expansions(&self) -> u32 {
        self.expansions
    }

    fn status(&self) -> AstarStatus {
        match self.state {
            State::Running => AstarStatus::Partial,
            State::Found => AstarStatus::Found,
            State::Failed => AstarStatus::Failed,
        }
    }

    /// Pops the best live entry, discarding closed nodes and stale duplicate entries.
    fn pop_valid(&mut self) -> Option<OpenEntry> {
        while let Some(entry) = self.open.pop() {
            let idx = entry.node as usize;
            if self.closed.get(idx).copied().unwrap_or(1) != 0 {
                continue;
            }
            if self.g.get(idx).copied() != Some(entry.g) {
                continue;
            }
            return Some(entry);
        }
        None
    }

    fn tile_of(&self, node: u32) -> Tile {
        let w = usize::from(self.grid.w).max(1);
        let idx = node as usize;
        Tile {
            x: (idx % w) as u16,
            y: (idx / w) as u16,
        }
    }

    /// Relaxes the eight neighbours of an expanded node.
    fn relax(&mut self, node: u32) {
        let tile = self.tile_of(node);
        let base = self.g[node as usize];
        for (dir, &(dx, dy)) in DIRS.iter().enumerate() {
            let Some(nb) = self.grid.neighbour(tile, dir as u8) else {
                continue;
            };
            if !self.grid.get(nb) {
                continue;
            }
            let diagonal = dx != 0 && dy != 0;
            if diagonal
                && (!self.grid.get(shift(tile, dx, 0)) || !self.grid.get(shift(tile, 0, dy)))
            {
                continue;
            }
            let Some(nb_idx) = self.grid.index(nb) else {
                continue;
            };
            if nb_idx >= self.g.len() || self.closed[nb_idx] != 0 {
                continue;
            }
            let cost = if diagonal {
                COST_DIAGONAL
            } else {
                COST_STRAIGHT
            };
            let next_g = base.saturating_add(cost);
            if next_g < self.g[nb_idx] {
                self.g[nb_idx] = next_g;
                self.parent[nb_idx] = node;
                let f = next_g.saturating_add(octile(nb, self.goal));
                self.open.push(OpenEntry {
                    f,
                    g: next_g,
                    node: nb_idx as u32,
                });
            }
        }
    }
}

/// Runs A* from `start` to `goal`.
///
/// `budget` 0 runs to the end; otherwise the search stops after that many node expansions.
/// `start == goal` returns an empty complete path before checking passability. Otherwise a
/// non-passable start returns an empty incomplete result.
pub fn astar(grid: &PassGrid, start: Tile, goal: Tile, budget: u32) -> AstarResult {
    if start == goal {
        return AstarResult {
            path: Vec::new(),
            complete: true,
        };
    }
    let Some(mut search) = AstarSearch::new(grid, start, goal) else {
        return AstarResult {
            path: Vec::new(),
            complete: false,
        };
    };
    loop {
        let status = if budget == 0 {
            search.step(u32::MAX)
        } else {
            let remaining = budget.saturating_sub(search.expansions());
            if remaining == 0 {
                break;
            }
            search.step(remaining)
        };
        if status != AstarStatus::Partial {
            break;
        }
    }
    AstarResult {
        complete: search.state == State::Found,
        path: search.take_path(),
    }
}

#[cfg(test)]
#[path = "astar_tests.rs"]
mod tests;
