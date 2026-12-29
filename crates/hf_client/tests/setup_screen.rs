//! Headless tests for the setup screen: cyclic options, row values, layout and hit testing.

use hf_client::screens::common::Rect;
use hf_client::screens::setup::{self, ROWS, SetupHit, SetupRow, SetupState};
use hf_data::load_default;
use hf_net::protocol::LobbySettings;

fn data_factions() -> Vec<(String, String)> {
    load_default()
        .expect("embedded game data")
        .factions()
        .map(|faction| (faction.key.clone(), faction.name.clone()))
        .collect()
}

const VIEWPORTS: [(f32, f32); 4] = [
    (1280.0, 720.0),
    (1920.0, 1080.0),
    (1024.0, 768.0),
    (800.0, 600.0),
];

fn center(rect: Rect) -> (f32, f32) {
    (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0)
}

fn inside(rect: Rect, vp: (f32, f32)) -> bool {
    rect.0 >= -0.001
        && rect.1 >= -0.001
        && rect.0 + rect.2 <= vp.0 + 0.001
        && rect.1 + rect.3 <= vp.1 + 0.001
}

fn assert_disjoint(rects: &[Rect]) {
    for (index, a) in rects.iter().enumerate() {
        for b in rects.iter().skip(index + 1) {
            let overlap = a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
            assert!(!overlap, "{a:?} overlaps {b:?}");
        }
    }
}

#[test]
fn setup_cycles() {
    let state = SetupState::default();
    assert_eq!((state.opponents, state.ai_difficulty), (1, 0));
    assert_eq!(state.settings, LobbySettings::default());

    assert_eq!(setup::next_map("default"), "open_grass");
    assert_eq!(setup::next_map("open_grass"), "default");
    let mut size = 48;
    for expected in [64_u16, 96, 48] {
        size = setup::next_map_size(size);
        assert_eq!(size, expected);
    }
    assert_eq!(setup::next_start_era(2), 3);
    assert_eq!(setup::next_start_era(3), 1);
    assert_eq!(setup::next_start_era(0), 1);
    for (start, end, expected) in [(1, 1, 2), (1, 4, 1), (3, 4, 3), (2, 1, 2), (1, 3, 4)] {
        assert_eq!(setup::next_end_era(start, end), expected);
    }
    assert_eq!(setup::next_mode("standard"), "deathmatch");
    assert_eq!(setup::next_mode("deathmatch"), "standard");
    let mut population = 50;
    for expected in [100_u16, 200, 300, 50] {
        population = setup::next_population(population);
        assert_eq!(population, expected);
    }
    let mut speed = 500;
    for expected in [750_u32, 1000, 1500, 500] {
        speed = setup::next_speed(speed);
        assert_eq!(speed, expected);
    }
    let mut opponents = 1;
    for expected in [2_u8, 3, 4, 5, 6, 7, 1] {
        opponents = setup::next_opponents(opponents);
        assert_eq!(opponents, expected);
    }
    assert_eq!(setup::next_opponents(0), 1);
    let mut difficulty = 0;
    for expected in [1_u8, 2, 0] {
        difficulty = setup::next_difficulty(difficulty);
        assert_eq!(difficulty, expected);
    }
    assert_eq!(setup::difficulty_label(0), "Easy");
    assert_eq!(setup::difficulty_label(1), "Normal");
    assert_eq!(setup::difficulty_label(2), "Hard");
}

