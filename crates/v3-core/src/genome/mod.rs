pub mod analysis;
pub mod body;
pub mod cgp;
pub(crate) mod cgp_analysis;
pub(crate) mod cgp_mesh_annotations;
pub mod companions;
pub mod learning;
pub mod mesh_annotations;
pub mod mesh_edit;
mod node_edit;
pub mod routes;
pub mod sensor_analysis;
pub mod validity;
pub mod vm_edit;

pub use companions::{structural_companions, StructuralCompanions};
pub(crate) use learning::retention_decays;
pub use learning::{HebbianRule, Learning, MemberPolicy, RewardModulationConfig};
pub use node_edit::{input_ref_kind, InputRefKind, NodeEditError};

use crate::contracts::{InputReference, NodeId, RouteTarget, SensorContext};

use body::BodyGenome;

/// The number of [`VmInstruction`] opcodes, the catalog the mutation sampler
/// draws uniformly over; a test pins it against the variants the serde
/// round-trip strategy enumerates.
pub const VM_OPCODE_COUNT: usize = 40;

/// A single VM instruction: [`VM_OPCODE_COUNT`] opcodes per v3-vm-isa-spec.md.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VmInstruction {
    // ── Arithmetic and Data Movement ─────────────────────────────────────────
    /// No operation.
    Noop,
    /// `dst = constants[const_idx]`
    LoadConst { dst: u8, const_idx: u8 },
    /// `dst = src`
    Move { dst: u8, src: u8 },
    /// `dst = a + b`
    Add { dst: u8, a: u8, b: u8 },
    /// `dst = a - b`
    Sub { dst: u8, a: u8, b: u8 },
    /// `dst = a * b`
    Mul { dst: u8, a: u8, b: u8 },
    /// `dst = if b == 0 { 0.0 } else { a / b }`
    Div { dst: u8, a: u8, b: u8 },
    /// `dst = min(a, b)`
    Min { dst: u8, a: u8, b: u8 },
    /// `dst = max(a, b)`
    Max { dst: u8, a: u8, b: u8 },
    /// `dst = abs(src)`
    Abs { dst: u8, src: u8 },
    /// `dst = -src`
    Neg { dst: u8, src: u8 },
    /// `dst = clamp(src, 0.0, 1.0)`
    Clamp01 { dst: u8, src: u8 },

    // ── Comparison and Logic ─────────────────────────────────────────────────
    /// `dst = if a > b { 1.0 } else { 0.0 }`
    CmpGt { dst: u8, a: u8, b: u8 },
    /// `dst = if a < b { 1.0 } else { 0.0 }`
    CmpLt { dst: u8, a: u8, b: u8 },
    /// `dst = if abs(a-b) <= clamp_eps(eps) { 1.0 } else { 0.0 }`
    CmpEq { dst: u8, a: u8, b: u8, eps: u8 },
    /// Boolean `and` using `>= 0.5` truthiness.
    And { dst: u8, a: u8, b: u8 },
    /// Boolean `or` using `>= 0.5` truthiness.
    Or { dst: u8, a: u8, b: u8 },
    /// Boolean `not` using `>= 0.5` truthiness.
    Not { dst: u8, src: u8 },

    // ── Type Conversion ───────────────────────────────────────────────────────
    /// Round ties-away-from-zero, store as f32.
    ToI32 { dst: u8, src: u8 },
    /// Clamp `[0, 255]`, round ties-away-from-zero, store as f32.
    ToU8 { dst: u8, src: u8 },
    /// `dst = if truthy(src) { 1.0 } else { 0.0 }`
    ToBool { dst: u8, src: u8 },

    // ── Control Flow ─────────────────────────────────────────────────────────
    /// If `!truthy(cond)` jump by signed offset (wraps via rem_euclid over program_len).
    JumpIfZero { cond: u8, offset: i32 },
    /// Unconditional jump by signed offset.
    Jump { offset: i32 },

    // ── Input Reads ───────────────────────────────────────────────────────────
    /// `dst = resolve(input_refs[ref_idx], sub_idx)`; invalid index yields `0.0`.
    ReadInput { dst: u8, ref_idx: u16, sub_idx: u16 },

    // ── Output and Routing Writes ─────────────────────────────────────────────
    /// Overwrite internal payload slot; invalid slot write ignored.
    WriteInternalPayload { slot_idx: u8, src: u8 },
    /// Overwrite parameter-surface field `action_params[field_idx]`, the
    /// `ActionParamField::ALL` position (`field_idx` in `0..4`, T11.F27, T02.F08); a
    /// write to an invalid field is ignored and still costs.
    WriteActionParam { field_idx: u8, src: u8 },
    /// Add `regs[src]` to this dispatch's vote for `VoteSink::from_index(sink)`
    /// (T19.F03); a sink at or above the catalog count writes nothing and still
    /// costs. The dispatch commits its vote at every exit but energy
    /// exhaustion; the pass end reads the summed votes (T19.F04).
    AddVote { sink: u8, src: u8 },
    /// Write `sanitize_f32(regs[src])` to held signal channel
    /// `channel % SIGNAL_CHANNEL_COUNT` (T27.F02), staged in the dispatch's
    /// own copy and committed with its memory copy: at every exit but energy
    /// exhaustion.
    WriteSignal { channel: u8, src: u8 },
    /// Write a route gate score for a specific target slot.
    WriteRouteGate { slot: u8, src: u8 },

    // ── Action Queue Reads ────────────────────────────────────────────────────
    /// Write `queue.len() as f32` to register `dst`.
    ReadActionQueueLength { dst: u8 },
    /// Write action type discriminant at `queue[reg[index_src]]` to register `dst`.
    ReadActionQueueType { index_src: u8, dst: u8 },
    /// Write action param at `queue[reg[index_src]].param(param_slot)` to register `dst`.
    ReadActionQueueParam {
        index_src: u8,
        param_slot: u8,
        dst: u8,
    },
    /// Set the creature's priority bid for turn-order execution.
    /// Reads `regs[src]`, clamps to non-negative, and records it; the mesh
    /// settles the bid once at evaluation end (T19.F02).
    /// Last-write-wins if called multiple times.
    SetPriorityBid { src: u8 },

    // ── Halt and Shared Memory Slots ─────────────────────────────────────────
    /// End the dispatch; the mesh routes on the written gates.
    Halt,
    /// `dst = shared_memory[regs[slot_reg] % 16]`
    LoadSlot { dst: u8, slot_reg: u8 },
    /// `shared_memory[regs[slot_reg] % 16] = sanitize_f32(regs[src])`
    StoreSlot { slot_reg: u8, src: u8 },
    /// `dst = shared_memory[slot_idx % 16]`
    LoadSlotImm { dst: u8, slot_idx: u8 },
    /// `shared_memory[slot_idx % 16] = sanitize_f32(regs[src])`
    StoreSlotImm { slot_idx: u8, src: u8 },
    /// `dst = prev_shared_memory[slot_idx % 16]`
    LoadSlotPrev { dst: u8, slot_idx: u8 },
    /// `shared_memory[slot_idx % 16] = 0.0`
    ClearSlot { slot_idx: u8 },
}

