//! Characterization of the body rules (T26.F01): the energy cap at the three
//! credit sites, the uncapped birth, the move charge and a birth's body
//! supply. Each assertion pins main's behavior before the refactor, so a
//! moved booking or draw is a defect.

use crate::creature::action_log::ActionType;
use rand::SeedableRng;
use slotmap::SlotMap;

use super::{apply_typed_eat, move_effort, resolve};
use super::{PredationActionResult, ReproductionActionResult};
use crate::config::{OrdinaryFoodTypeId, SimulationConfig};
use crate::contracts::{ActionOutcome, CreatureId, Direction, Position, WorldAction};
use crate::creature::founder::v3alpha1_founder_genome;
use crate::creature::state::CreatureState;
use crate::genome::body::{BodyGenome, MemoryMask, MemoryMasks, Phenotype};
use crate::kernel::WorldState;
use crate::ledger::{DeathCause, EnergyFlows};
use crate::simulation::simulation::Simulation;
use crate::simulation::tick::{reproduce_now, steal_now};

fn config() -> SimulationConfig {
    let mut cfg = SimulationConfig::default();
    cfg.world.width = 10;
    cfg.world.height = 10;
    cfg.world.food.growth_rate = 0.0;
    // Births are delivered at conception (T03.F12 rate 0.0).
    cfg.energy.lifecycle.gestation_ticks_per_founder_genome = 0.0;
    cfg
}

/// A simulation holding one founder-phenotype creature per `(position, energy)`.
fn sim_with(creatures_at: &[(Position, f32)]) -> (Simulation, Vec<CreatureId>) {
    let cfg = config();
    let mut world = WorldState::new(cfg.world.width, cfg.world.height, cfg.world.edge_mode);
    world.reconfigure_food(cfg.world.food.clone());
    let mut creatures: SlotMap<CreatureId, CreatureState> = SlotMap::with_key();
    let mut ids = Vec::new();
    for &(position, energy) in creatures_at {
        let id = creatures.insert_with_key(|id| {
            {
                let mut founder = crate::creature::birth::Zygote::founder(
                    v3alpha1_founder_genome().with_body(crate::creature::founder::founder_body(
                        3,
                        77,
                        &crate::config::SimulationConfig::default(),
                    )),
                    0,
                )
                .born_at(id, position, energy);
                // A fixture keeps its requested energy past the body cap.
                founder.energy = energy;
                founder
            }
        });
        world.place_creature(position, id);
        ids.push(id);
    }
    (Simulation::new(world, creatures, 0, cfg, 42), ids)
}

/// Exact applied debit, as the accounting books it.
fn debit(before: f32, after: f32) -> f64 {
    f64::from(before) - f64::from(after)
}

// ── eat ──────────────────────────────────────────────────────────────────────

/// One eat of 0.5 food of type 0 at `reward` per unit by a creature at
/// `energy`; returns the creature and the flows the eat booked.
fn eat_once(energy: f32, reward: f32) -> (Simulation, CreatureId, EnergyFlows) {
    let pos = Position::new(3, 3);
    let (mut sim, ids) = sim_with(&[(pos, energy)]);
    let id = ids[0];
    sim.config.world.food.types[0].energy_per_unit = Some(reward);
    sim.world
        .set_food_type(pos, OrdinaryFoodTypeId::new(0), 0.5);
    let mut flows = EnergyFlows::default();
    let eaten = apply_typed_eat(
        &mut sim.creatures[id],
        &mut sim.world,
        &sim.config,
        OrdinaryFoodTypeId::new(0),
        0.0,
        &mut flows,
    );
    assert!(eaten.amount > 0.0, "the fixture eat must consume food");
    (sim, id, flows)
}

fn eat_effort(sim: &Simulation, id: CreatureId) -> f32 {
    let creature = &sim.creatures[id];
    sim.config.energy.action_effort(
        sim.config.energy.costs.eat_cost,
        creature.complexity(),
        creature.age,
    )
}

#[test]
fn eat_caps_a_credit_above_the_maximum_and_books_the_excess() {
    let (sim, id, flows) = eat_once(195.0, 40.0);
    let max = sim.creatures[id].energy_cap();
    let credited = 195.0_f32 + 0.5 * 40.0;
    assert_eq!(flows.food_intake_by_type[0], debit(credited, 195.0));
    assert_eq!(flows.maximum_energy_clamp_loss, debit(credited, max));
    assert_eq!(flows.zero_floor_credit, 0.0);
    let effort = eat_effort(&sim, id);
    assert_eq!(sim.creatures[id].energy, max - effort);
}

