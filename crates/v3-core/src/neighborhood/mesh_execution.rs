//! Bounded mesh execution and static-successor knockout measurements.

use super::{Battery, Signature};
use crate::config::RuntimeConfig;
use crate::contracts::NodeId;
use crate::contracts::WorldAction;
use crate::genome::routes::static_incumbent;
use crate::genome::{
    analysis::{mesh_cycle_nodes, mesh_reachable_nodes},
    BackendDef, CreatureGenome,
};
use crate::runtime::mesh::{MeshObservation, ObservedMeshExecution};
use crate::runtime::trace::domain::TerminationReason;
use std::collections::{BTreeMap, BTreeSet};

pub const MESH_EXECUTION_VERSION: &str = "mesh-execution-v2";
pub const KNOCKOUT_METHOD: &str = "static-successor-bypass-v1";

/// Counts from the complete fixed battery; knockout equality concerns action queues only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshExecutionReading {
    pub backends: MeshBackendCounts,
    pub total_node_count: usize,
    pub reachable_node_count: usize,
    pub executed_node_count: usize,
    pub knockout_count: usize,
    /// Input-driven: some node applied two different target positions across
    /// the snapshots. Every snapshot starts from the same reset state, so
    /// only perception differs between them.
    pub route_varies_with_input: bool,
    /// Input-driven: some node applied routes to two different nodes across
    /// the snapshots (T13.F07): position variation between targets naming
    /// the same node does not count.
    pub route_destination_varies: bool,
    /// State-driven: some node applied two different target positions within
    /// one snapshot, across passes or revisits. Perception is frozen within
    /// a tick, so only mesh state differs between them (T19.F06).
    pub route_varies_within_snapshot: bool,
    /// State-driven: some node applied routes to two different nodes within
    /// one snapshot (T19.F06).
    pub route_destination_varies_within_snapshot: bool,
    /// Battery executions by tick reason (T19.F04).
    pub tick_reasons: TickReasonCounts,
    /// Passes run, summed over the battery (T19.F04).
    pub passes: usize,
    /// Passes the genome ended with a guarded `Decide` vote (T19.F04).
    pub decided_passes: usize,
    /// Passes that reached the per-pass hop cap, summed over the battery
    /// (T19.F02); the capped fraction is this over `passes`.
    pub pass_cap_hits: usize,
    /// The reachable mesh contains a cycle, self-targets included (T19.F02).
    pub cycle_carrying: bool,
    /// Some battery execution dispatched a node more than once within one
    /// pass (T19.F02; per pass since T19.F04).
    pub revisiting: bool,
    /// Some execution dispatched a node that lies on a cycle and returned an
    /// action list other than `[NoOp]` (T19.F02).
    pub productive_cycle: bool,
}

/// Battery executions counted by the reason their tick ended (T19.F04).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TickReasonCounts {
    pub no_decision: usize,
    pub terminate_voted: usize,
    pub action_cap_reached: usize,
    pub energy_exhausted: usize,
}

impl TickReasonCounts {
    /// Count one execution that ended for `reason`.
    pub fn record(&mut self, reason: TerminationReason) {
        *match reason {
            TerminationReason::NoDecision => &mut self.no_decision,
            TerminationReason::TerminateVoted => &mut self.terminate_voted,
            TerminationReason::ActionCapReached => &mut self.action_cap_reached,
            TerminationReason::EnergyExhausted => &mut self.energy_exhausted,
        } += 1;
    }

    /// Add `other`'s counts to these.
    pub fn add(&mut self, other: &Self) {
        self.no_decision += other.no_decision;
        self.terminate_voted += other.terminate_voted;
        self.action_cap_reached += other.action_cap_reached;
        self.energy_exhausted += other.energy_exhausted;
    }

    /// Executions counted.
    #[must_use]
    pub fn total(&self) -> usize {
        self.no_decision + self.terminate_voted + self.action_cap_reached + self.energy_exhausted
    }
}

/// A [`MeshExecutionReading`] with the node ids behind two of its counts.
///
/// `contributing` is always a subset of `executed`: a node contributes only
/// when it was dispatched and its bypass changed the battery signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshExecutionSets {
    pub reading: MeshExecutionReading,
    pub executed: BTreeSet<NodeId>,
    pub contributing: BTreeSet<NodeId>,
}

/// Additive battery-specific node counts, not mutation creation counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BackendNodeCounts {
    pub total: u64,
    pub executed: u64,
    pub contributing: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MeshBackendCounts {
    pub graph: BackendNodeCounts,
    pub vm: BackendNodeCounts,
}

type Routes<T = usize> = BTreeMap<NodeId, BTreeSet<T>>;

/// Per node, the applied route positions and the applied destinations of one
/// snapshot.
fn snapshot_routes(observation: &MeshObservation) -> (Routes, Routes<NodeId>) {
    let mut positions = Routes::new();
    let mut destinations = Routes::new();
    for &(node, route) in &observation.hops {
        if let Some((position, destination)) = route {
            positions.entry(node).or_default().insert(position);
            destinations.entry(node).or_default().insert(destination);
        }
    }
    (positions, destinations)
}

/// Whether some node applied two different non-empty route sets across the
/// snapshots (T11.F14 for positions, T13.F07 for destinations).
pub fn route_varies_with_input<T: Ord>(snapshots: &[Routes<T>]) -> bool {
    let mut prior = BTreeMap::new();
    for routes in snapshots {
        for (&node, positions) in routes {
            if positions.is_empty() {
                continue;
            }
            if let Some(previous) = prior.insert(node, positions) {
                // Different nonempty sets necessarily have at least two positions in their union.
                if previous != positions {
                    return true;
                }
            }
        }
    }
    false
}

/// Whether some node applied two different routes within one snapshot: its
/// set of applied routes in that snapshot has two members (T19.F06).
pub fn route_varies_within_snapshot<T: Ord>(snapshots: &[Routes<T>]) -> bool {
    snapshots
        .iter()
        .any(|routes| routes.values().any(|set| set.len() > 1))
}