impl VmInstruction {
    /// The held signal channel this instruction writes (T27.F02): a
    /// `WriteSignal`'s `channel` operand wrapped to
    /// [`SIGNAL_CHANNEL_COUNT`](crate::contracts::SIGNAL_CHANNEL_COUNT), the
    /// channel the VM stages; `None` for every other opcode.
    #[must_use]
    pub fn signal_channel(&self) -> Option<usize> {
        match *self {
            Self::WriteSignal { channel, .. } => {
                Some(usize::from(channel) % crate::contracts::SIGNAL_CHANNEL_COUNT)
            }
            _ => None,
        }
    }
}

/// VM backend definition for a mesh node.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VmBackendDef {
    /// Number of general-purpose f32 registers. If 0, VM halts immediately.
    pub register_count: u8,
    /// Constant pool; indexed by `LoadConst.const_idx` with rem_euclid wrapping.
    pub constants: Vec<f32>,
    /// Instruction sequence. PC starts at 0.
    pub program: Vec<VmInstruction>,
}

// ── Top-level genome types ────────────────────────────────────────────────────

/// Backend definition: either VM or Graph (CGP three-layer model).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BackendDef {
    Vm(VmBackendDef),
    Graph(cgp::CgpGraphBackendDef),
}

impl BackendDef {
    /// After an input_ref is removed at `removed_ref_idx`, update all internal
    /// references. Graph: walks all edge containers (InputLeaf ref_idx).
    /// VM: walks ReadInput instructions.
    /// Matching ref_idx edges removed (Graph) or converted to Noop (VM).
    /// Above → decremented.
    pub fn reindex_input_refs_after_removal(&mut self, removed_ref_idx: u16) {
        match self {
            BackendDef::Graph(gd) => {
                gd.reindex_input_refs_after_removal(removed_ref_idx);
            }
            BackendDef::Vm(vm) => {
                for instr in &mut vm.program {
                    if let VmInstruction::ReadInput { ref_idx, .. } = instr {
                        if *ref_idx == removed_ref_idx {
                            // Convert orphaned read to Noop instead of leaving a
                            // permanent u16::MAX zombie that silently reads 0.0.
                            // This parallels the Graph backend which removes the edge.
                            *instr = VmInstruction::Noop;
                        } else if *ref_idx > removed_ref_idx {
                            *ref_idx -= 1;
                        }
                    }
                }
            }
        }
    }
}

/// A single node in the creature genome.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeGenome {
    pub node_id: NodeId,
    /// Shared input slot references for both VM and Graph backends; written
    /// only by the node's owner operations (`genome::node_edit`).
    input_refs: Vec<InputReference>,
    /// Edited through [`Self::backend_edit`] or the genome's operations.
    backend_def: BackendDef,
    /// Candidate routing targets. May contain dangling IDs (junk DNA).
    pub targets: Vec<RouteTarget>,
}

impl NodeGenome {
    /// A node of `node_id` declaring `input_refs`, running `backend_def` and
    /// routing to `targets`, exactly as given.
    #[must_use]
    pub fn new(
        node_id: NodeId,
        input_refs: Vec<InputReference>,
        backend_def: BackendDef,
        targets: Vec<RouteTarget>,
    ) -> Self {
        Self {
            node_id,
            input_refs,
            backend_def,
            targets,
        }
    }

    /// The node's declarations, in index order.
    #[inline]
    #[must_use]
    pub fn input_refs(&self) -> &[InputReference] {
        &self.input_refs
    }

    /// The node's backend.
    #[inline]
    #[must_use]
    pub fn backend_def(&self) -> &BackendDef {
        &self.backend_def
    }

    /// The split borrow for a backend edit: the declarations a Graph edit
    /// reads its sources and patterns from, beside the backend it edits.
    #[inline]
    pub fn backend_edit(&mut self) -> (&[InputReference], &mut BackendDef) {
        (&self.input_refs, &mut self.backend_def)
    }

    /// A fixture's direct write of the declarations, past the owner
    /// operations' checks (tests only).
    #[cfg(test)]
    pub(crate) fn input_refs_mut(&mut self) -> &mut Vec<InputReference> {
        &mut self.input_refs
    }
}

/// The complete genome of a creature: the brain chromosome (its entry node
/// and nodes) and the body chromosome (T29.F02).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CreatureGenome {
    /// Node to begin mesh execution from each tick.
    entry_node_id: NodeId,
    /// The brain's nodes in index order: the inheritance mapping's positional
    /// node indices, so only the genome's list operations
    /// (`genome::mesh_edit`, `genome::routes`) add, remove or reorder them.
    nodes: Vec<NodeGenome>,
    body: BodyGenome,
}

impl CreatureGenome {
    /// A genome of the brain `entry_node_id` and `nodes` and the body `body`.
    #[must_use]
    pub const fn new(entry_node_id: NodeId, nodes: Vec<NodeGenome>, body: BodyGenome) -> Self {
        Self {
            entry_node_id,
            nodes,
            body,
        }
    }

    /// The brain's nodes, in index order.
    #[inline]
    #[must_use]
    pub fn nodes(&self) -> &[NodeGenome] {
        &self.nodes
    }

