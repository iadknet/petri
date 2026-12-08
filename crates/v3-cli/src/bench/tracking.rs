//! Per-tick observers and persistence sampling.

use super::indicators::clade_diversity;
use super::profiles::SAMPLE_EVERY_TICKS;
use super::retention::{retained_struct, Retention};
use super::schema::{
    ratio, ByReaderState, MovesBlockedByCause, MutationSupply, PopulationPersistenceSeed,
    TrackedFractions,
};
use crate::{fraction_or_undefined, six};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use v3_core::contracts::CARRY_SLOT_COUNT;
use v3_core::creature::action_log::ActionType;
use v3_core::genome::sensor_analysis::DecisionInputKey;
use v3_core::ledger::{BarrierFlow, MaterialFlow};
use v3_core::neighborhood::clades::surviving_clade_profiles;
pub(super) use v3_core::neighborhood::clades::CladeMemberReading;
use v3_core::neighborhood::occupancy::{
    occupancy_grid, region_reading, RegionReading, OCCUPANCY_CELLS_PER_AXIS,
};
use v3_core::neighborhood::population::PopulationCensus;
use v3_core::neighborhood::sensor_census::{sensor_use_of, ReferenceCensus};
use v3_core::simulation::stats::KindTotals;
use v3_core::simulation::Simulation;

/// The applied-behavior integer sums of
/// `v3_core::simulation::stats::MutationValueTotals`: what the carriers of an
/// applied birth mutation did while they lived. The score sums are the
/// composite the observation contract leaves out, the six classification
/// counters are bucketings of `viability_score` and go with it, and
/// `final_energy_sum` is zero on every benchmark path. The three value
/// counters (T11.F22) classify each carrier's outcome so a per-operator
/// helpful share, helpful / (helpful + detrimental), is readable from the
/// summary; they are optional so a summary written before them reads as
/// absent, never as zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MutationOutcomeTotals {
    pub carriers_observed_total: u64,
    pub survival_ticks_sum: u64,
    pub offspring_spawned_sum: u64,
    pub survived_short_horizon_total: u64,
    pub survived_long_horizon_total: u64,
    pub reproduced_once_total: u64,
    pub action_attempted_total: u64,
    pub blocked_move_total: u64,
    pub invalid_reproduce_total: u64,
    pub invalid_action_total: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helpful_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neutral_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detrimental_total: Option<u64>,
}

impl From<&v3_core::simulation::stats::MutationValueTotals> for MutationOutcomeTotals {
    fn from(totals: &v3_core::simulation::stats::MutationValueTotals) -> Self {
        Self {
            carriers_observed_total: totals.carriers_observed_total,
            survival_ticks_sum: totals.survival_ticks_sum,
            offspring_spawned_sum: totals.offspring_spawned_sum,
            survived_short_horizon_total: totals.survived_short_horizon_total,
            survived_long_horizon_total: totals.survived_long_horizon_total,
            reproduced_once_total: totals.reproduced_once_total,
            action_attempted_total: totals.action_attempted_total,
            blocked_move_total: totals.blocked_move_total,
            invalid_reproduce_total: totals.invalid_reproduce_total,
            invalid_action_total: totals.invalid_action_total,
            helpful_total: Some(totals.helpful_total),
            neutral_total: Some(totals.neutral_total),
            detrimental_total: Some(totals.detrimental_total),
        }
    }
}

/// What the population's predation attempts did (T14.F02), with the per-result
/// breakdown keyed by `PredationActionResult::as_key` so its order is fixed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PredationTracking {
    pub actions_attempted_total: u64,
    pub actions_transferred_total: u64,
    pub actions_rejected_total: u64,
    pub kills_total: u64,
    pub actions_by_result: BTreeMap<String, u64>,
}

/// What the population's give attempts did (T27.F03), with the per-result
/// breakdown keyed by `GiveActionResult::as_key`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GivingTracking {
    pub actions_attempted_total: u64,
    pub actions_transferred_total: u64,
    pub actions_rejected_total: u64,
    pub actions_by_result: BTreeMap<String, u64>,
}

/// One carrying kind's run totals (T28.F01): attempts, applied and
/// rejected acts, the attempts by outcome key, and the applied acts by carry
/// slot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CarryKindTracking {
    pub actions_attempted_total: u64,
    pub actions_applied_total: u64,
    pub actions_rejected_total: u64,
    pub actions_by_result: BTreeMap<String, u64>,
    pub applied_by_slot: [u64; CARRY_SLOT_COUNT],
}

impl From<&KindTotals> for CarryKindTracking {
    fn from(totals: &KindTotals) -> Self {
        Self {
            actions_attempted_total: totals.attempted,
            actions_applied_total: totals.applied,
            actions_rejected_total: totals.rejected,
            actions_by_result: totals
                .by_result
                .iter()
                .map(|(outcome, count)| (outcome.as_key().to_string(), *count))
                .collect(),
            applied_by_slot: totals.by_slot,
        }
    }
}

/// Per-type density amounts to six decimals, padded with zeros to
/// `type_count` so every configured type has an entry.
fn per_type_six(values: &[f64], type_count: usize) -> Vec<String> {
    let padding = type_count.saturating_sub(values.len());
    values
        .iter()
        .copied()
        .chain(std::iter::repeat_n(0.0, padding))
        .map(six)
        .collect()
}

/// What the population's carrying did (T28.F01): the pick-up and place
/// totals, the material ledger per flow key and food type index, and the
/// food still carried at the end per type, every configured type included,
/// each amount in density units to six decimals.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CarryingTracking {
    pub pick_up: CarryKindTracking,
    pub place: CarryKindTracking,
    pub material_flows: BTreeMap<String, Vec<String>>,
    pub food_carried_by_type: Vec<String>,
}

impl CarryingTracking {
    fn observe(sim: &Simulation) -> Self {
        let stats = &sim.stats;
        let type_count = sim.config.world.food.types.len();
        let padded = |values: &[f64]| per_type_six(values, type_count);
        Self {
            pick_up: (&stats.carrying.pick_up).into(),
            place: (&stats.carrying.place).into(),
            material_flows: MaterialFlow::ALL
                .iter()
                .map(|&row| {
                    (
                        row.as_key().to_string(),
                        padded(stats.material_flows.row(row)),
                    )
                })
                .collect(),
            food_carried_by_type: padded(&PopulationCensus::of(sim).food_carried_by_type()),
        }
    }
}

/// The world's regions at tick zero, read before the first tick (T28.F02):
/// the construction block's baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TickZeroWalls {
    pub(super) barrier_cells: u64,
    pub(super) occupied_components: u64,
}

/// What the population's digging and building did (T28.F02): the barrier
/// ledger per flow key, the ground food buried per type to six decimals
/// (every configured type included), the barriers still carried, the grid's
/// barrier count at tick zero and at the end, the open components the
/// founders held at tick zero, and the run-end region reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstructionTracking {
    pub barrier_flows: BTreeMap<String, u64>,
    pub food_buried: Vec<String>,
    pub barriers_carried: u64,
    pub barrier_cells_tick_zero: u64,
    pub barrier_cells_final: u64,
    pub tick_zero_occupied_components: u64,
    pub final_region: RegionReading,
}

