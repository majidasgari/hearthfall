//! Top HUD bar: stockpiles, gatherer counts, idle units and population.
//!
//! The bar occupies only the top 36 px so debug text drawn below it stays clear.

use hf_sim::{Entity, Order, PlayerId, UnitState, World};
use macroquad::prelude::{Color, WHITE, draw_rectangle, draw_text, measure_text, screen_width};

use crate::selection::Selection;
use crate::settings::{Settings, scaled};

/// Height of the top bar in screen pixels.
const BAR_HEIGHT: f32 = 36.0;
/// Colour of the top bar background.
const BAR_COLOR: Color = Color::new(0.08, 0.09, 0.12, 0.92);
/// Baseline y of the HUD text in screen pixels.
const TEXT_Y: f32 = 24.0;
/// Height of the HUD text in pixels.
const FONT_SIZE: u16 = 20;
/// Left edge of the first HUD entry in screen pixels.
const START_X: f32 = 12.0;
/// Gap between a stockpile amount and its gatherer count in screen pixels.
const COUNT_GAP: f32 = 8.0;
/// Gap between consecutive resource groups in screen pixels.
const GROUP_GAP: f32 = 28.0;
/// Resource names in `Resource::index()` order.
const RESOURCE_NAMES: [&str; 4] = ["Food", "Timber", "Gold", "Stone"];

/// Counts the player's unit gatherers for Food, Timber, Gold and Stone.
///
/// Only real units (a unit definition and unit state) owned by `player` count;
/// resource animals and carcasses that also carry unit state are skipped. A unit
/// counts for the resource in its active gather state while its order is
/// `Order::Gather`.
pub fn gatherer_counts(world: &World, player: PlayerId) -> [u16; 4] {
    let mut counts = [0u16; 4];
    for entity in world.entities.iter() {
        if let Some(unit) = own_unit(world, entity, player)
            && matches!(unit.order, Order::Gather { .. })
            && let Some(gather) = unit.gather.as_ref()
        {
            let count = &mut counts[gather.res.index()];
            *count = count.saturating_add(1);
        }
    }
    counts
}

/// Draws the top HUD bar at the default UI scale.
pub fn draw_hud(world: &World, player: PlayerId, sel: &Selection) {
    draw_hud_scaled(world, player, sel, &Settings::default());
}

/// Draws the top HUD bar scaled by `settings` (task 22.1 accessibility).
///
/// `_sel` is reserved for selection-dependent HUD work in a later phase.
pub fn draw_hud_scaled(world: &World, player: PlayerId, _sel: &Selection, settings: &Settings) {
    let stockpile = world.player(player).map_or([0; 4], |p| p.resources);
    let gatherers = gatherer_counts(world, player);
    let idle = idle_unit_count(world, player);
    let used = world.pop_used(player);
    let cap = world.pop_cap(player);

    let bar_height = scaled(BAR_HEIGHT, settings);
    let text_y = scaled(TEXT_Y, settings);
    let font_size = scaled(f32::from(FONT_SIZE), settings).round().max(1.0) as u16;
    let start_x = scaled(START_X, settings);
    let count_gap = scaled(COUNT_GAP, settings);
    let group_gap = scaled(GROUP_GAP, settings);
    draw_rectangle(0.0, 0.0, screen_width(), bar_height, BAR_COLOR);

    let mut x = start_x;
    for (resource, name) in RESOURCE_NAMES.iter().enumerate() {
        let amount = format!("{name} {}", stockpile[resource] / 1000);
        x = paint_text(&amount, x, font_size, text_y) + count_gap;
        x = paint_text(&gatherers[resource].to_string(), x, font_size, text_y) + group_gap;
    }
    x = paint_text(&format!("Idle {idle}"), x, font_size, text_y) + group_gap;
    x = paint_text(&format!("Pop {used}/{cap}"), x, font_size, text_y) + group_gap;
    let era = world.player(player).map_or(1, |p| p.era);
    paint_text(era_label(era), x, font_size, text_y);
}

/// X starts of consecutive HUD entries given their widths and the gap after each.
///
/// Pure layout helper used by draw code and the minimum-scale layout test.
pub fn layout_entries(widths: &[f32], gaps: &[f32], settings: &Settings) -> Vec<f32> {
    let mut x = scaled(START_X, settings);
    let mut starts = Vec::with_capacity(widths.len());
    for (index, width) in widths.iter().enumerate() {
        starts.push(x);
        let gap = gaps.get(index).copied().unwrap_or(0.0);
        x += width + scaled(gap, settings);
    }
    starts
}

