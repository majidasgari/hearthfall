//! Client application state: demo maps, camera input, selection and the fixed-step clock.

use hf_core::{EntityId, Pos, Tile};
use hf_sim::{Map, SimEvent};
use macroquad::prelude::*;

use crate::app_battle_glue::BattleState;
use crate::app_input::edge_axes;
use crate::camera::Camera;
use crate::client_session::{ClientSession, SessionStep};
use crate::iso::pos_to_iso;
use crate::placement::Placement;
use crate::render::entities::{EntityView, Positions};
use crate::selection::Selection;
use crate::setup::{
    FIRST_MOVE, PATHING_TARGET, SECOND_MOVE, build_setup, demo_camera, economy_setup, match_setup,
    pathing_setup, tech_setup,
};
use crate::timing::FixedClock;
use crate::ui::alerts::Alerts;

pub use crate::demo_map::Demo;
use crate::demo_map::demo_map as build_demo_map;

/// Iso units per second for WASD and arrow-key panning (before the zoom division).
const PAN_SPEED: f32 = 600.0;
/// Iso units per second for edge scrolling (before the zoom division).
const EDGE_SCROLL_SPEED: f32 = 400.0;
/// Mouse travel in pixels that turns a left click into a box-selection drag.
pub(crate) const DRAG_THRESHOLD: f32 = 4.0;

/// Everything the client shows for one local session.
pub struct App {
    /// Which `--demo` this app runs.
    pub demo: Demo,
    pub clock: FixedClock,
    pub map: Map,
    pub camera: Camera,
    pub hover: Option<Tile>,
    pub selected: Option<Tile>,
    /// Active turn-bundle session (local demo or network lockstep match).
    pub session: Option<ClientSession>,
    pub selection: Selection,
    /// The own complete building selected by a map click, if any.
    pub selected_building: Option<EntityId>,
    pub positions: Positions,
    pub view: EntityView,
    /// Previous mouse position while the middle button drags the camera.
    drag_prev: Option<(f32, f32)>,
    /// Where the current left-button drag started.
    pub(crate) select_drag: Option<(f32, f32)>,
    pub(crate) scripted_first: bool,
    scripted_second: bool,
    pub(crate) settler_ids: Vec<EntityId>,
    pub(crate) settler_spawns: Vec<Pos>,
    /// Scripted `(units, target)` gather orders of the economy demo.
    pub(crate) economy_orders: Vec<(Vec<EntityId>, EntityId)>,
    /// Building placement mode (ghost preview), task 7.1.
    pub placement: Placement,
    /// The build demo's hall, used by the scripted training command.
    pub(crate) build_hall: Option<EntityId>,
    /// How many scripted build-demo commands have been submitted.
    pub(crate) build_stage: u8,
    /// The tech demo's hall, used by the scripted research commands.
    pub(crate) tech_hall: Option<EntityId>,
    /// How many scripted tech-demo research commands have been submitted.
    pub(crate) tech_stage: u8,
    /// Recent attack alerts for the minimap flash and the Space jump.
    pub alerts: Alerts,
    /// State and totals of the `--demo battle` run.
    pub battle: BattleState,
    /// Map pings (P key) and enemy buildings remembered from explored fog.
    pub pings: crate::pings::Pings,
    pub last_seen: crate::render::last_seen::LastSeen,
    /// Names of the players in the current network match, indexed by slot.
    pub net_names: Vec<String>,
    /// Chat lines received during the current network match.
    pub net_chat: Vec<String>,
    /// Turn announced by the server's last `Desync`, once one was recorded.
    pub desync: Option<u32>,
    /// State of the `--demo support` script.
    pub support: crate::app_support::SupportState,
    /// State of the `--demo factions` scenario.
    pub faction: crate::app_faction::FactionState,
    /// Summary line of the `--demo maps` run.
    pub map_summary: Option<String>,
    /// Score samples recorded every 10 seconds while a match runs.
    pub timeline: Vec<(u32, [u32; 8])>,
    /// Post-game screen data once the match has ended.
    pub postgame: Option<crate::screens::postgame::PostGameData>,
}

impl App {
    /// Creates the app for a demo map, with the camera framing the action.
    pub fn new(demo: Demo) -> Self {
        Self::new_with_options(demo, "great_lake", 4, 1, 168)
    }

