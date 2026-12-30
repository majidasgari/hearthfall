//! Headless tests for the post-game screen: pure table layout, score columns and
//! the data struct. No drawing function is called.

use hf_client::screens::postgame::{PostGameData, layout};
use hf_sim::PlayerStats;

const WIDTHS: [f32; 5] = [640.0, 800.0, 1280.0, 1600.0, 1920.0];

fn stats(
    kills: u32,
    damage: u32,
    gathered: i64,
    buildings: u32,
    techs: u32,
    pop: u16,
    relics: u8,
) -> PlayerStats {
    PlayerStats {
        units_trained: 12,
        kills,
        losses: 3,
        damage_dealt: damage,
        resources_gathered: [gathered, 0, 0, 0],
        buildings_built: buildings,
        buildings_lost: 1,
        techs,
        pop_peak: pop,
        relics,
    }
}

fn synthetic() -> PostGameData {
    let names = vec![
        "Alex".to_owned(),
        "Bea".to_owned(),
        "Cy".to_owned(),
        "Dee".to_owned(),
        "Eli".to_owned(),
        "Fay".to_owned(),
        "Gus".to_owned(),
        "Hal".to_owned(),
    ];
    let player_stats: [PlayerStats; 8] = std::array::from_fn(|index| {
        let i = index as u32;
        stats(
            10 + i,
            500 + i * 50,
            200_000 + i64::from(i) * 4_000,
            5 + i,
            3 + i % 4,
            40 + index as u16 * 5,
            (index % 3) as u8,
        )
    });
    let score: [u32; 8] = std::array::from_fn(|index| player_stats[index].score());
    PostGameData {
        stats: player_stats,
        names,
        score,
        timeline: vec![
            (0, [0; 8]),
            (200, [10, 20, 30, 40, 50, 60, 70, 80]),
            (400, [210, 120, 90, 60, 300, 45, 15, 5]),
        ],
    }
}

#[test]
fn score_columns_match_stats_helpers() {
    let data = synthetic();
    // Player 0: military 10*20 + 500/50 = 210; economy 200000/2000 + 5*30 = 250;
    // technology 3*40 = 120; society 40*2 + 0 = 80; total 660.
    let first = &data.stats[0];
    assert_eq!(first.military(), 210);
    assert_eq!(first.economy(), 250);
    assert_eq!(first.technology(), 120);
    assert_eq!(first.society(), 80);
    assert_eq!(first.score(), 660);
    assert_eq!(data.score[0], 660);

    let rows = layout(&data, 1280.0);
    for player in 0..8 {
        let line = &rows[player + 1].0;
        let tokens: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
        let stat = &data.stats[player];
        assert_eq!(line.split_whitespace().count(), 6, "row {player}: {line:?}");
        assert_eq!(tokens[0], data.names[player]);
        assert_eq!(tokens[1], stat.military().to_string());
        assert_eq!(tokens[2], stat.economy().to_string());
        assert_eq!(tokens[3], stat.technology().to_string());
        assert_eq!(tokens[4], stat.society().to_string());
        assert_eq!(tokens[5], data.score[player].to_string());
        assert_eq!(data.score[player], stat.score());
    }
}

#[test]
fn layout_has_header_and_eight_non_overlapping_rows() {
    let data = synthetic();
    for width in WIDTHS {
        let rows = layout(&data, width);
        assert_eq!(rows.len(), 9, "width {width}");
        let header = &rows[0].0;
        for column in [
            "Player",
            "Military",
            "Economy",
            "Technology",
            "Society",
            "Score",
        ] {
            assert!(header.contains(column), "missing {column} in {header:?}");
        }
        let x = rows[0].1;
        let expected_len = rows[0].0.chars().count();
        for (index, (line, row_x, y)) in rows.iter().enumerate() {
            assert_eq!(*row_x, x, "width {width} row {index}");
            assert!(*row_x >= 0.0 && *row_x < width, "x out of bounds: {row_x}");
            assert!(!line.is_empty() && !line.contains('\n') && !line.contains('\t'));
            assert_eq!(line.chars().count(), expected_len, "{line:?}");
            // Conservative glyph budget: 8 px per character at the row font.
            assert!(
                (line.chars().count() as f32) * 8.0 <= width,
                "width {width} line too wide: {line:?}"
            );
            assert!(*y > 0.0 && *y + 20.0 < 720.0, "y out of screen: {y}");
            if index > 0 {
                let prev_y = rows[index - 1].2;
                assert!(*y > prev_y, "y must increase: {prev_y} then {y}");
                assert!(*y - prev_y >= 24.0, "rows overlap: {prev_y} then {y}");
            }
        }
        assert_eq!(rows[0].2, TOP_Y);
        assert_eq!(rows[8].2, TOP_Y + 8.0 * ROW_STEP);
    }
}

const TOP_Y: f32 = 120.0;
const ROW_STEP: f32 = 30.0;

#[test]
fn layout_handles_short_empty_and_missing_names() {
    let base = synthetic();
    let mut data = base.clone();
    data.names = vec![
        "".to_owned(),
        "A".to_owned(),
        "A very long player name that will not fit".to_owned(),
    ];
    for width in WIDTHS {
        let rows = layout(&data, width);
        assert_eq!(rows.len(), 9);
        let line_len = rows[0].0.chars().count();
        assert!(rows[1].0.starts_with("Player 1  "), "{:?}", rows[1].0);
        assert!(rows[2].0.starts_with("A  "), "{:?}", rows[2].0);
        assert!(
            rows[3].0.starts_with("A very long play..  "),
            "{:?}",
            rows[3].0
        );
        assert!(rows[4].0.starts_with("Player 4  "), "{:?}", rows[4].0);
        assert!(rows[8].0.starts_with("Player 8  "), "{:?}", rows[8].0);
        for row in &rows {
            assert_eq!(row.0.chars().count(), line_len);
            assert!((row.0.chars().count() as f32) * 8.0 <= width);
        }
        // Scores survive the missing/truncated names.
        for player in 0..8 {
            let last_five: Vec<&str> = rows[player + 1]
                .0
                .split_whitespace()
                .rev()
                .take(5)
                .collect();
            let last_five: Vec<&str> = last_five.into_iter().rev().collect();
            let stat = &data.stats[player];
            let expected = [
                stat.military().to_string(),
                stat.economy().to_string(),
                stat.technology().to_string(),
                stat.society().to_string(),
                data.score[player].to_string(),
            ];
            assert_eq!(
                last_five,
                expected.iter().map(String::as_str).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn draw_method_matches_contract_signature() {
    let _: fn(&PostGameData, Option<(f32, f32)>) = PostGameData::draw;
}

#[test]
fn timeline_and_default_construction() {
    let data = synthetic();
    assert_eq!(data.timeline.len(), 3);
    assert_eq!(data.timeline[0], (0, [0; 8]));
    assert_eq!(data.timeline[1].0, 200);
    assert_eq!(data.timeline[2].1[4], 300);
    assert_eq!(data.names.len(), 8);
    let expected: [u32; 8] = std::array::from_fn(|i| data.stats[i].score());
    assert_eq!(data.score, expected);

    let empty = PostGameData::default();
    assert!(empty.timeline.is_empty());
    assert!(empty.names.is_empty());
    assert_eq!(empty.score, [0; 8]);
    assert_eq!(empty.stats[0], PlayerStats::default());
    let rows = layout(&empty, 800.0);
    assert_eq!(rows.len(), 9);
    assert!(rows[1].0.starts_with("Player 1"));
    assert!(rows[8].0.contains("Player 8"));
}
