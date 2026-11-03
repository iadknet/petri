use rand::rngs::SmallRng;
use slotmap::{SecondaryMap, SlotMap};

use crate::config::SimulationConfig;
use crate::contracts::{CreatureId, Direction, Position, CARRY_SLOT_COUNT};
use crate::creature::action_log::ActionLog;
use crate::creature::carry::{Carried, CarriedSlots};
use crate::creature::state::CreatureState;
use crate::genome::structural_companions;
use crate::kernel::paint::{PaintPoint, PaintStats, PaintTool};
use crate::kernel::{FoodStreamKey, WorldState};
use crate::ledger::{BarrierFlow, DeathCause, MaterialFlow};
use crate::simulation::actions::{raise_barrier, ActionInputs};
use crate::simulation::reproductive_success::CognitiveClass;
use crate::simulation::stats::{MutationOutcomeObservation, SimStats};

const SHORT_SURVIVAL_HORIZON_TICKS: u64 = 32;
const LONG_SURVIVAL_HORIZON_TICKS: u64 = 128;

/// Central simulation container.
///
/// Holds world state, creature slotmap, tick counter, config, and the simulation RNG.
/// The RNG is private to maintain determinism — only `seeding` and `tick` modules
/// drive it directly.
pub struct Simulation {
    pub world: WorldState,
    pub creatures: SlotMap<CreatureId, CreatureState>,
    /// Per-creature action logs, parallel to `creatures`. Observational only.
    pub action_logs: SecondaryMap<CreatureId, ActionLog>,
    pub tick: u64,
    pub config: SimulationConfig,
    pub stats: SimStats,
    /// Private RNG seeded at startup; used for turn-queue shuffling, reproduction, etc.
    pub(crate) rng: SmallRng,
    /// The food growth stream key, derived from the run seed (T24.F02); food
    /// growth never draws from `rng`.
    pub(crate) food_stream_key: FoodStreamKey,
}

impl Simulation {
    /// Create a `Simulation` from pre-built components, seeding the internal RNG from `seed`.
    ///
    /// Prefer [`crate::simulation::seed_simulation`] for normal simulation startup.
    /// This constructor exists for tests that need fine-grained control over world state.
    pub fn new(
        mut world: WorldState,
        creatures: SlotMap<CreatureId, CreatureState>,
        tick: u64,
        config: SimulationConfig,
        seed: u64,
    ) -> Self {
        use rand::SeedableRng;
        // Ensure the world's FoodResource uses the simulation's food config.
        world.reconfigure_food(config.world.food.clone());
        let mut stats = SimStats::default();
        stats.energy_flows.food_intake_by_type = vec![0.0; config.world.food.types.len()];
        stats.material_flows.grow_to(world.food().food_type_count());
        Self {
            world,
            creatures,
            action_logs: SecondaryMap::new(),
            tick,
            config,
            stats,
            rng: SmallRng::seed_from_u64(seed),
            food_stream_key: FoodStreamKey::from_run_seed(seed),
        }
    }

    /// Number of living creatures in this simulation.
    pub fn creature_count(&self) -> usize {
        self.creatures.len()
    }

    /// Current tick number (incremented by `run_tick`).
    pub fn tick_number(&self) -> u64 {
        self.tick
    }

    /// The one runtime reconfiguration (T28.F01): install `config`, carry
    /// the world's food over to its food config, grow the material ledger
    /// to the new type count (never shrinking it, so a retired type keeps
    /// its history) and discard carried food of a type the new catalog no
    /// longer has. A lowered `max_density` leaves carried food as it is:
    /// placement applies the bound.
    pub fn reconfigure(&mut self, config: SimulationConfig) {
        self.world.reconfigure_food(config.world.food.clone());
        self.config = config;
        let type_count = self.world.food().food_type_count();
        self.stats.material_flows.grow_to(type_count);
        let flows = &mut self.stats.material_flows;
        for creature in self.creatures.values_mut() {
            for slot in 0..CARRY_SLOT_COUNT {
                let Some(Carried::Food { type_idx, amount }) = creature.carried.get(slot) else {
                    continue;
                };
                if usize::from(type_idx.get()) >= type_count {
                    creature.carried.take(slot);
                    flows.book(MaterialFlow::FoodReconfigureDiscarded, type_idx, amount);
                }
            }
        }
    }

