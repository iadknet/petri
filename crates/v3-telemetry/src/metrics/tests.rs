use std::collections::{BTreeMap, BTreeSet};
use v3_core::creature::action_log::ActionType;

use proptest::prelude::*;
use prost::Message as _;
use v3_core::config::OrdinaryFoodTypeId;
use v3_core::contracts::{ActionOutcome, WorldInputKey};
use v3_core::mutation::{
    BirthEdgeClass, MutationAddedNodeInputClass, MutationDomain, MutationOperator,
    MutationOperatorFunnel, MutationSkipReason,
};
use v3_core::neighborhood::sensor_census::SensorUseRow;
use v3_core::simulation::actions::{
    BarrierReaderState, MoveBlockedCause, PredationActionResult, ReproductionActionResult,
    ReproductionInvalidTargetCause,
};

use super::*;
use crate::testing::{decode_metrics, MetricKind, PointValue, ReceivedSnapshot};

const MS: Duration = Duration::from_millis(1);

/// `creature` born again from its genome carrying capacity `capacity` (a
/// body changes only by a birth, T29.F02), holding the same energy.
fn with_capacity(
    creature: &v3_core::creature::state::CreatureState,
    capacity: f32,
) -> v3_core::creature::state::CreatureState {
    let body = creature.genome().body().with_capacity(capacity);
    let place = v3_core::creature::birth::BirthPlace {
        position: creature.position,
        heading: creature.heading,
        energy: creature.energy,
    };
    let mut reborn = v3_core::creature::birth::Zygote::founder(
        creature.genome().clone().with_body(body),
        creature.lineage_id,
    )
    .finalize(creature.id, place)
    .creature;
    reborn.energy = creature.energy;
    reborn
}

/// A 16x16 world seeded with three creatures.
fn three_creatures() -> Simulation {
    let mut config = v3_core::config::SimulationConfig::default();
    config.world.width = 16;
    config.world.height = 16;
    config.population.initial_creatures = 3;
    v3_core::simulation::seed_simulation(config, 5)
}

#[test]
fn the_census_mean_capacity_is_the_living_population_mean_and_zero_at_extinction() {
    let mut sim = three_creatures();
    for (creature, capacity) in sim.creatures.values_mut().zip([40.0, 60.0, 110.0]) {
        *creature = with_capacity(creature, capacity);
    }

    let census = Census::of(&sim);
    sim.creatures.clear();
    let extinct = Census::of(&sim);

    assert_eq!(census.population, 3);
    assert!((census.mean_capacity - 70.0).abs() < 1e-9);
    assert_eq!(extinct.mean_capacity, 0.0);
}

