use rand::Rng;

use crate::config::MutationConfig;
use crate::contracts::votes::{ACTION_PARAM_FIELD_COUNT, VOTE_SINK_COUNT};
use crate::contracts::{InputReference, MAX_GATE_SLOTS, SIGNAL_CHANNEL_COUNT};
use crate::genome::analysis::{
    vm_backward_slice, vm_forward_slice, vm_is_output_instruction, vm_is_terminal_instruction,
    vm_register_write,
};
use crate::genome::mesh_annotations::MeshWriteClass;
use crate::genome::vm_edit::{
    insert_new_instruction_with_reference_repair, splice_program_with_reference_repair,
    RegisterResize, SpliceInstruction,
};
use crate::genome::vm_isa::{
    OperandField, OperandRole, OperandValue, OperandWidth, VmEffect, MAX_OPERANDS,
};
use crate::genome::{BackendDef, CreatureGenome, VmBackendDef, VmInstruction, VM_OPCODE_COUNT};
use crate::mutation::event::MutationSkipReason;

/// The target node's VM backend def beside its declarations, through the
/// node's split borrow ([`crate::genome::NodeGenome::backend_edit`]), as
/// the graph operators' `graph_node_mut` reads a graph node. A missing or
/// non-VM node is no applicable target; `VmMutator::applicable_indices`
/// selects VM nodes only, so no caller reaches that path.
#[inline]
pub(super) fn vm_node_mut(
    genome: &mut CreatureGenome,
    node_idx: usize,
) -> Result<(&mut VmBackendDef, &[InputReference]), MutationSkipReason> {
    let node = genome
        .node_mut(node_idx)
        .ok_or(MutationSkipReason::NoApplicableTarget)?;
    match node.into_backend_edit() {
        (input_refs, BackendDef::Vm(def)) => Ok((def, input_refs)),
        (_, BackendDef::Graph(_)) => Err(MutationSkipReason::NoApplicableTarget),
    }
}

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
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.constants.is_empty() {
        vm.constants.push(rng.gen_range(-1.0f32..=1.0));
    } else {
        let idx = rng.gen_range(0..vm.constants.len());
        let constant = &mut vm.constants[idx];
        *constant += rng.gen_range(-0.1f32..=0.1) * constant.abs().max(1.0);
    }
    Ok(())
}

pub(super) fn apply_register_count_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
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

/// Nudge `field` by its width.
fn nudge_field(field: OperandField<'_>, rng: &mut impl Rng) {
    match field {
        OperandField::U8(value) => nudge_u8(value, rng),
        OperandField::U16(value) => nudge_u16(value, rng),
        OperandField::I32(value) => nudge_i32(value, rng),
    }
}

/// Mutation's selection rule over an instruction's operand widths, in field
/// order: no draw for one operand; an all-`u8` list of `n` draws
/// `gen_range(0..n)` over `usize`; a mixed pair (`JumpIfZero`'s register and
/// offset) draws `gen_bool(0.5)`, `true` selecting the first; a longer mixed
/// list (`ReadInput`'s register, reference and sub-index) draws
/// `gen_range(0..n)` over `i32`.
fn select_operand(widths: &[OperandWidth], rng: &mut impl Rng) -> usize {
    let n = widths.len();
    if n <= 1 {
        return 0;
    }
    if widths.iter().all(|&width| width == OperandWidth::U8) {
        return rng.gen_range(0..n);
    }
    if n == 2 {
        return usize::from(!rng.gen_bool(0.5));
    }
    let n = i32::try_from(n).expect("an instruction has at most MAX_OPERANDS operands");
    usize::try_from(rng.gen_range(0..n)).expect("the drawn index is non-negative")
}

