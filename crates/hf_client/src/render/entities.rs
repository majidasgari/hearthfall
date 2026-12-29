//! Unit rendering: sprites, selection marks, health bars and tick interpolation.

use std::collections::BTreeMap;

use hf_core::{EntityId, PlayerId};
use hf_sim::{Entity, Order, Pos, World};
use macroquad::prelude::*;

use crate::assets::Atlas;
use crate::camera::Camera;
use crate::iso::pos_to_iso;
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
        Order::Move { .. } | Order::AttackMove { .. } => {
            ("move", (anim_ms / MOVE_FRAME_MS) % MOVE_FRAMES)
        }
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

struct UnitDraw<'a> {
    entity: &'a Entity,
    key: String,
    height: f32,
    sx: f32,
    sy: f32,
    def_hp: i32,
}

/// Draws every unit entity in painter's order (screen y ascending, then id).
pub fn draw_units(
    world: &World,
    atlas: &Atlas,
    cam: &Camera,
    vp: (f32, f32),
    sel: &Selection,
    interp: &Positions,
    anim_ms: u32,
) {
    let alpha = interp.alpha();
    let mut draws: Vec<UnitDraw<'_>> = Vec::new();
    for entity in world.entities.iter() {
        let Some(unit) = entity.unit.as_ref() else {
            continue;
        };
        let Some(def) = world.data.unit(entity.def) else {
            continue;
        };
        let (anim, idx) = frame_index(unit.order, anim_ms);
        let key = frame_key(&def.key, anim, unit.facing, idx);
        let Some(frame) = atlas.frame(&key) else {
            continue;
        };
        let pos = interp.pos_of(entity.id, world, alpha);
        let iso = pos_to_iso(pos.x, pos.y);
        let (sx, sy) = cam.screen_of(iso, vp);
        draws.push(UnitDraw {
            entity,
            key,
            height: frame.h,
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
        let selected = sel.units.contains(&draw.entity.id);
        let height = draw.height;
        let (cx, cy) = (draw.sx, draw.sy - height / 2.0);
        if selected {
            draw_selection_ring(draw.sx, draw.sy);
        }
        let tint = owner_tint(draw.entity.owner);
        atlas.draw(&draw.key, cx, cy, 1.0, tint);
        if selected {
            draw_selection_bracket(cx, cy);
        }
        draw_health_bar(draw.sx, draw.sy - height, draw.entity.hp, draw.def_hp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn(world: &mut World, owner: PlayerId, pos: Pos) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler definition");
        world.spawn_unit(def, owner, pos).expect("settler spawns")
    }

    #[test]
    fn positions_default_to_full_alpha_and_the_current_position() {
        let mut world = World::new(7);
        let id = spawn(&mut world, PlayerId(0), Pos::new(1000, 2000));
        let interp = Positions::default();
        assert_eq!(interp.alpha(), 255);
        assert_eq!(interp.pos_of(id, &world, 128), Pos::new(1000, 2000));
        let unknown = EntityId {
            index: 9,
            generation: 1,
        };
        assert_eq!(interp.pos_of(unknown, &world, 128), Pos::default());
    }

    #[test]
    fn pos_of_lerps_with_truncating_i64_math() {
        let mut world = World::new(7);
        let id = spawn(&mut world, PlayerId(0), Pos::new(0, 0));
        let mut interp = Positions::default();
        interp.snapshot(&world);
        world.entities.get_mut(id).expect("live").pos = Pos::new(1000, -301);
        assert_eq!(interp.pos_of(id, &world, 0), Pos::new(0, 0));
        assert_eq!(interp.pos_of(id, &world, 1), Pos::new(3, -1));
        assert_eq!(interp.pos_of(id, &world, 128), Pos::new(501, -151));
        assert_eq!(interp.pos_of(id, &world, 255), Pos::new(1000, -301));
    }

    #[test]
    fn snapshot_replaces_previous_and_keeps_alpha() {
        let mut world = World::new(7);
        let id = spawn(&mut world, PlayerId(0), Pos::new(0, 0));
        let mut interp = Positions::default();
        interp.set_alpha(64);
        interp.snapshot(&world);
        assert_eq!(interp.alpha(), 64);
        world.entities.get_mut(id).expect("live").pos = Pos::new(200, 0);
        interp.snapshot(&world);
        world.entities.get_mut(id).expect("live").pos = Pos::new(260, 0);
        assert_eq!(interp.pos_of(id, &world, 0), Pos::new(200, 0));
        assert_eq!(interp.pos_of(id, &world, 255), Pos::new(260, 0));
        assert_eq!(interp.alpha(), 64);
    }

    #[test]
    fn dead_or_unknown_entities_fall_back_to_previous_or_default() {
        let mut world = World::new(7);
        let id = spawn(&mut world, PlayerId(0), Pos::new(500, 700));
        let mut interp = Positions::default();
        interp.set_alpha(128);
        assert_eq!(interp.alpha(), 128);
        interp.snapshot(&world);
        assert!(world.entities.remove(id).is_some());
        for alpha in [0, 128, 255] {
            assert_eq!(interp.pos_of(id, &world, alpha), Pos::new(500, 700));
        }
        let unknown = EntityId {
            index: 42,
            generation: 5,
        };
        assert_eq!(interp.pos_of(unknown, &world, 128), Pos::default());
        let other = spawn(&mut world, PlayerId(0), Pos::new(1, 2));
        assert_ne!(other, id);
        assert_eq!(interp.pos_of(other, &world, 128), Pos::new(1, 2));
    }

    #[test]
    fn entity_view_advances_and_wraps() {
        let mut view = EntityView::default();
        assert_eq!(view.anim_ms, 0);
        view.advance(120);
        assert_eq!(view.anim_ms, 120);
        view.advance(u32::MAX);
        assert_eq!(view.anim_ms, 119);
    }

    #[test]
    fn owner_tint_uses_the_player_palette_and_white_fallback() {
        assert_eq!(owner_tint(PlayerId(0)), Color::new(0.85, 0.90, 1.0, 1.0));
        assert_eq!(owner_tint(PlayerId(1)), Color::new(1.0, 0.85, 0.80, 1.0));
        for (idx, expected) in [(2u8, 0.8_f32), (7, 0.55)] {
            let tint = owner_tint(PlayerId(idx));
            assert!((tint.r - 0.9).abs() < 1e-6);
            assert!((tint.g - 0.9).abs() < 1e-6);
            assert!((tint.b - expected).abs() < 1e-6, "owner {idx}: {tint:?}");
            assert_eq!(tint.a, 1.0);
        }
        assert_eq!(owner_tint(PlayerId::NATURE), WHITE);
        assert_eq!(owner_tint(PlayerId(8)), WHITE);
        assert_eq!(owner_tint(PlayerId(254)), WHITE);
    }

    #[test]
    fn frame_index_and_key_follow_the_animation_tables() {
        assert_eq!(frame_index(Order::Idle, 0), ("idle", 0));
        assert_eq!(frame_index(Order::Idle, 119), ("idle", 0));
        assert_eq!(frame_index(Order::Idle, 120), ("idle", 1));
        assert_eq!(frame_index(Order::Idle, 240), ("idle", 0));
        let moving = Order::Move { to: Pos::new(1, 2) };
        assert_eq!(frame_index(moving, 0), ("move", 0));
        assert_eq!(frame_index(moving, 89), ("move", 0));
        assert_eq!(frame_index(moving, 90), ("move", 1));
        assert_eq!(frame_index(moving, 270), ("move", 3));
        assert_eq!(frame_index(moving, 360), ("move", 0));
        let gathering = Order::Gather {
            target: EntityId {
                index: 4,
                generation: 1,
            },
        };
        assert_eq!(frame_index(gathering, 0), ("gather", 0));
        assert_eq!(frame_index(gathering, 119), ("gather", 0));
        assert_eq!(frame_index(gathering, 120), ("gather", 1));
        assert_eq!(frame_index(gathering, 240), ("gather", 0));
        assert_eq!(frame_key("settler", "idle", 3, 1), "unit/settler/idle/3/1");
        assert_eq!(
            frame_key("war_galley", "move", 7, 3),
            "unit/war_galley/move/7/3"
        );
    }

    #[test]
    fn health_fraction_is_clamped_and_guards_zero_max() {
        assert_eq!(health_fraction(30, 30), 1.0);
        assert_eq!(health_fraction(15, 30), 0.5);
        assert_eq!(health_fraction(-5, 30), 0.0);
        assert_eq!(health_fraction(45, 30), 1.0);
        assert_eq!(health_fraction(10, 0), 0.0);
        assert_eq!(health_fraction(10, -3), 0.0);
    }

    #[test]
    fn selection_ring_is_four_arcs_on_the_ellipse() {
        let (sx, sy) = (100.0_f32, 50.0_f32);
        for (from, to) in selection_ring(sx, sy) {
            for (x, y) in [from, to] {
                let dx = (x - sx) / 14.0;
                let dy = (y - sy) / 7.0;
                assert!((dx * dx + dy * dy - 1.0).abs() < 1e-4, "point {x},{y}");
            }
            assert!((from.0 - to.0).abs() + (from.1 - to.1).abs() > 1.0);
        }
    }
}
