use rand::Rng;

use crate::config::MutationConfig;
use crate::contracts::votes::{ACTION_PARAM_FIELD_COUNT, VOTE_SINK_COUNT};
use crate::contracts::{MAX_GATE_SLOTS, SIGNAL_CHANNEL_COUNT};
use crate::genome::analysis::{
    vm_backward_slice, vm_forward_slice, vm_is_output_instruction, vm_is_terminal_instruction,
    vm_register_write,
};
use crate::genome::vm_edit::{
    insert_new_instruction_with_reference_repair, splice_program_with_reference_repair,
    RegisterResize, SpliceInstruction,
};
use crate::genome::{BackendDef, CreatureGenome, VmInstruction, VM_OPCODE_COUNT};
use crate::mutation::event::MutationSkipReason;

/// Nudge one constant of the node's VM pool by a share of its scale.
///
/// T11.F23: the constant `c` moves by `u * max(|c|, 1)` with `u` drawn
/// uniformly from `[-0.1, 0.1]`, the graph parameter step. A unit-scale
/// constant moves as a graph parameter does, a raw-scale constant moves by
/// at most a tenth of its magnitude; the step may cross zero and is never
/// clamped. The index draw then the `u` draw are the operator's only draws.
/// An empty pool gains one constant drawn from `[-1, 1]`.
pub(super) fn apply_constant_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.constants.is_empty() {
            vm.constants.push(rng.gen_range(-1.0f32..=1.0));
        } else {
            let idx = rng.gen_range(0..vm.constants.len());
            let constant = &mut vm.constants[idx];
            *constant += rng.gen_range(-0.1f32..=0.1) * constant.abs().max(1.0);
        }
    }
    Ok(())
}

pub(super) fn apply_register_count_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        // The direction is drawn only among the feasible ones, so a def with
        // either move available never skips here.
        let grow = match vm.register_count_moves() {
            (true, true) => rng.gen_bool(0.5),
            (true, false) => true,
            (false, true) => false,
            (false, false) => return Err(MutationSkipReason::NoApplicableTarget),
        };
        let resize = if grow {
            RegisterResize::Grow
        } else {
            RegisterResize::Shrink
        };
        vm.resize_registers(resize)?;
    }
    Ok(())
}

