//! VM program edits (T30.F05, G23): splice and insertion with jump-reference
//! repair, the register-reference visitor and remap, the register-count
//! resize, the dormant-tail copy and the remapped block copy. Each edit
//! checks its inputs before writing, so a failed edit leaves the program as
//! it was. Mutation draws every choice and passes it in; nothing here draws.

use std::ops::Range;

use crate::genome::analysis::{vm_is_terminal_instruction, vm_jump_target};
use crate::genome::{VmBackendDef, VmInstruction};

/// Why a VM program edit wrote nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmEditError {
    /// The replaced range is reversed or runs past the program's end, or an
    /// insertion point lies past the end.
    InvalidRange,
    /// A copied instruction's source index lies past the program's end.
    SourceOutOfRange,
    /// The edited program would exceed `i32::MAX` instructions, the bound
    /// under which every jump offset is encodable.
    ProgramTooLong,
    /// A surviving jump has no surviving instruction to land on.
    UnresolvedJump,
    /// A repaired jump's offset does not fit `i32`.
    OffsetOverflow,
    /// The def does not admit the requested register-count move.
    RegisterMove,
}

/// An instruction placed by a splice, with the old program index it was
/// copied from (`None` for a newly authored instruction). A copied jump is
/// repaired against its source's target.
#[derive(Debug, Clone, PartialEq)]
pub struct SpliceInstruction {
    pub instruction: VmInstruction,
    pub source_index: Option<usize>,
}

/// The direction of a register-count resize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterResize {
    Grow,
    Shrink,
}

/// Visit every register-typed field of `instruction`.
pub fn for_each_register_ref(instruction: &mut VmInstruction, callback: &mut impl FnMut(&mut u8)) {
    match instruction {
        VmInstruction::Noop | VmInstruction::Halt | VmInstruction::Jump { .. } => {}
        VmInstruction::LoadConst { dst, .. }
        | VmInstruction::ReadInput { dst, .. }
        | VmInstruction::ReadActionQueueLength { dst }
        | VmInstruction::LoadSlotImm { dst, .. }
        | VmInstruction::LoadSlotPrev { dst, .. } => callback(dst),
        VmInstruction::Move { dst, src }
        | VmInstruction::Abs { dst, src }
        | VmInstruction::Neg { dst, src }
        | VmInstruction::Clamp01 { dst, src }
        | VmInstruction::Not { dst, src }
        | VmInstruction::ToI32 { dst, src }
        | VmInstruction::ToU8 { dst, src }
        | VmInstruction::ToBool { dst, src } => {
            callback(dst);
            callback(src);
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
            callback(dst);
            callback(a);
            callback(b);
        }
        VmInstruction::CmpEq { dst, a, b, eps } => {
            callback(dst);
            callback(a);
            callback(b);
            callback(eps);
        }
        VmInstruction::JumpIfZero { cond, .. } => callback(cond),
        VmInstruction::WriteInternalPayload { src, .. }
        | VmInstruction::WriteActionParam { src, .. }
        | VmInstruction::AddVote { src, .. }
        | VmInstruction::WriteRouteGate { src, .. }
        | VmInstruction::SetPriorityBid { src }
        | VmInstruction::StoreSlotImm { src, .. }
        | VmInstruction::WriteSignal { src, .. } => callback(src),
        VmInstruction::ClearSlot { .. } => {}
        VmInstruction::ReadActionQueueType { index_src, dst }
        | VmInstruction::ReadActionQueueParam { index_src, dst, .. } => {
            callback(index_src);
            callback(dst);
        }
        VmInstruction::LoadSlot { dst, slot_reg } => {
            callback(dst);
            callback(slot_reg);
        }
        VmInstruction::StoreSlot { slot_reg, src } => {
            callback(slot_reg);
            callback(src);
        }
    }
}

/// Remap every register-typed field cyclically:
/// `(reg % register_count + offset) % register_count`, with a zero
/// `register_count` read as 1.
pub fn remap_register_refs(instruction: &mut VmInstruction, offset: u8, register_count: u8) {
    let rc = register_count.max(1);
    for_each_register_ref(instruction, &mut |reg| {
        let canonical = *reg % rc;
        let shifted = u16::from(canonical) + u16::from(offset);
        *reg = u8::try_from(shifted % u16::from(rc))
            .expect("register remapping result is bounded by register_count");
    });
}

