//! Player-issued commands and the small enums they reference.

use hf_core::{DefId, EntityId, PlayerId, Pos, Tile};
use serde::{Deserialize, Serialize};

/// The four resource kinds, in array and display order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resource {
    Food,
    Timber,
    Gold,
    Stone,
}

impl Resource {
    /// All resources in index order.
    pub const ALL: [Resource; 4] = [
        Resource::Food,
        Resource::Timber,
        Resource::Gold,
        Resource::Stone,
    ];

    /// Index into `Player::resources`.
    pub const fn index(self) -> usize {
        match self {
            Resource::Food => 0,
            Resource::Timber => 1,
            Resource::Gold => 2,
            Resource::Stone => 3,
        }
    }
}

/// Combat stance for the selected units.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    Aggressive,
    Defensive,
    HoldGround,
    NoAttack,
}

/// Formation for the selected units.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Formation {
    Line,
    Box,
    Staggered,
    Flank,
}

/// Diplomatic relation between two players.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Relation {
    Ally,
    Neutral,
    Enemy,
}

/// A rally or attack-move destination.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Pos(Pos),
    Entity(EntityId),
}

/// A command issued by a player and validated by the simulation.
///
/// Commands are cloned and queued, so they derive `Clone` but not `Copy`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Move {
        units: Vec<EntityId>,
        to: Pos,
        queue: bool,
    },
    AttackMove {
        units: Vec<EntityId>,
        to: Pos,
        queue: bool,
    },
    Attack {
        units: Vec<EntityId>,
        target: EntityId,
        queue: bool,
    },
    Gather {
        units: Vec<EntityId>,
        target: EntityId,
        queue: bool,
    },
    Build {
        units: Vec<EntityId>,
        def: DefId,
        tile: Tile,
        queue: bool,
    },
    Repair {
        units: Vec<EntityId>,
        target: EntityId,
        queue: bool,
    },
    Patrol {
        units: Vec<EntityId>,
        to: Pos,
    },
    Guard {
        units: Vec<EntityId>,
        target: EntityId,
    },
    Follow {
        units: Vec<EntityId>,
        target: EntityId,
    },
    Stop {
        units: Vec<EntityId>,
    },
    SetStance {
        units: Vec<EntityId>,
        stance: Stance,
    },
    SetFormation {
        units: Vec<EntityId>,
        formation: Formation,
    },
    Garrison {
        units: Vec<EntityId>,
        target: EntityId,
    },
    Ungarrison {
        building: EntityId,
    },
    TownBell {
        hall: EntityId,
        ring: bool,
    },
    Train {
        building: EntityId,
        def: DefId,
        count: u16,
    },
    CancelQueue {
        building: EntityId,
        slot: u16,
    },
    Research {
        building: EntityId,
        def: DefId,
    },
    SetRally {
        building: EntityId,
        target: Target,
    },
    Delete {
        entity: EntityId,
    },
    Deploy {
        units: Vec<EntityId>,
        deployed: bool,
    },
    MarketBuy {
        res: Resource,
    },
    MarketSell {
        res: Resource,
    },
    Tribute {
        to: PlayerId,
        res: Resource,
        amount: i64,
    },
    SetDiplomacy {
        to: PlayerId,
        relation: Relation,
    },
    Resign,
    Cheat {
        code: u16,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T>(value: &T) -> T
    where
        T: Serialize + for<'de> Deserialize<'de>,
    {
        let bytes = postcard::to_allocvec(value).expect("postcard serialize");
        postcard::from_bytes(&bytes).expect("postcard deserialize")
    }

    #[test]
    fn resource_index_and_all() {
        assert_eq!(Resource::ALL.len(), 4);
        assert_eq!(
            Resource::ALL,
            [
                Resource::Food,
                Resource::Timber,
                Resource::Gold,
                Resource::Stone
            ]
        );
        for (i, res) in Resource::ALL.iter().copied().enumerate() {
            assert_eq!(res.index(), i);
        }
        assert_eq!(Resource::Food.index(), 0);
        assert_eq!(Resource::Timber.index(), 1);
        assert_eq!(Resource::Gold.index(), 2);
        assert_eq!(Resource::Stone.index(), 3);
    }

    #[test]
    fn small_enums_postcard_roundtrip() {
        for res in Resource::ALL {
            assert_eq!(roundtrip(&res), res);
        }
        for stance in [
            Stance::Aggressive,
            Stance::Defensive,
            Stance::HoldGround,
            Stance::NoAttack,
        ] {
            assert_eq!(roundtrip(&stance), stance);
        }
        for formation in [
            Formation::Line,
            Formation::Box,
            Formation::Staggered,
            Formation::Flank,
        ] {
            assert_eq!(roundtrip(&formation), formation);
        }
        for relation in [Relation::Ally, Relation::Neutral, Relation::Enemy] {
            assert_eq!(roundtrip(&relation), relation);
        }
        let target = EntityId {
            index: 4,
            generation: 9,
        };
        assert_eq!(
            roundtrip(&Target::Pos(Pos::new(-5, 9))),
            Target::Pos(Pos::new(-5, 9))
        );
        assert_eq!(roundtrip(&Target::Entity(target)), Target::Entity(target));
    }

    #[test]
    fn command_postcard_roundtrip_covers_every_variant() {
        let unit_a = EntityId {
            index: 1,
            generation: 2,
        };
        let unit_b = EntityId {
            index: 7,
            generation: 5,
        };
        let target = EntityId {
            index: 3,
            generation: 4,
        };
        let building = EntityId {
            index: 9,
            generation: 1,
        };
        let commands = [
            Command::Move {
                units: vec![unit_a],
                to: Pos::new(10, 20),
                queue: false,
            },
            Command::AttackMove {
                units: vec![unit_a, unit_b],
                to: Pos::new(-30, 40),
                queue: true,
            },
            Command::Attack {
                units: vec![unit_b],
                target,
                queue: true,
            },
            Command::Gather {
                units: vec![unit_a, unit_b],
                target,
                queue: false,
            },
            Command::Build {
                units: vec![unit_a],
                def: DefId(12),
                tile: Tile { x: 5, y: 6 },
                queue: true,
            },
            Command::Repair {
                units: vec![unit_b],
                target,
                queue: false,
            },
            Command::Patrol {
                units: vec![unit_a],
                to: Pos::new(100, 200),
            },
            Command::Guard {
                units: vec![unit_a],
                target,
            },
            Command::Follow {
                units: vec![unit_b],
                target,
            },
            Command::Stop {
                units: vec![unit_a, unit_b],
            },
            Command::SetStance {
                units: vec![unit_a],
                stance: Stance::HoldGround,
            },
            Command::SetFormation {
                units: vec![unit_b],
                formation: Formation::Flank,
            },
            Command::Garrison {
                units: vec![unit_a],
                target: building,
            },
            Command::Ungarrison { building },
            Command::TownBell {
                hall: building,
                ring: true,
            },
            Command::Train {
                building,
                def: DefId(5),
                count: 7,
            },
            Command::CancelQueue { building, slot: 2 },
            Command::Research {
                building,
                def: DefId(8),
            },
            Command::SetRally {
                building,
                target: Target::Pos(Pos::new(50, 60)),
            },
            Command::Delete { entity: target },
            Command::Deploy {
                units: vec![unit_a, unit_b],
                deployed: true,
            },
            Command::MarketBuy {
                res: Resource::Gold,
            },
            Command::MarketSell {
                res: Resource::Stone,
            },
            Command::Tribute {
                to: PlayerId(3),
                res: Resource::Food,
                amount: 1_500,
            },
            Command::SetDiplomacy {
                to: PlayerId(6),
                relation: Relation::Ally,
            },
            Command::Resign,
            Command::Cheat { code: 42 },
        ];
        for command in &commands {
            assert_eq!(roundtrip(command), *command, "roundtrip of {command:?}");
        }
    }
}