/// Nudge one declared operand of `instruction`, chosen by
/// [`select_operand`]; `false` for an instruction without operands.
pub(crate) fn mutate_one_instruction_field(
    instruction: &mut VmInstruction,
    rng: &mut impl Rng,
) -> bool {
    let mut widths = [OperandWidth::U8; MAX_OPERANDS];
    let mut count = 0;
    for ((_, value), width) in instruction.operands().into_iter().zip(&mut widths) {
        *width = value.width();
        count += 1;
    }
    if count == 0 {
        return false;
    }
    let selected = select_operand(&widths[..count], rng);
    let (_, field) = instruction
        .operands_mut()
        .into_iter()
        .nth(selected)
        .expect("the selected operand is in range");
    nudge_field(field, rng);
    true
}

pub(super) fn apply_instruction_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, input_refs) = vm_node_mut(genome, node_idx)?;
    let (register_count, constants_len, input_refs_len) =
        (vm.register_count, vm.constants.len(), input_refs.len());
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
            let instr = random_vm_instruction(rng, register_count, constants_len, input_refs_len);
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
    Ok(())
}

pub(super) fn apply_delete_instruction(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.program.len() <= 1 {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let idx = rng.gen_range(0..vm.program.len());
    splice_program_with_reference_repair(&mut vm.program, idx..idx + 1, vec![])?;
    Ok(())
}

pub(super) fn apply_instruction_raw_field_mutation(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
    _config: &MutationConfig,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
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
/// instruction: it declares an operand. The eligible set
/// `apply_instruction_raw_field_mutation` draws from and the
/// `VmInstructionRawFieldMutation` applicability predicate share it.
pub(super) fn has_mutable_field(instruction: &VmInstruction) -> bool {
    !instruction.operands().is_empty()
}

// ── VM Copy Operators ──

pub(super) fn apply_copy_instruction_block(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.program.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let block_size = rng.gen_range(2..=32).min(vm.program.len());
    let source_start = rng.gen_range(0..=vm.program.len() - block_size);
    vm.copy_to_dormant_tail(source_start..source_start + block_size)?;
    Ok(())
}

pub(super) fn apply_copy_instruction_block_remapped(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    let register_count = vm.register_count;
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
    Ok(())
}

pub(super) fn apply_copy_constant_block(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.constants.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let block_size = rng.gen_range(1..=16).min(vm.constants.len());
    let source_start = rng.gen_range(0..=vm.constants.len() - block_size);
    let block: Vec<f32> = vm.constants[source_start..source_start + block_size].to_vec();
    // Append-only: inserting mid-pool would invalidate existing const_idx references.
    vm.constants.extend_from_slice(&block);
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
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.program.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let anchor = draw_anchor(&vm.program, vm_is_output_instruction, rng)?;
    let gene =
        vm_backward_slice(&vm.program, anchor).ok_or(MutationSkipReason::NoApplicableTarget)?;
    vm.copy_to_dormant_tail(gene.indices)?;
    Ok(())
}

pub(super) fn apply_copy_gene_forward_slice(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
    if vm.program.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    let seed = draw_anchor(&vm.program, |instr| vm_register_write(instr).is_some(), rng)?;
    let gene = vm_forward_slice(&vm.program, seed).ok_or(MutationSkipReason::NoApplicableTarget)?;
    vm.copy_to_dormant_tail(gene.indices)?;
    Ok(())
}

// ── Slot Motif Operators ──

/// The read motifs' target: the node's VM def and the bound of their
/// `ReadInput` reference draw, its declaration count capped at 255. A node
/// that declares nothing has nothing to read and is no applicable target.
fn vm_node_with_reads(
    genome: &mut CreatureGenome,
    node_idx: usize,
) -> Result<(&mut VmBackendDef, u16), MutationSkipReason> {
    let (vm, input_refs) = vm_node_mut(genome, node_idx)?;
    if input_refs.is_empty() {
        return Err(MutationSkipReason::NoApplicableTarget);
    }
    Ok((vm, input_refs.len().min(255) as u16))
}

pub(super) fn apply_insert_read_store_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, il) = vm_node_with_reads(genome, node_idx)?;
    let rc = vm.register_count.max(1);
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
        insert_new_instruction_with_reference_repair(&mut vm.program, pos + offset, instruction)?;
    }
    Ok(())
}

