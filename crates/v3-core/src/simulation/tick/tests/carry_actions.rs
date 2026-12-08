//! T28.F01 invariants 3–6 and 10–11 on the action-to-world path: a
//! committed `PickUp` or `Place` resolves as one transaction through a real
//! `Simulation`, and its records derive from the applied result.

use super::support::*;
use crate::config::{FoodTypeConfig, OrdinaryFoodTypeId};
use crate::contracts::{
    ActionOutcome, ActionType, CreatureId, Direction, Material, Position, WorldAction,
};
use crate::creature::action_log::{ActionLog, ActionLogEntry};
use crate::creature::carry::Carried;
use crate::kernel::paint::{PaintPoint, PaintTool};
use crate::ledger::{applied_debit, DeathCause, MaterialFlow};
use crate::neighborhood::population::PopulationCensus;
use crate::simulation::actions::move_effort;
use crate::simulation::Simulation;

pub(super) const T0: OrdinaryFoodTypeId = OrdinaryFoodTypeId::new(0);
pub(super) const T1: OrdinaryFoodTypeId = OrdinaryFoodTypeId::new(1);

pub(super) const fn pick_up(direction: Direction, slot: u8) -> WorldAction {
    WorldAction::PickUp { direction, slot }
}

pub(super) const fn place(direction: Direction, slot: u8) -> WorldAction {
    WorldAction::Place { direction, slot }
}

fn food(type_idx: OrdinaryFoodTypeId, amount: f32) -> Carried {
    Carried::Food { type_idx, amount }
}

/// A one-creature sim on (5, 5) with two food types.
pub(super) fn two_type_sim(energy: f32) -> (Simulation, CreatureId) {
    let (mut sim, id) = make_sim_with_one_creature(energy);
    let mut config = sim.config.clone();
    config.world.food.types.push(FoodTypeConfig::default());
    sim.reconfigure(config);
    (sim, id)
}

pub(super) fn neighbour(sim: &Simulation, id: CreatureId, direction: Direction) -> Position {
    sim.world
        .resolve_neighbor(sim.creatures[id].position, direction)
        .unwrap()
}

/// Bound the world and move creature `id` onto its west edge, so its west
/// neighbour is off-world.
pub(super) fn off_world_west(sim: &mut Simulation, id: CreatureId) {
    sim.world.edge_mode = crate::config::WorldEdgeMode::Bounded;
    let from = sim.creatures[id].position;
    let to = Position::new(0, from.y);
    sim.world.remove_creature(from);
    sim.world.place_creature(to, id);
    sim.creatures[id].position = to;
}

/// The handling effort creature `id` pays now.
fn handling_effort(sim: &Simulation, id: CreatureId) -> f32 {
    let creature = &sim.creatures[id];
    sim.config.energy.action_effort(
        sim.config.energy.costs.handling_cost,
        creature.complexity(),
        creature.age,
    )
}

/// Run `actions` for `id` with a fresh action log and return its entries.
pub(super) fn logged(
    sim: &mut Simulation,
    id: CreatureId,
    actions: Vec<WorldAction>,
) -> Vec<ActionLogEntry> {
    sim.action_logs.insert(id, ActionLog::new(8));
    run_actions(sim, id, actions);
    sim.action_logs
        .get(id)
        .map(|log| log.entries().iter().copied().collect())
        .unwrap_or_default()
}

pub(super) fn row(sim: &Simulation, flow: MaterialFlow, type_idx: OrdinaryFoodTypeId) -> f64 {
    sim.stats
        .material_flows
        .row(flow)
        .get(usize::from(type_idx.get()))
        .copied()
        .unwrap_or(0.0)
}