    /// The node mesh execution begins from each tick.
    #[inline]
    #[must_use]
    pub const fn entry_node_id(&self) -> NodeId {
        self.entry_node_id
    }

    /// Begin mesh execution from `entry`, the one writer of the entry
    /// (MutateEntry and the bypass probe); a dangling entry is admitted as
    /// it is at construction.
    #[inline]
    pub fn set_entry_node(&mut self, entry: NodeId) {
        self.entry_node_id = entry;
    }

    /// A handle editing node `idx`'s contents in place, or `None` past the
    /// end.
    #[inline]
    pub fn node_mut(&mut self, idx: usize) -> Option<NodeMut<'_>> {
        self.nodes.get_mut(idx).map(|node| NodeMut { node })
    }

    /// A handle on every node, in index order, editing its contents in
    /// place.
    pub fn nodes_mut(&mut self) -> impl Iterator<Item = NodeMut<'_>> {
        self.nodes.iter_mut().map(|node| NodeMut { node })
    }

    /// The body chromosome.
    #[must_use]
    pub const fn body(&self) -> &BodyGenome {
        &self.body
    }

    /// This genome with `body` in place of its own: founders and the lab
    /// give a brain a body.
    #[must_use]
    pub fn with_body(self, body: BodyGenome) -> Self {
        Self { body, ..self }
    }

    /// The body chromosome, for the body policy's edits and conception's
    /// clamp; only `mutation` and `creature` edit it.
    pub(crate) fn body_mut(&mut self) -> &mut BodyGenome {
        &mut self.body
    }

    /// Look up a node by its ID. O(n) — genomes are small.
    pub fn find_node(&self, id: NodeId) -> Option<&NodeGenome> {
        self.nodes.iter().find(|n| n.node_id == id)
    }

    /// Mask lifetime learning (T25.F12 invariant 4): nothing in any graph
    /// node learns afterwards.
    pub fn clear_learning(&mut self) {
        for node in &mut self.nodes {
            if let BackendDef::Graph(graph) = &mut node.backend_def {
                graph.clear_learning();
            }
        }
    }

    /// Total genome size: [`Self::brain_units`] plus the body chromosome's
    /// [`BodyGenome::UNITS`], one unit per body gene (T29.F02). Read by the
    /// carrying cost, the replication cost, gestation and the size-pressure
    /// gate (`genome_size_cap`).
    pub fn genome_size(&self) -> u32 {
        self.brain_units() + BodyGenome::UNITS
    }

    /// The brain chromosome's structural size: sum of all discrete brain
    /// components.
    ///
    /// Counts every mesh node, input ref, route target, VM instruction and
    /// constant, graph compute node, compute edge and sink edge with no
    /// membership, plus one unit per edge-bundle record (T25.F03, T25.F10):
    /// a gene costs one unit and its members of either role nothing,
    /// whatever their corrections, learning configuration, scope or
    /// retention (the genomic bottleneck, an explicit economic discount); a
    /// hole costs nothing and a detached member is an ordinary edge. A wired
    /// sink adds nothing of itself. Only genomic state counts. Equal
    /// weights, includes junk DNA, no reachability analysis. The brain's
    /// exposure to the per-unit mutation supply.
    pub fn brain_units(&self) -> u32 {
        let mut score: u32 = 0;
        for node in &self.nodes {
            score += 1;
            score += node.input_refs.len() as u32;
            score += node.targets.len() as u32;
            match &node.backend_def {
                BackendDef::Vm(vm) => {
                    score += vm.program.len() as u32;
                    score += vm.constants.len() as u32;
                }
                BackendDef::Graph(graph) => {
                    // Count compute nodes + their edges
                    score += graph.compute_nodes().len() as u32;
                    for cn in graph.compute_nodes() {
                        score += cn.inputs.len() as u32;
                    }
                    // Ungrouped sink edges only: a sink itself is
                    // scaffolding, and a member is paid for by its record.
                    for sink in graph.output_sinks() {
                        score += sink
                            .inputs
                            .iter()
                            .filter(|edge| edge.membership().is_none())
                            .count() as u32;
                    }
                    // One unit per gene (T25.F03, T25.F10).
                    score += graph.bundles().len() as u32;
                }
            }
        }
        score
    }

    /// Functional complexity: reachability-aware score counting only
    /// live components (reachable mesh nodes, output-connected backend
    /// components, consumed input refs).
    ///
    /// Used for action energy costs. Creatures are not penalized for
    /// junk DNA that has no functional impact.
    pub fn complexity(&self) -> u32 {
        analysis::functional_complexity(self)
    }
}

/// A handle on one of a genome's nodes: its contents change in place
/// through the backend's split borrow, its route targets and its
/// declaration operations, but the handle never yields `&mut NodeGenome`,
/// so it cannot replace the node, rename it or touch the genome's node
/// list. Reads go through `Deref`.
pub struct NodeMut<'a> {
    node: &'a mut NodeGenome,
}

impl<'a> NodeMut<'a> {
    /// A handle on `node` outside any genome (tests only), for the node
    /// operations that take a handle.
    #[cfg(test)]
    pub(crate) fn detached(node: &'a mut NodeGenome) -> Self {
        Self { node }
    }

    /// [`NodeGenome::backend_edit`] on the node.
    #[inline]
    pub fn backend_edit(&mut self) -> (&[InputReference], &mut BackendDef) {
        self.node.backend_edit()
    }

    /// [`NodeGenome::backend_edit`] for the handle's whole borrow, where a
    /// caller returns it.
    #[inline]
    pub fn into_backend_edit(self) -> (&'a [InputReference], &'a mut BackendDef) {
        self.node.backend_edit()
    }

    /// The node's candidate routing targets, as a list.
    #[inline]
    pub fn targets_mut(&mut self) -> &mut Vec<RouteTarget> {
        &mut self.node.targets
    }

    /// [`NodeGenome::add_sensor`] on the node.
    ///
    /// # Errors
    ///
    /// As [`NodeGenome::add_sensor`]; nothing is written.
    pub fn add_sensor(
        &mut self,
        reference: InputReference,
        births: &[cgp::BundleBirth],
        context: &SensorContext,
    ) -> Result<(u16, learning::GraphMapping), NodeEditError> {
        self.node.add_sensor(reference, births, context)
    }

