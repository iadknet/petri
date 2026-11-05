use crate::contracts::InputReference;
use crate::genome::cgp::{CgpGraphBackendDef, ComputeNodeKind};
use crate::runtime::cgp::execute::execute_graph_impl;
use crate::runtime::cgp::tracer::GraphTracer;
use crate::runtime::dispatch::DispatchCtx;
use crate::runtime::state::GraphRuntimeState;
use crate::runtime::trace::domain::{
    kind_label, GraphNodeEvalTrace, GraphOutputSinkTrace, GraphPassTrace, GraphTrace,
};
use crate::runtime::types::NodeResult;

pub(crate) struct RecordingTracer {
    passes: Vec<GraphPassTrace>,
    current_pass_evals: Vec<GraphNodeEvalTrace>,
    /// The pass and node-evaluation capacities the first pass reserves.
    max_passes: usize,
    node_count: usize,
    current_pass_cost: f32,
    current_pass_energy: f32,
    final_outputs: Vec<f32>,
    temporal_committed: bool,
    output_sinks: Vec<GraphOutputSinkTrace>,
}

impl RecordingTracer {
    /// A tracer that owns no buffer until its first pass starts, so a visit
    /// that never enters leaves a trace owning nothing: the recording byte
    /// budget charges a trace's retained capacity.
    pub(crate) fn new(max_passes: u32, node_count: usize) -> Self {
        Self {
            passes: Vec::new(),
            current_pass_evals: Vec::new(),
            max_passes: max_passes as usize,
            node_count,
            current_pass_cost: 0.0,
            current_pass_energy: 0.0,
            final_outputs: Vec::new(),
            temporal_committed: false,
            output_sinks: Vec::new(),
        }
    }

    pub(crate) fn into_trace(self) -> GraphTrace {
        GraphTrace {
            passes: self.passes,
            temporal_committed: self.temporal_committed,
            final_outputs: self.final_outputs,
            output_sinks: self.output_sinks,
        }
    }
}

impl GraphTracer for RecordingTracer {
    fn on_pass_start(&mut self, _pass: u32, pass_cost: f32, energy_after: f32) {
        if self.passes.is_empty() {
            self.passes.reserve_exact(self.max_passes);
            self.current_pass_evals.reserve_exact(self.node_count);
        }
        self.current_pass_cost = pass_cost;
        self.current_pass_energy = energy_after;
        self.current_pass_evals.clear();
    }

    fn on_node_eval(
        &mut self,
        node_index: usize,
        kind: &ComputeNodeKind,
        weighted_inputs: &[f32],
        weighted_sum: f32,
        state_before: f32,
        state_after: f32,
        output: f32,
    ) {
        self.current_pass_evals.push(GraphNodeEvalTrace {
            node_index,
            kind: kind_label(kind),
            weighted_inputs: weighted_inputs.to_vec(),
            weighted_sum,
            state_before,
            state_after,
            output,
        });
    }

    fn on_pass_end(&mut self, delta: f32) {
        self.passes.push(GraphPassTrace {
            pass_index: self.passes.len() as u32,
            energy_cost: self.current_pass_cost,
            energy_after: self.current_pass_energy,
            node_evaluations: std::mem::take(&mut self.current_pass_evals),
            max_delta: delta,
        });
    }

    fn on_finish(&mut self, curr_outputs: &[f32], temporal_committed: bool) {
        self.final_outputs = curr_outputs.to_vec();
        self.temporal_committed = temporal_committed;
    }

    fn on_sink(
        &mut self,
        wired: bool,
        weighted_inputs: &[f32],
        weighted_sum: f32,
        applied_value: f32,
    ) {
        self.output_sinks.push(GraphOutputSinkTrace {
            wired,
            weighted_inputs: weighted_inputs.to_vec(),
            weighted_sum,
            applied_value,
        });
    }

    fn on_effects(&mut self) {}
}

pub(crate) fn execute_graph_node_traced(
    def: &CgpGraphBackendDef,
    input_refs: &[InputReference],
    node_idx: usize,
    graph_runtime: &mut GraphRuntimeState,
    dispatch: DispatchCtx<'_>,
) -> (NodeResult, GraphTrace) {
    let mut tracer = RecordingTracer::new(1, def.compute_nodes().len());
    let result = execute_graph_impl(
        &mut tracer,
        def,
        input_refs,
        node_idx,
        graph_runtime,
        dispatch,
    );
    (result, tracer.into_trace())
}
