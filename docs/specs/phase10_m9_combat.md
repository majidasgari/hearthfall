# Phase 10 — M9 Combat (tasks 9.1–9.5)

**Read first: `AGENTS.md`, `docs/RULES.md`, `PROGRESS.md`, `docs/DECISIONS.md`, SPEC 4.4, 5.4 (atk, armor,
range, reload, bonuses, special), 5.5 (combat rules), 9 (audio/alerts).** Every message. No git commit/push.

Scope: 9.1 melee, damage formula, death; 9.2 projectiles and accuracy; 9.3 stances, auto-target,
attack-move; 9.4 elevation and bonuses; 9.5 sounds and alerts.

## Subagent split
Round 1 (batch): `combat-core` → `crates/hf_sim/src/systems/{combat,death}.rs` + `tests/combat.rs`;
`combat-proj` → `crates/hf_sim/src/systems/projectile.rs` + `tests/projectile.rs`;
`combat-ai` → `crates/hf_sim/src/systems/{target,stance}.rs` + `tests/target.rs`.
Round 2 (batch): `client-audio` → `crates/hf_client/src/audio.rs`, `ui/alerts.rs`.
Parent: `entity.rs` (attack cooldown), `world.rs` (projectiles, step order), `apply.rs` (Attack, AttackMove,
SetStance, Stop), `event.rs` (new events), client glue + `--demo battle`, docs, final check.

## Closed contract

`entity.rs`: `UnitState { /* ... */ pub attack_cd: u32, pub target: Option<EntityId>, }` (`attack_cd` = ticks
until the next attack may fire; 0 when ready; `target` = the entity this unit is fighting).
`event.rs` add: `Attacked { target: EntityId, by: EntityId }`, `Dealt { target: EntityId, amount: i32 }`,
`ProjectileFired { from: Pos, to: Pos, kind: u8 }`, `ProjectileHit { to: Pos, kind: u8 }`.
`Order` add: `Attack { target: EntityId }`, `AttackMove { to: Pos }`.

`world.rs`: `pub projectiles: Vec<Projectile>` (serialized state, part of the checksum; iterated in order).

### Damage formula (9.1, 9.4) — `World::compute_damage(&self, attacker: EntityId, target: EntityId, base_attack: i32, ranged: bool) -> i32`
`armor = if ranged { def.armor_pierce } else { def.armor_melee }` of the target (buildings: 0 unless
`special` says otherwise); `bonus = sum of attacker def.bonuses whose `against` is in the target's tag set`;
`body = base_attack - armor + bonus`; elevation: attacker tile elevation vs target tile elevation → `* 125
/ 100` if higher, `* 75 / 100` if lower; result `max(1, ...)`. Target tag set: unit → `def.tags`; building →
`["building"]`; resource node → `["resource"]`.

