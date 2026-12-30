//! Global production queue overlay (toggle `Tab`) and multi-building training spread.

use hf_core::{DefId, EntityId, PlayerId};
use hf_sim::{BuildingState, Command, Entity, World};
use macroquad::prelude::{
    Color, KeyCode, draw_rectangle, draw_rectangle_lines, draw_text, is_key_pressed,
};

/// Width of the overlay panel in pixels.
pub const PANEL_W: f32 = 300.0;
/// Distance of the overlay's right edge from the viewport's right edge.
const PANEL_RIGHT_INSET: f32 = 20.0;
/// Top edge of the overlay, kept clear of the HUD bar.
const PANEL_TOP: f32 = 48.0;
const PAD: f32 = 10.0;
const TITLE_FONT: f32 = 20.0;
const LINE_FONT: f32 = 15.0;
const LINE_H: f32 = 18.0;

const PANEL_BG: Color = Color::new(0.05, 0.06, 0.09, 0.88);
const PANEL_BORDER: Color = Color::new(0.45, 0.48, 0.55, 0.95);
const TITLE_COLOR: Color = Color::new(1.0, 0.92, 0.70, 1.0);
const BUILDING_COLOR: Color = Color::new(0.95, 0.96, 0.98, 1.0);
const ITEM_COLOR: Color = Color::new(0.78, 0.82, 0.88, 1.0);
const RESEARCH_COLOR: Color = Color::new(0.72, 0.88, 1.0, 1.0);
const EMPTY_COLOR: Color = Color::new(0.60, 0.63, 0.70, 0.95);

/// One own building's production queue and active research.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueEntry {
    pub building: EntityId,
    /// Building display name, or its key when no display name exists.
    pub name: String,
    /// Queued unit display name/key and ticks left.
    pub items: Vec<(String, u32)>,
    /// Active technology display name/key and remaining ticks.
    pub research: Option<(String, u32)>,
}

fn display_name(name: &str, key: &str) -> String {
    if name.is_empty() {
        key.to_owned()
    } else {
        name.to_owned()
    }
}

fn missing_def(def: DefId) -> String {
    format!("#{}", def.0)
}

/// Every own live building with a non-empty queue or active research, in
/// ascending `EntityId` order.
pub fn entries(world: &World, player: PlayerId) -> Vec<QueueEntry> {
    let mut rows = Vec::new();
    for entity in world.entities.iter() {
        if entity.owner != player || entity.hp <= 0 {
            continue;
        }
        let Some(building) = entity.building.as_ref() else {
            continue;
        };
        if building.queue.is_empty() && building.research.is_none() {
            continue;
        }
        let name = match world.data.building(entity.def) {
            Some(def) => display_name(&def.name, &def.key),
            None => missing_def(entity.def),
        };
        let items = building
            .queue
            .iter()
            .map(|item| {
                let label = match world.data.unit(item.def) {
                    Some(def) => display_name(&def.name, &def.key),
                    None => missing_def(item.def),
                };
                (label, item.ticks_left)
            })
            .collect();
        let research = building.research.map(|(def, ticks)| {
            let label = match world.data.tech(def) {
                Some(tech) => display_name(&tech.name, &tech.key),
                None => missing_def(def),
            };
            (label, ticks)
        });
        rows.push(QueueEntry {
            building: entity.id,
            name,
            items,
            research,
        });
    }
    rows.sort_by_key(|entry| entry.building);
    rows
}

/// State of the production overlay.
#[derive(Default)]
pub struct QueuePanel {
    pub open: bool,
}