#[test]
fn eat_floors_a_negative_credit_to_zero_and_books_the_floor() {
    let (sim, id, flows) = eat_once(10.0, -100.0);
    let credited = 10.0_f32 + 0.5 * -100.0;
    assert_eq!(flows.maximum_energy_clamp_loss, 0.0);
    assert_eq!(flows.zero_floor_credit, debit(0.0, credited));
    assert_eq!(flows.food_intake_by_type[0], debit(credited, 10.0));
    let effort = eat_effort(&sim, id);
    assert_eq!(sim.creatures[id].energy, 0.0 - effort);
    // Observed once, after the floor: the creature crossed zero at the eat.
    assert_eq!(
        sim.creatures[id].pending_death_cause,
        Some(DeathCause::ActionEat)
    );
}

#[test]
fn eat_caps_a_positive_infinite_credit() {
    let (sim, id, flows) = eat_once(10.0, f32::INFINITY);
    let max = sim.creatures[id].energy_cap();
    assert_eq!(flows.food_intake_by_type[0], f64::INFINITY);
    assert_eq!(flows.maximum_energy_clamp_loss, f64::INFINITY);
    assert_eq!(flows.zero_floor_credit, 0.0);
    assert_eq!(sim.creatures[id].energy, max - eat_effort(&sim, id));
    assert_eq!(sim.creatures[id].pending_death_cause, None);
}

#[test]
fn eat_floors_a_negative_infinite_credit_to_zero() {
    let (sim, id, flows) = eat_once(10.0, f32::NEG_INFINITY);
    assert_eq!(flows.food_intake_by_type[0], f64::NEG_INFINITY);
    assert_eq!(flows.maximum_energy_clamp_loss, 0.0);
    assert_eq!(flows.zero_floor_credit, f64::INFINITY);
    assert_eq!(sim.creatures[id].energy, 0.0 - eat_effort(&sim, id));
    assert_eq!(
        sim.creatures[id].pending_death_cause,
        Some(DeathCause::ActionEat)
    );
}

#[test]
fn eat_leaves_a_nan_credit_nan_and_books_neither_bound() {
    let (sim, id, flows) = eat_once(10.0, f32::NAN);
    assert!(flows.food_intake_by_type[0].is_nan());
    assert_eq!(flows.maximum_energy_clamp_loss, 0.0);
    assert_eq!(flows.zero_floor_credit, 0.0);
    assert!(sim.creatures[id].energy.is_nan());
}

#[test]
fn eat_leaves_a_nan_energy_nan() {
    let (sim, id, flows) = eat_once(f32::NAN, 5.0);
    assert!(flows.food_intake_by_type[0].is_nan());
    assert_eq!(flows.maximum_energy_clamp_loss, 0.0);
    assert_eq!(flows.zero_floor_credit, 0.0);
    assert!(sim.creatures[id].energy.is_nan());
}

