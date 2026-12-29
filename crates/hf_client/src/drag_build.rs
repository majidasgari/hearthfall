//! Wall and gate drag-building helpers.

use hf_core::{DefId, EntityId, Tile};
use hf_data::BuildingDef;
use hf_sim::Command;

/// True when `def` is a wall (its `special` contains "wall").
pub fn is_wall(def: &BuildingDef) -> bool {
    def.special.iter().any(|special| special == "wall")
}

/// True when `def` is a gate (its `special` contains "gate").
pub fn is_gate(def: &BuildingDef) -> bool {
    def.special.iter().any(|special| special == "gate")
}

/// Inclusive straight wall line from `from` to `to`; the axis with the larger
/// delta wins (ties: horizontal). Always returns at least one tile.
pub fn wall_line(from: Tile, to: Tile) -> Vec<Tile> {
    let dx = i32::from(to.x) - i32::from(from.x);
    let dy = i32::from(to.y) - i32::from(from.y);
    if dx.abs() >= dy.abs() {
        let (x0, x1) = if from.x <= to.x {
            (from.x, to.x)
        } else {
            (to.x, from.x)
        };
        (x0..=x1).map(|x| Tile { x, y: from.y }).collect()
    } else {
        let (y0, y1) = if from.y <= to.y {
            (from.y, to.y)
        } else {
            (to.y, from.y)
        };
        (y0..=y1).map(|y| Tile { x: from.x, y }).collect()
    }
}

/// One `Command::Build { units, def, tile, queue: false }` per tile of `wall_line(from, to)`.
pub fn wall_commands(units: &[EntityId], def: DefId, from: Tile, to: Tile) -> Vec<Command> {
    wall_line(from, to)
        .into_iter()
        .map(|tile| Command::Build {
            units: units.to_vec(),
            def,
            tile,
            queue: false,
        })
        .collect()
}

/// Tiles to place for a single click of `def` at `tile`: a wall is a one-tile line,
/// gates/other buildings are one building at `tile`.
pub fn click_tiles(def: &BuildingDef, tile: Tile) -> Vec<Tile> {
    if is_wall(def) {
        wall_line(tile, tile)
    } else {
        vec![tile]
    }
}

#[cfg(test)]
mod tests {
    use hf_core::{DefId, EntityId, Tile};
    use hf_data::{BuildingDef, GameData, load_default};
    use hf_sim::Command;

    use super::{click_tiles, is_gate, is_wall, wall_commands, wall_line};

    fn data() -> GameData {
        load_default().expect("default data")
    }

    fn building<'a>(data: &'a GameData, key: &str) -> &'a BuildingDef {
        let id = data.building_key(key).expect("building key");
        data.building(id).expect("building definition")
    }

    fn tile(x: u16, y: u16) -> Tile {
        Tile { x, y }
    }

    #[test]
    fn wall_line_runs_horizontally() {
        assert_eq!(
            wall_line(tile(2, 3), tile(5, 3)),
            vec![tile(2, 3), tile(3, 3), tile(4, 3), tile(5, 3)]
        );
    }

    #[test]
    fn wall_line_runs_vertically() {
        assert_eq!(
            wall_line(tile(2, 3), tile(2, 6)),
            vec![tile(2, 3), tile(2, 4), tile(2, 5), tile(2, 6)]
        );
    }

    #[test]
    fn wall_line_ties_go_horizontal() {
        assert_eq!(
            wall_line(tile(1, 2), tile(4, 5)),
            vec![tile(1, 2), tile(2, 2), tile(3, 2), tile(4, 2)]
        );
    }

    #[test]
    fn wall_line_of_a_single_tile_is_that_tile() {
        assert_eq!(wall_line(tile(7, 8), tile(7, 8)), vec![tile(7, 8)]);
    }

    #[test]
    fn wall_line_handles_reversed_direction() {
        assert_eq!(
            wall_line(tile(5, 2), tile(2, 2)),
            vec![tile(2, 2), tile(3, 2), tile(4, 2), tile(5, 2)]
        );
        assert_eq!(
            wall_line(tile(2, 6), tile(2, 3)),
            vec![tile(2, 3), tile(2, 4), tile(2, 5), tile(2, 6)]
        );
    }

    #[test]
    fn wall_commands_build_one_site_per_tile() {
        let units = [
            EntityId {
                index: 4,
                generation: 1,
            },
            EntityId {
                index: 9,
                generation: 2,
            },
        ];
        let def = DefId(21);
        let commands = wall_commands(&units, def, tile(1, 1), tile(3, 1));
        assert_eq!(commands.len(), 3);
        let tiles = [tile(1, 1), tile(2, 1), tile(3, 1)];
        for (command, expected_tile) in commands.iter().zip(tiles) {
            match command {
                Command::Build {
                    units: command_units,
                    def: command_def,
                    tile: command_tile,
                    queue,
                } => {
                    assert_eq!(command_units, &units);
                    assert_eq!(*command_def, def);
                    assert_eq!(*command_tile, expected_tile);
                    assert!(!*queue);
                }
                other => panic!("expected Build, got {other:?}"),
            }
        }
    }

    #[test]
    fn gate_is_a_single_click() {
        let data = data();
        let gate = building(&data, "timber_gate");
        assert_eq!(click_tiles(gate, tile(10, 10)), vec![tile(10, 10)]);
    }

    #[test]
    fn real_defs_classify_walls_and_gates() {
        let data = data();
        for key in ["palisade", "stone_wall"] {
            let def = building(&data, key);
            assert!(is_wall(def), "{key} is a wall");
            assert!(!is_gate(def), "{key} is not a gate");
        }
        for key in ["timber_gate", "stone_gate"] {
            let def = building(&data, key);
            assert!(is_gate(def), "{key} is a gate");
            assert!(!is_wall(def), "{key} is not a wall");
        }
        let hall = building(&data, "hall");
        assert!(!is_wall(hall), "hall is not a wall");
        assert!(!is_gate(hall), "hall is not a gate");
    }

    #[test]
    fn click_tiles_for_a_wall_is_its_one_tile_line() {
        let data = data();
        let wall = building(&data, "palisade");
        assert_eq!(click_tiles(wall, tile(4, 5)), vec![tile(4, 5)]);
    }
}