### Combat — `systems/combat.rs`
`pub fn run(world: &mut World, events: &mut Vec<SimEvent>)`, slot order:
- every unit with `attack_cd > 0` decrements it by 1;
- units with `Order::Attack { target }`: target must exist and be hostile (see hostility below) — else the
  order becomes `Idle` (`target = None`, `moving = false`). Distance `d = pos.dist(target.pos)`;
  `reach = if def.range == 0 { 800 } else { def.range as i32 * 1000 } + target_radius` where target_radius =
  300 for units and `max(w,h) * 500` for buildings; `min_reach = def.min_range as i32 * 1000`. If `d > reach`
  → `dest = target.pos`, `moving = true` (movement + pathfinding move it); if `d < min_reach` → same (walk
  away is not required: just don't fire). When `d <= reach && d >= min_reach && attack_cd == 0`:
  - if the attacker is a ranged unit (`range > 0` and it is not a "splash melee" melee): spawn a projectile
    (below) — the hit is resolved by `projectile.rs`;
  - else: apply damage immediately (`compute_damage`), `target.hp -= dmg`, emit `Attacked { target, by }`,
    `Dealt`, and if `target.hp <= 0` mark it in `deaths` (resolved by `death.rs` this tick);
  - set `attack_cd = (def.reload_ticks / 1000 * 1000 / 50).max(1)` i.e. `def.reload_ticks / 50` ticks (use
    `unit_stat(owner, def, ReloadPermille) / 50` so M8 reload modifiers apply; min 1) and emit
    `ProjectileFired`/`Attacked` as appropriate. Melee splash (`special` has `splash`): also damage every
    other hostile unit within 700 units for half the damage.
- units with a `target` and no Attack order (auto-acquired): same firing rules.

`systems/death.rs`: `pub fn run(world: &mut World, events: &mut Vec<SimEvent>)` — every entity with `hp <= 0`
is removed (emit `SimEvent::Died { id }`); a dead unit's `target` links are cleared; a dead building removes
its footprint blocking (PassGrid is rebuilt each tick anyway). Dead entities are never resurrected; stale ids
must be ignored everywhere (no panics).

### Projectiles (9.2) — `systems/projectile.rs`
```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projectile { pub owner: PlayerId, pub pos: Pos, pub from: Pos, pub target_pos: Pos,
    pub target: Option<EntityId>, pub speed: i32 /* position units per second */, pub attack: i32,
    pub kind: ProjectileKind, pub accuracy_permille: u16, pub splash_radius: i32, pub pierce: bool,
    pub built_from_def: DefId }
pub enum ProjectileKind { Arrow, Boulder, Bolt, Bullet, Stone, Fire, PowderBurst }   // u8-friendly
```
- Fired from the attacker's pos toward the target's pos; `speed`: Arrow 1500, Bolt 1800, Bullet 2500, Stone
  900, Boulder 700, Fire 900, PowderBurst 0 (resolves immediately at its pos). Flight is in `pos`; each tick
  move toward `target_pos` by `speed / 20` units (integer); on arrival resolve.
- **Lead** (Trajectory): if the owner has researched the `trajectory` tech and the target is an entity that
  moved last tick, aim at `target.pos + velocity * travel_ticks` (integer; velocity from the previous
  position difference tracked in a small `Vec<(EntityId, Pos)> last_pos` on `World`, `#[serde(skip)]`-free,
  part of state).
- **Accuracy**: at fire time roll `world.rng.below(1000) < accuracy_permille`; on a miss scatter the
  `target_pos` by `(rng.range(-1, 1) * 300, rng.range(-1, 1) * 300)` (a miss can still hit someone else
  standing there). Accuracy comes from `def.accuracy_permille` (Gunner 700).
- **Hit resolution** on arrival: nearest hostile entity (unit or building) whose centre is within
  `splash_radius.max(250)` of `target_pos` (tie: EntityId); if none → nothing (emit `ProjectileHit`).
  `splash_radius`: Arrow 250, Bolt 250 (and `pierce`: also hits every other hostile in a 600-unit-wide line
  from `from` to `target_pos`), Bullet 250, Stone 700, Boulder 1000 (hurts allies too — friendly fire for
  Boulder), Fire 600, PowderBurst 1200 (hurts everyone but the owner's own). `damage *
  (kind as splash factor)` → use `compute_damage(owner, target, attack, ranged = kind != Boulder...)`:
  treat Boulder/Bolt/Stone/PowderBurst/Fire as ranged for armor selection except Boulder (melee-style
  armor? keep all projectiles pierce armor except Boulder). Record the choice in DECISIONS.
- Powder Raft: when it reaches an enemy unit it removes itself and resolves a PowderBurst centred on it.

### Stances and auto-target (9.3) — `systems/target.rs`, `systems/stance.rs`
- Hostility: `World::hostile(a: PlayerId, b: PlayerId) -> bool` — for now players are hostile to every other
  player except themselves (diplomacy arrives in phase 15; keep the helper so it can be replaced).
- `target.rs::run`: for each unit without an explicit order (`Order::Idle` or after arriving) with stance !=
  NoAttack: if `attack_cd` ... acquire a target within `sight * 1000` units: priority — (1) hostiles whose
  `target == me` (what is attacking me), (2) military units (tags infantry/archer/cavalry/siege/ship), (3)
  civilians (settler/cleric/trade_wagon), (4) buildings; tie: nearest, then EntityId. Set `target = Some(e)`,
  `order = Order::Attack { target: e }` but remember the unit's "post" (`UnitState.home: Pos` = where an idle
  unit stands): for `Stance::Defensive` the unit returns to `home` when no hostile is within reach
  ("Defensive (return to post)"), Aggressive chases; HoldGround never moves (`moving = false`) to chase; NoAttack
  never acquires. `SetStance` command sets the stance of the units.
- `Order::AttackMove { to }`: like Move toward `to`, but any hostile that comes within sight becomes the
  `target` and the unit stops to fight it; when the target dies → resume moving to `to`.

### Client (9.5) — `client-audio` + parent glue
`audio.rs`: `pub struct Sounds { /* loaded Sound handles */ }`, `pub async fn load_sounds(assets_dir:
&str) -> Sounds` using `macroquad::audio::{load_sound, play_sound, PlaySoundParams}` for the 24 files of
`assets/sounds/` (names: `click, select, command_ack, build_place, build_done, train_done, attack_sword,
attack_arrow, attack_siege, hit_melee, hit_building, unit_die, building_collapse, gather_food, gather_wood,
gather_gold, gather_stone, drop_off, research_done, era_up, bell, alert_attack, convert, fanfare`), a missing
file must not panic (store `Option<Sound>`), `pub fn play(&self, name: &str)` with a per-name throttle of
80 ms, `pub fn play_for_event(&self, ev: &SimEvent)` mapping SimEvent → sound.
`ui/alerts.rs`: `pub struct Alerts { /* recent attack alerts with tick + world position */ }`,
`pub fn push_from_event(&mut self, ev: &SimEvent, world: &World, me: PlayerId)`, `pub fn draw(&self,
cam: &Camera, vp: (f32, f32))` (a red 1 s flash on the minimap at the attacked position) and
`pub fn last_position(&self) -> Option<Pos>`; `Space` in the app jumps the camera to the last alert.
Parent glue: play sounds for the tick's events; `--demo battle` (48×48 map, Player 0: 6 levy + 4 bowman +
1 knight, Player 1: 5 levy + 3 bowman + 1 watchtower; script: AttackMove the player-0 army across the
middle; run `--frames` with `--fixed-dt 50`) printing `demo battle: p0 <n> p1 <m> damage <d> projectiles <p>`
(n = living player-0 units, m = living player-1 units incl. buildings, d = total damage dealt from the
`Dealt` events, p = projectiles fired). Screenshot `docs/screenshots/phase10.png`.

## Acceptance
```
./check.sh; echo "check rc=$?"
cargo test -p hf_sim 2>&1 | tail -30
xvfb-run -a -s "-screen 0 1280x720x24" cargo run -q -p hf_client -- --demo battle --frames 500 --fixed-dt 50 --screenshot docs/screenshots/phase10.png
```
Write tests for: the damage formula (armor, bonus vs tags, elevation ±25%, min 1), death removes entities and
`Died` fires, a bowman fires a projectile that takes travel time and can miss a moving target, accuracy 700
rolls, Trajectory leads, stances (HoldGround doesn't move, Defensive returns home, NoAttack ignores),
auto-target priority order, AttackMove engages then resumes.