#[test]
fn a_pick_up_takes_the_densest_types_whole_bite_into_its_slot() {
    let (mut sim, id) = two_type_sim(50.0);
    let target = neighbour(&sim, id, Direction::N);
    sim.world.set_food_type(target, T0, 0.25);
    sim.world.set_food_type(target, T1, 0.5);
    let effort = handling_effort(&sim, id);

    let entries = logged(&mut sim, id, vec![pick_up(Direction::N, 2)]);

    assert_eq!(sim.creatures[id].carried.get(2), Some(food(T1, 0.5)));
    assert_eq!(sim.world.food_at_type(target, T1), 0.0);
    assert_eq!(sim.world.food_at_type(target, T0), 0.25);
    assert_eq!(sim.creatures[id].energy, 50.0 - effort);
    assert_eq!(row(&sim, MaterialFlow::FoodPickedUp, T1), 0.5);
    let flows = &sim.stats.energy_flows;
    assert_eq!(
        flows.action_charges[ActionType::PickUp],
        applied_debit(50.0, 50.0 - effort)
    );
    assert_eq!(flows.failed_action_effort[ActionType::PickUp], 0.0);
    let totals = &sim.stats.carrying.pick_up;
    assert_eq!(
        (totals.attempted, totals.applied, totals.rejected),
        (1, 1, 0)
    );
    assert_eq!(totals.by_slot, [0, 0, 1, 0]);
    assert_eq!(totals.by_result.get(&ActionOutcome::Success), Some(&1));
    assert_eq!(sim.stats.last_tick_actions[ActionType::PickUp], 1);
    assert_eq!(entries[0].action_type, ActionType::PickUp);
    assert_eq!(entries[0].outcome, ActionOutcome::Success);
    assert_eq!(entries[0].amount, 0.5);
    assert_eq!(entries[0].material, Some(Material::Food(T1)));
    assert_eq!(entries[0].direction, Direction::N.to_index() as u8);
}

#[test]
fn a_density_tie_picks_the_lowest_type_index() {
    let (mut sim, id) = two_type_sim(50.0);
    let target = neighbour(&sim, id, Direction::E);
    sim.world.set_food_type(target, T0, 0.5);
    sim.world.set_food_type(target, T1, 0.5);
    run_actions(&mut sim, id, vec![pick_up(Direction::E, 0)]);
    assert_eq!(sim.creatures[id].carried.get(0), Some(food(T0, 0.5)));
    assert_eq!(sim.world.food_at_type(target, T1), 0.5);
}

#[test]
fn a_cell_under_a_creature_can_be_picked_from() {
    let (mut sim, a, b) = make_sim_two_creatures(50.0, 50.0);
    let target = sim.creatures[b].position;
    assert_eq!(neighbour(&sim, a, Direction::N), target);
    sim.world.set_food_type(target, T0, 0.5);
    run_actions(&mut sim, a, vec![pick_up(Direction::N, 0)]);
    assert_eq!(sim.creatures[a].carried.get(0), Some(food(T0, 0.5)));
}

#[test]
fn rejected_pick_ups_pay_their_handling_effort_as_failed_effort() {
    let (mut sim, id) = two_type_sim(50.0);
    off_world_west(&mut sim, id);
    sim.world
        .set_food_type(neighbour(&sim, id, Direction::N), T0, 0.5);
    sim.creatures[id].carried.store(1, food(T0, 0.1)).unwrap();
    let effort = handling_effort(&sim, id);

    let entries = logged(
        &mut sim,
        id,
        vec![
            pick_up(Direction::N, 1),
            pick_up(Direction::W, 0),
            pick_up(Direction::S, 0),
        ],
    );

    let outcomes: Vec<_> = entries.iter().map(|entry| entry.outcome).collect();
    assert_eq!(
        outcomes,
        [
            ActionOutcome::SlotOccupied,
            ActionOutcome::Blocked,
            ActionOutcome::NoFood
        ]
    );
    assert!(entries.iter().all(|entry| entry.material.is_none()));
    let flows = &sim.stats.energy_flows;
    let paid = 3.0 * f64::from(effort);
    assert!((flows.failed_action_effort[ActionType::PickUp] - paid).abs() < 1e-5);
    assert_eq!(
        flows.failed_action_effort[ActionType::PickUp],
        flows.action_charges[ActionType::PickUp]
    );
    let totals = &sim.stats.carrying.pick_up;
    assert_eq!(
        (totals.attempted, totals.applied, totals.rejected),
        (3, 0, 3)
    );
    assert_eq!(totals.by_slot, [0; 4]);
    assert_eq!(row(&sim, MaterialFlow::FoodPickedUp, T0), 0.0);
}