impl ConstructionTracking {
    fn observe(sim: &Simulation, tick_zero: TickZeroWalls) -> Self {
        let flows = &sim.stats.material_flows;
        Self {
            barrier_flows: BarrierFlow::ALL
                .iter()
                .map(|&flow| (flow.as_key().to_string(), flows.barriers(flow)))
                .collect(),
            food_buried: per_type_six(
                flows.row(MaterialFlow::FoodBuried),
                sim.config.world.food.types.len(),
            ),
            barriers_carried: PopulationCensus::of(sim).barriers_carried(),
            barrier_cells_tick_zero: tick_zero.barrier_cells,
            barrier_cells_final: sim.world.barrier_count(),
            tick_zero_occupied_components: tick_zero.occupied_components,
            final_region: region_reading(sim),
        }
    }
}

/// The carrying and construction activity to a sample's tick (T28.F02):
/// cumulative applied pick-ups and placements, and the barriers dug and
/// built, so the long run reads them after the founding crash.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstructionCounts {
    pub pick_ups_applied: u64,
    pub places_applied: u64,
    pub barrier_dug: u64,
    pub barrier_built: u64,
}

impl ConstructionCounts {
    fn observe(sim: &Simulation) -> Self {
        let stats = &sim.stats;
        Self {
            pick_ups_applied: stats.carrying.pick_up.applied,
            places_applied: stats.carrying.place.applied,
            barrier_dug: stats.material_flows.barriers(BarrierFlow::Dug),
            barrier_built: stats.material_flows.barriers(BarrierFlow::Built),
        }
    }
}

/// What the population's conceptions became (T03.F12): `started` equals
/// `delivered` plus the three losses plus `pending_births`, the litters
/// still carried at the end of the run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GestationTracking {
    pub gestations_started_total: u64,
    pub gestations_delivered_total: u64,
    pub gestations_lost_parent_death_total: u64,
    pub gestations_lost_no_cell_total: u64,
    pub gestations_lost_population_cap_total: u64,
    pub gestation_creature_ticks_total: u64,
    pub pending_births: u64,
    pub pending_litter_energy: String,
}

impl GestationTracking {
    fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        let stats = &sim.stats;
        let pending = PopulationCensus::of(sim).pending_births();
        Self {
            gestations_started_total: stats.gestations_started_total,
            gestations_delivered_total: stats.gestations_delivered_total,
            gestations_lost_parent_death_total: stats.gestations_lost_parent_death_total,
            gestations_lost_no_cell_total: stats.gestations_lost_no_cell_total,
            gestations_lost_population_cap_total: stats.gestations_lost_population_cap_total,
            gestation_creature_ticks_total: stats.gestation_creature_ticks_total,
            pending_births: pending.count,
            pending_litter_energy: six(pending.litter_energy),
        }
    }
}

/// Every successful removal, partitioned by the first applied exhausting sink.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MortalityTracking {
    pub definition: String,
    pub deaths_total: u64,
    pub by_cause: BTreeMap<String, u64>,
}

/// Correlated lifetime outcomes of removed creatures carrying each structure class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReproductiveSuccessByCognitiveClassTracking {
    pub definition: String,
    pub by_class: BTreeMap<String, ReproductiveSuccessTotalsTracking>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReproductiveSuccessTotalsTracking {
    pub creatures_observed_total: u64,
    pub offspring_spawned_sum: u64,
    pub survival_ticks_sum: u64,
}

impl From<v3_core::simulation::reproductive_success::ReproductiveSuccessTotals>
    for ReproductiveSuccessTotalsTracking
{
    fn from(totals: v3_core::simulation::reproductive_success::ReproductiveSuccessTotals) -> Self {
        Self {
            creatures_observed_total: totals.creatures_observed_total,
            offspring_spawned_sum: totals.offspring_spawned_sum,
            survival_ticks_sum: totals.survival_ticks_sum,
        }
    }
}

/// Energy charged per action type, keyed by `ActionType::flow_key`
/// (T27.F03, `applied-energy-flows-v4`).
pub type ActionChargeTracking = BTreeMap<String, String>;

/// The share of [`ActionChargeTracking`] paid by failed attempts (T16.F02),
/// keyed like it; the `noop` row is exported and stays zero.
pub type FailedActionEffortTracking = BTreeMap<String, String>;

/// One row per `ActionType`, keyed by its flow key.
fn by_action_type(ledger: impl Fn(ActionType) -> f64) -> BTreeMap<String, String> {
    ActionType::ALL
        .iter()
        .map(|&action| (action.flow_key().to_owned(), six(ledger(action))))
        .collect()
}

/// How the population's eat and reproduce attempts ended (T16.F02). Moves
/// and steals are read from the `moves_*` and `predation` blocks instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionAttemptsTracking {
    /// Every Eat, summed over every food-type key the action named
    /// (unconfigured types included).
    pub eat_attempted_total: u64,
    /// The Eats among them that found no food.
    pub eat_failed_total: u64,
    pub reproduce_attempted_total: u64,
    /// Every rejection reason keyed by `ReproductionActionResult::as_key`,
    /// zeros included.
    pub reproduce_rejected_by_reason: BTreeMap<String, u64>,
    /// The Step 7 rejections (a litter of zero or under `initial_energy`)
    /// within `RejectedEnergyConstraints`.
    pub reproduce_rejected_litter_total: u64,
}

impl ActionAttemptsTracking {
    fn observe(stats: &v3_core::simulation::stats::SimStats) -> Self {
        use v3_core::simulation::actions::ReproductionActionResult;
        let applied: u64 = stats.eat_actions_applied_total_by_type.values().sum();
        let failed: u64 = stats.eat_actions_failed_total_by_type.values().sum();
        Self {
            eat_attempted_total: applied + failed,
            eat_failed_total: failed,
            reproduce_attempted_total: stats.reproduction_actions_attempted_total,
            reproduce_rejected_by_reason: ReproductionActionResult::REJECTIONS
                .into_iter()
                .map(|reason| {
                    let count = stats
                        .reproduction_actions_rejected_by_reason
                        .get(&reason)
                        .copied()
                        .unwrap_or_default();
                    (reason.as_key().to_string(), count)
                })
                .collect(),
            reproduce_rejected_litter_total: stats.reproduction_actions_rejected_litter_total,
        }
    }
}