/// Roman numeral and name of an era (SPEC 5.1).
pub fn era_label(era: u8) -> &'static str {
    match era {
        1 => "Era I Founding",
        2 => "Era II Freehold",
        3 => "Era III Stronghold",
        _ => "Era IV Dominion",
    }
}

/// Paints one white HUD text at `x` and returns the x coordinate just past it.
fn paint_text(text: &str, x: f32, font_size: u16, baseline: f32) -> f32 {
    let width = measure_text(text, None, font_size, 1.0).width;
    draw_text(text, x, baseline, f32::from(font_size), WHITE);
    x + width
}

/// The unit state of a real unit owned by `player`.
///
/// Resource animals and carcasses can also carry unit state, but they are not
/// unit definitions and never count as units.
fn own_unit<'a>(world: &World, entity: &'a Entity, player: PlayerId) -> Option<&'a UnitState> {
    if entity.owner != player || world.data.unit(entity.def).is_none() {
        return None;
    }
    entity.unit.as_ref()
}

/// Number of real units owned by `player` whose order is `Order::Idle`.
fn idle_unit_count(world: &World, player: PlayerId) -> u16 {
    let mut idle = 0u16;
    for entity in world.entities.iter() {
        if own_unit(world, entity, player).is_some_and(|unit| unit.order == Order::Idle) {
            idle = idle.saturating_add(1);
        }
    }
    idle
}

#[cfg(test)]
mod tests {
    use hf_sim::{
        Command, EntityId, GatherPhase, GatherState, Order, PlayerId, Pos, Resource, SimEvent,
        Tile, World, apply_command,
    };

    use super::{era_label, gatherer_counts, idle_unit_count};

    /// Spawns a resource node by data key at tile `(x, y)`.
    fn spawn_node(world: &mut World, key: &str, x: u16, y: u16) -> EntityId {
        let def = world.data.node_key(key).expect("node key exists");
        world
            .spawn_resource(def, Tile { x, y })
            .expect("node spawns in bounds")
    }

    /// Spawns a settler owned by `owner` at tile `(x, y)`.
    fn spawn_settler(world: &mut World, owner: PlayerId, x: u16, y: u16) -> EntityId {
        let def = world.data.unit_key("settler").expect("settler def exists");
        world
            .spawn_unit(def, owner, Pos::tile_center(Tile { x, y }))
            .expect("settler spawns")
    }

    /// Issues one Gather command and asserts that the simulation applied it.
    fn gather(world: &mut World, issuer: PlayerId, unit: EntityId, target: EntityId) {
        let mut events: Vec<SimEvent> = Vec::new();
        assert!(apply_command(
            world,
            issuer,
            &Command::Gather {
                units: vec![unit],
                target,
                queue: false,
            },
            &mut events,
        ));
    }

    /// Issues one Stop command and asserts that the simulation applied it.
    fn stop(world: &mut World, issuer: PlayerId, units: &[EntityId]) {
        let mut events: Vec<SimEvent> = Vec::new();
        assert!(apply_command(
            world,
            issuer,
            &Command::Stop {
                units: units.to_vec(),
            },
            &mut events,
        ));
    }

    #[test]
    fn gatherers_are_counted_per_resource_and_stop_drops_them() {
        let mut world = World::new(11);
        let bush_a = spawn_node(&mut world, "berry_bush", 4, 4);
        let bush_b = spawn_node(&mut world, "berry_bush", 6, 4);
        let tree = spawn_node(&mut world, "tree", 4, 6);
        let stone_node = spawn_node(&mut world, "stone", 6, 6);
        let gold_node = spawn_node(&mut world, "gold", 8, 8);

        let food_a = spawn_settler(&mut world, PlayerId(0), 4, 5);
        let food_b = spawn_settler(&mut world, PlayerId(0), 6, 5);
        let timber = spawn_settler(&mut world, PlayerId(0), 4, 7);
        let stone = spawn_settler(&mut world, PlayerId(0), 6, 7);
        let _idle = spawn_settler(&mut world, PlayerId(0), 8, 9);
        let rival = spawn_settler(&mut world, PlayerId(1), 8, 9);

        gather(&mut world, PlayerId(0), food_a, bush_a);
        gather(&mut world, PlayerId(0), food_b, bush_b);
        gather(&mut world, PlayerId(0), timber, tree);
        gather(&mut world, PlayerId(0), stone, stone_node);
        gather(&mut world, PlayerId(1), rival, gold_node);

        assert_eq!(gatherer_counts(&world, PlayerId(0)), [2, 1, 0, 1]);
        assert_eq!(gatherer_counts(&world, PlayerId(1)), [0, 0, 1, 0]);
        assert_eq!(gatherer_counts(&world, PlayerId(2)), [0; 4]);
        assert_eq!(
            idle_unit_count(&world, PlayerId(0)),
            1,
            "the idle settler is not a gatherer"
        );
        assert_eq!(idle_unit_count(&world, PlayerId(1)), 0);

        stop(&mut world, PlayerId(0), &[food_a]);
        assert_eq!(gatherer_counts(&world, PlayerId(0)), [1, 1, 0, 1]);
        assert_eq!(idle_unit_count(&world, PlayerId(0)), 2);

        stop(&mut world, PlayerId(0), &[food_b, timber, stone]);
        assert_eq!(gatherer_counts(&world, PlayerId(0)), [0; 4]);
        assert_eq!(idle_unit_count(&world, PlayerId(0)), 5);
        assert_eq!(
            gatherer_counts(&world, PlayerId(1)),
            [0, 0, 1, 0],
            "another player's gatherer is untouched"
        );
    }