#[test]
fn a_place_sets_its_food_down_and_empties_the_slot() {
    let (mut sim, id) = two_type_sim(50.0);
    let target = neighbour(&sim, id, Direction::SE);
    sim.creatures[id].carried.store(3, food(T1, 0.5)).unwrap();
    let effort = handling_effort(&sim, id);

    let entries = logged(&mut sim, id, vec![place(Direction::SE, 3)]);

    assert_eq!(sim.creatures[id].carried.get(3), None);
    assert_eq!(sim.world.food_at_type(target, T1), 0.5);
    assert_eq!(row(&sim, MaterialFlow::FoodPlaced, T1), 0.5);
    assert_eq!(
        sim.stats.energy_flows.action_charges[ActionType::Place],
        applied_debit(50.0, 50.0 - effort)
    );
    assert_eq!(sim.stats.carrying.place.by_slot, [0, 0, 0, 1]);
    assert_eq!(entries[0].outcome, ActionOutcome::Success);
    assert_eq!(entries[0].material, Some(Material::Food(T1)));
    assert_eq!(entries[0].amount, 0.5);
}

#[test]
fn a_place_into_a_nearly_full_cell_keeps_the_remainder() {
    let (mut sim, id) = two_type_sim(50.0);
    let target = neighbour(&sim, id, Direction::N);
    let max = sim.config.world.food.max_density;
    sim.world.set_food_type(target, T0, max - 0.25);
    sim.creatures[id].carried.store(0, food(T0, 0.75)).unwrap();

    let entries = logged(&mut sim, id, vec![place(Direction::N, 0)]);

    assert_eq!(entries[0].outcome, ActionOutcome::Success);
    assert!((entries[0].amount - 0.25).abs() < 1e-6);
    let Some(Carried::Food { type_idx, amount }) = sim.creatures[id].carried.get(0) else {
        panic!("the remainder stays in the slot");
    };
    assert_eq!(type_idx, T0);
    assert!((amount - 0.5).abs() < 1e-6);
    assert!((sim.world.food_at_type(target, T0) - max).abs() < 1e-6);
}

#[test]
fn rejected_places_leave_the_slot_and_the_cell_as_they_were() {
    let (mut sim, id) = two_type_sim(50.0);
    let max = sim.config.world.food.max_density;
    let full = neighbour(&sim, id, Direction::N);
    sim.world.set_food_type(full, T0, max);
    // A cell whose density absorbs the carried amount in `f32`: room is
    // positive, the addition rounds away.
    let dense = neighbour(&sim, id, Direction::E);
    sim.world.set_food_type(dense, T0, max - max * f32::EPSILON);
    sim.world
        .set_barrier(neighbour(&sim, id, Direction::W), true);
    sim.creatures[id]
        .carried
        .store(0, food(T0, max * f32::EPSILON * 0.1))
        .unwrap();
    let carried = sim.creatures[id].carried;

    let entries = logged(
        &mut sim,
        id,
        vec![
            place(Direction::N, 1),
            place(Direction::W, 0),
            place(Direction::N, 0),
            place(Direction::E, 0),
        ],
    );

    let outcomes: Vec<_> = entries.iter().map(|entry| entry.outcome).collect();
    assert_eq!(
        outcomes,
        [
            ActionOutcome::SlotEmpty,
            ActionOutcome::Blocked,
            ActionOutcome::NoRoom,
            ActionOutcome::NoRoom
        ]
    );
    assert_eq!(sim.creatures[id].carried, carried);
    assert_eq!(sim.world.food_at_type(full, T0), max);
    assert_eq!(row(&sim, MaterialFlow::FoodPlaced, T0), 0.0);
    let totals = &sim.stats.carrying.place;
    assert_eq!(
        (totals.attempted, totals.applied, totals.rejected),
        (4, 0, 4)
    );
    assert_eq!(totals.by_result.get(&ActionOutcome::NoRoom), Some(&2));
}

