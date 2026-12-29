//! Fairness invariants shared by generator tests and the client map demo.

use hf_core::Tile;
use hf_sim::{Map, Terrain};

use crate::placement::{flood_connected, flood_fill, land_passable};
use crate::{GeneratedMap, StartArea};

fn amphibious_passable(t: Terrain) -> bool {
    t != Terrain::Cliff
}

/// True when `from` and `to` are connected through tiles passing `passable`
/// using 8-neighbour moves.
pub fn has_path(map: &Map, from: Tile, to: Tile, passable: &dyn Fn(Terrain) -> bool) -> bool {
    if !map.in_bounds(from) || !map.in_bounds(to) {
        return false;
    }
    flood_fill(map, from, passable).contains(&to)
}

/// All `starts` lie in one 8-connected component under `passable`.
pub fn all_connected(map: &Map, starts: &[Tile], passable: &dyn Fn(Terrain) -> bool) -> bool {
    flood_connected(map, starts, passable)
}

/// Map-level connectivity: islands require amphibious BFS (shallows bridges),
/// every other map requires plain land connectivity.
pub fn map_connected(name: &str, map: &Map, centers: &[Tile]) -> bool {
    if name == "islands" {
        all_connected(map, centers, &amphibious_passable)
    } else {
        all_connected(map, centers, &land_passable)
    }
}

/// Pairwise spacing: nearest-neighbour start distances are within +-15%.
///
/// On an evenly spaced circle the chord between neighbouring starts is equal
/// for every player, while opposite pairs are naturally farther apart; the
/// invariant therefore compares each start's nearest-neighbour distance.
pub fn starts_spaced(starts: &[Tile]) -> bool {
    if starts.len() < 2 {
        return true;
    }
    let mut nearest: Vec<i64> = Vec::with_capacity(starts.len());
    for (i, a) in starts.iter().enumerate() {
        let mut best = i64::MAX;
        for (j, b) in starts.iter().enumerate() {
            if i == j {
                continue;
            }
            let dx = i64::from(a.x) - i64::from(b.x);
            let dy = i64::from(a.y) - i64::from(b.y);
            let d2 = dx * dx + dy * dy;
            best = best.min(d2);
        }
        if best == i64::MAX || best == 0 {
            return false;
        }
        nearest.push(best);
    }
    let min = *nearest.iter().min().unwrap_or(&0);
    let max = *nearest.iter().max().unwrap_or(&0);
    max * 10_000 <= min * 13_225
}

