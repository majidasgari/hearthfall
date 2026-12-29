//! Client fog-of-war glue: ping input, the `--demo fog` script and the
//! last-seen memory of enemy buildings.

use hf_core::{EntityId, PlayerId, Pos};
use hf_net::LocalSession;
use hf_sim::World;
use macroquad::prelude::{KeyCode, is_key_pressed};

use crate::app::{App, Demo};
use crate::selection::Selection;

/// Command-panel slot whose hotkey is `P` (`HOTKEY_LABELS[9]` in
/// `ui::command_panel`).
const PING_KEY_SLOT: usize = 9;

/// `(session, outriders, spawns)` tuple used by `App::new` for `--demo fog`.
pub(crate) fn fog_setup_parts() -> (Option<LocalSession>, Vec<EntityId>, Vec<Pos>) {
    let setup = crate::fog_demo::fog_setup();
    (Some(setup.session), setup.outriders, Vec::new())
}

impl App {
    /// `P` places a ping at the hovered tile; the minimap shows it for 1.5 s.
    pub(crate) fn place_ping(&mut self) {
        if !is_key_pressed(KeyCode::P) {
            return;
        }
        let Some(tile) = self.hover else {
            return;
        };
        let Some(session) = self.session.as_ref() else {
            return;
        };
        // `P` is also the command-panel hotkey for slot 9. While the panel
        // shows an enabled button there, the key belongs to the panel and no
        // ping is placed; otherwise the key places a ping.
        if panel_uses_slot(
            session.world(),
            session.local_player(),
            &self.selection,
            self.selected_building,
            PING_KEY_SLOT,
        ) {
            return;
        }
        let tick = session.world().tick;
        self.pings.add(Pos::tile_center(tile), tick);
    }

    /// Fog demo: on the first tick of turn 0 orders the two outriders toward
    /// the middle. The command executes two turns later through the input delay.
    pub(crate) fn script_fog(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != Demo::Fog || self.scripted_first || turn != 0 || tick_in_turn != 0 {
            return;
        }
        self.scripted_first = true;
        let command = crate::fog_demo::fog_script(&self.settler_ids);
        if let Some(session) = self.session.as_mut() {
            session.submit(vec![command]);
        }
    }
}

/// True when the command panel currently shows an enabled button on `slot`.
fn panel_uses_slot(
    world: &World,
    me: PlayerId,
    selection: &Selection,
    building: Option<EntityId>,
    slot: usize,
) -> bool {
    crate::ui::command_panel_actions::panel_buttons(world, &world.data, me, selection, building)
        .iter()
        .any(|button| button.slot == slot && button.enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hf_core::Tile;
    use hf_sim::Pos;

    fn spawn_unit(world: &mut World, key: &str, tile: Tile) -> EntityId {
        let def = world.data.unit_key(key).expect("unit definition");
        world
            .spawn_unit(def, PlayerId(0), Pos::tile_center(tile))
            .expect("unit spawns")
    }

    #[test]
    fn p_belongs_to_the_command_panel_only_when_slot_nine_is_enabled() {
        let mut world = World::new(7);
        let me = PlayerId(0);
        let empty = Selection::default();
        assert!(
            !panel_uses_slot(&world, me, &empty, None, PING_KEY_SLOT),
            "no selection means no command panel"
        );

        let settler = spawn_unit(&mut world, "settler", Tile { x: 10, y: 10 });
        let mut builders = Selection::default();
        builders.add(&[settler]);
        assert!(
            panel_uses_slot(&world, me, &builders, None, PING_KEY_SLOT),
            "a selected builder shows the building palette on slot 9"
        );

        let levy = spawn_unit(&mut world, "levy", Tile { x: 11, y: 10 });
        let mut soldiers = Selection::default();
        soldiers.add(&[levy]);
        assert!(
            !panel_uses_slot(&world, me, &soldiers, None, PING_KEY_SLOT),
            "a non-builder selection only uses the stance slots"
        );
    }
}
