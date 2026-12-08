//! Genome analysis utilities: gene detection via backward/forward slicing.
//!
//! Pure analysis functions that identify functional gene boundaries within
//! VM programs and graph backends. Used by mutation operators, and available
//! for sexual reproduction, visualization, and selective reproduction.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;

use crate::contracts::{NodeId, SIGNAL_CHANNEL_COUNT};

use super::cgp_analysis;
use super::vm_isa::{OperandRole, OperandValue, VmEffect};
use super::{BackendDef, CreatureGenome, VmInstruction};

/// A detected functional gene: a set of indices within a backend array.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DetectedGene {
    /// Indices within the backend array (VM program or graph internal_nodes),
    /// in ascending order.
    pub indices: Vec<usize>,
}

// ── VM analysis helpers ─────────────────────────────────────────────────────

/// The instruction's declared [`OperandRole::RegisterWrite`] register, if any.
#[inline]
#[must_use]
pub fn vm_register_write(instr: &VmInstruction) -> Option<u8> {
    instr
        .operand(OperandRole::RegisterWrite)
        .and_then(OperandValue::as_u8)
}

/// Safe bit-shift: returns `1u32 << reg` if `reg < 32`, else `0`.
/// Prevents panics when raw field mutations produce out-of-range register indices.
#[inline]
pub fn vm_reg_bit(reg: u8) -> u32 {
    if reg < 32 {
        1u32 << reg
    } else {
        0
    }
}

/// Returns a `u32` bitmask of registers read by the instruction: its declared
/// [`OperandRole::RegisterRead`] and [`OperandRole::SlotRegister`] operands.
/// Bit `i` set means register `i` is read.
#[must_use]
pub fn vm_register_read_mask(instr: &VmInstruction) -> u32 {
    instr
        .operands()
        .into_iter()
        .filter(|(role, _)| role.reads_register())
        .filter_map(|(_, value)| value.as_u8())
        .fold(0, |mask, register| mask | vm_reg_bit(register))
}

/// Returns true if the instruction is an "output" (side-effecting write):
/// its declared effect is a write.
#[inline]
#[must_use]
pub fn vm_is_output_instruction(instr: &VmInstruction) -> bool {
    instr.effect().is_write()
}

/// The instruction that ends a dispatch when control flow reaches it: its
/// declared effect is terminal.
#[inline]
#[must_use]
pub fn vm_is_terminal_instruction(instr: &VmInstruction) -> bool {
    instr.effect() == VmEffect::Terminal
}

/// The program counter a jump at `pc` with `offset` lands on: `offset` is
/// signed relative to the instruction after the jump and wraps modulo
/// `program_len` (`rem_euclid`). The interpreter and the program edits'
/// jump-reference repair read this one definition.
#[inline]
#[must_use]
pub fn vm_jump_target(pc: usize, offset: i32, program_len: usize) -> usize {
    let provisional = pc as i64 + 1 + i64::from(offset);
    provisional.rem_euclid(program_len as i64) as usize
}

// ── VM slice functions ──────────────────────────────────────────────────────

/// Backward-slice from an anchor instruction (must be an output instruction).
///
/// Traces register dependencies backward through the program, collecting
/// all instructions that contribute to the anchor's inputs. Returns indices
/// in ascending order, capped at 32 instructions.
#[must_use]
pub fn vm_backward_slice(program: &[VmInstruction], anchor_idx: usize) -> Option<DetectedGene> {
    if anchor_idx >= program.len() || !vm_is_output_instruction(&program[anchor_idx]) {
        return None;
    }
    let mut needed: u32 = vm_register_read_mask(&program[anchor_idx]);
    let mut gene_indices = Vec::with_capacity(32);
    gene_indices.push(anchor_idx);
    for i in (0..anchor_idx).rev() {
        if let Some(dst) = vm_register_write(&program[i]) {
            if needed & vm_reg_bit(dst) != 0 {
                needed |= vm_register_read_mask(&program[i]);
                gene_indices.push(i);
                if gene_indices.len() >= 32 {
                    break;
                }
            }
        }
    }
    gene_indices.reverse();
    Some(DetectedGene {
        indices: gene_indices,
    })
}

/// Forward-slice from a seed instruction (must write a register).
///
/// Traces register dependencies forward through the program, collecting
/// all instructions that read from registers produced by the growing set.
/// Returns indices in ascending order, capped at 32 instructions.
#[must_use]
pub fn vm_forward_slice(program: &[VmInstruction], seed_idx: usize) -> Option<DetectedGene> {
    if seed_idx >= program.len() {
        return None;
    }
    let seed_dst = vm_register_write(&program[seed_idx])?;
    let mut produced: u32 = vm_reg_bit(seed_dst);
    let mut gene_indices = Vec::with_capacity(32);
    gene_indices.push(seed_idx);
    for (i, instr) in program.iter().enumerate().skip(seed_idx + 1) {
        if vm_register_read_mask(instr) & produced != 0 {
            if let Some(dst) = vm_register_write(instr) {
                produced |= vm_reg_bit(dst);
            }
            gene_indices.push(i);
            if gene_indices.len() >= 32 {
                break;
            }
        }
    }
    Some(DetectedGene {
        indices: gene_indices,
    })
}

