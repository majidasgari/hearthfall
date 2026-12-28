//! Unit selection: click, shift-toggle, box select and point picking.
//!
//! The selection API has no atlas or frame height, so the hit point for every
//! unit is its ground anchor: `pos_to_iso(entity.pos)` mapped through the
//! camera. Both box selection and point picking use that anchor.

use std::cmp::Ordering;

use hf_core::{EntityId, MAX_SELECTION, PlayerId};
use hf_sim::{Entity, World};

use crate::camera::Camera;
use crate::iso::pos_to_iso;

/// Screen-space pick radius in pixels.
const PICK_RADIUS: f32 = 22.0;

/// The local player's selected units, in insertion order.
#[derive(Default)]
pub struct Selection {
    pub units: Vec<EntityId>,
}

impl Selection {
    /// Drops every selected id.
    pub fn clear(&mut self) {
        self.units.clear();
    }

    /// Replaces the selection with `id`, or toggles it when `shift` is held.
    pub fn click(&mut self, id: EntityId, shift: bool) {
        if !shift {
            self.units.clear();
            self.units.push(id);
            return;
        }
        match self.units.iter().position(|&selected| selected == id) {
            Some(index) => {
                self.units.remove(index);
            }
            None if self.units.len() < MAX_SELECTION => self.units.push(id),
            None => {}
        }
    }

    /// Appends every id not selected yet, in order, capped at [`MAX_SELECTION`].
    pub fn add(&mut self, ids: &[EntityId]) {
        for &id in ids {
            if self.units.len() >= MAX_SELECTION {
                break;
            }
            if !self.units.contains(&id) {
                self.units.push(id);
            }
        }
    }

    /// Drops ids that no longer resolve or no longer carry unit state.
    pub fn retain_alive(&mut self, world: &World) {
        self.units.retain(|&id| {
            world
                .entities
                .get(id)
                .is_some_and(|entity| entity.unit.is_some())
        });
    }

    /// Number of selected units.
    pub fn len(&self) -> usize {
        self.units.len()
    }

    /// True when nothing is selected.
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }
}

/// Screen anchor of an entity's ground position.
fn screen_anchor(cam: &Camera, vp: (f32, f32), entity: &Entity) -> (f32, f32) {
    let iso = pos_to_iso(entity.pos.x, entity.pos.y);
    cam.screen_of(iso, vp)
}

/// Own units whose screen anchor lies inside `rect`, sorted by screen y then id.
pub fn units_in_rect(
    world: &World,
    cam: &Camera,
    vp: (f32, f32),
    rect: (f32, f32, f32, f32),
    owner: PlayerId,
) -> Vec<EntityId> {
    let min_x = rect.0.min(rect.2);
    let max_x = rect.0.max(rect.2);
    let min_y = rect.1.min(rect.3);
    let max_y = rect.1.max(rect.3);
    let mut hits: Vec<(f32, EntityId)> = Vec::new();
    for entity in world.entities.iter() {
        if entity.owner != owner || entity.unit.is_none() {
            continue;
        }
        let (sx, sy) = screen_anchor(cam, vp, entity);
        if sx >= min_x && sx <= max_x && sy >= min_y && sy <= max_y {
            hits.push((sy, entity.id));
        }
    }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, id)| id).collect()
}

