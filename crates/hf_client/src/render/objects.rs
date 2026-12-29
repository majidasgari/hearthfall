//! Drawing for buildings, resource nodes and animals.
//!
//! Units are drawn afterwards by [`crate::render::entities`]; this pass only
//! paints the static world objects (and animals) in ground-depth order. Nodes
//! have no atlas frames yet, so they get small coloured markers.

use hf_core::{EntityId, PlayerId};
use hf_sim::World;
use macroquad::prelude::*;

use crate::assets::Atlas;
use crate::camera::Camera;
use crate::iso::pos_to_iso;
use crate::render::fog;

/// The atlas holds building stages 0..=2; stage 2 is the finished building.
const FINISHED_STAGE: u8 = 2;
/// The local footprint centre of a generated building frame sits this many
/// source pixels below the frame's own centre (wall height is 32 px, half of it).
const FOOTPRINT_CENTRE_OFFSET: f32 = 16.0;

const BERRY_GREEN: Color = Color::new(0.16, 0.38, 0.17, 1.0);
const BERRY_PINK: Color = Color::new(0.82, 0.28, 0.45, 1.0);
const TRUNK_BROWN: Color = Color::new(0.35, 0.24, 0.14, 1.0);
const TREE_GREEN: Color = Color::new(0.12, 0.34, 0.15, 1.0);
const GOLD_COLOR: Color = Color::new(0.95, 0.78, 0.20, 1.0);
const GOLD_SHINE: Color = Color::new(1.0, 0.94, 0.60, 1.0);
const STONE_COLOR: Color = Color::new(0.62, 0.62, 0.60, 1.0);
const STONE_SHADE: Color = Color::new(0.45, 0.45, 0.44, 1.0);
const FISH_COLOR: Color = Color::new(0.30, 0.62, 0.80, 1.0);
const GOAT_COLOR: Color = Color::new(0.90, 0.88, 0.80, 1.0);
const ELK_COLOR: Color = Color::new(0.50, 0.32, 0.18, 1.0);
const TUSKER_COLOR: Color = Color::new(0.55, 0.20, 0.16, 1.0);
const MARKER_SHADE: Color = Color::new(0.08, 0.08, 0.08, 0.85);

struct ObjectDraw {
    sy: f32,
    id: EntityId,
    sx: f32,
    key: String,
    building: bool,
}

/// Draws every building and resource entity visible in the world in painter's
/// order (ground screen y ascending, then id).
pub fn draw_objects(
    world: &World,
    me: PlayerId,
    atlas: &Atlas,
    cam: &Camera,
    vp: (f32, f32),
    reveal_all: bool,
) {
    let mut draws: Vec<ObjectDraw> = Vec::new();
    for entity in world.entities.iter() {
        if !reveal_all && !fog::entity_visible(world, me, entity.id) {
            continue;
        }
        if entity.building.is_some() {
            let Some(def) = world.data.building(entity.def) else {
                continue;
            };
            let stage = building_stage(entity, def);
            let key = format!("building/{}/{stage}/0", def.key);
            if atlas.frame(&key).is_none() {
                continue;
            }
            let (sx, sy) = ground_screen(entity.pos, cam, vp);
            draws.push(ObjectDraw {
                sy,
                id: entity.id,
                sx,
                key,
                building: true,
            });
        } else if let Some(resource) = entity.resource.as_ref() {
            let Some(node) = world.data.node(resource.node) else {
                continue;
            };
            let (sx, sy) = ground_screen(entity.pos, cam, vp);
            draws.push(ObjectDraw {
                sy,
                id: entity.id,
                sx,
                key: node.key.clone(),
                building: false,
            });
        }
    }
    draws.sort_by(|a, b| a.sy.total_cmp(&b.sy).then_with(|| a.id.cmp(&b.id)));
    for draw in draws {
        if draw.building {
            // Align the frame's local footprint centre with the entity's ground point.
            let cy = draw.sy - FOOTPRINT_CENTRE_OFFSET * cam.zoom;
            atlas.draw(&draw.key, draw.sx, cy, cam.zoom, WHITE);
        } else {
            draw_node_marker(&draw.key, draw.sx, draw.sy, cam.zoom);
        }
    }
}

