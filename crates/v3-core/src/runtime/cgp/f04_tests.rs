//! T13.F04 — direct graph effect activation.
//!
//! A Graph module whose sink, router gate, memory sink, vote sink or parameter
//! sink carries an edge from an input leaf or shared memory applies that effect
//! even with no compute node, under the nonzero-compute ordering, charge and
//! exhaustion rules. A zero-compute graph with no wired surface stays inert.

use crate::config::{OrdinaryFoodTypeId, RuntimeConfig};
use crate::contracts::votes::DirectedVoteKind;
use crate::contracts::votes::{ActionParamField, VoteSink, ACTION_PARAM_FIELD_COUNT};
use crate::contracts::OUTPUT_SLOT_COUNT;
use crate::contracts::{
    Direction, InputReference, NodeId, RouteTarget, StaticIntrospectionKey, WorldAction,
};
use crate::genome::cgp::{
    CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource, OutputSinkKind,
};
use crate::genome::{BackendDef, CreatureGenome, NodeGenome};
use crate::runtime::cgp::execute::execute_graph_node;
use crate::runtime::cgp::traced::execute_graph_node_traced;
use crate::runtime::dispatch::DispatchCtx;
use crate::runtime::mesh::execute_creature_mesh;
use crate::runtime::state::GraphRuntimeState;
use crate::runtime::trace::domain::TerminationReason;
use crate::runtime::types::{MeshOutput, MeshSideOutputs, NodeResult, WriteSurfaces};
use crate::sensors::perception::{PerceptionSnapshot, SensorSnapshot};
use crate::sensors::static_inputs::StaticInputs;
use crate::sensors::typed_food::TypedFoodLocalSnapshot;
use proptest::prelude::*;

/// The single input leaf every fixture reads resolves to this constant.
const LEAF_VALUE: f32 = 3.0;
const BASE_COST: f32 = 0.25;

fn sensors() -> SensorSnapshot {
    SensorSnapshot {
        world_reads: Default::default(),
        local: StaticInputs {
            food_here: 0.0,
            neighbor_food: [0.0; 8],
            neighbor_barrier: [0.0; 8],
            neighbor_occupied: [0.0; 8],
            energy_scale: 200.0,
            age_ticks: LEAF_VALUE,
            own_colour: [0.0; 3],
            carried: [0.0; 4],
            previous_outcome: [0.0; 4],
        },
        typed_local_food: TypedFoodLocalSnapshot::zeroed(1),
        perception: PerceptionSnapshot::zeroed(1),
    }
}

fn input_refs() -> Vec<InputReference> {
    vec![InputReference::StaticIntrospection(
        StaticIntrospectionKey::AgeTicks,
    )]
}

fn config() -> RuntimeConfig {
    RuntimeConfig {
        graph_node_base_cost: BASE_COST,
        ..RuntimeConfig::default()
    }
}

/// A T11.F18 blank Graph detour: the full fixed output catalog, all unwired.
fn blank() -> CgpGraphBackendDef {
    CgpGraphBackendDef::new_with_fixed_outputs()
}

fn leaf(weight: f32) -> GraphEdge {
    GraphEdge::new(
        GraphSource::InputLeaf {
            ref_idx: 0,
            sub_idx: 0,
        },
        weight,
    )
}

fn memory(slot: u8, weight: f32) -> GraphEdge {
    GraphEdge::new(
        GraphSource::SharedMemory {
            slot,
            previous: false,
        },
        weight,
    )
}

fn wire(def: &mut CgpGraphBackendDef, kind: OutputSinkKind, edge: GraphEdge) {
    let sink = def.sink_surface(kind);
    def.push_edge(sink, edge);
}

struct Visit {
    result: NodeResult,
    memory: [f32; 16],
    energy: f32,
    side: MeshSideOutputs,
}

fn visit_with(
    def: &CgpGraphBackendDef,
    memory_in: [f32; 16],
    energy_in: f32,
    upstream: [f32; OUTPUT_SLOT_COUNT],
) -> Visit {
    let mut memory = memory_in;
    let mut energy = energy_in;
    let mut side = MeshSideOutputs::new(4);
    let mut state = crate::genome::cgp::test_support::runtime_for(def);
    state.begin_tick(0);
    let result = execute_graph_node(
        def,
        &input_refs(),
        0,
        &mut state,
        DispatchCtx {
            sensors: &sensors(),
            config: &config(),
            upstream_slots: &upstream,
            prev_shared_memory: &[0.0; 16],
            energy_consumed: 0.0,
            energy: &mut energy,
            shared_memory: &mut memory,
            side_outputs: &mut side,
        },
    );
    Visit {
        result,
        memory,
        energy,
        side,
    }
}