/// Equal as stored values: the same number, or both `NaN`.
fn same_f32(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn same_f64(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

proptest::proptest! {
    /// For every starting energy and reward, finite or not, the eat's floor
    /// and cap give the energy and bookings of `clamp(0.0, max_energy)`
    /// with `max(0.0)` bookings, the form it replaced.
    #[test]
    fn eat_floor_and_cap_equal_the_clamp_form(
        energy in proptest::num::f32::ANY,
        reward in proptest::num::f32::ANY,
    ) {
        let (sim, id, flows) = eat_once(energy, reward);
        let max = sim.creatures[id].energy_cap();
        let credited = energy + 0.5 * reward;
        let clamped = credited.clamp(0.0, max);
        proptest::prop_assert!(same_f32(sim.creatures[id].energy, clamped - eat_effort(&sim, id)));
        proptest::prop_assert!(same_f64(
            flows.maximum_energy_clamp_loss,
            debit(credited, clamped).max(0.0)
        ));
        proptest::prop_assert!(same_f64(flows.zero_floor_credit, debit(clamped, credited).max(0.0)));
        proptest::prop_assert!(same_f64(flows.food_intake_by_type[0], debit(credited, energy)));
    }
}

// ── predation ────────────────────────────────────────────────────────────────

/// Attacker at 195 north-adjacent to a victim at `victim_energy`, stealing at
/// effort modifier `effort` (intensity `min(1, 0.2 × effort)`) with no rate
/// cost and a kill bonus of 1 per complexity unit.
fn steal(victim_energy: f32, effort: f32) -> (Simulation, CreatureId, PredationActionResult, f32) {
    let (mut sim, ids) = sim_with(&[
        (Position::new(5, 5), 195.0),
        (Position::new(5, 4), victim_energy),
    ]);
    sim.config.exchange.effort_rate = 0.0;
    sim.config.predation.kill_complexity_bonus_multiplier = 1.0;
    let attacker = &sim.creatures[ids[0]];
    let charge = sim
        .config
        .energy
        .action_effort(0.0, attacker.complexity(), attacker.age);
    let outcome = steal_now(ids[0], &mut sim, Direction::N, effort)
        .result
        .outcome;
    let result = PredationActionResult::from_outcome(outcome).expect("a steal key");
    (sim, ids[0], result, 195.0 - charge)
}

#[test]
fn predation_observes_the_full_transfer_before_capping_it() {
    let (sim, attacker, result, after_effort) = steal(50.0, 1.0);
    assert_eq!(result, PredationActionResult::Transferred);
    let max = sim.creatures[attacker].energy_cap();
    let transferred = after_effort + 10.0;
    assert!(transferred > max, "the fixture must put the cap in play");
    let flows = &sim.stats.energy_flows;
    // The signed reverse of the attacker's observed debit: the whole steal.
    assert_eq!(
        flows.predation_attacker_credit,
        -debit(after_effort, transferred)
    );
    assert_eq!(flows.maximum_energy_clamp_loss, debit(transferred, max));
    assert_eq!(flows.predation_kill_bonus_credit, 0.0);
    assert_eq!(sim.creatures[attacker].energy, max);
}

#[test]
fn predation_caps_after_the_transfer_and_again_after_the_kill_bonus() {
    let (sim, attacker, result, after_effort) = steal(10.0, 5.0);
    assert_eq!(result, PredationActionResult::TransferredAndKilled);
    let max = sim.creatures[attacker].energy_cap();
    let transferred = after_effort + 10.0;
    assert!(
        transferred > max,
        "the fixture must put the first cap in play"
    );
    let bonus = sim.creatures[attacker].complexity() as f32;
    assert!(bonus > 0.0, "the fixture must award a kill bonus");
    let flows = &sim.stats.energy_flows;
    assert_eq!(
        flows.predation_attacker_credit,
        -debit(after_effort, transferred)
    );
    assert_eq!(flows.predation_kill_bonus_credit, -debit(max, max + bonus));
    assert_eq!(
        flows.maximum_energy_clamp_loss,
        debit(transferred, max) + debit(max + bonus, max)
    );
    assert_eq!(sim.creatures[attacker].energy, max);
}

#[test]
fn predation_under_the_cap_books_no_clamp_loss() {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 50.0), (Position::new(5, 4), 50.0)]);
    sim.config.exchange.effort_rate = 0.0;
    let result = steal_now(ids[0], &mut sim, Direction::N, 1.0).result;
    assert_eq!(result.outcome, ActionOutcome::Success);
    assert_eq!(sim.stats.energy_flows.maximum_energy_clamp_loss, 0.0);
}

// ── birth ────────────────────────────────────────────────────────────────────

/// T26.F02 invariant 7's required fixture: a parent at the reference (200)
/// delivers a litter of 100 to a child of capacity 50. Every capacity, drawn
/// or not, lands on 50 in a `[50, 50]` range, so the child is built with 100,
/// capped to 50, and the overflow and the credit book 50 each; the parent's
/// debit is their sum, exactly.
#[test]
fn a_litter_above_the_childs_capacity_is_capped_and_the_overflow_booked() {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 200.0)]);
    let parent = ids[0];
    sim.config.energy.lifecycle.max_energy = 50.0;
    sim.creatures[parent].age = sim.config.energy.lifecycle.min_reproduce_age;
    assert_eq!(sim.creatures[parent].genome().body().capacity(), 200.0);
    let mut rng = rand::rngs::SmallRng::seed_from_u64(5);
    let result = reproduce_now(parent, &mut sim, Direction::N, 0.75, &mut rng);
    assert_eq!(result, ReproductionActionResult::Conceived);
    let child = sim
        .creatures
        .values()
        .find(|creature| creature.id != parent)
        .expect("one child");
    assert_eq!(child.genome().body().capacity(), 50.0);
    assert_eq!(child.energy, 50.0);
    let flows = &sim.stats.energy_flows;
    assert_eq!(flows.parental_transfer_debit, 100.0);
    assert_eq!(flows.offspring_capacity_overflow, 50.0);
    assert_eq!(flows.offspring_energy_credit, 50.0);
    assert_eq!(flows.maximum_energy_clamp_loss, 0.0);
}

