//! Digging and building (T28.F02): a pick-up aimed at a barrier digs it into
//! a slot, a place from a barrier slot raises it on a free cell and buries
//! the food there, and a death drops each carried barrier on its slot's
//! N/E/S/W neighbour.

use super::carry_actions::{
    assert_conserved, logged, neighbour, off_world_west, pick_up, place, row, two_type_sim, T0, T1,
};
use super::support::*;
use crate::config::{FoodTypeConfig, WorldEdgeMode};
use crate::contracts::{ActionOutcome, CreatureId, Direction, Material, Position, WorldAction};
use crate::creature::carry::Carried;
use crate::kernel::paint::{PaintPoint, PaintTool};
use crate::kernel::{FoodStreamKey, WorldState};
use crate::ledger::{BarrierFlow, MaterialFlow};
use crate::neighborhood::population::PopulationCensus;
use crate::simulation::Simulation;

fn barriers(sim: &Simulation, flow: BarrierFlow) -> u64 {
    sim.stats.material_flows.barriers(flow)
}

#[test]
fn a_pick_up_aimed_at_a_barrier_digs_it_into_the_named_slot() {
    let (mut sim, id) = two_type_sim(50.0);
    let wall = neighbour(&sim, id, Direction::N);
    sim.world.set_barrier(wall, true);
    let walls = sim.world.barrier_count();

    let entries = logged(&mut sim, id, vec![pick_up(Direction::N, 1)]);

    assert_eq!(entries[0].outcome, ActionOutcome::Success);
    assert_eq!(entries[0].amount, 1.0);
    assert_eq!(entries[0].material, Some(Material::Barrier));
    assert_eq!(sim.creatures[id].carried.get(1), Some(Carried::Barrier));
    assert_eq!(sim.creatures[id].carried.codes(), [0.0, 2.0, 0.0, 0.0]);
    assert!(!sim.world.is_barrier(wall));
    assert_eq!(sim.world.barrier_count(), walls - 1);
    assert_eq!(barriers(&sim, BarrierFlow::Dug), 1);
    assert_eq!(sim.stats.carrying.pick_up.by_slot, [0, 1, 0, 0]);
}

/// A creature's dig and build move the barrier revision, so the recovery
/// pass's kept fertile set gains the dug cell and loses the built one
/// (T33.F01 invariant 4). Fertility is off, so the set is every passable
/// cell.
#[test]
fn a_dig_and_a_build_move_the_recovery_fertile_set_with_the_barrier() {
    let (mut sim, id) = two_type_sim(50.0);
    let mut config = sim.config.clone();
    config.world.food.fertility.enabled = false;
    config.world.food.shared.recovery_floor_ratio = 1.0;
    config.world.food.shared.recovery_spawn_rate = 0.05;
    config.world.food.shared.growth_rate = 0.1;
    sim.reconfigure(config);
    let wall = neighbour(&sim, id, Direction::N);
    sim.world.set_barrier(wall, true);
    let wall_cell = u32::from(wall.y) * u32::from(sim.world.width) + u32::from(wall.x);
    let kept_after_growth = |sim: &mut Simulation, tick: u64| {
        let _ = sim.world.grow_food(tick, FoodStreamKey::from_run_seed(5));
        let kept = sim
            .world
            .food()
            .kept_fertile_cells(T0)
            .expect("T0 recovers")
            .to_vec();
        assert_eq!(kept, sim.world.fertile_cells(T0, tick), "tick {tick}");
        kept
    };
    assert!(!kept_after_growth(&mut sim, 0).contains(&wall_cell));

    let dug = logged(&mut sim, id, vec![pick_up(Direction::N, 1)]);
    assert_eq!(dug[0].outcome, ActionOutcome::Success);
    assert!(kept_after_growth(&mut sim, 1).contains(&wall_cell));

    let built = logged(&mut sim, id, vec![place(Direction::N, 1)]);
    assert_eq!(built[0].outcome, ActionOutcome::Success);
    assert!(!kept_after_growth(&mut sim, 2).contains(&wall_cell));
}

