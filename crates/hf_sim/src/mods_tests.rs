use super::*;
use hf_core::Tile;

const OWNER: PlayerId = PlayerId(0);
const RICH: i64 = 1_000_000_000;

fn tech_id(world: &World, key: &str) -> DefId {
    world
        .data
        .tech_key(key)
        .unwrap_or_else(|| panic!("missing tech {key}"))
}

fn set_techs(world: &mut World, keys: &[&str]) {
    let mut ids: Vec<DefId> = keys.iter().map(|key| tech_id(world, key)).collect();
    ids.sort_unstable();
    if let Some(player) = world.players.get_mut(OWNER.index()) {
        player.techs = ids;
    }
}

fn unit(world: &World, key: &str) -> UnitDef {
    let id = world
        .data
        .unit_key(key)
        .unwrap_or_else(|| panic!("missing unit {key}"));
    world.data.unit(id).expect("unit def").clone()
}

fn building(world: &World, key: &str) -> BuildingDef {
    let id = world
        .data
        .building_key(key)
        .unwrap_or_else(|| panic!("missing building {key}"));
    world.data.building(id).expect("building def").clone()
}

/// A rich world with a complete hall plus the named complete buildings.
fn era_world(seed: u64, era: u8, keys: &[&str]) -> World {
    let mut world = World::new(seed);
    if let Some(player) = world.players.get_mut(OWNER.index()) {
        player.resources = [RICH; 4];
        player.era = era;
    }
    let mut defs = vec![world.data.building_key("hall").unwrap()];
    defs.extend(keys.iter().map(|key| world.data.building_key(key).unwrap()));
    for (index, def) in defs.into_iter().enumerate() {
        let x = 1 + 12 * index as u16;
        world
            .spawn_building(def, OWNER, Tile { x, y: 1 })
            .expect("spawn building");
    }
    world
}

#[test]
fn base_values_shoulder_packs_pull_carts_and_has_tech() {
    let mut world = World::new(1);
    let levy = unit(&world, "levy");
    let settler = unit(&world, "settler");
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::Attack), 5);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::Carry), 10);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::SpeedPermille), 900);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::ReloadPermille), 2000);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::GatherPermille), 1000);

    set_techs(&mut world, &["shoulder_packs"]);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::Carry), 15);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::Carry), 10);

    set_techs(&mut world, &["shoulder_packs", "pull_carts"]);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::Carry), 20);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::SpeedPermille), 990);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::SpeedPermille), 960);
    let shoulder = tech_id(&world, "shoulder_packs");
    assert!(world.has_tech(OWNER, shoulder));
    assert!(!world.has_tech(PlayerId(1), shoulder));

    set_techs(&mut world, &[]);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::Carry), 10);
}

#[test]
fn tagged_effects_only_hit_matching_units() {
    let mut world = World::new(2);
    let levy = unit(&world, "levy");
    let bowman = unit(&world, "bowman");
    let settler = unit(&world, "settler");

    set_techs(&mut world, &["melee_attack_1"]);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::Attack), 6);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::Attack), 4);

    set_techs(&mut world, &["arrow_damage_1"]);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::Attack), 5);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::Attack), 5);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::RangeTiles), 4);

    set_techs(&mut world, &["arrow_damage_2"]);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::Attack), 5);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::RangeTiles), 5);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::RangeTiles), 0);

    set_techs(&mut world, &["infantry_armor_1"]);
    assert_eq!(world.unit_stat(OWNER, &levy, Stat::ArmorMelee), 1);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::ArmorMelee), 0);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::ArmorMelee), 0);
}

#[test]
fn gather_and_masonry_effects() {
    let mut world = World::new(3);
    let settler = unit(&world, "settler");
    let hall = building(&world, "hall");
    assert_eq!(world.gather_permille(OWNER, &settler, "tree"), 1000);
    assert_eq!(world.building_hp_max(OWNER, &hall), hall.hp);
    set_techs(&mut world, &["honed_axes", "masonry"]);
    assert_eq!(world.gather_permille(OWNER, &settler, "tree"), 1150);
    assert_eq!(world.gather_permille(OWNER, &settler, "gold"), 1000);
    assert_eq!(world.unit_stat(OWNER, &settler, Stat::GatherPermille), 1000);
    assert_eq!(world.building_hp_max(OWNER, &hall), hall.hp * 1200 / 1000);
}

