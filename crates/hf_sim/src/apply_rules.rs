//! `Resign` and `Cheat` command handlers (phase 19).

use hf_core::PlayerId;

use crate::command::Command;
use crate::event::SimEvent;
use crate::world::World;

/// `Resign`: marks the issuer inactive and lets victory eliminate them.
pub(crate) fn resign(world: &mut World, issuer: PlayerId, events: &mut Vec<SimEvent>) -> bool {
    let Some(player) = world.players.get_mut(issuer.index()) else {
        return false;
    };
    if !player.active {
        return false;
    }
    player.active = false;
    events.push(SimEvent::Eliminated { player: issuer });
    true
}

/// `Cheat { code }`: only honoured when `settings.cheats` is enabled.
///
/// Table: 1 = +1000 of each resource (whole units), 2 = reveal the whole map,
/// 3 = instantly research every normal technology of the issuer's era,
/// 4 = end the match with the issuer as winner.
pub(crate) fn cheat(
    world: &mut World,
    issuer: PlayerId,
    cmd: &Command,
    events: &mut Vec<SimEvent>,
) -> bool {
    let Command::Cheat { code } = cmd else {
        return false;
    };
    if !world.settings.cheats || world.player(issuer).is_none() {
        return false;
    }
    match code {
        1 => {
            let Some(player) = world.players.get_mut(issuer.index()) else {
                return false;
            };
            for amount in &mut player.resources {
                *amount = amount.saturating_add(1_000_000);
            }
            true
        }
        2 => {
            let len = usize::from(world.map.width()) * usize::from(world.map.height());
            let Some(player) = world.players.get_mut(issuer.index()) else {
                return false;
            };
            player.vision = vec![2; len];
            true
        }
        3 => {
            let Some(era) = world.player(issuer).map(|player| player.era) else {
                return false;
            };
            let Some(player) = world.player(issuer) else {
                return false;
            };
            let missing: Vec<hf_core::DefId> = world
                .data
                .techs()
                .filter(|tech| {
                    tech.era == era
                        && tech.kind == hf_data::TechKind::Normal
                        && world.faction_allows_def(issuer, tech.def_id)
                        && !player.techs.contains(&tech.def_id)
                })
                .map(|tech| tech.def_id)
                .collect();
            let mut changed = false;
            for tech in missing {
                crate::systems::research::apply_normal(world, issuer, tech);
                events.push(SimEvent::ResearchDone {
                    player: issuer,
                    def: tech,
                });
                changed = true;
            }
            changed
        }
        4 => {
            let condition = world.victory.condition;
            world.end_match(Some(issuer), condition, events);
            true
        }
        _ => false,
    }
}
