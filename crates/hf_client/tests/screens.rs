//! Headless tests for the menu, setup and lobby screens: layout, hit testing and the
//! pure text helpers. Nothing here calls a drawing function.

use hf_client::screens::common::{Rect, append_ascii, pop_char, settings_lines, slot_label};
use hf_client::screens::lobby::{self, CHAT_MAX_CHARS, LobbyHit};
use hf_client::screens::menu::{
    self, ADDRESS_MAX_CHARS, MenuHit, MenuState, NAME_MAX_CHARS, address_char_allowed,
    name_char_allowed,
};
use hf_client::screens::setup::{self, ROWS, SetupHit, SetupRow, SetupState};
use hf_net::protocol::{LobbySettings, LobbySlot};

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

fn menu_rects(layout: &menu::MenuLayout) -> Vec<Rect> {
    let mut rects = vec![
        layout.play,
        layout.name,
        layout.host,
        layout.refresh_lan,
        layout.address,
        layout.join,
        layout.options,
        layout.quit,
    ];
    rects.extend(layout.lan_rows.iter().copied());
    rects
}

fn push_name(text: &mut String, c: char) -> bool {
    append_ascii(text, c, name_char_allowed, NAME_MAX_CHARS)
}

fn push_address(text: &mut String, c: char) -> bool {
    append_ascii(text, c, address_char_allowed, ADDRESS_MAX_CHARS)
}

fn slot(name: &str, occupied: bool, ai: bool) -> LobbySlot {
    LobbySlot {
        name: name.to_owned(),
        ready: false,
        team: 0,
        colour: 0,
        occupied,
        ai,
        ping_ms: 0,
    }
}

#[test]
fn menu_defaults_and_filters() {
    let state = MenuState::default();
    assert_eq!(state.name, "Player");
    assert_eq!(state.join_address, "127.0.0.1:47800");
    assert!(state.lan.is_empty() && state.error.is_none());

    let mut name = String::from("Alice_1-x.");
    for rejected in [':', 'é', '\n', '/'] {
        assert!(!push_name(&mut name, rejected));
    }
    assert!(push_name(&mut name, ' '));
    assert_eq!(name, "Alice_1-x. ");

    let mut address = String::from("10.0.0.5:47800");
    for rejected in [' ', '/', 'é'] {
        assert!(!push_address(&mut address, rejected));
    }
    assert_eq!(address, "10.0.0.5:47800");

    let mut two = String::new();
    assert!(append_ascii(&mut two, 'a', name_char_allowed, 2));
    assert!(append_ascii(&mut two, 'b', name_char_allowed, 2));
    assert!(!append_ascii(&mut two, 'c', name_char_allowed, 2));
    assert_eq!(two, "ab");

    let mut unicode = String::from("aé");
    assert!(pop_char(&mut unicode));
    assert_eq!(unicode, "a");
    assert!(pop_char(&mut unicode));
    assert!(!pop_char(&mut unicode));
}

#[test]
fn menu_layout_fits_and_hits() {
    for vp in VIEWPORTS {
        let layout = menu::menu_layout(vp, 0);
        let rects = menu_rects(&layout);
        assert!(rects.iter().all(|rect| inside(*rect, vp)), "{vp:?}");
        assert_disjoint(&rects);
        assert!(layout.lan_rows.is_empty() && layout.lan_hidden == 0);
        assert!(layout.error_y < layout.options.1);
        let expected = [
            (layout.play, MenuHit::Play),
            (layout.name, MenuHit::NameField),
            (layout.host, MenuHit::Host),
            (layout.refresh_lan, MenuHit::RefreshLan),
            (layout.address, MenuHit::AddressField),
            (layout.join, MenuHit::Join),
            (layout.options, MenuHit::Options),
            (layout.quit, MenuHit::Quit),
        ];
        for (rect, hit) in expected {
            assert_eq!(menu::hit_test(&layout, center(rect)), hit);
        }
        assert_eq!(menu::hit_test(&layout, (0.0, 0.0)), MenuHit::None);
    }
}