/// Insert one newly authored instruction at `insert_at` with jump-reference
/// repair: every old jump keeps its resolved target.
///
/// # Errors
///
/// As [`splice_program_with_reference_repair`]; an in-bounds insertion of a
/// program under `i32::MAX` instructions never fails, since every old
/// instruction survives it.
pub fn insert_new_instruction_with_reference_repair(
    program: &mut Vec<VmInstruction>,
    insert_at: usize,
    instruction: VmInstruction,
) -> Result<(), VmEditError> {
    splice_program_with_reference_repair(
        program,
        insert_at..insert_at,
        vec![SpliceInstruction {
            instruction,
            source_index: None,
        }],
    )
}

/// Replace `replaced` with `inserted` and repair every jump reference
/// (T11.F02): an old jump keeps its resolved target, a copied jump follows
/// its source's target to the copy when the target was copied with it and
/// to the original otherwise, and a jump whose target was removed follows
/// the next survivor (wrapping).
///
/// # Errors
///
/// [`VmEditError::InvalidRange`], [`VmEditError::SourceOutOfRange`],
/// [`VmEditError::ProgramTooLong`], [`VmEditError::UnresolvedJump`] or
/// [`VmEditError::OffsetOverflow`]; the program is unchanged on any error.
pub fn splice_program_with_reference_repair(
    program: &mut Vec<VmInstruction>,
    replaced: Range<usize>,
    inserted: Vec<SpliceInstruction>,
) -> Result<(), VmEditError> {
    let old_program: &[VmInstruction] = program;
    let old_len = old_program.len();
    if replaced.start > replaced.end || replaced.end > old_len {
        return Err(VmEditError::InvalidRange);
    }
    if inserted
        .iter()
        .any(|item| item.source_index.is_some_and(|source| source >= old_len))
    {
        return Err(VmEditError::SourceOutOfRange);
    }
    let inserted_len = inserted.len();
    let new_len = old_len
        .checked_sub(replaced.end - replaced.start)
        .and_then(|remaining| remaining.checked_add(inserted.len()))
        .ok_or(VmEditError::ProgramTooLong)?;
    if new_len > i32::MAX as usize {
        return Err(VmEditError::ProgramTooLong);
    }

    let mut new_items = Vec::with_capacity(new_len);
    for (old_index, instruction) in old_program.iter().take(replaced.start).enumerate() {
        new_items.push(SpliceInstruction {
            instruction: instruction.clone(),
            source_index: Some(old_index),
        });
    }
    new_items.extend(inserted);
    for (old_index, instruction) in old_program.iter().enumerate().skip(replaced.end) {
        new_items.push(SpliceInstruction {
            instruction: instruction.clone(),
            source_index: Some(old_index),
        });
    }

    let copied_span = replaced.start..replaced.start + inserted_len;
    let mut old_target_positions = vec![None; old_len];
    let mut copied_target_positions = vec![None; old_len];
    for (new_index, item) in new_items.iter().enumerate() {
        if let Some(source_index) = item.source_index {
            if copied_span.contains(&new_index) {
                copied_target_positions[source_index] = Some(new_index);
            } else {
                old_target_positions[source_index] = Some(new_index);
            }
        }
    }
    if replaced.end - replaced.start == 1 && new_items.len() == old_len {
        old_target_positions[replaced.start] = Some(replaced.start);
    }

    for (new_pc, item) in new_items.iter_mut().enumerate() {
        let Some(source_index) = item.source_index else {
            continue;
        };
        let old_offset = match old_program[source_index] {
            VmInstruction::Jump { offset } | VmInstruction::JumpIfZero { offset, .. } => offset,
            _ => continue,
        };
        let old_target = vm_jump_target(source_index, old_offset, old_len);
        let target = if copied_span.contains(&new_pc) {
            copied_target_positions[old_target].or(old_target_positions[old_target])
        } else {
            old_target_positions[old_target]
        }
        .or_else(|| {
            (1..old_len)
                .map(|distance| (old_target + distance) % old_len)
                .find_map(|candidate| old_target_positions[candidate])
        })
        .ok_or(VmEditError::UnresolvedJump)?;
        let encoded = i32::try_from(target as i64 - (new_pc as i64 + 1))
            .map_err(|_| VmEditError::OffsetOverflow)?;
        match &mut item.instruction {
            VmInstruction::Jump { offset } | VmInstruction::JumpIfZero { offset, .. } => {
                *offset = encoded;
            }
            _ => unreachable!("only old jump instructions reach this branch"),
        }
    }
    *program = new_items.into_iter().map(|item| item.instruction).collect();
    Ok(())
}

