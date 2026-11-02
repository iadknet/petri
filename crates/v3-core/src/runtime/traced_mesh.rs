//! Trace recording adapter for the shared mesh routing loop.

use crate::config::RuntimeConfig;
use crate::contracts::votes::VoteVector;
use crate::contracts::OUTPUT_SLOT_COUNT;
use crate::contracts::{
    Direction, DynamicIntrospectionKey, InputReference, NodeId, SHARED_MEMORY_SLOTS,
};
use crate::genome::routes::effective_gate_score;
use crate::genome::{BackendDef, CreatureGenome, NodeGenome};
use crate::runtime::cgp::execute_graph_node_traced;
use crate::runtime::inputs::{resolve_input, ResolveCtx};
use crate::runtime::mesh::{execute_creature_mesh_impl, MeshExecutionMode, UntracedMeshExecution};
use crate::runtime::state::GraphRuntimeState;
use crate::runtime::trace::domain::{
    BackendTrace, DecisionInputs, MeshHopTrace, MeshPassTrace, TraceGateScore, TraceRouteDecision,
};
use crate::runtime::traced_vm::execute_vm_node_traced;
use crate::runtime::types::{MeshOutput, MeshSideOutputs, NodeResult};
use crate::sensors::perception::SensorSnapshot;

/// Execute the creature's mesh with trace recording: the output, every hop
/// of the tick across passes, and one record per pass (T19.F04).
///
/// Before the first mesh execution of each new world tick, the caller must call
/// [`GraphRuntimeState::begin_tick`] on `graph_runtime`. Nodes may be
/// dispatched any number of times within the tick, up to the per-pass cap.
#[allow(clippy::too_many_arguments)]
pub fn execute_creature_mesh_traced(
    genome: &CreatureGenome,
    sensors: &SensorSnapshot,
    energy: &mut f32,
    shared_memory: &mut [f32; SHARED_MEMORY_SLOTS],
    prev_shared_memory: &[f32; SHARED_MEMORY_SLOTS],
    graph_runtime: &mut GraphRuntimeState,
    config: &RuntimeConfig,
    heading: Direction,
) -> (MeshOutput, Vec<MeshHopTrace>, Vec<MeshPassTrace>) {
    let recorded = execute_creature_mesh_impl(
        genome,
        sensors,
        energy,
        shared_memory,
        prev_shared_memory,
        graph_runtime,
        config,
        heading,
        RecordingMeshExecution::new(config.max_mesh_hops.max(1) as usize),
    );
    (recorded.output, recorded.hops, recorded.passes)
}

/// [`execute_creature_mesh_traced`] under a budget (T21.F04): hop and pass
/// records are stored while `limit` admits them; the first that does not fit
/// sets [`RecordedMesh::truncated`] and every later node of the tick runs
/// through the untraced executors with nothing recorded. The output is the
/// untraced path's either way.
#[cfg(feature = "telemetry-seams")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_creature_mesh_budgeted(
    genome: &CreatureGenome,
    sensors: &SensorSnapshot,
    energy: &mut f32,
    shared_memory: &mut [f32; SHARED_MEMORY_SLOTS],
    prev_shared_memory: &[f32; SHARED_MEMORY_SLOTS],
    graph_runtime: &mut GraphRuntimeState,
    config: &RuntimeConfig,
    heading: Direction,
    limit: Option<RecordLimit>,
) -> RecordedMesh {
    let mut mode = RecordingMeshExecution::new(config.max_mesh_hops.max(1) as usize);
    mode.limit = limit;
    execute_creature_mesh_impl(
        genome,
        sensors,
        energy,
        shared_memory,
        prev_shared_memory,
        graph_runtime,
        config,
        heading,
        mode,
    )
}

/// What the recording mode leaves: the output and the records it kept.
pub(crate) struct RecordedMesh {
    pub(crate) output: MeshOutput,
    pub(crate) hops: Vec<MeshHopTrace>,
    pub(crate) passes: Vec<MeshPassTrace>,
    /// The cap the first record that did not fit met.
    #[cfg(feature = "telemetry-seams")]
    pub(crate) truncated: Option<TruncationReason>,
}

/// Which cap ended a recording.
#[cfg(feature = "telemetry-seams")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationReason {
    Events,
    Bytes,
}

/// The events and bytes a tick's mesh records may still take.
#[cfg(feature = "telemetry-seams")]
#[derive(Debug, Clone, Copy)]
pub(crate) struct RecordLimit {
    pub(crate) events: u32,
    pub(crate) bytes: u64,
}

pub(crate) struct RecordingMeshExecution {
    hops: Vec<MeshHopTrace>,
    passes: Vec<MeshPassTrace>,
    /// The decision state the dispatch in flight resolves against, taken
    /// by the `record_hop` that follows it.
    dispatch_inputs: Option<DecisionInputs>,
    /// What is left for records; `None` records everything.
    #[cfg(feature = "telemetry-seams")]
    limit: Option<RecordLimit>,
    #[cfg(feature = "telemetry-seams")]
    truncated: Option<TruncationReason>,
}

impl RecordingMeshExecution {
    pub(crate) fn new(max_hops: usize) -> Self {
        Self {
            hops: Vec::with_capacity(max_hops),
            passes: Vec::new(),
            dispatch_inputs: None,
            #[cfg(feature = "telemetry-seams")]
            limit: None,
            #[cfg(feature = "telemetry-seams")]
            truncated: None,
        }
    }

    /// Whether records are still being kept this tick.
    #[inline]
    fn recording(&self) -> bool {
        #[cfg(feature = "telemetry-seams")]
        {
            self.truncated.is_none()
        }
        #[cfg(not(feature = "telemetry-seams"))]
        {
            true
        }
    }
}

