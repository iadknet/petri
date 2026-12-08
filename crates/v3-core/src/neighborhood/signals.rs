//! The signals census (T27.F02, `signals-v1`): per held signal channel, over
//! the living population, the creatures whose genome writes it on a
//! reachable node, the creatures holding a value off zero, and the held
//! values' mean and variance. Pure structure and held state: no brain
//! executes. A channel nobody writes reads as zero use, never as absent.

use crate::contracts::SIGNAL_CHANNEL_COUNT;
use crate::genome::analysis::signal_channels_written;
use crate::genome::CreatureGenome;
use crate::neighborhood::PATH_WEIGHT_FLOOR;
use crate::simulation::Simulation;

/// The census's definition version.
pub const VERSION: &str = "signals-v1";

/// One channel over the living population.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChannelCensus {
    /// Creatures whose genome writes the channel on a reachable node.
    pub writers: u64,
    /// Creatures holding `|value| > PATH_WEIGHT_FLOOR` (`1e-3`).
    pub nonzero: u64,
    /// Mean of the held values.
    pub mean: f64,
    /// Population variance of the held values.
    pub variance: f64,
}

/// The signals census of one living population.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalsCensus {
    /// Living creatures counted.
    pub creatures: u64,
    /// By channel.
    pub channels: [ChannelCensus; SIGNAL_CHANNEL_COUNT],
}

impl SignalsCensus {
    /// Census `creatures`, each a genome, its reachable node indices and its
    /// held values, summed in iteration order; `None` for none.
    pub fn observe<'a>(
        creatures: impl IntoIterator<
            Item = (&'a CreatureGenome, &'a [usize], [f32; SIGNAL_CHANNEL_COUNT]),
        >,
    ) -> Option<Self> {
        let mut channels = [ChannelCensus::default(); SIGNAL_CHANNEL_COUNT];
        let mut sums = [(0.0f64, 0.0f64); SIGNAL_CHANNEL_COUNT];
        let mut creatures_counted = 0u64;
        for (genome, reachable, held) in creatures {
            creatures_counted += 1;
            let written = signal_channels_written(genome, reachable);
            for (((channel, sum), writes), value) in
                channels.iter_mut().zip(&mut sums).zip(written).zip(held)
            {
                channel.writers += u64::from(writes);
                channel.nonzero += u64::from(value.abs() > PATH_WEIGHT_FLOOR);
                let value = f64::from(value);
                sum.0 += value;
                sum.1 += value * value;
            }
        }
        if creatures_counted == 0 {
            return None;
        }
        let n = creatures_counted as f64;
        for (channel, (sum, squares)) in channels.iter_mut().zip(sums) {
            channel.mean = sum / n;
            channel.variance = (squares / n - channel.mean * channel.mean).max(0.0);
        }
        Some(Self {
            creatures: creatures_counted,
            channels,
        })
    }

    /// The census of `sim`'s living population, `None` at extinction.
    #[must_use]
    pub fn of(sim: &Simulation) -> Option<Self> {
        Self::observe(sim.creatures.values().map(|creature| {
            (
                creature.genome(),
                creature.reachable_nodes(),
                creature.signals(),
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::NodeId;
    use crate::genome::cgp::{CgpGraphBackendDef, GraphEdge, GraphSource, OutputSinkKind};
    use crate::genome::{BackendDef, NodeGenome, VmBackendDef, VmInstruction};

    fn vm_writer(channel: u8) -> CreatureGenome {
        CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program: vec![
                        VmInstruction::WriteSignal { channel, src: 0 },
                        VmInstruction::Halt,
                    ],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        )
    }

    fn graph_writer(channel: u8, wired: bool) -> CreatureGenome {
        let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
        if wired {
            let sink = def.sink_surface(OutputSinkKind::WriteSignal(channel));
            def.push_edge(
                sink,
                GraphEdge::new(
                    GraphSource::SharedMemory {
                        slot: 0,
                        previous: false,
                    },
                    1.0,
                ),
            );
        }
        CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Graph(def),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        )
    }

    /// A VM `WriteSignal` writes its channel modulo eight, a wired signal
    /// sink its own channel, an unwired one nothing, and an unreachable
    /// node nothing.
    #[test]
    fn writers_are_the_reachable_wired_sinks_and_opcodes() {
        let mut want = [false; SIGNAL_CHANNEL_COUNT];
        want[3] = true;
        assert_eq!(signal_channels_written(&vm_writer(11), &[0]), want);
        assert_eq!(signal_channels_written(&graph_writer(3, true), &[0]), want);
        assert_eq!(
            signal_channels_written(&graph_writer(3, false), &[0]),
            [false; SIGNAL_CHANNEL_COUNT]
        );
        assert_eq!(
            signal_channels_written(&vm_writer(3), &[]),
            [false; SIGNAL_CHANNEL_COUNT]
        );
    }

    /// Per channel: writers, held values off zero, their mean and variance;
    /// a channel nobody holds reads zero, and an empty population nothing.
    #[test]
    fn the_census_counts_writers_and_summarizes_held_values() {
        let (a, b) = (vm_writer(1), graph_writer(1, false));
        let mut held_a = [0.0; SIGNAL_CHANNEL_COUNT];
        held_a[1] = 2.0;
        let mut held_b = [0.0; SIGNAL_CHANNEL_COUNT];
        held_b[1] = -1.0;
        held_b[5] = 0.0005;
        let census = SignalsCensus::observe([(&a, &[0usize][..], held_a), (&b, &[0][..], held_b)])
            .expect("two creatures");
        assert_eq!(census.creatures, 2);
        let one = census.channels[1];
        assert_eq!((one.writers, one.nonzero), (1, 2));
        assert_eq!(one.mean, 0.5);
        assert_eq!(one.variance, 2.25);
        assert_eq!(census.channels[5].nonzero, 0);
        assert_eq!(census.channels[0], ChannelCensus::default());
        assert_eq!(SignalsCensus::observe(std::iter::empty()), None);
    }
}
