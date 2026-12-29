//! Headless tests for the command grid's action builders and tooltips.

use hf_core::{EntityId, PlayerId, Pos, Tile};
use hf_data::Cost;
use hf_sim::{QueueItem, Stance, World};

use super::{
    PanelAction, PanelButton, building_tooltip, cost_label, flag_text, panel_buttons, tech_tooltip,
    unit_tooltip,
};
use crate::selection::Selection;

pub(super) const OWNER: PlayerId = PlayerId(0);
pub(super) const RICH: i64 = 10_000_000;

pub(super) fn spawn_unit(world: &mut World, key: &str) -> EntityId {
    let def = world.data.unit_key(key).expect("unit");
    world
        .spawn_unit(def, OWNER, Pos::tile_center(Tile { x: 5, y: 5 }))
        .expect("spawn")
}

pub(super) fn spawn_building(world: &mut World, key: &str) -> EntityId {
    let def = world.data.building_key(key).expect("building");
    world
        .spawn_building(def, OWNER, Tile { x: 10, y: 10 })
        .expect("spawn")
}

pub(super) fn setup(world: &mut World, era: u8, resources: i64) {
    let player = &mut world.players[OWNER.index()];
    player.era = era;
    player.resources = [resources; 4];
}

pub(super) fn select(ids: &[EntityId]) -> Selection {
    Selection {
        units: ids.to_vec(),
    }
}

pub(super) fn tech_action(world: &World, key: &str) -> PanelAction {
    PanelAction::Research(world.data.tech_key(key).expect("tech"))
}

pub(super) fn unit_action(world: &World, key: &str) -> PanelAction {
    PanelAction::Train(world.data.unit_key(key).expect("unit"))
}

fn unit_buttons(world: &World, ids: &[EntityId]) -> Vec<PanelButton> {
    panel_buttons(world, &world.data, OWNER, &select(ids), None)
}

pub(super) fn building_actions(world: &World, id: EntityId) -> Vec<PanelAction> {
    panel_buttons(world, &world.data, OWNER, &Selection::default(), Some(id))
        .iter()
        .map(|button| button.action)
        .collect()
}

#[test]
fn unit_mode_palette_stances_stop_and_levy_without_palette() {
    let mut world = World::new(7);
    let settler = spawn_unit(&mut world, "settler");
    let levy = spawn_unit(&mut world, "levy");
    let buttons = unit_buttons(&world, &[settler]);
    assert_eq!(buttons.len(), 16);
    assert!(
        buttons
            .iter()
            .enumerate()
            .all(|(i, b)| b.slot == i && b.enabled)
    );
    let palette: Vec<String> = buttons[..11]
        .iter()
        .map(|button| match button.action {
            PanelAction::Build(def) => {
                let building = world.data.building(def).expect("building");
                assert_eq!(building.era, 1, "{} is not era 1", building.key);
                building.key.clone()
            }
            other => panic!("slot {} is not a build action: {other:?}", button.slot),
        })
        .collect();
    assert_eq!(
        palette.join(","),
        "hall,cottage,granary,sawpit,quarry_post,field,harbor,barracks,outpost,palisade,timber_gate"
    );
    let fixed = [
        PanelAction::SetStance(Stance::Aggressive),
        PanelAction::SetStance(Stance::Defensive),
        PanelAction::SetStance(Stance::HoldGround),
        PanelAction::SetStance(Stance::NoAttack),
        PanelAction::Stop,
    ];
    assert_eq!(
        buttons[11..].iter().map(|b| b.action).collect::<Vec<_>>(),
        fixed
    );
    assert!(!buttons[0].tooltip.is_empty() && buttons[0].label == "H");
    let levies = unit_buttons(&world, &[levy]);
    let slots: Vec<usize> = levies.iter().map(|b| b.slot).collect();
    assert_eq!(slots, [11, 12, 13, 14, 15]);
    assert_eq!(levies.iter().map(|b| b.action).collect::<Vec<_>>(), fixed);
    assert_eq!(
        unit_buttons(&world, &[levy, settler]).len(),
        16,
        "one builder enables the palette for the whole selection"
    );
}

