//! The drive census ([`DRIVES_VERSION`], T11.F30, T30.F25): which creatures
//! carry an edge into a kind's drive, and how often a kind's direction
//! channel repeats one source across directions (a fan-out, the duplication
//! a drive writes once).
//!
//! Reachable nodes only, both backends. An edge's weight `w` is its genomic
//! weight, [`CgpGraphBackendDef::edge_weight`]: its own weight when
//! ungrouped, the composed weight for a bundle member. A drive path for kind
//! `K` is a Graph edge into `Drive(K)`, bundle members included, with
//! `|w| >` [`PATH_WEIGHT_FLOOR`], signed by `w`, or a VM `AddVote` into
//! `Drive(K)`, unsigned. A fan-out is, on one reachable Graph node and one
//! kind, a `(source, sign)` with such ungrouped edges into at least two of
//! the kind's eight direction sinks; its edges are fan-out edges.
//!
//! Pure structure: it reads genomes and cached reachability and executes no
//! brain.

use std::collections::HashMap;

use crate::contracts::votes::{DirectedVoteKind, VoteSink};
use crate::contracts::InputReference;
use crate::genome::cgp::{CgpGraphBackendDef, GraphEdge, GraphSource, OutputSinkKind};
use crate::genome::vm_isa::{OperandRole, OperandValue};
use crate::genome::{BackendDef, CreatureGenome};

/// The census version the goal summary records.
pub const DRIVES_VERSION: &str = "drives-v3";

use crate::neighborhood::PATH_WEIGHT_FLOOR;

const KINDS: usize = DirectedVoteKind::ALL.len();

/// One directed kind's readings over a population.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KindDrives {
    /// Creatures with at least one drive path for the kind.
    pub drive_carriers: u64,
    /// Graph edges into the drive with `|w| > PATH_WEIGHT_FLOOR`.
    pub drive_edges: u64,
    pub drive_edges_positive: u64,
    pub drive_edges_negative: u64,
    /// VM `AddVote` instructions into the drive.
    pub drive_vm_paths: u64,
    /// Creatures with at least one fan-out of the kind.
    pub fanout_creatures: u64,
    pub fanouts: u64,
    pub fanout_edges: u64,
}

/// The census of one population, per kind in `DirectedVoteKind::ALL` order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriveCensus {
    pub creatures: u64,
    pub kinds: [KindDrives; KINDS],
}

fn carries(weight: f32) -> bool {
    weight.abs() > PATH_WEIGHT_FLOOR
}

/// Whether `edge`, on the sink of kind `sink`, is positive when its genomic
/// weight carries a path; `None` when it does not.
fn carried_sign(
    def: &CgpGraphBackendDef,
    edge: &GraphEdge,
    sink: OutputSinkKind,
    refs: &[InputReference],
) -> Option<bool> {
    let weight = def.edge_weight(edge, sink, refs);
    carries(weight).then_some(weight > 0.0)
}

/// Fan-out accumulation for one Graph node, keyed by `(kind, source, sign)`:
/// the directions reached as a bitmask and the edges counted. Reused across
/// nodes and creatures so the census allocates once per population.
type FanoutScratch = HashMap<(DirectedVoteKind, GraphSource, bool), (u8, u64)>;

/// One Graph node's drive paths and fan-outs for every kind, in one pass
/// over its sink catalog. Drive paths count bundle members by their
/// genomic weight; fan-outs read independent edges only, since a bundle's
/// members are not a fan-out (T25.F03).
fn observe_graph_node(
    def: &CgpGraphBackendDef,
    refs: &[InputReference],
    one: &mut [KindDrives; KINDS],
    scratch: &mut FanoutScratch,
) {
    scratch.clear();
    for sink in def.output_sinks() {
        let OutputSinkKind::ActionVote(vote) = sink.kind else {
            continue;
        };
        match vote {
            VoteSink::Drive(kind) => {
                let row = &mut one[kind.index()];
                for positive in sink
                    .inputs
                    .iter()
                    .filter_map(|edge| carried_sign(def, edge, sink.kind, refs))
                {
                    row.drive_edges += 1;
                    if positive {
                        row.drive_edges_positive += 1;
                    } else {
                        row.drive_edges_negative += 1;
                    }
                }
            }
            VoteSink::Directed(kind, d) => {
                for (edge, positive) in sink
                    .inputs
                    .iter()
                    .filter(|edge| edge.membership().is_none())
                    .filter_map(|edge| Some((edge, carried_sign(def, edge, sink.kind, refs)?)))
                {
                    let entry = scratch.entry((kind, edge.source(), positive)).or_default();
                    entry.0 |= 1 << d;
                    entry.1 += 1;
                }
            }
            VoteSink::Eat | VoteSink::Terminate | VoteSink::Decide => {}
        }
    }
    for (&(kind, _, _), &(directions, count)) in scratch.iter() {
        if directions.count_ones() >= 2 {
            let row = &mut one[kind.index()];
            row.fanouts += 1;
            row.fanout_edges += count;
        }
    }
}

impl DriveCensus {
    /// Census `creatures`, each a genome and its reachable node indices.
    pub fn observe<'a>(
        creatures: impl IntoIterator<Item = (&'a CreatureGenome, &'a [usize])>,
    ) -> Self {
        let mut census = Self::default();
        let mut scratch = FanoutScratch::new();
        for (genome, reachable) in creatures {
            census.observe_one(genome, reachable, &mut scratch);
        }
        census
    }

    fn observe_one(
        &mut self,
        genome: &CreatureGenome,
        reachable: &[usize],
        scratch: &mut FanoutScratch,
    ) {
        self.creatures += 1;
        let mut one = [KindDrives::default(); KINDS];
        for node in reachable.iter().filter_map(|&idx| genome.nodes().get(idx)) {
            match node.backend_def() {
                BackendDef::Graph(def) => {
                    observe_graph_node(def, node.input_refs(), &mut one, scratch);
                }
                BackendDef::Vm(vm) => {
                    for instruction in &vm.program {
                        let Some(sink) = instruction
                            .operand(OperandRole::VoteSink)
                            .and_then(OperandValue::as_u8)
                        else {
                            continue;
                        };
                        if let Some(VoteSink::Drive(kind)) = VoteSink::from_index(usize::from(sink))
                        {
                            one[kind.index()].drive_vm_paths += 1;
                        }
                    }
                }
            }
        }
        for (total, row) in self.kinds.iter_mut().zip(one) {
            total.drive_carriers += u64::from(row.drive_edges + row.drive_vm_paths > 0);
            total.drive_edges += row.drive_edges;
            total.drive_edges_positive += row.drive_edges_positive;
            total.drive_edges_negative += row.drive_edges_negative;
            total.drive_vm_paths += row.drive_vm_paths;
            total.fanout_creatures += u64::from(row.fanouts > 0);
            total.fanouts += row.fanouts;
            total.fanout_edges += row.fanout_edges;
        }
    }

    /// Fan-outs and fan-out edges summed over the kinds.
    #[must_use]
    pub fn fanout_totals(&self) -> (u64, u64) {
        self.kinds.iter().fold((0, 0), |(fanouts, edges), row| {
            (fanouts + row.fanouts, edges + row.fanout_edges)
        })
    }
}

#[cfg(test)]
#[path = "drives_tests.rs"]
mod tests;