/// Applied signed energy changes, rounded only at the report boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnergyFlowTracking {
    pub definition: String,
    pub food_intake_by_type: Vec<String>,
    pub action_charges: ActionChargeTracking,
    /// Failed attempts' share of `action_charges` (T16.F02,
    /// `applied-energy-flows-v2`); absent from reports stored before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_action_effort: Option<FailedActionEffortTracking>,
    pub vm_compute: String,
    pub priority_bid: String,
    pub graph_compute: String,
    /// Per-tick hop ramp (T19.F01); absent from reports stored before it.
    #[serde(default)]
    pub mesh_ramp: String,
    pub lifecycle_decay: String,
    pub genome_carrying: String,
    /// Signed Phase 0 capacity upkeep (T26.F02); absent from reports stored
    /// before it.
    #[serde(default)]
    pub capacity_upkeep: String,
    pub genome_size_creature_ticks: u64,
    pub parental_transfer_debit: String,
    pub offspring_energy_credit: String,
    /// Litter above the child's capacity (T26.F02); absent from reports
    /// stored before it.
    #[serde(default)]
    pub offspring_capacity_overflow: String,
    pub predation_victim_debit: String,
    pub predation_attacker_credit: String,
    pub predation_kill_bonus_credit: String,
    /// A giver's and a recipient's applied gift changes (T27.F03).
    #[serde(default)]
    pub gift_debit: String,
    #[serde(default)]
    pub gift_credit: String,
    pub maximum_energy_clamp_loss: String,
    pub zero_floor_credit: String,
    pub external_removal_loss: String,
    /// Litter energy of lost conceptions (T03.F12); absent from reports
    /// stored before it.
    #[serde(default)]
    pub gestation_lost: String,
}

impl From<&v3_core::ledger::EnergyFlows> for EnergyFlowTracking {
    fn from(flows: &v3_core::ledger::EnergyFlows) -> Self {
        Self {
            definition: "applied-energy-flows-v4".into(),
            food_intake_by_type: flows.food_intake_by_type.iter().copied().map(six).collect(),
            action_charges: by_action_type(|action| flows.action_charges[action]),
            failed_action_effort: Some(by_action_type(|action| flows.failed_action_effort[action])),
            vm_compute: six(flows.vm_compute),
            priority_bid: six(flows.priority_bid),
            graph_compute: six(flows.graph_compute),
            mesh_ramp: six(flows.mesh_ramp),
            lifecycle_decay: six(flows.lifecycle_decay),
            genome_carrying: six(flows.genome_carrying),
            capacity_upkeep: six(flows.capacity_upkeep),
            genome_size_creature_ticks: flows.genome_size_creature_ticks,
            parental_transfer_debit: six(flows.parental_transfer_debit),
            offspring_energy_credit: six(flows.offspring_energy_credit),
            offspring_capacity_overflow: six(flows.offspring_capacity_overflow),
            predation_victim_debit: six(flows.predation_victim_debit),
            predation_attacker_credit: six(flows.predation_attacker_credit),
            predation_kill_bonus_credit: six(flows.predation_kill_bonus_credit),
            gift_debit: six(flows.gift_debit),
            gift_credit: six(flows.gift_credit),
            maximum_energy_clamp_loss: six(flows.maximum_energy_clamp_loss),
            zero_floor_credit: six(flows.zero_floor_credit),
            external_removal_loss: six(flows.external_removal_loss),
            gestation_lost: six(flows.gestation_lost),
        }
    }
}

/// Cumulative per-world behavior a baseline world is followed by (T12.F04):
/// what the population ate, how much food stood, and how often it walked into
/// something. Every field comes from applied simulation behavior, and every one
/// is serde-defaulted so reports stored before T12.F04 still parse.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldTracking {
    /// Applied Eat actions by the food type they consumed.
    #[serde(default)]
    pub typed_eats_total: Vec<u64>,
    /// Standing density per food type after the last executed tick's growth.
    #[serde(default)]
    pub food_density_total: Vec<String>,
    /// Mean grazing fertility modifier per food type over passable cells
    /// after the last executed tick's recovery step (T02.F04); 1.0 for a type
    /// nothing grazed and everywhere while grazing is disabled. Empty in
    /// reports stored before T02.F04.
    #[serde(default)]
    pub grazing_modifier_mean: Vec<String>,
    /// Share of passable cells whose grazing modifier is below 1.0 per food
    /// type, read at the same tick. Empty in reports stored before T02.F04.
    #[serde(default)]
    pub grazed_cell_share: Vec<String>,
    /// Move actions executed, blocked or not.
    #[serde(default)]
    pub moves_attempted_total: u64,
    /// Move actions a barrier blocked. The `barrier` entry of
    /// [`WorldTracking::moves_blocked_total_by_cause`], kept under its own key
    /// because reports stored before that map existed carry only this one.
    #[serde(default)]
    pub moves_blocked_barrier_total: u64,
    /// Every blocked move by what blocked it, straight from
    /// `SimStats::move_actions_blocked_total_by_cause`: barriers, an occupied
    /// target, and the world edge. Their sum is every move the population
    /// attempted and did not make. Absent — not zeroed — in a report stored
    /// before these totals were carried.
    #[serde(default)]
    pub moves_blocked_total_by_cause: Option<MovesBlockedByCause>,
    /// Blocked moves of any cause — barrier, occupancy, or edge — that had a
    /// valid alternative target, by reader state. Counted over every move the
    /// population made, not only the ones made beside a barrier.
    #[serde(default)]
    pub moves_blocked_avoidable_by_reader_state: ByReaderState<u64>,
    /// Move attempts made from a cell that had at least one neighboring
    /// barrier, by reader state: the only moves at which reading the barrier
    /// ring could have changed anything, and the denominator of
    /// [`TrackedFractions::barrier_blocked_fraction_by_reader_state`].
    #[serde(default)]
    pub move_attempts_with_barrier_neighbor_by_reader_state: ByReaderState<u64>,
    /// Of those attempts, the ones a barrier blocked: the numerator of the
    /// same fraction.
    #[serde(default)]
    pub moves_blocked_barrier_with_barrier_neighbor_by_reader_state: ByReaderState<u64>,
    /// Eat actions that found no food, indexed like
    /// [`WorldTracking::typed_eats_total`] by the food type the action named.
    /// Absent — not zeroed — in a report stored before T14.F02, and absent
    /// from every checkpoint sample, which carries only the fields above.
    /// The same holds for each transferred block that follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed_eats_failed_total: Option<Vec<u64>>,
    /// Mesh dispatches that stopped because the creature ran out of energy
    /// mid-chain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_dispatches_energy_exhausted_total: Option<u64>,
    /// The mutation supply this case produced and where its events aimed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_supply: Option<MutationSupply>,
    /// What the carriers of an applied birth mutation did while they lived,
    /// pooled across every operator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_outcome_summary: Option<MutationOutcomeTotals>,
    /// The same lifetime totals split by the operator that produced them,
    /// keyed by `MutationOperator::as_key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_value_totals_by_operator: Option<BTreeMap<String, MutationOutcomeTotals>>,
    /// The same lifetime totals for carriers of a single-edge birth, keyed by
    /// the class of the vote sink the edge landed on, `drive` or `direction`
    /// (`drive_births`, T11.F30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mutation_value_totals_by_birth_edge_class: Option<BTreeMap<String, MutationOutcomeTotals>>,
    /// What the population's predation attempts did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predation: Option<PredationTracking>,
    /// What the population's give attempts did (T27.F03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giving: Option<GivingTracking>,
    /// What the population's pick-ups and placements did (T28.F01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<CarryingTracking>,
    /// What the population's digging and building did (T28.F02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<ConstructionTracking>,
    /// How eat and reproduce attempts ended (T16.F02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_attempts: Option<ActionAttemptsTracking>,
    /// Terminal-only applied death attribution; absent means unmeasured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mortality: Option<MortalityTracking>,
    /// Terminal-only removed-creature cohorts; absence is unmeasured, zeros are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reproductive_success_by_cognitive_class:
        Option<ReproductiveSuccessByCognitiveClassTracking>,
    /// Terminal-only applied energy flows; absent means unmeasured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy_flows: Option<EnergyFlowTracking>,
    /// Terminal-only conception outcomes (T03.F12); absent means unmeasured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gestation: Option<GestationTracking>,
    /// Terminal-only applied learning and changed-memory-write events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cognition: Option<CognitionTracking>,
    /// Terminal-only per-clade profile of the living population (T14.F07);
    /// absent means unmeasured, an empty `rows` means extinction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surviving_clade_profiles: Option<SurvivingCladeProfiles>,
}