#[test]
fn setup_factions_follow_data() {
    let expected = data_factions();
    assert!(!expected.is_empty());
    let first = &expected[0];

    let default_state = SetupState::default();
    assert_eq!(default_state.faction, first.0);
    assert_eq!(setup::faction_name(&default_state), first.1.as_str());
    assert_eq!(
        setup::row_value(&default_state, SetupRow::Faction),
        first.1.as_str()
    );
    assert_eq!(default_state.factions.len(), expected.len());
    for (choice, (key, name)) in default_state.factions.iter().zip(&expected) {
        assert_eq!(choice.key, *key);
        assert_eq!(choice.name, *name);
    }

    let data = load_default().expect("embedded game data");
    let injected = SetupState::from_data(&data);
    assert_eq!(injected.factions, default_state.factions);
    assert_eq!(injected.faction, first.0);

    let mut state = SetupState::default();
    for (index, (key, name)) in expected.iter().enumerate() {
        assert_eq!(state.faction, *key);
        assert_eq!(setup::faction_name(&state), name.as_str());
        assert_eq!(setup::row_value(&state, SetupRow::Faction), *name);
        let next_key = &expected[(index + 1) % expected.len()].0;
        assert_eq!(setup::next_faction(&state), *next_key);
        setup::apply_row(&mut state, SetupRow::Faction);
        assert_eq!(state.faction, *next_key);
    }
    assert_eq!(state.faction, first.0);

    let unknown = SetupState {
        faction: "not_a_faction".to_owned(),
        ..SetupState::default()
    };
    assert_eq!(setup::faction_name(&unknown), first.1.as_str());
    assert_eq!(
        setup::row_value(&unknown, SetupRow::Faction),
        first.1.as_str()
    );
    assert_eq!(setup::next_faction(&unknown), first.0);
}

#[test]
fn setup_apply_row_and_values() {
    let expected_factions = data_factions();
    assert!(!expected_factions.is_empty());
    let mut state = SetupState::default();
    for row in ROWS {
        setup::apply_row(&mut state, row);
    }
    assert_eq!(state.settings.map, "open_grass");
    assert_eq!(state.settings.map_size, 96);
    assert_eq!(state.settings.mode, "deathmatch");
    assert_eq!(state.settings.population, 300);
    assert_eq!(state.settings.speed_permille, 1500);
    assert_eq!((state.opponents, state.ai_difficulty), (2, 1));
    assert_eq!(
        state.faction,
        expected_factions[1 % expected_factions.len()].0
    );

    let mut eras = SetupState::default();
    setup::apply_row(&mut eras, SetupRow::StartEra);
    assert_eq!((eras.settings.start_era, eras.settings.end_era), (2, 4));
    setup::apply_row(&mut eras, SetupRow::EndEra);
    setup::apply_row(&mut eras, SetupRow::EndEra);
    assert_eq!((eras.settings.start_era, eras.settings.end_era), (2, 3));
    setup::apply_row(&mut eras, SetupRow::StartEra);
    assert_eq!((eras.settings.start_era, eras.settings.end_era), (3, 3));
    setup::apply_row(&mut eras, SetupRow::EndEra);
    assert_eq!(eras.settings.end_era, 4);

    let defaults = SetupState::default();
    let expected = [
        (SetupRow::Map, "default"),
        (SetupRow::MapSize, "64 x 64"),
        (SetupRow::StartEra, "Era 1"),
        (SetupRow::EndEra, "Era 4"),
        (SetupRow::Mode, "standard"),
        (SetupRow::Population, "200"),
        (SetupRow::Speed, "100%"),
        (SetupRow::Opponents, "1"),
        (SetupRow::Difficulty, "Easy"),
        (SetupRow::Faction, expected_factions[0].1.as_str()),
    ];
    for (row, value) in expected {
        assert_eq!(setup::row_value(&defaults, row), value);
        assert!(!setup::row_label(row).is_empty());
    }
}

#[test]
fn setup_layout_fits_and_hits() {
    for vp in VIEWPORTS {
        let layout = setup::setup_layout(vp);
        assert_eq!(layout.rows.len(), setup::ROW_COUNT);
        let mut rects = vec![layout.start, layout.back];
        for (index, row) in layout.rows.iter().enumerate() {
            assert!(inside(*row, vp));
            assert_eq!(
                setup::hit_test(&layout, center(*row)),
                SetupHit::Row(ROWS[index])
            );
            rects.push(*row);
        }
        assert!(rects.iter().all(|rect| inside(*rect, vp)), "{vp:?}");
        assert_disjoint(&rects);
        assert_eq!(
            setup::hit_test(&layout, center(layout.start)),
            SetupHit::Start
        );
        assert_eq!(
            setup::hit_test(&layout, center(layout.back)),
            SetupHit::Back
        );
        assert_eq!(setup::hit_test(&layout, (0.0, 0.0)), SetupHit::None);
    }
}
