//! Headless layout and hit-testing tests for the Options screen (task 22.1).

use super::panel::{PAGES, ROW_GAP, ROW_HEIGHT, ROW_PITCH, max_scroll, row_at, row_rect};
use super::*;
use crate::settings::Settings;

const VP: (f32, f32) = (1280.0, 720.0);

fn center(rect: Rect) -> (f32, f32) {
    (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0)
}

fn rects_at(scale: u32, page: OptionsPage) -> (Settings, OptionsRects) {
    let settings = Settings {
        ui_scale_permille: scale,
        ..Settings::default()
    };
    let rects = options_rects(VP, &settings, page, 0.0);
    (settings, rects)
}

fn inside_viewport(rect: Rect, vp: (f32, f32)) -> bool {
    rect.2 > 0.0
        && rect.3 > 0.0
        && rect.0 >= 0.0
        && rect.1 >= 0.0
        && rect.0 + rect.2 <= vp.0 + 0.001
        && rect.1 + rect.3 <= vp.1 + 0.001
}

#[test]
fn layout_fits_at_75_percent_and_150_percent() {
    for scale in [750, 1000, 1500] {
        let expected = scale as f32 / 1000.0;
        for page in PAGES {
            let (settings, first) = rects_at(scale, page);
            let limit = max_scroll(first.list, ACTIONS.len(), first.scale);
            assert!(limit > 0.0, "hotkey list must scroll at {scale}");
            for scroll in [0.0, limit] {
                let r = options_rects(VP, &settings, page, scroll);
                assert!((r.scale - expected).abs() < 1e-6);
                for rect in [r.tabs[0], r.tabs[3], r.save, r.back, r.content, r.list] {
                    assert!(inside_viewport(rect, VP), "{scale} {page:?} {rect:?}");
                }
                assert!(
                    r.hint.2 > 60.0 * r.scale,
                    "{scale} {page:?} hint {:?}",
                    r.hint
                );
                assert!(r.hint.1 < r.content.1);
                assert!(r.content.1 + r.content.3 < r.save.1);
                assert!(r.save.0 + r.save.2 <= r.back.0);
                for pair in r.tabs.windows(2) {
                    assert!(pair[0].0 + pair[0].2 <= pair[1].0);
                }
                assert!(r.tabs[3].1 + r.tabs[3].3 < r.content.1);
                assert_eq!(r.reset.is_some(), page == OptionsPage::Hotkeys);
                if let Some(reset) = r.reset {
                    assert!(inside_viewport(reset, VP));
                    assert!(reset.0 + reset.2 < r.save.0);
                }
                for rect in r.video_rows.into_iter().chain(r.gameplay_rows) {
                    assert!(inside_viewport(rect, VP), "{scale} {page:?} {rect:?}");
                    assert!(
                        rect.0 >= r.content.0
                            && rect.0 + rect.2 <= r.content.0 + r.content.2 + 0.01
                    );
                    assert!(
                        rect.1 >= r.content.1
                            && rect.1 + rect.3 <= r.content.1 + r.content.3 + 0.01
                    );
                }
                for (rect, _) in r.audio_rows.iter().map(|row| (*row, ())) {
                    assert!(inside_viewport(rect, VP), "{scale} {page:?} {rect:?}");
                }
                assert!(inside_viewport(r.scale_down, VP) && inside_viewport(r.scale_up, VP));
                assert!(r.scale_down.0 + r.scale_down.2 <= r.scale_up.0);
                assert!(r.scale_up.0 + r.scale_up.2 < r.video_rows[1].0 + r.video_rows[1].2);
                for (hit, track) in r.sliders {
                    assert!(inside_viewport(hit, VP) && inside_viewport(track, VP));
                    assert!(track.2 > 0.0, "slider track too narrow at {scale}");
                    assert!(hit.0 <= track.0 && hit.0 + hit.2 >= track.0 + track.2);
                }
                if page == OptionsPage::Hotkeys {
                    assert!(r.hotkeys.len() > 3, "visible hotkey rows at {scale}");
                    for (_, rect) in &r.hotkeys {
                        assert!(rect.1 >= r.list.1 - 0.001);
                        assert!(rect.1 + rect.3 <= r.list.1 + r.list.3 + 0.001);
                        assert!(inside_viewport(*rect, VP));
                    }
                } else {
                    assert!(r.hotkeys.is_empty());
                }
            }
        }
    }
    // Pixel sizes follow the scale: footer buttons are 1.5x larger at 150% than 100%.
    let (_, small) = rects_at(750, OptionsPage::Video);
    let (_, normal) = rects_at(1000, OptionsPage::Video);
    let (_, large) = rects_at(1500, OptionsPage::Video);
    assert!((normal.back.3 - 38.0).abs() < 1e-3);
    assert!((small.back.3 - 28.5).abs() < 1e-3);
    assert!((large.back.3 - 57.0).abs() < 1e-3);
    assert!(large.tabs[0].2 > normal.tabs[0].2 && normal.tabs[0].2 > small.tabs[0].2);
}

const LIST: Rect = (32.0, 112.0, 1216.0, 528.0);

