//! The game shell: the simulation world plus per-player AI states and thinking.

use std::collections::BTreeMap;

use hf_core::{EntityId, PlayerId, Pos};
use hf_sim::{Command, SimEvent, World};

use crate::state::{AiPhase, AiState};
use crate::{build_order, difficulty::AiDifficulty, economy, military, naval, scout};

/// Ticks between two thinking passes of one AI player.
const AI_THINK_TICKS: u32 = 10;
/// Settlers within this many tiles of their Hall count as near it for TownBell.
const SETTLER_NEAR_HALL_TILES: i32 = 6;

#[derive(Copy, Clone)]
struct EntitySnap {
    id: EntityId,
    owner: PlayerId,
    pos: Pos,
    settler: bool,
}

/// One match: the simulation world and per-player AI state.
pub struct Game {
    pub world: World,
    pub ais: Vec<AiState>,
}

impl Game {
    /// Creates a game with a fresh world for `seed` and no AI players.
    pub fn new(seed: u64) -> Self {
        Self {
            world: World::new(seed),
            ais: Vec::new(),
        }
    }

    /// Wraps an existing world (used by local sessions and tests).
    pub fn from_world(world: World) -> Self {
        Self {
            world,
            ais: Vec::new(),
        }
    }

    /// Adds AI players (sorted by player id) to this match.
    pub fn with_ais(mut self, ais: Vec<(PlayerId, AiDifficulty)>) -> Self {
        for (player, difficulty) in ais {
            if let Some(slot) = self.world.players.get_mut(player.index()) {
                slot.harvest_bonus_permille = difficulty.harvest_bonus_permille();
            }
            self.ais.push(AiState::new(player, difficulty));
        }
        self.ais.sort_by_key(|state| state.player.0);
        self
    }

    /// Runs the AI thinking hooks, then advances the world by one tick.
    ///
    /// Every AI whose slot matches `tick % 10` and whose think interval has
    /// elapsed submits its commands; all commands are grouped by player id
    /// (network commands first, then that player's AI commands in order of
    /// generation) before one `World::step`.
    pub fn step(&mut self, cmds: &[(PlayerId, Command)], events: &mut Vec<SimEvent>) {
        let tick = self.world.tick;
        let snapshots: Vec<EntitySnap> = self
            .world
            .entities
            .iter()
            .filter(|entity| entity.owner.is_player())
            .map(|entity| EntitySnap {
                id: entity.id,
                owner: entity.owner,
                pos: entity.pos,
                settler: entity.unit.is_some()
                    && self
                        .world
                        .data
                        .unit(entity.def)
                        .is_some_and(|def| def.key == "settler"),
            })
            .collect();
        let halls: Vec<(PlayerId, Pos)> = self
            .world
            .entities
            .iter()
            .filter(|entity| entity.owner.is_player() && entity.building.is_some())
            .filter_map(|entity| {
                let def = self.world.data.building(entity.def)?;
                (def.key == "hall").then_some((entity.owner, entity.pos))
            })
            .collect();
        let ai_cmds = self.collect_ai_commands();

        let mut grouped: BTreeMap<u8, Vec<(PlayerId, Command)>> = BTreeMap::new();
        for (player, command) in cmds {
            grouped
                .entry(player.0)
                .or_default()
                .push((*player, command.clone()));
        }
        for (player, command) in ai_cmds {
            grouped.entry(player.0).or_default().push((player, command));
        }
        let all: Vec<(PlayerId, Command)> = grouped.into_values().flatten().collect();
        let start = events.len();
        self.world.step(&all, events);

        for event in events[start..].iter() {
            let SimEvent::Attacked { target, by } = *event else {
                continue;
            };
            let snap = snapshots.iter().find(|snap| snap.id == target);
            let owner = snap.map(|snap| snap.owner).or_else(|| {
                self.world
                    .entities
                    .get(target)
                    .map(|entity| entity.owner)
                    .or_else(|| {
                        snapshots
                            .iter()
                            .find_map(|snap| (snap.id == target).then_some(snap.owner))
                    })
            });
            let Some(owner) = owner else {
                continue;
            };
            let near_hall = snap.is_some_and(|snap| {
                snap.settler
                    && halls.iter().any(|(player, pos)| {
                        *player == owner
                            && snap.pos.chebyshev_tiles(*pos) <= SETTLER_NEAR_HALL_TILES
                    })
            });
            for state in self.ais.iter_mut() {
                if state.player != owner {
                    continue;
                }
                let reaction = state.difficulty.reaction_ticks();
                let window = reaction.saturating_add(crate::state::DEFEND_WINDOW_TICKS);
                let expired = state
                    .attacked_at
                    .is_some_and(|t| tick.saturating_sub(t) > window);
                if state.attacked_at.is_none() || expired {
                    state.attacked_at = Some(tick);
                    state.attacked_by = Some(by);
                    state.attacked_target = Some(target);
                    state.attacked_settler_near_hall = near_hall;
                } else {
                    state.attacked_by = Some(by);
                    state.attacked_target = Some(target);
                    state.attacked_settler_near_hall |= near_hall;
                }
            }
        }
    }