/// How each founder clade with at least one living creature made its living,
/// one row per surviving `lineage_id` in ascending order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivingCladeProfiles {
    pub definition: String,
    pub rows: Vec<SurvivingCladeProfileRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivingCladeProfileRow {
    pub lineage_id: u32,
    pub size: u64,
    pub mean_energy: String,
    pub mean_age: String,
    pub mean_generation: String,
    pub mean_genome_size: String,
    /// Applied eats indexed by food type like
    /// [`WorldTracking::typed_eats_total`].
    pub eats_by_type: Vec<u64>,
    /// Attempts keyed by `ActionType::as_key`, all five keys always present.
    pub actions_by_type: BTreeMap<String, u64>,
    pub predation_kills: u64,
    pub predation_hits_taken: u64,
}

/// The readers' per-clade profiles of the living members, as report rows
/// ascending by lineage.
pub(super) fn bucket_surviving_clades(
    food_type_count: usize,
    members: impl IntoIterator<Item = CladeMemberReading>,
) -> Vec<SurvivingCladeProfileRow> {
    surviving_clade_profiles(food_type_count, members)
        .into_iter()
        .map(|clade| SurvivingCladeProfileRow {
            lineage_id: clade.lineage_id,
            size: clade.size,
            mean_energy: six(clade.mean_energy),
            mean_age: six(clade.mean_age),
            mean_generation: six(clade.mean_generation),
            mean_genome_size: six(clade.mean_genome_size),
            eats_by_type: clade.eats_by_type,
            actions_by_type: ActionType::ALL
                .into_iter()
                .zip(clade.actions_by_type)
                .map(|(action, count)| (action.as_key().to_string(), count))
                .collect(),
            predation_kills: clade.predation_kills,
            predation_hits_taken: clade.predation_hits_taken,
        })
        .collect()
}

/// Applied assignments and changes, without claiming useful learning or memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CognitionTracking {
    pub plasticity_updates_total: u64,
    pub plasticity_changes_total: u64,
    pub hebbian_updates_total: u64,
    pub hebbian_changes_total: u64,
    pub reward_modulated_updates_total: u64,
    pub reward_modulated_changes_total: u64,
    pub shared_memory_writes_changed_total: u64,
}

/// Counts keyed by ordinary food type, as a `Vec` indexed by type id: a dense
/// order fixed by the configured food types, so no `HashMap` iteration order
/// reaches the report.
fn by_food_type(
    sim: &v3_core::simulation::Simulation,
    counts: &std::collections::HashMap<v3_core::config::OrdinaryFoodTypeId, u64>,
) -> Vec<u64> {
    use v3_core::config::OrdinaryFoodTypeId;
    (0..sim.config.world.food.types.len())
        .map(|index| {
            counts
                .get(&OrdinaryFoodTypeId::new(index as u16))
                .copied()
                .unwrap_or(0)
        })
        .collect()
}

impl WorldTracking {
    /// The fields a sample's summary keeps (T30.F13 retention); every
    /// other field stays in the full report only.
    pub(super) const SAMPLE_SUMMARY_FIELDS: [&'static str; 3] = [
        "food_density_total",
        "grazed_cell_share",
        "grazing_modifier_mean",
    ];

