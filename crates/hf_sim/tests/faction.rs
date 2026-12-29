//! Integration tests for the data-driven faction bonus system (task 15.1).

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_data::{BuildingDef, Stat, TechDef, UnitDef};
use hf_sim::{Command, ProjectileKind, World, apply_command, systems};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn unit_def(world: &World, key: &str) -> UnitDef {
    let id = world.data.unit_key(key).expect("unit key");
    world.data.unit(id).expect("unit def").clone()
}

fn building_def(world: &World, key: &str) -> BuildingDef {
    let id = world.data.building_key(key).expect("building key");
    world.data.building(id).expect("building def").clone()
}

fn tech_def(world: &World, key: &str) -> TechDef {
    let id = world.data.tech_key(key).expect("tech key");
    world.data.tech(id).expect("tech def").clone()
}

fn world_with_faction(seed: u64, key: &str) -> World {
    let mut world = World::new(seed);
    assert!(world.set_faction(P0, key), "faction {key} exists");
    world
}

fn spawn_building(world: &mut World, key: &str, owner: PlayerId, x: u16, y: u16) -> EntityId {
    let def = world.data.building_key(key).expect("building key");
    world
        .spawn_building(def, owner, Tile { x, y })
        .expect("building spawns")
}

fn spawn_unit(world: &mut World, key: &str, owner: PlayerId, pos: Pos) -> EntityId {
    let def = world.data.unit_key(key).expect("unit key");
    world.spawn_unit(def, owner, pos).expect("unit spawns")
}

fn issue(world: &mut World, issuer: PlayerId, cmd: &Command) -> bool {
    apply_command(world, issuer, cmd, &mut Vec::new())
}

fn resources(world: &World, player: PlayerId) -> [i64; 4] {
    world.player(player).expect("player").resources
}

#[test]
fn faction_effect_matches_archer_tag_and_era_only() {
    let mut world = world_with_faction(15_101, "aldermere");
    let bowman = unit_def(&world, "bowman");
    let levy = unit_def(&world, "levy");

    // Era I: the range bonuses require era 3 and era 4.
    assert_eq!(world.players[0].era, 1);
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 4);
    assert_eq!(world.unit_stat(P0, &levy, Stat::RangeTiles), 0);

    world.players[0].era = 2;
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 4);

    world.players[0].era = 3;
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 5);
    assert_eq!(world.unit_stat(P0, &levy, Stat::RangeTiles), 0);

    world.players[0].era = 4;
    assert_eq!(world.unit_stat(P0, &bowman, Stat::RangeTiles), 6);
    assert_eq!(world.unit_stat(P0, &levy, Stat::RangeTiles), 0);

    // A player without the faction never receives the bonus.
    assert_eq!(world.unit_stat(P1, &bowman, Stat::RangeTiles), 4);
}

#[test]
fn team_bonus_applies_to_teammates_not_enemies() {
    let mut world = world_with_faction(15_102, "aldermere");
    world.players[1].team = 0;
    world.players[2].team = 2;
    let bowman = unit_def(&world, "bowman");
    let levy = unit_def(&world, "levy");

    assert_eq!(world.unit_stat(P0, &bowman, Stat::TrainPermille), 870);
    assert_eq!(world.unit_stat(P1, &bowman, Stat::TrainPermille), 870);
    assert_eq!(world.unit_stat(P2, &bowman, Stat::TrainPermille), 1000);
    assert_eq!(world.unit_stat(P0, &levy, Stat::TrainPermille), 1000);
}

#[test]
fn korvash_outrider_sight_bonus_applies_to_teammates() {
    let mut world = world_with_faction(15_103, "korvash");
    world.players[1].team = 0;
    world.players[2].team = 2;
    let outrider = unit_def(&world, "outrider");

    assert_eq!(world.unit_stat(P0, &outrider, Stat::SightTiles), 11);
    assert_eq!(world.unit_stat(P1, &outrider, Stat::SightTiles), 11);
    assert_eq!(world.unit_stat(P2, &outrider, Stat::SightTiles), 8);
}

