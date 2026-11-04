//! The population census: the means, extremes and sums over the living
//! population that the benchmark sample, the NDJSON stream, the telemetry
//! gauges and the server's status and health payloads carry.
//!
//! Each quantity has one definition, computed here once: integer sums
//! divided in `f64`, in the population's order as given. Means are `0` for an
//! empty population except mean energy, which is `None` there: each output
//! applies its own extinction value, and an `f32` output only casts.
//!
//! Observation only: it reads creature state the tick already wrote.

use std::collections::BTreeMap;

use crate::contracts::WorldInputKey;
use crate::creature::carry::Carried;
use crate::creature::state::CreatureState;
use crate::genome::BackendDef;
use crate::simulation::Simulation;

/// The living population, in the order a census reads it.
#[derive(Clone)]
pub struct PopulationCensus<'a> {
    creatures: Vec<&'a CreatureState>,
}

/// Means of the living population's structure and lineage depth: total
/// genome size (junk included), mesh node count, generation, and wired
/// output sinks (Graph sinks with at least one edge). All `0.0` for an
/// empty population.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StructureMeans {
    pub genome_size: f64,
    pub mesh_nodes: f64,
    pub generation: f64,
    /// T25.F02: the sinks the unit rule stopped charging a unit for.
    pub wired_sinks: f64,
}

/// Totals of the living population's brain structure: its Graph mesh nodes
/// and their wired output sinks (Graph sinks with at least one edge), the
/// counts a runtime memory reading scales with (T33.F02). Both `0` for an
/// empty population.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BrainTotals {
    pub graph_nodes: u64,
    pub wired_sinks: u64,
}

impl BrainTotals {
    /// The totals of one creature's genome.
    fn of(creature: &CreatureState) -> Self {
        let mut totals = Self::default();
        for node in creature.genome().nodes() {
            if let BackendDef::Graph(graph) = node.backend_def() {
                totals.graph_nodes += 1;
                totals.wired_sinks += graph
                    .output_sinks()
                    .iter()
                    .filter(|sink| !sink.inputs.is_empty())
                    .count() as u64;
            }
        }
        totals
    }
}

/// Functional complexity over the living population: the `f32` mean the
/// server reports, the minimum and the maximum, all `0` when empty.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ComplexityRange {
    pub mean: f32,
    pub min: u32,
    pub max: u32,
}

/// The litters carried at one tick: their count and summed energy.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PendingBirths {
    pub count: u64,
    pub litter_energy: f64,
}

impl<'a> PopulationCensus<'a> {
    /// The census of `creatures`, read in the order given.
    pub fn new(creatures: impl IntoIterator<Item = &'a CreatureState>) -> Self {
        Self {
            creatures: creatures.into_iter().collect(),
        }
    }

    /// The census of `sim`'s living population, in its iteration order.
    #[must_use]
    pub fn of(sim: &'a Simulation) -> Self {
        Self::new(sim.creatures.values())
    }

    #[must_use]
    pub fn population(&self) -> usize {
        self.creatures.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.creatures.is_empty()
    }

    fn mean(&self, total: u64) -> f64 {
        total as f64 / self.creatures.len() as f64
    }

    /// Mean energy: an `f64` sum over the `f32` energies in population order
    /// over the count, the one definition the benchmark sample, the NDJSON
    /// stream, the server payloads and `petri.tick.mean_energy` read. `None`
    /// for an empty population.
    #[must_use]
    pub fn mean_energy(&self) -> Option<f64> {
        if self.creatures.is_empty() {
            return None;
        }
        let total: f64 = self.creatures.iter().map(|c| f64::from(c.energy)).sum();
        Some(total / self.creatures.len() as f64)
    }

    /// The structure and lineage-depth means.
    #[must_use]
    pub fn structure_means(&self) -> StructureMeans {
        if self.creatures.is_empty() {
            return StructureMeans::default();
        }
        let [mut genome_size, mut mesh_nodes, mut generation] = [0u64; 3];
        for creature in &self.creatures {
            genome_size += u64::from(creature.genome_size());
            mesh_nodes += creature.genome().nodes().len() as u64;
            generation += creature.generation;
        }
        StructureMeans {
            genome_size: self.mean(genome_size),
            mesh_nodes: self.mean(mesh_nodes),
            generation: self.mean(generation),
            wired_sinks: self.mean(self.brain_totals().wired_sinks),
        }
    }