/// Nearest own unit whose screen anchor is within [`PICK_RADIUS`] px of `pt`.
pub fn unit_at_point(
    world: &World,
    cam: &Camera,
    vp: (f32, f32),
    pt: (f32, f32),
    owner: PlayerId,
) -> Option<EntityId> {
    let max_dist_sq = PICK_RADIUS * PICK_RADIUS;
    let mut best: Option<(f32, EntityId)> = None;
    for entity in world.entities.iter() {
        if entity.owner != owner || entity.unit.is_none() {
            continue;
        }
        let (sx, sy) = screen_anchor(cam, vp, entity);
        let dx = sx - pt.0;
        let dy = sy - pt.1;
        let dist_sq = dx * dx + dy * dy;
        // NaN input never matches, and infinite distances fail the radius test.
        if dist_sq.is_nan() || dist_sq > max_dist_sq {
            continue;
        }
        if let Some((best_dist, best_id)) = best {
            let ordering = dist_sq.total_cmp(&best_dist);
            if ordering == Ordering::Greater
                || (ordering == Ordering::Equal && entity.id >= best_id)
            {
                continue;
            }
        }
        best = Some((dist_sq, entity.id));
    }
    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use hf_core::{DefId, EntityId, MAX_SELECTION, PlayerId, Pos, Tile};
    use hf_sim::World;

    use super::{Selection, unit_at_point, units_in_rect};
    use crate::camera::Camera;
    use crate::iso::{pos_to_iso, tile_center_iso};

    const VIEWPORT: (f32, f32) = (1280.0, 720.0);

    /// Camera centred on the iso point of tile `(20, 20)`.
    fn camera() -> Camera {
        let iso = tile_center_iso(Tile { x: 20, y: 20 });
        Camera::new(iso.0, iso.1)
    }

    /// Screen anchor of `id` for the test camera and viewport.
    fn anchor(world: &World, cam: &Camera, id: EntityId) -> (f32, f32) {
        let entity = world.entities.get(id).expect("entity is live");
        let iso = pos_to_iso(entity.pos.x, entity.pos.y);
        cam.screen_of(iso, VIEWPORT)
    }

    fn settler_def(world: &World) -> DefId {
        world
            .data
            .unit_key("settler")
            .expect("default data has settlers")
    }

    fn spawn_at(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
        let def = settler_def(world);
        world.spawn_unit(def, owner, pos).expect("settler spawns")
    }

    fn spawn(world: &mut World, owner: PlayerId, tile: (u16, u16)) -> EntityId {
        spawn_at(
            world,
            owner,
            Pos::tile_center(Tile {
                x: tile.0,
                y: tile.1,
            }),
        )
    }

    #[test]
    fn click_replaces_toggles_and_clears() {
        let a = EntityId {
            index: 1,
            generation: 1,
        };
        let b = EntityId {
            index: 2,
            generation: 1,
        };
        let mut sel = Selection::default();
        assert!(sel.is_empty());
        assert_eq!(sel.len(), 0);

        sel.click(a, false);
        assert_eq!(sel.units, [a]);
        sel.click(b, false);
        assert_eq!(sel.units, [b], "a plain click replaces the selection");
        sel.click(a, true);
        assert_eq!(sel.units, [b, a], "shift appends to the selection");
        sel.click(b, true);
        assert_eq!(sel.units, [a], "shift removes an already selected id");
        sel.click(a, true);
        assert!(sel.is_empty());

        sel.add(&[a, b]);
        assert_eq!(sel.len(), 2);
        assert!(!sel.is_empty());
        sel.clear();
        assert_eq!(sel.len(), 0);
        assert!(sel.is_empty());
    }

    #[test]
    fn click_never_exceeds_the_selection_cap() {
        let ids: Vec<EntityId> = (0..=MAX_SELECTION as u32)
            .map(|index| EntityId {
                index,
                generation: 1,
            })
            .collect();
        let mut sel = Selection::default();
        sel.add(&ids[..MAX_SELECTION]);
        assert_eq!(sel.len(), MAX_SELECTION);
        let extra = ids[MAX_SELECTION];

        let before = sel.units.clone();
        sel.click(extra, true);
        assert_eq!(sel.units, before, "shift-click at the cap must not add");
        sel.click(ids[3], true);
        assert_eq!(sel.len(), MAX_SELECTION - 1);
        assert!(!sel.units.contains(&ids[3]), "removing at the cap works");
        sel.click(extra, true);
        assert_eq!(sel.len(), MAX_SELECTION);
        assert!(sel.units.contains(&extra));
        sel.click(ids[5], false);
        assert_eq!(
            sel.units,
            [ids[5]],
            "a plain click replaces a full selection"
        );
    }

    #[test]
    fn add_dedupes_keeps_order_and_caps_at_max() {
        let ids: Vec<EntityId> = (0..150)
            .map(|index| EntityId {
                index,
                generation: 1,
            })
            .collect();
        let mut sel = Selection::default();
        sel.add(&[ids[2], ids[1], ids[2], ids[1]]);
        assert_eq!(
            sel.units,
            [ids[2], ids[1]],
            "duplicates are skipped in order"
        );

        sel.add(&ids);
        assert_eq!(sel.len(), MAX_SELECTION, "caps at exactly 100");
        let mut expected = vec![ids[2], ids[1]];
        for &id in &ids {
            if expected.len() == MAX_SELECTION {
                break;
            }
            if !expected.contains(&id) {
                expected.push(id);
            }
        }
        assert_eq!(sel.units, expected);
        assert_eq!(sel.units[MAX_SELECTION - 1], ids[99]);
        assert!(!sel.units.contains(&ids[100]));

        let before = sel.units.clone();
        sel.add(&[ids[100], ids[149]]);
        assert_eq!(sel.units, before, "a full selection ignores further ids");
    }

    #[test]
    fn retain_alive_drops_removed_and_non_unit_entities_keeping_order() {
        let mut world = World::new(11);
        let def = settler_def(&world);
        let a = spawn(&mut world, PlayerId(0), (20, 20));
        let b = spawn(&mut world, PlayerId(0), (21, 20));
        let c = spawn(&mut world, PlayerId(0), (22, 20));
        let removed = spawn(&mut world, PlayerId(0), (23, 20));
        assert!(world.entities.remove(removed).is_some());
        let plain = world
            .entities
            .insert(def, PlayerId(0), Pos::new(24_500, 20_500), 10);
        let cleared = spawn(&mut world, PlayerId(0), (20, 21));
        world
            .entities
            .get_mut(cleared)
            .expect("cleared entity is live")
            .unit = None;

        let mut sel = Selection::default();
        sel.add(&[c, removed, plain, a, cleared, b]);
        sel.retain_alive(&world);
        assert_eq!(sel.units, [c, a, b], "live units keep their order");
    }

    #[test]
    fn box_select_returns_own_units_in_screen_order() {
        let mut world = World::new(7);
        let cam = camera();
        let owner = PlayerId(0);

        let outside = spawn(&mut world, owner, (23, 23));
        let low = spawn(&mut world, owner, (21, 20));
        let top = spawn(&mut world, owner, (20, 20));
        let tied = spawn(&mut world, owner, (20, 21));
        let enemy = spawn_at(&mut world, PlayerId(1), Pos::new(20_500, 21_000));
        let def = settler_def(&world);
        let phantom = world
            .entities
            .insert(def, owner, Pos::new(20_500, 20_500), 10);

        let mut rect = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for id in [top, low, tied] {
            let (sx, sy) = anchor(&world, &cam, id);
            rect.0 = rect.0.min(sx);
            rect.1 = rect.1.min(sy);
            rect.2 = rect.2.max(sx);
            rect.3 = rect.3.max(sy);
        }
        // The enemy unit and the unit-less phantom sit inside this rect.
        for id in [enemy, phantom] {
            let (sx, sy) = anchor(&world, &cam, id);
            assert!(
                sx >= rect.0 && sx <= rect.2 && sy >= rect.1 && sy <= rect.3,
                "test setup: entity inside the box"
            );
        }

        let got = units_in_rect(&world, &cam, VIEWPORT, rect, owner);
        assert_eq!(got, [top, low, tied], "sorted by screen y, ties by id");
        assert!(!got.contains(&outside));
        let empty = units_in_rect(&world, &cam, VIEWPORT, (0.0, 0.0, 1.0, 1.0), owner);
        assert!(empty.is_empty(), "an empty region selects nothing");
    }

    #[test]
    fn unit_at_point_picks_nearest_and_breaks_ties_by_id() {
        let mut world = World::new(7);
        let cam = camera();

        let tied_a = spawn_at(&mut world, PlayerId(0), Pos::new(20_500, 20_500));
        let _tied_b = spawn_at(&mut world, PlayerId(0), Pos::new(20_500, 20_500));
        let neighbor = spawn_at(&mut world, PlayerId(0), Pos::new(21_000, 20_000));
        let enemy = spawn(&mut world, PlayerId(1), (25, 25));

        let (tx, ty) = anchor(&world, &cam, tied_a);
        let (nx, ny) = anchor(&world, &cam, neighbor);
        let pick = |pt| unit_at_point(&world, &cam, VIEWPORT, pt, PlayerId(0));
        // Two units at one position: the tie goes to the smaller EntityId.
        assert_eq!(pick((tx, ty)), Some(tied_a));
        // The neighbor is 12 px away while the overlapping pair is 20 px away.
        let toward = (tx + 20.0, ty);
        assert_eq!(pick(toward), Some(neighbor));
        // 23 px from the neighbor leaves every own unit out of range.
        let beyond = (nx + 23.0, ny);
        assert_eq!(pick(beyond), None);
        // Other owners are never picked, even directly under the cursor.
        let (ex, ey) = anchor(&world, &cam, enemy);
        assert_eq!(pick((ex, ey)), None);
        // NaN coordinates and an empty world yield no hit.
        assert_eq!(pick((f32::NAN, f32::NAN)), None);
        let empty = World::new(7);
        assert_eq!(
            unit_at_point(&empty, &cam, VIEWPORT, (640.0, 360.0), PlayerId(0)),
            None
        );
    }
}
