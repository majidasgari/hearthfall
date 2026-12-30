//! Battle-demo state, its scripted AttackMove and per-tick event accounting.

use hf_core::EntityId;
use hf_sim::SimEvent;

use crate::app::{App, Demo};
use crate::app_battle::{battle_attack_move, battle_summary};

/// Running totals of the `--demo battle` script.
#[derive(Default)]
pub struct BattleState {
    /// Player-0 units that AttackMove across the middle on the first tick.
    pub army: Vec<EntityId>,
    /// Total damage from every `Dealt` event of the run.
    pub damage: i64,
    /// Number of `ProjectileFired` events of the run.
    pub projectiles: u32,
    /// True once the scripted AttackMove was submitted.
    pub started: bool,
}

impl App {
    /// Submits the battle demo's AttackMove on the first tick of turn 0.
    pub(crate) fn script_battle(&mut self, turn: u32, tick_in_turn: u32) {
        if self.demo != Demo::Battle || self.battle.started || turn != 0 || tick_in_turn != 0 {
            return;
        }
        self.battle.started = true;
        if self.battle.army.is_empty() {
            return;
        }
        if let Some(session) = self.session.as_mut() {
            session.submit(vec![battle_attack_move(&self.battle.army)]);
        }
    }

    /// Accumulates battle totals and pushes own attack alerts from this tick's events.
    pub(crate) fn record_events(&mut self, events: &[SimEvent]) {
        for event in events {
            match event {
                SimEvent::Dealt { amount, .. } => {
                    self.battle.damage = self.battle.damage.saturating_add(i64::from(*amount));
                }
                SimEvent::ProjectileFired { .. } => {
                    self.battle.projectiles = self.battle.projectiles.saturating_add(1);
                }
                SimEvent::Converted { .. } => {
                    self.support.converted = self.support.converted.saturating_add(1);
                }
                SimEvent::Message { text } => {
                    self.messages.push(text.clone());
                    if self.messages.len() > 4 {
                        let excess = self.messages.len() - 4;
                        self.messages.drain(..excess);
                    }
                }
                SimEvent::MoveCamera { tile } => {
                    self.camera.focus_tile(*tile);
                }
                _ => {}
            }
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let world = session.world();
        let me = session.local_player();
        for event in events {
            self.alerts.push_from_event(event, world, me);
        }
    }

    /// The `--demo battle` summary line, or `None` without a session.
    pub fn battle_summary_line(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        Some(battle_summary(
            session.world(),
            self.battle.damage,
            self.battle.projectiles,
        ))
    }
}
