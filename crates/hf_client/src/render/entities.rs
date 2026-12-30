//! Unit rendering: sprites, selection marks, health bars and tick interpolation.

use std::collections::BTreeMap;

use hf_core::{EntityId, PlayerId};
use hf_data::Stat;
use hf_sim::{Entity, Order, Pos, World};
use macroquad::prelude::*;

use crate::assets::Atlas;
use crate::camera::Camera;
use crate::iso::pos_to_iso;
use crate::render::fog;
use crate::selection::Selection;

const IDLE_FRAME_MS: u32 = 120;
const MOVE_FRAME_MS: u32 = 90;
const GATHER_FRAME_MS: u32 = 120;
const IDLE_FRAMES: u32 = 2;
const MOVE_FRAMES: u32 = 4;
const GATHER_FRAMES: u32 = 2;
const HEALTH_BAR_W: f32 = 22.0;
const HEALTH_BAR_H: f32 = 3.0;
const HEALTH_BAR_BG: Color = Color::new(0.1, 0.05, 0.05, 0.8);
const HEALTH_BAR_FILL: Color = Color::new(0.2, 0.85, 0.25, 1.0);
const SELECTION_RING: Color = Color::new(1.0, 1.0, 1.0, 0.9);
const SELECTION_BRACKET: Color = Color::new(1.0, 1.0, 0.75, 0.95);
const RANGE_SEGMENTS: usize = 48;
const RANGE_THICKNESS: f32 = 1.5;
const RANGE_COLOR: Color = Color::new(1.0, 0.95, 0.45, 0.65);

/// Client-side animation clock for unit sprites, advanced by the app.
#[derive(Copy, Clone, Debug, Default)]
pub struct EntityView {
    pub anim_ms: u32,
}

impl EntityView {
    /// Advances the animation clock, wrapping on overflow.
    pub fn advance(&mut self, dt_ms: u32) {
        self.anim_ms = self.anim_ms.wrapping_add(dt_ms);
    }
}

/// Interpolation state between the previous and the current simulation tick.
#[derive(Clone, Debug)]
pub struct Positions {
    previous: BTreeMap<EntityId, Pos>,
    alpha: u8,
}

impl Default for Positions {
    fn default() -> Self {
        Self {
            previous: BTreeMap::new(),
            alpha: 255,
        }
    }
}

impl Positions {
    /// Replaces the stored positions with every live entity's current position.
    pub fn snapshot(&mut self, world: &World) {
        self.previous = world
            .entities
            .iter()
            .map(|entity| (entity.id, entity.pos))
            .collect();
    }

    /// Draw position of `id`: its previous position lerped towards the
    /// current one by `alpha / 255`. Dead entities keep their last position;
    /// entities never seen return the default position.
    pub fn pos_of(&self, id: EntityId, world: &World, alpha: u8) -> Pos {
        let previous = self.previous.get(&id).copied();
        match world.entities.get(id) {
            Some(entity) => match previous {
                Some(prev) => lerp_pos(prev, entity.pos, alpha),
                None => entity.pos,
            },
            None => previous.unwrap_or_default(),
        }
    }

    /// Sets the interpolation alpha in `0..=255`.
    pub fn set_alpha(&mut self, alpha: u8) {
        self.alpha = alpha;
    }

    /// The current interpolation alpha in `0..=255`.
    pub fn alpha(&self) -> u8 {
        self.alpha
    }
}

/// Truncating integer interpolation: `prev + (cur - prev) * alpha / 255`.
fn lerp_pos(prev: Pos, cur: Pos, alpha: u8) -> Pos {
    let a = i64::from(alpha);
    let lerp = |from: i32, to: i32| -> i32 {
        (i64::from(from) + (i64::from(to) - i64::from(from)) * a / 255) as i32
    };
    Pos::new(lerp(prev.x, cur.x), lerp(prev.y, cur.y))
}

/// Animation name and frame index for an order at `anim_ms`.
fn frame_index(order: Order, anim_ms: u32) -> (&'static str, u32) {
    match order {
        Order::Idle => ("idle", (anim_ms / IDLE_FRAME_MS) % IDLE_FRAMES),
        Order::Move { .. }
        | Order::AttackMove { .. }
        | Order::Patrol { .. }
        | Order::Follow { .. } => ("move", (anim_ms / MOVE_FRAME_MS) % MOVE_FRAMES),
        Order::Guard { .. } => ("idle", (anim_ms / IDLE_FRAME_MS) % IDLE_FRAMES),
        Order::Attack { .. } => ("attack", (anim_ms / MOVE_FRAME_MS) % 3),
        Order::Gather { .. } => ("gather", (anim_ms / GATHER_FRAME_MS) % GATHER_FRAMES),
        Order::Build { .. } | Order::Repair { .. } => {
            ("gather", (anim_ms / GATHER_FRAME_MS) % GATHER_FRAMES)
        }
    }
}