/// One traced visit from zeroed memory and bus: its result, trace and memory.
fn traced_visit(
    def: &CgpGraphBackendDef,
    energy_in: f32,
) -> (
    NodeResult,
    crate::runtime::trace::domain::GraphTrace,
    [f32; 16],
) {
    let mut memory = [0.0; 16];
    let mut energy = energy_in;
    let mut side = MeshSideOutputs::new(4);
    let mut state = crate::genome::cgp::test_support::runtime_for(def);
    state.begin_tick(0);
    let (result, trace) = execute_graph_node_traced(
        def,
        &input_refs(),
        0,
        &mut state,
        DispatchCtx {
            sensors: &sensors(),
            config: &config(),
            upstream_slots: &[0.0; OUTPUT_SLOT_COUNT],
            prev_shared_memory: &[0.0; 16],
            energy_consumed: 0.0,
            energy: &mut energy,
            shared_memory: &mut memory,
            side_outputs: &mut side,
        },
    );
    (result, trace, memory)
}

fn graph_node(id: u32, def: CgpGraphBackendDef, targets: &[(u32, u8)]) -> NodeGenome {
    NodeGenome::new(
        NodeId::new(id),
        input_refs(),
        BackendDef::Graph(def),
        targets
            .iter()
            .map(|(target, slot)| RouteTarget {
                target_id: NodeId::new(*target),
                slot: *slot,
                gate_bias: 0.0,
            })
            .collect(),
    )
}

fn run_mesh(
    nodes: Vec<NodeGenome>,
    memory: &mut [f32; 16],
    energy: &mut f32,
    config: &RuntimeConfig,
) -> MeshOutput {
    let genome = CreatureGenome::new(
        nodes[0].node_id,
        nodes,
        crate::creature::founder::default_founder_body(),
    );
    let mut state =
        GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
    state.begin_tick(0);
    execute_creature_mesh(
        &genome,
        &sensors(),
        energy,
        memory,
        &[0.0; 16],
        &mut state,
        config,
        crate::contracts::Direction::N,
    )
}

// ── Direct effect fixtures ──────────────────────────────────────────────────

#[test]
fn input_leaf_writes_custom_output_slot_and_pays_one_node_equivalent() {
    let mut def = blank();
    wire(&mut def, OutputSinkKind::CustomOutput(2), leaf(2.0));
    let mut upstream = [0.0; OUTPUT_SLOT_COUNT];
    upstream[5] = 7.0;

    let visited = visit_with(&def, [0.0; 16], 100.0, upstream);

    assert_eq!(visited.result.output_slots[2], 2.0 * LEAF_VALUE);
    assert_eq!(visited.result.output_slots[5], 7.0);
    assert_eq!(visited.energy, 100.0 - BASE_COST);
    assert_eq!(
        visited.side.energy_observation.graph_compute,
        f64::from(BASE_COST)
    );
    assert_eq!(visited.side.work_counters.graph_relax_iters, 1);
}

#[test]
fn input_leaf_writes_and_clears_shared_memory_slots() {
    let mut def = blank();
    wire(&mut def, OutputSinkKind::WriteSlot(4), leaf(1.0));
    wire(&mut def, OutputSinkKind::ClearSlot(5), leaf(1.0));
    let mut memory_in = [0.0; 16];
    memory_in[5] = 9.0;

    let visited = visit_with(&def, memory_in, 100.0, [0.0; OUTPUT_SLOT_COUNT]);

    assert_eq!(visited.memory[4], LEAF_VALUE);
    assert_eq!(visited.memory[5], 0.0);
    assert_eq!(visited.side.work_counters.shared_memory_writes_changed, 2);
}

