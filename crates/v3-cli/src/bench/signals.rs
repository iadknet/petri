//! The per-sample `signals` block (T27.F02, `signals-v1`): per held signal
//! channel, the living creatures whose genome writes it, those holding a
//! value off zero, the held values' mean and variance, and the run's applied
//! writes. Zero use is a reading: every channel has a row.

use serde::{Deserialize, Serialize};

use v3_core::contracts::SIGNAL_CHANNEL_COUNT;
use v3_core::neighborhood::signals::{SignalsCensus, VERSION};

use crate::six;

/// One channel's row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalChannelRow {
    pub channel: u8,
    /// Living creatures whose genome writes the channel on a reachable node.
    pub writers: u64,
    /// Living creatures holding `|value| > 1e-3`.
    pub nonzero: u64,
    pub mean: String,
    pub variance: String,
    /// The run's applied writes to the channel so far, one per writing
    /// creature-tick.
    pub writes: u64,
}

/// The living population's held signals at one sampled tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalsBlock {
    pub version: String,
    /// Living creatures counted.
    pub creatures: u64,
    /// By channel, in channel order.
    pub channels: Vec<SignalChannelRow>,
}

impl SignalsBlock {
    /// The census of the living population with the run's writes, `None` at
    /// extinction.
    pub(super) fn observe(sim: &v3_core::simulation::Simulation) -> Option<Self> {
        SignalsCensus::of(sim).map(|census| Self::of(&census, sim.stats.signal_writes_by_channel))
    }

    fn of(census: &SignalsCensus, writes: [u64; SIGNAL_CHANNEL_COUNT]) -> Self {
        Self {
            version: VERSION.to_owned(),
            creatures: census.creatures,
            channels: (0u8..)
                .zip(census.channels)
                .zip(writes)
                .map(|((channel, row), writes)| SignalChannelRow {
                    channel,
                    writers: row.writers,
                    nonzero: row.nonzero,
                    mean: six(row.mean),
                    variance: six(row.variance),
                    writes,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seeded population writes nothing yet: every channel has a zero
    /// row; at extinction the block is absent.
    #[test]
    fn a_seeded_population_reports_eight_zero_channels_and_extinction_none() {
        let mut config = v3_core::config::SimulationConfig::default();
        config.population.initial_creatures = 3;
        let mut sim = v3_core::simulation::seed_simulation(config, 3);
        let block = SignalsBlock::observe(&sim).expect("a living population");
        assert_eq!(block.version, "signals-v1");
        assert_eq!(block.creatures, 3);
        assert_eq!(block.channels.len(), SIGNAL_CHANNEL_COUNT);
        for (channel, row) in (0u8..).zip(&block.channels) {
            assert_eq!(
                row,
                &SignalChannelRow {
                    channel,
                    writers: 0,
                    nonzero: 0,
                    mean: six(0.0),
                    variance: six(0.0),
                    writes: 0,
                }
            );
        }
        sim.creatures.clear();
        assert_eq!(SignalsBlock::observe(&sim), None);
    }
}