#[test]
fn unit_and_building_costs_apply_faction_permille() {
    // Aldermere: Fields cost 750 permille.
    let world = world_with_faction(15_104, "aldermere");
    let field = building_def(&world, "field");
    assert_eq!(world.building_cost(P0, &field).timber, 52_500);
    assert_eq!(world.building_cost(P1, &field).timber, 70_000);

    // Vaelmark: Levy line costs 800 permille.
    let world = world_with_faction(15_105, "vaelmark");
    let levy = unit_def(&world, "levy");
    let cost = world.unit_cost(P0, &levy);
    assert_eq!(cost.food, 44_000);
    assert_eq!(cost.gold, 12_000);
    assert_eq!(cost.timber, 0);
    assert_eq!(cost.stone, 0);

    // Ashfeld: siege units cost 850 permille; non-siege units are unchanged.
    let world = world_with_faction(15_106, "ashfeld");
    let ram = unit_def(&world, "ram");
    let ram_cost = world.unit_cost(P0, &ram);
    assert_eq!(ram_cost.timber, 153_000);
    assert_eq!(ram_cost.gold, 59_500);
    let boulder = unit_def(&world, "boulder_engine");
    let boulder_cost = world.unit_cost(P0, &boulder);
    assert_eq!(boulder_cost.timber, 144_500);
    assert_eq!(boulder_cost.gold, 110_500);
    let levy = unit_def(&world, "levy");
    assert_eq!(world.unit_cost(P0, &levy).food, 55_000);

    // Thornwood: Outposts cost no stone, timber is unchanged.
    let world = world_with_faction(15_107, "thornwood");
    let outpost = building_def(&world, "outpost");
    let cost = world.building_cost(P0, &outpost);
    assert_eq!(cost.stone, 0);
    assert_eq!(cost.timber, 25_000);
    assert_eq!(world.building_cost(P1, &outpost).stone, 5_000);
}

#[test]
fn res_scoped_tech_costs_zero_or_scale_one_resource() {
    // Thornwood: Sawpit techs cost no food; timber is untouched.
    let world = world_with_faction(15_108, "thornwood");
    let honed = tech_def(&world, "honed_axes");
    assert_eq!(world.tech_cost(P0, &honed).food, 0);
    let felling = tech_def(&world, "felling_wedges");
    let cost = world.tech_cost(P0, &felling);
    assert_eq!(cost.food, 0);
    assert_eq!(cost.timber, 50_000);
    let shoulder = tech_def(&world, "shoulder_packs");
    assert_eq!(world.tech_cost(P0, &shoulder).food, 100_000);

    // Ashfeld: Forge techs cost 75% food; timber is untouched.
    let world = world_with_faction(15_109, "ashfeld");
    let arrows = tech_def(&world, "arrow_damage_1");
    let cost = world.tech_cost(P0, &arrows);
    assert_eq!(cost.food, 75_000);
    assert_eq!(cost.timber, 50_000);
    let shoulder = tech_def(&world, "shoulder_packs");
    assert_eq!(world.tech_cost(P0, &shoulder).food, 100_000);
}

#[test]
fn train_cancel_refunds_the_paid_vaelmark_cost() {
    let mut world = world_with_faction(15_110, "vaelmark");
    spawn_building(&mut world, "hall", P0, 4, 4);
    let barracks = spawn_building(&mut world, "barracks", P0, 12, 4);
    world.players[0].resources = [100_000, 0, 50_000, 0];
    let levy = world.data.unit_key("levy").expect("levy key");

    assert!(issue(
        &mut world,
        P0,
        &Command::Train {
            building: barracks,
            def: levy,
            count: 1,
        }
    ));
    // Paid 80% of base (55 food, 15 gold): 44 food and 12 gold.
    assert_eq!(
        resources(&world, P0),
        [100_000 - 44_000, 0, 50_000 - 12_000, 0]
    );

    assert!(issue(
        &mut world,
        P0,
        &Command::CancelQueue {
            building: barracks,
            slot: 0,
        }
    ));
    assert_eq!(resources(&world, P0), [100_000, 0, 50_000, 0]);
    let queue_len = world
        .entities
        .get(barracks)
        .and_then(|entity| entity.building.as_ref())
        .map_or(1, |state| state.queue.len());
    assert_eq!(queue_len, 0);
}

#[test]
fn sunmarch_free_abbey_research_refunds_zero_on_cancel() {
    let mut world = world_with_faction(15_111, "sunmarch");
    world.players[0].era = 3;
    let abbey = spawn_building(&mut world, "abbey", P0, 4, 20);
    world.players[0].resources = [0, 0, 50_000, 0];
    let tech = tech_def(&world, "fervent_preaching");
    assert_eq!(world.tech_cost(P0, &tech).gold, 0);
    let tech_id = world.data.tech_key("fervent_preaching").expect("tech key");

    assert!(issue(
        &mut world,
        P0,
        &Command::Research {
            building: abbey,
            def: tech_id,
        }
    ));
    assert_eq!(resources(&world, P0), [0, 0, 50_000, 0]);

    assert!(issue(
        &mut world,
        P0,
        &Command::CancelQueue {
            building: abbey,
            slot: 0,
        }
    ));
    assert_eq!(resources(&world, P0), [0, 0, 50_000, 0]);
    let research_left = world
        .entities
        .get(abbey)
        .and_then(|entity| entity.building.as_ref())
        .and_then(|state| state.research);
    assert_eq!(research_left, None);
}

#[test]
fn ashfeld_engine_works_build_permille_is_twelve_hundred() {
    let world = world_with_faction(15_112, "ashfeld");
    let engine = building_def(&world, "engine_works");
    let barracks = building_def(&world, "barracks");

    assert_eq!(world.build_permille(P0, &engine), 1200);
    assert_eq!(world.build_permille(P0, &barracks), 1000);
    assert_eq!(world.build_permille(P1, &engine), 1000);
}