    /// [`NodeGenome::add_bundle`] on the node.
    ///
    /// # Errors
    ///
    /// As [`NodeGenome::add_bundle`]; nothing is written.
    pub fn add_bundle(
        &mut self,
        source: cgp::BundleSource,
        birth: cgp::BundleBirth,
        context: &SensorContext,
    ) -> Result<(cgp::BundleId, learning::GraphMapping), NodeEditError> {
        self.node.add_bundle(source, birth, context)
    }

    /// [`NodeGenome::prune`] on the node.
    ///
    /// # Errors
    ///
    /// As [`NodeGenome::prune`]; nothing is written.
    pub fn prune(&mut self, ref_idx: u16) -> Result<(), NodeEditError> {
        self.node.prune(ref_idx)
    }

    /// [`NodeGenome::swap`] on the node.
    ///
    /// # Errors
    ///
    /// As [`NodeGenome::swap`]; nothing is written.
    pub fn swap(
        &mut self,
        ref_idx: u16,
        reference: InputReference,
        context: &SensorContext,
    ) -> Result<(), NodeEditError> {
        self.node.swap(ref_idx, reference, context)
    }

    /// [`NodeGenome::input_refs_mut`] on the node (tests only).
    #[cfg(test)]
    pub(crate) fn input_refs_mut(&mut self) -> &mut Vec<InputReference> {
        self.node.input_refs_mut()
    }
}

impl std::ops::Deref for NodeMut<'_> {
    type Target = NodeGenome;

    #[inline]
    fn deref(&self) -> &NodeGenome {
        self.node
    }
}

#[cfg(test)]
#[path = "tests/bundle_tests.rs"]
mod bundle_tests;

#[cfg(test)]
#[path = "tests/size_tests.rs"]
mod size_tests;

#[cfg(test)]
#[path = "tests/node_edit_tests.rs"]
mod node_edit_tests;

#[cfg(test)]
#[path = "tests/routes_tests.rs"]
mod routes_tests;

#[cfg(test)]
#[path = "tests/validity_tests.rs"]
mod validity_tests;