    /// Runs every due AI thinking pass and returns that tick's AI commands in
    /// deterministic player-id order.
    fn collect_ai_commands(&mut self) -> Vec<(PlayerId, Command)> {
        let tick = self.world.tick;
        let mut ai_cmds: BTreeMap<u8, Vec<(PlayerId, Command)>> = BTreeMap::new();
        for state in self.ais.iter_mut() {
            if state.phase == AiPhase::Resigned {
                continue;
            }
            let slot = state.player.0 as u32;
            if tick % AI_THINK_TICKS != slot {
                continue;
            }
            if tick < state.last_think_tick
                || tick - state.last_think_tick < state.difficulty.think_interval_ticks()
            {
                continue;
            }
            state.last_think_tick = tick;
            let mut out = Vec::new();
            {
                let world = &self.world;
                scout::think(world, state, &mut out);
                economy::think(world, state, &mut out);
                build_order::think(world, state, &mut out);
                military::think(world, state, &mut out);
                naval::think(world, state, &mut out);
            }
            let entry = ai_cmds.entry(state.player.0).or_default();
            for command in out {
                entry.push((state.player, command));
            }
        }
        ai_cmds.into_values().flatten().collect()
    }

    /// Checksum of the simulation state (AI state is not part of it).
    pub fn checksum(&self) -> u64 {
        self.world.checksum()
    }

