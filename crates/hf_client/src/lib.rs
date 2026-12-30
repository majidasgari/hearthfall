//! Hearthfall client: isometric map view, camera, timing and HUD.
//!
//! Floats are allowed in this crate only (SPEC section 4.1).

pub mod app;
pub mod app_battle;
mod app_battle_glue;
mod app_build;
pub mod app_faction;
mod app_fog;
mod app_input;
mod app_maps;
mod app_naval;
mod app_net;
mod app_orders;
mod app_persist;
mod app_postgame;
pub mod app_qol;
pub mod app_scenario;
mod app_select;
mod app_siege;
mod app_summary;
mod app_support;
mod app_tech;
pub mod assets;
pub mod audio;
pub mod battle_map;
pub mod camera;
pub mod cli;
pub mod client_session;
pub mod demo_map;
pub mod drag_build;
pub mod fog_demo;
pub mod frontend;
pub mod hotkeys;
pub mod iso;
pub mod net_play;
pub mod net_smoke;
pub mod net_ui;
pub mod pings;
pub mod placement;
pub mod render;
pub mod scenario_flow;
pub mod screens;
pub mod selection;
pub mod setup;
pub mod sheet;
pub mod timing;
pub mod ui;
