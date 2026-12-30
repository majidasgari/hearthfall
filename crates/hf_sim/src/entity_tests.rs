use super::*;

fn sample(id_index: u32, unit: Option<UnitState>) -> Entity {
    Entity {
        id: EntityId {
            index: id_index,
            generation: 3,
        },
        def: DefId(42),
        owner: PlayerId(2),
        pos: Pos::new(1500, -250),
        hp: 350,
        unit,
        building: None,
        resource: None,
    }
}

#[test]
fn entity_postcard_roundtrip() {
    let entity = sample(7, Some(UnitState::idle()));
    let bytes = postcard::to_allocvec(&entity).expect("serialize entity");
    let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize entity");
    assert_eq!(restored, entity);

    let moving = Entity {
        unit: Some(UnitState {
            stance: Stance::HoldGround,
            attack_cd: 9,
            target: Some(EntityId {
                index: 4,
                generation: 1,
            }),
            home: Pos::new(50, 60),
            facing: 5,
            order: Order::Move {
                to: Pos::new(-90, 120),
            },
            dest: Pos::new(-90, 120),
            moving: true,
            route: Route::Flow(Tile { x: 3, y: 4 }),
            path: vec![Pos::new(1500, 2500)],
            wait_ticks: 17,
            repaths: 2,
            gather: Some(GatherState {
                target: EntityId {
                    index: 9,
                    generation: 1,
                },
                carrying: 2500,
                res: Resource::Timber,
                phase: GatherPhase::ToDropoff,
            }),
            garrisoned: Some(EntityId {
                index: 5,
                generation: 2,
            }),
            garrison: vec![EntityId {
                index: 6,
                generation: 1,
            }],
            saved_order: Some(Order::Gather {
                target: EntityId {
                    index: 9,
                    generation: 1,
                },
            }),
            deployed: true,
            deploy_ticks: 17,
            faith_cd: 55,
            convert_progress: 12,
            carrying_relic: true,
            heal_acc: 3,
            heal_target: None,
            trade_home: None,
            trade_far: None,
            trade_leg: 1,
            slow_ticks: 0,
            slow_permille: 1000,
            formation: Formation::Line,
            speed_cap: 0,
            order_queue: Vec::new(),
            queued_speed_caps: Vec::new(),
        }),
        ..sample(8, None)
    };
    let bytes = postcard::to_allocvec(&moving).expect("serialize moving entity");
    let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize moving entity");
    assert_eq!(restored, moving);
    assert_eq!(
        restored.unit.as_ref().map(|unit| unit.order),
        Some(Order::Move {
            to: Pos::new(-90, 120)
        })
    );

    let plain = sample(9, None);
    let bytes = postcard::to_allocvec(&plain).expect("serialize plain entity");
    let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize plain entity");
    assert_eq!(restored, plain);

    let hall = Entity {
        def: DefId(77),
        hp: 2400,
        building: Some(BuildingState::complete()),
        resource: Some(ResourceState {
            node: DefId(78),
            remaining: 200_000,
            max: 200_000,
            variant: 2,
            owner: Some(PlayerId(4)),
            animal: true,
            decay_acc: 17,
        }),
        ..sample(10, None)
    };
    let bytes = postcard::to_allocvec(&hall).expect("serialize building with resource");
    let restored: Entity = postcard::from_bytes(&bytes).expect("deserialize building");
    assert_eq!(restored, hall);
    let resource = restored.resource.as_ref().expect("resource survives");
    assert_eq!(resource.remaining, 200_000);
    assert_eq!(resource.variant, 2);
    assert!(resource.animal);
    assert_eq!(resource.owner, Some(PlayerId(4)));
    assert_eq!(resource.decay_acc, 17);
}

#[test]
fn idle_unit_state_is_aggressive_facing_east_with_no_order() {
    let unit = UnitState::idle();
    assert_eq!(
        unit,
        UnitState {
            stance: Stance::Aggressive,
            attack_cd: 0,
            target: None,
            home: Pos::default(),
            facing: 0,
            order: Order::Idle,
            dest: Pos::default(),
            moving: false,
            route: Route::None,
            path: Vec::new(),
            wait_ticks: 0,
            repaths: 0,
            gather: None,
            garrisoned: None,
            garrison: Vec::new(),
            saved_order: None,
            deployed: false,
            deploy_ticks: 0,
            faith_cd: 0,
            convert_progress: 0,
            carrying_relic: false,
            heal_acc: 0,
            heal_target: None,
            trade_home: None,
            trade_far: None,
            trade_leg: 0,
            slow_ticks: 0,
            slow_permille: 1000,
            formation: Formation::Line,
            speed_cap: 0,
            order_queue: Vec::new(),
            queued_speed_caps: Vec::new(),
        }
    );
    assert_eq!(unit.route, Route::None);
    assert!(unit.path.is_empty());
    assert_eq!(unit.gather, None);
}

#[test]
fn building_state_complete_and_progress_checks() {
    let complete = BuildingState::complete();
    assert!(complete.is_complete());
    assert_eq!(complete.build_ticks_left, 0);
    let in_progress = BuildingState {
        build_ticks_left: 35,
        ..BuildingState::complete()
    };
    assert!(!in_progress.is_complete());
}

#[test]
fn gather_order_and_phase_round_trip() {
    let target = EntityId {
        index: 12,
        generation: 2,
    };
    let order = Order::Gather { target };
    assert_eq!(order, Order::Gather { target });
    let bytes = postcard::to_allocvec(&order).expect("serialize gather order");
    let restored: Order = postcard::from_bytes(&bytes).expect("deserialize gather order");
    assert_eq!(restored, order);

    for order in [
        Order::Build { site: target },
        Order::Repair { site: target },
    ] {
        let bytes = postcard::to_allocvec(&order).expect("serialize work order");
        let restored: Order = postcard::from_bytes(&bytes).expect("deserialize work order");
        assert_eq!(restored, order);
    }

    for phase in [
        GatherPhase::ToNode,
        GatherPhase::Working,
        GatherPhase::ToDropoff,
        GatherPhase::BackToNode,
    ] {
        let bytes = postcard::to_allocvec(&phase).expect("serialize phase");
        let restored: GatherPhase = postcard::from_bytes(&bytes).expect("deserialize phase");
        assert_eq!(restored, phase);
    }
}