/// The census carries the readers' mean energy and mean capacity uncast:
/// energies whose `f32` sum would round keep their `f64` mean, and
/// capacities whose `f64` sum depends on order (2^53 + 1 rounds to 2^53, so
/// creature order `[2^53, 1, 1]` sums to 2^53 while sorted order sums to
/// 2^53 + 2) keep the sorted distribution's mean. Exact equality: the
/// census reads the one definition, it computes nothing.
#[test]
fn the_census_means_are_the_readers_definitions_uncast_and_zero_at_extinction() {
    let mut sim = three_creatures();
    for ((creature, energy), capacity) in sim
        .creatures
        .values_mut()
        .zip([16_777_216.0_f32, 1.0, 1.0])
        .zip([9_007_199_254_740_992.0_f32, 1.0, 1.0])
    {
        *creature = with_capacity(creature, capacity);
        creature.energy = energy;
    }

    let census = Census::of(&sim);
    let mean_energy = v3_core::neighborhood::population::PopulationCensus::of(&sim)
        .mean_energy()
        .expect("a living population");
    let capacity = capacity_distribution(&sim).expect("a living population");
    let creature_order = sim
        .creatures
        .values()
        .map(|creature| f64::from(creature.genome().body().capacity()))
        .sum::<f64>()
        / 3.0;
    sim.creatures.clear();
    let extinct = Census::of(&sim);

    assert_eq!(census.mean_energy.to_bits(), mean_energy.to_bits());
    assert_eq!(census.mean_capacity.to_bits(), capacity.mean.to_bits());
    assert_ne!(census.mean_capacity.to_bits(), creature_order.to_bits());
    assert_eq!(extinct.mean_energy.to_bits(), 0.0_f64.to_bits());
    assert_eq!(extinct.mean_capacity.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn an_interval_snapshot_waits_for_the_interval_since_the_last_one_or_the_start() {
    let start = Instant::now();
    let interval = 100 * MS;
    let due_at = |last, tick, after| {
        due(
            Trigger::Interval,
            last,
            start,
            tick,
            start + after,
            interval,
        )
    };
    assert!(!due_at(None, 1, 99 * MS));
    assert!(due_at(None, 1, 100 * MS));
    let last = Some(Taken {
        tick: 1,
        at: start + 100 * MS,
    });
    assert!(!due_at(last, 2, 199 * MS));
    assert!(due_at(last, 2, 200 * MS));
    assert!(!due_at(last, 1, 900 * MS), "one snapshot per tick");
}

#[test]
fn a_transition_snapshot_needs_a_new_tick_and_10_ms_since_the_last_one() {
    let start = Instant::now();
    let interval = 1_000 * MS;
    let due_at = |last, tick, after| {
        due(
            Trigger::Transition,
            last,
            start,
            tick,
            start + after,
            interval,
        )
    };
    assert!(due_at(None, 0, Duration::ZERO), "a run's first snapshot");
    let last = Some(Taken {
        tick: 4,
        at: start + 50 * MS,
    });
    assert!(
        !due_at(last, 4, 500 * MS),
        "a second transition at one tick"
    );
    assert!(!due_at(last, 5, 59 * MS));
    assert!(due_at(last, 5, 60 * MS));
}

#[test]
fn a_run_end_snapshot_is_taken_unless_its_tick_has_one() {
    let start = Instant::now();
    let last = Some(Taken { tick: 9, at: start });
    assert!(due(Trigger::RunEnd, last, start, 10, start, 1_000 * MS));
    assert!(!due(Trigger::RunEnd, last, start, 9, start, 1_000 * MS));
    assert!(due(Trigger::RunEnd, None, start, 0, start, 1_000 * MS));
}

proptest! {
    #[test]
    fn a_stamp_is_the_later_of_capture_and_previous_plus_1_ms(
        now in 0_u64..u64::MAX / 2,
        previous in proptest::option::of(0_u64..u64::MAX / 2),
    ) {
        let stamped = stamp(now, previous);
        prop_assert!(stamped >= now);
        if let Some(previous) = previous {
            prop_assert!(stamped >= previous + STAMP_STEP_NS);
            prop_assert!(stamped == now || stamped == previous + STAMP_STEP_NS);
        } else {
            prop_assert_eq!(stamped, now);
        }
    }
}

/// A `SimStats` with every map key populated: two food types, every enum
/// key once, each `WorldInputKey` of both food types once.
fn populated() -> SimStats {
    let mut s = SimStats::default();
    let types = [OrdinaryFoodTypeId::new(0), OrdinaryFoodTypeId::new(1)];
    let skip = [
        MutationSkipReason::ParseabilityViolation,
        MutationSkipReason::NumericProposalRejected,
        MutationSkipReason::NoApplicableTarget,
        MutationSkipReason::GraphInvariantViolation,
    ];
    let classes = [
        MutationAddedNodeInputClass::None,
        MutationAddedNodeInputClass::Food,
        MutationAddedNodeInputClass::Neighbor,
        MutationAddedNodeInputClass::Barrier,
        MutationAddedNodeInputClass::Occupancy,
        MutationAddedNodeInputClass::Introspection,
        MutationAddedNodeInputClass::Upstream,
        MutationAddedNodeInputClass::ActionQueue,
        MutationAddedNodeInputClass::Decision,
    ];
    let readers = [
        BarrierReaderState::HasBarrierReader,
        BarrierReaderState::NoBarrierReader,
    ];
    for cause in DeathCause::ALL {
        s.mortality.record(cause);
    }
    for class in CognitiveClass::ALL {
        s.reproductive_success_by_cognitive_class
            .record(class, 2, 30);
    }
    s.birth_parent_age.record(BirthOrder::First, 40);
    s.birth_parent_age.record(BirthOrder::Later, 120);
    s.birth_parent_age.record(BirthOrder::Later, 20_000);
    s.energy_flows.food_intake_by_type = vec![1.5, 2.5];
    s.energy_flows.action_charges[ActionType::Move] = -3.25;
    s.phase_wall_clock.cognition = Duration::from_millis(1_500);
    for domain in MutationDomain::all() {
        s.mutation_events_attempted_total_by_domain
            .insert(domain, 1);
        s.mutation_events_applied_total_by_domain.insert(domain, 1);
    }
    for reason in skip {
        s.mutation_events_skipped_by_reason.insert(reason, 1);
    }
    let inputs = WorldInputKey::universe(types);
    for operator in MutationOperator::ALL {
        s.mutation_events_attempted_total_by_operator
            .insert(operator, 1);
        s.mutation_events_applied_total_by_operator
            .insert(operator, 1);
        s.mutation_events_skipped_total_by_operator
            .insert(operator, 1);
        s.mutation_operator_funnel_total_by_operator
            .insert(operator, MutationOperatorFunnel::default());
        s.mutation_skip_reasons_total_by_operator
            .insert(operator, skip.iter().map(|reason| (*reason, 1)).collect());
        s.mutation_added_node_input_classes_total_by_operator
            .insert(operator, classes.iter().map(|class| (*class, 1)).collect());
        s.mutation_added_node_world_inputs_total_by_operator
            .insert(operator, inputs.iter().map(|input| (*input, 1)).collect());
        s.mutation_value_totals_by_operator
            .insert(operator, MutationValueTotals::default());
    }
    s.mutation_attribute_changes_total_by_broadcast = [3, 1];
    for class in BirthEdgeClass::ALL {
        s.mutation_value_totals_by_birth_edge_class
            .insert(class, MutationValueTotals::default());
    }
    for result in [
        ReproductionActionResult::Conceived,
        ReproductionActionResult::RejectedInvalidTarget,
        ReproductionActionResult::RejectedAgeConstraints,
        ReproductionActionResult::RejectedEnergyConstraints,
        ReproductionActionResult::RejectedPopulationCap,
    ] {
        s.reproduction_actions_rejected_by_reason.insert(result, 1);
    }
    for cause in [
        ReproductionInvalidTargetCause::Barrier,
        ReproductionInvalidTargetCause::Occupied,
        ReproductionInvalidTargetCause::OutOfBounds,
        ReproductionInvalidTargetCause::Contention,
    ] {
        s.reproduction_actions_rejected_invalid_target_total_by_cause
            .insert(cause, 1);
    }
    for reader in readers {
        for map in [
            &mut s.reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state,
            &mut s.move_actions_blocked_avoidable_total_by_reader_state,
            &mut s.move_attempts_with_barrier_neighbor_total_by_reader_state,
            &mut s.move_blocked_barrier_with_barrier_neighbor_total_by_reader_state,
            &mut s.reproduction_attempts_with_barrier_neighbor_total_by_reader_state,
            &mut s.reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state,
        ] {
            map.insert(reader, 1);
        }
    }
    for food in types {
        s.eat_actions_applied_total_by_type.insert(food, 1);
        s.eat_actions_failed_total_by_type.insert(food, 1);
        s.eat_actions_partial_total_by_type.insert(food, 1);
    }
    for cause in [
        MoveBlockedCause::Barrier,
        MoveBlockedCause::Occupied,
        MoveBlockedCause::OutOfBounds,
    ] {
        s.move_actions_blocked_total_by_cause.insert(cause, 1);
    }
    for result in PredationActionResult::ALL {
        s.predation_actions_by_result.insert(result, 1);
    }
    for result in v3_core::simulation::actions::GiveActionResult::ALL {
        s.give_actions_by_result.insert(result, 1);
    }
    for (slot, outcome) in PICK_UP_RESULTS.into_iter().enumerate() {
        s.carrying.pick_up.record(outcome, slot as u8);
    }
    for (slot, outcome) in PLACE_RESULTS.into_iter().enumerate() {
        s.carrying.place.record(outcome, slot as u8);
    }
    s.material_flows.grow_to(2);
    s.material_flows.book_barrier(BarrierFlow::Dug);
    s.material_flows.book_barrier(BarrierFlow::Dug);
    s.material_flows.book_barrier(BarrierFlow::Built);
    s.last_tick_food_total_density_by_type = vec![0.5, 0.25];
    s.last_tick_food_grazing_modifier_mean_by_type = vec![1.0, 1.0];
    s.last_tick_food_grazed_cell_share_by_type = vec![0.0, 0.0];
    s
}

/// The outcomes a pick-up and a place can end in (T28.F01).
const PICK_UP_RESULTS: [ActionOutcome; 4] = [
    ActionOutcome::Success,
    ActionOutcome::SlotOccupied,
    ActionOutcome::Blocked,
    ActionOutcome::NoFood,
];
const PLACE_RESULTS: [ActionOutcome; 4] = [
    ActionOutcome::Success,
    ActionOutcome::SlotEmpty,
    ActionOutcome::Blocked,
    ActionOutcome::NoRoom,
];

fn strings<T>(keys: impl IntoIterator<Item = T>, key: impl Fn(T) -> String) -> Vec<String> {
    keys.into_iter().map(key).collect()
}
type Attribute = (&'static str, Vec<String>);
/// A family: OTel name, kind, and each attribute's expected values.
type Family = (String, MetricKind, Vec<Attribute>);

fn op() -> Attribute {
    (
        "petri.operator",
        strings(MutationOperator::ALL, |k| k.as_key().to_owned()),
    )
}

fn food() -> Attribute {
    ("petri.food_type", vec!["0".to_owned(), "1".to_owned()])
}

fn skip_reasons() -> Attribute {
    (
        "petri.skip_reason",
        strings(
            [
                "ParseabilityViolation",
                "NumericProposalRejected",
                "NoApplicableTarget",
                "GraphInvariantViolation",
            ],
            str::to_owned,
        ),
    )
}

fn reader() -> Attribute {
    (
        "petri.reader_state",
        strings(
            [
                BarrierReaderState::HasBarrierReader,
                BarrierReaderState::NoBarrierReader,
            ],
            |k| k.as_key().to_owned(),
        ),
    )
}

/// The table's families for [`populated`].
fn expected() -> Vec<Family> {
    let mut families = Vec::new();
    run_families(&mut families);
    mutation_families(&mut families);
    outcome_families(&mut families);
    tick_families(&mut families);
    families
}

fn run_families(families: &mut Vec<Family>) {
    use MetricKind::{Gauge, MonotonicSum, Sum};
    families.extend([
        ("petri.run.tick".to_owned(), Gauge, vec![]),
        ("petri.run.elapsed_seconds".to_owned(), Gauge, vec![]),
    ]);
    for field in [
        "reproduction_actions_attempted",
        "reproduction_actions_spawned",
        "reproduction_actions_rejected",
        "reproduction_actions_rejected_litter",
        "gestations_started",
        "gestations_delivered",
        "gestations_lost_parent_death",
        "gestations_lost_no_cell",
        "gestations_lost_population_cap",
        "gestation_creature_ticks",
        "mutation_events_attempted",
        "mutation_events_applied",
        "mutation_events_skipped",
        "move_actions_attempted",
        "mutation_reachable_target",
        "mutation_unreachable_target",
        "mutation_executed_target",
        "mutation_not_applicable_target",
        "graph_edges_detached",
        "bundles_removed",
        "mesh_hops",
        "vm_steps",
        "graph_relax_iters",
        "plasticity_updates",
        "plasticity_changes",
        "hebbian_updates",
        "hebbian_changes",
        "reward_modulated_updates",
        "reward_modulated_changes",
        "shared_memory_writes_changed",
        "creature_ticks",
        "mesh_dispatches_energy_exhausted",
        "pass_cap_hits",
        "passes",
        "decided_passes",
        "actions_applied",
        "predation_actions_attempted",
        "predation_actions_transferred",
        "predation_actions_rejected",
        "predation_kills",
        "give_actions_attempted",
        "give_actions_transferred",
        "give_actions_rejected",
        "pick_up_actions_attempted",
        "pick_up_actions_applied",
        "pick_up_actions_rejected",
        "place_actions_attempted",
        "place_actions_applied",
        "place_actions_rejected",
        "deaths",
        "genome_size_creature_ticks",
    ] {
        families.push((format!("petri.run.{field}"), MonotonicSum, vec![]));
    }
    families.push((
        "petri.run.signal_writes".to_owned(),
        MonotonicSum,
        vec![(
            "petri.signal_channel",
            (0..v3_core::contracts::SIGNAL_CHANNEL_COUNT)
                .map(|c| c.to_string())
                .collect(),
        )],
    ));
    families.push((
        "petri.run.deaths_by_cause".to_owned(),
        MonotonicSum,
        vec![(
            "petri.cause",
            strings(DeathCause::ALL, |k| k.as_key().to_owned()),
        )],
    ));
    for field in ["creatures_observed", "offspring_spawned", "survival_ticks"] {
        families.push((
            format!("petri.run.reproductive_success.{field}"),
            MonotonicSum,
            vec![(
                "petri.cognitive_class",
                strings(CognitiveClass::ALL, |k| k.as_key().to_owned()),
            )],
        ));
    }
    let mut flows = strings(
        [
            "vm_compute",
            "priority_bid",
            "graph_compute",
            "mesh_ramp",
            "lifecycle_decay",
            "genome_carrying",
            "capacity_upkeep",
            "parental_transfer_debit",
            "offspring_energy_credit",
            "offspring_capacity_overflow",
            "predation_victim_debit",
            "predation_attacker_credit",
            "predation_kill_bonus_credit",
            "gift_debit",
            "gift_credit",
            "maximum_energy_clamp_loss",
            "zero_floor_credit",
            "external_removal_loss",
            "gestation_lost",
            "action_charge.noop",
            "action_charge.eat",
            "action_charge.move",
            "action_charge.reproduce",
            "action_charge.steal_energy",
            "action_charge.give_energy",
            "action_charge.pick_up",
            "action_charge.place",
            "failed_action_effort.noop",
            "failed_action_effort.move",
            "failed_action_effort.eat",
            "failed_action_effort.reproduce",
            "failed_action_effort.steal_energy",
            "failed_action_effort.pick_up",
            "failed_action_effort.place",
            "failed_action_effort.give_energy",
            "food_intake.0",
            "food_intake.1",
        ],
        str::to_owned,
    );
    flows.sort();
    families.push((
        "petri.run.energy_flow".to_owned(),
        Sum,
        vec![("petri.flow", flows)],
    ));
    families.push((
        "petri.run.phase_wall_clock".to_owned(),
        MonotonicSum,
        vec![(
            "petri.phase",
            strings(
                [
                    "food_growth",
                    "world_update",
                    "sensor_assembly",
                    "cognition",
                    "actions",
                    "reward_learning",
                ],
                str::to_owned,
            ),
        )],
    ));
}

fn mutation_families(families: &mut Vec<Family>) {
    use MetricKind::{MonotonicSum, Sum};
    for verb in ["attempted", "applied"] {
        families.push((
            format!("petri.run.mutation_events_{verb}_by_domain"),
            MonotonicSum,
            vec![(
                "petri.domain",
                strings(MutationDomain::all(), |k| k.as_key().to_owned()),
            )],
        ));
    }
    for verb in ["attempted", "applied", "skipped"] {
        families.push((
            format!("petri.run.mutation_events_{verb}_by_operator"),
            MonotonicSum,
            vec![op()],
        ));
    }
    families.push((
        "petri.run.mutation_events_skipped_by_reason".to_owned(),
        MonotonicSum,
        vec![skip_reasons()],
    ));
    families.push((
        "petri.run.mutation_operator_funnel".to_owned(),
        MonotonicSum,
        vec![
            op(),
            (
                "petri.stage",
                strings(
                    [
                        "attempted",
                        "applicable",
                        "structurally_valid",
                        "applied",
                        "skipped",
                    ],
                    str::to_owned,
                ),
            ),
        ],
    ));
    families.push((
        "petri.run.mutation_skip_reasons_by_operator".to_owned(),
        MonotonicSum,
        vec![op(), skip_reasons()],
    ));
    families.push((
        "petri.run.mutation_added_node_input_classes_by_operator".to_owned(),
        MonotonicSum,
        vec![
            op(),
            (
                "petri.input_class",
                strings(
                    [
                        "none",
                        "food",
                        "neighbor",
                        "barrier",
                        "occupancy",
                        "introspection",
                        "upstream",
                        "action_queue",
                        "decision",
                    ],
                    str::to_owned,
                ),
            ),
        ],
    ));
    families.push((
        "petri.run.mutation_added_node_world_inputs_by_operator".to_owned(),
        MonotonicSum,
        vec![
            op(),
            (
                "petri.world_input",
                strings(
                    [
                        "FoodHere:0",
                        "FoodHere:1",
                        "NeighborFoodRing:0",
                        "NeighborFoodRing:1",
                        "NeighborBarrierRing",
                        "NeighborOccupiedRing",
                        "AreaFoodSummary:0",
                        "AreaFoodSummary:1",
                        "AreaBarrierSummary",
                        "AreaOccupancySummary",
                        "NearbyCreature",
                    ],
                    str::to_owned,
                ),
            ),
        ],
    ));
    families.push((
        "petri.run.mutation_attribute_changes_by_broadcast".to_owned(),
        MonotonicSum,
        vec![(
            "petri.broadcast",
            strings(["one", "members"], str::to_owned),
        )],
    ));
    families.push((
        "petri.run.bundles_created".to_owned(),
        MonotonicSum,
        vec![
            (
                "petri.wiring",
                strings(v3_core::genome::cgp::Wiring::KEYS, str::to_owned),
            ),
            (
                "petri.form",
                strings(v3_core::mutation::event::CreationForm::ALL, |form| {
                    form.as_key().to_owned()
                }),
            ),
        ],
    ));
    for (field, kind) in [
        ("carriers_observed", MonotonicSum),
        ("survival_ticks_sum", MonotonicSum),
        ("offspring_spawned_sum", MonotonicSum),
        ("final_energy_sum", Sum),
        ("helpful", MonotonicSum),
        ("neutral", MonotonicSum),
        ("detrimental", MonotonicSum),
        ("confidence_low", MonotonicSum),
        ("confidence_medium", MonotonicSum),
        ("confidence_high", MonotonicSum),
        ("viability_score_sum", Sum),
        ("viability_score_delta_sum", Sum),
        ("survived_short_horizon", MonotonicSum),
        ("survived_long_horizon", MonotonicSum),
        ("reproduced_once", MonotonicSum),
        ("mean_lifetime_energy_sum", Sum),
        ("action_attempted", MonotonicSum),
        ("blocked_move", MonotonicSum),
        ("invalid_reproduce", MonotonicSum),
        ("invalid_action", MonotonicSum),
    ] {
        families.push((
            format!("petri.run.mutation_value.{field}"),
            kind,
            vec![op()],
        ));
        families.push((
            format!("petri.run.mutation_value_by_birth_edge_class.{field}"),
            kind,
            vec![(
                "petri.birth_edge_class",
                strings(BirthEdgeClass::ALL, |k| k.as_key().to_owned()),
            )],
        ));
        families.push((
            format!("petri.run.mutation_outcome_summary.{field}"),
            kind,
            vec![],
        ));
    }
}

fn outcome_families(families: &mut Vec<Family>) {
    use MetricKind::{Gauge, MonotonicSum};
    families.push((
        "petri.run.reproduction_actions_rejected_by_reason".to_owned(),
        MonotonicSum,
        vec![(
            "petri.reason",
            strings(
                [
                    "Conceived",
                    "RejectedInvalidTarget",
                    "RejectedAgeConstraints",
                    "RejectedEnergyConstraints",
                    "RejectedPopulationCap",
                ],
                str::to_owned,
            ),
        )],
    ));
    families.push((
        "petri.run.reproduction_actions_rejected_invalid_target_by_cause".to_owned(),
        MonotonicSum,
        vec![(
            "petri.cause",
            strings(
                ["barrier", "occupied", "out_of_bounds", "contention"],
                str::to_owned,
            ),
        )],
    ));
    for field in [
        "reproduction_actions_rejected_invalid_target_avoidable_by_reader_state",
        "move_actions_blocked_avoidable_by_reader_state",
        "move_attempts_with_barrier_neighbor_by_reader_state",
        "move_blocked_barrier_with_barrier_neighbor_by_reader_state",
        "reproduction_attempts_with_barrier_neighbor_by_reader_state",
        "reproduction_invalid_target_barrier_with_barrier_neighbor_by_reader_state",
    ] {
        families.push((format!("petri.run.{field}"), MonotonicSum, vec![reader()]));
    }
    for verb in ["applied", "failed", "partial"] {
        families.push((
            format!("petri.run.eat_actions_{verb}_by_type"),
            MonotonicSum,
            vec![food()],
        ));
    }
    families.push((
        "petri.run.move_actions_blocked_by_cause".to_owned(),
        MonotonicSum,
        vec![(
            "petri.cause",
            strings(["barrier", "occupied", "out_of_bounds"], str::to_owned),
        )],
    ));
    families.push((
        "petri.run.predation_actions_by_result".to_owned(),
        MonotonicSum,
        vec![(
            "petri.result",
            strings(
                [
                    "Transferred",
                    "TransferredAndKilled",
                    "RejectedNoVictim",
                    "RejectedNothingToTake",
                ],
                str::to_owned,
            ),
        )],
    ));
    families.push((
        "petri.run.give_actions_by_result".to_owned(),
        MonotonicSum,
        vec![(
            "petri.result",
            strings(
                v3_core::simulation::actions::GiveActionResult::ALL,
                |result| result.as_key().to_owned(),
            ),
        )],
    ));
    for (kind, results) in [("pick_up", PICK_UP_RESULTS), ("place", PLACE_RESULTS)] {
        families.push((
            format!("petri.run.{kind}_actions_by_result"),
            MonotonicSum,
            vec![("petri.result", strings(results, |r| r.as_key().to_owned()))],
        ));
        families.push((
            format!("petri.run.{kind}_by_slot"),
            MonotonicSum,
            vec![("petri.slot", strings(0..4, |slot| slot.to_string()))],
        ));
    }
    families.push((
        "petri.run.material_flows".to_owned(),
        MetricKind::Sum,
        vec![
            (
                "petri.flow",
                strings(MaterialFlow::ALL, |row| row.as_key().to_owned()),
            ),
            food(),
        ],
    ));
    families.push((
        "petri.run.barrier_flows".to_owned(),
        MonotonicSum,
        vec![(
            "petri.flow",
            strings(BarrierFlow::ALL, |flow| flow.as_key().to_owned()),
        )],
    ));
    families.push((
        "petri.tick.actions".to_owned(),
        Gauge,
        vec![(
            "petri.action",
            strings(
                [
                    "move",
                    "eat",
                    "noop",
                    "reproduce",
                    "steal",
                    "give",
                    "pick_up",
                    "place",
                ],
                str::to_owned,
            ),
        )],
    ));
}

fn tick_families(families: &mut Vec<Family>) {
    use MetricKind::Gauge;
    for field in [
        "predation_kills",
        "compute_total_mean",
        "compute_total_min",
        "compute_total_max",
        "compute_vm_mean",
        "compute_graph_mean",
        "priority_bid_mean",
        "priority_bidders_count",
        "food_occupancy_depletion_mean",
        "food_occupancy_depletion_occupied_cells",
        "food_growth_suppressed_by_occupancy_depletion",
        "food_cells_with_type_inhibition",
        "food_growth_suppressed_by_type_inhibition",
        "population",
        "mean_energy",
        "mean_capacity",
        "mean_genome_size",
        "mean_mesh_nodes",
        "mean_generation",
        "plasticity_carriers",
        "barriers_carried",
        "barrier_cells",
    ] {
        families.push((format!("petri.tick.{field}"), Gauge, vec![]));
    }
    for field in [
        "food_total_density",
        "food_grazing_modifier_mean",
        "food_grazed_cell_share",
        "food_carried_by_type",
    ] {
        families.push((format!("petri.tick.{field}"), Gauge, vec![food()]));
    }
    for field in ["drive_carriers", "drive_fanout_creatures"] {
        families.push((
            format!("petri.tick.{field}"),
            Gauge,
            vec![(
                "petri.drive_kind",
                strings(
                    [
                        "move",
                        "reproduce",
                        "steal_energy",
                        "give_energy",
                        "pick_up",
                        "place",
                    ],
                    str::to_owned,
                ),
            )],
        ));
    }
    for field in ["sensor_declared", "sensor_wired", "sensor_read"] {
        families.push((
            format!("petri.tick.{field}"),
            Gauge,
            vec![(
                "petri.world_input",
                sensor_rows().iter().map(|row| row.key.as_key()).collect(),
            )],
        ));
    }
    // T25.F06: at most two attributes per plasticity family.
    let surface = || ("petri.surface", strings(["compute", "sink"], str::to_owned));
    families.push((
        "petri.tick.plastic_edges".to_owned(),
        Gauge,
        vec![
            (
                "petri.plasticity_learning",
                strings(["hebbian", "reward_modulated"], str::to_owned),
            ),
            surface(),
        ],
    ));
    families.push((
        "petri.tick.plastic_edges_by_rule".to_owned(),
        Gauge,
        vec![(
            "petri.plasticity_rule",
            strings(["classic", "oja", "anti_hebb", "covariance"], str::to_owned),
        )],
    ));
    families.push((
        "petri.tick.plastic_edges_by_inheritance".to_owned(),
        Gauge,
        vec![(
            "petri.plasticity_inheritance",
            strings(["darwinian", "lamarckian"], str::to_owned),
        )],
    ));
    for field in ["plastic_edge_drift", "plastic_edges_at_clamp"] {
        families.push((format!("petri.tick.{field}"), Gauge, vec![surface()]));
    }
    // T25.F12: edge learners by source and the learned scales by
    // inheritance.
    families.push((
        "petri.tick.plastic_edges_by_source".to_owned(),
        Gauge,
        vec![(
            "petri.plasticity_source",
            strings(["lone", "own", "member_default"], str::to_owned),
        )],
    ));
    // T25.F09: edges and learned scales by retention bin.
    for field in ["plastic_edges_by_retention", "learned_scales_by_retention"] {
        families.push((
            format!("petri.tick.{field}"),
            Gauge,
            vec![(
                "petri.plasticity_retention",
                strings(["none", "1e-3", "1e-2", "1e-1", "1"], str::to_owned),
            )],
        ));
    }
    // T31.F01: reward-modulated learners by the outcome channel they
    // listen to, edges also by surface.
    let reward_source = || {
        (
            "petri.plasticity_reward_source",
            strings(
                [
                    "energy_delta",
                    "action_success",
                    "damage_delta",
                    "offspring_success",
                ],
                str::to_owned,
            ),
        )
    };
    families.push((
        "petri.tick.plastic_edges_by_reward_source".to_owned(),
        Gauge,
        vec![reward_source(), surface()],
    ));
    families.push((
        "petri.tick.learned_scales_by_reward_source".to_owned(),
        Gauge,
        vec![reward_source()],
    ));
    for field in [
        "learned_scales",
        "learned_scale_drift",
        "learned_scales_at_bound",
    ] {
        families.push((
            format!("petri.tick.{field}"),
            Gauge,
            vec![(
                "petri.plasticity_inheritance",
                strings(["darwinian", "lamarckian"], str::to_owned),
            )],
        ));
    }
}

/// Every combination of the attributes' values.
fn label_sets(attributes: &[(&'static str, Vec<String>)]) -> BTreeSet<BTreeMap<String, String>> {
    let mut sets = BTreeSet::from([BTreeMap::new()]);
    for (key, values) in attributes {
        sets = sets
            .into_iter()
            .flat_map(|set| {
                values.iter().map(move |value| {
                    let mut set = set.clone();
                    set.insert((*key).to_owned(), value.clone());
                    set
                })
            })
            .collect();
    }
    sets
}

/// One row per key of a two-food-type catalog, with distinct counts: the
/// `i`-th key is declared by `3i + 3`, wired by `2i + 2` and read by `i`.
fn sensor_rows() -> Vec<SensorUseRow> {
    WorldInputKey::universe([OrdinaryFoodTypeId::new(0), OrdinaryFoodTypeId::new(1)])
        .into_iter()
        .zip(0u64..)
        .map(|(key, i)| SensorUseRow {
            key,
            declared: 3 * i + 3,
            wired: 2 * i + 2,
            read: i,
        })
        .collect()
}

fn encoded(stats: &SimStats) -> ReceivedSnapshot {
    let resource = [string_value("service.name", "v3-cli".to_owned())];
    let request = encode(
        &resource,
        "0123456789abcdef0123456789abcdef",
        stats,
        &Census {
            sensors: sensor_rows(),
            food_carried_by_type: vec![0.0, 0.5],
            barriers_carried: 1,
            barrier_cells: 7,
            ..Census::default()
        },
        Moment {
            tick: 42,
            elapsed: Duration::from_millis(2_500),
            time_ns: 2_000,
            start_ns: 1_000,
        },
    );
    let mut snapshots = decode_metrics(&request.encode_to_vec());
    assert_eq!(snapshots.len(), 1);
    snapshots.remove(0)
}

#[test]
fn every_family_is_encoded_with_its_name_kind_attributes_and_keys_and_nothing_else() {
    let snapshot = encoded(&populated());
    let mut received: BTreeMap<String, (MetricKind, BTreeSet<BTreeMap<String, String>>)> =
        BTreeMap::new();
    for point in &snapshot.points {
        assert_eq!(
            point.attribute("petri.run_id"),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(point.time_unix_nano, 2_000);
        let mut labels = point.attributes.clone();
        labels.remove("petri.run_id");
        let entry = received
            .entry(point.name.clone())
            .or_insert_with(|| (point.kind, BTreeSet::new()));
        assert_eq!(entry.0, point.kind, "{}", point.name);
        assert!(entry.1.insert(labels), "duplicate series in {}", point.name);
    }
    let expected: BTreeMap<String, (MetricKind, BTreeSet<BTreeMap<String, String>>)> = expected()
        .into_iter()
        .map(|(name, kind, attributes)| (name, (kind, label_sets(&attributes))))
        .collect();
    let received_names: BTreeSet<&String> = received.keys().collect();
    let expected_names: BTreeSet<&String> = expected.keys().collect();
    assert_eq!(received_names, expected_names);
    for (name, family) in &expected {
        assert_eq!(&received[name], family, "{name}");
    }
}

#[test]
fn sensor_families_carry_each_rows_counts_per_food_typed_label() {
    let snapshot = encoded(&populated());
    for row in sensor_rows() {
        let label = row.key.as_key();
        for (name, count) in [
            ("petri.tick.sensor_declared", row.declared),
            ("petri.tick.sensor_wired", row.wired),
            ("petri.tick.sensor_read", row.read),
        ] {
            assert_eq!(
                snapshot.value(name, &[("petri.world_input", &label)]),
                Some(PointValue::Int(count as i64)),
                "{name} {label}"
            );
        }
    }
    assert!(
        snapshot
            .value(
                "petri.tick.sensor_read",
                &[("petri.world_input", "FoodHere:1")]
            )
            .is_some(),
        "food types stay distinct labels"
    );
}

#[test]
fn encoded_values_units_and_descriptions_follow_the_contract() {
    let snapshot = encoded(&populated());
    let value = |name: &str, labels: &[(&str, &str)]| snapshot.value(name, labels).unwrap();
    assert_eq!(value("petri.run.tick", &[]), PointValue::Int(42));
    assert_eq!(
        value("petri.run.barrier_flows", &[("petri.flow", "barrier_dug")]),
        PointValue::Int(2)
    );
    assert_eq!(
        value(
            "petri.run.barrier_flows",
            &[("petri.flow", "barrier_death_dropped")]
        ),
        PointValue::Int(0),
        "every flow key is a series, zero included"
    );
    assert_eq!(
        value("petri.tick.barriers_carried", &[]),
        PointValue::Int(1)
    );
    assert_eq!(value("petri.tick.barrier_cells", &[]), PointValue::Int(7));
    assert_eq!(
        value("petri.run.elapsed_seconds", &[]),
        PointValue::Double(2.5)
    );
    assert_eq!(
        value("petri.run.deaths", &[]),
        PointValue::Int(DeathCause::ALL.len() as i64)
    );
    assert_eq!(
        value(
            "petri.run.energy_flow",
            &[("petri.flow", "action_charge.move")]
        ),
        PointValue::Double(-3.25)
    );
    assert_eq!(
        value("petri.run.energy_flow", &[("petri.flow", "food_intake.1")]),
        PointValue::Double(2.5)
    );
    assert_eq!(
        value(
            "petri.run.phase_wall_clock",
            &[("petri.phase", "cognition")]
        ),
        PointValue::Double(1.5)
    );
    // Each food type's `FoodHere` key is its own series with its own count.
    for food_here in ["FoodHere:0", "FoodHere:1"] {
        assert_eq!(
            value(
                "petri.run.mutation_added_node_world_inputs_by_operator",
                &[
                    ("petri.operator", "Topology.AddNode"),
                    ("petri.world_input", food_here)
                ]
            ),
            PointValue::Int(1)
        );
    }
    assert_eq!(
        snapshot.value(
            "petri.run.mutation_added_node_world_inputs_by_operator",
            &[
                ("petri.operator", "Topology.AddNode"),
                ("petri.world_input", "FoodHere")
            ]
        ),
        None
    );
    assert_eq!(
        value(
            "petri.run.mutation_added_node_world_inputs_by_operator",
            &[
                ("petri.operator", "Topology.AddNode"),
                ("petri.world_input", "NeighborBarrierRing")
            ]
        ),
        PointValue::Int(1)
    );
    for (broadcast, count) in [("one", 3), ("members", 1)] {
        assert_eq!(
            value(
                "petri.run.mutation_attribute_changes_by_broadcast",
                &[("petri.broadcast", broadcast)]
            ),
            PointValue::Int(count)
        );
    }
    assert_eq!(
        value("petri.tick.food_total_density", &[("petri.food_type", "1")]),
        PointValue::Double(0.25)
    );
    for point in &snapshot.points {
        let unit = if point.name == "petri.run.phase_wall_clock" {
            "s"
        } else {
            ""
        };
        assert_eq!(point.unit, unit, "{}", point.name);
        let sampled = point.name.starts_with("petri.tick.");
        let description = if sampled { SAMPLED } else { "" };
        assert_eq!(point.description, description, "{}", point.name);
        let start = if point.kind == MetricKind::Gauge {
            0
        } else {
            1_000
        };
        assert_eq!(point.start_time_unix_nano, start, "{}", point.name);
    }
}

#[test]
fn an_empty_map_exports_no_family_and_a_default_snapshot_is_bounded() {
    let snapshot = encoded(&SimStats::default());
    assert_eq!(
        snapshot
            .family("petri.run.mutation_operator_funnel")
            .count(),
        0
    );
    assert_eq!(snapshot.family("petri.tick.food_total_density").count(), 0);
    assert_eq!(
        snapshot.family("petri.run.deaths_by_cause").count(),
        DeathCause::ALL.len()
    );
}

#[test]
fn parent_age_at_birth_is_one_cumulative_histogram_per_birth_order() {
    let snapshot = encoded(&populated());
    let bounds: Vec<f64> = BIRTH_PARENT_AGE_BOUNDS.iter().map(|b| *b as f64).collect();
    let mut orders = Vec::new();
    for histogram in &snapshot.histograms {
        assert_eq!(histogram.name, "petri.run.birth_parent_age");
        assert_eq!(histogram.unit, "");
        assert_eq!(
            histogram.attribute("petri.run_id"),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(histogram.attributes.len(), 2);
        assert_eq!(histogram.explicit_bounds, bounds);
        assert_eq!(histogram.bucket_counts.len(), bounds.len() + 1);
        assert_eq!(
            (histogram.time_unix_nano, histogram.start_time_unix_nano),
            (2_000, 1_000)
        );
        orders.push(histogram.attribute("petri.birth_order").unwrap().to_owned());
    }
    assert_eq!(orders, strings(BirthOrder::ALL, |k| k.as_key().to_owned()));

    let first = &snapshot.histograms[0];
    assert_eq!((first.count, first.sum), (1, Some(40.0)));
    assert_eq!(first.bucket_counts[4], 1, "40 is in (30, 40]");
    let later = &snapshot.histograms[1];
    assert_eq!((later.count, later.sum), (2, Some(20_120.0)));
    assert_eq!(later.bucket_counts[8], 1, "120 is in (100, 150]");
    assert_eq!(*later.bucket_counts.last().unwrap(), 1, "20_000 overflows");

    let empty = encoded(&SimStats::default());
    assert_eq!(empty.histograms.len(), BirthOrder::ALL.len());
    assert!(empty.histograms.iter().all(|h| h.count == 0));
}

/// Census pins (T30.F13): the `petri.tick.*` census values `Census::of`
/// feeds, pinned on a living and an empty population against the code
/// before the censuses moved into core's readers. Only the call expressions
/// may change, never the literals.
fn census_pin(census: &Census) -> String {
    format!(
        "population={} mean_energy={:#x} mean_capacity={:#x} mean_genome_size={:#x} \
         mean_mesh_nodes={:#x} mean_generation={:#x}",
        census.population,
        census.mean_energy.to_bits(),
        census.mean_capacity.to_bits(),
        census.mean_genome_size.to_bits(),
        census.mean_mesh_nodes.to_bits(),
        census.mean_generation.to_bits(),
    )
}

#[test]
fn the_tick_census_keeps_its_pre_move_values() {
    let mut config = v3_core::config::SimulationConfig::default();
    config.world.width = 40;
    config.world.height = 40;
    config.population.initial_creatures = 48;
    let mut sim = v3_core::simulation::seed_simulation(config.clone(), 29);
    for _ in 0..40 {
        v3_core::simulation::run_tick(&mut sim, &mut None);
    }
    let living = census_pin(&Census::of(&sim));
    config.population.initial_creatures = 0;
    let empty = census_pin(&Census::of(&v3_core::simulation::seed_simulation(
        config, 29,
    )));
    println!("PIN {living}\nPIN {empty}");
    assert_eq!(living, LIVING_CENSUS_PIN);
    assert_eq!(empty, EMPTY_CENSUS_PIN);
}

/// T25.F12 commit 2 re-pinned every field: the learning catalog and birth
/// draws move the living population. `mean_energy` is `f64` since T30.F15,
/// core's mean uncast (it was the `f32` sum before). T29.F02 re-pinned every
/// field: the 85-unit founder and the body's own supply move the living
/// population. T29.F03 re-pinned every field but `mean_capacity`: the
/// 87-unit founder and the two memory-mask genes' draws move it again.
/// T29.F04 re-pinned every field: the body default 0.1 moves the capacity
/// gene and the living population.
/// T28.F01 commit 2 re-pinned every field: kind draws `0..6`, sink draws
/// 57 / 128 and field draws `0..7` move the living population; commit 3
/// (bucket draws `0..34`) re-pinned every field again. T31.F02 re-pinned
/// every field: the 34-operator Graph catalog at weight 77, the
/// expectation-rate birth draw and the reward law against the expectation
/// move the living population.
const LIVING_CENSUS_PIN: &str = "population=92 mean_energy=0x403e8573851bd37a mean_capacity=0x40690d3248000000 mean_genome_size=0x4055c7a6f4de9bd3 mean_mesh_nodes=0x4000000000000000 mean_generation=0x3fe48590b21642c8";
const EMPTY_CENSUS_PIN: &str = "population=0 mean_energy=0x0 mean_capacity=0x0 mean_genome_size=0x0 mean_mesh_nodes=0x0 mean_generation=0x0";