    /// Read the cumulative per-world counters out of a running simulation.
    /// The T14.F02 transferred blocks are left absent here; only the
    /// end-of-run per-case block carries them, via
    /// [`WorldTracking::with_transferred_counters`].
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        use std::collections::HashMap;
        use v3_core::simulation::actions::{BarrierReaderState, MoveBlockedCause};
        let stats = &sim.stats;
        let by_reader_state = |counts: &HashMap<BarrierReaderState, u64>| {
            let count = |state: BarrierReaderState| counts.get(&state).copied().unwrap_or_default();
            ByReaderState {
                has_barrier_reader: count(BarrierReaderState::HasBarrierReader),
                no_barrier_reader: count(BarrierReaderState::NoBarrierReader),
            }
        };
        let blocked = |cause: MoveBlockedCause| {
            stats
                .move_actions_blocked_total_by_cause
                .get(&cause)
                .copied()
                .unwrap_or_default()
        };
        let by_cause = MovesBlockedByCause {
            barrier: blocked(MoveBlockedCause::Barrier),
            occupied: blocked(MoveBlockedCause::Occupied),
            out_of_bounds: blocked(MoveBlockedCause::OutOfBounds),
        };
        Self {
            typed_eats_total: by_food_type(sim, &stats.eat_actions_applied_total_by_type),
            food_density_total: stats
                .last_tick_food_total_density_by_type
                .iter()
                .map(|density| six(f64::from(*density)))
                .collect(),
            grazing_modifier_mean: stats
                .last_tick_food_grazing_modifier_mean_by_type
                .iter()
                .map(|modifier| six(f64::from(*modifier)))
                .collect(),
            grazed_cell_share: stats
                .last_tick_food_grazed_cell_share_by_type
                .iter()
                .map(|share| six(f64::from(*share)))
                .collect(),
            moves_attempted_total: stats.move_actions_attempted_total,
            moves_blocked_barrier_total: by_cause.barrier,
            moves_blocked_total_by_cause: Some(by_cause),
            moves_blocked_avoidable_by_reader_state: by_reader_state(
                &stats.move_actions_blocked_avoidable_total_by_reader_state,
            ),
            move_attempts_with_barrier_neighbor_by_reader_state: by_reader_state(
                &stats.move_attempts_with_barrier_neighbor_total_by_reader_state,
            ),
            moves_blocked_barrier_with_barrier_neighbor_by_reader_state: by_reader_state(
                &stats.move_blocked_barrier_with_barrier_neighbor_total_by_reader_state,
            ),
            typed_eats_failed_total: None,
            mesh_dispatches_energy_exhausted_total: None,
            mutation_supply: None,
            mutation_outcome_summary: None,
            mutation_value_totals_by_operator: None,
            mutation_value_totals_by_birth_edge_class: None,
            predation: None,
            giving: None,
            carrying: None,
            construction: None,
            action_attempts: None,
            mortality: None,
            reproductive_success_by_cognitive_class: None,
            energy_flows: None,
            gestation: None,
            cognition: None,
            surviving_clade_profiles: None,
        }
    }

    /// Add the T14.F02 transferred counters, which only the end-of-run
    /// per-case block carries. Checkpoint samples stay at the shape they had
    /// before T14.F02, so a stored report keeps one copy of these totals per
    /// case rather than one per sampled tick.
    pub(super) fn with_transferred_counters(self, sim: &v3_core::simulation::Simulation) -> Self {
        let stats = &sim.stats;
        Self {
            cognition: Some(CognitionTracking {
                plasticity_updates_total: stats.plasticity_updates_total,
                plasticity_changes_total: stats.plasticity_changes_total,
                hebbian_updates_total: stats.hebbian_updates_total,
                hebbian_changes_total: stats.hebbian_changes_total,
                reward_modulated_updates_total: stats.reward_modulated_updates_total,
                reward_modulated_changes_total: stats.reward_modulated_changes_total,
                shared_memory_writes_changed_total: stats.shared_memory_writes_changed_total,
            }),
            mortality: Some(MortalityTracking {
                definition: "applied-mortality-v3".into(),
                deaths_total: stats.mortality.deaths_total,
                by_cause: v3_core::ledger::DeathCause::ALL
                    .into_iter()
                    .map(|cause| (cause.as_key().to_string(), stats.mortality.count(cause)))
                    .collect(),
            }),
            reproductive_success_by_cognitive_class: Some(
                ReproductiveSuccessByCognitiveClassTracking {
                    definition: "reproductive-success-by-cognitive-class-v1".into(),
                    by_class: v3_core::simulation::reproductive_success::CognitiveClass::ALL
                        .into_iter()
                        .map(|class| {
                            (
                                class.as_key().to_string(),
                                stats
                                    .reproductive_success_by_cognitive_class
                                    .totals(class)
                                    .into(),
                            )
                        })
                        .collect(),
                },
            ),
            energy_flows: Some((&stats.energy_flows).into()),
            gestation: Some(GestationTracking::observe(sim)),
            typed_eats_failed_total: Some(by_food_type(
                sim,
                &stats.eat_actions_failed_total_by_type,
            )),
            mesh_dispatches_energy_exhausted_total: Some(
                stats.mesh_dispatches_energy_exhausted_total,
            ),
            mutation_supply: Some(MutationSupply {
                events_attempted_total: stats.mutation_events_attempted_total,
                events_applied_total: stats.mutation_events_applied_total,
                events_skipped_total: stats.mutation_events_skipped_total,
                executed_target_total: stats.mutation_executed_target_total,
                reachable_target_total: stats.mutation_reachable_target_total,
                unreachable_target_total: stats.mutation_unreachable_target_total,
                not_applicable_target_total: stats.mutation_not_applicable_target_total,
                graph_edges_detached_total: stats.graph_edges_detached_total,
                bundles_removed_total: stats.bundles_removed_total,
                attribute_changes_by_broadcast: stats
                    .mutation_attribute_changes_total_by_broadcast
                    .into(),
                operator_funnel_by_operator: stats
                    .mutation_operator_funnel_total_by_operator
                    .iter()
                    .map(|(operator, funnel)| (operator.as_key().to_string(), funnel.into()))
                    .collect(),
            }),
            mutation_outcome_summary: Some((&stats.mutation_outcome_summary).into()),
            mutation_value_totals_by_operator: Some(
                stats
                    .mutation_value_totals_by_operator
                    .iter()
                    .map(|(operator, totals)| (operator.as_key().to_string(), totals.into()))
                    .collect(),
            ),
            mutation_value_totals_by_birth_edge_class: Some(
                stats
                    .mutation_value_totals_by_birth_edge_class
                    .iter()
                    .map(|(class, totals)| (class.as_key().to_string(), totals.into()))
                    .collect(),
            ),
            predation: Some(PredationTracking {
                actions_attempted_total: stats.predation_actions_attempted_total,
                actions_transferred_total: stats.predation_actions_transferred_total,
                actions_rejected_total: stats.predation_actions_rejected_total,
                kills_total: stats.predation_kills_total,
                actions_by_result: stats
                    .predation_actions_by_result
                    .iter()
                    .map(|(result, count)| (result.as_key().to_string(), *count))
                    .collect(),
            }),
            giving: Some(GivingTracking {
                actions_attempted_total: stats.give_actions_attempted_total,
                actions_transferred_total: stats.give_actions_transferred_total,
                actions_rejected_total: stats.give_actions_rejected_total,
                actions_by_result: stats
                    .give_actions_by_result
                    .iter()
                    .map(|(result, count)| (result.as_key().to_string(), *count))
                    .collect(),
            }),
            carrying: Some(CarryingTracking::observe(sim)),
            action_attempts: Some(ActionAttemptsTracking::observe(stats)),
            surviving_clade_profiles: Some(SurvivingCladeProfiles {
                definition: "surviving-clade-profile-v1".into(),
                rows: bucket_surviving_clades(
                    sim.config.world.food.types.len(),
                    sim.creatures.values().map(CladeMemberReading::observe),
                ),
            }),
            ..self
        }
    }

    /// The run-end `construction` block against the tick-zero walls
    /// (T28.F02), one per case like the transferred counters.
    pub(super) fn with_construction(
        self,
        sim: &v3_core::simulation::Simulation,
        tick_zero: TickZeroWalls,
    ) -> Self {
        Self {
            construction: Some(ConstructionTracking::observe(sim, tick_zero)),
            ..self
        }
    }

    /// The rates these totals imply, each against its own denominator: a
    /// type's eat share against every applied Eat, `blocked_move_fraction` and
    /// the avoidable share against every move attempted, and the
    /// barrier-blocked fraction against that reader state's own attempts made
    /// beside a barrier. Only the last is a per-state rate.
    pub(super) fn fractions(&self) -> TrackedFractions {
        let eats: u64 = self.typed_eats_total.iter().sum();
        let attempted = self.moves_attempted_total;
        let avoidable = &self.moves_blocked_avoidable_by_reader_state;
        let beside = &self.move_attempts_with_barrier_neighbor_by_reader_state;
        let blocked_beside = &self.moves_blocked_barrier_with_barrier_neighbor_by_reader_state;
        TrackedFractions {
            typed_eat_share: self
                .typed_eats_total
                .iter()
                .map(|typed| fraction_or_undefined(*typed, eats))
                .collect(),
            blocked_move_fraction: fraction_or_undefined(
                self.moves_blocked_barrier_total,
                attempted,
            ),
            barrier_blocked_fraction_by_reader_state: ByReaderState {
                has_barrier_reader: fraction_or_undefined(
                    blocked_beside.has_barrier_reader,
                    beside.has_barrier_reader,
                ),
                no_barrier_reader: fraction_or_undefined(
                    blocked_beside.no_barrier_reader,
                    beside.no_barrier_reader,
                ),
            },
            avoidable_blocked_share_of_all_moves_by_reader_state: ByReaderState {
                has_barrier_reader: fraction_or_undefined(avoidable.has_barrier_reader, attempted),
                no_barrier_reader: fraction_or_undefined(avoidable.no_barrier_reader, attempted),
            },
        }
    }
}