#[cfg(feature = "telemetry-seams")]
impl RecordLimit {
    /// Takes one record bound for `into` from the limit: the `heap` bytes
    /// the record owns and, when `into` is full, the slots `into` grows by
    /// (doubling, or one when doubling does not fit), charged before it
    /// grows. `Err` names the cap the record does not fit.
    fn take<T>(&mut self, into: &mut Vec<T>, heap: u64) -> Result<(), TruncationReason> {
        if self.events == 0 {
            return Err(TruncationReason::Events);
        }
        let slot = std::mem::size_of::<T>() as u64;
        let left = self.bytes;
        let fits = |slots: usize| heap + slots as u64 * slot <= left;
        let candidates = if into.len() < into.capacity() {
            [0, 0]
        } else {
            [into.capacity().max(1), 1]
        };
        let growth = candidates
            .into_iter()
            .find(|&n| fits(n))
            .ok_or(TruncationReason::Bytes)?;
        let before = into.capacity();
        into.reserve_exact(growth);
        let grown = (into.capacity() - before) as u64 * slot;
        self.bytes = self.bytes.saturating_sub(heap + grown);
        self.events -= 1;
        Ok(())
    }
}

/// Whether a record owning `heap` bytes may go into `into`: always without
/// a limit; a record the limit does not take sets `truncated`.
#[cfg(feature = "telemetry-seams")]
fn admit<T>(
    limit: &mut Option<RecordLimit>,
    truncated: &mut Option<TruncationReason>,
    into: &mut Vec<T>,
    heap: impl FnOnce() -> u64,
) -> bool {
    let Some(limit) = limit else {
        return true;
    };
    limit
        .take(into, heap())
        .map_err(|reason| *truncated = Some(reason))
        .is_ok()
}

/// Each decision-state input as `resolve_input` returns it to this dispatch.
/// Nothing commits mid-dispatch, so these are the values every read in the
/// dispatch sees (T19.F05).
fn decision_inputs(
    sensors: &SensorSnapshot,
    upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
    energy: f32,
    energy_consumed: f32,
    side_outputs: &MeshSideOutputs,
) -> DecisionInputs {
    let ctx = ResolveCtx {
        sensors,
        upstream_slots,
        energy,
        energy_consumed,
        action_queue: &side_outputs.action_queue,
        votes: &side_outputs.votes,
        previous_pass_votes: &side_outputs.previous_pass_votes,
        commit_counts: &side_outputs.commit_counts,
        mesh_hops: side_outputs.work_counters.mesh_hops,
    };
    let read =
        |reference: InputReference, sub_idx: usize| resolve_input(&reference, sub_idx as u16, &ctx);
    DecisionInputs {
        action_votes: std::array::from_fn(|sub| read(InputReference::ActionVotes, sub)),
        previous_pass_votes: std::array::from_fn(|sub| {
            read(InputReference::PreviousPassVotes, sub)
        }),
        commit_counts: std::array::from_fn(|sub| read(InputReference::CommitCounts, sub)),
        hops_this_tick: read(
            InputReference::DynamicIntrospection(DynamicIntrospectionKey::HopsThisTick),
            0,
        ),
    }
}

impl MeshExecutionMode for RecordingMeshExecution {
    /// `None` once the tick's recording truncated: the node then ran
    /// through the untraced executors.
    type BackendTrace = Option<BackendTrace>;
    type Output = RecordedMesh;

    const RECORDS_HOPS: bool = true;