impl VmBackendDef {
    /// The register-count moves this def admits, as `(can_grow, can_shrink)`.
    /// Growing needs room under the 32-register bound; shrinking needs a
    /// width above 1 and a program that, canonicalized modulo the current
    /// width, never reads or writes the register that would disappear.
    #[must_use]
    pub fn register_count_moves(&self) -> (bool, bool) {
        let old_width = self.register_count;
        if !(1..=32).contains(&old_width) {
            return (false, false);
        }
        if old_width == 1 {
            // Nothing to shrink into, so the program scan cannot change the answer.
            return (true, false);
        }
        let removed_register = old_width - 1;
        let mut uses_removed_register = false;
        for instruction in &self.program {
            let mut canonical: VmInstruction = instruction.clone();
            for_each_register_ref(&mut canonical, &mut |register| {
                uses_removed_register |= *register % old_width == removed_register;
            });
            if uses_removed_register {
                break;
            }
        }
        (old_width < 32, !uses_removed_register)
    }

    /// Grow or shrink the register count by one, first canonicalizing every
    /// register field modulo the old width so each keeps the register it
    /// resolved to.
    ///
    /// # Errors
    ///
    /// [`VmEditError::RegisterMove`] when [`Self::register_count_moves`]
    /// does not admit `resize`; the def is unchanged.
    pub fn resize_registers(&mut self, resize: RegisterResize) -> Result<(), VmEditError> {
        let (can_grow, can_shrink) = self.register_count_moves();
        let old_width = self.register_count;
        let new_width = match resize {
            RegisterResize::Grow if can_grow => old_width + 1,
            RegisterResize::Shrink if can_shrink => old_width - 1,
            _ => return Err(VmEditError::RegisterMove),
        };
        for instruction in &mut self.program {
            for_each_register_ref(instruction, &mut |register| {
                *register %= old_width;
            });
        }
        self.register_count = new_width;
        Ok(())
    }

    /// Splice a copy of `source_indices` into a dormant span at the program
    /// tail (T11.F08).
    ///
    /// Every surviving jump keeps its old resolved target through T11.F02
    /// repair, so nothing outside the span jumps into it; when the program's
    /// last instruction is not already a terminal, a newly authored `Halt`
    /// guard is spliced immediately before the copied span in the same edit,
    /// so fall-through halts where running past the old program's end used
    /// to halt. The span becomes reachable only through a later jump edit,
    /// short of an edit removing or replacing the guard or the program's
    /// final terminal. Executing the guard costs its own `Halt` step.
    ///
    /// # Errors
    ///
    /// [`VmEditError::SourceOutOfRange`] for an index past the program's
    /// end, or a splice error; the program is unchanged on any error.
    pub fn copy_to_dormant_tail(
        &mut self,
        source_indices: impl IntoIterator<Item = usize>,
    ) -> Result<(), VmEditError> {
        let program = &mut self.program;
        let tail = program.len();
        let mut inserted: Vec<SpliceInstruction> = Vec::new();
        if program
            .last()
            .is_some_and(|last| !vm_is_terminal_instruction(last))
        {
            inserted.push(SpliceInstruction {
                instruction: VmInstruction::Halt,
                source_index: None,
            });
        }
        for source_index in source_indices {
            let instruction = program
                .get(source_index)
                .ok_or(VmEditError::SourceOutOfRange)?
                .clone();
            inserted.push(SpliceInstruction {
                instruction,
                source_index: Some(source_index),
            });
        }
        splice_program_with_reference_repair(program, tail..tail, inserted)
    }

    /// Copy the instructions of `source` with every register field shifted
    /// cyclically by `register_offset` ([`remap_register_refs`]) and splice
    /// the copy in at `insert_at`, repairing jump references.
    ///
    /// # Errors
    ///
    /// [`VmEditError::InvalidRange`] when `source` is reversed or runs past
    /// the program's end, or a splice error; the program is unchanged on any
    /// error.
    pub fn copy_block_remapped(
        &mut self,
        source: Range<usize>,
        register_offset: u8,
        insert_at: usize,
    ) -> Result<(), VmEditError> {
        let block = self
            .program
            .get(source.clone())
            .ok_or(VmEditError::InvalidRange)?;
        let block = block
            .iter()
            .zip(source)
            .map(|(instruction, source_index)| {
                let mut instruction = instruction.clone();
                remap_register_refs(&mut instruction, register_offset, self.register_count);
                SpliceInstruction {
                    instruction,
                    source_index: Some(source_index),
                }
            })
            .collect();
        splice_program_with_reference_repair(&mut self.program, insert_at..insert_at, block)
    }
}