/// Construction stage to draw: 0 or 1 while building, 2 when complete.
fn building_stage(entity: &hf_sim::Entity, def: &hf_data::BuildingDef) -> u8 {
    let Some(state) = entity.building.as_ref() else {
        return FINISHED_STAGE;
    };
    if state.is_complete() {
        return FINISHED_STAGE;
    }
    let total = def.build_ticks.max(1);
    let done = total.saturating_sub(state.build_ticks_left);
    if done.saturating_mul(2) <= total {
        0
    } else {
        1
    }
}

/// Screen position of an entity's ground point.
fn ground_screen(pos: hf_core::Pos, cam: &Camera, vp: (f32, f32)) -> (f32, f32) {
    let iso = pos_to_iso(pos.x, pos.y);
    cam.screen_of(iso, vp)
}

/// Draws the coloured marker for a resource node or animal (no atlas frames yet).
fn draw_node_marker(key: &str, x: f32, y: f32, zoom: f32) {
    let z = zoom.max(0.5);
    match key {
        "berry_bush" => {
            draw_circle(x, y - 8.0 * z, 11.0 * z, BERRY_GREEN);
            draw_circle(x - 6.0 * z, y - 12.0 * z, 3.0 * z, BERRY_PINK);
            draw_circle(x + 5.0 * z, y - 13.0 * z, 3.0 * z, BERRY_PINK);
            draw_circle(x, y - 4.0 * z, 2.5 * z, BERRY_PINK);
        }
        "tree" => {
            draw_rectangle(x - 2.5 * z, y - 18.0 * z, 5.0 * z, 18.0 * z, TRUNK_BROWN);
            let top = (x, y - 50.0 * z);
            let left = (x - 17.0 * z, y - 18.0 * z);
            let right = (x + 17.0 * z, y - 18.0 * z);
            draw_triangle(
                Vec2::new(top.0, top.1),
                Vec2::new(right.0, right.1),
                Vec2::new(left.0, left.1),
                TREE_GREEN,
            );
            draw_triangle(
                Vec2::new(x - 13.0 * z, y - 30.0 * z),
                Vec2::new(x + 13.0 * z, y - 30.0 * z),
                Vec2::new(x, y - 58.0 * z),
                TREE_GREEN,
            );
        }
        "gold" => {
            draw_circle(x, y - 8.0 * z, 10.0 * z, GOLD_COLOR);
            draw_circle(x - 3.0 * z, y - 11.0 * z, 3.5 * z, GOLD_SHINE);
        }
        "relic" => {
            draw_circle(x, y - 8.0 * z, 11.0 * z, GOLD_COLOR);
            draw_circle(x, y - 8.0 * z, 6.0 * z, GOLD_SHINE);
            draw_circle(x - 2.0 * z, y - 10.0 * z, 2.5 * z, WHITE);
        }
        "stone" => {
            draw_circle(x, y - 8.0 * z, 10.0 * z, STONE_COLOR);
            draw_circle(x + 3.0 * z, y - 5.0 * z, 4.0 * z, STONE_SHADE);
        }
        "goat" => draw_animal_marker(x, y, z, GOAT_COLOR),
        "elk" => draw_animal_marker(x, y, z, ELK_COLOR),
        "tusker" => draw_animal_marker(x, y, z, TUSKER_COLOR),
        "shore_fish" | "deep_fish" | "fish_trap" => {
            draw_circle(x, y - 4.0 * z, 9.0 * z, FISH_COLOR);
            draw_circle(
                x + 2.0 * z,
                y - 6.0 * z,
                3.0 * z,
                Color::new(0.75, 0.90, 0.97, 1.0),
            );
        }
        _ => draw_circle(x, y - 6.0 * z, 9.0 * z, STONE_COLOR),
    }
}

/// A small round animal marker with a dark rim.
fn draw_animal_marker(x: f32, y: f32, z: f32, color: Color) {
    draw_circle(x, y - 8.0 * z, 11.0 * z, MARKER_SHADE);
    draw_circle(x, y - 8.0 * z, 8.5 * z, color);
}
