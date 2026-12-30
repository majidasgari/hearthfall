//! Pure layout, geometry and click resolution for the Options screen (task 22.1).
//!
//! Every size is multiplied by `scaled(1.0, settings)` (75%..=150%) so the screen
//! shrinks and grows with the UI-scale setting. Nothing here touches macroquad, so the
//! whole screen is testable headlessly.

use crate::hotkeys::ACTIONS;
use crate::screens::common::{self, Rect};
use crate::settings::{Settings, scaled};

use super::{OptionAction, OptionsPage, Volume};

/// Tab captions in tab order; `PAGES[index]` is the page each tab opens.
pub const TAB_NAMES: [&str; 4] = ["Video", "Audio", "Gameplay", "Hotkeys"];
pub const PAGES: [OptionsPage; 4] = [
    OptionsPage::Video,
    OptionsPage::Audio,
    OptionsPage::Gameplay,
    OptionsPage::Hotkeys,
];

const MARGIN: f32 = 32.0;
const TAB_Y: f32 = 62.0;
const TAB_W: f32 = 112.0;
const TAB_H: f32 = 34.0;
const TAB_GAP: f32 = 8.0;
const CONTENT_Y: f32 = 112.0;
const CONTENT_BOTTOM_GAP: f32 = 18.0;
const FOOTER_OFFSET: f32 = 54.0;
const FOOTER_H: f32 = 38.0;
const FOOTER_GAP: f32 = 12.0;
const RESET_W: f32 = 220.0;
const FOOTER_BTN_W: f32 = 140.0;
const ERROR_OFFSET: f32 = 64.0;
const PAD: f32 = 16.0;
const OPTION_ROW_H: f32 = 44.0;
const OPTION_ROW_PITCH: f32 = 56.0;
const SCALE_BTN_W: f32 = 44.0;
const SLIDER_LABEL_W: f32 = 220.0;
const SLIDER_VALUE_W: f32 = 90.0;
const SLIDER_H: f32 = 12.0;
const SLIDER_HIT_PAD: f32 = 8.0;
/// Hotkey list row height in base pixels (scaled by the UI scale).
pub const ROW_HEIGHT: f32 = 36.0;
/// Gap between hotkey list rows in base pixels.
pub const ROW_GAP: f32 = 4.0;
/// Base distance between two hotkey list row origins.
pub const ROW_PITCH: f32 = ROW_HEIGHT + ROW_GAP;

/// All clickable rectangles and drawing anchors of the Options screen for one page and
/// hotkey scroll offset, in pixels. Built by [`options_rects`]; consumed by
/// [`options_actions`] and by the drawing code in `options_draw.rs`.
#[derive(Clone, Debug)]
pub struct OptionsRects {
    pub page: OptionsPage,
    /// Tab buttons in order `[Video, Audio, Gameplay, Hotkeys]`.
    pub tabs: [Rect; 4],
    /// Video page rows: `[fullscreen, ui scale, show fps]`; zero-size on other pages.
    pub video_rows: [Rect; 3],
    pub scale_down: Rect,
    pub scale_up: Rect,
    /// Audio page rows `[master, music, sfx]`; zero-size on other pages.
    pub audio_rows: [Rect; 3],
    /// Audio sliders as `(hit rect, visible track rect)` for master, music and sfx.
    pub sliders: [(Rect, Rect); 3],
    /// Gameplay page rows: `[colour-blind palette, edge scroll]`.
    pub gameplay_rows: [Rect; 2],
    /// Visible Hotkeys rows as `(index into ACTIONS, rect clipped to the list)`.
    pub hotkeys: Vec<(usize, Rect)>,
    /// Hotkeys list viewport (only its area scrolls and accepts row clicks).
    pub list: Rect,
    /// Reset-to-defaults button; present only on the Hotkeys page.
    pub reset: Option<Rect>,
    pub save: Rect,
    pub back: Rect,
    /// Content area below the tabs and above the footer.
    pub content: Rect,
    /// Hint line `(x, baseline y, max width)`.
    pub hint: (f32, f32, f32),
    pub error_y: f32,
    /// Effective UI scale (`scaled(1.0, settings)`).
    pub scale: f32,
}