retained_struct! {
    retention: Retention;
    /// One persistence sample, taken after `run_tick` on every executed tick
    /// that is a multiple of [`SAMPLE_EVERY_TICKS`] and on the last executed
    /// tick: the tick, the population, the cumulative births, the
    /// population's blocks and the per-world counters, the last two
    /// flattened so a sample serializes as one flat record.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PersistenceSample {
        pub tick: u64 => Retention::Kept,
        pub population: u64 => Retention::Kept,
        /// Cumulative `reproduction_actions_spawned_total` at this tick.
        pub births_total: u64 => Retention::FullReport,
        #[serde(flatten)]
        pub blocks: SampleBlocks => Retention::Flattened,
        #[serde(flatten)]
        pub tracking: WorldTracking => Retention::Flattened,
    }
}

retained_struct! {
    retention: Retention;
    /// The population blocks a checkpoint sample carries, read from
    /// post-tick state by the readers on sampled ticks only, each block
    /// applying its own extinction rule.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct SampleBlocks {
        /// The benchmark mean energy (`f64`). `null` at extinction.
        pub mean_energy: Option<String> => Retention::Kept,
        /// Mean genome size of the living population, junk included. `null`
        /// at extinction and absent in reports stored before T14.F04.
        #[serde(default)]
        pub mean_genome_size: Option<String> => Retention::Kept,
        /// Mean mesh node count of the living population. `null` at
        /// extinction and absent in reports stored before T14.F04.
        #[serde(default)]
        pub mean_mesh_nodes: Option<String> => Retention::Kept,
        /// Mean generation of the living population. `null` at extinction
        /// and absent in reports stored before T14.F04.
        #[serde(default)]
        pub mean_generation: Option<String> => Retention::FullReport,
        /// Mean count of wired output sinks (at least one edge) per living
        /// creature: the per-sink unit T25.F02 stopped charging. `null` at
        /// extinction and absent in reports stored before T25.F02.
        #[serde(default)]
        pub mean_wired_sinks: Option<String> => Retention::Kept,
        /// Founder clades with at least one living creature — a true `0` at
        /// extinction, absent in reports stored before T14.F04.
        #[serde(default)]
        pub surviving_founder_clade_count: Option<u64> => Retention::Kept,
        /// Shannon entropy of the living clade distribution, in nats.
        /// `UNDEFINED` at extinction and absent in reports stored before
        /// T14.F04.
        #[serde(default)]
        pub shannon_entropy_nats: Option<String> => Retention::Kept,
        /// What the living population can perceive and remember at this
        /// tick. A true all-zero census at extinction, absent in reports
        /// stored before T14.F08.
        #[serde(default)]
        pub sensor_census: Option<SensorCensus> => Retention::Kept,
        /// Where the living population stands, on a fixed 16x16 grid over
        /// the world. A true all-zero grid at extinction, absent in reports
        /// stored before T14.F10.
        #[serde(default)]
        pub occupancy_grid: Option<OccupancyGrid> => Retention::Kept,
        /// The bundles the living population carries, by wiring (T25.F11,
        /// `bundles-v1`). `null` at extinction, absent in reports stored
        /// before T25.F11.
        #[serde(default)]
        pub bundles: Option<super::bundles::Bundles> => Retention::Projected(super::bundles::Bundles::RETENTION),
        /// The plastic edges the living population carries on reachable
        /// nodes (T25.F06), beside `sensor_census`. A true all-zero census at
        /// extinction, absent in reports stored before T25.F06.
        #[serde(default)]
        pub plasticity_census: Option<PlasticityCensusBlock> => Retention::Kept,
        /// The living population's heritable energy capacity (T26.F02).
        /// `null` at extinction and absent in reports stored before T26.F02.
        #[serde(default)]
        pub capacity: Option<super::capacity::CapacityDistribution> => Retention::Kept,
        /// The living population's two heritable exchange shares (T27.F03).
        /// `null` at extinction and absent in reports stored before T27.F03.
        #[serde(default)]
        pub shares: Option<super::capacity::ShareDistributions> => Retention::Kept,
        /// The living population's colour and kin-tag spread (T29.F02).
        /// `null` at extinction and absent in reports stored before T29.F02.
        #[serde(default)]
        pub body: Option<super::body::BodyBlock> => Retention::Kept,
        /// The grid's barrier cells (T28.F02): the wall count over time.
        /// Absent in reports stored before T28.F02.
        #[serde(default)]
        pub barrier_cells: Option<u64> => Retention::Kept,
        /// Cumulative carrying and construction activity (T28.F02). Absent
        /// in reports stored before T28.F02.
        #[serde(default)]
        pub construction_counts: Option<ConstructionCounts> => Retention::Kept,
        /// The living population's held signals and their writers
        /// (T27.F02, `signals-v1`). `null` at extinction and absent in
        /// reports stored before T27.F02.
        #[serde(default)]
        pub signals: Option<super::signals::SignalsBlock> => Retention::Kept,
    }
}

impl SampleBlocks {
    /// The blocks of `sim`'s living population: the means and the
    /// distributions `null` at extinction, the clade count, entropy,
    /// censuses and grid always present.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        let census = PopulationCensus::of(sim);
        let alive = !census.is_empty();
        let means = census.structure_means();
        let (surviving_founder_clade_count, shannon_entropy_nats) =
            clade_diversity(census.lineage_ids());
        let mean = |value: f64| alive.then(|| six(value));
        Self {
            mean_energy: census.mean_energy().map(six),
            mean_genome_size: mean(means.genome_size),
            mean_mesh_nodes: mean(means.mesh_nodes),
            mean_generation: mean(means.generation),
            mean_wired_sinks: mean(means.wired_sinks),
            surviving_founder_clade_count: Some(surviving_founder_clade_count),
            shannon_entropy_nats: Some(shannon_entropy_nats),
            sensor_census: Some(SensorCensus::observe(sim)),
            occupancy_grid: Some(OccupancyGrid::observe(sim)),
            bundles: super::bundles::Bundles::observe(sim),
            plasticity_census: Some(PlasticityCensusBlock::observe(sim)),
            capacity: super::capacity::CapacityDistribution::observe(sim),
            shares: super::capacity::ShareDistributions::observe(sim),
            body: super::body::BodyBlock::observe(sim),
            barrier_cells: Some(sim.world.barrier_count()),
            construction_counts: Some(ConstructionCounts::observe(sim)),
            signals: super::signals::SignalsBlock::observe(sim),
        }
    }
}