#[test]
fn menu_lan_rows_window_and_hits() {
    let vp = (1280.0, 720.0);
    let layout = menu::menu_layout(vp, 20);
    assert!(!layout.lan_rows.is_empty() && layout.lan_rows.len() < 20);
    assert_eq!(layout.lan_hidden, 20 - layout.lan_rows.len());
    let rects = menu_rects(&layout);
    assert!(rects.iter().all(|rect| inside(*rect, vp)));
    assert_disjoint(&rects);
    for (index, row) in layout.lan_rows.iter().enumerate() {
        assert_eq!(menu::hit_test(&layout, center(*row)), MenuHit::Lan(index));
    }
    let three = menu::menu_layout(vp, 3);
    assert_eq!((three.lan_rows.len(), three.lan_hidden), (3, 0));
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
fn setup_apply_row_and_values() {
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

#[test]
fn lobby_chat_and_input_helpers() {
    assert!(lobby::recent_chat(&[]).is_empty());
    let chat: Vec<String> = (0..100).map(|index| format!("line {index}")).collect();
    let tail = lobby::recent_chat(&chat);
    assert_eq!(tail.len(), lobby::CHAT_VISIBLE_LINES);
    assert_eq!(tail[0], "line 92");
    assert_eq!(tail[7], "line 99");
    for count in [1_usize, 3, 8, 9] {
        let chat: Vec<String> = (0..count).map(|index| format!("line {index}")).collect();
        assert_eq!(lobby::recent_chat(&chat).len(), count.min(8));
    }

    let mut input = String::new();
    assert!(lobby::append_chat_char(&mut input, 'a'));
    assert!(lobby::append_chat_char(&mut input, 'é'));
    assert!(!lobby::append_chat_char(&mut input, '\n'));
    assert_eq!(input, "aé");
    let mut full = "x".repeat(CHAT_MAX_CHARS);
    assert!(!lobby::append_chat_char(&mut full, 'y'));
    assert_eq!(full.chars().count(), CHAT_MAX_CHARS);
    assert!(pop_char(&mut input));
    assert_eq!(input, "a");

    let mut empty = String::new();
    assert_eq!(lobby::take_chat_input(&mut empty), None);
    let mut spaces = String::from("  ");
    assert_eq!(lobby::take_chat_input(&mut spaces), None);
    assert_eq!(spaces, "  ");
    let mut draft = String::from("  hello  ");
    assert_eq!(lobby::take_chat_input(&mut draft).as_deref(), Some("hello"));
    assert!(draft.is_empty());
    let mut unicode = String::from("  Grüße  ");
    assert_eq!(
        lobby::take_chat_input(&mut unicode).as_deref(),
        Some("Grüße")
    );
}

#[test]
fn lobby_labels_and_settings_lines() {
    assert_eq!(slot_label(None), "empty");
    assert_eq!(slot_label(Some(&LobbySlot::empty(0, 1))), "empty");
    assert_eq!(slot_label(Some(&slot("Alice", true, false))), "Alice");
    assert_eq!(slot_label(Some(&slot("", true, false))), "Player");
    assert_eq!(slot_label(Some(&slot("Bot", true, true))), "Bot (AI)");
    assert_eq!(slot_label(Some(&slot("", true, true))), "AI");

    let default = settings_lines(&LobbySettings::default());
    assert_eq!(default.len(), 9);
    assert_eq!(default[0], "Map: default (64 x 64)");
    assert_eq!(default[1], "Eras: 1 to 4");
    assert_eq!(default[4], "Speed: 100%");
    assert_eq!(default[8], "Lock teams: off");
    let custom = LobbySettings {
        speed_permille: 1500,
        population: 300,
        map: "open_grass".to_owned(),
        map_size: 96,
        start_era: 2,
        end_era: 3,
        mode: "deathmatch".to_owned(),
        reveal_map: true,
        lock_teams: true,
        treaty_minutes: 15,
        cheats: true,
    };
    let lines = settings_lines(&custom);
    assert_eq!(lines[0], "Map: open_grass (96 x 96)");
    assert_eq!(lines[1], "Eras: 2 to 3");
    assert_eq!(lines[4], "Speed: 150%");
    assert_eq!(
        (lines[6].as_str(), lines[7].as_str(), lines[8].as_str()),
        ("Cheats: on", "Reveal map: on", "Lock teams: on")
    );
}

#[test]
fn lobby_layout_fits_and_hits() {
    for vp in VIEWPORTS {
        let layout = lobby::lobby_layout(vp);
        assert_eq!(layout.slot_rows.len(), 8);
        let mut rects = vec![
            layout.settings,
            layout.chat,
            layout.input,
            layout.ready,
            layout.start,
            layout.leave,
        ];
        rects.extend(layout.slot_rows.iter().copied());
        assert_disjoint(&rects);
        assert!(rects.iter().all(|rect| inside(*rect, vp)), "{vp:?}");
        for (index, row) in layout.slot_rows.iter().enumerate() {
            for is_host in [true, false] {
                assert_eq!(
                    lobby::hit_test(&layout, center(*row), is_host),
                    LobbyHit::Slot(index)
                );
            }
        }
        assert_eq!(
            lobby::hit_test(&layout, center(layout.ready), false),
            LobbyHit::Ready
        );
        assert_eq!(
            lobby::hit_test(&layout, center(layout.start), true),
            LobbyHit::Start
        );
        assert_eq!(
            lobby::hit_test(&layout, center(layout.start), false),
            LobbyHit::None
        );
        assert_eq!(
            lobby::hit_test(&layout, center(layout.leave), true),
            LobbyHit::Leave
        );
        assert_eq!(
            lobby::hit_test(&layout, center(layout.input), true),
            LobbyHit::None
        );
    }
}