#[test]
fn a_pick_up_into_an_occupied_slot_leaves_the_barrier_standing() {
    let (mut sim, id) = two_type_sim(50.0);
    let wall = neighbour(&sim, id, Direction::N);
    sim.world.set_barrier(wall, true);
    sim.creatures[id]
        .carried
        .store(0, Carried::Barrier)
        .unwrap();

    let entries = logged(&mut sim, id, vec![pick_up(Direction::N, 0)]);

    assert_eq!(entries[0].outcome, ActionOutcome::SlotOccupied);
    assert!(sim.world.is_barrier(wall));
    assert_eq!(barriers(&sim, BarrierFlow::Dug), 0);
}

#[test]
fn off_world_carry_targets_are_blocked() {
    let (mut sim, id) = two_type_sim(50.0);
    off_world_west(&mut sim, id);
    sim.creatures[id]
        .carried
        .store(0, Carried::Barrier)
        .unwrap();

    let entries = logged(
        &mut sim,
        id,
        vec![pick_up(Direction::W, 1), place(Direction::W, 0)],
    );

    let outcomes: Vec<_> = entries.iter().map(|entry| entry.outcome).collect();
    assert_eq!(outcomes, [ActionOutcome::Blocked, ActionOutcome::Blocked]);
    assert_eq!(sim.creatures[id].carried.get(0), Some(Carried::Barrier));
    assert_eq!(barriers(&sim, BarrierFlow::Built), 0);
}

#[test]
fn a_place_from_a_barrier_slot_builds_and_buries_the_food_per_type() {
    let (mut sim, id) = two_type_sim(50.0);
    let site = neighbour(&sim, id, Direction::E);
    sim.world.set_food_type(site, T0, 0.5);
    sim.world.set_food_type(site, T1, 0.25);
    let fertility = *sim.world.food().fertility().get(site.x, site.y);
    sim.creatures[id]
        .carried
        .store(2, Carried::Barrier)
        .unwrap();
    let walls = sim.world.barrier_count();

    let entries = logged(&mut sim, id, vec![place(Direction::E, 2)]);

    assert_eq!(entries[0].outcome, ActionOutcome::Success);
    assert_eq!(entries[0].amount, 1.0);
    assert_eq!(entries[0].material, Some(Material::Barrier));
    assert_eq!(sim.creatures[id].carried.get(2), None);
    assert!(sim.world.is_barrier(site));
    assert_eq!(sim.world.barrier_count(), walls + 1);
    assert_eq!(sim.world.food_at(site), 0.0);
    assert_eq!(*sim.world.food().fertility().get(site.x, site.y), fertility);
    assert_eq!(row(&sim, MaterialFlow::FoodBuried, T0), 0.5);
    assert_eq!(row(&sim, MaterialFlow::FoodBuried, T1), 0.25);
    assert_eq!(row(&sim, MaterialFlow::FoodPlaced, T0), 0.0);
    assert_eq!(barriers(&sim, BarrierFlow::Built), 1);
}

#[test]
fn a_build_on_a_barrier_or_an_occupied_cell_is_blocked_and_keeps_the_slot() {
    let (mut sim, a, b) = make_sim_two_creatures(50.0, 50.0);
    // `b` stands on `a`'s north neighbour.
    assert_eq!(neighbour(&sim, a, Direction::N), sim.creatures[b].position);
    sim.world
        .set_barrier(neighbour(&sim, a, Direction::S), true);
    sim.creatures[a].carried.store(0, Carried::Barrier).unwrap();
    let walls = sim.world.barrier_count();

    let entries = logged(
        &mut sim,
        a,
        vec![place(Direction::N, 0), place(Direction::S, 0)],
    );

    let outcomes: Vec<_> = entries.iter().map(|entry| entry.outcome).collect();
    assert_eq!(outcomes, [ActionOutcome::Blocked, ActionOutcome::Blocked]);
    assert!(entries.iter().all(|entry| entry.material.is_none()));
    assert!(sim.creatures.contains_key(b), "a build never evicts");
    assert_eq!(sim.creatures[a].carried.get(0), Some(Carried::Barrier));
    assert_eq!(sim.world.barrier_count(), walls);
    assert_eq!(barriers(&sim, BarrierFlow::Built), 0);
}

