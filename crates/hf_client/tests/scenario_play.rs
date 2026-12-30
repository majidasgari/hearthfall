//! Headless verification of scenario test-play and menu campaign/editor entries.

use hf_client::app::App;
use hf_client::scenario_flow::{Origin, ScenarioScreens, exit_match};
use hf_client::screens::campaign::CampaignState;
use hf_client::screens::editor::EditorState;
use hf_client::screens::menu::{self, MenuHit};

fn scenario(id: &str) -> hf_data::scenario::Scenario {
    let data = hf_data::load_default().expect("data");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/scenarios")
        .join(format!("{id}.toml"));
    hf_data::scenario::load_scenario_file(&path, &data).expect("scenario loads")
}

#[test]
fn scenario_builds_local_session_and_steps() {
    let scen = scenario("tutorial");
    let mut app = App::from_scenario(&scen).expect("scenario app");
    let mut events = Vec::new();
    for _ in 0..40 {
        app.sim_tick(&mut events);
    }
    let world = app.session.as_ref().expect("session").world();
    assert_eq!(world.tick, 40);
    assert_eq!(world.settings.map, "tutorial");
    assert!(world.is_running());
}

#[test]
fn every_campaign_scenario_starts_in_client() {
    for id in [
        "tutorial",
        "m1_first_hearth",
        "m2_embers_at_dusk",
        "m3_relic_road",
        "m4_saltwind_crossing",
        "m5_the_last_keep",
    ] {
        let scen = scenario(id);
        let mut app = App::from_scenario(&scen).unwrap_or_else(|| panic!("build {id}"));
        let mut events = Vec::new();
        for _ in 0..20 {
            app.sim_tick(&mut events);
        }
        assert!(app.session.as_ref().expect("session").world().is_running());
    }
}

#[test]
fn exit_match_covers_all_exit_sources() {
    assert!(exit_match(false, false, true));
    assert!(exit_match(false, true, false));
    assert!(exit_match(true, false, false));
    assert!(exit_match(true, true, true));
    assert!(!exit_match(false, false, false));
}

#[test]
fn leave_restore_returns_to_editor_after_test_play() {
    let mut flow = ScenarioScreens::new(None);
    let mut saved = EditorState::new();
    saved.status = Some("saved editor".to_owned());
    flow.editor_saved = Some(saved);
    flow.origin = Origin::Editor;

    flow.leave_restore();

    assert_eq!(flow.origin, Origin::None);
    assert_eq!(
        flow.editor.as_ref().and_then(|e| e.status.as_deref()),
        Some("saved editor")
    );
    assert!(flow.editor_saved.is_none());
}

#[test]
fn editor_postgame_escape_and_back_restore_editor_and_clear_saved() {
    for escape in [true, false] {
        let mut flow = ScenarioScreens::new(None);
        let mut saved = EditorState::new();
        saved.status = Some("unsaved editor".to_owned());
        flow.editor_saved = Some(saved);
        flow.origin = Origin::Editor;

        assert!(flow.editor_origin());
        assert_eq!(flow.scenario_back_label(), Some("Back to editor"));
        // Post-game Escape is not blocked by app.postgame; the back-button path
        // drives the production hit test at the button centre.
        let vp = (1280.0, 720.0);
        let leave_scenario = if escape {
            flow.escape_leaves_scenario(false, true)
        } else {
            let back = hf_client::screens::postgame::back_rect(vp);
            let center = (back.0 + back.2 / 2.0, back.1 + back.3 / 2.0);
            let clicked = hf_client::app_scenario::postgame_back_clicked(true, center, vp);
            assert!(clicked, "back button centre must hit");
            clicked
        };
        assert!(leave_scenario, "escape={escape} must leave the scenario");
        flow.finish_scenario_exit(leave_scenario);

        assert_eq!(flow.origin, Origin::None);
        assert!(flow.editor_saved.is_none());
        assert_eq!(
            flow.editor.as_ref().and_then(|e| e.status.as_deref()),
            Some("unsaved editor")
        );
    }
    let flow = ScenarioScreens::new(None);
    assert!(
        !flow.escape_leaves_scenario(false, true),
        "no scenario origin"
    );
    let mut editor_flow = ScenarioScreens::new(None);
    editor_flow.origin = Origin::Editor;
    assert!(
        !editor_flow.escape_leaves_scenario(true, true),
        "placement still blocks Escape"
    );
    let vp = (1280.0, 720.0);
    assert!(
        !hf_client::app_scenario::postgame_back_clicked(true, (1.0, 1.0), vp),
        "click away from back button must miss"
    );
    assert!(
        !hf_client::app_scenario::postgame_back_clicked(false, (1.0, 1.0), vp),
        "no click must not register"
    );
}

#[test]
fn leave_restore_returns_to_campaign_after_mission() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let progress = std::env::temp_dir().join(format!(
        "hearthfall_no_progress_{}.toml",
        std::process::id()
    ));
    let mut saved = CampaignState::load(
        &root.join("assets/campaigns/aldermere_campaign.toml"),
        &root.join("assets/scenarios"),
        &progress,
    )
    .expect("campaign loads");
    saved.selected = 3;
    let mut flow = ScenarioScreens::new(None);
    flow.campaign_saved = Some(saved);
    flow.origin = Origin::Campaign("m2_embers_at_dusk".to_owned());

    flow.leave_restore();

    assert_eq!(flow.origin, Origin::None);
    assert_eq!(flow.campaign.as_ref().map(|c| c.selected), Some(3));
    assert!(flow.campaign_saved.is_none());
}

#[test]
fn menu_has_campaign_and_editor_buttons_inside_viewport() {
    for vp in [(1280.0, 720.0), (1024.0, 768.0), (800.0, 600.0)] {
        let layout = menu::menu_layout(vp, 0);
        for (rect, hit) in [
            (layout.campaign, MenuHit::Campaign),
            (layout.editor, MenuHit::Editor),
            (layout.play, MenuHit::Play),
        ] {
            let center = (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0);
            assert_eq!(menu::hit_test(&layout, center), hit);
            assert!(rect.0 >= 0.0 && rect.0 + rect.2 <= vp.0 + 0.01);
        }
    }
}
