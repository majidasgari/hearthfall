//! End-of-demo summary lines for the scripted match, pathing and economy runs.

use crate::app::{App, Demo};
use crate::setup::PATHING_CROSS_X;
use crate::ui::hud::gatherer_counts;

impl App {
    /// The summary line printed when the scripted match demo ends.
    pub fn match_summary(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        let world = session.world();
        let moved = self
            .settler_ids
            .iter()
            .zip(&self.settler_spawns)
            .filter(|&(id, spawn)| {
                world
                    .entities
                    .get(*id)
                    .is_some_and(|entity| entity.pos != *spawn)
            })
            .count();
        Some(format!(
            "demo match: units {} selected {} ticks {} moved {}",
            world.entities.len(),
            self.selection.len(),
            world.tick,
            moved
        ))
    }

    /// Number of live units strictly past the choke wall (`pos.x > 31_000`).
    pub fn units_across(&self) -> usize {
        let Some(session) = self.session.as_ref() else {
            return 0;
        };
        session
            .world()
            .entities
            .iter()
            .filter(|entity| entity.unit.is_some() && entity.pos.x > PATHING_CROSS_X)
            .count()
    }

    /// The summary line printed when the running demo ends, if it has one.
    pub fn summary(&self) -> Option<String> {
        match self.demo {
            Demo::Match => self.match_summary(),
            Demo::Pathing => {
                let session = self.session.as_ref()?;
                let world = session.world();
                let units = world
                    .entities
                    .iter()
                    .filter(|entity| entity.unit.is_some())
                    .count();
                Some(format!(
                    "demo pathing: units {units} across {} ticks {}",
                    self.units_across(),
                    world.tick
                ))
            }
            Demo::Economy => self.economy_summary(),
            Demo::Build => self.build_summary(),
            Demo::Tech => self.tech_summary(),
            Demo::Battle => self.battle_summary_line(),
            Demo::Fog => {
                let session = self.session.as_ref()?;
                Some(crate::fog_demo::fog_summary(
                    session.world(),
                    session.local_player(),
                ))
            }
            Demo::Siege => Some(crate::app_siege::siege_summary(
                self.session.as_ref()?.world(),
            )),
            Demo::Naval => Some(crate::app_naval::naval_summary(
                self.session.as_ref()?.world(),
            )),
            Demo::Support => Some(crate::app_support::support_summary(
                self.session.as_ref()?.world(),
                self.support.converted,
            )),
            Demo::Factions => Some(crate::app_faction::faction_summary(
                self.session.as_ref()?.world(),
                &self.faction.p0_faction,
                &self.faction.p1_faction,
            )),
            Demo::Maps => self.map_summary.clone(),
            Demo::Postgame => self.postgame_summary(),
            _ => None,
        }
    }

    /// The summary line printed when the build demo ends.
    pub fn build_summary(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        let world = session.world();
        let player = session.local_player();
        let buildings = world
            .entities
            .iter()
            .filter(|entity| entity.building.is_some())
            .count();
        let complete = world
            .entities
            .iter()
            .filter(|entity| {
                entity
                    .building
                    .as_ref()
                    .is_some_and(|building| building.is_complete())
            })
            .count();
        let units = world
            .entities
            .iter()
            .filter(|entity| entity.unit.is_some() && entity.resource.is_none())
            .count();
        let used = world.pop_used(player);
        let cap = world.pop_cap(player);
        let queue = self
            .build_hall
            .and_then(|id| world.entities.get(id))
            .and_then(|entity| entity.building.as_ref())
            .map_or(0, |building| building.queue.len());
        Some(format!(
            "demo build: buildings {buildings} complete {complete} units {units} pop {used}/{cap} queue {queue}"
        ))
    }

    /// The summary line printed when the economy demo ends: totals in whole units
    /// and the gatherer counts for food/timber/gold/stone.
    pub fn economy_summary(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        let world = session.world();
        let player = world.player(session.local_player())?;
        let resources = player.resources;
        let gatherers = gatherer_counts(world, session.local_player());
        Some(format!(
            "demo economy: food {} timber {} gold {} stone {} gatherers {}/{}/{}/{}",
            resources[0] / 1000,
            resources[1] / 1000,
            resources[2] / 1000,
            resources[3] / 1000,
            gatherers[0],
            gatherers[1],
            gatherers[2],
            gatherers[3]
        ))
    }

    /// The summary line printed when the tech demo ends.
    pub fn tech_summary(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        let world = session.world();
        let player = world.player(session.local_player())?;
        let research = self
            .tech_hall
            .and_then(|id| world.entities.get(id))
            .and_then(|entity| entity.building.as_ref())
            .and_then(|building| building.research)
            .and_then(|(def, _)| world.data.tech(def))
            .map(|tech| tech.key.clone())
            .unwrap_or_else(|| "none".to_owned());
        Some(format!(
            "demo tech: era {} techs {} food {} research {}",
            player.era,
            player.techs.len(),
            player.resources[0] / 1000,
            research
        ))
    }
}