    #[test]
    fn field_counts_as_a_food_source_for_one_gatherer() {
        let mut world = World::new(11);
        let field_def = world
            .data
            .building_key("field")
            .expect("field building exists");
        let field = world
            .spawn_building(field_def, PlayerId(0), Tile { x: 20, y: 20 })
            .expect("field spawns");

        let first = spawn_settler(&mut world, PlayerId(0), 18, 20);
        let second = spawn_settler(&mut world, PlayerId(0), 18, 21);
        gather(&mut world, PlayerId(0), first, field);

        let mut events: Vec<SimEvent> = Vec::new();
        assert!(
            !apply_command(
                &mut world,
                PlayerId(0),
                &Command::Gather {
                    units: vec![second],
                    target: field,
                    queue: false,
                },
                &mut events,
            ),
            "a field accepts only one gatherer"
        );
        assert_eq!(gatherer_counts(&world, PlayerId(0)), [1, 0, 0, 0]);
        assert_eq!(idle_unit_count(&world, PlayerId(0)), 1);
        assert_eq!(gatherer_counts(&world, PlayerId(1)), [0; 4]);
    }

    #[test]
    fn animal_entities_are_not_counted_as_units() {
        let mut world = World::new(11);
        let bush = spawn_node(&mut world, "berry_bush", 4, 4);
        let goat = spawn_node(&mut world, "goat", 8, 8);

        // Give the animal unit-like state owned by the player; it must still be
        // excluded because its definition is a node, not a unit.
        let entity = world.entities.get_mut(goat).expect("goat is live");
        entity.owner = PlayerId(0);
        let unit = entity.unit.as_mut().expect("animals carry unit state");
        unit.order = Order::Gather { target: bush };
        unit.gather = Some(GatherState {
            target: bush,
            carrying: 0,
            res: Resource::Food,
            phase: GatherPhase::ToNode,
        });

        assert_eq!(gatherer_counts(&world, PlayerId(0)), [0; 4]);
        assert_eq!(idle_unit_count(&world, PlayerId(0)), 0);
    }

    #[test]
    fn era_labels_cover_every_era_and_clamp() {
        assert_eq!(era_label(1), "Era I Founding");
        assert_eq!(era_label(2), "Era II Freehold");
        assert_eq!(era_label(3), "Era III Stronghold");
        assert_eq!(era_label(4), "Era IV Dominion");
        assert_eq!(era_label(0), "Era IV Dominion");
    }

    #[test]
    fn hud_lays_out_at_minimum_scale() {
        use crate::settings::{MIN_UI_SCALE_PERMILLE, Settings};
        let settings = Settings {
            ui_scale_permille: MIN_UI_SCALE_PERMILLE,
            ..Settings::default()
        };
        let widths = [
            90.0, 18.0, 90.0, 18.0, 90.0, 18.0, 90.0, 18.0, 70.0, 100.0, 150.0,
        ];
        let gaps = [8.0, 28.0, 8.0, 28.0, 8.0, 28.0, 8.0, 28.0, 28.0, 28.0, 0.0];
        let starts = super::layout_entries(&widths, &gaps, &settings);
        assert_eq!(starts.len(), widths.len());
        for pair in starts.windows(2) {
            assert!(pair[1] > pair[0], "entries overlap: {starts:?}");
        }
        let last = starts[starts.len() - 1] + widths[widths.len() - 1];
        assert!(last <= 1280.0, "HUD overflows 1280 px at 75%: {last}");
        let font = crate::settings::scaled(f32::from(super::FONT_SIZE), &settings);
        assert!((12.0..=20.0).contains(&font));
        let bar = crate::settings::scaled(super::BAR_HEIGHT, &settings);
        assert!(bar > 0.0 && bar < super::BAR_HEIGHT);
    }
}