fn inside(rect: Rect, point: (f32, f32)) -> bool {
    common::point_in_rect(rect, point)
}

/// Builds the full geometry for `vp` at `settings`' UI scale, `page`, and hotkey
/// `scroll` offset (pixels). Pure; never fails.
pub fn options_rects(
    vp: (f32, f32),
    settings: &Settings,
    page: OptionsPage,
    scroll: f32,
) -> OptionsRects {
    let s = scaled(1.0, settings);
    let (width, height) = vp;
    let margin = MARGIN * s;
    let tabs = std::array::from_fn(|index| {
        (
            margin + index as f32 * (TAB_W + TAB_GAP) * s,
            TAB_Y * s,
            TAB_W * s,
            TAB_H * s,
        )
    });
    let hint_x = margin + 4.0 * (TAB_W + TAB_GAP) * s + 16.0 * s;
    let hint = (hint_x, 84.0 * s, (width - margin - hint_x).max(0.0));
    let footer_y = height - FOOTER_OFFSET * s;
    let back = (
        width - margin - FOOTER_BTN_W * s,
        footer_y,
        FOOTER_BTN_W * s,
        FOOTER_H * s,
    );
    let save = (
        back.0 - FOOTER_GAP * s - FOOTER_BTN_W * s,
        footer_y,
        FOOTER_BTN_W * s,
        FOOTER_H * s,
    );
    let reset =
        (page == OptionsPage::Hotkeys).then_some((margin, footer_y, RESET_W * s, FOOTER_H * s));
    let error_y = height - ERROR_OFFSET * s;
    let content = (
        margin,
        CONTENT_Y * s,
        (width - 2.0 * margin).max(0.0),
        (footer_y - CONTENT_BOTTOM_GAP * s - CONTENT_Y * s).max(0.0),
    );
    let row = |index: usize| -> Rect {
        (
            content.0 + PAD * s,
            content.1 + PAD * s + index as f32 * OPTION_ROW_PITCH * s,
            (content.2 - 2.0 * PAD * s).max(0.0),
            OPTION_ROW_H * s,
        )
    };
    let video_rows = [row(0), row(1), row(2)];
    let scale_row = video_rows[1];
    let btn = SCALE_BTN_W * s;
    let gap = 84.0 * s;
    let scale_up = (
        scale_row.0 + scale_row.2 - 12.0 * s - btn,
        scale_row.1,
        btn,
        scale_row.3,
    );
    let scale_down = (scale_up.0 - gap - btn, scale_row.1, btn, scale_row.3);
    let audio_rows = [row(0), row(1), row(2)];
    let sliders = std::array::from_fn(|index| {
        let r = audio_rows[index];
        let track_x = r.0 + SLIDER_LABEL_W * s;
        let track_w = (r.2 - (SLIDER_LABEL_W + SLIDER_VALUE_W) * s).max(0.0);
        let track = (
            track_x,
            r.1 + (r.3 - SLIDER_H * s) / 2.0,
            track_w,
            SLIDER_H * s,
        );
        let hit = (
            track.0 - SLIDER_HIT_PAD * s,
            r.1,
            track.2 + 2.0 * SLIDER_HIT_PAD * s,
            r.3,
        );
        (hit, track)
    });
    let gameplay_rows = [row(0), row(1)];
    let list = content;
    let mut hotkeys = Vec::new();
    if page == OptionsPage::Hotkeys && list.2 > 0.0 && list.3 > 0.0 {
        let row_h = ROW_HEIGHT * s;
        for index in 0..ACTIONS.len() {
            let r = row_rect(list, index, scroll, s);
            let top = r.1.max(list.1);
            let bottom = (r.1 + r.3).min(list.1 + list.3);
            if bottom - top >= row_h * 0.6 {
                hotkeys.push((index, (r.0, top, r.2, bottom - top)));
            }
        }
    }
    OptionsRects {
        page,
        tabs,
        video_rows,
        scale_down,
        scale_up,
        audio_rows,
        sliders,
        gameplay_rows,
        hotkeys,
        list,
        reset,
        save,
        back,
        content,
        hint,
        error_y,
        scale: s,
    }
}