/// Generate a random VM instruction with contextually valid field values.
///
/// All register indices are bounded by `register_count`, constant indices by `constants_len`,
/// and input indices by `input_refs_len`. Zero-length parameters are clamped to produce
/// index 0 (safe — the VM treats out-of-range as a soft default).
#[allow(
    clippy::too_many_lines,
    reason = "one match arm per opcode in the catalog; the uniform draw \
              over the catalog is the whole function"
)]
pub(crate) fn random_vm_instruction(
    rng: &mut impl Rng,
    register_count: u8,
    constants_len: usize,
    input_refs_len: usize,
) -> VmInstruction {
    // Inline helpers to avoid closure borrow conflicts on `rng`.
    let rc = register_count.max(1);
    let cl = constants_len.clamp(1, 255) as u8;
    let il = input_refs_len.clamp(1, 255) as u8;

    // Drawn as `u8`: the draw type fixes the random stream.
    const OPCODE_DRAW: u8 = {
        assert!(VM_OPCODE_COUNT <= u8::MAX as usize);
        VM_OPCODE_COUNT as u8
    };
    match rng.gen_range(0..OPCODE_DRAW) {
        0 => VmInstruction::Noop,
        1 => VmInstruction::LoadConst {
            dst: rng.gen_range(0..rc),
            const_idx: rng.gen_range(0..cl),
        },
        2 => VmInstruction::Move {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        3 => VmInstruction::Add {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        4 => VmInstruction::Sub {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        5 => VmInstruction::Mul {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        6 => VmInstruction::Div {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        7 => VmInstruction::Min {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        8 => VmInstruction::Max {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        9 => VmInstruction::Abs {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        10 => VmInstruction::Neg {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        11 => VmInstruction::Clamp01 {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        12 => VmInstruction::CmpGt {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        13 => VmInstruction::CmpLt {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        14 => VmInstruction::CmpEq {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
            eps: rng.gen_range(0..rc),
        },
        15 => VmInstruction::And {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        16 => VmInstruction::Or {
            dst: rng.gen_range(0..rc),
            a: rng.gen_range(0..rc),
            b: rng.gen_range(0..rc),
        },
        17 => VmInstruction::Not {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        18 => VmInstruction::ToI32 {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        19 => VmInstruction::ToU8 {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        20 => VmInstruction::ToBool {
            dst: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        21 => VmInstruction::JumpIfZero {
            cond: rng.gen_range(0..rc),
            offset: rng.gen_range(-16i32..=16),
        },
        22 => VmInstruction::Jump {
            offset: rng.gen_range(-16i32..=16),
        },
        23 => VmInstruction::ReadInput {
            dst: rng.gen_range(0..rc),
            ref_idx: rng.gen_range(0..il) as u16,
            sub_idx: 0,
        },
        24 => VmInstruction::WriteInternalPayload {
            slot_idx: rng.gen_range(0u8..8),
            src: rng.gen_range(0..rc),
        },
        // One `ActionParamField` position (T11.F27), the single `usize` draw
        // T11.F25 made.
        25 => VmInstruction::WriteActionParam {
            field_idx: rng.gen_range(0..ACTION_PARAM_FIELD_COUNT) as u8,
            src: rng.gen_range(0..rc),
        },
        26 => VmInstruction::WriteRouteGate {
            slot: rng.gen_range(0..MAX_GATE_SLOTS as u8),
            src: rng.gen_range(0..rc),
        },
        27 => VmInstruction::ReadActionQueueLength {
            dst: rng.gen_range(0..rc),
        },
        28 => VmInstruction::ReadActionQueueType {
            index_src: rng.gen_range(0..rc),
            dst: rng.gen_range(0..rc),
        },
        29 => VmInstruction::ReadActionQueueParam {
            index_src: rng.gen_range(0..rc),
            // Only the queue-parameter slots that can carry a value (T11.F27).
            param_slot: rng.gen_range(0..2),
            dst: rng.gen_range(0..rc),
        },
        30 => VmInstruction::Halt,
        31 => VmInstruction::LoadSlot {
            dst: rng.gen_range(0..rc),
            slot_reg: rng.gen_range(0..rc),
        },
        32 => VmInstruction::StoreSlot {
            slot_reg: rng.gen_range(0..rc),
            src: rng.gen_range(0..rc),
        },
        33 => VmInstruction::LoadSlotImm {
            dst: rng.gen_range(0..rc),
            slot_idx: rng.gen_range(0..16),
        },
        34 => VmInstruction::StoreSlotImm {
            slot_idx: rng.gen_range(0..16),
            src: rng.gen_range(0..rc),
        },
        35 => VmInstruction::SetPriorityBid {
            src: rng.gen_range(0..rc),
        },
        36 => VmInstruction::LoadSlotPrev {
            dst: rng.gen_range(0..rc),
            slot_idx: rng.gen_range(0..16),
        },
        37 => VmInstruction::ClearSlot {
            slot_idx: rng.gen_range(0..16),
        },
        // The vote catalog (T19.F04): every sink is drawable.
        38 => VmInstruction::AddVote {
            sink: rng.gen_range(0..VOTE_SINK_COUNT as u8),
            src: rng.gen_range(0..rc),
        },
        // A held signal (T27.F02): every channel is drawable.
        39 => VmInstruction::WriteSignal {
            channel: rng.gen_range(0..SIGNAL_CHANNEL_COUNT as u8),
            src: rng.gen_range(0..rc),
        },
        _ => unreachable!("the draw is below the opcode count"),
    }
}

fn nudge_u8(value: &mut u8, rng: &mut impl Rng) {
    *value = match *value {
        0 => 1,
        u8::MAX => u8::MAX - 1,
        _ if rng.gen_bool(0.5) => value.saturating_add(1),
        _ => value.saturating_sub(1),
    };
}

fn nudge_u16(value: &mut u16, rng: &mut impl Rng) {
    *value = match *value {
        0 => 1,
        u16::MAX => u16::MAX - 1,
        _ if rng.gen_bool(0.5) => value.saturating_add(1),
        _ => value.saturating_sub(1),
    };
}

fn nudge_i32(value: &mut i32, rng: &mut impl Rng) {
    *value = match *value {
        i32::MIN => i32::MIN + 1,
        i32::MAX => i32::MAX - 1,
        _ if rng.gen_bool(0.5) => value.saturating_add(1),
        _ => value.saturating_sub(1),
    };
}

fn nudge_one_u8(fields: &mut [&mut u8], rng: &mut impl Rng) {
    let selected = rng.gen_range(0..fields.len());
    nudge_u8(fields[selected], rng);
}

pub(crate) fn mutate_one_instruction_field(
    instruction: &mut VmInstruction,
    rng: &mut impl Rng,
) -> bool {
    match instruction {
        VmInstruction::Noop | VmInstruction::Halt => false,
        VmInstruction::LoadConst { dst, const_idx } => {
            nudge_one_u8(&mut [dst, const_idx], rng);
            true
        }
        VmInstruction::Move { dst, src }
        | VmInstruction::Abs { dst, src }
        | VmInstruction::Neg { dst, src }
        | VmInstruction::Clamp01 { dst, src }
        | VmInstruction::Not { dst, src }
        | VmInstruction::ToI32 { dst, src }
        | VmInstruction::ToU8 { dst, src }
        | VmInstruction::ToBool { dst, src }
        | VmInstruction::ReadActionQueueType {
            index_src: dst,
            dst: src,
        } => {
            nudge_one_u8(&mut [dst, src], rng);
            true
        }
        VmInstruction::Add { dst, a, b }
        | VmInstruction::Sub { dst, a, b }
        | VmInstruction::Mul { dst, a, b }
        | VmInstruction::Div { dst, a, b }
        | VmInstruction::Min { dst, a, b }
        | VmInstruction::Max { dst, a, b }
        | VmInstruction::CmpGt { dst, a, b }
        | VmInstruction::CmpLt { dst, a, b }
        | VmInstruction::And { dst, a, b }
        | VmInstruction::Or { dst, a, b } => {
            nudge_one_u8(&mut [dst, a, b], rng);
            true
        }
        VmInstruction::CmpEq { dst, a, b, eps } => {
            nudge_one_u8(&mut [dst, a, b, eps], rng);
            true
        }
        VmInstruction::JumpIfZero { cond, offset } => {
            if rng.gen_bool(0.5) {
                nudge_u8(cond, rng);
            } else {
                nudge_i32(offset, rng);
            }
            true
        }
        VmInstruction::Jump { offset } => {
            nudge_i32(offset, rng);
            true
        }
        VmInstruction::ReadInput {
            dst,
            ref_idx,
            sub_idx,
        } => {
            match rng.gen_range(0..3) {
                0 => nudge_u8(dst, rng),
                1 => nudge_u16(ref_idx, rng),
                _ => nudge_u16(sub_idx, rng),
            }
            true
        }
        VmInstruction::WriteInternalPayload { slot_idx, src }
        | VmInstruction::WriteActionParam {
            field_idx: slot_idx,
            src,
        }
        | VmInstruction::AddVote {
            sink: slot_idx,
            src,
        } => {
            nudge_one_u8(&mut [slot_idx, src], rng);
            true
        }
        VmInstruction::WriteRouteGate { slot, src } => {
            nudge_one_u8(&mut [slot, src], rng);
            true
        }
        VmInstruction::SetPriorityBid { src: action_type }
        | VmInstruction::ReadActionQueueLength { dst: action_type }
        | VmInstruction::ClearSlot {
            slot_idx: action_type,
        } => {
            nudge_u8(action_type, rng);
            true
        }
        VmInstruction::ReadActionQueueParam {
            index_src,
            param_slot,
            dst,
        } => {
            nudge_one_u8(&mut [index_src, param_slot, dst], rng);
            true
        }
        VmInstruction::LoadSlot { dst, slot_reg } => {
            nudge_one_u8(&mut [dst, slot_reg], rng);
            true
        }
        VmInstruction::StoreSlot { slot_reg, src } => {
            nudge_one_u8(&mut [slot_reg, src], rng);
            true
        }
        VmInstruction::LoadSlotImm { dst, slot_idx }
        | VmInstruction::LoadSlotPrev { dst, slot_idx } => {
            nudge_one_u8(&mut [dst, slot_idx], rng);
            true
        }
        VmInstruction::StoreSlotImm { slot_idx, src }
        | VmInstruction::WriteSignal {
            channel: slot_idx,
            src,
        } => {
            nudge_one_u8(&mut [slot_idx, src], rng);
            true
        }
    }
}

pub(super) fn apply_instruction_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    // Extract context values before entering mutable borrow on the node
    // (own-borrow-over-clone: avoid conflicting borrows on the node).
    let (register_count, constants_len, input_refs_len) = {
        let node = &genome.nodes()[node_idx];
        let (rc, cl) = if let BackendDef::Vm(ref vm) = node.backend_def() {
            (vm.register_count, vm.constants.len())
        } else {
            return Ok(());
        };
        (rc, cl, node.input_refs().len())
    };

    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.is_empty() {
            // Edge case: empty program — insert a random instruction.
            insert_new_instruction_with_reference_repair(
                &mut vm.program,
                0,
                random_vm_instruction(rng, register_count, constants_len, input_refs_len),
            )?;
            return Ok(());
        }

        // Choose: insert (0), replace (1), delete (2).
        let choice = rng.gen_range(0u8..3);
        match choice {
            0 => {
                // Insert: push a random instruction at a random position.
                let pos = rng.gen_range(0..=vm.program.len());
                let instr =
                    random_vm_instruction(rng, register_count, constants_len, input_refs_len);
                insert_new_instruction_with_reference_repair(&mut vm.program, pos, instr)?;
            }
            1 => {
                // Replace: replace a random instruction with a random one.
                let idx = rng.gen_range(0..vm.program.len());
                splice_program_with_reference_repair(
                    &mut vm.program,
                    idx..idx + 1,
                    vec![SpliceInstruction {
                        instruction: random_vm_instruction(
                            rng,
                            register_count,
                            constants_len,
                            input_refs_len,
                        ),
                        source_index: None,
                    }],
                )?;
            }
            _ => {
                // Delete: remove a random instruction, keep at least 1.
                if vm.program.len() > 1 {
                    let idx = rng.gen_range(0..vm.program.len());
                    splice_program_with_reference_repair(&mut vm.program, idx..idx + 1, vec![])?;
                } else {
                    // Single instruction — replace with random rather than emptying the program.
                    splice_program_with_reference_repair(
                        &mut vm.program,
                        0..1,
                        vec![SpliceInstruction {
                            instruction: random_vm_instruction(
                                rng,
                                register_count,
                                constants_len,
                                input_refs_len,
                            ),
                            source_index: None,
                        }],
                    )?;
                }
            }
        }
    }
    Ok(())
}

pub(super) fn apply_delete_instruction(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.len() <= 1 {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let idx = rng.gen_range(0..vm.program.len());
        splice_program_with_reference_repair(&mut vm.program, idx..idx + 1, vec![])?;
    }
    Ok(())
}

pub(super) fn apply_instruction_raw_field_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
    _config: &MutationConfig,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    let BackendDef::Vm(vm) = node.backend_edit().1 else {
        return Ok(());
    };
    let eligible: Vec<usize> = vm
        .program
        .iter()
        .enumerate()
        .filter(|(_, instruction)| has_mutable_field(instruction))
        .map(|(index, _)| index)
        .collect();
    let index = *eligible
        .get(rng.gen_range(0..eligible.len().max(1)))
        .ok_or(MutationSkipReason::NoApplicableTarget)?;
    if mutate_one_instruction_field(&mut vm.program[index], rng) {
        Ok(())
    } else {
        Err(MutationSkipReason::NoApplicableTarget)
    }
}

/// Whether `mutate_one_instruction_field` has a field to nudge on this
/// instruction: the four field-less instructions have none. The eligible
/// set `apply_instruction_raw_field_mutation` draws from and the
/// `VmInstructionRawFieldMutation` applicability predicate share it.
pub(super) fn has_mutable_field(instruction: &VmInstruction) -> bool {
    !matches!(instruction, VmInstruction::Noop | VmInstruction::Halt)
}

// ── VM Copy Operators ──

pub(super) fn apply_copy_instruction_block(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let block_size = rng.gen_range(2..=32).min(vm.program.len());
        let source_start = rng.gen_range(0..=vm.program.len() - block_size);
        vm.copy_to_dormant_tail(source_start..source_start + block_size)?;
    }
    Ok(())
}

pub(super) fn apply_copy_instruction_block_remapped(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let register_count = if let BackendDef::Vm(ref vm) = genome.nodes()[node_idx].backend_def() {
        vm.register_count
    } else {
        return Ok(());
    };

    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let block_size = rng.gen_range(2..=32).min(vm.program.len());
        let source_start = rng.gen_range(0..=vm.program.len() - block_size);
        let reg_offset = rng.gen_range(1..register_count.max(2));
        let insert_at = rng.gen_range(0..=vm.program.len());
        vm.copy_block_remapped(
            source_start..source_start + block_size,
            reg_offset,
            insert_at,
        )?;
    }
    Ok(())
}

pub(super) fn apply_copy_constant_block(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.constants.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let block_size = rng.gen_range(1..=16).min(vm.constants.len());
        let source_start = rng.gen_range(0..=vm.constants.len() - block_size);
        let block: Vec<f32> = vm.constants[source_start..source_start + block_size].to_vec();
        // Append-only: inserting mid-pool would invalidate existing const_idx references.
        vm.constants.extend_from_slice(&block);
    }
    Ok(())
}

/// Draw a slice anchor uniformly among the instructions `is_anchor` accepts,
/// in index order (G15): no candidate skips without a draw.
pub(super) fn draw_anchor(
    program: &[VmInstruction],
    is_anchor: impl Fn(&VmInstruction) -> bool,
    rng: &mut impl Rng,
) -> Result<usize, MutationSkipReason> {
    let candidates: Vec<usize> = program
        .iter()
        .enumerate()
        .filter(|(_, instr)| is_anchor(instr))
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    Ok(candidates[rng.gen_range(0..candidates.len())])
}

pub(super) fn apply_copy_gene_backward_slice(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let anchor = draw_anchor(&vm.program, vm_is_output_instruction, rng)?;
        let gene =
            vm_backward_slice(&vm.program, anchor).ok_or(MutationSkipReason::NoApplicableTarget)?;
        vm.copy_to_dormant_tail(gene.indices)?;
    }
    Ok(())
}

pub(super) fn apply_copy_gene_forward_slice(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        if vm.program.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let seed = draw_anchor(&vm.program, |instr| vm_register_write(instr).is_some(), rng)?;
        let gene =
            vm_forward_slice(&vm.program, seed).ok_or(MutationSkipReason::NoApplicableTarget)?;
        vm.copy_to_dormant_tail(gene.indices)?;
    }
    Ok(())
}

// ── Slot Motif Operators ──

pub(super) fn apply_insert_read_store_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let input_refs_len = genome.nodes()[node_idx].input_refs().len();
    if input_refs_len == 0 {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        let rc = vm.register_count.max(1);
        let il = input_refs_len.min(255) as u16;
        let dst = rng.gen_range(0..rc);
        let slot_idx = rng.gen_range(0u8..16);
        let pair = [
            VmInstruction::ReadInput {
                dst,
                ref_idx: rng.gen_range(0..il),
                sub_idx: 0,
            },
            VmInstruction::StoreSlotImm { slot_idx, src: dst },
        ];
        let pos = rng.gen_range(0..=vm.program.len());
        for (offset, instruction) in pair.into_iter().enumerate() {
            insert_new_instruction_with_reference_repair(
                &mut vm.program,
                pos + offset,
                instruction,
            )?;
        }
    }
    Ok(())
}

pub(super) fn apply_insert_read_bid_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let input_refs_len = genome.nodes()[node_idx].input_refs().len();
    if input_refs_len == 0 {
        return Err(MutationSkipReason::NoApplicableTarget);
    }

    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        let rc = vm.register_count.max(1);
        let il = input_refs_len.min(255) as u16;
        let dst = rng.gen_range(0..rc);
        let pair = [
            VmInstruction::ReadInput {
                dst,
                ref_idx: rng.gen_range(0..il),
                sub_idx: 0,
            },
            VmInstruction::SetPriorityBid { src: dst },
        ];

        let terminal_positions: Vec<usize> = vm
            .program
            .iter()
            .enumerate()
            .filter(|(_, instr)| vm_is_terminal_instruction(instr))
            .map(|(idx, _)| idx)
            .collect();

        let pos = if terminal_positions.is_empty() {
            rng.gen_range(0..=vm.program.len())
        } else {
            terminal_positions[rng.gen_range(0..terminal_positions.len())]
        };

        for (offset, instruction) in pair.into_iter().enumerate() {
            insert_new_instruction_with_reference_repair(
                &mut vm.program,
                pos + offset,
                instruction,
            )?;
        }
    }
    Ok(())
}

pub(super) fn apply_insert_load_compare_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        let rc = vm.register_count.max(1);
        let load_dst = rng.gen_range(0..rc);
        let slot_idx = rng.gen_range(0u8..16);
        let cmp_dst = rng.gen_range(0..rc);
        let cmp_b = rng.gen_range(0..rc);
        let pair = [
            VmInstruction::LoadSlotImm {
                dst: load_dst,
                slot_idx,
            },
            VmInstruction::CmpGt {
                dst: cmp_dst,
                a: load_dst,
                b: cmp_b,
            },
        ];
        let pos = rng.gen_range(0..=vm.program.len());
        for (offset, instruction) in pair.into_iter().enumerate() {
            insert_new_instruction_with_reference_repair(
                &mut vm.program,
                pos + offset,
                instruction,
            )?;
        }
    }
    Ok(())
}

pub(super) fn apply_mutate_slot_address(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        let slot_indices: Vec<usize> = vm
            .program
            .iter()
            .enumerate()
            .filter(|(_, instr)| is_slot_instruction(instr))
            .map(|(i, _)| i)
            .collect();
        if slot_indices.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let idx = slot_indices[rng.gen_range(0..slot_indices.len())];
        mutate_slot_idx_field(&mut vm.program[idx], rng);
    }
    Ok(())
}

pub(super) fn apply_mutate_paired_slot_address(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let mut node = genome
        .node_mut(node_idx)
        .expect("node_idx is a genome node");
    if let BackendDef::Vm(vm) = node.backend_edit().1 {
        let eligible = paired_slot_groups(&vm.program);
        if eligible.is_empty() {
            return Err(MutationSkipReason::NoApplicableTarget);
        }
        let (old_slot, indices) = &eligible[rng.gen_range(0..eligible.len())];
        let new_slot =
            u8::try_from((u16::from(*old_slot) + 1 + u16::from(rng.gen_range(0u8..15))) % 16)
                .expect("paired slot address is reduced modulo 16");
        for &idx in indices {
            set_slot_idx_field(&mut vm.program[idx], new_slot);
        }
    }
    Ok(())
}

/// The slot groups `VmMutatePairedSlotAddress` can co-mutate: immediate
/// addressed slot instructions grouped by `slot_idx`, keeping only groups
/// that carry both a load and a store. Register-indirect variants
/// (`LoadSlot`/`StoreSlot`) are excluded because they have no static
/// `slot_idx` field to co-mutate.
///
/// The map is ordered (not a std `HashMap`) so the result is ordered by
/// ascending slot index, making the candidate the seeded draw picks a
/// function of genome content alone rather than of per-process hash order
/// (T10.F11). The applicability predicate and the operator share it.
pub(super) fn paired_slot_groups(program: &[VmInstruction]) -> Vec<(u8, Vec<usize>)> {
    let mut groups: std::collections::BTreeMap<u8, (Vec<usize>, bool, bool)> =
        std::collections::BTreeMap::new();
    for (i, instr) in program.iter().enumerate() {
        match instr {
            VmInstruction::LoadSlotImm { slot_idx, .. }
            | VmInstruction::LoadSlotPrev { slot_idx, .. } => {
                let entry = groups
                    .entry(*slot_idx)
                    .or_insert((Vec::new(), false, false));
                entry.0.push(i);
                entry.1 = true; // has load
            }
            VmInstruction::StoreSlotImm { slot_idx, .. }
            | VmInstruction::ClearSlot { slot_idx } => {
                let entry = groups
                    .entry(*slot_idx)
                    .or_insert((Vec::new(), false, false));
                entry.0.push(i);
                entry.2 = true; // has store
            }
            _ => {}
        }
    }
    groups
        .into_iter()
        .filter(|(_, (_, has_load, has_store))| *has_load && *has_store)
        .map(|(slot, (indices, _, _))| (slot, indices))
        .collect()
}

pub(super) fn is_slot_instruction(instr: &VmInstruction) -> bool {
    matches!(
        instr,
        VmInstruction::LoadSlot { .. }
            | VmInstruction::StoreSlot { .. }
            | VmInstruction::LoadSlotImm { .. }
            | VmInstruction::StoreSlotImm { .. }
            | VmInstruction::LoadSlotPrev { .. }
            | VmInstruction::ClearSlot { .. }
    )
}

fn mutate_slot_idx_field(instr: &mut VmInstruction, rng: &mut impl Rng) {
    match instr {
        VmInstruction::LoadSlotImm { slot_idx, .. }
        | VmInstruction::StoreSlotImm { slot_idx, .. }
        | VmInstruction::LoadSlotPrev { slot_idx, .. }
        | VmInstruction::ClearSlot { slot_idx } => {
            nudge_u8(slot_idx, rng);
        }
        VmInstruction::LoadSlot { slot_reg, .. } | VmInstruction::StoreSlot { slot_reg, .. } => {
            // For register-indirect slot access, mutate the slot_reg.
            nudge_u8(slot_reg, rng);
        }
        _ => {}
    }
}

fn set_slot_idx_field(instr: &mut VmInstruction, new_slot: u8) {
    match instr {
        VmInstruction::LoadSlotImm { slot_idx, .. }
        | VmInstruction::StoreSlotImm { slot_idx, .. }
        | VmInstruction::LoadSlotPrev { slot_idx, .. }
        | VmInstruction::ClearSlot { slot_idx } => {
            *slot_idx = new_slot;
        }
        _ => {}
    }
}