    #[allow(clippy::too_many_arguments)]
    fn execute_node(
        &mut self,
        node: &NodeGenome,
        node_idx: usize,
        upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
        energy: &mut f32,
        energy_consumed: f32,
        shared_memory: &mut [f32; SHARED_MEMORY_SLOTS],
        prev_shared_memory: &[f32; SHARED_MEMORY_SLOTS],
        graph_runtime: &mut GraphRuntimeState,
        sensors: &SensorSnapshot,
        config: &RuntimeConfig,
        side_outputs: &mut MeshSideOutputs,
    ) -> (NodeResult, Option<BackendTrace>) {
        if !self.recording() {
            let (result, ()) = UntracedMeshExecution.execute_node(
                node,
                node_idx,
                upstream_slots,
                energy,
                energy_consumed,
                shared_memory,
                prev_shared_memory,
                graph_runtime,
                sensors,
                config,
                side_outputs,
            );
            return (result, None);
        }
        self.dispatch_inputs = Some(decision_inputs(
            sensors,
            upstream_slots,
            *energy,
            energy_consumed,
            side_outputs,
        ));
        match node.backend_def() {
            BackendDef::Vm(def) => {
                let (result, trace) = execute_vm_node_traced(
                    def,
                    node.input_refs(),
                    upstream_slots,
                    energy,
                    energy_consumed,
                    shared_memory,
                    prev_shared_memory,
                    sensors,
                    config,
                    side_outputs,
                );
                (result, Some(BackendTrace::Vm(trace)))
            }
            BackendDef::Graph(def) => {
                let (result, trace) = execute_graph_node_traced(
                    def,
                    node.input_refs(),
                    upstream_slots,
                    energy,
                    energy_consumed,
                    node_idx,
                    graph_runtime,
                    sensors,
                    config,
                    side_outputs,
                    shared_memory,
                    prev_shared_memory,
                );
                (result, Some(BackendTrace::Graph(trace)))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_hop(
        &mut self,
        hop_index: usize,
        pass_index: u32,
        node: &NodeGenome,
        upstream_slots: [f32; OUTPUT_SLOT_COUNT],
        energy_before: f32,
        energy_after: f32,
        result: &NodeResult,
        route_result: Option<(usize, NodeId)>,
        vote_contribution: VoteVector,
        backend_trace: Option<BackendTrace>,
    ) {
        let decision_inputs = self.dispatch_inputs.take();
        let Some((backend_trace, decision_inputs)) = backend_trace.zip(decision_inputs) else {
            return;
        };
        let route = route_result.map(|(selected_target_idx, selected_target_id)| {
            let gate_scores = node
                .targets
                .iter()
                .map(|target| {
                    let runtime_score = result.route_gates.score_for_slot(target.slot);
                    TraceGateScore {
                        slot: target.slot,
                        target_id: target.target_id,
                        gate_bias: target.gate_bias,
                        runtime_score,
                        effective_score: effective_gate_score(target, &result.route_gates.scores),
                    }
                })
                .collect();
            TraceRouteDecision {
                gate_scores,
                selected_target_idx,
                selected_target_id,
            }
        });

        let hop = MeshHopTrace {
            hop_index,
            pass_index,
            node_id: node.node_id,
            input_refs: node.input_refs().to_vec(),
            upstream_slots,
            energy_before,
            energy_after,
            output_slots: result.output_slots,
            route,
            vote_contribution,
            decision_inputs,
            backend_trace,
        };
        #[cfg(feature = "telemetry-seams")]
        if !admit(&mut self.limit, &mut self.truncated, &mut self.hops, || {
            hop.heap_bytes()
        }) {
            return;
        }
        self.hops.push(hop);
    }

    fn record_pass(&mut self, pass: MeshPassTrace) {
        if !self.recording() {
            return;
        }
        #[cfg(feature = "telemetry-seams")]
        if !admit(&mut self.limit, &mut self.truncated, &mut self.passes, || 0) {
            return;
        }
        self.passes.push(pass);
    }

    fn finish(self, output: MeshOutput) -> Self::Output {
        RecordedMesh {
            output,
            hops: self.hops,
            passes: self.passes,
            #[cfg(feature = "telemetry-seams")]
            truncated: self.truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuntimeConfig;
    use crate::contracts::votes::{ActionParamField, VoteKind, VoteSink};
    use crate::contracts::{
        DynamicIntrospectionKey, InputReference, NodeId, RouteTarget, WorldAction,
    };
    use crate::genome::cgp::{
        CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource, OutputSinkKind,
    };
    use crate::genome::{
        BackendDef, CreatureGenome, HebbianRule, Learning, NodeGenome, VmBackendDef, VmInstruction,
    };
    use crate::runtime::mesh::execute_creature_mesh;
    use crate::runtime::state::GraphRuntimeState;
    use crate::runtime::trace::domain::{
        BackendTrace, PassEndReason, StaticInputsSnapshot, TerminationReason,
    };
    use crate::sensors::perception::{PerceptionSnapshot, SensorSnapshot};
    use crate::sensors::static_inputs::StaticInputs;
    use crate::sensors::typed_food::TypedFoodLocalSnapshot;

    fn default_config() -> RuntimeConfig {
        RuntimeConfig::default()
    }

    fn empty_ss() -> SensorSnapshot {
        SensorSnapshot {
            world_reads: Default::default(),
            local: StaticInputs {
                food_here: 0.0,
                neighbor_food: [0.0; 8],
                neighbor_barrier: [0.0; 8],
                neighbor_occupied: [0.0; 8],
                energy_scale: 200.0,
                age_ticks: 0.0,
                own_colour: [0.0; 3],
                carried: [0.0; 4],
                previous_outcome: [0.0; 4],
            },
            typed_local_food: TypedFoodLocalSnapshot::zeroed(1),
            perception: PerceptionSnapshot::zeroed(1),
        }
    }

    fn wrap_targets(ids: Vec<NodeId>) -> Vec<RouteTarget> {
        ids.into_iter()
            .enumerate()
            .map(|(i, id)| RouteTarget {
                target_id: id,
                slot: i as u8,
                gate_bias: 0.0,
            })
            .collect()
    }

    /// A VM node voting 1.0 for `Eat`, so a tick commits one `Eat`.
    fn vm_emit_node(node_id: NodeId, targets: Vec<NodeId>) -> NodeGenome {
        NodeGenome::new(
            node_id,
            vec![],
            BackendDef::Vm(VmBackendDef {
                register_count: 1,
                constants: vec![1.0],
                program: vec![
                    VmInstruction::LoadConst {
                        dst: 0,
                        const_idx: 0,
                    },
                    VmInstruction::AddVote {
                        sink: VoteSink::Eat.index() as u8,
                        src: 0,
                    },
                    VmInstruction::Halt,
                ],
            }),
            wrap_targets(targets),
        )
    }

    /// Multi-hop mesh (Graph → VM → Eat) produces same action and correct hop trace.
    #[test]
    fn multi_hop_graph_vm_eat() {
        let id_graph = NodeId::new(0);
        let id_vm = NodeId::new(1);

        // CGP graph: Constant(0.0) → RouterGate(0) sink (routes to target 0)
        let graph_node = NodeGenome::new(
            id_graph,
            vec![],
            BackendDef::Graph(
                CgpGraphBackendDef::new_with_fixed_outputs()
                    .with_compute_nodes(vec![ComputeNode::new(
                        ComputeNodeKind::Constant(0.0),
                        vec![],
                    )])
                    .with_sink_inputs(
                        OutputSinkKind::RouterGate(0),
                        vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.0)],
                    ),
            ),
            wrap_targets(vec![id_vm]),
        );

        let vm_node = vm_emit_node(id_vm, vec![]);

        let genome = CreatureGenome::new(
            id_graph,
            vec![graph_node, vm_node],
            crate::creature::founder::default_founder_body(),
        );
        let ss = empty_ss();
        let config = default_config();

        // Run non-traced
        let mut energy_a = 100.0f32;
        let mut smem_a = [0.0f32; 16];
        let prev_a = [0.0f32; 16];
        let mut gr_a =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let output_a = execute_creature_mesh(
            &genome,
            &ss,
            &mut energy_a,
            &mut smem_a,
            &prev_a,
            &mut gr_a,
            &config,
            Direction::N,
        );

        // Run traced
        let mut energy_b = 100.0f32;
        let mut smem_b = [0.0f32; 16];
        let prev_b = [0.0f32; 16];
        let mut gr_b =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let (output_b, hops, passes) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy_b,
            &mut smem_b,
            &prev_b,
            &mut gr_b,
            &config,
            Direction::N,
        );

        assert_eq!(output_a.actions, output_b.actions);
        assert_eq!(
            output_b.actions,
            vec![WorldAction::eat(
                crate::config::OrdinaryFoodTypeId::default()
            )]
        );
        assert!(
            (energy_a - energy_b).abs() < 1e-6,
            "energy: {energy_a} vs {energy_b}"
        );
        assert!((output_a.cost_report.vm_cost - output_b.cost_report.vm_cost).abs() < 1e-6);
        assert!((output_a.cost_report.graph_cost - output_b.cost_report.graph_cost).abs() < 1e-6);

        // Two passes of two hops: Graph (hop 0) → VM (hop 1), then again.
        assert_eq!(hops.len(), 4);
        assert_eq!(passes.len(), 2);
        assert_eq!(hops[0].node_id, id_graph);
        assert!(matches!(hops[0].backend_trace, BackendTrace::Graph(_)));
        assert_eq!(hops[1].node_id, id_vm);
        assert!(matches!(hops[1].backend_trace, BackendTrace::Vm(_)));
        assert_eq!(hops[2].pass_index, 1);
        assert_eq!(output_b.termination_reason, TerminationReason::NoDecision);
    }

    /// Upstream slots correctly propagated between hops in trace.
    #[test]
    fn upstream_slots_propagated() {
        let id_graph = NodeId::new(0);
        let id_vm = NodeId::new(1);

        // CGP graph writes 9.0 to CustomOutput(5), RouterGate(0) unwired (default route)
        let graph_node = NodeGenome::new(
            id_graph,
            vec![],
            BackendDef::Graph(
                CgpGraphBackendDef::new_with_fixed_outputs()
                    .with_compute_nodes(vec![ComputeNode::new(
                        ComputeNodeKind::Constant(9.0),
                        vec![],
                    )])
                    .with_sink_inputs(
                        OutputSinkKind::CustomOutput(5),
                        vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.0)],
                    ),
            ),
            wrap_targets(vec![id_vm]),
        );

        // VM reads upstream slot 5
        let vm_node = NodeGenome::new(
            id_vm,
            vec![InputReference::UpstreamSlot(5)],
            BackendDef::Vm(VmBackendDef {
                register_count: 1,
                constants: vec![],
                program: vec![
                    VmInstruction::ReadInput {
                        dst: 0,
                        ref_idx: 0,
                        sub_idx: 0,
                    },
                    // 9.0 / 9.0: a vote of 1.0 commits once.
                    VmInstruction::Div { dst: 0, a: 0, b: 0 },
                    VmInstruction::AddVote {
                        sink: VoteSink::Eat.index() as u8,
                        src: 0,
                    },
                    VmInstruction::Halt,
                ],
            }),
            vec![],
        );

        let genome = CreatureGenome::new(
            id_graph,
            vec![graph_node, vm_node],
            crate::creature::founder::default_founder_body(),
        );
        let ss = empty_ss();
        let config = default_config();
        let mut energy = 1000.0f32;
        let mut smem = [0.0f32; 16];
        let prev_smem = [0.0f32; 16];
        let mut gr =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());

