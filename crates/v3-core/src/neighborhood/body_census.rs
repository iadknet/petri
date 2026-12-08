//! The body census (T29.F02 invariant 12, T29.F03 invariant 6, T29.F04
//! invariant 6): how the living population's colour, kin-tag and memory-mask
//! genes have spread, read from the genome's body chromosome and each
//! creature's lineage. The colour distances are on the rendered RGB
//! ([`channels_to_rgb`], what perception and the server show), since many
//! channel arrays render alike. The kin-tag distances are mean
//! Hamming distances over unordered pairs of distinct living creatures,
//! computed exactly from per-bit counts; a pair's `KIN_AFFINITY` is
//! `1 − h/32`.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::SHARED_MEMORY_SLOTS;
use crate::creature::colour::channels_to_rgb;
use crate::genome::body::{MemoryMask, MemoryMasks, Phenotype};
use crate::simulation::Simulation;

/// The living population's body census at one sampled tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyCensus {
    /// Distinct colour channel arrays.
    pub distinct_colours: u64,
    /// Share of creatures whose colour channels are the founder's.
    pub founder_colour_fraction: f64,
    /// Root-mean-square Euclidean distance of the rendered colours from
    /// their mean, in RGB units (0–255 per channel).
    pub rgb_spread: f64,
    /// Mean Euclidean distance of the rendered colours from the founder's,
    /// in RGB units.
    pub rgb_distance_from_founder: f64,
    /// Distinct kin tags.
    pub distinct_kin_tags: u64,
    /// Mean kin-tag Hamming distance over pairs of equal `lineage_id`,
    /// `None` without such a pair.
    pub kin_hamming_within_clade: Option<f64>,
    /// Mean kin-tag Hamming distance over pairs of different `lineage_id`,
    /// `None` without such a pair.
    pub kin_hamming_across_clades: Option<f64>,
    /// For each provisioning-mask bit, the share of creatures whose mask
    /// has it set.
    pub memory_provisioning_bit_frequency: [f64; SHARED_MEMORY_SLOTS],
    /// For each uptake-mask bit, the share of creatures whose mask has it
    /// set.
    pub memory_uptake_bit_frequency: [f64; SHARED_MEMORY_SLOTS],
}

/// One creature as the census reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyRecord {
    pub lineage_id: u32,
    pub channels: [u8; 6],
    pub kin_tag: u32,
    pub memory_masks: MemoryMasks,
}

/// Running sums of a population's rendered colours: exact integer moments
/// for the spread, and the summed distance from the founder's colour.
#[derive(Debug, Clone, Copy, Default)]
struct RgbMoments {
    sum: [u64; 3],
    sum_of_squares: u64,
    distance_from_founder: f64,
}

impl RgbMoments {
    fn add(&mut self, rgb: [u8; 3], founder: [u8; 3]) {
        let mut founder_squared = 0u32;
        for channel in 0..3 {
            let value = u32::from(rgb[channel]);
            self.sum[channel] += u64::from(value);
            self.sum_of_squares += u64::from(value * value);
            let offset = i32::from(rgb[channel]) - i32::from(founder[channel]);
            founder_squared += offset.unsigned_abs().pow(2);
        }
        self.distance_from_founder += f64::from(founder_squared).sqrt();
    }

    /// `sqrt(Σ|x − μ|² / n)`, from `n Σ|x|² − |Σx|²` in exact integers.
    fn spread(&self, size: u64) -> f64 {
        let size = u128::from(size);
        let squared_sum: u128 = self.sum.iter().map(|&s| u128::from(s).pow(2)).sum();
        let scaled = size * u128::from(self.sum_of_squares) - squared_sum;
        (scaled as f64).sqrt() / size as f64
    }
}

/// Per-bit set counts of a population's memory masks.
#[derive(Debug, Clone, Copy, Default)]
struct MaskCounts([u64; SHARED_MEMORY_SLOTS]);

impl MaskCounts {
    fn add(&mut self, mask: MemoryMask) {
        for (slot, count) in self.0.iter_mut().enumerate() {
            *count += u64::from(mask.is_set(slot));
        }
    }

    fn frequencies(&self, size: u64) -> [f64; SHARED_MEMORY_SLOTS] {
        self.0.map(|count| count as f64 / size as f64)
    }
}

/// Per-bit set counts of a group of kin tags, and its size.
#[derive(Debug, Clone, Copy, Default)]
struct BitCounts {
    size: u64,
    set: [u64; 32],
}

impl BitCounts {
    fn add(&mut self, kin_tag: u32) {
        self.size += 1;
        for (bit, count) in self.set.iter_mut().enumerate() {
            *count += u64::from(kin_tag >> bit & 1);
        }
    }

    /// The summed Hamming distance over the group's unordered pairs: each bit
    /// differs in `set × (size − set)` of them.
    fn pair_distance(&self) -> u64 {
        self.set.iter().map(|&set| set * (self.size - set)).sum()
    }

    fn pairs(&self) -> u64 {
        self.size * self.size.saturating_sub(1) / 2
    }
}