/// Atlas frame key `unit/<key>/<anim>/<dir>/<idx>`.
fn frame_key(unit_key: &str, anim: &str, facing: u8, idx: u32) -> String {
    format!("unit/{unit_key}/{anim}/{facing}/{idx}")
}

#[path = "player_colour.rs"]
mod player_colour;
pub use player_colour::{PlayerColour, player_colour};

/// Player colour tint; non-player owners (neutral/nature) draw white.
fn owner_tint(owner: PlayerId) -> Color {
    if !owner.is_player() {
        return WHITE;
    }
    match owner.0 {
        0 => Color::new(0.85, 0.90, 1.0, 1.0),
        1 => Color::new(1.0, 0.85, 0.80, 1.0),
        idx => Color::new(0.9, 0.9, 0.9 - 0.05 * f32::from(idx), 1.0),
    }
}

/// Remaining health as a fraction in `0..=1`; an invalid maximum yields 0.
fn health_fraction(hp: i32, max_hp: i32) -> f32 {
    if max_hp <= 0 {
        return 0.0;
    }
    (hp as f32 / max_hp as f32).clamp(0.0, 1.0)
}

/// Four short arcs of the selection ellipse around a unit's feet.
fn selection_ring(sx: f32, sy: f32) -> [((f32, f32), (f32, f32)); 4] {
    let mut segments = [((0.0, 0.0), (0.0, 0.0)); 4];
    for (quadrant, seg) in segments.iter_mut().enumerate() {
        let centre = quadrant as f32 * std::f32::consts::FRAC_PI_2;
        let half = 25.0_f32.to_radians();
        let point = |angle: f32| (sx + 14.0 * angle.cos(), sy + 7.0 * angle.sin());
        *seg = (point(centre - half), point(centre + half));
    }
    segments
}

fn draw_selection_ring(sx: f32, sy: f32) {
    for (from, to) in selection_ring(sx, sy) {
        draw_line(from.0, from.1, to.0, to.1, 1.5, SELECTION_RING);
    }
}

/// Four corner L-brackets around a 36×52 box centred on `(cx, cy)`.
fn draw_selection_bracket(cx: f32, cy: f32) {
    let x0 = cx - 18.0;
    let x1 = cx + 18.0;
    let y0 = cy - 26.0;
    let y1 = cy + 26.0;
    for (x, dx) in [(x0, 1.0), (x1, -1.0)] {
        for (y, dy) in [(y0, 1.0), (y1, -1.0)] {
            draw_line(x, y, x + 8.0 * dx, y, 2.0, SELECTION_BRACKET);
            draw_line(x, y, x, y + 8.0 * dy, 2.0, SELECTION_BRACKET);
        }
    }
}

/// 22×3 health bar whose top-left sits at `(sx - 11, top - 7)`.
fn draw_health_bar(sx: f32, top: f32, hp: i32, max_hp: i32) {
    let x = sx - HEALTH_BAR_W / 2.0;
    let y = top - 7.0;
    draw_rectangle(x, y, HEALTH_BAR_W, HEALTH_BAR_H, HEALTH_BAR_BG);
    let fill = HEALTH_BAR_W * health_fraction(hp, max_hp);
    if fill > 0.0 {
        draw_rectangle(x, y, fill, HEALTH_BAR_H, HEALTH_BAR_FILL);
    }
}

/// Screen points of a closed 48-segment range circle around `center`.
///
/// The circle is laid out in position space with radius `range_pos`, projected
/// through [`pos_to_iso`] and the camera so zoom scales it. The first point is
/// repeated at the end to close the loop.
pub(crate) fn range_circle_points(
    center: Pos,
    range_pos: i32,
    cam: &Camera,
    vp: (f32, f32),
) -> Vec<(f32, f32)> {
    let radius = range_pos.max(0) as f32;
    (0..=RANGE_SEGMENTS)
        .map(|segment| {
            let step = (segment % RANGE_SEGMENTS) as f32;
            let angle = std::f32::consts::TAU * step / RANGE_SEGMENTS as f32;
            let px = center.x as f32 + radius * angle.cos();
            let py = center.y as f32 + radius * angle.sin();
            let iso = pos_to_iso(px.round() as i32, py.round() as i32);
            cam.screen_of(iso, vp)
        })
        .collect()
}

fn draw_range_circle(center: Pos, range_pos: i32, cam: &Camera, vp: (f32, f32)) {
    let points = range_circle_points(center, range_pos, cam, vp);
    for pair in points.windows(2) {
        draw_line(
            pair[0].0,
            pair[0].1,
            pair[1].0,
            pair[1].1,
            RANGE_THICKNESS,
            RANGE_COLOR,
        );
    }
}

