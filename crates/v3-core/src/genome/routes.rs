//! Route facts and route edits (T30.F05, G2, G23): the gated route
//! resolution the runtime applies and every reader interprets, the slot and
//! gate facts mutation's eligibility reads, and the route compositions
//! mutation applies. Mutation draws every choice and passes it in; each
//! composition checks its inputs before writing, so a failed edit leaves
//! the genome as it was.

use crate::contracts::{NodeId, RouteTarget, MAX_GATE_SLOTS};
use crate::genome::analysis::vm_is_terminal_instruction;
use crate::genome::cgp::{GraphEdge, GraphSource, OutputSinkKind};
use crate::genome::learning::{GraphMapping, InheritanceMapping};
use crate::genome::vm_edit::{insert_new_instruction_with_reference_repair, VmEditError};
use crate::genome::vm_isa::{OperandRole, OperandValue};
use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmInstruction};

const _: () = assert!(MAX_GATE_SLOTS <= 8, "lowest_unused_slot uses u8 bitmask");

/// Why a route edit wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteEditError {
    /// The node index is past the end of the node list.
    NodeOutOfRange,
    /// The target index is past the end of the node's targets.
    TargetOutOfRange,
    /// A branch needs a node with exactly one target.
    NotSingleRoute,
    /// The node has no gate slot the edit can use.
    NoFreeSlot,
    /// The node has no static incumbent to lose to.
    NoIncumbent,
    /// The new node id is already in use.
    NodeIdInUse,
    /// The destination names no node.
    UnknownDestination,
    /// The gate source is of the other backend kind, or names a register the
    /// VM does not have.
    GateSource,
    /// The VM gate write's program edit failed.
    ProgramEdit(VmEditError),
}

impl From<VmEditError> for RouteEditError {
    fn from(error: VmEditError) -> Self {
        Self::ProgramEdit(error)
    }
}

/// What feeds a new gate write: a VM register, or a Graph edge source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GateSource {
    Register(u8),
    Graph(GraphSource),
}

/// The runtime gate score of `slot`, 0.0 for a slot past `MAX_GATE_SLOTS`.
#[inline]
#[must_use]
pub fn gate_slot_score(scores: &[f32; MAX_GATE_SLOTS], slot: u8) -> f32 {
    scores.get(usize::from(slot)).copied().unwrap_or(0.0)
}

/// A target's effective gate score: its bias plus its slot's runtime score.
#[inline]
#[must_use]
pub fn effective_gate_score(target: &RouteTarget, scores: &[f32; MAX_GATE_SLOTS]) -> f32 {
    target.gate_bias + gate_slot_score(scores, target.slot)
}

/// Resolve which target to route to under `scores`.
///
/// The winner is the argmax of [`effective_gate_score`]; ties go to the
/// earliest entry (strict `>`), and even all-NaN or negative-infinity
/// candidates keep the earliest entry. Every existing target is eligible
/// (T19.F02): a node may route to itself or to a node this tick already
/// dispatched. Returns `(winning_index, winning_target_id)`, or `None` for
/// no targets.
#[inline]
#[must_use]
pub fn resolve_gated_route(
    targets: &[RouteTarget],
    scores: &[f32; MAX_GATE_SLOTS],
) -> Option<(usize, NodeId)> {
    let mut best = None;
    let mut best_score = f32::NEG_INFINITY;
    for (index, target) in targets.iter().enumerate() {
        let effective = effective_gate_score(target, scores);
        if best.is_none() {
            best = Some((index, target.target_id));
        }
        if effective > best_score {
            best_score = effective;
            best = Some((index, target.target_id));
        }
    }
    best
}

/// The target index that wins with every gate score at zero.
#[inline]
#[must_use]
pub fn static_incumbent(targets: &[RouteTarget]) -> Option<usize> {
    resolve_gated_route(targets, &[0.0; MAX_GATE_SLOTS]).map(|(index, _)| index)
}

/// The lowest slot no target in `targets` occupies, or `None` when all
/// `MAX_GATE_SLOTS` slots are in use.
#[must_use]
pub fn lowest_unused_slot(targets: &[RouteTarget]) -> Option<u8> {
    let used: u8 = targets
        .iter()
        .filter(|t| (t.slot as usize) < MAX_GATE_SLOTS)
        .fold(0u8, |mask, t| mask | (1 << t.slot));
    (0..MAX_GATE_SLOTS as u8).find(|&s| used & (1 << s) == 0)
}