fn tree_components(trees: &[Tile]) -> Vec<usize> {
    let mut seen = vec![false; trees.len()];
    let mut sizes = Vec::new();
    for i in 0..trees.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut stack = vec![i];
        let mut size = 0;
        while let Some(k) = stack.pop() {
            size += 1;
            for j in 0..trees.len() {
                if seen[j] {
                    continue;
                }
                let dx = i32::from(trees[k].x) - i32::from(trees[j].x);
                let dy = i32::from(trees[k].y) - i32::from(trees[j].y);
                if dx.abs() <= 1 && dy.abs() <= 1 {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        sizes.push(size);
    }
    sizes
}

fn patch_count(tiles: &[Tile]) -> usize {
    let components = tree_components(tiles);
    components.iter().filter(|&&s| s >= 2).count()
}

/// Checks the exact SPEC 5.10 starting set on one `StartArea`.
pub fn validate_start(area: &StartArea) -> Result<(), String> {
    let count = |key: &str| area.nodes.iter().filter(|(k, _)| *k == key).count();
    if count("goat") != 6 {
        return Err(format!("expected 6 goats, got {}", count("goat")));
    }
    if count("tusker") != 2 {
        return Err(format!("expected 2 tuskers, got {}", count("tusker")));
    }
    if count("berry_bush") != 6 {
        return Err(format!(
            "expected 6 berry bushes, got {}",
            count("berry_bush")
        ));
    }
    let gold: Vec<Tile> = area
        .nodes
        .iter()
        .filter(|(k, _)| *k == "gold")
        .map(|(_, t)| *t)
        .collect();
    let stone: Vec<Tile> = area
        .nodes
        .iter()
        .filter(|(k, _)| *k == "stone")
        .map(|(_, t)| *t)
        .collect();
    let trees: Vec<Tile> = area
        .nodes
        .iter()
        .filter(|(k, _)| *k == "tree")
        .map(|(_, t)| *t)
        .collect();
    if gold.len() < 4 || patch_count(&gold) < 2 {
        return Err(format!("expected 2 gold patches, got {} nodes", gold.len()));
    }
    if stone.len() < 4 || patch_count(&stone) < 2 {
        return Err(format!(
            "expected 2 stone patches, got {} nodes",
            stone.len()
        ));
    }
    if trees.len() < 18 {
        return Err(format!("expected 3 woodlines, got {} trees", trees.len()));
    }
    let comps = tree_components(&trees);
    let lines = comps.iter().filter(|&&s| s >= 6).count();
    if lines < 3 {
        return Err(format!("expected 3 woodlines of 6, components {comps:?}"));
    }
    let mut unique: Vec<Tile> = Vec::new();
    for &(key, t) in &area.nodes {
        if unique.contains(&t) {
            return Err(format!("duplicate node tile {t:?} for {key}"));
        }
        unique.push(t);
        let d = i32::from(t.x)
            .abs_diff(i32::from(area.center.x))
            .max(i32::from(t.y).abs_diff(i32::from(area.center.y)));
        if d < 3 {
            return Err(format!("node {key} too close to start centre ({d})"));
        }
    }
    Ok(())
}

/// Checks every fairness invariant on a generated map.
pub fn validate(name: &str, g: &GeneratedMap) -> Result<(), String> {
    if g.starts.is_empty() || g.starts.len() > 8 {
        return Err(format!("bad start count {}", g.starts.len()));
    }
    let mut node_tiles: Vec<Tile> = Vec::new();
    for area in &g.starts {
        let terrain = g
            .map
            .terrain(area.center)
            .ok_or_else(|| "start centre out of bounds".to_owned())?;
        if !land_passable(terrain) {
            return Err(format!("start centre {terrain:?} is not land-passable"));
        }
        if name == "islands" {
            // Every island must be land-connected: all its nodes reach the centre.
            let reach = flood_fill(&g.map, area.center, &land_passable);
            for &(_, t) in &area.nodes {
                if !reach.contains(&t) {
                    return Err(format!("island node {t:?} not land-connected to start"));
                }
            }
        }
        validate_start(area)?;
        for &(key, t) in &area.nodes {
            if !g.map.in_bounds(t) {
                return Err(format!("node {key} out of bounds"));
            }
            if !g.map.terrain(t).is_some_and(land_passable) {
                return Err(format!(
                    "node {key} at {t:?} is not on land-passable terrain"
                ));
            }
            if node_tiles.contains(&t) {
                return Err(format!("node tile {t:?} used twice"));
            }
            node_tiles.push(t);
        }
    }
    for &(key, t) in &g.extra_nodes {
        if !g.map.in_bounds(t) || !g.map.terrain(t).is_some_and(land_passable) {
            return Err(format!("extra node {key} at {t:?} not on land"));
        }
    }
    let centers: Vec<Tile> = g.starts.iter().map(|a| a.center).collect();
    if !map_connected(name, &g.map, &centers) {
        return Err(format!("starts not connected on map {name}"));
    }
    if !starts_spaced(&centers) {
        return Err("start spacing outside +-15%".to_owned());
    }
    if g.relics.len() != 5 {
        return Err(format!("expected 5 relics, got {}", g.relics.len()));
    }
    let mut relics: Vec<Tile> = Vec::new();
    for &t in &g.relics {
        if !g.map.in_bounds(t) || !g.map.terrain(t).is_some_and(land_passable) {
            return Err(format!("relic at {t:?} is not on passable land"));
        }
        if relics.contains(&t) {
            return Err(format!("duplicate relic tile {t:?}"));
        }
        if centers.iter().any(|c| {
            i32::from(t.x)
                .abs_diff(i32::from(c.x))
                .max(i32::from(t.y).abs_diff(i32::from(c.y)))
                <= 8
        }) {
            return Err(format!("relic {t:?} within 8 tiles of a start"));
        }
        relics.push(t);
    }
    Ok(())
}