        let (output, hops, _) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy,
            &mut smem,
            &prev_smem,
            &mut gr,
            &config,
            Direction::N,
        );

        assert_eq!(
            output.actions,
            vec![WorldAction::eat(
                crate::config::OrdinaryFoodTypeId::default()
            )]
        );
        // Hop 1 (VM) should have upstream_slots[5] = 9.0
        assert!((hops[1].upstream_slots[5] - 9.0).abs() < 1e-5);
    }

    #[test]
    fn graph_effect_trace_captures_value_vote_and_parameter_sinks() {
        let id0 = NodeId::new(0);
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![],
                BackendDef::Graph(
                    CgpGraphBackendDef::new_with_fixed_outputs()
                        .with_compute_nodes(vec![ComputeNode::new(
                            ComputeNodeKind::Constant(1.0),
                            vec![],
                        )])
                        .with_sink_inputs(
                            OutputSinkKind::CustomOutput(0),
                            vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.0)],
                        )
                        .with_sink_inputs(
                            OutputSinkKind::ActionVote(VoteSink::Eat),
                            vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.0)],
                        )
                        .with_sink_inputs(
                            OutputSinkKind::ActionParam(ActionParamField::EatFoodType),
                            vec![GraphEdge::new(GraphSource::ComputeNode(0), f32::INFINITY)],
                        )
                        .with_sink_inputs(
                            OutputSinkKind::ActionVote(VoteSink::Terminate),
                            vec![GraphEdge::new(GraphSource::ComputeNode(0), f32::NAN)],
                        ),
                ),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );

        let ss = empty_ss();
        let mut energy = 100.0f32;
        let mut smem = [0.0f32; 16];
        let prev_smem = [0.0f32; 16];
        let mut gr =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let config = default_config();

        let (output, hops, passes) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy,
            &mut smem,
            &prev_smem,
            &mut gr,
            &config,
            Direction::N,
        );

        // The infinite food-type parameter sanitizes to 1e9 and decodes to
        // the largest type index.
        assert_eq!(
            output.actions,
            vec![WorldAction::eat(crate::config::OrdinaryFoodTypeId::new(
                u16::MAX
            ))]
        );
        assert_eq!(hops.len(), 2);
        assert_eq!(passes[0].committed, output.actions.first().copied());

        let BackendTrace::Graph(graph) = &hops[0].backend_trace else {
            panic!("expected graph backend trace");
        };
        assert_eq!(
            graph.output_sinks.len(),
            crate::genome::cgp::FIXED_SINK_COUNT
        );
        let sink = |kind: OutputSinkKind| &graph.output_sinks[kind.catalog_index()];
        assert!(sink(OutputSinkKind::CustomOutput(0)).wired);
        assert!((sink(OutputSinkKind::CustomOutput(0)).applied_value - 1.0).abs() < 1e-6);
        assert!(!sink(OutputSinkKind::RouterGate(0)).wired);
        assert!(sink(OutputSinkKind::ActionVote(VoteSink::Eat)).wired);
        assert_eq!(
            sink(OutputSinkKind::ActionParam(ActionParamField::EatFoodType)).applied_value,
            1_000_000_000.0
        );
        assert_eq!(
            sink(OutputSinkKind::ActionVote(VoteSink::Terminate)).weighted_sum,
            0.0
        );
        assert_eq!(hops[0].vote_contribution[VoteSink::Eat.index()], 1.0);
        assert_eq!(passes[0].votes[VoteSink::Terminate.index()], 0.0);
    }

    /// Energy exhaustion captured with correct termination reason.
    #[test]
    fn energy_exhaustion_termination() {
        let id0 = NodeId::new(0);
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program: vec![VmInstruction::Noop, VmInstruction::Halt],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        let ss = empty_ss();
        // Boost opcode cost multiplier so Noop actually exhausts energy
        let mut config = default_config();
        config.vm.opcode_cost_multiplier = 1.0;
        let mut energy = 0.01f32;
        let mut smem = [0.0f32; 16];
        let prev_smem = [0.0f32; 16];
        let mut gr =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());

        let (output, hops, _) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy,
            &mut smem,
            &prev_smem,
            &mut gr,
            &config,
            Direction::N,
        );

        assert_eq!(output.actions, vec![WorldAction::NoOp]);
        assert_eq!(
            output.termination_reason,
            TerminationReason::EnergyExhausted
        );
        assert_eq!(hops.len(), 1);
    }

    #[test]
    fn graph_energy_exhaustion_traces_cgp_route_kind() {
        let id0 = NodeId::new(0);
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![],
                BackendDef::Graph(
                    CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(vec![
                        ComputeNode::new(ComputeNodeKind::Constant(1.0), vec![]),
                    ]),
                ),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );

        let ss = empty_ss();
        let mut config = default_config();
        config.graph_node_base_cost = 1.0;
        let mut energy = 0.1f32;
        let mut smem = [0.0f32; 16];
        let prev_smem = [0.0f32; 16];
        let mut gr =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());

        let (output, hops, _) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy,
            &mut smem,
            &prev_smem,
            &mut gr,
            &config,
            Direction::N,
        );

        assert_eq!(output.actions, vec![WorldAction::NoOp]);
        assert_eq!(
            output.termination_reason,
            TerminationReason::EnergyExhausted
        );
        assert_eq!(hops.len(), 1);
        // No targets on this node, so route is None.
        assert!(hops[0].route.is_none());
    }

    /// Learning is free (T25.F02): a plastic visit that affords its pass
    /// commits its vote however little energy remains.
    #[test]
    fn graph_plasticity_charges_nothing_so_effects_commit() {
        let id0 = NodeId::new(0);
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![],
                BackendDef::Graph(
                    CgpGraphBackendDef::new_with_fixed_outputs()
                        .with_compute_nodes(vec![crate::genome::cgp::test_support::plastic_node(
                            ComputeNodeKind::Constant(1.0),
                            vec![GraphEdge::new(
                                GraphSource::SharedMemory {
                                    slot: 0,
                                    previous: false,
                                },
                                1.0,
                            )],
                            Some(Learning {
                                rule: HebbianRule::Classic,
                                learning_rate: 0.5,
                                weight_clamp: 1.0,
                                lamarckian: false,
                                modulation: None,
                                retention: 1.0,
                            }),
                        )])
                        .with_sink_inputs(
                            OutputSinkKind::ActionVote(VoteSink::Eat),
                            vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.0)],
                        ),
                ),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );

        let ss = empty_ss();
        let mut config = default_config();
        config.graph_node_base_cost = 0.1;
        let mut energy = 1.0f32;
        let mut smem = [0.0f32; 16];
        let prev_smem = [0.0f32; 16];
        let mut gr =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());

        let (output, hops, passes) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy,
            &mut smem,
            &prev_smem,
            &mut gr,
            &config,
            Direction::N,
        );

        assert_ne!(
            output.termination_reason,
            TerminationReason::EnergyExhausted
        );
        assert!(energy > 0.0, "learning charged nothing: {energy}");
        assert_eq!(passes[0].votes[VoteSink::Eat.index()], 1.0);
        assert_eq!(
            output.actions[0],
            WorldAction::eat(crate::contracts::OrdinaryFoodTypeId::default())
        );
        // No targets on this node, so route is None.
        assert!(hops.iter().all(|hop| hop.route.is_none()));
    }

    /// Traced and non-traced paths produce identical MeshOutput when priority bid is used.
    #[test]
    fn traced_and_untraced_priority_bid_equivalence() {
        use crate::runtime::mesh::execute_creature_mesh;

        let id0 = NodeId::new(0);
        // Genome that loads 3.0, sets priority bid, then emits Eat.
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![3.0],
                    program: vec![
                        VmInstruction::LoadConst {
                            dst: 0,
                            const_idx: 0,
                        },
                        VmInstruction::SetPriorityBid { src: 0 },
                        VmInstruction::Div { dst: 0, a: 0, b: 0 },
                        VmInstruction::AddVote {
                            sink: VoteSink::Eat.index() as u8,
                            src: 0,
                        },
                        VmInstruction::Halt,
                    ],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );

        let ss = empty_ss();
        let config = default_config();

        // Run non-traced path.
        let mut energy_a = 100.0f32;
        let mut smem_a = [0.0f32; 16];
        let prev_a = [0.0f32; 16];
        let mut gr_a =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let output_a = execute_creature_mesh(
            &genome,
            &ss,
            &mut energy_a,
            &mut smem_a,
            &prev_a,
            &mut gr_a,
            &config,
            Direction::N,
        );

        // Run traced path.
        let mut energy_b = 100.0f32;
        let mut smem_b = [0.0f32; 16];
        let prev_b = [0.0f32; 16];
        let mut gr_b =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let (output_b, _, _) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy_b,
            &mut smem_b,
            &prev_b,
            &mut gr_b,
            &config,
            Direction::N,
        );

        // Assert full MeshOutput equivalence.
        assert_eq!(output_a.actions, output_b.actions, "actions must match");
        assert!(
            (output_a.cost_report.vm_cost - output_b.cost_report.vm_cost).abs() < 1e-6,
            "VM cost must match: {} vs {}",
            output_a.cost_report.vm_cost,
            output_b.cost_report.vm_cost
        );
        assert_eq!(
            output_a.priority_bid, output_b.priority_bid,
            "priority_bid must match: {} vs {}",
            output_a.priority_bid, output_b.priority_bid
        );
        assert_eq!(output_a.priority_bid, 3.0, "bid should be 3.0");
        assert!(
            (energy_a - energy_b).abs() < 1e-6,
            "final energy must match: {} vs {}",
            energy_a,
            energy_b
        );
    }

    #[test]
    fn traced_and_untraced_meshes_receive_live_energy() {
        let id0 = NodeId::new(0);
        let genome = CreatureGenome::new(
            id0,
            vec![NodeGenome::new(
                id0,
                vec![InputReference::DynamicIntrospection(
                    DynamicIntrospectionKey::EnergyCurrent,
                )],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program: vec![
                        VmInstruction::ReadInput {
                            dst: 0,
                            ref_idx: 0,
                            sub_idx: 0,
                        },
                        VmInstruction::StoreSlotImm {
                            slot_idx: 0,
                            src: 0,
                        },
                        VmInstruction::Halt,
                    ],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        let ss = empty_ss();
        let config = default_config();
        let mut energy_a = 100.0;
        let mut memory_a = [0.0; 16];
        let mut runtime_a =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let output_a = execute_creature_mesh(
            &genome,
            &ss,
            &mut energy_a,
            &mut memory_a,
            &[0.0; 16],
            &mut runtime_a,
            &config,
            Direction::N,
        );
        let mut energy_b = 100.0;
        let mut memory_b = [0.0; 16];
        let mut runtime_b =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let (output_b, _, _) = execute_creature_mesh_traced(
            &genome,
            &ss,
            &mut energy_b,
            &mut memory_b,
            &[0.0; 16],
            &mut runtime_b,
            &config,
            Direction::N,
        );

        assert_eq!(output_a.actions, output_b.actions);
        // The live read is the energy as a fraction of max_energy (200).
        assert!((memory_a[0] - 0.5).abs() < 0.01);
        assert_eq!(memory_a, memory_b);
    }

    fn assert_mesh_equivalent_for_termination(
        label: &str,
        genome: &CreatureGenome,
        config: &RuntimeConfig,
        starting_energy: f32,
        expected_reason: impl FnOnce(&TerminationReason) -> bool,
    ) {
        let sensors = empty_ss();
        let previous_memory = [0.0; 16];

        let mut energy_a = starting_energy;
        let mut memory_a = [0.0; 16];
        let mut runtime_a =
            GraphRuntimeState::for_genome(genome, &crate::genome::learning::Seeds::default());
        let output_a = execute_creature_mesh(
            genome,
            &sensors,
            &mut energy_a,
            &mut memory_a,
            &previous_memory,
            &mut runtime_a,
            config,
            Direction::N,
        );

        let mut energy_b = starting_energy;
        let mut memory_b = [0.0; 16];
        let mut runtime_b =
            GraphRuntimeState::for_genome(genome, &crate::genome::learning::Seeds::default());
        let (output_b, _, _) = execute_creature_mesh_traced(
            genome,
            &sensors,
            &mut energy_b,
            &mut memory_b,
            &previous_memory,
            &mut runtime_b,
            config,
            Direction::N,
        );

        let reason = output_b.termination_reason;
        assert_eq!(output_a.termination_reason, reason, "{label}: reason");
        assert!(expected_reason(&reason), "{label}: unexpected {reason:?}");
        assert_eq!(output_a.actions, output_b.actions, "{label}: actions");
        assert_eq!(output_a.priority_bid, output_b.priority_bid, "{label}: bid");
        assert!(
            (output_a.cost_report.vm_cost - output_b.cost_report.vm_cost).abs() < 1e-6,
            "{label}: VM cost"
        );
        assert!(
            (output_a.cost_report.graph_cost - output_b.cost_report.graph_cost).abs() < 1e-6,
            "{label}: graph cost"
        );
        assert!((energy_a - energy_b).abs() < 1e-6, "{label}: energy");
        assert_eq!(memory_a, memory_b, "{label}: shared memory");
    }

    #[test]
    fn traced_and_untraced_paths_match_for_every_mesh_termination() {
        let id = NodeId::new(0);
        let missing = NodeId::new(99);
        let halt_node = |targets| {
            NodeGenome::new(
                id,
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program: vec![VmInstruction::Halt],
                }),
                targets,
            )
        };

        let config = default_config();
        assert_mesh_equivalent_for_termination(
            "missing entry",
            &CreatureGenome::new(
                missing,
                vec![],
                crate::creature::founder::default_founder_body(),
            ),
            &config,
            100.0,
            |reason| matches!(reason, TerminationReason::NoDecision),
        );
        assert_mesh_equivalent_for_termination(
            "no targets",
            &CreatureGenome::new(
                id,
                vec![halt_node(vec![])],
                crate::creature::founder::default_founder_body(),
            ),
            &config,
            100.0,
            |reason| matches!(reason, TerminationReason::NoDecision),
        );
        assert_mesh_equivalent_for_termination(
            "missing routed node",
            &CreatureGenome::new(
                id,
                vec![halt_node(wrap_targets(vec![missing]))],
                crate::creature::founder::default_founder_body(),
            ),
            &config,
            100.0,
            |reason| matches!(reason, TerminationReason::NoDecision),
        );

        let mut max_hops_config = default_config();
        max_hops_config.max_mesh_hops = 1;
        assert_mesh_equivalent_for_termination(
            "maximum hops",
            &CreatureGenome::new(
                id,
                vec![
                    halt_node(wrap_targets(vec![missing])),
                    vm_emit_node(missing, vec![]),
                ],
                crate::creature::founder::default_founder_body(),
            ),
            &max_hops_config,
            100.0,
            |reason| matches!(reason, TerminationReason::NoDecision),
        );

        assert_mesh_equivalent_for_termination(
            "action committed",
            &CreatureGenome::new(
                id,
                vec![vm_emit_node(id, vec![])],
                crate::creature::founder::default_founder_body(),
            ),
            &config,
            100.0,
            |reason| matches!(reason, TerminationReason::NoDecision),
        );
        let mut cap_config = default_config();
        cap_config.max_actions_per_turn = 1;
        assert_mesh_equivalent_for_termination(
            "action cap",
            &CreatureGenome::new(
                id,
                vec![vm_emit_node(id, vec![])],
                crate::creature::founder::default_founder_body(),
            ),
            &cap_config,
            100.0,
            |reason| matches!(reason, TerminationReason::ActionCapReached),
        );
        let mut exhaustion_config = default_config();
        exhaustion_config.vm.opcode_cost_multiplier = 1.0;
        assert_mesh_equivalent_for_termination(
            "energy exhausted",
            &CreatureGenome::new(
                id,
                vec![NodeGenome::new(
                    id,
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 1,
                        constants: vec![],
                        program: vec![VmInstruction::Noop],
                    }),
                    vec![],
                )],
                crate::creature::founder::default_founder_body(),
            ),
            &exhaustion_config,
            0.01,
            |reason| matches!(reason, TerminationReason::EnergyExhausted),
        );
    }

    fn run_traced(
        genome: &CreatureGenome,
        sensors: &SensorSnapshot,
        config: &RuntimeConfig,
        mut energy: f32,
    ) -> (MeshOutput, Vec<MeshHopTrace>, Vec<MeshPassTrace>) {
        execute_creature_mesh_traced(
            genome,
            sensors,
            &mut energy,
            &mut [0.0; 16],
            &[0.0; 16],
            &mut GraphRuntimeState::for_genome(genome, &crate::genome::learning::Seeds::default()),
            config,
            Direction::N,
        )
    }

    /// Node 0 reads the five decision-state inputs into registers 0..=6 and
    /// routes to node 1, which votes `Eat` and `Decide` and routes back. Pass
    /// 0 commits `Eat`; pass 1 reads that pass's votes, the bar of 1, the
    /// live votes of node 1, and runs to the cap of 4 routed hops.
    fn decision_reader_genome() -> CreatureGenome {
        let read = |dst: u8, ref_idx: u16, sub_idx: u16| VmInstruction::ReadInput {
            dst,
            ref_idx,
            sub_idx,
        };
        let decide = VoteSink::Decide.index() as u16;
        let reader = NodeGenome::new(
            NodeId::new(0),
            vec![
                InputReference::ActionVotes,
                InputReference::PreviousPassVotes,
                InputReference::CommitCounts,
                InputReference::DynamicIntrospection(DynamicIntrospectionKey::HopsThisTick),
                InputReference::PreviousOutcome,
            ],
            BackendDef::Vm(VmBackendDef {
                register_count: 7,
                constants: vec![],
                program: vec![
                    read(0, 0, 0),
                    read(1, 0, decide),
                    read(2, 1, 0),
                    read(3, 1, decide),
                    read(4, 2, 0),
                    read(5, 3, 0),
                    read(6, 4, 2),
                    VmInstruction::Halt,
                ],
            }),
            wrap_targets(vec![NodeId::new(1)]),
        );
        let mut voter = vm_emit_node(NodeId::new(1), vec![NodeId::new(0)]);
        if let BackendDef::Vm(vm) = voter.backend_edit().1 {
            vm.program.insert(
                2,
                VmInstruction::AddVote {
                    sink: VoteSink::Decide.index() as u8,
                    src: 0,
                },
            );
        }
        CreatureGenome::new(
            NodeId::new(0),
            vec![reader, voter],
            crate::creature::founder::default_founder_body(),
        )
    }

    #[test]
    fn traced_decision_inputs_are_the_values_the_node_reads() {
        let genome = decision_reader_genome();
        let mut sensors = empty_ss();
        sensors.local.previous_outcome = [0.25, 0.5, 0.75, 1.0];
        let config = RuntimeConfig {
            max_mesh_hops: 4,
            ..default_config()
        };
        let (_, hops, passes) = run_traced(&genome, &sensors, &config, 100.0);
        assert_eq!(passes.len(), 2);
        let eat = VoteSink::Eat.index();
        let decide = VoteSink::Decide.index();
        let reader_hops: Vec<_> = hops
            .iter()
            .filter(|h| h.node_id == NodeId::new(0))
            .collect();
        assert!(reader_hops.len() >= 3);
        for hop in &reader_hops {
            let BackendTrace::Vm(vm) = &hop.backend_trace else {
                panic!("reader is a VM node");
            };
            let inputs = &hop.decision_inputs;
            assert_eq!(
                vm.final_registers,
                vec![
                    inputs.action_votes[eat],
                    inputs.action_votes[decide],
                    inputs.previous_pass_votes[eat],
                    inputs.previous_pass_votes[decide],
                    inputs.commit_counts[VoteKind::Eat.index()],
                    inputs.hops_this_tick,
                    StaticInputsSnapshot::from(&sensors.local).previous_outcome[2],
                ],
                "hop {}",
                hop.hop_index
            );
            assert_eq!(inputs.hops_this_tick, (hop.hop_index + 1) as f32);
        }
        // The values are live decision state, not zeros: pass 1 reads pass
        // 0's votes and bar, and later reads see node 1's committed vote.
        let pass_one = &reader_hops[1].decision_inputs;
        assert_eq!(pass_one.previous_pass_votes[eat], 1.0);
        assert_eq!(pass_one.commit_counts[VoteKind::Eat.index()], 1.0);
        assert_eq!(reader_hops[2].decision_inputs.action_votes[eat], 1.0);
    }

    /// A hop records a route exactly when the loop applies one (T19.F04 P3):
    /// never on the dispatch that decides its pass or ends exhausted, always
    /// on one routing to a missing node or taken just before the pass cap.
    #[test]
    fn traced_hops_record_only_applied_routes() {
        let config = RuntimeConfig {
            max_mesh_hops: 4,
            ..default_config()
        };
        let (_, hops, passes) = run_traced(&decision_reader_genome(), &empty_ss(), &config, 100.0);
        assert_eq!(passes[0].end_reason, PassEndReason::Decided);
        let deciding = hops
            .iter()
            .find(|h| h.pass_index == 0 && h.node_id == NodeId::new(1));
        assert!(deciding.expect("pass 0 reaches node 1").route.is_none());
        assert!(hops
            .iter()
            .filter(|h| h.pass_index == 1)
            .all(|h| h.route.is_some()));

        let id = NodeId::new(0);
        let missing = NodeId::new(99);
        let node = |program: Vec<VmInstruction>, target: NodeId| {
            NodeGenome::new(
                id,
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program,
                }),
                wrap_targets(vec![target]),
            )
        };
        let genome = |node| {
            CreatureGenome::new(
                id,
                vec![node],
                crate::creature::founder::default_founder_body(),
            )
        };

        let mut exhausting = default_config();
        exhausting.vm.opcode_cost_multiplier = 1.0;
        let (_, hops, _) = run_traced(
            &genome(node(vec![VmInstruction::Noop], id)),
            &empty_ss(),
            &exhausting,
            0.01,
        );
        assert!(hops[0].route.is_none(), "exhausted hop");

        let (_, hops, passes) = run_traced(
            &genome(node(vec![VmInstruction::Halt], missing)),
            &empty_ss(),
            &default_config(),
            100.0,
        );
        assert_eq!(passes[0].end_reason, PassEndReason::MissingNode);
        let route = hops[0].route.as_ref().expect("missing-node route kept");
        assert_eq!(route.selected_target_id, missing);

        let capped = RuntimeConfig {
            max_mesh_hops: 1,
            ..default_config()
        };
        let (_, hops, passes) = run_traced(
            &genome(node(vec![VmInstruction::Halt], id)),
            &empty_ss(),
            &capped,
            100.0,
        );
        assert_eq!(passes[0].end_reason, PassEndReason::PassCapReached);
        assert_eq!(hops.len(), 1);
        assert!(hops[0].route.is_some(), "route before the cap kept");
    }

    /// One VM node looping on itself that votes `Eat` and `Move` N by one
    /// unit each: several passes of `max_mesh_hops` hops.
    #[cfg(feature = "telemetry-seams")]
    fn looping_two_vote_genome() -> CreatureGenome {
        let id = NodeId::new(0);
        CreatureGenome::new(
            id,
            vec![NodeGenome::new(
                id,
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![1.0],
                    program: vec![
                        VmInstruction::LoadConst {
                            dst: 0,
                            const_idx: 0,
                        },
                        VmInstruction::AddVote { sink: 0, src: 0 },
                        VmInstruction::AddVote { sink: 1, src: 0 },
                        VmInstruction::Halt,
                    ],
                }),
                wrap_targets(vec![id]),
            )],
            crate::creature::founder::default_founder_body(),
        )
    }

    #[cfg(feature = "telemetry-seams")]
    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

        /// Whatever the limit, what the recording mode holds beyond the
        /// reserved hop preallocation (its buffers at capacity and each
        /// hop's own buffers) stays within the limit's bytes, the records
        /// within its events, and the output is the unbudgeted one.
        #[test]
        fn budgeted_records_hold_no_more_than_their_limit(
            bytes in 0u64..16 * 1024,
            events in 0u32..16,
        ) {
            use std::mem::size_of;
            let config = RuntimeConfig {
                max_mesh_hops: 2,
                ..default_config()
            };
            let genome = looping_two_vote_genome();
            let (reference, all_hops, all_passes) =
                run_traced(&genome, &empty_ss(), &config, 100.0);
            proptest::prop_assert!(all_passes.len() > 1 && all_hops.len() > 2);

            let mut energy = 100.0;
            let recorded = execute_creature_mesh_budgeted(
                &genome,
                &empty_ss(),
                &mut energy,
                &mut [0.0; 16],
                &[0.0; 16],
                &mut GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default()),
                &config,
                Direction::N,
                Some(RecordLimit { events, bytes }),
            );
            let hop = size_of::<MeshHopTrace>();
            let preallocated = config.max_mesh_hops as usize * hop;
            let held = (recorded.hops.capacity() * hop).saturating_sub(preallocated)
                + recorded.passes.capacity() * size_of::<MeshPassTrace>();
            let held = held as u64
                + recorded.hops.iter().map(MeshHopTrace::heap_bytes).sum::<u64>();
            proptest::prop_assert!(held <= bytes, "held {} of {}", held, bytes);
            proptest::prop_assert!(
                recorded.hops.len() + recorded.passes.len() <= events as usize
            );
            proptest::prop_assert_eq!(recorded.output.actions, reference.actions);
        }
    }
}