#[cfg(test)]
#[path = "tests/vm_edit_tests.rs"]
mod vm_edit_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{
        DynamicIntrospectionKey, OutcomeChannel, StaticIntrospectionKey, WorldInputKey,
    };
    use proptest::prelude::*;
    use proptest::strategy::Union;

    #[test]
    fn vm_instruction_every_variant_constructible() {
        let instructions: Vec<VmInstruction> = vec![
            VmInstruction::Noop,
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::Move { dst: 0, src: 1 },
            VmInstruction::Add { dst: 0, a: 1, b: 2 },
            VmInstruction::Sub { dst: 0, a: 1, b: 2 },
            VmInstruction::Mul { dst: 0, a: 1, b: 2 },
            VmInstruction::Div { dst: 0, a: 1, b: 2 },
            VmInstruction::Min { dst: 0, a: 1, b: 2 },
            VmInstruction::Max { dst: 0, a: 1, b: 2 },
            VmInstruction::Abs { dst: 0, src: 1 },
            VmInstruction::Neg { dst: 0, src: 1 },
            VmInstruction::Clamp01 { dst: 0, src: 1 },
            VmInstruction::CmpGt { dst: 0, a: 1, b: 2 },
            VmInstruction::CmpLt { dst: 0, a: 1, b: 2 },
            VmInstruction::CmpEq {
                dst: 0,
                a: 1,
                b: 2,
                eps: 3,
            },
            VmInstruction::And { dst: 0, a: 1, b: 2 },
            VmInstruction::Or { dst: 0, a: 1, b: 2 },
            VmInstruction::Not { dst: 0, src: 1 },
            VmInstruction::ToI32 { dst: 0, src: 1 },
            VmInstruction::ToU8 { dst: 0, src: 1 },
            VmInstruction::ToBool { dst: 0, src: 1 },
            VmInstruction::JumpIfZero { cond: 0, offset: 2 },
            VmInstruction::Jump { offset: -1 },
            VmInstruction::ReadInput {
                dst: 0,
                ref_idx: 0,
                sub_idx: 0,
            },
            VmInstruction::WriteInternalPayload {
                slot_idx: 0,
                src: 1,
            },
            VmInstruction::WriteActionParam {
                field_idx: 0,
                src: 1,
            },
            VmInstruction::WriteRouteGate { slot: 0, src: 0 },
            VmInstruction::ReadActionQueueLength { dst: 0 },
            VmInstruction::ReadActionQueueType {
                index_src: 0,
                dst: 0,
            },
            VmInstruction::ReadActionQueueParam {
                index_src: 0,
                param_slot: 0,
                dst: 0,
            },
            VmInstruction::SetPriorityBid { src: 0 },
            VmInstruction::Halt,
            VmInstruction::LoadSlot {
                dst: 0,
                slot_reg: 1,
            },
            VmInstruction::StoreSlot {
                slot_reg: 0,
                src: 1,
            },
            VmInstruction::LoadSlotImm {
                dst: 0,
                slot_idx: 3,
            },
            VmInstruction::StoreSlotImm {
                slot_idx: 5,
                src: 1,
            },
            VmInstruction::LoadSlotPrev {
                dst: 0,
                slot_idx: 7,
            },
            VmInstruction::ClearSlot { slot_idx: 2 },
            VmInstruction::AddVote { sink: 0, src: 1 },
            VmInstruction::WriteSignal { channel: 3, src: 1 },
        ];
        assert_eq!(
            instructions.len(),
            VM_OPCODE_COUNT,
            "one instruction per opcode"
        );
    }

    #[test]
    fn vm_instruction_serde_roundtrip() {
        let instr = VmInstruction::CmpEq {
            dst: 0,
            a: 1,
            b: 2,
            eps: 3,
        };
        let json = serde_json::to_string(&instr).unwrap();
        let instr2: VmInstruction = serde_json::from_str(&json).unwrap();
        assert_eq!(instr, instr2);
    }

    fn nullary(instr: VmInstruction) -> BoxedStrategy<VmInstruction> {
        Just(instr).boxed()
    }

    fn unary(make: fn(u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        any::<u8>().prop_map(make).boxed()
    }

    fn binary(make: fn(u8, u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        (any::<u8>(), any::<u8>())
            .prop_map(move |(x, y)| make(x, y))
            .boxed()
    }

    fn ternary(make: fn(u8, u8, u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        (any::<u8>(), any::<u8>(), any::<u8>())
            .prop_map(move |(x, y, z)| make(x, y, z))
            .boxed()
    }

    /// One strategy per opcode, each with arbitrary operands.
    fn vm_opcode_strategies() -> Vec<BoxedStrategy<VmInstruction>> {
        use VmInstruction::*;
        vec![
            nullary(Noop),
            binary(|dst, const_idx| LoadConst { dst, const_idx }),
            binary(|dst, src| Move { dst, src }),
            ternary(|dst, a, b| Add { dst, a, b }),
            ternary(|dst, a, b| Sub { dst, a, b }),
            ternary(|dst, a, b| Mul { dst, a, b }),
            ternary(|dst, a, b| Div { dst, a, b }),
            ternary(|dst, a, b| Min { dst, a, b }),
            ternary(|dst, a, b| Max { dst, a, b }),
            binary(|dst, src| Abs { dst, src }),
            binary(|dst, src| Neg { dst, src }),
            binary(|dst, src| Clamp01 { dst, src }),
            ternary(|dst, a, b| CmpGt { dst, a, b }),
            ternary(|dst, a, b| CmpLt { dst, a, b }),
            (any::<u8>(), any::<u8>(), any::<u8>(), any::<u8>())
                .prop_map(|(dst, a, b, eps)| CmpEq { dst, a, b, eps })
                .boxed(),
            ternary(|dst, a, b| And { dst, a, b }),
            ternary(|dst, a, b| Or { dst, a, b }),
            binary(|dst, src| Not { dst, src }),
            binary(|dst, src| ToI32 { dst, src }),
            binary(|dst, src| ToU8 { dst, src }),
            binary(|dst, src| ToBool { dst, src }),
            (any::<u8>(), any::<i32>())
                .prop_map(|(cond, offset)| JumpIfZero { cond, offset })
                .boxed(),
            any::<i32>().prop_map(|offset| Jump { offset }).boxed(),
            (any::<u8>(), any::<u16>(), any::<u16>())
                .prop_map(|(dst, ref_idx, sub_idx)| ReadInput {
                    dst,
                    ref_idx,
                    sub_idx,
                })
                .boxed(),
            binary(|slot_idx, src| WriteInternalPayload { slot_idx, src }),
            binary(|field_idx, src| WriteActionParam { field_idx, src }),
            binary(|sink, src| AddVote { sink, src }),
            binary(|channel, src| WriteSignal { channel, src }),
            binary(|slot, src| WriteRouteGate { slot, src }),
            unary(|dst| ReadActionQueueLength { dst }),
            binary(|index_src, dst| ReadActionQueueType { index_src, dst }),
            ternary(|index_src, param_slot, dst| ReadActionQueueParam {
                index_src,
                param_slot,
                dst,
            }),
            unary(|src| SetPriorityBid { src }),
            nullary(Halt),
            binary(|dst, slot_reg| LoadSlot { dst, slot_reg }),
            binary(|slot_reg, src| StoreSlot { slot_reg, src }),
            binary(|dst, slot_idx| LoadSlotImm { dst, slot_idx }),
            binary(|slot_idx, src| StoreSlotImm { slot_idx, src }),
            binary(|dst, slot_idx| LoadSlotPrev { dst, slot_idx }),
            unary(|slot_idx| ClearSlot { slot_idx }),
        ]
    }

    /// Every opcode with arbitrary operands.
    fn any_vm_instruction() -> impl Strategy<Value = VmInstruction> {
        Union::new(vm_opcode_strategies())
    }

    /// The declared opcode count is the strategies' variant count: one
    /// strategy per opcode, each drawing its own variant.
    #[test]
    fn vm_opcode_count_matches_the_enumerated_variants() {
        use proptest::strategy::ValueTree;
        use proptest::test_runner::TestRunner;
        let mut runner = TestRunner::deterministic();
        let strategies = vm_opcode_strategies();
        let variants: std::collections::HashSet<_> = strategies
            .iter()
            .map(|strategy| {
                std::mem::discriminant(&strategy.new_tree(&mut runner).unwrap().current())
            })
            .collect();
        assert_eq!(strategies.len(), VM_OPCODE_COUNT);
        assert_eq!(variants.len(), VM_OPCODE_COUNT);
    }

    proptest! {
        /// Serde round-trip is the identity for every opcode and operand value.
        #[test]
        fn vm_instruction_serde_roundtrip_holds_for_any_opcode(instr in any_vm_instruction()) {
            let json = serde_json::to_string(&instr).unwrap();
            let decoded: VmInstruction = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(decoded, instr);
        }
    }

    #[test]
    fn creature_genome_find_node() {
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![
                NodeGenome::new(
                    NodeId::new(0),
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 1,
                        constants: vec![],
                        program: vec![VmInstruction::Halt],
                    }),
                    vec![],
                ),
                NodeGenome::new(
                    NodeId::new(1),
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 1,
                        constants: vec![],
                        program: vec![
                            VmInstruction::AddVote { sink: 0, src: 0 },
                            VmInstruction::Halt,
                        ],
                    }),
                    vec![],
                ),
            ],
            crate::creature::founder::default_founder_body(),
        );
        assert!(genome.find_node(NodeId::new(0)).is_some());
        assert!(genome.find_node(NodeId::new(1)).is_some());
        assert!(genome.find_node(NodeId::new(99)).is_none());
    }

    #[test]
    fn genome_size_empty_genome() {
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![],
            crate::creature::founder::default_founder_body(),
        );
        assert_eq!(genome.brain_units(), 0);
        assert_eq!(genome.genome_size(), BodyGenome::UNITS);
        assert_eq!(BodyGenome::UNITS, 7);
    }

    #[test]
    fn genome_size_single_vm_node() {
        // 1 node + 2 input_refs + 1 target + 3 program + 2 constants = 9
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![
                    InputReference::DynamicIntrospection(DynamicIntrospectionKey::EnergyCurrent),
                    InputReference::StaticIntrospection(StaticIntrospectionKey::AgeTicks),
                ],
                BackendDef::Vm(VmBackendDef {
                    register_count: 4,
                    constants: vec![1.0, 2.0],
                    program: vec![
                        VmInstruction::LoadConst {
                            dst: 0,
                            const_idx: 0,
                        },
                        VmInstruction::Add { dst: 0, a: 0, b: 1 },
                        VmInstruction::Halt,
                    ],
                }),
                vec![RouteTarget {
                    target_id: NodeId::new(1),
                    slot: 0,
                    gate_bias: 0.0,
                }],
            )],
            crate::creature::founder::default_founder_body(),
        );
        assert_eq!(genome.brain_units(), 9);
    }

    #[test]
    fn genome_size_single_graph_node() {
        use crate::genome::cgp::{
            CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource,
        };
        // 1 node + 1 input_ref + 0 targets + 2 compute_nodes + (1 + 2) compute edges = 7
        // (unwired sinks add 0)
        let mut cgp = CgpGraphBackendDef::new_with_fixed_outputs();
        cgp = cgp.with_compute_nodes(vec![
            ComputeNode::new(
                ComputeNodeKind::Add,
                vec![GraphEdge::new(
                    GraphSource::InputLeaf {
                        ref_idx: 0,
                        sub_idx: 0,
                    },
                    1.0,
                )],
            ),
            ComputeNode::new(
                ComputeNodeKind::Sigmoid,
                vec![
                    GraphEdge::new(GraphSource::ComputeNode(0), 0.5),
                    GraphEdge::new(
                        GraphSource::InputLeaf {
                            ref_idx: 0,
                            sub_idx: 0,
                        },
                        -0.3,
                    ),
                ],
            ),
        ]);
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![InputReference::World(WorldInputKey::FoodHere {
                    type_idx: crate::config::OrdinaryFoodTypeId::default(),
                })],
                BackendDef::Graph(cgp),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        assert_eq!(genome.brain_units(), 7);
    }

    #[test]
    fn genome_size_multi_node_mixed() {
        use crate::genome::cgp::{CgpGraphBackendDef, ComputeNode, ComputeNodeKind};
        // Node 0 (VM): 1 + 0 inputs + 1 target + 1 program + 0 constants = 3
        // Node 1 (Graph): 1 + 1 input + 0 targets + 1 compute_node + 0 edges = 3
        // Total = 6
        let mut cgp = CgpGraphBackendDef::new_with_fixed_outputs();
        cgp = cgp.with_compute_nodes(vec![ComputeNode::new(
            ComputeNodeKind::Constant(1.0),
            vec![],
        )]);
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![
                NodeGenome::new(
                    NodeId::new(0),
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 1,
                        constants: vec![],
                        program: vec![VmInstruction::Halt],
                    }),
                    vec![RouteTarget {
                        target_id: NodeId::new(1),
                        slot: 0,
                        gate_bias: 0.0,
                    }],
                ),
                NodeGenome::new(
                    NodeId::new(1),
                    vec![InputReference::World(WorldInputKey::FoodHere {
                        type_idx: crate::config::OrdinaryFoodTypeId::default(),
                    })],
                    BackendDef::Graph(cgp),
                    vec![],
                ),
            ],
            crate::creature::founder::default_founder_body(),
        );
        assert_eq!(genome.brain_units(), 6);
    }

    #[test]
    fn complexity_excludes_unreachable_mesh_nodes() {
        // Node 0 (entry) → Node 1. Node 2 is unreachable.
        // Node 0: VM with output instructions (functional)
        // Node 2: also has output instructions but is unreachable
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![
                NodeGenome::new(
                    NodeId::new(0),
                    vec![InputReference::World(WorldInputKey::FoodHere {
                        type_idx: crate::config::OrdinaryFoodTypeId::default(),
                    })],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 4,
                        constants: vec![],
                        program: vec![
                            VmInstruction::ReadInput {
                                dst: 0,
                                ref_idx: 0,
                                sub_idx: 0,
                            },
                            VmInstruction::WriteRouteGate { slot: 0, src: 0 },
                        ],
                    }),
                    vec![RouteTarget {
                        target_id: NodeId::new(1),
                        slot: 0,
                        gate_bias: 0.0,
                    }],
                ),
                NodeGenome::new(
                    NodeId::new(1),
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 4,
                        constants: vec![],
                        program: vec![
                            VmInstruction::AddVote { sink: 25, src: 0 },
                            VmInstruction::WriteActionParam {
                                field_idx: 0,
                                src: 0,
                            },
                        ],
                    }),
                    vec![],
                ),
                NodeGenome::new(
                    NodeId::new(2),
                    vec![InputReference::DynamicIntrospection(
                        DynamicIntrospectionKey::EnergyCurrent,
                    )],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 4,
                        constants: vec![],
                        program: vec![
                            VmInstruction::ReadInput {
                                dst: 0,
                                ref_idx: 0,
                                sub_idx: 0,
                            },
                            VmInstruction::AddVote { sink: 25, src: 0 },
                            VmInstruction::WriteActionParam {
                                field_idx: 0,
                                src: 0,
                            },
                        ],
                    }),
                    vec![],
                ),
            ],
            crate::creature::founder::default_founder_body(),
        );
        // Node 0: 1 + 1 target + 2 live instrs + 0 consts + 1 consumed ref = 5
        // Node 1: 1 + 0 targets + 2 live instrs + 0 consts + 0 refs = 3
        // Node 2: excluded (unreachable)
        assert_eq!(genome.complexity(), 8);
        // genome_size counts everything including Node 2
        assert_eq!(genome.brain_units(), 13);
        assert!(genome.complexity() < genome.brain_units());
    }

    #[test]
    fn complexity_equals_genome_size_when_fully_connected() {
        // All nodes reachable, all instructions live, all input_refs consumed
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![InputReference::World(WorldInputKey::FoodHere {
                    type_idx: crate::config::OrdinaryFoodTypeId::default(),
                })],
                BackendDef::Vm(VmBackendDef {
                    register_count: 4,
                    constants: vec![],
                    program: vec![
                        VmInstruction::ReadInput {
                            dst: 0,
                            ref_idx: 0,
                            sub_idx: 0,
                        },
                        VmInstruction::WriteRouteGate { slot: 0, src: 0 },
                    ],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        // Node: 1 + 0 targets + 2 live instrs + 0 consts + 1 consumed ref = 4
        // genome_size: 1 + 1 input_ref + 0 targets + 2 instrs + 0 consts = 4
        assert_eq!(genome.complexity(), genome.brain_units());
    }

    #[test]
    fn creature_genome_serde_roundtrip() {
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 2,
                    constants: vec![1.0, 2.0],
                    program: vec![
                        VmInstruction::Add { dst: 0, a: 1, b: 1 },
                        VmInstruction::Halt,
                    ],
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        let json = serde_json::to_string(&genome).unwrap();
        let genome2: CreatureGenome = serde_json::from_str(&json).unwrap();
        assert_eq!(genome, genome2);
    }

    /// A two-node genome with all three action-parameter fields wired by a
    /// Graph node and written by a VM node (T11.F27).
    fn all_param_fields_genome() -> CreatureGenome {
        use crate::contracts::votes::ActionParamField;
        use crate::genome::cgp::{CgpGraphBackendDef, GraphEdge, GraphSource, OutputSinkKind};
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        for (i, field) in ActionParamField::ALL.into_iter().enumerate() {
            let surface = graph.sink_surface(OutputSinkKind::ActionParam(field));
            graph.push_edge(
                surface,
                GraphEdge::new(
                    GraphSource::InputLeaf {
                        ref_idx: 0,
                        sub_idx: 0,
                    },
                    0.5 + i as f32,
                ),
            );
        }
        CreatureGenome::new(
            NodeId::new(0),
            vec![
                NodeGenome::new(
                    NodeId::new(0),
                    vec![InputReference::DynamicIntrospection(
                        DynamicIntrospectionKey::EnergyCurrent,
                    )],
                    BackendDef::Graph(graph),
                    vec![],
                ),
                NodeGenome::new(
                    NodeId::new(1),
                    vec![],
                    BackendDef::Vm(VmBackendDef {
                        register_count: 1,
                        constants: vec![0.25],
                        program: ActionParamField::ALL
                            .into_iter()
                            .map(|field| VmInstruction::WriteActionParam {
                                field_idx: field.index() as u8,
                                src: 0,
                            })
                            .collect(),
                    }),
                    vec![],
                ),
            ],
            crate::creature::founder::default_founder_body(),
        )
    }

    /// T11.F27 boundary: a current-format genome with every parameter field
    /// wired by both backends round-trips equal, in the new serialized shape.
    #[test]
    fn current_format_param_genome_round_trips() {
        let genome = all_param_fields_genome();
        let json = serde_json::to_string(&genome).unwrap();
        assert!(json.contains(r#"{"ActionParam":"EatFoodType"}"#), "{json}");
        assert!(json.contains(r#"{"WriteActionParam":{"field_idx":2,"src":0}}"#));
        assert_eq!(
            serde_json::from_str::<CreatureGenome>(&json).unwrap(),
            genome
        );
    }

    /// T11.F27 boundary: a pre-F27 genome carrying an old `ActionParam` sink
    /// or an old `WriteActionParam { slot_idx, .. }` fails to deserialize.
    #[test]
    fn pre_f27_param_shapes_are_rejected() {
        let json = serde_json::to_string(&all_param_fields_genome()).unwrap();
        for (new, old) in [
            (
                r#"{"ActionParam":"EatFoodType"}"#,
                r#"{"ActionParam":["Eat",0]}"#,
            ),
            (
                r#"{"ActionParam":"StealEffort"}"#,
                r#"{"ActionParam":["StealEnergy",1]}"#,
            ),
            (
                r#"{"WriteActionParam":{"field_idx":0,"src":0}}"#,
                r#"{"WriteActionParam":{"slot_idx":0,"src":0}}"#,
            ),
        ] {
            let old_json = json.replacen(new, old, 1);
            assert_ne!(old_json, json, "{new} present");
            assert!(
                serde_json::from_str::<CreatureGenome>(&old_json).is_err(),
                "{old} must be rejected"
            );
        }
    }

    /// T11.F27 boundary: a pre-F27 VM genome without `WriteActionParam`
    /// deserializes unchanged, because its meaning did not change.
    #[test]
    fn unaffected_pre_f27_vm_genome_deserializes() {
        let body =
            serde_json::to_string(&crate::creature::founder::default_founder_body()).unwrap();
        let pre_f27 = format!(
            r#"{{"entry_node_id":0,"nodes":[{{"node_id":0,"input_refs":[],
            "backend_def":{{"Vm":{{"register_count":2,"constants":[1.0,2.0],
            "program":[{{"Add":{{"dst":0,"a":1,"b":1}}}},{{"AddVote":{{"sink":0,"src":0}}}},"Halt"]}}}},
            "targets":[]}}],"body":{body}}}"#
        );
        let genome: CreatureGenome = serde_json::from_str(&pre_f27).unwrap();
        let BackendDef::Vm(ref vm) = genome.nodes[0].backend_def else {
            panic!("expected a VM node");
        };
        assert_eq!(
            vm.program,
            [
                VmInstruction::Add { dst: 0, a: 1, b: 1 },
                VmInstruction::AddVote { sink: 0, src: 0 },
                VmInstruction::Halt,
            ]
        );
        assert_eq!(vm.constants, [1.0, 2.0]);
    }

    #[test]
    fn plasticity_config_serde_roundtrip_with_modulation() {
        let cfg = Learning {
            rule: HebbianRule::Oja,
            learning_rate: 0.05,
            weight_clamp: 3.0,
            lamarckian: true,
            modulation: Some(RewardModulationConfig {
                reward_source: OutcomeChannel::EnergyDelta,
                trace_decay: 0.9,
            }),
            retention: 1.0,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let cfg2: Learning = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, cfg2);
    }

    #[test]
    fn plasticity_config_serde_roundtrip_without_modulation() {
        let cfg = Learning {
            rule: HebbianRule::Classic,
            learning_rate: 0.1,
            weight_clamp: 5.0,
            lamarckian: false,
            modulation: None,
            retention: 1.0,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        // modulation: None should be skipped in serialization
        assert!(!json.contains("modulation"));
        let cfg2: Learning = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, cfg2);
    }

    #[test]
    fn outcome_channel_serde_roundtrip() {
        let channels = [
            OutcomeChannel::EnergyDelta,
            OutcomeChannel::ActionSuccess,
            OutcomeChannel::DamageDelta,
            OutcomeChannel::OffspringSuccess,
        ];
        for ch in channels {
            let json = serde_json::to_string(&ch).unwrap();
            let ch2: OutcomeChannel = serde_json::from_str(&json).unwrap();
            assert_eq!(ch, ch2);
        }
    }

    #[test]
    fn reindex_input_refs_after_removal_graph() {
        // CGP Graph backend with InputLeaf edges at ref_idx 0 and 2; `Prune`
        // removes the unaddressed index 1:
        // - ref_idx 0 → unchanged
        // - ref_idx 2 → 1 (decremented)
        // - no edge is removed

        use crate::genome::cgp::{
            CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource,
        };
        let leaf = |ref_idx, sub_idx| GraphSource::InputLeaf { ref_idx, sub_idx };
        let cgp = CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(vec![
            ComputeNode::new(
                ComputeNodeKind::Add,
                vec![
                    GraphEdge::new(leaf(0, 0), 1.0),
                    GraphEdge::new(leaf(2, 3), 1.0),
                    GraphEdge::new(GraphSource::ComputeNode(0), 0.5),
                ],
            ),
        ]);
        let mut backend = BackendDef::Graph(cgp);
        backend.reindex_input_refs_after_removal(1);
        let BackendDef::Graph(g) = backend else {
            panic!("expected Graph");
        };
        let sources: Vec<GraphSource> = g.edges().map(GraphEdge::source).collect();
        assert_eq!(
            sources,
            vec![leaf(0, 0), leaf(1, 3), GraphSource::ComputeNode(0)]
        );
    }

    #[test]
    fn reindex_input_refs_after_removal_vm() {
        // VM backend with ReadInput instructions at ref_idx 0, 1, 2.
        // Remove input_ref at index 1.
        let mut backend = BackendDef::Vm(VmBackendDef {
            register_count: 4,
            constants: vec![],
            program: vec![
                VmInstruction::ReadInput {
                    dst: 0,
                    ref_idx: 0,
                    sub_idx: 0,
                },
                VmInstruction::ReadInput {
                    dst: 1,
                    ref_idx: 1,
                    sub_idx: 0,
                },
                VmInstruction::ReadInput {
                    dst: 2,
                    ref_idx: 2,
                    sub_idx: 5,
                },
                VmInstruction::Halt,
            ],
        });
        backend.reindex_input_refs_after_removal(1);
        if let BackendDef::Vm(ref vm) = backend {
            assert!(matches!(
                vm.program[0],
                VmInstruction::ReadInput {
                    ref_idx: 0,
                    sub_idx: 0,
                    ..
                }
            ));
            assert!(
                matches!(vm.program[1], VmInstruction::Noop),
                "orphaned ReadInput must become Noop, got {:?}",
                vm.program[1]
            );
            assert!(matches!(
                vm.program[2],
                VmInstruction::ReadInput {
                    ref_idx: 1,
                    sub_idx: 5,
                    ..
                }
            ));
            assert!(matches!(vm.program[3], VmInstruction::Halt));
        } else {
            panic!("expected VM");
        }
    }

    fn halting_node(id: u32, targets: &[u32]) -> NodeGenome {
        NodeGenome::new(
            NodeId::new(id),
            vec![InputReference::UpstreamSlot(0)],
            BackendDef::Vm(VmBackendDef {
                register_count: 1,
                constants: vec![],
                program: vec![VmInstruction::Halt],
            }),
            targets
                .iter()
                .enumerate()
                .map(|(slot, &target)| RouteTarget {
                    target_id: NodeId::new(target),
                    slot: slot as u8,
                    gate_bias: 0.0,
                })
                .collect(),
        )
    }

    /// `NodeMut` edits a node's contents in place: the node keeps its id
    /// and index and the list its length and order; `nodes_mut` visits the
    /// nodes in index order and `set_entry_node` alone moves the entry.
    #[test]
    fn a_node_handle_edits_contents_in_place_and_keeps_the_node_list() {
        let mut genome = CreatureGenome::new(
            NodeId::new(4),
            vec![halting_node(4, &[7]), halting_node(7, &[])],
            crate::creature::founder::default_founder_body(),
        );
        assert!(genome.node_mut(2).is_none());
        let mut node = genome.node_mut(1).expect("node 1");
        node.targets_mut().push(RouteTarget {
            target_id: NodeId::new(4),
            slot: 0,
            gate_bias: 0.5,
        });
        if let (refs, BackendDef::Vm(vm)) = node.backend_edit() {
            assert_eq!(refs, [InputReference::UpstreamSlot(0)]);
            vm.constants.push(2.0);
        }
        node.prune(0).expect("an unaddressed declaration");
        assert_eq!(node.node_id, NodeId::new(7));

        let ids: Vec<NodeId> = genome.nodes_mut().map(|node| node.node_id).collect();
        assert_eq!(ids, [NodeId::new(4), NodeId::new(7)]);
        let edited = &genome.nodes()[1];
        assert_eq!(edited.targets[0].target_id, NodeId::new(4));
        assert!(edited.input_refs().is_empty());
        assert!(matches!(edited.backend_def(), BackendDef::Vm(vm) if vm.constants == [2.0]));
        assert_eq!(genome.entry_node_id(), NodeId::new(4));
        genome.set_entry_node(NodeId::new(7));
        assert_eq!(genome.entry_node_id(), NodeId::new(7));
    }
}