    /// World tick, exposed so callers can inspect the match clock.
    pub fn tick(&self) -> u32 {
        self.world.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_builds_a_world_with_the_same_seed_checksum() {
        assert_eq!(Game::new(7).checksum(), Game::new(7).checksum());
        assert_ne!(Game::new(1).checksum(), Game::new(2).checksum());
        assert_eq!(Game::new(7).world.data.unit_count(), 54);
        assert_eq!(Game::new(7).tick(), 0);
        assert!(Game::new(7).ais.is_empty());
    }

    #[test]
    fn from_world_keeps_state_and_step_advances_it() {
        let world = World::new(3);
        let checksum = world.checksum();
        let mut game = Game::from_world(world);
        assert_eq!(game.checksum(), checksum);

        let mut events = Vec::new();
        game.step(&[], &mut events);
        assert_eq!(game.tick(), 1);
        assert_ne!(game.checksum(), checksum);
        assert!(events.is_empty());
    }

    #[test]
    fn brutal_harvest_bonus_applies_to_gather_deposits() {
        use hf_core::Tile;
        use hf_sim::Pos;

        let mut world = World::new(9);
        let hall = world.data.building_key("hall").expect("hall");
        let berry = world.data.node_key("berry_bush").expect("berry");
        let settler = world.data.unit_key("settler").expect("settler");
        world
            .spawn_building(hall, PlayerId(0), Tile { x: 4, y: 4 })
            .expect("hall");
        let site = world
            .spawn_resource(berry, Tile { x: 10, y: 8 })
            .expect("berry");
        let unit = world
            .spawn_unit(settler, PlayerId(0), Pos::tile_center(Tile { x: 10, y: 9 }))
            .expect("settler");
        world.players[0].harvest_bonus_permille = 1200;
        let start = world.players[0].resources[0];
        let mut events = Vec::new();
        world.step(
            &[(
                PlayerId(0),
                Command::Gather {
                    units: vec![unit],
                    target: site,
                    queue: false,
                },
            )],
            &mut events,
        );
        for _ in 0..4000 {
            world.step(&[], &mut events);
            if world.players[0].resources[0] > start {
                break;
            }
        }
        assert_eq!(world.players[0].resources[0] - start, 12_000);
    }

    #[test]
    fn ai_never_issues_two_commands_for_the_same_unit_in_one_tick() {
        use hf_core::Tile;
        use hf_sim::{Map, Pos, Terrain};

        let mut world = World::new(31);
        world.map = Map::new(48, 48, Terrain::Shallows);
        for y in 6..=20 {
            for x in 6..=20 {
                world.map.set_terrain(Tile { x, y }, Terrain::Grass);
            }
        }
        let hall = world.data.building_key("hall").expect("hall");
        let settler = world.data.unit_key("settler").expect("settler");
        let outrider = world.data.unit_key("outrider").expect("outrider");
        let berry = world.data.node_key("berry_bush").expect("berry");
        let tree = world.data.node_key("tree").expect("tree");
        world
            .spawn_building(hall, PlayerId(0), Tile { x: 9, y: 9 })
            .expect("hall");
        world
            .spawn_resource(berry, Tile { x: 14, y: 12 })
            .expect("berry");
        world
            .spawn_resource(tree, Tile { x: 12, y: 15 })
            .expect("tree");
        for (x, y) in [(12u16, 16u16), (14, 16), (16, 16)] {
            world
                .spawn_unit(settler, PlayerId(0), Pos::tile_center(Tile { x, y }))
                .expect("settler");
        }
        world
            .spawn_unit(
                outrider,
                PlayerId(0),
                Pos::tile_center(Tile { x: 13, y: 14 }),
            )
            .expect("outrider");
        world.reveal_owner_tiles(PlayerId(0), Tile { x: 12, y: 14 }, 30);
        let mut game =
            Game::from_world(world).with_ais(vec![(PlayerId(0), AiDifficulty::Standard)]);
        let mut events = Vec::new();
        for _ in 0..300 {
            let cmds = game.collect_ai_commands();
            let mut seen: Vec<EntityId> = Vec::new();
            for (_, command) in &cmds {
                let units = match command {
                    Command::Move { units, .. }
                    | Command::AttackMove { units, .. }
                    | Command::Attack { units, .. }
                    | Command::Gather { units, .. }
                    | Command::Build { units, .. }
                    | Command::Repair { units, .. }
                    | Command::Patrol { units, .. }
                    | Command::Guard { units, .. }
                    | Command::Follow { units, .. }
                    | Command::Stop { units }
                    | Command::SetStance { units, .. }
                    | Command::SetFormation { units, .. }
                    | Command::Garrison { units, .. }
                    | Command::Deploy { units, .. } => units,
                    _ => continue,
                };
                for &id in units {
                    assert!(
                        !seen.contains(&id),
                        "unit {id:?} referenced twice in tick {}: {cmds:?}",
                        game.world.tick
                    );
                    seen.push(id);
                }
            }
            events.clear();
            game.world.step(&cmds, &mut events);
        }
    }

    #[test]
    fn with_ais_sets_brutal_bonus_and_sorts_players() {
        let game = Game::new(1).with_ais(vec![
            (PlayerId(2), AiDifficulty::Brutal),
            (PlayerId(0), AiDifficulty::Easy),
        ]);
        assert_eq!(game.ais.len(), 2);
        assert_eq!(game.ais[0].player, PlayerId(0));
        assert_eq!(game.ais[1].player, PlayerId(2));
        assert_eq!(game.world.players[0].harvest_bonus_permille, 1000);
        assert_eq!(game.world.players[2].harvest_bonus_permille, 1200);
    }
}
