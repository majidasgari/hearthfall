//! Shared helpers for projectile hit resolution: pierce corridor and damage.

use hf_core::{EntityId, PlayerId, Pos};

use crate::event::SimEvent;
use crate::world::World;

const PIERCE_HALF_WIDTH: i64 = 300;

/// True when `point` lies within 300 units of the `from`-`to` segment.
pub(super) fn within_pierce_line(from: Pos, to: Pos, point: Pos) -> bool {
    let (ax, ay) = (i128::from(from.x), i128::from(from.y));
    let (bx, by) = (i128::from(to.x), i128::from(to.y));
    let (px, py) = (i128::from(point.x), i128::from(point.y));
    let (abx, aby) = (bx - ax, by - ay);
    let (apx, apy) = (px - ax, py - ay);
    let limit = i128::from(PIERCE_HALF_WIDTH) * i128::from(PIERCE_HALF_WIDTH);
    let len2 = abx.saturating_mul(abx) + aby.saturating_mul(aby);
    let dot = apx * abx + apy * aby;
    let ap2 = apx.saturating_mul(apx) + apy.saturating_mul(apy);
    if len2 == 0 || dot <= 0 {
        return ap2 <= limit;
    }
    if dot >= len2 {
        let bpx = px - bx;
        let bpy = py - by;
        return bpx.saturating_mul(bpx) + bpy.saturating_mul(bpy) <= limit;
    }
    let cross = apx * aby - apy * abx;
    cross.saturating_mul(cross) <= limit.saturating_mul(len2)
}

pub(super) fn apply_damage(
    world: &mut World,
    events: &mut Vec<SimEvent>,
    target: EntityId,
    amount: i32,
    by: PlayerId,
) {
    if let Some(entity) = world.entities.get_mut(target) {
        entity.hp = entity.hp.saturating_sub(amount);
        events.push(SimEvent::Dealt { target, amount, by });
    }
}