#[test]
fn steppe_lasso_melee_slows_target_then_expires() {
    let mut world = World::new(15_114);
    let lasso = spawn_unit(&mut world, "steppe_lasso", P0, Pos::new(1000, 1000));
    let target = spawn_unit(&mut world, "levy", P1, Pos::new(1500, 1000));
    world
        .entities
        .get_mut(lasso)
        .and_then(|entity| entity.unit.as_mut())
        .expect("lasso unit")
        .target = Some(target);

    systems::combat::run(&mut world, &mut Vec::new());
    let slowed = world
        .entities
        .get(target)
        .and_then(|entity| entity.unit.as_ref())
        .expect("target unit");
    assert_eq!(slowed.slow_ticks, 100);
    assert_eq!(slowed.slow_permille, 700);
    assert_eq!(world.speed_of(target), 672);

    for _ in 0..100 {
        systems::faction::run(&mut world);
    }
    let expired = world
        .entities
        .get(target)
        .and_then(|entity| entity.unit.as_ref())
        .expect("target unit");
    assert_eq!(expired.slow_ticks, 0);
    assert_eq!(expired.slow_permille, 1000);
    assert_eq!(world.speed_of(target), 960);
}

#[test]
fn sun_lancer_charge_scales_damage_at_900_units() {
    let mut world = World::new(15_115);
    let lancer = spawn_unit(&mut world, "sun_lancer", P0, Pos::new(1000, 1000));
    let far = spawn_unit(&mut world, "levy", P1, Pos::new(2000, 1000));
    world
        .entities
        .get_mut(lancer)
        .and_then(|entity| entity.unit.as_mut())
        .expect("lancer unit")
        .target = Some(far);
    systems::combat::run(&mut world, &mut Vec::new());
    assert_eq!(world.entities.get(far).expect("far target").hp, 45 - 21);

    let mut world = World::new(15_116);
    let lancer = spawn_unit(&mut world, "sun_lancer", P0, Pos::new(1000, 1000));
    let near = spawn_unit(&mut world, "levy", P1, Pos::new(1500, 1000));
    world
        .entities
        .get_mut(lancer)
        .and_then(|entity| entity.unit.as_mut())
        .expect("lancer unit")
        .target = Some(near);
    systems::combat::run(&mut world, &mut Vec::new());
    assert_eq!(world.entities.get(near).expect("near target").hp, 45 - 14);
}

#[test]
fn stationary_briar_stalker_beside_tree_is_not_auto_targeted() {
    let mut world = World::new(15_117);
    let scout = spawn_unit(
        &mut world,
        "levy",
        P0,
        Pos::tile_center(Tile { x: 10, y: 9 }),
    );
    let stalker = spawn_unit(
        &mut world,
        "briar_stalker",
        P1,
        Pos::tile_center(Tile { x: 10, y: 10 }),
    );
    let tree = world.data.node_key("tree").expect("tree node");
    world
        .spawn_resource(tree, Tile { x: 11, y: 10 })
        .expect("tree spawns");

    systems::target::run(&mut world);
    assert_eq!(
        world
            .entities
            .get(scout)
            .and_then(|entity| entity.unit.as_ref())
            .and_then(|unit| unit.target),
        None
    );

    world
        .entities
        .get_mut(stalker)
        .and_then(|entity| entity.unit.as_mut())
        .expect("stalker unit")
        .moving = true;
    systems::target::run(&mut world);
    assert_eq!(
        world
            .entities
            .get(scout)
            .and_then(|entity| entity.unit.as_ref())
            .and_then(|unit| unit.target),
        Some(stalker)
    );
}

#[test]
fn ember_cannoneer_fires_wide_bullet_with_splash() {
    let mut world = World::new(15_118);
    let ember = spawn_unit(&mut world, "ember_cannoneer", P0, Pos::new(500, 1000));
    let primary = spawn_unit(&mut world, "levy", P1, Pos::new(1000, 1000));
    let victim = spawn_unit(&mut world, "levy", P1, Pos::new(1400, 1000));
    let attack = world.unit_stat(P0, &unit_def(&world, "ember_cannoneer"), Stat::Attack);
    assert!(systems::projectile::fire(
        &mut world,
        &mut Vec::new(),
        ember,
        primary,
        attack
    ));
    let projectile = world.projectiles.first_mut().expect("projectile fired");
    assert_eq!(projectile.kind, ProjectileKind::Bullet);
    assert_eq!(projectile.splash_radius, 500);
    projectile.pos = Pos::new(1000, 1000);
    projectile.from = projectile.pos;
    projectile.target_pos = Pos::new(1000, 1000);
    projectile.speed = 0;
    systems::projectile::run(&mut world, &mut Vec::new());
    assert_eq!(world.entities.get(primary).expect("primary").hp, 45 - 16);
    assert_eq!(world.entities.get(victim).expect("victim").hp, 45 - 8);
}