/// The loop the feature exists for: pick up, carry across a move (paying
/// the load), set the food down and eat it from the ground.
#[test]
fn picked_food_is_carried_across_a_move_placed_and_eaten_from_the_ground() {
    let (mut sim, id) = two_type_sim(50.0);
    let source = neighbour(&sim, id, Direction::N);
    sim.world.set_food_type(source, T0, 0.5);
    run_actions(&mut sim, id, vec![pick_up(Direction::N, 0)]);

    let creature = &sim.creatures[id];
    let loaded = move_effort(
        creature.genome().body(),
        1,
        &sim.config.energy,
        creature.complexity(),
        creature.age,
    );
    let unloaded = move_effort(
        creature.genome().body(),
        0,
        &sim.config.energy,
        creature.complexity(),
        creature.age,
    );
    assert!(loaded > unloaded);
    let before_move = sim.creatures[id].energy;
    run_actions(&mut sim, id, vec![WorldAction::Move(Direction::S)]);
    assert_eq!(sim.creatures[id].position, Position::new(5, 6));
    assert_eq!(sim.creatures[id].energy, before_move - loaded);

    let cache = neighbour(&sim, id, Direction::S);
    run_actions(&mut sim, id, vec![place(Direction::S, 0)]);
    assert_eq!(sim.world.food_at_type(cache, T0), 0.5);
    assert_eq!(sim.creatures[id].carried.occupied(), 0);

    run_actions(
        &mut sim,
        id,
        vec![WorldAction::Move(Direction::S), WorldAction::eat(T0)],
    );
    assert_eq!(sim.creatures[id].position, cache);
    assert_eq!(sim.world.food_at_type(cache, T0), 0.0);
    assert_eq!(
        *sim.stats
            .eat_actions_applied_total_by_type
            .get(&T0)
            .unwrap(),
        1
    );
}

#[test]
fn a_creature_its_handling_exhausts_drops_what_it_picked_on_its_cell() {
    let (mut sim, id) = two_type_sim(0.01);
    let cell = sim.creatures[id].position;
    sim.world
        .set_food_type(neighbour(&sim, id, Direction::N), T0, 0.5);

    run_actions(&mut sim, id, vec![pick_up(Direction::N, 0)]);

    assert!(!sim.creatures.contains_key(id));
    assert_eq!(sim.stats.mortality.count(DeathCause::ActionPickUp), 1);
    assert_eq!(sim.world.food_at_type(cell, T0), 0.5);
    assert_eq!(row(&sim, MaterialFlow::FoodDeathDropped, T0), 0.5);
}

#[test]
fn a_paint_eviction_discards_carried_food() {
    let (mut sim, id) = two_type_sim(50.0);
    let cell = sim.creatures[id].position;
    sim.world
        .set_food_type(neighbour(&sim, id, Direction::N), T1, 0.5);
    run_actions(&mut sim, id, vec![pick_up(Direction::N, 0)]);

    let stats = sim.apply_paint(
        PaintTool::Barrier,
        0,
        &[PaintPoint {
            x: cell.x,
            y: cell.y,
        }],
    );

    assert_eq!(stats.creatures_removed, 1);
    assert_eq!(row(&sim, MaterialFlow::FoodRemovalDiscarded, T1), 0.5);
    assert_eq!(row(&sim, MaterialFlow::FoodDeathDropped, T1), 0.0);
    assert_eq!(sim.world.food_at_type(cell, T1), 0.0);
}

#[test]
fn a_catalog_shrink_after_a_pick_up_discards_the_retired_type() {
    let (mut sim, id) = two_type_sim(50.0);
    sim.world
        .set_food_type(neighbour(&sim, id, Direction::N), T1, 0.5);
    run_actions(&mut sim, id, vec![pick_up(Direction::N, 3)]);
    let mut shrunk = sim.config.clone();
    shrunk.world.food.types.truncate(1);
    sim.reconfigure(shrunk);
    assert_eq!(sim.creatures[id].carried.get(3), None);
    assert_eq!(row(&sim, MaterialFlow::FoodReconfigureDiscarded, T1), 0.5);
}