#[test]
fn era_two_needs_two_buildings_and_the_cost() {
    let mut world = era_world(4, 1, &["granary"]);
    let era2 = tech_id(&world, "era_2");
    assert!(!world.tech_available(OWNER, era2));
    world = era_world(4, 1, &["granary", "sawpit"]);
    assert!(world.tech_available(OWNER, era2));
    world.players[0].resources = [0; 4];
    assert!(!world.tech_available(OWNER, era2));
    world.players[0].resources = [RICH; 4];
    assert!(world.tech_available(OWNER, era2));
    world.players[0].era = 2;
    assert!(!world.tech_available(OWNER, era2));
}

#[test]
fn era_four_needs_two_of_three_or_a_keep() {
    let mut world = era_world(5, 3, &["abbey"]);
    let era4 = tech_id(&world, "era_4");
    assert!(!world.tech_available(OWNER, era4));
    world = era_world(5, 3, &["abbey", "academy"]);
    assert!(world.tech_available(OWNER, era4));
    world = era_world(5, 3, &["keep"]);
    assert!(world.tech_available(OWNER, era4));
    world.players[0].era = 2;
    assert!(!world.tech_available(OWNER, era4));
}

#[test]
fn requires_and_already_researched_block_research() {
    let mut world = era_world(6, 4, &["forge"]);
    let tier1 = tech_id(&world, "melee_attack_1");
    let tier2 = tech_id(&world, "melee_attack_2");
    if let Some(hf_data::Def::Tech(def)) = world.data.defs.get_mut(usize::from(tier2.0)) {
        def.requires = vec![tier1];
    }
    assert!(world.tech_available(OWNER, tier1));
    assert!(!world.tech_available(OWNER, tier2));
    set_techs(&mut world, &["melee_attack_1"]);
    assert!(!world.tech_available(OWNER, tier1));
    assert!(world.tech_available(OWNER, tier2));
}

// The `arrow_slits` effect is data-only until the tower-range consumer
// exists (M12); this proves the loaded effect resolves through `unit_stat`
// for recipients whose tags match.
#[test]
fn arrow_slits_arrow_range_effect_resolves() {
    let mut world = World::new(8);
    let bowman = unit(&world, "bowman");
    let mut tower = bowman.clone();
    tower.tags.push("building".to_string());
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::ArrowRangeTiles), 0);
    assert_eq!(world.unit_stat(OWNER, &tower, Stat::ArrowRangeTiles), 0);

    set_techs(&mut world, &["arrow_slits"]);
    assert_eq!(world.unit_stat(OWNER, &bowman, Stat::ArrowRangeTiles), 0);
    assert_eq!(world.unit_stat(OWNER, &tower, Stat::ArrowRangeTiles), 1);

    // Another researched tech (one that raises RangeTiles for archers) must
    // not grant ArrowRangeTiles.
    set_techs(&mut world, &["arrow_damage_2"]);
    assert_eq!(world.unit_stat(OWNER, &tower, Stat::ArrowRangeTiles), 0);

    set_techs(&mut world, &[]);
    assert_eq!(world.unit_stat(OWNER, &tower, Stat::ArrowRangeTiles), 0);

    // The resolved value comes from the loaded effect, not a hardcoded
    // arrow_slits rule: changing it in the data changes `unit_stat`.
    set_techs(&mut world, &["arrow_slits"]);
    let arrow_slits = tech_id(&world, "arrow_slits");
    if let Some(hf_data::Def::Tech(def)) = world.data.defs.get_mut(usize::from(arrow_slits.0)) {
        def.effects[0].value = 3;
    }
    assert_eq!(world.unit_stat(OWNER, &tower, Stat::ArrowRangeTiles), 3);
}

#[test]
fn unknown_owner_and_tech_never_panic() {
    let world = World::new(7);
    let settler = unit(&world, "settler");
    let hall = building(&world, "hall");
    let shoulder = tech_id(&world, "shoulder_packs");
    let ghost = PlayerId(200);
    let missing = DefId(60_000);
    assert_eq!(world.unit_stat(ghost, &settler, Stat::Carry), 10);
    assert_eq!(world.building_hp_max(ghost, &hall), hall.hp);
    assert_eq!(world.gather_permille(ghost, &settler, "tree"), 1000);
    assert!(!world.tech_available(ghost, shoulder));
    assert!(!world.has_tech(ghost, shoulder));
    assert!(!world.tech_available(OWNER, missing));
    assert!(!world.has_tech(OWNER, missing));
}