/// The reachable mesh nodes that lie on a cycle: every node the mesh can
/// route from `entry_node_id` that can route back to itself through one or
/// more targets (a self-target counts). Dangling targets and cycles the entry
/// never reaches are excluded (T19.F02).
#[must_use]
pub fn mesh_cycle_nodes(genome: &CreatureGenome) -> BTreeSet<NodeId> {
    let find_idx = |node_id| genome.nodes.iter().position(|n| n.node_id == node_id);
    let reachable_targets = |idx: usize| {
        genome.nodes[idx]
            .targets
            .iter()
            .filter_map(|target| find_idx(target.target_id))
    };
    mesh_reachable_nodes(genome)
        .into_iter()
        .filter(|&origin| {
            let mut seen = vec![false; genome.nodes.len()];
            let mut queue: VecDeque<usize> = reachable_targets(origin).collect();
            while let Some(idx) = queue.pop_front() {
                if idx == origin {
                    return true;
                }
                if !seen[idx] {
                    seen[idx] = true;
                    queue.extend(reachable_targets(idx));
                }
            }
            false
        })
        .map(|idx| genome.nodes[idx].node_id)
        .collect()
}

// ── Mesh reachability analysis ──────────────────────────────────────────────

/// BFS from `entry_node_id` following all targets, returning sorted
/// indices into `genome.nodes` for reachable nodes.
///
/// Identifies which mesh nodes are "live" vs unreachable "junk DNA".
#[must_use]
pub fn mesh_reachable_nodes(genome: &CreatureGenome) -> Vec<usize> {
    // Build index: node_id -> position in genome.nodes
    let find_idx = |node_id| genome.nodes.iter().position(|n| n.node_id == node_id);

    let entry_idx = match find_idx(genome.entry_node_id) {
        Some(idx) => idx,
        None => return vec![],
    };

    let mut visited = vec![false; genome.nodes.len()];
    visited[entry_idx] = true;
    let mut queue = VecDeque::new();
    queue.push_back(entry_idx);

    while let Some(idx) = queue.pop_front() {
        for target in &genome.nodes[idx].targets {
            if let Some(target_idx) = find_idx(target.target_id) {
                if !visited[target_idx] {
                    visited[target_idx] = true;
                    queue.push_back(target_idx);
                }
            }
        }
    }

    visited
        .iter()
        .enumerate()
        .filter(|(_, &v)| v)
        .map(|(i, _)| i)
        .collect()
}