#[test]
fn scroll_is_clamped_to_content() {
    let limit = max_scroll(LIST, ACTIONS.len(), 1.0);
    assert!(limit > 0.0);
    assert_eq!(limit, ACTIONS.len() as f32 * ROW_PITCH - ROW_GAP - LIST.3);
    assert_eq!(max_scroll(LIST, 1, 1.0), 0.0);
    assert_eq!(
        max_scroll((0.0, 0.0, 100.0, 0.0), ACTIONS.len(), 1.0),
        ACTIONS.len() as f32 * ROW_PITCH - ROW_GAP
    );
    assert_eq!(
        max_scroll((0.0, 0.0, 100.0, 0.0), ACTIONS.len(), 1.5),
        (ACTIONS.len() as f32 * ROW_PITCH - ROW_GAP) * 1.5
    );
}

#[test]
fn row_hit_testing_accounts_for_scroll_and_gaps() {
    let first = row_rect(LIST, 0, 0.0, 1.0);
    assert_eq!(
        row_at(LIST, 0.0, (first.0 + 10.0, first.1 + 5.0), 1.0),
        Some(0)
    );
    assert_eq!(
        row_at(LIST, 0.0, (first.0 + 10.0, first.1 + ROW_HEIGHT + 1.0), 1.0),
        None
    );
    let second = row_rect(LIST, 1, 0.0, 1.0);
    assert_eq!(
        row_at(LIST, 0.0, (second.0 + 10.0, second.1 + 5.0), 1.0),
        Some(1)
    );
    // Scrolled down: the top of row 0 leaves the list. A point at the top edge of
    // the list still hits row 0, while scrolled-out rows cannot be hit.
    assert_eq!(
        row_at(LIST, 20.0, (first.0 + 10.0, LIST.1 + 5.0), 1.0),
        Some(0)
    );
    assert_eq!(row_at(LIST, 0.0, (first.0 + 10.0, LIST.1 - 1.0), 1.0), None);
    assert_eq!(
        row_at(
            LIST,
            0.0,
            (first.0 + 10.0, row_rect(LIST, 0, 20.0, 1.0).1 - 1.0),
            1.0
        ),
        None
    );
    // Rows shrink with the UI scale (0.75): 27 px tall with a 3 px gap.
    let small_list = (24.0, 84.0, 1232.0, 582.0);
    let small_first = row_rect(small_list, 0, 0.0, 0.75);
    assert!((small_first.3 - 27.0).abs() < 1e-4);
    assert_eq!(
        row_at(
            small_list,
            0.0,
            (small_first.0 + 5.0, small_first.1 + 5.0),
            0.75
        ),
        Some(0)
    );
    assert_eq!(
        row_at(
            small_list,
            0.0,
            (small_first.0 + 5.0, small_first.1 + 29.0),
            0.75
        ),
        None
    );
}

#[test]
fn hotkey_row_actions_account_for_scroll_clipping_and_gaps() {
    let settings = Settings::default();
    let rects = options_rects(VP, &settings, OptionsPage::Hotkeys, 0.0);
    let list = rects.list;
    let first = row_rect(list, 0, 0.0, 1.0);
    let x = first.0 + 10.0;
    assert_eq!(
        options_actions(&rects, (x, first.1 + 5.0)),
        Some(OptionAction::Capture(0))
    );
    assert_eq!(
        options_actions(&rects, (x, first.1 + ROW_HEIGHT + 1.5)),
        None
    );
    let second = row_rect(list, 1, 0.0, 1.0);
    assert_eq!(
        options_actions(&rects, (x, second.1 + 5.0)),
        Some(OptionAction::Capture(1))
    );
    // Above the list and just below it no row is hit.
    assert_eq!(options_actions(&rects, (x, list.1 - 1.0)), None);
    assert_eq!(options_actions(&rects, (x, list.1 + list.3 + 2.0)), None);
    // Scrolled: row 0 is clipped to the list top, so a click there still hits row 0.
    let scrolled = options_rects(VP, &settings, OptionsPage::Hotkeys, 10.0);
    assert_eq!(
        options_actions(&scrolled, (x, list.1 + 5.0)),
        Some(OptionAction::Capture(0))
    );
    // Scrolled to the end: the last action is clickable near the list bottom.
    let limit = max_scroll(list, ACTIONS.len(), rects.scale);
    let end = options_rects(VP, &settings, OptionsPage::Hotkeys, limit);
    let last = row_rect(list, ACTIONS.len() - 1, limit, rects.scale);
    assert_eq!(
        options_actions(&end, (x, last.1 + last.3 / 2.0)),
        Some(OptionAction::Capture(ACTIONS.len() - 1))
    );
    // Reset lives on the Hotkeys page only.
    let reset = rects.reset.expect("reset on hotkeys page");
    assert_eq!(
        options_actions(&rects, center(reset)),
        Some(OptionAction::ResetHotkeys)
    );
    let video = options_rects(VP, &settings, OptionsPage::Video, 0.0);
    assert_eq!(options_actions(&video, center(reset)), None);
}
