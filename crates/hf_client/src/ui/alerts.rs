//! Recent attack alerts and their red flash on the minimap.

use hf_core::{EntityId, PlayerId, Pos};
use hf_sim::{SimEvent, World};
use macroquad::prelude::{Color, draw_rectangle};

use crate::camera::Camera;
use crate::render::minimap::{MARGIN, MINIMAP_SIZE};

/// Number of simulation ticks (1 s at 20 ticks/s) an alert stays visible.
const FLASH_TICKS: u32 = 20;
/// Maximum number of alerts kept; the oldest are dropped first.
const MAX_ALERTS: usize = 64;
/// Side length of the red flash square, in screen pixels.
const FLASH_SIZE: f32 = 5.0;
/// Position units per map tile (mirrors the simulation's fixed tile scale).
const POS_PER_TILE: f32 = 1000.0;

/// One attack alert: when it happened and which own entity was hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Alert {
    tick: u32,
    pos: Pos,
    target: EntityId,
}

/// Snapshot of every live entity's `(EntityId, owner, Pos)` taken before a
/// simulation step. Events whose target is removed by `death::run` during the
/// step still resolve their owner and position from here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetSnapshot {
    entries: Vec<(EntityId, PlayerId, Pos)>,
}

impl TargetSnapshot {
    /// Captures every live entity of `world`.
    pub fn capture(world: &World) -> Self {
        let entries = world
            .entities
            .iter()
            .map(|entity| (entity.id, entity.owner, entity.pos))
            .collect();
        Self { entries }
    }

    /// Owner and position of `id` at capture time, if it was alive then.
    pub fn get(&self, id: EntityId) -> Option<(PlayerId, Pos)> {
        self.entries
            .iter()
            .find_map(|(entity, owner, pos)| (*entity == id).then_some((*owner, *pos)))
    }
}

/// Recent attack alerts: simulation tick and world position of each attacked
/// own entity, newest last.
#[derive(Default)]
pub struct Alerts {
    alerts: Vec<Alert>,
    /// Map size in tiles, refreshed from the world on every push.
    map_w: u16,
    map_h: u16,
    /// Current simulation tick, set by `set_tick` (20 ticks = 1 s).
    tick: u32,
    /// Entities as they were just before the last simulation step, so fatal
    /// hits on entities removed by `death::run` still resolve.
    snapshot: TargetSnapshot,
}

impl Alerts {
    /// An empty alert list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the simulation tick used to age the flash in `draw`.
    pub fn set_tick(&mut self, tick: u32) {
        self.tick = tick;
    }

    /// Captures the world as it is before a simulation step; call this before
    /// stepping so fatal hits can be resolved after `death::run` removes their
    /// target.
    pub fn begin_tick(&mut self, world: &World) {
        self.snapshot = TargetSnapshot::capture(world);
    }

    /// Records an attack on one of `me`'s entities.
    ///
    /// Reacts to `Attacked` (melee) and `Dealt` (melee, splash and projectile
    /// hits) when the target is owned by `me`, resolving a target removed by
    /// `death::run` this tick from the pre-step snapshot.
    pub fn push_from_event(&mut self, ev: &SimEvent, world: &World, me: PlayerId) {
        self.map_w = world.map.width();
        self.map_h = world.map.height();
        if !me.is_player() {
            return;
        }
        let target = match ev {
            SimEvent::Attacked { target, .. } | SimEvent::Dealt { target, .. } => *target,
            _ => return,
        };
        let (owner, pos) = match world.entities.get(target) {
            Some(entity) => (entity.owner, entity.pos),
            None => match self.snapshot.get(target) {
                Some(found) => found,
                None => return,
            },
        };
        if owner != me {
            return;
        }
        self.push(world.tick, pos, target);
    }

    /// True when `ev` is an `Attacked` or `Dealt` event whose target belonged
    /// to `me`, including a target removed by `death::run` during the tick.
    pub fn event_hits_player(&self, ev: &SimEvent, world: &World, me: PlayerId) -> bool {
        if !me.is_player() {
            return false;
        }
        let target = match ev {
            SimEvent::Attacked { target, .. } | SimEvent::Dealt { target, .. } => *target,
            _ => return false,
        };
        let owner = match world.entities.get(target) {
            Some(entity) => entity.owner,
            None => match self.snapshot.get(target) {
                Some((owner, _)) => owner,
                None => return false,
            },
        };
        owner == me
    }

    /// Appends an alert unless it repeats the previous one, then prunes alerts
    /// older than the flash window and enforces the cap.
    fn push(&mut self, tick: u32, pos: Pos, target: EntityId) {
        if let Some(last) = self.alerts.last() {
            // A melee hit emits Attacked and Dealt for the same target in the
            // same tick; both describe one alert.
            if last.tick == tick && (last.pos == pos || last.target == target) {
                return;
            }
        }
        self.alerts
            .retain(|alert| tick.saturating_sub(alert.tick) <= FLASH_TICKS);
        if self.alerts.len() >= MAX_ALERTS {
            let excess = self.alerts.len() + 1 - MAX_ALERTS;
            self.alerts.drain(..excess);
        }
        self.alerts.push(Alert { tick, pos, target });
    }