/// One (pathway, surface) cell of a checkpoint's plasticity census.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlasticEdgeRow {
    /// `hebbian` or `reward_modulated`.
    pub learning: String,
    /// `compute` or `sink`.
    pub surface: String,
    pub edges: u64,
    /// Sum of `|learned - birth|` over the initialized edges (T25.F09).
    pub drift_sum: String,
    /// Initialized edges at their clamp.
    pub at_clamp: u64,
}

/// One retention bin of a checkpoint's plastic edges or learned scales
/// (T25.F09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionRow {
    /// `none`, `1e-3`, `1e-2`, `1e-1` or `1`.
    pub key: String,
    pub count: u64,
    /// Entries with a learned own quantity or an initialized scale.
    pub initialized: u64,
    /// Sum of `|learned - birth|` over the initialized entries.
    pub drift_sum: String,
    /// Initialized entries at their clamp or bound.
    pub at_bound: u64,
}

impl RetentionRow {
    fn rows(
        cells: impl Iterator<
            Item = (
                &'static str,
                v3_core::neighborhood::plasticity_census::RetentionCell,
            ),
        >,
    ) -> Vec<Self> {
        cells
            .map(|(key, cell)| Self {
                key: key.to_owned(),
                count: cell.count,
                initialized: cell.initialized,
                drift_sum: six(cell.drift_sum),
                at_bound: cell.at_bound,
            })
            .collect()
    }
}

/// One key's plastic-edge count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlasticKeyRow {
    pub key: String,
    pub edges: u64,
}

impl PlasticKeyRow {
    fn rows(keys: impl Iterator<Item = (&'static str, u64)>) -> Vec<Self> {
        keys.map(|(key, edges)| Self {
            key: key.to_owned(),
            edges,
        })
        .collect()
    }
}

/// One inheritance cell of a checkpoint's learned scales (T25.F07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedScaleRow {
    /// `darwinian` or `lamarckian`: the bundle's `scale_learning`'s
    /// `lamarckian` (T25.F12).
    pub inheritance: String,
    pub scales: u64,
    /// Sum of `|learned - birth|` over the initialized scale learners
    /// (T25.F09).
    pub drift_sum: String,
    /// Initialized scale learners at their clamp.
    pub at_bound: u64,
}

/// One (outcome channel, surface) cell of a checkpoint's reward-modulated
/// edge learners (T31.F01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RewardSourceEdgeRow {
    /// `energy_delta`, `action_success`, `damage_delta` or
    /// `offspring_success`: the channel the learner listens to.
    pub reward_source: String,
    /// `compute` or `sink`.
    pub surface: String,
    pub edges: u64,
}

/// One outcome channel's reward-modulated scale learners at a checkpoint
/// (T31.F01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RewardSourceScaleRow {
    pub reward_source: String,
    pub scales: u64,
}

/// The plasticity census of one checkpoint (T25.F06, T25.F07, T25.F09,
/// T31.F01): living creatures, carriers (a learner on a reachable node,
/// T25.F12), the reachable edge learners by (pathway, surface), by rule, by
/// inheritance, by source and by retention, the learned scales by
/// inheritance and by retention, and the reward-modulated edge learners by
/// (outcome channel, surface) and scale learners by outcome channel, every
/// row always present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlasticityCensusBlock {
    pub creatures: u64,
    pub carriers: u64,
    pub edges: Vec<PlasticEdgeRow>,
    pub edges_by_rule: Vec<PlasticKeyRow>,
    pub edges_by_inheritance: Vec<PlasticKeyRow>,
    /// Edge learners by source (`lone`, `own`, `member_default`), since
    /// T25.F12; empty in a report stored before it.
    #[serde(default)]
    pub edges_by_source: Vec<PlasticKeyRow>,
    /// Since T25.F07; empty in a report stored before it.
    #[serde(default)]
    pub scales: Vec<LearnedScaleRow>,
    /// Since T25.F09; empty in a report stored before it.
    #[serde(default)]
    pub edges_by_retention: Vec<RetentionRow>,
    /// Since T25.F09; empty in a report stored before it.
    #[serde(default)]
    pub scales_by_retention: Vec<RetentionRow>,
    /// Since T31.F01; empty in a report stored before it.
    #[serde(default)]
    pub edges_by_reward_source: Vec<RewardSourceEdgeRow>,
    /// Since T31.F01; empty in a report stored before it.
    #[serde(default)]
    pub scales_by_reward_source: Vec<RewardSourceScaleRow>,
}

impl PlasticityCensusBlock {
    /// Census the living population from post-tick state through the
    /// learned state's view; executes no brain.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        use v3_core::neighborhood::plasticity_census::PlasticityCensus;
        let census = PlasticityCensus::observe(sim.creatures.values().map(|creature| {
            (
                creature.reachable_nodes(),
                creature.graph_runtime().learned(),
            )
        }));
        Self {
            creatures: census.creatures,
            carriers: census.carriers,
            edges: census
                .cells()
                .map(|(learning, surface, cell)| PlasticEdgeRow {
                    learning: learning.to_owned(),
                    surface: surface.to_owned(),
                    edges: cell.edges,
                    drift_sum: six(cell.drift_sum),
                    at_clamp: cell.at_clamp,
                })
                .collect(),
            edges_by_rule: PlasticKeyRow::rows(census.rule_counts()),
            edges_by_inheritance: PlasticKeyRow::rows(census.inheritance_counts()),
            edges_by_source: PlasticKeyRow::rows(census.source_counts()),
            scales: census
                .scale_cells()
                .map(|(inheritance, cell)| LearnedScaleRow {
                    inheritance: inheritance.to_owned(),
                    scales: cell.scales,
                    drift_sum: six(cell.drift_sum),
                    at_bound: cell.at_bound,
                })
                .collect(),
            edges_by_retention: RetentionRow::rows(census.edge_retention_cells()),
            scales_by_retention: RetentionRow::rows(census.scale_retention_cells()),
            edges_by_reward_source: census
                .reward_source_cells()
                .map(|(reward_source, surface, edges)| RewardSourceEdgeRow {
                    reward_source: reward_source.to_owned(),
                    surface: surface.to_owned(),
                    edges,
                })
                .collect(),
            scales_by_reward_source: census
                .reward_source_scales()
                .map(|(reward_source, scales)| RewardSourceScaleRow {
                    reward_source: reward_source.to_owned(),
                    scales,
                })
                .collect(),
        }
    }
}

/// The occupancy grid of one checkpoint: two parallel row-major arrays of
/// length `cells_x * cells_y`, always emitted in full.
///
/// An unoccupied cell is a `0` in both arrays, never an absence, so a reader
/// never reconstructs the grid shape from which cells appear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OccupancyGrid {
    pub cells_x: u16,
    pub cells_y: u16,
    /// Living creatures per cell, row-major.
    pub population: Vec<u64>,
    /// Distinct founder clades per cell, row-major. A clade counts once per
    /// cell however many of its creatures stand there.
    pub distinct_clades: Vec<u64>,
}