    /// Creates the app for a demo map, with explicit generated-map options.
    pub fn new_with_options(
        demo: Demo,
        map_name: &str,
        map_players: u8,
        map_seed: u64,
        map_size: u16,
    ) -> Self {
        let mut map = build_demo_map(demo);
        let mut map_summary = None;
        let mut map_session = None;
        if demo == Demo::Maps
            && let Some(setup) =
                crate::app_maps::maps_setup(map_name, map_players, map_seed, map_size)
        {
            map = setup.map;
            map_session = Some(setup.session);
            map_summary = Some(setup.summary);
        }
        let mut economy_orders = Vec::new();
        let mut build_hall = None;
        let mut tech_hall = None;
        let mut battle_army = Vec::new();
        let mut support = crate::app_support::SupportState::default();
        let mut faction = crate::app_faction::FactionState::default();
        let postgame = (demo == Demo::Postgame).then(crate::app_postgame::demo_data);
        let (session, settler_ids, settler_spawns) = match demo {
            Demo::Match => match_setup(),
            Demo::Pathing => pathing_setup(),
            Demo::Economy => {
                let setup = economy_setup();
                economy_orders = setup.gather_orders;
                (Some(setup.session), setup.settler_ids, setup.settler_spawns)
            }
            Demo::Build => {
                let setup = build_setup();
                build_hall = setup.hall;
                (Some(setup.session), setup.settler_ids, setup.settler_spawns)
            }
            Demo::Tech => {
                let setup = tech_setup();
                tech_hall = setup.hall;
                (Some(setup.session), setup.settler_ids, setup.settler_spawns)
            }
            Demo::Battle => {
                let setup = crate::app_battle::battle_setup();
                battle_army = setup.army;
                (Some(setup.session), Vec::new(), Vec::new())
            }
            Demo::Fog => crate::app_fog::fog_setup_parts(),
            Demo::Siege => {
                let setup = crate::app_siege::siege_setup();
                (Some(setup.session), Vec::new(), Vec::new())
            }
            Demo::Naval => {
                let setup = crate::app_naval::naval_setup();
                (Some(setup.session), Vec::new(), Vec::new())
            }
            Demo::Support => {
                let setup = crate::app_support::support_setup();
                support = setup.state;
                (Some(setup.session), Vec::new(), Vec::new())
            }
            Demo::Factions => {
                let setup = crate::app_faction::faction_setup();
                faction = setup.state;
                (Some(setup.session), Vec::new(), Vec::new())
            }
            _ => (None, Vec::new(), Vec::new()),
        };
        let session = if map_session.is_some() {
            map_session
        } else {
            session.map(ClientSession::from)
        };
        let mut camera = demo_camera(demo, &map);
        if demo == Demo::Maps {
            camera = crate::app_maps::maps_camera(&map);
        }
        camera.clamp_to_map(&map, (0.0, 0.0));
        let selected_building = if demo == Demo::Tech { tech_hall } else { None };
        Self {
            demo,
            clock: FixedClock::new(),
            map,
            camera,
            hover: None,
            selected: None,
            session,
            selection: Selection::default(),
            selected_building,
            positions: Positions::default(),
            view: EntityView { anim_ms: 0 },
            drag_prev: None,
            select_drag: None,
            scripted_first: false,
            scripted_second: false,
            settler_ids,
            settler_spawns,
            economy_orders,
            placement: Placement::default(),
            build_hall,
            build_stage: 0,
            tech_hall,
            tech_stage: 0,
            alerts: Alerts::new(),
            battle: BattleState {
                army: battle_army,
                ..BattleState::default()
            },
            pings: Default::default(),
            last_seen: Default::default(),
            net_names: Vec::new(),
            net_chat: Vec::new(),
            desync: None,
            support,
            faction,
            map_summary,
            timeline: Vec::new(),
            postgame,
        }
    }

    /// Builds one of the deterministic demo maps.
    pub fn demo_map(demo: Demo) -> Map {
        build_demo_map(demo)
    }

