//! Naval AI: harbor, fishing skiffs, war galleys and squadron engagements.
//! Read-only on [`World`]; every action is a [`Command`] validated by the sim.

use hf_core::{DefId, EntityId, PlayerId, Pos, Resource, Tile};
use hf_data::Cost;
use hf_sim::path::MoveLayer;
use hf_sim::{Command, Order, World};

use crate::state::{AiPhase, AiState, claimed_units};

const HARBOR_SEARCH_RADIUS: i32 = 30;
const HARBOR_QUEUE_LIMIT: usize = 2;
const ALERT_TILES: i32 = 12;
const DIRECT_ATTACK_TILES: i32 = 6;
/// Target war galleys by skill level (Novice/Easy train none).
const WAR_GALLEY_TARGETS: [u16; 5] = [0, 0, 2, 3, 4];

/// Read-only view of one AI player's naval decision context.
struct Ctx<'a> {
    world: &'a World,
    player: PlayerId,
    skill: u8,
    use_fog: bool,
}

/// Runs one naval thinking pass for `state`'s player and appends commands.
pub fn think(world: &World, state: &mut AiState, cmds: &mut Vec<Command>) {
    if state.phase == AiPhase::Resigned {
        return;
    }
    let Some(harbor_def) = world.data.building_key("harbor") else {
        return;
    };
    let ctx = Ctx {
        world,
        player: state.player,
        skill: state.difficulty.skill(),
        use_fog: state.difficulty.use_fog(),
    };
    let Some(hall_pos) = ctx.own_hall_pos() else {
        return;
    };
    let (complete, any) = ctx.own_harbors(harbor_def);
    if let Some(harbor_id) = complete {
        ctx.with_harbor(harbor_id, harbor_def, cmds);
        return;
    }
    if any {
        return;
    }
    let Some(tile) = ctx.find_harbor_tile(harbor_def, hall_pos.tile()) else {
        return;
    };
    let Some(harbor) = world.data.building(harbor_def) else {
        return;
    };
    let cost = world.building_cost(ctx.player, harbor);
    if !ctx.affordable(&cost) {
        return;
    }
    let claimed = claimed_units(cmds);
    let Some(settler) = ctx.pick_settler(Pos::tile_center(tile), &claimed) else {
        return;
    };
    cmds.push(build_cmd(settler, harbor_def, tile));
}