#[test]
fn cost_label_formats_only_nonzero_resources() {
    assert_eq!(cost_label(&Cost::default()), "");
    assert_eq!(
        cost_label(&Cost {
            timber: 160_000,
            ..Cost::default()
        }),
        "160 timber"
    );
    assert_eq!(
        cost_label(&Cost {
            timber: 300_000,
            stone: 120_000,
            ..Cost::default()
        }),
        "300 timber 120 stone"
    );
    assert_eq!(
        cost_label(&Cost {
            food: 50_000,
            gold: 5_000,
            stone: 4_000,
            ..Cost::default()
        }),
        "50 food 5 gold 4 stone"
    );
}

#[test]
fn hall_has_settler_and_era_one_research() {
    let mut world = World::new(7);
    setup(&mut world, 1, RICH);
    let hall = spawn_building(&mut world, "hall");
    let actions = building_actions(&world, hall);
    assert!(actions.contains(&unit_action(&world, "settler")));
    assert!(actions.contains(&tech_action(&world, "shoulder_packs")));
    assert!(actions.contains(&tech_action(&world, "era_2")));
    assert!(!actions.contains(&PanelAction::CancelQueue(0)));
    let buttons = panel_buttons(
        &world,
        &world.data,
        OWNER,
        &Selection::default(),
        Some(hall),
    );
    let shoulder = tech_action(&world, "shoulder_packs");
    let era = tech_action(&world, "era_2");
    assert!(
        buttons
            .iter()
            .find(|b| b.action == shoulder)
            .expect("button")
            .enabled
    );
    assert!(
        !buttons
            .iter()
            .find(|b| b.action == era)
            .expect("button")
            .enabled
    );
}

#[test]
fn forge_at_era_four_has_fifteen_research_actions() {
    let mut world = World::new(7);
    setup(&mut world, 4, RICH);
    let forge = spawn_building(&mut world, "forge");
    let actions = building_actions(&world, forge);
    assert_eq!(actions.len(), 15);
    assert!(
        actions
            .iter()
            .all(|a| matches!(a, PanelAction::Research(_)))
    );
}

#[test]
fn gunner_and_bombard_need_black_powder() {
    let mut world = World::new(7);
    setup(&mut world, 4, RICH);
    let archery = spawn_building(&mut world, "archery_yard");
    let engine = spawn_building(&mut world, "engine_works");
    let gunner = unit_action(&world, "gunner");
    let bombard = unit_action(&world, "bombard");
    assert!(!building_actions(&world, archery).contains(&gunner));
    assert!(!building_actions(&world, engine).contains(&bombard));
    let black_powder = world.data.tech_key("black_powder").expect("tech");
    world.players[OWNER.index()].techs.push(black_powder);
    assert!(building_actions(&world, archery).contains(&gunner));
    assert!(building_actions(&world, engine).contains(&bombard));
}

#[test]
fn cancel_appears_with_queue_or_research() {
    let mut world = World::new(7);
    setup(&mut world, 1, RICH);
    let hall = spawn_building(&mut world, "hall");
    let cancel = PanelAction::CancelQueue(0);
    assert!(!building_actions(&world, hall).contains(&cancel));
    let settler = world.data.unit_key("settler").expect("unit");
    let state = world
        .entities
        .get_mut(hall)
        .expect("hall")
        .building
        .as_mut()
        .expect("state");
    state.queue.push(QueueItem {
        def: settler,
        ticks_left: 50,
        paid: Cost::default(),
    });
    assert_eq!(building_actions(&world, hall).last(), Some(&cancel));
    let shoulder = world.data.tech_key("shoulder_packs").expect("tech");
    let state = world
        .entities
        .get_mut(hall)
        .expect("hall")
        .building
        .as_mut()
        .expect("state");
    state.queue.clear();
    state.research = Some((shoulder, 100));
    assert_eq!(building_actions(&world, hall).last(), Some(&cancel));
}

#[test]
fn research_buttons_disable_while_busy_or_unaffordable() {
    let mut world = World::new(7);
    setup(&mut world, 1, RICH);
    let hall = spawn_building(&mut world, "hall");
    let shoulder = tech_action(&world, "shoulder_packs");
    let shoulder_id = world.data.tech_key("shoulder_packs").expect("tech");
    let enabled = |world: &World, action: PanelAction| {
        panel_buttons(world, &world.data, OWNER, &Selection::default(), Some(hall))
            .into_iter()
            .find(|b| b.action == action)
            .map(|b| b.enabled)
    };
    assert_eq!(enabled(&world, shoulder), Some(true));
    let state = world
        .entities
        .get_mut(hall)
        .expect("hall")
        .building
        .as_mut()
        .expect("state");
    state.research = Some((shoulder_id, 1));
    assert_eq!(enabled(&world, shoulder), Some(false));
    let state = world
        .entities
        .get_mut(hall)
        .expect("hall")
        .building
        .as_mut()
        .expect("state");
    state.research = None;
    world.players[OWNER.index()].resources = [0; 4];
    assert_eq!(enabled(&world, shoulder), Some(false));
    assert_eq!(enabled(&world, unit_action(&world, "settler")), Some(false));
}