/// Position and radius (position units) of the selected lone own ranged unit.
fn unit_range_circle(world: &World, view: &UnitFrame<'_>) -> Option<(Pos, i32)> {
    if view.selection.units.len() != 1 {
        return None;
    }
    let id = view.selection.units[0];
    let entity = world.entities.get(id)?;
    if entity.owner != view.me
        || entity.unit.is_none()
        || entity.resource.is_some()
        || unit_hidden(entity)
    {
        return None;
    }
    let def = world.data.unit(entity.def)?;
    let range = world.unit_stat(view.me, def, Stat::RangeTiles);
    if range <= 0 {
        return None;
    }
    let pos = view.positions.pos_of(id, world, view.positions.alpha());
    Some((pos, range.saturating_mul(1000)))
}

/// Position and radius (position units) of the selected own ranged building.
fn building_range_circle(world: &World, view: &UnitFrame<'_>) -> Option<(Pos, i32)> {
    let id = view.selected_building?;
    let entity = world.entities.get(id)?;
    if entity.owner != view.me || !entity.building.as_ref()?.is_complete() {
        return None;
    }
    let def = world.data.building(entity.def)?;
    if def.attack <= 0 {
        return None;
    }
    let range = world.building_stat(view.me, def, Stat::RangeTiles);
    if range <= 0 {
        return None;
    }
    Some((entity.pos, range.saturating_mul(1000)))
}

struct UnitDraw<'a> {
    entity: &'a Entity,
    key: String,
    height: f32,
    sx: f32,
    sy: f32,
    def_hp: i32,
}

/// True when a unit is embarked or garrisoned and must not be rendered.
fn unit_hidden(entity: &Entity) -> bool {
    entity
        .unit
        .as_ref()
        .is_some_and(|unit| unit.garrisoned.is_some())
}

/// Per-frame inputs for [`draw_units`] besides the world.
pub struct UnitFrame<'a> {
    /// Local player: only entities visible to this player are drawn.
    pub me: PlayerId,
    pub atlas: &'a Atlas,
    pub cam: &'a Camera,
    pub vp: (f32, f32),
    pub selection: &'a Selection,
    pub positions: &'a Positions,
    pub anim_ms: u32,
    /// When true fog visibility filtering is skipped (`--demo maps` overview).
    pub reveal_all: bool,
    /// Selected building, whose attack range is outlined when it is a tower.
    pub selected_building: Option<EntityId>,
    /// Player colour palette (normal or colour-blind).
    pub palette: PlayerColour,
}

/// Draws every unit entity visible to the local player in painter's order
/// (screen y ascending, then id), plus the selected ranged entity's outline.
pub fn draw_units(world: &World, view: &UnitFrame<'_>) {
    if let Some((center, range_pos)) = unit_range_circle(world, view) {
        draw_range_circle(center, range_pos, view.cam, view.vp);
    }
    if let Some((center, range_pos)) = building_range_circle(world, view) {
        draw_range_circle(center, range_pos, view.cam, view.vp);
    }
    let alpha = view.positions.alpha();
    let mut draws: Vec<UnitDraw<'_>> = Vec::new();
    for entity in world.entities.iter() {
        if (!view.reveal_all && !fog::entity_visible(world, view.me, entity.id))
            || unit_hidden(entity)
        {
            continue;
        }
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        let (anim, idx) = frame_index(unit.order, view.anim_ms);
        let key = frame_key(&def.key, anim, unit.facing, idx);
        let Some(rect) = view.atlas.frame(&key) else {
            continue;
        };
        let pos = view.positions.pos_of(entity.id, world, alpha);
        let iso = pos_to_iso(pos.x, pos.y);
        let (sx, sy) = view.cam.screen_of(iso, view.vp);
        draws.push(UnitDraw {
            entity,
            key,
            height: rect.h,
            sx,
            sy,
            def_hp: def.hp,
        });
    }
    draws.sort_by(|a, b| {
        a.sy.total_cmp(&b.sy)
            .then_with(|| a.entity.id.cmp(&b.entity.id))
    });
    for draw in &draws {
        let selected = view.selection.units.contains(&draw.entity.id);
        let height = draw.height;
        let (cx, cy) = (draw.sx, draw.sy - height / 2.0);
        if selected {
            draw_selection_ring(draw.sx, draw.sy);
        }
        let tint = match view.palette {
            PlayerColour::Normal => owner_tint(draw.entity.owner),
            PlayerColour::ColourBlind if draw.entity.owner.is_player() => {
                player_colour(PlayerColour::ColourBlind, draw.entity.owner.0)
            }
            PlayerColour::ColourBlind => WHITE,
        };
        view.atlas.draw(&draw.key, cx, cy, 1.0, tint);
        if selected {
            draw_selection_bracket(cx, cy);
        }
        draw_health_bar(draw.sx, draw.sy - height, draw.entity.hp, draw.def_hp);
    }
}

#[cfg(test)]
mod tests {
    include!("entities_tests.rs");
}
// Fixed contract palettes: closest pairs are 0.35 (normal 3/6) and 0.29 (colour-blind 1/6).