#[test]
fn a_dug_wall_rebuilt_elsewhere_moves_one_barrier() {
    let (mut sim, id) = two_type_sim(50.0);
    let wall = neighbour(&sim, id, Direction::N);
    sim.world.set_barrier(wall, true);
    let walls = sim.world.barrier_count();

    run_actions(
        &mut sim,
        id,
        vec![pick_up(Direction::N, 3), WorldAction::Move(Direction::E)],
    );
    run_actions(&mut sim, id, vec![place(Direction::S, 3)]);

    assert!(!sim.world.is_barrier(wall));
    assert!(sim.world.is_barrier(neighbour(&sim, id, Direction::S)));
    assert_eq!(sim.world.barrier_count(), walls);
    assert_eq!(barriers(&sim, BarrierFlow::Dug), 1);
    assert_eq!(barriers(&sim, BarrierFlow::Built), 1);
}

/// A one-creature sim on a fresh `width` x `height` world, the creature on
/// `at`, carrying `slots`.
fn small_world_sim(
    width: u16,
    height: u16,
    edge_mode: WorldEdgeMode,
    at: Position,
    slots: &[usize],
) -> (Simulation, CreatureId) {
    let (mut sim, id) = make_sim_with_one_creature(0.0);
    let mut world = WorldState::new(width, height, edge_mode);
    world.reconfigure_food(sim.config.world.food.clone());
    world.place_creature(at, id);
    sim.world = world;
    sim.creatures[id].position = at;
    for &slot in slots {
        sim.creatures[id]
            .carried
            .store(slot, Carried::Barrier)
            .unwrap();
    }
    (sim, id)
}

#[test]
fn a_death_drops_each_barrier_on_its_slots_neighbour() {
    let at = Position::new(5, 5);
    let (mut sim, id) = small_world_sim(10, 10, WorldEdgeMode::Wrap, at, &[0, 1, 2, 3]);
    let site = Position::new(5, 6);
    sim.world.set_food_type(site, T0, 0.5);

    sim.remove_creature(id);

    for pos in [(5, 4), (6, 5), (5, 6), (4, 5)] {
        assert!(sim.world.is_barrier(Position::new(pos.0, pos.1)), "{pos:?}");
    }
    assert!(!sim.world.is_barrier(at));
    assert_eq!(sim.world.barrier_count(), 4);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropped), 4);
    assert_eq!(row(&sim, MaterialFlow::FoodBuried, T0), 0.5);
}

#[test]
fn a_death_destroys_a_barrier_whose_neighbour_is_off_world_a_barrier_or_occupied() {
    let at = Position::new(0, 0);
    let (mut sim, id) = small_world_sim(3, 3, WorldEdgeMode::Bounded, at, &[0, 1, 2, 3]);
    // N and W are off-world, E is a barrier, S is occupied.
    sim.world.set_barrier(Position::new(1, 0), true);
    let mut ids: slotmap::SlotMap<CreatureId, ()> = slotmap::SlotMap::with_key();
    sim.world
        .place_creature(Position::new(0, 1), ids.insert(()));

    sim.remove_creature(id);

    assert_eq!(sim.world.barrier_count(), 1);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropDestroyed), 4);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropped), 0);
}

#[test]
fn a_death_drop_refuses_a_neighbour_that_wraps_onto_the_dying_creatures_cell() {
    // On a one-row wrapped world, N and S wrap onto the death cell.
    let at = Position::new(1, 0);
    let (mut sim, id) = small_world_sim(3, 1, WorldEdgeMode::Wrap, at, &[0, 1, 2]);

    sim.remove_creature(id);

    assert!(!sim.world.is_barrier(at));
    assert!(sim.world.is_barrier(Position::new(2, 0)));
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropped), 1);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropDestroyed), 2);
}