    /// Apply a paint stroke, mutating world grids and evicting any creatures under barriers.
    pub fn apply_paint(
        &mut self,
        tool: PaintTool,
        brush_half_extent: u8,
        points: &[PaintPoint],
    ) -> PaintStats {
        let max_density = self.config.world.food.max_density;
        let (stats, evicted) =
            self.world
                .apply_paint_stroke(tool, brush_half_extent, points, max_density);
        for id in evicted {
            self.remove_creature(id);
        }
        stats
    }

    /// Names the creature a sample records (T21.F04), so a removal before the
    /// sample's next tick, by any path, keeps its cause for the sample.
    /// `run_tick` sets the same name at each tick's start.
    #[cfg(feature = "telemetry-seams")]
    pub fn observe_creature(&mut self, id: CreatureId) {
        self.stats.observed_creature = Some(id);
    }

    /// The narrow inputs one action resolves over (T30.F06).
    pub(crate) fn action_inputs(&mut self) -> ActionInputs<'_> {
        ActionInputs {
            creatures: &mut self.creatures,
            world: &mut self.world,
            config: &self.config,
            flows: &mut self.stats.energy_flows,
            material: &mut self.stats.material_flows,
            tick: self.tick,
        }
    }

    /// Remove one creature and record mortality and exit-time lifetime aggregates.
    pub fn remove_creature(&mut self, id: CreatureId) {
        if let Some(creature) = self.creatures.remove(id) {
            let cause = if creature.energy > 0.0 {
                self.stats.energy_flows.external_removal_loss += f64::from(creature.energy);
                DeathCause::ExternalRemoval
            } else {
                creature
                    .pending_death_cause
                    .unwrap_or(DeathCause::Unattributed)
            };
            self.stats.mortality.record(cause);
            self.settle_carried(creature.carried, creature.position, cause);
            // A litter dies with its parent (T03.F12): no child, no death.
            if let Some(pending) = creature.pending_birth {
                self.stats.energy_flows.gestation_lost += f64::from(pending.litter_energy);
                self.stats.gestations_lost_parent_death_total += 1;
            }
            #[cfg(feature = "telemetry-seams")]
            if self.stats.observed_creature == Some(id) {
                self.stats.observed_removal = Some((id, cause));
            }
            self.stats.reproductive_success_by_cognitive_class.record(
                CognitiveClass::from_companions(&structural_companions(creature.genome())),
                creature.offspring_spawned_count,
                creature.age,
            );
            let observation = build_mutation_outcome_observation(&creature, &self.config);
            let evaluation = self
                .stats
                .classify_mutation_outcome(creature.generation, observation.viability_score);

            if !creature.birth_mutation_operators.is_empty() {
                self.stats
                    .mutation_outcome_summary
                    .record_outcome(observation, evaluation);
            }

            for operator in creature.birth_mutation_operators.iter().copied() {
                self.stats
                    .mutation_value_totals_by_operator
                    .entry(operator)
                    .or_default()
                    .record_outcome(observation, evaluation);
            }
            if let Some(class) = creature.birth_edge_class {
                self.stats
                    .mutation_value_totals_by_birth_edge_class
                    .entry(class)
                    .or_default()
                    .record_outcome(observation, evaluation);
            }
            self.world.remove_creature(creature.position);
        }
        self.action_logs.remove(id);
    }

    /// Settle a removed creature's carried items, exactly once (T28.F01,
    /// T28.F02), slot by slot in index order against the current world: an
    /// administrative removal discards them. A death drops each slot's food
    /// on `cell`, the share that does not fit (a full cell, or one already a
    /// barrier) booked as the failed death drop, and raises slot `i`'s
    /// barrier on `cell`'s neighbour in `[N, E, S, W][i]` by
    /// [`raise_barrier`], destroying it when that cell is off-world or
    /// refused. The dying creature still occupies `cell`, so a neighbour that
    /// wraps onto it is refused.
    fn settle_carried(&mut self, carried: CarriedSlots, cell: Position, cause: DeathCause) {
        const DROP_DIRECTIONS: [Direction; CARRY_SLOT_COUNT] =
            [Direction::N, Direction::E, Direction::S, Direction::W];
        let flows = &mut self.stats.material_flows;
        for (slot, item) in carried.iter() {
            let Carried::Food { type_idx, amount } = item else {
                let flow = if cause == DeathCause::ExternalRemoval {
                    BarrierFlow::RemovalDiscarded
                } else if self
                    .world
                    .resolve_neighbor(cell, DROP_DIRECTIONS[slot])
                    .is_some_and(|target| raise_barrier(&mut self.world, flows, target))
                {
                    BarrierFlow::DeathDropped
                } else {
                    BarrierFlow::DeathDropDestroyed
                };
                flows.book_barrier(flow);
                continue;
            };
            if cause == DeathCause::ExternalRemoval {
                flows.book(MaterialFlow::FoodRemovalDiscarded, type_idx, amount);
                continue;
            }
            let dropped = self.world.add_food(cell, type_idx, amount);
            flows.book(MaterialFlow::FoodDeathDropped, type_idx, dropped);
            flows.book(
                MaterialFlow::FoodDeathDropOverflow,
                type_idx,
                amount - dropped,
            );
        }
    }
}