/// Remove only the chosen node and redirect references through its static
/// winner: the successor is the first node named `removed`'s static
/// incumbent (or `removed` itself), and every node of that id is removed
/// through [`CreatureGenome::remove_node`], since construction and lab
/// loading admit duplicate ids.
pub(crate) fn static_successor_bypass(genome: &CreatureGenome, removed: NodeId) -> CreatureGenome {
    let successor = genome
        .nodes()
        .iter()
        .find(|node| node.node_id == removed)
        .and_then(|node| static_incumbent(&node.targets).map(|index| node.targets[index].target_id))
        .unwrap_or(removed);
    let mut bypass = genome.clone();
    while let Some(idx) = bypass
        .nodes()
        .iter()
        .position(|node| node.node_id == removed)
    {
        bypass.remove_node(idx, Some(successor));
    }
    if bypass.entry_node_id() == removed {
        bypass.set_entry_node(successor);
    }
    bypass
}

/// Everything one observed battery pass yields about a genome's execution.
struct BatteryObservation {
    executed: BTreeSet<NodeId>,
    tick_reasons: TickReasonCounts,
    passes: usize,
    decided_passes: usize,
    pass_cap_hits: usize,
    cycle_carrying: bool,
    revisiting: bool,
    productive_cycle: bool,
    routes: Vec<Routes>,
    destinations: Vec<Routes<NodeId>>,
    baseline: Signature,
}

/// Sorted ascending indices of the genome's nodes carrying one of `ids`.
#[must_use]
pub fn indices_for_node_ids(genome: &CreatureGenome, ids: &BTreeSet<NodeId>) -> Vec<usize> {
    genome
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, node)| ids.contains(&node.node_id))
        .map(|(index, _)| index)
        .collect()
}

impl Battery {
    /// Run the complete battery under hop observation once.
    fn observe(
        &self,
        genome: &CreatureGenome,
        runtime: &RuntimeConfig,
        decay_rate: f32,
    ) -> BatteryObservation {
        let (snapshots, sequences) =
            self.execute_with_mode(genome, runtime, decay_rate, ObservedMeshExecution::default);
        let (routes, destinations): (Vec<_>, Vec<_>) = snapshots
            .iter()
            .map(|(_, observation)| snapshot_routes(observation))
            .unzip();
        let cycle_nodes = mesh_cycle_nodes(genome);
        let mut executed = BTreeSet::new();
        let mut tick_reasons = TickReasonCounts::default();
        let mut passes = 0;
        let mut decided_passes = 0;
        let mut pass_cap_hits = 0;
        let mut revisiting = false;
        let mut productive_cycle = false;
        for (output, observation) in snapshots.iter().chain(sequences.iter().flatten()) {
            tick_reasons.record(observation.termination_reason);
            passes += output.work_counters.passes as usize;
            decided_passes += output.work_counters.decided_passes as usize;
            pass_cap_hits += output.work_counters.pass_cap_hits as usize;
            let dispatched: BTreeSet<NodeId> = observation.hops.iter().map(|(id, _)| *id).collect();
            // A revisit is a node dispatched twice within one pass: every
            // pass after the first re-runs the chain from the entry (T19.F04).
            revisiting |= observation.passes().any(|pass| {
                pass.iter()
                    .map(|(id, _)| *id)
                    .collect::<BTreeSet<_>>()
                    .len()
                    < pass.len()
            });
            productive_cycle |= !dispatched.is_disjoint(&cycle_nodes)
                && output
                    .actions
                    .iter()
                    .any(|action| *action != WorldAction::NoOp);
            executed.extend(dispatched);
        }
        let baseline = Signature {
            snapshots: snapshots
                .into_iter()
                .map(|(output, _)| output.actions)
                .collect(),
            sequences: sequences
                .into_iter()
                .map(|sequence| {
                    sequence
                        .into_iter()
                        .map(|(output, _)| output.actions)
                        .collect()
                })
                .collect(),
        };
        BatteryObservation {
            executed,
            tick_reasons,
            passes,
            decided_passes,
            pass_cap_hits,
            cycle_carrying: !cycle_nodes.is_empty(),
            revisiting,
            productive_cycle,
            routes,
            destinations,
            baseline,
        }
    }

    /// The node ids this genome dispatches anywhere in the battery. Used as
    /// the observation stand-in for a live creature's dispatch record when a
    /// harness mutates genomes that never lived in the world (T11.F17).
    #[must_use]
    pub fn executed_node_ids(
        &self,
        genome: &CreatureGenome,
        runtime: &RuntimeConfig,
        decay_rate: f32,
    ) -> BTreeSet<NodeId> {
        self.observe(genome, runtime, decay_rate).executed
    }

    /// The same set as this genome's sorted mesh node indices.
    #[must_use]
    pub fn executed_indices(
        &self,
        genome: &CreatureGenome,
        runtime: &RuntimeConfig,
        decay_rate: f32,
    ) -> Vec<usize> {
        indices_for_node_ids(genome, &self.executed_node_ids(genome, runtime, decay_rate))
    }

    /// Observe an unmutated subject, then separately bypass each executed node from fresh state.
    #[must_use]
    pub fn mesh_execution(
        &self,
        genome: &CreatureGenome,
        runtime: &RuntimeConfig,
        decay_rate: f32,
    ) -> MeshExecutionReading {
        self.mesh_execution_sets(genome, runtime, decay_rate)
            .reading
    }