/// Whether `backend` writes the gate of `slot`: a VM `RouteGateSlot` operand naming it,
/// or a fed Graph `RouterGate(slot)` sink.
#[must_use]
pub fn writes_gate(backend: &BackendDef, slot: u8) -> bool {
    match backend {
        BackendDef::Vm(vm) => vm.program.iter().any(|instruction| {
            instruction
                .operand(OperandRole::RouteGateSlot)
                .and_then(OperandValue::as_u8)
                == Some(slot)
        }),
        BackendDef::Graph(graph) => graph.output_sinks().iter().any(|sink| {
            matches!(sink.kind, OutputSinkKind::RouterGate(written) if written == slot)
                && !sink.inputs.is_empty()
        }),
    }
}

/// The first slot neither used by `node`'s targets nor written by its
/// backend, so an orphan write never feeds a new branch.
#[must_use]
pub fn free_gate_slot(node: &NodeGenome) -> Option<u8> {
    (0..MAX_GATE_SLOTS as u8).find(|&slot| {
        !node.targets.iter().any(|t| t.slot == slot) && !writes_gate(&node.backend_def, slot)
    })
}

/// A bias one unit below `incumbent`, stepped down one ulp at a time until a
/// gate value of 1.0 on top of it cannot exceed `incumbent` in `f32`
/// arithmetic (T11.F29). No clamp: biases are not range-validated.
#[must_use]
pub fn losing_bias(incumbent: f32) -> f32 {
    let mut bias = incumbent - 1.0;
    while bias + 1.0 > incumbent {
        bias = bias.next_down();
    }
    bias
}

/// A pass-through node routing to `successor` on slot 0 with no bias and no
/// inputs; either blank backend preserves the incoming bus and mesh side
/// outputs.
#[must_use]
pub fn detour_node(node_id: NodeId, successor: NodeId, backend: BackendDef) -> NodeGenome {
    NodeGenome::new(
        node_id,
        vec![],
        backend,
        vec![RouteTarget {
            target_id: successor,
            slot: 0,
            gate_bias: 0.0,
        }],
    )
}

/// Whether `source` can feed a gate write on `backend`.
fn gate_source_fits(backend: &BackendDef, source: GateSource) -> bool {
    match (backend, source) {
        (BackendDef::Vm(vm), GateSource::Register(src)) => src < vm.register_count,
        (BackendDef::Graph(_), GateSource::Graph(_)) => true,
        _ => false,
    }
}

/// Give `backend` its own write to `slot` (T11.F15's construction): VM
/// `WriteRouteGate` from `source`'s register before the first `Halt`, with
/// reference repair; Graph one weight-1 edge from `source` into the
/// `RouterGate(slot)` sink. The caller has checked [`gate_source_fits`].
fn write_gate(
    backend: &mut BackendDef,
    slot: u8,
    source: GateSource,
) -> Result<GraphMapping, RouteEditError> {
    match (backend, source) {
        (BackendDef::Vm(vm), GateSource::Register(src)) => {
            let at = vm
                .program
                .iter()
                .position(vm_is_terminal_instruction)
                .unwrap_or(vm.program.len());
            insert_new_instruction_with_reference_repair(
                &mut vm.program,
                at,
                VmInstruction::WriteRouteGate { slot, src },
            )?;
            Ok(GraphMapping::Identity)
        }
        (BackendDef::Graph(graph), GateSource::Graph(source)) => {
            let sink = graph.sink_surface(OutputSinkKind::RouterGate(slot));
            Ok(graph.push_edge(sink, GraphEdge::new(source, 1.0)))
        }
        _ => Err(RouteEditError::GateSource),
    }
}