/// T27.F02: a wired `WriteSignal(c)` sink in a visit that reaches its
/// effects writes its sanitized weighted sum to channel `c`; an unwired
/// signal sink writes nothing.
#[test]
fn a_wired_signal_sink_writes_its_channel_and_an_unwired_one_nothing() {
    let mut def = blank();
    wire(&mut def, OutputSinkKind::WriteSignal(3), leaf(-0.5));

    let visited = visit_with(&def, [0.0; 16], 100.0, [0.0; OUTPUT_SLOT_COUNT]);

    let mut expected = [None; crate::contracts::SIGNAL_CHANNEL_COUNT];
    expected[3] = Some(-0.5 * LEAF_VALUE);
    assert_eq!(visited.side.surfaces.signals, expected);
    assert_eq!(visited.energy, 100.0 - BASE_COST);
}

#[test]
fn shared_memory_router_gate_steers_a_two_target_route() {
    for (gate_input, taken_slot, skipped_slot) in
        [(1.0, 11usize, 10usize), (-1.0, 10usize, 11usize)]
    {
        let mut router = blank();
        wire(&mut router, OutputSinkKind::RouterGate(1), memory(0, 1.0));
        let mut first = blank();
        wire(&mut first, OutputSinkKind::WriteSlot(10), leaf(1.0));
        let mut second = blank();
        wire(&mut second, OutputSinkKind::WriteSlot(11), leaf(1.0));

        let mut memory_in = [0.0; 16];
        memory_in[0] = gate_input;
        let mut energy = 100.0;
        let _ = run_mesh(
            vec![
                graph_node(0, router, &[(1, 0), (2, 1)]),
                graph_node(1, first, &[]),
                graph_node(2, second, &[]),
            ],
            &mut memory_in,
            &mut energy,
            &config(),
        );

        assert_eq!(memory_in[taken_slot], LEAF_VALUE);
        assert_eq!(memory_in[skipped_slot], 0.0);
    }
}

#[test]
fn memory_vote_and_leaf_parameter_commit_an_eat_of_the_leaf_type() {
    let mut def = blank();
    wire(
        &mut def,
        OutputSinkKind::ActionVote(VoteSink::Eat),
        memory(0, 1.0),
    );
    wire(
        &mut def,
        OutputSinkKind::ActionParam(ActionParamField::EatFoodType),
        leaf(1.0),
    );
    let mut memory_in = [0.0; 16];
    memory_in[0] = 1.0;
    let mut energy = 100.0;

    let output = run_mesh(
        vec![graph_node(0, def, &[])],
        &mut memory_in,
        &mut energy,
        &config(),
    );

    assert_eq!(
        output.actions,
        vec![WorldAction::eat(OrdinaryFoodTypeId::new(LEAF_VALUE as u16))]
    );
    // Two passes, one visit each.
    assert_eq!(energy, 100.0 - 2.0 * BASE_COST);
}

/// A vote edge alone and a parameter edge alone each enter the visit and pay
/// its one node-equivalent charge.
#[test]
fn a_vote_or_parameter_edge_alone_enters_a_visit() {
    for (label, kind) in [
        (
            "vote edge only",
            OutputSinkKind::ActionVote(VoteSink::Directed(DirectedVoteKind::Move, 3)),
        ),
        (
            "parameter edge only",
            OutputSinkKind::ActionParam(ActionParamField::ReproduceTransferFraction),
        ),
    ] {
        let mut def = blank();
        wire(&mut def, kind, leaf(1.0));
        assert!(def.enters_visit(), "{label}");

        let visited = visit_with(&def, [0.0; 16], 100.0, [0.0; OUTPUT_SLOT_COUNT]);

        assert_eq!(visited.side.work_counters.graph_relax_iters, 1, "{label}");
        assert_eq!(visited.energy, 100.0 - BASE_COST, "{label}");
        assert_eq!(
            visited.side.energy_observation.graph_compute,
            f64::from(BASE_COST),
            "{label}"
        );
    }
}

#[test]
fn wired_blank_detour_forwards_its_bus_and_executes_its_successor() {
    let mut detour = blank();
    wire(&mut detour, OutputSinkKind::CustomOutput(0), leaf(1.0));
    let mut successor = blank();
    // 0.75 of the leaf: one commit.
    wire(
        &mut successor,
        OutputSinkKind::ActionVote(VoteSink::Directed(DirectedVoteKind::Move, 3)),
        leaf(0.25),
    );

    let mut memory_in = [0.0; 16];
    let mut energy = 100.0;
    let output = run_mesh(
        vec![
            graph_node(0, detour, &[(1, 0)]),
            graph_node(1, successor, &[]),
        ],
        &mut memory_in,
        &mut energy,
        &config(),
    );

    assert_eq!(output.actions, vec![WorldAction::Move(Direction::ALL[3])]);
    assert_eq!(output.termination_reason, TerminationReason::NoDecision);
    assert_eq!(output.work_counters.mesh_hops, 4);
    assert_eq!(output.work_counters.graph_relax_iters, 4);
    assert_eq!(energy, 100.0 - 4.0 * BASE_COST);
}