    /// [`Battery::mesh_execution`] with the node ids behind two of its counts:
    /// the nodes the battery dispatched and, among those, the nodes whose
    /// static-successor bypass changed the complete signature (T13.F01).
    /// Same single battery pass and same counts; nothing extra is executed.
    #[must_use]
    pub fn mesh_execution_sets(
        &self,
        genome: &CreatureGenome,
        runtime: &RuntimeConfig,
        decay_rate: f32,
    ) -> MeshExecutionSets {
        let BatteryObservation {
            executed,
            tick_reasons,
            passes,
            decided_passes,
            pass_cap_hits,
            cycle_carrying,
            revisiting,
            productive_cycle,
            routes,
            destinations,
            baseline,
        } = self.observe(genome, runtime, decay_rate);
        let mut backends = MeshBackendCounts::default();
        let mut knockout_count = 0;
        let mut contributing = BTreeSet::new();
        for node in genome.nodes() {
            let counts = match node.backend_def() {
                BackendDef::Graph(_) => &mut backends.graph,
                BackendDef::Vm(_) => &mut backends.vm,
            };
            counts.total += 1;
            if executed.contains(&node.node_id) {
                counts.executed += 1;
                if self.signature(
                    &static_successor_bypass(genome, node.node_id),
                    runtime,
                    decay_rate,
                ) == baseline
                {
                    knockout_count += 1;
                } else {
                    counts.contributing += 1;
                    contributing.insert(node.node_id);
                }
            }
        }
        MeshExecutionSets {
            reading: MeshExecutionReading {
                backends,
                total_node_count: genome.nodes().len(),
                reachable_node_count: mesh_reachable_nodes(genome).len(),
                executed_node_count: executed.len(),
                knockout_count,
                route_varies_with_input: route_varies_with_input(&routes),
                route_destination_varies: route_varies_with_input(&destinations),
                route_varies_within_snapshot: route_varies_within_snapshot(&routes),
                route_destination_varies_within_snapshot: route_varies_within_snapshot(
                    &destinations,
                ),
                tick_reasons,
                passes,
                decided_passes,
                pass_cap_hits,
                cycle_carrying,
                revisiting,
                productive_cycle,
            },
            executed,
            contributing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeConfig;
    use crate::contracts::votes::DirectedVoteKind;
    use crate::contracts::{NodeId, RouteTarget};
    use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};
    use crate::neighborhood::Battery;
    use proptest::prelude::*;

    /// A halting node; with `action`, it votes `Eat` 1.0 and `Decide` 1.0,
    /// so the pass that commits the `Eat` ends at it.
    fn node(id: u32, targets: &[u32], action: bool) -> NodeGenome {
        use crate::contracts::votes::VoteSink;
        NodeGenome::new(
            NodeId::new(id),
            vec![],
            BackendDef::Vm(VmBackendDef {
                register_count: 1,
                constants: vec![1.0],
                program: if action {
                    vec![
                        VmInstruction::LoadConst {
                            dst: 0,
                            const_idx: 0,
                        },
                        VmInstruction::AddVote {
                            sink: VoteSink::Eat.index() as u8,
                            src: 0,
                        },
                        VmInstruction::AddVote {
                            sink: VoteSink::Decide.index() as u8,
                            src: 0,
                        },
                        VmInstruction::Halt,
                    ]
                } else {
                    vec![VmInstruction::Halt]
                },
            }),
            targets
                .iter()
                .enumerate()
                .map(|(slot, &id)| RouteTarget {
                    target_id: NodeId::new(id),
                    slot: slot as u8,
                    gate_bias: 0.0,
                })
                .collect(),
        )
    }
    fn genome(nodes: Vec<NodeGenome>) -> CreatureGenome {
        CreatureGenome::new(
            NodeId::new(0),
            nodes,
            crate::creature::founder::default_founder_body(),
        )
    }
    fn reading(g: &CreatureGenome) -> MeshExecutionReading {
        Battery::generate(2).mesh_execution(g, &RuntimeConfig::default(), 0.0)
    }

    #[test]
    fn f18_backend_counts_partition_silent_contributing_and_unreachable_nodes() {
        for graph in [false, true] {
            let mut silent = node(0, &[1], false);
            let mut unreachable = node(2, &[], false);
            if graph {
                let blank = crate::genome::cgp::CgpGraphBackendDef::new_with_fixed_outputs();
                *silent.backend_edit().1 = BackendDef::Graph(blank.clone());
                *unreachable.backend_edit().1 = BackendDef::Graph(blank);
            }
            let r = reading(&genome(vec![silent, node(1, &[], true), unreachable]));
            assert_eq!(r.backends.graph.total, if graph { 2 } else { 0 });
            assert_eq!(r.backends.graph.executed, u64::from(graph));
            assert_eq!(r.backends.graph.contributing, 0);
            assert_eq!(r.backends.vm.total, if graph { 1 } else { 3 });
            assert_eq!(r.backends.vm.executed, if graph { 1 } else { 2 });
            assert_eq!(r.backends.vm.contributing, 1);
        }
    }

    #[test]
    fn graph_bus_producer_contributes_to_snapshot_actions() {
        use crate::contracts::{InputReference, WorldInputKey};
        use crate::genome::cgp::{
            CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource,
            OutputSinkKind,
        };
        let mut producer = node(0, &[1], false);
        *producer.input_refs_mut() = vec![InputReference::World(WorldInputKey::FoodHere {
            type_idx: Default::default(),
        })];
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(ComputeNode::new(
            ComputeNodeKind::WeightedSum,
            vec![GraphEdge::new(
                GraphSource::InputLeaf {
                    ref_idx: 0,
                    sub_idx: 0,
                },
                7.0,
            )],
        ));
        let surface = graph.sink_surface(OutputSinkKind::CustomOutput(0));
        graph.push_edge(surface, GraphEdge::new(GraphSource::ComputeNode(0), 1.0));
        *producer.backend_edit().1 = BackendDef::Graph(graph);
        let mut consumer = node(1, &[], false);
        *consumer.input_refs_mut() = vec![InputReference::UpstreamSlot(0)];
        if let BackendDef::Vm(vm) = consumer.backend_edit().1 {
            vm.program = vec![
                VmInstruction::ReadInput {
                    dst: 0,
                    ref_idx: 0,
                    sub_idx: 0,
                },
                VmInstruction::WriteActionParam {
                    field_idx: 0,
                    src: 0,
                },
                VmInstruction::AddVote { sink: 0, src: 0 },
                VmInstruction::Halt,
            ];
        }
        let g = genome(vec![producer, consumer]);
        let battery = Battery::generate(2);
        let runtime = RuntimeConfig::default();
        assert_ne!(
            battery.signature(&g, &runtime, 0.0).snapshots,
            battery
                .signature(&static_successor_bypass(&g, NodeId::new(0)), &runtime, 0.0)
                .snapshots
        );
        let r = reading(&g);
        assert_eq!(r.backends.graph.contributing, 1);
        assert_eq!(r.backends.vm.contributing, 1);
    }

    #[test]
    fn static_chain_counts_executed_silent_and_losing_structure() {
        let g = genome(vec![
            node(0, &[1, 2], false),
            node(1, &[], true),
            node(2, &[], true),
            node(3, &[], false),
        ]);
        let before = g.clone();
        let r = reading(&g);
        assert_eq!(
            (
                r.total_node_count,
                r.reachable_node_count,
                r.executed_node_count,
                r.knockout_count
            ),
            (4, 3, 2, 1)
        );
        assert!(!r.route_varies_with_input);
        assert_eq!(r.pass_cap_hits, 0);
        assert_eq!(g, before);
    }

    /// The executed set the harnesses feed the mutation engine as a stand-in
    /// for a live parent's dispatch record (T11.F17): exactly the nodes the
    /// battery dispatches, by id and as this genome's node indices.
    #[test]
    fn executed_node_ids_and_indices_name_only_the_dispatched_nodes() {
        // Node 0 routes to 1; node 2 is unreachable and node 3 is dangling.
        let g = genome(vec![
            node(0, &[1], false),
            node(1, &[], true),
            node(2, &[], true),
            node(3, &[], false),
        ]);
        let battery = Battery::generate(2);
        let runtime = RuntimeConfig::default();
        assert_eq!(
            battery.executed_node_ids(&g, &runtime, 0.0),
            BTreeSet::from([NodeId::new(0), NodeId::new(1)])
        );
        assert_eq!(battery.executed_indices(&g, &runtime, 0.0), vec![0, 1]);

        // Index mapping follows node order, not node id.
        let reordered = CreatureGenome::new(
            NodeId::new(0),
            vec![
                node(3, &[], false),
                node(2, &[], true),
                node(1, &[], true),
                node(0, &[1], false),
            ],
            crate::creature::founder::default_founder_body(),
        );
        assert_eq!(
            battery.executed_indices(&reordered, &runtime, 0.0),
            vec![2, 3]
        );
        assert_eq!(
            indices_for_node_ids(&reordered, &BTreeSet::from([NodeId::new(3)])),
            vec![0]
        );
        assert!(indices_for_node_ids(&reordered, &BTreeSet::new()).is_empty());
        assert!(indices_for_node_ids(&reordered, &BTreeSet::from([NodeId::new(77)])).is_empty());

        // A genome whose entry node is missing dispatches nothing at all.
        let dead = genome(vec![node(9, &[], true)]);
        assert!(battery.executed_node_ids(&dead, &runtime, 0.0).is_empty());
        assert!(battery.executed_indices(&dead, &runtime, 0.0).is_empty());
    }

    #[test]
    fn bypass_preserves_incoming_metadata_and_uses_bias_then_position() {
        let mut g = genome(vec![
            node(0, &[1, 1], false),
            node(1, &[2, 3, 4], false),
            node(2, &[], true),
        ]);
        let mut voter = g.node_mut(1).unwrap();
        voter.targets_mut()[1].gate_bias = 2.0;
        voter.targets_mut()[2].gate_bias = 2.0;
        let before = g.clone();
        let removed = static_successor_bypass(&g, NodeId::new(1));
        assert_eq!(removed.nodes().len(), 2);
        for (actual, old) in removed.nodes()[0].targets.iter().zip(&g.nodes()[0].targets) {
            assert_eq!(
                *actual,
                RouteTarget {
                    target_id: NodeId::new(3),
                    ..*old
                }
            );
        }
        assert_eq!(g, before);
        let entry = static_successor_bypass(&g, NodeId::new(0));
        assert_eq!(entry.entry_node_id(), NodeId::new(1));
    }

    #[test]
    fn bypass_no_self_and_missing_successors_remain_dangling() {
        for targets in [vec![], vec![1], vec![99]] {
            let g = genome(vec![node(0, &[1], false), node(1, &targets, false)]);
            let removed = static_successor_bypass(&g, NodeId::new(1));
            assert_eq!(
                removed.nodes()[0].targets[0].target_id,
                NodeId::new(if targets == vec![99] { 99 } else { 1 })
            );
            assert_eq!(reading(&removed).executed_node_count, 1);
        }
    }

    /// The T19.F02 cycle classes: `cycle_carrying` is static (a reachable
    /// node can route back to itself), `productive_cycle` needs a dispatched
    /// cycle node in an execution that returned something other than `NoOp`,
    /// and `pass_cap_hits` sums the capped passes over the battery.
    #[test]
    fn cycle_classes_read_static_cycles_and_productive_executions() {
        let battery = Battery::generate(2);
        let config = RuntimeConfig {
            max_mesh_hops: 2,
            ..RuntimeConfig::default()
        };
        let chain = genome(vec![node(0, &[1], false), node(1, &[], true)]);
        let r = battery.mesh_execution(&chain, &config, 0.0);
        assert!(!r.cycle_carrying);
        assert!(!r.revisiting);
        assert!(!r.productive_cycle);
        assert_eq!(r.pass_cap_hits, 0);

        let unreached_cycle = genome(vec![
            node(0, &[1], false),
            node(1, &[], true),
            node(2, &[2], true),
        ]);
        assert!(
            !battery
                .mesh_execution(&unreached_cycle, &config, 0.0)
                .cycle_carrying
        );

        // The deciding node ends the committing pass; the next pass, with
        // nothing left to decide, routes back toward the entry and the cap
        // ends it before the revisit.
        let productive = genome(vec![node(0, &[1], false), node(1, &[0], true)]);
        let r = battery.mesh_execution(&productive, &config, 0.0);
        assert!(r.cycle_carrying);
        assert!(!r.revisiting);
        assert!(r.productive_cycle);
        assert_eq!(r.decided_passes, 80);
        assert_eq!(r.pass_cap_hits, 80);

        // A self-looping voter without `Decide` revisits and is productive:
        // both of its passes cap, and the capped pass keeps its votes.
        let mut looping_voter = genome(vec![node(0, &[0], true)]);
        if let BackendDef::Vm(def) = looping_voter.node_mut(0).unwrap().into_backend_edit().1 {
            def.program[2] = VmInstruction::Halt;
        }
        let r = battery.mesh_execution(&looping_voter, &config, 0.0);
        assert!(r.cycle_carrying && r.revisiting && r.productive_cycle);
        assert_eq!(r.pass_cap_hits, 160);

        let capped = genome(vec![
            node(0, &[1], false),
            node(1, &[2], false),
            node(2, &[], false),
        ]);
        let r = battery.mesh_execution(&capped, &config, 0.0);
        assert!(!r.cycle_carrying);
        assert!(!r.productive_cycle);
        assert_eq!(r.pass_cap_hits, 80);
        assert_eq!(r.passes, 80);
    }

    #[test]
    fn missing_nodes_and_cap_termination_are_not_inferred_from_visits() {
        assert_eq!(reading(&genome(vec![])).executed_node_count, 0);
        assert_eq!(
            reading(&genome(vec![node(0, &[99], false)])).pass_cap_hits,
            0
        );
        let battery = Battery::generate(2);
        let config = RuntimeConfig {
            max_mesh_hops: 2,
            ..RuntimeConfig::default()
        };
        // A Halt-only self-loop runs to the cap in every execution (T19.F02):
        // one executed node, revisited, never productive.
        let looping = genome(vec![node(0, &[0], false)]);
        let r = battery.mesh_execution(&looping, &config, 0.0);
        assert_eq!(r.executed_node_count, 1);
        assert_eq!(r.tick_reasons.no_decision, 80);
        assert_eq!(r.pass_cap_hits, 80);
        assert!(r.cycle_carrying);
        assert!(r.revisiting);
        assert!(!r.productive_cycle);
        let chain = genome(vec![
            node(0, &[1], false),
            node(1, &[2], false),
            node(2, &[], false),
        ]);
        assert_eq!(
            battery.mesh_execution(&chain, &config, 0.0).pass_cap_hits,
            80
        );
        let terminal = genome(vec![node(0, &[1], false), node(1, &[0], true)]);
        assert_eq!(
            battery
                .mesh_execution(&terminal, &config, 0.0)
                .decided_passes,
            80
        );
    }

    #[test]
    fn conditional_routes_use_positions_even_when_destinations_match() {
        use crate::contracts::{InputReference, WorldInputKey};
        let mut router = node(0, &[1, 1], false);
        *router.input_refs_mut() = vec![InputReference::World(WorldInputKey::FoodHere {
            type_idx: Default::default(),
        })];
        if let BackendDef::Vm(vm) = router.backend_edit().1 {
            vm.program = vec![
                VmInstruction::ReadInput {
                    dst: 0,
                    ref_idx: 0,
                    sub_idx: 0,
                },
                VmInstruction::WriteRouteGate { slot: 1, src: 0 },
                VmInstruction::Halt,
            ];
        }
        let mut g = genome(vec![router, node(1, &[], true), node(2, &[], false)]);
        // Two positions naming the same node: the position reading varies,
        // the destination reading (T13.F07) does not.
        let same = reading(&g);
        assert!(same.route_varies_with_input);
        assert!(!same.route_destination_varies);
        g.node_mut(0).unwrap().targets_mut()[1].target_id = NodeId::new(2);
        let r = reading(&g);
        assert!(r.route_varies_with_input);
        assert!(r.route_destination_varies);
        assert_eq!(r.knockout_count, 1); // the silent losing terminal only
    }

    /// A router whose gate reads one input and targets `[1, 2]`: position 0
    /// (node 1, which commits `Eat` and decides) while the input is zero,
    /// position 1 (node 2, silent) once it is positive.
    fn gated_router(input: crate::contracts::InputReference, sub_idx: u16) -> NodeGenome {
        let mut router = node(0, &[1, 2], false);
        *router.input_refs_mut() = vec![input];
        if let BackendDef::Vm(vm) = router.backend_edit().1 {
            vm.program = vec![
                VmInstruction::ReadInput {
                    dst: 0,
                    ref_idx: 0,
                    sub_idx,
                },
                VmInstruction::WriteRouteGate { slot: 1, src: 0 },
                VmInstruction::Halt,
            ];
        }
        router
    }

    /// State-driven variation: the router reads the tick's `Eat` commit
    /// count, so it routes to node 1 on the first pass and to node 2 on the
    /// second, the same way in every snapshot.
    #[test]
    fn route_varying_within_each_snapshot_but_not_across_reads_within_only() {
        use crate::contracts::InputReference;
        let g = genome(vec![
            gated_router(InputReference::CommitCounts, 0),
            node(1, &[], true),
            node(2, &[], false),
        ]);
        let r = reading(&g);
        assert!(r.route_varies_within_snapshot);
        assert!(r.route_destination_varies_within_snapshot);
        assert!(!r.route_varies_with_input);
        assert!(!r.route_destination_varies);
    }

    /// Input-driven variation: the router reads food under the creature,
    /// one route per snapshot, a different one across snapshots.
    #[test]
    fn route_varying_across_snapshots_only_reads_across_only() {
        use crate::contracts::{InputReference, WorldInputKey};
        let router = gated_router(
            InputReference::World(WorldInputKey::FoodHere {
                type_idx: Default::default(),
            }),
            0,
        );
        let r = reading(&genome(vec![
            router,
            node(1, &[], true),
            node(2, &[], true),
        ]));
        assert!(!r.route_varies_within_snapshot);
        assert!(!r.route_destination_varies_within_snapshot);
        assert!(r.route_varies_with_input);
        assert!(r.route_destination_varies);
    }

    #[test]
    fn founder_routes_vary_neither_within_nor_across_snapshots() {
        let founder = crate::creature::founder::founder_genome(
            crate::config::FounderProfile::V3Alpha1,
            crate::creature::founder::default_founder_body(),
        );
        let r = reading(&founder);
        assert!(!r.route_varies_within_snapshot);
        assert!(!r.route_destination_varies_within_snapshot);
        assert!(!r.route_varies_with_input);
        assert!(!r.route_destination_varies);
    }

    #[test]
    fn within_snapshot_variation_needs_two_routes_in_one_snapshot() {
        let id = NodeId::new(0);
        let one = |p: usize| BTreeMap::from([(id, BTreeSet::from([p]))]);
        assert!(!route_varies_within_snapshot(&[one(0), one(1)]));
        assert!(!route_varies_within_snapshot(&[Routes::<usize>::new()]));
        assert!(route_varies_within_snapshot(&[
            one(0),
            BTreeMap::from([(id, BTreeSet::from([0, 1]))])
        ]));
    }

    type Hop = (NodeId, Option<(usize, NodeId)>);

    fn observation(hops: Vec<Hop>) -> MeshObservation {
        MeshObservation {
            hops,
            pass_starts: vec![0],
            termination_reason: TerminationReason::NoDecision,
        }
    }

    /// The position and destination flags `(within, across)` of the snapshots.
    fn route_flags(snapshots: &[Vec<Hop>]) -> [(bool, bool); 2] {
        let (positions, destinations): (Vec<_>, Vec<_>) = snapshots
            .iter()
            .map(|hops| snapshot_routes(&observation(hops.clone())))
            .unzip();
        [
            (
                route_varies_within_snapshot(&positions),
                route_varies_with_input(&positions),
            ),
            (
                route_varies_within_snapshot(&destinations),
                route_varies_with_input(&destinations),
            ),
        ]
    }

    /// Per route field (position, destination), the flags defined directly
    /// from the hop lists: within, a node with two different applied values in
    /// one snapshot; across, a node whose non-empty applied sets differ
    /// between two snapshots.
    fn oracle_flags(snapshots: &[Vec<Hop>]) -> [(bool, bool); 2] {
        let field = |route: (usize, NodeId), destination: bool| {
            if destination {
                route.1 .0 as usize
            } else {
                route.0
            }
        };
        [false, true].map(|destination| {
            let sets: Vec<BTreeMap<NodeId, BTreeSet<usize>>> = snapshots
                .iter()
                .map(|hops| {
                    let mut sets = BTreeMap::<NodeId, BTreeSet<usize>>::new();
                    for &(node, route) in hops {
                        if let Some(route) = route {
                            sets.entry(node)
                                .or_default()
                                .insert(field(route, destination));
                        }
                    }
                    sets
                })
                .collect();
            let within = sets.iter().any(|s| s.values().any(|set| set.len() > 1));
            let across = sets.iter().enumerate().any(|(i, a)| {
                sets[i + 1..].iter().any(|b| {
                    a.iter()
                        .any(|(node, set)| b.get(node).is_some_and(|other| other != set))
                })
            });
            (within, across)
        })
    }

    fn hop_strategy() -> impl Strategy<Value = Hop> {
        (0u32..4, prop::option::of((0usize..3, 0u32..4))).prop_map(|(node, route)| {
            (
                NodeId::new(node),
                route.map(|(position, destination)| (position, NodeId::new(destination))),
            )
        })
    }

    proptest! {
        /// Within-snapshot variation is two different applied routes for one
        /// node inside one snapshot; the same routes split across snapshots
        /// read across-only, and split across nodes read neither.
        #[test]
        fn within_snapshot_route_variation_detects_only_one_node_in_one_snapshot(
            snapshots in prop::collection::vec(prop::collection::vec(hop_strategy(), 0..6), 1..5),
            at in any::<prop::sample::Index>(),
            node in 0u32..4,
            position in 0usize..3,
            position_step in 1usize..3,
            destination in 0u32..4,
            destination_step in 1u32..4,
        ) {
            prop_assert_eq!(route_flags(&snapshots), oracle_flags(&snapshots));

            // Two different routes for one node in one snapshot flag within.
            let mut injected = snapshots.clone();
            injected[at.index(snapshots.len())].extend([
                (NodeId::new(node), Some((position, NodeId::new(destination)))),
                (
                    NodeId::new(node),
                    Some((position + position_step, NodeId::new(destination + destination_step))),
                ),
            ]);
            let [(positions_within, _), (destinations_within, _)] = route_flags(&injected);
            prop_assert!(positions_within && destinations_within);

            // Each hop in its own snapshot: never within, and across, because
            // the injected node's two routes now sit in different snapshots.
            let separated: Vec<Vec<Hop>> = injected.concat().into_iter().map(|hop| vec![hop]).collect();
            prop_assert_eq!(route_flags(&separated), [(false, true); 2]);

            // Each hop on its own node, snapshots kept: neither flag.
            let mut next = 0u32;
            let relabeled: Vec<Vec<Hop>> = injected
                .iter()
                .map(|hops| {
                    hops.iter()
                        .map(|&(_, route)| {
                            next += 1;
                            (NodeId::new(next), route)
                        })
                        .collect()
                })
                .collect();
            prop_assert_eq!(route_flags(&relabeled), [(false, false); 2]);
        }
    }

    #[test]
    fn repeated_route_sets_and_visit_absence_do_not_establish_input_variation() {
        let id = NodeId::new(0);
        let both = BTreeMap::from([(id, BTreeSet::from([0, 1]))]);
        assert!(!route_varies_with_input(&[
            both.clone(),
            Routes::new(),
            both.clone()
        ]));
        assert!(route_varies_with_input(&[
            both,
            BTreeMap::from([(id, BTreeSet::from([0]))])
        ]));
        assert!(!route_varies_with_input(&[
            BTreeMap::from([(id, BTreeSet::new())]),
            BTreeMap::from([(id, BTreeSet::from([1]))])
        ]));
    }

    #[test]
    fn graph_and_vm_memory_producers_and_sequence_only_effects_contribute() {
        use crate::contracts::{InputReference, WorldInputKey};
        use crate::genome::cgp::{
            CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource,
            OutputSinkKind,
        };
        let mut reader = node(0, &[1], false);
        if let BackendDef::Vm(vm) = reader.backend_edit().1 {
            vm.program = vec![
                VmInstruction::LoadSlotImm {
                    dst: 0,
                    slot_idx: 0,
                },
                VmInstruction::WriteActionParam {
                    field_idx: 0,
                    src: 0,
                },
                VmInstruction::AddVote { sink: 0, src: 0 },
                VmInstruction::Halt,
            ];
        }
        let mut writer = node(1, &[], false);
        if let BackendDef::Vm(vm) = writer.backend_edit().1 {
            vm.constants = vec![3.0];
            vm.program = vec![
                VmInstruction::LoadConst {
                    dst: 0,
                    const_idx: 0,
                },
                VmInstruction::StoreSlotImm {
                    slot_idx: 0,
                    src: 0,
                },
                VmInstruction::Halt,
            ];
        }
        let battery = Battery::generate(2);
        let runtime = RuntimeConfig::default();
        let g = genome(vec![reader.clone(), writer]);
        let baseline = battery.signature(&g, &runtime, 0.0);
        let bypass = battery.signature(&static_successor_bypass(&g, NodeId::new(1)), &runtime, 0.0);
        assert_eq!(baseline.snapshots, bypass.snapshots);
        assert_ne!(baseline.sequences, bypass.sequences);
        assert_eq!(reading(&g).knockout_count, 0);
        assert_eq!(reading(&g).backends.vm.contributing, 2);
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(ComputeNode::new(ComputeNodeKind::WeightedSum, vec![]));
        graph = graph.with_sink_inputs(
            OutputSinkKind::WriteSlot(0),
            vec![GraphEdge::new(
                GraphSource::InputLeaf {
                    ref_idx: 0,
                    sub_idx: 0,
                },
                7.0,
            )],
        );
        let graph_writer = NodeGenome::new(
            NodeId::new(1),
            vec![InputReference::World(WorldInputKey::FoodHere {
                type_idx: Default::default(),
            })],
            BackendDef::Graph(graph),
            vec![],
        );
        let graph_genome = genome(vec![reader, graph_writer]);
        let r = reading(&graph_genome);
        assert_eq!(r.knockout_count, 0);
        assert_eq!(r.backends.graph.contributing, 1);
        assert_eq!(r.backends.vm.contributing, 1);
        let baseline = battery.signature(&graph_genome, &runtime, 0.0);
        let bypass = battery.signature(
            &static_successor_bypass(&graph_genome, NodeId::new(1)),
            &runtime,
            0.0,
        );
        assert_eq!(baseline.snapshots, bypass.snapshots);
        assert_ne!(baseline.sequences, bypass.sequences);
    }

    #[test]
    fn bypass_forwards_predecessor_upstream_and_compares_action_payloads() {
        use crate::contracts::InputReference;
        let mut producer = node(0, &[1], false);
        if let BackendDef::Vm(vm) = producer.backend_edit().1 {
            vm.constants = vec![1.0];
            vm.program = vec![
                VmInstruction::LoadConst {
                    dst: 0,
                    const_idx: 0,
                },
                VmInstruction::WriteInternalPayload {
                    slot_idx: 0,
                    src: 0,
                },
                VmInstruction::Halt,
            ];
        }
        let mut middle = producer.clone();
        middle.node_id = NodeId::new(1);
        middle.targets[0].target_id = NodeId::new(2);
        if let BackendDef::Vm(vm) = middle.backend_edit().1 {
            vm.constants[0] = -1.0;
        }
        // The consumer steals the bus value: it writes upstream slot 0 into
        // the `StealEffort` field and votes one steal.
        let mut consumer = node(2, &[], false);
        *consumer.input_refs_mut() = vec![InputReference::UpstreamSlot(0)];
        if let BackendDef::Vm(vm) = consumer.backend_edit().1 {
            vm.program = vec![
                VmInstruction::ReadInput {
                    dst: 0,
                    ref_idx: 0,
                    sub_idx: 0,
                },
                VmInstruction::WriteActionParam {
                    field_idx: crate::contracts::votes::ActionParamField::StealEffort.index() as u8,
                    src: 0,
                },
                VmInstruction::LoadConst {
                    dst: 0,
                    const_idx: 0,
                },
                VmInstruction::AddVote {
                    sink: crate::contracts::votes::VoteSink::Directed(
                        DirectedVoteKind::StealEnergy,
                        0,
                    )
                    .index() as u8,
                    src: 0,
                },
                VmInstruction::Halt,
            ];
        }
        let g = genome(vec![producer, middle, consumer]);
        let battery = Battery::generate(2);
        let runtime = RuntimeConfig::default();
        let baseline = battery.signature(&g, &runtime, 0.0);
        let bypass = static_successor_bypass(&g, NodeId::new(1));
        let actual = battery.signature(&bypass, &runtime, 0.0);
        assert_ne!(baseline, actual);
        assert_eq!(
            actual.snapshots[0],
            vec![crate::contracts::WorldAction::StealEnergy {
                direction: crate::contracts::Direction::N,
                effort: 2.0,
            }]
        );
        assert_eq!(
            baseline.snapshots[0],
            vec![crate::contracts::WorldAction::StealEnergy {
                direction: crate::contracts::Direction::N,
                effort: 0.5,
            }]
        );
        assert_eq!(reading(&g).knockout_count, 1); // overwritten producer is silent
    }

    proptest! {
        #[test]
        fn counts_and_bypass_preserve_bounds_and_source(targets in prop::collection::vec(prop::collection::vec(0u32..8, 0..3), 1..8), removed in 0u32..8) {
            for graph_parity in [0, 1] {
            let g = genome(targets.iter().enumerate().map(|(i,t)| {
                let mut n = node(i as u32,t,false);
                if i % 2 == graph_parity { *n.backend_edit().1 = BackendDef::Graph(crate::genome::cgp::CgpGraphBackendDef::new_with_fixed_outputs()); }
                n
            }).collect());
            let before = g.clone();
            let r = reading(&g);
            prop_assert_eq!(r.backends.graph.total + r.backends.vm.total, r.total_node_count as u64);
            prop_assert_eq!(r.backends.graph.executed + r.backends.vm.executed, r.executed_node_count as u64);
            prop_assert_eq!(r.backends.graph.contributing + r.backends.vm.contributing, (r.executed_node_count - r.knockout_count) as u64);
            for counts in [r.backends.graph, r.backends.vm] { prop_assert!(counts.contributing <= counts.executed && counts.executed <= counts.total); }
            prop_assert!(r.knockout_count <= r.executed_node_count);
            prop_assert!(r.executed_node_count <= r.reachable_node_count);
            prop_assert!(r.reachable_node_count <= r.total_node_count);
            let reachable: BTreeSet<_> = mesh_reachable_nodes(&g).iter().map(|&index| g.nodes()[index].node_id).collect();
            let (snapshots, sequences) = Battery::generate(2).execute_with_mode(&g, &RuntimeConfig::default(), 0.0, ObservedMeshExecution::default);
            let executed: BTreeSet<_> = snapshots.iter().chain(sequences.iter().flatten()).flat_map(|(_, observation)| observation.hops.iter().map(|(id, _)| *id)).collect();
            prop_assert!(executed.is_subset(&reachable));
            prop_assert_eq!(executed.len(), r.executed_node_count);

            let bypass = static_successor_bypass(&g, NodeId::new(removed));
            prop_assert!(!bypass.nodes().iter().any(|n| n.node_id == NodeId::new(removed)));
            for original in g.nodes() {
                if original.node_id != NodeId::new(removed) {
                    let retained = bypass.nodes().iter().find(|n| n.node_id == original.node_id).unwrap();
                    prop_assert_eq!(retained.backend_def(), original.backend_def());
                    prop_assert_eq!(retained.input_refs(), original.input_refs());
                    prop_assert_eq!(retained.targets.len(), original.targets.len());
                    for (a,b) in retained.targets.iter().zip(&original.targets) {
                        prop_assert_eq!((a.slot,a.gate_bias), (b.slot,b.gate_bias));
                        if b.target_id != NodeId::new(removed) { prop_assert_eq!(a.target_id,b.target_id); }
                    }
                }
            }
            prop_assert_eq!(g,before);
            }
        }
    }

    /// The sibling reading exposes ids without moving any count: the executed
    /// and contributing sets have exactly the sizes the counts report, and
    /// contributing is a subset of executed.
    #[test]
    fn mesh_execution_sets_carry_the_ids_behind_the_unchanged_counts() {
        let config = RuntimeConfig::default();
        let battery = Battery::generate(2);
        let genome = crate::creature::founder::founder_genome(
            crate::config::FounderProfile::V3Alpha1,
            crate::creature::founder::default_founder_body(),
        );
        let sets = battery.mesh_execution_sets(&genome, &config, 0.0);
        assert_eq!(sets.reading, battery.mesh_execution(&genome, &config, 0.0));
        assert_eq!(sets.executed.len(), sets.reading.executed_node_count);
        assert_eq!(
            sets.contributing.len(),
            sets.reading.executed_node_count - sets.reading.knockout_count
        );
        assert!(sets.contributing.is_subset(&sets.executed));
        assert!(!sets.executed.is_empty(), "the founder dispatches nodes");
        let ids: BTreeSet<_> = genome.nodes().iter().map(|node| node.node_id).collect();
        assert!(sets.executed.is_subset(&ids));
    }

    /// Adding counts sums each reason field by field, so a drift walk's
    /// aggregate over many readings keeps every reason's total.
    #[test]
    fn tick_reason_counts_add_sums_each_reason() {
        let mut total = TickReasonCounts {
            no_decision: 10,
            terminate_voted: 20,
            action_cap_reached: 30,
            energy_exhausted: 40,
        };
        total.add(&TickReasonCounts {
            no_decision: 1,
            terminate_voted: 2,
            action_cap_reached: 3,
            energy_exhausted: 4,
        });
        assert_eq!(
            total,
            TickReasonCounts {
                no_decision: 11,
                terminate_voted: 22,
                action_cap_reached: 33,
                energy_exhausted: 44,
            }
        );
        assert_eq!(total.total(), 110);
    }

    /// The bypass by direct list surgery: every node of `removed` dropped,
    /// every target naming it and the entry redirected to the first such
    /// node's static incumbent.
    fn bypass_by_retain(genome: &CreatureGenome, removed: NodeId) -> CreatureGenome {
        let successor = genome
            .nodes()
            .iter()
            .find(|node| node.node_id == removed)
            .and_then(|node| {
                static_incumbent(&node.targets).map(|index| node.targets[index].target_id)
            })
            .unwrap_or(removed);
        let mut nodes: Vec<NodeGenome> = genome
            .nodes()
            .iter()
            .filter(|node| node.node_id != removed)
            .cloned()
            .collect();
        for node in &mut nodes {
            for target in &mut node.targets {
                if target.target_id == removed {
                    target.target_id = successor;
                }
            }
        }
        let entry = if genome.entry_node_id() == removed {
            successor
        } else {
            genome.entry_node_id()
        };
        CreatureGenome::new(entry, nodes, *genome.body())
    }

    proptest! {
        /// The bypass through `remove_node` and `set_entry_node` equals the
        /// list surgery on every genome, duplicate ids, dangling targets and
        /// a removed entry included.
        #[test]
        fn the_bypass_matches_dropping_every_node_of_the_removed_id(
            nodes in prop::collection::vec(
                (0u32..4, prop::collection::vec((0u32..5, -2i8..3), 0..4)),
                1..6,
            ),
            entry in 0u32..5,
            removed in 0u32..5,
        ) {
            let nodes = nodes
                .iter()
                .map(|(id, targets)| {
                    let ids: Vec<u32> = targets.iter().map(|&(target, _)| target).collect();
                    let mut built = node(*id, &ids, false);
                    for (target, &(_, bias)) in built.targets.iter_mut().zip(targets) {
                        target.gate_bias = f32::from(bias);
                    }
                    built
                })
                .collect();
            let genome = CreatureGenome::new(
                NodeId::new(entry),
                nodes,
                crate::creature::founder::default_founder_body(),
            );
            let removed = NodeId::new(removed);
            prop_assert_eq!(
                static_successor_bypass(&genome, removed),
                bypass_by_retain(&genome, removed)
            );
        }
    }
}