#[test]
fn an_earlier_slots_drop_blocks_a_later_one() {
    // On a two-row wrapped world, N and S of the death cell are one cell.
    let at = Position::new(1, 0);
    let (mut sim, id) = small_world_sim(3, 2, WorldEdgeMode::Wrap, at, &[0, 2]);

    sim.remove_creature(id);

    assert!(sim.world.is_barrier(Position::new(1, 1)));
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropped), 1);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropDestroyed), 1);
}

#[test]
fn an_administrative_removal_discards_carried_barriers() {
    let (mut sim, id) = two_type_sim(50.0);
    let cell = sim.creatures[id].position;
    sim.creatures[id]
        .carried
        .store(1, Carried::Barrier)
        .unwrap();

    sim.apply_paint(
        PaintTool::Barrier,
        0,
        &[PaintPoint {
            x: cell.x,
            y: cell.y,
        }],
    );

    assert_eq!(barriers(&sim, BarrierFlow::RemovalDiscarded), 1);
    assert_eq!(barriers(&sim, BarrierFlow::DeathDropped), 0);
    // Only the painted cell is a barrier: nothing was dropped around it.
    assert_eq!(sim.world.barrier_count(), 1);
}

/// Identities (b) and (c): every barrier dug is built, dropped, destroyed,
/// discarded or still carried, and the grid count moves only by digs,
/// builds and death drops.
fn assert_barriers_conserved(sim: &Simulation, walls_at_start: u64) {
    let carried = PopulationCensus::of(sim).barriers_carried();
    let flow = |flow| barriers(sim, flow);
    assert_eq!(
        flow(BarrierFlow::Dug),
        flow(BarrierFlow::Built)
            + flow(BarrierFlow::DeathDropped)
            + flow(BarrierFlow::DeathDropDestroyed)
            + flow(BarrierFlow::RemovalDiscarded)
            + carried
    );
    assert_eq!(
        sim.world.barrier_count() + flow(BarrierFlow::Dug),
        walls_at_start + flow(BarrierFlow::Built) + flow(BarrierFlow::DeathDropped)
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

    /// Whatever sequence of carry acts, moves and deaths runs over a world
    /// with walls and food, the food identity holds per type and the two
    /// barrier identities hold after every step.
    #[test]
    fn barriers_and_food_are_conserved_through_digs_builds_and_deaths(
        // Walls on the 5 x 5 block around both creatures, so acts reach them.
        walls in proptest::collection::vec((3u16..8, 2u16..7), 0..16),
        acts in proptest::collection::vec((0u8..4, 0usize..8, 0u8..4, 0.0f32..1.5), 1..40),
        dying in proptest::bool::ANY,
    ) {
        let (mut sim, a, b) = make_sim_two_creatures(50.0, 50.0);
        let mut config = sim.config.clone();
        config.world.food.types.push(FoodTypeConfig::default());
        sim.reconfigure(config);
        for &(x, y) in &walls {
            let pos = Position::new(x, y);
            if sim.world.creature_at(pos).is_none() {
                sim.world.set_barrier(pos, true);
            }
        }
        let walls_at_start = sim.world.barrier_count();
        for (step, &(kind, d, slot, density)) in acts.iter().enumerate() {
            let id = if step % 2 == 0 { a } else { b };
            if !sim.creatures.contains_key(id) {
                continue;
            }
            let direction = Direction::ALL[d];
            // A barrier cell holds no food.
            if let Some(target) = sim
                .world
                .resolve_neighbor(sim.creatures[id].position, direction)
                .filter(|&target| !sim.world.is_barrier(target))
            {
                let type_idx = if step % 3 == 0 { T1 } else { T0 };
                sim.world.set_food_type(target, type_idx, density);
            }
            let action = match kind {
                0 | 3 => pick_up(direction, slot),
                1 => place(direction, slot),
                _ => WorldAction::Move(direction),
            };
            run_actions(&mut sim, id, vec![action]);
            assert_conserved(&sim);
            assert_barriers_conserved(&sim, walls_at_start);
        }
        for id in [a, b] {
            if sim.creatures.contains_key(id) && dying {
                sim.creatures[id].energy = 0.0;
            }
            sim.remove_creature(id);
            assert_conserved(&sim);
            assert_barriers_conserved(&sim, walls_at_start);
        }
    }
}