impl CreatureGenome {
    /// Branch the single route of node `idx` (T11.F15): a new target at the
    /// lowest unused slot with the old target's bias names `new_id`, a
    /// pass-through detour `new_id` on `detour_backend` routes to the old
    /// successor, and the node gains its own write to the new slot from
    /// `gate`. Returns the edit's mapping, the detour append after the gate
    /// write.
    ///
    /// # Errors
    ///
    /// [`RouteEditError`] when `idx` names no node, the node has other than
    /// one target or no unused slot, `new_id` is in use, or `gate` does not
    /// fit the node's backend; the genome is unchanged on any error. The VM
    /// gate write inserts into an in-bounds position, which never fails.
    pub fn add_route_branch(
        &mut self,
        idx: usize,
        new_id: NodeId,
        gate: GateSource,
        detour_backend: BackendDef,
    ) -> Result<InheritanceMapping, RouteEditError> {
        let node_count = self.nodes.len();
        let node = self.nodes.get(idx).ok_or(RouteEditError::NodeOutOfRange)?;
        let [old] = node.targets[..] else {
            return Err(RouteEditError::NotSingleRoute);
        };
        let slot = lowest_unused_slot(&node.targets).ok_or(RouteEditError::NoFreeSlot)?;
        if self.nodes.iter().any(|n| n.node_id == new_id) {
            return Err(RouteEditError::NodeIdInUse);
        }
        if !gate_source_fits(&node.backend_def, gate) {
            return Err(RouteEditError::GateSource);
        }
        let node = &mut self.nodes[idx];
        let gate_write = write_gate(&mut node.backend_def, slot, gate)?;
        let gate_write = InheritanceMapping::within(idx, node_count, gate_write);
        node.targets.push(RouteTarget {
            target_id: new_id,
            slot,
            gate_bias: old.gate_bias,
        });
        let detour = self.append_node(detour_node(new_id, old.target_id, detour_backend));
        Ok(detour.after(&gate_write))
    }

    /// Add a feedback branch from node `idx` to `destination` (T11.F29): the
    /// node gains its own write to its first free unwritten slot from
    /// `gate`, and a target on that slot naming `destination` with a bias
    /// that loses to the static incumbent under any unit-range gate value.
    ///
    /// # Errors
    ///
    /// [`RouteEditError`] when `idx` names no node, the node has no
    /// incumbent or no free slot, `destination` names no node, or `gate`
    /// does not fit the node's backend; the genome is unchanged on any
    /// error.
    pub fn add_feedback_route(
        &mut self,
        idx: usize,
        destination: NodeId,
        gate: GateSource,
    ) -> Result<InheritanceMapping, RouteEditError> {
        let node_count = self.nodes.len();
        if !self.nodes.iter().any(|n| n.node_id == destination) {
            return Err(RouteEditError::UnknownDestination);
        }
        let node = self.nodes.get(idx).ok_or(RouteEditError::NodeOutOfRange)?;
        let incumbent = static_incumbent(&node.targets).ok_or(RouteEditError::NoIncumbent)?;
        let gate_bias = losing_bias(node.targets[incumbent].gate_bias);
        let slot = free_gate_slot(node).ok_or(RouteEditError::NoFreeSlot)?;
        if !gate_source_fits(&node.backend_def, gate) {
            return Err(RouteEditError::GateSource);
        }
        let node = &mut self.nodes[idx];
        let gate_write = write_gate(&mut node.backend_def, slot, gate)?;
        node.targets.push(RouteTarget {
            target_id: destination,
            slot,
            gate_bias,
        });
        Ok(InheritanceMapping::within(idx, node_count, gate_write))
    }

    /// Splice a pass-through node into target `position` of node `idx`
    /// (T11.F15): a detour `new_id` on `detour_backend` routing to the old
    /// successor is appended, and the target is rewritten to name it.
    /// Returns the detour's index beside the append's mapping.
    ///
    /// # Errors
    ///
    /// [`RouteEditError`] when `idx` names no node, `position` no target, or
    /// `new_id` is in use; the genome is unchanged on any error.
    pub fn splice_node(
        &mut self,
        idx: usize,
        position: usize,
        new_id: NodeId,
        detour_backend: BackendDef,
    ) -> Result<(usize, InheritanceMapping), RouteEditError> {
        let node = self.nodes.get(idx).ok_or(RouteEditError::NodeOutOfRange)?;
        let successor = node
            .targets
            .get(position)
            .ok_or(RouteEditError::TargetOutOfRange)?
            .target_id;
        if self.nodes.iter().any(|n| n.node_id == new_id) {
            return Err(RouteEditError::NodeIdInUse);
        }
        let inheritance = self.append_node(detour_node(new_id, successor, detour_backend));
        self.nodes[idx].targets[position].target_id = new_id;
        Ok((self.nodes.len() - 1, inheritance))
    }
}
