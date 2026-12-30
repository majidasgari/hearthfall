//! Content consistency: `assets/lang/en.toml` and the campaign briefings must
//! mirror the scenario briefings and trigger messages.

use std::path::Path;

use hf_data::scenario::{ScenarioEffect, read_scenario};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn en_strings_and_campaign_briefings_mirror_every_scenario() {
    let root = root();
    let lang_path = root.join("assets/lang/en.toml");
    let campaign_path = root.join("assets/campaigns/aldermere_campaign.toml");
    let lang: toml::Value = toml::from_str(
        &std::fs::read_to_string(&lang_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", lang_path.display())),
    )
    .unwrap_or_else(|error| panic!("parse {}: {error}", lang_path.display()));
    let campaign: toml::Value = toml::from_str(
        &std::fs::read_to_string(&campaign_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", campaign_path.display())),
    )
    .unwrap_or_else(|error| panic!("parse {}: {error}", campaign_path.display()));
    let missions = lang
        .get("missions")
        .and_then(toml::Value::as_table)
        .expect("missions table");
    let campaign_missions = campaign
        .get("mission")
        .and_then(toml::Value::as_array)
        .expect("mission list");
    assert_eq!(missions.len(), 6, "tutorial plus five missions");
    assert_eq!(campaign_missions.len(), 6);

    for (id, table) in missions {
        let scenario = read_scenario(&root.join(format!("assets/scenarios/{id}.toml")))
            .unwrap_or_else(|error| panic!("{id} scenario loads: {error}"));
        let briefing = table
            .get("briefing")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        assert_eq!(briefing, scenario.briefing, "{id} briefing in en.toml");

        let messages: Vec<&str> = scenario
            .trigger
            .iter()
            .flat_map(|trigger| trigger.effect.iter())
            .filter_map(|effect| match effect {
                ScenarioEffect::Message { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        for (index, expected) in messages.iter().enumerate() {
            let key = format!("message_{}", index + 1);
            let actual = table
                .get(&key)
                .and_then(toml::Value::as_str)
                .unwrap_or_else(|| panic!("{id} missing {key}"));
            assert_eq!(actual, *expected, "{id} {key} in en.toml");
        }
        assert!(
            table
                .get(format!("message_{}", messages.len() + 1))
                .is_none(),
            "{id} has extra en.toml messages"
        );

        let entry = campaign_missions
            .iter()
            .find(|mission| mission.get("id").and_then(toml::Value::as_str) == Some(id.as_str()))
            .unwrap_or_else(|| panic!("{id} missing from campaign"));
        let campaign_briefing = entry
            .get("briefing")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        assert_eq!(
            campaign_briefing, scenario.briefing,
            "{id} campaign briefing"
        );
    }
}
