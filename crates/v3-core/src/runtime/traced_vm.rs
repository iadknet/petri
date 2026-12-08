//! Trace recording adapter for the shared VM execution loop.

use crate::config::RuntimeConfig;
use crate::contracts::InputReference;
use crate::contracts::OUTPUT_SLOT_COUNT;
use crate::genome::analysis::vm_register_write;
use crate::genome::{VmBackendDef, VmInstruction};
use crate::runtime::dispatch::DispatchCtx;
use crate::runtime::trace::domain::{SlotWrite, VmStepTrace, VmTrace};
use crate::runtime::types::NodeResult;
use crate::runtime::vm::{execute_vm_node_impl, nr, VmTraceSink};

/// Execute a VM backend node with trace recording.
pub(crate) fn execute_vm_node_traced(
    def: &VmBackendDef,
    input_refs: &[InputReference],
    dispatch: DispatchCtx<'_>,
) -> (NodeResult, VmTrace) {
    let sink = RecordingVmTraceSink::new(def, dispatch.config);
    execute_vm_node_impl(def, input_refs, dispatch, sink)
}

struct RecordingVmTraceSink {
    steps: Vec<VmStepTrace>,
    slot_writes: Vec<SlotWrite>,
    pending_register: Option<(usize, f32)>,
}

impl RecordingVmTraceSink {
    fn new(def: &VmBackendDef, config: &RuntimeConfig) -> Self {
        let capacity = def.program.len().min(config.max_vm_steps.max(1) as usize);
        Self {
            steps: Vec::with_capacity(capacity),
            slot_writes: Vec::new(),
            pending_register: None,
        }
    }
}

impl VmTraceSink for RecordingVmTraceSink {
    type Output = VmTrace;

    fn finish_empty(
        self,
        def: &VmBackendDef,
        upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
    ) -> VmTrace {
        VmTrace {
            register_count: def.register_count,
            constants: def.constants.clone(),
            steps: self.steps,
            final_registers: Vec::new(),
            final_payload: *upstream_slots,
            slot_writes: self.slot_writes,
        }
    }

    fn before_instruction(&mut self, _pc: usize, instruction: &VmInstruction, registers: &[f32]) {
        self.pending_register =
            written_register(instruction, registers.len()).map(|index| (index, registers[index]));
    }

    fn record_slot_write(&mut self, slot_idx: usize, old_value: f32, new_value: f32) {
        if crate::runtime::types::shared_memory_write_changed(old_value, new_value) {
            self.slot_writes.push(SlotWrite {
                slot_idx: slot_idx as u8,
                old_value,
                new_value,
            });
        }
    }

    fn after_instruction(
        &mut self,
        pc: usize,
        instruction: &VmInstruction,
        energy_cost: f32,
        energy_after: f32,
        registers: &[f32],
    ) {
        let register_changes = self
            .pending_register
            .take()
            .and_then(|(index, old_value)| {
                let new_value = registers[index];
                ((new_value - old_value).abs() > f32::EPSILON)
                    .then_some(vec![(index as u8, new_value)])
            })
            .unwrap_or_default();

        self.steps.push(VmStepTrace {
            pc,
            instruction: *instruction,
            energy_cost,
            energy_after,
            register_changes,
        });
    }

    fn finish(
        self,
        def: &VmBackendDef,
        registers: &[f32],
        payload: [f32; OUTPUT_SLOT_COUNT],
    ) -> VmTrace {
        VmTrace {
            register_count: def.register_count,
            constants: def.constants.clone(),
            steps: self.steps,
            final_registers: registers.to_vec(),
            final_payload: payload,
            slot_writes: self.slot_writes,
        }
    }
}

/// The register `instruction` writes: its declared write, normalized by
/// [`nr`].
fn written_register(instruction: &VmInstruction, register_count: usize) -> Option<usize> {
    vm_register_write(instruction).map(|dst| nr(dst, register_count))
}

#[cfg(test)]
#[path = "tests/traced_vm_tests.rs"]
#[allow(
    clippy::too_many_lines,
    reason = "the opcode equivalence test enumerates all 41 VM instructions in \
              one table-driven case"
)]
mod tests;
