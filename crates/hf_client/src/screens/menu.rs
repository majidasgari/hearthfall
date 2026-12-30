//! Main menu: skirmish/multiplayer entry points, player name and join-address fields,
//! and the LAN host list. Layout, hit testing and text filters are pure functions so
//! they can be covered by headless tests; only [`draw_and_input`] touches macroquad.

use std::sync::atomic::{AtomicU8, Ordering};

use macroquad::prelude::{
    KeyCode, MouseButton, get_char_pressed, is_key_pressed, is_mouse_button_pressed, measure_text,
    mouse_position,
};

use super::common::{
    ACCENT, BACKGROUND, BORDER, BORDER_HOVER, ButtonKind, ERROR, LABEL_FONT, MUTED, PANEL,
    PANEL_HOVER, Rect, TEXT, TITLE_SHADOW, append_ascii, clip_ellipsis, draw_button, draw_field,
    draw_label, draw_text_centered, fill_rect, hovered, point_in_rect, pop_char, stroke_rect,
};

/// Longest player name accepted by the name field (characters).
pub const NAME_MAX_CHARS: usize = 20;
/// Longest join address accepted by the address field (characters).
pub const ADDRESS_MAX_CHARS: usize = 64;

const TITLE_SIZE: u16 = 64;

/// What a click on the menu means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuHit {
    None,
    NameField,
    AddressField,
    Play,
    Host,
    Join,
    RefreshLan,
    Lan(usize),
    Options,
    Load,
    Replays,
    Quit,
}

/// One action the menu returns to the app state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    PlaySkirmish,
    Host,
    Join(String),
    RefreshLan,
    Options,
    Load,
    Replays,
    Quit,
}

/// Mutable menu state owned by the frontend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuState {
    /// Editable player name.
    pub name: String,
    /// Editable address used by the Join button.
    pub join_address: String,
    /// LAN hosts as `(display label, "ip:port")`, filled by the frontend.
    pub lan: Vec<(String, String)>,
    /// Optional error line shown above the bottom buttons.
    pub error: Option<String>,
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            name: String::from("Player"),
            join_address: String::from("127.0.0.1:47800"),
            lan: Vec::new(),
            error: None,
        }
    }
}

/// Focus of the two text fields. The pinned `MenuState` API has no focus field, so the
/// focus lives in this small module-level cell. Every click outside a field clears it,
/// and every button that leaves the menu is such a click, so focus never leaks across
/// screen transitions.
static FOCUS: AtomicU8 = AtomicU8::new(Focus::None as u8);

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    None = 0,
    Name = 1,
    Address = 2,
}

fn focus() -> Focus {
    match FOCUS.load(Ordering::Relaxed) {
        1 => Focus::Name,
        2 => Focus::Address,
        _ => Focus::None,
    }
}

fn set_focus(value: Focus) {
    FOCUS.store(value as u8, Ordering::Relaxed);
}

/// Screen rectangles of every menu control, derived from the viewport and the LAN row count.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuLayout {
    /// Main "Play (Skirmish)" button.
    pub play: Rect,
    /// Player name text field.
    pub name: Rect,
    /// "Host" button.
    pub host: Rect,
    /// "Refresh LAN" button.
    pub refresh_lan: Rect,
    /// Join address text field.
    pub address: Rect,
    /// "Join" button.
    pub join: Rect,
    /// Region reserved for LAN host rows.
    pub lan_area: Rect,
    /// Clickable LAN host rows currently shown.
    pub lan_rows: Vec<Rect>,
    /// Number of LAN entries that did not fit below the LAN rows.
    pub lan_hidden: usize,
    /// "Options" placeholder button.
    pub options: Rect,
    /// "Load" save browser button.
    pub load: Rect,
    /// "Replays" browser button.
    pub replays: Rect,
    /// "Quit" button.
    pub quit: Rect,
    /// Top of the error line.
    pub error_y: f32,
}