#[test]
fn unwired_blank_visit_is_free_and_passes_its_bus_through() {
    let mut upstream = [0.0; OUTPUT_SLOT_COUNT];
    upstream[3] = 4.0;
    let mut memory_in = [0.0; 16];
    memory_in[0] = 2.0;

    let visited = visit_with(&blank(), memory_in, 100.0, upstream);

    assert_eq!(visited.result.output_slots, upstream);
    assert_eq!(visited.result.route_gates.scores, [0.0; 8]);
    assert_eq!(visited.memory, memory_in);
    assert_eq!(visited.energy, 100.0);
    assert_eq!(visited.side.work_counters.graph_relax_iters, 0);
    assert_eq!(visited.side.energy_observation.graph_compute, 0.0);
    assert!(visited.side.action_queue.is_empty());
}

/// One visit per tick steps the integrator once per tick; a second visit in
/// the same tick steps it again from the first visit's commit (T19.F02).
#[test]
fn stateful_module_and_blank_neighbor_each_step_once_per_visit() {
    let mut stateful = blank();
    stateful.append_compute_node(ComputeNode::new(
        ComputeNodeKind::DecayIntegrator(0.5),
        vec![leaf(1.0)],
    ));
    wire(
        &mut stateful,
        OutputSinkKind::WriteSlot(1),
        GraphEdge::new(GraphSource::ComputeNode(0), 1.0),
    );
    let mut wired_blank = blank();
    wire(&mut wired_blank, OutputSinkKind::WriteSlot(2), leaf(1.0));

    for (blank_def, per_tick_cost, neighbor_write) in [
        (blank(), BASE_COST, 0.0),
        (wired_blank, 2.0 * BASE_COST, LEAF_VALUE),
    ] {
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![
                graph_node(0, stateful.clone(), &[(1, 0)]),
                graph_node(1, blank_def, &[]),
            ],
            crate::creature::founder::default_founder_body(),
        );
        let mut state =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let mut memory_in = [0.0; 16];
        let mut energy = 100.0;
        for expected in [1.5, 2.25] {
            state.begin_tick(0);
            let _ = execute_creature_mesh(
                &genome,
                &sensors(),
                &mut energy,
                &mut memory_in,
                &[0.0; 16],
                &mut state,
                &config(),
                crate::contracts::Direction::N,
            );
            assert!((memory_in[1] - expected).abs() < 1e-6);
            assert_eq!(memory_in[2], neighbor_write);
        }
        assert!((energy - (100.0 - 2.0 * per_tick_cost)).abs() < 1e-6);
        // A revisit within the same tick (no `begin_tick`) advances again.
        let _ = execute_creature_mesh(
            &genome,
            &sensors(),
            &mut energy,
            &mut memory_in,
            &[0.0; 16],
            &mut state,
            &config(),
            crate::contracts::Direction::N,
        );
        assert!((memory_in[1] - 2.625).abs() < 1e-6);
        assert!((energy - (100.0 - 3.0 * per_tick_cost)).abs() < 1e-6);
    }
}

#[test]
fn traced_zero_compute_visit_reports_its_wired_sinks() {
    let mut def = blank();
    wire(&mut def, OutputSinkKind::WriteSlot(4), leaf(1.0));
    wire(
        &mut def,
        OutputSinkKind::ActionVote(VoteSink::Terminate),
        leaf(1.0),
    );

    let (result, trace, memory) = traced_visit(&def, 100.0);

    assert_eq!(memory[4], LEAF_VALUE);
    assert!(!result.energy_exhausted);
    assert!(trace.temporal_committed);
    assert!(trace.final_outputs.is_empty());
    assert_eq!(trace.passes.len(), 1);
    assert_eq!(trace.passes[0].energy_cost, BASE_COST);
    assert!(trace.passes[0].node_evaluations.is_empty());
    let wired: Vec<_> = trace
        .output_sinks
        .iter()
        .filter(|sink| sink.wired)
        .collect();
    assert_eq!(wired.len(), 2);
    for sink in wired {
        assert_eq!(sink.weighted_sum, LEAF_VALUE);
        assert_eq!(sink.applied_value, LEAF_VALUE);
    }
}