    /// The Graph-node and wired-sink totals; [`StructureMeans::wired_sinks`]
    /// is the same wired-sink count over the population.
    #[must_use]
    pub fn brain_totals(&self) -> BrainTotals {
        self.creatures
            .iter()
            .map(|creature| BrainTotals::of(creature))
            .fold(BrainTotals::default(), |sum, one| BrainTotals {
                graph_nodes: sum.graph_nodes + one.graph_nodes,
                wired_sinks: sum.wired_sinks + one.wired_sinks,
            })
    }

    /// The deepest generation alive, `0` when empty.
    #[must_use]
    pub fn generation_max(&self) -> u64 {
        self.creatures
            .iter()
            .map(|c| c.generation)
            .max()
            .unwrap_or(0)
    }

    /// Distinct world inputs each creature's last mesh run read, averaged;
    /// `0.0` when empty.
    #[must_use]
    pub fn mean_world_inputs_read(&self) -> f64 {
        if self.creatures.is_empty() {
            return 0.0;
        }
        self.mean(
            self.creatures
                .iter()
                .map(|c| c.last_mesh_world_reads.len() as u64)
                .sum(),
        )
    }

    /// The functional complexity range.
    #[must_use]
    pub fn complexity(&self) -> ComplexityRange {
        if self.creatures.is_empty() {
            return ComplexityRange::default();
        }
        let mut sum = 0u64;
        let mut min = u32::MAX;
        let mut max = 0u32;
        for creature in &self.creatures {
            let c = creature.complexity();
            sum += u64::from(c);
            min = min.min(c);
            max = max.max(c);
        }
        ComplexityRange {
            mean: sum as f32 / self.creatures.len() as f32,
            min,
            max,
        }
    }

    /// The live VM world-input reads, summed per key over the population.
    #[must_use]
    pub fn live_vm_world_inputs(&self) -> BTreeMap<WorldInputKey, u64> {
        let mut reads = BTreeMap::new();
        for creature in &self.creatures {
            for &(key, count) in creature.live_vm_world_inputs() {
                *reads.entry(key).or_insert(0) += u64::from(count);
            }
        }
        reads
    }

    /// The litters still carried, their energy summed in `f64` in
    /// population order.
    #[must_use]
    pub fn pending_births(&self) -> PendingBirths {
        let (count, litter_energy) = self
            .creatures
            .iter()
            .filter_map(|creature| creature.pending_birth)
            .fold((0, 0.0), |(count, energy), pending| {
                (count + 1, energy + f64::from(pending.litter_energy))
            });
        PendingBirths {
            count,
            litter_energy,
        }
    }

    /// The food carried in the creatures' slots (T28.F01), summed in `f64`
    /// per food type index in population order; the vector ends at the
    /// highest type carried, empty when no food is carried. Carried barriers
    /// are not food and are skipped.
    #[must_use]
    pub fn food_carried_by_type(&self) -> Vec<f64> {
        let mut carried = Vec::new();
        for creature in &self.creatures {
            for (_, item) in creature.carried.iter() {
                let Carried::Food { type_idx, amount } = item else {
                    continue;
                };
                let index = usize::from(type_idx.get());
                if carried.len() <= index {
                    carried.resize(index + 1, 0.0);
                }
                carried[index] += f64::from(amount);
            }
        }
        carried
    }

    /// The barriers carried in the creatures' slots (T28.F02).
    #[must_use]
    pub fn barriers_carried(&self) -> u64 {
        self.creatures
            .iter()
            .flat_map(|creature| creature.carried.iter())
            .filter(|(_, item)| *item == Carried::Barrier)
            .count() as u64
    }