fn build_mutation_outcome_observation(
    creature: &CreatureState,
    config: &SimulationConfig,
) -> MutationOutcomeObservation {
    let survived_short_horizon = creature.age >= SHORT_SURVIVAL_HORIZON_TICKS;
    let survived_long_horizon = creature.age >= LONG_SURVIVAL_HORIZON_TICKS;
    let reproduced_once = creature.offspring_spawned_count > 0;
    let mean_lifetime_energy = if creature.lifetime_energy_sample_count > 0 {
        creature.lifetime_energy_sum / creature.lifetime_energy_sample_count as f64
    } else {
        f64::from(creature.energy.max(0.0))
    };
    let blocked_move_total = creature.lifetime_blocked_move_count;
    let invalid_reproduce_total = creature.lifetime_invalid_reproduce_count;
    let invalid_action_total = blocked_move_total + invalid_reproduce_total;
    let action_attempted_total = creature.lifetime_action_attempted_count.max(1);
    let invalid_action_rate = invalid_action_total as f64 / action_attempted_total as f64;

    // Composite score tuned for observability: survival + reproduction + energy stability,
    // with a penalty for recurrent invalid/blocked actions.
    let min_reproduce_energy = f64::from(config.energy.lifecycle.min_reproduce_energy.max(0.001));
    let energy_term = (mean_lifetime_energy / min_reproduce_energy).clamp(0.0, 1.0);
    let viability_score = 0.30 * survived_short_horizon as u8 as f64
        + 0.35 * survived_long_horizon as u8 as f64
        + 0.25 * reproduced_once as u8 as f64
        + 0.10 * energy_term
        - 0.20 * invalid_action_rate;

    MutationOutcomeObservation {
        survival_ticks: creature.age,
        offspring_spawned_total: creature.offspring_spawned_count,
        final_energy: f64::from(creature.energy.max(0.0)),
        viability_score,
        mean_lifetime_energy,
        action_attempted_total: creature.lifetime_action_attempted_count,
        blocked_move_total,
        invalid_reproduce_total,
        invalid_action_total,
        survived_short_horizon,
        survived_long_horizon,
        reproduced_once,
    }
}
