//! The instruction declaration agrees with the interpreter (T30.F21
//! invariant 5): one instruction, with any operands over any registers and
//! shared memory, changes only its declared written register, changes shared
//! memory only under a memory-write effect, and stages a held signal only
//! under a signal write.

use proptest::prelude::*;

use super::*;
use crate::genome::analysis::vm_register_write;
use crate::genome::mesh_annotations::MeshWriteClass;
use crate::genome::vm_isa::strategies::any_vm_instruction;
use crate::genome::vm_isa::VmEffect;

/// The registers before and after the first execution of the step at `pc`.
struct StepCapture {
    pc: usize,
    before: Option<Vec<f32>>,
    change: Option<(Vec<f32>, Vec<f32>)>,
}

impl VmTraceSink for StepCapture {
    type Output = Option<(Vec<f32>, Vec<f32>)>;

    fn finish_empty(self, _: &VmBackendDef, _: &[f32; OUTPUT_SLOT_COUNT]) -> Self::Output {
        None
    }

    fn before_instruction(&mut self, pc: usize, _: &VmInstruction, registers: &[f32]) {
        if pc == self.pc && self.change.is_none() {
            self.before = Some(registers.to_vec());
        }
    }

    fn after_instruction(
        &mut self,
        _: usize,
        _: &VmInstruction,
        _: f32,
        _: f32,
        registers: &[f32],
    ) {
        if let Some(before) = self.before.take() {
            self.change = Some((before, registers.to_vec()));
        }
    }

    fn finish(self, _: &VmBackendDef, _: &[f32], _: [f32; OUTPUT_SLOT_COUNT]) -> Self::Output {
        self.change
    }
}

proptest! {
    #[test]
    fn one_instruction_changes_only_what_its_declaration_names(
        instruction in any_vm_instruction(),
        registers in prop::collection::vec(-64.0f32..64.0, 1..=32),
        memory in prop::array::uniform16(-64.0f32..64.0),
        previous in prop::array::uniform16(-64.0f32..64.0),
    ) {
        // A `LoadConst` per register sets the registers, then the
        // instruction runs at `pc == register_count` and the program halts.
        let register_count = u8::try_from(registers.len()).expect("at most 32 registers");
        let mut program: Vec<VmInstruction> = (0..register_count)
            .map(|register| VmInstruction::LoadConst { dst: register, const_idx: register })
            .collect();
        program.extend([instruction, VmInstruction::Halt]);
        let def = VmBackendDef { register_count, constants: registers, program };
        let cfg = config();
        let mut energy = 1.0e6;
        let mut shared_memory = memory;
        let mut side_outputs = MeshSideOutputs::new(cfg.max_actions_per_turn);
        let signals_before = side_outputs.surfaces.signals;
        let capture = StepCapture { pc: usize::from(register_count), before: None, change: None };
        let (_, change) = execute_vm_node_impl(
            &def,
            &[],
            DispatchCtx {
                sensors: &empty_sensor_snapshot(),
                config: &cfg,
                upstream_slots: &zeroed_upstream(),
                prev_shared_memory: &previous,
                energy_consumed: 0.0,
                energy: &mut energy,
                shared_memory: &mut shared_memory,
                side_outputs: &mut side_outputs,
            },
            capture,
        );
        let (before, after) = change.expect("the instruction executes");

        let effect = instruction.effect();
        let written = vm_register_write(&instruction)
            .map(|dst| nr(dst, usize::from(register_count)));
        for (register, (old, new)) in before.iter().zip(&after).enumerate() {
            if old.to_bits() != new.to_bits() {
                prop_assert_eq!(Some(register), written, "{:?} changed register {}", instruction, register);
            }
        }
        if shared_memory.map(f32::to_bits) != memory.map(f32::to_bits) {
            prop_assert_eq!(effect, VmEffect::Write(MeshWriteClass::Memory));
        }
        if side_outputs.surfaces.signals != signals_before {
            prop_assert_eq!(effect, VmEffect::Write(MeshWriteClass::Signal));
        }
    }
}