    /// The creatures' lineage ids, in population order.
    pub fn lineage_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.creatures.iter().map(|c| c.lineage_id)
    }

    /// The creatures, in population order.
    pub fn creatures(&self) -> impl Iterator<Item = &'a CreatureState> + '_ {
        self.creatures.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimulationConfig;
    use crate::simulation::seed_simulation;

    fn sim(creatures: u32) -> Simulation {
        let mut config = SimulationConfig::default();
        config.world.width = 32;
        config.world.height = 32;
        config.population.initial_creatures = creatures;
        seed_simulation(config, 42)
    }

    #[test]
    fn an_empty_population_reports_zero_means_and_no_benchmark_energy() {
        let sim = sim(0);
        let census = PopulationCensus::of(&sim);
        assert_eq!(census.structure_means(), StructureMeans::default());
        assert_eq!(census.brain_totals(), BrainTotals::default());
        assert_eq!(census.mean_energy(), None);
        assert_eq!(census.complexity(), ComplexityRange::default());
        assert_eq!(census.generation_max(), 0);
        assert_eq!(census.pending_births(), PendingBirths::default());
        assert!(census.food_carried_by_type().is_empty());
        assert_eq!(census.barriers_carried(), 0);
    }

    #[test]
    fn carried_food_sums_per_type_over_every_creature_and_slot() {
        use crate::config::OrdinaryFoodTypeId;
        let mut sim = sim(2);
        let food = |raw, amount| Carried::Food {
            type_idx: OrdinaryFoodTypeId::new(raw),
            amount,
        };
        let mut creatures = sim.creatures.values_mut();
        let first = creatures.next().unwrap();
        first.carried.store(0, food(0, 0.5)).unwrap();
        first.carried.store(3, food(2, 0.25)).unwrap();
        creatures
            .next()
            .unwrap()
            .carried
            .store(1, food(0, 0.125))
            .unwrap();
        carry_two_barriers(&mut sim);
        let census = PopulationCensus::of(&sim);
        assert_eq!(census.food_carried_by_type(), vec![0.625, 0.0, 0.25]);
        assert_eq!(census.barriers_carried(), 2);
    }

    /// Two barriers carried: slot 2 of the first creature, slot 0 of the
    /// second.
    fn carry_two_barriers(sim: &mut Simulation) {
        let mut creatures = sim.creatures.values_mut();
        creatures
            .next()
            .unwrap()
            .carried
            .store(2, Carried::Barrier)
            .unwrap();
        creatures
            .next()
            .unwrap()
            .carried
            .store(0, Carried::Barrier)
            .unwrap();
    }

    #[test]
    fn founders_carry_two_mesh_nodes_generation_zero_and_seventeen_wired_sinks() {
        let sim = sim(4);
        let census = PopulationCensus::of(&sim);
        let expected_genome_size =
            f64::from(sim.creatures.values().map(|c| c.genome_size()).sum::<u32>()) / 4.0;
        assert_eq!(
            census.structure_means(),
            StructureMeans {
                genome_size: expected_genome_size,
                mesh_nodes: 2.0,
                generation: 0.0,
                wired_sinks: 17.0,
            }
        );
    }

    /// The totals are sums, not means: four founders carry two Graph nodes
    /// and seventeen wired sinks each.
    #[test]
    fn four_founders_total_eight_graph_nodes_and_sixty_eight_wired_sinks() {
        let sim = sim(4);
        assert_eq!(
            PopulationCensus::of(&sim).brain_totals(),
            BrainTotals {
                graph_nodes: 8,
                wired_sinks: 68,
            }
        );
    }

    /// Mean energy sums in `f64`: energies whose `f32` sum would swallow
    /// the small terms keep them.
    #[test]
    fn mean_energy_sums_the_f32_energies_in_f64() {
        let mut sim = sim(3);
        for (creature, energy) in sim.creatures.values_mut().zip([16_777_216.0_f32, 1.0, 1.0]) {
            creature.energy = energy;
        }
        let census = PopulationCensus::of(&sim);
        assert_eq!(census.mean_energy(), Some(16_777_218.0 / 3.0));
    }
}