/// Maps a pointer x coordinate to a volume in 0..=1000 permille along `track`.
pub fn volume_at(track: Rect, x: f32) -> u32 {
    if track.2 <= 0.0 {
        return 0;
    }
    let t = ((x - track.0) / track.2).clamp(0.0, 1.0);
    (t * 1000.0).round() as u32
}

/// Pure click resolver: returns the action for a left click at `pointer`, or `None`
/// when `pointer` hits nothing interactive. Slider hits resolve to
/// `OptionAction::SetVolume` with the value derived from the pointer x position along
/// the slider's visible track; hotkey rows only hit inside the clipped list rect.
pub fn options_actions(rects: &OptionsRects, pointer: (f32, f32)) -> Option<OptionAction> {
    if let Some(index) = rects.tabs.iter().position(|tab| inside(*tab, pointer)) {
        return Some(OptionAction::ShowPage(PAGES[index]));
    }
    match rects.page {
        OptionsPage::Video => {
            if inside(rects.video_rows[0], pointer) {
                return Some(OptionAction::ToggleFullscreen);
            }
            if inside(rects.scale_down, pointer) {
                return Some(OptionAction::UiScaleDown);
            }
            if inside(rects.scale_up, pointer) {
                return Some(OptionAction::UiScaleUp);
            }
            if inside(rects.video_rows[2], pointer) {
                return Some(OptionAction::ToggleFps);
            }
        }
        OptionsPage::Audio => {
            for (index, (hit, track)) in rects.sliders.iter().enumerate() {
                if inside(*hit, pointer) {
                    let volume = volume_at(*track, pointer.0);
                    return Some(OptionAction::SetVolume(Volume::from_index(index), volume));
                }
            }
        }
        OptionsPage::Gameplay => {
            if inside(rects.gameplay_rows[0], pointer) {
                return Some(OptionAction::ToggleColourBlind);
            }
            if inside(rects.gameplay_rows[1], pointer) {
                return Some(OptionAction::ToggleEdgeScroll);
            }
        }
        OptionsPage::Hotkeys => {
            if let Some((index, _)) = rects
                .hotkeys
                .iter()
                .find(|(_, rect)| inside(*rect, pointer))
            {
                return Some(OptionAction::Capture(*index));
            }
            if let Some(reset) = rects.reset
                && inside(reset, pointer)
            {
                return Some(OptionAction::ResetHotkeys);
            }
        }
    }
    if inside(rects.save, pointer) {
        return Some(OptionAction::Save);
    }
    if inside(rects.back, pointer) {
        return Some(OptionAction::Back);
    }
    None
}

/// Largest useful hotkey scroll offset in pixels for `list`, `rows` rows at `scale`.
pub fn max_scroll(list: Rect, rows: usize, scale: f32) -> f32 {
    let content = rows as f32 * ROW_PITCH * scale - ROW_GAP * scale;
    (content - list.3).max(0.0)
}

/// Screen rect of hotkey row `index` for `scroll` at `scale` (clipped by the caller).
pub fn row_rect(list: Rect, index: usize, scroll: f32, scale: f32) -> Rect {
    (
        list.0,
        list.1 + index as f32 * ROW_PITCH * scale - scroll,
        list.2,
        ROW_HEIGHT * scale,
    )
}

/// Row index under `point`, accounting for `scroll`, scaled row gaps and list clipping.
#[cfg(test)]
pub fn row_at(list: Rect, scroll: f32, point: (f32, f32), scale: f32) -> Option<usize> {
    if !inside(list, point) {
        return None;
    }
    let offset = point.1 - list.1 + scroll;
    if offset < 0.0 {
        return None;
    }
    let pitch = ROW_PITCH * scale;
    let index = (offset / pitch).floor() as usize;
    if index >= ACTIONS.len() || offset - index as f32 * pitch > ROW_HEIGHT * scale {
        return None;
    }
    Some(index)
}