impl QueuePanel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Toggles the panel when `Tab` is pressed this frame.
    pub fn handle_input(&mut self) {
        if is_key_pressed(KeyCode::Tab) {
            self.toggle();
        }
    }

    /// Draws the overlay in the upper-right when open; nothing when closed.
    pub fn draw(&self, world: &World, player: PlayerId, vp: (f32, f32)) {
        if !self.open {
            return;
        }
        let rows = entries(world, player);
        let line_count: usize = rows
            .iter()
            .map(|row| 1 + row.items.len() + usize::from(row.research.is_some()))
            .sum::<usize>()
            .max(1);
        let x = (vp.0 - PANEL_RIGHT_INSET - PANEL_W).max(4.0);
        let y = PANEL_TOP;
        let height = PAD * 2.0 + TITLE_FONT + line_count as f32 * LINE_H;
        draw_rectangle(x, y, PANEL_W, height, PANEL_BG);
        draw_rectangle_lines(x, y, PANEL_W, height, 1.0, PANEL_BORDER);
        draw_text(
            "Production",
            x + PAD,
            y + PAD + TITLE_FONT,
            TITLE_FONT,
            TITLE_COLOR,
        );
        let text_x = x + PAD;
        let mut baseline = y + PAD + TITLE_FONT + LINE_H;
        if rows.is_empty() {
            draw_text("No production", text_x, baseline, LINE_FONT, EMPTY_COLOR);
            return;
        }
        for row in &rows {
            draw_text(&row.name, text_x, baseline, LINE_FONT, BUILDING_COLOR);
            baseline += LINE_H;
            for (name, ticks) in &row.items {
                let line = format!("  {name}  {ticks}t");
                draw_text(&line, text_x, baseline, LINE_FONT, ITEM_COLOR);
                baseline += LINE_H;
            }
            if let Some((name, ticks)) = &row.research {
                let line = format!("  Research: {name}  {ticks}t");
                draw_text(&line, text_x, baseline, LINE_FONT, RESEARCH_COLOR);
                baseline += LINE_H;
            }
        }
    }
}

/// True for a live, own, finished building.
fn trainable(entity: &Entity, player: PlayerId) -> bool {
    entity.owner == player
        && entity.hp > 0
        && entity
            .building
            .as_ref()
            .is_some_and(BuildingState::is_complete)
}

fn queue_len(world: &World, id: EntityId) -> usize {
    world
        .entities
        .get(id)
        .and_then(|entity| entity.building.as_ref())
        .map_or(0, |building| building.queue.len())
}