impl OccupancyGrid {
    /// Aggregate the living population's positions from post-tick state. Pure
    /// integer counting over an ordered structure: no RNG is consumed, and the
    /// creature iteration order does not reach the result.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        let grid = occupancy_grid(
            sim.world.width,
            sim.world.height,
            sim.creatures
                .values()
                .map(|creature| (creature.position, creature.lineage_id)),
        );
        Self {
            cells_x: OCCUPANCY_CELLS_PER_AXIS,
            cells_y: OCCUPANCY_CELLS_PER_AXIS,
            population: grid.population.to_vec(),
            distinct_clades: grid.distinct_clades.to_vec(),
        }
    }
}

/// One world input key's row in a checkpoint census.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldInputCensusRow {
    /// `WorldInputKey::as_key()`: the food-typed transport key.
    pub key: String,
    /// Living creatures holding at least one live reference to this key. A
    /// creature counts once however many instructions or edges reference it.
    pub creatures: u64,
    /// Living creatures whose most recent mesh run resolved the key: the
    /// `read` count of `neighborhood::sensor_census`, the definition
    /// `petri.tick.sensor_read` exports (T27.F02). Absent in reports stored
    /// before T27.F02.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<u64>,
}

/// One decision-state input's row in a checkpoint census (T19.F05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionInputCensusRow {
    /// `DecisionInputKey::as_key()`.
    pub key: String,
    /// Living creatures holding at least one live reference to this input.
    pub creatures: u64,
}

/// The sensor usage census of one checkpoint: living creatures per world input
/// key and per decision-state input, and the three stateful-reach counts.
///
/// Every key the run's world can present has a row, so a `0` reads as "no
/// living creature references this" rather than as an absent key. Rows are in
/// `WorldInputKey` order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SensorCensus {
    pub world_inputs: Vec<WorldInputCensusRow>,
    /// The five decision-state inputs (T19.F05), always present in catalog
    /// order. Defaulted so summaries written before T19.F05 still load.
    #[serde(default)]
    pub decision_inputs: Vec<DecisionInputCensusRow>,
    /// Living creatures a live reference of which reads a shared-memory slot.
    /// `shared_memory` persists across ticks, so a same-tick read counts.
    pub creatures_reading_shared_memory: u64,
    /// Living creatures holding a live compute node with persisted state.
    pub creatures_with_stateful_node: u64,
    /// Living creatures reading either stateful source.
    pub creatures_with_any_stateful_read: u64,
}

impl SensorCensus {
    /// Census the living population from post-tick state. Pure structure: it
    /// reads genomes and cached reachability and executes no brain.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Self {
        let census = ReferenceCensus::of(sim);
        let read: BTreeMap<_, _> = sensor_use_of(sim)
            .into_iter()
            .map(|row| (row.key, row.read))
            .collect();
        Self {
            world_inputs: census
                .world_inputs
                .into_iter()
                .map(|(key, creatures)| WorldInputCensusRow {
                    key: key.as_key(),
                    creatures,
                    read: Some(read[&key]),
                })
                .collect(),
            decision_inputs: DecisionInputKey::ALL
                .into_iter()
                .zip(census.decision_inputs)
                .map(|(key, creatures)| DecisionInputCensusRow {
                    key: key.as_key().to_string(),
                    creatures,
                })
                .collect(),
            creatures_reading_shared_memory: census.reading_shared_memory,
            creatures_with_stateful_node: census.with_stateful_node,
            creatures_with_any_stateful_read: census.with_any_stateful_read,
        }
    }
}

/// Accumulates the per-seed persistence observations defined by the T01.F11
/// spec. It never touches the simulation, so it is unit-testable from
/// synthetic observations alone.
#[derive(Debug)]
pub(super) struct PersistenceAccumulator {
    horizon: u64,
    population: u64,
    minimum_population: u64,
    peak_population: u64,
    peak_tick: u64,
    extinction_tick: Option<u64>,
    plateau_sum: u64,
    plateau_ticks: u64,
    samples: Vec<PersistenceSample>,
}

impl PersistenceAccumulator {
    /// `seeded_population` is the founder count observed at tick 0, before
    /// any tick has run: the first peak and minimum candidate.
    pub(super) fn new(horizon: u64, seeded_population: u64) -> Self {
        Self {
            horizon,
            population: seeded_population,
            minimum_population: seeded_population,
            peak_population: seeded_population,
            peak_tick: 0,
            extinction_tick: None,
            plateau_sum: 0,
            plateau_ticks: 0,
            samples: Vec::new(),
        }
    }

    /// The plateau window is the ticks strictly after `0.75 x horizon`,
    /// compared in exact integer arithmetic.
    fn in_plateau_window(&self, tick: u64) -> bool {
        tick * 4 > self.horizon * 3
    }

    /// A tick is sampled when it is a multiple of [`SAMPLE_EVERY_TICKS`] or is
    /// the last executed tick — the horizon, or the extinction tick that ends
    /// the run early. One condition, so the final tick is never duplicated.
    fn is_sampled(&self, tick: u64, population: u64) -> bool {
        tick.is_multiple_of(SAMPLE_EVERY_TICKS) || tick == self.horizon || population == 0
    }

    /// Record one executed tick. `blocks` and `tracking` are evaluated only
    /// on sampled ticks, which keeps the population passes and the
    /// per-world counter reads to the predeclared cadence.
    pub(super) fn observe(
        &mut self,
        tick: u64,
        population: u64,
        births_total: u64,
        blocks: impl FnOnce() -> SampleBlocks,
        tracking: impl FnOnce() -> WorldTracking,
    ) {
        self.population = population;
        self.minimum_population = self.minimum_population.min(population);
        if population > self.peak_population {
            self.peak_population = population;
            self.peak_tick = tick;
        }
        if population == 0 && self.extinction_tick.is_none() {
            self.extinction_tick = Some(tick);
        }
        if self.in_plateau_window(tick) {
            self.plateau_sum += population;
            self.plateau_ticks += 1;
        }
        if self.is_sampled(tick, population) {
            self.samples.push(PersistenceSample {
                tick,
                population,
                births_total,
                blocks: blocks(),
                tracking: tracking(),
            });
        }
    }

    pub(super) fn finish(self, seed: u64) -> PopulationPersistenceSeed {
        PopulationPersistenceSeed {
            seed,
            extinction_tick: self.extinction_tick,
            minimum_population: self.minimum_population,
            final_population: self.population,
            peak_population: self.peak_population,
            peak_tick: self.peak_tick,
            plateau_population: (self.plateau_ticks > 0)
                .then(|| ratio(self.plateau_sum, self.plateau_ticks)),
            // The last executed tick is always sampled, so the run's final
            // mean energy is the last sample's.
            mean_energy: self
                .samples
                .last()
                .and_then(|s| s.blocks.mean_energy.clone()),
            samples: self.samples,
        }
    }
}

// ── Seed execution ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests;