impl Ctx<'_> {
    fn with_harbor(&self, harbor_id: EntityId, harbor_def: DefId, cmds: &mut Vec<Command>) {
        let short = self
            .world
            .entities
            .get(harbor_id)
            .and_then(|e| e.building.as_ref())
            .is_some_and(|b| b.queue.len() < HARBOR_QUEUE_LIMIT);
        if short {
            self.train_ships(harbor_id, harbor_def, cmds);
        }
        self.fight_enemy_ships(cmds);
        self.send_skiffs_fishing(cmds);
    }

    /// Queues at most one ship: fishing skiffs first, then war galleys.
    fn train_ships(&self, harbor_id: EntityId, harbor_def: DefId, cmds: &mut Vec<Command>) {
        let (Some(skiff), Some(galley)) = (
            self.world.data.unit_key("fishing_skiff"),
            self.world.data.unit_key("war_galley"),
        ) else {
            return;
        };
        let (mut q, mut q1, mut q2) = (0u16, 0u16, 0u16);
        let (mut n1, mut n2) = (0u16, 0u16);
        for e in self.world.entities.iter() {
            if e.owner != self.player {
                continue;
            }
            if e.unit.is_some() && e.def == skiff {
                n1 = n1.saturating_add(1);
            }
            if e.unit.is_some() && e.def == galley {
                n2 = n2.saturating_add(1);
            }
            if let Some(b) = e.building.as_ref() {
                q = q.saturating_add(u16::try_from(b.queue.len()).unwrap_or(u16::MAX));
                q1 = q1.saturating_add(b.queue.iter().filter(|i| i.def == skiff).count() as u16);
                q2 = q2.saturating_add(b.queue.iter().filter(|i| i.def == galley).count() as u16);
            }
        }
        let used = self.world.pop_used(self.player).saturating_add(q);
        if used >= self.world.pop_cap(self.player) {
            return;
        }
        let skiff_target = if self.skill < 2 { 1 } else { 2 };
        if n1.saturating_add(q1) < skiff_target && self.can_train(harbor_def, skiff) {
            cmds.push(train_cmd(harbor_id, skiff));
            return;
        }
        let target = WAR_GALLEY_TARGETS[usize::from(self.skill.min(4))];
        if target > 0 && n2.saturating_add(q2) < target && self.can_train(harbor_def, galley) {
            cmds.push(train_cmd(harbor_id, galley));
        }
    }

    /// Engage visible hostile ships with idle warships when at least two exist.
    fn fight_enemy_ships(&self, cmds: &mut Vec<Command>) {
        let data = &self.world.data;
        let claimed = claimed_units(cmds);
        let (mut war_pos, mut units, mut assets) = (Vec::new(), Vec::new(), Vec::new());
        for e in self.world.entities.iter() {
            if e.owner != self.player {
                continue;
            }
            if data.building(e.def).is_some_and(|d| d.key == "harbor") {
                assets.push(e.pos);
            } else if let Some(def) = data.unit(e.def)
                && def.tags.iter().any(|t| t == "ship")
            {
                if def.attack > 0 {
                    war_pos.push(e.pos);
                    if e.unit.as_ref().is_some_and(|u| u.order == Order::Idle)
                        && !claimed.contains(&e.id)
                    {
                        units.push(e.id);
                    }
                } else if def.key == "fishing_skiff" {
                    assets.push(e.pos);
                }
            }
        }
        if war_pos.len() < 2 || units.is_empty() {
            return;
        }
        let mut target: Option<((u8, i64, EntityId), EntityId, Pos)> = None;
        for e in self.world.entities.iter() {
            let ship = data
                .unit(e.def)
                .is_some_and(|d| d.tags.iter().any(|t| t == "ship"));
            let seen = !self.use_fog || self.world.is_visible(self.player, e.pos.tile());
            if e.owner == self.player || e.unit.is_none() || e.hp <= 0 || !ship || !seen {
                continue;
            }
            if !self.world.hostile(self.player, e.owner) {
                continue;
            }
            let near = assets
                .iter()
                .any(|p| p.chebyshev_tiles(e.pos) <= ALERT_TILES);
            let anchors: &[Pos] = if near { &assets } else { &war_pos };
            let mut dist = i64::MAX;
            for p in anchors {
                dist = dist.min(p.dist_sq(e.pos));
            }
            let key = (u8::from(!near), dist, e.id);
            if target.as_ref().is_none_or(|(best, _, _)| key < *best) {
                target = Some((key, e.id, e.pos));
            }
        }
        let Some((_, enemy_id, enemy_pos)) = target else {
            return;
        };
        let closest = war_pos.iter().map(|p| p.chebyshev_tiles(enemy_pos)).min();
        if closest.unwrap_or(i32::MAX) <= DIRECT_ATTACK_TILES {
            cmds.push(Command::Attack {
                units,
                target: enemy_id,
                queue: false,
            });
        } else {
            cmds.push(Command::AttackMove {
                units,
                to: enemy_pos,
                queue: false,
            });
        }
    }

    /// Sends every idle fishing skiff to its nearest visible deep-fish node.
    fn send_skiffs_fishing(&self, cmds: &mut Vec<Command>) {
        let data = &self.world.data;
        let mut nodes: Vec<(EntityId, Pos)> = Vec::new();
        for e in self.world.entities.iter() {
            let Some(res) = e.resource.as_ref() else {
                continue;
            };
            let fish =
                res.remaining > 0 && data.node(res.node).is_some_and(|n| n.key == "deep_fish");
            let seen = !self.use_fog || self.world.is_visible(self.player, e.pos.tile());
            if fish && seen {
                nodes.push((e.id, e.pos));
            }
        }
        if nodes.is_empty() {
            return;
        }
        let mut claimed = claimed_units(cmds);
        for e in self.world.entities.iter() {
            let ship = data.unit(e.def).is_some_and(|d| d.key == "fishing_skiff");
            let Some(unit) = e.unit.as_ref() else {
                continue;
            };
            if e.owner != self.player
                || !ship
                || unit.order != Order::Idle
                || claimed.contains(&e.id)
            {
                continue;
            }
            let best = nodes
                .iter()
                .map(|&(id, pos)| (e.pos.dist_sq(pos), id))
                .min();
            if let Some((_, target)) = best {
                cmds.push(Command::Gather {
                    units: vec![e.id],
                    target,
                    queue: false,
                });
                claimed.push(e.id);
            }
        }
    }

    fn own_hall_pos(&self) -> Option<Pos> {
        let data = &self.world.data;
        let mut fallback = None;
        for e in self.world.entities.iter() {
            let is_hall = data.building(e.def).is_some_and(|d| d.key == "hall");
            if e.owner != self.player || e.building.is_none() || !is_hall {
                continue;
            }
            if e.building.as_ref().is_some_and(|b| b.is_complete()) {
                return Some(e.pos);
            }
            fallback = fallback.or(Some(e.pos));
        }
        fallback
    }

    /// Returns `(first complete harbor id, any harbor exists including sites)`.
    fn own_harbors(&self, harbor_def: DefId) -> (Option<EntityId>, bool) {
        let mut complete = None;
        let mut any = false;
        for e in self.world.entities.iter() {
            if e.owner != self.player || e.building.is_none() || e.def != harbor_def {
                continue;
            }
            any = true;
            let finished = e.building.as_ref().is_some_and(|b| b.is_complete());
            if finished && complete.is_none() {
                complete = Some(e.id);
            }
        }
        (complete, any)
    }

    /// Nearest harbor top-left tile within [`HARBOR_SEARCH_RADIUS`] of `center`.
    fn find_harbor_tile(&self, harbor_def: DefId, center: Tile) -> Option<Tile> {
        let def = self.world.data.building(harbor_def)?;
        let (w, h) = (i32::from(def.w), i32::from(def.h));
        let water =
            crate::fog_view::pass_grid(self.world, self.player, self.use_fog, MoveLayer::Water);
        let land =
            crate::fog_view::pass_grid(self.world, self.player, self.use_fog, MoveLayer::Land);
        let view = crate::naval_shore::ShoreView {
            world: self.world,
            player: self.player,
            use_fog: self.use_fog,
        };
        let (cx, cy) = (i32::from(center.x), i32::from(center.y));
        for radius in 0..=HARBOR_SEARCH_RADIUS {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs() != radius && dy.abs() != radius {
                        continue;
                    }
                    let (Ok(tx), Ok(ty)) = (u16::try_from(cx + dx), u16::try_from(cy + dy)) else {
                        continue;
                    };
                    let tile = Tile { x: tx, y: ty };
                    if crate::naval_shore::shore_placeable(&view, &water, &land, tx, ty, w, h) {
                        return Some(tile);
                    }
                }
            }
        }
        None
    }

    fn pick_settler(&self, target: Pos, claimed: &[EntityId]) -> Option<EntityId> {
        let data = &self.world.data;
        let mut best: Option<((u8, i64, EntityId), EntityId)> = None;
        for e in self.world.entities.iter() {
            let settler = data.unit(e.def).is_some_and(|d| d.key == "settler");
            let Some(unit) = e.unit.as_ref() else {
                continue;
            };
            if e.owner != self.player || !settler || claimed.contains(&e.id) {
                continue;
            }
            let rank = match unit.order {
                Order::Idle => 0u8,
                Order::Build { .. } => 2,
                _ => 1,
            };
            let key = (rank, e.pos.dist_sq(target), e.id);
            if best.as_ref().is_none_or(|(current, _)| key < *current) {
                best = Some((key, e.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// True when the player can afford `cost` from its stockpile.
    fn affordable(&self, cost: &Cost) -> bool {
        let Some(state) = self.world.player(self.player) else {
            return false;
        };
        Resource::ALL
            .iter()
            .all(|&r| state.resources[r.index()] >= cost.get(r))
    }

    /// True when `unit_def` may currently be trained at an own harbor.
    fn can_train(&self, harbor_def: DefId, unit_def: DefId) -> bool {
        let Some(state) = self.world.player(self.player) else {
            return false;
        };
        let Some(unit) = self.world.data.unit(unit_def) else {
            return false;
        };
        let allowed = unit.from == Some(harbor_def)
            && unit.era <= state.era
            && self.world.faction_allows_def(self.player, unit_def)
            && unit
                .requires_tech
                .is_none_or(|tech| self.world.has_tech(self.player, tech));
        if !allowed {
            return false;
        }
        let cost = self.world.unit_cost(self.player, unit);
        self.affordable(&cost)
    }
}

/// `Build` command for one settler at `tile`.
fn build_cmd(unit: EntityId, def: DefId, tile: Tile) -> Command {
    Command::Build {
        units: vec![unit],
        def,
        tile,
        queue: false,
    }
}

/// `Train` command for one unit at `building`.
fn train_cmd(building: EntityId, def: DefId) -> Command {
    Command::Train {
        building,
        def,
        count: 1,
    }
}