/// Spreads `count` training orders across the selected buildings of the
/// primary's type, always adding the next unit to the shortest queue.
///
/// Candidates are the unique live own complete buildings in `buildings` with
/// the primary's def (all eligible ones if the primary is invalid). Fewer than
/// two candidates yields one `Train` on the primary (or the first candidate);
/// otherwise one `Train` per candidate that received units, in input order.
/// `count == 0` yields no commands. The world is never mutated.
pub fn spread_train_commands(
    world: &World,
    player: PlayerId,
    buildings: &[EntityId],
    primary: EntityId,
    def: DefId,
    count: u16,
) -> Vec<Command> {
    if count == 0 {
        return Vec::new();
    }
    let primary_entity = world
        .entities
        .get(primary)
        .filter(|entity| trainable(entity, player));
    let primary_def = primary_entity.map(|entity| entity.def);
    let mut candidates: Vec<EntityId> = Vec::new();
    for &id in buildings {
        if candidates.contains(&id) {
            continue;
        }
        let Some(entity) = world.entities.get(id) else {
            continue;
        };
        if !trainable(entity, player) {
            continue;
        }
        if let Some(required) = primary_def
            && entity.def != required
        {
            continue;
        }
        candidates.push(id);
    }
    if candidates.len() <= 1 {
        let building = if primary_entity.is_some() {
            primary
        } else {
            candidates.first().copied().unwrap_or(primary)
        };
        return vec![Command::Train {
            building,
            def,
            count,
        }];
    }
    let mut loads: Vec<usize> = candidates.iter().map(|&id| queue_len(world, id)).collect();
    let mut assigned = vec![0u16; candidates.len()];
    for _ in 0..count {
        let mut best = 0usize;
        for (index, &load) in loads.iter().enumerate().skip(1) {
            if load < loads[best] {
                best = index;
            }
        }
        assigned[best] += 1;
        loads[best] += 1;
    }
    let mut commands = Vec::new();
    for (index, &building) in candidates.iter().enumerate() {
        if assigned[index] > 0 {
            commands.push(Command::Train {
                building,
                def,
                count: assigned[index],
            });
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use hf_core::Tile;
    use hf_data::Cost;
    use hf_sim::QueueItem;

    use super::*;

    fn building(world: &mut World, key: &str, owner: PlayerId, tile: u16) -> EntityId {
        let def = world.data.building_key(key).expect("building def");
        let tile = Tile {
            x: tile * 5,
            y: tile * 5,
        };
        world.spawn_building(def, owner, tile).expect("spawns")
    }
    fn state(world: &mut World, id: EntityId) -> &mut BuildingState {
        world
            .entities
            .get_mut(id)
            .and_then(|e| e.building.as_mut())
            .expect("building")
    }

    fn set_queue(world: &mut World, id: EntityId, def: DefId, len: u32) {
        for i in 0..len {
            state(world, id).queue.push(QueueItem {
                def,
                ticks_left: 100 * (i + 1),
                paid: Cost::default(),
            });
        }
    }

    fn train(building: EntityId, def: DefId, count: u16) -> Command {
        Command::Train {
            building,
            def,
            count,
        }
    }

    fn stale() -> EntityId {
        EntityId {
            index: 99,
            generation: 1,
        }
    }

    #[test]
    fn entries_lists_own_busy_buildings_in_id_order() {
        let mut world = World::new(7);
        let settler = world.data.unit_key("settler").expect("settler");
        let tech_def = world.data.tech_key("era_2").expect("era_2");
        let tech_name = world.data.tech(tech_def).expect("tech").name.clone();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let hall = building(&mut world, "hall", p0, 1);
        building(&mut world, "cottage", p0, 2);
        let watch = building(&mut world, "watchtower", p0, 3);
        let enemy = building(&mut world, "hall", p1, 4);
        let dead = building(&mut world, "hall", p0, 5);
        set_queue(&mut world, hall, settler, 2);
        state(&mut world, hall).research = Some((tech_def, 42));
        state(&mut world, watch).research = Some((tech_def, 7));
        set_queue(&mut world, enemy, settler, 1);
        set_queue(&mut world, dead, settler, 1);
        world.entities.get_mut(dead).expect("dead").hp = 0;
        let rows = entries(&world, p0);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].building, hall);
        assert_eq!(rows[0].name, "Hall");
        let settler_name = "Settler".to_owned();
        assert_eq!(
            rows[0].items,
            vec![(settler_name.clone(), 100), (settler_name, 200)]
        );
        assert_eq!(rows[0].research, Some((tech_name.clone(), 42)));
        assert_eq!(rows[1].building, watch);
        assert_eq!(rows[1].name, "Watchtower");
        assert!(rows[1].items.is_empty());
        assert_eq!(rows[1].research, Some((tech_name, 7)));
        assert!(entries(&world, PlayerId(2)).is_empty());
    }

    #[test]
    fn spread_distributes_to_the_shortest_queues_in_input_order() {
        let mut world = World::new(7);
        let settler = world.data.unit_key("settler").expect("settler");
        let p0 = PlayerId(0);
        let first = building(&mut world, "hall", p0, 1);
        let second = building(&mut world, "hall", p0, 2);
        let third = building(&mut world, "hall", p0, 3);
        let barracks = building(&mut world, "barracks", p0, 4);
        let enemy = building(&mut world, "hall", PlayerId(1), 5);
        set_queue(&mut world, first, settler, 2);
        set_queue(&mut world, third, settler, 1);
        let selected = [first, second, third, barracks, enemy, first];
        let commands = spread_train_commands(&world, p0, &selected, first, settler, 6);
        // Loads [2, 0, 1] grow to [3, 3, 3]; ties pick the earlier input.
        assert_eq!(
            commands,
            vec![
                train(first, settler, 1),
                train(second, settler, 3),
                train(third, settler, 2),
            ]
        );
        assert_eq!(queue_len(&world, first), 2, "world must not be mutated");
    }

    #[test]
    fn spread_falls_back_to_one_command_and_handles_invalid_primary() {
        let mut world = World::new(7);
        let settler = world.data.unit_key("settler").expect("settler");
        let p0 = PlayerId(0);
        let hall = building(&mut world, "hall", p0, 1);
        let second = building(&mut world, "hall", p0, 2);
        let barracks = building(&mut world, "barracks", p0, 3);
        let commands = spread_train_commands(&world, p0, &[hall, barracks], hall, settler, 5);
        assert_eq!(commands, vec![train(hall, settler, 5)]);
        let commands = spread_train_commands(&world, p0, &[barracks], stale(), settler, 3);
        assert_eq!(commands, vec![train(barracks, settler, 3)]);
        // Invalid primary: no type filter, and ties go to input order.
        let commands = spread_train_commands(&world, p0, &[hall, second], stale(), settler, 3);
        assert_eq!(
            commands,
            vec![train(hall, settler, 2), train(second, settler, 1)]
        );
        let zero = spread_train_commands(&world, p0, &[hall, second], hall, settler, 0);
        assert!(zero.is_empty());
    }
}