/// Lays the menu out for viewport `vp`; only the first rows that fit are shown.
pub fn menu_layout(vp: (f32, f32), lan_count: usize) -> MenuLayout {
    let margin = 48.0;
    let width = (vp.0 - 2.0 * margin).clamp(480.0, 1040.0);
    let left = (vp.0 - width) / 2.0;
    let gap = 40.0;
    let col = (width - gap) / 2.0;
    let right = left + col + gap;
    let half = (col - 12.0) / 2.0;
    let play = ((vp.0 - 320.0) / 2.0, 124.0, 320.0, 52.0);
    let name = (left, 246.0, col, 36.0);
    let host = (left, 298.0, half, 46.0);
    let refresh_lan = (left + half + 12.0, 298.0, half, 46.0);
    let address = (right, 246.0, col, 36.0);
    let join = (right, 298.0, 140.0, 46.0);
    let lan_top = 386.0;
    let buttons_y = vp.1 - 84.0;
    let error_y = buttons_y - 30.0;
    let lan_bottom = error_y - 10.0;
    let stride = 36.0;
    let capacity = if lan_bottom > lan_top {
        ((lan_bottom - lan_top) / stride).floor().max(0.0) as usize
    } else {
        0
    };
    let shown = capacity.min(lan_count);
    let lan_rows = (0..shown)
        .map(|row| (left, lan_top + row as f32 * stride, col, 32.0))
        .collect();
    let options = (left, buttons_y, 160.0, 44.0);
    let quit = (left + width - 160.0, buttons_y, 160.0, 44.0);
    let mid_left = options.0 + options.2 + 12.0;
    let mid_w = (quit.0 - 12.0 - mid_left - 12.0) / 2.0;
    let load = (mid_left, buttons_y, mid_w.max(40.0), 44.0);
    let replays = (
        mid_left + mid_w.max(40.0) + 12.0,
        buttons_y,
        mid_w.max(40.0),
        44.0,
    );
    MenuLayout {
        play,
        name,
        host,
        refresh_lan,
        address,
        join,
        lan_area: (left, lan_top, col, (lan_bottom - lan_top).max(0.0)),
        lan_rows,
        lan_hidden: lan_count - shown,
        options,
        load,
        replays,
        quit,
        error_y,
    }
}

/// Maps a click point to the menu control under it.
pub fn hit_test(layout: &MenuLayout, point: (f32, f32)) -> MenuHit {
    if point_in_rect(layout.name, point) {
        return MenuHit::NameField;
    }
    if point_in_rect(layout.address, point) {
        return MenuHit::AddressField;
    }
    for (index, row) in layout.lan_rows.iter().enumerate() {
        if point_in_rect(*row, point) {
            return MenuHit::Lan(index);
        }
    }
    if point_in_rect(layout.play, point) {
        return MenuHit::Play;
    }
    if point_in_rect(layout.host, point) {
        return MenuHit::Host;
    }
    if point_in_rect(layout.join, point) {
        return MenuHit::Join;
    }
    if point_in_rect(layout.refresh_lan, point) {
        return MenuHit::RefreshLan;
    }
    if point_in_rect(layout.options, point) {
        return MenuHit::Options;
    }
    if point_in_rect(layout.load, point) {
        return MenuHit::Load;
    }
    if point_in_rect(layout.replays, point) {
        return MenuHit::Replays;
    }
    if point_in_rect(layout.quit, point) {
        return MenuHit::Quit;
    }
    MenuHit::None
}

/// Printable ASCII characters accepted in the player name field.
pub fn name_char_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.')
}

/// Printable ASCII characters accepted in the join address field.
pub fn address_char_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_' | '[' | ']')
}

/// Draws the menu and handles input, returning the action the frontend should perform.
pub fn draw_and_input(state: &mut MenuState, vp: (f32, f32)) -> MenuAction {
    let layout = menu_layout(vp, state.lan.len());
    let mouse = mouse_position();
    let mut action = MenuAction::None;
    if is_mouse_button_pressed(MouseButton::Left) {
        match hit_test(&layout, mouse) {
            MenuHit::NameField => set_focus(Focus::Name),
            MenuHit::AddressField => set_focus(Focus::Address),
            hit => {
                set_focus(Focus::None);
                action = match hit {
                    MenuHit::Play => MenuAction::PlaySkirmish,
                    MenuHit::Host => MenuAction::Host,
                    MenuHit::Join => MenuAction::Join(state.join_address.trim().to_owned()),
                    MenuHit::RefreshLan => MenuAction::RefreshLan,
                    MenuHit::Options => MenuAction::Options,
                    MenuHit::Load => MenuAction::Load,
                    MenuHit::Replays => MenuAction::Replays,
                    MenuHit::Quit => MenuAction::Quit,
                    MenuHit::Lan(index) => match state.lan.get(index) {
                        Some((_, address)) => MenuAction::Join(address.trim().to_owned()),
                        None => MenuAction::None,
                    },
                    _ => MenuAction::None,
                };
            }
        }
    }
    // Typed characters are only consumed while a field is focused; otherwise they stay
    // in macroquad's queue for whatever screen or game state comes next.
    match focus() {
        Focus::Name => {
            while let Some(c) = get_char_pressed() {
                append_ascii(&mut state.name, c, name_char_allowed, NAME_MAX_CHARS);
            }
            if is_key_pressed(KeyCode::Backspace) {
                pop_char(&mut state.name);
            }
        }
        Focus::Address => {
            while let Some(c) = get_char_pressed() {
                append_ascii(
                    &mut state.join_address,
                    c,
                    address_char_allowed,
                    ADDRESS_MAX_CHARS,
                );
            }
            if is_key_pressed(KeyCode::Backspace) {
                pop_char(&mut state.join_address);
            }
        }
        Focus::None => {}
    }
    draw_menu(vp, &layout, state, mouse);
    action
}