#[test]
fn era_techs_only_show_in_their_era_and_researched_techs_hide() {
    let mut world = World::new(7);
    setup(&mut world, 2, RICH);
    let hall = spawn_building(&mut world, "hall");
    let actions = building_actions(&world, hall);
    assert!(!actions.contains(&tech_action(&world, "era_2")), "past era");
    assert!(
        actions.contains(&tech_action(&world, "era_3")),
        "current era"
    );
    assert!(
        !actions.contains(&tech_action(&world, "era_4")),
        "future era"
    );
    assert!(actions.contains(&tech_action(&world, "pull_carts")));
    let shoulder = world.data.tech_key("shoulder_packs").expect("tech");
    world.players[OWNER.index()].techs.push(shoulder);
    assert!(!building_actions(&world, hall).contains(&PanelAction::Research(shoulder)));
    setup(&mut world, 4, RICH);
    for key in ["era_2", "era_3", "era_4"] {
        assert!(!building_actions(&world, hall).contains(&tech_action(&world, key)));
    }
}

#[test]
fn tooltips_format_costs_stats_effects_and_flags() {
    let world = World::new(7);
    let data = &world.data;
    let hall = data
        .building(data.building_key("hall").expect("hall"))
        .expect("def");
    let text = building_tooltip(&world, OWNER, hall);
    assert!(text.starts_with("Hall\n") && text.contains("Cost: "));
    assert!(text.contains(&format!("Build: {}s", hall.build_ticks / 20)));
    let settler = data
        .unit(data.unit_key("settler").expect("settler"))
        .expect("def");
    let text = unit_tooltip(&world, OWNER, settler);
    assert!(text.starts_with("Settler\n"));
    assert!(text.contains(&format!("HP {} Attack {}", settler.hp, settler.attack)));
    assert!(text.contains(&format!(
        "Armor {}/{}",
        settler.armor_melee, settler.armor_pierce
    )));
    assert!(text.contains(&format!("Train: {}s", settler.train_ticks / 20)));
    let tech = |key: &str| data.tech(data.tech_key(key).expect("tech")).expect("def");
    let text = tech_tooltip(&world, OWNER, tech("shoulder_packs"));
    assert!(text.starts_with("Shoulder Packs\n"));
    assert!(text.contains("Cost: 100 food") && text.contains("Research: 30s"));
    assert!(text.contains("Carry +5 (settler)"));
    assert!(tech_tooltip(&world, OWNER, tech("melee_attack_1")).contains("Attack +1 (all)"));
    assert!(tech_tooltip(&world, OWNER, tech("pull_carts")).contains("Speed x1100/1000 (settler)"));
    assert!(
        tech_tooltip(&world, OWNER, tech("black_powder")).contains("Enables Gunner and Bombard")
    );
    assert!(tech_tooltip(&world, OWNER, tech("era_2")).contains("Advances to the next era"));
}

#[test]
fn arrow_slits_tooltip_reports_its_effect_not_a_flag() {
    let world = World::new(7);
    let data = &world.data;
    let tech = |key: &str| data.tech(data.tech_key(key).expect("tech")).expect("def");
    let text = tech_tooltip(&world, OWNER, tech("arrow_slits"));
    assert!(text.starts_with("Arrow Slits\n"));
    assert!(text.contains("Cost: 150 food 50 gold"));
    assert!(text.contains("Research: 45s"));
    assert!(text.contains("Arrow Range +1 (building)"));
    assert!(!text.contains("Tower arrow slits"));
    assert!(
        flag_text("arrow_slits").is_none(),
        "arrow_slits must not fall back to the flag-only table"
    );
    assert_eq!(
        flag_text("black_powder"),
        Some("Enables Gunner and Bombard"),
        "flag-only tech still resolves through flag_text"
    );
    assert_eq!(
        flag_text("tower_bombards"),
        Some("Enables Bombard Tower"),
        "flag-only tech still resolves through flag_text"
    );
}