/// Backward-slice from an anchor node at the mesh level.
///
/// Finds all nodes whose `targets` transitively reach the anchor node
/// (the "feeding pipeline"). Always includes the anchor itself. Returns
/// sorted indices capped at `max_size`.
#[must_use]
pub fn mesh_backward_slice(
    genome: &CreatureGenome,
    anchor_idx: usize,
    max_size: usize,
) -> Option<DetectedGene> {
    if anchor_idx >= genome.nodes.len() {
        return None;
    }

    // Pre-build node_id -> index map for O(1) lookups
    let node_id_to_idx: HashMap<NodeId, usize> = genome
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node_id, i))
        .collect();

    let mut included = vec![false; genome.nodes.len()];
    included[anchor_idx] = true;
    let mut count = 1usize;

    // Fixpoint: find nodes whose targets contain any included node's node_id
    loop {
        let mut changed = false;
        for (i, node) in genome.nodes.iter().enumerate() {
            if included[i] || count >= max_size {
                continue;
            }
            let targets_included = node.targets.iter().any(|target| {
                node_id_to_idx
                    .get(&target.target_id)
                    .is_some_and(|&j| included[j])
            });
            if targets_included {
                included[i] = true;
                count += 1;
                changed = true;
                if count >= max_size {
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let indices: Vec<usize> = included
        .iter()
        .enumerate()
        .filter(|(_, &inc)| inc)
        .map(|(i, _)| i)
        .collect();
    Some(DetectedGene { indices })
}

/// Forward-slice from a seed node at the mesh level.
///
/// BFS forward from the seed through `targets` edges, collecting the
/// downstream subtree. Always includes the seed itself. Returns sorted
/// indices capped at `max_size`.
#[must_use]
pub fn mesh_forward_slice(
    genome: &CreatureGenome,
    seed_idx: usize,
    max_size: usize,
) -> Option<DetectedGene> {
    if seed_idx >= genome.nodes.len() {
        return None;
    }

    let node_id_to_idx: HashMap<NodeId, usize> = genome
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node_id, i))
        .collect();

    let mut visited = vec![false; genome.nodes.len()];
    visited[seed_idx] = true;
    let mut queue = VecDeque::new();
    queue.push_back(seed_idx);
    let mut count = 1usize;

    while let Some(idx) = queue.pop_front() {
        for target in &genome.nodes[idx].targets {
            if count >= max_size {
                break;
            }
            if let Some(&target_idx) = node_id_to_idx.get(&target.target_id) {
                if !visited[target_idx] {
                    visited[target_idx] = true;
                    queue.push_back(target_idx);
                    count += 1;
                }
            }
        }
        if count >= max_size {
            break;
        }
    }

    let indices: Vec<usize> = visited
        .iter()
        .enumerate()
        .filter(|(_, &v)| v)
        .map(|(i, _)| i)
        .collect();
    Some(DetectedGene { indices })
}

// ── Functional complexity ───────────────────────────────────────────────────

/// Reachability-aware functional complexity: only reachable mesh nodes
/// and live backend components contribute to the score.
///
/// For each reachable node, counts:
/// - The node itself (+1)
/// - Targets on the node
/// - Live backend components (instructions/nodes reached by backward slicing
///   from output instructions/nodes)
/// - Constants referenced by live instructions (VM only)
/// - Input refs consumed by live backend components
#[must_use]
pub fn functional_complexity(genome: &CreatureGenome) -> u32 {
    let node_id_to_idx: HashMap<NodeId, usize> = genome
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.node_id, i))
        .collect();

    let entry_idx = match node_id_to_idx.get(&genome.entry_node_id) {
        Some(&idx) => idx,
        None => return 0,
    };

    // BFS to find reachable mesh nodes
    let mut reachable = vec![false; genome.nodes.len()];
    reachable[entry_idx] = true;
    let mut queue = VecDeque::with_capacity(genome.nodes.len());
    queue.push_back(entry_idx);

    while let Some(idx) = queue.pop_front() {
        for target in &genome.nodes[idx].targets {
            if let Some(&target_idx) = node_id_to_idx.get(&target.target_id) {
                if !reachable[target_idx] {
                    reachable[target_idx] = true;
                    queue.push_back(target_idx);
                }
            }
        }
    }

    // Score each reachable node
    let mut score: u32 = 0;

    for (i, node) in genome.nodes.iter().enumerate() {
        if !reachable[i] {
            continue;
        }

        score += 1; // node itself
        score += node.targets.len() as u32;

        match &node.backend_def {
            BackendDef::Vm(vm) => {
                // Union backward slices from all output instructions
                let mut live = HashSet::new();
                for (idx, instr) in vm.program.iter().enumerate() {
                    if vm_is_output_instruction(instr) {
                        if let Some(gene) = vm_backward_slice(&vm.program, idx) {
                            live.extend(gene.indices);
                        }
                    }
                }

                score += live.len() as u32;

                // Count unique constants and consumed input_refs from live set
                let mut live_consts = HashSet::new();
                let mut consumed_refs = HashSet::new();
                for &idx in &live {
                    let instruction = &vm.program[idx];
                    live_consts.extend(
                        instruction
                            .operand(OperandRole::Constant)
                            .and_then(OperandValue::as_u8),
                    );
                    consumed_refs.extend(
                        instruction
                            .operand(OperandRole::InputReference)
                            .and_then(OperandValue::as_u16),
                    );
                }
                score += live_consts.len() as u32;
                score += consumed_refs.len() as u32;
            }
            BackendDef::Graph(graph) => {
                score += cgp_analysis::cgp_functional_complexity(graph);
            }
        }
    }

    score
}

// ── Signal writers (T27.F02) ────────────────────────────────────────────────

/// The signal channels `genome` writes on its `reachable` node indices, by
/// channel: a wired `WriteSignal(c)` sink of a Graph node, or a `WriteSignal`
/// of a VM program whose [`VmInstruction::signal_channel`] is `c`.
#[must_use]
pub fn signal_channels_written(
    genome: &CreatureGenome,
    reachable: &[usize],
) -> [bool; SIGNAL_CHANNEL_COUNT] {
    let mut written = [false; SIGNAL_CHANNEL_COUNT];
    for &index in reachable {
        match genome.nodes()[index].backend_def() {
            BackendDef::Vm(vm) => {
                for channel in vm.program.iter().filter_map(VmInstruction::signal_channel) {
                    written[channel] = true;
                }
            }
            BackendDef::Graph(def) => {
                for sink in def.output_sinks() {
                    if let super::cgp::OutputSinkKind::WriteSignal(channel) = sink.kind {
                        written[usize::from(channel)] |= !sink.inputs.is_empty();
                    }
                }
            }
        }
    }
    written
}

#[cfg(test)]
#[path = "tests/analysis_tests.rs"]
mod tests;