/// Invariant 10's conservation: per type, everything picked up is placed,
/// dropped, overflowed, discarded or still carried.
pub(super) fn assert_conserved(sim: &Simulation) {
    let carried = PopulationCensus::of(sim).food_carried_by_type();
    let flows = &sim.stats.material_flows;
    let at = |values: &[f64], i: usize| values.get(i).copied().unwrap_or(0.0);
    for i in 0..flows
        .row(MaterialFlow::FoodPickedUp)
        .len()
        .max(carried.len())
    {
        let picked = at(flows.row(MaterialFlow::FoodPickedUp), i);
        let settled = at(flows.row(MaterialFlow::FoodPlaced), i)
            + at(flows.row(MaterialFlow::FoodDeathDropped), i)
            + at(flows.row(MaterialFlow::FoodDeathDropOverflow), i)
            + at(flows.row(MaterialFlow::FoodRemovalDiscarded), i)
            + at(flows.row(MaterialFlow::FoodReconfigureDiscarded), i)
            + at(&carried, i);
        assert!(
            (picked - settled).abs() <= 1e-5 * (1.0 + picked),
            "type {i}: picked {picked}, settled {settled}"
        );
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

    /// Whatever sequence of carry acts, moves, deaths and reconfigurations
    /// runs, the material ledger conserves carried food per type.
    #[test]
    fn carried_food_is_conserved_through_acts_deaths_and_a_catalog_shrink(
        acts in proptest::collection::vec((0u8..4, 0usize..8, 0u8..4, 0.0f32..1.5), 1..40),
        dying in proptest::bool::ANY,
    ) {
        let (mut sim, a, b) = make_sim_two_creatures(50.0, 50.0);
        let mut config = sim.config.clone();
        config.world.food.types.push(FoodTypeConfig::default());
        sim.reconfigure(config);
        for (step, &(kind, d, slot, density)) in acts.iter().enumerate() {
            let id = if step % 2 == 0 { a } else { b };
            if !sim.creatures.contains_key(id) {
                continue;
            }
            let direction = Direction::ALL[d];
            if let Some(target) = sim.world.resolve_neighbor(sim.creatures[id].position, direction) {
                let type_idx = if step % 3 == 0 { T1 } else { T0 };
                sim.world.set_food_type(target, type_idx, density);
            }
            let action = match kind {
                0 => pick_up(direction, slot),
                1 => place(direction, slot),
                2 => WorldAction::Move(direction),
                _ => pick_up(direction, slot),
            };
            run_actions(&mut sim, id, vec![action]);
            assert_conserved(&sim);
        }
        let mut shrunk = sim.config.clone();
        shrunk.world.food.types.truncate(1);
        sim.reconfigure(shrunk);
        assert_conserved(&sim);
        for id in [a, b] {
            if sim.creatures.contains_key(id) && dying {
                sim.creatures[id].energy = 0.0;
            }
            sim.remove_creature(id);
        }
        assert_conserved(&sim);
    }
}

/// Invariant 12: each slot's code reaches its own `CarriedSlot` input
/// through the body view and the static sensor snapshot: 1 for the slot that
/// carries food, 0 for every empty one.
#[test]
fn each_carried_slot_input_reads_its_own_slots_code() {
    use crate::contracts::StaticIntrospectionKey as K;
    use crate::sensors::static_inputs::assemble_static_inputs;
    let keys = [
        K::CarriedSlot0,
        K::CarriedSlot1,
        K::CarriedSlot2,
        K::CarriedSlot3,
    ];
    for slot in 0..keys.len() {
        let (mut sim, id) = two_type_sim(50.0);
        sim.creatures[id]
            .carried
            .store(slot, food(T1, 0.5))
            .unwrap();
        let body = sim.creatures[id].sensed_body(&sim.config.energy.capacity);
        let sensed = assemble_static_inputs(&sim.world, &body, &sim.config.energy);
        let read: Vec<f32> = keys.iter().map(|key| sensed.resolve_static(key)).collect();
        let mut expected = vec![0.0; keys.len()];
        expected[slot] = 1.0;
        assert_eq!(read, expected, "slot {slot}");
    }
}