    /// True while `alert` is at most 1 s old according to the last set tick.
    fn is_active(&self, alert: &Alert) -> bool {
        self.tick.saturating_sub(alert.tick) <= FLASH_TICKS
    }

    /// Draws the 1 s red flash for each recent alert on the minimap.
    ///
    /// The minimap box geometry matches [`crate::render::minimap::Minimap`]:
    /// a `MINIMAP_SIZE` square `MARGIN` away from the bottom-right corner.
    pub fn draw(&self, _cam: &Camera, vp: (f32, f32)) {
        if self.alerts.is_empty() || self.map_w == 0 || self.map_h == 0 {
            return;
        }
        let box_x = vp.0 - MINIMAP_SIZE - MARGIN;
        let box_y = vp.1 - MINIMAP_SIZE - MARGIN;
        let width = f32::from(self.map_w) * POS_PER_TILE;
        let height = f32::from(self.map_h) * POS_PER_TILE;
        for alert in &self.alerts {
            if !self.is_active(alert) {
                continue;
            }
            let age = self.tick.saturating_sub(alert.tick);
            // Stay visible on the last tick of the window instead of fading
            // to exactly zero at age 20.
            let alpha = 1.0 - age as f32 / (FLASH_TICKS as f32 + 1.0);
            let nx = (alert.pos.x as f32 / width).clamp(0.0, 1.0);
            let ny = (alert.pos.y as f32 / height).clamp(0.0, 1.0);
            let x = (box_x + nx * MINIMAP_SIZE - FLASH_SIZE / 2.0)
                .clamp(box_x, box_x + MINIMAP_SIZE - FLASH_SIZE);
            let y = (box_y + ny * MINIMAP_SIZE - FLASH_SIZE / 2.0)
                .clamp(box_y, box_y + MINIMAP_SIZE - FLASH_SIZE);
            draw_rectangle(
                x,
                y,
                FLASH_SIZE,
                FLASH_SIZE,
                Color::new(1.0, 0.15, 0.1, alpha),
            );
        }
    }