    /// Handles keyboard, edge, middle-drag, wheel, selection and order input.
    pub fn handle_input(&mut self, vp: (f32, f32)) {
        let dt = get_frame_time();
        let zoom = self.camera.zoom;
        let mouse = mouse_position();

        if is_key_pressed(KeyCode::Space)
            && let Some(pos) = self.alerts.last_position()
        {
            let (x, y) = pos_to_iso(pos.x, pos.y);
            self.camera.x = x;
            self.camera.y = y;
        }
        if is_key_pressed(KeyCode::H) {
            self.focus_home(vp);
        }
        if self.handle_minimap_click(mouse, vp) {
            return;
        }

        if self.placement.def.is_some() {
            self.handle_placement_input(mouse, vp);
            return;
        }

        let mut axis_x = 0.0;
        let mut axis_y = 0.0;
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            axis_x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            axis_x += 1.0;
        }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            axis_y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            axis_y += 1.0;
        }
        if axis_x != 0.0 || axis_y != 0.0 {
            let step = PAN_SPEED * dt / zoom;
            self.camera.pan_iso(axis_x * step, axis_y * step);
            self.camera.clamp_to_map(&self.map, vp);
        }

        let (edge_x, edge_y) = edge_axes(mouse, vp);
        if edge_x != 0.0 || edge_y != 0.0 {
            let step = EDGE_SCROLL_SPEED * dt / zoom;
            self.camera.pan_iso(edge_x * step, edge_y * step);
            self.camera.clamp_to_map(&self.map, vp);
        }

        if is_mouse_button_down(MouseButton::Middle) {
            if let Some(prev) = self.drag_prev {
                let dx = mouse.0 - prev.0;
                let dy = mouse.1 - prev.1;
                self.camera.pan_iso(-dx / zoom, -dy / zoom);
                self.camera.clamp_to_map(&self.map, vp);
            }
            self.drag_prev = Some(mouse);
        } else {
            self.drag_prev = None;
        }

        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            self.camera.zoom_at(mouse, vp, 1.0 + 0.1 * wheel_y);
            self.camera.clamp_to_map(&self.map, vp);
        }

        let tile = self.camera.tile_under(mouse, vp);
        self.hover = self.map.in_bounds(tile).then_some(tile);
        self.place_ping();

        // A click on the command grid is handled by the panel, not by selection.
        let over_panel = self.panel_pointer_blocked(mouse, vp);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if !over_panel {
            if is_mouse_button_pressed(MouseButton::Left) {
                self.select_drag = Some(mouse);
            }
            if is_mouse_button_released(MouseButton::Left)
                && let Some(start) = self.select_drag.take()
            {
                let dx = mouse.0 - start.0;
                let dy = mouse.1 - start.1;
                if dx * dx + dy * dy >= DRAG_THRESHOLD * DRAG_THRESHOLD {
                    let rect = (
                        start.0.min(mouse.0),
                        start.1.min(mouse.1),
                        start.0.max(mouse.0),
                        start.1.max(mouse.1),
                    );
                    self.box_select(rect, vp, shift);
                } else {
                    self.click_select(mouse, tile, vp, shift);
                }
            }
            if is_mouse_button_pressed(MouseButton::Right) {
                self.order_move(mouse, vp);
            }
        }
    }

    /// Runs one simulation tick, including the scripted match/pathing demo triggers.
    pub fn sim_tick(&mut self, events: &mut Vec<SimEvent>) {
        self.pump_net();
        let Some((turn, tick_in_turn)) = self
            .session
            .as_ref()
            .map(|session| (session.turn(), session.tick_in_turn()))
        else {
            return;
        };

        // First tick of turn 0: box-select the six settlers and order the first move.
        if self.demo == Demo::Match && !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.selection.add(&self.settler_ids);
            self.submit_settlers(FIRST_MOVE);
        }
        // First tick of turn 3: order the same six settlers to the second destination.
        if self.demo == Demo::Match && !self.scripted_second && turn == 3 && tick_in_turn == 0 {
            self.scripted_second = true;
            self.submit_settlers(SECOND_MOVE);
        }
        // First tick of turn 0 for pathing: select all 100 settlers and order one Move.
        if self.demo == Demo::Pathing && !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.selection.add(&self.settler_ids);
            self.submit_move(self.settler_ids.clone(), PATHING_TARGET);
        }
        // First tick of turn 0 for economy: script the five gather groups.
        if self.demo == Demo::Economy && !self.scripted_first && turn == 0 && tick_in_turn == 0 {
            self.scripted_first = true;
            self.submit_economy_orders();
        }
        self.script_fog(turn, tick_in_turn);
        // Build demo: scripted Build, Train and Build commands at turns 0, 60 and 200.
        self.script_build(turn, tick_in_turn);
        self.script_tech(turn, tick_in_turn);
        self.script_battle(turn, tick_in_turn);
        self.script_siege(turn, tick_in_turn);
        self.script_naval(turn, tick_in_turn);
        self.script_support(turn, tick_in_turn);

        let Some(session) = self.session.as_mut() else {
            return;
        };
        let start_events = events.len();
        self.positions.snapshot(session.world());
        self.alerts.begin_tick(session.world());
        let outcome = session.step_tick(events);
        if outcome != SessionStep::Ran {
            self.note_session_step(outcome);
            return;
        }
        self.selection.retain_alive(session.world());
        self.last_seen
            .update(session.world(), session.local_player());
        self.retain_selected_building();
        self.record_events(&events[start_events..]);
        self.record_postgame_tick();
    }
}

#[cfg(test)]
#[path = "app_input_tests.rs"]
mod input_tests;