fn draw_menu(vp: (f32, f32), layout: &MenuLayout, state: &MenuState, mouse: (f32, f32)) {
    fill_rect((0.0, 0.0, vp.0, vp.1), BACKGROUND);
    let center_x = vp.0 / 2.0;
    let title_y = layout.play.1 - 44.0;
    draw_text_centered(
        "HEARTHFALL",
        center_x + 2.0,
        title_y + 3.0,
        TITLE_SIZE,
        TITLE_SHADOW,
    );
    draw_text_centered("HEARTHFALL", center_x, title_y, TITLE_SIZE, ACCENT);
    draw_button(layout.play, "Play (Skirmish)", mouse, ButtonKind::Primary);
    let section_y = layout.play.1 + layout.play.3 + 8.0;
    draw_label("MULTIPLAYER", layout.name.0, section_y, ACCENT);
    let active = focus();
    draw_field(
        layout.name,
        Some("Player name"),
        &state.name,
        "Player",
        active == Focus::Name,
    );
    draw_field(
        layout.address,
        Some("Host address"),
        &state.join_address,
        "127.0.0.1:47800",
        active == Focus::Address,
    );
    draw_button(layout.host, "Host", mouse, ButtonKind::Normal);
    draw_button(layout.join, "Join", mouse, ButtonKind::Normal);
    draw_button(layout.refresh_lan, "Refresh LAN", mouse, ButtonKind::Normal);
    let list_y = layout.host.1 + layout.host.3 + 12.0;
    draw_label("LAN hosts", layout.name.0, list_y, MUTED);
    let hint = clip_ellipsis(
        "Hosts share an ip:port address.",
        layout.address.2,
        LABEL_FONT,
    );
    draw_label(&hint, layout.address.0, list_y, MUTED);
    draw_lan_list(layout, state, mouse);
    if let Some(error) = &state.error {
        let width = layout.quit.0 + layout.quit.2 - layout.name.0;
        let shown = clip_ellipsis(error, width, LABEL_FONT);
        draw_label(&shown, layout.name.0, layout.error_y, ERROR);
    }
    draw_button(layout.options, "Options", mouse, ButtonKind::Normal);
    draw_button(layout.load, "Load", mouse, ButtonKind::Normal);
    draw_button(layout.replays, "Replays", mouse, ButtonKind::Normal);
    draw_button(layout.quit, "Quit", mouse, ButtonKind::Normal);
}

fn draw_lan_list(layout: &MenuLayout, state: &MenuState, mouse: (f32, f32)) {
    if state.lan.is_empty() {
        draw_label(
            "No LAN hosts yet - press Refresh LAN.",
            layout.lan_area.0,
            layout.lan_area.1 + 4.0,
            MUTED,
        );
        return;
    }
    for (index, row) in layout.lan_rows.iter().enumerate() {
        let Some((label, address)) = state.lan.get(index) else {
            break;
        };
        draw_lan_row(*row, label, address, hovered(*row, mouse));
    }
    if layout.lan_hidden > 0 {
        let y = layout
            .lan_rows
            .last()
            .map_or(layout.lan_area.1, |row| row.1 + row.3)
            + 4.0;
        let more = format!("+{} more", layout.lan_hidden);
        draw_label(&more, layout.lan_area.0, y, MUTED);
    }
}

fn draw_lan_row(rect: Rect, label: &str, address: &str, hover: bool) {
    fill_rect(rect, if hover { PANEL_HOVER } else { PANEL });
    stroke_rect(rect, 1.0, if hover { BORDER_HOVER } else { BORDER });
    let label = clip_ellipsis(label, rect.2 * 0.55, LABEL_FONT);
    draw_label(&label, rect.0 + 10.0, rect.1 + 7.0, TEXT);
    let address = clip_ellipsis(address, rect.2 * 0.42, LABEL_FONT);
    let width = measure_text(&address, None, LABEL_FONT, 1.0).width;
    draw_label(
        &address,
        rect.0 + rect.2 - width - 10.0,
        rect.1 + 7.0,
        MUTED,
    );
}
