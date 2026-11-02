//! The per-sample `body` block (T29.F02, T29.F03, T29.F04): the body census
//! of the living population, how far its colour, kin-tag and memory-mask
//! genes have spread.

use serde::{Deserialize, Serialize};

use v3_core::neighborhood::body_census::BodyCensus;

use crate::six;

/// The living population's body census at one sampled tick, formatted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyBlock {
    /// Distinct colour channel arrays.
    pub distinct_colours: u64,
    /// Share of creatures whose colour channels are the founder's.
    pub founder_colour_fraction: String,
    /// Root-mean-square Euclidean distance of the rendered colours from
    /// their mean, in RGB units (0–255 per channel).
    pub rgb_spread: String,
    /// Mean Euclidean distance of the rendered colours from the founder's,
    /// in RGB units.
    pub rgb_distance_from_founder: String,
    /// Distinct kin tags.
    pub distinct_kin_tags: u64,
    /// Mean kin-tag Hamming distance over pairs of equal `lineage_id`;
    /// `null` without such a pair. A pair's `KIN_AFFINITY` is `1 − h/32`.
    pub kin_hamming_within_clade: Option<String>,
    /// Mean kin-tag Hamming distance over pairs of different `lineage_id`;
    /// `null` without such a pair.
    pub kin_hamming_across_clades: Option<String>,
    /// For each of the 16 provisioning-mask bits, the share of creatures
    /// whose mask has it set.
    pub memory_provisioning_bit_frequency: [String; 16],
    /// For each of the 16 uptake-mask bits, the share of creatures whose
    /// mask has it set.
    pub memory_uptake_bit_frequency: [String; 16],
}

impl BodyBlock {
    /// The census of the living population, `None` at extinction.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Option<Self> {
        BodyCensus::of(sim).map(Self::from)
    }
}

impl From<BodyCensus> for BodyBlock {
    fn from(census: BodyCensus) -> Self {
        Self {
            distinct_colours: census.distinct_colours,
            founder_colour_fraction: six(census.founder_colour_fraction),
            rgb_spread: six(census.rgb_spread),
            rgb_distance_from_founder: six(census.rgb_distance_from_founder),
            distinct_kin_tags: census.distinct_kin_tags,
            kin_hamming_within_clade: census.kin_hamming_within_clade.map(six),
            kin_hamming_across_clades: census.kin_hamming_across_clades.map(six),
            memory_provisioning_bit_frequency: census.memory_provisioning_bit_frequency.map(six),
            memory_uptake_bit_frequency: census.memory_uptake_bit_frequency.map(six),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seeded_population_reports_its_founder_bodies_and_extinction_none() {
        let mut config = v3_core::config::SimulationConfig::default();
        config.population.initial_creatures = 3;
        let mut sim = v3_core::simulation::seed_simulation(config, 3);
        let block = BodyBlock::observe(&sim).expect("a living population");
        assert_eq!(block.distinct_colours, 1);
        assert_eq!(block.founder_colour_fraction, six(1.0));
        assert_eq!(block.rgb_spread, six(0.0));
        assert_eq!(block.rgb_distance_from_founder, six(0.0));
        assert_eq!(block.distinct_kin_tags, 3);
        assert_eq!(block.kin_hamming_within_clade, None);
        assert!(block.kin_hamming_across_clades.is_some());
        let all_set: [String; 16] = std::array::from_fn(|_| six(1.0));
        assert_eq!(block.memory_provisioning_bit_frequency, all_set);
        assert_eq!(block.memory_uptake_bit_frequency, all_set);
        let json = serde_json::to_value(&block).unwrap();
        assert!(json["kin_hamming_within_clade"].is_null());
        assert_eq!(json["memory_uptake_bit_frequency"][15], six(1.0));
        sim.creatures.clear();
        assert_eq!(BodyBlock::observe(&sim), None);
    }
}