    /// World position of the most recent attack alert, if any.
    pub fn last_position(&self) -> Option<Pos> {
        self.alerts.last().map(|alert| alert.pos)
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{DefId, EntityId, PlayerId, Pos};
    use hf_sim::{SimEvent, World};

    use super::{Alerts, MAX_ALERTS};

    const ME: PlayerId = PlayerId(0);
    const ENEMY: PlayerId = PlayerId(1);

    fn spawn(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
        let def: DefId = world.data.unit_key(key).expect("unit def");
        world.spawn_unit(def, owner, pos).expect("spawn unit")
    }

    fn attacked(target: EntityId, by: EntityId) -> SimEvent {
        SimEvent::Attacked { target, by }
    }

    fn dealt(target: EntityId, amount: i32) -> SimEvent {
        SimEvent::Dealt {
            target,
            amount,
            by: ENEMY,
        }
    }

    #[test]
    fn attacked_own_unit_sets_the_last_position() {
        let mut world = World::new(7);
        let pos = Pos::new(1_500, 2_500);
        let mine = spawn(&mut world, "levy", ME, pos);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mut alerts = Alerts::new();
        alerts.push_from_event(&attacked(mine, foe), &world, ME);
        assert_eq!(alerts.last_position(), Some(pos));
        assert_eq!(alerts.alerts.len(), 1);
        assert_eq!(
            (alerts.map_w, alerts.map_h),
            (world.map.width(), world.map.height())
        );
    }

    #[test]
    fn enemy_and_stale_targets_are_ignored() {
        let mut world = World::new(7);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mine = spawn(&mut world, "levy", ME, Pos::new(1_000, 1_000));
        let mut alerts = Alerts::new();
        alerts.push_from_event(&attacked(foe, mine), &world, ME);
        assert_eq!(alerts.last_position(), None);
        let stale = EntityId {
            index: 999,
            generation: 0,
        };
        alerts.push_from_event(&attacked(stale, mine), &world, ME);
        assert_eq!(alerts.last_position(), None);
        assert_eq!(alerts.map_w, world.map.width());
    }

    #[test]
    fn dealt_without_an_attacker_still_alerts() {
        let mut world = World::new(7);
        let pos = Pos::new(800, 1_600);
        let mine = spawn(&mut world, "levy", ME, pos);
        let mut alerts = Alerts::new();
        alerts.push_from_event(&dealt(mine, 7), &world, ME);
        assert_eq!(alerts.last_position(), Some(pos));
        assert_eq!(alerts.alerts.len(), 1);
    }

    #[test]
    fn same_tick_same_target_is_deduped() {
        let mut world = World::new(7);
        let pos = Pos::new(1_500, 2_500);
        let mine = spawn(&mut world, "levy", ME, pos);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mut alerts = Alerts::new();
        alerts.push_from_event(&attacked(mine, foe), &world, ME);
        alerts.push_from_event(&dealt(mine, 5), &world, ME);
        assert_eq!(alerts.alerts.len(), 1);
        assert_eq!(alerts.last_position(), Some(pos));
    }

    #[test]
    fn different_targets_in_one_tick_are_separate_alerts() {
        let mut world = World::new(7);
        let first_pos = Pos::new(1_500, 2_500);
        let second_pos = Pos::new(2_500, 1_500);
        let first = spawn(&mut world, "levy", ME, first_pos);
        let second = spawn(&mut world, "levy", ME, second_pos);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mut alerts = Alerts::new();
        alerts.push_from_event(&attacked(first, foe), &world, ME);
        alerts.push_from_event(&attacked(second, foe), &world, ME);
        alerts.push_from_event(&dealt(second, 5), &world, ME);
        assert_eq!(alerts.alerts.len(), 2);
        assert_eq!(alerts.last_position(), Some(second_pos));
    }

    #[test]
    fn flash_window_is_20_ticks_and_old_alerts_are_pruned() {
        let mut world = World::new(7);
        let pos = Pos::new(1_500, 2_500);
        let mine = spawn(&mut world, "levy", ME, pos);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mut alerts = Alerts::new();
        world.tick = 40;
        alerts.push_from_event(&attacked(mine, foe), &world, ME);

        alerts.set_tick(40);
        assert!(alerts.is_active(&alerts.alerts[0]), "age 0 is active");
        alerts.set_tick(60);
        assert!(alerts.is_active(&alerts.alerts[0]), "age 20 is active");
        alerts.set_tick(61);
        assert!(!alerts.is_active(&alerts.alerts[0]), "age 21 is not active");

        // A later push drops alerts that fell out of the flash window.
        world.tick = 61;
        alerts.push_from_event(&attacked(mine, foe), &world, ME);
        assert_eq!(alerts.alerts.len(), 1);
        assert_eq!(alerts.alerts[0].tick, 61);
        assert_eq!(alerts.last_position(), Some(pos));
    }

    #[test]
    fn alert_list_is_capped_dropping_the_oldest() {
        let mut alerts = Alerts::new();
        let total = MAX_ALERTS as u32 + 5;
        for index in 0..total {
            alerts.push(
                100,
                Pos::new(index as i32 * 10, 0),
                EntityId {
                    index,
                    generation: 0,
                },
            );
        }
        assert_eq!(alerts.alerts.len(), MAX_ALERTS);
        assert_eq!(alerts.alerts.first().map(|a| a.target.index), Some(5));
        assert_eq!(
            alerts.alerts.last().map(|a| a.target.index),
            Some(total - 1)
        );
    }

    #[test]
    fn lethal_hit_on_own_unit_still_alerts_after_death_removal() {
        let mut world = World::new(7);
        let pos = Pos::new(1_500, 2_500);
        let mine = spawn(&mut world, "levy", ME, pos);
        let foe = spawn(&mut world, "levy", ENEMY, Pos::new(4_000, 5_000));
        let mut alerts = Alerts::new();
        // App::sim_tick snapshots the world before the step.
        alerts.begin_tick(&world);
        // death::run removes the unit before the client sees the tick's events.
        world.entities.remove(mine).expect("own unit removed");
        alerts.push_from_event(&attacked(mine, foe), &world, ME);
        alerts.push_from_event(&dealt(mine, 50), &world, ME);
        assert_eq!(alerts.last_position(), Some(pos));
        assert_eq!(alerts.alerts.len(), 1);
        assert!(alerts.event_hits_player(&attacked(mine, foe), &world, ME));
        assert!(alerts.event_hits_player(&dealt(mine, 50), &world, ME));
        assert!(!alerts.event_hits_player(&dealt(mine, 50), &world, ENEMY));
    }

    #[test]
    fn living_target_uses_the_post_step_world_not_the_snapshot() {
        let mut world = World::new(7);
        let old_pos = Pos::new(1_500, 2_500);
        let new_pos = Pos::new(2_000, 3_000);
        let mine = spawn(&mut world, "levy", ME, old_pos);
        let mut alerts = Alerts::new();
        alerts.begin_tick(&world);
        world.entities.get_mut(mine).expect("unit is live").pos = new_pos;
        alerts.push_from_event(&dealt(mine, 5), &world, ME);
        assert_eq!(alerts.last_position(), Some(new_pos));
    }
}