/// Every newborn's capacity is clamped to the range in force at its birth
/// (T26.F02 invariant 2): after a live patch lowers `max_energy` to 100, the
/// next unmutated newborn of a 200 parent is born at 100 while the parent
/// keeps 200, and the cap holds each body at its own capacity.
#[test]
fn a_lowered_range_clamps_the_next_unmutated_newborn_but_not_its_parent() {
    let (mut sim, ids) = sim_with(&[(Position::new(2, 2), 200.0), (Position::new(7, 7), 200.0)]);
    let (early, late) = (ids[0], ids[1]);
    sim.config.mutation.disable_supply();
    for &id in &ids {
        sim.creatures[id].age = sim.config.energy.lifecycle.min_reproduce_age;
    }
    let mut rng = rand::rngs::SmallRng::seed_from_u64(5);
    let mut known = ids.clone();
    let mut deliver = |sim: &mut Simulation, parent: CreatureId| {
        let result = reproduce_now(parent, sim, Direction::N, 0.5, &mut rng);
        assert_eq!(result, ReproductionActionResult::Conceived);
        let newborn = sim
            .creatures
            .keys()
            .find(|id| !known.contains(id))
            .expect("one newborn");
        known.push(newborn);
        newborn
    };
    let first = deliver(&mut sim, early);
    assert_eq!(sim.creatures[first].genome().body().capacity(), 200.0);

    sim.config.energy.lifecycle.max_energy = 100.0;
    let newborn = deliver(&mut sim, late);
    assert_eq!(sim.creatures[newborn].genome().body().capacity(), 100.0);
    assert_eq!(sim.creatures[late].genome().body().capacity(), 200.0);

    for (id, cap) in [(late, 200.0), (newborn, 100.0)] {
        sim.creatures[id].energy = 1_000.0;
        assert_eq!(sim.creatures[id].cap_energy(), debit(1_000.0, cap));
        assert_eq!(sim.creatures[id].energy, cap);
    }
}

/// A litter within the child's capacity is credited whole: no overflow.
#[test]
fn a_litter_within_the_childs_capacity_books_no_overflow() {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 80.0)]);
    let parent = ids[0];
    sim.creatures[parent].age = sim.config.energy.lifecycle.min_reproduce_age;
    let mut rng = rand::rngs::SmallRng::seed_from_u64(5);
    let result = reproduce_now(parent, &mut sim, Direction::N, 0.5, &mut rng);
    assert_eq!(result, ReproductionActionResult::Conceived);
    let flows = &sim.stats.energy_flows;
    assert_eq!(flows.offspring_capacity_overflow, 0.0);
    assert_eq!(flows.offspring_energy_credit, flows.parental_transfer_debit);
}

// ── capacity ─────────────────────────────────────────────────────────────────

/// The three credit sites cap at the body's own capacity, not at
/// `max_energy`: a body of 50 eating from 45 stops at 50.
#[test]
fn eat_caps_at_the_bodys_own_capacity() {
    let pos = Position::new(3, 3);
    let (mut sim, ids) = sim_with(&[(pos, 45.0)]);
    let id = ids[0];
    sim.creatures[id] =
        crate::creature::birth::Zygote::reborn(&sim.creatures[id], |body| body.with_capacity(50.0));
    sim.config.world.food.types[0].energy_per_unit = Some(40.0);
    sim.world
        .set_food_type(pos, OrdinaryFoodTypeId::new(0), 0.5);
    let mut flows = EnergyFlows {
        food_intake_by_type: vec![0.0; sim.config.world.food.types.len()],
        ..EnergyFlows::default()
    };
    let eaten = apply_typed_eat(
        &mut sim.creatures[id],
        &mut sim.world,
        &sim.config,
        OrdinaryFoodTypeId::new(0),
        0.0,
        &mut flows,
    );
    assert!(eaten.amount > 0.0);
    assert_eq!(flows.maximum_energy_clamp_loss, debit(65.0, 50.0));
    assert_eq!(sim.creatures[id].energy, 50.0 - eat_effort(&sim, id));
}

