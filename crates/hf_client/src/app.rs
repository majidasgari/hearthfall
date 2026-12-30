//! Client application state: demo maps, camera input, selection and the fixed-step clock.

use hf_core::{EntityId, Pos, Tile};
use hf_sim::{Map, SimEvent, World};
use macroquad::prelude::*;

use crate::app_battle_glue::BattleState;
use crate::camera::Camera;
use crate::client_session::{ClientSession, SessionStep};
use crate::placement::Placement;
use crate::render::entities::{EntityView, Positions};
use crate::selection::Selection;
use crate::settings::Settings;
use crate::setup::{
    FIRST_MOVE, PATHING_TARGET, SECOND_MOVE, build_setup, demo_camera, economy_setup, match_setup,
    pathing_setup, tech_setup,
};
use crate::timing::FixedClock;
use crate::ui::alerts::Alerts;
use crate::ui::queue_panel::QueuePanel;

pub use crate::demo_map::Demo;
use crate::demo_map::demo_map as build_demo_map;

/// Iso units per second for WASD and arrow-key panning (before the zoom division).
pub(crate) const PAN_SPEED: f32 = 600.0;
/// Iso units per second for edge scrolling (before the zoom division).
pub(crate) const EDGE_SCROLL_SPEED: f32 = 400.0;
/// Mouse travel in pixels that turns a left click into a box-selection drag.
pub(crate) const DRAG_THRESHOLD: f32 = 4.0;

/// World seed used by each demo setup. Keep in sync with the `World::new`
/// calls in setup.rs, fog_demo.rs and the app_* demo modules; `Demo::Maps`
/// uses its generated map seed and demos without a session keep seed 0.
fn demo_seed(demo: Demo, map_seed: u64) -> u64 {
    match demo {
        Demo::Match | Demo::Pathing => 7,
        Demo::Economy => 11,
        Demo::Build => 13,
        Demo::Tech => 17,
        Demo::Battle => 29,
        Demo::Fog => 0,
        Demo::Siege | Demo::Qol => 31,
        Demo::Naval => 41,
        Demo::Support => 51,
        Demo::Factions => 61,
        Demo::Maps => map_seed,
        _ => 0,
    }
}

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
    /// Own complete buildings selected for shift-click multi-building training.
    pub selected_buildings: Vec<EntityId>,
    pub positions: Positions,
    pub view: EntityView,
    /// Previous mouse position while the middle button drags the camera.
    pub(crate) drag_prev: Option<(f32, f32)>,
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
    /// Rebinnable keyboard shortcuts (M19).
    pub hotkeys: crate::hotkeys::Hotkeys,
    /// Snapshot of the client settings for HUD scale, palette, edge scroll and FPS.
    pub settings: Settings,
    /// Global production queue overlay toggle (M19 QoL).
    pub queue_panel: QueuePanel,
    /// Paused by the pause hotkey.
    pub paused: bool,
    /// Round-robin cursor for idle unit cycling.
    pub idle_cursor: usize,
    /// The QoL demo's hall used by the scripted training queue.
    pub(crate) qol_hall: Option<EntityId>,
    /// Replay browser/viewer when opened from the menu or `--demo replay`.
    pub replay_ui: Option<crate::screens::replays::ReplayBrowserState>,
    /// Match metadata used to write a replay at the end of the match.
    pub replay_meta: crate::app_persist::ReplayMeta,
    /// Periodic checksums recorded for the replay being written.
    pub replay_checksums: Vec<(u32, u64)>,
    /// Whether the end-of-match replay was already written.
    pub replay_saved: bool,
    /// Status line under the pause buttons (last save result).
    pub pause_message: Option<String>,
    /// Recent scenario trigger messages shown over the HUD (phase 22).
    pub messages: Vec<String>,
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
        let mut qol_hall = None;
        let mut selection = Selection::default();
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
            Demo::Qol => {
                let setup = crate::app_qol::qol_setup();
                qol_hall = setup.hall;
                if let Some(id) = setup.ranged {
                    selection.add(&[id]);
                }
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
        let selected_buildings = selected_building.into_iter().collect();
        let (settings, _) = Settings::load();
        let hotkeys = settings.hotkeys.clone();
        let mut queue_panel = QueuePanel::new();
        queue_panel.open = demo == Demo::Qol;
        let seed = demo_seed(demo, map_seed);
        let replay_meta = session
            .as_ref()
            .map(|s| crate::app_persist::ReplayMeta::from_world(s.world(), seed))
            .unwrap_or_else(|| crate::app_persist::ReplayMeta::from_world(&World::new(seed), seed));
        let mut app = Self {
            demo,
            clock: FixedClock::new(),
            map,
            camera,
            hover: None,
            selected: None,
            session,
            selection,
            selected_building,
            selected_buildings,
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
            hotkeys,
            settings,
            queue_panel,
            paused: false,
            idle_cursor: 0,
            qol_hall,
            replay_ui: None,
            replay_meta,
            replay_checksums: Vec::new(),
            replay_saved: false,
            pause_message: None,
            messages: Vec::new(),
        };
        if demo == Demo::Replay {
            app.replay_ui = Some(crate::screens::replays::ReplayBrowserState::new(
                std::path::Path::new("replays"),
            ));
        }
        app
    }

    /// Active player colour palette derived from the settings.
    pub fn palette(&self) -> crate::render::entities::PlayerColour {
        if self.settings.colour_blind_palette {
            crate::render::entities::PlayerColour::ColourBlind
        } else {
            crate::render::entities::PlayerColour::Normal
        }
    }

    /// Builds one of the deterministic demo maps.
    pub fn demo_map(demo: Demo) -> Map {
        build_demo_map(demo)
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
            self.submit_pathing_move(self.settler_ids.clone(), PATHING_TARGET);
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
        self.script_qol(turn, tick_in_turn);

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
        self.record_persistence_tick(events);
    }
}

#[cfg(test)]
#[path = "app_input_tests.rs"]
mod input_tests;