pub(super) fn apply_insert_read_bid_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, il) = vm_node_with_reads(genome, node_idx)?;
    let rc = vm.register_count.max(1);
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
        insert_new_instruction_with_reference_repair(&mut vm.program, pos + offset, instruction)?;
    }
    Ok(())
}

pub(super) fn apply_insert_load_compare_motif(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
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
        insert_new_instruction_with_reference_repair(&mut vm.program, pos + offset, instruction)?;
    }
    Ok(())
}

pub(super) fn apply_mutate_slot_address(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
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
    Ok(())
}

pub(super) fn apply_mutate_paired_slot_address(
    genome: &mut CreatureGenome,
    node_idx: usize,
    rng: &mut impl Rng,
) -> Result<(), MutationSkipReason> {
    let (vm, _) = vm_node_mut(genome, node_idx)?;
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
    Ok(())
}

/// The slot groups `VmMutatePairedSlotAddress` can co-mutate: the declared
/// [`OperandRole::MemorySlot`] operands grouped by slot, keeping only groups
/// that carry both a shared-memory read and a memory write. Register-indirect
/// accesses (a [`OperandRole::SlotRegister`] operand) are excluded because
/// they have no static slot to co-mutate.
///
/// The map is ordered (not a std `HashMap`) so the result is ordered by
/// ascending slot index, making the candidate the seeded draw picks a
/// function of genome content alone rather than of per-process hash order
/// (T10.F11). The applicability predicate and the operator share it.
pub(super) fn paired_slot_groups(program: &[VmInstruction]) -> Vec<(u8, Vec<usize>)> {
    let mut groups: std::collections::BTreeMap<u8, (Vec<usize>, bool, bool)> =
        std::collections::BTreeMap::new();
    for (i, instr) in program.iter().enumerate() {
        let Some(slot_idx) = instr
            .operand(OperandRole::MemorySlot)
            .and_then(OperandValue::as_u8)
        else {
            continue;
        };
        let (is_load, is_store) = match instr.effect() {
            VmEffect::SharedMemoryRead(_) => (true, false),
            VmEffect::Write(MeshWriteClass::Memory) => (false, true),
            VmEffect::None
            | VmEffect::Branch
            | VmEffect::Terminal
            | VmEffect::InputRead
            | VmEffect::ActionQueueRead
            | VmEffect::Write(_) => continue,
        };
        let entry = groups.entry(slot_idx).or_insert((Vec::new(), false, false));
        entry.0.push(i);
        entry.1 |= is_load;
        entry.2 |= is_store;
    }
    groups
        .into_iter()
        .filter(|(_, (_, has_load, has_store))| *has_load && *has_store)
        .map(|(slot, (indices, _, _))| (slot, indices))
        .collect()
}

/// A shared-memory read or a memory write, by declared effect.
pub(super) fn is_slot_instruction(instr: &VmInstruction) -> bool {
    instr.effect().is_shared_memory_access()
}

/// The slot address operand of a shared-memory access: its immediate
/// [`OperandRole::MemorySlot`], or the [`OperandRole::SlotRegister`] that
/// addresses it.
fn slot_address_field(instr: &mut VmInstruction) -> Option<&mut u8> {
    instr
        .operands_mut()
        .into_iter()
        .find(|(role, _)| matches!(role, OperandRole::MemorySlot | OperandRole::SlotRegister))
        .and_then(|(_, field)| field.into_u8())
}

fn mutate_slot_idx_field(instr: &mut VmInstruction, rng: &mut impl Rng) {
    if let Some(slot) = slot_address_field(instr) {
        nudge_u8(slot, rng);
    }
}

fn set_slot_idx_field(instr: &mut VmInstruction, new_slot: u8) {
    if let Some(slot_idx) = instr
        .operand_mut(OperandRole::MemorySlot)
        .and_then(OperandField::into_u8)
    {
        *slot_idx = new_slot;
    }
}