#[test]
fn wired_detour_chain_terminates_on_the_hop_budget() {
    let chain: Vec<NodeGenome> = (0..4)
        .map(|id| {
            let mut def = blank();
            wire(&mut def, OutputSinkKind::WriteSlot(id as u8), leaf(1.0));
            graph_node(id, def, &[(id + 1, 0)])
        })
        .collect();
    let runtime = RuntimeConfig {
        max_mesh_hops: 2,
        ..config()
    };

    let mut memory_in = [0.0; 16];
    let mut energy = 100.0;
    let output = run_mesh(chain, &mut memory_in, &mut energy, &runtime);

    assert_eq!(output.termination_reason, TerminationReason::NoDecision);
    assert_eq!(output.work_counters.pass_cap_hits, 1);
    assert_eq!(output.work_counters.mesh_hops, 2);
    assert_eq!(output.work_counters.graph_relax_iters, 2);
    assert_eq!(energy, 100.0 - 2.0 * BASE_COST);
    assert_eq!(memory_in[0], LEAF_VALUE);
    assert_eq!(memory_in[1], LEAF_VALUE);
    assert_eq!(memory_in[2], 0.0);
}

// ── Properties ──────────────────────────────────────────────────────────────

/// Any wired surface built from the drawn parameters, on a zero-compute def.
fn wired_def(surface: u8, source: u8, slot: u8, weight: f32) -> CgpGraphBackendDef {
    let edge = GraphEdge::new(
        match source {
            0 => GraphSource::InputLeaf {
                ref_idx: 0,
                sub_idx: 0,
            },
            1 => GraphSource::SharedMemory {
                slot: slot % 16,
                previous: false,
            },

            _ => GraphSource::ComputeNode(u16::from(slot % 2)),
        },
        weight,
    );
    let mut def = blank();
    match surface {
        0 => wire(&mut def, OutputSinkKind::CustomOutput(slot % 24), edge),
        1 => wire(&mut def, OutputSinkKind::RouterGate(slot % 8), edge),
        2 => wire(&mut def, OutputSinkKind::WriteSlot(slot % 16), edge),
        3 => wire(&mut def, OutputSinkKind::ClearSlot(slot % 16), edge),
        4 => wire(
            &mut def,
            OutputSinkKind::ActionVote(VoteSink::Directed(DirectedVoteKind::Move, slot % 8)),
            edge,
        ),
        5 => wire(
            &mut def,
            OutputSinkKind::ActionParam(
                ActionParamField::ALL[usize::from(slot) % ACTION_PARAM_FIELD_COUNT],
            ),
            edge,
        ),
        6 => wire(
            &mut def,
            OutputSinkKind::ActionVote(VoteSink::Terminate),
            edge,
        ),
        _ => wire(&mut def, OutputSinkKind::WriteSignal(slot % 8), edge),
    }
    def
}