/// The load term (T28.F01): no carried slot leaves the move base as it is,
/// and four slots at the default `load_per_slot` 0.05 scale it by 1.2.
#[test]
fn a_carry_load_scales_the_move_base_per_occupied_slot() {
    let (sim, ids) = sim_with(&[(Position::new(5, 5), 50.0)]);
    let creature = &sim.creatures[ids[0]];
    let energy = &sim.config.energy;
    let at = |occupied, base| {
        (
            move_effort(
                creature.genome().body(),
                occupied,
                energy,
                creature.complexity(),
                creature.age,
            ),
            energy.action_effort(base, creature.complexity(), creature.age),
        )
    };
    let (empty, unloaded) = at(0, energy.costs.move_cost);
    assert_eq!(empty, unloaded);
    let (full, loaded) = at(4, energy.costs.move_cost * (1.0 + 0.05 * 4.0));
    assert_eq!(full, loaded);
    assert!(full > empty);
}

/// A body away from the reference scales the move base by its move factor
/// before the multipliers: at β = 0.5 a body of 800 pays 2.5× the base.
#[test]
fn a_large_body_pays_its_move_factor_on_the_move_base() {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 50.0)]);
    let id = ids[0];
    sim.creatures[id] = crate::creature::birth::Zygote::reborn(&sim.creatures[id], |body| {
        body.with_capacity(800.0)
    });
    sim.config.energy.capacity.move_cost_slope = 0.5;
    let creature = &sim.creatures[id];
    let expected = sim.config.energy.action_effort(
        sim.config.energy.costs.move_cost * 2.5,
        creature.complexity(),
        creature.age,
    );
    assert_eq!(
        move_effort(
            creature.genome().body(),
            0,
            &sim.config.energy,
            creature.complexity(),
            creature.age
        ),
        expected
    );
}

proptest::proptest! {
    /// Over the normalized ranges (`reference` up to 2^24, `min` down to 1,
    /// β up to 1) the move effort is positive, never below the NoOp effort,
    /// and at the reference exactly today's effort.
    #[test]
    fn move_effort_is_floored_positive_and_neutral_at_the_reference(
        reference in proptest::sample::select(vec![1.0f32, 50.0, 200.0, 16_777_216.0]),
        share in 0.0f32..=1.0,
        slope in 0.0f32..=1.0,
        move_cost in 0.0f32..=10.0,
        age in 0u64..=2_000,
    ) {
        let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 50.0)]);
        let id = ids[0];
        let energy = &mut sim.config.energy;
        energy.capacity.reference = reference;
        energy.capacity.min = 1.0;
        energy.capacity.move_cost_slope = slope;
        energy.costs.move_cost = move_cost;
        energy.lifecycle.max_energy = reference * 4.0;
        let creature = &mut sim.creatures[id];
        *creature = crate::creature::birth::Zygote::reborn(creature, |body| {
            body.with_capacity(1.0 + share * (reference * 4.0 - 1.0))
        });
        creature.age = age;
        let effort = move_effort(creature.genome().body(), 0, &sim.config.energy, creature.complexity(), creature.age);
        let noop = sim.config.energy.action_effort(
            sim.config.energy.costs.noop_cost,
            creature.complexity(),
            creature.age,
        );
        proptest::prop_assert!(effort > 0.0);
        proptest::prop_assert!(effort >= noop);
        *creature = crate::creature::birth::Zygote::reborn(creature, |body| body.with_capacity(reference));
        creature.age = age;
        let today = sim.config.energy.action_effort(
            move_cost,
            creature.complexity(),
            creature.age,
        );
        proptest::prop_assert_eq!(
            move_effort(creature.genome().body(), 0, &sim.config.energy, creature.complexity(), creature.age).to_bits(),
            today.to_bits()
        );
    }
}

// ── move ─────────────────────────────────────────────────────────────────────

/// One move north from (5, 5); returns the outcome, the move effort the
/// rule names, the energy before, and the creature's state after.
fn move_once(blocked: bool) -> (bool, f32, Simulation, CreatureId) {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 50.0)]);
    let id = ids[0];
    sim.creatures[id].age = 300;
    if blocked {
        sim.world.set_barrier(Position::new(5, 4), true);
    }
    let creature = &sim.creatures[id];
    let effort = sim.config.energy.action_effort(
        sim.config.energy.costs.move_cost,
        creature.complexity(),
        creature.age,
    );
    let applied = resolve(
        &mut sim.action_inputs(),
        id,
        &WorldAction::Move(Direction::N),
    );
    let moved = applied.result.outcome == ActionOutcome::Success;
    (moved, effort, sim, id)
}

