//! Client glue for starting a real single-player skirmish from the setup screen.

use crate::app::{App, Demo};
use crate::client_session::ClientSession;
use hf_ai::AiDifficulty;
use hf_core::{PlayerId, Tile};
use hf_net::session::LocalSession;
use hf_sim::match_state::{GameMode, MatchSettings, VictoryCondition};

/// Parses a lobby mode key into a game mode; unknown keys fall back to Skirmish.
pub fn mode_from_key(key: &str) -> GameMode {
    match key.trim().to_ascii_lowercase().as_str() {
        "abundance" => GameMode::Abundance,
        "head_start" | "headstart" => GameMode::HeadStart,
        "nomad" => GameMode::Nomad,
        "crown" => GameMode::Crown,
        _ => GameMode::Skirmish,
    }
}

/// Victory condition that comes with `mode`.
pub fn victory_for_mode(mode: GameMode) -> VictoryCondition {
    if mode == GameMode::Crown {
        VictoryCondition::Crown
    } else {
        VictoryCondition::Conquest
    }
}

impl App {
    /// Builds a local skirmish game view from the setup state and a map seed.
    pub fn from_skirmish(setup: &crate::screens::setup::SetupState, seed: u64) -> Option<Self> {
        let players = setup.opponents.saturating_add(1).clamp(1, 8);
        let map_name = if hf_mapgen::MAP_NAMES.contains(&setup.settings.map.as_str()) {
            setup.settings.map.as_str()
        } else {
            "open_plains"
        };
        let map_size = if hf_mapgen::SIZES.contains(&setup.settings.map_size) {
            setup.settings.map_size
        } else {
            144
        };
        let map = hf_mapgen::generate(map_name, map_size, players, seed, &[])?;
        let ids: Vec<PlayerId> = (0..players).map(PlayerId).collect();
        let mut world = hf_mapgen::spawn_world(&map, seed, &ids);
        // `World::new` activates all eight slots; keep only the playing ones.
        for (index, player) in world.players.iter_mut().enumerate() {
            player.active = index < usize::from(players);
        }
        let mode = mode_from_key(&setup.settings.mode);
        let settings = MatchSettings {
            speed_permille: setup.settings.speed_permille,
            population: setup.settings.population,
            map: map_name.to_owned(),
            map_size,
            start_era: setup.settings.start_era,
            end_era: setup.settings.end_era,
            mode,
            victory: victory_for_mode(mode),
            reveal_map: setup.settings.reveal_map,
            lock_teams: setup.settings.lock_teams,
            treaty_minutes: setup.settings.treaty_minutes,
            cheats: setup.settings.cheats,
            time_limit_minutes: 0,
            score_target: 0,
            teams: Vec::new(),
        };
        hf_sim::systems::setup::apply_settings(&mut world, &settings, &[]);
        hf_sim::systems::setup::apply_mode(&mut world, settings.mode);
        let _ = world.set_faction(PlayerId(0), &setup.faction);
        let keys: Vec<String> = world.data.factions().map(|f| f.key.clone()).collect();
        if !keys.is_empty() {
            for slot in 1..players {
                let faction = &keys[(usize::from(slot) - 1) % keys.len()];
                let _ = world.set_faction(PlayerId(slot), faction);
            }
        }
        let difficulty =
            AiDifficulty::from_key(setup.ai_difficulty.trim()).unwrap_or(AiDifficulty::Easy);
        let ais: Vec<(PlayerId, AiDifficulty)> = (1..players)
            .map(|slot| (PlayerId(slot), difficulty))
            .collect();
        let game = hf_ai::Game::from_world(world).with_ais(ais);
        let map = game.world.map.clone();
        let session = LocalSession::new(game, PlayerId(0));
        let camera = skirmish_camera(&map, session.world());
        let mut app = App::new(Demo::Terrain);
        app.map = map;
        app.camera = camera;
        app.session = Some(ClientSession::from(session));
        app.replay_meta =
            crate::app_persist::ReplayMeta::from_world(app.session.as_ref()?.world(), seed);
        app.selection = Default::default();
        app.selected = None;
        app.hover = None;
        app.selected_building = None;
        app.selected_buildings = Vec::new();
        app.positions = Default::default();
        app.pings = Default::default();
        app.last_seen = Default::default();
        app.clock = crate::timing::FixedClock::new();
        app.clock.speed_permille = setup.settings.speed_permille.clamp(250, 4000);
        let mut names = vec![String::new(); 8];
        names[0] = "Player".to_owned();
        for slot in 1..players {
            names[usize::from(slot)] = format!("AI {slot}");
        }
        app.net_names = names;
        Some(app)
    }
}

/// Camera focused on player 0's first Hall, else its first entity, else the map centre.
fn skirmish_camera(map: &hf_sim::Map, world: &hf_sim::World) -> crate::camera::Camera {
    let mut camera = crate::camera::Camera::new(0.0, 0.0);
    let focus = world
        .entities
        .iter()
        .find(|entity| entity.owner == PlayerId(0) && entity.building.is_some())
        .or_else(|| {
            world
                .entities
                .iter()
                .find(|entity| entity.owner == PlayerId(0))
        })
        .map(|entity| entity.pos.tile())
        .unwrap_or(Tile {
            x: map.width() / 2,
            y: map.height() / 2,
        });
    camera.focus_tile(focus);
    camera
}
