//! Faction-aware command panel tests: discounted costs and unique filtering.

use hf_sim::World;

use super::tests::{
    OWNER, RICH, building_actions, select, setup, spawn_building, spawn_unit, tech_action,
    unit_action,
};
use super::{PanelAction, panel_buttons, tech_tooltip};

fn keep_actions(world: &mut World, faction: Option<&str>) -> Vec<PanelAction> {
    setup(world, 4, RICH);
    if let Some(key) = faction {
        assert!(world.set_faction(OWNER, key), "faction {key} exists");
    }
    let keep = spawn_building(world, "keep");
    building_actions(world, keep)
}

#[test]
fn vaelmark_levy_button_enabled_and_tooltip_shows_discounted_cost() {
    let mut world = World::new(7);
    setup(&mut world, 1, RICH);
    world.players[OWNER.index()].resources = [44_000, 0, 12_000, 0];
    assert!(world.set_faction(OWNER, "vaelmark"));
    let barracks = spawn_building(&mut world, "barracks");
    let buttons = panel_buttons(&world, &world.data, OWNER, &select(&[]), Some(barracks));
    let levy = buttons
        .iter()
        .find(|b| b.action == unit_action(&world, "levy"))
        .expect("Levy train button");
    assert!(
        levy.enabled,
        "20% discounted 44 food / 12 gold is affordable"
    );
    assert!(
        levy.tooltip.contains("Cost: 44 food 12 gold"),
        "tooltip: {}",
        levy.tooltip
    );
    assert!(!levy.tooltip.contains("55 food"));
}

#[test]
fn aldermere_field_palette_tooltip_shows_discounted_timber() {
    let mut world = World::new(7);
    setup(&mut world, 1, RICH);
    assert!(world.set_faction(OWNER, "aldermere"));
    let settler = spawn_unit(&mut world, "settler");
    let buttons = panel_buttons(&world, &world.data, OWNER, &select(&[settler]), None);
    let field = buttons
        .iter()
        .find(|b| matches!(&b.action, PanelAction::Build(_)) && b.tooltip.starts_with("Field\n"))
        .expect("field palette button");
    assert!(
        field.tooltip.contains("52 timber"),
        "tooltip: {}",
        field.tooltip
    );
    assert!(!field.tooltip.contains("70 timber"));
}

#[test]
fn faction_tech_tooltips_use_world_costs() {
    let tech_tooltip_for = |faction: &str, key: &str| {
        let mut world = World::new(7);
        setup(&mut world, 3, RICH);
        assert!(world.set_faction(OWNER, faction));

        let def = world.data.tech_key(key).expect("tech");
        let tech = world.data.tech(def).expect("def");
        tech_tooltip(&world, OWNER, tech)
    };

    let ashfeld = tech_tooltip_for("ashfeld", "arrow_damage_1");
    assert!(
        ashfeld.contains("Cost: 75 food 50 timber"),
        "tooltip: {ashfeld}"
    );

    let felling = tech_tooltip_for("thornwood", "felling_wedges");
    assert!(felling.contains("Cost: 50 timber"), "tooltip: {felling}");
    let honed = tech_tooltip_for("thornwood", "honed_axes");
    assert!(honed.contains("Cost: free"), "tooltip: {honed}");

    let fervent = tech_tooltip_for("sunmarch", "fervent_preaching");
    assert!(fervent.contains("Cost: free"), "tooltip: {fervent}");
}

const UNIQUE_UNITS: [&str; 8] = [
    "mere_longbow",
    "steppe_lasso",
    "shieldbreaker",
    "reef_corsair",
    "oathsworn",
    "sun_lancer",
    "briar_stalker",
    "ember_cannoneer",
];

const UNIQUE_TECHS: [&str; 16] = [
    "yew_staves",
    "volley_drill",
    "remount",
    "endless_herds",
    "deep_foundations",
    "iron_gates",
    "tar_hulls",
    "free_ports",
    "war_songs",
    "last_stand",
    "pilgrim_roads",
    "radiant_order",
    "snares",
    "living_walls",
    "fine_powder",
    "long_barrels",
];

#[test]
fn keep_filters_other_factions_unique_units_and_techs() {
    let mut alder = World::new(7);
    let actions = keep_actions(&mut alder, Some("aldermere"));
    assert!(actions.contains(&unit_action(&alder, "mere_longbow")));
    assert!(actions.contains(&tech_action(&alder, "yew_staves")));
    assert!(actions.contains(&tech_action(&alder, "volley_drill")));
    assert!(!actions.contains(&unit_action(&alder, "shieldbreaker")));
    assert!(!actions.contains(&tech_action(&alder, "deep_foundations")));

    let mut durn = World::new(7);
    let actions = keep_actions(&mut durn, Some("durnholt"));
    assert!(actions.contains(&unit_action(&durn, "shieldbreaker")));
    assert!(!actions.contains(&unit_action(&durn, "mere_longbow")));
    assert!(!actions.contains(&tech_action(&durn, "yew_staves")));

    let mut none = World::new(7);
    let actions = keep_actions(&mut none, None);
    for key in UNIQUE_UNITS {
        assert!(
            !actions.contains(&unit_action(&none, key)),
            "no-faction player must not see {key}"
        );
    }
    for key in UNIQUE_TECHS {
        assert!(
            !actions.contains(&tech_action(&none, key)),
            "no-faction player must not see {key}"
        );
    }
    assert!(actions.contains(&unit_action(&none, "great_sling")));
}