#[test]
fn a_successful_move_charges_the_move_effort() {
    let (moved, effort, sim, id) = move_once(false);
    assert!(moved);
    assert_eq!(sim.creatures[id].energy, 50.0 - effort);
    let flows = &sim.stats.energy_flows;
    assert_eq!(
        flows.action_charges[ActionType::Move],
        debit(50.0, 50.0 - effort)
    );
    assert_eq!(flows.failed_action_effort[ActionType::Move], 0.0);
}

#[test]
fn a_blocked_move_charges_the_move_effort_as_failed() {
    let (moved, effort, sim, id) = move_once(true);
    assert!(!moved);
    assert_eq!(sim.creatures[id].energy, 50.0 - effort);
    let flows = &sim.stats.energy_flows;
    assert_eq!(
        flows.action_charges[ActionType::Move],
        debit(50.0, 50.0 - effort)
    );
    assert_eq!(
        flows.failed_action_effort[ActionType::Move],
        debit(50.0, 50.0 - effort)
    );
}

// ── inheritance ──────────────────────────────────────────────────────────────

/// The parent body every fixture creature carries.
fn parent_body() -> BodyGenome {
    crate::creature::founder::founder_body(3, 77, &crate::config::SimulationConfig::default())
}

/// A birth from a founder whose genome mutates (`per_unit_rate`) with
/// colour switch and flip chances that make every colour draw count.
/// Returns the child's body and lineage.
fn child_body(per_unit_rate: f64, seed: u64) -> (BodyGenome, u32) {
    let (mut sim, ids) = sim_with(&[(Position::new(5, 5), 80.0)]);
    let parent = ids[0];
    sim.config.mutation.per_unit_rate = per_unit_rate;
    sim.config.mutation.body_per_unit_rate = per_unit_rate;
    sim.config.mutation.phenotype.channel_change_chance = 0.5;
    sim.config.mutation.phenotype.polarity_flip_chance = 0.5;
    sim.creatures[parent].age = sim.config.energy.lifecycle.min_reproduce_age;
    let mut rng = rand::rngs::SmallRng::seed_from_u64(seed);
    let result = reproduce_now(parent, &mut sim, Direction::N, 0.5, &mut rng);
    assert_eq!(result, ReproductionActionResult::Conceived);
    let child = sim
        .creatures
        .values()
        .find(|creature| creature.id != parent)
        .expect("one child");
    (*child.genome().body(), child.lineage_id)
}

/// A birth's body supply (T29.F02 invariant 3): at rate 0.5 the seven body
/// units draw their events after the brain's, each on a uniformly drawn gene,
/// and the child keeps its parent's lineage. Pinned on this seed: any change
/// to a body draw, its order or its arithmetic moves the child. Re-pinned by
/// T29.F03 (seven body units, each event's gene drawn over seven). Re-pinned by
/// T28.F01 commit 2: the brain draws before the body's (kind draws `0..6`,
/// sink draws 57 / 128, field draws `0..7`) move the body stream; T27.F02's
/// 136-sink catalog and 40-opcode sampler leave this child unmoved.
/// Re-pinned by T31.F02: the 34-operator Graph catalog at weight 77 moves
/// the brain's operator draws before the body's.
#[test]
fn a_mutated_birth_applies_the_body_supply() {
    let parent = parent_body();
    let (child, lineage) = child_body(0.5, 7);
    assert_eq!(lineage, 0);
    assert_ne!(child, parent);
    assert_eq!(
        child,
        BodyGenome::new(
            Phenotype::new(
                [255, 0, 91, 92, 138, 138],
                2,
                [false, true, false, true, true, true]
            )
            .unwrap(),
            3_756_156_060,
            173.400_07,
            0.175_722_87,
            0.2,
            MemoryMasks {
                provisioning: MemoryMask::from_bits(64_511),
                uptake: MemoryMask::ALL,
            }
        )
    );
}

#[test]
fn an_unmutated_birth_copies_the_parent_body() {
    assert_eq!(child_body(0.0, 7), (parent_body(), 0));
}
