//! Hearthfall client: isometric map view, camera, timing and HUD.
//!
//! Floats are allowed in this crate only (SPEC section 4.1).

pub mod app;
pub mod app_battle;
mod app_battle_glue;
mod app_build;
mod app_fog;
mod app_select;
mod app_summary;
mod app_tech;
pub mod assets;
pub mod audio;
pub mod battle_map;
pub mod camera;
pub mod demo_map;
pub mod fog_demo;
pub mod iso;
pub mod pings;
pub mod placement;
pub mod render;
pub mod selection;
pub mod setup;
pub mod sheet;
pub mod timing;
pub mod ui;