impl BodyCensus {
    /// The census of `sim`'s living population, `None` at extinction.
    #[must_use]
    pub fn of(sim: &Simulation) -> Option<Self> {
        Self::of_records(sim.creatures.values().map(|creature| {
            let body = creature.genome().body();
            BodyRecord {
                lineage_id: creature.lineage_id,
                channels: body.colour().channels(),
                kin_tag: body.kin_tag(),
                memory_masks: body.memory_masks(),
            }
        }))
    }

    /// The census of `records`, `None` when empty.
    #[must_use]
    pub fn of_records(records: impl IntoIterator<Item = BodyRecord>) -> Option<Self> {
        let founder = Phenotype::FOUNDER.channels();
        let founder_rgb = channels_to_rgb(founder);
        let mut rgb = RgbMoments::default();
        let mut colours = BTreeSet::new();
        let mut kin_tags = BTreeSet::new();
        let mut founder_coloured = 0u64;
        let mut all = BitCounts::default();
        let mut clades: BTreeMap<u32, BitCounts> = BTreeMap::new();
        let mut provisioning = MaskCounts::default();
        let mut uptake = MaskCounts::default();
        for record in records {
            provisioning.add(record.memory_masks.provisioning);
            uptake.add(record.memory_masks.uptake);
            colours.insert(record.channels);
            rgb.add(channels_to_rgb(record.channels), founder_rgb);
            kin_tags.insert(record.kin_tag);
            founder_coloured += u64::from(record.channels == founder);
            all.add(record.kin_tag);
            clades
                .entry(record.lineage_id)
                .or_default()
                .add(record.kin_tag);
        }
        if all.size == 0 {
            return None;
        }
        let within_distance: u64 = clades.values().map(BitCounts::pair_distance).sum();
        let within_pairs: u64 = clades.values().map(BitCounts::pairs).sum();
        let across_distance = all.pair_distance() - within_distance;
        let across_pairs = all.pairs() - within_pairs;
        let mean = |distance: u64, pairs: u64| (pairs > 0).then(|| distance as f64 / pairs as f64);
        Some(Self {
            distinct_colours: colours.len() as u64,
            founder_colour_fraction: founder_coloured as f64 / all.size as f64,
            rgb_spread: rgb.spread(all.size),
            rgb_distance_from_founder: rgb.distance_from_founder / all.size as f64,
            distinct_kin_tags: kin_tags.len() as u64,
            kin_hamming_within_clade: mean(within_distance, within_pairs),
            kin_hamming_across_clades: mean(across_distance, across_pairs),
            memory_provisioning_bit_frequency: provisioning.frequencies(all.size),
            memory_uptake_bit_frequency: uptake.frequencies(all.size),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn record(lineage_id: u32, channels: [u8; 6], kin_tag: u32) -> BodyRecord {
        BodyRecord {
            lineage_id,
            channels,
            kin_tag,
            memory_masks: MemoryMasks::FOUNDER,
        }
    }

    #[test]
    fn an_empty_population_has_no_census() {
        assert_eq!(BodyCensus::of_records([]), None);
    }

    #[test]
    fn a_lone_creature_has_no_pair_and_counts_its_founder_colour() {
        let founder = Phenotype::FOUNDER.channels();
        let census = BodyCensus::of_records([record(0, founder, 7)]).unwrap();
        assert_eq!(census.distinct_colours, 1);
        assert_eq!(census.founder_colour_fraction, 1.0);
        assert_eq!(census.rgb_spread, 0.0);
        assert_eq!(census.rgb_distance_from_founder, 0.0);
        assert_eq!(census.distinct_kin_tags, 1);
        assert_eq!(census.kin_hamming_within_clade, None);
        assert_eq!(census.kin_hamming_across_clades, None);
        assert_eq!(census.memory_provisioning_bit_frequency, [1.0; 16]);
        assert_eq!(census.memory_uptake_bit_frequency, [1.0; 16]);
    }

    #[test]
    fn the_seeded_founders_are_one_colour_with_a_tag_each() {
        let mut config = crate::config::SimulationConfig::default();
        config.population.initial_creatures = 4;
        let sim = crate::simulation::seed_simulation(config, 3);
        let census = BodyCensus::of(&sim).unwrap();
        assert_eq!(census.distinct_colours, 1);
        assert_eq!(census.founder_colour_fraction, 1.0);
        assert_eq!(census.distinct_kin_tags, 4);
        assert_eq!(
            census.kin_hamming_within_clade, None,
            "one founder per clade"
        );
        assert!(census.kin_hamming_across_clades.is_some());
        assert_eq!(census.memory_provisioning_bit_frequency, [1.0; 16]);
        assert_eq!(census.memory_uptake_bit_frequency, [1.0; 16]);
    }

    /// Two creatures, the founder's colour and one whose rendered colour is
    /// `d` from it: the mean distance from the founder is `d / 2`, and each
    /// sits `d / 2` from the mean, so the spread is `d / 2`.
    #[test]
    fn two_colours_spread_by_half_their_rendered_distance() {
        let founder = Phenotype::FOUNDER.channels();
        let other = [0u8; 6];
        let distance = channels_to_rgb(founder)
            .iter()
            .zip(channels_to_rgb(other))
            .map(|(&a, b)| (f64::from(a) - f64::from(b)).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(distance > 0.0);
        let census = BodyCensus::of_records([record(0, founder, 1), record(1, other, 2)]).unwrap();
        assert!((census.rgb_spread - distance / 2.0).abs() < 1e-9);
        assert!((census.rgb_distance_from_founder - distance / 2.0).abs() < 1e-9);
    }

    /// Brute force over the rendered colours: the RMS distance from their
    /// mean and the mean distance from the founder's.
    fn brute_force_rgb(records: &[BodyRecord]) -> (f64, f64) {
        let rgb: Vec<[f64; 3]> = records
            .iter()
            .map(|r| channels_to_rgb(r.channels).map(f64::from))
            .collect();
        let n = rgb.len() as f64;
        let mean: [f64; 3] = std::array::from_fn(|c| rgb.iter().map(|x| x[c]).sum::<f64>() / n);
        let squared =
            |x: &[f64; 3], y: &[f64; 3]| (0..3).map(|c| (x[c] - y[c]).powi(2)).sum::<f64>();
        let founder = channels_to_rgb(Phenotype::FOUNDER.channels()).map(f64::from);
        let spread = (rgb.iter().map(|x| squared(x, &mean)).sum::<f64>() / n).sqrt();
        let from_founder = rgb.iter().map(|x| squared(x, &founder).sqrt()).sum::<f64>() / n;
        (spread, from_founder)
    }

    /// Brute force over unordered pairs of distinct records.
    fn brute_force(records: &[BodyRecord], same_clade: bool) -> Option<f64> {
        let mut distance = 0u64;
        let mut pairs = 0u64;
        for (i, a) in records.iter().enumerate() {
            for b in &records[i + 1..] {
                if (a.lineage_id == b.lineage_id) == same_clade {
                    distance += u64::from((a.kin_tag ^ b.kin_tag).count_ones());
                    pairs += 1;
                }
            }
        }
        (pairs > 0).then(|| distance as f64 / pairs as f64)
    }

    /// Brute force over creatures: for each bit, the share whose mask has it.
    fn brute_force_frequency(masks: &[MemoryMask]) -> [f64; 16] {
        std::array::from_fn(|bit| {
            let set = masks
                .iter()
                .filter(|mask| mask.bits() >> bit & 1 == 1)
                .count();
            set as f64 / masks.len() as f64
        })
    }

    proptest! {
        /// The per-bit counts give the brute-force pair means and mask bit
        /// frequencies exactly, the RGB moments the brute-force colour
        /// distances, and the distinct counts are the distinct values.
        #[test]
        fn the_census_equals_brute_force_over_pairs(
            records in proptest::collection::vec(
                (
                    0u32..4,
                    prop_oneof![
                        prop::sample::select(vec![[0u8; 6], [1u8; 6], Phenotype::FOUNDER.channels()]),
                        any::<[u8; 6]>(),
                    ],
                    any::<u32>(),
                    any::<(u16, u16)>(),
                ),
                1..40,
            ),
        ) {
            let records: Vec<BodyRecord> = records
                .into_iter()
                .map(|(lineage_id, channels, kin_tag, (provisioning, uptake))| BodyRecord {
                    memory_masks: MemoryMasks {
                        provisioning: MemoryMask::from_bits(provisioning),
                        uptake: MemoryMask::from_bits(uptake),
                    },
                    ..record(lineage_id, channels, kin_tag)
                })
                .collect();
            let census = BodyCensus::of_records(records.iter().copied()).unwrap();
            prop_assert_eq!(census.kin_hamming_within_clade, brute_force(&records, true));
            prop_assert_eq!(census.kin_hamming_across_clades, brute_force(&records, false));
            let colours: BTreeSet<_> = records.iter().map(|r| r.channels).collect();
            let tags: BTreeSet<_> = records.iter().map(|r| r.kin_tag).collect();
            prop_assert_eq!(census.distinct_colours, colours.len() as u64);
            prop_assert_eq!(census.distinct_kin_tags, tags.len() as u64);
            let founder = records.iter().filter(|r| r.channels == Phenotype::FOUNDER.channels()).count();
            prop_assert_eq!(census.founder_colour_fraction, founder as f64 / records.len() as f64);
            let (spread, from_founder) = brute_force_rgb(&records);
            prop_assert!((census.rgb_spread - spread).abs() < 1e-6, "{} vs {}", census.rgb_spread, spread);
            prop_assert!((census.rgb_distance_from_founder - from_founder).abs() < 1e-6);
            let provisioning: Vec<_> = records.iter().map(|r| r.memory_masks.provisioning).collect();
            let uptake: Vec<_> = records.iter().map(|r| r.memory_masks.uptake).collect();
            prop_assert_eq!(census.memory_provisioning_bit_frequency, brute_force_frequency(&provisioning));
            prop_assert_eq!(census.memory_uptake_bit_frequency, brute_force_frequency(&uptake));
        }
    }
}