proptest! {
    /// Dummy neutrality: appending one edgeless `Constant(0.0)` compute node
    /// changes nothing a visit produces or charges.
    #[test]
    fn wired_zero_compute_visit_matches_the_same_def_with_a_dummy_node(
        surface in 0..8u8, source in 0..3u8, slot in 0..24u8,
        weight in -4.0f32..4.0, memory_value in -4.0f32..4.0,
        energy in 0.1f32..4.0,
    ) {
        let def = wired_def(surface, source, slot, weight);
        let mut with_dummy = def.clone();
        with_dummy.append_compute_node(ComputeNode::new(ComputeNodeKind::Constant(0.0), vec![]));
        let mut memory_in = [0.0; 16];
        memory_in[(slot % 16) as usize] = memory_value;
        let upstream = [1.0; OUTPUT_SLOT_COUNT];

        let mut plain = visit_with(&def, memory_in, energy, upstream);
        let mut dummied = visit_with(&with_dummy, memory_in, energy, upstream);

        prop_assert_eq!(plain.result.output_slots, dummied.result.output_slots);
        prop_assert_eq!(plain.result.route_gates, dummied.result.route_gates);
        prop_assert_eq!(plain.result.energy_exhausted, dummied.result.energy_exhausted);
        prop_assert_eq!(plain.memory, dummied.memory);
        prop_assert_eq!(plain.energy, dummied.energy);
        prop_assert_eq!(
            plain.side.commit_vote_contribution(0),
            dummied.side.commit_vote_contribution(0)
        );
        prop_assert_eq!(plain.side.surfaces, dummied.side.surfaces);
        prop_assert_eq!(plain.side.work_counters, dummied.side.work_counters);
        prop_assert_eq!(
            plain.side.energy_observation.graph_compute,
            dummied.side.energy_observation.graph_compute
        );
    }

    /// Blank identity: an unwired zero-compute visit is inert.
    #[test]
    fn unwired_zero_compute_visit_charges_counts_and_writes_nothing(
        memory_value in -4.0f32..4.0, energy in 0.0f32..100.0, upstream_value in -4.0f32..4.0,
    ) {
        let memory_in = [memory_value; 16];
        let upstream = [upstream_value; OUTPUT_SLOT_COUNT];

        let visited = visit_with(&blank(), memory_in, energy, upstream);

        prop_assert_eq!(visited.result.output_slots, upstream);
        prop_assert_eq!(visited.result.route_gates.scores, [0.0; 8]);
        prop_assert_eq!(visited.memory, memory_in);
        prop_assert_eq!(visited.energy, energy);
        prop_assert_eq!(visited.side.work_counters.graph_relax_iters, 0);
        prop_assert_eq!(visited.side.energy_observation.graph_compute, 0.0);
        prop_assert_eq!(visited.side.surfaces, WriteSurfaces::default());
    }

    /// Exhaustion: energy at most the entry charge exhausts before any effect.
    #[test]
    fn unaffordable_wired_zero_compute_visit_exhausts_without_effects(
        surface in 0..8u8, source in 0..3u8, slot in 0..24u8,
        weight in -4.0f32..4.0, energy in -1.0f32..BASE_COST,
    ) {
        let def = wired_def(surface, source, slot, weight);
        let mut memory_in = [0.0; 16];
        memory_in[(slot % 16) as usize] = 2.0;

        let mut visited = visit_with(&def, memory_in, energy, [0.0; OUTPUT_SLOT_COUNT]);

        prop_assert!(visited.result.energy_exhausted);
        prop_assert_eq!(visited.memory, memory_in);
        prop_assert_eq!(visited.side.commit_vote_contribution(0), [0.0; crate::contracts::votes::VOTE_SINK_COUNT]);
        prop_assert_eq!(visited.side.surfaces, WriteSurfaces::default());
        prop_assert_eq!(visited.energy, energy - BASE_COST);
        prop_assert_eq!(visited.side.work_counters.graph_relax_iters, 1);
        prop_assert_eq!(
            visited.side.energy_observation.graph_compute,
            f64::from(energy) - f64::from(energy - BASE_COST)
        );
    }
}

/// The bytes a traced visit's trace owns beyond its own size, which the
/// recording byte budget charges (T30.F23 invariant 4).
#[cfg(feature = "telemetry-seams")]
fn traced_heap_bytes(def: &CgpGraphBackendDef, energy: f32) -> u64 {
    let (_, trace, _) = traced_visit(def, energy);
    crate::runtime::trace::domain::BackendTrace::Graph(trace).heap_bytes()
}

/// A non-entering visit's trace owns no buffer; an entered visit's, whether
/// it evaluates or exhausts at its charge, owns the one-pass reservation and
/// a node-evaluation buffer sized to the compute nodes.
#[cfg(feature = "telemetry-seams")]
#[test]
fn traced_graph_visit_heap_bytes_are_pinned() {
    let mut entered = blank();
    for value in [1.0, 2.0] {
        entered.append_compute_node(ComputeNode::new(
            ComputeNodeKind::Constant(value),
            vec![leaf(1.0)],
        ));
    }
    wire(
        &mut entered,
        OutputSinkKind::WriteSlot(1),
        GraphEdge::new(GraphSource::ComputeNode(0), 1.0),
    );

    assert_eq!(traced_heap_bytes(&blank(), 100.0), 0);
    assert_eq!(traced_heap_bytes(&entered, 100.0), 10_428);
    assert_eq!(traced_heap_bytes(&entered, BASE_COST), 168);
}
